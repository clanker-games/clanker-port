//! The forklift and the pallets it moves. The coaster's derrick lands each
//! pallet on the apron; the driver lifts it and sets it down in a free slot of
//! the yard, where a truck takes it a while later. Once the warehouse is
//! built, the yard keeps its pallets: the driver lifts them again and sets
//! them in at the warehouse's door (see `warehouse`).
//!
//! The forklift has weight: the arrows push it, it rolls on when let go, and
//! it has to be nearly stopped to lift or set down. Set a pallet down too fast
//! and it is damaged: it still counts, less the cost of the damage, and earns
//! no mastery.
//!
//! A second forklift can be bought once the warehouse is built: it works
//! the same yard, for you or a second driver.

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::layout::warehouse::{DOOR, DRIVE_BOTTOM, SHED};
use crate::layout::{APRON, FORKLIFT_HOME, QUAY_X, SECOND_HOME, YARD_SLOTS};
use crate::quay::Quay;
use crate::mastery::{Job, Mastery};
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning, seconds};

/// Where the forklift may drive: the quay and its yard, right of the pier.
pub const DRIVE: Rect = crate::layout::spread(Rect::new(QUAY_X + 60.0, 108.0, 238.0, 64.0));

/// Where the forklift may drive, down to the warehouse's door once it is
/// built.
pub fn drive_rect(warehouse: bool) -> Rect {
    if warehouse { Rect::new(DRIVE.x, DRIVE.y, DRIVE.w, DRIVE_BOTTOM - DRIVE.y) } else { DRIVE }
}

/// How far ahead of the forklift's middle its forks reach.
pub const FORKS: f32 = 13.0;

/// Below this speed, pushing the other way turns the forklift around; above
/// it, pushing the other way only brakes.
pub const TURN: f32 = 4.0;

