//! The shunting yard as it is drawn (M41): its tracks, points and signal,
//! the sidings' marks, the goods train bringing a rake, the wagons and the
//! yard's engine.

use engine::prelude::*;

use crate::World;
use crate::layout::shunt::*;
use crate::scene::pal;
use crate::shunt::{Kind, Road};

/// A stretch of track from `a` to `b`: ballast under level track, then the
/// two rails.
fn track(a: Vec2, b: Vec2, id: u32, d: &mut DrawList) {
    if (a.y - b.y).abs() < 0.5 {
        let bed = Rect::new(a.x, a.y - 5.0, b.x - a.x, 8.0);
        d.noise(bed, &[pal::YARD_DARK, pal::YARD, pal::IRON], 3, 71 + id).tag("yard_track", id);
        let mut x = a.x + 1.0;
        while x < b.x {
            d.line(vec2(x, a.y - 3.0), vec2(x, a.y + 1.0), pal::PLANK_DARK);
            x += 5.0;
        }
    } else {
        // Down a slope the sleepers follow the rails.
        let steps = ((b.x - a.x) / 5.0).ceil() as i32;
        for k in 0..steps {
            let at = a + (b - a) * (k as f32 / steps as f32);
            d.rect(Rect::new(at.x - 1.0, at.y - 4.0, 3.0, 6.0), pal::YARD_DARK);
            d.line(vec2(at.x, at.y - 3.0), vec2(at.x, at.y + 1.0), pal::PLANK_DARK);
        }
    }
    d.line(a - vec2(0.0, 3.0), b - vec2(0.0, 3.0), pal::IRON_LIT).tag("yard_rail", id);
    d.line(a, b, pal::HULL_DARK).tag("yard_rail", id);
}

/// A buffer stop at the end of a track, facing `dir`.
fn buffer_stop(at: Vec2, dir: f32, d: &mut DrawList) {
    d.rect(Rect::new(at.x - 2.0, at.y - 7.0, 4.0, 7.0), pal::RED_DARK).tag("buffer_stop", 0);
    d.rect(Rect::new(at.x - 3.0, at.y - 6.0, 6.0, 2.0), pal::RED).tag("buffer_stop", 0);
    d.rect(Rect::new(at.x + dir * 3.0 - 1.0, at.y - 6.0, 2.0, 2.0), pal::YELLOW).tag("buffer_stop", 0);
}

/// The yard's tracks, under everything on them: the engine's spur, the
/// east siding's and the holding track's lines down from the points, the
/// points' blades and signal, and each siding's mark.
pub fn ground(world: &World, d: &mut DrawList) {
    let east = world.port.east_open();
    // The spur, and its curve up to the lead.
    track(vec2(SPUR_X0, EAST_Y), vec2(SPUR_TURN, EAST_Y), 0, d);
    track(vec2(SPUR_TURN, EAST_Y), vec2(SPUR_JOIN, LEAD_Y), 1, d);
    buffer_stop(vec2(SPUR_X0 + 2.0, EAST_Y), -1.0, d);
    if east {
        track(vec2(POINTS_X, LEAD_Y), vec2(EAST_FROM, EAST_Y), 2, d);
    }
    track(vec2(POINTS_X, LEAD_Y), vec2(HOLD_FROM, HOLD_Y), 3, d);
    track(vec2(HOLD_FROM, HOLD_Y), vec2(HOLD_END + 6.0, HOLD_Y), 4, d);
    buffer_stop(vec2(HOLD_END + 2.0, HOLD_Y), 1.0, d);
    // The points' blades, lit along the way they are set.
    let y = world.yard.points.y(POINTS_X + 24.0);
    d.line(vec2(POINTS_X - 4.0, LEAD_Y - 1.0), vec2(POINTS_X + 24.0, y - 1.0), pal::YELLOW).tag("points", 0);
    // The signal by the points: a lamp for each track, the set one green.
    let post = vec2(POINTS_X - 18.0, LEAD_Y - 8.0);
    d.rect(Rect::new(post.x, post.y - 16.0, 1.0, 16.0), pal::IRON_DARK).tag("signal", 0);
    d.rect(Rect::new(post.x - 3.0, post.y - 20.0, 7.0, 13.0), pal::INK).tag("signal", 0);
    for (k, road) in crate::shunt::Road::ROUTES.into_iter().enumerate() {
        if road == Road::East && !east {
            continue;
        }
        let set = world.yard.points == road;
        let color = if set { pal::GREEN_LIT } else { pal::RED_DARK };
        d.rect(Rect::new(post.x - 1.0, post.y - 18.0 + 4.0 * k as f32, 3.0, 3.0), color).tag("signal_lamp", k as u32);
    }
    // Each siding's mark: where a cut's first wagon stands.
    for (b, x) in MARKS.iter().enumerate() {
        if b == 1 && !east {
            continue;
        }
        let y = Road::siding(b).y(*x);
        let at = vec2(x + WAGON_HALF + 3.0, y + 3.0);
        d.rect(Rect::new(at.x - 1.0, at.y - 12.0, 2.0, 12.0), pal::HULL_LIT).tag("mark", b as u32);
        d.rect(Rect::new(at.x - 3.0, at.y - 14.0, 6.0, 4.0), pal::YELLOW).tag("mark", b as u32);
    }
}

/// A wagon of `kind` with its middle on the rail at `at`.
pub fn wagon(kind: Kind, at: Vec2, id: u32, d: &mut DrawList) {
    let name = match kind {
        Kind::Flat => "wagon",
        Kind::Van => "van",
        Kind::Tank => "tank_wagon",
    };
    d.sprite(name, at - vec2(0.0, 1.0)).tag("wagon", id);
}

/// The goods train and its rake, the wagons on the yard's tracks, and the
/// engine with a puff of smoke as it works.
pub fn draw(world: &World, d: &mut DrawList) {
    let y = &world.yard;
    if let Some(g) = &y.goods {
        d.sprite("loco", vec2(g.x, LEAD_Y - 1.0)).flip_x(g.leaving).tag("goods", g.rake);
        if !g.leaving {
            for (k, kind) in g.kinds.iter().enumerate() {
                wagon(*kind, vec2(g.wagon_x(k), LEAD_Y), k as u32, d);
            }
        }
    }
    for w in &y.wagons {
        wagon(w.kind, w.pos(), w.id, d);
        if w.rough {
            // A dented buffer, so a rough shunt shows.
            d.rect(Rect::new(w.x - 13.0, w.pos().y - 5.0, 2.0, 2.0), pal::RED).tag("rough", w.id);
        }
    }
    let e = y.engine.pos();
    let left = world.workers().iter().any(|w| w.hands == crate::worker::Hands::Shunter && w.facing_left);
    d.sprite("tank_engine", e - vec2(0.0, 1.0)).tag("yard_engine", 0);
    if y.engine.v.abs() > 1.0 {
        let k = (world.frame / 6 % 4) as f32;
        let puff = e + vec2(9.0 - k * 2.0 * y.engine.v.signum(), -20.0 - k * 2.0);
        d.circle(puff, 2.0 + k * 0.6, pal::HULL_DARK).tag("smoke", 0);
    }
    // Whoever drives it, in its cab.
    let cab = e + vec2(-9.0, -6.0);
    for (k, hire) in world.hires.iter().enumerate() {
        if hire.worker.hands == crate::worker::Hands::Shunter {
            d.sprite("hire", cab).frame(0).flip_x(left).tag("hire", k as u32);
        }
    }
    if world.worker.hands == crate::worker::Hands::Shunter {
        d.sprite("worker", cab).frame(0).flip_x(left).tag("worker", 0);
    }
}
