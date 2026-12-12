//! Hires: people who work a job you have mastered, on the pier beside you.
//!
//! A hire plays the job by the same rules as you: their input comes from the
//! autopilot, limited to their job, and the job's own code judges it. Their
//! care sets how often they are late to press or to let go, and a late press
//! slips a wrap or misses a catch, a late let-go spills fuel.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::mastery::{Job, TOP};
use crate::worker::Worker;
use crate::{Tuning, seconds};

/// First names on offer, five for each job so two hires never share one.
pub const NAMES: [&str; 55] = [
    "Ana", "Bram", "Cleo", "Dov", "Esme", "Finn", "Gus", "Hana", "Ivo", "Jude", "Kit", "Lev", "Mo",
    "Nell", "Otto", "Pia", "Quin", "Rosa", "Sol", "Tam", "Uma", "Vic", "Wren", "Yan", "Zed",
    "Abe", "Bea", "Cy", "Dot", "Eli", "Fay", "Gil", "Ida", "Jo", "Kai",
    "Lu", "Max", "Noa", "Oli", "Pip", "Ray", "Sam", "Tess", "Vin", "Zoe",
    "Ari", "Bo", "Cass", "Dex", "Edi", "Gem", "Hal", "Ines", "Jem", "Kip",
];

/// A person hired for a job, as the save keeps them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hand {
    pub name: String,
    pub job: Job,
    /// 0 to 1: how rarely they fumble. The best hand is still not perfect.
    pub care: f32,
    /// Paid at the end of each day they work.
    pub wage: i64,
}

/// A change of `a` a hire is slow to make: kept back `left` more steps, then
/// made all the same.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Late {
    pub a: bool,
    pub left: u32,
}

/// A hand at work on the pier today.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Hire {
    pub hand: Hand,
    pub worker: Worker,
    /// `a` as it was last step.
    pub prev_a: bool,
    pub late: Option<Late>,
    /// Their own luck, so a careless hand does not change which boats come.
    pub rng: Rng,
}

/// Where a hire waits when there is nothing to do.
pub fn home(job: Job) -> Vec2 {
    match job {
        Job::Lines => vec2(150.0, 116.0),
        Job::Fuel => vec2(62.0, 128.0),
        Job::Stores => vec2(222.0, 140.0),
        Job::Lashing => vec2(476.0, 126.0),
        Job::Forklift => crate::layout::FORKLIFT_HOME + vec2(0.0, -14.0),
        Job::Crane => vec2(crate::layout::terminal::CRANE_HOME - 22.0, 116.0),
        Job::Tractor => crate::layout::terminal::TRACTOR_HOME + vec2(0.0, -14.0),
        Job::Pilot => crate::layout::deep::PILOT_STATION + vec2(-10.0, 6.0),
        Job::Tug => crate::layout::deep::TUG_STAIR + vec2(12.0, 4.0),
        Job::Reefer => crate::layout::terminal::slot(0, 5) + vec2(0.0, -12.0),
        Job::Customs => crate::layout::terminal::slot(0, 9) + vec2(0.0, -12.0),
    }
}

/// The one person on offer for a job at the end of day `day`: the same for
/// the same day, so a save and a replay show the same face.
pub fn candidate(job: Job, day: u32, tuning: &Tuning) -> Hand {
    let mut rng = Rng::new(u64::from(day) * 7919 + job.index() as u64 * 104_729 + 17);
    let name = NAMES[job.index() * 5 + rng.index(5)].to_string();
    let crew = &tuning.crew;
    let care = rng.range_f32(crew.care_min, crew.care_max);
    let wage = crew.wage_base + (care * crew.wage_care as f32).round() as i64;
    Hand { name, job, care, wage }
}

/// Whether a job can be hired for: mastered to the top.
pub fn can_hire(level: u8) -> bool {
    level >= TOP
}

/// The hands turned out on the morning of day `day`, each at their place.
pub fn turn_out(crew: &[Hand], day: u32) -> Vec<Hire> {
    crew.iter()
        .enumerate()
        .map(|(k, hand)| Hire {
            hand: hand.clone(),
            worker: Worker::at(home(hand.job)),
            prev_a: false,
            late: None,
            rng: Rng::new(u64::from(day) * 6151 + k as u64 * 389 + 3),
        })
        .collect()
}

/// The hire's input for this step, from what a good hand would do: a careless
/// hand is now and then late to press or to let go.
pub fn fumble(hire: &mut Hire, wanted: Input, tuning: &Tuning) -> Input {
    let mut input = wanted;
    if let Some(late) = hire.late {
        if late.left > 0 {
            hire.late = Some(Late { a: late.a, left: late.left - 1 });
            input.a = hire.prev_a;
        } else {
            input.a = late.a;
            hire.late = None;
        }
    } else if wanted.a != hire.prev_a && hire.rng.chance((1.0 - hire.hand.care) * tuning.crew.fumble) {
        let lo = seconds(tuning.crew.late_min) as i32;
        let hi = seconds(tuning.crew.late_max) as i32;
        hire.late = Some(Late { a: wanted.a, left: hire.rng.range_i32(lo, hi.max(lo + 1)) as u32 });
        input.a = hire.prev_a;
    }
    hire.prev_a = input.a;
    input
}

/// The day's wages of the hands who worked.
pub fn wages(hires: &[Hire]) -> i64 {
    hires.iter().map(|hire| hire.hand.wage).sum()
}
