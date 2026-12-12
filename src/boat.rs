//! The boat: it comes in to the berth, waits there while it is worked, and
//! leaves once its lines are cast off. One boat at a time in M1.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::economy::{self, Ledger};
use crate::layout::{BERTH, LINE_FROM, OFFSHORE_X};
use crate::{Event, Tuning, seconds};

/// Names a small boat might have, picked by the RNG.
pub const NAMES: [&str; 8] = [
    "Gull", "Kittiwake", "Molly B", "Tern", "Sea Pie", "Puffin", "Little Auk", "Merry Lass",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// On its way in from the right.
    Arriving,
    /// At the berth: lines, fuel, then cast off.
    AtBerth,
    /// Lines cast off, on its way out to the right.
    Departing,
}

/// One mooring line, bow (0) or stern (1).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum LineState {
    /// Coiled on deck, the crew waiting for someone on the quay.
    Aboard,
    /// In the air toward `to`, landing in `left` steps.
    Thrown { to: Vec2, left: u32 },
    /// Lying on the quay where it landed or was dropped.
    OnQuay { at: Vec2 },
    /// In the worker's hands.
    Carried,
    /// Its eye on the bollard, being wrapped since frame `since`.
    Wrapping { since: u64, wraps: u32 },
    /// Made fast on its bollard.
    Fast,
    /// Cast off and hauled back aboard.
    Released,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Line {
    pub state: LineState,
    /// Caught out of the air, not picked up off the quay.
    pub clean: bool,
    /// Wraps pressed outside the meter's band.
    pub slips: u32,
}

impl Line {
    pub fn new() -> Line {
        Line { state: LineState::Aboard, clean: false, slips: 0 }
    }
}

impl Default for Line {
    fn default() -> Self {
        Line::new()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Boat {
    pub id: u32,
    pub name: String,
    /// Its middle.
    pub pos: Vec2,
    pub phase: Phase,
    pub lines: [Line; 2],
    /// Litres in the tank, and what a full tank holds.
    pub tank: f32,
    pub tank_full: f32,
    /// Litres pumped into the tank here, and litres spilled.
    pub sold: f32,
    pub spilled: f32,
    /// The fuel job is done.
    pub fueled: bool,
    /// The pump is running into it this step.
    pub filling: bool,
    /// The frame it reached the berth, and the frame its last line was cast off.
    pub berthed_at: u64,
    pub cast_off_at: u64,
}

impl Boat {
    /// A boat coming in from offshore with a part-empty tank.
    pub fn arriving(id: u32, rng: &mut Rng, tuning: &Tuning) -> Boat {
        let name = NAMES[rng.index(NAMES.len())].to_string();
        let tank = rng.range_f32(tuning.boat.tank_min, tuning.boat.tank_max);
        Boat {
            id,
            name,
            pos: vec2(OFFSHORE_X, BERTH.y),
            phase: Phase::Arriving,
            lines: [Line::new(), Line::new()],
            tank,
            tank_full: tuning.boat.tank,
            sold: 0.0,
            spilled: 0.0,
            fueled: false,
            filling: false,
            berthed_at: 0,
            cast_off_at: 0,
        }
    }

    /// Where line `i` leaves the boat.
    pub fn line_origin(&self, i: usize) -> Vec2 {
        self.pos + LINE_FROM[i]
    }

    /// Both lines are fast.
    pub fn moored(&self) -> bool {
        self.phase == Phase::AtBerth && self.lines.iter().all(|line| line.state == LineState::Fast)
    }

    /// It still wants fuel.
    pub fn needs_fuel(&self) -> bool {
        !self.fueled
    }

    /// Every job is done and it can be cast off.
    pub fn ready_to_go(&self) -> bool {
        self.phase == Phase::AtBerth && self.fueled && !self.filling
    }
}

/// The boat's own motion, and the next boat. Pays when a boat is gone.
#[allow(clippy::too_many_arguments)]
pub fn step(
    boat: &mut Option<Boat>,
    next_in: &mut u32,
    ids: &mut Ids,
    rng: &mut Rng,
    ledger: &mut Ledger,
    frame: u64,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    match boat {
        None => {
            if *next_in > 0 {
                *next_in -= 1;
            }
            if *next_in == 0 {
                let new = Boat::arriving(ids.next_id(), rng, tuning);
                events.push(Event::BoatArriving { boat: new.id });
                *boat = Some(new);
            }
        }
        Some(b) => match b.phase {
            Phase::Arriving => {
                let gap = b.pos.x - BERTH.x;
                // Slows to a crawl near the berth, as a boat coming alongside does.
                let speed = (gap * 1.5).clamp(6.0, tuning.boat.speed);
                let step = speed * DT;
                if gap <= step {
                    b.pos.x = BERTH.x;
                    b.phase = Phase::AtBerth;
                    b.berthed_at = frame;
                    events.push(Event::BoatBerthed { boat: b.id });
                } else {
                    b.pos.x -= step;
                }
            }
            Phase::AtBerth => {}
            Phase::Departing => {
                let out = b.pos.x - BERTH.x;
                let speed = (6.0 + out * 1.5).min(tuning.boat.speed);
                b.pos.x += speed * DT;
                if b.pos.x >= OFFSHORE_X {
                    let bill = economy::bill(b, tuning);
                    events.push(Event::Paid { boat: b.id, amount: bill.total });
                    ledger.pay(bill);
                    *boat = None;
                    *next_in = seconds(tuning.boat.next_after);
                }
            }
        },
    }
}
