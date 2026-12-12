//! Goals (M35): a ladder from the first rope on the pier to the whole port
//! built, one goal at a time. The current goal shows on the port board's
//! Goals tab and while the pier is quiet; meeting it pays a bonus and puts
//! up the next. Each is a check on the port as it stands, so a goal already
//! met when it comes up is ticked off at once.

use crate::mastery::Job;
use crate::port::{Build, Project};
use crate::{Event, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    TieOff,
    Fuel,
    Stores,
    Hire,
    Quay,
    Locks,
    Pallets,
    Berth,
    Crane,
    Tractor,
    FourStars,
    Basin,
    Pilot,
    Tug,
    Gate,
    Trucks,
    East,
    TenHands,
    Mega,
    FiveStars,
    Everything,
}

impl Goal {
    pub const ALL: [Goal; 21] = [
        Goal::TieOff,
        Goal::Fuel,
        Goal::Stores,
        Goal::Hire,
        Goal::Quay,
        Goal::Locks,
        Goal::Pallets,
        Goal::Berth,
        Goal::Crane,
        Goal::Tractor,
        Goal::FourStars,
        Goal::Basin,
        Goal::Pilot,
        Goal::Tug,
        Goal::Gate,
        Goal::Trucks,
        Goal::East,
        Goal::TenHands,
        Goal::Mega,
        Goal::FiveStars,
        Goal::Everything,
    ];

    /// Its name on the board and in the hint line: at most 18 characters.
    pub fn name(self) -> &'static str {
        match self {
            Goal::TieOff => "Tie off a boat",
            Goal::Fuel => "Fuel a boat",
            Goal::Stores => "Hand up stores",
            Goal::Hire => "Hire a hand",
            Goal::Quay => "Build the quay",
            Goal::Locks => "Free 4 locks",
            Goal::Pallets => "Yard 8 pallets",
            Goal::Berth => "Build a box berth",
            Goal::Crane => "Crane 8 boxes",
            Goal::Tractor => "Row 6 boxes",
            Goal::FourStars => "Earn 4 stars",
            Goal::Basin => "Open the basin",
            Goal::Pilot => "Pilot a Panamax",
            Goal::Tug => "Tug a Panamax in",
            Goal::Gate => "Build the gate",
            Goal::Trucks => "Load 6 trucks",
            Goal::East => "Build east berth",
            Goal::TenHands => "Hire 10 hands",
            Goal::Mega => "Dredge for a ULCV",
            Goal::FiveStars => "Earn 5 stars",
            Goal::Everything => "Build it all",
        }
    }

    /// How to meet it, for the bottom of the board: at most 39 characters.
    pub fn how(self) -> &'static str {
        match self {
            Goal::TieOff => "Put both of a boat's lines on bollards.",
            Goal::Fuel => "Fill a boat that wants fuel, no spill.",
            Goal::Stores => "Hand a boat the stores it asks for.",
            Goal::Hire => "Master a job, then hire on Crew.",
            Goal::Quay => "On the Build tab, once you can pay.",
            Goal::Locks => "Free a coaster's locks with no miss.",
            Goal::Pallets => "Forklift pallets from the apron.",
            Goal::Berth => "The container berth, on Build.",
            Goal::Crane => "Set boxes down with the load still.",
            Goal::Tractor => "Drive boxes to their yard rows.",
            Goal::FourStars => "Serve ships well and on time.",
            Goal::Basin => "Dredge the basin for Panamaxes.",
            Goal::Pilot => "Bring one up the channel, no touch.",
            Goal::Tug => "Push one alongside, no hard hit.",
            Goal::Gate => "Trucks then take boxes, for pay.",
            Goal::Trucks => "Reach stacker: box on each truck.",
            Goal::East => "A second deep berth, on Build.",
            Goal::TenHands => "Ten hired hands on the Crew tab.",
            Goal::Mega => "Dredge the east berth to 17 m.",
            Goal::FiveStars => "The best name on the coast.",
            Goal::Everything => "Every row on the Build tab built.",
        }
    }

    /// The bonus for meeting it.
    pub fn reward(self) -> i64 {
        match self {
            Goal::TieOff | Goal::Fuel | Goal::Stores => 50,
            Goal::Hire => 100,
            Goal::Quay | Goal::Locks | Goal::Pallets => 200,
            Goal::Berth | Goal::Crane | Goal::Tractor | Goal::FourStars => 400,
            Goal::Basin | Goal::Pilot | Goal::Tug | Goal::Gate | Goal::Trucks => 800,
            Goal::East | Goal::TenHands => 1500,
            Goal::Mega | Goal::FiveStars => 3000,
            Goal::Everything => 10_000,
        }
    }

    /// How far along it is, out of how many.
    pub fn progress(self, world: &World) -> (u32, u32) {
        let done = |job: Job| world.mastery.done[job.index()];
        let built = |p: Project| u32::from(world.port.build(p) == Build::Done);
        let stars = crate::reputation::stars(world.port.reputation.0);
        match self {
            Goal::TieOff => (done(Job::Lines), 2),
            Goal::Fuel => (done(Job::Fuel), 1),
            Goal::Stores => (done(Job::Stores), 1),
            Goal::Hire => (world.crew.len() as u32, 1),
            Goal::Quay => (built(Project::Quay), 1),
            Goal::Locks => (done(Job::Lashing), 4),
            Goal::Pallets => (done(Job::Forklift), 8),
            Goal::Berth => (built(Project::Berth), 1),
            Goal::Crane => (done(Job::Crane), 8),
            Goal::Tractor => (done(Job::Tractor), 6),
            Goal::FourStars => (stars, 4),
            Goal::Basin => (built(Project::Basin), 1),
            Goal::Pilot => (done(Job::Pilot), 1),
            Goal::Tug => (done(Job::Tug), 1),
            Goal::Gate => (built(Project::Gate), 1),
            Goal::Trucks => (done(Job::Stacker), 6),
            Goal::East => (built(Project::East), 1),
            Goal::TenHands => (world.crew.len() as u32, 10),
            Goal::Mega => (built(Project::Mega), 1),
            Goal::FiveStars => (stars, 5),
            Goal::Everything => (Project::ALL.iter().map(|p| built(*p)).sum(), Project::ALL.len() as u32),
        }
    }

    pub fn met(self, world: &World) -> bool {
        let (have, need) = self.progress(world);
        have >= need
    }
}

/// The goal being worked towards, if any are left.
pub fn current(world: &World) -> Option<Goal> {
    Goal::ALL.get(world.port.goals as usize).copied()
}

/// Ticks off the current goal if it is met, paying its bonus: one a step,
/// so each gets its own word.
pub fn check(world: &mut World, events: &mut Vec<Event>) {
    let Some(goal) = current(world) else { return };
    if !goal.met(world) {
        return;
    }
    let reward = goal.reward();
    world.ledger.money += reward;
    world.day.stats.earned += reward;
    world.port.goals += 1;
    events.push(Event::GoalMet { goal: world.port.goals - 1, reward });
}
