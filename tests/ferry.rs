//! The car ferry (M36): once its ramp is built at the pier's west end, a
//! ferry calls twice a day. Its cars roll onto the ramp one at a time; Z
//! there gets in, the arrows drive, Z in a free bay parks the car, paid and
//! tipped for a neat one. Cleared quickly, the ferry pays a bonus as it
//! leaves; left too long, its own crew drives the rest off.

mod common;

use common::{A, at, play, play_until, press};
use engine::prelude::*;
use port::day::{Day, Stage};
use port::ferry::{Phase, Spot};
use port::layout::ferry::{BAYS, RAMP_END};
use port::mastery::Job;
use port::port::{Build, Project};
use port::worker::Hands;
use port::{Event, Place, Tuning, World, seconds};

/// Drives the car you are in to `bay`, as the car driver would: across above
/// it, then straight down into it.
fn drive_into(world: &mut World, bay: usize) {
    let target = BAYS[bay];
    let above = target - vec2(0.0, 16.0);
    play_until(world, seconds(10.0), |w| port::autopilot::walk_to(w.worker.pos, above), |w| w.worker.pos.distance(above) <= 1.0);
    play_until(world, seconds(10.0), |w| port::autopilot::walk_to(w.worker.pos, target), |w| w.worker.pos.distance(target) <= 1.0);
}

fn driving(world: &World) -> u32 {
    match world.worker.hands {
        Hands::Car { car } => car,
        other => panic!("not in a car: {other:?}"),
    }
}

#[test]
fn the_ramp_needs_the_quay_and_brings_the_car_driver() {
    let mut world = World::empty(7, Tuning::default());
    let tuning = world.tuning.clone();
    assert_eq!(world.port.cannot_buy(Project::Ferry, 100_000, &tuning), Some("Build the quay first."));
    assert!(!world.port.jobs().contains(&Job::Ferry));
    world.port.quay = Build::Done;
    assert_eq!(world.port.cannot_buy(Project::Ferry, 100_000, &tuning), None);
    world.port.ferry = Build::Done;
    assert!(world.port.jobs().contains(&Job::Ferry));
    assert_eq!(Job::Ferry.hand_name(), "Car driver");
}

#[test]
fn a_ferry_calls_twice_a_day_once_the_ramp_is_built() {
    let mut world = at("ferry_crew");
    let mut arrived = 0;
    let mut docked = 0;
    for _ in 0..Day::length(&world.tuning) + seconds(120.0) {
        for event in play(&mut world, 1, |_| Input::NONE) {
            arrived += u32::from(matches!(event, Event::FerryArriving { .. }));
            docked += u32::from(matches!(event, Event::FerryDocked { .. }));
        }
        if matches!(world.day.stage, Stage::Summary { .. }) {
            break;
        }
    }
    assert_eq!((arrived, docked), (2, 2));
    assert_eq!(world.day.stats.ferries, 2);
}

#[test]
fn no_ferry_comes_without_the_ramp() {
    let mut world = at("port_crew");
    let length = Day::length(&world.tuning);
    let events = play(&mut world, length, |_| Input::NONE);
    assert!(!events.iter().any(|e| matches!(e, Event::FerryArriving { .. })));
    assert!(world.ferries.ferry.is_none());
}

#[test]
fn z_at_the_ramps_foot_gets_in_the_waiting_car() {
    let mut world = at("ferry");
    assert_eq!(port::hud::hint(&world), "Z: drive the car off.");
    let id = world.ferries.on_ramp().unwrap().id;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::CarTaken { car: id, at: Place::NONE }), "{events:?}");
    assert_eq!(world.worker.hands, Hands::Car { car: id });
    assert!(world.ferries.on_ramp().is_none());
    assert_eq!(port::hud::hint(&world), "Park it in a free bay, Z.");
}

