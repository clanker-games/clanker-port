//! Drawing the car ferry (M36): its ramp and car park on the pier, the ferry
//! itself, and the cars ashore.

use engine::prelude::*;

use crate::{World, vehicles};
use crate::ferry::{Car, Ferry, Phase, Spot};
use crate::layout::ferry::{BAY_H, BAY_W, BAYS, BEAM, DOCK, LENGTH, RAMP_END};
use crate::layout::QUAY_EDGE;
use crate::scene::pal;
use crate::worker::Hands;

/// The paints a car comes in.
const PAINTS: [Color; 5] = [pal::RED, pal::YELLOW, pal::GREEN, pal::HULL_LIT, pal::SHALLOW];
const ROOFS: [Color; 5] = [pal::RED_DARK, pal::ROPE, pal::GREEN_DARK, pal::HULL_DARK, pal::WATER];

/// The ramp's landing on the planks and the car park's painted bays, under
/// everything else.
pub fn ground(world: &World, d: &mut DrawList) {
    // The landing: steel plates on the planks at the pier's west end.
    let landing = Rect::new(RAMP_END.x - 9.0, QUAY_EDGE, 18.0, RAMP_END.y - QUAY_EDGE + 4.0);
    d.rect(landing, pal::IRON).tag("ferry_landing", 0);
    for k in 0..4 {
        let y = landing.y + 2.0 + k as f32 * 4.0;
        d.line(vec2(landing.x + 1.0, y), vec2(landing.right() - 2.0, y), pal::IRON_DARK).tag("ferry_landing", 0);
    }
    // Yellow chevrons where the cars come ashore.
    d.rect(Rect::new(landing.x, landing.bottom() - 2.0, landing.w, 2.0), pal::YELLOW).tag("ferry_landing", 1);
    let free = world.ferries.free_bays();
    for (b, at) in BAYS.iter().enumerate() {
        let bay = Rect::centered(*at, BAY_W, BAY_H);
        d.line(vec2(bay.x, bay.y), vec2(bay.x, bay.bottom()), pal::HULL_LIT).tag("bay", b as u32);
        d.line(vec2(bay.right(), bay.y), vec2(bay.right(), bay.bottom()), pal::HULL_LIT).tag("bay", b as u32);
        // A free bay shows its kerb mark, for drivers looking for one.
        if free.contains(&b) {
            d.rect(Rect::new(at.x - 2.0, bay.bottom() - 2.0, 4.0, 1.0), pal::YARD_LIT).tag("bay_free", b as u32);
        }
    }
    d.rect(Rect::new(BAYS[0].x - BAY_W / 2.0, BAYS[0].y + BAY_H / 2.0, BAYS[5].x - BAYS[0].x + BAY_W + 1.0, 1.0), pal::HULL_LIT)
        .tag("car_park", 0);
}

/// The ferry on the water, its ramp down while it lies at the pier.
pub fn ferry(world: &World, d: &mut DrawList) {
    let Some(f) = &world.ferries.ferry else { return };
    hull(world, f, d);
}

