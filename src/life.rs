//! What stirs about the port with nobody working it: gulls, fish, flags,
//! funnel smoke, turning radars, wakes, falling leaves, the clouds' shadows
//! and the lit windows at night.
//!
//! None of it is state. Everything here is read from the frame's number and
//! from where the world's own things stand, so drawing it changes nothing in
//! the game and a run shows the same life every time.

use engine::prelude::*;
use engine::trig::{sin, sin_cos};

use crate::layout::{self, BOLLARDS, QUAY_EDGE, SCREEN_H, SCREEN_W, at};
use crate::scene::{hash, pal};
use crate::storm::Gale;
use crate::weather::Weather;
use crate::{World, boat, dusk};

/// How hard the wind blows for what hangs in it: a light air most days,
/// 1 on a windy day, more in a squall.
pub fn wind(world: &World) -> f32 {
    match (world.gale(), world.terminal.weather) {
        (Gale::Blowing, _) => 1.5,
        (Gale::Coming, _) => 1.1,
        (_, Weather::Wind | Weather::Storm) => 1.0,
        (_, Weather::Fog) => 0.15,
        _ => 0.45,
    }
}

/// A flag `w` by `h` streaming east from `at`, the top of its staff: a wave
/// runs out along it, higher and quicker the harder it blows, and in a light
/// air it hangs. `paint` gives the color of a pixel of it.
#[allow(clippy::too_many_arguments)]
pub fn flag(d: &mut DrawList, at: Vec2, size: Vec2, frame: u64, wind: f32, tag: &'static str, id: u32, paint: impl Fn(u32, u32) -> Color) {
    let t = frame as f32 / 60.0;
    let (w, h) = (size.x as u32, size.y as u32);
    for x in 0..w {
        let out = x as f32 / size.x;
        // It droops the more the less wind there is.
        let droop = (1.0 - wind.min(1.0)) * out * size.x * 0.7;
        let wave = sin(x as f32 * 1.1 - t * (5.0 + 5.0 * wind)) * out * (0.6 + 0.7 * wind);
        for y in 0..h {
            let p = vec2((at.x + 1.0 + x as f32).round(), (at.y + y as f32 + wave + droop).round());
            d.rect(Rect::new(p.x, p.y, 1.0, 1.0), paint(x, y)).tag(tag, id);
        }
    }
}

/// A vessel's wake: froth churned at the stern, and two arms of broken foam
/// spreading back from it, longer the faster it goes. `back` points astern.
pub fn wake(d: &mut DrawList, stern: Vec2, back: Vec2, half: f32, speed: f32, frame: u64, seed: u32) {
    if speed < 2.0 {
        return;
    }
    let across = vec2(-back.y, back.x);
    let share = (speed / 30.0).clamp(0.25, 1.0);
    // The froth right behind the screw, boiling from step to step.
    for k in 0..(4.0 + half * 0.6) as u32 {
        let h = hash(k + seed * 31, (frame / 4) as u32);
        let out = (h % 7) as f32 * share;
        let side = ((h >> 5) % 100) as f32 / 50.0 - 1.0;
        let p = stern + back * (1.0 + out) + across * (side * half * 0.6);
        let color = if (h >> 12).is_multiple_of(3) { pal::HULL_LIT } else { pal::FOAM };
        d.rect(Rect::new(p.x.round(), p.y.round(), 2.0, 1.0), color).tag("wake", seed);
    }
    // The arms: each fleck sits still on the water as the hull leaves it, so
    // along the arm they run astern.
    let long = 12.0 + 30.0 * share;
    let step = 4.0;
    let run = (frame as f32 * speed / 60.0).rem_euclid(step);
    let mut k = 0u32;
    let mut out = run;
    while out < long {
        let old = out / long;
        let color = if old < 0.35 { pal::FOAM } else { pal::SHALLOW };
        let h = hash(k, seed ^ 0x3d);
        for side in [-1.0f32, 1.0] {
            if old > 0.6 && (h >> (side as i32 + 2)).is_multiple_of(2) {
                continue;
            }
            let p = stern + back * out + across * (side * (half * 0.8 + out * 0.28));
            d.rect(Rect::new(p.x.round(), p.y.round(), 2.0 - (old * 2.0).floor().min(1.0), 1.0), color).tag("wake", seed);
        }
        out += step;
        k += 1;
    }
}

