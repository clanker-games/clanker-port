//! A worker who knows the pier's jobs: the input a good hand would give next.
//!
//! The tests play whole days with it, and a hire (M3) works by the same plan,
//! limited to the jobs they were hired for, so the job rules judge a hire
//! exactly as they judge you.

use engine::prelude::*;

use crate::World;
use crate::boat::{Boat, LineState, Phase};
use crate::day::Stage;
use crate::fuel::PUMP_REACH;
use crate::layout::{BINS, BOLLARDS, FUEL_SPOT, HANDOFF, PUMP, WORKER_START, quay_below};
use crate::mastery::Job;
use crate::mooring::{self, in_band, meter};
use crate::seconds;
use crate::stores::BIN_REACH;
use crate::worker::{Hands, Worker};

/// How near a target counts as there.
const THERE: f32 = 1.5;

/// The player's input for the next step: every job, and the summary passed.
pub fn next_input(world: &World) -> Input {
    if let Stage::Summary { since } = world.day.stage {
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
    let Some(boat) = world.boat() else {
        return match worker.hands {
            Hands::Nozzle => arrive(worker.pos, PUMP, PUMP_REACH - 2.0, press),
            Hands::Item { item } => arrive(worker.pos, BINS[item.index()], BIN_REACH - 3.0, press),
            _ => walk_to(worker.pos, home),
        };
    };

    match worker.hands {
        Hands::Line { line } => {
            if let LineState::Wrapping { since, .. } = boat.lines[line].state {
                let cursor = meter(world.frame, since, tuning);
                return if in_band(cursor, tuning) && !prev_a {
                    Input { a: true, ..Input::NONE }
                } else {
                    Input::NONE
                };
            }
            return arrive(worker.pos, BOLLARDS[line], reach, press);
        }
        Hands::Nozzle => {
            if !boat.needs_fuel() || !boat.moored() {
                return arrive(worker.pos, PUMP, PUMP_REACH - 2.0, press);
            }
            if worker.pos.distance(FUEL_SPOT) > reach {
                return walk_to(worker.pos, FUEL_SPOT);
            }
            // Hold the trigger until the tank is full enough, then let go.
            let enough = tuning.fuel.done_at * boat.tank_full + 0.5;
            return if boat.tank < enough.min(boat.tank_full - 0.01) {
                Input { a: true, ..Input::NONE }
            } else {
                Input::NONE
            };
        }
        Hands::Item { item } => {
            if boat.still_wants(item) && boat.moored() {
                return arrive(worker.pos, HANDOFF, BIN_REACH, press);
            }
            return arrive(worker.pos, BINS[item.index()], BIN_REACH - 3.0, press);
        }
        Hands::Empty => {}
    }

    if jobs.contains(&Job::Lines)
        && let Some(input) = lines_work(world, worker, boat, reach, press)
    {
        return input;
    }
    if !boat.moored() {
        return walk_to(worker.pos, home);
    }
    if jobs.contains(&Job::Fuel) && boat.needs_fuel() {
        return arrive(worker.pos, PUMP, PUMP_REACH - 2.0, press);
    }
    if jobs.contains(&Job::Stores)
        && let Some(item) = boat.stores_left().first().copied()
    {
        return arrive(worker.pos, BINS[item.index()], BIN_REACH - 3.0, press);
    }
    if jobs.contains(&Job::Lines) && boat.ready_to_go() {
        // Cast off: once one line is free the boat is no longer moored.
        for (i, line) in boat.lines.iter().enumerate() {
            if line.state == LineState::Fast {
                return arrive(worker.pos, BOLLARDS[i], reach, press);
            }
        }
    }
    walk_to(worker.pos, home)
}

/// The linesman's next move, if a line wants one: catch, pick up, call for,
/// or ease it, and cast off once the boat is done.
fn lines_work(
    world: &World,
    worker: &Worker,
    boat: &Boat,
    reach: f32,
    press: impl Fn(Input) -> Input + Copy,
) -> Option<Input> {
    let tuning = &world.tuning;
    for (i, line) in boat.lines.iter().enumerate() {
        match line.state {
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
                return Some(arrive(worker.pos, spot, mooring::CALL_REACH - 4.0, press));
            }
            _ => {}
        }
    }
    for (i, bollard) in BOLLARDS.iter().enumerate() {
        if mooring::taut(boat, i) {
            return Some(arrive(worker.pos, *bollard, reach, press));
        }
    }
    if boat.ready_to_go() && boat.lines.iter().any(|line| line.state == LineState::Released) {
        for (i, line) in boat.lines.iter().enumerate() {
            if line.state == LineState::Fast {
                return Some(arrive(worker.pos, BOLLARDS[i], reach, press));
            }
        }
    }
    None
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
