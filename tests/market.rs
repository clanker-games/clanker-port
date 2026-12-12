//! The fish market (M37): once its stall is built on the pier, most fishing
//! boats come in with crates of fish. Z at a tied-off boat's hatch takes a
//! crate, Z at the counter sells it, a bonus for a crate brought in fresh.
//! A boat is not done until its hold is empty.

mod common;

use common::{A, B, at, play, press, walk_to};
use engine::prelude::*;
use port::day::{Day, Stage};
use port::layout::market::{COUNTER, HATCH};
use port::mastery::Job;
use port::port::{Build, Project};
use port::worker::Hands;
use port::{Event, Tuning, World, seconds};

fn crates(world: &World) -> u32 {
    port::market::left(world.boats.first().unwrap())
}

#[test]
fn the_market_is_a_project_that_opens_the_fish_porter() {
    let tuning = Tuning::default();
    let mut world = at("hired");
    assert!(!world.port.jobs().contains(&Job::Fish));
    assert_eq!(world.port.cannot_buy(Project::Market, 100_000, &tuning), None);
    world.port.market = Build::Done;
    assert!(world.port.jobs().contains(&Job::Fish));
    assert_eq!(Job::Fish.hand_name(), "Fish porter");
    assert_eq!(Project::Market.name(), "Fish market");
}

#[test]
fn z_at_the_hatch_takes_a_crate_of_fish() {
    let mut world = at("market");
    assert_eq!(port::hud::hint(&world), "Z: take a crate of fish.");
    assert_eq!(crates(&world), 3);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::CrateTaken { .. })));
    assert!(matches!(world.worker.hands, Hands::Crate { .. }));
    assert_eq!(crates(&world), 2);
    assert_eq!(port::hud::hint(&world), "Take the fish to the market stall.");
}

#[test]
fn a_fresh_crate_sells_with_a_bonus_and_counts_for_mastery() {
    let mut world = at("market");
    let t = world.tuning.market.clone();
    press(&mut world, A);
    walk_to(&mut world, COUNTER);
    assert_eq!(port::hud::hint(&world), "Z: sell the fish.");
    let money = world.ledger.money;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::CrateSold { fresh: true, .. })));
    assert_eq!(world.ledger.money, money + t.price + t.fresh_bonus);
    assert_eq!(world.mastery.done[Job::Fish.index()], 1);
    assert_eq!(world.day.stats.crates, 1);
    assert_eq!(world.worker.hands, Hands::Empty);
}

#[test]
fn a_crate_left_standing_sells_at_the_plain_price() {
    let mut world = at("market");
    let t = world.tuning.market.clone();
    press(&mut world, A);
    play(&mut world, seconds(t.fresh) + 2, |_| Input::NONE);
    walk_to(&mut world, COUNTER);
    let money = world.ledger.money;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::CrateSold { fresh: false, .. })));
    assert_eq!(world.ledger.money, money + t.price);
    assert_eq!(world.mastery.done[Job::Fish.index()], 0);
}

#[test]
fn x_at_the_hatch_puts_the_crate_back() {
    let mut world = at("market");
    press(&mut world, A);
    let events = press(&mut world, B);
    assert!(events.iter().any(|e| matches!(e, Event::CrateBack { .. })));
    assert_eq!(world.worker.hands, Hands::Empty);
    assert_eq!(crates(&world), 3);
}

#[test]
fn z_away_from_the_hatch_takes_nothing() {
    let mut world = at("market");
    walk_to(&mut world, COUNTER);
    press(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Empty);
    assert_eq!(crates(&world), 3);
}

#[test]
fn a_boat_waits_until_its_hold_is_empty() {
    let mut world = at("market");
    assert!(!world.boats[0].ready_to_go());
    for _ in 0..3 {
        walk_to(&mut world, HATCH);
        press(&mut world, A);
        walk_to(&mut world, COUNTER);
        press(&mut world, A);
    }
    assert_eq!(crates(&world), 0);
    assert_eq!(world.day.stats.crates, 3);
    assert!(world.boats[0].ready_to_go());
}

#[test]
fn boats_bring_no_fish_without_the_market() {
    let mut world = at("port_crew");
    let length = Day::length(&world.tuning);
    for _ in 0..length {
        play(&mut world, 1, |_| Input::NONE);
        assert!(world.boats.iter().all(|b| b.catch == 0));
    }
}

#[test]
fn the_fish_porter_sells_the_catch_through_a_day() {
    let mut world = at("market_crew");
    for _ in 0..Day::length(&world.tuning) + seconds(240.0) {
        play(&mut world, 1, |_| Input::NONE);
        if matches!(world.day.stage, Stage::Summary { .. }) {
            break;
        }
    }
    assert!(matches!(world.day.stage, Stage::Summary { .. }), "the day ends");
    assert!(world.day.stats.crates > 0, "some fish sold");
}

#[test]
fn the_stall_and_the_catch_are_drawn() {
    let mut world = at("market");
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("market").count() > 0);
    assert!(list.tagged("hatch").count() == 1);
    assert_eq!(list.tagged("market_mark").count(), 0);
    press(&mut world, A);
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("market_mark").count(), 1, "the counter is marked while you carry fish");
    assert!(list.tagged("fish_crate").count() > 0);
}

#[test]
fn a_crate_held_at_day_end_is_dropped() {
    let mut world = at("market");
    press(&mut world, A);
    world.boats.clear();
    world.day.clock = Day::length(&world.tuning) + seconds(1.0);
    play(&mut world, seconds(2.0), |_| Input::NONE);
    assert_eq!(world.worker.hands, Hands::Empty);
}
