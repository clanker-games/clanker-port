//! The truck gate (M11): building it, trucks coming for the yard's boxes, the
//! reach stacker that loads them, the view scrolling down to the bays, and
//! whole days with a hand on each berth's stacker.

mod common;

use common::{A, at, play, play_until};
use engine::prelude::*;
use port::autopilot;
use port::crew;
use port::gate::Phase;
use port::layout::gate::{STACKER_HOME, WALK_BOTTOM};
use port::layout::terminal::slot;
use port::mastery::Job;
use port::port::{Build, Project};
use port::terminal::Spot;
use port::worker::Hands;
use port::{Event, Tuning, World};

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

#[test]
fn the_gate_comes_after_the_berth_and_brings_the_stacker_job() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.ledger.money = 50_000;
    let mut events = Vec::new();
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    assert!(!port.buy(Project::Gate, money, &tuning, &mut events), "the berth comes first");
    port.quay = Build::Done;
    port.dredge = Build::Done;
    port.berth = Build::Done;
    assert!(!port.jobs().contains(&Job::Stacker));
    assert!(port.buy(Project::Gate, money, &tuning, &mut events));
    assert_eq!(*money, 50_000 - tuning.build.gate_cost);
    for _ in 0..tuning.build.gate_days {
        port.morning(&mut events);
    }
    assert!(world.port.gate());
    assert!(world.port.jobs().contains(&Job::Stacker));
    let world = World::load(1, tuning, &Save::of(&world.kept())).unwrap();
    assert!(world.terminal.gate, "the gate is open the next morning");
    assert_eq!(world.walk().bottom(), WALK_BOTTOM, "you can walk down to the bays");
}

#[test]
fn you_lift_a_box_and_set_it_on_a_waiting_truck_for_the_fee() {
    let mut world = at("gate");
    let money = world.ledger.money;
    let events = play_until(&mut world, port::seconds(60.0), autopilot::next_input, |w| w.day.stats.trucked > 0);
    assert_eq!(world.worker.hands, Hands::Stacker, "you climbed on");
    assert_eq!(count(&events, |e| matches!(e, Event::BoxLifted { .. })), 1);
    assert!(events.iter().any(|e| matches!(e, Event::TruckLoaded { quick: true, .. })));
    assert_eq!(world.ledger.money - money, world.tuning.gate.fee);
    assert_eq!(world.mastery.done[Job::Stacker.index()], 1, "loaded quickly");
    assert_eq!(world.terminal.boxes.len(), 5, "the box went on the truck");
    // The loaded truck drives back out of the gate.
    let loaded = world.terminal.trucks.iter().find(|t| t.cargo.is_some()).unwrap().id;
    let events = play_until(&mut world, port::seconds(40.0), |_| Input::NONE, |w| {
        !w.terminal.trucks.iter().any(|t| t.id == loaded)
    });
    assert!(events.iter().any(|e| matches!(e, Event::TruckLeft { truck, empty: false } if *truck == loaded)));
}

#[test]
fn a_truck_loaded_once_its_bar_is_no_longer_green_pays_but_does_not_count() {
    let mut world = at("gate");
    // The bar over a waiting truck is green while loading it is quick.
    let bars = |world: &World| {
        let mut list = DrawList::new();
        world.draw(&mut list);
        list.tagged("patience").filter_map(|c| if let Op::Rect { color, .. } = c.op { Some(color) } else { None }).collect::<Vec<_>>()
    };
    assert!(bars(&world).contains(&port::scene::pal::GREEN));
    world.tuning.gate.quick = 0.0;
    play(&mut world, 2, |_| Input::NONE);
    assert!(!bars(&world).contains(&port::scene::pal::GREEN), "past quick, no longer green");
    let money = world.ledger.money;
    let events = play_until(&mut world, port::seconds(60.0), autopilot::next_input, |w| w.day.stats.trucked > 0);
    assert!(events.iter().any(|e| matches!(e, Event::TruckLoaded { quick: false, .. })));
    assert_eq!(world.ledger.money - money, world.tuning.gate.fee);
    assert_eq!(world.mastery.done[Job::Stacker.index()], 0, "too slow to count");
    assert_eq!(world.toast.as_ref().unwrap().text, "Loaded, but too slow to count.");
}

