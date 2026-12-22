//! The truck gate, built south of the container yard. Once it is open, boxes
//! no longer leave the yard by themselves: trucks come through the gate, pull
//! into a bay and wait, and the reach stacker lifts a box off the yard and
//! sets it on the truck. Each box loaded pays the gate fee. A truck nobody
//! loads gives up and leaves empty, and the yard fills.
//!
//! The reach stacker drives like the tractor: the arrows push it, it rolls on
//! when let go, and it has to be nearly stopped to lift or set down.
//!
//! With the railhead built too, some boxes are marked for rail. A train
//! calls at the berth's siding below the road a few times a day and stands
//! a while; the stacker sets rail boxes on its wagons, and the train pays
//! for each one as it leaves. A rail box will not go on a truck, nor a road
//! box on a wagon.

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::layout::gate::{
    BAY_Y, BAYS, DRIVE, ENTRY_X, FIRST_WAGON, MORE_HOMES, RAIL_DRIVE_BOTTOM, ROAD_Y, STACKER_HOME, TRACKS, TRAIN_STOP, WAGON_PITCH,
    WAGONS,
};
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
    /// Its pass, once the gate checks are built (M33).
    #[serde(default)]
    pub pass: Option<crate::checks::Pass>,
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

/// Where reach stacker `unit` is parked each morning.
pub fn home_of(unit: u8) -> Vec2 {
    match unit {
        0 => STACKER_HOME,
        n => MORE_HOMES[usize::from(n - 1).min(MORE_HOMES.len() - 1)],
    }
}

/// `n` reach stackers, each where it is parked.
pub fn parked(n: u8) -> Vec<Stacker> {
    (0..n).map(|unit| Stacker { pos: home_of(unit), facing_left: home_of(unit).x > DRIVE.x, ..Stacker::default() }).collect()
}

/// The one a berth has until more are bought.
pub fn one_stacker() -> Vec<Stacker> {
    parked(1)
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

/// Where a train is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrainPhase {
    /// Running in along the siding.
    Coming,
    /// Standing at the siding for its boxes.
    Standing,
    /// A yard's cut, its time up: the mainline engine backing on from the
    /// east to take it (M41).
    Fetching,
    /// Running out east.
    Leaving,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Train {
    pub id: u32,
    /// Its engine's front, along the berth's track.
    pub x: f32,
    pub phase: TrainPhase,
    /// The clock it stopped.
    pub since: u32,
    /// What each wagon carries, the first behind the engine first.
    pub wagons: Vec<Option<Boxed>>,
    /// What each wagon is, when the yard made it up (M41): only flats
    /// carry boxes. Empty for a train that ran in, all flats.
    #[serde(default)]
    pub kinds: Vec<crate::shunt::Kind>,
    /// Set at the mark by the yard, its engine not yet on: it comes from
    /// etch px east once the cut's time is up.
    #[serde(default)]
    pub cut: bool,
    #[serde(default)]
    pub fetch: f32,
}

impl Train {
    /// The middle of wagon `k`'s deck, on `track`.
    pub fn wagon_at(&self, k: usize, track: usize) -> Vec2 {
        vec2(self.x - FIRST_WAGON - k as f32 * WAGON_PITCH, TRACKS[track.min(1)] - 4.0)
    }

    /// The empty wagons, while it stands.
    pub fn room(&self) -> impl Iterator<Item = usize> + '_ {
        let standing = self.phase == TrainPhase::Standing;
        (0..self.wagons.len()).filter(move |&k| standing && self.wagons[k].is_none() && self.flat(k))
    }

    /// Whether wagon k is a flat, to carry a box.
    pub fn flat(&self, k: usize) -> bool {
        self.kinds.get(k).is_none_or(|kind| *kind == crate::shunt::Kind::Flat)
    }

    /// Every flat loaded.
    pub fn full(&self) -> bool {
        (0..self.wagons.len()).all(|k| self.wagons[k].is_some() || !self.flat(k))
    }

    /// Where its engine's front is, if it has one in sight: none on a cut
    /// till its engine backs on.
    pub fn engine_x(&self) -> Option<f32> {
        match self.phase {
            _ if !self.cut => Some(self.x),
            TrainPhase::Fetching | TrainPhase::Leaving => Some(self.x + self.fetch),
            _ => None,
        }
    }
}

