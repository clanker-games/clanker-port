//! What stirs about the port by itself, and what moves with the work: the
//! gulls, the lit windows, the lightning, the gate's arm, the warehouse's
//! doors, the poses of whoever is working and the hires' looks.

mod common;

use common::{at, play};
use engine::prelude::*;
use port::day::Day;
use port::scene::hire_sprite;
use port::storm::Gale;
use port::{World, crew, life, seconds};

fn drawn(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
}

/// Where the gulls standing about are.
fn standing(world: &World) -> Vec<Vec2> {
    drawn(world)
        .tagged("gull")
        .filter_map(|c| match c.op {
            Op::Sprite { name: "gull_stand", pos, .. } => Some(pos),
            _ => None,
        })
        .collect()
}

#[test]
fn a_gull_goes_up_as_you_come_near() {
    let mut world = at("full_port");
    let there = standing(&world);
    let gull = *there.first().expect("a gull standing about");
    world.worker.pos = gull + vec2(4.0, 6.0);
    assert!(!standing(&world).contains(&gull), "it stays put beside you");
    world.worker.pos = gull + vec2(70.0, 6.0);
    assert!(standing(&world).contains(&gull), "it is back once you have gone");
}

#[test]
fn drawing_leaves_the_world_as_it_was() {
    for start in ["full_port", "storm", "yard_fire", "night_yard", "ferry", "shunt"] {
        let mut world = at(start);
        play(&mut world, 90, |_| Input::NONE);
        let before = world.clone();
        // Drawn twice, the same step looks the same, and nothing has moved.
        let (a, b) = (drawn(&world), drawn(&world));
        assert_eq!(a.commands(), b.commands(), "{start}");
        assert_eq!(world, before, "{start}");
    }
}

#[test]
fn windows_are_lit_after_dark_only() {
    let mut world = at("gate");
    world.day.clock = seconds(30.0);
    assert_eq!(drawn(&world).tagged("window").count(), 0);
    world.day.clock = Day::length(&world.tuning);
    assert_eq!(drawn(&world).tagged("window").count(), 2 * life::windows(&world).len());
}

#[test]
fn lightning_comes_only_in_a_squall_and_swells_and_dies() {
    let mut world = at("storm");
    let mut last = 0.0;
    let mut flashes = 0;
    for _ in 0..seconds(70.0) {
        let now = life::lightning(&world);
        if world.gale() != Gale::Blowing {
            assert_eq!(now, 0.0, "at {}", world.day.clock);
        }
        flashes += usize::from(now > 0.0 && last == 0.0);
        last = now;
        play(&mut world, 1, |_| Input::NONE);
    }
    // Never quicker than one in several seconds, so it cannot strobe.
    assert!((1..=8).contains(&flashes), "{flashes} flashes in 70 seconds");
}

#[test]
fn the_gates_arm_waits_for_a_truck_with_leave_to_pass() {
    let mut world = at("gate_checks");
    let up = |world: &World| drawn(world).tagged("barrier").any(|c| c.tag.is_some_and(|t| t.id == 1));
    play(&mut world, 30, |_| Input::NONE);
    assert!(!up(&world), "down while the pass is looked at");
    play(&mut world, 1, |_| Input { a: true, ..Input::NONE });
    let mut rose = false;
    for _ in 0..seconds(3.0) {
        play(&mut world, 1, |_| Input::NONE);
        rose |= up(&world);
    }
    assert!(rose, "up for the truck waved in");
}

#[test]
fn the_docks_door_runs_up_for_the_truck() {
    let mut world = at("warehouse");
    assert_eq!(drawn(&world).tagged("dock_door").count(), 0, "shut with no truck");
    for _ in 0..seconds(40.0) {
        play(&mut world, 1, |_| Input::NONE);
        if world.quay.dock.as_ref().is_some_and(|t| t.phase == port::gate::Phase::Parked) {
            break;
        }
    }
    assert!(drawn(&world).tagged("dock_door").count() > 0, "open with a truck on the dock");
}

#[test]
fn a_hire_keeps_their_look_and_a_crew_does_not_all_look_alike() {
    let hand = |name: &str| crew::Hand {
        name: name.into(),
        job: port::mastery::Job::Lines,
        care: 1.0,
        wage: 0,
        east: false,
        unit: 0,
        days: 0,
    };
    assert_eq!(hire_sprite(&hand("Cleo")), hire_sprite(&hand("Cleo")));
    let mut looks: Vec<_> = ["Cleo", "Ana", "Bram", "Dov", "Edda", "Finn", "Greta", "Hugo"].map(|n| hire_sprite(&hand(n))).to_vec();
    looks.sort_unstable();
    looks.dedup();
    assert!(looks.len() >= 3, "{looks:?}");
}

#[test]
fn a_line_is_heaved_round_its_bollard() {
    let mut world = at("port_crew");
    let mut heaved = false;
    for _ in 0..seconds(30.0) {
        play(&mut world, 1, |_| Input::NONE);
        heaved |= drawn(&world).tagged("hire").any(|c| matches!(c.op, Op::Sprite { frame, .. } if port::idle::HEAVE.contains(&frame)));
        if heaved {
            break;
        }
    }
    assert!(heaved, "the linesman leans back on the line");
}
