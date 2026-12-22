//! The world as it is drawn: water, quay, yard, the boats, their lines, the
//! waterline the tide leaves on the quay's face, the pump and its hose, the store shed, and the worker. The HUD
//! is drawn after, by `hud`.

use engine::prelude::*;

use crate::boat::{Boat, LineState, Phase};
use crate::layout::{BINS, BOLLARDS, at, FUEL_POINT, FUEL_SPOT, HANDOFF, PUMP, QUAY_BOTTOM, QUAY_EDGE, SHED};
use crate::stores::Item;
use crate::weather::Weather;
use crate::worker::{Hands, Worker};
use crate::{World, deep_scene, gate_scene, quay_scene, seconds, terminal_scene};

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
    pub const HULL: Color = Color::hex(0xd8dee9);
    pub const HULL_LIT: Color = Color::hex(0xf4f6fa);
    pub const RED: Color = Color::hex(0xc94a3a);
    pub const RED_DARK: Color = Color::hex(0x8a2a2a);
    pub const RED_LIT: Color = Color::hex(0xe8735a);
    pub const ROPE: Color = Color::hex(0xd9c28f);
    pub const YELLOW: Color = Color::hex(0xe8c040);
    pub const GREEN: Color = Color::hex(0x4fb35a);
    pub const GREEN_DARK: Color = Color::hex(0x2b6e4a);
    pub const GREEN_LIT: Color = Color::hex(0x9ad66b);
    pub const IRON_DARK: Color = Color::hex(0x3a3f4a);
    pub const IRON: Color = Color::hex(0x5c6370);
    pub const IRON_LIT: Color = Color::hex(0x858d99);
    pub const HULL_DARK: Color = Color::hex(0x9aa3b5);
    pub const BRASS: Color = Color::hex(0xb58a1a);
    pub const VEST: Color = Color::hex(0xf29a2e);
}

/// The width of the canvas, as a float.
const W: f32 = CANVAS_W as f32;

pub fn draw(world: &World, d: &mut DrawList) {
    let cy = world.camera_y();
    d.camera(vec2(world.camera_x(), cy));
    ground(world.frame, world.tide(), d);
    let gate = world.port.gate();
    if gate {
        gate_scene::land(world, d);
    }
    if world.port.yard() {
        crate::shunt_scene::ground(world, d);
    }
    let quay = world.port.quay_open();
    let berth = world.port.terminal_open();
    if quay {
        quay_scene::ground(world, d);
    }
    // The east berth is drawn as the box berth is, from its own view, `DX`
    // further east.
    let east = world.port.east_open().then(|| world.east_view());
    let at_east = |d: &mut DrawList, draw: &dyn Fn(&World, &mut DrawList)| {
        if let Some(view) = &east {
            d.camera(vec2(world.camera_x() - crate::layout::east::DX, cy));
            draw(view, d);
            d.camera(vec2(world.camera_x(), cy));
        }
    };
    if berth {
        terminal_scene::ground(world, d);
        if world.port.panamax() {
            deep_scene::ground(world, d);
            at_east(d, &|v, d| {
                terminal_scene::ground(v, d);
                deep_scene::fixtures(v, d);
                deep_scene::berth_mark(v, d);
            });
            deep_scene::berth_mark(world, d);
        }
        terminal_scene::feeders(world, d);
        if gate {
            gate_scene::bays(world, d);
            at_east(d, &gate_scene::bays);
        }
        terminal_scene::boxes(world, d);
        at_east(d, &|v, d| {
            terminal_scene::feeders(v, d);
            terminal_scene::boxes(v, d);
        });
        terminal_scene::fire(world, d);
        at_east(d, &terminal_scene::fire);
        if gate {
            gate_scene::trucks(world, d);
            at_east(d, &gate_scene::trucks);
            gate_scene::pass(world, d);
            at_east(d, &gate_scene::pass);
            gate_scene::trains(world, d);
            at_east(d, &gate_scene::trains);
        }
        if world.port.yard() || !world.yard.idle() {
            crate::shunt_scene::draw(world, d);
        }
    }
    let ferries = world.port.ferries() || !world.ferries.idle();
    if ferries {
        crate::ferry_scene::ground(world, d);
        crate::ferry_scene::ferry(world, d);
    }
    crate::dusk::draw_masts(world, d);
    if world.port.moorings() || !world.moorings.idle() {
        moorings(world, d);
    }
    let lift = world.tide() * world.tuning.tide.shift;
    for boat in &world.boats {
        boat_and_crew(world, boat, lift, d);
    }
    if quay {
        quay_scene::coasters(world, d);
        quay_scene::breakwater(world.frame, d);
        quay_scene::yard(world, d);
        if world.port.warehouse() {
            quay_scene::warehouse(world, d);
            quay_scene::dock_truck(world, d);
        }
    }
    for (i, at) in BOLLARDS.iter().enumerate() {
        d.sprite("bollard", *at).tag("bollard", i as u32);
    }
    d.sprite("pump", PUMP).tag("pump", 0);
    shed(d);
    crate::training_scene::shed(world, d);
    if world.port.market() {
        market_stall(world, d);
    }
    if let Some(boat) = world.boat() {
        lines(world, boat, lift, d);
        if boat.moored() && boat.needs_fuel() {
            // The spot to stand to fill it, a yellow mark on the planks.
            let mark = Rect::centered(FUEL_SPOT, 6.0, 2.0);
            d.rect(mark, pal::YELLOW).tag("fuel_spot", boat.id);
        }
        if world.port.market() {
            hold(world, boat, lift, d);
        }
        if boat.moored() && !boat.stores_left().is_empty() {
            // Where to hand stores up: a crate mark on the planks.
            d.rect_outline(Rect::centered(HANDOFF, 7.0, 4.0), pal::YELLOW).tag("handoff", boat.id);
        }
    }
    hose(world, d);
    if ferries || !world.ferries.cars.is_empty() {
        crate::ferry_scene::cars(world, d);
    }
    if quay {
        quay_scene::forklifts(world, d);
    }
    if berth {
        terminal_scene::tractor(world, d);
        at_east(d, &terminal_scene::tractor);
    }
    if gate {
        gate_scene::stackers(world, d);
        at_east(d, &gate_scene::stackers);
    }
    if world.port.panamax() {
        deep_scene::tug(world, d);
        at_east(d, &deep_scene::tug);
    }
    if world.port.bunkers() {
        barge(world, d);
    }
    worker(world, d);
    if world.port.moorings() {
        launch_rider(world, d);
    }
    if berth {
        terminal_scene::crane(world, d);
        crane_driver(world, d);
        at_east(d, &|v, d| {
            terminal_scene::crane(v, d);
            crane_driver(v, d);
        });
    }
    if quay {
        quay_scene::load_on_forks(world, d);
    }
    weather(world, d);
    crate::dusk::draw(world, d);
}

