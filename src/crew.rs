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

/// First names on offer, five for each job so two hires never share one,
/// and five each for the east berth's crane driver, trucker and stacker
/// driver; the stacker driver's own five come after them, then the
/// shunter's, then the second forklift driver's.
pub const NAMES: [&str; 125] = [
    "Ana", "Bram", "Cleo", "Dov", "Esme", "Finn", "Gus", "Hana", "Ivo", "Jude", "Kit", "Lev", "Mo",
    "Nell", "Otto", "Pia", "Quin", "Rosa", "Sol", "Tam", "Uma", "Vic", "Wren", "Yan", "Zed",
    "Abe", "Bea", "Cy", "Dot", "Eli", "Fay", "Gil", "Ida", "Jo", "Kai",
    "Lu", "Max", "Noa", "Oli", "Pip", "Ray", "Sam", "Tess", "Vin", "Zoe",
    "Ari", "Bo", "Cass", "Dex", "Edi", "Gem", "Hal", "Ines", "Jem", "Kip",
    "Lia", "Mags", "Ned", "Ona", "Per", "Rui", "Sky", "Teo", "Una", "Vee",
    "Ash", "Bix", "Cal", "Dru", "Eve",
    "Flo", "Gray", "Hux", "Isa", "Jax",
    "Koa", "Lark", "Mae", "Nico", "Orla",
    "Pell", "Rhea", "Tove", "Wes", "Yara",
    "Arlo", "Bree", "Cove", "Dain", "Elsa",
    "Finn", "Gus", "Hana", "Iris", "Joss",
    "Kes", "Lyle", "Moss", "Nye", "Odo",
    "Bryn", "Cato", "Dani", "Ezra", "Ford",
    "Abel", "Blythe", "Corin", "Darcy", "Enid",
    "Fern", "Greer", "Hope", "Ingo", "June",
    "Kester", "Lou", "Merle", "Noor", "Opal",
    "Petra", "Roan", "Rex", "Sal", "Tilda",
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
    /// Hired for the east berth's crane or tractor.
    #[serde(default)]
    pub east: bool,
    /// Which of the job's machines they are hired for, the first 0: the
    /// second forklift is 1, and so on. A save from before there were more
    /// than two says `second`, true or false.
    #[serde(default, alias = "second", deserialize_with = "unit_or_second")]
    pub unit: u8,
    /// Days they have worked here. Each one makes them a little steadier.
    #[serde(default)]
    pub days: u32,
}

/// Reads a hand's machine as its number, or as an older save's `second`.
fn unit_or_second<'de, D: serde::Deserializer<'de>>(from: D) -> Result<u8, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Either {
        Unit(u8),
        Second(bool),
    }
    Ok(match Either::deserialize(from)? {
        Either::Unit(unit) => unit,
        Either::Second(second) => u8::from(second),
    })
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
        Job::Fuel => crate::layout::at(62.0, 128.0),
        Job::Stores => crate::layout::at(222.0, 140.0),
        Job::Lashing => crate::layout::at(476.0, 126.0),
        Job::Forklift => crate::layout::FORKLIFT_HOME + vec2(0.0, -14.0),
        Job::Crane => vec2(crate::layout::terminal::CRANE_HOME - 22.0, 116.0),
        Job::Tractor => crate::layout::terminal::TRACTOR_HOME + vec2(0.0, -14.0),
        Job::Pilot => crate::layout::deep::PILOT_STATION + vec2(-10.0, 6.0),
        Job::Tug => crate::layout::deep::TUG_STAIR + vec2(12.0, 4.0),
        Job::Reefer => crate::layout::terminal::slot(0, 5) + vec2(0.0, -12.0),
        Job::Customs => crate::layout::terminal::slot(0, 9) + vec2(0.0, -12.0),
        Job::Stacker => crate::layout::gate::STACKER_HOME + vec2(0.0, -14.0),
        Job::Bunker => crate::bunker::STAIR + vec2(-12.0, 4.0),
        Job::Fitter => vec2(crate::layout::terminal::CRANE_HOME - 40.0, 116.0),
        Job::Clerk => crate::checks::BOOTH + vec2(-14.0, 0.0),
        Job::Fire => crate::fire::CABINET + vec2(-6.0, -12.0),
        Job::Ferry => crate::layout::ferry::RAMP_END + vec2(14.0, 6.0),
        Job::Fish => crate::layout::market::COUNTER + vec2(-14.0, 4.0),
        Job::Launch => crate::layout::launch::STAIR + vec2(12.0, 6.0),
        Job::Shunter => crate::layout::shunt::STEP + vec2(16.0, 0.0),
    }
}

