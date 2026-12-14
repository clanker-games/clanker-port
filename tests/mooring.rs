//! The linesman's job: calling for a line, catching it or picking it up,
//! making it fast on the right bollard with timed wraps, and casting off.

mod common;

use common::{A, B, at, play, play_until, press, walk_to};
use engine::prelude::*;
use port::boat::LineState;
use port::layout::{BOLLARDS, quay_below};
use port::mooring::{in_band, meter};
use port::worker::Hands;
use port::{Event, Place, World, seconds};

fn line(world: &World, i: usize) -> LineState {
    world.boat().unwrap().lines[i].state
}

#[test]
fn a_press_under_the_bow_calls_for_its_line_and_the_crew_throws_it_to_you() {
    let mut world = at("lines_waiting");
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::LineThrown { boat: 0, line: 0, at: Place::NONE }), "{events:?}");
    let LineState::Thrown { to, .. } = line(&world, 0) else { panic!("{:?}", line(&world, 0)) };
    assert!(to.distance(world.worker.pos) < 6.0, "it comes to {to:?}, the worker is at {:?}", world.worker.pos);
}

#[test]
fn a_press_as_the_line_comes_down_catches_it_clean() {
    let mut world = at("lines_waiting");
    press(&mut world, A);
    let catch = seconds(world.tuning.lines.catch_seconds);
    // Wait, standing still, until it is low enough to catch.
    play_until(&mut world, 120, |_| Input::NONE, |w| {
        matches!(line(w, 0), LineState::Thrown { left, .. } if left <= catch + 1)
    });
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::LineCaught { boat: 0, line: 0, at: Place::NONE }), "{events:?}");
    assert_eq!(world.worker.hands, Hands::Line { line: 0 });
    assert!(world.boat().unwrap().lines[0].clean);
}

#[test]
fn a_press_too_early_does_not_catch_and_the_line_lands_on_the_quay() {
    let mut world = at("lines_waiting");
    press(&mut world, A);
    play(&mut world, 2, |_| Input::NONE);
    let early = press(&mut world, A);
    assert!(!early.iter().any(|e| e.unplaced() == Event::LineCaught { boat: 0, line: 0, at: Place::NONE }), "{early:?}");
    let landed = play(&mut world, 60, |_| Input::NONE);
    assert!(landed.iter().any(|e| e.unplaced() == Event::LineLanded { boat: 0, line: 0, at: Place::NONE }), "{landed:?}");
    assert!(matches!(line(&world, 0), LineState::OnQuay { .. }));

    // It can still be picked up, though not clean.
    let picked = play(&mut world, 2, |w| if w.prev_input.a { Input::NONE } else { A });
    assert!(picked.iter().any(|e| e.unplaced() == Event::LinePickedUp { boat: 0, line: 0, at: Place::NONE }), "{picked:?}");
    assert!(!world.boat().unwrap().lines[0].clean);
}

/// The worker holding the bow line, caught, by the bow bollard.
fn holding_bow_at_bollard() -> World {
    let mut world = at("lines_waiting");
    play_until(&mut world, 600, port::autopilot::next_input, |w| w.worker.hands == Hands::Line { line: 0 });
    walk_to(&mut world, BOLLARDS[0] + vec2(0.0, 4.0));
    world
}

#[test]
fn the_wrong_bollard_does_not_take_the_line() {
    let mut world = at("lines_waiting");
    play_until(&mut world, 600, port::autopilot::next_input, |w| w.worker.hands == Hands::Line { line: 0 });
    // The stern bollard is past the line's reach from the bow, so it stops short.
    walk_to_or_stop(&mut world, BOLLARDS[1] + vec2(0.0, 4.0));
    let events = press(&mut world, A);
    assert!(
        !matches!(line(&world, 0), LineState::Wrapping { .. }),
        "the bow line went on the stern bollard: {events:?}"
    );
}

fn walk_to_or_stop(world: &mut World, target: Vec2) {
    play(world, 240, |w| port::autopilot::walk_to(w.worker.pos, target));
}

#[test]
fn a_carried_line_reaches_only_so_far_from_the_boat() {
    let mut world = holding_bow_at_bollard();
    walk_to_or_stop(&mut world, vec2(300.0, 170.0));
    let origin = world.boat().unwrap().line_origin(0);
    let reach = world.worker.pos.distance(origin);
    assert!(reach <= world.tuning.lines.length + 0.01, "the worker is {reach} from the bow");
}

