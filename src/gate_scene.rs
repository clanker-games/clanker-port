//! The truck gate as it is drawn: the land south of the yards with its bays
//! and road, the gate house, the trucks and the reach stacker.

use engine::prelude::*;

use crate::World;
use crate::gate::Phase;
use crate::layout::QUAY_BOTTOM;
use crate::layout::gate::{BAY_Y, BAYS, GATE_X, LAND_BOTTOM, ROAD_Y};
use crate::scene::{self, pal};
use crate::terminal_scene::{Look, container};

/// The land behind the quays, the whole port's width: paving on from the
/// yards, and the road along the bottom.
pub fn land(world: &World, d: &mut DrawList) {
    let w = world.width();
    // On from the yard's paving, its rows 16 apart from the quay's edge.
    let top = QUAY_BOTTOM + 64.0;
    scene::paving_to(0.0, w, top, LAND_BOTTOM, d);
    let road = Rect::new(0.0, ROAD_Y - 9.0, w, 18.0);
    d.noise(road, &[pal::IRON_DARK, pal::YARD_DARK], 3, 41).tag("road", 0);
    d.line(vec2(0.0, road.y), vec2(w, road.y), pal::YARD_LIT).tag("road", 0);
    d.line(vec2(0.0, road.bottom()), vec2(w, road.bottom()), pal::INK).tag("road", 0);
    let mut x = 4.0;
    while x < w {
        d.line(vec2(x, ROAD_Y), vec2(x + 6.0, ROAD_Y), pal::HULL_LIT);
        x += 14.0;
    }
    // A strip of grass and a fence at the port's back edge.
    d.rect(Rect::new(0.0, road.bottom() + 1.0, w, LAND_BOTTOM - road.bottom()), pal::GREEN_DARK).tag("verge", 0);
    let mut x = 2.0;
    while x < w {
        d.line(vec2(x, LAND_BOTTOM - 4.0), vec2(x, LAND_BOTTOM - 1.0), pal::YARD_LIT);
        x += 8.0;
    }
    d.line(vec2(0.0, LAND_BOTTOM - 3.0), vec2(w, LAND_BOTTOM - 3.0), pal::YARD_LIT).tag("fence", 0);
}

/// The gate house and barrier, and the berth's bays marked under its yard.
pub fn bays(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    let up = t.trucks.iter().any(|truck| truck.phase != Phase::Parked && (truck.pos.x - GATE_X).abs() < 24.0);
    d.sprite("gate_booth", vec2(GATE_X - 12.0, ROAD_Y - 10.0)).tag("gate", 0);
    let arm = if up {
        (vec2(GATE_X, ROAD_Y + 8.0), vec2(GATE_X + 4.0, ROAD_Y - 10.0))
    } else {
        (vec2(GATE_X, ROAD_Y + 8.0), vec2(GATE_X, ROAD_Y - 9.0))
    };
    d.line(arm.0, arm.1, pal::RED).tag("barrier", u32::from(up));
    for (k, x) in BAYS.iter().enumerate() {
        let r = Rect::centered(vec2(*x, BAY_Y - 1.0), 48.0, 18.0);
        d.rect_outline(r, pal::HULL_LIT).tag("bay", k as u32);
        let sign = vec2(r.x, r.y - 10.0);
        d.rect(Rect::new(sign.x, sign.y, 10.0, 10.0), pal::INK).tag("bay_sign", k as u32);
        d.text(sign + vec2(1.0, 1.0), format!("{}", k + 1), pal::HULL_LIT).tag("bay_sign", k as u32);
    }
}

/// The trucks, coming, waiting and going, each with any box it carries; a
/// bar over a waiting one shows how long it will wait yet.
pub fn trucks(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    let patience = crate::seconds(world.tuning.gate.patience).max(1) as f32;
    for truck in &t.trucks {
        let p = truck.pos;
        let left = truck.phase == Phase::Out;
        d.rect(Rect::centered(p + vec2(4.0, 4.0), 40.0, 3.0), pal::INK).blend(Blend::Darker);
        d.sprite("truck", p).flip_x(left).tag("truck", truck.id);
        if let Some(b) = &truck.cargo {
            container(p - vec2(0.0, 5.0), Look::of(b), b.id, d);
        }
        if truck.waiting() {
            let waited = world.day.clock.saturating_sub(truck.since) as f32;
            let w = (24.0 * (1.0 - waited / patience)).clamp(1.0, 24.0);
            let color = if waited / patience > 0.66 { pal::RED } else { pal::GREEN };
            d.rect(Rect::new(p.x - 12.0, p.y - 16.0, 24.0, 2.0), pal::NIGHT).tag("patience", truck.id);
            d.rect(Rect::new(p.x - 12.0, p.y - 16.0, w, 2.0), color).tag("patience", truck.id);
        }
    }
}

/// The reach stacker, and any box on its arms.
pub fn stacker(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    let s = &t.stacker;
    let p = s.pos;
    let dir = if s.facing_left { -1.0 } else { 1.0 };
    d.rect(Rect::centered(p + vec2(1.0, 4.0), 32.0, 3.0), pal::INK).blend(Blend::Darker);
    d.sprite("stacker", p).flip_x(s.facing_left).tag("stacker", 0);
    if let Some(k) = t.on_stacker() {
        let b = &t.boxes[k];
        container(p + vec2(9.0 * dir, -19.0), Look::of(b), b.id, d);
    }
}
