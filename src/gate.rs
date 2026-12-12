//! The truck gate, built south of the container yard. Once it is open, boxes
//! no longer leave the yard by themselves: trucks come through the gate, pull
//! into a bay and wait, and the reach stacker lifts a box off the yard and
//! sets it on the truck. Each box loaded pays the gate fee. A truck nobody
//! loads gives up and leaves empty, and the yard fills.
//!
//! The reach stacker drives like the tractor: the arrows push it, it rolls on
//! when let go, and it has to be nearly stopped to lift or set down.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::layout::gate::{BAY_Y, BAYS, DRIVE, ENTRY_X, ROAD_Y, STACKER_HOME};
use crate::layout::terminal::{SLOTS, slot};
use crate::mastery::{Job, Mastery};
use crate::terminal::{Boxed, Spot, Terminal};
use crate::worker::{Hands, Worker};
use crate::{Event, Ids, Tuning, seconds};

/// Where a truck is in its visit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Coming along the road to its bay.
    In,
    /// Standing in its bay, waiting for a box.
    Parked,
    /// Going back out through the gate.
    Out,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Truck {
    pub id: u32,
    /// Which of `BAYS` it is for.
    pub bay: usize,
    /// The middle of its trailer.
    pub pos: Vec2,
    pub phase: Phase,
    /// The clock it parked.
    pub since: u32,
    /// The box it carries away, if loaded.
    pub cargo: Option<Boxed>,
}

impl Truck {
    /// Where it stands in its bay.
    pub fn parked_at(&self) -> Vec2 {
        vec2(BAYS[self.bay], BAY_Y)
    }