/// Streaks over open water, blowing in from the west.
fn streaks(world: &World, view: Rect, d: &mut DrawList) {
    let t = world.frame as f32;
    for k in 0..24u32 {
        let row = (k * 37 % 23) as f32;
        let y = 4.0 + row * 4.0;
        let speed = 0.9 + (k % 5) as f32 * 0.25;
        let span = view.w + 40.0;
        let x = view.x + (k as f32 * 53.0 + t * speed).rem_euclid(span) - 20.0;
        let len = 10.0 + (k % 3) as f32 * 5.0;
        d.line(vec2(x, y), vec2(x + len, y), pal::FOAM.with_alpha(170)).tag("wind", k);
    }
}

/// A storm's squall (M39): the sky darkens as it is called, and while it
/// blows, slanting rain over everything.
fn storm(world: &World, view: Rect, d: &mut DrawList) {
    use crate::storm::Gale;
    let gale = world.gale();
    let dark = match gale {
        Gale::Calm => return,
        Gale::Coming => 50,
        Gale::Blowing => 100,
    };
    d.rect(view, pal::NIGHT.with_alpha(dark)).tag("storm", 0);
    if gale != Gale::Blowing {
        return;
    }
    let t = world.frame as f32;
    for k in 0..70u32 {
        let x0 = (k * 97 % 331) as f32;
        let y0 = (k * 59 % 181) as f32;
        let speed = 3.0 + (k % 4) as f32;
        let x = view.x + (x0 + t * speed * 0.5).rem_euclid(view.w + 20.0) - 10.0;
        let y = view.y + (y0 + t * speed).rem_euclid(view.h + 10.0) - 5.0;
        d.line(vec2(x, y), vec2(x + 2.0, y + 5.0), pal::FOAM.with_alpha(140)).tag("rain", k);
    }
}

/// The day's weather over everything: streaks blowing across the water on a
/// windy day, and fog that leaves only the ground near you clear.
fn weather(world: &World, d: &mut DrawList) {
    let view = Rect::new(world.camera_x(), world.camera_y(), W, crate::layout::SCREEN_H);
    match world.terminal.weather {
        Weather::Clear => {}
        Weather::Wind => streaks(world, view, d),
        Weather::Storm => {
            streaks(world, view, d);
            storm(world, view, d);
        }
        Weather::Fog => fog(world, view, d),
    }
}

/// Steps of the fog's edge round you, out from the clear ground: each a ring
/// `FOG_RING` pixels wide, thicker than the one inside it.
const FOG_STEPS: [f32; 4] = [0.2, 0.45, 0.7, 1.0];
const FOG_RING: f32 = 6.0;

/// Fog: a grey-white veil over the view and banks of it drifting slowly east
/// through the veil, thinning in steps to the ground round you, whose edge
/// stirs as the fog moves.
fn fog(world: &World, view: Rect, d: &mut DrawList) {
    let here = world.focus();
    let t = world.frame as f32 / 60.0;
    let clear = world.tuning.weather.fog_clear - FOG_RING;
    let (left, right) = (view.x, view.right());
    // Each row cut into spans by how thick the fog is: 0 the clear ground,
    // `FOG_STEPS.len()` all of it.
    let mut spans: Vec<(f32, f32, f32, usize)> = Vec::new();
    for i in 0..view.h as u32 {
        let y = view.y + i as f32;
        let dy = (y + 0.5 - here.y).abs();
        // The edge wanders a pixel or three, row by row and as time goes.
        let wobble = 2.0 * engine::trig::sin(y * 0.21 + t * 0.9) + 1.2 * engine::trig::sin(y * 0.07 - t * 0.5);
        let half = |radius: f32| if dy < radius { (radius * radius - dy * dy).sqrt().round() } else { -1.0 };
        let cx = here.x.round();
        // From the outside in: the widest ring first.
        let mut outer = (left, right);
        let mut level = FOG_STEPS.len();
        for ring in (0..FOG_STEPS.len()).rev() {
            let h = half(clear + wobble + FOG_RING * ring as f32);
            if h < 0.0 {
                continue;
            }
            let (a, b) = ((cx - h).max(outer.0), (cx + h).min(outer.1));
            if outer.0 < a {
                spans.push((y, outer.0, a, level));
            }
            if b < outer.1 {
                spans.push((y, b, outer.1, level));
            }
            outer = (a.max(left), b.min(right));
            level = ring;
            if outer.0 >= outer.1 {
                break;
            }
        }
        if level > 0 && outer.0 < outer.1 {
            spans.push((y, outer.0, outer.1, level));
        }
    }
    let veil = |level: usize| pal::HULL.with_alpha((96.0 * FOG_STEPS[level - 1]) as u8);
    for &(y, a, b, level) in &spans {
        d.rect(Rect::new(a, y, b - a, 1.0), veil(level)).tag("fog", level as u32);
    }
    // Banks: two noise fields of the same spans, drawn with the camera set
    // back by how far each has drifted, so their pattern moves east.
    let banks = [(72, 31, 5.0, 3), (36, 57, 9.0, 2)];
    for (k, &(cell, seed, speed, octaves)) in banks.iter().enumerate() {
        let drift = vec2(t * speed, engine::trig::sin(t * 0.13 + k as f32) * 4.0);
        d.camera(vec2(view.x, view.y) - drift);
        for &(y, a, b, level) in &spans {
            let s = FOG_STEPS[level - 1];
            let tint = |alpha: f32| pal::HULL_LIT.with_alpha((alpha * s) as u8);
            let colors = [0.0, 0.0, 0.0, 14.0, 28.0, 42.0, 56.0, 70.0, 84.0, 98.0].map(tint);
            d.noise(Rect::new(a - drift.x, y - drift.y, b - a, 1.0), &colors, cell, seed)
                .octaves(octaves)
                .tag("fog_bank", k as u32);
        }
    }
    d.camera(vec2(view.x, view.y));
}