#[test]
fn wraps_in_the_green_make_the_line_fast_and_a_wrap_outside_it_slips() {
    let mut world = holding_bow_at_bollard();
    press(&mut world, Input::NONE);
    press(&mut world, A);
    let LineState::Wrapping { since, wraps: 0 } = line(&world, 0) else { panic!("{:?}", line(&world, 0)) };

    // One press out of the band: a slip, no wrap.
    press(&mut world, Input::NONE);
    play_until(&mut world, 120, |_| Input::NONE, |w| !in_band(meter(w.frame, since, &w.tuning), w.tuning.lines.wrap_band));
    let slip = press(&mut world, A);
    assert!(slip.iter().any(|e| e.unplaced() == Event::Slipped { boat: 0, line: 0, at: Place::NONE }), "{slip:?}");

    // Then three in the band.
    let mut fast = Vec::new();
    for _ in 0..3 {
        press(&mut world, Input::NONE);
        play_until(&mut world, 120, |_| Input::NONE, |w| in_band(meter(w.frame, since, &w.tuning), w.tuning.lines.wrap_band));
        fast = press(&mut world, A);
        assert!(fast.iter().any(|e| matches!(e, Event::Wrapped { .. })), "{fast:?}");
    }
    assert!(fast.iter().any(|e| e.unplaced() == Event::LineFast { boat: 0, line: 0, at: Place::NONE }), "{fast:?}");
    assert_eq!(line(&world, 0), LineState::Fast);
    assert_eq!(world.worker.hands, Hands::Empty);
    assert_eq!(world.boat().unwrap().lines[0].slips, 1);
}

#[test]
fn the_worker_stands_still_while_wrapping_and_x_lets_go_of_the_bollard() {
    let mut world = holding_bow_at_bollard();
    press(&mut world, Input::NONE);
    press(&mut world, A);
    let before = world.worker.pos;
    play(&mut world, 30, |_| Input { right: true, ..Input::NONE });
    assert_eq!(world.worker.pos, before);
    press(&mut world, B);
    assert_eq!(line(&world, 0), LineState::Carried);
}

#[test]
fn x_drops_a_carried_line_on_the_quay() {
    let mut world = at("lines_waiting");
    play_until(&mut world, 600, port::autopilot::next_input, |w| w.worker.hands == Hands::Line { line: 0 });
    let events = press(&mut world, B);
    assert!(events.iter().any(|e| e.unplaced() == Event::LineDropped { boat: 0, line: 0, at: Place::NONE }), "{events:?}");
    assert!(matches!(line(&world, 0), LineState::OnQuay { .. }));
}

#[test]
fn both_lines_fast_moors_the_boat() {
    let mut world = at("lines_waiting");
    let events = play_until(&mut world, 1800, port::autopilot::next_input, |w| {
        w.boat().unwrap().moored()
    });
    assert!(events.contains(&Event::Moored { boat: 0 }), "{events:?}");
}

#[test]
fn a_moored_boat_is_not_cast_off_before_it_is_fueled() {
    let mut world = at("moored");
    walk_to(&mut world, BOLLARDS[0] + vec2(0.0, 4.0));
    let events = press(&mut world, A);
    assert!(!events.iter().any(|e| matches!(e, Event::CastOff { .. })), "{events:?}");
    assert_eq!(line(&world, 0), LineState::Fast);
}

#[test]
fn casting_off_both_lines_sends_the_fueled_boat_away() {
    let mut world = at("fueled");
    let events = play_until(&mut world, 900, port::autopilot::next_input, |w| {
        w.boat().is_none()
    });
    assert!(events.iter().any(|e| e.unplaced() == Event::CastOff { boat: 0, line: 0, at: Place::NONE }), "{events:?}");
    assert!(events.iter().any(|e| e.unplaced() == Event::CastOff { boat: 0, line: 1, at: Place::NONE }), "{events:?}");
    assert!(events.contains(&Event::BoatLeaving { boat: 0 }), "{events:?}");
}

#[test]
fn the_call_spot_is_on_the_quay_under_each_line() {
    let world = at("lines_waiting");
    let boat = world.boat().unwrap();
    for i in 0..2 {
        let spot = quay_below(boat.line_origin(i));
        assert!(port::layout::WALK.contains(spot), "line {i}'s spot {spot:?} is off the quay");
    }
}

