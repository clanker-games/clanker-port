//! The warehouse (M13): building it after the gate, the forklift taking
//! pallets in at its door, the yard keeping its pallets, trucks at its dock
//! paying for what they take, a full warehouse, a whole day of coasters
//! with a crew, and the second forklift and its driver.

mod common;

use common::{A, at, play, play_until, press};
use engine::prelude::*;
use port::autopilot;
use port::board::{self, Tab};
use port::mastery::Job;
use port::worker::Hands;
use port::forklift::{self, Pallet, Spot};
use port::gate::Phase;
use port::layout::warehouse::DOOR;
use port::port::{Build, Project};
use port::{Event, Tuning, World};

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

#[test]
fn the_warehouse_comes_after_the_gate() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.ledger.money = 50_000;
    let mut events = Vec::new();
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    port.quay = Build::Done;
    port.dredge = Build::Done;
    port.berth = Build::Done;
    assert!(!port.buy(Project::Warehouse, money, &tuning, &mut events), "the gate comes first");
    port.gate = Build::Done;
    assert!(port.buy(Project::Warehouse, money, &tuning, &mut events));
    assert_eq!(*money, 50_000 - tuning.build.warehouse_cost);
    for _ in 0..tuning.build.warehouse_days {
        port.morning(&mut events);
    }
    assert!(world.port.warehouse());
    let world = World::load(1, tuning, &Save::of(&world.kept())).unwrap();
    assert!(world.quay.warehouse, "open the next morning");
}

#[test]
fn you_set_a_pallet_in_at_the_door() {
    let mut world = at("warehouse");
    let money = world.ledger.money;
    let events = play(&mut world, 1, |_| A);
    assert!(events.iter().any(|e| matches!(e, Event::PalletStored { .. })), "{events:?}");
    assert_eq!(world.quay.stock.len(), 4);
    assert!(forklift::on_forks(&world.quay.pallets, false).is_none());
    assert_eq!(world.ledger.money, money, "paid already when it was set in the yard");
}

#[test]
fn a_pallet_straight_off_the_apron_is_paid_as_it_goes_in() {
    let mut world = at("warehouse");
    let k = forklift::on_forks(&world.quay.pallets, false).unwrap();
    world.quay.pallets[k].paid = false;
    let money = world.ledger.money;
    play(&mut world, 1, |_| A);
    assert_eq!(world.ledger.money - money, world.tuning.coaster.pallet_price);
    assert_eq!(world.day.stats.pallets, 1);
    assert!(world.quay.stock.last().unwrap().paid);
}

#[test]
fn with_the_warehouse_the_yard_keeps_its_pallets() {
    let mut world = at("warehouse");
    let wait = port::seconds(world.tuning.forklift.truck_seconds + 5.0);
    play(&mut world, wait, |_| Input::NONE);
    let yard = world.quay.pallets.iter().filter(|p| matches!(p.spot, Spot::Yard { .. })).count();
    assert_eq!(yard, 2, "no truck takes them from the yard");
}

#[test]
fn a_dock_truck_takes_pallets_and_pays_as_it_leaves() {
    let mut world = at("warehouse");
    let money = world.ledger.money;
    let events = play_until(&mut world, port::seconds(60.0), |_| Input::NONE, |w| {
        w.quay.dock.as_ref().is_some_and(|t| t.phase == Phase::Out)
    });
    assert_eq!(count(&events, |e| matches!(e, Event::DockTruckArriving { .. })), 1);
    assert_eq!(count(&events, |e| matches!(e, Event::DockLoaded { .. })), 3);
    let paid = 3 * world.tuning.warehouse.fee;
    assert!(events.iter().any(|e| matches!(e, Event::DockTruckLeft { pallets: 3, paid: p, .. } if *p == paid)));
    assert_eq!(world.ledger.money - money, paid);
    assert_eq!(world.day.stats.warehoused, 3);
    assert!(world.quay.stock.is_empty());
    play_until(&mut world, port::seconds(30.0), |_| Input::NONE, |w| w.quay.dock.is_none());
    assert!(world.quay.next_dock > world.day.clock, "the next waits a while");
}

#[test]
fn a_full_warehouse_takes_no_more() {
    let mut world = at("warehouse");
    while world.quay.stock.len() < world.tuning.warehouse.capacity {
        let id = world.ids.next_id();
        world.quay.stock.push(Pallet { id, spot: Spot::Apron, damaged: false, paid: true });
    }
    let events = play(&mut world, 1, |_| A);
    assert!(events.iter().any(|e| matches!(e, Event::WarehouseFull { .. })));
    assert!(forklift::on_forks(&world.quay.pallets, false).is_some(), "still on the forks");
}

