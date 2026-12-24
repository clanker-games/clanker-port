//! What the railway lies on, as it is drawn: the meadow between the road and
//! the back fence, with long grass, wild flowers and bushes in it, and the
//! tracks over it, straight or curving, on their ballast and sleepers.

use engine::prelude::*;

use crate::{World, life};
use crate::layout::gate::TRACKS;
use crate::layout::shunt::*;
use crate::layout::{SCREEN_W, WEST};
use crate::scene::{self, pal};
use crate::shunt::Road;

/// How a track runs.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Line {
    /// Straight, along this y.
    Level(f32),
    /// Along one of the yard's roads, down or up its curve.
    Along(Road),
}

/// A stretch of track from `x0` to `x1`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Run {
    x0: f32,
    x1: f32,
    line: Line,
    tag: &'static str,
    id: u32,
}

impl Run {
    fn y(&self, x: f32) -> f32 {
        match self.line {
            Line::Level(y) => y,
            Line::Along(road) => road.y(x).round(),
        }
    }
}

/// The part of the world in view, with a margin for what hangs into it.
fn view(world: &World) -> (f32, f32) {
    (world.camera_x() - 34.0, world.camera_x() + SCREEN_W + 34.0)
}

/// Every track laid: the sidings, and with the yard its spur, its curves off
/// the points and its holding track.
fn runs(world: &World) -> Vec<Run> {
    let mut all = Vec::new();
    if !world.port.rail() {
        return all;
    }
    let w = world.width();
    let (yard, east) = (world.port.yard(), world.port.east_open());
    let mut run = |x0: f32, x1: f32, line: Line, tag: &'static str, id: u32| all.push(Run { x0, x1, line, tag, id });
    if yard {
        run(SPUR_X0, SPUR_TURN, Line::Level(EAST_Y), "yard_rail", 0);
        run(SPUR_TURN, SPUR_JOIN, Line::Along(Road::Lead), "yard_rail", 1);
        run(POINTS_X, HOLD_FROM, Line::Along(Road::Hold), "yard_rail", 3);
        run(HOLD_FROM, HOLD_END + 4.0, Line::Level(HOLD_Y), "yard_rail", 4);
        if east {
            run(POINTS_X, EAST_FROM, Line::Along(Road::East), "yard_rail", 2);
        }
    }
    if east {
        // With the yard, the east siding starts at its points (M41).
        run(if yard { EAST_FROM } else { WEST }, w, Line::Level(TRACKS[1]), "siding", 1);
    }
    run(WEST, w, Line::Level(TRACKS[0]), "siding", 0);
    all
}

/// The tracks: all their ballast first, then the sleepers, then the rails,
/// so that where they meet each lies on the other's bed.
pub fn tracks(world: &World, d: &mut DrawList) {
    let runs = runs(world);
    let (from, to) = view(world);
    let columns = |r: &Run| (r.x0.max(from).floor() as i32)..(r.x1.min(to).ceil() as i32);
    const STONE: [Color; 3] = [pal::YARD_DARK, pal::YARD, pal::IRON];
    for r in &runs {
        let seed = 57 + r.id;
        if let Line::Level(y) = r.line {
            let w = r.x1 - r.x0;
            // The bed, its shoulders spilling into the grass, darker at its foot.
            d.noise(Rect::new(r.x0, y - 7.0, w, 1.0), &[pal::YARD_DARK, pal::GREEN_DARK], 2, seed).tag("ballast", r.id);
            d.noise(Rect::new(r.x0, y - 6.0, w, 9.0), &STONE, 2, seed).tag("ballast", r.id);
            d.noise(Rect::new(r.x0, y + 3.0, w, 1.0), &[pal::IRON_DARK, pal::YARD_DARK], 2, seed + 1).tag("ballast", r.id);
            d.noise(Rect::new(r.x0, y + 4.0, w, 1.0), &[pal::IRON_DARK, pal::GREEN_DARK], 2, seed + 2).tag("ballast", r.id);
        } else {
            for x in columns(r) {
                let y = r.y(x as f32);
                for k in 0..5 {
                    let color = STONE[(scene::hash(x as u32 / 2, k + 31) % 3) as usize];
                    d.rect(Rect::new(x as f32, y - 6.0 + 2.0 * k as f32, 1.0, 2.0), color).tag("ballast", r.id);
                }
            }
        }
    }
    for r in &runs {
        for x in columns(r).filter(|x| x.rem_euclid(5) == 1) {
            let (x, y) = (x as f32, r.y(x as f32));
            d.rect(Rect::new(x, y - 5.0, 2.0, 8.0), pal::PLANK_DARK).tag("sleeper", r.id);
            d.rect(Rect::new(x, y - 5.0, 2.0, 1.0), pal::PLANK).tag("sleeper", r.id);
        }
    }
    for r in &runs {
        rails(r, columns(r), pal::IRON_LIT, pal::HULL_DARK, r.tag, r.id, d);
    }
}

