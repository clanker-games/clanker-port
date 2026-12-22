//! A worker who knows the pier's jobs: the input a good hand would give next.
//!
//! The tests play whole days with it, and a hire works by the same plan,
//! limited to the job they were hired for, so the job rules judge a hire
//! exactly as they judge you. A worker leaves a task to anyone already on it,
//! or nearer to it: step in, and a hire steps out.

use engine::prelude::*;

use crate::World;
use crate::crew::Hand;
use crate::layout::east::DX;
use crate::boat::{Boat, LineState, Phase};
use crate::day::Stage;
use crate::fuel::PUMP_REACH;
use crate::forklift::{self, FORKS};
use crate::layout::warehouse::DOOR;
use crate::layout::{APRON, BINS, BOLLARDS, FUEL_SPOT, HANDOFF, LOCKS, PIER_HOME, PUMP, YARD_SLOTS, quay_below};
use crate::quay;
use crate::deep;
use crate::bunker::{self, Bunker};
use crate::layout::market::{COUNTER, HATCH};
use crate::layout::deep::{BASIN_TOP, NORTH_BANK, PILOT_STATION, SOUTH_BANK, TURN};
use crate::layout::terminal::{BAY_Y, CRANE_MAX, GROUND, LANE_Y, slot};
use crate::terminal::{self, Phase as TermPhase};
use crate::mastery::Job;
use crate::mooring::{self, in_band, meter};
use crate::seconds;
use crate::layout::shunt::{ENGINE_HOME, MARKS, WAGON_HALF, ZONE_E, ZONE_W};
use crate::shunt::{Road, Supply, Yard};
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
    if let Some(input) = learn_the_pier(world) {
        return input;
    }
    drive(world, &world.worker, world.prev_input.a, &Job::ALL, PIER_HOME, Berths::Both)
}

/// A new game's first steps: with a pier job still to learn, to the
/// training shed and through its courses, each practice worked as the job
/// is, before any work on the pier. Later courses a good hand leaves to the
/// hires.
pub fn learn_the_pier(world: &World) -> Option<Input> {
    use crate::training::{self, Stage as Shed};
    let tap = if world.prev_input.a { Input::NONE } else { Input { a: true, ..Input::NONE } };
    if let Some(shed) = &world.training.open {
        return Some(match &shed.stage {
            Shed::Practice { job, world: p, .. } => drive(p, &p.worker, p.prev_input.a, &[*job], crate::crew::home(*job), Berths::Both),
            // The list opens on the first course waiting; the passed card's
            // Z goes on to the next, or out.
            _ => tap,
        });
    }
    let untaught = Job::PIER.iter().any(|job| !world.training.knows(*job));
    if !untaught || world.board.is_some() || !matches!(world.day.stage, Stage::Working) {
        return None;
    }
    if world.worker.hands != Hands::Empty {
        return Some(Input { b: true, ..Input::NONE });
    }
    if training::at_door(world) {
        return Some(tap);
    }
    Some(walk_to(world.worker.pos, crate::layout::training::DOOR))
}

/// Which berths a worker works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Berths {
    /// The box berth, and everything west of it.
    West,
    /// The east berth's crane or tractor only.
    East,
    /// Everything: the east berth's when there is nothing to do west.
    Both,
}

/// The berths a hand works: the crane and the tractor each have a hand for
/// each berth; every other hand works both.
pub fn berths(hand: &Hand) -> Berths {
    match hand.job {
        Job::Crane | Job::Tractor | Job::Stacker if hand.east => Berths::East,
        Job::Crane | Job::Tractor | Job::Stacker => Berths::West,
        _ => Berths::Both,
    }
}

/// The input for `worker`, who pressed `a` last step if `prev_a`, doing only
/// `jobs` at `at`, and waiting at `home` when there is nothing to do.
pub fn drive(world: &World, worker: &Worker, prev_a: bool, jobs: &[Job], home: Vec2, at: Berths) -> Input {
    drive_waiting(world, worker, prev_a, jobs, home, home, at)
}

/// `drive`, waiting at `wait` rather than at `home` when there is nothing to
/// do: a hire's idle spot near their post.
pub fn drive_waiting(world: &World, worker: &Worker, prev_a: bool, jobs: &[Job], home: Vec2, wait: Vec2, at: Berths) -> Input {
    let east_open = world.port.east_open();
    let mounted =
        matches!(worker.hands, Hands::Crane | Hands::Tractor | Hands::Pilot | Hands::Tug | Hands::Stacker | Hands::Barge | Hands::Car { .. } | Hands::Launch | Hands::Shunter);
    if !east_open || (mounted && !worker.east) || (!mounted && at == Berths::West) {
        return work(world, worker, prev_a, jobs, home, false).unwrap_or_else(|| walk_to(worker.pos, wait));
    }
    // The east berth's work is the box berth's, `DX` east: work it in its
    // own coordinates.
    let k = world.workers().iter().position(|w| std::ptr::eq(*w, worker)).unwrap_or(0);
    let east_home = home - vec2(DX, 0.0);
    if mounted || at == Berths::East {
        let view = world.east_view();
        let me = view.workers()[k];
        return work(&view, me, prev_a, jobs, east_home, true).unwrap_or_else(|| walk_to(worker.pos, wait));
    }
    if let Some(input) = work(world, worker, prev_a, jobs, home, false) {
        return input;
    }
    let view = world.east_view();
    let me = view.workers()[k];
    work(&view, me, prev_a, jobs, east_home, true).unwrap_or_else(|| walk_to(worker.pos, wait))
}

/// What `worker` does next in `world`, if anything: only the berth's jobs
/// if `berth_only`, as when `world` is the east berth's view.
fn work(world: &World, worker: &Worker, prev_a: bool, jobs: &[Job], home: Vec2, berth_only: bool) -> Option<Input> {
    let tuning = &world.tuning;
    // `a` only when it was up last step, so each press is a new one.
    let press = |towards: Input| -> Input {
        if prev_a { towards } else { Input { a: true, ..towards } }
    };
    let reach = tuning.worker.reach - 2.0;
    // A hire for the other berth's crane or tractor is no help here.
    let here = |hand: &Hand| match berths(hand) {
        Berths::East => berth_only,
        Berths::West => !berth_only,
        Berths::Both => true,
    };
    let mut others: Vec<Other> = vec![Other { worker: &world.worker, jobs: &world.training.passed, you: true }];
    others.extend(world.hires.iter().filter(|hire| here(&hire.hand)).map(|hire| Other {
        worker: &hire.worker,
        jobs: std::slice::from_ref(&hire.hand.job),
        you: false,
    }));
    others.retain(|other| !std::ptr::eq(other.worker, worker));
    match worker.hands {
        Hands::Forklift => return Some(forklift_work(world, worker.unit == 1, prev_a, jobs.len() > 1)),
        Hands::Crane => return Some(crane_work(world, prev_a, jobs.len() > 1)),
        Hands::Tractor => return Some(tractor_work(world, prev_a, jobs.len() > 1, home)),
        Hands::Pilot => return Some(pilot_work(world)),
        Hands::Tug => return Some(tug_work(world, prev_a, jobs.len() > 1)),
        Hands::Stacker => return Some(stacker_work(world, worker, prev_a, jobs.len() > 1)),
        Hands::Barge => return Some(barge_work(world, prev_a, jobs.len() > 1)),
        Hands::Launch => return Some(launch_work(world, prev_a, jobs.len() > 1)),
        Hands::Shunter => return Some(shunter_work(world, prev_a, jobs.len() > 1)),
        Hands::Extinguisher => return fire_carry(world, worker, prev_a, berth_only),
        Hands::Car { car } => return Some(car_work(world, worker, car, prev_a)),
        _ => {}
    }
    if let Some(input) = fire_work(world, worker, &others, jobs, prev_a) {
        return Some(input);
    }
    if let Some(input) = fitter_work(world, worker, &others, jobs, prev_a) {
        return Some(input);
    }
    if let Some(input) = clerk_work(world, worker, &others, jobs, prev_a) {
        return Some(input);
    }
    if !berth_only {
        if let Some(input) = ferry_work(world, worker, &others, jobs, prev_a) {
            return Some(input);
        }
        if let Some(input) = pier_work(world, worker, &others, jobs, reach, prev_a, press) {
            return Some(input);
        }
        if let Some(input) = quay_work(world, worker, &others, jobs, prev_a, press) {
            return Some(input);
        }
        if let Some(input) = boatman_work(world, worker, &others, jobs, press) {
            return Some(input);
        }
        if let Some(input) = shunter_walk(world, worker, &others, jobs, press) {
            return Some(input);
        }
    }
    if let Some(input) = deep_work(world, worker, &others, jobs, press) {
        return Some(input);
    }
    if let Some(input) = terminal_work(world, worker, &others, jobs, press) {
        return Some(input);
    }
    if berth_only {
        return None;
    }
    bunker_work(world, worker, &others, jobs, press)
}

