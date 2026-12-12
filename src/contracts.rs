//! Shipping-line contracts (M18). Once the east berth is open, each morning
//! with no contract running a shipping line offers one on the Ships tab:
//! from tomorrow, send every ship in from the outer anchorage within its
//! window for a few days, for a bonus paid at the end of the last of them.
//! A ship sent in late, or left at anchor at the end of the day, breaks it,
//! and breaking it costs a forfeit.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Tuning;

/// The lines that offer contracts.
pub const NAMES: [&str; 6] = ["Ardent Line", "Blue Anchor", "Grey Heron", "Saltmarsh Co", "Orca Lines", "Westwind"];

/// A line's offer, or a contract taken.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contract {
    /// Which of `NAMES`.
    pub line: usize,
    pub days: u32,
    /// The first and last day it covers, once taken.
    pub from: u32,
    pub to: u32,
    pub bonus: i64,
    pub forfeit: i64,
    /// Ships sent in on time under it so far.
    pub on_time: u32,
}

impl Contract {
    pub fn name(&self) -> &'static str {
        NAMES[self.line % NAMES.len()]
    }

    /// The contract covers day `day`.
    pub fn covers(&self, day: u32) -> bool {
        (self.from..=self.to).contains(&day)
    }
}

/// How the last contract ended, for the board until the next morning.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Settled {
    Kept { line: usize, bonus: i64 },
    Lost { line: usize, forfeit: i64 },
}

/// The contracts on offer and running, kept from day to day.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Contracts {
    pub offer: Option<Contract>,
    pub running: Option<Contract>,
    pub settled: Option<Settled>,
}

impl Contracts {
    /// Morning of day `day`: a fresh offer when none is running.
    pub fn morning(&mut self, day: u32, tuning: &Tuning) {
        self.settled = None;
        self.offer = if self.running.is_none() { Some(offer(day, tuning)) } else { None };
    }

    /// Takes the offer, from tomorrow (day `today` + 1). False if there is
    /// none to take.
    pub fn take(&mut self, today: u32) -> bool {
        if self.running.is_some() {
            return false;
        }
        let Some(mut contract) = self.offer.take() else { return false };
        contract.from = today + 1;
        contract.to = today + contract.days;
        self.running = Some(contract);
        true
    }

    /// A ship was sent in on day `day`, late or on time. Returns the forfeit
    /// if that broke the contract.
    pub fn sent(&mut self, day: u32, late: bool) -> Option<i64> {
        let contract = self.running.as_mut().filter(|c| c.covers(day))?;
        if late {
            return self.lose();
        }
        contract.on_time += 1;
        None
    }

    /// A ship was left at anchor at the end of day `day`.
    pub fn left(&mut self, day: u32) -> Option<i64> {
        self.running.as_ref().filter(|c| c.covers(day))?;
        self.lose()
    }

    fn lose(&mut self) -> Option<i64> {
        let contract = self.running.take()?;
        self.settled = Some(Settled::Lost { line: contract.line, forfeit: contract.forfeit });
        Some(contract.forfeit)
    }

    /// The end of day `day`: the bonus, if that was the contract's last day
    /// and it held.
    pub fn evening(&mut self, day: u32) -> Option<i64> {
        let contract = self.running.take_if(|c| c.to <= day)?;
        self.settled = Some(Settled::Kept { line: contract.line, bonus: contract.bonus });
        Some(contract.bonus)
    }
}

/// Day `day`'s offer: the same for the same day.
pub fn offer(day: u32, tuning: &Tuning) -> Contract {
    let t = &tuning.contract;
    let mut rng = Rng::new(u64::from(day) * 7_919_311 + 17);
    let line = rng.index(NAMES.len());
    let days = (t.min_days + rng.index((t.max_days.saturating_sub(t.min_days) + 1) as usize) as u32).max(1);
    Contract { line, days, from: 0, to: 0, bonus: t.per_day * i64::from(days), forfeit: t.forfeit, on_time: 0 }
}