/// A stretch's two rails, the far one and the near one, each over its shade.
fn rails(r: &Run, columns: std::ops::Range<i32>, far: Color, near: Color, tag: &'static str, id: u32, d: &mut DrawList) {
    if let Line::Level(y) = r.line {
        for (dy, color) in [(-3.0, far), (0.0, near)] {
            d.line(vec2(r.x0, y + dy + 1.0), vec2(r.x1, y + dy + 1.0), pal::IRON_DARK).tag("rail_shade", id);
            d.line(vec2(r.x0, y + dy), vec2(r.x1, y + dy), color).tag(tag, id);
        }
        return;
    }
    for x in columns {
        let (x, y) = (x as f32, r.y(x as f32));
        for (dy, color) in [(-3.0, far), (0.0, near)] {
            d.rect(Rect::new(x, y + dy, 1.0, 1.0), color).tag(tag, id);
        }
    }
}

/// The way through the points to `road`, its rails lit in `color`.
pub fn route(road: Road, color: Color, d: &mut DrawList) {
    let r = Run { x0: ZONE_W - 6.0, x1: ZONE_E, line: Line::Along(road), tag: "points", id: 0 };
    rails(&r, (r.x0 as i32)..(r.x1 as i32), color, color, "points", 0, d);
}

/// The meadow from `top` to `bottom`, the port's width: grass in tiles, then
/// what grows in it, clear of the tracks.
pub fn meadow(world: &World, top: f32, bottom: f32, d: &mut DrawList) {
    let w = world.width();
    d.rect(Rect::new(WEST, top, w - WEST, bottom - top), pal::GREEN_DARK).tag("verge", 0);
    let (from, to) = view(world);
    let mut y = top;
    let mut row = 0;
    while y < bottom {
        // Each row set over from the last, so the tiles make no columns.
        let shift = (row * 11 % 32) as f32;
        let mut k = ((from.max(WEST) - WEST - shift) / 32.0).floor() as i32;
        while WEST + shift + (k as f32) * 32.0 < to.min(w) {
            let at = vec2(WEST + shift + k as f32 * 32.0, y);
            d.sprite("meadow", at).frame(scene::hash(k as u32, 83 + row) % 4).tag("meadow", 0);
            k += 1;
        }
        y += 16.0;
        row += 1;
    }
    // The road's edge, crumbling into the grass, and its shade.
    d.noise(Rect::new(WEST, top, w - WEST, 2.0), &[pal::YARD_DARK, pal::IRON_DARK, pal::GREEN_DARK], 2, 43).tag("verge", 1);
    let runs = runs(world);
    // Clear of every bed, for something `high` with its foot at `at`.
    let clear = |at: Vec2, high: f32| {
        !runs.iter().any(|r| {
            let y = r.y(at.x);
            at.x > r.x0 - 10.0 && at.x < r.x1 + 10.0 && at.y > y - 8.0 && at.y - high < y + 5.0
        })
    };
    let wind = life::wind(world);
    // Growing in order down the view, so what is nearer stands in front.
    let mut foot = top + 9.0;
    let mut row = 0u32;
    while foot < bottom - 4.0 {
        let step = 15.0;
        let first = ((from.max(WEST) - WEST) / step).floor() as u32;
        let last = ((to.min(w) - WEST) / step).ceil() as u32;
        for k in first..last {
            let h = scene::hash(k, 211 + row);
            let at = vec2(WEST + k as f32 * step + (h % 13) as f32, foot + ((h >> 5) % 5) as f32);
            // Flowers come in drifts, one kind to a stretch of the meadow.
            let drift = scene::hash(k / 7, 97 + row / 3);
            let look = (h >> 9) % 16;
            let frame = h >> 14;
            // Bushes keep to the fence, but for the odd one out in the grass.
            let bushes = if at.y > bottom - 20.0 { 3 } else { u32::from((h >> 20).is_multiple_of(3)) };
            match look {
                0 if at.y > bottom - 20.0 && at.y > top + 28.0 && clear(at, 24.0) => life::tree(d, at, h, world.frame, wind),
                _ if look < bushes && clear(at, 13.0) && at.y > top + 16.0 => {
                    d.sprite("bush", at + vec2(1.0, 1.0)).frame(frame % 3).blend(Blend::Darker);
                    d.sprite("bush", at).frame(frame % 3).tag("bush", k);
                }
                3..=6 if clear(at, 7.0) => {
                    // The long grass leans as each gust runs along the meadow.
                    let gust = engine::trig::sin(world.frame as f32 / 60.0 * (1.0 + wind) - at.x * 0.03);
                    let lean = if gust > 1.0 - 0.7 * wind { 1.0 } else { 0.0 };
                    d.sprite("tuft", at + vec2(lean, 0.0)).frame(frame % 3).tag("tuft", k);
                }
                7..=12 if !drift.is_multiple_of(3) && clear(at, 7.0) => {
                    d.sprite("flowers", at).frame((drift >> 4) % 4).tag("flowers", k);
                }
                _ => {}
            }
        }
        foot += 8.0;
        row += 1;
    }
    life::butterflies(world, top, bottom, d);
}
