//! Storm days (M39): a squall called a little before it comes; Z at a
//! bollard doubles a line; single lines part in the gusts; no boat comes in
//! or leaves while it blows.

mod common;

use common::{A, at, play, press, walk_to};
use engine::prelude::*;
use port::boat::{LineState, Phase};
use port::day::{Day, Stage};
use port::layout::BOLLARDS;
use port::storm::{Gale, window};
use port::weather::Weather;
use port::{Event, Tuning, World, seconds};

fn squall(world: &World) -> port::storm::Window {
    window(world.terminal.weather, world.day.number, &world.tuning).unwrap()
}

fn drawn(world: &World, tag: &str) -> usize {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list.tagged(tag).count()
}

#[test]
fn storms_come_only_from_the_second_week_and_now_and_then() {
    let tuning = Tuning::default();
    let from = tuning.weather.storm_from;
    assert!((1..from).all(|day| Weather::of_day(day, &tuning) != Weather::Storm));
    let storms = (from..from + 400).filter(|day| Weather::of_day(*day, &tuning) == Weather::Storm).count();
    assert!((10..=80).contains(&storms), "{storms} storms in 400 days");
    assert!(Weather::Storm.windy());
    assert_eq!(Weather::Storm.name(), "STORM");
}

#[test]
fn the_squall_is_called_before_it_comes_and_passes_within_the_day() {
    let tuning = Tuning::default();
    assert!(window(Weather::Clear, 9, &tuning).is_none());
    for day in 8..40 {
        let w = window(Weather::Storm, day, &tuning).unwrap();
        assert!(w.called < w.from && w.from < w.to);
        assert!(w.to < Day::length(&tuning));
        assert_eq!(port::storm::gale(Weather::Storm, day, w.called, &tuning), Gale::Coming);
        assert_eq!(port::storm::gale(Weather::Storm, day, w.from, &tuning), Gale::Blowing);
        assert_eq!(port::storm::gale(Weather::Storm, day, w.to, &tuning), Gale::Calm);
    }
}

#[test]
fn z_at_a_bollard_doubles_up_its_line() {
    let mut world = at("storm");
    assert_eq!(port::hud::hint(&world), "Z: double up the bow line.");
    assert_eq!(drawn(&world, "to_double"), 2);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::LineDoubled { line: 0, .. })));
    assert!(world.boats[0].lines[0].doubled);
    assert_eq!(port::hud::hint(&world), "Storm! Double up both lines.");
    walk_to(&mut world, BOLLARDS[1] + vec2(0.0, 4.0));
    press(&mut world, A);
    assert!(world.boats[0].lines.iter().all(|l| l.doubled));
    assert_eq!(drawn(&world, "doubled"), 2);
    assert_eq!(drawn(&world, "to_double"), 0);
}

#[test]
fn doubled_lines_hold_through_the_storm() {
    let mut world = at("storm");
    for line in &mut world.boats[0].lines {
        line.doubled = true;
    }
    let w = squall(&world);
    world.day.clock = w.from - 1;
    // Easing each line on the tide as it goes, as a linesman would.
    let mut events = Vec::new();
    for _ in 0..w.to - w.from + 2 {
        let tide = world.tide();
        for line in &mut world.boats[0].lines {
            line.tide_at = tide;
        }
        events.extend(play(&mut world, 1, |_| Input::NONE));
    }
    assert!(events.iter().any(|e| matches!(e, Event::StormBlowing)));
    assert!(events.iter().any(|e| matches!(e, Event::StormPassed)));
    assert!(!events.iter().any(|e| matches!(e, Event::LineParted { .. })));
    assert_eq!(world.boats[0].parted, 0);
}

#[test]
fn single_lines_part_in_the_gusts() {
    let mut world = at("storm");
    walk_to(&mut world, port::layout::WORKER_START);
    let w = squall(&world);
    world.day.clock = w.from;
    assert!(drawn(&world, "rain") > 0);
    let holds = seconds(world.tuning.storm.strain) + 2;
    let events = play(&mut world, holds, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::LineParted { .. })));
    assert!(world.boats[0].parted >= 1);
}

#[test]
fn no_boat_casts_off_while_it_blows() {
    let mut world = at("storm");
    for line in &mut world.boats[0].lines {
        line.doubled = true;
    }
    let w = squall(&world);
    world.day.clock = w.from;
    assert_eq!(port::hud::hint(&world), "No boat leaves in the storm.");
    press(&mut world, A);
    assert_eq!(world.boats[0].lines[0].state, LineState::Fast);
    assert_eq!(world.boats[0].phase, Phase::AtBerth);
    // Once it has passed, the same press casts off.
    play(&mut world, 1, |_| Input::NONE);
    world.day.clock = w.to + 1;
    let tide = world.tide();
    for line in &mut world.boats[0].lines {
        line.tide_at = tide;
    }
    press(&mut world, A);
    assert_eq!(world.boats[0].lines[0].state, LineState::Released);
}

#[test]
fn boats_wait_at_anchor_while_it_blows() {
    let mut world = at("storm");
    world.boats.clear();
    let mut events = Vec::new();
    port::boat::arrive(&mut world.boats, &mut world.ids, &mut world.rng, &world.tuning, &mut events);
    port::boat::arrive(&mut world.boats, &mut world.ids, &mut world.rng, &world.tuning, &mut events);
    world.boats.remove(0);
    assert_eq!(world.boats[0].phase, Phase::Waiting);
    let w = squall(&world);
    world.day.clock = w.from;
    play(&mut world, w.to - w.from - 2, |_| Input::NONE);
    assert_eq!(world.boats[0].phase, Phase::Waiting, "it waits out the storm");
    assert_eq!(world.boats[0].waited, 0);
    play(&mut world, 4, |_| Input::NONE);
    assert_eq!(world.boats[0].phase, Phase::Arriving);
}

#[test]
fn a_crew_works_through_a_storm_day() {
    let mut world = at("storm_crew");
    let mut called = 0;
    let mut doubled = 0;
    for _ in 0..Day::length(&world.tuning) + seconds(240.0) {
        for event in play(&mut world, 1, |_| Input::NONE) {
            called += u32::from(matches!(event, Event::StormCalled));
            doubled += u32::from(matches!(event, Event::LineDoubled { .. }));
        }
        if matches!(world.day.stage, Stage::Summary { .. }) {
            break;
        }
    }
    assert!(matches!(world.day.stage, Stage::Summary { .. }), "the day ends");
    assert_eq!(called, 1);
    assert!(world.day.stats.served > 0);
    let _ = doubled;
}

#[test]
fn the_sky_darkens_when_it_is_called() {
    let world = at("storm");
    assert_eq!(world.gale(), Gale::Coming);
    assert_eq!(drawn(&world, "storm"), 1);
    assert_eq!(drawn(&world, "rain"), 0);
    let calm = at("moored");
    assert_eq!(drawn(&calm, "storm"), 0);
}
