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
fn a_new_game_knows_nothing_and_the_shed_is_on_the_pier() {
    let world = at("pier");
    assert!(world.training.passed.is_empty());
    assert_eq!(training::waiting(&world), Job::PIER.to_vec(), "the pier's three courses wait");
    assert!(training::built(&world), "the shed stands from the first morning");
    const { assert!(DOOR.x < 0.0, "on the west strip, past the first screen") };
    assert!(world.walk().contains(DOOR), "its door can be reached");
    assert!(drawn(&world, "training_shed", 0) > 0, "it is drawn");
    // The day starts at its door.
    assert_eq!(world.worker.pos, DOOR);
    assert_eq!(port::hud::hint(&world), "Z: the training shed. 3 new courses.");
    assert_eq!(training::pointing_at(&world), None, "no arrow needed at the door");
    // Away from it, an arrow points the way back.
    let mut world = world;
    world.worker.pos = port::layout::PIER_HOME;
    assert_eq!(training::pointing_at(&world), Some(DOOR), "an arrow points at it");
    assert!(drawn(&world, "marker", 0) > 0);
    assert_eq!(port::hud::hint(&world), "Learn the jobs at the training shed.");
    // A start made for testing knows every job.
    assert_eq!(at("full_port").training.passed, Job::ALL.to_vec());
}

#[test]
fn the_pier_cannot_be_worked_before_its_courses() {
    let mut world = at("pier");
    // The first boat in and waiting for its lines.
    play_until(&mut world, 60 * 120, |_| Input::NONE, |w| w.boat().is_some_and(|b| b.phase == port::boat::Phase::AtBerth));
    // Z under its bow asks for nothing.
    let bow = world.boat().unwrap().line_origin(0);
    walk_to(&mut world, port::layout::quay_below(bow));
    for _ in 0..30 {
        tap(&mut world, A);
    }
    assert!(world.boat().unwrap().lines.iter().all(|l| l.state == port::boat::LineState::Aboard), "no line asked for");
    // Nor does the pump give its nozzle, nor a bin its stores.
    walk_to(&mut world, port::layout::PUMP + vec2(0.0, 8.0));
    tap(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Empty);
    walk_to(&mut world, port::layout::BINS[0]);
    tap(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Empty);
}