/// The curl of water a moving bow throws to each side.
pub fn bow_wave(d: &mut DrawList, bow: Vec2, ahead: Vec2, half: f32, speed: f32, frame: u64, seed: u32) {
    if speed < 3.0 {
        return;
    }
    let across = vec2(-ahead.y, ahead.x);
    let lap = (frame / 8 % 3) as f32;
    for side in [-1.0f32, 1.0] {
        for k in 0..3 {
            let k = k as f32;
            let p = bow - ahead * (k * 3.0 + lap * 0.7) + across * (side * (1.5 + (k + lap * 0.3) * half / 3.2));
            let color = if k < 1.0 { pal::HULL_LIT } else { pal::FOAM };
            d.rect(Rect::new(p.x.round(), p.y.round(), 2.0, 1.0), color).tag("bow_wave", seed);
        }
    }
}

/// Smoke from a funnel at `at`: puffs that rise, swell and thin as the wind
/// takes them, close together when the engines work and a wisp when they
/// only turn over. `vel` is how the funnel itself moves.
pub fn funnel(d: &mut DrawList, at: Vec2, vel: Vec2, working: bool, world: &World, seed: u32) {
    let life = 96u64;
    let gap = if working { 11 } else { 34 };
    let first = (world.frame + u64::from(seed) * 13) % gap;
    let drift = 4.0 + 12.0 * wind(world);
    let mut k = (life - 1 - first) / gap;
    loop {
        let age = first + k * gap;
        let (t, old) = (age as f32 / 60.0, age as f32 / life as f32);
        let p = at + vec2(drift * t - vel.x * t, -11.0 * t - vel.y * t);
        let size = if working { 1.2 + 2.6 * old } else { 0.8 + 1.5 * old };
        if old < 0.25 {
            d.circle(p, size, pal::IRON).tag("funnel_smoke", seed);
        } else if old < 0.55 {
            d.circle(p, size, pal::IRON_LIT).tag("funnel_smoke", seed);
        } else {
            d.circle(p, size, pal::HULL_DARK).blend(Blend::Lighter).tag("funnel_smoke", seed);
        }
        if k == 0 {
            break;
        }
        k -= 1;
    }
}

/// A radar scanner turning on its mast, its foot at `at`.
pub fn radar(d: &mut DrawList, at: Vec2, frame: u64, seed: u32) {
    let look = [0, 1, 2, 3][((frame / 10 + u64::from(seed)) % 4) as usize];
    d.sprite("radar", at).frame(look).tag("radar", seed);
}

/// The nearest anyone or anything that moves comes to `p`.
fn nearest(world: &World, p: Vec2) -> f32 {
    let mut near = f32::MAX;
    let mut see = |q: Vec2| near = near.min(q.distance(p));
    for w in world.workers() {
        see(world.spot(w));
    }
    for b in &world.boats {
        // Anywhere along its hull.
        for k in [-20.0, 0.0, 20.0] {
            see(b.pos + b.dir * k);
        }
    }
    for c in &world.quay.coasters {
        for k in [-48.0, -16.0, 16.0, 48.0] {
            see(c.pos + vec2(k, 0.0));
        }
    }
    if let Some(f) = &world.ferries.ferry {
        see(f.pos);
        see(f.pos + vec2(0.0, 30.0));
        see(f.pos - vec2(0.0, 30.0));
    }
    for y in &world.moorings.yachts {
        see(y.pos);
    }
    near
}

/// A gull's shadow, and the bird over it on the wing, heading by `left`.
fn flying(d: &mut DrawList, p: Vec2, high: f32, left: bool, beat: u64, id: u32) {
    let look = [0, 1, 2, 3, 2, 1][(beat / 5 % 6) as usize];
    d.rect(Rect::new(p.x.round() - 2.0, p.y.round(), 4.0, 1.0), pal::INK).blend(Blend::Darker).tag("gull_shadow", id);
    d.sprite("gull_fly", p - vec2(0.0, high)).frame(look).flip_x(left).tag("gull", id);
}

