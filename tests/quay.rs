//! The small quay (M4): building it, coasters and their locks, the forklift
//! and the yard, and whole days with them.

mod common;

use common::{at, play, play_until, press};
use engine::prelude::*;
use port::day::{Day, Stage};
use port::forklift::{self, Spot};
use port::layout::{APRON, LOCKS, PORT_W, SCREEN_W, YARD_SLOTS};
use port::mastery::Job;
use port::port::{Build, Project};
use port::quay::{self, Phase};
use port::worker::Hands;
use port::{Event, Place, Tuning, World};

const B: Input = Input { b: true, ..Input::NONE };
const A: Input = Input { a: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };
const UP: Input = Input { up: true, ..Input::NONE };

fn started(events: &[Event], project: Project) -> bool {
    events.contains(&Event::BuildStarted { project })
}

#[test]
fn the_quay_is_bought_at_the_end_of_a_day_and_opens_mornings_later() {
    let mut world = at("building");
    let tuning = world.tuning.clone();
    // The dredge waits on the quay.
    press(&mut world, DOWN);
    press(&mut world, Input::NONE);
    let events = press(&mut world, A);
    assert!(!started(&events, Project::Dredge));
    assert_eq!(world.ledger.money, 5000);
    // The quay, then the dredge.
    press(&mut world, UP);
    let events = press(&mut world, A);
    assert!(started(&events, Project::Quay));
    assert_eq!(world.ledger.money, 5000 - tuning.build.quay_cost);
    press(&mut world, DOWN);
    let events = press(&mut world, A);
    assert!(started(&events, Project::Dredge));
    assert_eq!(world.ledger.money, 5000 - tuning.build.quay_cost - tuning.build.dredge_cost);
    assert_eq!(world.day.stats.built, tuning.build.quay_cost + tuning.build.dredge_cost);
    // Bought twice is bought once.
    let events = press(&mut world, A);
    assert!(!started(&events, Project::Dredge));

    // Close the board; the next morning the dredge is done and the quay is
    // not: no coasters.
    press(&mut world, B);
    press(&mut world, A);
    assert!(world.day.working());
    assert_eq!(world.port.dredge, Build::Done);
    assert_eq!(world.port.quay, Build::Building { mornings: 1 });
    assert!(world.quay.due.is_empty());
    assert_eq!(world.walk(), port::layout::WALK);

    // Skip to the end of that day, and the morning after: both done.
    world.boats.clear();
    world.day.schedule.clear();
    world.day.clock = Day::length(&world.tuning);
    play_until(&mut world, 60, |_| Input::NONE, |w| !w.day.working());
    let events = play_until(&mut world, 200, |w| if w.prev_input.a { Input::NONE } else { A }, |w| w.day.working());
    assert!(events.contains(&Event::BuildDone { project: Project::Quay }));
    assert!(world.port.coasters());
    assert_eq!(world.quay.due.len(), tuning.coaster.per_day as usize);
    assert_eq!(world.walk(), port::layout::QUAY_WALK);
}

#[test]
fn not_enough_money_builds_nothing() {
    let mut world = at("building");
    world.ledger.money = 100;
    let events = press(&mut world, A);
    assert!(!started(&events, Project::Quay));
    assert_eq!(world.ledger.money, 100);
    assert_eq!(world.port.quay, Build::Not);
}

#[test]
fn no_coaster_comes_before_the_quay_is_built() {
    let mut world = World::new(5, Tuning::default());
    let events = play_until(&mut world, 60 * 60 * 6, port::autopilot::next_input, |w| !w.day.working());
    assert!(!events.iter().any(|e| matches!(e, Event::CoasterArriving { .. } | Event::CoasterWaiting { .. })));
    // The view only scrolls over the pier and its west strip.
    assert!((port::layout::WEST..=0.0).contains(&world.camera_x()), "{}", world.camera_x());
}

