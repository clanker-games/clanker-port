//! The truck gate as it is drawn: the land south of the yards with its bays
//! and road, the gate house, the trucks and the reach stacker; and, with the
//! railhead, the sidings below the road and the trains on them.

use engine::prelude::*;

use crate::{World, rail_scene, vehicles};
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
    scene::road(road, "road", d);
    // A kerb along its far side.
    d.line(vec2(x0, road.y - 1.0), vec2(w, road.y - 1.0), pal::HULL_DARK).tag("road", 0);
    d.line(vec2(x0, road.y), vec2(w, road.y), pal::INK).tag("road", 0);
    d.line(vec2(x0, road.bottom()), vec2(w, road.bottom()), pal::INK).tag("road", 0);
    let mut x = x0 + 4.0;
    while x < w {
        d.line(vec2(x, ROAD_Y), vec2(x + 6.0, ROAD_Y), pal::HULL_LIT);
        x += 14.0;
    }
    walkway(x0 + 8.0, GATE_X - 28.0, d);
    // Stores and gear set down out of the way.
    for (sprite, frame, x, y) in [
        ("reel", 0, 74.0, 214.0),
        ("reel", 0, 90.0, 217.0),
        ("drum", 0, 104.0, 216.0),
        ("drum", 1, 112.0, 218.0),
        ("nets", 0, 268.0, 216.0),
        ("pots", 0, 286.0, 218.0),
        ("crate", 0, 548.0, 216.0),
        ("pallet", 0, 536.0, 217.0),
        ("pallet", 0, 536.0, 211.0),
    ] {
        scene::thing(sprite, frame, vec2(x, y), d);
    }
    // The meadow, the tracks if built, and a post and rail fence at the back
    // edge.
    rail_scene::meadow(world, road.bottom() + 1.0, bottom, d);
    rail_scene::tracks(world, d);
    for (dy, color) in [(-8.0, pal::PLANK_LIT), (-7.0, pal::PLANK_DARK), (-4.0, pal::PLANK), (-3.0, pal::PLANK_DARK)] {
        d.line(vec2(x0, bottom + dy), vec2(w, bottom + dy), color).tag("fence", 0);
    }
    let mut x = x0 + 4.0;
    while x < w {
        d.rect(Rect::new(x, bottom - 10.0, 2.0, 10.0), pal::PLANK_DARK).tag("fence", 1);
        d.rect(Rect::new(x, bottom - 10.0, 1.0, 9.0), pal::PLANK_LIT).tag("fence", 1);
        x += 16.0;
    }
}

/// The painted way for people on foot, along the land north of the road from
/// the west strip to the gate house: yellow edges, a walker now and then,
/// broken for the warehouse's dock, where the ground is hatched to keep it
/// clear for its truck.
fn walkway(x0: f32, x1: f32, d: &mut DrawList) {
    use crate::layout::warehouse::SHED;
    let y = ROAD_Y - 24.0;
    let dock = Rect::new(SHED.x + 4.0, SHED.bottom() + 5.0, SHED.w - 12.0, ROAD_Y - 11.0 - SHED.bottom() - 5.0);
    let mut x = x0;
    let mut k = 0u32;
    while x < x1 {
        let clear = x + 6.0 > dock.x - 6.0 && x < dock.right() + 6.0;
        if !clear {
            for edge in [y, y + 9.0] {
                // Worn through here and there.
                if !scene::hash(k, edge as u32).is_multiple_of(6) {
                    d.rect(Rect::new(x, edge, 6.0, 1.0), pal::BRASS).tag("walkway", 0);
                }
            }
            if k % 11 == 5 {
                // The walker: a head, a body in stride, two legs.
                let at = vec2(x, y + 2.0);
                for (dx, dy, w, h) in [(2.0, 0.0, 1.0, 1.0), (1.0, 1.0, 3.0, 1.0), (2.0, 2.0, 1.0, 2.0), (1.0, 4.0, 1.0, 2.0), (3.0, 4.0, 1.0, 2.0)] {
                    d.rect(Rect::new(at.x + dx, at.y + dy, w, h), pal::HULL_DARK).tag("walkway", 1);
                }
            }
        }
        x += 8.0;
        k += 1;
    }
    let mut x = dock.x;
    while x < dock.right() - dock.h {
        d.line(vec2(x, dock.bottom() - 1.0), vec2(x + dock.h - 1.0, dock.y), pal::BRASS).tag("walkway", 2);
        x += 7.0;
    }
    d.rect_outline(dock, pal::BRASS).tag("walkway", 2);
}

/// The berth's train, if one is in.
pub fn trains(world: &World, d: &mut DrawList) {
    if let Some(t) = &world.terminal.train {
        train(t, world.terminal.track, world.frame, d);
    }
}