/// Where gulls like to stand: bollards, the breakwater, the quays' edges and
/// the corners of the yards where nobody works.
fn perches(world: &World) -> Vec<Vec2> {
    let mut all = vec![BOLLARDS[1] + vec2(0.0, -1.0), vec2(302.0, 104.0), vec2(-40.0, 106.0), at(296.0, 172.0)];
    if world.port.quay_open() {
        all.extend([vec2(338.0, 74.0), vec2(341.0, 88.0), vec2(384.0, 104.0), vec2(600.0, 105.0)]);
    }
    if world.port.terminal_open() {
        all.extend([vec2(664.0, 104.0), vec2(946.0, 126.0)]);
    }
    all
}

/// The gulls: some stand about and look round, pecking, and go up as anyone
/// comes near, settling again once they have gone; a few sit on the water;
/// and a few wheel over the port, more of them round a boat with fish aboard.
/// In a squall they are gone.
pub fn gulls(world: &World, d: &mut DrawList) {
    if world.gale() != Gale::Calm {
        return;
    }
    let f = world.frame;
    let view = view(world).grow(16.0);
    let night = dusk::dark(world) > 0.6;
    for (k, p) in perches(world).into_iter().enumerate() {
        let id = k as u32;
        // Each comes and goes: about two perches in three have a bird.
        let turn = (f / 1800 + u64::from(id) * 7) as u32;
        if hash(id, turn).is_multiple_of(3) || !view.contains(p) {
            continue;
        }
        let near = nearest(world, p);
        // Up it goes, higher the nearer you come.
        let up = ((30.0 - near) / 18.0).clamp(0.0, 1.0);
        if up > 0.0 {
            let t = f as f32 / 60.0 + k as f32;
            let off = vec2(sin(t * 1.3) * 14.0, sin(t * 2.1) * 3.0) * up;
            flying(d, p + off, 3.0 + 22.0 * up, sin(t * 1.3 + 1.57) < 0.0, f, id);
            continue;
        }
        let beat = f / 24 + u64::from(id) * 5;
        let look = match hash(id, (beat / 4) as u32) % 7 {
            0 | 1 => 1,
            2 if !night => [2, 0, 2, 0][(beat % 4) as usize],
            3 if beat.is_multiple_of(4) => 3,
            _ => 0,
        };
        d.rect(Rect::new(p.x - 3.0, p.y, 6.0, 1.0), pal::INK).blend(Blend::Darker).tag("gull_shadow", id);
        d.sprite("gull_stand", p).frame(look).flip_x(id.is_multiple_of(2)).tag("gull", id);
    }
    // On the water.
    for (k, p) in [vec2(312.0, 44.0), vec2(319.0, 49.0), vec2(364.0, 58.0), vec2(-30.0, 40.0), vec2(608.0, 34.0)].into_iter().enumerate() {
        let id = 40 + k as u32;
        if p.x > SCREEN_W && !world.port.quay_open() || !view.contains(p) {
            continue;
        }
        let t = f as f32 / 60.0 + k as f32 * 2.0;
        let p = p + vec2(sin(t * 0.17) * 6.0, 0.0);
        let up = ((44.0 - nearest(world, p)) / 16.0).clamp(0.0, 1.0);
        if up > 0.0 {
            let off = vec2(sin(t * 1.1) * 18.0, sin(t * 1.9) * 4.0) * up;
            flying(d, p + off, 3.0 + 24.0 * up, sin(t * 1.1 + 1.57) < 0.0, f, id);
        } else {
            d.sprite("gull_float", p).frame((f / 34 + u64::from(id)) as u32 % 2).flip_x(id.is_multiple_of(2)).tag("gull", id);
        }
    }
}

