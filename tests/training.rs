//! The training shed (M42): new jobs learned there before they can be
//! worked, the day standing still inside, every course passable, the arrow
//! to a job just learned, and what a save keeps.

mod common;

use common::{A, B, at, play, play_until, press, walk_to};
use engine::prelude::*;
use port::autopilot::{self, Berths};
use port::courses::{self, COURSES};
use port::layout::training::DOOR;
use port::mastery::Job;
use port::training::{self, Stage};
use port::worker::Hands;
use port::{Kept, World};

const ENTER: Input = Input { start: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };

/// Presses `input` for a step, then lets it go for a step.
fn tap(world: &mut World, input: Input) {
    press(world, input);
    press(world, Input::NONE);
}

/// How many draw commands of the frame are tagged `kind`, `id`.
fn drawn(world: &World, kind: &str, id: u32) -> usize {
    let mut d = DrawList::new();
    world.draw(&mut d);
    d.tagged(kind).filter(|c| c.tag.is_some_and(|t| t.id == id)).count()
}

/// The stage of the shed, as a short name.
fn stage(world: &World) -> &'static str {
    match world.training.open.as_ref().map(|s| &s.stage) {
        None => "shut",
        Some(Stage::List) => "list",
        Some(Stage::Brief { .. }) => "brief",
        Some(Stage::Practice { .. }) => "practice",
        Some(Stage::Passed { .. }) => "passed",
        Some(Stage::Failed { .. }) => "failed",
    }
}

/// Opens the shed from its door and the card of `job`.
fn open_course(world: &mut World, job: Job) {
    walk_to(world, DOOR);
    tap(world, A);
    assert_eq!(stage(world), "list");
    let k = world.port.jobs().iter().position(|j| *j == job).expect("the port has the job");
    while world.training.open.as_ref().unwrap().pick != k {
        tap(world, DOWN);
    }
    tap(world, A);
    assert_eq!(stage(world), "brief");
}

/// A good hand's input in the practice under way, for its course's job.
fn trainee(world: &World) -> Input {
    let shed = world.training.open.as_ref().unwrap();
    let Stage::Practice { job, world: p, .. } = &shed.stage else { return Input::NONE };
    autopilot::drive(p, &p.worker, p.prev_input.a, &[*job], port::crew::home(*job), Berths::Both)
}

#[test]
fn a_new_game_knows_the_pier_and_no_more() {
    let world = at("pier");
    assert_eq!(world.training.passed, Job::PIER.to_vec());
    assert!(training::waiting(&world).is_empty(), "the pier's jobs need no course");
    assert!(!training::built(&world), "the shed comes with the quay");
    // A start made for testing knows every job.
    assert_eq!(at("full_port").training.passed, Job::ALL.to_vec());
}

#[test]
fn the_quay_brings_two_courses_and_an_arrow_to_the_shed() {
    let world = at("training");
    assert_eq!(training::waiting(&world), vec![Job::Lashing, Job::Forklift]);
    assert_eq!(training::pointing_at(&world), Some(DOOR));
    assert!(drawn(&world, "marker", 0) > 0, "an arrow points at the shed");
    assert!(drawn(&world, "training_lamp", 1) > 0, "its lamp is lit for a course");
    assert_eq!(port::hud::hint(&world), "New course: go to the training shed.");
}

#[test]
fn an_untrained_job_cannot_be_worked() {
    let mut world = at("training");
    let forklift = world.quay.forklift.pos;
    walk_to(&mut world, forklift + vec2(-8.0, 0.0));
    assert_eq!(port::hud::hint(&world), "Forklift: train first, at the shed.");
    tap(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Empty, "you cannot climb on before the course");
    // Once learned, it can.
    world.training.passed.push(Job::Forklift);
    tap(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Forklift);
}