/// A train: its engine and wagons, and the boxes it carries.
fn train(train: &Train, track: usize, frame: u64, d: &mut DrawList) {
    let y = TRACKS[track.min(1)] - 1.0;
    // A yard's cut has no engine till the mainline's backs on.
    if let Some(x) = train.engine_x() {
        // Running in it slows to its mark; leaving, it pulls away.
        let going = train.phase != crate::gate::TrainPhase::Standing;
        crate::shunt_scene::loco(vec2(x - 15.0, y + 1.0), false, going, frame, "train", train.id, d);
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
    // The arm swings up as a truck comes to it with leave to go through, and
    // down behind it.
    let held = crate::checks::held(t);
    let share = t
        .trucks
        .iter()
        .enumerate()
        .filter(|(k, truck)| truck.phase != Phase::Parked && Some(*k) != held && (truck.pos.y - ROAD_Y).abs() < 14.0)
        .map(|(_, truck)| ((44.0 - (truck.pos.x - GATE_X).abs()) / 16.0).clamp(0.0, 1.0))
        .fold(0.0, f32::max);
    d.rect(Rect::new(GATE_X - 24.0, ROAD_Y - 11.0, 22.0, 3.0), pal::INK).blend(Blend::Darker);
    d.sprite("gate_booth", vec2(GATE_X - 12.0, ROAD_Y - 10.0)).tag("gate", 0);
    // Its post on the kerb by the booth, and the arm across the road from it,
    // banded red and white.
    let pivot = vec2(GATE_X, ROAD_Y - 11.0);
    d.rect(Rect::new(pivot.x - 2.0, pivot.y - 3.0, 4.0, 6.0), pal::YELLOW).tag("barrier_post", 0);
    d.rect(Rect::new(pivot.x - 2.0, pivot.y + 1.0, 4.0, 2.0), pal::INK).tag("barrier_post", 0);
    let (sin, cos) = engine::trig::sin_cos(std::f32::consts::FRAC_PI_2 * (1.0 - 0.94 * share));
    let up = u32::from(share > 0.5);
    for k in 0..19 {
        let p = pivot + vec2(cos, sin) * (k as f32 + 1.0);
        // Raised, it stands up out of the ground, so it rises up the view.
        let p = vec2(p.x.round(), (p.y - share * k as f32 * 0.8).round());
        d.rect(Rect::new(p.x, p.y, 2.0, 1.0), if k / 3 % 2 == 0 { pal::RED } else { pal::HULL_LIT }).tag("barrier", up);
    }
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

/// The berth's reach stackers, and any box on their arms, the furthest up
/// the view first.
pub fn stackers(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    let mut order: Vec<usize> = (0..t.stackers.len()).collect();
    order.sort_by(|a, b| t.stackers[*a].pos.y.total_cmp(&t.stackers[*b].pos.y));
    for unit in order {
        stacker(world, unit, d);
    }
}

fn stacker(world: &World, unit: usize, d: &mut DrawList) {
    let t = &world.terminal;
    let s = &t.stackers[unit];
    let p = s.pos;
    let dir = if s.facing_left { -1.0 } else { 1.0 };
    let (seed, id) = (vehicles::stacker_seed(unit), unit as u32);
    let run = vehicles::stacker(world, t, unit, false);
    let up = vehicles::lift(p, s.facing_left, run, world.frame, seed);
    d.rect(Rect::centered(p + vec2(1.0, 4.0), 32.0, 3.0), pal::INK).blend(Blend::Darker);
    let frame = vehicles::frame(p, s.facing_left, run, world.frame, seed);
    d.sprite("stacker", p).frame(frame).flip_x(s.facing_left).tag("stacker", id);
    if t.stackers.len() > 1 {
        // Its number in marks on its side panel, to tell it from the others.
        for k in 0..=unit {
            let x = p.x + dir * (2.0 + 3.0 * k as f32) - 1.0;
            d.rect(Rect::new(x, p.y - 3.0 + up, 2.0, 2.0), pal::INK).tag("stacker_number", id);
        }
    }
    if let Some(k) = t.on_stacker(unit as u8) {
        let b = &t.boxes[k];
        container(p + vec2(9.0 * dir, -19.0 + up), Look::of(b), b.id, d);
    }
    vehicles::exhaust(d, vehicles::ahead(p, -11.0, -13.0 + up, s.facing_left), s.vel, run, world.frame, seed, "exhaust", seed);
    vehicles::beacon(d, vehicles::stacker_beacon(p, s.facing_left) + vec2(0.0, up), run, world.frame, seed, "beacon", seed);
}
