//! Boats: each comes in on the day's schedule, waits at anchor while the berth
//! is taken, comes alongside, is worked, and leaves once its lines are cast
//! off. A boat kept at anchor too long gives up and goes elsewhere.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::{DayStats, Logged};
use crate::economy::{self, Ledger};
use crate::layout::{ANCHOR_GAP, ANCHORAGE, BERTH, BERTH_CLEAR, BOAT_IN, BOAT_OUT, LINE_FROM};
use crate::mastery::Mastery;
use crate::stores::Item;
use crate::{Event, Tuning, seconds};

/// Names a small boat might have, picked by the RNG.
pub const NAMES: [&str; 12] = [
    "Gull", "Kittiwake", "Molly B", "Tern", "Sea Pie", "Puffin", "Little Auk", "Merry Lass",
    "Curlew", "Dunlin", "Brown Jay", "Avocet",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// At anchor off the pier, or on its way there, until the berth is free.
    Waiting,
    /// On its way to the berth.
    Arriving,
    /// At the berth: lines, fuel, stores, then cast off.
    AtBerth,
    /// On its way out, worked or not: off the left edge from the berth, back
    /// north from the anchorage.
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
    /// The tide when it was made fast or last eased.
    pub tide_at: f32,
    /// Steps it has been taut, the tide having moved too far since.
    pub taut: u32,
    /// Doubled up against a storm (M39).
    #[serde(default)]
    pub doubled: bool,
}

