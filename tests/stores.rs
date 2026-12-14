//! The chandler's job: take the ordered stores from their bins at the shed,
//! carry them (ice slowly), and hand them up to the crew.

mod common;

use common::{A, B, at, play, play_until, press, walk_to};
use engine::prelude::*;
use port::layout::{BINS, HANDOFF};
use port::stores::Item;
use port::worker::Hands;
use port::{Event, Place, World, seconds};

fn take(world: &mut World, item: Item) -> Vec<Event> {
    walk_to(world, BINS[item.index()]);
    press(world, A)
}

#[test]
fn z_at_a_bin_takes_its_stores() {
    let mut world = at("stores_order");
    let events = take(&mut world, Item::Ice);
    assert!(events.iter().any(|e| e.unplaced() == Event::ItemTaken { item: Item::Ice, at: Place::NONE }), "{events:?}");
    assert_eq!(world.worker.hands, Hands::Item { item: Item::Ice });
}

#[test]
fn ice_is_heavy_and_slows_the_walk() {
    let mut world = at("stores_order");
    walk_to(&mut world, BINS[1] - vec2(0.0, 20.0));
    let empty_from = world.worker.pos;
    play(&mut world, 30, |_| Input { left: true, ..Input::NONE });
    let empty = empty_from.distance(world.worker.pos);

    let mut world = at("stores_order");
    take(&mut world, Item::Ice);
    walk_to(&mut world, BINS[1] - vec2(0.0, 20.0));
    let from = world.worker.pos;
    play(&mut world, 30, |_| Input { left: true, ..Input::NONE });
    let laden = from.distance(world.worker.pos);
    let pace = world.tuning.stores.pace[0];
    assert!((laden - empty * pace).abs() < 0.5, "empty {empty:.1} px, with ice {laden:.1} px, pace {pace}");
}

#[test]
fn handing_up_what_was_ordered_delivers_it() {
    let mut world = at("stores_order");
    take(&mut world, Item::Rope);
    walk_to(&mut world, HANDOFF);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::Delivered { boat: 0, item: Item::Rope, at: Place::NONE }), "{events:?}");
    assert_eq!(world.worker.hands, Hands::Empty);
    assert_eq!(world.boat().unwrap().stores_left(), [Item::Ice]);
}

#[test]
fn stores_not_ordered_are_refused_and_stay_in_hand() {
    let mut world = at("stores_order");
    take(&mut world, Item::Provisions);
    walk_to(&mut world, HANDOFF);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::WrongItem { boat: 0, item: Item::Provisions, at: Place::NONE }), "{events:?}");
    assert_eq!(world.worker.hands, Hands::Item { item: Item::Provisions });
    assert_eq!(world.boat().unwrap().wrong_items, 1);
    // X puts it back in stock.
    let events = press(&mut world, B);
    assert!(events.iter().any(|e| e.unplaced() == Event::ItemReturned { item: Item::Provisions, at: Place::NONE }), "{events:?}");
    assert_eq!(world.worker.hands, Hands::Empty);
}

#[test]
fn a_boat_with_stores_left_is_not_ready_to_go_and_pays_for_them_when_it_is() {
    let mut world = at("stores_order");
    assert!(!world.boat().unwrap().ready_to_go());
    let events = play_until(&mut world, seconds(90.0), port::autopilot::next_input, |w| !w.ledger.bills.is_empty());
    let delivered = events.iter().filter(|e| matches!(e, Event::Delivered { .. })).count();
    assert_eq!(delivered, 2, "{events:?}");
    let bill = world.ledger.last().unwrap();
    let prices = &world.tuning.stores.price;
    assert_eq!(bill.stores, prices[0] + prices[1], "{bill:?}");
    assert_eq!(bill.clean_items, 2);
}

#[test]
fn a_wrong_offer_costs_the_mastery_of_that_visit() {
    let mut world = at("stores_order");
    take(&mut world, Item::Provisions);
    walk_to(&mut world, HANDOFF);
    press(&mut world, A);
    press(&mut world, B);
    play_until(&mut world, seconds(90.0), port::autopilot::next_input, |w| !w.ledger.bills.is_empty());
    let bill = world.ledger.last().unwrap();
    assert_eq!(bill.clean_items, 0, "{bill:?}");
    assert_eq!(world.mastery.done[port::mastery::Job::Stores.index()], 0);
}