#[test]
fn the_stacker_lifts_only_when_nearly_stopped_and_never_a_box_customs_holds() {
    let mut world = at("gate");
    play(&mut world, 1, |_| A);
    assert_eq!(world.worker.hands, Hands::Stacker);
    // Line up on row B's box in slot 3, moving fast.
    let target = slot(1, 3) - (world.terminal.stackers[0].load_at() - world.terminal.stackers[0].pos);
    world.terminal.stackers[0].pos = target;
    world.terminal.stackers[0].vel = vec2(30.0, 0.0);
    let events = play(&mut world, 1, |_| A);
    assert_eq!(count(&events, |e| matches!(e, Event::BoxLifted { .. })), 0, "too fast to lift");
    // Stopped, but customs holds that box.
    world.terminal.stackers[0].pos = target;
    world.terminal.stackers[0].vel = Vec2::ZERO;
    let k = world.terminal.boxes.iter().position(|b| b.spot == Spot::Yard { row: 1, slot: 3, left: 0 }).unwrap();
    world.terminal.boxes[k].flagged = true;
    play(&mut world, 1, |_| Input::NONE);
    let events = play(&mut world, 1, |_| A);
    assert_eq!(count(&events, |e| matches!(e, Event::BoxLifted { .. })), 0, "customs holds it");
    // Cleared, it lifts.
    world.terminal.boxes[k].cleared = true;
    play(&mut world, 1, |_| Input::NONE);
    let events = play(&mut world, 1, |_| A);
    assert_eq!(count(&events, |e| matches!(e, Event::BoxLifted { .. })), 1);
    assert_eq!(world.terminal.on_stacker(0), Some(k));
}

#[test]
fn a_truck_nobody_loads_leaves_empty_and_the_yard_keeps_its_boxes() {
    let mut world = at("gate");
    let first = world.terminal.trucks[0].id;
    let wait = port::seconds(world.tuning.gate.patience) + port::seconds(20.0);
    let events = play(&mut world, wait, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::TruckLeft { truck, empty: true } if *truck == first)));
    assert_eq!(world.terminal.boxes.len(), 6, "with the gate, boxes wait in the yard for a truck");
    assert_eq!(count(&events, |e| matches!(e, Event::BoxCollected { .. })), 0);
    assert_eq!(world.day.stats.trucked, 0);
}

#[test]
fn trucks_come_one_at_a_time_for_the_boxes_there_are() {
    let mut world = at("gate");
    world.terminal.trucks.clear();
    world.terminal.boxes.truncate(3);
    world.terminal.next_truck = 0;
    let gap = port::seconds(world.tuning.gate.truck_gap);
    let events = play(&mut world, gap * 6, |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::TruckArriving { .. })), 3, "a truck for each box");
    let bays: Vec<usize> = world.terminal.trucks.iter().map(|t| t.bay).collect();
    assert_eq!(bays, vec![0, 1, 2], "each in a bay of its own");
    // They drive in along the road and park.
    play(&mut world, port::seconds(20.0), |_| Input::NONE);
    assert!(world.terminal.trucks.iter().all(|t| t.phase == Phase::Parked && t.pos == t.parked_at()));
}

#[test]
fn the_view_follows_you_down_to_the_bays_once_the_gate_is_built() {
    let mut world = at("gate");
    play(&mut world, 1, |_| A);
    world.terminal.stackers[0].pos = STACKER_HOME + vec2(0.0, 20.0);
    assert!(world.camera_y() > 40.0, "{}", world.camera_y());
    world.terminal.stackers[0].pos = slot(0, 4) - vec2(0.0, 24.0);
    assert!(world.camera_y() <= 12.0, "up by row A the view is near the quay's: {}", world.camera_y());
    let berth = at("berth");
    assert_eq!(berth.camera_y(), 0.0);
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("truck").count(), 2);
    assert_eq!(list.tagged("bay").count(), 5);
    assert_eq!(list.tagged("stacker").count(), 1);
}

#[test]
fn the_east_berth_offers_a_stacker_driver_once_the_gate_is_built() {
    let world = at("east_crew");
    assert!(!crew::east_jobs(&world.port).contains(&Job::Stacker));
    let world = at("gate_crew");
    assert!(crew::east_jobs(&world.port).contains(&Job::Stacker));
    assert!(world.hires.iter().any(|h| h.hand.job == Job::Stacker && h.hand.east));
    assert!(world.hires.iter().any(|h| h.hand.job == Job::Stacker && !h.hand.east));
}

#[test]
fn a_day_with_the_gate_and_every_hand_loads_trucks_at_both_berths_and_saves() {
    let mut world = at("gate_crew");
    let mut events = Vec::new();
    for _ in 0..port::seconds(700.0) {
        if !world.day.working() {
            break;
        }
        events.extend(play(&mut world, 1, autopilot::next_input));
    }
    assert!(!world.day.working(), "the day ends");
    let loaded = count(&events, |e| matches!(e, Event::TruckLoaded { .. }));
    assert!(loaded >= 10, "trucks took the boxes: {loaded}");
    assert!(world.day.stats.trucked as usize == loaded);
    assert_eq!(world.day.stats.lost, 0);
    let save = world.save().unwrap();
    let loaded = World::load(3, Tuning::default(), &save).unwrap();
    assert!(loaded.terminal.gate && loaded.east.gate);
    assert!(loaded.terminal.trucks.is_empty(), "a fresh morning");
}