#[test]
fn a_new_game_learns_the_pier_one_course_after_another_then_works_its_boat() {
    let mut world = at("pier");
    // A good hand goes to the shed first and takes the three courses in a
    // row, each passed card's Z leading on to the next.
    let mut seen = Vec::new();
    let events = play_until(&mut world, 60 * 600, autopilot::next_input, |w| {
        training::waiting(w).is_empty() && w.training.open.is_none()
    });
    for e in &events {
        if let port::Event::CoursePassed { job, .. } = e {
            seen.push(*job);
        }
    }
    assert_eq!(seen, Job::PIER.to_vec(), "Lines, then fuel, then stores");
    assert!(world.day.clock < port::seconds(2.0), "only the walk to the door: {}", world.day.clock);
    // Then the first boat is worked as before.
    play_until(&mut world, 60 * 600, autopilot::next_input, |w| !w.ledger.bills.is_empty());
    assert!(!world.ledger.bills.is_empty(), "the first boat paid");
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
        world.training = training::Training::pier_known();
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
    // Z goes on to the forklift's card, still to learn; X from there goes
    // back to the list, and X again out.
    play(&mut world, 30, |_| Input::NONE);
    tap(&mut world, A);
    assert_eq!(stage(&world), "brief");
    assert!(matches!(world.training.open.as_ref().unwrap().stage, Stage::Brief { job: Job::Forklift }));
    tap(&mut world, B);
    tap(&mut world, B);
    assert_eq!(stage(&world), "shut");
    // Out of the shed with the forklift still to learn, the arrow stays on
    // the shed; once it is learned too it points at the locks.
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
    // With the forklift's course still waiting, Z goes on to its card.
    press(&mut world, Input::NONE);
    play(&mut world, 30, |_| Input::NONE);
    assert_eq!(port::hud::hint(&world), "Z: the next course. X: back to work.");
    tap(&mut world, A);
    assert_eq!(stage(&world), "brief");
    let pick = world.training.open.as_ref().unwrap().pick;
    assert_eq!(world.port.jobs()[pick], Job::Forklift);
    // With nothing waiting, X goes back to the list.
    world.training.passed.push(Job::Forklift);
    tap(&mut world, A);
    play_until(&mut world, 60 * 60, trainee, |w| stage(w) == "passed");
    press(&mut world, Input::NONE);
    play(&mut world, 30, |_| Input::NONE);
    assert_eq!(port::hud::hint(&world), "Z: back to work. X: more courses.");
    tap(&mut world, B);
    assert_eq!(stage(&world), "list");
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
    world.training = training::Training::pier_known();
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
fn the_card_a_practice_ends_on_is_no_time_played() {
    let mut world = at("training");
    walk_to(&mut world, DOOR);
    assert!(world.in_play(0));
    tap(&mut world, A);
    assert_eq!(stage(&world), "list");
    assert!(world.in_play(0), "choosing a course is play");
    tap(&mut world, B);
    open_course(&mut world, Job::Lashing);
    assert!(world.in_play(0), "and so is reading how");
    tap(&mut world, A);
    assert_eq!(stage(&world), "practice");
    assert!(world.in_play(0));
    play_until(&mut world, 60 * 60, trainee, |w| stage(w) == "passed");
    assert!(!world.in_play(0));
    play(&mut world, 40, |_| Input::NONE);
    assert!(!world.in_play(0), "it waits for a press");
    tap(&mut world, A);
    assert_eq!(stage(&world), "brief");
    assert!(world.in_play(0));

    // One that went wrong waits under its card too.
    let mut world = at("full_port");
    world.training = training::Training::pier_known();
    open_course(&mut world, Job::Bunker);
    tap(&mut world, A);
    practice_mut(&mut world).barge.bumped = true;
    press(&mut world, Input::NONE);
    assert_eq!(stage(&world), "failed");
    assert!(!world.in_play(0));
    play(&mut world, 40, |_| Input::NONE);
    assert!(!world.in_play(0));
    tap(&mut world, A);
    assert_eq!(stage(&world), "practice");
    assert!(world.in_play(0), "tried again");
}

#[test]
fn the_pier_courses_fail_on_a_spill_or_a_wrong_item() {
    for (job, spoil) in [
        (Job::Fuel, (|p: &mut World| p.boats.iter_mut().for_each(|b| b.spilled = 1.0)) as fn(&mut World)),
        (Job::Stores, |p: &mut World| p.boats.iter_mut().for_each(|b| b.wrong_items = 1)),
    ] {
        let mut world = at("full_port");
        world.training = training::Training::pier_known();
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
    world.training = training::Training::pier_known();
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

#[test]
fn each_day_starts_at_the_shed_on_the_west_strip() {
    let world = at("full_port");
    assert_eq!(world.worker.pos, port::layout::WORKER_START);
    assert!(training::at_door(&world), "Z goes straight in");
    assert_eq!(world.camera_x(), port::layout::WEST, "the view on the west strip");
    // The shed stands clear of the ferry's car park.
    let shed = port::layout::training::SHED;
    for bay in port::layout::ferry::BAYS {
        assert!(bay.x - port::layout::ferry::BAY_W / 2.0 > shed.right(), "bay at {bay:?}");
    }
    // After a day's work, the next morning starts back at its door.
    let mut world = at("closing");
    let day = world.day.number;
    play_until(&mut world, 60 * 60 * 4, autopilot::next_input, |w| w.day.number > day);
    assert!(world.day.working());
    assert_eq!(world.worker.pos, DOOR);
}

/// The step a practice shows, and its line.
fn step_shown(world: &World) -> (usize, &'static str) {
    match &world.training.open.as_ref().unwrap().stage {
        Stage::Practice { job, step, .. } => (*step, courses::course(*job).steps[*step].text),
        other => panic!("no practice: {other:?}"),
    }
}

#[test]
fn the_lines_course_ties_off_both_lines_and_shows_the_stern_once_the_bow_is_fast() {
    let mut world = at("pier");
    open_course(&mut world, Job::Lines);
    tap(&mut world, A);
    assert_eq!(step_shown(&world).1, "Z under the bow: ask for its line");
    // A good hand until the bow line is fast: not passed yet, and the line
    // and arrow move on to the stern.
    play_until(&mut world, 60 * 60, trainee, |w| {
        practice(w).and_then(|p| p.boat()).is_some_and(|b| b.lines[0].state == port::boat::LineState::Fast)
    });
    assert_eq!(stage(&world), "practice", "one line is not the course");
    assert_eq!(step_shown(&world).1, "Now Z under the stern for its line");
    let p = practice(&world).unwrap();
    let marker = (courses::course(Job::Lines).steps[step_shown(&world).0].marker)(p);
    let stern = port::layout::quay_below(p.boat().unwrap().line_origin(1));
    assert_eq!(marker, Some(Marker::Over(stern)), "the arrow under the stern");
    play_until(&mut world, 60 * 60, trainee, |w| stage(w) == "passed");
    assert!(world.training.knows(Job::Lines));
}

#[test]
fn a_line_let_hit_the_quay_stops_the_lines_course_and_says_why() {
    let mut world = at("pier");
    open_course(&mut world, Job::Lines);
    tap(&mut world, A);
    // Ask for the bow line, then let it fall.
    tap(&mut world, A);
    let events = play_until(&mut world, 60 * 10, |_| Input::NONE, |w| stage(w) == "failed");
    assert!(events.iter().any(|e| matches!(e, port::Event::CourseFailed { job: Job::Lines })));
    match &world.training.open.as_ref().unwrap().stage {
        Stage::Failed { why, .. } => assert_eq!(why, "The line hit the quay: catch it."),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_step_undone_shows_again() {
    let mut world = at("pier");
    open_course(&mut world, Job::Stores);
    tap(&mut world, A);
    play_until(&mut world, 60 * 30, trainee, |w| practice(w).is_some_and(|p| matches!(p.worker.hands, Hands::Item { .. })));
    assert_eq!(step_shown(&world).0, 1, "to hand it up");
    // Put back with X: back to taking it.
    tap(&mut world, B);
    assert!(practice(&world).is_some_and(|p| p.worker.hands == Hands::Empty));
    assert_eq!(step_shown(&world).0, 0);
}

/// The practice of `job` under way in a port with everything built.
fn practising(job: Job) -> World {
    let mut world = at("full_port");
    world.training = training::Training::pier_known();
    world.training.passed.retain(|j| *j != job);
    open_course(&mut world, job);
    tap(&mut world, A);
    world
}

/// The words of the toast over the practice.
fn toast(world: &World) -> Option<&str> {
    practice(world)?.toast.as_ref().map(|t| t.text.as_str())
}

#[test]
fn a_course_with_no_chance_left_stops_and_says_so() {
    use port::terminal::Spot;
    type Slip = (Job, fn(&mut World));
    let cases: [Slip; 7] = [
        (Job::Lashing, |p| p.quay.coasters[0].locks.iter_mut().for_each(|l| l.misses = 1)),
        (Job::Forklift, |p| {
            p.quay.coasters.clear();
            p.quay.pallets.iter_mut().for_each(|b| b.paid = true);
        }),
        (Job::Crane, |p| p.terminal.feeders[0].bays.iter_mut().for_each(Vec::clear)),
        (Job::Stacker, |p| p.terminal.boxes.retain(|b| !matches!(b.spot, Spot::Yard { .. }))),
        (Job::Ferry, |p| {
            p.ferries.cars.clear();
            p.ferries.ferry = None;
        }),
        (Job::Fish, |p| p.boats[0].landed = p.boats[0].catch),
        (Job::Shunter, |p| p.yard.wagons.iter_mut().for_each(|w| w.rough = true)),
    ];
    for (job, run_out) in cases {
        let mut world = practising(job);
        assert_eq!(stage(&world), "practice", "{job:?} does not stop by itself");
        run_out(practice_mut(&mut world));
        press(&mut world, Input::NONE);
        assert_eq!(stage(&world), "failed", "{job:?}");
        match &world.training.open.as_ref().unwrap().stage {
            Stage::Failed { why, .. } => assert!(why.len() <= 36, "{job:?}: {why:?} does not fit its card"),
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_missed_lock_says_so_and_the_arrow_moves_to_the_next() {
    let mut world = practising(Job::Lashing);
    let arrow = |w: &World| (courses::course(Job::Lashing).steps[0].marker)(practice(w).unwrap());
    assert_eq!(arrow(&world), Some(Marker::Over(port::layout::LOCKS[0])));
    // Z with the light well off the lock.
    play_until(&mut world, 60 * 10, |_| Input::NONE, |w| {
        let p = practice(w).unwrap();
        let c = p.quay.coaster().unwrap();
        port::quay::lit(p.frame, c.berthed_at, p.terminal.weather, &p.tuning) == Some(3)
    });
    press(&mut world, A);
    assert_eq!(toast(&world), Some("Missed! Try the next lock."));
    assert_eq!(arrow(&world), Some(Marker::Over(port::layout::LOCKS[1])), "only a first try counts");
}

#[test]
fn the_wrong_thing_in_hand_is_put_back_before_the_step() {
    let mut world = practising(Job::Stores);
    // It wants ice and rope; provisions are no use to it.
    practice_mut(&mut world).worker.hands = Hands::Item { item: port::stores::Item::Provisions };
    press(&mut world, Input::NONE);
    let p = practice(&world).unwrap();
    assert_eq!(step_shown(&world).0, 0, "not on to handing it up");
    assert_eq!(training::step_line(Job::Stores, p, 0), training::AWRY);
    tap(&mut world, B);
    let p = practice(&world).unwrap();
    assert_eq!(p.worker.hands, Hands::Empty);
    assert_eq!(training::step_line(Job::Stores, p, 0), "Z at the bin of what it wants");
}

#[test]
fn climbing_off_part_way_shows_the_way_back_on() {
    let mut world = practising(Job::Forklift);
    play_until(&mut world, 60 * 30, trainee, |w| step_shown(w).0 == 2);
    practice_mut(&mut world).worker.hands = Hands::Empty;
    press(&mut world, Input::NONE);
    assert_eq!(step_shown(&world).1, "Z by the forklift to climb on");
}

/// Every arrow drawn: the top and bottom of all its pixels on the screen.
fn arrow_spans(world: &World) -> Option<(f32, f32)> {
    let mut d = DrawList::new();
    world.draw(&mut d);
    let ys: Vec<f32> = d
        .tagged("marker")
        .filter_map(|c| match &c.op {
            Op::Rect { rect, .. } => Some([rect.y, rect.bottom()]),
            _ => None,
        })
        .flatten()
        .collect();
    Some((ys.iter().copied().reduce(f32::min)?, ys.iter().copied().reduce(f32::max)?))
}

#[test]
fn the_tug_is_shown_the_high_end_then_the_middle_clear_of_the_bars() {
    let mut world = practising(Job::Tug);
    tap(&mut world, A);
    assert_eq!(step_shown(&world).0, 1);
    let at = |w: &World| match (courses::course(Job::Tug).steps[step_shown(w).0].marker)(practice(w).unwrap()) {
        Some(Marker::Over(at)) => at,
        other => panic!("{other:?}"),
    };
    let ship = practice(&world).unwrap().terminal.feeders[0].clone();
    assert!(at(&world).x < ship.pos.x - 20.0 && at(&world).y < ship.pos.y, "seaward of her high end, to the west");
    let (top, _) = arrow_spans(&world).expect("an arrow");
    assert!(top >= 21.0, "the arrow is under the bars: {top}");
    // Flat, it moves to her middle.
    play_until(&mut world, 60 * 90, trainee, |w| step_shown(w).0 == 2);
    let ship = practice(&world).unwrap().terminal.feeders[0].clone();
    assert!((at(&world).x - ship.pos.x).abs() < 50.0);
}

#[test]
fn the_flagged_box_stands_clear_of_the_words() {
    let world = practising(Job::Customs);
    let p = practice(&world).unwrap();
    let held = p.terminal.boxes.iter().find(|b| b.held()).expect("a box customs holds");
    let at = port::terminal::box_at(&p.terminal, held);
    assert!(at.y + 6.0 - p.camera_y() < CANVAS_H as f32 - 22.0, "under the step's line");
}

#[test]
fn an_untrained_job_says_so_wherever_it_is_worked() {
    // At the first and last locks, far from the quay's middle.
    let mut world = at("coaster_lashing");
    world.training = training::Training::pier_known();
    for lock in port::layout::LOCKS {
        world.worker.pos = lock;
        assert_eq!(port::hud::hint(&world), "Lashing: train first, at the shed.");
    }
    // At the east berth's crane.
    let mut world = at("east_busy");
    world.training.passed.retain(|j| *j != Job::Crane);
    assert_eq!(port::hud::hint(&world), "Crane: train first, at the shed.");
    // A job you know keeps its words by one you don't: the fitter has no
    // work at a sound crane's ladder, and all of it at a broken one's.
    let mut world = at("feeder");
    world.worker.hands = Hands::Empty;
    world.worker.pos = world.terminal.crane.ladder();
    world.training.passed.retain(|j| *j != Job::Fitter);
    assert_eq!(port::hud::hint(&world), "Z: climb up to the crane.");
    let mut world = at("broken_crane");
    world.training.passed.retain(|j| *j != Job::Fitter);
    assert_eq!(port::hud::hint(&world), "Fitter: train first, at the shed.");
}

#[test]
fn every_building_that_brings_a_job_brings_its_course() {
    use port::port::Project;
    let mut world = at("pier");
    world.training = training::Training::pier_known();
    let mut seen = Job::PIER.to_vec();
    for project in Project::ALL {
        world.ledger.money = 1_000_000;
        let mut money = world.ledger.money;
        let tuning = world.tuning.clone();
        assert!(world.port.buy(project, &mut money, &tuning, &mut Vec::new()), "{project:?} can be bought in order");
        let day = world.day.number;
        // Mornings until it is ready.
        while world.port.build(project) != port::port::Build::Done {
            world.day.stage = port::day::Stage::Summary { since: port::seconds(1.0) };
            tap(&mut world, A);
            assert!(world.day.number < day + 10, "{project:?} never opens");
        }
        for job in training::waiting(&world).into_iter().filter(|j| !seen.contains(j)).collect::<Vec<_>>() {
            // On the list, its course opens, and its place can be walked to.
            open_course(&mut world, job);
            assert_eq!(courses::course(job).job, job);
            tap(&mut world, B);
            tap(&mut world, B);
            let place = training::place(&world, job);
            let walk = world.walk();
            let near = vec2(place.x.clamp(walk.x, walk.right()), place.y.clamp(walk.y, walk.bottom()));
            assert!(near.distance(place) < training::FOUND_REACH, "{job:?}: the arrow leads out of reach");
            seen.push(job);
        }
    }
    seen.sort();
    assert_eq!(seen, Job::ALL.to_vec(), "every job is reached by building");
}

fn practice(world: &World) -> Option<&World> {
    training::practice(world)
}
