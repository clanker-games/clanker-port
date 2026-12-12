//! A worker who knows the pier's jobs: the input a good hand would give next.
//!
//! The tests play whole days with it, and a hire works by the same plan,
//! limited to the job they were hired for, so the job rules judge a hire
//! exactly as they judge you. A worker leaves a task to anyone already on it,
//! or nearer to it: step in, and a hire steps out.

use engine::prelude::*;

use crate::World;
use crate::boat::{Boat, LineState, Phase};
use crate::day::Stage;
use crate::fuel::PUMP_REACH;
use crate::forklift::{self, FORKS};
use crate::layout::{APRON, BINS, BOLLARDS, FUEL_SPOT, HANDOFF, LOCKS, PUMP, WORKER_START, YARD_SLOTS, quay_below};
use crate::quay;
use crate::mastery::Job;
use crate::mooring::{self, in_band, meter};
use crate::seconds;
use crate::stores::BIN_REACH;
use crate::worker::{Hands, Worker};

/// How near a target counts as there.
const THERE: f32 = 1.5;

/// The player's input for the next step: every job, and the summary passed.
pub fn next_input(world: &World) -> Input {
    if let Stage::Summary { since, .. } = world.day.stage {
        let ready = since > seconds(1.0) && !world.prev_input.a;
        return if ready { Input { a: true, ..Input::NONE } } else { Input::NONE };
    }
    drive(world, &world.worker, world.prev_input.a, &Job::ALL, WORKER_START)
}

/// The input for `worker`, who pressed `a` last step if `prev_a`, doing only
/// `jobs`, and waiting at `home` when there is nothing to do.
pub fn drive(world: &World, worker: &Worker, prev_a: bool, jobs: &[Job], home: Vec2) -> Input {
    let tuning = &world.tuning;
    // `a` only when it was up last step, so each press is a new one.
    let press = |towards: Input| -> Input {
        if prev_a { towards } else { Input { a: true, ..towards } }
    };
    let reach = tuning.worker.reach - 2.0;
    let others: Vec<Other> = world
        .crews()
        .into_iter()
        .filter(|(other, _, _)| !std::ptr::eq(*other, worker))
        .map(|(worker, jobs, you)| Other { worker, jobs, you })
        .collect();
    if worker.hands == Hands::Forklift {
        return forklift_work(world, prev_a, jobs.len() > 1, home);
    }
    if let Some(input) = pier_work(world, worker, &others, jobs, reach, prev_a, press) {
        return input;
    }
    if let Some(input) = quay_work(world, worker, &others, jobs, prev_a, press) {
        return input;
    }
    walk_to(worker.pos, home)
}

/// The next move at the pier, or None if there is nothing for `jobs` there.
fn pier_work(
    world: &World,
    worker: &Worker,
    others: &[Other],
    jobs: &[Job],
    reach: f32,
    prev_a: bool,
    press: impl Fn(Input) -> Input + Copy,
) -> Option<Input> {
    let tuning = &world.tuning;
    let Some(boat) = world.boat() else {
        return match worker.hands {
            Hands::Nozzle => Some(arrive(worker.pos, PUMP, PUMP_REACH - 2.0, press)),
            Hands::Item { item } => Some(arrive(worker.pos, BINS[item.index()], BIN_REACH - 3.0, press)),
            _ => None,
        };
    };

    match worker.hands {
        Hands::Line { line } => {
            if let LineState::Wrapping { since, .. } = boat.lines[line].state {
                let cursor = meter(world.frame, since, tuning);
                return Some(if in_band(cursor, tuning) && !prev_a {
                    Input { a: true, ..Input::NONE }
                } else {
                    Input::NONE
                });
            }
            return Some(arrive(worker.pos, BOLLARDS[line], reach, press));
        }
        Hands::Nozzle => {
            if !boat.needs_fuel() || !boat.moored() {
                return Some(arrive(worker.pos, PUMP, PUMP_REACH - 2.0, press));
            }
            if worker.pos.distance(FUEL_SPOT) > reach {
                return Some(walk_to(worker.pos, FUEL_SPOT));
            }
            // Hold the trigger until the tank is full enough, then let go.
            let enough = tuning.fuel.done_at * boat.tank_full + 0.5;
            return Some(if boat.tank < enough.min(boat.tank_full - 0.01) {
                Input { a: true, ..Input::NONE }
            } else {
                Input::NONE
            });
        }
        Hands::Item { item } => {
            if boat.still_wants(item) && boat.moored() {
                return Some(arrive(worker.pos, HANDOFF, BIN_REACH, press));
            }
            return Some(arrive(worker.pos, BINS[item.index()], BIN_REACH - 3.0, press));
        }
        Hands::Empty | Hands::Forklift => {}
    }

    if jobs.contains(&Job::Lines)
        && let Some(input) = lines_work(world, worker, others, boat, reach, press)
    {
        return Some(input);
    }
    if !boat.moored() {
        return None;
    }
    let nozzle_free = others.iter().all(|other| other.worker.hands != Hands::Nozzle);
    if jobs.contains(&Job::Fuel) && boat.needs_fuel() && nozzle_free && !boat.settled {
        return Some(arrive(worker.pos, PUMP, PUMP_REACH - 2.0, press));
    }
    if jobs.contains(&Job::Stores) && !boat.settled {
        // The stores still wanted that nobody else is carrying.
        let mut left = boat.stores_left();
        for other in others {
            if let Hands::Item { item } = other.worker.hands
                && let Some(k) = left.iter().position(|wanted| *wanted == item)
            {
                left.remove(k);
            }
        }
        if let Some(item) = left.first().copied() {
            return Some(arrive(worker.pos, BINS[item.index()], BIN_REACH - 3.0, press));
        }
    }
    if jobs.contains(&Job::Lines) && boat.ready_to_go() {
        // Cast off: once one line is free the boat is no longer moored.
        for (i, line) in boat.lines.iter().enumerate() {
            if line.state == LineState::Fast && !nearer(others, worker, Job::Lines, BOLLARDS[i]) {
                return Some(arrive(worker.pos, BOLLARDS[i], reach, press));
            }
        }
    }
    None
}