/// The chandler's shed in the yard and its three bins: ice, rope, provisions.
fn shed(d: &mut DrawList) {
    d.rect(Rect::new(SHED.x + 3.0, SHED.y + 3.0, SHED.w, SHED.h), pal::INK).blend(Blend::Darker);
    d.sprite("shed", vec2(SHED.x, SHED.y)).tag("shed", 0);
    for item in Item::ALL {
        let at = BINS[item.index()] - vec2(0.0, 5.0);
        d.sprite("bin", at).tag("bin", item.index() as u32);
        draw_item(item, at - vec2(0.0, 1.0), d);
    }
}

/// The fish market's stall (M37): a red and white awning over a counter of
/// ice with the day's fish laid out, and a chalk board of crates sold.
fn market_stall(world: &World, d: &mut DrawList) {
    use crate::layout::market::{COUNTER, STALL};
    let s = STALL;
    d.rect(Rect::new(s.x + 3.0, s.y + 3.0, s.w, s.h), pal::INK).blend(Blend::Darker);
    // Back wall and posts.
    d.rect(Rect::new(s.x, s.y + 6.0, s.w, s.h - 6.0), pal::PLANK_DARK).tag("market", 0);
    d.rect(Rect::new(s.x + 1.0, s.y + 6.0, 2.0, s.h - 6.0), pal::IRON).tag("market", 0);
    d.rect(Rect::new(s.x + s.w - 3.0, s.y + 6.0, 2.0, s.h - 6.0), pal::IRON).tag("market", 0);
    // The striped awning.
    for k in 0..7 {
        let colour = if k % 2 == 0 { pal::RED } else { pal::HULL_LIT };
        d.rect(Rect::new(s.x + k as f32 * 6.0, s.y, 6.0, 7.0), colour).tag("market", 0);
        d.rect(Rect::new(s.x + k as f32 * 6.0 + 1.0, s.y + 7.0, 4.0, 1.0), colour).tag("market", 0);
    }
    d.line(vec2(s.x, s.y + 7.0), vec2(s.x + s.w - 1.0, s.y + 7.0), pal::RED_DARK).tag("market", 0);
    // The counter: ice with fish on it, the more sold the fewer left.
    let top = s.y + s.h - 8.0;
    d.rect(Rect::new(s.x + 4.0, top, s.w - 8.0, 6.0), pal::FOAM).tag("market_counter", 0);
    d.rect(Rect::new(s.x + 4.0, top + 6.0, s.w - 8.0, 2.0), pal::IRON_DARK).tag("market_counter", 0);
    let shown = 2 + (world.day.stats.crates.min(4) as usize) * 2;
    for k in 0..shown.min(10) {
        let x = s.x + 6.0 + k as f32 * 3.0;
        let y = top + 1.0 + (k % 2) as f32 * 2.0;
        let colour = if k % 3 == 1 { pal::RED_LIT } else { pal::IRON };
        d.rect(Rect::new(x, y, 3.0, 1.0), colour).tag("market_fish", k as u32);
        d.rect(Rect::new(x + 2.0, y - 1.0, 1.0, 3.0), colour).tag("market_fish", k as u32);
    }
    // Where the porter stands to sell: a yellow mark when they carry fish.
    let carrying = world.workers().iter().any(|w| matches!(w.hands, Hands::Crate { .. }));
    if carrying {
        d.rect_outline(Rect::centered(COUNTER, 8.0, 3.0), pal::YELLOW).tag("market_mark", 0);
    }
}

/// The catch still in a tied-off boat's hold: crates stacked by its hatch,
/// and a yellow mark on the planks where the porter takes them.
fn hold(world: &World, boat: &Boat, lift: f32, d: &mut DrawList) {
    use crate::layout::market::HATCH;
    let left = crate::market::left(boat);
    if left == 0 || !boat.moored() {
        return;
    }
    let deck = vec2(HATCH.x - 4.0, HATCH.y - 15.0 - lift);
    for k in 0..left.min(4) {
        fish_crate(deck + vec2((k % 2) as f32 * 7.0, -((k / 2) as f32) * 4.0), d);
    }
    if boat.moored() && !world.workers().iter().any(|w| matches!(w.hands, Hands::Crate { .. }) && w.pos.distance(HATCH) < 4.0) {
        d.rect_outline(Rect::centered(HATCH, 7.0, 3.0), pal::YELLOW).tag("hatch", boat.id);
    }
}

/// A crate of fish on ice, as it sits in a hold or in a porter's arms.
pub fn fish_crate(at: Vec2, d: &mut DrawList) {
    d.rect(Rect::new(at.x - 3.0, at.y, 7.0, 4.0), pal::PLANK_LIT).tag("fish_crate", 0);
    d.rect(Rect::new(at.x - 2.0, at.y, 5.0, 1.0), pal::FOAM).tag("fish_crate", 0);
    d.rect(Rect::new(at.x - 1.0, at.y - 1.0, 3.0, 1.0), pal::IRON_LIT).tag("fish_crate", 0);
    d.line(vec2(at.x - 3.0, at.y + 3.0), vec2(at.x + 3.0, at.y + 3.0), pal::PLANK_DARK).tag("fish_crate", 0);
}

/// One of the stores, as it sits in a bin or in the worker's arms.
pub fn draw_item(item: Item, at: Vec2, d: &mut DrawList) {
    let sprite = match item {
        Item::Ice => "ice",
        Item::Rope => "rope",
        Item::Provisions => "provisions",
    };
    d.sprite(sprite, at).tag("item", item.index() as u32);
}

/// A number from a cell of the world, the same on every frame: which frame a
/// tile shows, where a rock sits.
pub fn hash(a: u32, b: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ 0x2545_F491;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^ (h >> 15)
}

