//! The fitter (M31): from a few days after the box berth opens, a quay
//! crane breaks down some days. It stops until fixed; at the foot of its
//! ladder a gauge sweeps, and three presses of Z in the green fix it. A
//! press out of the green wastes a part.

mod common;

use common::{A, B, at, play, press};
use engine::prelude::*;
use port::day::Day;
use port::mastery::Job;
use port::repair::{self, Fault};
use port::worker::Hands;
use port::{Event, Place, Tuning, World};

/// Waits for the needle to be in (or, if `inside` is false, well out of)
/// the green, then presses Z once.
fn press_when(world: &mut World, inside: bool) -> Vec<Event> {
    for _ in 0..600 {
        let fault = world.terminal.crane.fault.expect("the crane is broken");
        let n = repair::needle(&fault, world.frame, &world.tuning);
        let band = world.tuning.repair.band;
        let ready = if inside { (n - 0.5).abs() <= band / 4.0 } else { (n - 0.5).abs() > band };
        if ready && !world.prev_input.a {
            return press(world, A);
        }
        play(world, 1, |_| Input::NONE);
    }
    panic!("the needle never came round");
}

#[test]
fn cranes_break_on_some_days_only_from_the_first_day_set() {
    let tuning = Tuning::default();
    let length = Day::length(&tuning);
    for day in 0..tuning.repair.from_day {
        assert_eq!(repair::breaks_at(day, false, length, &tuning), None, "day {day}");
    }
    let mut broke = 0;
    for day in tuning.repair.from_day..tuning.repair.from_day + 1000 {
        if let Some(at) = repair::breaks_at(day, false, length, &tuning) {
            broke += 1;
            assert!(at >= length / 5 && at < length - length / 4, "day {day} at {at}");
        }
    }
    let share = tuning.repair.share * 1000.0;
    assert!((broke as f32 - share).abs() < 80.0, "{broke} of 1000 days");
    // The two cranes keep their own days.
    let both = (tuning.repair.from_day..tuning.repair.from_day + 200)
        .filter(|&d| repair::breaks_at(d, false, length, &tuning) == repair::breaks_at(d, true, length, &tuning))
        .count();
    assert!(both < 200, "the east crane breaks on its own days");
}

#[test]
fn three_presses_in_the_green_fix_the_crane() {
    let mut world = at("broken_crane");
    assert!(world.port.jobs().contains(&Job::Fitter));
    let money = world.ledger.money;
    let before = world.mastery.done[Job::Fitter.index()];
    for step in 1..=2u8 {
        let events = press_when(&mut world, true);
        assert!(events.iter().any(|e| matches!(e, Event::RepairStep { step: s, .. } if *s == step)), "{events:?}");
        assert_eq!(world.worker.hands, Hands::Empty, "the press went to the repair, not the ladder");
    }
    let events = press_when(&mut world, true);
    assert!(events.contains(&Event::CraneFixed { east: false, clean: true }), "{events:?}");
    assert!(world.terminal.crane.fault.is_none());
    assert_eq!(world.ledger.money, money);
    assert_eq!(world.mastery.done[Job::Fitter.index()], before + 1);
    assert_eq!(world.day.stats.repairs, 1);
    // It works again: up the ladder.
    play(&mut world, 2, |_| Input::NONE);
    press(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Crane);
}

#[test]
fn a_press_out_of_the_green_wastes_a_part() {
    let mut world = at("broken_crane");
    let money = world.ledger.money;
    let before = world.mastery.done[Job::Fitter.index()];
    let events = press_when(&mut world, false);
    let cost = world.tuning.repair.part_cost;
    assert!(events.iter().any(|e| e.unplaced() == Event::PartWasted { cost, at: Place::NONE }), "{events:?}");
    assert_eq!(world.ledger.money, money - cost);
    let fault = world.terminal.crane.fault.unwrap();
    assert_eq!((fault.steps, fault.missed), (0, 1));
    // The sweep starts again from the end.
    assert!(repair::needle(&fault, world.frame, &world.tuning) < 0.1);
    for _ in 0..3 {
        press_when(&mut world, true);
    }
    assert!(world.terminal.crane.fault.is_none());
    assert_eq!(world.mastery.done[Job::Fitter.index()], before, "a part wasted is not a clean fix");
}

#[test]
fn a_broken_crane_stops_and_its_driver_can_only_climb_down() {
    let mut world = at("feeder");
    assert_eq!(world.worker.hands, Hands::Crane);
    world.terminal.crane.fault = Some(Fault { steps: 0, missed: 0, since: world.frame });
    let (x, trolley) = (world.terminal.crane.x, world.terminal.crane.trolley);
    play(&mut world, 60, |_| Input { right: true, up: true, ..Input::NONE });
    assert_eq!((world.terminal.crane.x, world.terminal.crane.trolley), (x, trolley));
    press(&mut world, A);
    assert!(world.terminal.on_spreader().is_none(), "nothing is picked up");
    assert_eq!(port::hud::hint(&world), "The crane has broken down. X: climb down.");
    press(&mut world, B);
    assert_eq!(world.worker.hands, Hands::Empty);
    assert_eq!(port::hud::hint(&world), "Z when the needle is in the green.");
}

#[test]
fn the_crane_breaks_at_its_time_but_never_with_a_box_hanging() {
    let mut world = at("crane_load");
    let mut events = Vec::new();
    assert!(world.terminal.on_spreader().is_some(), "a box is on the spreader");
    let clock = world.day.clock;
    repair::wear(&mut world.terminal, Some(clock), clock, world.frame, false, &mut events);
    assert!(world.terminal.crane.fault.is_none());
    // With the spreader empty, it breaks, once.
    world.terminal.boxes.retain(|b| !matches!(b.spot, port::terminal::Spot::Spreader));
    repair::wear(&mut world.terminal, Some(clock), clock, world.frame, false, &mut events);
    assert!(world.terminal.crane.fault.is_some());
    assert_eq!(events, vec![Event::CraneBroke { east: false }]);
    world.terminal.crane.fault = None;
    repair::wear(&mut world.terminal, Some(clock), clock + 100, world.frame, false, &mut events);
    assert!(world.terminal.crane.fault.is_none(), "once a day");
}

#[test]
fn a_hired_fitter_fixes_the_crane_and_the_ships_still_go() {
    let mut world = at("fitter_crew");
    assert!(world.day.number >= world.tuning.repair.from_day);
    assert!(world.hires.iter().any(|h| h.hand.job == Job::Fitter));
    let mut broke = false;
    let mut fixed = false;
    for _ in 0..Day::length(&world.tuning) + 60 * 120 {
        for event in play(&mut world, 1, |_| Input::NONE) {
            broke |= event == Event::CraneBroke { east: false };
            fixed |= matches!(event, Event::CraneFixed { east: false, .. });
        }
        if matches!(world.day.stage, port::day::Stage::Summary { .. }) {
            break;
        }
    }
    assert!(broke && fixed, "broke {broke}, fixed {fixed}");
    assert_eq!(world.day.stats.repairs, 1);
    let ships = world.day.stats.log.iter().filter(|l| l.feeder);
    assert!(ships.clone().count() > 0 && ships.clone().all(|l| l.paid.is_some()), "every feeder worked and paid");
}
