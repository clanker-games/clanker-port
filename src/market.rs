//! The fish market (M37). Once its stall is built on the pier, most fishing
//! boats come in with a catch: crates of fish in the hold. With the boat
//! tied off, Z at its hatch takes a crate; Z at the market's counter sells
//! it. A crate brought in quickly, still cold, counts for the fish porter's
//! mastery. A boat is not done until its hold is empty.


use crate::Place;
use crate::boat::Boat;
use crate::day::DayStats;
use crate::economy::Ledger;
use crate::layout::market::{COUNTER, HATCH};
use crate::mastery::{Job, Mastery};
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning, seconds};

fn mix(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

/// The crates a boat brings: none for about `1 - share` of boats, otherwise
/// between `crates_min` and `crates_max`. Fixed by its id, so it costs the
/// day's dice nothing.
pub fn catch_for(id: u32, tuning: &Tuning) -> u32 {
    let m = &tuning.market;
    let h = mix(u64::from(id) * 7919 + 17);
    if (h % 1000) as f32 >= m.share * 1000.0 {
        return 0;
    }
    let span = m.crates_max.saturating_sub(m.crates_min) + 1;
    m.crates_min + ((h >> 16) % u64::from(span)) as u32
}

/// Crates still in the hold.
pub fn left(boat: &Boat) -> u32 {
    boat.catch.saturating_sub(boat.landed)
}

/// Z at the hatch of a moored boat with fish in the hold takes a crate; with
/// a crate, Z at the counter sells it and X at the hatch puts it back.
#[allow(clippy::too_many_arguments)]
pub fn press(
    worker: &mut Worker,
    boat: Option<&mut Boat>,
    a: bool,
    b: bool,
    clock: u32,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    let m = &tuning.market;
    match worker.hands {
        Hands::Empty if a => {
            let Some(boat) = boat else { return false };
            if !worker.near(HATCH, m.reach) || !boat.moored() || left(boat) == 0 {
                return false;
            }
            boat.landed += 1;
            worker.hands = Hands::Crate { since: clock };
            events.push(Event::CrateTaken { boat: boat.id, at: Place::NONE });
            true
        }
        Hands::Crate { since } => {
            if a && worker.near(COUNTER, m.reach) {
                let fresh = clock.saturating_sub(since) <= seconds(m.fresh);
                let pay = m.price + if fresh { m.fresh_bonus } else { 0 };
                ledger.money += pay;
                stats.earned += pay;
                stats.crates += 1;
                if fresh {
                    mastery.credit(Job::Fish, 1, tuning, events);
                }
                worker.hands = Hands::Empty;
                events.push(Event::CrateSold { fresh, pay, at: Place::NONE });
                return true;
            }
            if b && worker.near(HATCH, m.reach)
                && let Some(boat) = boat
                && boat.landed > 0
                && boat.phase == crate::boat::Phase::AtBerth
            {
                boat.landed -= 1;
                worker.hands = Hands::Empty;
                events.push(Event::CrateBack { boat: boat.id, at: Place::NONE });
                return true;
            }
            false
        }
        _ => false,
    }
}
