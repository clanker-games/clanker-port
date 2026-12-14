//! Where sounds are heard from: the work on the pier, the quay and the berths
//! where it happens, so a hand out of sight is quiet or silent, and what
//! calls you over (horns, bells, the board, warnings) everywhere at its full
//! level.

mod common;

use common::{A, at, play, play_until, press};
use engine::prelude::*;
use engine::sound::heard_by;
use port::boat::LineState;
use port::{Event, World, autopilot, crew, layout, seconds, sounds};

/// The sounds that call you over, heard wherever you are.
const CALLS: [&str; 9] = ["horn", "big_horn", "truck_horn", "train_horn", "foghorn", "day_bell", "click", "mastery", "gave_up"];

/// The whole port on a fresh morning with every hand there is hired.
fn full_crew() -> World {
    let mut world = at("full_port");
    for job in world.port.jobs() {
        world.crew.push(crew::candidate(job, world.day.number, &world.tuning));
    }
    for job in crew::east_jobs(&world.port) {
        world.crew.push(crew::east_candidate(job, world.day.number, &world.tuning));
    }
    world.crew.sort_by_key(|hand| (hand.job.index(), hand.east));
    world.hires = crew::turn_out(&world.crew, world.day.number);
    world
}

#[test]
fn every_hands_work_is_placed_in_the_port_and_the_calls_are_not() {
    let mut world = full_crew();
    let (mut placed, mut east, mut calls) = (0, 0, 0);
    let mut sounds_placed = std::collections::BTreeSet::new();
    for _ in 0..seconds(400.0) {
        let events = play(&mut world, 1, autopilot::next_input);
        if !world.day.working() {
            break; // the evening puts everything away, wherever it is
        }
        for e in &events {
            let Some(sound) = sounds::of(e) else { continue };
            let at = sounds::at(e);
            if CALLS.contains(&sound) {
                assert_eq!(at, None, "{e:?} calls from anywhere");
                calls += 1;
            }
            if !sounds::has_place(e) {
                continue;
            }
            let Some((x, y)) = at else { panic!("frame {}: {e:?} has no place", world.frame) };
            // A pilot boards at the channel's mouth, just past the port's end.
            let wide = -layout::SCREEN_W..=world.width() + layout::SCREEN_W;
            assert!(wide.contains(&x) && (0.0..=world.bottom()).contains(&y), "{e:?} in the port");
            placed += 1;
            sounds_placed.insert(sound);
            if x > layout::TERMINAL_W {
                east += 1;
            }
        }
    }
    assert!(placed > 100 && calls > 0, "{placed} placed, {calls} calls");
    assert!(east > 0, "the east berth's work heard from the east berth");
    for sound in ["catch", "wrap", "clank", "pallet_down", "lock_on", "box_down", "lift", "chuff", "stamp"] {
        assert!(sounds_placed.contains(sound), "{sound} placed: {sounds_placed:?}");
    }
}

#[test]
fn a_hand_at_the_east_berth_is_not_heard_from_the_pier() {
    let mut world = at("east_crew");
    let ear = world.ear();
    assert!(ear.x < layout::PORT_W, "you start on the pier, the view at {ear:?}");
    let mut heard = None;
    for _ in 0..seconds(400.0) {
        let events = play(&mut world, 1, |_| Input::NONE);
        if let Some(e) = events.iter().find(|e| matches!(sounds::at(e), Some((x, _)) if x > layout::TERMINAL_W)) {
            heard = Some(heard_by(&world, e, 0));
            break;
        }
    }
    let heard = heard.expect("the east berth's hands at work");
    assert_eq!(heard.level, 0.0, "silent from the pier");
    // A horn is heard from anywhere.
    let horn = Event::FeederArriving { feeder: 0 };
    assert_eq!(heard_by(&world, &horn, 0).level, 1.0);
}

#[test]
fn your_own_work_is_heard_in_full() {
    let mut world = at("lines_waiting");
    press(&mut world, A);
    let catch = seconds(world.tuning.lines.catch_seconds);
    play_until(&mut world, 120, |_| Input::NONE, |w| {
        matches!(w.boat().unwrap().lines[0].state, LineState::Thrown { left, .. } if left <= catch + 1)
    });
    let events = press(&mut world, A);
    let caught = events.iter().find(|e| matches!(e, Event::LineCaught { .. })).expect("caught");
    let heard = heard_by(&world, caught, 0);
    assert!(heard.level > 0.9, "{heard:?}");
}

#[test]
fn a_taut_line_calls_from_anywhere_with_nobody_on_the_lines() {
    let mut world = at("taut");
    assert!(world.hires.is_empty());
    let events = press(&mut world, Input::NONE);
    let taut = events.iter().find(|e| matches!(e, Event::LineTaut { .. })).expect("taut");
    assert_eq!(sounds::at(taut), None);
}

#[test]
fn the_ear_is_the_middle_of_the_view() {
    let world: World = at("east_crew");
    let ear = world.ear();
    assert_eq!(ear.x, world.camera_x() + layout::SCREEN_W / 2.0);
    assert_eq!(ear.y, world.camera_y() + layout::SCREEN_H / 2.0);
}
