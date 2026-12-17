//! The shunting yard as it is drawn (M41): its tracks, points and signal,
//! the sidings' marks, the goods train bringing a rake, the wagons and the
//! yard's engine.

use engine::prelude::*;

use crate::World;
use crate::layout::shunt::*;
use crate::scene::pal;
use crate::shunt::{Kind, Road, Supply};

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
        // On a low fire the smoke comes thin and pale.
        let k = (world.frame / 6 % 4) as f32;
        let puff = e + vec2(9.0 - k * 2.0 * y.engine.v.signum(), -20.0 - k * 2.0);
        let low = y.fire < world.tuning.shunt.low;
        let (r, color) = if low { (1.0 + k * 0.4, pal::HULL) } else { (2.0 + k * 0.6, pal::HULL_DARK) };
        d.circle(puff, r, color).tag("smoke", 0);
    }
    coal_stage(world, d);
    water_crane(world, d);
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

/// The coal stage at the spur's west end, south of it: a timber trestle
/// with coal heaped on its deck and a chute that drops over the engine's
/// cab while it takes on coal.
fn coal_stage(world: &World, d: &mut DrawList) {
    let y = EAST_Y;
    let coaling = world.yard.filling == Some(Supply::Coal);
    for x in [1.0, 7.0] {
        d.rect(Rect::new(x, y - 24.0, 2.0, 31.0), pal::PLANK_DARK).tag("coal_stage", 0);
    }
    d.line(vec2(2.0, y + 4.0), vec2(8.0, y - 20.0), pal::PLANK_DARK).tag("coal_stage", 0);
    d.rect(Rect::new(0.0, y - 27.0, 12.0, 3.0), pal::PLANK).tag("coal_stage", 0);
    d.rect(Rect::new(0.0, y - 27.0, 12.0, 1.0), pal::PLANK_LIT).tag("coal_stage", 0);
    // The heap on the deck.
    d.rect(Rect::new(1.0, y - 30.0, 9.0, 3.0), pal::INK).tag("coal", 0);
    d.rect(Rect::new(3.0, y - 32.0, 5.0, 2.0), pal::INK).tag("coal", 0);
    d.rect(Rect::new(4.0, y - 32.0, 1.0, 1.0), pal::IRON).tag("coal", 0);
    // The chute: up, or down over the cab with coal running from it.
    let end = if coaling { vec2(COAL_X - 9.0, y - 21.0) } else { vec2(15.0, y - 31.0) };
    d.line(vec2(11.0, y - 26.0), end, pal::IRON_LIT).tag("coal_chute", 0);
    d.line(vec2(11.0, y - 25.0), end + vec2(0.0, 1.0), pal::IRON_DARK).tag("coal_chute", 0);
    if coaling {
        for k in 0..3 {
            let fall = ((world.frame / 3 + k * 2) % 5) as f32;
            d.rect(Rect::new(end.x + (k as f32 - 1.0), end.y + 1.0 + fall, 1.0, 1.0), pal::INK).tag("coal", 1);
        }
    }
}

/// The water crane east of home, south of the spur: a post, its arm swung
/// along the track, or round over the engine's tank with its bag hanging
/// while it takes on water.
fn water_crane(world: &World, d: &mut DrawList) {
    let y = EAST_Y;
    let post = WATER_X + 17.0;
    let watering = world.yard.filling == Some(Supply::Water);
    d.rect(Rect::new(post - 2.0, y + 4.0, 5.0, 3.0), pal::IRON_DARK).tag("water_crane", 0);
    d.rect(Rect::new(post - 1.0, y - 25.0, 3.0, 30.0), pal::IRON).tag("water_crane", 0);
    d.rect(Rect::new(post - 1.0, y - 25.0, 1.0, 30.0), pal::IRON_LIT).tag("water_crane", 0);
    d.rect(Rect::new(post - 2.0, y - 27.0, 5.0, 2.0), pal::IRON_DARK).tag("water_crane", 0);
    let top = vec2(post, y - 26.0);
    if watering {
        // Swung over the tank's filler, the bag hanging into it.
        let over = vec2(WATER_X + 2.0, y - 24.0);
        d.line(top - vec2(0.0, 1.0), over - vec2(0.0, 1.0), pal::IRON_LIT).tag("water_arm", 0);
        d.line(top, over, pal::INK).tag("water_arm", 0);
        d.line(over, over + vec2(0.0, 9.0), pal::PLANK_DARK).tag("water_bag", 0);
        d.line(over + vec2(1.0, 1.0), over + vec2(1.0, 9.0), pal::PLANK).tag("water_bag", 0);
        let k = (world.frame / 4 % 3) as f32;
        d.rect(Rect::new(over.x - 1.0 + k, over.y + 10.0, 1.0, 1.0), pal::FOAM).tag("water_splash", 0);
    } else {
        // Swung back along the track, its bag tied up.
        d.line(top - vec2(0.0, 1.0), top + vec2(9.0, -3.0), pal::IRON_LIT).tag("water_arm", 0);
        d.line(top, top + vec2(9.0, -2.0), pal::INK).tag("water_arm", 0);
        d.line(top + vec2(9.0, -2.0), top + vec2(9.0, 3.0), pal::PLANK_DARK).tag("water_bag", 0);
    }
}
