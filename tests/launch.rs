//! Yacht moorings and the launch (M40): once the moorings are laid, yachts
//! come in to three buoys west of the berth. Each owner wants a ride ashore
//! in the launch and, later, a ride back out. Z by them, slow, takes them
//! aboard; Z at their stop lets them off, paid, with a tip if they were
//! picked up quickly.

mod common;

use common::{A, B, at, play, press};
use engine::prelude::*;
use port::day::{Day, Stage};
use port::launch::{Owner, Phase, alongside};
use port::layout::launch::{HOME, STAIR};
use port::mastery::Job;
use port::port::{Build, Project};
use port::worker::Hands;
use port::{Event, Tuning, World, seconds};

/// Puts the launch, stopped, at `to`, the way a careful driver would.
fn lie_at(world: &mut World, to: Vec2) {
    world.moorings.launch.pos = to;
    world.moorings.launch.vel = Vec2::ZERO;
    world.worker.pos = to;
    // A step with nothing held, so the next Z is a new press.
    play(world, 1, |_| Input::NONE);
}

fn owner(world: &World) -> Owner {
    world.moorings.yachts[0].owner
}

#[test]
fn the_moorings_are_a_project_that_opens_the_boatman() {
    let tuning = Tuning::default();
    let mut world = at("hired");
    assert!(!world.port.jobs().contains(&Job::Launch));
    assert_eq!(world.port.cannot_buy(Project::Moorings, 100_000, &tuning), None);
    world.port.moorings = Build::Done;
    assert!(world.port.jobs().contains(&Job::Launch));
    assert_eq!(Job::Launch.hand_name(), "Boatman");
    assert_eq!(Project::Moorings.name(), "Yacht moorings");
}

#[test]
fn the_arrows_drive_the_launch_and_its_water_holds_it() {
    let mut world = at("moorings");
    let from = world.moorings.launch.pos;
    let up = Input { up: true, ..Input::NONE };
    play(&mut world, seconds(1.0), |_| up);
    assert!(world.moorings.launch.pos.y < from.y - 5.0);
    assert_eq!(world.worker.pos, world.moorings.launch.pos, "the boatman rides along");
    play(&mut world, seconds(20.0), |_| up);
    let water = port::layout::launch::WATER;
    assert!(world.moorings.launch.pos.y >= water.y - 0.01, "it stops at the edge of its water");
}

#[test]
fn an_owner_is_taken_ashore_for_a_fare_and_a_quick_tip() {
    let mut world = at("moorings");
    let t = world.tuning.launch.clone();
    lie_at(&mut world, alongside(0));
    assert_eq!(port::hud::hint(&world).as_str(), "Z: take them aboard.");
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::RiderAboard { .. })));
    assert_eq!(owner(&world), Owner::Riding { ashore: true });
    assert_eq!(port::hud::hint(&world).as_str(), "Take them to the stair.");
    lie_at(&mut world, HOME);
    let money = world.ledger.money;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::RiderLanded { quick: true, .. })));
    assert_eq!(world.ledger.money, money + t.fare + t.quick_bonus);
    assert!(matches!(owner(&world), Owner::Ashore { .. }));
    assert_eq!(world.day.stats.rides, 1);
    assert_eq!(world.mastery.done[Job::Launch.index()], 1);
    assert!(world.moorings.launch.rider.is_none());
}

#[test]
fn an_owner_left_waiting_pays_no_tip() {
    let mut world = at("moorings");
    let t = world.tuning.launch.clone();
    world.moorings.yachts[0].since = 0;
    world.day.clock = seconds(t.quick) + seconds(5.0);
    lie_at(&mut world, alongside(0));
    press(&mut world, A);
    lie_at(&mut world, HOME);
    let money = world.ledger.money;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::RiderLanded { quick: false, .. })));
    assert_eq!(world.ledger.money, money + t.fare);
}

#[test]
fn nothing_happens_going_too_fast_or_too_far() {
    let mut world = at("moorings");
    lie_at(&mut world, alongside(0) + vec2(0.0, 20.0));
    let events = press(&mut world, A);
    assert!(!events.iter().any(|e| matches!(e, Event::RiderAboard { .. })), "too far");
    lie_at(&mut world, alongside(0));
    world.moorings.launch.vel = vec2(25.0, 0.0);
    let events = press(&mut world, Input { a: true, ..Input::NONE });
    assert!(!events.iter().any(|e| matches!(e, Event::RiderAboard { .. })), "too fast");
    assert_eq!(owner(&world), Owner::Aboard);
}