/// A broken crane, here: to the foot of its ladder, and Z each time the
/// gauge's needle swings through the middle of the green.
fn fitter_work(world: &World, worker: &Worker, others: &[Other], jobs: &[Job], prev_a: bool) -> Option<Input> {
    let t = &world.terminal;
    let fault = t.crane.fault.as_ref()?;
    if worker.hands != Hands::Empty || !jobs.contains(&Job::Fitter) {
        return None;
    }
    let tuning = &world.tuning;
    let ladder = t.crane.ladder();
    if nearer(others, worker, Job::Fitter, ladder) {
        return None;
    }
    if worker.pos.distance(ladder) > tuning.crane.mount_reach - 3.0 {
        return Some(walk_to(worker.pos, ladder));
    }
    let needle = crate::repair::needle(fault, world.frame, tuning);
    let sure = in_band(needle, tuning.repair.band * 0.5);
    Some(if sure && !prev_a { Input { a: true, ..Input::NONE } } else { Input::NONE })
}

/// A car waiting at the foot of the ferry's ramp: to it, and Z to get in.
fn ferry_work(world: &World, worker: &Worker, others: &[Other], jobs: &[Job], prev_a: bool) -> Option<Input> {
    use crate::layout::ferry::RAMP_END;
    if worker.hands != Hands::Empty || !jobs.contains(&Job::Ferry) || world.ferries.on_ramp().is_none() {
        return None;
    }
    if world.ferries.free_bays().len() <= world.workers().iter().filter(|w| matches!(w.hands, Hands::Car { .. })).count() {
        return None;
    }
    if nearer(others, worker, Job::Ferry, RAMP_END) {
        return None;
    }
    if worker.pos.distance(RAMP_END) > world.tuning.ferry.reach - 4.0 {
        return Some(walk_to(worker.pos, RAMP_END));
    }
    Some(if prev_a { Input::NONE } else { Input { a: true, ..Input::NONE } })
}

/// At the wheel: to a free bay, the k-th for the k-th car being driven,
/// across above it and then straight down into it, nose in; Z once square.
fn car_work(world: &World, worker: &Worker, car: u32, prev_a: bool) -> Input {
    use crate::layout::ferry::BAYS;
    let f = &world.ferries;
    let Some(c) = f.cars.iter().find(|c| c.id == car) else { return Input::NONE };
    let mut driven: Vec<u32> = f.cars.iter().filter(|c| c.spot == crate::ferry::Spot::Driven).map(|c| c.id).collect();
    driven.sort_unstable();
    let k = driven.iter().position(|&id| id == car).unwrap_or(0);
    let free = f.free_bays();
    let Some(&bay) = free.get(k).or(free.last()) else { return Input::NONE };
    let at = BAYS[bay];
    let off = at - c.pos;
    if off.x.abs() <= 1.5 && off.y.abs() <= 2.0 {
        return if prev_a { Input::NONE } else { Input { a: true, ..Input::NONE } };
    }
    let above = vec2(at.x, at.y - 16.0);
    if off.x.abs() > THERE / 2.0 && c.pos.y <= above.y + 1.0 {
        return walk_to(worker.pos, above);
    }
    walk_to(worker.pos, at)
}

/// A fire in the yard, here: to the cabinet for the extinguisher.
fn fire_work(world: &World, worker: &Worker, others: &[Other], jobs: &[Job], prev_a: bool) -> Option<Input> {
    use crate::fire::CABINET;
    let t = &world.terminal;
    if t.fire.is_none() || worker.hands != Hands::Empty || !jobs.contains(&Job::Fire) {
        return None;
    }
    // Someone has it already.
    if world.workers().iter().any(|w| w.hands == Hands::Extinguisher) || nearer(others, worker, Job::Fire, CABINET) {
        return None;
    }
    if worker.pos.distance(CABINET) > world.tuning.fire.reach - 4.0 {
        return Some(walk_to(worker.pos, CABINET));
    }
    Some(if prev_a { Input::NONE } else { Input { a: true, ..Input::NONE } })
}

/// The extinguisher in hand: to the burning box, Z held beside it; once no
/// fire is left, X puts it back. A fire at the other berth is for its view.
fn fire_carry(world: &World, worker: &Worker, prev_a: bool, berth_only: bool) -> Option<Input> {
    let tuning = &world.tuning;
    if let Some(at) = crate::fire::burning_at(&world.terminal) {
        if worker.pos.distance(at) > tuning.fire.spray_reach - 6.0 {
            return Some(walk_to(worker.pos, at));
        }
        return Some(Input { a: true, ..Input::NONE });
    }
    if !berth_only && world.port.east_open() && world.east.fire.is_some() {
        return None;
    }
    Some(if prev_a { Input::NONE } else { Input { b: true, ..Input::NONE } })
}

/// A truck at the gate house's barrier: to the gate house, then Z to wave
/// it in if its pass matches its plate, X to turn it away if not.
fn clerk_work(world: &World, worker: &Worker, others: &[Other], jobs: &[Job], prev_a: bool) -> Option<Input> {
    let t = &world.terminal;
    if !t.checks || worker.hands != Hands::Empty || !jobs.contains(&Job::Clerk) {
        return None;
    }
    let k = crate::checks::held(t)?;
    let booth = crate::checks::BOOTH;
    if nearer(others, worker, Job::Clerk, booth) {
        return None;
    }
    if worker.pos.distance(booth) > world.tuning.checks.reach - 4.0 {
        return Some(walk_to(worker.pos, booth));
    }
    let pass = t.trucks[k].pass.as_ref()?;
    Some(if prev_a {
        Input::NONE
    } else if pass.shown == pass.plate {
        Input { a: true, ..Input::NONE }
    } else {
        Input { b: true, ..Input::NONE }
    })
}

/// The ships alongside either deep berth that want fuel, by the point the
/// barge pumps from.
fn wanting_fuel(world: &World) -> Vec<Vec2> {
    [(0.0, &world.terminal), (DX, &world.east)]
        .into_iter()
        .flat_map(|(dx, t)| {
            t.feeders
                .iter()
                .filter(|s| s.phase == TermPhase::Alongside && s.bunker == Bunker::Wants)
                .map(move |s| bunker::point(s, dx))
        })
        .collect()
}

