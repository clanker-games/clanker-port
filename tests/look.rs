//! How things look (M16): ships turn by their smoothed copies, and what
//! stands on their decks turns with the copy drawn.

mod common;

use common::at;
use engine::prelude::*;
use port::terminal_scene::{SHIP_STEPS, shown};

#[test]
fn a_ship_is_drawn_at_its_nearest_turned_copy() {
    let step = std::f32::consts::TAU / SHIP_STEPS as f32;
    for heading in [0.0f32, 0.03, 0.05, 0.2, -0.3, 1.0] {
        let drawn = shown(heading);
        // The same turn, perhaps a whole turn round.
        let off = (drawn - heading).rem_euclid(std::f32::consts::TAU);
        let off = off.min(std::f32::consts::TAU - off);
        assert!(off <= step / 2.0 + 1e-4, "{heading} drawn at {drawn}");
        assert!(((drawn / step).round() * step - drawn).abs() < 1e-4, "{drawn} is a step");
    }
    assert_eq!(shown(0.0), 0.0);
}

#[test]
fn a_turning_ship_keeps_its_bridge_on_its_drawn_hull() {
    let world = at("turning");
    let f = world.terminal.feeders.iter().find(|f| f.heading.abs() > 0.01).expect("a ship turning");
    let mut list = DrawList::new();
    world.draw(&mut list);
    let bridge = list.tagged("bridge").find(|c| c.tag.is_some_and(|t| t.id == f.id)).expect("its bridge");
    let Op::Sprite { pos, .. } = &bridge.op else { panic!("{:?}", bridge.op) };
    // Off its own centre line by the drawn angle, not the true one.
    let (sin, cos) = trig::sin_cos(shown(f.heading));
    let rel = *pos - f.pos;
    let across = vec2(-sin, cos).dot(rel);
    let along = vec2(cos, sin).dot(rel);
    let h = f.class.half();
    assert!((across - (-h.y + 2.0)).abs() < 0.01, "across {across}, along {along}");
}