#[test]
fn the_forklift_stops_at_the_walls_and_the_view_goes_down_to_the_door() {
    let mut world = at("warehouse");
    world.quay.forklift.vel = vec2(-50.0, 0.0);
    play(&mut world, port::seconds(1.0), |_| Input::NONE);
    assert!(world.quay.forklift.pos.x > DOOR.x, "it does not drive into the shed");
    assert!(world.camera_y() > 30.0, "{}", world.camera_y());
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("warehouse").count(), 1);
    assert_eq!(list.tagged("door").count(), 1);
    assert_eq!(list.tagged("stock").filter(|c| c.tag.is_some_and(|t| t.id == 1)).count(), 3);
}

#[test]
fn a_hand_takes_the_yards_pallets_in() {
    let mut world = at("warehouse");
    world.quay.next_dock = u32::MAX;
    world.quay.forklift.pos = vec2(540.0, 150.0);
    let events = play_until(&mut world, port::seconds(60.0), autopilot::next_input, |w| {
        w.quay.stock.len() == 6
    });
    assert_eq!(count(&events, |e| matches!(e, Event::PalletStored { .. })), 3);
    assert!(world.quay.pallets.is_empty());
}

#[test]
fn a_day_of_coasters_with_the_warehouse_sends_pallets_by_truck_and_saves() {
    let mut world = at("warehouse_crew");
    let mut events = Vec::new();
    for _ in 0..port::seconds(700.0) {
        if !world.day.working() {
            break;
        }
        events.extend(play(&mut world, 1, autopilot::next_input));
    }
    assert!(!world.day.working(), "the day ends");
    let stored = count(&events, |e| matches!(e, Event::PalletStored { .. }));
    assert!(stored >= 8, "pallets went in: {stored}");
    assert!(world.day.stats.warehoused >= 6, "trucks took them: {}", world.day.stats.warehoused);
    assert_eq!(count(&events, |e| matches!(e, Event::PalletCollected { .. })), 0, "none left the yard by itself");
    assert_eq!(world.day.stats.lost, 0);
    let save = world.save().unwrap();
    let loaded = World::load(3, Tuning::default(), &save).unwrap();
    assert!(loaded.quay.warehouse);
    assert!(loaded.quay.dock.is_none(), "a fresh morning");
}

#[test]
fn the_second_forklift_comes_after_the_warehouse_with_a_second_drivers_post() {
    let tuning = Tuning::default();
    let mut world = at("warehouse_crew");
    world.ledger.money = 50_000;
    let mut events = Vec::new();
    // No second post before the second forklift.
    let hands = world.crew.len();
    world.toggle_post(Job::Forklift, false, 1, &mut events);
    assert_eq!(world.crew.len(), hands);
    let names = |world: &World| -> Vec<String> {
        board::rows(world, Tab::Crew).iter().map(|row| row.cells[0].1.clone()).collect()
    };
    assert!(!names(&world).contains(&"Forklift 2".to_string()));
    world.port.warehouse = Build::Not;
    assert_eq!(world.port.cannot_buy(Project::Lift, 50_000, &tuning), Some("Build the warehouse first."));
    world.port.warehouse = Build::Done;
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    assert!(port.buy(Project::Lift, money, &tuning, &mut events));
    for _ in 0..tuning.build.lift_days {
        port.morning(&mut events);
    }
    assert!(world.port.second_lift());
    // A row of its own on the Crew tab, and a hand of its own.
    let rows = names(&world);
    let first = rows.iter().position(|name| name == "Forklift").unwrap();
    assert_eq!(rows[first + 1], "Forklift 2");
    world.toggle_post(Job::Forklift, false, 1, &mut events);
    assert_eq!(world.crew.len(), hands + 1);
    let second = world.crew.iter().find(|hand| hand.unit == 1).unwrap().clone();
    let first_hand = world.crew.iter().find(|hand| hand.job == Job::Forklift && hand.unit == 0).unwrap();
    assert_ne!(second.name, first_hand.name);
    // Both keep in a save, and the next morning has two forklifts.
    let world = World::load(1, tuning, &Save::of(&world.kept())).unwrap();
    assert!(world.quay.second.is_some());
    assert!(world.crew.contains(&second));
    assert_eq!(world.quay.lifts().count(), 2);
    assert!(world.hires.iter().any(|hire| hire.hand.unit == 1), "the second driver turns out");
}