/// Gulls on the wing over everything: a few that wheel across the port, and
/// three round every fishing boat under way or with its catch aboard.
pub fn wheeling(world: &World, d: &mut DrawList) {
    if world.gale() != Gale::Calm || dusk::dark(world) > 0.7 {
        return;
    }
    let f = world.frame;
    let t = f as f32 / 60.0;
    let view = view(world).grow(20.0);
    let span = world.width() - layout::WEST;
    let flock = 3 + (span / 420.0) as u32;
    for k in 0..flock {
        let kf = k as f32;
        // A slow drift along the port, and wide lazy circles on it.
        let speed = 7.0 + (k % 3) as f32 * 3.0;
        let along = (kf * 263.0 + t * speed).rem_euclid(span + 80.0) - 40.0;
        let turn = t * (0.42 + 0.07 * (k % 4) as f32) + kf * 1.9;
        let (s, c) = sin_cos(turn);
        let p = vec2(layout::WEST + along + c * 34.0, 62.0 + (k * 37 % 50) as f32 + s * 20.0);
        if view.contains(p - vec2(0.0, 30.0)) {
            // Gliding most of the round, beating on the way up.
            let beat = if s < -0.2 { f } else { 10 };
            flying(d, p, 30.0, s > 0.0, beat, 60 + k);
        }
    }
    for b in &world.boats {
        let fish = b.phase != boat::Phase::AtBerth || world.port.market() && crate::market::left(b) > 0;
        if !fish {
            continue;
        }
        for k in 0..3u32 {
            let turn = t * (1.0 + 0.17 * k as f32) + k as f32 * 2.1 + b.id as f32;
            let (s, c) = sin_cos(turn);
            let p = b.pos - b.dir * 16.0 + vec2(c * (15.0 + 4.0 * k as f32), s * 7.0 + 6.0);
            if view.contains(p) {
                flying(d, p, 17.0 + 3.0 * k as f32, s > 0.0, f + u64::from(k) * 9, 80 + b.id * 3 + k);
            }
        }
    }
}

/// Now and then a fish clears the water somewhere in the view, and the ring
/// it leaves opens and is gone.
pub fn fish(world: &World, d: &mut DrawList) {
    const EVERY: u64 = 320;
    let (turn, t) = (world.frame / EVERY, world.frame % EVERY);
    let h = hash(turn as u32, 401);
    if t >= 56 || world.gale() != Gale::Calm {
        return;
    }
    // Where it jumps stays put in the port, not in the view.
    let span = (world.width() - layout::WEST) as u32;
    let cell = (world.camera_x() - layout::WEST + 40.0 + (h % 240) as f32).clamp(0.0, span as f32 - 10.0);
    let p = vec2(layout::WEST + (cell / 24.0).floor() * 24.0, 26.0 + ((h >> 9) % 40) as f32);
    if nearest(world, p) < 60.0 || world.port.terminal_open() && p.x > layout::PORT_W - 20.0 {
        return;
    }
    if t < 24 {
        let look = (t / 8) as u32;
        let high = [0.0, 3.0, 0.0][look as usize];
        d.sprite("fish_jump", p + vec2(look as f32 * 3.0, -high)).frame(look).tag("fish", 0);
    }
    if t >= 16 {
        d.sprite("splash", p + vec2(7.0, 1.0)).frame(((t - 16) / 10) as u32 % 4).tag("fish_ring", 0);
    }
}

/// The clouds' shadows, broad and soft, drifting over the water and the port
/// on a bright day. They only take the light down a touch.
pub fn clouds(world: &World, d: &mut DrawList) {
    if !matches!(world.terminal.weather, Weather::Clear | Weather::Wind) || dusk::dark(world) > 0.3 {
        return;
    }
    let v = view(world);
    let t = world.frame as f32 / 60.0;
    let drift = vec2((t * (4.0 + 7.0 * wind(world))).round(), (t * 1.2).round());
    d.camera(vec2(v.x, v.y) - drift);
    // In steps so fine that no edge or dither shows between them.
    let colors = [0, 0, 0, 0, 5, 10, 15, 20, 25, 30, 34, 38].map(|a| Color::rgba(26, 28, 44, a));
    d.noise(Rect::new(v.x - drift.x, v.y - drift.y, v.w, v.h), &colors, 150, 73).octaves(2).tag("cloud", 0);
    d.camera(vec2(v.x, v.y));
}

