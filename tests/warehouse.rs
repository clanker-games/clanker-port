//! The warehouse (M13): building it after the gate, the forklift taking
//! pallets in at its door, the yard keeping its pallets, trucks at its dock
//! paying for what they take, a full warehouse, and a whole day of coasters
//! with a crew.

mod common;

use common::{A, at, play, play_until};
use engine::prelude::*;
use port::autopilot;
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
    assert!(forklift::on_forks(&world.quay.pallets).is_none());
    assert_eq!(world.ledger.money, money, "paid already when it was set in the yard");
}

#[test]
fn a_pallet_straight_off_the_apron_is_paid_as_it_goes_in() {
    let mut world = at("warehouse");
    let k = forklift::on_forks(&world.quay.pallets).unwrap();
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
    assert!(forklift::on_forks(&world.quay.pallets).is_some(), "still on the forks");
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