#[test]
fn a_car_parked_square_in_its_bay_is_paid_tipped_and_teaches_the_job() {
    let mut world = at("ferry");
    press(&mut world, A);
    let id = driving(&world);
    drive_into(&mut world, 3);
    assert_eq!(port::hud::hint(&world), "Z: park here.");
    let money = world.ledger.money;
    let events = press(&mut world, A);
    let t = &world.tuning.ferry;
    let pay = t.pay + t.tip;
    assert!(events.iter().any(|e| e.unplaced() == Event::CarParked { car: id, clean: true, pay, at: Place::NONE }), "{events:?}");
    assert_eq!(world.ledger.money, money + pay);
    assert_eq!(world.worker.hands, Hands::Empty);
    let car = world.ferries.cars.iter().find(|c| c.id == id).unwrap();
    assert!(matches!(car.spot, Spot::Parked { bay: 3, .. }));
    assert_eq!(world.mastery.done[Job::Ferry.index()], 1);
    assert_eq!(world.day.stats.cars, 1);
}

#[test]
fn a_car_left_crooked_is_paid_without_the_tip() {
    let mut world = at("ferry");
    press(&mut world, A);
    let id = driving(&world);
    // Across into the bay from the side, so it sits nose across.
    let target = BAYS[2] + vec2(4.0, 0.0);
    play_until(&mut world, seconds(10.0), |w| port::autopilot::walk_to(w.worker.pos, vec2(w.worker.pos.x, target.y)), |w| {
        (w.worker.pos.y - target.y).abs() <= 1.0
    });
    play_until(&mut world, seconds(10.0), |w| port::autopilot::walk_to(w.worker.pos, target), |w| w.worker.pos.distance(target) <= 1.0);
    let events = press(&mut world, A);
    let pay = world.tuning.ferry.pay;
    assert!(events.iter().any(|e| e.unplaced() == Event::CarParked { car: id, clean: false, pay, at: Place::NONE }), "{events:?}");
    assert_eq!(world.mastery.done[Job::Ferry.index()], 0);
}

#[test]
fn a_taken_bay_or_open_ground_does_not_park() {
    let mut world = at("ferry");
    press(&mut world, A);
    // Bay 1 has a car in it already.
    drive_into(&mut world, 1);
    let events = press(&mut world, A);
    assert!(!events.iter().any(|e| matches!(e, Event::CarParked { .. })));
    assert!(matches!(world.worker.hands, Hands::Car { .. }));
    play(&mut world, seconds(0.5), |_| Input { up: true, ..Input::NONE });
    let events = press(&mut world, A);
    assert!(!events.iter().any(|e| matches!(e, Event::CarParked { .. })));
}

#[test]
fn the_car_stays_on_the_pier() {
    let mut world = at("ferry");
    press(&mut world, A);
    play(&mut world, seconds(3.0), |_| Input { up: true, left: true, ..Input::NONE });
    let walk = port::layout::WALK;
    assert!(world.worker.pos.x >= walk.x && world.worker.pos.y >= walk.y);
    play(&mut world, seconds(8.0), |_| Input { down: true, right: true, ..Input::NONE });
    assert!(world.worker.pos.x <= walk.right() && world.worker.pos.y <= walk.bottom());
}

#[test]
fn cleared_quickly_the_ferry_pays_its_fee_and_bonus_and_leaves() {
    let mut world = at("ferry");
    let t = world.tuning.ferry.clone();
    let mut paid = None;
    let mut events_all = Vec::new();
    for _ in 0..seconds(60.0) {
        let events = play(&mut world, 1, |w| {
            port::autopilot::drive(w, &w.worker, w.prev_input.a, &[Job::Ferry], RAMP_END, port::autopilot::Berths::Both)
        });
        for e in &events {
            if let Event::FerryLeaving { paid: p, quick, .. } = e {
                paid = Some((*p, *quick));
            }
        }
        events_all.extend(events);
        if paid.is_some() {
            break;
        }
    }
    assert_eq!(paid, Some((t.fee + t.quick_bonus, true)), "{events_all:?}");
    assert_eq!(world.ferries.ferry.as_ref().map(|f| f.phase), Some(Phase::Departing));
    // It goes once the last car is off its deck; the driver parks that one.
    play(&mut world, seconds(10.0), |w| {
        port::autopilot::drive(w, &w.worker, w.prev_input.a, &[Job::Ferry], RAMP_END, port::autopilot::Berths::Both)
    });
    assert!(world.ferries.ferry.is_none(), "gone off north");
    assert_eq!(world.day.stats.cars, 4, "the waiting car and three from the deck");
}

