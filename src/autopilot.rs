//! A worker who knows the pier's jobs: the input a good hand would give next.
//!
//! The tests play whole visits with it. In M3 a hire works by the same kind of
//! plan, so the job rules judge a hire exactly as they judge you.

use engine::prelude::*;

use crate::World;
use crate::boat::{LineState, Phase};
use crate::fuel::PUMP_REACH;
use crate::layout::{BOLLARDS, FUEL_SPOT, PUMP, WORKER_START, quay_below};
use crate::mooring::{self, in_band, meter};
use crate::seconds;
use crate::worker::Hands;

/// How near a target counts as there.
const THERE: f32 = 1.5;

/// The input for the next step.
pub fn next_input(world: &World) -> Input {
    let worker = &world.worker;
    let prev_a = world.prev_input.a;
    let tuning = &world.tuning;
    // `a` only when it was up last step, so each press is a new one.
    let press = |towards: Input| -> Input {
        if prev_a { towards } else { Input { a: true, ..towards } }
    };
    let Some(boat) = &world.boat else {
        return walk_to(worker.pos, WORKER_START);
    };
    if boat.phase != Phase::AtBerth {
        return walk_to(worker.pos, WORKER_START);
    }
    let reach = tuning.worker.reach - 2.0;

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
            arrive(worker.pos, BOLLARDS[line], reach, press)
        }
        Hands::Nozzle => {
            if boat.fueled || !boat.moored() {
                return arrive(worker.pos, PUMP, PUMP_REACH - 2.0, press);
            }
            if worker.pos.distance(FUEL_SPOT) > reach {
                return walk_to(worker.pos, FUEL_SPOT);
            }
            // Hold the trigger until the tank is full enough, then let go.
            let enough = tuning.fuel.done_at * boat.tank_full + 0.5;
            if boat.tank < enough.min(boat.tank_full - 0.01) {
                Input { a: true, ..Input::NONE }
            } else {
                Input::NONE
            }
        }
        Hands::Empty => {
            for (i, line) in boat.lines.iter().enumerate() {
                match line.state {
                    LineState::Thrown { to, left } => {
                        // Stand where it comes down and catch it at the last moment.
                        if worker.pos.distance(to) > THERE {
                            return walk_to(worker.pos, to);
                        }
                        return if left <= seconds(tuning.lines.catch_seconds) {
                            press(Input::NONE)
                        } else {
                            Input::NONE
                        };
                    }
                    LineState::OnQuay { at } => return arrive(worker.pos, at, reach, press),
                    LineState::Aboard => {
                        let spot = quay_below(boat.line_origin(i));
                        return arrive(worker.pos, spot, mooring::CALL_REACH - 4.0, press);
                    }
                    _ => {}
                }
            }
            if boat.fueled {
                // Cast off: once one line is free the boat is no longer moored.
                for (i, line) in boat.lines.iter().enumerate() {
                    if line.state == LineState::Fast {
                        return arrive(worker.pos, BOLLARDS[i], reach, press);
                    }
                }
                return Input::NONE;
            }
            if !boat.moored() {
                return Input::NONE;
            }
            arrive(worker.pos, PUMP, PUMP_REACH - 2.0, press)
        }
    }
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
