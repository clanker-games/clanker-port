//! Mastery: each job's count of clean work, and the level 0 to 3 it gives.
//! Only clean work counts: a line caught out of the air and wrapped with no
//! slip, a fill with no spill, stores handed up with no wrong item. Level 3 in
//! a job lets you hire someone for it (M3).

use serde::{Deserialize, Serialize};

use crate::economy::Bill;
use crate::{Event, Tuning};

/// The highest level.
pub const TOP: u8 = 3;

/// A job on the pier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Job {
    Lines,
    Fuel,
    Stores,
}

impl Job {
    pub const ALL: [Job; 3] = [Job::Lines, Job::Fuel, Job::Stores];

    pub fn index(self) -> usize {
        match self {
            Job::Lines => 0,
            Job::Fuel => 1,
            Job::Stores => 2,
        }
    }

    /// The job's name on screen.
    pub fn name(self) -> &'static str {
        match self {
            Job::Lines => "Linesman",
            Job::Fuel => "Fuel",
            Job::Stores => "Chandler",
        }
    }

    /// The hand you hire for it.
    pub fn hand_name(self) -> &'static str {
        match self {
            Job::Lines => "Linesman",
            Job::Fuel => "Fuel hand",
            Job::Stores => "Chandler",
        }
    }

    /// The clean jobs each level takes, in total.
    pub fn levels(self, tuning: &Tuning) -> [u32; 3] {
        match self {
            Job::Lines => tuning.mastery.lines,
            Job::Fuel => tuning.mastery.fuel,
            Job::Stores => tuning.mastery.stores,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mastery {
    /// Clean jobs done, by `Job::index`.
    pub done: [u32; 3],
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