/// Leaves and scraps carried over the land on a windy day.
pub fn litter(world: &World, d: &mut DrawList) {
    if wind(world) < 0.9 {
        return;
    }
    let v = view(world);
    let t = world.frame as f32;
    for k in 0..9u32 {
        let h = hash(k, 733);
        let speed = 1.1 + (h % 5) as f32 * 0.22;
        let span = v.w + 60.0;
        let x = v.x + ((h >> 4) as f32 % span + t * speed - v.x).rem_euclid(span) - 30.0;
        let hop = sin(t * 0.11 + k as f32 * 2.0).abs() * 7.0;
        let y = 128.0 + ((h >> 10) % 190) as f32 - hop;
        if y > v.bottom() || y < QUAY_EDGE + 24.0 {
            continue;
        }
        let color = [pal::ROPE, pal::GREEN_LIT, pal::VEST, pal::HULL_LIT][(h >> 20) as usize % 4];
        let wide = if (world.frame / 6 + u64::from(k)).is_multiple_of(2) { 2.0 } else { 1.0 };
        d.rect(Rect::new(x.round(), y.round(), wide, 3.0 - wide), color).tag("litter", k);
    }
}

/// Rain striking the ground and the water: small crowns that open and are
/// gone, scattered afresh every few steps.
pub fn rain_splashes(world: &World, d: &mut DrawList) {
    let v = view(world);
    let beat = world.frame / 3;
    for k in 0..46u32 {
        let h = hash(k, ((beat + u64::from(k)) / 4) as u32);
        let p = vec2(v.x + (h % 320) as f32, v.y + 22.0 + ((h >> 10) % 148) as f32);
        match (beat + u64::from(k)) % 4 {
            0 => d.rect(Rect::new(p.x, p.y - 1.0, 1.0, 2.0), pal::FOAM).tag("splash", k),
            1 => {
                d.rect(Rect::new(p.x - 1.0, p.y - 1.0, 1.0, 1.0), pal::FOAM).tag("splash", k);
                d.rect(Rect::new(p.x + 1.0, p.y - 1.0, 1.0, 1.0), pal::FOAM).tag("splash", k);
            }
            2 => d.line(vec2(p.x - 2.0, p.y), vec2(p.x + 2.0, p.y), pal::SHALLOW).tag("splash", k),
            _ => {}
        }
    }
}

/// How bright a flash of lightning is this step, 0 to 1: one every nine
/// seconds or so of a squall, swelling and dying over a third of a second
/// rather than flickering.
pub fn lightning(world: &World) -> f32 {
    if world.gale() != Gale::Blowing {
        return 0.0;
    }
    const EVERY: u64 = 560;
    let at = 80 + u64::from(hash((world.frame / EVERY) as u32, 19) % 400);
    let t = world.frame % EVERY;
    if !(at..at + 22).contains(&t) {
        return 0.0;
    }
    let share = (t - at) as f32 / 22.0;
    if share < 0.2 { share / 0.2 } else { 1.0 - (share - 0.2) / 0.8 }
}

/// The windows with someone in after dark: the buildings', each a warm pane
/// laid over the dusk, but for those with someone, a sign or a crane's boom
/// before them.
pub fn windows(world: &World) -> Vec<Rect> {
    let s = layout::SHED;
    let mut all = vec![Rect::new(s.x + 47.0, s.y + 13.0, 4.0, 4.0), Rect::new(s.x + 52.0, s.y + 13.0, 4.0, 4.0), Rect::new(s.x + 7.0, s.y + 13.0, 6.0, 3.0)];
    let t = layout::training::SHED;
    all.push(Rect::new(t.right() - 15.0, t.y + 13.0, 8.0, 4.0));
    if world.port.warehouse() {
        let w = layout::warehouse::SHED;
        for x in [12.0, 32.0, 72.0] {
            all.push(Rect::new(w.x + x - 2.0, w.y + 11.0, 4.0, 4.0));
            all.push(Rect::new(w.x + x + 3.0, w.y + 11.0, 4.0, 4.0));
        }
    }
    if world.port.gate() && crate::checks::held(&world.terminal).is_none() {
        let g = vec2(layout::gate::GATE_X - 12.0 - 13.0, layout::gate::ROAD_Y - 10.0 - 20.0);
        all.push(Rect::new(g.x + 3.0, g.y + 10.0, 4.0, 4.0));
        all.push(Rect::new(g.x + 8.0, g.y + 10.0, 4.0, 4.0));
    }
    if world.port.panamax() {
        let p = layout::deep::PILOT_STATION + vec2(12.0, -2.0);
        all.push(Rect::new(p.x + 1.0, p.y - 6.0, 4.0, 3.0));
    }
    // The cabins of the ships lying alongside, some of them lit.
    for (t, dx) in [(&world.terminal, 0.0), (&world.east, layout::east::DX)] {
        for f in t.feeders.iter().filter(|f| f.heading == 0.0) {
            let h = f.class.half();
            let aft = f.pos + vec2(dx - (h.x - 12.0) * if f.class.big() { -1.0 } else { 1.0 }, 2.0 - h.y);
            for k in 0..12u32 {
                let at = aft + vec2(-7.0 + 3.0 * (k % 4) as f32, -10.0 + 4.0 * (k / 4) as f32);
                if hash(k, f.id).is_multiple_of(3) && (at.x - dx - t.crane.x).abs() > 9.0 {
                    all.push(Rect::new(at.x.round(), at.y.round(), 2.0, 2.0));
                }
            }
        }
    }
    let people: Vec<Vec2> = world.workers().iter().map(|w| w.pos).collect();
    all.retain(|w| !people.iter().any(|p| w.right() > p.x - 5.0 && w.x < p.x + 5.0 && w.bottom() > p.y - 12.0 && w.y < p.y));
    all
}

