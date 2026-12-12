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
    // Today is not covered: a ship anchored and sent late today changes
    // nothing.
    c.anchored(30, 7);
    assert!(!c.is_line_ship(7));
    assert_eq!(c.sent(30, 7, true), None);
    assert!(c.running.is_some());
    // No new offer while one runs.
    c.morning(31, &tuning);
    assert!(c.offer.is_none());
    // The first ship to anchor each day is the line's, and every other one.
    for ship in 10..15 {
        c.anchored(31, ship);
    }
    assert_eq!(c.running.as_ref().unwrap().ships, vec![10, 12, 14]);
    // Another line's ship late changes nothing; the line's on time counts.
    assert_eq!(c.sent(31, 11, true), None);
    assert_eq!(c.sent(31, 10, false), None);
    assert_eq!(c.running.as_ref().unwrap().on_time, 1);
    // Another line's ship left at anchor changes nothing either.
    assert_eq!(c.left(31, &[11, 13]), None);
    assert!(c.running.is_some());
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
    late.anchored(41, 3);
    assert_eq!(late.sent(41, 3, true), Some(tuning.contract.forfeit));
    assert!(matches!(late.settled, Some(Settled::Lost { .. })));
    assert_eq!(late.evening(41 + 5), None);
    let mut left = Contracts::default();
    left.morning(40, &tuning);
    left.take(40);
    left.anchored(41, 5);
    left.anchored(42, 6);
    assert_eq!(left.left(41, &[5]), Some(tuning.contract.forfeit));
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

/// The anchorage, with a contract covering today taken yesterday, and both
/// ships at anchor the line's.
fn under_contract() -> World {
    let mut world = at("contract");
    let day = world.day.number;
    world.port.contracts.take(day - 1);
    let run = world.port.contracts.running.as_mut().unwrap();
    assert!(run.covers(day));
    run.ships = world.harbor.anchored.iter().map(|s| s.id).collect();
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

#[test]
fn ships_that_anchor_under_contract_are_the_lines_every_other_one_given_longer_and_marked() {
    let mut world = at("contract");
    let day = world.day.number;
    world.port.contracts.take(day - 1);
    world.board = None;
    // Two more ships come to anchor: the first of the day is the line's.
    let due = world.day.clock + 1;
    world.harbor.due = vec![(due, port::terminal::Class::Feeder), (due, port::terminal::Class::Feeder)];
    let events = play(&mut world, 3, |_| Input::NONE);
    let anchored: Vec<u32> = events
        .iter()
        .filter_map(|e| match e {
            Event::ShipAnchored { ship } => Some(*ship),
            _ => None,
        })
        .collect();
    assert_eq!(anchored.len(), 2, "{events:?}");
    assert!(world.port.contracts.is_line_ship(anchored[0]));
    assert!(!world.port.contracts.is_line_ship(anchored[1]));
    // The line's ship gives longer at anchor; the other the harbor's window.
    let window = |id: u32| {
        let k = world.harbor.anchored.iter().position(|s| s.id == id).unwrap();
        world.harbor.anchored[k].window - world.harbor.since[k]
    };
    assert_eq!(window(anchored[0]), port::seconds(world.tuning.contract.window));
    assert_eq!(window(anchored[1]), port::seconds(world.tuning.harbor.window));
    // On the Ships tab its name is in yellow and the row names the line.
    let name = world.port.contracts.running.as_ref().unwrap().name();
    let rows = board::rows(&world, Tab::Ships);
    let ship = |id: u32| world.harbor.anchored.iter().find(|s| s.id == id).unwrap().name.clone();
    let line_row = rows.iter().find(|r| r.cells[1].1 == ship(anchored[0])).unwrap();
    assert!(line_row.detail.starts_with(name), "{}", line_row.detail);
    assert_eq!(line_row.cells[1].2, port::scene::pal::YELLOW);
    let other = rows.iter().find(|r| r.cells[1].1 == ship(anchored[1])).unwrap();
    assert!(!other.detail.starts_with(name));
    assert!(line_row.detail.len() <= 38, "{}", line_row.detail);
    assert!(world.kept().port.contracts.running.unwrap().ships.contains(&anchored[0]), "kept in a save");
}

#[test]
fn calling_the_lines_ship_in_first_keeps_it_while_another_goes_late() {
    let mut world = under_contract();
    // Only the feeder, still in its window, is the line's; the late Panamax
    // ahead of it is another line's.
    let feeder = world.harbor.anchored[1].id;
    world.port.contracts.running.as_mut().unwrap().ships = vec![feeder];
    port::harbor::pick(&mut world.harbor, feeder);
    world.terminal.feeders.clear();
    let events = play(&mut world, 5, |_| Input::NONE);
    assert!(events.contains(&Event::ShipSent { ship: feeder, late: false }), "{events:?}");
    let run = world.port.contracts.running.clone().expect("still running");
    assert_eq!(run.on_time, 1);
    assert!(!events.iter().any(|e| matches!(e, Event::ContractLost { .. })));
}