    /// Parked with nothing on.
    pub fn waiting(&self) -> bool {
        self.phase == Phase::Parked && self.cargo.is_none()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stacker {
    /// Its middle.
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing_left: bool,
}

impl Default for Stacker {
    fn default() -> Self {
        Stacker { pos: STACKER_HOME, vel: Vec2::ZERO, facing_left: true }
    }
}

impl Stacker {
    /// Where a box on its arms is drawn: held up in front of the cab.
    pub fn load_at(&self) -> Vec2 {
        self.pos + vec2(0.0, -6.0)
    }

    pub fn speed(&self) -> f32 {
        self.vel.length()
    }
}

/// Boxes in the yard a truck could take now: not held by customs.
pub fn loadable(terminal: &Terminal) -> usize {
    terminal
        .boxes
        .iter()
        .filter(|b| (matches!(b.spot, Spot::Yard { .. }) && !b.held()) || b.spot == Spot::Stacker)
        .count()
}

/// The first bay no truck is using.
fn free_bay(terminal: &Terminal) -> Option<usize> {
    (0..BAYS.len()).find(|&b| !terminal.trucks.iter().any(|t| t.bay == b && t.phase != Phase::Out))
}

/// Moves `from` toward `to` by at most `step`, along x first, then y.
fn drive_to(from: Vec2, to: Vec2, step: f32) -> Vec2 {
    if (from.x - to.x).abs() > 0.01 {
        let dx = (to.x - from.x).clamp(-step, step);
        vec2(from.x + dx, from.y)
    } else {
        let dy = (to.y - from.y).clamp(-step, step);
        vec2(to.x, from.y + dy)
    }
}

/// Sends trucks in while there are boxes for them, brings them to their bays,
/// and sends them out loaded, or empty once they have waited long enough.
pub fn step(terminal: &mut Terminal, clock: u32, ids: &mut Ids, overtime: bool, tuning: &Tuning, events: &mut Vec<Event>) {
    let g = &tuning.gate;
    let wanting = terminal.trucks.iter().filter(|t| t.phase != Phase::Out && t.cargo.is_none()).count();
    if !overtime
        && clock >= terminal.next_truck
        && loadable(terminal) > wanting
        && let Some(bay) = free_bay(terminal)
    {
        let id = ids.next_id();
        terminal.trucks.push(Truck { id, bay, pos: vec2(ENTRY_X, ROAD_Y), phase: Phase::In, since: clock, cargo: None });
        terminal.next_truck = clock + seconds(g.truck_gap);
        events.push(Event::TruckArriving { truck: id });
    }
    let step = g.truck_speed * DT;
    let patience = seconds(g.patience);
    for truck in terminal.trucks.iter_mut() {
        match truck.phase {
            Phase::In => {
                truck.pos = drive_to(truck.pos, truck.parked_at(), step);
                if truck.pos == truck.parked_at() {
                    truck.phase = Phase::Parked;
                    truck.since = clock;
                }
            }
            Phase::Parked => {
                if truck.cargo.is_some() || clock.saturating_sub(truck.since) >= patience {
                    truck.phase = Phase::Out;
                }
            }
            Phase::Out => {
                let target = if truck.pos.y < ROAD_Y - 0.01 {
                    vec2(truck.pos.x, ROAD_Y)
                } else {
                    vec2(ENTRY_X, ROAD_Y)
                };
                truck.pos = drive_to(truck.pos, target, step);
            }
        }
    }
    terminal.trucks.retain(|t| {
        let gone = t.phase == Phase::Out && t.pos.x <= ENTRY_X;
        if gone {
            events.push(Event::TruckLeft { truck: t.id, empty: t.cargo.is_none() });
        }
        !gone
    });
}

/// Driving the reach stacker: arrows push it, Z lifts a box from the yard or
/// sets the one on its arms on a waiting truck or back in its row, X climbs
/// off when it is nearly stopped.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    driver: &mut Worker,
    terminal: &mut Terminal,
    input: &Input,
    newly: Input,
    clock: u32,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let t = &tuning.stacker;
    let stacker = &mut terminal.stacker;
    let push = vec2(input.axis_x(), input.axis_y());
    if push.x != 0.0 || push.y != 0.0 {
        stacker.vel += push.normalized() * t.accel * DT;
    }
    stacker.vel *= (1.0 - t.drag * DT).max(0.0);
    if stacker.vel.length() > t.top {
        stacker.vel = stacker.vel.normalized() * t.top;
    }
    if stacker.vel.length() < 0.5 && push.x == 0.0 && push.y == 0.0 {
        stacker.vel = Vec2::ZERO;
    }
    if stacker.vel.x.abs() > 1.0 {
        stacker.facing_left = stacker.vel.x < 0.0;
    }
    let next = stacker.pos + stacker.vel * DT;
    let clamped = vec2(next.x.clamp(DRIVE.x, DRIVE.right()), next.y.clamp(DRIVE.y, DRIVE.bottom()));
    if clamped.x != next.x {
        stacker.vel.x = 0.0;
    }
    if clamped.y != next.y {
        stacker.vel.y = 0.0;
    }
    stacker.pos = clamped;
    driver.pos = stacker.pos;
    driver.facing_left = stacker.facing_left;
    driver.walked = u32::from(stacker.speed() > 1.0);

    let slow = stacker.speed() <= t.slow;
    if newly.a && slow {
        handle(terminal, clock, ledger, mastery, stats, tuning, events);
    }
    if newly.b && slow {
        driver.hands = Hands::Empty;
        driver.walked = 0;
        events.push(Event::Dismounted);
    }
}

/// Z on the stacker, nearly stopped: lift the nearest yard box in reach, or
/// set the one held on a waiting truck in reach, or back in a free slot of
/// its row.
pub fn handle(
    terminal: &mut Terminal,
    clock: u32,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let reach = tuning.stacker.reach;
    let at = terminal.stacker.load_at();
    match terminal.on_stacker() {
        None => {
            let pick = terminal
                .boxes
                .iter()
                .enumerate()
                .filter_map(|(k, b)| match b.spot {
                    Spot::Yard { row, slot: s, .. } if !b.held() => Some((k, slot(row, s).distance(at))),
                    _ => None,
                })
                .filter(|&(_, d)| d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((k, _)) = pick {
                let container = &mut terminal.boxes[k];
                container.spot = Spot::Stacker;
                container.plugged = false;
                events.push(Event::BoxLifted { container: container.id });
            }
        }
        Some(k) => {
            let truck = terminal
                .trucks
                .iter()
                .position(|t| t.waiting() && t.parked_at().distance(at) <= reach + 4.0);
            if let Some(n) = truck {
                let container = terminal.boxes.remove(k);
                let truck = &mut terminal.trucks[n];
                truck.cargo = Some(container);
                let quick = clock.saturating_sub(truck.since) <= seconds(tuning.gate.quick);
                let mut pay = tuning.gate.fee;
                if container.damaged {
                    pay -= tuning.crane.damage_cost / 2;
                } else if quick {
                    mastery.credit(Job::Stacker, 1, tuning, events);
                }
                ledger.money += pay;
                stats.earned += pay;
                stats.trucked += 1;
                events.push(Event::TruckLoaded { truck: truck.id, container: container.id, quick });
                return;
            }
            let row = terminal.boxes[k].row;
            let here = (0..2)
                .flat_map(|r| (0..SLOTS).map(move |s| (r, s)))
                .find(|&(r, s)| slot(r, s).distance(at) <= reach && !terminal.slot_taken(r, s));
            match here {
                Some((r, s)) if r == row => {
                    terminal.boxes[k].spot = Spot::Yard { row, slot: s, left: 0 };
                    events.push(Event::BoxStacked { container: terminal.boxes[k].id, row, slot: s });
                }
                Some(_) => events.push(Event::WrongRow { row }),
                None => {}
            }
        }
    }
}

/// Climbs onto the stacker from beside it: an empty-handed worker, nobody
/// else on it, the gate open.
pub fn mount(
    worker: &mut Worker,
    terminal: &Terminal,
    taken: bool,
    newly_a: bool,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    if !newly_a || !terminal.gate || taken || worker.hands != Hands::Empty {
        return false;
    }
    if worker.near(terminal.stacker.pos, tuning.stacker.mount_reach) {
        worker.hands = Hands::Stacker;
        worker.pos = terminal.stacker.pos;
        events.push(Event::Mounted);
        return true;
    }
    false
}