/// Where a pallet is.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum Spot {
    /// On the quay where the derrick set it.
    Apron,
    /// On the forks.
    Forks,
    /// On the second forklift's forks.
    SecondForks,
    /// In yard slot `slot`; a truck takes it in `left` steps.
    Yard { slot: usize, left: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pallet {
    pub id: u32,
    pub spot: Spot,
    pub damaged: bool,
    /// Paid for already, set down in the yard once.
    #[serde(default)]
    pub paid: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forklift {
    /// Its middle.
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing_left: bool,
    /// How far up the forks are, from 0 on the ground to 1 raised under a
    /// load: they run up and down in `LIFT` seconds.
    #[serde(default)]
    pub lift: f32,
}

/// Seconds for the forks to run all the way up or down.
pub const LIFT: f32 = 0.3;

impl Forklift {
    pub fn parked() -> Forklift {
        Forklift { pos: FORKLIFT_HOME, vel: Vec2::ZERO, facing_left: true, lift: 0.0 }
    }

    /// The second forklift, parked below the first.
    pub fn second() -> Forklift {
        Forklift { pos: SECOND_HOME, ..Forklift::parked() }
    }

    /// The tip of the forks.
    pub fn forks(&self) -> Vec2 {
        self.pos + vec2(if self.facing_left { -FORKS } else { FORKS }, 0.0)
    }

    pub fn speed(&self) -> f32 {
        self.vel.length()
    }
}

/// Where a pallet on the first forklift's forks is, or with `second` the
/// second's.
pub fn forks_of(second: bool) -> Spot {
    if second { Spot::SecondForks } else { Spot::Forks }
}

/// The pallet on the forks of the first forklift, or with `second` the
/// second, if any.
pub fn on_forks(pallets: &[Pallet], second: bool) -> Option<usize> {
    pallets.iter().position(|p| p.spot == forks_of(second))
}

/// Where each forklift is parked each morning.
pub fn home_of(second: bool) -> Vec2 {
    if second { SECOND_HOME } else { FORKLIFT_HOME }
}

/// The yard pallet whose slot is within `reach` of `point`, nearest first.
pub fn in_yard_near(pallets: &[Pallet], point: Vec2, reach: f32) -> Option<usize> {
    pallets
        .iter()
        .enumerate()
        .filter_map(|(k, p)| match p.spot {
            Spot::Yard { slot, .. } => Some((k, YARD_SLOTS[slot].distance(point))),
            _ => None,
        })
        .filter(|&(_, d)| d <= reach)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

/// The pallet on the apron, if any.
pub fn on_apron(pallets: &[Pallet]) -> Option<usize> {
    pallets.iter().position(|p| p.spot == Spot::Apron)
}

/// Whether yard slot `slot` holds a pallet.
pub fn slot_taken(pallets: &[Pallet], slot: usize) -> bool {
    pallets.iter().any(|p| matches!(p.spot, Spot::Yard { slot: s, .. } if s == slot))
}

/// The free yard slot nearest `point`.
pub fn free_slot_near(pallets: &[Pallet], point: Vec2) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    for (k, at) in YARD_SLOTS.iter().enumerate() {
        if slot_taken(pallets, k) {
            continue;
        }
        let d = at.distance(point);
        if best.is_none_or(|(_, bd)| d < bd) {
            best = Some((k, d));
        }
    }
    best.map(|(k, _)| k)
}

/// Climbs on: an empty-handed worker by a forklift nobody else is on, the
/// nearest if both are in reach. `taken` says which are driven: the first,
/// then the second.
pub fn mount(worker: &mut Worker, quay: &Quay, taken: [bool; 2], newly_a: bool, tuning: &Tuning, events: &mut Vec<Event>) -> bool {
    if !newly_a || worker.hands != Hands::Empty {
        return false;
    }
    let Some((second, forklift)) = quay
        .lifts()
        .filter(|(second, f)| !taken[usize::from(*second)] && worker.near(f.pos, tuning.forklift.mount_reach))
        .min_by(|a, b| a.1.pos.distance(worker.pos).total_cmp(&b.1.pos.distance(worker.pos)))
    else {
        return false;
    };
    worker.hands = Hands::Forklift;
    worker.second = second;
    worker.pos = forklift.pos;
    events.push(Event::Mounted { at: Place::NONE });
    true
}

/// A step of the forklift under its driver: the arrows push it, `a` lifts or
/// sets down, `b` climbs off.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    driver: &mut Worker,
    quay: &mut Quay,
    input: &Input,
    newly: Input,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let t = &tuning.forklift;
    let warehouse = quay.warehouse;
    let second = driver.second;
    let Some(forklift) = quay.lift_mut(second) else {
        driver.hands = Hands::Empty;
        driver.second = false;
        return;
    };
    let push = vec2(input.axis_x(), input.axis_y());
    if push.x != 0.0 || push.y != 0.0 {
        forklift.vel += push.normalized() * t.accel * DT;
    }
    forklift.vel *= (1.0 - t.drag * DT).max(0.0);
    if forklift.vel.length() > t.top {
        forklift.vel = forklift.vel.normalized() * t.top;
    }
    if forklift.vel.length() < 0.5 && push.x == 0.0 && push.y == 0.0 {
        forklift.vel = Vec2::ZERO;
    }
    // Pushing back brakes; only once nearly stopped does it turn around.
    if push.x != 0.0 && (push.x < 0.0) != forklift.facing_left && forklift.speed() < TURN {
        forklift.facing_left = push.x < 0.0;
    }
    roll(forklift, warehouse);
    driver.pos = forklift.pos;
    driver.facing_left = forklift.facing_left;
    driver.walked = u32::from(forklift.speed() > 1.0);

    let slow = forklift.speed() <= t.pick;
    if newly.a && slow {
        let forks = forklift.forks();
        let speed = forklift.speed();
        let capacity = quay.capacity(tuning);
        let yard_open = quay.yard_open(tuning);
        let pallets = &mut quay.pallets;
        match on_forks(pallets, second) {
            None => {
                if let Some(k) = on_apron(pallets)
                    && forks.distance(APRON) <= t.reach
                {
                    pallets[k].spot = forks_of(second);
                    events.push(Event::PalletLifted { pallet: pallets[k].id, at: Place::NONE });
                } else if warehouse && let Some(k) = in_yard_near(pallets, forks, t.reach) {
                    pallets[k].spot = forks_of(second);
                    events.push(Event::PalletLifted { pallet: pallets[k].id, at: Place::NONE });
                }
            }
            Some(k) => {
                let slot = YARD_SLOTS
                    .iter()
                    .enumerate()
                    .find(|(s, at)| at.distance(forks) <= t.reach && !slot_taken(pallets, *s))
                    .map(|(s, _)| s);
                let damaged = speed > t.gentle;
                if warehouse && forks.distance(DOOR) <= t.reach {
                    if quay.stock.len() >= capacity {
                        events.push(Event::WarehouseFull { at: Place::NONE });
                    } else {
                        let mut pallet = pallets.remove(k);
                        if !pallet.paid {
                            pay(&mut pallet, damaged, ledger, mastery, stats, tuning, events);
                        }
                        events.push(Event::PalletStored { pallet: pallet.id, at: Place::NONE });
                        quay.stock.push(pallet);
                    }
                } else if let Some(slot) = slot.filter(|_| yard_open) {
                    let pallet = &mut pallets[k];
                    pallet.spot = Spot::Yard { slot, left: seconds(tuning.forklift.truck_seconds) };
                    if !pallet.paid {
                        pay(pallet, damaged, ledger, mastery, stats, tuning, events);
                    }
                    events.push(Event::PalletSet { pallet: pallet.id, slot, damaged: pallet.damaged, at: Place::NONE });
                }
            }
        }
    }
    // The forks run up under a load and down without one.
    let raised = if on_forks(&quay.pallets, second).is_some() { 1.0 } else { 0.0 };
    if let Some(forklift) = quay.lift_mut(second) {
        forklift.lift += (raised - forklift.lift).clamp(-DT / LIFT, DT / LIFT);
    }
    if newly.b && slow {
        driver.hands = Hands::Empty;
        driver.second = false;
        driver.walked = 0;
        events.push(Event::Dismounted { at: Place::NONE });
    }
}

/// Moves the forklift by its speed, stopping it at the edges of its ground
/// and at the warehouse's walls.
fn roll(forklift: &mut Forklift, warehouse: bool) {
    let next = forklift.pos + forklift.vel * DT;
    let drive = drive_rect(warehouse);
    let mut clamped = vec2(next.x.clamp(drive.x, drive.right()), next.y.clamp(drive.y, drive.bottom()));
    let walls = Rect::new(SHED.x - 10.0, SHED.y - 8.0, SHED.w + 20.0, SHED.h + 16.0);
    if warehouse && walls.contains(clamped) {
        if walls.contains(vec2(clamped.x, forklift.pos.y)) {
            clamped.x = forklift.pos.x;
        }
        if walls.contains(vec2(forklift.pos.x, clamped.y)) {
            clamped.y = forklift.pos.y;
        }
    }
    if clamped.x != next.x {
        forklift.vel.x = 0.0;
    }
    if clamped.y != next.y {
        forklift.vel.y = 0.0;
    }
    forklift.pos = clamped;
}

/// A pallet set down for the first time, in the yard or the warehouse: paid
/// for, less any damage, and counted.
fn pay(
    pallet: &mut Pallet,
    damaged: bool,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    pallet.damaged = damaged;
    pallet.paid = true;
    let mut pay = tuning.coaster.pallet_price;
    if damaged {
        pay -= tuning.forklift.damage_cost;
        stats.damaged += 1;
    } else {
        mastery.credit(Job::Forklift, 1, tuning, events);
    }
    ledger.money += pay;
    stats.earned += pay;
    stats.pallets += 1;
}

/// Trucks take the pallets whose time in the yard is up.
pub fn trucks(pallets: &mut Vec<Pallet>, events: &mut Vec<Event>) {
    for p in pallets.iter_mut() {
        if let Spot::Yard { slot, left } = p.spot {
            p.spot = Spot::Yard { slot, left: left.saturating_sub(1) };
        }
    }
    pallets.retain(|p| {
        let gone = matches!(p.spot, Spot::Yard { left: 0, .. });
        if gone {
            events.push(Event::PalletCollected { pallet: p.id });
        }
        !gone
    });
}
