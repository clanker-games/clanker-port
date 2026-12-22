//! You: a dock worker who walks the quay and the yard and carries one thing.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Tuning;
use crate::boat::{Boat, LineState};
use crate::layout::PUMP;
use crate::stores::Item;

/// What the worker holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Hands {
    Empty,
    /// A mooring line of the boat: 0 the bow, 1 the stern.
    Line { line: usize },
    /// The fuel pump's nozzle, on its hose.
    Nozzle,
    /// Stores from the shed, for the boat.
    Item { item: Item },
    /// Driving the forklift.
    Forklift,
    /// In the container crane's cab.
    Crane,
    /// Driving the yard tractor.
    Tractor,
    /// On a Panamax's bridge, its pilot.
    Pilot,
    /// At the tug's wheel.
    Tug,
    /// Driving the reach stacker, between the yard and the truck bays.
    Stacker,
    /// At the bunker barge's wheel (M30).
    Barge,
    /// The extinguisher from the yard's cabinet (M34).
    Extinguisher,
    /// At the wheel of a car off the ferry (M36).
    Car { car: u32 },
    /// A crate of fish off a boat, taken at the day's clock `since` (M37).
    Crate { since: u32 },
    /// At the launch's helm (M40).
    Launch,
    /// On the shunting yard's engine (M41).
    Shunter,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Worker {
    /// The point between the feet.
    pub pos: Vec2,
    pub facing_left: bool,
    pub hands: Hands,
    /// Steps spent walking, for the walk's frames; 0 when standing.
    pub walked: u32,
    /// Steps stood still with empty hands, for the idle routines; 0 when
    /// walking or holding anything.
    #[serde(default)]
    pub stood: u32,
    /// The crane, tractor, ship or tug they are on is the east berth's.
    #[serde(default)]
    pub east: bool,
    /// Which of its kind the forklift or reach stacker they drive is, the
    /// first 0.
    #[serde(default)]
    pub unit: u8,
}

impl Worker {
    pub fn at(pos: Vec2) -> Worker {
        Worker { pos, facing_left: false, hands: Hands::Empty, walked: 0, stood: 0, east: false, unit: 0 }
    }

    /// Within `reach` of a point.
    pub fn near(&self, point: Vec2, reach: f32) -> bool {
        self.pos.distance(point) <= reach
    }
}

/// Walks, unless the worker is wrapping a line, and keeps the worker on the
/// quay and within reach of whatever rope or hose they hold.
pub fn step(worker: &mut Worker, boat: Option<&Boat>, input: &Input, walk: Rect, tuning: &Tuning) {
    let busy = match (worker.hands, boat) {
        (Hands::Line { line }, Some(boat)) => {
            matches!(boat.lines[line].state, LineState::Wrapping { .. })
        }
        _ => false,
    };
    let way = vec2(input.axis_x(), input.axis_y());
    if matches!(worker.hands, Hands::Forklift | Hands::Crane | Hands::Tractor | Hands::Pilot | Hands::Tug | Hands::Stacker | Hands::Barge | Hands::Car { .. } | Hands::Launch | Hands::Shunter) {
        return;
    }
    if busy || (way.x == 0.0 && way.y == 0.0) {
        worker.walked = 0;
        if worker.hands == Hands::Empty {
            worker.stood = worker.stood.saturating_add(1);
        }
        return;
    }
    worker.stood = 0;
    if way.x != 0.0 {
        worker.facing_left = way.x < 0.0;
    }
    let pace = match worker.hands {
        Hands::Item { item } => item.pace(tuning),
        _ => 1.0,
    };
    worker.pos += way.normalized() * tuning.worker.speed * pace * DT;
    worker.walked += 1;

    // A leash: the line reaches only so far from the boat, the hose from the pump.
    let leash = match (worker.hands, boat) {
        (Hands::Line { line }, Some(boat)) => Some((boat.line_origin(line), tuning.lines.length)),
        (Hands::Nozzle, _) => Some((PUMP, tuning.fuel.hose)),
        _ => None,
    };
    if let Some((anchor, length)) = leash {
        let off = worker.pos - anchor;
        if off.length() > length {
            worker.pos = anchor + off.normalized() * length;
        }
    }
    worker.pos = clamp_to(worker.pos, walk);
}

/// A point held inside a rect.
pub fn clamp_to(point: Vec2, rect: Rect) -> Vec2 {
    vec2(point.x.clamp(rect.x, rect.right()), point.y.clamp(rect.y, rect.bottom()))
}
