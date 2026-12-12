//! The port's name among skippers and shipping lines (M22). It starts at
//! three stars of five, and each evening moves part of the way toward the
//! share of the day's vessels that were worked and paid. A busy, well-run
//! port gets more trade: more fishing boats at the pier from the first star
//! up, another coaster a day at four stars, and another feeder at the outer
//! anchorage at five. A port that turns ships away gets fewer boats.

use serde::{Deserialize, Serialize};

use crate::Tuning;
use crate::day::DayStats;

/// Where the reputation starts, out of 100: three stars.
pub const START: u32 = 60;

/// The port's reputation, out of 100, as the save keeps it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Reputation(pub u32);

impl Default for Reputation {
    fn default() -> Self {
        Reputation(START)
    }
}

/// Stars out of five for a reputation out of 100: one below 30, two from
/// 30, three from 50, four from 70 and five from 90. A week of every vessel
/// paid takes a new port to five; a vessel lost in five holds it at four.
pub fn stars(reputation: u32) -> u32 {
    match reputation {
        0..30 => 1,
        30..50 => 2,
        50..70 => 3,
        70..90 => 4,
        _ => 5,
    }
}

/// The reputation after a day: part of the way toward the share of the
/// day's vessels that were worked and paid, out of 100. A day with no vessel
/// leaves it as it was.
pub fn after_day(reputation: u32, stats: &DayStats, tuning: &Tuning) -> u32 {
    let all = stats.log.len() as f32;
    if all == 0.0 {
        return reputation;
    }
    let paid = stats.log.iter().filter(|ship| ship.paid.is_some()).count() as f32;
    let target = 100.0 * paid / all;
    let now = reputation as f32;
    (now + (target - now) * tuning.reputation.pull).round().clamp(0.0, 100.0) as u32
}

/// How far apart the pier's boats come, as a share of the usual gaps: closer
/// with a good name, wider with a poor one.
pub fn gaps(reputation: u32, tuning: &Tuning) -> f32 {
    let off = (START as f32 - reputation.min(100) as f32) / START as f32;
    1.0 + tuning.reputation.gap_swing * off
}

/// Coasters a day over the usual: one from four stars.
pub fn extra_coasters(reputation: u32) -> u32 {
    u32::from(stars(reputation) >= 4)
}

/// Feeders a day at the outer anchorage over the usual: one at five stars.
pub fn extra_feeders(reputation: u32) -> u32 {
    u32::from(stars(reputation) >= 5)
}