#[test]
fn you_can_drive_either_forklift_and_the_other_stays_put() {
    let mut world = at("lift_crew");
    world.hires.clear();
    let second = world.quay.second.clone().expect("a second forklift");
    world.worker.pos = second.pos + vec2(-8.0, 0.0);
    world.worker.hands = Hands::Empty;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::Mounted { .. })));
    assert_eq!(world.worker.hands, Hands::Forklift);
    assert!((world.worker.unit == 1), "on the second, the one in reach");
    let first = world.quay.forklift.pos;
    play(&mut world, 40, |_| Input { left: true, ..Input::NONE });
    let moved = world.quay.second.as_ref().unwrap().pos;
    assert!(moved.x < second.pos.x - 5.0, "{moved:?}");
    assert_eq!(world.quay.forklift.pos, first);
    assert_eq!(world.worker.pos, moved);
    // Off again, and nobody is marked as on it.
    play_until(&mut world, port::seconds(5.0), |w| Input { b: w.frame % 2 == 0, ..Input::NONE }, |w| {
        w.worker.hands == Hands::Empty
    });
    assert_eq!(world.worker.unit, 0);
}

/// A day of coasters at the warehouse run by its crew, you standing by:
/// how long a pallet waited on the apron, the pallets taken in, and the
/// steps each forklift was driven.
fn crew_day(start: &str) -> (u32, usize, [u32; 2]) {
    let mut world = at(start);
    let (mut waited, mut stored, mut driven) = (0, 0, [0, 0]);
    while world.day.working() {
        let events = play(&mut world, 1, |_| Input::NONE);
        stored += count(&events, |e| matches!(e, Event::PalletStored { .. }));
        waited += u32::from(forklift::on_apron(&world.quay.pallets).is_some());
        for hire in &world.hires {
            if hire.worker.hands == Hands::Forklift {
                driven[usize::from(hire.worker.unit)] += 1;
            }
        }
    }
    (waited, stored, driven)
}

#[test]
fn two_forklift_drivers_keep_the_apron_clearer_than_one() {
    let (one_waited, one_stored, one) = crew_day("warehouse_crew");
    let (two_waited, two_stored, two) = crew_day("lift_crew");
    assert_eq!(one[1], 0);
    assert!(two[0] > 0 && two[1] > 0, "both forklifts were driven: {two:?}");
    assert!(two_stored >= one_stored, "{two_stored} against {one_stored}");
    assert!(
        (two_waited as f32) < one_waited as f32 * 0.75,
        "pallets waited {two_waited} steps on the apron, against {one_waited} with one driver"
    );
}

/// How many of the yard's slots are painted.
fn slots_drawn(world: &World) -> usize {
    let mut d = DrawList::new();
    world.draw(&mut d);
    d.tagged("slot").count()
}

#[test]
fn with_room_in_the_warehouse_the_yard_slots_are_put_away() {
    let mut world = at("warehouse");
    assert!(slots_drawn(&world) > 0, "shown while pallets wait in the yard");
    world.quay.pallets.retain(|p| !matches!(p.spot, Spot::Yard { .. }));
    assert!(!world.quay.yard_open(&world.tuning));
    assert_eq!(slots_drawn(&world), 0, "nothing goes in the yard while the warehouse has room");
    // The forks at a slot: Z sets nothing down there.
    let offset = world.quay.forklift.forks() - world.quay.forklift.pos;
    world.quay.forklift.pos = port::layout::YARD_SLOTS[0] - offset;
    world.worker.pos = world.quay.forklift.pos;
    assert!(world.quay.forklift.forks().distance(port::layout::YARD_SLOTS[0]) < 1.0);
    play(&mut world, 1, |_| A);
    assert!(forklift::on_forks(&world.quay.pallets, false).is_some(), "still on the forks");
    // Once it is full, the yard takes the overflow and is painted again.
    play(&mut world, 1, |_| Input::NONE);
    while world.quay.stock.len() < world.quay.capacity(&world.tuning) {
        let id = world.ids.next_id();
        world.quay.stock.push(Pallet { id, spot: Spot::Apron, damaged: false, paid: true });
    }
    assert!(slots_drawn(&world) > 0);
    let events = play(&mut world, 1, |_| A);
    assert!(events.iter().any(|e| matches!(e, Event::PalletSet { slot: 0, .. })), "{events:?}");
}

#[test]
fn before_the_warehouse_the_slots_are_always_painted() {
    let world = at("forklift");
    assert!(world.quay.pallets.iter().all(|p| !matches!(p.spot, Spot::Yard { .. })));
    assert!(slots_drawn(&world) > 0);
}