#[test]
fn an_owner_ashore_comes_back_to_the_stair_and_is_run_home() {
    let mut world = at("moorings");
    lie_at(&mut world, alongside(0));
    press(&mut world, A);
    lie_at(&mut world, HOME);
    press(&mut world, A);
    let Owner::Ashore { until } = owner(&world) else { panic!("ashore") };
    world.day.clock = until;
    let events = play(&mut world, 2, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::OwnerWaiting { .. })));
    assert_eq!(owner(&world), Owner::Waiting);
    assert_eq!(port::hud::hint(&world).as_str(), "Z: take them aboard.");
    press(&mut world, A);
    assert_eq!(owner(&world), Owner::Riding { ashore: false });
    assert_eq!(port::hud::hint(&world).as_str(), "Take them back to their yacht.");
    lie_at(&mut world, alongside(0));
    press(&mut world, A);
    assert_eq!(owner(&world), Owner::Home);
    assert_eq!(world.day.stats.rides, 2);
    // Back aboard, the yacht slips its buoy and sails away north.
    let events = play(&mut world, seconds(12.0), |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::YachtLeft { .. })));
    assert!(world.moorings.yachts.iter().all(|y| y.buoy != 0 || y.phase != Phase::Going));
}

#[test]
fn x_at_the_stair_steps_ashore_and_z_there_takes_the_launch_again() {
    let mut world = at("moorings");
    let events = press(&mut world, B);
    assert!(events.iter().any(|e| matches!(e, Event::Dismounted { .. })));
    assert_eq!(world.worker.hands, Hands::Empty);
    assert_eq!(world.worker.pos, STAIR);
    assert_eq!(port::hud::hint(&world).as_str(), "Z: take the launch.");
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::Mounted { .. })));
    assert_eq!(world.worker.hands, Hands::Launch);
}

#[test]
fn x_away_from_the_stair_does_nothing() {
    let mut world = at("moorings");
    lie_at(&mut world, alongside(0));
    press(&mut world, B);
    assert_eq!(world.worker.hands, Hands::Launch);
}

#[test]
fn yachts_come_to_free_buoys_through_the_day() {
    let mut world = at("moorings");
    world.moorings.next = Some(world.day.clock);
    let events = play(&mut world, seconds(10.0), |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::YachtComing { .. })));
    assert_eq!(world.moorings.yachts.len(), 2);
    let buoys: Vec<usize> = world.moorings.yachts.iter().map(|y| y.buoy).collect();
    assert_ne!(buoys[0], buoys[1], "each to its own buoy");
}

#[test]
fn no_yachts_without_the_moorings() {
    let mut world = at("port_crew");
    for _ in 0..seconds(120.0) {
        play(&mut world, 1, |_| Input::NONE);
    }
    assert!(world.moorings.yachts.is_empty());
}

#[test]
fn the_boatman_runs_owners_through_a_day() {
    let mut world = at("moorings_crew");
    for _ in 0..Day::length(&world.tuning) + seconds(240.0) {
        play(&mut world, 1, |_| Input::NONE);
        if matches!(world.day.stage, Stage::Summary { .. }) {
            break;
        }
    }
    assert!(matches!(world.day.stage, Stage::Summary { .. }), "the day ends");
    assert!(world.day.stats.rides >= 4, "rides {}", world.day.stats.rides);
}

#[test]
fn owners_still_out_at_day_end_are_missed_and_every_yacht_sails() {
    let mut world = at("moorings");
    world.day.clock = Day::length(&world.tuning) + world.overtime() + seconds(1.0);
    play(&mut world, seconds(1.0), |_| Input::NONE);
    assert_eq!(world.day.stats.rides_lost, 1);
    assert!(world.moorings.yachts.iter().all(|y| y.phase == Phase::Going));
}

#[test]
fn the_moorings_the_yacht_and_the_launch_are_drawn() {
    let world = at("moorings");
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("yacht").count() > 0);
    assert!(list.tagged("buoy").count() >= 3);
    assert!(list.tagged("launch").count() > 0);
    assert!(list.tagged("launch_stair").count() > 0);
    assert_eq!(list.tagged("launch_mark").count(), 1, "the pick-up is marked");
}