/// The part of the world in view.
pub fn view(world: &World) -> Rect {
    Rect::new(world.camera_x(), world.camera_y(), SCREEN_W, SCREEN_H)
}

/// A rectangle's edges moved out.
trait Grow {
    fn grow(self, by: f32) -> Rect;
}

impl Grow for Rect {
    fn grow(self, by: f32) -> Rect {
        Rect::new(self.x - by, self.y - by, self.w + 2.0 * by, self.h + 2.0 * by)
    }
}

/// A tree with its foot at `at`, its shade on the grass, its crown swaying
/// as the wind has it: `seed` picks which tree, and when it moves.
pub fn tree(d: &mut DrawList, at: Vec2, seed: u32, frame: u64, wind: f32) {
    let t = frame as f32 / 60.0 + (seed % 97) as f32;
    let sway = (sin(t * (0.9 + wind)) + 0.6 * sin(t * 2.3)) * 0.5 + 0.35 * wind;
    let lean = ((sway * (0.7 + 1.3 * wind)).round().clamp(0.0, 2.0)) as u32;
    let kind = seed >> 3 & 1;
    d.ellipse(at + vec2(4.0, 0.0), 9.0, 3.0, pal::INK).blend(Blend::Darker).tag("tree_shade", seed);
    d.sprite("tree", at).frame(kind * 3 + lean).tag("tree", seed);
}

/// Butterflies over the meadow on a fair day, each fluttering about its own
/// patch: `clear` rows of grass from `top` to `bottom`.
pub fn butterflies(world: &World, top: f32, bottom: f32, d: &mut DrawList) {
    if wind(world) > 0.6 || dusk::dark(world) > 0.2 {
        return;
    }
    let v = view(world);
    let t = world.frame as f32 / 60.0;
    let from = ((v.x - 40.0) / 90.0).floor() as i32;
    for cell in from..from + 5 {
        let h = hash((cell + 64) as u32, 877);
        let k = h % 7;
        let home = vec2(cell as f32 * 90.0 + (h % 80) as f32, top + 8.0 + ((h >> 8) as f32 % (bottom - top - 24.0).max(1.0)));
        let p = home + vec2(sin(t * 0.7 + k as f32) * 16.0 + sin(t * 2.9) * 3.0, sin(t * 1.1 + k as f32 * 2.0) * 7.0 + sin(t * 6.0) * 1.5);
        let color = [pal::HULL_LIT, pal::YELLOW, pal::RED_LIT, pal::FOAM][(h >> 14) as usize % 4];
        let open = (world.frame / 5 + u64::from(k)).is_multiple_of(2);
        let (x, y) = (p.x.round(), p.y.round());
        if open {
            d.rect(Rect::new(x - 1.0, y - 1.0, 1.0, 2.0), color).tag("butterfly", h % 1000);
            d.rect(Rect::new(x + 1.0, y - 1.0, 1.0, 2.0), color).tag("butterfly", h % 1000);
        } else {
            d.rect(Rect::new(x, y - 2.0, 1.0, 2.0), color).tag("butterfly", h % 1000);
        }
    }
}
