//! The tide: the water rises and falls through the day, and a line made fast
//! at one height goes taut as it moves. Ease a taut line at its bollard, or
//! it parts and the crew has to throw it again.

mod common;

use common::{A, at, play, play_until, press, walk_to};
use engine::prelude::*;
use port::boat::LineState;
use port::layout::BOLLARDS;
use port::mooring::taut;
use port::{Event, Place, Tuning, World, seconds};

#[test]
fn the_tide_runs_through_its_range_over_a_day() {
    let world = World::new(1, Tuning::default());
    let mut day = world.day.clone();
    let (mut low, mut high) = (f32::MAX, f32::MIN);
    for _ in 0..port::day::Day::length(&world.tuning) {
        let tide = day.tide(&world.tuning);
        low = low.min(tide);
        high = high.max(tide);
        day.clock += 1;
    }
    assert!(low < -0.95 && high > 0.95, "the tide ran {low:.2} to {high:.2}");
}

#[test]
fn days_start_at_different_tides() {
    let tuning = Tuning::default();
    let tides: Vec<f32> = (1..=3).map(|n| World::morning(1, tuning.clone(), n).tide()).collect();
    assert!(tides[0] != tides[1] && tides[1] != tides[2], "{tides:?}");
}

#[test]
fn a_line_made_fast_away_from_the_water_goes_taut() {
    let mut world = at("taut");
    let events = press(&mut world, Input::NONE);
    assert!(events.iter().any(|e| e.unplaced() == Event::LineTaut { boat: 0, line: 0, at: Place::NONE }), "{events:?}");
    assert!(taut(world.boat().unwrap(), 0));
    assert!(!taut(world.boat().unwrap(), 1));
}

#[test]
fn z_at_the_bollard_eases_a_taut_line() {
    let mut world = at("taut");
    walk_to(&mut world, BOLLARDS[0]);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::LineEased { line: 0, .. })), "{events:?}");
    let boat = world.boat().unwrap();
    assert_eq!(boat.lines[0].state, LineState::Fast);
    assert!(!taut(boat, 0));
}

#[test]
fn a_taut_line_left_alone_parts_and_costs_the_port() {
    let mut world = at("taut");
    let strain = seconds(world.tuning.tide.strain);
    let events = play(&mut world, strain + 2, |_| Input::NONE);
    assert!(events.contains(&Event::LineParted { boat: 0, line: 0 }), "{events:?}");
    let boat = world.boat().unwrap();
    assert_eq!(boat.lines[0].state, LineState::Aboard);
    assert_eq!(boat.parted, 1);
    // Thrown and made fast again, the boat goes, and the bill counts the line.
    play_until(&mut world, seconds(120.0), port::autopilot::next_input, |w| !w.ledger.bills.is_empty());
    let bill = world.ledger.last().unwrap();
    assert_eq!(bill.parted, world.tuning.pay.parted_cost, "{bill:?}");
    assert_eq!(bill.clean_lines, 1, "the parted line is no longer clean: {bill:?}");
}

#[test]
fn a_whole_day_tended_by_the_autopilot_parts_no_line() {
    let mut world = World::new(2, Tuning::default());
    let limit = port::day::Day::length(&world.tuning) * 2;
    let events = play_until(&mut world, limit, port::autopilot::next_input, |w| {
        !w.day.working()
    });
    assert!(events.iter().any(|e| matches!(e, Event::LineEased { .. })), "the tide never pulled a line taut");
    assert!(!events.iter().any(|e| matches!(e, Event::LineParted { .. })));
}

#[test]
fn the_tide_bares_the_quays_wet_face_as_it_falls_and_covers_it_as_it_rises() {
    use port::scene::face_bared;
    assert_eq!(face_bared(1.0), 0.0, "high water covers the face");
    assert_eq!(face_bared(-1.0), 4.0, "low water bares four pixels of it");
    let mut last = 0.0;
    for k in 0..=20 {
        let bared = face_bared(1.0 - k as f32 * 0.1);
        assert!(bared >= last, "more is bared as the tide falls");
        last = bared;
    }
    // Drawn as the tide stands: the wet face shows at low water, not at high.
    let mut world = World::new(1, Tuning::default());
    let mut find = |want_low: bool| {
        let there = |tide: f32| if want_low { tide < -0.9 } else { tide > 0.9 };
        while !there(world.tide()) {
            world.day.clock += 1;
        }
        let mut list = DrawList::new();
        world.draw(&mut list);
        list.tagged("wet_face").count()
    };
    assert_eq!(find(false), 0, "nothing bared at high water");
    assert!(find(true) > 0, "the wet face shows at low water");
}
