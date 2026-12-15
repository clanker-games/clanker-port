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
    // Off its own centre line by the drawn angle, not the true one, to the
    // pixel it is drawn on.
    let (sin, cos) = trig::sin_cos(shown(f.heading));
    let rel = *pos - f.pos;
    let across = vec2(-sin, cos).dot(rel);
    let along = vec2(cos, sin).dot(rel);
    let h = f.class.half();
    assert!((across - (-h.y + 2.0)).abs() <= 1.0, "across {across}, along {along}");
}

/// The screen pixel the engine snaps a world point to, the camera snapped
/// first, per axis.
fn px(v: f32, camera: f32) -> i32 {
    ((v + 0.5).floor() - (camera + 0.5).floor()) as i32
}

#[test]
fn a_turned_ship_under_way_carries_its_boxes_and_bridge_without_a_shiver() {
    let mut world = at("channel");
    let id = world.terminal.feeders[0].id;
    // A good pilot brings it up the channel, turning as it goes: sample it
    // frame by frame.
    let mut last: Option<(f32, Vec<(i32, i32)>)> = None;
    let mut compared = 0;
    for _ in 0..port::seconds(60.0) {
        common::play(&mut world, 1, port::autopilot::next_input);
        let Some(f) = world.terminal.feeders.iter().find(|f| f.id == id) else { break };
        let turned = shown(f.heading);
        if turned == 0.0 {
            continue;
        }
        let mut list = DrawList::new();
        world.draw(&mut list);
        let cam = vec2(world.camera_x(), world.camera_y());
        let sprite_at = |c: &Command| match c.op {
            Op::Sprite { pos, .. } => Some((px(pos.x, cam.x), px(pos.y, cam.y))),
            _ => None,
        };
        let hull = list.tagged("feeder").find(|c| c.tag.is_some_and(|t| t.id == id)).and_then(sprite_at).expect("its hull");
        let mut parts: Vec<(i32, i32)> = list
            .tagged("bridge")
            .filter(|c| c.tag.is_some_and(|t| t.id == id))
            .chain(list.tagged("box").filter(|c| c.tag.is_some_and(|t| t.id / 16 == id)))
            .filter_map(sprite_at)
            .map(|(x, y)| (x - hull.0, y - hull.1))
            .collect();
        parts.sort();
        if let Some((was, before)) = &last
            && *was == turned
        {
            assert_eq!(&parts, before, "frame {}: at {turned}, the deck moved against its hull", world.frame);
            compared += 1;
        }
        last = Some((turned, parts));
    }
    assert!(compared > 60, "the ship glided at an angle: {compared} frames compared");
}