fn hull(world: &World, f: &Ferry, d: &mut DrawList) {
    let id = f.id;
    let body = Rect::centered(f.pos, BEAM, LENGTH);
    // Its shadow on the water, and its wake while it moves.
    d.rect(Rect::new(body.x + 3.0, body.y + 3.0, body.w, body.h), pal::INK).blend(Blend::Darker);
    if f.phase != Phase::Docked {
        let wiggle = (world.frame / 6 % 2) as f32;
        let (y, dir) = if f.phase == Phase::Arriving { (body.y, -1.0) } else { (body.bottom(), 1.0) };
        for side in [-1.0, 1.0] {
            let at = vec2(f.pos.x + side * (BEAM / 2.0 - 2.0), y);
            d.line(at, at + vec2(side * (3.0 + wiggle), dir * 8.0), pal::FOAM).tag("ferry_wake", id);
        }
    }
    // The hull, its bow a point to the north, its stern square on the ramp.
    d.rect(body, pal::HULL_DARK).tag("ferry", id);
    d.rect(Rect::new(body.x + 1.0, body.y + 1.0, body.w - 2.0, body.h - 2.0), pal::HULL_LIT).tag("ferry", id);
    for k in 0..4 {
        let inset = (4 - k) as f32 * 2.5;
        d.rect(Rect::new(body.x + inset, body.y - 4.0 + k as f32, body.w - inset * 2.0, 1.0), pal::HULL_DARK).tag("ferry", id);
    }
    d.rect(Rect::new(body.x, body.y + 10.0, body.w, 2.0), pal::RED).tag("ferry_band", id);
    // The car deck: a dark lane down the middle, its cars still aboard.
    let deck = Rect::new(body.x + 4.0, body.y + 16.0, body.w - 8.0, body.h - 18.0);
    d.rect(deck, pal::IRON).tag("ferry_deck", id);
    d.line(vec2(f.pos.x, deck.y + 1.0), vec2(f.pos.x, deck.bottom() - 2.0), pal::IRON_LIT).tag("ferry_deck", id);
    for k in 0..f.aboard.min(6) {
        let col = (k % 2) as f32;
        let row = (k / 2) as f32;
        let at = vec2(deck.x + 4.0 + col * 9.0, deck.bottom() - 9.0 - row * 15.0);
        let paint = ((id + k) % PAINTS.len() as u32) as usize;
        d.rect(Rect::new(at.x - 3.0, at.y - 5.0, 7.0, 11.0), PAINTS[paint]).tag("ferry_car", id);
        d.rect(Rect::new(at.x - 2.0, at.y - 2.0, 5.0, 4.0), ROOFS[paint]).tag("ferry_car", id);
    }
    // The bridge across the bow, its windows dark.
    let bridge = Rect::new(body.x + 2.0, body.y + 2.0, body.w - 4.0, 7.0);
    d.rect(bridge, pal::HULL_LIT).tag("ferry_bridge", id);
    d.rect(Rect::new(bridge.x + 2.0, bridge.y + 4.0, bridge.w - 4.0, 2.0), pal::INK).tag("ferry_bridge", id);
    d.rect(Rect::new(f.pos.x - 1.0, bridge.y - 2.0, 3.0, 3.0), pal::RED_DARK).tag("ferry_funnel", id);
    // The stern ramp: up as it comes and goes, lowered onto the landing.
    // Its length lowered is the gap from the stern to the landing as it lies
    // at the dock, wherever the ferry is now.
    let lowered = (f.ramp as f32 / crate::seconds(world.tuning.ferry.ramp).max(1) as f32).min(1.0);
    let docked = Rect::centered(DOCK, BEAM, LENGTH);
    let reach = 2.0 + (RAMP_END.y - 6.0 - docked.bottom()) * lowered;
    if f.phase == Phase::Docked || f.ramp > 0 {
        let ramp = Rect::new(f.pos.x - 7.0, body.bottom() - 1.0, 14.0, reach.max(1.0));
        d.rect(ramp, pal::IRON_LIT).tag("ferry_ramp", id);
        d.rect(Rect::new(ramp.x, ramp.y, 1.0, ramp.h), pal::IRON_DARK).tag("ferry_ramp", id);
        d.rect(Rect::new(ramp.right() - 1.0, ramp.y, 1.0, ramp.h), pal::IRON_DARK).tag("ferry_ramp", id);
    } else {
        d.rect(Rect::new(f.pos.x - 7.0, body.bottom() - 3.0, 14.0, 3.0), pal::IRON_LIT).tag("ferry_ramp", id);
    }
}