#[test]
fn a_lock_is_freed_only_while_the_light_is_on_it() {
    let mut world = at("coaster_lashing");
    let tuning = world.tuning.clone();
    let c = world.quay.coaster().unwrap().clone();
    // Wait for the light to be well off lock 0, and press: a miss.
    play_until(&mut world, 600, |_| Input::NONE, |w| {
        (quay::light(w.frame, c.berthed_at, &tuning) - LOCKS[0].x).abs() > 30.0
    });
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::LockMissed { coaster: c.id, lock: 0, at: Place::NONE }));
    assert!(!world.quay.coaster().unwrap().locks[0].free);
    // Wait for it to come over, and press: freed, but not clean.
    play_until(&mut world, 600, |_| Input::NONE, |w| {
        (quay::light(w.frame + 1, c.berthed_at, &tuning) - LOCKS[0].x).abs() <= 1.5
    });
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::LockFreed { coaster: c.id, lock: 0, clean: false, at: Place::NONE }));
    assert_eq!(world.mastery.done[Job::Lashing.index()], 0);

    // Lock 1, pressed right first time: clean, and counted.
    common::walk_to(&mut world, LOCKS[1]);
    play_until(&mut world, 600, |_| Input::NONE, |w| {
        (quay::light(w.frame + 1, c.berthed_at, &tuning) - LOCKS[1].x).abs() <= 1.5
    });
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::LockFreed { coaster: c.id, lock: 1, clean: true, at: Place::NONE }));
    assert_eq!(world.mastery.done[Job::Lashing.index()], 1);
}

#[test]
fn the_derrick_waits_for_the_apron_to_clear() {
    let mut world = at("coaster_unloading");
    // Nobody moves the pallet: nothing more lands.
    let events = play(&mut world, 60 * 20, |_| Input::NONE);
    assert!(!events.iter().any(|e| matches!(e, Event::PalletLanded { .. })));
    assert_eq!(world.quay.coaster().unwrap().landed, 1);
    assert_eq!(world.quay.pallets.len(), 1);
}

/// You on the forklift in the "forklift" start, stopped.
fn driving() -> World {
    let world = at("forklift");
    assert_eq!(world.worker.hands, Hands::Forklift);
    world
}

#[test]
fn the_forklift_rolls_on_when_let_go_and_tops_out() {
    let mut world = driving();
    let right = Input { right: true, ..Input::NONE };
    play(&mut world, 30, |_| right);
    let moving = world.quay.forklift.speed();
    assert!(moving > 20.0, "{moving}");
    play(&mut world, 240, |_| right);
    assert!(world.quay.forklift.speed() <= world.tuning.forklift.top + 0.01);
    // It stops at the edge of the yard, and the driver with it.
    assert!(world.quay.forklift.pos.x <= forklift::DRIVE.right());
    assert_eq!(world.worker.pos, world.quay.forklift.pos);

    let mut world = driving();
    play(&mut world, 40, |_| right);
    let x = world.quay.forklift.pos.x;
    play(&mut world, 10, |_| Input::NONE);
    assert!(world.quay.forklift.pos.x > x + 2.0, "it rolls on");
    play(&mut world, 300, |_| Input::NONE);
    assert_eq!(world.quay.forklift.speed(), 0.0, "and stops");
}

#[test]
fn pushing_back_brakes_and_only_turns_it_once_stopped() {
    let mut world = driving();
    let right = Input { right: true, ..Input::NONE };
    let left = Input { left: true, ..Input::NONE };
    play(&mut world, 40, |_| right);
    assert!(!world.quay.forklift.facing_left);
    press(&mut world, left);
    assert!(!world.quay.forklift.facing_left, "braking, still facing right");
    play_until(&mut world, 120, |_| left, |w| w.quay.forklift.facing_left);
    assert!(world.quay.forklift.speed() < forklift::TURN + 2.0);
}

/// Puts the forklift with its forks at `point`, moving at `speed`.
fn forks_at(world: &mut World, point: Vec2, speed: f32) {
    let f = &mut world.quay.forklift;
    f.facing_left = false;
    f.pos = point - vec2(forklift::FORKS, 0.0);
    f.vel = vec2(speed, 0.0);
    world.worker.pos = f.pos;
}

#[test]
fn a_pallet_set_down_gently_is_paid_and_counted() {
    let mut world = driving();
    let money = world.ledger.money;
    forks_at(&mut world, YARD_SLOTS[2], 0.0);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::PalletSet { slot: 2, damaged: false, .. })));
    assert_eq!(world.ledger.money - money, world.tuning.coaster.pallet_price);
    assert_eq!(world.mastery.done[Job::Forklift.index()], 1);
    assert_eq!(world.day.stats.pallets, 1);
}

