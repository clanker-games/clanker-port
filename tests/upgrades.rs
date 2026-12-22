//! The upgrades (M15): fast hoists on the cranes, long trains at the
//! railhead and a bigger warehouse, each bought on the board after what it
//! improves, and each changing that berth or quay from the next morning.

mod common;

use common::{A, at, play, play_until, press};
use engine::prelude::*;
use port::board::{self, Tab};
use port::forklift::{Pallet, Spot};
use port::gate::TrainPhase;
use port::layout::gate::{TRAIN_STOP, WAGONS};
use port::port::{Build, Port, Project};
use port::terminal::Terminal;
use port::{Event, Tuning, World};

/// Buys `project`, then lets its mornings pass.
fn build(port: &mut Port, project: Project, tuning: &Tuning) {
    let mut money = 100_000;
    let mut events = Vec::new();
    assert!(port.buy(project, &mut money, tuning, &mut events), "{project:?}: {:?}", port.cannot_buy(project, money, tuning));
    for _ in 0..project.days(tuning) {
        port.morning(&mut events);
    }
    assert_eq!(port.build(project), Build::Done);
}

#[test]
fn each_upgrade_comes_after_what_it_improves_and_the_board_lists_them_last() {
    let tuning = Tuning::default();
    let mut port = Port::default();
    for project in [Project::Hoists, Project::Trains, Project::Store, Project::Lift] {
        assert!(project.upgrade());
        assert!(port.cannot_buy(project, 100_000, &tuning).is_some_and(|why| why.ends_with("first.")));
    }
    for project in [Project::Quay, Project::Dredge, Project::Berth, Project::Gate] {
        build(&mut port, project, &tuning);
    }
    build(&mut port, Project::Hoists, &tuning);
    assert!(port.fast_hoists());
    assert_eq!(port.cannot_buy(Project::Trains, 100_000, &tuning), Some("Build the railhead first."));
    assert_eq!(port.cannot_buy(Project::Store, 100_000, &tuning), Some("Build the warehouse first."));
    assert_eq!(port.cannot_buy(Project::Lift, 100_000, &tuning), Some("Build the warehouse first."));
    build(&mut port, Project::Rail, &tuning);
    build(&mut port, Project::Trains, &tuning);
    build(&mut port, Project::Warehouse, &tuning);
    build(&mut port, Project::Store, &tuning);
    build(&mut port, Project::Lift, &tuning);
    assert!(port.long_trains() && port.big_store() && port.second_lift());

    let world = World::empty(1, tuning);
    let rows = board::rows(&world, Tab::Build);
    assert_eq!(rows.len(), Project::ALL.len());
    let names: Vec<&str> = rows[rows.len() - 8..].iter().map(|row| row.cells[0].1.as_str()).collect();
    let last = ["Big warehouse", "Second forklift", "Second stacker", "Third stacker", "Gate checks", "Floodlights"];
    assert_eq!(names[..2], ["Fast hoists", "Long trains"]);
    assert_eq!(names[2..], last);
    assert!(Project::ALL.iter().skip_while(|p| !p.upgrade()).all(|p| p.upgrade()), "upgrades last");
}

#[test]
fn the_upgrades_open_the_next_morning_and_keep_in_a_save() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    for project in [Project::Quay, Project::Dredge, Project::Berth, Project::Gate, Project::Rail, Project::Warehouse] {
        build(&mut world.port, project, &tuning);
    }
    for project in [Project::Hoists, Project::Trains, Project::Store] {
        build(&mut world.port, project, &tuning);
    }
    let world = World::load(1, tuning.clone(), &Save::of(&world.kept())).unwrap();
    assert!(world.terminal.fast_hoist && world.terminal.long_trains);
    assert!(world.quay.big_store);
    assert_eq!(world.quay.capacity(&tuning), tuning.warehouse.big_capacity);
    // A save from before the upgrades still loads, with none of them.
    let old = Terminal::for_day(1, &Port::default(), &tuning);
    assert!(!old.fast_hoist && !old.long_trains);
}

#[test]
fn fast_hoists_hold_the_crane_still_for_less_time() {
    let tuning = Tuning::default();
    let mut slow = at("crane_load");
    slow.terminal.crane.swing = Vec2::ZERO;
    let mut fast = slow.clone();
    fast.terminal.fast_hoist = true;
    press(&mut slow, A);
    press(&mut fast, A);
    let (slow, fast) = (slow.terminal.crane.hoist, fast.terminal.crane.hoist);
    assert!(slow > 0 && fast > 0);
    assert_eq!(slow, port::seconds(tuning.crane.hoist_seconds));
    assert_eq!(fast, port::seconds(tuning.crane.hoist_seconds * tuning.upgrade.hoist_factor));
}

#[test]
fn a_long_train_brings_more_wagons_and_runs_clear_as_it_leaves() {
    let mut world = at("rail");
    world.terminal.long_trains = true;
    world.terminal.train = None;
    world.terminal.next_train = world.day.clock + 1;
    play_until(&mut world, port::seconds(40.0), |_| Input::NONE, |w| {
        w.terminal.train.as_ref().is_some_and(|t| t.phase == TrainPhase::Standing)
    });
    let train = world.terminal.train.as_ref().unwrap();
    assert_eq!(train.x, TRAIN_STOP);
    assert_eq!(train.wagons.len(), world.tuning.upgrade.long_wagons);
    assert!(train.wagons.len() > WAGONS);
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("wagon").count(), world.tuning.upgrade.long_wagons);
    // It goes only once its last wagon is well past the stop.
    let wait = port::seconds(world.tuning.rail.dwell + 30.0);
    let mut last = 0.0f32;
    for _ in 0..wait {
        if let Some(t) = &world.terminal.train {
            last = t.wagon_at(t.wagons.len() - 1, 0).x;
        } else {
            break;
        }
        play(&mut world, 1, |_| Input::NONE);
    }
    assert!(world.terminal.train.is_none(), "the train has gone");
    assert!(last > TRAIN_STOP + 200.0, "its last wagon was at {last}");
}

#[test]
fn the_big_warehouse_takes_twice_as_many_pallets() {
    let mut world = at("warehouse");
    let tuning = world.tuning.clone();
    world.quay.big_store = true;
    while world.quay.stock.len() < tuning.warehouse.capacity {
        let id = world.ids.next_id();
        world.quay.stock.push(Pallet { id, spot: Spot::Apron, damaged: false, paid: true });
    }
    let events = play(&mut world, 1, |_| A);
    assert!(events.iter().any(|e| matches!(e, Event::PalletStored { .. })), "room for more: {events:?}");
    assert_eq!(world.quay.stock.len(), tuning.warehouse.capacity + 1);
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("stock").count(), tuning.warehouse.big_capacity, "a pip a place");
}
