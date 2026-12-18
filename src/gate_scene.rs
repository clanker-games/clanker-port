//! The truck gate as it is drawn: the land south of the yards with its bays
//! and road, the gate house, the trucks and the reach stacker; and, with the
//! railhead, the sidings below the road and the trains on them.

use engine::prelude::*;

use crate::{World, vehicles};
use crate::gate::{Phase, Train};
use crate::layout::QUAY_BOTTOM;
use crate::layout::gate::{BAY_Y, BAYS, GATE_X, LAND_BOTTOM, ROAD_Y, TRACKS};
use crate::scene::{self, pal};
use crate::terminal_scene::{Look, container};

/// The land behind the quays, the whole port's width: paving on from the
/// yards, and the road along the bottom.
pub fn land(world: &World, d: &mut DrawList) {
    let w = world.width();
    let bottom = world.bottom();
    // From the west strip on.
    let x0 = crate::layout::WEST;
    // On from the yard's paving, its rows 16 apart from the quay's edge.
    let top = QUAY_BOTTOM + 16.0 * ((crate::layout::LAND_H - QUAY_BOTTOM) / 16.0).ceil();
    scene::paving_to(x0, w, top, LAND_BOTTOM, d);
    let road = Rect::new(x0, ROAD_Y - 9.0, w - x0, 18.0);
    d.noise(road, &[pal::IRON_DARK, pal::YARD_DARK], 3, 41).tag("road", 0);
    d.line(vec2(x0, road.y), vec2(w, road.y), pal::YARD_LIT).tag("road", 0);
    d.line(vec2(x0, road.bottom()), vec2(w, road.bottom()), pal::INK).tag("road", 0);
    let mut x = x0 + 4.0;
    while x < w {
        d.line(vec2(x, ROAD_Y), vec2(x + 6.0, ROAD_Y), pal::HULL_LIT);
        x += 14.0;
    }
    // A strip of grass, the sidings if built, and a fence at the back edge.
    d.rect(Rect::new(x0, road.bottom() + 1.0, w - x0, bottom - road.bottom()), pal::GREEN_DARK).tag("verge", 0);
    if world.port.rail() {
        sidings(world, d);
    }
    let mut x = x0 + 2.0;
    while x < w {
        d.line(vec2(x, bottom - 4.0), vec2(x, bottom - 1.0), pal::YARD_LIT);
        x += 8.0;
    }
    d.line(vec2(x0, bottom - 3.0), vec2(w, bottom - 3.0), pal::YARD_LIT).tag("fence", 0);
}

/// The two sidings below the road on their ballast, the second only once
/// the east berth is open: the west berth's trains use the first, the east
/// berth's the second.
fn sidings(world: &World, d: &mut DrawList) {
    let w = world.width();
    let tracks = if world.port.east_open() { 2 } else { 1 };
    for (k, &y) in TRACKS.iter().take(tracks).enumerate() {
        // With the yard, the east siding starts at its points (M41).
        let x0 = if k == 1 && world.port.yard() { crate::layout::shunt::EAST_FROM } else { 0.0 };
        let bed = Rect::new(x0, y - 5.0, w - x0, 8.0);
        d.noise(bed, &[pal::YARD_DARK, pal::YARD, pal::IRON], 3, 57 + k as u32).tag("track", k as u32);
        let mut x = x0 + 1.0;
        while x < w {
            d.line(vec2(x, y - 3.0), vec2(x, y + 1.0), pal::PLANK_DARK);
            x += 5.0;
        }
        d.line(vec2(x0, y - 3.0), vec2(w, y - 3.0), pal::IRON_LIT).tag("siding", k as u32);
        d.line(vec2(x0, y), vec2(w, y), pal::HULL_DARK).tag("siding", k as u32);
    }
}

/// The berth's train, if one is in.
pub fn trains(world: &World, d: &mut DrawList) {
    if let Some(t) = &world.terminal.train {
        train(t, world.terminal.track, d);
    }
}

