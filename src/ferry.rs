//! The car ferry (M36). Once its ramp is built at the pier's west end, a
//! small ferry calls twice a day, backs onto the ramp and lowers it. Its
//! cars roll onto the ramp one at a time: Z there gets in, the arrows drive,
//! and Z in a free bay of the car park parks it, paid for each car and
//! tipped for a neat one. Parked cars are fetched by their owners after a
//! while. Cleared quickly, the ferry pays a bonus as it leaves; left too
//! long, its own crew drives the rest off and there is no bonus.

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::layout::ferry::{BAYS, DOCK, RAMP_END, START};
use crate::mastery::{Job, Mastery};
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning, seconds};

/// Names a ferry might have.
pub const NAMES: [&str; 4] = ["Island Belle", "Sound Rover", "Kyle Maid", "Loch Runner"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Coming in from the north, stern first towards the ramp.
    Arriving,
    /// On the ramp, its cars rolling off.
    Docked,
    Departing,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ferry {
    pub id: u32,
    pub name: String,
    /// The middle of the ferry.
    pub pos: Vec2,
    pub phase: Phase,
    /// Cars still on its deck, not counting one on the ramp.
    pub aboard: u32,
    /// The clock it docked at, and how far down the ramp is: steps of lowering
    /// it, up to the ramp's seconds.
    pub docked_at: u32,
    pub ramp: u32,
    /// Steps until the next car rolls onto the ramp.
    pub roll: u32,
    /// Its own crew drove the last cars off: no bonus.
    pub late: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum Spot {
    /// At the foot of the ramp, waiting for a driver.
    Ramp,
    /// Being driven.
    Driven,
    /// In bay `bay` of the car park, fetched in `left` steps.
    Parked { bay: usize, left: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Car {
    pub id: u32,
    pub pos: Vec2,
    /// Its paint, an index into the scene's car colours.
    pub paint: u8,
    /// Nose up or down the screen, not across it.
    pub upright: bool,
    /// Its nose to the left, or up the screen if upright, rather than to the
    /// right or down: the way it was last driven.
    #[serde(default)]
    pub back: bool,
    pub spot: Spot,
}

/// The ferry calling now, if one is, and the cars ashore.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Ferries {
    pub ferry: Option<Ferry>,
    pub cars: Vec<Car>,
    /// Ferries that have called today.
    pub calls: u32,
}

impl Ferries {
    /// The car waiting at the foot of the ramp, if one is.
    pub fn on_ramp(&self) -> Option<&Car> {
        self.cars.iter().find(|c| c.spot == Spot::Ramp)
    }

    /// The bays no car is parked in.
    pub fn free_bays(&self) -> Vec<usize> {
        (0..BAYS.len()).filter(|&b| !self.cars.iter().any(|c| matches!(c.spot, Spot::Parked { bay, .. } if bay == b))).collect()
    }

    /// The ferry is done with for the day: none in sight.
    pub fn idle(&self) -> bool {
        self.ferry.is_none()
    }
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 31;
    x = x.wrapping_mul(0x7fb5_d329_728e_a185);
    x ^= x >> 27;
    x = x.wrapping_mul(0x81da_def4_bc2d_d44d);
    x ^ (x >> 33)
}

/// The bay `car` is in reach of to park, if one is free there.
pub fn bay_at(ferries: &Ferries, pos: Vec2, tuning: &Tuning) -> Option<usize> {
    let f = &tuning.ferry;
    ferries
        .free_bays()
        .into_iter()
        .find(|&b| (pos.x - BAYS[b].x).abs() <= f.bay_x && (pos.y - BAYS[b].y).abs() <= f.bay_y)
}

/// A step of the ferry's day: a ferry comes in at each of the day's call
/// times, its cars roll onto the ramp, and it leaves once they are off;
/// parked cars are fetched.
#[allow(clippy::too_many_arguments)]
pub fn step(
    ferries: &mut Ferries,
    day: u32,
    clock: u32,
    length: u32,
    closing: bool,
    overtime: bool,
    ids: &mut Ids,
    ledger: &mut Ledger,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let f = &tuning.ferry;
    // Owners fetch their cars.
    ferries.cars.retain_mut(|car| {
        if let Spot::Parked { bay, left } = car.spot {
            if left <= 1 {
                events.push(Event::CarFetched { car: car.id });
                return false;
            }
            car.spot = Spot::Parked { bay, left: left - 1 };
        }
        true
    });
    if ferries.ferry.is_none()
        && !closing
        && let Some(at) = f.times.get(ferries.calls as usize)
        && clock as f32 >= at * length as f32
    {
        let h = mix(u64::from(day) * 977 + u64::from(ferries.calls) * 31 + 5);
        let span = f.cars_max.saturating_sub(f.cars_min) + 1;
        let id = ids.next_id();
        ferries.ferry = Some(Ferry {
            id,
            name: NAMES[(h >> 8) as usize % NAMES.len()].to_string(),
            pos: START,
            phase: Phase::Arriving,
            aboard: f.cars_min + (h % u64::from(span)) as u32,
            docked_at: 0,
            ramp: 0,
            roll: 0,
            late: false,
        });
        ferries.calls += 1;
        events.push(Event::FerryArriving { ferry: id });
    }
    let Some(ferry) = ferries.ferry.as_mut() else { return };
    let speed = f.speed * DT;
    match ferry.phase {
        Phase::Arriving => {
            ferry.pos.y = (ferry.pos.y + speed).min(DOCK.y);
            if ferry.pos.y >= DOCK.y {
                ferry.phase = Phase::Docked;
                ferry.docked_at = clock;
                events.push(Event::FerryDocked { ferry: ferry.id });
            }
        }
        Phase::Docked => {
            if ferry.ramp < seconds(f.ramp) {
                ferry.ramp += 1;
                return;
            }
            let waited = clock.saturating_sub(ferry.docked_at);
            if waited >= seconds(f.wait) || overtime {
                // The ferry's own crew drives the rest off, into free bays
                // or away.
                let left = ferry.aboard + u32::from(ferries.cars.iter().any(|c| c.spot == Spot::Ramp));
                ferries.cars.retain(|c| c.spot != Spot::Ramp);
                ferry.aboard = 0;
                ferry.late = true;
                stats.cars_lost += left;
            }
            let ramp_busy = ferries.cars.iter().any(|c| c.spot == Spot::Ramp);
            if ferry.aboard > 0 && !ramp_busy {
                if ferry.roll > 0 {
                    ferry.roll -= 1;
                } else {
                    ferry.aboard -= 1;
                    let id = ids.next_id();
                    let paint = (mix(u64::from(id)) % 5) as u8;
                    ferries.cars.push(Car { id, pos: RAMP_END, paint, upright: true, back: false, spot: Spot::Ramp });
                    ferry.roll = seconds(f.roll);
                    events.push(Event::CarRolled { car: id });
                }
            }
            if ferry.aboard == 0 && !ramp_busy {
                let quick = !ferry.late && waited <= seconds(f.quick);
                let paid = f.fee + if quick { f.quick_bonus } else { 0 };
                ledger.money += paid;
                stats.earned += paid;
                stats.ferries += 1;
                ferry.phase = Phase::Departing;
                events.push(Event::FerryLeaving { ferry: ferry.id, paid, quick });
            }
        }
        Phase::Departing => {
            // The ramp comes up before it pulls away.
            if ferry.ramp > 0 {
                ferry.ramp = ferry.ramp.min(seconds(f.ramp)).saturating_sub(2);
                return;
            }
            ferry.pos.y -= speed;
            if ferry.pos.y <= START.y {
                ferries.ferry = None;
            }
        }
    }
}

/// On foot by the ramp's end with a car waiting there, Z gets in it.
pub fn board(worker: &mut Worker, ferries: &mut Ferries, newly_a: bool, tuning: &Tuning, events: &mut Vec<Event>) -> bool {
    if !newly_a || worker.hands != Hands::Empty || !worker.near(RAMP_END, tuning.ferry.reach) {
        return false;
    }
    let Some(car) = ferries.cars.iter_mut().find(|c| c.spot == Spot::Ramp) else { return false };
    car.spot = Spot::Driven;
    worker.hands = Hands::Car { car: car.id };
    worker.pos = car.pos;
    events.push(Event::CarTaken { car: car.id, at: Place::NONE });
    true
}

/// At the wheel: the arrows drive the car about the pier, Z in a free bay
/// parks it. A car square in its bay, nose in, is tipped and counts for the
/// driver's mastery.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    worker: &mut Worker,
    ferries: &mut Ferries,
    input: &Input,
    newly_a: bool,
    walk: Rect,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let Hands::Car { car: id } = worker.hands else { return };
    let f = &tuning.ferry;
    let Some(k) = ferries.cars.iter().position(|c| c.id == id) else {
        worker.hands = Hands::Empty;
        return;
    };
    if newly_a && let Some(bay) = bay_at(ferries, ferries.cars[k].pos, tuning) {
        let car = &mut ferries.cars[k];
        let off = car.pos - BAYS[bay];
        let clean = car.upright && off.x.abs() <= f.clean_x && off.y.abs() <= f.clean_y;
        let h = mix(u64::from(id) * 13);
        let stay = f.stay_min + (h % 1000) as f32 / 1000.0 * (f.stay_max - f.stay_min);
        car.pos = BAYS[bay];
        car.upright = true;
        car.spot = Spot::Parked { bay, left: seconds(stay).max(1) };
        let pay = f.pay + if clean { f.tip } else { 0 };
        ledger.money += pay;
        stats.earned += pay;
        stats.cars += 1;
        if clean {
            mastery.credit(Job::Ferry, 1, tuning, events);
        }
        worker.hands = Hands::Empty;
        worker.pos = BAYS[bay] + vec2(9.0, 0.0);
        worker.walked = 0;
        events.push(Event::CarParked { car: id, clean, pay, at: Place::NONE });
        return;
    }
    let way = vec2(input.axis_x(), input.axis_y());
    let car = &mut ferries.cars[k];
    if way.x != 0.0 || way.y != 0.0 {
        car.pos += way.normalized() * f.drive * DT;
        car.pos = vec2(car.pos.x.clamp(walk.x, walk.right()), car.pos.y.clamp(walk.y, walk.bottom()));
        car.upright = way.y != 0.0 && (way.x == 0.0 || way.y.abs() >= way.x.abs());
        car.back = if car.upright { way.y < 0.0 } else { way.x < 0.0 };
        if way.x != 0.0 {
            worker.facing_left = way.x < 0.0;
        }
        worker.walked += 1;
    } else {
        worker.walked = 0;
    }
    worker.pos = car.pos;
}
