//! Shipping-line contracts (M18). Once the east berth is open, each morning
//! with no contract running a shipping line offers one on the Ships tab:
//! from tomorrow, send the line's ships in from the outer anchorage within
//! their windows for a few days, for a bonus paid at the end of the last of
//! them. Since M25 the line's ships are the first to anchor each day and
//! every other one after it, so a harbor master can call them in ahead of
//! the rest. One of them sent in late, or left at anchor at the end of the
//! day, breaks it, and breaking it costs a forfeit.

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
    /// The line's own ships, by id, as they anchor (M25).
    #[serde(default)]
    pub ships: Vec<u32>,
    /// The day and how many ships have anchored on it so far, to pick out
    /// every other one.
    #[serde(default)]
    pub seen: (u32, u32),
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

    /// Ship `ship` anchored on day `day`: the first of the day is the
    /// line's, and every other one after it.
    pub fn anchored(&mut self, day: u32, ship: u32) {
        let Some(contract) = self.running.as_mut().filter(|c| c.covers(day)) else { return };
        if contract.seen.0 != day {
            contract.seen = (day, 0);
        }
        if contract.seen.1 % 2 == 0 {
            contract.ships.push(ship);
        }
        contract.seen.1 += 1;
    }

    /// Ship `ship` is one of the running contract's line's.
    pub fn is_line_ship(&self, ship: u32) -> bool {
        self.running.as_ref().is_some_and(|c| c.ships.contains(&ship))
    }

    /// Ship `ship` was sent in on day `day`, late or on time. Returns the
    /// forfeit if that broke the contract; other lines' ships change nothing.
    pub fn sent(&mut self, day: u32, ship: u32, late: bool) -> Option<i64> {
        let contract = self.running.as_mut().filter(|c| c.covers(day) && c.ships.contains(&ship))?;
        if late {
            return self.lose();
        }
        contract.on_time += 1;
        None
    }

    /// Ships `ships` were left at anchor at the end of day `day`: it breaks
    /// if any of them was the line's.
    pub fn left(&mut self, day: u32, ships: &[u32]) -> Option<i64> {
        self.running.as_ref().filter(|c| c.covers(day) && ships.iter().any(|s| c.ships.contains(s)))?;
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
    Contract {
        line,
        days,
        from: 0,
        to: 0,
        bonus: t.per_day * i64::from(days),
        forfeit: t.forfeit,
        on_time: 0,
        ships: Vec::new(),
        seen: (0, 0),
    }
}

/// The rail freight firms that offer haulage deals (M24).
pub const FIRMS: [&str; 5] = ["Northern Rail", "Iron Valley", "Midland Freight", "Coastway Rail", "Kestrel Haul"];

/// A rail freight firm's haulage deal (M24), offered once the railhead is
/// built: from tomorrow, put at least `boxes` on the trains each day for a
/// few days, for a bonus paid at the end of the last of them. A day that
/// rails fewer breaks it, and breaking it costs a forfeit.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Freight {
    /// Which of `FIRMS`.
    pub firm: usize,
    pub days: u32,
    /// Boxes to rail each day.
    pub boxes: u32,
    /// The first and last day it covers, once taken.
    pub from: u32,
    pub to: u32,
    pub bonus: i64,
    pub forfeit: i64,
}

impl Freight {
    pub fn name(&self) -> &'static str {
        FIRMS[self.firm % FIRMS.len()]
    }

    pub fn covers(&self, day: u32) -> bool {
        (self.from..=self.to).contains(&day)
    }
}

/// How a day's end went for a haulage deal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Haul {
    /// Its last day, kept: the bonus.
    Kept(i64),
    /// Too few boxes railed: the forfeit.
    Lost(i64),
}

/// The haulage deal on offer and running, kept from day to day.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Haulage {
    pub offer: Option<Freight>,
    pub running: Option<Freight>,
    /// How the last one ended, until the next morning. `Settled`'s line is
    /// the firm here.
    pub settled: Option<Settled>,
}

impl Haulage {
    /// Morning of day `day`: a fresh offer when none is running.
    pub fn morning(&mut self, day: u32, tuning: &Tuning) {
        self.settled = None;
        self.offer = if self.running.is_none() { Some(freight_offer(day, tuning)) } else { None };
    }

    /// Takes the offer, from tomorrow. False if there is none to take.
    pub fn take(&mut self, today: u32) -> bool {
        if self.running.is_some() {
            return false;
        }
        let Some(mut deal) = self.offer.take() else { return false };
        deal.from = today + 1;
        deal.to = today + deal.days;
        self.running = Some(deal);
        true
    }

    /// The end of day `day`, with `railed` boxes put on its trains.
    pub fn evening(&mut self, day: u32, railed: u32) -> Option<Haul> {
        let deal = self.running.as_ref().filter(|d| d.covers(day))?;
        if railed < deal.boxes {
            let deal = self.running.take()?;
            self.settled = Some(Settled::Lost { line: deal.firm, forfeit: deal.forfeit });
            return Some(Haul::Lost(deal.forfeit));
        }
        let deal = self.running.take_if(|d| d.to <= day)?;
        self.settled = Some(Settled::Kept { line: deal.firm, bonus: deal.bonus });
        Some(Haul::Kept(deal.bonus))
    }
}

/// Day `day`'s haulage offer: the same for the same day.
pub fn freight_offer(day: u32, tuning: &Tuning) -> Freight {
    let t = &tuning.freight;
    let mut rng = Rng::new(u64::from(day) * 4_256_233 + 91);
    let firm = rng.index(FIRMS.len());
    let days = (t.min_days + rng.index((t.max_days.saturating_sub(t.min_days) + 1) as usize) as u32).max(1);
    let boxes = (t.min_boxes + rng.index((t.max_boxes.saturating_sub(t.min_boxes) + 1) as usize) as u32).max(1);
    let bonus = t.per_box_day * i64::from(boxes * days);
    Freight { firm, days, boxes, from: 0, to: 0, bonus, forfeit: t.forfeit }
}
