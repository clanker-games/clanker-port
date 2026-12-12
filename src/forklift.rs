//! The forklift and the pallets it moves. The coaster's derrick lands each
//! pallet on the apron; the driver lifts it and sets it down in a free slot of
//! the yard, where a truck takes it a while later.
//!
//! The forklift has weight: the arrows push it, it rolls on when let go, and
//! it has to be nearly stopped to lift or set down. Set a pallet down too fast
//! and it is damaged: it still counts, less the cost of the damage, and earns
//! no mastery.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::layout::{APRON, FORKLIFT_HOME, QUAY_X, YARD_SLOTS};
use crate::mastery::{Job, Mastery};
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning, seconds};

/// Where the forklift may drive: the quay and its yard, right of the pier.
pub const DRIVE: Rect = Rect::new(QUAY_X + 8.0, 108.0, 290.0, 64.0);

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
    /// In yard slot `slot`; a truck takes it in `left` steps.
    Yard { slot: usize, left: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Pallet {
    pub id: u32,
    pub spot: Spot,
    pub damaged: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Forklift {
    /// Its middle.
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing_left: bool,
}

impl Forklift {
    pub fn parked() -> Forklift {
        Forklift { pos: FORKLIFT_HOME, vel: Vec2::ZERO, facing_left: true }
    }

    /// The tip of the forks.
    pub fn forks(&self) -> Vec2 {
        self.pos + vec2(if self.facing_left { -FORKS } else { FORKS }, 0.0)
    }

    pub fn speed(&self) -> f32 {
        self.vel.length()
    }
}

/// The pallet on the forks, if any.
pub fn on_forks(pallets: &[Pallet]) -> Option<usize> {
    pallets.iter().position(|p| p.spot == Spot::Forks)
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

/// Climbs on: an empty-handed worker by the forklift, nobody else on it.
pub fn mount(worker: &mut Worker, forklift: &Forklift, taken: bool, newly_a: bool, tuning: &Tuning, events: &mut Vec<Event>) -> bool {
    if !newly_a || taken || worker.hands != Hands::Empty || !worker.near(forklift.pos, tuning.forklift.mount_reach) {
        return false;
    }
    worker.hands = Hands::Forklift;
    worker.pos = forklift.pos;
    events.push(Event::Mounted);
    true
}

/// A step of the forklift under its driver: the arrows push it, `a` lifts or
/// sets down, `b` climbs off.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    driver: &mut Worker,
    forklift: &mut Forklift,
    pallets: &mut [Pallet],
    input: &Input,
    newly: Input,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let t = &tuning.forklift;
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
    roll(forklift);
    driver.pos = forklift.pos;
    driver.facing_left = forklift.facing_left;
    driver.walked = u32::from(forklift.speed() > 1.0);

    let slow = forklift.speed() <= t.pick;
    if newly.a && slow {
        let forks = forklift.forks();
        match on_forks(pallets) {
            None => {
                if let Some(k) = on_apron(pallets)
                    && forks.distance(APRON) <= t.reach
                {
                    pallets[k].spot = Spot::Forks;
                    events.push(Event::PalletLifted { pallet: pallets[k].id });
                }
            }
            Some(k) => {
                let slot = YARD_SLOTS
                    .iter()
                    .enumerate()
                    .find(|(s, at)| at.distance(forks) <= t.reach && !slot_taken(pallets, *s))
                    .map(|(s, _)| s);
                if let Some(slot) = slot {
                    let damaged = forklift.speed() > t.gentle;
                    set_down(&mut pallets[k], slot, damaged, ledger, mastery, stats, tuning, events);
                }
            }
        }
    }
    if newly.b && slow {
        driver.hands = Hands::Empty;
        driver.walked = 0;
        events.push(Event::Dismounted);
    }
}

/// Moves the forklift by its speed, stopping it at the edges of its ground.
fn roll(forklift: &mut Forklift) {
    let next = forklift.pos + forklift.vel * DT;
    let clamped = vec2(next.x.clamp(DRIVE.x, DRIVE.right()), next.y.clamp(DRIVE.y, DRIVE.bottom()));
    if clamped.x != next.x {
        forklift.vel.x = 0.0;
    }
    if clamped.y != next.y {
        forklift.vel.y = 0.0;
    }
    forklift.pos = clamped;
}

/// A pallet set down in the yard: paid for, less any damage, and counted.
#[allow(clippy::too_many_arguments)]
fn set_down(
    pallet: &mut Pallet,
    slot: usize,
    damaged: bool,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    pallet.spot = Spot::Yard { slot, left: seconds(tuning.forklift.truck_seconds) };
    pallet.damaged = damaged;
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
    events.push(Event::PalletSet { pallet: pallet.id, slot, damaged });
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
