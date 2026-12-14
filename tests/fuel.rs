//! The fuel job: the nozzle from the pump, the hose's reach, filling to the
//! mark, the spill when it goes over, and hanging the nozzle up.

mod common;

use common::{A, B, at, play, play_until, press, walk_to};
use engine::prelude::*;
use port::layout::{FUEL_SPOT, PUMP};
use port::worker::Hands;
use port::{Event, Place, World};

/// The worker holding the nozzle at the moored boat's fuel point.
fn at_fuel_point() -> World {
    let mut world = at("moored");
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::NozzleTaken { at: Place::NONE }), "{events:?}");
    walk_to(&mut world, FUEL_SPOT);
    world
}

fn tank(world: &World) -> f32 {
    world.boat().unwrap().tank
}

#[test]
fn holding_z_at_the_fuel_point_fills_the_tank() {
    let mut world = at_fuel_point();
    let before = tank(&world);
    let events = play(&mut world, 30, |_| A);
    assert!(events.iter().any(|e| e.unplaced() == Event::FuelStarted { boat: 0, at: Place::NONE }), "{events:?}");
    assert!(tank(&world) > before + 10.0, "{before} -> {}", tank(&world));
}

#[test]
fn letting_go_at_the_mark_finishes_the_job_with_no_spill() {
    let mut world = at_fuel_point();
    let mark = world.tuning.fuel.done_at * world.boat().unwrap().tank_full;
    play_until(&mut world, 900, |_| A, |w| tank(w) >= mark);
    let events = press(&mut world, Input::NONE);
    let boat = world.boat().unwrap();
    assert!(boat.fueled, "{events:?}");
    assert!(events.iter().any(|e| matches!(e, Event::Fueled { boat: 0, .. })), "{events:?}");
    assert_eq!(boat.spilled, 0.0);
}

#[test]
fn letting_go_short_of_the_mark_leaves_the_job_open() {
    let mut world = at_fuel_point();
    play(&mut world, 20, |_| A);
    press(&mut world, Input::NONE);
    assert!(!world.boat().unwrap().fueled);
}

#[test]
fn holding_on_past_full_spills_and_the_spill_is_charged() {
    let mut world = at_fuel_point();
    let events = play(&mut world, 60 * 8, |_| A);
    assert!(events.iter().any(|e| e.unplaced() == Event::Spilled { boat: 0, at: Place::NONE }), "{events:?}");
    let boat = world.boat().unwrap();
    assert!(boat.spilled > 1.0);
    assert!(boat.tank <= boat.tank_full);
    let bill = port::economy::bill(boat, &world.tuning);
    assert!(bill.spill > 0, "{bill:?}");
}

#[test]
fn the_pump_slows_near_full() {
    let mut world = at_fuel_point();
    let full = world.boat().unwrap().tank_full;
    let fast = { let t = tank(&world); play(&mut world, 1, |_| A); tank(&world) - t };
    play_until(&mut world, 900, |_| A, |w| tank(w) > w.tuning.fuel.slow_at * full + 1.0);
    let slow = { let t = tank(&world); play(&mut world, 1, |_| A); tank(&world) - t };
    assert!(slow < fast / 2.0, "fast {fast}, slow {slow}");
}

#[test]
fn the_pump_does_not_run_before_the_boat_is_moored() {
    let mut world = at("lines_waiting");
    walk_to(&mut world, PUMP + vec2(8.0, 0.0));
    press(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Nozzle);
    walk_to(&mut world, FUEL_SPOT);
    let before = tank(&world);
    play(&mut world, 30, |_| A);
    assert_eq!(tank(&world), before);
}

#[test]
fn the_hose_reaches_only_so_far_from_the_pump() {
    let mut world = at("moored");
    press(&mut world, A);
    play(&mut world, 60 * 6, |_| Input { right: true, ..Input::NONE });
    let reach = world.worker.pos.distance(PUMP);
    assert!(reach <= world.tuning.fuel.hose + 0.01, "{reach}");
}

#[test]
fn x_hangs_the_nozzle_back_up_from_anywhere() {
    let mut world = at_fuel_point();
    let events = press(&mut world, B);
    assert!(events.iter().any(|e| e.unplaced() == Event::NozzleHung { at: Place::NONE }), "{events:?}");
    assert_eq!(world.worker.hands, Hands::Empty);
}