/// Open water from `x0` to `x1` above `bottom`: broad patches of deep and
/// open water, the swell rolling in toward the quay in long low crests that
/// rise and fade as they go, a little chop drifting before the wind, and the
/// odd glint of the sky. The patches are one field across the whole port, so
/// its stretches of water meet without a seam; `seed` places the rest.
pub fn water(frame: u64, x0: f32, x1: f32, bottom: f32, seed: u32, d: &mut DrawList) {
    let w = x1 - x0;
    d.noise(Rect::new(x0, 0.0, w, bottom), &[pal::DEEP, pal::DEEP, pal::WATER, pal::WATER], 56, 5).octaves(3);
    // The swell: rows of crests, each sliding a few pixels shoreward over its
    // life, growing from nothing to its full length and fading back.
    let life = 420u64;
    let mut y0 = 8.0;
    let mut row = 0u32;
    while y0 < bottom - 8.0 {
        let mut x = x0 - 30.0 + (hash(row, seed) % 40) as f32;
        let mut k = 0u32;
        while x < x1 + 30.0 {
            let h = hash(k * 31 + row, seed ^ 0x5bd1);
            let t = ((frame + u64::from(h) % life) % life) as f32 / life as f32;
            let swell = 1.0 - (2.0 * t - 1.0).abs();
            let full = 5.0 + (h >> 9) as f32 % 12.0;
            let len = (full * swell).round();
            if len >= 2.0 {
                let y = (y0 + t * 6.0 + (h >> 5) as f32 % 3.0).round();
                // The crest drifts with the wind a little as it comes in.
                let cx = (x - t * 10.0).round();
                let left = cx - (len / 2.0).floor();
                let right = left + len - 1.0;
                // A wavelet: its crest arched, its ends dropping a pixel, the
                // shadow of its back side under it.
                d.line(vec2(left + 1.0, y + 1.0), vec2(right - 1.0, y + 1.0), pal::DEEP).tag("swell", row);
                d.line(vec2(left + 1.0, y), vec2(right - 1.0, y), pal::SHALLOW).tag("swell", row);
                d.rect(Rect::new(left, y + 1.0, 1.0, 1.0), pal::SHALLOW).tag("swell", row);
                d.rect(Rect::new(right, y + 1.0, 1.0, 1.0), pal::SHALLOW).tag("swell", row);
                // Its lit top at its tallest, toward the light.
                if swell > 0.55 && len >= 5.0 {
                    let lit = (len / 3.0).floor().max(1.0);
                    d.line(vec2(left + 1.0, y), vec2(left + lit, y), pal::FOAM).tag("swell", row);
                }
            }
            x += 22.0 + (h >> 13) as f32 % 26.0;
            k += 1;
        }
        y0 += 9.0 + (hash(row, seed ^ 0x77) % 4) as f32;
        row += 1;
    }
    // A little chop, drifting slowly left.
    let count = (w / 40.0) as u32;
    for i in 0..count {
        let k = hash(i, seed);
        let row = 6.0 + (k % (bottom as u32 - 12).max(1)) as f32;
        let speed = 2 + u64::from(k >> 8) % 3;
        let span = w as u64 + 40;
        let x = x0 + ((u64::from(k >> 4) + span * 4 - (frame * speed / 12) % span) % span) as f32 - 20.0;
        let look = ((frame / 12 + u64::from(k >> 12)) % 4) as u32;
        d.sprite("ripple", vec2(x, row)).frame(look);
    }
    // Glints of the sky, each a pixel or a cross that flashes for a moment.
    for i in 0..(w / 18.0) as u32 {
        let k = hash(i, seed ^ 0x2c3d);
        let beat = (frame / 5 + u64::from(k >> 16)) % 48;
        if beat < 3 {
            let at = vec2(x0 + (k % w as u32) as f32, 4.0 + ((k >> 8) % (bottom as u32 - 8).max(1)) as f32);
            d.rect(Rect::new(at.x, at.y, 1.0, 1.0), pal::HULL_LIT).tag("glint", i);
            if beat == 1 {
                d.rect(Rect::new(at.x - 1.0, at.y, 3.0, 1.0), pal::FOAM).tag("glint", i);
                d.rect(Rect::new(at.x, at.y, 1.0, 1.0), pal::HULL_LIT).tag("glint", i);
            }
        }
    }
}

/// The yard's paving from `x0` to `x1`, from `top` to the bottom of the canvas.
pub fn paving(x0: f32, x1: f32, top: f32, d: &mut DrawList) {
    paving_to(x0, x1, top, crate::layout::LAND_H, d);
}

/// Paving from `top` down to `bottom`.
pub fn paving_to(x0: f32, x1: f32, top: f32, bottom: f32, d: &mut DrawList) {
    let mut row = 0u32;
    let mut y = top;
    while y < bottom {
        // Every other row sits half a slab along, as laid.
        let mut x = x0 - if row % 2 == 1 { 16.0 } else { 0.0 };
        while x < x1 {
            let k = hash(x as u32 / 16, y as u32) % 20;
            let frame = match k {
                0..=10 => k % 2,
                11..=13 => 2,
                14..=16 => 3,
                17 => 4,
                _ => 5,
            };
            d.sprite("slab", vec2(x, y)).frame(frame);
            x += 32.0;
        }
        y += 16.0;
        row += 1;
    }
}

/// A row of tiles along the quay's edge, each frame picked by its place.
pub fn edge_tiles(sprite: &'static str, frames: u32, x0: f32, x1: f32, step: f32, d: &mut DrawList) {
    let mut x = x0;
    while x < x1 {
        let frame = hash(x as u32, 7) % frames;
        d.sprite(sprite, vec2(x, QUAY_EDGE)).frame(frame);
        x += step;
    }
}

/// Tyres hung along the quay's edge as fenders, every 40 pixels from `x0`.
pub fn fenders(x0: f32, x1: f32, d: &mut DrawList) {
    let mut x = x0;
    while x < x1 {
        d.sprite("fender", vec2(x, QUAY_EDGE - 1.0));
        x += 40.0;
    }
}

/// How many pixels of the quay's face stand clear of the water at `tide`
/// (-1 low water, 1 high): none at high water, four at low.
pub fn face_bared(tide: f32) -> f32 {
    ((1.0 - tide.clamp(-1.0, 1.0)) * 2.0).round()
}