#[test]
fn the_day_stands_still_in_the_shed() {
    let mut world = at("training");
    world.day.schedule = vec![world.day.clock + 30];
    walk_to(&mut world, DOOR);
    assert_eq!(port::hud::hint(&world), "Z: the training shed. 2 new courses.");
    let (clock, pos) = (world.day.clock, world.worker.pos);
    let events = press(&mut world, A);
    assert!(events.contains(&port::Event::ShedOpened));
    assert_eq!(stage(&world), "list");
    // On the list, on a card and in a practice, the port waits.
    play(&mut world, 120, |_| Input::NONE);
    tap(&mut world, A);
    assert_eq!(stage(&world), "brief");
    tap(&mut world, A);
    assert_eq!(stage(&world), "practice");
    play(&mut world, 600, |_| Input { right: true, ..Input::NONE });
    assert_eq!(world.day.clock, clock, "the day's clock stood still");
    assert!(world.boats.is_empty(), "no boat came in while you trained");
    assert_eq!(world.worker.pos, pos, "you stayed at the door");
    // Enter stops the practice, X goes back to the list and leaves.
    tap(&mut world, ENTER);
    assert_eq!(stage(&world), "brief");
    tap(&mut world, B);
    assert_eq!(stage(&world), "list");
    let events = press(&mut world, B);
    assert!(events.contains(&port::Event::ShedClosed));
    assert_eq!(stage(&world), "shut");
    play(&mut world, 60, |_| Input::NONE);
    assert!(world.day.clock > clock, "the day goes on once you are out");
}

#[test]
fn every_course_can_be_passed_by_a_good_hand() {
    let mut log = Vec::new();
    for course in &COURSES {
        let job = course.job;
        let mut world = at("full_port");
        world.training = training::Training::new_game();
        if Job::PIER.contains(&job) {
            world.training.passed.retain(|j| *j != job);
        }
        open_course(&mut world, job);
        let clock = world.day.clock;
        tap(&mut world, A);
        let limit = 60 * 150;
        let mut frames = 0;
        while stage(&world) == "practice" && frames < limit {
            play(&mut world, 1, trainee);
            frames += 1;
        }
        assert_eq!(stage(&world), "passed", "{job:?}: not passed in {limit} steps");
        assert!(world.training.knows(job), "{job:?} learned");
        assert_eq!(world.day.clock, clock, "{job:?}: the day stood still");
        log.push(format!("{:?} {:.1}s", job, frames as f32 / 60.0));
    }
    println!("{}", log.join(", "));
}

#[test]
fn a_course_passed_counts_and_points_the_way() {
    let mut world = at("training");
    open_course(&mut world, Job::Lashing);
    tap(&mut world, A);
    let events = play_until(&mut world, 60 * 60, trainee, |w| stage(w) == "passed");
    let _ = events;
    assert!(world.training.knows(Job::Lashing));
    assert_eq!(world.mastery.done[Job::Lashing.index()], 1, "the course is the job's first clean work");
    assert_eq!(world.training.unvisited, vec![Job::Lashing]);
    // Out of the shed with the forklift still to learn, the arrow stays on
    // the shed; once it is learned too it points at the locks.
    play(&mut world, 30, |_| Input::NONE);
    tap(&mut world, A);
    assert_eq!(stage(&world), "shut");
    assert_eq!(training::pointing_at(&world), None, "at the door, no arrow at the door");
    world.training.passed.push(Job::Forklift);
    let locks = training::place(&world, Job::Lashing);
    assert_eq!(training::pointing_at(&world), Some(locks));
    walk_to(&mut world, locks + vec2(0.0, 12.0));
    assert!(world.training.unvisited.is_empty(), "found once you get there");
    assert_eq!(training::pointing_at(&world), None);
}

#[test]
fn a_course_can_be_taken_again() {
    let mut world = at("training");
    world.training.passed.push(Job::Lashing);
    open_course(&mut world, Job::Lashing);
    tap(&mut world, A);
    play_until(&mut world, 60 * 60, trainee, |w| stage(w) == "passed");
    assert_eq!(world.mastery.done[Job::Lashing.index()], 0, "only the first pass counts");
    assert!(world.training.unvisited.is_empty());
    // X goes back to the list, with the forklift's course picked.
    press(&mut world, Input::NONE);
    play(&mut world, 30, |_| Input::NONE);
    tap(&mut world, B);
    assert_eq!(stage(&world), "list");
    let pick = world.training.open.as_ref().unwrap().pick;
    assert_eq!(world.port.jobs()[pick], Job::Forklift);
}

/// The practice under way, to change.
fn practice_mut(world: &mut World) -> &mut World {
    match &mut world.training.open.as_mut().unwrap().stage {
        Stage::Practice { world, .. } => world,
        other => panic!("no practice: {other:?}"),
    }
}