/// Where a hand waits: an east berth hand at the east berth, and the driver
/// of a second forklift or a further stacker by it.
pub fn place(hand: &Hand) -> Vec2 {
    let dx = if hand.east { crate::layout::east::DX } else { 0.0 };
    let at = match (hand.job, hand.unit) {
        (_, 0) => home(hand.job),
        (Job::Stacker, unit) => crate::gate::home_of(unit) + vec2(0.0, 10.0),
        _ => home(hand.job) + vec2(0.0, crate::layout::SECOND_HOME.y - crate::layout::FORKLIFT_HOME.y),
    };
    at + vec2(dx, 0.0)
}

/// How many of a job's machines there are to hire a driver for, at the box
/// berth or the `east` one: the forklifts, and each berth's reach stackers.
pub fn units(port: &crate::port::Port, job: Job, east: bool) -> u8 {
    match job {
        Job::Forklift if !east && port.second_lift() => 2,
        Job::Stacker => port.stackers(),
        _ => 1,
    }
}

/// The one person on offer for a post: a job, at which berth, and which of
/// its machines.
pub fn on_offer(job: Job, east: bool, unit: u8, day: u32, tuning: &Tuning) -> Hand {
    match (east, unit) {
        (false, 0) => candidate(job, day, tuning),
        (true, 0) => east_candidate(job, day, tuning),
        _ => further_candidate(job, east, unit, day, tuning),
    }
}

/// The one person on offer for a job's second machine or a further one.
fn further_candidate(job: Job, east: bool, unit: u8, day: u32, tuning: &Tuning) -> Hand {
    let post = (u64::from(unit) - 1) * 2 + u64::from(east);
    let mut rng = Rng::new(u64::from(day) * 5303 + job.index() as u64 * 91_571 + post * 7_717 + 43);
    // The second forklift's five, then five for each further stacker.
    let pool = if job == Job::Stacker { 105 + 5 * post as usize } else { 100 };
    let name = NAMES[pool + rng.index(5)].to_string();
    Hand { unit, ..offer(name, job, east, &mut rng, tuning) }
}

/// The jobs the east berth hires its own hand for: the rest work both.
pub const EAST_JOBS: [Job; 3] = [Job::Crane, Job::Tractor, Job::Stacker];

/// The east berth's jobs on offer now: the stacker only once the gate is
/// built.
pub fn east_jobs(port: &crate::port::Port) -> Vec<Job> {
    let jobs = port.jobs();
    EAST_JOBS.into_iter().filter(|job| jobs.contains(job)).collect()
}

/// The one person on offer for a job at the end of day `day`: the same for
/// the same day, so a save and a replay show the same face.
pub fn candidate(job: Job, day: u32, tuning: &Tuning) -> Hand {
    let mut rng = Rng::new(u64::from(day) * 7919 + job.index() as u64 * 104_729 + 17);
    // The stacker driver came after the east berth's hands.
    let pool = match job {
        Job::Stacker => 70,
        Job::Shunter => 95,
        _ => job.index() * 5,
    };
    let name = NAMES[pool + rng.index(5)].to_string();
    offer(name, job, false, &mut rng, tuning)
}

/// The one person on offer for the east berth's crane or tractor.
pub fn east_candidate(job: Job, day: u32, tuning: &Tuning) -> Hand {
    let mut rng = Rng::new(u64::from(day) * 6271 + job.index() as u64 * 99_991 + 29);
    let pool = 55 + 5 * EAST_JOBS.iter().position(|j| *j == job).unwrap_or(0);
    let name = NAMES[pool + rng.index(5)].to_string();
    offer(name, job, true, &mut rng, tuning)
}

fn offer(name: String, job: Job, east: bool, rng: &mut Rng, tuning: &Tuning) -> Hand {
    let crew = &tuning.crew;
    let care = rng.range_f32(crew.care_min, crew.care_max);
    let wage = crew.wage_base + (care * crew.wage_care as f32).round() as i64;
    Hand { name, job, care, wage, east, unit: 0, days: 0 }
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
            worker: Worker::at(place(hand)),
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

/// At the end of a day, each hand who worked it is a day older in the job
/// and a little steadier, up to `care_top`. Their wage stays what was agreed.
pub fn learn(crew: &mut [Hand], hires: &[Hire], tuning: &Tuning) {
    for hand in crew.iter_mut() {
        if hires.iter().any(|hire| {
            hire.hand.name == hand.name && hire.hand.job == hand.job && hire.hand.east == hand.east && hire.hand.unit == hand.unit
        }) {
            hand.days += 1;
            if hand.care < tuning.crew.care_top {
                hand.care = (hand.care + tuning.crew.learn).min(tuning.crew.care_top);
            }
        }
    }
}

/// The day's wages of the hands who worked.
pub fn wages(hires: &[Hire]) -> i64 {
    hires.iter().map(|hire| hire.hand.wage).sum()
}