/// The edge of the water against a quay, where the tide shows: the wet face
/// it has bared, dark stone and weed, then the water's edge in the face's
/// shadow and a line of lapping foam that comes and goes, all as high as the
/// water stands.
pub fn lapping(frame: u64, tide: f32, x0: f32, x1: f32, d: &mut DrawList) {
    let bared = face_bared(tide);
    let edge = QUAY_EDGE - bared;
    if bared > 0.0 {
        d.rect(Rect::new(x0, edge, x1 - x0, bared), pal::IRON_DARK).tag("wet_face", 0);
        // Weed hanging on the stone, thickest at the foot of what is bared.
        let mut x = x0;
        let mut k = 0u32;
        while x < x1 {
            let h = hash(k, 5);
            let len = 1.0 + (h % 3) as f32;
            let w = 1.0 + ((h >> 4) % 3) as f32;
            let top = (QUAY_EDGE - len).max(edge);
            d.rect(Rect::new(x, top, w, QUAY_EDGE - top), pal::GREEN_DARK).tag("wet_face", 1);
            x += 2.0 + ((h >> 8) % 4) as f32;
            k += 1;
        }
    }
    d.rect(Rect::new(x0, edge - 3.0, x1 - x0, 3.0), pal::INK).blend(Blend::Darker);
    let mut x = x0;
    let mut k = 0u32;
    while x < x1 {
        let on = (frame / 20 + u64::from(hash(k, 3) % 5)).is_multiple_of(3);
        if on {
            d.line(vec2(x, edge - 1.0), vec2(x + 3.0 + (hash(k, 4) % 4) as f32, edge - 1.0), pal::SHALLOW);
        }
        x += 9.0;
        k += 1;
    }
}

/// Water above the quay's edge, the planks of the quay, the yard below, and
/// the odds and ends about it.
fn ground(frame: u64, tide: f32, d: &mut DrawList) {
    // From the west strip, where the training shed stands, to the pier's end.
    let x0 = crate::layout::WEST;
    water(frame, x0, W, QUAY_EDGE, 7, d);
    lapping(frame, tide, x0, W, d);
    edge_tiles("deck", 4, x0, W, 32.0, d);
    fenders(x0 + 14.0, W, d);

    // The yard, paved, and a yellow safety line along the quay.
    paving(x0, W, QUAY_BOTTOM, d);
    d.rect(Rect::new(x0, QUAY_BOTTOM, W - x0, 1.0), pal::NIGHT);
    let mut x = x0;
    while x < W {
        d.rect(Rect::new(x, QUAY_BOTTOM + 4.0, 6.0, 1.0), pal::YELLOW);
        x += 10.0;
    }
    // Things about the yard: nets drying, drums, a crate, a lifebuoy and lamps.
    for (sprite, frame, at) in [
        ("nets", 0, at(20.0, 168.0)),
        ("drum", 0, at(10.0, 152.0)),
        ("drum", 1, at(18.0, 154.0)),
        ("crate", 0, at(306.0, 166.0)),
        ("lifebuoy", 0, at(309.0, 141.0)),
        ("lamp", 0, at(102.0, 127.0)),
        ("lamp", 0, at(218.0, 127.0)),
    ] {
        d.rect(Rect::new(at.x - 3.0, at.y - 1.0, 8.0, 2.0), pal::INK).blend(Blend::Darker);
        d.sprite(sprite, at).frame(frame);
    }
}

fn boat_and_crew(world: &World, boat: &Boat, lift: f32, d: &mut DrawList) {
    let frame = world.frame;
    // At the berth the boat rides the tide; at anchor it swings a little.
    let pos = match boat.phase {
        Phase::AtBerth => boat.pos - vec2(0.0, lift),
        Phase::Waiting => boat.pos + vec2(0.0, ((frame / 40 + u64::from(boat.id)) % 2) as f32),
        _ => boat.pos,
    };
    // The hull turned the way its bow points (the sprite's bow is to the
    // left), at its nearest turned copy; its shadow on the water, then it.
    let turn = terminal_scene::shown(engine::trig::atan2(-boat.dir.y, -boat.dir.x));
    d.sprite("boat", pos + vec2(2.0, 2.0)).rotate(turn).blend(Blend::Darker);
    d.sprite("boat", pos).rotate(turn).tag("boat", boat.id);
    let (sin, cos) = engine::trig::sin_cos(turn);
    // Along the hull toward the bow, and across it.
    let ahead = vec2(-cos, -sin);
    let across = vec2(-sin, cos);
    if boat.phase == Phase::Waiting {
        // The anchor chain off the bow, and a mark when its patience runs short.
        let bow = pos + ahead * 28.0;
        d.line(bow, bow + ahead * 6.0 + across * 4.0, pal::IRON_DARK).tag("anchor", boat.id);
        let patience = seconds(world.tuning.day.patience);
        if boat.waited * 3 > patience * 2 && (frame / 15).is_multiple_of(2) {
            d.text(pos + vec2(-3.0, -20.0), "!", pal::YELLOW).tag("impatient", boat.id);
        }
        return;
    }
    let boat_pos = pos;
    if boat.phase != Phase::AtBerth {
        // A wake fanning out behind the stern.
        let stern = boat_pos - ahead * 29.0;
        let wiggle = (frame / 6 % 2) as f32;
        for side in [-1.0, 1.0] {
            let from = stern + across * (side * (4.0 + wiggle));
            d.line(from - ahead * 2.0, from - ahead * 10.0 + across * (side * 2.0), pal::FOAM);
        }
    }
    if boat.phase == Phase::AtBerth && boat.moored() && !boat.stores_left().is_empty() {
        // A deckhand at the rail, waiting for the stores.
        d.sprite("crew", HANDOFF - vec2(0.0, 12.0) - vec2(0.0, lift)).tag("crew", 2);
    }
    for (i, line) in boat.lines.iter().enumerate() {
        let at = boat_pos + crate::layout::LINE_FROM[i] - vec2(0.0, 2.0);
        let throwing = matches!(line.state, LineState::Thrown { .. });
        let waiting = line.state == LineState::Aboard && boat.phase == Phase::AtBerth;
        if waiting || throwing {
            d.sprite("crew", at).frame(u32::from(throwing)).tag("crew", i as u32);
        }
    }
}