/// The next move on the small quay: free the coaster's locks, or climb on the
/// forklift when a pallet waits on the apron.
fn quay_work(
    world: &World,
    worker: &Worker,
    others: &[Other],
    jobs: &[Job],
    prev_a: bool,
    press: impl Fn(Input) -> Input + Copy,
) -> Option<Input> {
    if !world.port.quay_open() || worker.hands != Hands::Empty {
        return None;
    }
    let tuning = &world.tuning;
    if jobs.contains(&Job::Lashing)
        && let Some(c) = world.quay.coaster()
        && c.phase == quay::Phase::Unlashing
    {
        for (i, lock) in c.locks.iter().enumerate() {
            let at = LOCKS[i];
            if lock.free || nearer(others, worker, Job::Lashing, at) {
                continue;
            }
            if worker.pos.distance(at) > THERE {
                return Some(walk_to(worker.pos, at));
            }
            let light = quay::light(world.frame, c.berthed_at, tuning);
            let on = (light - at.x).abs() <= tuning.coaster.lash_band - 1.5;
            return Some(if on && !prev_a { Input { a: true, ..Input::NONE } } else { Input::NONE });
        }
    }
    let lift = &world.quay.forklift;
    let taken = world.workers().iter().any(|w| w.hands == Hands::Forklift);
    if jobs.contains(&Job::Forklift)
        && !taken
        && forklift::on_apron(&world.quay.pallets).is_some()
        && !nearer(others, worker, Job::Forklift, lift.pos)
    {
        return Some(arrive(worker.pos, lift.pos, tuning.forklift.mount_reach - 3.0, press));
    }
    None
}

/// The driver's next move: lift the pallet off the apron, set it down gently
/// in the nearest free yard slot, park when there is nothing to move. You
/// climb off once parked, `leave`, for the other jobs; a hired driver stays on.
fn forklift_work(world: &World, prev_a: bool, leave: bool, home: Vec2) -> Input {
    let t = &world.tuning.forklift;
    let lift = &world.quay.forklift;
    let pallets = &world.quay.pallets;
    let target = match forklift::on_forks(pallets) {
        Some(_) => forklift::free_slot_near(pallets, lift.forks()).map(|k| YARD_SLOTS[k]),
        None => forklift::on_apron(pallets).map(|_| APRON),
    };
    let Some(target) = target else {
        if leave && lift.speed() <= t.gentle {
            return Input { b: true, ..Input::NONE };
        }
        let park = if leave { lift.pos } else { home + vec2(0.0, 14.0) };
        return steer(lift, park, 30.0);
    };
    let reach = t.reach - 2.0;
    if lift.forks().distance(target) <= reach && lift.speed() <= t.gentle * 0.7 {
        return if prev_a { Input::NONE } else { Input { a: true, ..Input::NONE } };
    }
    // Line up beside the target on the side the forklift is on, then roll in
    // along the row, forks first.
    let side = if lift.pos.x >= target.x { 1.0 } else { -1.0 };
    let body = target + vec2(side * FORKS, 0.0);
    let standoff = body + vec2(side * 20.0, 0.0);
    let in_lane = (lift.pos.y - target.y).abs() <= 2.5 && (lift.pos.x - target.x) * side >= FORKS - 3.0;
    if !in_lane {
        return steer(lift, standoff, 40.0);
    }
    let facing_right = !lift.facing_left;
    let toward = -side;
    if (toward > 0.0) != facing_right && lift.speed() < forklift::TURN {
        // Turn around: a push toward the target from a stop.
        return Input { left: toward < 0.0, right: toward > 0.0, ..Input::NONE };
    }
    let mut input = steer(lift, vec2(lift.pos.x, target.y), 20.0);
    let gap = (body.x - lift.pos.x) * toward;
    let want = (gap * t.drag * 0.9).clamp(0.0, 30.0);
    let going = lift.vel.x * toward;
    input.left = false;
    input.right = false;
    if going < want - 2.0 {
        input.left = toward < 0.0;
        input.right = toward > 0.0;
    } else if going > want + 6.0 && lift.speed() > forklift::TURN + 1.0 {
        input.left = toward > 0.0;
        input.right = toward < 0.0;
    }
    input
}

