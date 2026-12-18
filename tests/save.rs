//! Saving: the game saves when a day ends, keeping the next day, the money and
//! mastery, and a game loaded from it starts that morning.

mod common;

use common::{A, at, play, play_until};
use engine::prelude::*;
use port::day::Stage;
use port::{Event, Kept, Tuning, World};

#[test]
fn the_end_of_a_day_saves_the_next_morning() {
    let mut world = at("closing");
    let events = play_until(&mut world, 60 * 60, port::autopilot::next_input, |w| !w.day.working());
    let ended = events.iter().find(|e| matches!(e, Event::DayEnded { .. })).expect("the day ended");
    assert!(World::saves(ended));
    let save = world.save().unwrap();
    let kept: Kept = save.read().unwrap();
    assert_eq!(kept.day, 2);
    assert_eq!(kept.money, world.ledger.money);
    check_saves::<World>(&world, &events).unwrap();

    let loaded = World::load(7, Tuning::default(), &save).unwrap();
    assert_eq!(loaded.day.number, 2);
    assert_eq!(loaded.day.stage, Stage::Working);
    assert_eq!(loaded.ledger.money, world.ledger.money);
    assert_eq!(loaded.mastery, world.mastery);
    assert!(loaded.boats.is_empty());
}

#[test]
fn only_the_end_of_a_day_saves() {
    let mut world = World::new(3, Tuning::default());
    let events = play(&mut world, 60 * 120, port::autopilot::next_input);
    assert!(!events.iter().any(World::saves));
}

#[test]
fn a_save_of_day_zero_is_refused() {
    let kept = Kept { day: 0, money: 10, mastery: Default::default(), crew: Vec::new(), port: Default::default(), trained: None };
    assert!(World::load(1, Tuning::default(), &Save::of(&kept)).is_err());
}

#[test]
fn the_summary_screen_then_the_next_day_plays_from_the_save() {
    let mut world = at("summary");
    let save = world.save().unwrap();
    play(&mut world, 61, |_| Input::NONE);
    play(&mut world, 1, |_| A);
    let loaded = World::load(1, world.tuning.clone(), &save).unwrap();
    assert_eq!(world.day.number, loaded.day.number);
    assert_eq!(world.ledger.money, loaded.ledger.money);
}

#[test]
fn three_slots_each_with_its_day_and_money() {
    // The shipped game opens on the engine's title screen: Continue, New
    // game, Load.
    assert_eq!(World::SLOTS, 3);
    let mut world = at("closing");
    play_until(&mut world, 60 * 60, port::autopilot::next_input, |w| !w.day.working());
    let money = world.ledger.money;
    assert_eq!(world.summary(), Some(format!("Day 2, ${money}")), "the day a load starts on");
    assert!(world.summary().unwrap().len() <= 20);
}

#[test]
fn a_new_game_saved_at_once_loads_as_a_new_game() {
    // New game on the title screen saves the fresh game in its slot.
    let world = at("pier");
    let loaded = World::load(1, Tuning::default(), &world.save().unwrap()).unwrap();
    assert_eq!(loaded.day.number, 1);
    assert!(loaded.training.passed.is_empty(), "the pier's courses still to take");
    assert!(port::hud::welcome_shown(&loaded));
}
