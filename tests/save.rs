//! Saving: the game saves when a day ends, keeping the next day, the money and
//! mastery, and a game loaded from it starts that morning. A course passed is
//! saved at once, on its own: the game loaded is that same morning, the
//! course known and the day's work not done.

mod common;

use common::{A, at, play, play_until, press, walk_to};
use engine::prelude::*;
use port::day::Stage;
use port::layout::training::DOOR;
use port::mastery::Job;
use port::training::Stage as Shed;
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

/// Goes to the shed, takes `job`'s course and passes it, and returns the
/// events of the step it was passed on.
fn pass_course(world: &mut World, job: Job) -> Vec<Event> {
    walk_to(world, DOOR);
    press(world, Input::NONE);
    press(world, A);
    let pick = world.port.jobs().iter().position(|j| *j == job).expect("the port has the job");
    world.training.open.as_mut().expect("in the shed").pick = pick;
    // The list's Z opens the card, the card's starts the practice.
    for _ in 0..2 {
        press(world, Input::NONE);
        press(world, A);
    }
    let passing = |w: &World| matches!(w.training.open.as_ref().map(|s| &s.stage), Some(Shed::Passed { .. }));
    for _ in 0..60 * 120 {
        let events = play(world, 1, |w| port::autopilot::learn_the_pier(w).unwrap_or(Input::NONE));
        if passing(world) {
            return events;
        }
    }
    panic!("{job:?} not passed");
}

/// Leaves the shed from a passed course's card.
fn leave(world: &mut World) {
    play_until(world, 600, |w| Input { b: w.frame % 40 == 0, ..Input::NONE }, |w| w.training.open.is_none());
}

/// Quits and comes back: what the save written after `events` loads as.
fn quit_and_continue(world: &World, events: &[Event]) -> World {
    assert!(events.iter().any(World::saves), "the step saves");
    check_saves::<World>(world, events).unwrap();
    World::load(9, world.tuning.clone(), &world.save().unwrap()).unwrap()
}

#[test]
fn only_the_end_of_a_day_and_a_new_course_save() {
    let mut world = World::new(3, Tuning::default());
    let events = play(&mut world, 60 * 120, port::autopilot::next_input);
    let saves: Vec<&Event> = events.iter().filter(|e| World::saves(e)).collect();
    assert_eq!(saves.len(), 3, "the pier's three courses and nothing since: {saves:?}");
    assert!(saves.iter().all(|e| matches!(e, Event::CoursePassed { first: true, .. })));
}

#[test]
fn quitting_after_a_course_on_the_first_morning_keeps_the_course() {
    let mut world = at("pier");
    let events = pass_course(&mut world, Job::Lines);
    let back = quit_and_continue(&world, &events);
    assert_eq!((back.day.number, back.day.clock, back.ledger.money), (1, 0, 0), "the first morning again");
    assert_eq!(back.training.passed, vec![Job::Lines]);
    assert_eq!(back.mastery.done[Job::Lines.index()], 1, "its first clean work, as the card said");
    assert_eq!(port::training::waiting(&back), vec![Job::Fuel, Job::Stores], "two still to learn");
    // The next course is saved on top of the first, in the game continued.
    let mut back = back;
    let events = pass_course(&mut back, Job::Fuel);
    let again = quit_and_continue(&back, &events);
    assert_eq!(again.training.passed, vec![Job::Lines, Job::Fuel]);
}

#[test]
fn quitting_after_a_course_later_in_a_day_keeps_the_course_and_not_the_days_work() {
    // Day 2, the quay's two courses waiting. A boat is worked and paid, a
    // hand hired and money spent before the course is taken.
    let mut world = at("training");
    play_until(&mut world, 60 * 600, port::autopilot::next_input, |w| w.day.number == 2);
    let dawn = world.kept();
    let hand = at("port_crew").crew[0].clone();
    play_until(&mut world, 60 * 600, port::autopilot::next_input, |w| !w.ledger.bills.is_empty());
    world.crew.push(hand);
    world.ledger.money -= 5;
    let now = world.kept();
    assert!(now.money != dawn.money && now.mastery != dawn.mastery && now.crew != dawn.crew, "a day's work done");
    play_until(&mut world, 600, |_| Input { b: true, ..Input::NONE }, |w| w.worker.hands == port::worker::Hands::Empty);

    let events = pass_course(&mut world, Job::Lashing);
    let back = quit_and_continue(&world, &events);
    let mut expected = dawn.clone();
    expected.trained.as_mut().unwrap().push(Job::Lashing);
    expected.mastery.done[Job::Lashing.index()] += 1;
    assert_eq!(back.kept(), expected, "that morning as it began, and the course");
    assert_eq!(back.day.clock, 0);
    // Nothing is lost by it for one who plays on: the day goes on as it was.
    assert!(world.ledger.money >= now.money);
    assert_eq!(world.crew, now.crew);
}

