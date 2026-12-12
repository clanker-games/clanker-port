//! The world as it is drawn: water, quay, yard, the boat, its lines, the pump
//! and its hose, and the worker. The HUD is drawn after, by `hud`.

use engine::prelude::*;

use crate::World;
use crate::boat::{Boat, LineState, Phase};
use crate::layout::{BOLLARDS, FUEL_POINT, FUEL_SPOT, PUMP, QUAY_BOTTOM, QUAY_EDGE};
use crate::worker::Hands;

/// The palette's colors that code draws with, by their keys in palette.txt.
pub mod pal {
    use engine::prelude::Color;
    pub const INK: Color = Color::hex(0x1a1c2c);
    pub const NIGHT: Color = Color::hex(0x333c57);
    pub const DEEP: Color = Color::hex(0x1d3f6e);
    pub const WATER: Color = Color::hex(0x29598c);
    pub const SHALLOW: Color = Color::hex(0x3b7db5);
    pub const FOAM: Color = Color::hex(0x9fd0ee);
    pub const PLANK_DARK: Color = Color::hex(0x5a3a26);
    pub const PLANK: Color = Color::hex(0x7d5536);
    pub const PLANK_LIT: Color = Color::hex(0xa1764a);
    pub const YARD_DARK: Color = Color::hex(0x4f565e);
    pub const YARD: Color = Color::hex(0x6b737c);
    pub const YARD_LIT: Color = Color::hex(0x8b939b);
    pub const HULL_LIT: Color = Color::hex(0xf4f6fa);
    pub const RED: Color = Color::hex(0xc94a3a);
    pub const ROPE: Color = Color::hex(0xd9c28f);
    pub const YELLOW: Color = Color::hex(0xe8c040);
    pub const GREEN: Color = Color::hex(0x4fb35a);
    pub const IRON_DARK: Color = Color::hex(0x3a3f4a);
}

/// The width of the canvas, as a float.
const W: f32 = CANVAS_W as f32;

pub fn draw(world: &World, d: &mut DrawList) {
    ground(world.frame, d);
    if let Some(boat) = &world.boat {
        boat_and_crew(boat, world.frame, d);
    }
    for (i, at) in BOLLARDS.iter().enumerate() {
        d.sprite("bollard", *at).tag("bollard", i as u32);
    }
    d.sprite("pump", PUMP).tag("pump", 0);
    if let Some(boat) = &world.boat {
        lines(world, boat, d);
        if boat.moored() && !boat.fueled {
            // The spot to stand to fill it, a yellow mark on the planks.
            let mark = Rect::centered(FUEL_SPOT, 6.0, 2.0);
            d.rect(mark, pal::YELLOW).tag("fuel_spot", boat.id);
        }
    }
    hose(world, d);
    worker(world, d);
}

/// Water above the quay's edge, the planks of the quay, the yard below.
fn ground(frame: u64, d: &mut DrawList) {
    let water = Rect::new(0.0, 0.0, W, QUAY_EDGE);
    d.noise(water, &[pal::DEEP, pal::WATER], 24, 7).octaves(2);
    // Ripples that drift slowly left, the tide going out.
    for i in 0..14u32 {
        let row = 6.0 + (i * 13 % 88) as f32;
        let speed = 4 + i % 3;
        let span = W as u64 + 40;
        let x = ((u64::from(i) * 47 + span * 4 - (frame * u64::from(speed) / 12) % span) % span) as f32 - 20.0;
        let color = if i % 3 == 0 { pal::FOAM } else { pal::SHALLOW };
        d.line(vec2(x, row), vec2(x + 6.0, row), color);
    }

    // The quay: a capping beam on its edge, then planks along it.
    let quay = Rect::new(0.0, QUAY_EDGE, W, QUAY_BOTTOM - QUAY_EDGE);
    d.rect(quay, pal::PLANK);
    d.rect(Rect::new(0.0, QUAY_EDGE, W, 3.0), pal::PLANK_LIT);
    let mut y = QUAY_EDGE + 7.0;
    while y < QUAY_BOTTOM {
        d.line(vec2(0.0, y), vec2(W, y), pal::PLANK_DARK);
        y += 5.0;
    }
    for i in 0..12u32 {
        let x = (i * 29 + (i % 3) * 7) as f32;
        let row = QUAY_EDGE + 3.0 + ((i % 4) * 5) as f32;
        d.line(vec2(x, row), vec2(x, row + 4.0), pal::PLANK_DARK);
    }
    // Rubber fenders hung on the edge.
    for i in 0..8u32 {
        let x = 14.0 + i as f32 * 40.0;
        d.rect(Rect::new(x, QUAY_EDGE - 2.0, 7.0, 4.0), pal::INK);
    }

    // The yard.
    let yard = Rect::new(0.0, QUAY_BOTTOM, W, CANVAS_H as f32 - QUAY_BOTTOM);
    d.noise(yard, &[pal::YARD_DARK, pal::YARD, pal::YARD_LIT], 10, 11);
    d.rect(Rect::new(0.0, QUAY_BOTTOM, W, 1.0), pal::NIGHT);
    // A yellow safety line along the quay.
    let mut x = 0.0;
    while x < W {
        d.rect(Rect::new(x, QUAY_BOTTOM + 4.0, 6.0, 1.0), pal::YELLOW);
        x += 10.0;
    }
}

