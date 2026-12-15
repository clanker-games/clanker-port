//! Idle life: the routines of a worker standing still, and a hire's spots to
//! lean, sit or stroll to while they wait.

mod common;

use common::{at, play, walk_to};
use engine::prelude::*;
use port::idle::{self, AFTER, LEAN, Rest, SIT, SIT_CROSSED};
use port::mastery::Job;
use port::worker::Hands;
use port::{World, crew};

/// The frame a worker is drawn at: `tag` "worker" for you, "hire" with `id`.
fn drawn(world: &World, tag: &str, id: u32) -> (u32, bool, Vec2) {
    let mut list = DrawList::new();
    world.draw(&mut list);
    let command = list.tagged(tag).find(|c| c.tag.as_ref().is_some_and(|t| t.id == id)).expect("drawn");
    let Op::Sprite { frame, flip_x, pos, .. } = &command.op else { panic!("{:?}", command.op) };
    (*frame, *flip_x, *pos)
}

#[test]
fn you_stand_plain_a_while_then_pass_the_time() {
    let mut world = at("lines_waiting");
    let there = world.worker.pos + vec2(10.0, 0.0);
    walk_to(&mut world, there);
    play(&mut world, AFTER - 1, |_| Input::NONE);
    assert_eq!(world.worker.stood, AFTER - 1);
    assert_eq!(drawn(&world, "worker", 0).0, idle::STAND);
    // Over a minute of standing, several routines.
    let mut frames = Vec::new();
    for _ in 0..3600 {
        play(&mut world, 1, |_| Input::NONE);
        let (frame, _, pos) = drawn(&world, "worker", 0);
        assert_eq!(pos, world.worker.pos, "you stay where you stand");
        if !frames.contains(&frame) {
            frames.push(frame);
        }
    }
    assert!(frames.len() >= 4, "{frames:?}");
}

#[test]
fn walking_or_holding_anything_ends_the_routine() {
    let mut world = at("lines_waiting");
    play(&mut world, AFTER + 60, |_| Input::NONE);
    assert!(world.worker.stood > AFTER);
    play(&mut world, 1, |_| Input { right: true, ..Input::NONE });
    assert_eq!(world.worker.stood, 0);
    assert!(idle::look(&world.worker, 0, None).is_none());
    // Holding the nozzle, nobody idles.
    let mut world = at("fueled");
    world.worker.hands = Hands::Nozzle;
    world.worker.stood = AFTER * 4;
    play(&mut world, 1, |_| Input::NONE);
    assert_eq!(world.worker.stood, 0);
}

#[test]
fn every_spot_is_a_short_walk_from_the_post_and_on_the_quay() {
    let world = at("full_port");
    let walk = world.walk();
    for job in Job::ALL {
        let home = crew::home(job);
        for spot in idle::spots(job) {
            assert!(spot.at.distance(home) <= 40.0, "{job:?} {spot:?} is far from {home:?}");
            if walk.contains(home) {
                assert!(walk.contains(spot.at), "{job:?} {spot:?} is off the quay");
            }
        }
    }
}

#[test]
fn every_hand_waits_where_they_can_stand_at_either_berth() {
    let world = at("full_port");
    let walk = world.walk();
    for job in Job::ALL {
        for east in [false, true] {
            if east && !crew::EAST_JOBS.contains(&job) {
                continue;
            }
            let hand = crew::Hand { name: "Ana".into(), job, care: 1.0, wage: 0, east, second: false, days: 0 };
            let post = crew::place(&hand);
            let mut strolls = 0;
            for k in 0..4 {
                for frame in (0..20_000).step_by(90) {
                    let (wait, spot) = idle::wait_at(&hand, k, frame, walk);
                    assert!(walk.contains(wait), "{job:?} east {east} waits at {wait:?}, off the ground");
                    strolls += usize::from(spot.is_some());
                }
            }
            assert!(strolls > 0, "{job:?} east {east} never leaves {post:?}");
        }
    }
}

#[test]
fn hires_lean_and_sit_at_their_spots_while_they_wait() {
    let mut world = at("port_crew");
    let (mut leant, mut sat, mut away) = (false, false, false);
    for _ in 0..60 * 90 {
        play(&mut world, 1, |_| Input::NONE);
        for (k, hire) in world.hires.iter().enumerate() {
            let (frame, left, pos) = drawn(&world, "hire", k as u32);
            let (wait, spot) = idle::wait_at(&hire.hand, k, world.frame, world.walk());
            if wait != crew::place(&hire.hand) && hire.worker.pos.distance(wait) < 2.0 {
                away = true;
            }
            if frame == LEAN {
                let spot = spot.expect("a lean is at a spot");
                assert_eq!(spot.rest, Rest::Lean);
                assert_eq!((left, pos), (spot.left, spot.at), "leans the way the spot faces, on it");
                leant = true;
            }
            if frame == SIT || frame == SIT_CROSSED {
                assert_eq!(spot.map(|s| s.rest), Some(Rest::Sit));
                sat = true;
            }
        }
    }
    assert!(leant && sat && away, "leant {leant} sat {sat} away {away}");
}

#[test]
fn hires_who_wander_still_work_the_boats() {
    // A day of hires alone: the boats are still moored, fuelled and stocked
    // by hands who wander between jobs.
    let mut world = at("port_crew");
    let events = play(&mut world, 60 * 240, |_| Input::NONE);
    let fast = events.iter().filter(|e| matches!(e, port::Event::Moored { .. })).count();
    let fueled = events.iter().filter(|e| matches!(e, port::Event::Fueled { .. })).count();
    assert!(fast >= 2 && fueled >= 1, "moored {fast} fueled {fueled}");
}
