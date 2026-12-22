//! The shunting yard as it is drawn (M41): its tracks, points and signal,
//! the sidings' marks, the goods train bringing a rake, the wagons and the
//! yard's engine.

use engine::prelude::*;

use crate::layout::shunt::*;
use crate::rail_scene;
use crate::scene::pal;
use crate::shunt::{Kind, Road, Supply};
use crate::worker::Hands;
use crate::{World, vehicles};

/// How far a wagon's or an engine's wheels roll for a quarter turn, a frame
/// of its sprite.
const WAGON_TURN: f32 = 3.0;
const ENGINE_TURN: f32 = 4.5;

/// The sprite frame that turns wheels by where the vehicle is.
fn turn(x: f32, step: f32) -> u32 {
    (x / step).floor().rem_euclid(4.0) as u32
}

/// Each track's own color: on its board by the points, its signal lamp, the
/// rails the points are set along, and the tags of the wagons bound for it.
pub fn road_color(road: Road) -> Color {
    match road {
        Road::Lead => pal::HULL_LIT,
        Road::Box => pal::YELLOW,
        Road::East => pal::RED_LIT,
        Road::Hold => pal::FOAM,
    }
}

/// The yard's ground, under everything on it: the buffer stops, the way the
/// points are set and their signal, each track's board, and the sidings'
/// marks.
pub fn ground(world: &World, d: &mut DrawList) {
    let east = world.port.east_open();
    let y = &world.yard;
    // Coal dust trodden in round the stage.
    d.noise(Rect::new(-6.0, EAST_Y + 5.0, 26.0, 4.0), &[pal::IRON_DARK, pal::GREEN_DARK], 2, 91).tag("coal_dust", 0);
    d.sprite("buffer_stop", vec2(SPUR_X0 + 1.0, EAST_Y)).flip_x(true).tag("buffer_stop", 0);
    d.sprite("buffer_stop", vec2(HOLD_END + 5.0, HOLD_Y)).tag("buffer_stop", 1);
    // The way through the points, in the color of the track they are set
    // for; a lever pulled and waiting blinks to the one asked for.
    let blink = (world.frame / 12).is_multiple_of(2);
    let shown = if blink { y.asked() } else { y.points };
    rail_scene::route(shown, road_color(shown), d);
    // The signal by the points: a lamp for each track, the set one lit.
    let post = vec2(POINTS_X - 20.0, LEAD_Y - 8.0);
    d.rect(Rect::new(post.x - 2.0, post.y - 1.0, 5.0, 2.0), pal::IRON_DARK).tag("signal", 0);
    d.rect(Rect::new(post.x, post.y - 12.0, 2.0, 12.0), pal::IRON_DARK).tag("signal", 0);
    d.rect(Rect::new(post.x, post.y - 12.0, 1.0, 12.0), pal::HULL_DARK).tag("signal", 0);
    let routes = crate::shunt::Yard::routes(east);
    let high = 4.0 * routes.len() as f32 + 1.0;
    let head = Rect::new(post.x - 3.0, post.y - 8.0 - high, 7.0, high + 1.0);
    d.rect(head, pal::INK).tag("signal", 0);
    d.rect(Rect::new(head.x, head.y - 1.0, head.w, 1.0), pal::HULL_DARK).tag("signal", 0);
    for (k, road) in routes.into_iter().enumerate() {
        let color = if road == shown { road_color(road) } else { pal::IRON_DARK };
        d.rect(Rect::new(head.x + 2.0, head.y + 1.0 + 4.0 * k as f32, 3.0, 3.0), color).tag("signal_lamp", k as u32);
        // Each track's board, past the points.
        let name = match road {
            Road::East => "EAST",
            Road::Hold => "HOLD",
            _ => "BOX",
        };
        let wide = 8.0 * name.len() as f32 + 2.0;
        let at = vec2(ZONE_E + 8.0, road.y(ZONE_E + 8.0) - 17.0);
        d.rect(Rect::new(at.x + 2.0, at.y + 9.0, 1.0, 2.0), pal::IRON_DARK).tag("road_board", k as u32);
        d.rect(Rect::new(at.x + wide - 3.0, at.y + 9.0, 1.0, 2.0), pal::IRON_DARK).tag("road_board", k as u32);
        d.rect(Rect::new(at.x, at.y - 1.0, wide, 10.0), pal::INK).tag("road_board", k as u32);
        d.text(at + vec2(1.0, 0.0), name, road_color(road)).tag("road_board", k as u32);
    }
    // Each siding's mark: where a cut's first wagon stands.
    for (b, x) in MARKS.iter().enumerate() {
        if b == 1 && !east {
            continue;
        }
        let y = Road::siding(b).y(*x);
        let at = vec2(x + WAGON_HALF + 3.0, y + 3.0);
        d.rect(Rect::new(at.x - 1.0, at.y - 17.0, 2.0, 17.0), pal::HULL_LIT).tag("mark", b as u32);
        // Red while an unsorted rake is pushed up to it: it takes none.
        let refused = world.yard.front_road() == Road::siding(b) && world.yard.unsorted().is_some();
        let board = if refused { pal::RED } else { pal::YELLOW };
        d.rect(Rect::new(at.x - 4.0, at.y - 21.0, 8.0, 6.0), board).tag("mark", b as u32);
        for k in 0..3 {
            d.rect(Rect::new(at.x - 1.0, at.y - 14.0 + 5.0 * k as f32, 2.0, 2.0), pal::RED);
        }
        d.rect(Rect::new(at.x - 2.0, at.y - 19.0, 4.0, 2.0), pal::INK);
    }
}