impl Line {
    pub fn new() -> Line {
        Line { state: LineState::Aboard, clean: false, slips: 0, tide_at: 0.0, taut: 0, doubled: false }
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
    /// The way its bow points, a unit vector: west at the berth and at anchor.
    #[serde(default = "west")]
    pub dir: Vec2,
    /// Where it sails to when it leaves.
    #[serde(default = "out")]
    pub exit: Vec2,
    pub phase: Phase,
    pub lines: [Line; 2],
    /// Litres in the tank, and what a full tank holds.
    pub tank: f32,
    pub tank_full: f32,
    /// It asks for fuel this visit.
    pub wants_fuel: bool,
    /// Litres pumped into the tank here, and litres spilled.
    pub sold: f32,
    pub spilled: f32,
    /// The fuel job is done.
    pub fueled: bool,
    /// The pump is running into it this step.
    pub filling: bool,
    /// The stores it ordered, and those handed up so far.
    pub order: Vec<Item>,
    pub delivered: Vec<Item>,
    /// Times the wrong stores were offered.
    pub wrong_items: u32,
    /// Lines that parted on the tide.
    pub parted: u32,
    /// Steps spent waiting at anchor.
    pub waited: u32,
    /// It pays when it is gone; false for a boat that gave up.
    pub served: bool,
    /// Past closing, it stopped waiting for the fuel and stores still to come.
    pub settled: bool,
    /// The frame it reached the berth, and the frame its last line was cast off.
    pub berthed_at: u64,
    pub cast_off_at: u64,
    /// Crates of fish in its hold for the market, and those taken off (M37).
    #[serde(default)]
    pub catch: u32,
    #[serde(default)]
    pub landed: u32,
}

impl Boat {
    /// A boat coming in from offshore with a part-empty tank and an order.
    pub fn new(id: u32, rng: &mut Rng, tuning: &Tuning) -> Boat {
        let name = NAMES[rng.index(NAMES.len())].to_string();
        let tank = rng.range_f32(tuning.boat.tank_min, tuning.boat.tank_max);
        let wants_fuel = rng.chance(tuning.boat.fuel_chance);
        let mut order = Vec::new();
        if rng.chance(tuning.stores.chance) {
            order.push(Item::ALL[rng.index(Item::ALL.len())]);
            if rng.chance(tuning.stores.two_chance) {
                order.push(Item::ALL[rng.index(Item::ALL.len())]);
            }
            order.sort();
        }
        Boat {
            id,
            name,
            pos: BOAT_IN,
            dir: west(),
            exit: BOAT_OUT,
            phase: Phase::Arriving,
            lines: [Line::new(), Line::new()],
            tank,
            tank_full: tuning.boat.tank,
            wants_fuel,
            sold: 0.0,
            spilled: 0.0,
            fueled: false,
            filling: false,
            order,
            delivered: Vec::new(),
            wrong_items: 0,
            parted: 0,
            waited: 0,
            served: true,
            settled: false,
            berthed_at: 0,
            cast_off_at: 0,
            catch: 0,
            landed: 0,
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
        self.wants_fuel && !self.fueled
    }

    /// It ordered `item` and has not been handed as many as it ordered.
    pub fn still_wants(&self, item: Item) -> bool {
        let ordered = self.order.iter().filter(|i| **i == item).count();
        let got = self.delivered.iter().filter(|i| **i == item).count();
        got < ordered
    }

    /// The stores still to hand up, in order.
    pub fn stores_left(&self) -> Vec<Item> {
        let mut left = self.order.clone();
        for item in &self.delivered {
            if let Some(at) = left.iter().position(|i| i == item) {
                left.remove(at);
            }
        }
        left
    }

    /// Every job is done and it can be cast off.
    pub fn ready_to_go(&self) -> bool {
        self.phase == Phase::AtBerth
            && (self.settled || (!self.needs_fuel() && self.stores_left().is_empty() && crate::market::left(self) == 0))
            && !self.filling
    }
}

/// The boat at the berth, being worked, if any.
pub fn at_berth(boats: &[Boat]) -> Option<usize> {
    boats.iter().position(|b| b.phase == Phase::AtBerth)
}

/// No boat is at the berth or on its way in, and the last one out is clear.
pub fn berth_free(boats: &[Boat]) -> bool {
    !boats.iter().any(|b| match b.phase {
        Phase::Arriving | Phase::AtBerth => true,
        Phase::Departing => b.served && b.pos.distance(BERTH) < BERTH_CLEAR,
        Phase::Waiting => false,
    })
}

/// A boat on the schedule comes in: to the berth if it is free, or to anchor.
pub fn arrive(boats: &mut Vec<Boat>, ids: &mut Ids, rng: &mut Rng, tuning: &Tuning, events: &mut Vec<Event>) {
    let mut boat = Boat::new(ids.next_id(), rng, tuning);
    boat.dir = vec2(0.0, 1.0);
    let queue = boats.iter().any(|b| b.phase == Phase::Waiting);
    if berth_free(boats) && !queue {
        events.push(Event::BoatArriving { boat: boat.id });
    } else {
        boat.phase = Phase::Waiting;
        events.push(Event::BoatWaiting { boat: boat.id });
    }
    boats.push(boat);
}

fn west() -> Vec2 {
    vec2(-1.0, 0.0)
}

fn out() -> Vec2 {
    BOAT_OUT
}

/// How fast a boat goes `gap` short of where it stops: slowing near it, as a
/// boat coming alongside does.
fn easing(gap: f32, top: f32) -> f32 {
    (gap * 1.5).clamp(6.0, top) * DT
}

/// Moves a boat `step` along a smooth curve from where it is, the way its bow
/// points, to `target`, where its bow will point `end`, and turns it along the
/// curve. The curve is drawn again from wherever the boat is each step, so a
/// target that moves, as a slot at anchor does, is simply followed. True once
/// it is there.
pub fn sail(pos: &mut Vec2, dir: &mut Vec2, target: Vec2, end: Vec2, step: f32) -> bool {
    let gap = pos.distance(target);
    if gap <= step.max(0.01) {
        *pos = target;
        *dir = end;
        return true;
    }
    // A cubic from here to there, leaving along the bow and arriving along
    // `end`; its speed at the start is `gap`, so `step / gap` is a step on.
    let reach = gap / 3.0;
    let (p0, p3) = (*pos, target);
    let p1 = p0 + *dir * reach;
    let p2 = p3 - end * reach;
    let t = step / gap;
    let u = 1.0 - t;
    *pos = p0 * (u * u * u) + p1 * (3.0 * u * u * t) + p2 * (3.0 * u * t * t) + p3 * (t * t * t);
    let along = (p1 - p0) * (3.0 * u * u) + (p2 - p1) * (6.0 * u * t) + (p3 - p2) * (3.0 * t * t);
    if along.length() > 1e-3 {
        *dir = along.normalized();
    }
    false
}

/// The way a boat leaving for `exit` ends up pointing: north back out past
/// the anchorage, else west.
fn exit_dir(exit: Vec2) -> Vec2 {
    if exit.y < 0.0 { vec2(0.0, -1.0) } else { west() }
}

/// Every boat's own motion, the queue at anchor, giving up, and paying as a
/// worked boat leaves. `closing` once the day is over: no boat waits then.
#[allow(clippy::too_many_arguments)]
pub fn step(
    boats: &mut Vec<Boat>,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    frame: u64,
    closing: bool,
    overtime: bool,
    hold: bool,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let top = tuning.boat.speed;
    let mut slot = 0.0;
    for b in boats.iter_mut() {
        match b.phase {
            Phase::Waiting => {
                let spot = vec2(ANCHORAGE.x + slot * ANCHOR_GAP, ANCHORAGE.y);
                slot += 1.0;
                let step = easing(b.pos.distance(spot), top);
                sail(&mut b.pos, &mut b.dir, spot, west(), step);
                // Nobody minds waiting out a storm.
                if !hold {
                    b.waited += 1;
                }
                if closing || b.waited > seconds(tuning.day.patience) {
                    give_up(b, stats, events);
                }
            }
            Phase::Arriving => {
                let step = easing(b.pos.distance(BERTH), top);
                if sail(&mut b.pos, &mut b.dir, BERTH, west(), step) {
                    b.phase = Phase::AtBerth;
                    b.berthed_at = frame;
                    events.push(Event::BoatBerthed { boat: b.id });
                }
            }
            Phase::AtBerth => {
                // A boat nobody has started on by closing time goes elsewhere.
                if closing && b.lines.iter().all(|line| line.state == LineState::Aboard) {
                    give_up(b, stats, events);
                }
                // Well past closing, a moored boat takes what it has had and
                // waits only to be cast off.
                if overtime && b.moored() && !b.filling {
                    b.settled = true;
                }
            }
            Phase::Departing => {
                let out = b.pos.distance(BERTH);
                let step = (6.0 + out * 1.5).min(top) * DT;
                sail(&mut b.pos, &mut b.dir, b.exit, exit_dir(b.exit), step);
            }
        }
    }

    let mut i = 0;
    while i < boats.len() {
        if boats[i].phase == Phase::Departing && boats[i].pos == boats[i].exit {
            let gone = boats.remove(i);
            let paid = gone.served.then(|| economy::bill(&gone, tuning).total);
            stats.log.push(Logged { name: gone.name.clone(), coaster: false, feeder: false, paid });
            if gone.served {
                let bill = economy::bill(&gone, tuning);
                events.push(Event::Paid { boat: gone.id, amount: bill.total });
                stats.served += 1;
                stats.earned += bill.total;
                stats.spilled += gone.spilled.round() as u32;
                stats.parted += gone.parted;
                mastery.credit_visit(&bill, tuning, events);
                ledger.pay(bill);
            }
        } else {
            i += 1;
        }
    }

    if !hold
        && berth_free(boats)
        && let Some(next) = boats.iter_mut().find(|b| b.phase == Phase::Waiting)
    {
        next.phase = Phase::Arriving;
        events.push(Event::BoatArriving { boat: next.id });
    }
}

fn give_up(b: &mut Boat, stats: &mut DayStats, events: &mut Vec<Event>) {
    // From the anchorage it turns back out to sea, north the way it came.
    if b.phase == Phase::Waiting {
        b.exit = vec2(b.pos.x + 40.0, BOAT_IN.y);
    }
    b.phase = Phase::Departing;
    b.served = false;
    stats.lost += 1;
    events.push(Event::GaveUp { boat: b.id });
}

/// Moves a boat waiting at anchor to the head of the queue, so it comes in
/// next. False if it is not waiting or is first already.
pub fn call_in(boats: &mut Vec<Boat>, id: u32) -> bool {
    let Some(first) = boats.iter().position(|b| b.phase == Phase::Waiting) else { return false };
    let Some(k) = boats.iter().position(|b| b.id == id && b.phase == Phase::Waiting) else { return false };
    if k == first {
        return false;
    }
    let boat = boats.remove(k);
    boats.insert(first, boat);
    true
}
