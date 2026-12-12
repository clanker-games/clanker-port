//! Helpers the tests share: a world at a scenario, and stepping it with
//! input chosen each step, checking the invariants as it goes.
#![allow(dead_code)]

use std::fmt::Write as _;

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
        if let Err(problem) = engine::prelude::check_sounds::<World>(&events) {
            panic!("frame {}: {problem:?}", world.frame);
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

/// The autopilot's input as a script `sim` takes.
pub fn script_of(inputs: &[Input]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < inputs.len() {
        let mut j = i;
        while j < inputs.len() && inputs[j] == inputs[i] {
            j += 1;
        }
        let input = inputs[i];
        let mut names = Vec::new();
        for (on, name) in [
            (input.left, "left"),
            (input.right, "right"),
            (input.up, "up"),
            (input.down, "down"),
            (input.a, "a"),
            (input.b, "b"),
        ] {
            if on {
                names.push(name);
            }
        }
        let buttons = if names.is_empty() { "wait".to_string() } else { names.join("+") };
        let _ = write!(out, "{buttons}:{} ", j - i);
        i = j;
    }
    out.trim_end().to_string()
}

/// Writes a script to out/, for `cargo sim run --input "$(cat out/NAME)"`.
pub fn keep_script(name: &str, text: &str) {
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("out");
    let _ = std::fs::create_dir_all(&out);
    let _ = std::fs::write(out.join(name), text);
}

/// The engine's per-step save check, on a step's events.
pub fn check_saves(world: &World, events: &[Event]) {
    if let Err(problem) = engine::prelude::check_saves::<World>(world, events) {
        panic!("{problem:?}");
    }
}