/// A vehicle's shade on the track, `half` its length each way.
fn shade(at: Vec2, half: f32, d: &mut DrawList) {
    d.rect(Rect::new(at.x - half + 1.0, at.y, 2.0 * half, 3.0), pal::INK).blend(Blend::Darker);
}

/// A wagon of `kind` with its middle on the rail at `at`.
pub fn wagon(kind: Kind, at: Vec2, id: u32, d: &mut DrawList) {
    let name = match kind {
        Kind::Flat => "wagon",
        Kind::Van => "van",
        Kind::Tank => "tank_wagon",
    };
    shade(at, WAGON_HALF, d);
    d.sprite(name, at - vec2(0.0, 1.0)).frame(turn(at.x, WAGON_TURN)).tag("wagon", id);
}

/// A mainline diesel with its middle on the rail at `at`, facing east or
/// `left`, its exhaust thicker while it is `going`.
pub fn loco(at: Vec2, left: bool, going: bool, frame: u64, tag: &'static str, id: u32, d: &mut DrawList) {
    shade(at, 15.0, d);
    d.sprite("loco", at - vec2(0.0, 1.0)).frame(turn(at.x, WAGON_TURN)).flip_x(left).tag(tag, id);
    let run = vehicles::Run { on: true, speed: if going { 30.0 } else { 0.0 }, top: 40.0 };
    let vel = vec2(if !going { 0.0 } else if left { -30.0 } else { 30.0 }, 0.0);
    vehicles::exhaust(d, vehicles::ahead(at, -1.0, -17.0, left), vel, run, frame, id, "exhaust", id);
}

/// The coupling between two wagons, or the engine and its first, at `x`.
fn coupling(x: f32, y: f32, d: &mut DrawList) {
    d.rect(Rect::new(x - 2.0, y - 5.0, 4.0, 1.0), pal::INK).tag("coupling", 0);
}