/// A train: its engine and wagons, and the boxes it carries.
fn train(train: &Train, track: usize, d: &mut DrawList) {
    let y = TRACKS[track.min(1)] - 1.0;
    // A yard's cut has no engine till the mainline's backs on.
    if let Some(x) = train.engine_x() {
        d.sprite("loco", vec2(x - 15.0, y)).tag("train", train.id);
    }
    for (k, wagon) in train.wagons.iter().enumerate() {
        let at = train.wagon_at(k, track);
        let kind = train.kinds.get(k).copied().unwrap_or_default();
        crate::shunt_scene::wagon(kind, vec2(at.x, y + 1.0), k as u32, d);
        if let Some(b) = wagon {
            container(vec2(at.x, y - 10.0), Look::of(b), b.id, d);
        }
    }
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
    for (k, truck) in t.trucks.iter().enumerate() {
        let p = truck.pos;
        let left = truck.phase == Phase::Out;
        let run = vehicles::truck(world, t, k);
        let up = vehicles::lift(p, left, run, world.frame, truck.id);
        d.rect(Rect::centered(p + vec2(4.0, 4.0), 40.0, 3.0), pal::INK).blend(Blend::Darker);
        let frame = vehicles::frame(p, left, run, world.frame, truck.id);
        d.sprite("truck", p).frame(frame).flip_x(left).tag("truck", truck.id);
        if let Some(b) = &truck.cargo {
            container(p - vec2(0.0, 5.0 - up), Look::of(b), b.id, d);
        }
        let vel = vec2(if run.moving() { if left { -run.speed } else { run.speed } } else { 0.0 }, 0.0);
        vehicles::exhaust(d, vehicles::ahead(p, 14.0, -12.0 + up, left), vel, run, world.frame, truck.id, "exhaust", truck.id);
        if truck.waiting() {
            let waited = world.day.clock.saturating_sub(truck.since) as f32;
            let w = (24.0 * (1.0 - waited / patience)).clamp(1.0, 24.0);
            // Green while loading it is still quick, which counts toward
            // the stacker's mastery; yellow after, red as it nears giving up.
            let quick = crate::seconds(world.tuning.gate.quick) as f32;
            let color = if waited <= quick {
                pal::GREEN
            } else if waited / patience > 0.8 {
                pal::RED
            } else {
                pal::YELLOW
            };
            d.rect(Rect::new(p.x - 12.0, p.y - 16.0, 24.0, 2.0), pal::NIGHT).tag("patience", truck.id);
            d.rect(Rect::new(p.x - 12.0, p.y - 16.0, w, 2.0), color).tag("patience", truck.id);
        }
    }
}

/// The truck at the gate house's barrier, its plate over its cab, and the
/// pass it gives at the gate house beside it (M33).
pub fn pass(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    let Some(k) = crate::checks::held(t) else { return };
    let truck = &t.trucks[k];
    let Some(p) = &truck.pass else { return };
    let plate = vec2(truck.pos.x - 6.0, ROAD_Y - 26.0);
    d.rect(Rect::new(plate.x - 2.0, plate.y - 2.0, 36.0, 11.0), pal::INK).tag("plate", truck.id);
    d.text(plate, p.plate.clone(), pal::YELLOW).tag("plate", truck.id);
    let card = vec2(GATE_X + 22.0, ROAD_Y - 26.0);
    d.rect(Rect::new(card.x - 2.0, card.y - 2.0, 36.0, 11.0), pal::HULL_LIT).tag("pass", truck.id);
    d.rect_outline(Rect::new(card.x - 3.0, card.y - 3.0, 38.0, 13.0), pal::INK).tag("pass", truck.id);
    d.text(card, p.shown.clone(), pal::INK).tag("pass", truck.id);
}

/// The reach stacker, and any box on its arms.
pub fn stacker(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    let s = &t.stacker;
    let p = s.pos;
    let dir = if s.facing_left { -1.0 } else { 1.0 };
    let run = vehicles::stacker(world, t, false);
    let up = vehicles::lift(p, s.facing_left, run, world.frame, 2);
    d.rect(Rect::centered(p + vec2(1.0, 4.0), 32.0, 3.0), pal::INK).blend(Blend::Darker);
    let frame = vehicles::frame(p, s.facing_left, run, world.frame, 2);
    d.sprite("stacker", p).frame(frame).flip_x(s.facing_left).tag("stacker", 0);
    if let Some(k) = t.on_stacker() {
        let b = &t.boxes[k];
        container(p + vec2(9.0 * dir, -19.0 + up), Look::of(b), b.id, d);
    }
    vehicles::exhaust(d, vehicles::ahead(p, -11.0, -13.0 + up, s.facing_left), s.vel, run, world.frame, 2, "exhaust", 2);
    vehicles::beacon(d, vehicles::stacker_beacon(p, s.facing_left) + vec2(0.0, up), run, world.frame, 2, "beacon", 2);
}