#[test]
fn left_too_long_its_own_crew_drives_the_cars_off_and_no_bonus() {
    let mut world = at("ferry");
    world.worker.pos = port::layout::WORKER_START;
    let money = world.ledger.money;
    let events = play_until(&mut world, seconds(90.0), |_| Input::NONE, |w| {
        w.ferries.ferry.as_ref().is_none_or(|f| f.phase == Phase::Departing)
    });
    let fee = world.tuning.ferry.fee;
    assert!(events.iter().any(|e| matches!(e, Event::FerryLeaving { paid, quick: false, .. } if *paid == fee)));
    assert_eq!(world.ledger.money, money + fee);
    assert_eq!(world.day.stats.cars_lost, 4);
    assert!(world.ferries.on_ramp().is_none());
}

#[test]
fn after_a_long_call_it_raises_its_ramp_before_it_pulls_away() {
    let mut world = at("ferry");
    world.worker.pos = port::layout::WORKER_START;
    play_until(&mut world, seconds(90.0), |_| Input::NONE, |w| {
        w.ferries.ferry.as_ref().is_none_or(|f| f.phase == Phase::Departing)
    });
    let full = seconds(world.tuning.ferry.ramp);
    let docked_y = world.ferries.ferry.as_ref().expect("leaving").pos.y;
    let longest = |world: &World| {
        let mut list = DrawList::new();
        world.draw(&mut list);
        list.tagged("ferry_ramp")
            .filter_map(|c| match c.op {
                Op::Rect { rect, .. } => Some(rect.h),
                _ => None,
            })
            .fold(0.0, f32::max)
    };
    let lowered = longest(&world);
    let mut raised_at = None;
    for step in 0..seconds(20.0) {
        play(&mut world, 1, |_| Input::NONE);
        let Some(f) = world.ferries.ferry.as_ref() else { break };
        assert!(f.ramp <= full, "the ramp is down no further than all the way");
        if f.ramp > 0 {
            assert_eq!(f.pos.y, docked_y, "it waits at the pier with its ramp still down");
        } else {
            raised_at.get_or_insert(step);
        }
        assert!(longest(&world) <= lowered, "its ramp never stretches as it goes");
    }
    assert!(raised_at.is_some_and(|step| step <= full), "the ramp is up within its own time: {raised_at:?}");
    assert!(world.ferries.ferry.is_none(), "and the ferry gone");
}

#[test]
fn parked_cars_are_fetched_by_their_owners() {
    let mut world = at("ferry");
    world.worker.pos = port::layout::WORKER_START;
    let parked = world.ferries.cars.iter().find(|c| matches!(c.spot, Spot::Parked { .. })).unwrap().id;
    let stay = seconds(world.tuning.ferry.stay_max) + 2;
    let events = play(&mut world, stay, |_| Input::NONE);
    assert!(events.contains(&Event::CarFetched { car: parked }));
    assert!(world.ferries.cars.iter().all(|c| c.id != parked));
    assert_eq!(world.ferries.free_bays().len(), BAYS.len());
}

#[test]
fn a_hired_car_driver_parks_the_days_cars() {
    let mut world = at("ferry_crew");
    assert!(world.hires.iter().any(|h| h.hand.job == Job::Ferry));
    for _ in 0..Day::length(&world.tuning) + seconds(120.0) {
        play(&mut world, 1, |_| Input::NONE);
        if matches!(world.day.stage, Stage::Summary { .. }) {
            break;
        }
    }
    let s = &world.day.stats;
    assert!(matches!(world.day.stage, Stage::Summary { .. }), "the day ends");
    assert!(s.cars >= 6, "parked {}", s.cars);
    assert_eq!(s.cars_lost, 0);
    assert_eq!(s.ferries, 2);
}

#[test]
fn the_ramp_is_kept_in_the_save() {
    let mut world = at("ferry");
    let save = world.save().expect("a save");
    let loaded = World::load(7, Tuning::default(), &save).expect("loads");
    assert_eq!(loaded.port.ferry, Build::Done);
    assert!(loaded.ferries.cars.is_empty(), "a new morning: the car park empty");
    world.port.ferry = Build::Not;
    assert!(!world.port.jobs().contains(&Job::Ferry));
}