fn boat_and_crew(boat: &Boat, frame: u64, d: &mut DrawList) {
    // A shadow on the water, then the boat, then a wake while it moves.
    d.sprite("boat", boat.pos + vec2(2.0, 2.0)).blend(Blend::Darker);
    d.sprite("boat", boat.pos).tag("boat", boat.id);
    if boat.phase != Phase::AtBerth {
        let stern = boat.pos + vec2(29.0, 0.0);
        let wiggle = (frame / 6 % 2) as f32;
        let back = if boat.phase == Phase::Arriving { 1.0 } else { -1.0 };
        let at = if back > 0.0 { stern } else { boat.pos - vec2(29.0, 0.0) };
        d.line(at + vec2(back * 2.0, -4.0 - wiggle), at + vec2(back * 10.0, -6.0), pal::FOAM);
        d.line(at + vec2(back * 2.0, 4.0 + wiggle), at + vec2(back * 10.0, 6.0), pal::FOAM);
    }
    for (i, line) in boat.lines.iter().enumerate() {
        let at = boat.line_origin(i) - vec2(0.0, 2.0);
        let throwing = matches!(line.state, LineState::Thrown { .. });
        let waiting = line.state == LineState::Aboard && boat.phase == Phase::AtBerth;
        if waiting || throwing {
            d.sprite("crew", at).frame(u32::from(throwing)).tag("crew", i as u32);
        }
    }
}

/// Each line from where it leaves the boat to wherever its end is.
fn lines(world: &World, boat: &Boat, d: &mut DrawList) {
    let total = crate::seconds(world.tuning.lines.throw_seconds).max(2) as f32;
    for (i, line) in boat.lines.iter().enumerate() {
        let from = boat.line_origin(i);
        let end = match line.state {
            LineState::Aboard | LineState::Released => None,
            LineState::Thrown { to, left } => {
                // Along an arc from the deck to where it lands.
                let t = 1.0 - left as f32 / total;
                let lift = 4.0 * t * (1.0 - t) * 16.0;
                Some(from + (to - from) * t - vec2(0.0, lift))
            }
            LineState::OnQuay { at } => Some(at),
            LineState::Carried => Some(world.worker.pos - vec2(0.0, 5.0)),
            LineState::Wrapping { .. } | LineState::Fast => Some(BOLLARDS[i]),
        };
        if let Some(end) = end {
            d.line(from, end, pal::ROPE).tag("line", i as u32);
            if matches!(line.state, LineState::OnQuay { .. } | LineState::Thrown { .. }) {
                // The monkey's fist at the end of a heaving line.
                d.circle(end, 1.0, pal::ROPE).tag("line_end", i as u32);
            }
            if line.state == LineState::Fast {
                d.circle(BOLLARDS[i], 3.0, pal::ROPE).tag("line_eye", i as u32);
            }
        }
    }
}

/// The hose from the pump, to the worker's hand or back on its hook.
fn hose(world: &World, d: &mut DrawList) {
    let hook = PUMP + vec2(5.0, -6.0);
    if world.worker.hands == Hands::Nozzle {
        let hand = world.worker.pos + vec2(if world.worker.facing_left { -4.0 } else { 4.0 }, -5.0);
        // The hose sags a little between pump and hand.
        let mid = (hook + hand) * 0.5 + vec2(0.0, 6.0);
        d.line(hook, mid, pal::INK).tag("hose", 0);
        d.line(mid, hand, pal::INK).tag("hose", 0);
        d.sprite("nozzle", hand).tag("nozzle", 0);
        if let Some(boat) = &world.boat
            && boat.filling
        {
            let into = boat.pos + FUEL_POINT;
            d.line(hand, into, pal::IRON_DARK).tag("hose", 1);
        }
    } else {
        d.line(hook, hook + vec2(1.0, 6.0), pal::INK).tag("hose", 0);
    }
}

fn worker(world: &World, d: &mut DrawList) {
    let w = &world.worker;
    let busy = matches!(w.hands, Hands::Line { .. });
    let frame = if w.walked > 0 {
        [1, 2, 1, 0][(w.walked / 8 % 4) as usize]
    } else if busy {
        3
    } else {
        0
    };
    // A shadow under the feet, then the figure.
    d.rect(Rect::new(w.pos.x - 3.0, w.pos.y - 1.0, 7.0, 2.0), pal::INK).blend(Blend::Darker);
    d.sprite("worker", w.pos).frame(frame).flip_x(w.facing_left).tag("worker", 0);
}
