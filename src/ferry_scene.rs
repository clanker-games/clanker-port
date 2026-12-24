//! Drawing the car ferry (M36): its ramp and car park on the pier, the ferry
//! itself, and the cars ashore.

use engine::prelude::*;

use crate::{World, life, vehicles};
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
    d.rect_outline(landing, pal::IRON_DARK).tag("ferry_landing", 0);
    d.line(vec2(landing.x + 1.0, landing.y + 1.0), vec2(landing.right() - 2.0, landing.y + 1.0), pal::HULL_DARK).tag("ferry_landing", 0);
    // The plates' tread: short raised bars, each row set over.
    let mut y = landing.y + 3.0;
    let mut row = 0;
    while y < landing.bottom() - 3.0 {
        let mut x = landing.x + 2.0 + (row % 2) as f32 * 2.0;
        while x < landing.right() - 3.0 {
            d.rect(Rect::new(x, y, 2.0, 1.0), pal::IRON_LIT).tag("ferry_landing", 0);
            x += 4.0;
        }
        y += 2.0;
        row += 1;
    }
    // Yellow chevrons where the cars come ashore.
    let mut x = landing.x;
    while x < landing.right() {
        d.rect(Rect::new(x, landing.bottom() - 2.0, 2.0, 2.0), pal::YELLOW).tag("ferry_landing", 1);
        d.rect(Rect::new(x + 2.0, landing.bottom() - 2.0, 1.0, 2.0), pal::INK).tag("ferry_landing", 1);
        x += 3.0;
    }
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
    // Its wake while it moves, its shadow on the water, then the ship.
    if f.phase != Phase::Docked {
        // It backs in from the north and leaves bow first.
        let back = if f.phase == Phase::Arriving { -1.0 } else { 1.0 };
        let stern = vec2(f.pos.x, if back < 0.0 { body.y - 6.0 } else { body.bottom() });
        life::wake(d, stern, vec2(0.0, back), BEAM / 2.0, 24.0, world.frame, 600 + id);
    }
    d.sprite("ferry", f.pos + vec2(3.0, 3.0)).blend(Blend::Darker);
    d.sprite("ferry", f.pos).tag("ferry", id);
    // The cars still aboard, nose to the ramp, in two lanes.
    for k in 0..f.aboard.min(6) {
        let col = (k % 2) as f32;
        let row = (k / 2) as f32;
        let at = vec2(f.pos.x - 4.0 + col * 9.0, body.bottom() - 9.0 - row * 15.0);
        car_body(at, ((id + k) % PAINTS.len() as u32) as usize, true, false, false, ("ferry_car", id), d);
    }
    // Its two funnels smoke, its radar turns over the bridge, and its house
    // flag streams from the mast.
    let under = f.phase != Phase::Docked;
    let vel = vec2(0.0, match f.phase {
        Phase::Arriving => 20.0,
        Phase::Docked => 0.0,
        _ => -20.0,
    });
    for (k, x) in [-7.0, 7.0].into_iter().enumerate() {
        life::funnel(d, f.pos + vec2(x, -17.0), vel, under, world, 600 + id * 2 + k as u32);
    }
    life::radar(d, f.pos + vec2(0.0, -23.0), world.frame, id);
    d.rect(Rect::new(f.pos.x, f.pos.y - 40.0, 1.0, 7.0), pal::IRON_LIT).tag("ferry_flag", id);
    life::flag(d, f.pos + vec2(0.0, -41.0), vec2(8.0, 5.0), world.frame, life::wind(world).max(if under { 0.9 } else { 0.0 }), "ferry_flag", id, |_, y| {
        if y == 2 { pal::HULL_LIT } else { pal::RED }
    });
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

/// A car's body `pos` its middle, lengthways down the view if `upright`, its
/// nose down or to the right unless it faces `back`.
#[allow(clippy::too_many_arguments)]
fn car_body(pos: Vec2, paint: usize, upright: bool, back: bool, braking: bool, (tag, id): (&'static str, u32), d: &mut DrawList) {
    let (w, h) = if upright { (8.0, 13.0) } else { (13.0, 8.0) };
    let body = Rect::centered(pos, w, h);
    d.rect(Rect::new(body.x + 2.0, body.y + 2.0, w, h), pal::INK).blend(Blend::Darker);
    // A part of the car from `u0` to `u1` along it, toward the nose from its
    // middle, and from `v0` to `v1` across it.
    let part = |u0: f32, u1: f32, v0: f32, v1: f32| {
        let s = if back { -1.0 } else { 1.0 };
        let (a, b) = (u0 * s, u1 * s);
        let (lo, hi) = (a.min(b), a.max(b));
        if upright {
            Rect::new(pos.x + v0, pos.y + lo, v1 - v0, hi - lo)
        } else {
            Rect::new(pos.x + lo, pos.y + v0, hi - lo, v1 - v0)
        }
    };
    for u in [2.5, -5.5] {
        for v in [-5.0, 4.0] {
            d.rect(part(u, u + 3.0, v, v + 1.0), pal::INK).tag("car_tyre", id);
        }
    }
    d.rect(body, PAINTS[paint]).tag(tag, id);
    d.rect(part(-3.0, 2.0, -3.0, 3.0), ROOFS[paint]).tag("car_roof", id);
    d.rect(part(2.0, 3.0, -3.0, 3.0), pal::FOAM).tag("car_glass", id);
    d.rect(part(-4.0, -3.0, -3.0, 3.0), pal::SHALLOW).tag("car_glass", id);
    for v in [-3.0, 2.0] {
        d.rect(part(5.5, 6.5, v, v + 1.0), pal::HULL_LIT).tag("car_lamp", id);
    }
    for v in [-4.0, 3.0] {
        let tail = if braking { pal::RED_LIT } else { pal::RED_DARK };
        d.rect(part(-6.5, -5.5, v, v + 1.0), tail).tag(if braking { "car_brake" } else { "car_tail" }, id);
    }
}

/// A car from above, its nose the way it was last driven: tyres at its
/// corners, the cabin toward the back with the windscreen before it and the
/// rear window behind, lamps at the nose and tail lights that glow brighter
/// while its driver holds it on the brake, and exhaust while it runs.
fn draw_car(world: &World, car: &Car, d: &mut DrawList) {
    let paint = usize::from(car.paint) % PAINTS.len();
    let run = vehicles::car(world, car);
    let id = car.id;
    car_body(car.pos, paint, car.upright, car.back, run.on && !run.moving(), ("car", id), d);
    let (nose, _) = vehicles::car_nose(car);
    let ahead = (nose - car.pos) * (1.0 / 6.0);
    let pipe = car.pos - ahead * 7.5 + if car.upright { vec2(2.0, 0.0) } else { vec2(0.0, 2.0) };
    vehicles::exhaust(d, pipe, ahead * run.speed, run, world.frame, id, "exhaust", id);
}
