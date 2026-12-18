//! The small quay: coasters come alongside it on their own schedule, their
//! deck cargo held by twistlocks. The lasher frees each lock as the light
//! sweeping the deck passes over it; the derrick then lands the pallets on the
//! apron one at a time, as fast as the forklift clears it. A coaster pays its
//! berth fee and a tip for each lock freed with no miss when it leaves; each
//! pallet is paid as it is set down in the yard (`forklift`).
//!
//! The quay's own gang puts a coaster's lines ashore: tying off a big ship by
//! hand comes with the tugs (M7).

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::{Day, DayStats, Logged};
use crate::economy::{Bill, Ledger};
use crate::forklift::{self, Forklift, Pallet, Spot};
use crate::layout::{BERTHS, LASH_FROM, LASH_TO, LOCKS, QUAY_END};
use crate::mastery::{Job, Mastery};
use crate::port::Port;
use crate::weather::Weather;
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning, seconds};

/// Names a coaster might have.
pub const NAMES: [&str; 8] =
    ["Elsa Marie", "Nordkap", "Baltic Rose", "Corran", "Ivy Swan", "Moorfield", "Kestrel", "Saltash"];

/// The quay's berth.
pub const BERTH: usize = 1;

/// A coaster comes in from, and leaves to, past the right edge of the port.
pub const EXIT: Vec2 = Vec2 { x: QUAY_END + 30.0, y: -40.0 };

/// A coaster leaving is clear of the berth, and the next may come in, this far
/// past it.
pub const CLEAR: f32 = 140.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// At anchor off the quay until the berth is free.
    Waiting,
    Arriving,
    /// Alongside, its locks being freed.
    Unlashing,
    /// Alongside, the derrick landing its pallets.
    Unloading,
    Departing,
}

/// A twistlock holding the deck cargo down.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lock {
    pub free: bool,
    /// Presses that missed it.
    pub misses: u32,
    /// Freed by the quay's gang at overtime, not by a lasher.
    pub by_gang: bool,
}

impl Lock {
    /// Freed by a lasher with no miss: tipped and counted for mastery.
    pub fn clean(&self) -> bool {
        self.free && self.misses == 0 && !self.by_gang
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Coaster {
    pub id: u32,
    pub name: String,
    pub pos: Vec2,
    pub phase: Phase,
    pub locks: [Lock; 4],
    /// Pallets it brought, and those landed so far.
    pub cargo: u32,
    pub landed: u32,
    /// Steps until the derrick can land the next pallet.
    pub derrick: u32,
    pub waited: u32,
    /// The frame it came alongside, for the lashing light.
    pub berthed_at: u64,
    /// It pays when it is gone; false for one that gave up.
    pub served: bool,
}

impl Coaster {
    pub fn alongside(&self) -> bool {
        matches!(self.phase, Phase::Unlashing | Phase::Unloading)
    }

    /// Pallets still aboard.
    pub fn aboard(&self) -> u32 {
        self.cargo - self.landed
    }
}

/// The quay's day: the coasters due and in sight, the pallets, the forklift.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quay {
    /// The clocks at which coasters are due today, in order.
    pub due: Vec<u32>,
    pub coasters: Vec<Coaster>,
    pub pallets: Vec<Pallet>,
    pub forklift: Forklift,
    /// The second forklift, once it is bought.
    #[serde(default)]
    pub second: Option<Forklift>,
    /// The quay's own luck, so the pier's boats come as they did before it.
    pub rng: Rng,
    /// The warehouse is open: the yard keeps its pallets for the forklift to
    /// store.
    #[serde(default)]
    pub warehouse: bool,
    /// The warehouse has been made bigger.
    #[serde(default)]
    pub big_store: bool,
    /// The pallets inside the warehouse, oldest first.
    #[serde(default)]
    pub stock: Vec<Pallet>,
    /// The truck at the warehouse's dock, if one is in.
    #[serde(default)]
    pub dock: Option<crate::warehouse::DockTruck>,
    /// The clock the next dock truck may come.
    #[serde(default)]
    pub next_dock: u32,
}

impl Quay {
    /// The quay on the morning of day `number`: coasters due only once they
    /// can come.
    /// Whether pallets are set down in the yard's slots: before the
    /// warehouse, where every pallet goes; with it, only while it is full,
    /// the yard holding what waits for room.
    pub fn yard_open(&self, tuning: &Tuning) -> bool {
        !self.warehouse || self.stock.len() >= self.capacity(tuning)
    }