/// The cars ashore: on the ramp's foot, being driven, or parked.
pub fn cars(world: &World, d: &mut DrawList) {
    for car in &world.ferries.cars {
        draw_car(world, car, d);
        // A driver's head in the one being driven.
        if car.spot == Spot::Driven {
            let head = car.pos - vec2(0.0, if car.upright { 1.0 } else { 2.0 });
            d.rect(Rect::new(head.x - 1.0, head.y - 1.0, 2.0, 2.0), pal::ROPE).tag("car_driver", car.id);
        }
        if car.spot == Spot::Ramp && (world.frame / 15).is_multiple_of(2) {
            // Waiting for a driver: its hazards blink.
            d.rect(Rect::new(car.pos.x - 4.0, car.pos.y + 6.0, 1.0, 1.0), pal::YELLOW).tag("car_waiting", car.id);
            d.rect(Rect::new(car.pos.x + 3.0, car.pos.y + 6.0, 1.0, 1.0), pal::YELLOW).tag("car_waiting", car.id);
        }
    }
    // The bay the driven car would park in, lit for whoever drives.
    for w in world.workers() {
        if let Hands::Car { car } = w.hands
            && let Some(c) = world.ferries.cars.iter().find(|c| c.id == car)
            && let Some(bay) = crate::ferry::bay_at(&world.ferries, c.pos, &world.tuning)
        {
            d.rect_outline(Rect::centered(BAYS[bay], BAY_W - 1.0, BAY_H - 1.0), pal::YELLOW).tag("bay_here", bay as u32);
        }
    }
}

/// A car from above, its nose the way it was last driven: tyres at its
/// corners, the cabin toward the back with the windscreen before it and the
/// rear window behind, lamps at the nose and tail lights that glow brighter
/// while its driver holds it on the brake, and exhaust while it runs.
fn draw_car(world: &World, car: &Car, d: &mut DrawList) {
    let paint = usize::from(car.paint) % PAINTS.len();
    let run = vehicles::car(world, car);
    let (w, h) = if car.upright { (8.0, 13.0) } else { (13.0, 8.0) };
    let body = Rect::centered(car.pos, w, h);
    d.rect(Rect::new(body.x + 2.0, body.y + 2.0, w, h), pal::INK).blend(Blend::Darker);
    let id = car.id;
    // A part of the car from `u0` to `u1` along it, toward the nose from its
    // middle, and from `v0` to `v1` across it.
    let part = |u0: f32, u1: f32, v0: f32, v1: f32| {
        let s = if car.back { -1.0 } else { 1.0 };
        let (a, b) = (u0 * s, u1 * s);
        let (lo, hi) = (a.min(b), a.max(b));
        if car.upright {
            Rect::new(car.pos.x + v0, car.pos.y + lo, v1 - v0, hi - lo)
        } else {
            Rect::new(car.pos.x + lo, car.pos.y + v0, hi - lo, v1 - v0)
        }
    };
    for u in [2.5, -5.5] {
        for v in [-5.0, 4.0] {
            d.rect(part(u, u + 3.0, v, v + 1.0), pal::INK).tag("car_tyre", id);
        }
    }
    d.rect(body, PAINTS[paint]).tag("car", id);
    d.rect(part(-3.0, 2.0, -3.0, 3.0), ROOFS[paint]).tag("car_roof", id);
    d.rect(part(2.0, 3.0, -3.0, 3.0), pal::FOAM).tag("car_glass", id);
    d.rect(part(-4.0, -3.0, -3.0, 3.0), pal::SHALLOW).tag("car_glass", id);
    for v in [-3.0, 2.0] {
        d.rect(part(5.5, 6.5, v, v + 1.0), pal::HULL_LIT).tag("car_lamp", id);
    }
    let braking = run.on && !run.moving();
    for v in [-4.0, 3.0] {
        let tail = if braking { pal::RED_LIT } else { pal::RED_DARK };
        d.rect(part(-6.5, -5.5, v, v + 1.0), tail).tag(if braking { "car_brake" } else { "car_tail" }, id);
    }
    let (nose, _) = vehicles::car_nose(car);
    let ahead = (nose - car.pos) * (1.0 / 6.0);
    let pipe = car.pos - ahead * 7.5 + if car.upright { vec2(2.0, 0.0) } else { vec2(0.0, 2.0) };
    vehicles::exhaust(d, pipe, ahead * run.speed, run, world.frame, id, "exhaust", id);
}
