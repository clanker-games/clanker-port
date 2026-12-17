//! Mastery: each job's count of clean work, and the level 0 to 3 it gives.
//! Only clean work counts: a line caught out of the air and wrapped with no
//! slip, a fill with no spill, stores handed up with no wrong item. Level 3 in
//! a job lets you hire someone for it (M3). The quay's jobs, lashing and the
//! forklift, count a lock freed with no miss and a pallet set down gently.

use serde::{Deserialize, Serialize};

use crate::economy::Bill;
use crate::{Event, Tuning};

/// How many jobs there are.
pub const JOBS: usize = Job::ALL.len();

/// The highest level.
pub const TOP: u8 = 3;

/// The longest line of a job's guide, to fit its card.
pub const GUIDE_WIDTH: usize = 36;

/// A job on the pier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    Lines,
    Fuel,
    Stores,
    Lashing,
    Forklift,
    Crane,
    Tractor,
    Pilot,
    Tug,
    Reefer,
    Customs,
    /// The reach stacker: boxes from the yard onto the trucks at the gate.
    Stacker,
    /// The bunker barge: fuel for the ships at the berths (M30).
    Bunker,
    /// The fitter: quay cranes that break down (M31).
    Fitter,
    /// The gate clerk: passes checked at the truck gate (M33).
    Clerk,
    /// The fire warden: yard fires (M34).
    Fire,
    /// The car driver: cars off the ferry, parked in the car park (M36).
    Ferry,
    /// The fish porter: crates off the boats to the market (M37).
    Fish,
    /// The boatman: owners to and from their yachts in the launch (M40).
    Launch,
    /// The shunter: rakes sorted in the shunting yard (M41).
    Shunter,
}

impl Job {
    pub const ALL: [Job; 20] = [
        Job::Lines,
        Job::Fuel,
        Job::Stores,
        Job::Lashing,
        Job::Forklift,
        Job::Crane,
        Job::Tractor,
        Job::Pilot,
        Job::Tug,
        Job::Reefer,
        Job::Customs,
        Job::Stacker,
        Job::Bunker,
        Job::Fitter,
        Job::Clerk,
        Job::Fire,
        Job::Ferry,
        Job::Fish,
        Job::Launch,
        Job::Shunter,
    ];

    /// With the deep basin and no reefer points.
    pub const DEEP: [Job; 12] = [
        Job::Lines,
        Job::Fuel,
        Job::Stores,
        Job::Lashing,
        Job::Forklift,
        Job::Crane,
        Job::Tractor,
        Job::Pilot,
        Job::Tug,
        Job::Customs,
        Job::Fitter,
        Job::Fire,
    ];

    /// The container berth's, with reefer points and no deep basin.
    pub const TERMINAL_REEFER: [Job; 10] = [
        Job::Lines,
        Job::Fuel,
        Job::Stores,
        Job::Lashing,
        Job::Forklift,
        Job::Crane,
        Job::Tractor,
        Job::Reefer,
        Job::Fitter,
        Job::Fire,
    ];
    /// Every job up to the container berth, before the deep basin.
    pub const TERMINAL: [Job; 9] = [
        Job::Lines,
        Job::Fuel,
        Job::Stores,
        Job::Lashing,
        Job::Forklift,
        Job::Crane,
        Job::Tractor,
        Job::Fitter,
        Job::Fire,
    ];
    /// The pier's and the small quay's jobs, before the container berth.
    pub const QUAY: [Job; 5] = [Job::Lines, Job::Fuel, Job::Stores, Job::Lashing, Job::Forklift];
    /// The pier's jobs, the only ones until the small quay is built.
    pub const PIER: [Job; 3] = [Job::Lines, Job::Fuel, Job::Stores];

    pub fn index(self) -> usize {
        match self {
            Job::Lines => 0,
            Job::Fuel => 1,
            Job::Stores => 2,
            Job::Lashing => 3,
            Job::Forklift => 4,
            Job::Crane => 5,
            Job::Tractor => 6,
            Job::Pilot => 7,
            Job::Tug => 8,
            Job::Reefer => 9,
            Job::Customs => 10,
            Job::Stacker => 11,
            Job::Bunker => 12,
            Job::Fitter => 13,
            Job::Clerk => 14,
            Job::Fire => 15,
            Job::Ferry => 16,
            Job::Fish => 17,
            Job::Launch => 18,
            Job::Shunter => 19,
        }
    }

    /// Work on the small quay, not the pier.
    pub fn on_quay(self) -> bool {
        matches!(self, Job::Lashing | Job::Forklift)
    }

    /// Work at the container berth.
    pub fn at_terminal(self) -> bool {
        matches!(self, Job::Crane | Job::Tractor | Job::Reefer | Job::Customs | Job::Stacker)
    }

    /// Work on the water, bringing a Panamax in.
    pub fn on_water(self) -> bool {
        matches!(self, Job::Pilot | Job::Tug)
    }