/// The goods train and its rake, the wagons on the yard's tracks, and the
/// engine with its smoke and steam.
pub fn draw(world: &World, d: &mut DrawList) {
    let y = &world.yard;
    if let Some(g) = &y.goods {
        loco(vec2(g.x, LEAD_Y), g.leaving, true, world.frame, "goods", g.rake, d);
        if !g.leaving {
            for (k, kind) in g.kinds.iter().enumerate() {
                wagon(*kind, vec2(g.wagon_x(k), LEAD_Y), k as u32, d);
                coupling(g.wagon_x(k) - 14.0, LEAD_Y, d);
            }
        }
    }
    for w in &y.wagons {
        wagon(w.kind, w.pos(), w.id, d);
        if w.hooked {
            coupling(w.x - 14.0, w.pos().y, d);
        }
        if w.rough {
            // A dented buffer, so a rough shunt shows.
            d.rect(Rect::new(w.x - 13.0, w.pos().y - 5.0, 2.0, 2.0), pal::RED).tag("rough", w.id);
        }
    }
    let e = y.engine.pos();
    let driver = world.workers().into_iter().find(|w| w.hands == Hands::Shunter);
    let left = driver.is_some_and(|w| w.facing_left);
    shade(e, ENGINE_HALF, d);
    d.sprite("tank_engine", e - vec2(0.0, 1.0)).frame(turn(e.x, ENGINE_TURN)).tag("yard_engine", 0);
    smoke(world, driver.is_some(), d);
    coal_stage(world, d);
    water_crane(world, d);
    // Whoever drives it, in its cab.
    let cab = e + vec2(-9.0, -6.0);
    for (k, hire) in world.hires.iter().enumerate() {
        if hire.worker.hands == Hands::Shunter {
            d.sprite("hire", cab).frame(0).flip_x(left).tag("hire", k as u32);
        }
    }
    if world.worker.hands == Hands::Shunter {
        d.sprite("worker", cab).frame(0).flip_x(left).tag("worker", 0);
        tags(world, d);
    }
}

/// While you drive, where each wagon yet to be sorted is bound: a tag over
/// it in its track's color, on the lead or a wrong track, and a bar over those the next Z sends off.
fn tags(world: &World, d: &mut DrawList) {
    let y = &world.yard;
    let cut = y.cut();
    for (k, w) in y.wagons.iter().enumerate() {
        if w.road == w.home() {
            continue;
        }
        let half = if cut.contains(&k) { 12.0 } else { 2.0 };
        let at = vec2(w.x.round(), w.pos().y - 20.0);
        d.rect(Rect::new(at.x - half - 1.0, at.y - 1.0, 2.0 * half + 2.0, 4.0), pal::INK).tag("bound", w.id);
        d.rect(Rect::new(at.x - half, at.y, 2.0 * half, 2.0), road_color(w.home())).tag("bound", w.id);
    }
}

/// How long a puff of the engine's smoke lasts, in steps.
const SMOKE_LIFE: u64 = 56;

/// The yard engine's smoke, left behind over the yard as it goes: in quick
/// thick puffs as it works, a wisp while it stands with someone aboard, thin
/// and pale on a low fire; and steam at its cylinders as it starts away.
fn smoke(world: &World, manned: bool, d: &mut DrawList) {
    let y = &world.yard;
    let (e, v) = (y.engine.pos(), y.engine.v);
    let moving = v.abs() > 1.0;
    if !manned && !moving {
        return;
    }
    let low = y.fire < world.tuning.shunt.low;
    let gap: u64 = if !moving { 28 } else if v.abs() > 20.0 { 7 } else { 11 };
    let chimney = e + vec2(9.0, -19.0);
    // The oldest first, so the fresh smoke is drawn over it.
    let first = world.frame % gap;
    let puffs = (SMOKE_LIFE - 1 - first) / gap;
    for k in (0..=puffs).rev() {
        let age = first + k * gap;
        let (t, old) = (age as f32 * DT, age as f32 / SMOKE_LIFE as f32);
        let at = chimney + vec2(4.0 * t - v * t, -20.0 * t + 5.0 * t * t);
        let size = if moving && !low { 1.5 + 3.0 * old } else { 1.0 + 1.5 * old };
        if old < 0.3 {
            d.circle(at, size, if low { pal::HULL } else { pal::IRON }).tag("smoke", 0);
        } else if old < 0.6 {
            d.circle(at, size, if low { pal::HULL_LIT } else { pal::HULL_DARK }).tag("smoke", 0);
        } else {
            d.circle(at, size, pal::HULL_DARK).blend(Blend::Lighter).tag("smoke", 0);
        }
    }
    if moving && v.abs() < 9.0 {
        let k = (world.frame / 4 % 4) as f32;
        d.circle(e + vec2(12.0 + k * 1.5, -1.0 - k), 1.0 + k * 0.5, pal::HULL_LIT).tag("steam", 0);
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
