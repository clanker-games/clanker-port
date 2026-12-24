//! The world as it is drawn: water, quay, yard, the boats, their lines, the
//! waterline the tide leaves on the quay's face, the pump and its hose, the store shed, and the worker. The HUD
//! is drawn after, by `hud`.

use engine::prelude::*;

use crate::boat::{Boat, LineState, Phase};
use crate::layout::{BINS, BOLLARDS, at, FUEL_POINT, FUEL_SPOT, HANDOFF, PUMP, QUAY_BOTTOM, QUAY_EDGE, SHED};
use crate::stores::Item;
use crate::weather::Weather;
use crate::worker::{Hands, Worker};
use crate::{World, deep_scene, gate_scene, life, quay_scene, seconds, terminal_scene};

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
    life::fish(world, d);
    let ferries = world.port.ferries() || !world.ferries.idle();
    if ferries {
        crate::ferry_scene::ground(world, d);
        crate::ferry_scene::ferry(world, d);
    }
    puddles(world, d);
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
    life::gulls(world, d);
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
    life::litter(world, d);
    life::wheeling(world, d);
    life::clouds(world, d);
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
    life::rain_splashes(world, d);
    let flash = life::lightning(world);
    if flash > 0.0 {
        d.rect(view, pal::HULL_LIT.with_alpha((70.0 * flash) as u8)).blend(Blend::Add).tag("lightning", 0);
    }
    let t = world.frame as f32;
    // The far rain first, thin and slow, then the near.
    for k in 0..60u32 {
        let (x0, y0) = ((k * 71 % 337) as f32, (k * 43 % 187) as f32);
        let speed = 2.2 + (k % 3) as f32 * 0.4;
        let x = view.x + (x0 + t * speed * 0.5).rem_euclid(view.w + 20.0) - 10.0;
        let y = view.y + (y0 + t * speed).rem_euclid(view.h + 10.0) - 5.0;
        d.line(vec2(x, y), vec2(x + 1.0, y + 2.0), pal::SHALLOW).tag("rain", 100 + k);
    }
    for k in 0..70u32 {
        let x0 = (k * 97 % 331) as f32;
        let y0 = (k * 59 % 181) as f32;
        let speed = 3.0 + (k % 4) as f32;
        let x = view.x + (x0 + t * speed * 0.5).rem_euclid(view.w + 20.0) - 10.0;
        let y = view.y + (y0 + t * speed).rem_euclid(view.h + 10.0) - 5.0;
        d.line(vec2(x, y), vec2(x + 3.0, y + 7.0), pal::FOAM.with_alpha(150)).tag("rain", k);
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
    // The stall, its awning stirring in the wind.
    let slow = (26.0 / life::wind(world).max(0.3)) as u64;
    d.sprite("market", vec2(s.x, s.y)).frame([0, 1, 2, 1][(world.frame / slow.max(8) % 4) as usize]).tag("market", 0);
    // The counter: ice with fish on it, the more sold the fewer left.
    let top = s.y + 15.5;
    let shown = 2 + (world.day.stats.crates.min(4) as usize) * 2;
    for k in 0..shown.min(10) {
        // A fish on the ice: its body, its lit back, its tail and its eye.
        let x = s.x + 3.0 + k as f32 * 3.7;
        let y = (top + 1.0 + (k % 2) as f32 * 2.0).round();
        let (colour, lit) = if k % 3 == 1 { (pal::RED, pal::RED_LIT) } else { (pal::IRON, pal::IRON_LIT) };
        d.rect(Rect::new(x, y, 4.0, 1.0), lit).tag("market_fish", k as u32);
        d.rect(Rect::new(x, y + 1.0, 3.0, 1.0), colour).tag("market_fish", k as u32);
        d.rect(Rect::new(x + 4.0, y - 1.0, 1.0, 1.0), colour).tag("market_fish", k as u32);
        d.rect(Rect::new(x + 4.0, y + 1.0, 1.0, 1.0), colour).tag("market_fish", k as u32);
        d.rect(Rect::new(x, y, 1.0, 1.0), pal::INK).tag("market_fish", k as u32);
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

/// Where the concrete's joints run: every this many pixels across, and down
/// from the quay's yard edge.
const BAY: Vec2 = vec2(64.0, 32.0);

/// Paving from `top` down to `bottom`: concrete cast in broad bays, its
/// surface in seamless tiles, the joints between the bays ruled over them.
pub fn paving_to(x0: f32, x1: f32, top: f32, bottom: f32, d: &mut DrawList) {
    let mut y = top;
    while y < bottom {
        let mut x = x0;
        while x < x1 {
            let k = hash((x + 1024.0) as u32 / 16, y as u32) % 32;
            let frame = match k {
                0..=20 => k % 3,
                21..=23 => 3,
                24..=26 => 4,
                27 => 5,
                28 | 29 => 6,
                _ => 7,
            };
            d.sprite("slab", vec2(x, y)).frame(frame);
            x += 32.0;
        }
        y += 16.0;
    }
    let mut y = QUAY_BOTTOM + BAY.y * ((top - QUAY_BOTTOM) / BAY.y).ceil();
    while y < bottom {
        if y > QUAY_BOTTOM {
            d.line(vec2(x0, y), vec2(x1 - 1.0, y), pal::IRON).tag("joint", 0);
        }
        y += BAY.y;
    }
    let mut x = BAY.x * (x0 / BAY.x).ceil();
    while x < x1 {
        d.line(vec2(x, top), vec2(x, bottom - 1.0), pal::IRON).tag("joint", 1);
        x += BAY.x;
    }
}

/// Asphalt over `r`, laid in tiles, its edge cut straight with a line of
/// light concrete round it.
pub fn asphalt(r: Rect, d: &mut DrawList) {
    let mut y = r.y;
    while y < r.bottom() {
        let mut x = r.x;
        while x < r.right() {
            let k = hash((x + 1024.0) as u32 / 8, y as u32 ^ 0x31) % 16;
            let frame = match k {
                0..=8 => k % 2,
                9..=11 => 2,
                12..=14 => 3,
                _ => 4,
            };
            d.sprite("asphalt", vec2(x, y)).frame(frame);
            x += 32.0;
        }
        y += 16.0;
    }
}

/// The concrete round the asphalt `r`, between `x0` and `x1`: a pale line
/// along its sides, and at its foot too unless it runs on to the `road`.
pub fn paving_edge(r: Rect, x0: f32, x1: f32, road: bool, d: &mut DrawList) {
    let side = Rect::new(r.right(), r.y, x1 - r.right(), r.h);
    d.rect(side, pal::YARD).tag("yard_edge", 0);
    if !road {
        let below = Rect::new(r.x, r.bottom(), r.w, 16.0);
        paving_to(x0, x1, below.y, crate::layout::LAND_H.max(below.bottom()), d);
        d.line(vec2(r.x, r.bottom() - 1.0), vec2(r.right() - 1.0, r.bottom() - 1.0), pal::HULL_DARK).tag("yard_edge", 0);
    }
    for x in [r.x, r.right() - 1.0] {
        d.line(vec2(x, r.y), vec2(x, r.bottom() - 1.0), pal::HULL_DARK).tag("yard_edge", 0);
    }
}

/// Two worn wheel tracks from `a` to `b`, broken where the rubber wore thin.
pub fn tyre_marks(a: Vec2, b: Vec2, color: Color, d: &mut DrawList) {
    let along = b - a;
    let long = along.length().max(1.0);
    let dir = along * (1.0 / long);
    let side = vec2(-dir.y, dir.x);
    let mut out = 0.0;
    let mut k = 0u32;
    while out < long {
        let h = hash(k, (a.x + a.y * 7.0) as u32);
        let len = 5.0 + (h % 9) as f32;
        for s in [-3.0f32, 3.0] {
            if (h >> (s + 6.0) as u32).is_multiple_of(4) {
                continue;
            }
            let from = a + dir * out + side * s;
            d.line(from, from + dir * len.min(long - out), color).tag("tyre_marks", k);
        }
        out += len + 1.0 + ((h >> 12) % 4) as f32;
        k += 1;
    }
}

/// A road's surface over `r`: dark, with specks of worn stone.
pub fn road(r: Rect, tag: &'static str, d: &mut DrawList) {
    d.rect(r, pal::IRON_DARK).tag(tag, 0);
    let mut x = r.x;
    while x < r.right() {
        let k = hash((x + 1024.0) as u32 / 32, r.y as u32);
        d.sprite("grit", vec2(x, r.y + 1.0)).frame(k % 3);
        x += 32.0;
    }
}

/// Where water stands on the concrete: hollows clear of the buildings and
/// the marks, each at its place in the port. More of them fill in a storm.
const PUDDLES: [Vec2; 9] = [
    vec2(96.0, 176.0),
    vec2(204.0, 184.0),
    vec2(8.0, 192.0),
    vec2(372.0, 176.0),
    vec2(560.0, 150.0),
    vec2(520.0, 194.0),
    vec2(330.0, 206.0),
    vec2(588.0, 214.0),
    vec2(150.0, 158.0),
];

/// The puddles standing about, the sky moving in them, and in the rain rings
/// opening on them.
pub fn puddles(world: &World, d: &mut DrawList) {
    let storm = world.terminal.weather == Weather::Storm;
    let rain = world.gale() == crate::storm::Gale::Blowing;
    let end = if world.port.quay_open() { crate::layout::PORT_W } else { W };
    for (k, at) in PUDDLES.iter().enumerate() {
        let k = k as u32;
        if at.x > end || !storm && !k.is_multiple_of(3) {
            continue;
        }
        d.sprite("puddle", *at).frame(k % 2).tag("puddle", k);
        let t = (world.frame / 24 + u64::from(k) * 5) % 9;
        if t < 5 {
            let x = at.x - 5.0 + t as f32 * 2.0;
            d.line(vec2(x, at.y - 1.0), vec2(x + 2.0, at.y - 1.0), pal::SHALLOW).tag("puddle", k);
        }
        if rain {
            let beat = (world.frame / 5 + u64::from(k) * 3) % 4;
            let off = vec2((hash(k, (world.frame / 20) as u32) % 9) as f32 - 4.0, 0.0);
            d.sprite("splash", *at + off).frame(beat as u32 % 2).tag("ring", k);
        }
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
    d.rect(Rect::new(x0, QUAY_BOTTOM + 1.0, W - x0, 1.0), pal::YARD_LIT);
    let mut x = x0;
    while x < W {
        d.rect(Rect::new(x, QUAY_BOTTOM + 4.0, 6.0, 1.0), pal::YELLOW);
        x += 10.0;
    }
    // Things about the yard: nets drying, drums, a crate, a lifebuoy, lamps, a
    // bench for the view, a reel of cable and stacked lobster pots.
    for (sprite, frame, at) in [
        ("nets", 0, at(20.0, 168.0)),
        ("drum", 0, at(10.0, 152.0)),
        ("drum", 1, at(18.0, 154.0)),
        ("crate", 0, at(306.0, 166.0)),
        ("lifebuoy", 0, at(309.0, 141.0)),
        ("pots", 0, at(8.0, 129.0)),
        ("pots", 1, at(208.0, 171.0)),
        ("bench", 0, at(84.0, 128.0)),
        ("lamp", 0, at(102.0, 127.0)),
        ("lamp", 0, at(218.0, 127.0)),
    ] {
        thing(sprite, frame, at, d);
    }
}

/// One of the things standing about, on its shade.
pub fn thing(sprite: &'static str, frame: u32, at: Vec2, d: &mut DrawList) {
    d.rect(Rect::new(at.x - 3.0, at.y - 1.0, 8.0, 2.0), pal::INK).blend(Blend::Darker);
    d.sprite(sprite, at).frame(frame);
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
        // Its wake, and the water curling off its bow.
        let speed = 26.0;
        life::wake(d, boat_pos - ahead * 28.0, ahead * -1.0, 8.0, speed, frame, boat.id);
        life::bow_wave(d, boat_pos + ahead * 28.0, ahead, 8.0, speed, frame, boat.id);
    }
    if !boat.moored() {
        // Its exhaust, from the pipe abaft the wheelhouse.
        let under = boat.phase != Phase::AtBerth;
        life::funnel(d, boat_pos - ahead * 10.0 + across * 4.0, if under { ahead * 22.0 } else { Vec2::ZERO }, under, world, boat.id);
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
        figure(world, &hire.worker, hire_sprite(&hire.hand), "hire", k as u32, spot, d);
    }
    figure(world, &world.worker, "worker", "worker", 0, None, d);
}

/// Which of the hires' four looks a hand has: their own, by their name.
pub fn hire_sprite(hand: &crate::crew::Hand) -> &'static str {
    let h = hand.name.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    ["hire", "hire_b", "hire_c", "hire_d"][(hash(h, 5) % 4) as usize]
}

/// What a worker standing still is busy at, as the frame to draw them in:
/// heaving a line round its bollard, or an arm out to a tank, a fire, a box
/// under inspection or a crane being mended.
fn at_work(world: &World, w: &Worker) -> Option<u32> {
    let beat = |steps: u64| ((world.frame / steps) % 2) as usize;
    if w.walked > 0 {
        return None;
    }
    if let Hands::Line { line } = w.hands
        && world.boat().is_some_and(|b| matches!(b.lines[line].state, LineState::Wrapping { .. }))
    {
        return Some(crate::idle::HEAVE[beat(22)]);
    }
    if w.hands == Hands::Nozzle && world.boat().is_some_and(|b| b.filling) {
        return Some(crate::idle::REACH[beat(30)]);
    }
    let (t, dx) = world.berth_of(w);
    if w.hands == Hands::Extinguisher && t.fire.is_some_and(|f| f.doused > 0) {
        return Some(crate::idle::REACH[beat(6)]);
    }
    let here = w.pos - vec2(dx, 0.0);
    if w.hands == Hands::Empty {
        let looking = t.boxes.iter().any(|b| b.held() && b.looked > 0 && crate::terminal::box_at(t, b).distance(here) < 14.0);
        let mending = t.crane.fault.is_some() && t.crane.ladder().distance(here) < 10.0;
        if looking || mending {
            return Some(crate::idle::REACH[beat(14)]);
        }
    }
    None
}

/// Whoever drives the crane, in its cab, drawn over the crane.
fn crane_driver(world: &World, d: &mut DrawList) {
    let at = terminal_scene::cab(world);
    for (k, hire) in world.hires.iter().enumerate() {
        if hire.worker.hands == Hands::Crane && !hire.worker.east {
            d.sprite(hire_sprite(&hire.hand), at).frame(0).tag("hire", k as u32);
        }
    }
    if world.worker.hands == Hands::Crane && !world.worker.east {
        d.sprite("worker", at).frame(0).tag("worker", 0);
    }
    if world.crews().iter().any(|(w, _, _)| w.hands == Hands::Crane && !w.east) {
        // The cab's front, over their legs.
        d.rect(Rect::new(at.x - 5.0, at.y - 4.0, 10.0, 5.0), pal::INK).tag("crane_cab", 1);
        d.rect(Rect::new(at.x - 5.0, at.y - 4.0, 10.0, 4.0), pal::HULL).tag("crane_cab", 1);
        d.rect(Rect::new(at.x - 5.0, at.y - 4.0, 10.0, 1.0), pal::HULL_LIT).tag("crane_cab", 1);
        d.rect(Rect::new(at.x + 4.0, at.y - 3.0, 1.0, 3.0), pal::HULL_DARK).tag("crane_cab", 1);
    }
}

/// A worker on the pier: you in a yellow hard hat, a hire in white and red.
/// On the forklift they sit in its cab. Idle, they lean or sit at `spot` if
/// they are on it, and otherwise pass the time where they stand.
#[allow(clippy::too_many_arguments)]
fn figure(world: &World, w: &Worker, sprite: &'static str, tag: &'static str, id: u32, spot: Option<crate::idle::Spot>, d: &mut DrawList) {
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
    if matches!(w.hands, Hands::Tug | Hands::Barge) {
        // At the wheel, in the lee of the wheelhouse.
        d.sprite(sprite, w.pos + vec2(if w.facing_left { 2.0 } else { -2.0 }, 1.0)).frame(0).flip_x(w.facing_left).tag(tag, id);
        return;
    }
    if matches!(w.hands, Hands::Forklift | Hands::Tractor) {
        d.sprite(sprite, w.pos - vec2(0.0, 6.0)).frame(0).flip_x(w.facing_left).tag(tag, id);
        return;
    }
    let busy = matches!(w.hands, Hands::Line { .. } | Hands::Item { .. } | Hands::Crate { .. });
    let step = (w.walked / 8 % 4) as usize;
    let frame = if let Some(frame) = at_work(world, w) {
        frame
    } else if w.walked > 0 && busy {
        // The arms stay up under a load.
        [crate::idle::CARRY[0], crate::idle::CARRY[1], crate::idle::CARRY[0], 3][step]
    } else if w.walked > 0 {
        [1, 2, 1, 0][step]
    } else if busy {
        3
    } else {
        0
    };
    // Idle: the routine's frame, facing and place.
    let seed = if tag == "hire" { id + 1 } else { 0 };
    let look = if at_work(world, w).is_some() { None } else { crate::idle::look(w, seed, spot) };
    let look = look.unwrap_or(crate::idle::Look { frame, left: w.facing_left, at: w.pos });
    // A shadow under the feet, then the figure.
    d.rect(Rect::new(look.at.x - 3.0, look.at.y - 1.0, 7.0, 2.0), pal::INK).blend(Blend::Darker);
    d.sprite(sprite, look.at).frame(look.frame).flip_x(look.left).tag(tag, id);
    if let Hands::Item { item } = w.hands {
        let bob = if w.walked > 0 && step.is_multiple_of(2) { 1.0 } else { 0.0 };
        draw_item(item, w.pos - vec2(0.0, 14.0 - bob), d);
    }
    if let Hands::Crate { .. } = w.hands {
        let bob = if w.walked > 0 && step.is_multiple_of(2) { 1.0 } else { 0.0 };
        fish_crate(w.pos - vec2(0.0, 15.0 - bob), d);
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
    d.sprite("stair", vec2(STAIR.x, edge - 1.0)).tag("barge_stair", 0);
    // Its mooring: a fuel post on the quay with a yellow band.
    let post = vec2(HOME.x + 14.0, edge + 3.0);
    d.rect(Rect::new(post.x - 1.0, post.y - 7.0, 3.0, 8.0), pal::IRON).tag("barge_post", 0);
    d.rect(Rect::new(post.x - 1.0, post.y - 5.0, 3.0, 2.0), pal::YELLOW).tag("barge_post", 0);
    for (east, t) in [(false, &world.terminal), (true, &world.east)] {
        let dx = if east { crate::layout::east::DX } else { 0.0 };
        for ship in t.feeders.iter().filter(|s| s.bunker == Bunker::Wants) {
            // A pennant on a short staff off the manifold, waving.
            let at = bunker::point(ship, dx) + vec2(0.0, bunker::HALF.y);
            d.rect(Rect::new(at.x, at.y - 11.0, 1.0, 10.0), pal::IRON_DARK).tag("bunker_flag", ship.id);
            life::flag(d, at - vec2(0.0, 11.0), vec2(7.0, 5.0), world.frame, 0.9, "bunker_flag", ship.id, |_, y| {
                if y < 4 { pal::YELLOW } else { pal::BRASS }
            });
        }
    }
    let b = &world.barge;
    let f = if b.facing_left { -1.0 } else { 1.0 };
    d.sprite("barge", b.pos + vec2(1.0, 2.0)).flip_x(b.facing_left).blend(Blend::Darker);
    d.sprite("barge", b.pos).flip_x(b.facing_left).tag("barge", 0);
    life::wake(d, b.pos + vec2(-11.0 * f, 0.0), vec2(-f, 0.0), 6.0, b.speed(), world.frame, 300);
    life::bow_wave(d, b.pos + vec2(12.0 * f, 0.0), vec2(f, 0.0), 6.0, b.speed(), world.frame, 300);
    if world.workers().iter().any(|w| w.hands == Hands::Barge) {
        life::funnel(d, b.pos + vec2(-9.0 * f, -4.0), vec2(b.speed() * f, 0.0), b.speed() > 2.0, world, 300);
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
        d.sprite("mooring_buoy", *at + vec2(0.0, bob)).tag("buoy", k as u32);
    }
    // The stair down the pier's face.
    d.sprite("stair", vec2(STAIR.x, STAIR.y - 13.0)).frame(1).tag("launch_stair", 0);
    let paints = [pal::RED, pal::GREEN, pal::YELLOW, pal::DEEP];
    for y in &m.yachts {
        let p = y.pos;
        // On its buoy it swings and lifts a little with the swell.
        let t = world.frame as f32 / 60.0 + y.id as f32;
        let moored = y.phase == Phase::Moored;
        let p = p + if moored { vec2(0.0, (engine::trig::sin(t * 1.4) * 0.8).round()) } else { Vec2::ZERO };
        if !moored {
            let back = if y.phase == Phase::Going { 1.0 } else { -1.0 };
            life::wake(d, p + vec2(0.0, 13.0 * back), vec2(0.0, back), 5.0, 18.0, world.frame, 500 + y.id);
        }
        let look = u32::from(y.paint) % 4;
        d.sprite("yacht", p + vec2(2.0, 2.0)).frame(look).blend(Blend::Darker);
        d.sprite("yacht", p).frame(look).tag("yacht", y.id);
        // The burgee at its stern, in the owner's paint.
        let paint = paints[look as usize];
        d.rect(Rect::new(p.x + 4.0, p.y + 8.0, 1.0, 6.0), pal::IRON_LIT).tag("yacht", y.id);
        life::flag(d, p + vec2(4.0, 8.0), vec2(6.0, 4.0), world.frame, life::wind(world).max(0.6), "yacht", y.id, |x, y| {
            if x < 2 && y < 2 { pal::HULL_LIT } else { paint }
        });
        if y.phase == Phase::Moored {
            d.line(p + vec2(0.0, -16.0), p + vec2(0.0, -19.0), pal::ROPE).tag("yacht", y.id);
            d.sprite("mooring_buoy", p + vec2(0.0, -21.0 + bob)).tag("buoy", y.buoy as u32);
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
    // A small varnished boat, its bow the way it faces.
    d.sprite("launch", l.pos + vec2(1.0, 2.0)).flip_x(l.facing_left).blend(Blend::Darker);
    d.sprite("launch", l.pos).flip_x(l.facing_left).tag("launch", 0);
    life::wake(d, l.pos + vec2(-9.0 * f, 0.0), vec2(-f, 0.0), 4.0, l.speed(), world.frame, 400);
    life::bow_wave(d, l.pos + vec2(10.0 * f, 0.0), vec2(f, 0.0), 5.0, l.speed(), world.frame, 400);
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
    let f = if l.facing_left { -1.0 } else { 1.0 };
    let side = l.pos.x - if f > 0.0 { 8.0 } else { 3.0 };
    d.rect(Rect::new(side, l.pos.y + 2.0, 12.0, 1.0), pal::PLANK_LIT).tag("launch", 0);
    d.rect(Rect::new(side, l.pos.y + 3.0, 12.0, 1.0), pal::PLANK_DARK).tag("launch", 0);
    let Some(id) = l.rider else { return };
    let paints = [pal::RED, pal::GREEN, pal::YELLOW, pal::DEEP];
    let paint = m.yacht(id).map_or(pal::RED, |y| paints[y.paint as usize % 4]);
    let f = if m.launch.facing_left { -1.0 } else { 1.0 };
    let at = m.launch.pos + vec2(-4.0 * f, -2.0);
    d.rect(Rect::new(at.x - 1.0, at.y - 4.0, 3.0, 4.0), paint).tag("rider", id);
    d.rect(Rect::new(at.x - 1.0, at.y - 6.0, 3.0, 2.0), pal::HULL_LIT).tag("rider", id);
}