/// The bunker barge, walking: board it while a ship wants fuel and it lies
/// at its mooring.
fn bunker_work(
    world: &World,
    worker: &Worker,
    others: &[Other],
    jobs: &[Job],
    press: impl Fn(Input) -> Input + Copy,
) -> Option<Input> {
    if !world.port.bunkers() || worker.hands != Hands::Empty || !jobs.contains(&Job::Bunker) {
        return None;
    }
    let tuning = &world.tuning;
    if on(world, Hands::Barge) || !world.barge.home(tuning) || wanting_fuel(world).is_empty() {
        return None;
    }
    if nearer(others, worker, Job::Bunker, bunker::STAIR) {
        return None;
    }
    Some(arrive(worker.pos, bunker::STAIR, tuning.bunker.mount_reach - 3.0, press))
}

/// On the barge: out along the open water north of the ships to the nearest
/// flag, down to it, Z held until the load is in; then home to fill. With
/// nothing to fuel, home, and off if `leave`.
fn barge_work(world: &World, prev_a: bool, leave: bool) -> Input {
    let b = &world.barge;
    let t = &world.tuning.bunker;
    let lane = bunker::TOP + 12.0;
    let go = |target: Vec2| -> Input {
        // Up to the lane first when the way along runs past the ships.
        let far = (target.x - b.pos.x).abs() > 8.0;
        let step = if far && b.pos.y > lane + 4.0 && (b.pos.x - bunker::HOME.x).abs() > 4.0 {
            vec2(b.pos.x, lane)
        } else if far {
            vec2(target.x, lane.min(target.y))
        } else {
            target
        };
        steer_body(b.pos, b.vel, step, t.top * 0.8)
    };
    let points = wanting_fuel(world);
    let flag = points.iter().copied().min_by(|p, q| p.distance(b.pos).total_cmp(&q.distance(b.pos)));
    match flag {
        Some(point) if b.full => {
            if b.pos.distance(point) <= t.reach - 3.0 && b.speed() <= t.slow * 0.8 {
                return Input { a: true, ..steer_body(b.pos, b.vel, point, 4.0) };
            }
            go(point)
        }
        _ => {
            if b.home(&world.tuning) && b.speed() <= 1.0 {
                let off = leave && b.full && points.is_empty() && !prev_a;
                return if off { Input { b: true, ..Input::NONE } } else { Input::NONE };
            }
            go(bunker::HOME)
        }
    }
}

/// The launch, walking: take it while someone wants a ride and it lies at
/// its stair.
fn boatman_work(
    world: &World,
    worker: &Worker,
    others: &[Other],
    jobs: &[Job],
    press: impl Fn(Input) -> Input + Copy,
) -> Option<Input> {
    use crate::layout::launch::STAIR;
    if !world.port.moorings() || worker.hands != Hands::Empty || !jobs.contains(&Job::Launch) {
        return None;
    }
    let tuning = &world.tuning;
    let m = &world.moorings;
    if on(world, Hands::Launch) || !m.launch.home(tuning) || m.waiting().is_empty() {
        return None;
    }
    if nearer(others, worker, Job::Launch, STAIR) {
        return None;
    }
    Some(arrive(worker.pos, STAIR, tuning.launch.mount_reach - 3.0, press))
}