/// Each line from where it leaves the boat to wherever its end is.
fn lines(world: &World, boat: &Boat, lift: f32, d: &mut DrawList) {
    let total = crate::seconds(world.tuning.lines.throw_seconds).max(2) as f32;
    for (i, line) in boat.lines.iter().enumerate() {
        let from = boat.line_origin(i) - vec2(0.0, lift);
        let end = match line.state {
            LineState::Aboard | LineState::Released => None,
            LineState::Thrown { to, left } => {
                // Along an arc from the deck to where it lands.
                let t = 1.0 - left as f32 / total;
                let lift = 4.0 * t * (1.0 - t) * 16.0;
                Some(from + (to - from) * t - vec2(0.0, lift))
            }
            LineState::OnQuay { at } => Some(at),
            LineState::Carried => world
                .workers()
                .into_iter()
                .find(|w| w.hands == Hands::Line { line: i })
                .map(|w| w.pos - vec2(0.0, 5.0)),
            LineState::Wrapping { .. } | LineState::Fast => Some(BOLLARDS[i]),
        };
        if let Some(end) = end {
            // A line the tide has pulled taut shows red, and flickers as it strains.
            let taut = crate::mooring::taut(boat, i);
            let color = if taut && (world.frame / 8).is_multiple_of(2) { pal::RED } else { pal::ROPE };
            d.line(from, end, color).tag("line", i as u32);
            if matches!(line.state, LineState::OnQuay { .. } | LineState::Thrown { .. }) {
                // The monkey's fist at the end of a heaving line.
                d.circle(end, 1.0, pal::ROPE).tag("line_end", i as u32);
            }
            if line.state == LineState::Fast {
                d.circle(BOLLARDS[i], 3.0, pal::ROPE).tag("line_eye", i as u32);
            }
            if line.state == LineState::Fast && line.doubled {
                // The second line of a doubled-up pair, a little apart.
                let off = if i == 0 { vec2(3.0, 0.0) } else { vec2(-3.0, 0.0) };
                d.line(from + off, BOLLARDS[i] + vec2(0.0, 1.0), pal::YELLOW).tag("doubled", i as u32);
            } else if line.state == LineState::Fast && world.gale().near() {
                // A line still to double: its bollard marked.
                d.rect_outline(Rect::centered(BOLLARDS[i] + vec2(0.0, 6.0), 9.0, 3.0), pal::YELLOW).tag("to_double", i as u32);
            }
        }
    }
}

/// The hose from the pump, to the worker's hand or back on its hook.
fn hose(world: &World, d: &mut DrawList) {
    let hook = PUMP + vec2(5.0, -6.0);
    if let Some(w) = world.nozzle_holder() {
        let hand = w.pos + vec2(if w.facing_left { -4.0 } else { 4.0 }, -5.0);
        // The hose sags a little between pump and hand.
        let mid = (hook + hand) * 0.5 + vec2(0.0, 6.0);
        d.line(hook, mid, pal::INK).tag("hose", 0);
        d.line(mid, hand, pal::INK).tag("hose", 0);
        d.sprite("nozzle", hand).tag("nozzle", 0);
        if let Some(boat) = world.boat()
            && boat.filling
        {
            let into = boat.pos + FUEL_POINT - vec2(0.0, world.tide() * world.tuning.tide.shift);
            d.line(hand, into, pal::IRON_DARK).tag("hose", 1);
        }
    } else {
        d.line(hook, hook + vec2(1.0, 6.0), pal::INK).tag("hose", 0);
    }
}

fn worker(world: &World, d: &mut DrawList) {
    for (k, hire) in world.hires.iter().enumerate() {
        let (_, spot) = crate::idle::wait_at(&hire.hand, k, world.frame, world.walk());
        figure(&hire.worker, "hire", "hire", k as u32, spot, d);
    }
    figure(&world.worker, "worker", "worker", 0, None, d);
}

/// Whoever drives the crane, in its cab, drawn over the crane.
fn crane_driver(world: &World, d: &mut DrawList) {
    let at = terminal_scene::cab(world);
    for (k, hire) in world.hires.iter().enumerate() {
        if hire.worker.hands == Hands::Crane && !hire.worker.east {
            d.sprite("hire", at).frame(0).tag("hire", k as u32);
        }
    }
    if world.worker.hands == Hands::Crane && !world.worker.east {
        d.sprite("worker", at).frame(0).tag("worker", 0);
    }
}

/// A worker on the pier: you in a yellow hard hat, a hire in white and red.
/// On the forklift they sit in its cab. Idle, they lean or sit at `spot` if
/// they are on it, and otherwise pass the time where they stand.
fn figure(w: &Worker, sprite: &'static str, tag: &'static str, id: u32, spot: Option<crate::idle::Spot>, d: &mut DrawList) {
    if matches!(w.hands, Hands::Crane | Hands::Car { .. } | Hands::Shunter) {
        return;
    }
    if w.hands == Hands::Stacker {
        let back = if w.facing_left { 5.0 } else { -5.0 };
        d.sprite(sprite, w.pos + vec2(back, -10.0)).frame(0).flip_x(w.facing_left).tag(tag, id);
        return;
    }
    if w.hands == Hands::Launch {
        d.sprite(sprite, w.pos + vec2(2.0, 1.0)).frame(0).flip_x(w.facing_left).tag(tag, id);
        return;
    }
    if matches!(w.hands, Hands::Forklift | Hands::Tractor | Hands::Tug | Hands::Barge) {
        d.sprite(sprite, w.pos - vec2(0.0, 6.0)).frame(0).flip_x(w.facing_left).tag(tag, id);
        return;
    }
    let busy = matches!(w.hands, Hands::Line { .. } | Hands::Item { .. } | Hands::Crate { .. });
    let frame = if w.walked > 0 {
        [1, 2, 1, 0][(w.walked / 8 % 4) as usize]
    } else if busy {
        3
    } else {
        0
    };
    // Idle: the routine's frame, facing and place.
    let seed = if tag == "hire" { id + 1 } else { 0 };
    let look = crate::idle::look(w, seed, spot).unwrap_or(crate::idle::Look { frame, left: w.facing_left, at: w.pos });
    // A shadow under the feet, then the figure.
    d.rect(Rect::new(look.at.x - 3.0, look.at.y - 1.0, 7.0, 2.0), pal::INK).blend(Blend::Darker);
    d.sprite(sprite, look.at).frame(look.frame).flip_x(look.left).tag(tag, id);
    if let Hands::Item { item } = w.hands {
        draw_item(item, w.pos - vec2(0.0, 14.0), d);
    }
    if let Hands::Crate { .. } = w.hands {
        fish_crate(w.pos - vec2(0.0, 15.0), d);
    }
    if w.hands == Hands::Extinguisher {
        let side = if w.facing_left { -6.0 } else { 3.0 };
        let at = w.pos + vec2(side, -9.0);
        d.rect(Rect::new(at.x, at.y, 3.0, 6.0), pal::RED).tag("extinguisher", id);
        d.rect(Rect::new(at.x, at.y - 1.0, 3.0, 1.0), pal::INK).tag("extinguisher", id);
    }
}

