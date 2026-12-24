//! The working day: a clock from morning to evening, the schedule of boats
//! due, the tide, and the summary when the last boat has gone. The game saves
//! as each summary opens, and again at each change made on its board.

use std::f32::consts::TAU;

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::mastery::Job;
use crate::{FRAMES_PER_SECOND, Tuning, seconds};

/// What a day came to, for the summary.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayStats {
    /// Boats worked and paid.
    pub served: u32,
    /// Boats that gave up waiting, or were never started on.
    pub lost: u32,
    pub earned: i64,
    /// Litres spilled.
    pub spilled: u32,
    /// Lines that parted on the tide.
    pub parted: u32,
    /// Paid to the hands at the end of the day.
    pub wages: i64,
    /// Coasters worked and paid, pallets set down in the yard, and of those
    /// the ones set down too fast.
    pub coasters: u32,
    pub pallets: u32,
    pub damaged: u32,
    /// Boxes set in their row in the container yard.
    #[serde(default)]
    pub boxes: u32,
    /// Boxes put on trucks at the gate, and that left by train.
    #[serde(default)]
    pub trucked: u32,
    #[serde(default)]
    pub railed: u32,
    /// Pallets that left the warehouse by truck.
    #[serde(default)]
    pub warehoused: u32,
    /// Ships fuelled from the bunker barge.
    #[serde(default)]
    pub bunkered: u32,
    /// Broken cranes fixed (M31).
    #[serde(default)]
    pub repairs: u32,
    /// Passes checked at the gate house, forged ones caught, and boxes
    /// taken on forged passes (M33).
    #[serde(default)]
    pub checks: u32,
    #[serde(default)]
    pub caught: u32,
    #[serde(default)]
    pub stolen: u32,
    /// Yard fires put out, and boxes burnt (M34).
    #[serde(default)]
    pub fires: u32,
    #[serde(default)]
    pub burnt: u32,
    /// Cars parked off the ferry, cars its own crew drove off, and ferries
    /// that called and left (M36).
    #[serde(default)]
    pub cars: u32,
    #[serde(default)]
    pub cars_lost: u32,
    #[serde(default)]
    pub ferries: u32,
    /// Crates of fish sold at the market (M37).
    #[serde(default)]
    pub crates: u32,
    /// Rides in the launch, and owners left to make their own way (M40).
    #[serde(default)]
    pub rides: u32,
    #[serde(default)]
    pub rides_lost: u32,
    /// The shunting yard (M41): wagons sent to their right track, and
    /// rough shunts.
    #[serde(default)]
    pub sorted: u32,
    #[serde(default)]
    pub rough: u32,
    /// Paid for building.
    pub built: i64,
    /// The mastery levels reached today.
    pub mastered: Vec<(Job, u8)>,
    /// The ships gone today, in the order they left.
    pub log: Vec<Logged>,
}

/// A ship that came and went today, for the port board.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Logged {
    pub name: String,
    pub coaster: bool,
    /// A feeder at the container berth.
    #[serde(default)]
    pub feeder: bool,
    /// What it paid, or None if it gave up.
    pub paid: Option<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "stage", rename_all = "snake_case")]
pub enum Stage {
    /// The day is on: boats come in until closing, and are worked.
    Working,
    /// The day is over and its summary is up, `since` steps ago.
    Summary { since: u32 },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Day {
    /// The first day is 1.
    pub number: u32,
    /// Steps since the day began.
    pub clock: u32,
    /// The clock steps at which boats are still due, earliest first.
    pub schedule: Vec<u32>,
    pub stage: Stage,
    pub stats: DayStats,
}

impl Day {
    /// Day `number`, its boats drawn from the RNG.
    /// Day `number`, its boats due at the usual gaps times `gaps`: closer
    /// for a port with a good name (`reputation::gaps`).
    pub fn new(number: u32, rng: &mut Rng, gaps: f32, tuning: &Tuning) -> Day {
        let schedule = plan_at(rng, gaps, tuning);
        Day { number, clock: 0, schedule, stage: Stage::Working, stats: DayStats::default() }
    }

    /// The day's length in steps.
    pub fn length(tuning: &Tuning) -> u32 {
        seconds(tuning.day.seconds).max(1)
    }

    /// Past closing time: no boat comes in or waits.
    pub fn closing(&self, tuning: &Tuning) -> bool {
        self.clock >= Day::length(tuning)
    }

    pub fn working(&self) -> bool {
        self.stage == Stage::Working
    }

    /// The tide, -1 at low water to 1 at high. It turns over the day, and each
    /// day starts at a different point of it.
    pub fn tide(&self, tuning: &Tuning) -> f32 {
        let t = self.clock as f32 / FRAMES_PER_SECOND as f32 / tuning.tide.period.max(1.0);
        let start = (self.number % 7) as f32 / 7.0;
        trig::sin(TAU * (t + start))
    }

    /// The time on the port's clock, as "09:40".
    pub fn time_text(&self, tuning: &Tuning) -> String {
        time_at(self.clock, tuning)
    }
}

/// The time on the port's clock at step `clock` of the day, as "09:40".
pub fn time_at(clock: u32, tuning: &Tuning) -> String {
    let share = (clock as f32 / Day::length(tuning) as f32).min(1.0);
    let span = (tuning.day.end_hour - tuning.day.start_hour) as f32 * 60.0;
    let minutes = tuning.day.start_hour * 60 + (share * span) as u32;
    // Shown in steps of ten minutes, as a harbor clock is read.
    format!("{:02}:{:02}", minutes / 60, minutes % 60 / 10 * 10)
}

/// When the day's boats come in: one after another at random gaps, sometimes
/// two close together, none after the last share of the day.
pub fn plan(rng: &mut Rng, tuning: &Tuning) -> Vec<u32> {
    plan_at(rng, 1.0, tuning)
}

/// As `plan`, with every gap between boats times `gaps`.
pub fn plan_at(rng: &mut Rng, gaps: f32, tuning: &Tuning) -> Vec<u32> {
    let day = &tuning.day;
    let last = day.seconds * day.last_at;
    let mut at = day.first_at;
    let mut out = Vec::new();
    while at <= last {
        out.push(seconds(at));
        at += gaps.max(0.1)
            * if rng.chance(day.pair_chance) {
                day.pair_gap
            } else {
                rng.range_f32(day.gap_min, day.gap_max.max(day.gap_min + 0.1))
            };
    }
    out
}

/// Takes the boats due by now off the schedule: how many come in this step.
pub fn due(day: &mut Day) -> usize {
    let n = day.schedule.iter().take_while(|at| **at <= day.clock).count();
    day.schedule.drain(..n);
    n
}