/// Where the stacker may drive: down to the siding once the railhead is
/// built.
pub fn drive_rect(terminal: &Terminal) -> Rect {
    if terminal.rail { Rect::new(DRIVE.x, DRIVE.y, DRIVE.w, RAIL_DRIVE_BOTTOM - DRIVE.y) } else { DRIVE }
}

/// A box in the yard someone could take now, not held by customs.
fn in_yard(b: &Boxed) -> bool {
    matches!(b.spot, Spot::Yard { .. }) && !b.held() && !b.burning
}

/// Boxes in the yard, or on the stacker, a truck could take now.
pub fn loadable(terminal: &Terminal) -> usize {
    terminal.boxes.iter().filter(|b| !b.rail && (in_yard(b) || matches!(b.spot, Spot::Stacker { .. }))).count()
}

/// Rail boxes in the yard, or on a stacker, for the train.
pub fn for_rail(terminal: &Terminal) -> usize {
    terminal.boxes.iter().filter(|b| b.rail && (in_yard(b) || matches!(b.spot, Spot::Stacker { .. }))).count()
}

/// The train standing with an empty wagon, if one is.
pub fn train_room(terminal: &Terminal) -> bool {
    terminal.train.as_ref().is_some_and(|train| train.room().next().is_some())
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
#[allow(clippy::too_many_arguments)]
pub fn step(
    terminal: &mut Terminal,
    clock: u32,
    ids: &mut Ids,
    overtime: bool,
    ledger: &mut Ledger,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    if terminal.rail {
        rail(terminal, clock, ids, overtime, ledger, stats, tuning, events);
    }
    let g = &tuning.gate;
    let wanting = terminal.trucks.iter().filter(|t| t.phase != Phase::Out && t.cargo.is_none()).count();
    if !overtime
        && clock >= terminal.next_truck
        && loadable(terminal) > wanting
        && let Some(bay) = free_bay(terminal)
    {
        let id = ids.next_id();
        let pass = terminal.checks.then(|| crate::checks::issue(id, clock, tuning));
        terminal.trucks.push(Truck { id, bay, pos: vec2(ENTRY_X, ROAD_Y), phase: Phase::In, since: clock, cargo: None, pass });
        terminal.next_truck = clock + seconds(g.truck_gap);
        events.push(Event::TruckArriving { truck: id });
    }
    let step = g.truck_speed * DT;
    let patience = seconds(g.patience);
    let targets = crate::checks::targets(terminal);
    for (truck, target) in terminal.trucks.iter_mut().zip(targets) {
        match truck.phase {
            Phase::In => {
                truck.pos = drive_to(truck.pos, target, step);
                if let Some(pass) = truck.pass.as_mut().filter(|p| !p.checked) {
                    // At the front of the queue, it waits for its check, and
                    // gives up after a while.
                    if truck.pos == crate::checks::hold(0) {
                        let since = *pass.held_since.get_or_insert(clock);
                        if clock.saturating_sub(since) >= patience {
                            truck.phase = Phase::Out;
                        }
                    }
                } else if truck.pos == truck.parked_at() {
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
            crate::checks::stolen(t, ledger, stats, tuning, events);
            events.push(Event::TruckLeft { truck: t.id, empty: t.cargo.is_none() });
        }
        !gone
    });
}

/// The train: due at set times, runs in to stand at the siding, and runs
/// out once its time is up or its wagons are full, paid for what it carries.
#[allow(clippy::too_many_arguments)]
fn rail(
    terminal: &mut Terminal,
    clock: u32,
    ids: &mut Ids,
    overtime: bool,
    ledger: &mut Ledger,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let r = &tuning.rail;
    if terminal.next_train == 0 {
        let at = r.first_at + r.east_later * terminal.track as f32;
        terminal.next_train = seconds(tuning.day.seconds * at).max(1);
    }
    // With the yard open, rakes come to the yard at these times instead
    // and its cuts are the trains (shunt).
    if terminal.train.is_none() && !terminal.yard && !overtime && clock >= terminal.next_train {
        let id = ids.next_id();
        terminal.train = Some(Train {
            id,
            x: -40.0,
            phase: TrainPhase::Coming,
            since: clock,
            wagons: vec![None; if terminal.long_trains { tuning.upgrade.long_wagons } else { WAGONS }],
            kinds: Vec::new(),
            cut: false,
            fetch: 0.0,
        });
        events.push(Event::TrainArriving { train: id });
    }
    let Some(train) = terminal.train.as_mut() else {
        return;
    };
    let step = r.speed * DT;
    match train.phase {
        TrainPhase::Coming => {
            // It slows the last stretch in, to stop at its mark.
            let left = TRAIN_STOP - train.x;
            train.x += step.min(left).min((left * 2.0 * DT).max(8.0 * DT));
            if TRAIN_STOP - train.x < 0.05 {
                train.x = TRAIN_STOP;
                train.phase = TrainPhase::Standing;
                train.since = clock;
            }
        }
        TrainPhase::Standing => {
            // A yard's cut stands longer: its engine has to come for it.
            let dwell = if train.cut { tuning.shunt.dwell } else { r.dwell };
            if train.full() || clock.saturating_sub(train.since) >= seconds(dwell) {
                // A cut waits for its engine; a train that ran in goes.
                train.phase = if train.cut { TrainPhase::Fetching } else { TrainPhase::Leaving };
                let boxes = train.wagons.iter().flatten().count() as u32;
                let paid = r.fee * i64::from(boxes)
                    - train.wagons.iter().flatten().filter(|b| b.damaged).count() as i64 * tuning.crane.damage_cost / 2;
                ledger.money += paid;
                stats.earned += paid;
                stats.railed += boxes;
                events.push(Event::TrainLeft { train: train.id, boxes, paid });
            }
        }
        TrainPhase::Fetching => {
            train.fetch = (train.fetch - step).max(0.0);
            if train.fetch <= 0.0 {
                train.phase = TrainPhase::Leaving;
            }
        }
        TrainPhase::Leaving => {
            train.x += step;
            let longer = train.wagons.len().saturating_sub(WAGONS) as f32 * WAGON_PITCH;
            if train.x > TRAIN_STOP + 500.0 + longer {
                terminal.train = None;
                // With the yard, the next rake is made up sooner (M41).
                let gap = if terminal.yard { tuning.shunt.gap } else { r.gap };
                terminal.next_train = clock + seconds(gap);
            }
        }
    }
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
    let unit = driver.unit;
    let drive = drive_rect(terminal);
    let Some(stacker) = terminal.stackers.get_mut(usize::from(unit)) else {
        driver.hands = Hands::Empty;
        driver.unit = 0;
        return;
    };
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
    let clamped = vec2(next.x.clamp(drive.x, drive.right()), next.y.clamp(drive.y, drive.bottom()));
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
        handle(terminal, unit, clock, ledger, mastery, stats, tuning, events);
    }
    if newly.b && slow {
        driver.hands = Hands::Empty;
        driver.unit = 0;
        driver.walked = 0;
        events.push(Event::Dismounted { at: Place::NONE });
    }
}

/// Z on stacker `unit`, nearly stopped: lift the nearest yard box in reach, or
/// set the one held on a waiting truck in reach, or back in a free slot of
/// its row.
#[allow(clippy::too_many_arguments)]
pub fn handle(
    terminal: &mut Terminal,
    unit: u8,
    clock: u32,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let reach = tuning.stacker.reach;
    let at = terminal.stackers[usize::from(unit)].load_at();
    match terminal.on_stacker(unit) {
        None => {
            let pick = terminal
                .boxes
                .iter()
                .enumerate()
                .filter_map(|(k, b)| match b.spot {
                    Spot::Yard { row, slot: s, .. } if !b.held() && !b.burning => Some((k, slot(row, s).distance(at))),
                    _ => None,
                })
                .filter(|&(_, d)| d <= reach)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((k, _)) = pick {
                let container = &mut terminal.boxes[k];
                container.spot = Spot::Stacker { unit };
                container.plugged = false;
                events.push(Event::BoxLifted { container: container.id, at: Place::NONE });
            }
        }
        Some(k) => {
            let truck = terminal
                .trucks
                .iter()
                .position(|t| t.waiting() && t.parked_at().distance(at) <= reach + 4.0);
            let track = terminal.track;
            let wagon = terminal
                .train
                .as_ref()
                .and_then(|train| train.room().find(|&w| train.wagon_at(w, track).distance(at) <= reach + 4.0));
            let rail = terminal.boxes[k].rail;
            if (rail && truck.is_some()) || (!rail && wagon.is_some()) {
                events.push(Event::WrongWay { container: terminal.boxes[k].id, at: Place::NONE });
                return;
            }
            if let (Some(w), Some(train)) = (wagon, terminal.train.as_mut()) {
                let container = terminal.boxes.remove(k);
                let id = container.id;
                if !container.damaged {
                    mastery.credit(Job::Stacker, 1, tuning, events);
                }
                train.wagons[w] = Some(container);
                events.push(Event::WagonLoaded { train: train.id, container: id, at: Place::NONE });
                return;
            }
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
                events.push(Event::TruckLoaded { truck: truck.id, container: container.id, quick, at: Place::NONE });
                return;
            }
            let row = terminal.boxes[k].row;
            let here = (0..2)
                .flat_map(|r| (0..SLOTS).map(move |s| (r, s)))
                .find(|&(r, s)| slot(r, s).distance(at) <= reach && !terminal.slot_taken(r, s));
            match here {
                Some((r, s)) if r == row => {
                    terminal.boxes[k].spot = Spot::Yard { row, slot: s, left: 0 };
                    events.push(Event::BoxStacked { container: terminal.boxes[k].id, row, slot: s, at: Place::NONE });
                }
                Some(_) => events.push(Event::WrongRow { row, at: Place::NONE }),
                None => {}
            }
        }
    }
}

/// Climbs onto the nearest stacker from beside it: an empty-handed worker,
/// nobody else on it (`taken` says which have drivers), the gate open.
pub fn mount(
    worker: &mut Worker,
    terminal: &Terminal,
    taken: &[u8],
    newly_a: bool,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    if !newly_a || !terminal.gate || worker.hands != Hands::Empty {
        return false;
    }
    let Some((unit, stacker)) = free_near(terminal, taken, worker.pos) else {
        return false;
    };
    if worker.near(stacker.pos, tuning.stacker.mount_reach) {
        worker.hands = Hands::Stacker;
        worker.unit = unit;
        worker.pos = stacker.pos;
        events.push(Event::Mounted { at: Place::NONE });
        return true;
    }
    false
}

/// The stacker nearest `at` with no driver, of those not in `taken`.
pub fn free_near<'a>(terminal: &'a Terminal, taken: &[u8], at: Vec2) -> Option<(u8, &'a Stacker)> {
    terminal
        .stackers
        .iter()
        .enumerate()
        .map(|(unit, s)| (unit as u8, s))
        .filter(|(unit, _)| !taken.contains(unit))
        .min_by(|a, b| a.1.pos.distance(at).total_cmp(&b.1.pos.distance(at)))
}