/// On the launch: the rider to their stop, else to the nearest pick-up,
/// slowing to a stop and pressing Z there; with nobody waiting, home, and
/// off if `leave`.
fn launch_work(world: &World, prev_a: bool, leave: bool) -> Input {
    use crate::layout::launch::HOME;
    let m = &world.moorings;
    let l = &m.launch;
    let t = &world.tuning.launch;
    let target = m.destination().or_else(|| {
        m.waiting().into_iter().min_by(|a, b| a.distance(l.pos).total_cmp(&b.distance(l.pos)))
    });
    match target {
        Some(point) => {
            if l.pos.distance(point) <= t.reach - 3.0 && l.speed() <= t.slow * 0.8 {
                let hold = steer_body(l.pos, l.vel, point, 3.0);
                return if prev_a { hold } else { Input { a: true, ..hold } };
            }
            steer_body(l.pos, l.vel, point, t.top * 0.8)
        }
        None => {
            if l.home(&world.tuning) && l.speed() <= 1.0 {
                return if leave && !prev_a { Input { b: true, ..Input::NONE } } else { Input::NONE };
            }
            steer_body(l.pos, l.vel, HOME, t.top * 0.8)
        }
    }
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
            Hands::Crate { .. } => Some(arrive(worker.pos, COUNTER, world.tuning.market.reach - 3.0, press)),
            _ => None,
        };
    };

    match worker.hands {
        Hands::Line { line } => {
            if let LineState::Wrapping { since, .. } = boat.lines[line].state {
                let cursor = meter(world.frame, since, tuning);
                return Some(if in_band(cursor, mooring::band(world.terminal.weather, tuning)) && !prev_a {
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
        Hands::Crate { .. } => return Some(arrive(worker.pos, COUNTER, tuning.market.reach - 3.0, press)),
        Hands::Empty | Hands::Forklift | Hands::Crane | Hands::Tractor | Hands::Pilot | Hands::Tug | Hands::Stacker | Hands::Barge | Hands::Extinguisher | Hands::Car { .. } | Hands::Launch | Hands::Shunter => {}
    }

    // A storm called or blowing: double up the lines first (M39).
    if jobs.contains(&Job::Lines) && world.gale().near() && boat.moored() {
        for (i, line) in boat.lines.iter().enumerate() {
            if !line.doubled && !nearer(others, worker, Job::Lines, BOLLARDS[i]) {
                return Some(arrive(worker.pos, BOLLARDS[i], reach, press));
            }
        }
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
    if jobs.contains(&Job::Fish) && !boat.settled && crate::market::left(boat) > 0 && !nearer(others, worker, Job::Fish, HATCH) {
        return Some(arrive(worker.pos, HATCH, tuning.market.reach - 3.0, press));
    }
    if jobs.contains(&Job::Lines) && boat.ready_to_go() && world.gale() != crate::storm::Gale::Blowing {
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
            let on = (light - at.x).abs() <= quay::lash_band(world.terminal.weather, tuning) - 1.5;
            return Some(if on && !prev_a { Input { a: true, ..Input::NONE } } else { Input::NONE });
        }
    }
    // The nearest forklift nobody drives, while there is anything to move.
    let work = forklift::on_apron(&world.quay.pallets).is_some() || !to_store(world, world.quay.forklift.forks()).is_empty();
    if jobs.contains(&Job::Forklift) && work {
        let free = world
            .quay
            .lifts()
            .filter(|(second, lift)| !driven(world, *second) && !nearer(others, worker, Job::Forklift, lift.pos))
            .min_by(|a, b| a.1.pos.distance(worker.pos).total_cmp(&b.1.pos.distance(worker.pos)));
        if let Some((_, lift)) = free {
            return Some(arrive(worker.pos, lift.pos, tuning.forklift.mount_reach - 3.0, press));
        }
    }
    None
}

/// Whether someone drives the first forklift, or with `second` the second.
fn driven(world: &World, second: bool) -> bool {
    world.workers().iter().any(|w| w.hands == Hands::Forklift && w.unit == u8::from(second))
}

/// With the warehouse open and room in it, the yard pallets to take in,
/// nearest `forks` first.
fn to_store(world: &World, forks: Vec2) -> Vec<Vec2> {
    let q = &world.quay;
    if !q.warehouse || !crate::warehouse::room(q, &world.tuning) {
        return Vec::new();
    }
    let mut at: Vec<Vec2> = q
        .pallets
        .iter()
        .filter_map(|p| match p.spot {
            forklift::Spot::Yard { slot, .. } => Some(YARD_SLOTS[slot]),
            _ => None,
        })
        .collect();
    at.sort_by(|a, b| a.distance(forks).total_cmp(&b.distance(forks)));
    at
}

/// Where a forklift's driver would go next, best first, minding nobody:
/// with a pallet on, the warehouse door while it has room, else the free
/// yard slots; empty, the apron's pallet, then the yard's for the warehouse.
fn lift_wants(world: &World, second: bool) -> Vec<Vec2> {
    let q = &world.quay;
    let Some(lift) = q.lift(second) else {
        return Vec::new();
    };
    let pallets = &q.pallets;
    let forks = lift.forks();
    match forklift::on_forks(pallets, second) {
        Some(_) if q.warehouse && crate::warehouse::room(q, &world.tuning) => vec![DOOR],
        Some(_) => {
            let mut free: Vec<Vec2> =
                (0..YARD_SLOTS.len()).filter(|k| !forklift::slot_taken(pallets, *k)).map(|k| YARD_SLOTS[k]).collect();
            free.sort_by(|a, b| a.distance(forks).total_cmp(&b.distance(forks)));
            free
        }
        None => forklift::on_apron(pallets).map(|_| APRON).into_iter().chain(to_store(world, forks)).collect(),
    }
}

/// Where a forklift's driver goes next: the first of what they want that
/// the other forklift, driven, is not going for from nearer. The door takes
/// both.
fn lift_target(world: &World, second: bool) -> Option<Vec2> {
    let mine = world.quay.lift(second)?.forks();
    let theirs = world
        .quay
        .lift(!second)
        .filter(|_| driven(world, !second))
        .and_then(|other| lift_wants(world, !second).first().map(|at| (*at, other.forks())));
    lift_wants(world, second).into_iter().find(|at| match theirs {
        Some((there, forks)) if there == *at && *at != DOOR => {
            // The first forklift wins a tie.
            let (d, e) = (forks.distance(*at), mine.distance(*at));
            if second { d > e } else { d >= e }
        }
        _ => true,
    })
}

/// The driver's next move: lift the pallet off the apron, set it down gently
/// in the nearest free yard slot, park when there is nothing to move. With
/// the warehouse open, take pallets in at its door while it has room, the
/// apron's first. With two forklifts driven, each leaves the other what it
/// is nearer. You climb off once parked, `leave`, for the other jobs; a
/// hired driver stays on, and parks where that forklift is kept.
fn forklift_work(world: &World, second: bool, prev_a: bool, leave: bool) -> Input {
    let t = &world.tuning.forklift;
    let Some(lift) = world.quay.lift(second) else {
        return Input { b: true, ..Input::NONE };
    };
    let Some(target) = lift_target(world, second) else {
        if leave && lift.speed() <= t.gentle {
            return Input { b: true, ..Input::NONE };
        }
        let park = if leave { lift.pos } else { forklift::home_of(second) };
        return steer(lift, park, 30.0);
    };
    let reach = t.reach - 2.0;
    if lift.forks().distance(target) <= reach && lift.speed() <= t.gentle * 0.7 {
        return if prev_a { Input::NONE } else { Input { a: true, ..Input::NONE } };
    }
    // Line up beside the target on the side the forklift is on, then roll in
    // along the row, forks first; the door only from the east.
    let side = if target == DOOR || lift.pos.x >= target.x { 1.0 } else { -1.0 };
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
    steer_body(lift.pos, lift.vel, target, top)
}

/// The arrows that bring a body at `pos` going `vel` to `target` and stop it.
fn steer_body(pos: Vec2, vel: Vec2, target: Vec2, top: f32) -> Input {
    let gain = 2.5;
    let mut want = (target - pos) * gain;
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
    let x = push(want.x, vel.x);
    let y = push(want.y, vel.y);
    Input { left: x < 0, right: x > 0, up: y < 0, down: y > 0, ..Input::NONE }
}

/// Deep water's jobs, walking: board a Panamax waiting at the channel's
/// mouth as its pilot, take the tug to one waiting off its berth.
fn deep_work(
    world: &World,
    worker: &Worker,
    others: &[Other],
    jobs: &[Job],
    press: impl Fn(Input) -> Input + Copy,
) -> Option<Input> {
    if !world.port.panamax() || worker.hands != Hands::Empty {
        return None;
    }
    let t = &world.terminal;
    let tuning = &world.tuning;
    let ship = deep::underway(t)?;
    let taken = |hands: Hands| on(world, hands);
    match ship.phase {
        TermPhase::Channel
            if jobs.contains(&Job::Pilot)
                && !taken(Hands::Pilot)
                && !nearer(others, worker, Job::Pilot, PILOT_STATION) =>
        {
            Some(arrive(worker.pos, PILOT_STATION, tuning.pilot.mount_reach - 3.0, press))
        }
        TermPhase::Turning
            if jobs.contains(&Job::Tug)
                && !taken(Hands::Tug)
                && t.tug.pos.distance(t.tug_home()) <= tuning.tug.home_reach
                && !nearer(others, worker, Job::Tug, t.tug_stair()) =>
        {
            Some(arrive(worker.pos, t.tug_stair(), tuning.tug.mount_reach - 3.0, press))
        }
        _ => None,
    }
}

/// The pilot's orders: way on along the channel, easing to a stop on the
/// turning mark, the bow held on the channel's middle and turned a little
/// into the tide.
fn pilot_work(world: &World) -> Input {
    let Some(ship) = world.terminal.feeders.iter().find(|f| f.phase == TermPhase::Channel) else {
        return Input::NONE;
    };
    let p = &world.tuning.pilot;
    let (along, _) = ship.axes();
    let fore = ship.vel.dot(-along);
    let to_go = ship.pos.x - TURN.x;
    let want = (to_go * 0.12).clamp(-4.0, p.top * 0.8);
    let left = fore < want - 0.5;
    let right = fore > want + 0.5;
    // The line to hold: the channel's middle, easing to the mark's in the basin.
    let mid = (NORTH_BANK + SOUTH_BANK) / 2.0;
    let t = &world.terminal;
    let blend = ((ship.pos.x - t.channel_x0()) / 100.0).clamp(0.0, 1.0);
    let mut line = TURN.y + (mid - TURN.y) * blend;
    // Pass north of a ship at the east berth, down the middle of the gap
    // and lying flat: angled, the hull will not fit.
    let h = ship.class.half();
    let mut passing = false;
    for [x0, x1, north] in &t.beside {
        if ship.pos.x + h.x + 10.0 > *x0 && ship.pos.x - h.x - 120.0 < *x1 {
            line = line.min((BASIN_TOP + north) / 2.0);
            passing = true;
        }
    }
    let aim = vec2(ship.pos.x - 60.0, line + (line - ship.pos.y) * 1.5);
    let d = (aim - ship.pos).normalized();
    let mut want_heading = trig::atan2(-d.y, -d.x);
    // Lean into the tide: it sets the ship north as fast as `current`.
    let set = deep::current_from(ship.pos.x, t.channel_x0(), &world.tuning) * t.weather.set(&world.tuning);
    want_heading -= trig::atan((set / fore.abs().max(10.0)).clamp(-0.12, 0.12));
    // A longer hull swings its ends wider: hold it flatter, and flatter
    // still as it comes up to the mark.
    let limit = 0.08 * 140.0 / ship.class.half().x.max(1.0);
    let limit = if to_go < 160.0 { limit.min(0.04) } else { limit };
    // Angled, a hull reaches further north and south: keep it short of the
    // top and, passing, of the ship beside, with a little to steer by.
    let mut room = ship.pos.y - h.y - NORTH_BANK.max(BASIN_TOP);
    for [x0, x1, north] in &t.beside {
        if ship.pos.x + h.x > *x0 && ship.pos.x - h.x < *x1 {
            room = room.min(north - ship.pos.y - h.y);
        }
    }
    let limit = limit.min(((room - 2.0) / h.x).max(0.004));
    let want_heading = want_heading.clamp(-limit, limit);
    let error = want_heading - ship.heading;
    let dead = if passing || room < 12.0 { 0.002 } else { 0.01 };
    Input { left, right, up: error > dead, down: error < -dead, ..Input::NONE }
}

/// The tug skipper's next move: round the ship's nearer end to its seaward
/// side, or the far end when the near one lies too close to the tug's water
/// to pass, then push at its high end until it lies flat, then amidships,
/// easing off as it nears the fenders. With no ship to push the tug goes
/// home, and you climb off, `leave`.
fn tug_work(world: &World, prev_a: bool, leave: bool) -> Input {
    let t = &world.terminal;
    let tuning = &world.tuning;
    let tug = &t.tug;
    let Some(ship) = t.feeders.iter().find(|f| f.phase == TermPhase::Turning) else {
        if tug.pos.distance(t.tug_home()) <= 2.0 && tug.speed() <= 1.0 {
            return if leave && !prev_a { Input { b: true, ..Input::NONE } } else { Input::NONE };
        }
        return steer_body(tug.pos, tug.vel, t.tug_home(), 24.0);
    };
    let water = t.tug_water();
    let h = ship.class.half();
    let r = tuning.tug.radius;
    let (along, across) = ship.axes();
    let off = tug.pos - ship.pos;
    let (s_tug, d_tug) = (off.dot(along), off.dot(across));
    // Pinned against the top of its water over the hull, the tug is on the
    // seaward side too: a high end lies too near the top to get past it, and
    // pushing from there brings it down.
    let on_top = tug.pos.y <= water.y + 1.0 && d_tug < 0.0;
    let seaward = d_tug < -(h.y + r - 1.5) || on_top;
    let mut s = if ship.heading.abs() > 0.03 {
        -ship.heading.signum() * 0.75 * h.x
    } else {
        (-ship.heading * 20.0).clamp(-0.3, 0.3) * h.x
    };
    // A high end lifted past the top of the tug's water: push nearer the
    // middle, where the hull's side is low enough to reach.
    let depth = h.y + r + 0.5;
    let (sin, cos) = trig::sin_cos(ship.heading);
    if sin.abs() > 0.001 {
        let reach = (water.y + 1.0 - ship.pos.y + cos * depth) / sin;
        s = if sin > 0.0 { s.max(reach.min(0.0)) } else { s.min(reach.max(0.0)) };
    }
    let contact = ship.at(vec2(s, -depth));
    let clamp = |p: Vec2| vec2(p.x.clamp(water.x, water.right()), p.y.clamp(water.y, water.bottom()));
    if !seaward {
        // Which end to round: one with room to pass on both sides of the
        // hull, best; else one with room only beside it, landward, up to
        // the top of the water. Nearer first, all else equal. The skipper
        // goes along just off the landward side, so the choice holds.
        let under = h.y + r + 6.0;
        let room = |end: f32| {
            let x = end * (h.x + r + 4.0);
            let (low, high) = (ship.at(vec2(x, h.y + r)), ship.at(vec2(x, -(h.y + r))));
            let beside = water.contains(low) && high.x >= water.x && high.x <= water.right();
            u8::from(beside) + u8::from(beside && water.contains(high))
        };
        let near = if s_tug < 0.0 { -1.0 } else { 1.0 };
        let end = if room(-near) > room(near) { -near } else { near };
        // Past it, up to its seaward side, or as near as the water goes.
        let target = if end * s_tug < h.x + r + 2.0 {
            ship.at(vec2(end * (h.x + 14.0), d_tug.max(under)))
        } else {
            ship.at(vec2(end * (h.x + 14.0), -(h.y + r + 2.0)))
        };
        return steer_body(tug.pos, tug.vel, clamp(target), 30.0);
    }
    let mut input = steer_body(tug.pos, tug.vel, contact, 30.0);
    if tug.pos.distance(contact) <= 4.0 {
        let to_go = ship.class.berth().y - ship.pos.y;
        let limit = (to_go * 0.25).clamp(1.0, 8.0);
        let closing = ship.vel.dot(across);
        input.up = false;
        input.down = closing < limit;
    }
    input
}

/// The container berth's jobs, walking: climb the crane while there are
/// boxes to bring ashore and room in the lane for them, get on the tractor
/// while there are boxes in the lane.
fn terminal_work(
    world: &World,
    worker: &Worker,
    others: &[Other],
    jobs: &[Job],
    press: impl Fn(Input) -> Input + Copy,
) -> Option<Input> {
    if !world.port.terminal_open() || worker.hands != Hands::Empty {
        return None;
    }
    let t = &world.terminal;
    let tuning = &world.tuning;
    if jobs.contains(&Job::Reefer)
        && let Some(at) = unplugged(world)
        && !nearer(others, worker, Job::Reefer, at)
    {
        return Some(arrive(worker.pos, at, tuning.reefer.reach - 2.0, press));
    }
    if jobs.contains(&Job::Customs)
        && let Some(at) = held(world)
        && !nearer(others, worker, Job::Customs, at)
    {
        // Inspecting is a hold, not a press.
        let hold = |towards: Input| Input { a: true, ..towards };
        return Some(arrive(worker.pos, at, tuning.customs.reach - 2.0, hold));
    }
    let taken = |hands: Hands| on(world, hands);
    let room = t.free_ground_near(t.crane.x).is_some();
    let aboard = t.alongside().is_some_and(|f| f.left() > 0) || t.on_spreader().is_some();
    let ladder = t.crane.ladder();
    if jobs.contains(&Job::Crane) && !taken(Hands::Crane) && t.crane.fault.is_none() && aboard && room && !nearer(others, worker, Job::Crane, ladder)
    {
        return Some(arrive(worker.pos, ladder, tuning.crane.mount_reach - 3.0, press));
    }
    let lane = (0..GROUND.len()).any(|g| t.on_ground(g).is_some()) || t.on_trailer().is_some();
    let tr = t.tractor.pos;
    if jobs.contains(&Job::Tractor) && !taken(Hands::Tractor) && lane && !nearer(others, worker, Job::Tractor, tr) {
        return Some(arrive(worker.pos, tr, tuning.tractor.mount_reach - 3.0, press));
    }
    // A hire gets on any stacker nobody drives; you, only if nobody is on one.
    let driven = stackers_driven(world);
    if jobs.contains(&Job::Stacker)
        && t.gate
        && (driven.is_empty() || jobs.len() == 1)
        && let Some((unit, st)) = crate::gate::free_near(t, &driven, worker.pos)
        && (stacker_wanted(world) || t.on_stacker(unit).is_some())
        && !nearer(others, worker, Job::Stacker, st.pos)
    {
        return Some(arrive(worker.pos, st.pos, tuning.stacker.mount_reach - 3.0, press));
    }
    None
}

/// Trucks in for boxes, or coming.
fn trucks_wanting(world: &World) -> usize {
    world.terminal.trucks.iter().filter(|truck| truck.phase != crate::gate::Phase::Out && truck.cargo.is_none()).count()
}

/// Trucks want boxes from the yard, or a train stands with room and rail
/// boxes wait for it.
fn stacker_wanted(world: &World) -> bool {
    trucks_wanting(world) > 0 || (crate::gate::train_room(&world.terminal) && crate::gate::for_rail(&world.terminal) > 0)
}

/// Which of the berth's stackers have drivers.
fn stackers_driven(world: &World) -> Vec<u8> {
    world.workers().iter().filter(|w| w.hands == Hands::Stacker && !w.east).map(|w| w.unit).collect()
}

/// Shares `places` out among `units`, each at its point: the nearest pair
/// first, one place each.
fn share_out(mut units: Vec<(u8, Vec2)>, mut places: Vec<Vec2>) -> Vec<(u8, Vec2)> {
    let mut out = Vec::new();
    loop {
        let pairs = units.iter().enumerate().flat_map(|(u, (_, at))| {
            places.iter().enumerate().map(move |(p, place)| (u, p, at.distance(*place)))
        });
        let Some((u, p, _)) = pairs.min_by(|a, b| a.2.total_cmp(&b.2)) else {
            return out;
        };
        out.push((units.remove(u).0, places.remove(p)));
    }
}

/// Where stacker `me` goes next, its driver minding what the hired drivers of
/// the berth's others go for, so no two want the same box, truck or wagon.
/// With a box on: a waiting truck or an empty wagon as its mark says, or the
/// bay of a truck still coming, and a rail box with no train back to its row.
/// Empty: a box the train or a truck wants. The train comes first, for it
/// leaves when its time is up; with two or more at work, the last sees to
/// the trucks meanwhile.
fn stacker_goes(world: &World, me: u8) -> Option<Vec2> {
    let t = &world.terminal;
    let mut units: Vec<u8> =
        world.hires.iter().map(|h| &h.worker).filter(|w| w.hands == Hands::Stacker && !w.east).map(|w| w.unit).collect();
    if !units.contains(&me) {
        units.push(me);
    }
    units.sort_unstable();
    let at = |unit: u8| (unit, t.stackers[usize::from(unit)].load_at());
    let load = |unit: u8| t.on_stacker(unit).map(|k| &t.boxes[k]);
    let wagons: Vec<Vec2> =
        t.train.as_ref().map_or_else(Vec::new, |train| train.room().map(|w| train.wagon_at(w, t.track)).collect());
    let find = |shared: Vec<(u8, Vec2)>| shared.into_iter().find(|(unit, _)| *unit == me).map(|(_, to)| to);
    if let Some(mine) = load(me) {
        let alike: Vec<(u8, Vec2)> =
            units.iter().filter(|u| load(**u).is_some_and(|b| b.rail == mine.rail)).map(|u| at(*u)).collect();
        if mine.rail {
            let back = || t.free_slot_near(mine.row, at(me).1).map(|k| slot(mine.row, k));
            return find(share_out(alike, wagons)).or_else(back);
        }
        // Those waiting first, then the bays of those still coming.
        let bays = |waiting: bool| {
            let wanting = t.trucks.iter().filter(move |truck| {
                truck.waiting() == waiting && truck.phase != crate::gate::Phase::Out && truck.cargo.is_none()
            });
            wanting.map(crate::gate::Truck::parked_at).collect::<Vec<Vec2>>()
        };
        let now = share_out(alike.clone(), bays(true));
        let rest = alike.into_iter().filter(|(unit, _)| !now.iter().any(|(u, _)| u == unit)).collect();
        return find(now).or_else(|| find(share_out(rest, bays(false))));
    }
    // What is still wanted, less what is on the way on any stacker's arms.
    let boxes = |rail: bool| -> Vec<Vec2> {
        let free = t.boxes.iter().filter(|b| !b.held() && !b.burning && b.rail == rail);
        free.filter_map(|b| match b.spot {
            terminal::Spot::Yard { row, slot: k, .. } => Some(slot(row, k)),
            _ => None,
        })
        .collect()
    };
    let coming = |rail: bool| {
        t.boxes.iter().filter(|b| b.rail == rail && matches!(b.spot, terminal::Spot::Stacker { .. })).count()
    };
    let (by_rail, by_road) = (boxes(true), boxes(false));
    let mut rail = wagons.len().saturating_sub(coming(true)).min(by_rail.len());
    let mut road = trucks_wanting(world).saturating_sub(coming(false)).min(by_road.len());
    let empty: Vec<u8> = units.iter().copied().filter(|u| load(*u).is_none()).collect();
    let last = units.last().copied().filter(|_| units.len() > 1);
    let (mut for_rail, mut for_road) = (Vec::new(), Vec::new());
    for unit in empty {
        let trucks_first = last == Some(unit);
        if rail > 0 && !(trucks_first && road > 0) {
            rail -= 1;
            for_rail.push(at(unit));
        } else if road > 0 {
            road -= 1;
            for_road.push(at(unit));
        }
    }
    find(share_out(for_rail, by_rail)).or_else(|| find(share_out(for_road, by_road)))
}

/// A reach stacker driver's next move: to where `stacker_goes` says, and Z
/// there, nearly stopped. You climb off, `leave`, when the berth wants you
/// more, or nothing wants boxes; a hired driver parks.
fn stacker_work(world: &World, worker: &Worker, prev_a: bool, leave: bool) -> Input {
    let t = &world.terminal;
    let tuning = &world.tuning;
    let unit = worker.unit;
    let s = &t.stackers[usize::from(unit)];
    let reach = tuning.stacker.reach - 3.0;
    let slow = s.speed() <= tuning.stacker.slow * 0.6;
    // The stacker carries a box ahead of its middle, where it lifts and sets.
    let ahead = s.load_at() - s.pos;
    let loaded = t.on_stacker(unit).is_some();
    let berth_calls = yard_calls(world)
        || (!on(world, Hands::Crane) && t.alongside().is_some_and(|f| f.left() > 0) && t.free_ground_near(t.crane.x).is_some())
        || (!on(world, Hands::Tractor) && (0..GROUND.len()).any(|g| t.on_ground(g).is_some()));
    if !loaded && leave && s.speed() <= tuning.stacker.slow && (berth_calls || !stacker_wanted(world)) {
        return Input { b: true, ..Input::NONE };
    }
    if let Some(to) = stacker_goes(world, unit) {
        if s.load_at().distance(to) <= reach && slow {
            // At the bay of a truck still coming, wait for it.
            let coming = t.trucks.iter().any(|truck| truck.phase == crate::gate::Phase::In && truck.parked_at() == to);
            return if prev_a || (loaded && coming) { Input::NONE } else { Input { a: true, ..Input::NONE } };
        }
        return steer_body(s.pos, s.vel, to - ahead, 40.0);
    }
    let park = if leave || loaded { s.pos } else { crate::gate::home_of(unit) };
    steer_body(s.pos, s.vel, park, if loaded { 20.0 } else { 30.0 })
}

/// The crane driver's next move: run out over the nearest bay with boxes,
/// pick the top one once the spreader hangs still, bring it in over the
/// tractor waiting in the lane or a free mark on the ground, and set it down
/// once still again. The driver eases off against the swing so the box comes
/// to rest over its mark. You climb down, `leave`,
/// when there is nothing to move or nowhere to put it; a hired driver stays.
fn crane_work(world: &World, prev_a: bool, leave: bool) -> Input {
    let t = &world.terminal;
    let tuning = &world.tuning;
    let c = &t.crane;
    if c.fault.is_some() {
        // Broken down: climb down for the fitter.
        return if prev_a || c.vx.abs() >= 1.0 { Input::NONE } else { Input { b: true, ..Input::NONE } };
    }
    let target = match t.on_spreader() {
        Some(_) => {
            let tr = &t.tractor;
            // A tractor parked with nobody on it, or past the crane's
            // rails, is not waiting for this box.
            let driven = on(world, Hands::Tractor);
            let waiting = driven
                && t.on_trailer().is_none()
                && tr.pos.x <= CRANE_MAX + 2.0
                && (tr.pos.y - LANE_Y).abs() <= 2.0
                && (tr.pos.x - c.x).abs() <= 30.0
                && tr.speed() <= 1.0;
            if waiting {
                Some(vec2(tr.pos.x, LANE_Y))
            } else {
                t.free_ground_near(c.x).map(|g| vec2(GROUND[g], LANE_Y))
            }
        }
        None => t.alongside().and_then(|f| {
            (0..f.bays.len())
                .filter(|&k| !f.bays[k].is_empty())
                .min_by(|&a, &b| (f.bay_x(a) - c.x).abs().total_cmp(&(f.bay_x(b) - c.x).abs()))
                .map(|k| vec2(f.bay_x(k), BAY_Y))
        }),
    };
    let still = c.vx.abs() < 1.0 && c.tv.abs() < 1.0 && c.hoist == 0;
    // With no hand of its own in the yard, you climb down between lifts to
    // plug in a reefer or inspect a box.
    if leave && still && t.on_spreader().is_none() && yard_calls(world) {
        return Input { b: true, ..Input::NONE };
    }
    let Some(target) = target else {
        if leave && still {
            return Input { b: true, ..Input::NONE };
        }
        return crane_push(world, vec2(c.x, c.trolley));
    };
    let at = c.spreader();
    let there = (at.x - target.x).abs() <= tuning.crane.reach - 3.0 && (at.y - target.y).abs() <= tuning.crane.hook - 2.0;
    let calm = c.swing.length() <= tuning.crane.swing_ok * 0.6 && c.sv.length() <= 4.0;
    if there && calm && c.hoist == 0 {
        return if prev_a { Input::NONE } else { Input { a: true, ..Input::NONE } };
    }
    crane_push(world, target)
}

/// The arrows that bring the crane over `target` and hold it, easing off as
/// the box swings toward it so it does not swing past.
fn crane_push(world: &World, target: Vec2) -> Input {
    let c = &world.terminal.crane;
    let push = |off: f32, v: f32, sv: f32| -> i32 {
        let want = off * 3.0 - v * 2.0 - sv;
        if want > 3.0 {
            1
        } else if want < -3.0 {
            -1
        } else {
            0
        }
    };
    let x = push(target.x - c.x, c.vx, c.sv.x);
    let y = push(target.y - c.trolley, c.tv, c.sv.y);
    Input { left: x < 0, right: x > 0, up: y < 0, down: y > 0, ..Input::NONE }
}

/// The tractor driver's next move: load the box on the ground nearest, or
/// wait in the lane under the crane for one, and take it to a free slot of
/// its row. You climb off, `leave`, once there is nothing to move.
fn tractor_work(world: &World, prev_a: bool, leave: bool, home: Vec2) -> Input {
    let t = &world.terminal;
    let tuning = &world.tuning;
    let tr = &t.tractor;
    let reach = tuning.tractor.reach - 2.0;
    let slow = tr.speed() <= tuning.tractor.slow * 0.6;
    let press = || if prev_a { Input::NONE } else { Input { a: true, ..Input::NONE } };
    if let Some(k) = t.on_trailer() {
        let row = t.boxes[k].row;
        let Some(s) = t.free_slot_near(row, tr.pos) else {
            return steer_body(tr.pos, tr.vel, tr.pos, 20.0);
        };
        let at = slot(row, s);
        if tr.pos.distance(at) <= reach && slow {
            return press();
        }
        return steer_body(tr.pos, tr.vel, at, 40.0);
    }
    if leave && tr.speed() <= tuning.tractor.slow && yard_calls(world) {
        return Input { b: true, ..Input::NONE };
    }
    let ground = (0..GROUND.len())
        .filter(|&g| t.on_ground(g).is_some())
        .min_by(|&a, &b| (GROUND[a] - tr.pos.x).abs().total_cmp(&(GROUND[b] - tr.pos.x).abs()));
    if let Some(g) = ground {
        let at = vec2(GROUND[g], LANE_Y);
        if tr.pos.distance(at) <= reach && slow {
            return press();
        }
        return steer_body(tr.pos, tr.vel, at, 40.0);
    }
    let coming = t.on_spreader().is_some() || t.alongside().is_some_and(|f| f.left() > 0);
    let crane_driven = on(world, Hands::Crane);
    if coming && crane_driven {
        return steer_body(tr.pos, tr.vel, vec2(t.crane.x, LANE_Y), 30.0);
    }
    if leave && tr.speed() <= tuning.tractor.slow {
        return Input { b: true, ..Input::NONE };
    }
    let park = if leave { tr.pos } else { home + vec2(0.0, 14.0) };
    steer_body(tr.pos, tr.vel, park, 30.0)
}

/// Where the reefer longest without power stands, if one wants plugging.
fn unplugged(world: &World) -> Option<Vec2> {
    world
        .terminal
        .boxes
        .iter()
        .filter(|b| b.needs_power())
        .max_by_key(|b| b.warm)
        .and_then(|b| match b.spot {
            terminal::Spot::Yard { row, slot: s, .. } => Some(slot(row, s)),
            _ => None,
        })
}

/// Where the flagged box customs has looked at least stands, if one waits.
fn held(world: &World) -> Option<Vec2> {
    world
        .terminal
        .boxes
        .iter()
        .filter(|b| b.held())
        .max_by_key(|b| b.looked)
        .and_then(|b| match b.spot {
            terminal::Spot::Yard { row, slot: s, .. } => Some(slot(row, s)),
            _ => None,
        })
}

/// Whether someone is on this berth's `hands`: its crane, tractor, tug, or
/// a ship as pilot. The pilot boards either berth's ship.
fn on(world: &World, hands: Hands) -> bool {
    world.workers().iter().any(|w| w.hands == hands && (!w.east || hands == Hands::Pilot))
}

/// Whether a job is on today.
fn hand_for(world: &World, job: Job) -> bool {
    world.hires.iter().any(|hire| hire.hand.job == job)
}

/// Whether the yard wants you, with no hand of its own: a reefer to plug in,
/// a box to inspect or a fire to put out. You climb down from the crane,
/// the tractor or the stacker for it.
fn yard_calls(world: &World) -> bool {
    (unplugged(world).is_some() && !hand_for(world, Job::Reefer))
        || (held(world).is_some() && !hand_for(world, Job::Customs))
        || fire_calls(world)
}

/// A box burning in either yard with no fire warden at work.
fn fire_calls(world: &World) -> bool {
    let east = world.port.east_open() && world.east.fire.is_some();
    (world.terminal.fire.is_some() || east) && !hand_for(world, Job::Fire)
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

/// The yard has work for its engine (M41): wagons to sort or one on it, a
/// wagon stopped over the points, a siding's flats to take to the mark, or
/// the engine to put away for a rake waiting outside.
fn yard_work(world: &World) -> bool {
    let y = &world.yard;
    let lead = y.wagons.iter().any(|w| !w.hooked && w.road == Road::Lead);
    lead || !y.hooked().is_empty()
        || stuck(world).is_some()
        || deliverable(world).is_some()
        || (!y.engine.home() && !y.waiting.is_empty())
        || top_up(world, TOP_UP).is_some()
}

/// Below this share of coal or water a shunter with nothing else to do
/// tops the engine up, and below `REFILL` before taking on a rake.
const TOP_UP: f32 = 0.9;
const REFILL: f32 = 0.6;

/// What the engine should take on, with nothing on it: coal under `below`,
/// then water; or whatever it is taking on already, until it is full.
fn top_up(world: &World, below: f32) -> Option<Supply> {
    let y = &world.yard;
    if !y.hooked().is_empty() {
        return None;
    }
    if let Some(s) = y.filling
        && y.at_supply() == Some(s)
        && y.level(s) < 1.0
    {
        return Some(s);
    }
    Supply::ALL.into_iter().find(|s| y.level(*s) < below)
}

/// A wagon at rest over the points, blocking them.
fn stuck(world: &World) -> Option<usize> {
    let y = &world.yard;
    (0..y.wagons.len()).find(|&k| {
        let w = &y.wagons[k];
        !w.hooked && w.v == 0.0 && w.x + WAGON_HALF > ZONE_W && w.x - WAGON_HALF < ZONE_E
    })
}

/// A berth whose siding has wagons standing on it and no train: they can
/// be pushed to the mark as its cut.
fn deliverable(world: &World) -> Option<usize> {
    let y = &world.yard;
    (0..2).find(|&b| {
        let t = [&world.terminal, &world.east][b];
        t.rail
            && t.yard
            && t.train.is_none()
            && y.wagons.iter().any(|w| !w.hooked && w.road == Road::siding(b) && w.v == 0.0)
            && !y.wagons.iter().any(|w| !w.hooked && w.road == Road::siding(b) && w.v > 0.0)
    })
}

/// The yard engine, on foot: to its step while the yard has work, and Z.
fn shunter_walk(
    world: &World,
    worker: &Worker,
    others: &[Other],
    jobs: &[Job],
    press: impl Fn(Input) -> Input + Copy,
) -> Option<Input> {
    if !world.port.yard() || worker.hands != Hands::Empty || !jobs.contains(&Job::Shunter) {
        return None;
    }
    if on(world, Hands::Shunter) || !yard_work(world) || world.yard.engine.v.abs() > 0.5 {
        return None;
    }
    let step = world.yard.step_at();
    if nearer(others, worker, Job::Shunter, step) {
        return None;
    }
    Some(arrive(worker.pos, step, world.tuning.shunt.mount_reach - 3.0, press))
}

/// Where the front wagon is let go from, rolling into the points.
const LET_GO: f32 = ZONE_W - 10.0;

/// On the yard engine: sort the lead, a wagon at a time; push on any wagon
/// stopped over the points; take a siding's flats to its mark; then back to
/// the spur, and off if `leave`.
fn shunter_work(world: &World, prev_a: bool, leave: bool) -> Input {
    let y = &world.yard;
    let t = &world.tuning.shunt;
    let e = &y.engine;
    // A fire with nobody to see to it: stop and climb down.
    if leave && fire_calls(world) {
        let stop = if e.v > 0.4 { Input { left: true, ..Input::NONE } } else if e.v < -0.4 { Input { right: true, ..Input::NONE } } else { Input::NONE };
        return Input { b: e.v.abs() < 0.5 && world.frame.is_multiple_of(2), ..stop };
    }
    let on = y.hooked();
    let (_, brake) = y.pull_brake(&world.tuning);
    let top = y.top(&world.tuning);
    let speed = |want: f32| -> Input {
        if want > e.v + 0.4 {
            Input { right: true, ..Input::NONE }
        } else if want < e.v - 0.4 {
            Input { left: true, ..Input::NONE }
        } else {
            Input::NONE
        }
    };
    let routes = Yard::routes(world.port.east_open());
    // The lever toward `to`, once it has been let go; stopped first.
    let lever = |to: Road| -> Input {
        if e.v.abs() > 0.5 || y.lever {
            return speed(0.0);
        }
        let at = routes.iter().position(|r| *r == y.points).unwrap_or(0);
        let want = routes.iter().position(|r| *r == to).unwrap_or(0);
        Input { up: want < at, down: want > at, ..Input::NONE }
    };
    let ts = [&world.terminal, &world.east];
    let front = y.front_face();
    let line = |road: Road| if road == Road::Lead { y.points } else { road };
    // A wagon just let go rolls on ahead: hold back.
    let rolling = y.wagons.iter().any(|w| {
        !w.hooked && w.v > 0.0 && line(w.road) == line(y.front_road()) && w.x > e.x && w.x - WAGON_HALF - front < 40.0
    });
    if rolling && e.v > 0.0 {
        return speed(0.0);
    }
    // Off the lead on a track the points are not set for: set them back to
    // come off it.
    let back_to_lead = |e_road: Road| -> Input {
        if y.points != e_road {
            return if y.points_taken() { speed(0.0) } else { lever(e_road) };
        }
        speed(-20.0)
    };
    if let Some(&f) = on.last() {
        let w = &y.wagons[f];
        if w.road != Road::Lead {
            // Through the points: to the mark as a cut, if the lead is done
            // and the siding's train is away; else let it go there.
            let lead = y.wagons.iter().any(|v| !v.hooked && v.road == Road::Lead);
            if let Some(b) = w.road.berth()
                && !lead
                && ts[b].train.is_none()
            {
                // Something on that belongs elsewhere: back onto the lead
                // with it all, to be sorted again.
                if y.unsorted().is_some() {
                    return speed(-20.0);
                }
                let dist = (MARKS[b] - w.x).max(0.0);
                return speed(((2.0 * brake * dist).sqrt() * 0.6).clamp(4.0, 20.0));
            }
            if w.x - WAGON_HALF > ZONE_E + 2.0 && e.v >= 3.0 {
                return if prev_a { speed(e.v) } else { Input { a: true, ..speed(e.v) } };
            }
            return speed(8.0);
        }
        let to = w.home();
        if y.points != to {
            if !y.points_taken() {
                return lever(to);
            }
            if stuck(world).is_some() {
                return speed(8.0);
            }
            return if front > ZONE_W { speed(-10.0) } else { speed(0.0) };
        }
        // Pushed gently up to `LET_GO` and let go there: it is sent off fast
        // enough to roll up to the last wagon on its track.
        if y.want.is_some() || stuck(world).is_some() {
            return speed(if stuck(world).is_some() { 8.0 } else { 0.0 });
        }
        let past = w.x - LET_GO;
        if past >= -0.5 {
            // Too far on to roll clear of the points in time: back off.
            if past > 8.0 && !y.points_taken() {
                return speed(-12.0);
            }
            if e.v >= 4.0 {
                return if prev_a { speed(e.v) } else { Input { a: true, ..speed(e.v) } };
            }
            return speed(8.0);
        }
        let easy = ((2.0 * brake * -past).sqrt() * 0.6 + 10.0).min(top - 1.0);
        return speed(easy.min(t.top - 3.0));
    }
    // Nothing on and low: coal and water before the next rake.
    let stage = top_up(world, REFILL);
    // Nothing on: couple to the lead's wagons, or one stopped over the
    // points, then a siding's flats to deliver.
    let lead_west =
        y.wagons.iter().filter(|w| !w.hooked && w.road == Road::Lead).map(|w| w.x).fold(f32::INFINITY, f32::min);
    let target = if stage.is_some() {
        None
    } else if lead_west.is_finite() {
        Some((Road::Lead, lead_west))
    } else if let Some(k) = stuck(world) {
        Some((y.wagons[k].road, y.wagons[k].x))
    } else {
        deliverable(world).map(|b| {
            let road = Road::siding(b);
            let x = y.wagons.iter().filter(|w| w.road == road).map(|w| w.x).fold(f32::INFINITY, f32::min);
            (road, x)
        })
    };
    if let Some((road, x)) = target {
        if e.road != Road::Lead && e.road != road {
            return back_to_lead(e.road);
        }
        if road != Road::Lead && y.points != road && e.road == Road::Lead {
            if y.points_taken() {
                return if front > ZONE_W { speed(-10.0) } else { speed(0.0) };
            }
            return lever(road);
        }
        let gap = x - WAGON_HALF - front;
        return speed(if gap > 30.0 { 20.0 } else { 6.0 });
    }
    // Home to the spur, topping up on the way.
    if e.road != Road::Lead {
        return back_to_lead(e.road);
    }
    if let Some(s) = stage.or_else(|| top_up(world, TOP_UP)) {
        let dist = e.x - s.x();
        if dist.abs() > 1.5 {
            return speed(-dist.signum() * ((2.0 * brake * dist.abs()).sqrt() * 0.6).clamp(3.0, 20.0));
        }
        if e.v.abs() > 0.5 {
            return speed(0.0);
        }
        return Input { a: true, ..Input::NONE };
    }
    let dist = e.x - ENGINE_HOME;
    if dist > 1.5 {
        return speed(-((2.0 * brake * dist).sqrt() * 0.6).clamp(3.0, 20.0));
    }
    if e.v.abs() > 0.5 {
        return speed(0.0);
    }
    if leave && !prev_a { Input { b: true, ..Input::NONE } } else { Input::NONE }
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
