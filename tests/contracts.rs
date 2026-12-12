//! Shipping-line contracts (M18): once the east berth is open a line offers
//! one each morning on the Ships tab. Taken, it covers the next days: every
//! ship sent in from the outer anchorage on time pays a bonus at the end of
//! the last day; one late, or left at anchor, breaks it for a forfeit.

mod common;

use common::{A, at, play, press};
use engine::prelude::*;
use port::board::{self, Act, Tab};
use port::contracts::{self, Contracts, Settled};
use port::day::{Day, Stage};
use port::{Event, Tuning, World};

#[test]
fn a_contract_is_offered_taken_from_tomorrow_and_kept_or_lost() {
    let tuning = Tuning::default();
    let mut c = Contracts::default();
    c.morning(30, &tuning);
    let offer = c.offer.clone().expect("an offer");
    assert_eq!(offer, contracts::offer(30, &tuning), "the same offer for the same day");
    assert!((tuning.contract.min_days..=tuning.contract.max_days).contains(&offer.days));
    assert_eq!(offer.bonus, tuning.contract.per_day * i64::from(offer.days));
    assert!(c.take(30));
    assert!(c.offer.is_none() && !c.take(30));
    let run = c.running.clone().unwrap();
    assert_eq!((run.from, run.to), (31, 30 + offer.days));
    // Today is not covered: a late ship today changes nothing.
    assert_eq!(c.sent(30, true), None);
    assert!(c.running.is_some());
    // No new offer while one runs.
    c.morning(31, &tuning);
    assert!(c.offer.is_none());
    assert_eq!(c.sent(31, false), None);
    assert_eq!(c.running.as_ref().unwrap().on_time, 1);
    // Not paid before its last day.
    if run.to > 31 {
        assert_eq!(c.evening(31), None);
    }
    assert_eq!(c.evening(run.to), Some(offer.bonus));
    assert_eq!(c.settled, Some(Settled::Kept { line: offer.line, bonus: offer.bonus }));
    assert!(c.running.is_none());

    // A late ship breaks it, and so does one left at anchor.
    let mut late = Contracts::default();
    late.morning(40, &tuning);
    late.take(40);
    assert_eq!(late.sent(41, true), Some(tuning.contract.forfeit));
    assert!(matches!(late.settled, Some(Settled::Lost { .. })));
    assert_eq!(late.evening(41 + 5), None);
    let mut left = Contracts::default();
    left.morning(40, &tuning);
    left.take(40);
    assert_eq!(left.left(41), Some(tuning.contract.forfeit));
    // The next morning brings a fresh offer.
    left.morning(42, &tuning);
    assert!(left.offer.is_some() && left.settled.is_none());
}

#[test]
fn the_ships_tab_offers_the_contract_at_the_top_and_z_takes_it() {
    let mut world = at("contract");
    let day = world.day.number;
    let rows = board::rows(&world, Tab::Ships);
    assert_eq!(rows[0].act, Some(Act::Take));
    assert_eq!(rows[0].label, "Take");
    assert!(rows[0].detail.len() <= 38, "{}", rows[0].detail);
    world.board.as_mut().unwrap().pick = 0;
    let events = press(&mut world, A);
    assert!(events.contains(&Event::ContractTaken), "{events:?}");
    let run = world.port.contracts.running.clone().expect("taken");
    assert_eq!(run.from, day + 1);
    let rows = board::rows(&world, Tab::Ships);
    assert_eq!(rows[0].act, None);
    assert_eq!(rows[0].cells[2].1, "Tomorrow");
    assert!(world.kept().port.contracts.running.is_some(), "kept in a save");
}

/// The anchorage, with a contract covering today taken yesterday.
fn under_contract() -> World {
    let mut world = at("contract");
    let day = world.day.number;
    world.port.contracts.take(day - 1);
    assert!(world.port.contracts.running.as_ref().unwrap().covers(day));
    world.board = None;
    world
}

#[test]
fn a_late_ship_sent_in_breaks_the_contract_for_its_forfeit() {
    let mut world = under_contract();
    let money = world.ledger.money;
    // Free the box berth: the late Panamax at anchor is sent in.
    world.terminal.feeders.clear();
    let events = play(&mut world, 5, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::ShipSent { late: true, .. })), "{events:?}");
    let forfeit = world.tuning.contract.forfeit;
    assert!(events.contains(&Event::ContractLost { forfeit }), "{events:?}");
    assert!(world.ledger.money <= money - forfeit);
    assert!(world.port.contracts.running.is_none());
    assert!(world.toast.as_ref().is_some_and(|t| t.text.contains("Contract lost")));
    let rows = board::rows(&world, Tab::Ships);
    assert_eq!(rows[0].cells[2].1, format!("Lost -${forfeit}"));
}

#[test]
fn ships_sent_on_time_keep_it_and_its_last_evening_pays_the_bonus() {
    let mut world = under_contract();
    // Only the feeder, still in its window, waits; the box berth is free.
    world.harbor.anchored.remove(0);
    world.harbor.since.remove(0);
    world.terminal.feeders.clear();
    let events = play(&mut world, 5, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::ShipSent { late: false, .. })), "{events:?}");
    let run = world.port.contracts.running.clone().expect("still running");
    assert_eq!(run.on_time, 1);
    // To the end of its last day, with nothing left at anchor.
    world.day.number = run.to;
    world.terminal.feeders.clear();
    world.east.feeders.clear();
    world.day.clock = Day::length(&world.tuning) + port::seconds(world.tuning.day.overtime) - 2;
    let money = world.ledger.money;
    let events = play(&mut world, 10, |_| Input::NONE);
    assert!(matches!(world.day.stage, Stage::Summary { .. }), "{events:?}");
    assert!(events.contains(&Event::ContractKept { bonus: run.bonus }), "{events:?}");
    assert!(world.ledger.money >= money + run.bonus - port::crew::wages(&world.hires));
    assert!(world.day.stats.earned >= run.bonus);
    let rows = board::rows(&world, Tab::Ships);
    assert_eq!(rows[0].cells[2].1, format!("Kept +${}", run.bonus));
}

#[test]
fn a_ship_left_at_anchor_when_the_day_ends_breaks_it() {
    let mut world = under_contract();
    world.day.clock = Day::length(&world.tuning) + port::seconds(world.tuning.day.overtime) - 2;
    let events = play(&mut world, 10, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::LeftAtAnchor { ships: 2 })), "{events:?}");
    assert!(events.iter().any(|e| matches!(e, Event::ContractLost { .. })), "{events:?}");
}

#[test]
fn no_contract_is_offered_before_the_east_berth() {
    let world = at("ulcv");
    assert!(world.port.east_open());
    let early = World::new(1, Tuning::default());
    assert!(early.port.contracts.offer.is_none());
    assert!(board::rows(&early, Tab::Ships).iter().all(|r| r.act != Some(Act::Take)));
}
