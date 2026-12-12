//! The starts that tests and `sim` begin from, named by the tuning's `start`.
//!
//! `cargo sim run --set start=moored --shot end` shows one. Each clears the
//! day's schedule, so no other boat comes in unless the scenario says so:
//! "hired" and "careless" keep a whole day's boats, for the hands to work.

use engine::prelude::*;

use crate::mastery::Job;
use crate::{World, crew, day, seconds};
use crate::boat::{self, Boat, LineState, Phase};
use crate::day::{Day, Stage};
use crate::layout::{ANCHORAGE, BERTH, BOLLARDS, PUMP, quay_below};
use crate::stores::Item;

/// The names `build` knows, besides "pier".
pub const NAMES: [&str; 11] = [
    "lines_waiting",
    "moored",
    "fueled",
    "stores_order",
    "taut",
    "two_waiting",
    "closing",
    "summary",
    "hiring",
    "hired",
    "careless",
];

/// Sets up the moment `name` names. Panics on a name it does not know.
pub fn build(world: &mut World, name: &str) {
    world.day.schedule.clear();
    match name {
        "lines_waiting" => {
            let boat = berthed(world);
            world.worker.pos = quay_below(boat.line_origin(0));
            world.boats.push(boat);
        }
        "moored" => {
            let boat = moored(world);
            world.worker.pos = PUMP + vec2(10.0, 0.0);
            world.boats.push(boat);
        }
        "fueled" => {
            let mut boat = moored(world);
            boat.sold = boat.tank_full - boat.tank;
            boat.tank = boat.tank_full;
            boat.fueled = true;
            boat.order.clear();
            world.worker.pos = BOLLARDS[0] + vec2(0.0, 4.0);
            world.boats.push(boat);
        }
        "stores_order" => {
            // Moored, fueled, and wanting ice and rope.
            let mut boat = moored(world);
            boat.wants_fuel = false;
            boat.order = vec![Item::Ice, Item::Rope];
            world.worker.pos = vec2(200.0, 140.0);
            world.boats.push(boat);
        }
        "taut" => {
            // Moored at a tide that has since moved past the slack.
            let mut boat = moored(world);
            boat.wants_fuel = false;
            boat.order.clear();
            let tide = world.tide();
            let off = world.tuning.tide.slack + 0.2;
            boat.lines[0].tide_at = if tide > 0.0 { tide - off } else { tide + off };
            world.worker.pos = BOLLARDS[0] + vec2(20.0, 6.0);
            world.boats.push(boat);
        }
        "two_waiting" => {
            // One boat at the berth, two more at anchor.
            let boat = berthed(world);
            world.boats.push(boat);
            for k in 0..2 {
                let mut boat = Boat::new(world.ids.next_id(), &mut world.rng, &world.tuning);
                boat.phase = Phase::Waiting;
                boat.pos = vec2(ANCHORAGE.x + k as f32 * 58.0, ANCHORAGE.y);
                world.boats.push(boat);
            }
        }
        "closing" => {
            // Closing time, the last boat moored and fueled.
            world.day.clock = Day::length(&world.tuning) - 1;
            let mut boat = moored(world);
            boat.wants_fuel = false;
            boat.order.clear();
            world.worker.pos = BOLLARDS[0] + vec2(0.0, 4.0);
            world.boats.push(boat);
        }
        "summary" => {
            world.day.clock = Day::length(&world.tuning);
            world.day.stats.served = 4;
            world.day.stats.lost = 1;
            world.day.stats.earned = 412;
            world.ledger.money = 412;
            world.day.stage = Stage::Summary { since: 0, pick: 0 };
        }
        "hiring" => {
            world.mastery.done[Job::Lines.index()] = world.tuning.mastery.lines[2];
            world.mastery.done[Job::Fuel.index()] = world.tuning.mastery.fuel[1];
            world.day.clock = Day::length(&world.tuning);
            world.day.stage = Stage::Summary { since: seconds(1.0), pick: 0 };
        }
        // A whole day with a hand at every job, and the boats due as usual.
        "hired" | "careless" => {
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            for job in Job::ALL {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                let mut hand = crew::candidate(job, 1, &world.tuning);
                if name == "careless" {
                    hand.care = 0.1;
                }
                world.crew.push(hand);
            }
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        other => panic!("no scenario named {other:?}: the starts are \"pier\" and {NAMES:?}"),
    }
    let empty = matches!(name, "summary" | "hiring" | "hired" | "careless");
    debug_assert!(boat::at_berth(&world.boats).is_some() || empty);
}

/// A boat already at the berth, its lines aboard.
fn berthed(world: &mut World) -> Boat {
    let id = world.ids.next_id();
    let mut boat = Boat::new(id, &mut world.rng, &world.tuning);
    boat.pos = BERTH;
    boat.phase = Phase::AtBerth;
    boat.berthed_at = world.frame;
    boat
}

/// A boat at the berth with both lines fast at today's tide.
fn moored(world: &mut World) -> Boat {
    let tide = world.tide();
    let mut boat = berthed(world);
    boat.wants_fuel = true;
    boat.order.clear();
    for line in &mut boat.lines {
        line.state = LineState::Fast;
        line.tide_at = tide;
    }
    boat
}