#[test]
fn a_practice_that_goes_wrong_stops_and_offers_it_again() {
    let mut world = at("full_port");
    world.training = training::Training::new_game();
    open_course(&mut world, Job::Bunker);
    tap(&mut world, A);
    assert_eq!(stage(&world), "practice");
    // The barge knocks a hull: this practice's ship can no longer be a
    // clean job.
    practice_mut(&mut world).barge.bumped = true;
    let events = press(&mut world, Input::NONE);
    assert_eq!(stage(&world), "failed");
    assert!(events.iter().any(|e| matches!(e, port::Event::CourseFailed { job: Job::Bunker })));
    assert!(drawn(&world, "training_failed", 0) > 0, "the card says why");
    assert_eq!(port::hud::hint(&world), "Z: try again. X: back to the card.");
    // Held still under the card.
    let frame = training::failed(&world).unwrap().frame;
    play(&mut world, 40, |_| Input::NONE);
    assert_eq!(training::failed(&world).unwrap().frame, frame);
    // Z starts it again from the beginning.
    tap(&mut world, A);
    assert_eq!(stage(&world), "practice");
    assert!(!practice_mut(&mut world).barge.bumped);
    // X from a failed practice goes back to the card.
    practice_mut(&mut world).barge.bumped = true;
    press(&mut world, Input::NONE);
    play(&mut world, 40, |_| Input::NONE);
    tap(&mut world, B);
    assert_eq!(stage(&world), "brief");
    assert!(!world.training.knows(Job::Bunker));
}

#[test]
fn the_pier_courses_fail_on_a_spill_or_a_wrong_item() {
    for (job, spoil) in [
        (Job::Fuel, (|p: &mut World| p.boats.iter_mut().for_each(|b| b.spilled = 1.0)) as fn(&mut World)),
        (Job::Stores, |p: &mut World| p.boats.iter_mut().for_each(|b| b.wrong_items = 1)),
    ] {
        let mut world = at("full_port");
        world.training = training::Training::new_game();
        world.training.passed.retain(|j| *j != job);
        open_course(&mut world, job);
        tap(&mut world, A);
        play(&mut world, 30, |_| Input::NONE);
        assert_eq!(stage(&world), "practice", "{job:?} does not fail by itself");
        spoil(practice_mut(&mut world));
        press(&mut world, Input::NONE);
        assert_eq!(stage(&world), "failed", "{job:?}");
    }
}

#[test]
fn a_step_long_stuck_says_how_to_start_over() {
    let mut world = at("full_port");
    world.training = training::Training::new_game();
    open_course(&mut world, Job::Tug);
    tap(&mut world, A);
    assert_eq!(drawn(&world, "training_stuck", 1), 0);
    if let Stage::Practice { age, .. } = &mut world.training.open.as_mut().unwrap().stage {
        *age = training::STUCK;
    }
    assert!(drawn(&world, "training_stuck", 1) > 0);
}

#[test]
fn a_save_keeps_what_you_learned() {
    let mut world = at("training");
    world.training.passed.push(Job::Lashing);
    let save = world.save().unwrap();
    let back = World::load(1, world.tuning.clone(), &save).unwrap();
    assert_eq!(back.training.passed, world.training.passed);
    // A save from before the shed knows every job its port has.
    let mut kept: Kept = save.read().unwrap();
    kept.trained = None;
    let old = World::load(1, world.tuning.clone(), &Save::of(&kept)).unwrap();
    assert_eq!(old.training.passed, old.port.jobs());
}

#[test]
fn the_course_start_draws_the_practice() {
    let world = at("course");
    assert_eq!(stage(&world), "practice");
    assert!(drawn(&world, "training_bar", 1) > 0, "the course's band");
    assert!(drawn(&world, "training_step", 1) > 0, "the step's line");
    assert!(drawn(&world, "marker", 0) > 0, "the step's arrow");
}

#[test]
fn course_words_fit() {
    for (course, job) in COURSES.iter().zip(Job::ALL) {
        assert_eq!(course.job, job, "the courses are in the jobs' order");
        assert!(!course.steps.is_empty());
        for step in course.steps {
            assert!(step.text.len() <= 35, "{job:?}: {:?} is too long", step.text);
        }
        assert!(training::whereabouts(job).len() <= 36, "{job:?}: where it is done is too long");
        assert!(format!("{} work is yours now.", job.hand_name()).len() <= 37);
        let _ = courses::course(job);
    }
}