/// The bunker barge (M30): its stair at the small quay's east end, a yellow
/// flag off each ship that wants fuel, the barge with its wake, the hose to
/// the ship it is pumping and a bar of how far along that is.
pub fn barge(world: &World, d: &mut DrawList) {
    use crate::bunker::{self, Bunker, HOME, STAIR};
    let edge = crate::layout::QUAY_EDGE;
    for k in 0..3 {
        let y = edge + 1.0 + k as f32 * 2.0;
        d.line(vec2(STAIR.x - 4.0, y), vec2(STAIR.x + 4.0, y), pal::IRON_DARK).tag("barge_stair", 0);
    }
    // Its mooring: a fuel post on the quay with a yellow band.
    let post = vec2(HOME.x + 14.0, edge + 3.0);
    d.rect(Rect::new(post.x - 1.0, post.y - 7.0, 3.0, 8.0), pal::IRON).tag("barge_post", 0);
    d.rect(Rect::new(post.x - 1.0, post.y - 5.0, 3.0, 2.0), pal::YELLOW).tag("barge_post", 0);
    for (east, t) in [(false, &world.terminal), (true, &world.east)] {
        let dx = if east { crate::layout::east::DX } else { 0.0 };
        for ship in t.feeders.iter().filter(|s| s.bunker == Bunker::Wants) {
            // A pennant on a short staff off the manifold, waving.
            let at = bunker::point(ship, dx) + vec2(0.0, bunker::HALF.y);
            let wave = (world.frame / 12 % 2) as f32;
            d.rect(Rect::new(at.x, at.y - 8.0, 1.0, 7.0), pal::IRON_DARK).tag("bunker_flag", ship.id);
            d.rect(Rect::new(at.x + 1.0, at.y - 8.0 + wave, 4.0, 3.0), pal::YELLOW).tag("bunker_flag", ship.id);
        }
    }
    let b = &world.barge;
    let f = if b.facing_left { -1.0 } else { 1.0 };
    d.sprite("barge", b.pos + vec2(1.0, 2.0)).flip_x(b.facing_left).blend(Blend::Darker);
    d.sprite("barge", b.pos).flip_x(b.facing_left).tag("barge", 0);
    if b.speed() > 2.0 {
        let wiggle = (world.frame / 6 % 2) as f32;
        let stern = b.pos + vec2(-11.0 * f, 0.0);
        d.line(stern, stern + vec2(-5.0 * f, -2.0 - wiggle), pal::FOAM);
        d.line(stern, stern + vec2(-5.0 * f, 2.0 + wiggle), pal::FOAM);
    }
    if !b.full {
        // Empty: the tanks show dark until it fills again.
        d.rect(Rect::new(b.pos.x - 4.0, b.pos.y - 1.0, 8.0, 2.0), pal::INK).tag("barge_empty", 0);
    }
    if b.pumped > 0 {
        let reel = b.pos + vec2(7.0 * f, -1.0);
        d.line(reel, vec2(reel.x, b.pos.y + bunker::HALF.y + 3.0), pal::INK).tag("barge_hose", 0);
        let p = b.progress(&world.tuning).clamp(0.0, 1.0);
        let bar = Rect::new(b.pos.x - 10.0, b.pos.y - 10.0, 20.0, 2.0);
        d.rect(bar, pal::INK).tag("barge_bar", 0);
        d.rect(Rect::new(bar.x, bar.y, (bar.w * p).round(), bar.h), pal::YELLOW).tag("barge_bar", 0);
    }
}

