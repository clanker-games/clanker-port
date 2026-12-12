//! The starts that tests and `sim` begin from, named by the tuning's `start`.
//!
//! `cargo sim run --set start=moored --shot end` shows one.

use engine::prelude::*;

use crate::World;
use crate::boat::{Boat, LineState, Phase};
use crate::layout::{BERTH, BOLLARDS, PUMP, quay_below};

/// The names `build` knows, besides "pier".
pub const NAMES: [&str; 3] = ["lines_waiting", "moored", "fueled"];

/// Sets up the moment `name` names. Panics on a name it does not know.
pub fn build(world: &mut World, name: &str) {
    match name {
        "lines_waiting" => {
            let boat = berthed(world);
            world.worker.pos = quay_below(boat.line_origin(0));
            world.boat = Some(boat);
        }
        "moored" => {
            let mut boat = berthed(world);
            for line in &mut boat.lines {
                line.state = LineState::Fast;
            }
            world.worker.pos = PUMP + vec2(10.0, 0.0);
            world.boat = Some(boat);
        }
        "fueled" => {
            let mut boat = berthed(world);
            for line in &mut boat.lines {
                line.state = LineState::Fast;
            }
            boat.sold = boat.tank_full - boat.tank;
            boat.tank = boat.tank_full;
            boat.fueled = true;
            world.worker.pos = BOLLARDS[0] + vec2(0.0, 4.0);
            world.boat = Some(boat);
        }
        other => panic!("no scenario named {other:?}: the starts are \"pier\" and {NAMES:?}"),
    }
}

/// A boat already at the berth, its lines aboard.
fn berthed(world: &mut World) -> Boat {
    let id = world.ids.next_id();
    let mut boat = Boat::arriving(id, &mut world.rng, &world.tuning);
    boat.pos = BERTH;
    boat.phase = Phase::AtBerth;
    boat.berthed_at = world.frame;
    boat
}