#[test]
fn a_course_the_morning_after_keeps_what_the_evening_bought() {
    // Bought on the summary's board, after the day was saved: the morning a
    // course goes back to has it.
    let mut world = at("summary");
    world.training.passed.retain(|j| *j != Job::Stores);
    world.ledger.money = 1234;
    play(&mut world, 61, |_| Input::NONE);
    press(&mut world, A);
    assert!(world.day.working());
    let morning = world.kept();
    let events = pass_course(&mut world, Job::Stores);
    let back = quit_and_continue(&world, &events);
    assert_eq!(back.day.number, morning.day);
    assert_eq!(back.ledger.money, 1234);
}

#[test]
fn the_end_of_the_day_still_saves_all_of_it_after_a_course() {
    let mut world = at("pier");
    pass_course(&mut world, Job::Lines);
    leave(&mut world);
    let events = play_until(&mut world, 60 * 1200, port::autopilot::next_input, |w| !w.day.working());
    let back = quit_and_continue(&world, &events);
    assert_eq!(back.day.number, 2);
    assert_eq!(back.kept(), world.kept(), "the day's money and mastery with the courses");
    assert!(back.ledger.money > 0);
}

#[test]
fn a_course_taken_again_saves_nothing() {
    let mut world = at("pier");
    pass_course(&mut world, Job::Lines);
    let before = world.save().unwrap();
    leave(&mut world);
    let events = pass_course(&mut world, Job::Lines);
    assert!(events.iter().any(|e| matches!(e, Event::CoursePassed { first: false, .. })));
    assert!(!events.iter().any(World::saves));
    assert_eq!(world.save().unwrap(), before, "and gives nothing more");
}

#[test]
fn a_slots_line_is_the_morning_a_course_saved() {
    // The title screen's line for the slot says what Continue goes back to,
    // not the money earned since.
    let mut world = at("training");
    let line = format!("Day {}, ${}", world.day.number, world.ledger.money);
    world.ledger.money += 500;
    pass_course(&mut world, Job::Lashing);
    assert_eq!(world.summary(), Some(line.clone()));
    let back = World::load(1, world.tuning.clone(), &world.save().unwrap()).unwrap();
    assert_eq!(back.summary(), Some(line));
}

#[test]
fn each_slots_file_gives_back_its_own_game() {
    // Three games, each with other courses passed, as the shipped game writes
    // its slots: the save's file, with the slot's line.
    let courses: [&[Job]; 3] = [&[Job::Lines], &[Job::Fuel, Job::Stores], &[Job::Stores]];
    let files: Vec<String> = courses
        .iter()
        .map(|jobs| {
            let mut world = at("pier");
            for job in *jobs {
                pass_course(&mut world, *job);
                leave(&mut world);
            }
            let info = SaveInfo { saved_at: Some(1), summary: world.summary() };
            save_json_with::<World>(&world.save().unwrap(), &info)
        })
        .collect();
    for (file, jobs) in files.iter().zip(courses) {
        assert_eq!(read_save_info(file).summary.as_deref(), Some("Day 1, $0"));
        let back = World::load(5, Tuning::default(), &read_save::<World>(file).unwrap()).unwrap();
        assert_eq!(back.training.passed, jobs);
    }
}

#[test]
fn a_save_from_before_courses_were_saved_still_loads_and_saves_a_course() {
    // The save's own shape has not changed: an end of day's from v0.13.
    let old = r#"{"save": 1, "game": "port", "data": {
        "day": 4, "money": 900, "mastery": {"done": [3, 2, 1]}, "trained": ["lines", "fuel"]
    }}"#;
    let mut world = World::load(1, Tuning::default(), &read_save::<World>(old).unwrap()).unwrap();
    assert_eq!((world.day.number, world.ledger.money), (4, 900));
    let events = pass_course(&mut world, Job::Stores);
    let back = quit_and_continue(&world, &events);
    assert_eq!((back.day.number, back.ledger.money), (4, 900));
    assert_eq!(back.training.passed, vec![Job::Lines, Job::Fuel, Job::Stores]);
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
