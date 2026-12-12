//! Money: what a boat pays when it leaves, and the port's purse.

use serde::{Deserialize, Serialize};

use crate::boat::Boat;
use crate::{FRAMES_PER_SECOND, Tuning};

/// What one visit paid, line by line. Dollars.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bill {
    pub boat: u32,
    pub name: String,
    pub berth: i64,
    pub litres: u32,
    pub fuel: i64,
    pub tips: i64,
    pub quick: i64,
    pub spill: i64,
    /// Stores handed up, at their prices.
    pub stores: i64,
    /// Charged for lines that parted on the tide.
    pub parted: i64,
    /// Clean work, for mastery: lines caught clean and wrapped with no slip, a
    /// fill with no spill, stores handed up with no wrong item.
    pub clean_lines: u32,
    pub clean_fuel: bool,
    pub clean_items: u32,
    /// Seconds from reaching the berth to the last line cast off.
    pub turnaround: u32,
    pub total: i64,
}

/// The port's money and its last few bills.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct Ledger {
    pub money: i64,
    /// The newest last, at most `KEPT`.
    pub bills: Vec<Bill>,
}

impl Ledger {
    pub const KEPT: usize = 8;

    pub fn pay(&mut self, bill: Bill) {
        self.money += bill.total;
        self.bills.push(bill);
        if self.bills.len() > Self::KEPT {
            self.bills.remove(0);
        }
    }

    pub fn last(&self) -> Option<&Bill> {
        self.bills.last()
    }
}

/// The bill for a boat whose lines are cast off.
pub fn bill(boat: &Boat, tuning: &Tuning) -> Bill {
    let pay = &tuning.pay;
    let litres = boat.sold.round() as u32;
    let fuel = i64::from(litres) * pay.fuel_price;
    let clean = boat.lines.iter().filter(|line| line.clean && line.slips == 0).count() as u32;
    let tips = i64::from(clean) * pay.clean_line_tip;
    let frames = boat.cast_off_at.saturating_sub(boat.berthed_at);
    let turnaround = (frames / FRAMES_PER_SECOND) as u32;
    let quick = if (frames as f32) <= pay.quick_seconds * FRAMES_PER_SECOND as f32 {
        pay.quick_bonus
    } else {
        0
    };
    let spill = (boat.spilled.round() as i64) * pay.spill_cost;
    let berth = pay.berth_fee;
    let stores: i64 = boat.delivered.iter().map(|item| item.price(tuning)).sum();
    let parted = i64::from(boat.parted) * pay.parted_cost;
    let clean_items = if boat.wrong_items == 0 { boat.delivered.len() as u32 } else { 0 };
    Bill {
        boat: boat.id,
        name: boat.name.clone(),
        berth,
        litres,
        fuel,
        tips,
        quick,
        spill,
        stores,
        parted,
        clean_lines: clean,
        clean_fuel: boat.wants_fuel && boat.fueled && boat.spilled == 0.0,
        clean_items,
        turnaround,
        total: berth + fuel + tips + quick + stores - spill - parted,
    }
}