/// The arrows that bring the forklift to `target` and stop it there.
fn steer(lift: &forklift::Forklift, target: Vec2, top: f32) -> Input {
    let gain = 2.5;
    let mut want = (target - lift.pos) * gain;
    if want.length() > top {
        want = want.normalized() * top;
    }
    let push = |want: f32, have: f32| -> i32 {
        if want - have > 1.0 {
            1
        } else if want - have < -1.0 {
            -1
        } else {
            0
        }
    };
    let x = push(want.x, lift.vel.x);
    let y = push(want.y, lift.vel.y);
    Input { left: x < 0, right: x > 0, up: y < 0, down: y > 0, ..Input::NONE }
}

/// The linesman's next move, if a line wants one: catch, pick up, call for,
/// or ease it, and cast off once the boat is done.
fn lines_work(
    world: &World,
    worker: &Worker,
    others: &[Other],
    boat: &Boat,
    reach: f32,
    press: impl Fn(Input) -> Input + Copy,
) -> Option<Input> {
    let tuning = &world.tuning;
    for (i, line) in boat.lines.iter().enumerate() {
        match line.state {
            LineState::Thrown { to, .. } | LineState::OnQuay { at: to } if nearer(others, worker, Job::Lines, to) => {}
            LineState::Thrown { to, left } => {
                // Stand where it comes down and catch it at the last moment.
                if worker.pos.distance(to) > THERE {
                    return Some(walk_to(worker.pos, to));
                }
                return Some(if left <= seconds(tuning.lines.catch_seconds) {
                    press(Input::NONE)
                } else {
                    Input::NONE
                });
            }
            LineState::OnQuay { at } => return Some(arrive(worker.pos, at, reach, press)),
            LineState::Aboard if boat.phase == Phase::AtBerth => {
                let spot = quay_below(boat.line_origin(i));
                if nearer(others, worker, Job::Lines, spot) {
                    continue;
                }
                return Some(arrive(worker.pos, spot, mooring::CALL_REACH - 4.0, press));
            }
            _ => {}
        }
    }
    for (i, bollard) in BOLLARDS.iter().enumerate() {
        if mooring::taut(boat, i) && !nearer(others, worker, Job::Lines, *bollard) {
            return Some(arrive(worker.pos, *bollard, reach, press));
        }
    }
    if boat.ready_to_go() && boat.lines.iter().any(|line| line.state == LineState::Released) {
        for (i, line) in boat.lines.iter().enumerate() {
            if line.state == LineState::Fast && !nearer(others, worker, Job::Lines, BOLLARDS[i]) {
                return Some(arrive(worker.pos, BOLLARDS[i], reach, press));
            }
        }
    }
    None
}

/// Another worker on the pier, and the jobs they do.
#[derive(Clone, Copy)]
struct Other<'a> {
    worker: &'a Worker,
    jobs: &'a [Job],
    you: bool,
}

/// How near a task you stand to take it over from a hire.
pub const STEP_IN: f32 = 24.0;

/// Someone else free for `job` is nearer `point`, so it is theirs. You count
/// only once you stand at it: a hire carries on while you are elsewhere.
fn nearer(others: &[Other], worker: &Worker, job: Job, point: Vec2) -> bool {
    let mine = worker.pos.distance(point);
    others.iter().any(|other| {
        let theirs = other.worker.pos.distance(point);
        other.worker.hands == Hands::Empty
            && other.jobs.contains(&job)
            && theirs < mine
            && (!other.you || theirs <= STEP_IN)
    })
}

/// Walk to `target`; once within `reach`, press `a`.
fn arrive(from: Vec2, target: Vec2, reach: f32, press: impl Fn(Input) -> Input) -> Input {
    if from.distance(target) <= reach { press(Input::NONE) } else { walk_to(from, target) }
}

/// The arrows toward a point.
pub fn walk_to(from: Vec2, target: Vec2) -> Input {
    let off = target - from;
    Input {
        left: off.x < -THERE / 2.0,
        right: off.x > THERE / 2.0,
        up: off.y < -THERE / 2.0,
        down: off.y > THERE / 2.0,
        ..Input::NONE
    }
}