    /// The job's name on screen.
    pub fn name(self) -> &'static str {
        match self {
            Job::Lines => "Linesman",
            Job::Fuel => "Fuel",
            Job::Stores => "Chandler",
            Job::Lashing => "Lashing",
            Job::Forklift => "Forklift",
            Job::Crane => "Crane",
            Job::Tractor => "Tractor",
            Job::Pilot => "Pilot",
            Job::Tug => "Tug",
            Job::Reefer => "Reefer",
            Job::Customs => "Customs",
            Job::Stacker => "Stacker",
            Job::Bunker => "Bunker",
            Job::Fitter => "Fitter",
            Job::Clerk => "Gate",
            Job::Fire => "Fire",
            Job::Ferry => "Ferry",
            Job::Fish => "Fish",
            Job::Launch => "Launch",
            Job::Shunter => "Shunter",
        }
    }

    /// The hand you hire for it.
    pub fn hand_name(self) -> &'static str {
        match self {
            Job::Lines => "Linesman",
            Job::Fuel => "Fuel hand",
            Job::Stores => "Chandler",
            Job::Lashing => "Lasher",
            Job::Forklift => "Driver",
            Job::Crane => "Crane driver",
            Job::Tractor => "Trucker",
            Job::Pilot => "Pilot",
            Job::Tug => "Tug skipper",
            Job::Reefer => "Reefer tech",
            Job::Customs => "Inspector",
            Job::Stacker => "Stacker driver",
            Job::Bunker => "Barge hand",
            Job::Fitter => "Fitter",
            Job::Clerk => "Gate clerk",
            Job::Fire => "Fire warden",
            Job::Ferry => "Car driver",
            Job::Fish => "Fish porter",
            Job::Launch => "Boatman",
            Job::Shunter => "Shunter",
        }
    }

    /// How the job is done and what counts toward its mastery: the lines of
    /// its card on the Crew tab, each at most `GUIDE_WIDTH` characters.
    pub fn guide(self) -> &'static [&'static str] {
        match self {
            Job::Lines => &[
                "A boat in throws its lines ashore.",
                "Stand by the bollard it names, and",
                "Z as the line lands to catch it.",
                "Then Z in the green to wrap it.",
                "Counts: a line caught from the air",
                "and wrapped with no slip.",
            ],
            Job::Fuel => &[
                "Take the nozzle at the pump, walk",
                "the hose to the yellow mark by the",
                "boat, and hold Z to fill its tank.",
                "Let go as the gauge meets the line.",
                "Counts: a tank filled with no spill.",
            ],
            Job::Stores => &[
                "A moored boat names what it wants.",
                "Z at the shed's bin to take it, then",
                "Z by the crew to hand it up.",
                "Counts: each item handed up that",
                "was on its order.",
            ],
            Job::Lashing => &[
                "A coaster's boxes are locked down.",
                "Stand at each lock's mark: a light",
                "runs along it. Z as it crosses the",
                "lock frees it.",
                "Counts: a lock freed with no miss.",
            ],
            Job::Forklift => &[
                "Z by the forklift to climb on. Drive",
                "the forks to a pallet, Z to lift it,",
                "take it to a free yard slot, slow",
                "right down, and Z to set it down.",
                "Counts: a pallet set down gently.",
            ],
            Job::Crane => &[
                "Climb the crane at its ladder. Run",
                "out over a bay, Z to pick up a box,",
                "bring it in over the lane, and let",
                "the swing die before each Z.",
                "Counts: a box set down still.",
            ],
            Job::Tractor => &[
                "Climb on the tractor. Drive up to a",
                "box in the lane and Z to load it,",
                "then take it to a slot in the row on",
                "its tag, slow down, and Z.",
                "Counts: a box set in its row whole.",
            ],
            Job::Pilot => &[
                "Board at the pilot post. Left goes",
                "ahead, right astern, up/down steer.",
                "The tide sets her north: lean into",
                "it. Stop the mark under her middle",
                "between the two yellow buoys.",
                "Counts: a ship in touching no bank.",
            ],
            Job::Tug => &[
                "Take the tug at its stair. Get on",
                "the ship's sea side and push: at its",
                "high end to turn it flat, amidships",
                "to bring it in. Ease off near the",
                "quay and let it settle on the mark.",
                "Counts: a ship in with no hard hit.",
            ],
            Job::Reefer => &[
                "Reefers are boxes that need power.",
                "Once one is set in the yard, walk",
                "to it and Z to plug it in.",
                "Counts: a reefer plugged in before",
                "its cargo warms.",
            ],
            Job::Customs => &[
                "Customs flags some boxes. Walk to a",
                "flagged box in the yard and hold Z",
                "until the bar is full.",
                "Counts: each flagged box cleared.",
            ],
            Job::Stacker => &[
                "Trucks park in the bays for boxes.",
                "Climb the stacker, Z by a yard box",
                "to lift it, drive to the truck, slow",
                "down, Z. A rail box goes on a wagon.",
                "Counts: a truck loaded while its bar",
                "is still green, or a wagon loaded.",
            ],
            Job::Bunker => &[
                "Board the barge at its stair. Steer",
                "to the yellow flag on a ship that",
                "wants fuel, slow down, hold Z to",
                "pump. Refill at the barge's mooring.",
                "Counts: a ship fuelled, no bump.",
            ],
            Job::Fitter => &[
                "A crane breaks down now and then.",
                "Go to its ladder: a needle swings.",
                "Z when it is in the green, for each",
                "part, until the crane is fixed.",
                "Counts: a crane fixed, none wasted.",
            ],
            Job::Clerk => &[
                "Trucks stop at the gate house. Read",
                "the pass against the plate: Z waves",
                "a good one in, X turns away a",
                "forged one, a letter off the plate.",
                "Counts: each pass judged rightly.",
            ],
            Job::Fire => &[
                "Now and then a yard box takes fire.",
                "Take the extinguisher from the red",
                "cabinet, go to the box, hold Z to",
                "spray it until the fire is out.",
                "Counts: a fire out before it is",
                "half burnt.",
            ],
            Job::Ferry => &[
                "When the ferry is in, Z by a car at",
                "the ramp to drive it off. Park it in",
                "a free bay, square and upright, Z.",
                "Counts: a car parked neatly.",
            ],
            Job::Fish => &[
                "A boat with fish has crates aboard.",
                "Z at its hatch to take a crate, then",
                "hurry to the market stall and Z.",
                "Counts: a crate sold fresh, brought",
                "within a few seconds.",
            ],
            Job::Launch => &[
                "Yacht owners want rides. Take the",
                "launch, drive by a yacht's stern,",
                "stop, Z to take them aboard, then",
                "back to the stair and Z to land.",
                "Counts: each rider landed.",
            ],
            Job::Shunter => &[
                "Push the rake to the points, up/down",
                "to set them, Z to let a wagon roll.",
                "Flats to a siding, vans and tanks to",
                "the hold. Push flats to the mark.",
                "Coal and water at the spur: hold Z.",
                "Counts: a wagon sorted, no bump.",
            ],
        }
    }

    /// The clean jobs each level takes, in total.
    pub fn levels(self, tuning: &Tuning) -> [u32; 3] {
        match self {
            Job::Lines => tuning.mastery.lines,
            Job::Fuel => tuning.mastery.fuel,
            Job::Stores => tuning.mastery.stores,
            Job::Lashing => tuning.mastery.lashing,
            Job::Forklift => tuning.mastery.forklift,
            Job::Crane => tuning.mastery.crane,
            Job::Tractor => tuning.mastery.tractor,
            Job::Pilot => tuning.mastery.pilot,
            Job::Tug => tuning.mastery.tug,
            Job::Reefer => tuning.mastery.reefer,
            Job::Customs => tuning.mastery.customs,
            Job::Stacker => tuning.mastery.stacker,
            Job::Bunker => tuning.mastery.bunker,
            Job::Fitter => tuning.mastery.fitter,
            Job::Clerk => tuning.mastery.clerk,
            Job::Fire => tuning.mastery.fire,
            Job::Ferry => tuning.mastery.ferry,
            Job::Fish => tuning.mastery.fish,
            Job::Launch => tuning.mastery.launch,
            Job::Shunter => tuning.mastery.shunter,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mastery {
    /// Clean jobs done, by `Job::index`. An older save holds fewer: three
    /// before the quay, five before the container berth, seven before the deep basin; the rest
    /// start at none.
    #[serde(deserialize_with = "padded")]
    pub done: [u32; JOBS],
}

/// Reads a count per job, padding a shorter list from an older save.
fn padded<'de, D: serde::Deserializer<'de>>(d: D) -> Result<[u32; JOBS], D::Error> {
    let list: Vec<u32> = Vec::deserialize(d)?;
    let mut done = [0; JOBS];
    for (k, n) in list.into_iter().take(JOBS).enumerate() {
        done[k] = n;
    }
    Ok(done)
}

impl Mastery {
    pub fn level(&self, job: Job, tuning: &Tuning) -> u8 {
        let done = self.done[job.index()];
        job.levels(tuning).iter().filter(|need| done >= **need).count() as u8
    }

    /// Clean jobs done, and the count the next level takes (None at the top).
    pub fn progress(&self, job: Job, tuning: &Tuning) -> (u32, Option<u32>) {
        let level = self.level(job, tuning);
        let next = job.levels(tuning).get(usize::from(level)).copied();
        (self.done[job.index()], next)
    }

    /// Counts `n` clean jobs, and says so when a level is reached.
    pub fn credit(&mut self, job: Job, n: u32, tuning: &Tuning, events: &mut Vec<Event>) {
        if n == 0 {
            return;
        }
        let before = self.level(job, tuning);
        self.done[job.index()] += n;
        let after = self.level(job, tuning);
        if after > before {
            events.push(Event::MasteryUp { job, level: after });
        }
    }

    /// Counts the clean work of a visit, from its bill.
    pub fn credit_visit(&mut self, bill: &Bill, tuning: &Tuning, events: &mut Vec<Event>) {
        self.credit(Job::Lines, bill.clean_lines, tuning, events);
        self.credit(Job::Fuel, u32::from(bill.clean_fuel), tuning, events);
        self.credit(Job::Stores, bill.clean_items, tuning, events);
    }
}