    /// Whether the yard's slots are painted: while they take pallets, or
    /// hold some still.
    pub fn yard_shown(&self, tuning: &Tuning) -> bool {
        self.yard_open(tuning) || self.pallets.iter().any(|p| matches!(p.spot, crate::forklift::Spot::Yard { .. }))
    }

    /// Pallets the warehouse holds.
    pub fn capacity(&self, tuning: &Tuning) -> usize {
        if self.big_store { tuning.warehouse.big_capacity } else { tuning.warehouse.capacity }
    }

    pub fn for_day(number: u32, port: &Port, tuning: &Tuning) -> Quay {
        let mut rng = Rng::new(u64::from(number) * 2_654_435 + 11);
        let extra = crate::reputation::extra_coasters(port.reputation.0);
        let due = if port.coasters() { plan(&mut rng, extra, tuning) } else { Vec::new() };
        Quay {
            due,
            coasters: Vec::new(),
            pallets: Vec::new(),
            forklift: Forklift::parked(),
            second: port.second_lift().then(Forklift::second),
            rng,
            warehouse: port.warehouse(),
            big_store: port.big_store(),
            stock: Vec::new(),
            dock: None,
            next_dock: 0,
        }
    }

    /// The first forklift, or with `second` the second, if there is one.
    pub fn lift(&self, second: bool) -> Option<&Forklift> {
        if second { self.second.as_ref() } else { Some(&self.forklift) }
    }

    pub fn lift_mut(&mut self, second: bool) -> Option<&mut Forklift> {
        if second { self.second.as_mut() } else { Some(&mut self.forklift) }
    }

    /// Each forklift there is, and whether it is the second.
    pub fn lifts(&self) -> impl Iterator<Item = (bool, &Forklift)> {
        std::iter::once((false, &self.forklift)).chain(self.second.iter().map(|f| (true, f)))
    }

    /// The coaster alongside, if any.
    pub fn berthed(&self) -> Option<usize> {
        self.coasters.iter().position(Coaster::alongside)
    }

    pub fn coaster(&self) -> Option<&Coaster> {
        self.berthed().map(|k| &self.coasters[k])
    }