/// The yacht moorings (M40): three red buoys west of the berth, the yachts
/// on them with their owners in the cockpit, the stair down from the pier
/// with anyone waiting at its head, and the launch. A yellow ring marks
/// where the launch should go next: the rider's stop, else the nearest
/// pick-up.
fn moorings(world: &World, d: &mut DrawList) {
    use crate::launch::{Owner, Phase};
    use crate::layout::launch::{BUOYS, STAIR};
    let m = &world.moorings;
    let bob = (world.frame / 20 % 2) as f32;
    for (k, at) in BUOYS.iter().enumerate() {
        if m.yachts.iter().any(|y| y.buoy == k && y.phase == Phase::Moored) {
            continue;
        }
        d.circle(*at + vec2(0.0, bob), 2.0, pal::RED).tag("buoy", k as u32);
        d.rect(Rect::new(at.x, at.y - 2.0 + bob, 1.0, 1.0), pal::RED_LIT).tag("buoy", k as u32);
    }
    // The stair: three treads down the pier's face, a post either side.
    for k in 0..3 {
        let y = STAIR.y - 12.0 + k as f32 * 3.0;
        d.line(vec2(STAIR.x - 4.0, y), vec2(STAIR.x + 4.0, y), pal::PLANK_LIT).tag("launch_stair", 0);
    }
    for dx in [-5.0, 5.0] {
        d.rect(Rect::new(STAIR.x + dx, STAIR.y - 13.0, 1.0, 9.0), pal::PLANK_DARK).tag("launch_stair", 0);
    }
    let paints = [pal::RED, pal::GREEN, pal::YELLOW, pal::DEEP];
    for y in &m.yachts {
        let p = y.pos;
        // A white hull, bow to the north, with a stripe in the owner's paint.
        let paint = paints[y.paint as usize % 4];
        d.rect(Rect::new(p.x - 4.0, p.y - 9.0, 10.0, 20.0), pal::INK).blend(Blend::Darker);
        d.rect(Rect::new(p.x - 4.0, p.y - 9.0, 9.0, 18.0), pal::HULL_LIT).tag("yacht", y.id);
        d.rect(Rect::new(p.x - 3.0, p.y - 12.0, 7.0, 3.0), pal::HULL_LIT).tag("yacht", y.id);
        d.rect(Rect::new(p.x - 2.0, p.y - 14.0, 5.0, 2.0), pal::HULL_LIT).tag("yacht", y.id);
        d.rect(Rect::new(p.x - 1.0, p.y - 15.0, 3.0, 1.0), pal::HULL_LIT).tag("yacht", y.id);
        // The rubbing strake in the owner's paint, the deck and cabin top.
        d.rect(Rect::new(p.x - 4.0, p.y - 9.0, 1.0, 18.0), paint).tag("yacht", y.id);
        d.rect(Rect::new(p.x + 4.0, p.y - 9.0, 1.0, 18.0), paint).tag("yacht", y.id);
        d.rect(Rect::new(p.x - 2.0, p.y - 6.0, 5.0, 7.0), pal::FOAM).tag("yacht", y.id);
        d.rect(Rect::new(p.x - 2.0, p.y + 2.0, 5.0, 5.0), pal::PLANK).tag("yacht", y.id);
        // The mast and the furled sail along the boom, seen from above.
        d.line(p + vec2(0.0, -7.0), p + vec2(0.0, 4.0), pal::IRON_LIT).tag("yacht", y.id);
        d.circle(p + vec2(0.0, -7.0), 1.0, pal::IRON_DARK).tag("yacht", y.id);
        if y.phase == Phase::Moored {
            d.line(p + vec2(0.0, -15.0), p + vec2(0.0, -18.0), pal::ROPE).tag("yacht", y.id);
            d.circle(p + vec2(0.0, -20.0 + bob), 2.0, pal::RED).tag("buoy", y.buoy as u32);
        }
        match y.owner {
            Owner::Aboard | Owner::Home => {
                d.rect(Rect::new(p.x - 1.0, p.y + 3.0, 3.0, 3.0), paint).tag("owner", y.id);
                d.rect(Rect::new(p.x - 1.0, p.y + 2.0, 3.0, 1.0), pal::HULL_DARK).tag("owner", y.id);
            }
            Owner::Waiting => {
                let at = STAIR + vec2(-10.0 + 4.0 * (y.buoy as f32), 6.0);
                d.rect(Rect::new(at.x - 3.0, at.y - 1.0, 7.0, 2.0), pal::INK).blend(Blend::Darker);
                d.rect(Rect::new(at.x - 1.0, at.y - 7.0, 3.0, 6.0), paints[y.paint as usize % 4]).tag("owner", y.id);
                d.rect(Rect::new(at.x - 1.0, at.y - 9.0, 3.0, 2.0), pal::HULL_LIT).tag("owner", y.id);
            }
            _ => {}
        }
    }
    let l = &m.launch;
    let f = if l.facing_left { -1.0 } else { 1.0 };
    // A small varnished boat with a red canopy, its bow the way it faces.
    d.rect(Rect::new(l.pos.x - 6.0, l.pos.y - 1.0, 13.0, 6.0), pal::INK).blend(Blend::Darker);
    d.rect(Rect::new(l.pos.x - 6.0, l.pos.y - 3.0, 12.0, 6.0), pal::PLANK).tag("launch", 0);
    d.rect(Rect::new(l.pos.x + 6.0 * f - if f < 0.0 { 0.0 } else { 1.0 }, l.pos.y - 2.0, 2.0, 4.0), pal::PLANK).tag("launch", 0);
    d.rect(Rect::new(l.pos.x - 6.0, l.pos.y - 3.0, 12.0, 1.0), pal::PLANK_LIT).tag("launch", 0);
    d.rect(Rect::new(l.pos.x - 2.0 - 2.0 * f, l.pos.y - 2.0, 5.0, 4.0), pal::RED).tag("launch", 0);
    if l.speed() > 2.0 {
        let wiggle = (world.frame / 6 % 2) as f32;
        let stern = l.pos + vec2(-7.0 * f, 0.0);
        d.line(stern, stern + vec2(-4.0 * f, -2.0 - wiggle), pal::FOAM);
        d.line(stern, stern + vec2(-4.0 * f, 2.0 + wiggle), pal::FOAM);
    }
    let on = world.workers().iter().any(|w| w.hands == Hands::Launch);
    if on {
        let target = m.destination().or_else(|| {
            m.waiting().into_iter().min_by(|a, b| a.distance(l.pos).total_cmp(&b.distance(l.pos)))
        });
        if let Some(t) = target {
            let grow = (world.frame / 15 % 2) as f32 * 2.0;
            d.rect_outline(Rect::centered(t, 14.0 + grow, 8.0 + grow), pal::YELLOW).tag("launch_mark", 0);
        }
    }
}

/// Whoever rides the launch, sitting in its stern, drawn over the boatman.
fn launch_rider(world: &World, d: &mut DrawList) {
    let m = &world.moorings;
    let l = &m.launch;
    // The launch's near gunwale, over the boatman's legs.
    d.rect(Rect::new(l.pos.x - 6.0, l.pos.y + 1.0, 12.0, 2.0), pal::PLANK_DARK).tag("launch", 0);
    let Some(id) = l.rider else { return };
    let paints = [pal::RED, pal::GREEN, pal::YELLOW, pal::DEEP];
    let paint = m.yacht(id).map_or(pal::RED, |y| paints[y.paint as usize % 4]);
    let f = if m.launch.facing_left { -1.0 } else { 1.0 };
    let at = m.launch.pos + vec2(-4.0 * f, -2.0);
    d.rect(Rect::new(at.x - 1.0, at.y - 4.0, 3.0, 4.0), paint).tag("rider", id);
    d.rect(Rect::new(at.x - 1.0, at.y - 6.0, 3.0, 2.0), pal::HULL_LIT).tag("rider", id);
}
