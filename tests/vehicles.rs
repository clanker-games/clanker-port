//! The vehicles as they run: wheels that turn as they go and stop with them,
//! bodies on their springs, exhaust and beacons while an engine runs, the
//! forks running up under a load, cars facing the way they are driven and
//! braking, lamps after dusk, and each engine's hum where it is.

mod common;

use common::{A, B, at, play, press};
use engine::prelude::*;
use port::day::Day;
use port::gate::Phase;
use port::scene::pal;
use port::worker::Hands;
use port::{World, forklift, seconds, vehicles};

const LEFT: Input = Input { left: true, ..Input::NONE };
const RIGHT: Input = Input { right: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };
const START: Input = Input { start: true, ..Input::NONE };

fn drawn(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
}

/// The frame of the sprite `name` drawn under the tag `tag`.
fn frame_of(world: &World, tag: &str, name: &str) -> u32 {
    let list = drawn(world);
    list.tagged(tag)
        .find_map(|c| match &c.op {
            Op::Sprite { name: n, frame, .. } if *n == name => Some(*frame),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no {name} drawn as {tag}"))
}

fn heard(world: &World) -> Vec<Voice> {
    let mut voices = Voices::new();
    world.voices(0, &mut voices);
    voices.list().to_vec()
}

fn colors(list: &DrawList, tag: &str) -> Vec<Color> {
    list.tagged(tag)
        .filter_map(|c| match c.op {
            Op::Rect { color, .. } => Some(color),
            _ => None,
        })
        .collect()
}

/// Drives the forklift with `input` until it has stopped rolling.
fn stop(world: &mut World) {
    play(world, seconds(4.0), |_| Input::NONE);
    assert_eq!(world.quay.forklift.speed(), 0.0, "it rolls to a stop");
}

#[test]
fn the_forklifts_wheels_turn_forward_as_it_drives_and_stop_with_it() {
    let mut world = at("forklift");
    press(&mut world, RIGHT);
    let mut turns = Vec::new();
    for _ in 0..seconds(1.5) {
        play(&mut world, 1, |_| RIGHT);
        let turn = frame_of(&world, "forklift", "forklift") % 4;
        if turns.last() != Some(&turn) {
            turns.push(turn);
        }
    }
    assert!(turns.len() > 8, "the wheels go round as it drives: {turns:?}");
    // Facing right and driving right, each step of the wheels is the next.
    for pair in turns.windows(2) {
        assert_eq!(pair[1], (pair[0] + 1) % 4, "forward: {turns:?}");
    }
    stop(&mut world);
    let still = frame_of(&world, "forklift", "forklift") % 4;
    for _ in 0..seconds(1.0) {
        play(&mut world, 1, |_| Input::NONE);
        assert_eq!(frame_of(&world, "forklift", "forklift") % 4, still, "stopped, its wheels stay put");
    }
}

#[test]
fn a_running_engine_shudders_puffs_and_turns_its_beacon_and_a_parked_one_does_not() {
    let mut world = at("forklift");
    let (mut up, mut down, mut flash) = (0, 0, 0);
    for _ in 0..seconds(2.0) {
        play(&mut world, 1, |_| Input::NONE);
        let list = drawn(&world);
        if frame_of(&world, "forklift", "forklift") >= 4 { up += 1 } else { down += 1 }
        assert!(list.tagged("exhaust").count() > 0, "a running engine puffs");
        if colors(&list, "beacon").contains(&pal::YELLOW) {
            flash += 1;
        }
    }
    assert!(up > 0 && down > up, "idling, the body shudders now and then: {up} up, {down} down");
    assert!(flash > 0 && flash < seconds(2.0), "the beacon flashes as it turns");
    press(&mut world, B);
    assert_eq!(world.worker.hands, Hands::Empty);
    for _ in 0..seconds(2.0) {
        play(&mut world, 1, |_| Input::NONE);
        let list = drawn(&world);
        assert!(frame_of(&world, "forklift", "forklift") < 4, "parked, it sits on its wheels");
        assert_eq!(list.tagged("exhaust").count(), 0, "no exhaust from an engine off");
        assert_eq!(colors(&list, "beacon"), vec![pal::BRASS], "its beacon dark");
    }
}

#[test]
fn the_forks_run_up_under_a_load_and_down_without_one() {
    let mut world = at("forklift");
    assert!(forklift::on_forks(&world.quay.pallets, false).is_some());
    assert_eq!(world.quay.forklift.lift, 0.0);
    let forks_y = |world: &World| {
        drawn(world)
            .tagged("forks")
            .find_map(|c| match c.op {
                Op::Line { a, .. } => Some(a.y),
                _ => None,
            })
            .expect("the forks drawn")
    };
    let low = forks_y(&world);
    play(&mut world, seconds(forklift::LIFT * 0.5), |_| Input::NONE);
    let half = world.quay.forklift.lift;
    assert!(half > 0.3 && half < 0.7, "half way up after half the time: {half}");
    play(&mut world, seconds(forklift::LIFT * 0.5) + 2, |_| Input::NONE);
    assert_eq!(world.quay.forklift.lift, 1.0);
    let high = forks_y(&world);
    assert!(high <= low - 2.0, "raised: {low} to {high}");
    world.quay.pallets.clear();
    play(&mut world, seconds(forklift::LIFT) + 2, |_| Input::NONE);
    assert_eq!(world.quay.forklift.lift, 0.0, "down again without a load");
}

#[test]
fn engines_hum_where_they_are_louder_and_higher_under_way() {
    let mut world = at("forklift");
    play(&mut world, 1, |_| Input::NONE);
    let idle = heard(&world);
    assert_eq!(idle.len(), 1, "{idle:?}");
    assert_eq!(idle[0].sound, "small_engine");
    let f = world.quay.forklift.pos;
    assert_eq!(idle[0].at, Some((f.x, f.y)), "heard from the forklift");
    play(&mut world, seconds(1.5), |_| RIGHT);
    let fast = heard(&world);
    assert!(fast[0].level > idle[0].level && fast[0].pitch > idle[0].pitch, "{idle:?} then {fast:?}");
    stop(&mut world);
    press(&mut world, B);
    assert!(heard(&world).is_empty(), "off once its driver climbs down");
}

#[test]
fn the_board_and_the_evening_hold_the_engines_still() {
    let mut world = at("forklift");
    play(&mut world, 1, |_| Input::NONE);
    assert!(!heard(&world).is_empty());
    press(&mut world, START);
    assert!(world.board.is_some());
    assert!(heard(&world).is_empty(), "the board holds the port still");
}

#[test]
fn trucks_hum_on_the_road_and_fall_silent_parked_in_their_bays() {
    let mut world = at("gate");
    let t = &world.terminal;
    assert!(t.trucks.iter().all(|truck| truck.phase == Phase::Parked));
    assert!(heard(&world).is_empty(), "parked, their engines are off");
    let mut met = false;
    for _ in 0..seconds(20.0) {
        play(&mut world, 1, |_| Input::NONE);
        let t = &world.terminal;
        let running = (0..t.trucks.len()).filter(|&k| vehicles::truck(&world, t, k).on).count();
        let diesels = heard(&world).iter().filter(|v| v.sound == "diesel").count();
        assert_eq!(diesels, running, "a diesel for each truck running");
        if (0..t.trucks.len()).any(|k| vehicles::truck(&world, t, k).moving()) {
            met = true;
            assert!(drawn(&world).tagged("exhaust").count() > 0);
        }
    }
    assert!(met, "a truck came in");
}

/// The ferry start with its car taken.
fn in_the_car() -> World {
    let mut world = at("ferry");
    press(&mut world, A);
    assert!(matches!(world.worker.hands, Hands::Car { .. }));
    world
}

#[test]
fn a_car_faces_the_way_it_is_driven_and_shows_its_brake_lights_when_stopped() {
    let mut world = in_the_car();
    play(&mut world, seconds(0.5), |_| DOWN);
    let car = world.ferries.cars[0];
    assert!(car.upright && !car.back, "nose down the screen");
    assert!(vehicles::car_nose(&car).0.y > car.pos.y);
    let list = drawn(&world);
    let mine = |list: &DrawList, tag: &str| list.tagged(tag).filter(|c| c.tag.is_some_and(|t| t.id == car.id)).count();
    assert_eq!(mine(&list, "car_tail"), 2, "moving, its tail lights dim");
    assert_eq!(mine(&list, "car_brake"), 0);
    assert!(list.tagged("exhaust").count() > 0);
    play(&mut world, seconds(0.5), |_| LEFT);
    let car = world.ferries.cars[0];
    assert!(!car.upright && car.back, "nose to the left");
    assert!(vehicles::car_nose(&car).0.x < car.pos.x);
    play(&mut world, 2, |_| Input::NONE);
    assert_eq!(mine(&drawn(&world), "car_brake"), 2, "stopped, its driver holds it on the brake");
    let hum = heard(&world);
    assert_eq!(hum.len(), 1, "{hum:?}");
    assert_eq!(hum[0].sound, "small_engine");
}

#[test]
fn running_vehicles_light_the_way_after_dusk() {
    let mut world = at("stacker");
    play(&mut world, 1, |_| Input::NONE);
    assert_eq!(drawn(&world).tagged("headlight").count(), 0, "not by day");
    world.day.clock = Day::length(&world.tuning) - seconds(2.0);
    let list = drawn(&world);
    let beams: Vec<f32> = list
        .tagged("headlight")
        .filter_map(|c| match &c.op {
            Op::Light { cone: Some(cone), .. } => Some(cone.direction),
            _ => None,
        })
        .collect();
    assert_eq!(beams.len(), 1, "the stacker's, the only engine running");
    assert!((beams[0] - std::f32::consts::PI).abs() < 1e-4, "ahead of it, facing left");
    let flashes = (0..vehicles::BEACON)
        .filter(|_| {
            play(&mut world, 1, |_| Input::NONE);
            drawn(&world).tagged("beacon_glow").count() > 0
        })
        .count();
    assert_eq!(flashes as u64, vehicles::BEACON / 4, "its beacon glows a quarter of each round");
}
