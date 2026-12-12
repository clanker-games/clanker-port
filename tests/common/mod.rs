//! Helpers the tests share: a world at a scenario, and stepping it with
//! input chosen each step, checking the invariants as it goes.
#![allow(dead_code)]

use engine::prelude::*;
use port::{Event, Tuning, World};

/// The world at a named start, from the default tuning.
pub fn at(start: &str) -> World {
    let tuning = Tuning { start: start.to_string(), ..Tuning::default() };
    World::new(1, tuning)
}

/// Steps `frames` times with the input `choose` gives from the state, and
/// returns every event. Fails on the first broken invariant.
pub fn play(world: &mut World, frames: u32, mut choose: impl FnMut(&World) -> Input) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..frames {
        let input = choose(world);
        let mut events = Vec::new();
        world.step(&input, &mut events);
        if let Err(problem) = world.check_invariants() {
            panic!("frame {}: {problem}", world.frame);
        }
        all.extend(events);
    }
    all
}

/// Steps until `done` holds, at most `limit` steps; fails if it never does.
pub fn play_until(
    world: &mut World,
    limit: u32,
    mut choose: impl FnMut(&World) -> Input,
    done: impl Fn(&World) -> bool,
) -> Vec<Event> {
    let mut all = Vec::new();
    for _ in 0..limit {
        if done(world) {
            return all;
        }
        all.extend(play(world, 1, &mut choose));
    }
    assert!(done(world), "not done after {limit} steps; the hint says {:?}", port::hud::hint(world));
    all
}

/// One step of these buttons.
pub fn press(world: &mut World, input: Input) -> Vec<Event> {
    play(world, 1, |_| input)
}

pub const A: Input = Input { a: true, ..Input::NONE };
pub const B: Input = Input { b: true, ..Input::NONE };

/// Walks straight to a point with the arrows.
pub fn walk_to(world: &mut World, target: Vec2) {
    play_until(world, 600, |w| port::autopilot::walk_to(w.worker.pos, target), |w| {
        w.worker.pos.distance(target) <= 1.5
    });
}
