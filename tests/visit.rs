//! Whole visits, played by the autopilot: a boat comes in, is tied off, fueled
//! and cast off, and pays; then the next comes.

mod common;

use std::fmt::Write as _;

use common::{play, play_until};
use engine::prelude::*;
use port::autopilot::next_input;
use port::{Event, Tuning, World};

fn paid(events: &[Event]) -> Vec<i64> {
    events.iter().filter_map(|e| match e { Event::Paid { amount, .. } => Some(*amount), _ => None }).collect()
}

#[test]
fn a_whole_visit_done_well_pays_berth_fuel_tips_and_the_quick_bonus() {
    let mut world = World::new(1, Tuning::default());
    let events = play_until(&mut world, 60 * 120, next_input, |w| !w.ledger.bills.is_empty());
    let bill = world.ledger.last().unwrap().clone();
    let pay = &world.tuning.pay;
    assert_eq!(bill.berth, pay.berth_fee);
    assert_eq!(bill.tips, 2 * pay.clean_line_tip, "both lines caught clean, no slips: {bill:?}");
    assert_eq!(bill.quick, pay.quick_bonus, "turnaround {}s: {bill:?}", bill.turnaround);
    assert_eq!(bill.spill, 0);
    assert!(bill.litres > 40, "{bill:?}");
    assert_eq!(bill.fuel, i64::from(bill.litres) * pay.fuel_price);
    assert_eq!(world.ledger.money, bill.total);
    assert_eq!(paid(&events), [bill.total]);

    // The order the jobs went in.
    let order: Vec<&str> = events
        .iter()
        .filter_map(|e| match e {
            Event::BoatBerthed { .. } => Some("berthed"),
            Event::Moored { .. } => Some("moored"),
            Event::Fueled { .. } => Some("fueled"),
            Event::BoatLeaving { .. } => Some("leaving"),
            Event::Paid { .. } => Some("paid"),
            _ => None,
        })
        .collect();
    assert_eq!(order, ["berthed", "moored", "fueled", "leaving", "paid"]);
}

#[test]
fn boats_keep_coming_and_three_visits_add_up() {
    let mut world = World::new(7, Tuning::default());
    let events = play_until(&mut world, 60 * 400, next_input, |w| w.ledger.bills.len() >= 3);
    let amounts = paid(&events);
    assert_eq!(amounts.len(), 3);
    assert_eq!(world.ledger.money, amounts.iter().sum::<i64>());
    let ids: Vec<u32> = world.ledger.bills.iter().map(|b| b.boat).collect();
    assert_eq!(ids, [0, 1, 2]);
}

#[test]
fn a_worker_who_stands_still_earns_nothing_and_the_boat_waits() {
    let mut world = World::new(1, Tuning::default());
    play(&mut world, 60 * 60, |_| Input::NONE);
    assert_eq!(world.ledger.money, 0);
    let boat = world.boat.as_ref().unwrap();
    assert_eq!(boat.phase, port::boat::Phase::AtBerth);
}

/// The autopilot's input as a script `sim` takes.
fn script_of(inputs: &[Input]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < inputs.len() {
        let mut j = i;
        while j < inputs.len() && inputs[j] == inputs[i] {
            j += 1;
        }
        let input = inputs[i];
        let mut names = Vec::new();
        for (on, name) in [
            (input.left, "left"),
            (input.right, "right"),
            (input.up, "up"),
            (input.down, "down"),
            (input.a, "a"),
            (input.b, "b"),
        ] {
            if on {
                names.push(name);
            }
        }
        let buttons = if names.is_empty() { "wait".to_string() } else { names.join("+") };
        let _ = write!(out, "{buttons}:{} ", j - i);
        i = j;
    }
    out.trim_end().to_string()
}

/// A visit as a script, run through the engine's own runner: the same every
/// time, and the same from a state saved halfway.
#[test]
fn a_scripted_visit_is_deterministic_and_restores() {
    let mut world = World::new(1, Tuning::default());
    let mut inputs = Vec::new();
    play_until(&mut world, 60 * 120, |w| { let i = next_input(w); inputs.push(i); i }, |w| !w.ledger.bills.is_empty());
    let text = script_of(&inputs);
    // Kept in out/ for `cargo sim run --input "$(cat out/visit.script)" --sheet every:120`.
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("out");
    let _ = std::fs::create_dir_all(&out);
    let _ = std::fs::write(out.join("visit.script"), &text);

    let script = Script::parse_inline(&text).expect("the autopilot writes a valid script");
    let run = Run::<World>::new(1, Tuning::default(), script);
    check_determinism(&run).expect("a visit runs the same twice");
    check_restore(&run).expect("a visit runs on the same from a save halfway");
    let mut runner = run.runner();
    runner.run_to(run.end());
    assert_eq!(runner.state().ledger.money, world.ledger.money);
}