    /// No coaster alongside or coming in, and the last one out is clear.
    pub fn berth_free(&self) -> bool {
        let at = BERTHS[BERTH].at;
        !self.coasters.iter().any(|c| match c.phase {
            Phase::Arriving | Phase::Unlashing | Phase::Unloading => true,
            Phase::Departing => c.pos.distance(at) < CLEAR,
            Phase::Waiting => false,
        })
    }
}

/// The day's coaster arrivals, as clocks: the usual number and `extra` more,
/// spread over the same part of the day.
pub fn plan(rng: &mut Rng, extra: u32, tuning: &Tuning) -> Vec<u32> {
    let c = &tuning.coaster;
    let length = tuning.day.seconds;
    let last = tuning.day.last_at * length;
    let mut due = Vec::new();
    let mut at = c.first_at * length;
    let count = c.per_day + extra;
    let gap = c.gap * c.per_day.max(1) as f32 / count.max(1) as f32;
    for _ in 0..count {
        let t = (at + rng.range_f32(-c.jitter, c.jitter)).clamp(0.0, last);
        due.push(seconds(t));
        at += gap * length;
    }
    due.sort();
    due
}

/// Where the lashing light is along the deck: it sweeps from `LASH_FROM` to
/// `LASH_TO` and back.
pub fn light(frame: u64, since: u64, tuning: &Tuning) -> f32 {
    let period = seconds(tuning.coaster.lash_period).max(2) as f32;
    let t = (frame.saturating_sub(since) as f32 % period) / period;
    let there = if t < 0.5 { t * 2.0 } else { 2.0 - t * 2.0 };
    LASH_FROM + (LASH_TO - LASH_FROM) * there
}

/// Pixels either side of a lock that count as the light on it: fewer in the
/// wind, when the deck cargo shifts (M21).
pub fn lash_band(weather: Weather, tuning: &Tuning) -> f32 {
    let wind = if weather.windy() { tuning.weather.wind_wrap } else { 1.0 };
    tuning.coaster.lash_band * wind
}

/// The lock the light is over now, if any, for the day's `weather`.
pub fn lit(frame: u64, since: u64, weather: Weather, tuning: &Tuning) -> Option<usize> {
    let x = light(frame, since, tuning);
    let band = lash_band(weather, tuning);
    LOCKS.iter().position(|lock| (lock.x - x).abs() <= band)
}

/// A coaster due now comes in: to the berth if free, or to anchor.
fn arrive(quay: &mut Quay, ids: &mut Ids, tuning: &Tuning, events: &mut Vec<Event>) {
    let c = &tuning.coaster;
    let name = NAMES[quay.rng.index(NAMES.len())].to_string();
    let lo = c.pallets_min as i32;
    let cargo = quay.rng.range_i32(lo, (c.pallets_max as i32 + 1).max(lo + 1)) as u32;
    let queue = quay.coasters.iter().any(|c| c.phase == Phase::Waiting);
    let mut coaster = Coaster {
        id: ids.next_id(),
        name,
        pos: EXIT,
        phase: Phase::Arriving,
        locks: [Lock::default(); 4],
        cargo,
        landed: 0,
        derrick: 0,
        waited: 0,
        berthed_at: 0,
        served: true,
    };
    if quay.berth_free() && !queue {
        events.push(Event::CoasterArriving { coaster: coaster.id });
    } else {
        coaster.phase = Phase::Waiting;
        events.push(Event::CoasterWaiting { coaster: coaster.id });
    }
    quay.coasters.push(coaster);
}

/// Moves a point toward a target, slowing near it. True once it is there.
fn approach(pos: &mut Vec2, target: Vec2, top: f32) -> bool {
    let off = target - *pos;
    let gap = off.length();
    let step = (gap * 1.2).clamp(5.0, top) * DT;
    if gap <= step {
        *pos = target;
        true
    } else {
        *pos += off.normalized() * step;
        false
    }
}

/// A step of the quay: arrivals, each coaster's motion and work, the derrick,
/// the trucks, and paying as a coaster leaves.
#[allow(clippy::too_many_arguments)]
pub fn step(
    quay: &mut Quay,
    day: &mut Day,
    ids: &mut Ids,
    ledger: &mut Ledger,
    frame: u64,
    closing: bool,
    overtime: bool,
    weather: Weather,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    while quay.due.first().is_some_and(|at| *at <= day.clock) {
        quay.due.remove(0);
        arrive(quay, ids, tuning, events);
    }
    let berth = &BERTHS[BERTH];
    // Coasters feel their way in slowly in fog (M21).
    let fog = if weather == Weather::Fog { tuning.weather.fog_speed } else { 1.0 };
    let top = tuning.coaster.speed * fog;
    let apron_free = forklift::on_apron(&quay.pallets).is_none();
    let mut landed = None;
    let mut slot = 0.0;
    for c in quay.coasters.iter_mut() {
        match c.phase {
            Phase::Waiting => {
                let spot = vec2(berth.anchorage.x + slot * berth.anchor_gap, berth.anchorage.y);
                slot += 1.0;
                approach(&mut c.pos, spot, top);
                c.waited += 1;
                if closing || c.waited > seconds(tuning.coaster.patience) {
                    give_up(c, &mut day.stats, events);
                }
            }
            Phase::Arriving => {
                if approach(&mut c.pos, berth.at, top) {
                    c.phase = Phase::Unlashing;
                    c.berthed_at = frame;
                    events.push(Event::CoasterBerthed { coaster: c.id });
                }
            }
            Phase::Unlashing => {
                if closing && c.locks.iter().all(|l| !l.free) {
                    give_up(c, &mut day.stats, events);
                } else if overtime {
                    // Well past closing the quay's gang frees what is left.
                    for lock in c.locks.iter_mut().filter(|l| !l.free) {
                        lock.free = true;
                        lock.by_gang = true;
                    }
                }
                if c.locks.iter().all(|l| l.free) {
                    c.phase = Phase::Unloading;
                    c.derrick = seconds(tuning.coaster.derrick_seconds * 0.5);
                }
            }
            Phase::Unloading => {
                c.derrick = c.derrick.saturating_sub(1);
                if c.derrick == 0 && apron_free && landed.is_none() && c.aboard() > 0 {
                    c.landed += 1;
                    c.derrick = seconds(tuning.coaster.derrick_seconds);
                    landed = Some(c.id);
                }
                // Done, or well past closing: it sails with what is left aboard.
                if c.aboard() == 0 || overtime {
                    c.phase = Phase::Departing;
                    events.push(Event::CoasterLeaving { coaster: c.id });
                }
            }
            Phase::Departing => {
                let out = c.pos.distance(berth.at);
                let speed = (5.0 + out * 1.2).min(top) * DT;
                let to = EXIT - c.pos;
                c.pos += if to.length() <= speed { to } else { to.normalized() * speed };
            }
        }
    }
    if landed.is_some() {
        let id = ids.next_id();
        quay.pallets.push(Pallet { id, spot: Spot::Apron, damaged: false, paid: false });
        events.push(Event::PalletLanded { pallet: id, at: Place::NONE });
    }
    if quay.warehouse {
        crate::warehouse::step(quay, day.clock, ids, overtime, ledger, &mut day.stats, tuning, events);
    } else {
        forklift::trucks(&mut quay.pallets, events);
    }

    let mut k = 0;
    while k < quay.coasters.len() {
        if quay.coasters[k].phase == Phase::Departing && quay.coasters[k].pos.distance(EXIT) < 1.0 {
            let gone = quay.coasters.remove(k);
            let paid = gone.served.then(|| bill(&gone, tuning).total);
            day.stats.log.push(Logged { name: gone.name.clone(), coaster: true, feeder: false, paid });
            if gone.served {
                let bill = bill(&gone, tuning);
                events.push(Event::Paid { boat: gone.id, amount: bill.total });
                day.stats.coasters += 1;
                day.stats.earned += bill.total;
                ledger.pay(bill);
            }
        } else {
            k += 1;
        }
    }

    if quay.berth_free()
        && let Some(next) = quay.coasters.iter_mut().find(|c| c.phase == Phase::Waiting)
    {
        next.phase = Phase::Arriving;
        events.push(Event::CoasterArriving { coaster: next.id });
    }
}

fn give_up(c: &mut Coaster, stats: &mut DayStats, events: &mut Vec<Event>) {
    c.phase = Phase::Departing;
    c.served = false;
    stats.lost += 1;
    events.push(Event::GaveUp { boat: c.id });
}

/// What a coaster pays as it leaves: the berth, and a tip for each lock freed
/// with no miss. Its pallets were paid as they reached the yard.
pub fn bill(c: &Coaster, tuning: &Tuning) -> Bill {
    let clean = c.locks.iter().filter(|l| l.clean()).count() as u32;
    let berth = tuning.coaster.berth_fee;
    let tips = i64::from(clean) * tuning.coaster.lash_tip;
    Bill {
        boat: c.id,
        name: c.name.clone(),
        berth,
        litres: 0,
        fuel: 0,
        tips,
        quick: 0,
        spill: 0,
        stores: 0,
        parted: 0,
        clean_lines: 0,
        clean_fuel: false,
        clean_items: 0,
        turnaround: 0,
        total: berth + tips,
    }
}

/// The lasher's press: frees the lock they stand at if the light is on it,
/// and counts a miss if not. True if the press was used.
#[allow(clippy::too_many_arguments)]
pub fn lash(
    worker: &Worker,
    quay: &mut Quay,
    newly_a: bool,
    frame: u64,
    weather: Weather,
    mastery: &mut Mastery,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    if !newly_a || worker.hands != Hands::Empty {
        return false;
    }
    let Some(k) = quay.berthed() else { return false };
    let c = &mut quay.coasters[k];
    if c.phase != Phase::Unlashing {
        return false;
    }
    let reach = tuning.coaster.lash_reach;
    let Some(i) = LOCKS.iter().position(|at| worker.near(*at, reach)) else { return false };
    if c.locks[i].free {
        return false;
    }
    let x = light(frame, c.berthed_at, tuning);
    if (LOCKS[i].x - x).abs() <= lash_band(weather, tuning) {
        c.locks[i].free = true;
        let clean = c.locks[i].misses == 0;
        if clean {
            mastery.credit(Job::Lashing, 1, tuning, events);
        }
        events.push(Event::LockFreed { coaster: c.id, lock: i, clean, at: Place::NONE });
    } else {
        c.locks[i].misses += 1;
        events.push(Event::LockMissed { coaster: c.id, lock: i, at: Place::NONE });
    }
    true
}

/// Moves a coaster waiting at anchor to the head of the queue. False if it is
/// not waiting or is first already.
pub fn call_in(quay: &mut Quay, id: u32) -> bool {
    let coasters = &mut quay.coasters;
    let Some(first) = coasters.iter().position(|c| c.phase == Phase::Waiting) else { return false };
    let Some(k) = coasters.iter().position(|c| c.id == id && c.phase == Phase::Waiting) else { return false };
    if k == first {
        return false;
    }
    let coaster = coasters.remove(k);
    coasters.insert(first, coaster);
    true
}
