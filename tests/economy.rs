//! What a boat pays.

mod common;

use common::at;
use port::economy::{Ledger, bill};
use port::{FRAMES_PER_SECOND, Tuning};

#[test]
fn the_bill_adds_berth_fuel_tips_and_bonus_and_takes_off_the_spill() {
    let world = at("fueled");
    let mut boat = world.boat().cloned().unwrap();
    let tuning = Tuning::default();
    let pay = &tuning.pay;
    boat.sold = 60.4;
    boat.spilled = 2.6;
    boat.lines[0].clean = true;
    boat.lines[1].clean = true;
    boat.lines[1].slips = 1;
    boat.berthed_at = 100;
    boat.cast_off_at = 100 + 30 * FRAMES_PER_SECOND;
    let b = bill(&boat, &tuning);
    assert_eq!(b.litres, 60);
    assert_eq!(b.fuel, 60 * pay.fuel_price);
    assert_eq!(b.tips, pay.clean_line_tip, "a line with a slip earns no tip");
    assert_eq!(b.quick, pay.quick_bonus);
    assert_eq!(b.spill, 3 * pay.spill_cost);
    assert_eq!(b.total, pay.berth_fee + b.fuel + b.tips + b.quick - b.spill);
    assert_eq!(b.turnaround, 30);
}

#[test]
fn a_slow_turnaround_earns_no_bonus() {
    let world = at("fueled");
    let mut boat = world.boat().cloned().unwrap();
    let tuning = Tuning::default();
    boat.berthed_at = 0;
    boat.cast_off_at = ((tuning.pay.quick_seconds + 1.0) * FRAMES_PER_SECOND as f32) as u64;
    assert_eq!(bill(&boat, &tuning).quick, 0);
}

#[test]
fn the_ledger_keeps_the_last_few_bills_and_every_dollar() {
    let world = at("fueled");
    let boat = world.boat().cloned().unwrap();
    let tuning = Tuning::default();
    let mut ledger = Ledger::default();
    let one = bill(&boat, &tuning);
    for _ in 0..(Ledger::KEPT + 3) {
        ledger.pay(one.clone());
    }
    assert_eq!(ledger.bills.len(), Ledger::KEPT);
    assert_eq!(ledger.money, one.total * (Ledger::KEPT as i64 + 3));
}