#[test]
fn a_pallet_set_down_too_fast_is_damaged() {
    let mut world = driving();
    let t = world.tuning.clone();
    let money = world.ledger.money;
    let speed = (t.forklift.gentle + t.forklift.pick) / 2.0;
    forks_at(&mut world, YARD_SLOTS[3] - vec2(1.0, 0.0), speed);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::PalletSet { slot: 3, damaged: true, .. })), "{events:?}");
    assert_eq!(world.ledger.money - money, t.coaster.pallet_price - t.forklift.damage_cost);
    assert_eq!(world.mastery.done[Job::Forklift.index()], 0);
    assert_eq!(world.day.stats.damaged, 1);
    // Too fast to set down at all: nothing happens.
    let mut world = driving();
    forks_at(&mut world, YARD_SLOTS[3], t.forklift.pick + 10.0);
    let events = press(&mut world, A);
    assert!(!events.iter().any(|e| matches!(e, Event::PalletSet { .. })));
}

#[test]
fn a_truck_takes_each_pallet_from_the_yard() {
    let mut world = driving();
    forks_at(&mut world, YARD_SLOTS[0], 0.0);
    press(&mut world, A);
    let wait = port::seconds(world.tuning.forklift.truck_seconds) + 2;
    let events = play(&mut world, wait, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::PalletCollected { .. })));
    assert!(world.quay.pallets.is_empty());
}

#[test]
fn you_climb_on_lift_the_pallet_and_climb_off() {
    let mut world = at("coaster_unloading");
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::Mounted { at: Place::NONE }));
    assert_eq!(world.worker.hands, Hands::Forklift);
    // Lifting from afar does nothing; from beside the pallet, stopped, it lifts.
    press(&mut world, Input::NONE);
    let events = press(&mut world, A);
    assert!(!events.iter().any(|e| matches!(e, Event::PalletLifted { .. })));
    forks_at(&mut world, APRON, 0.0);
    world.worker.hands = Hands::Forklift;
    press(&mut world, Input::NONE);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::PalletLifted { .. })));
    assert_eq!(world.quay.pallets[0].spot, Spot::Forks);
    // Off again.
    let events = press(&mut world, B);
    assert!(events.iter().any(|e| e.unplaced() == Event::Dismounted { at: Place::NONE }));
    assert_eq!(world.worker.hands, Hands::Empty);
}

/// Plays a day to its summary, checking every step, with `choose`.
fn whole_day(world: &mut World, choose: impl FnMut(&World) -> Input) -> Vec<Event> {
    let limit = Day::length(&world.tuning) + port::seconds(300.0);
    play_until(world, limit, choose, |w| matches!(w.day.stage, Stage::Summary { .. }))
}

#[test]
fn a_full_crew_works_the_pier_and_the_quay_through_a_day() {
    for seed in 1..=3 {
        let tuning = Tuning { start: "port_crew".to_string(), ..Tuning::default() };
        let mut world = World::new(seed, tuning);
        let due = world.quay.due.len() as u32;
        let money = world.ledger.money;
        // You stand still by the shed; the hands do it all.
        let events = whole_day(&mut world, |_| Input::NONE);
        let s = &world.day.stats;
        assert_eq!(s.coasters, due, "seed {seed}: every coaster worked and paid");
        assert_eq!(s.lost, 0, "seed {seed}");
        assert!(s.served > 0, "seed {seed}");
        let cargo: u32 = events.iter().filter(|e| matches!(e, Event::PalletLanded { .. })).count() as u32;
        assert!(cargo >= due * world.tuning.coaster.pallets_min, "seed {seed}: {cargo} pallets landed");
        assert_eq!(s.pallets, cargo, "seed {seed}: every pallet reached the yard");
        assert_eq!(s.damaged, 0, "seed {seed}");
        let freed = events.iter().filter(|e| matches!(e, Event::LockFreed { .. })).count() as u32;
        assert_eq!(freed, due * 4, "seed {seed}");
        assert_eq!(world.ledger.money - money, s.earned - s.wages, "seed {seed}");
        common::check_saves(&world, &events);
    }
}

