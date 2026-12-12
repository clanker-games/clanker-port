//! Mastery: each job counts its clean work, and levels come at the counts the
//! tuning gives. Only clean work counts.

mod common;

use common::{A, at, play, play_until, press, walk_to};
use port::layout::FUEL_SPOT;
use engine::prelude::*;
use port::mastery::{Job, Mastery, TOP};
use port::{Event, Tuning, World, seconds};

#[test]
fn levels_come_at_the_tuned_counts_and_stop_at_the_top() {
    let tuning = Tuning::default();
    for job in Job::ALL {
        let mut mastery = Mastery::default();
        let levels = job.levels(&tuning);
        let mut events = Vec::new();
        mastery.credit(job, levels[0] - 1, &tuning, &mut events);
        assert_eq!(mastery.level(job, &tuning), 0, "{job:?}");
        assert!(events.is_empty());
        mastery.credit(job, 1, &tuning, &mut events);
        assert_eq!(events, [Event::MasteryUp { job, level: 1 }], "{job:?}");
        assert_eq!(mastery.progress(job, &tuning), (levels[0], Some(levels[1])));
        mastery.credit(job, 1000, &tuning, &mut events);
        assert_eq!(mastery.level(job, &tuning), TOP, "{job:?}");
        assert_eq!(mastery.progress(job, &tuning).1, None);
    }
}

#[test]
fn a_clean_visit_counts_for_each_job_it_had() {
    let mut world = at("lines_waiting");
    play_until(&mut world, seconds(120.0), port::autopilot::next_input, |w| !w.ledger.bills.is_empty());
    let bill = world.ledger.last().unwrap().clone();
    assert_eq!(world.mastery.done[Job::Lines.index()], bill.clean_lines);
    assert_eq!(world.mastery.done[Job::Fuel.index()], u32::from(bill.clean_fuel));
    assert_eq!(world.mastery.done[Job::Stores.index()], bill.clean_items);
    assert!(bill.clean_lines > 0);
}

#[test]
fn a_spilled_fill_does_not_count() {
    let mut world = at("moored");
    press(&mut world, A);
    walk_to(&mut world, FUEL_SPOT);
    play(&mut world, 60 * 8, |_| A);
    assert!(world.boat().unwrap().spilled > 0.0);
    play_until(&mut world, seconds(120.0), port::autopilot::next_input, |w| !w.ledger.bills.is_empty());
    let bill = world.ledger.last().unwrap();
    assert!(!bill.clean_fuel, "{bill:?}");
    assert_eq!(world.mastery.done[Job::Fuel.index()], 0);
}

#[test]
fn mastery_rises_over_days_not_in_one() {
    let mut world = World::new(1, Tuning::default());
    let limit = port::day::Day::length(&world.tuning) * 2;
    play_until(&mut world, limit, port::autopilot::next_input, |w| {
        !w.day.working()
    });
    let top = Job::ALL.iter().map(|job| world.mastery.level(*job, &world.tuning)).max().unwrap();
    assert!(top <= 1, "a single day reached level {top}: {:?}", world.mastery);
}