/// Kept as out/quay.script for
/// `cargo sim run --set start=quay --input "$(cat out/quay.script)" --sheet every:600`.
#[test]
fn you_alone_can_work_a_coaster() {
    let mut world = at("quay");
    // Only coasters today, and you do every job.
    let due = world.quay.due.len() as u32;
    let mut inputs = Vec::new();
    let events = whole_day(&mut world, |w| {
        let i = port::autopilot::next_input(w);
        inputs.push(i);
        i
    });
    common::keep_script("quay.script", &common::script_of(&inputs));
    assert_eq!(world.day.stats.coasters, due);
    assert!(world.day.stats.pallets > 0);
    assert_eq!(world.day.stats.damaged, 0);
    assert!(world.mastery.done[Job::Lashing.index()] > 0);
    assert!(world.mastery.done[Job::Forklift.index()] > 0);
    assert!(events.iter().any(|e| matches!(e, Event::Paid { .. })));
}

#[test]
fn a_coaster_nobody_works_gives_up_at_closing_and_the_day_ends() {
    let mut world = at("quay");
    world.worker.pos = vec2(60.0, 130.0);
    let events = whole_day(&mut world, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::GaveUp { .. })));
    assert_eq!(world.day.stats.coasters, 0);
    assert!(world.quay.coasters.is_empty());
}

#[test]
fn a_coaster_sails_with_what_is_left_well_past_closing() {
    let mut world = at("coaster_unloading");
    world.quay.coasters[0].landed = 1;
    world.day.clock = Day::length(&world.tuning);
    // Nobody clears the apron: past overtime it leaves anyway, and pays.
    let events = whole_day(&mut world, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::CoasterLeaving { .. })));
    assert_eq!(world.day.stats.coasters, 1);
}

#[test]
fn the_view_follows_you_along_the_quay() {
    let mut world = at("quay");
    world.worker.pos = vec2(20.0, 130.0);
    assert_eq!(world.camera_x(), port::layout::WEST, "over the west strip");
    world.worker.pos = vec2(400.0, 130.0);
    assert_eq!(world.camera_x(), 400.0 - SCREEN_W / 2.0);
    world.worker.pos = vec2(630.0, 130.0);
    assert_eq!(world.camera_x(), PORT_W - SCREEN_W);
    // Walking right goes past the pier's old edge.
    world.worker.pos = vec2(300.0, 130.0);
    play(&mut world, 120, |_| Input { right: true, ..Input::NONE });
    assert!(world.worker.pos.x > 340.0);
}

#[test]
fn coasters_wait_at_anchor_while_the_berth_is_taken() {
    let mut world = at("coaster_lashing");
    world.quay.due = vec![world.day.clock + 1];
    let events = play(&mut world, 5, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::CoasterWaiting { .. })));
    assert_eq!(world.quay.coasters.iter().filter(|c| c.phase == Phase::Waiting).count(), 1);
}

#[test]
fn the_save_keeps_what_is_built_and_an_older_save_still_loads() {
    let mut world = at("building");
    press(&mut world, A);
    let save = world.save().unwrap();
    let loaded = World::load(1, Tuning::default(), &save).unwrap();
    // Loaded, the first of its mornings has passed, as for one who plays on.
    assert_eq!(loaded.port.quay, Build::Building { mornings: world.tuning.build.quay_days - 1 });

    // A save from before the quay: three mastery counts and no port.
    #[derive(serde::Serialize)]
    struct OldMastery {
        done: [u32; 3],
    }
    #[derive(serde::Serialize)]
    struct OldKept {
        day: u32,
        money: i64,
        mastery: OldMastery,
    }
    let old = Save::of(&OldKept { day: 4, money: 900, mastery: OldMastery { done: [12, 6, 5] } });
    let loaded = World::load(1, Tuning::default(), &old).unwrap();
    assert_eq!(loaded.mastery.done, [12, 6, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(loaded.port.quay, Build::Not);
    assert!(loaded.quay.due.is_empty());
}

#[test]
fn the_breakwater_and_its_harbour_light_stand_once_the_quay_is_built() {
    let drawn = |world: &World| {
        let mut list = DrawList::new();
        world.draw(&mut list);
        (list.tagged("breakwater").count(), list.tagged("harbour_light").count())
    };
    assert_eq!(drawn(&at("pier")), (0, 0), "no breakwater before the quay");
    let (arm, light) = drawn(&at("quay"));
    assert!(arm > 0 && light > 0, "{arm} breakwater, {light} light");
    // The light flashes: on two seconds, off one.
    let flashes: Vec<bool> = (0..3).map(|k| port::quay_scene::flashing(k * 60)).collect();
    assert_eq!(flashes, [true, true, false]);
}
