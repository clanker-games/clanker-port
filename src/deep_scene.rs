//! Drawing deep water: the channel east of the box berth with its buoys, the
//! pilot's station, and the tug.

use engine::prelude::*;

use crate::{World, life};
use crate::layout::deep::{CHANNEL_W, CHANNEL_X0, NORTH_BANK, PILOT_STATION, SOUTH_BANK, TURN};
use crate::layout::QUAY_EDGE;
use crate::scene::{self, pal};
use crate::terminal::Phase;

/// The channel's water, its banks' buoys and the breakwater south of it,
/// then the berth's turning mark, pilot station and tug stair. With the east
/// berth open the channel starts east of it.
pub fn ground(world: &World, d: &mut DrawList) {
    let x0 = if world.port.east_open() { world.terminal.channel_x0() } else { CHANNEL_X0 };
    channel(world, x0, world.width().max(CHANNEL_W), d);
    fixtures(world, d);
}

/// The channel from `x0` to `x1`.
fn channel(world: &World, x0: f32, x1: f32, d: &mut DrawList) {
    let w = x1 - x0;
    scene::water(world.frame, x0, x1, QUAY_EDGE, 11, d);
    // The shallows outside the south bank, then the headland: a band of rocks,
    // a concrete wall along its top, and grass behind with the lighthouse.
    d.rect(Rect::new(x0, SOUTH_BANK + 6.0, w, QUAY_EDGE - SOUTH_BANK - 6.0), pal::SHALLOW).blend(Blend::Lighter);
    // With the truck gate, the road and what lies south of it run on east past
    // the headland's foot.
    let foot = if world.port.gate() {
        crate::layout::gate::ROAD_Y - 10.0
    } else {
        world.bottom().max(crate::layout::gate::RAIL_BOTTOM)
    };
    let land = Rect::new(x0, QUAY_EDGE, w, foot - QUAY_EDGE);
    let light = vec2(x1 - 30.0, QUAY_EDGE + 52.0);
    d.rect(land, pal::GREEN_DARK).tag("headland", 0);
    turf(land, QUAY_EDGE + 17.0, light, world.frame, life::wind(world), d);
    d.rect(Rect::new(x0, QUAY_EDGE, w, 8.0), pal::YARD_DARK);
    let wall = Rect::new(x0, QUAY_EDGE + 8.0, w, 9.0);
    d.rect(Rect::new(wall.x, wall.y + 2.0, wall.w, wall.h), pal::INK).blend(Blend::Darker);
    d.rect(wall, pal::YARD).tag("headland", 0);
    d.line(vec2(wall.x, wall.y), vec2(wall.right(), wall.y), pal::YARD_LIT).tag("headland", 0);
    d.line(vec2(wall.x, wall.bottom() - 1.0), vec2(wall.right(), wall.bottom() - 1.0), pal::YARD_DARK).tag("headland", 0);
    let mut x = x0;
    while x < x1 {
        d.line(vec2(x, wall.y + 1.0), vec2(x, wall.bottom() - 2.0), pal::YARD_DARK).tag("headland", 0);
        x += 24.0;
    }
    // The rocks along the water, in a staggered row.
    let mut k = 0u32;
    let mut x = x0 - 6.0;
    while x < x1 + 12.0 {
        let h = scene::hash(k, 53);
        let (name, step) = match h % 3 {
            0 => ("rock_big", 20.0),
            1 => ("rock_mid", 14.0),
            _ => ("rock_small", 9.0),
        };
        let at = vec2(x, QUAY_EDGE + 2.0 + ((h >> 4) % 4) as f32);
        d.sprite(name, at + vec2(1.0, 2.0)).frame((h >> 8) % 3).blend(Blend::Darker);
        d.sprite(name, at).frame((h >> 8) % 3).tag("breakwater", k);
        x += step;
        k += 1;
    }
    // Foam where the swell meets the rocks.
    for i in 0..10u32 {
        let k = scene::hash(i, 61);
        let x = x0 + (k % w as u32) as f32;
        let on = !(world.frame / 24 + u64::from(k >> 6) % 4).is_multiple_of(4);
        if on {
            d.line(vec2(x, QUAY_EDGE - 1.0), vec2(x + 4.0, QUAY_EDGE - 1.0), pal::FOAM);
        }
    }
    // The paved round the lighthouse stands on, where the footpath ends.
    for (dx, dy, w, h, color) in [(-7.0, -3.0, 20.0, 6.0, pal::YARD_DARK), (-9.0, -2.0, 24.0, 4.0, pal::YARD_DARK), (-6.0, -3.0, 18.0, 5.0, pal::YARD), (-8.0, -2.0, 22.0, 3.0, pal::YARD)] {
        d.rect(Rect::new(light.x + dx, light.y + dy, w, h), color).tag("headland", 0);
    }
    d.rect(Rect::new(light.x - 4.0, light.y - 2.0, 14.0, 4.0), pal::INK).blend(Blend::Darker);
    d.sprite("lighthouse", light).tag("lighthouse", 0);
    // Its lens turns: a glint sweeps across the lantern, and the lamp blazes
    // as it faces you.
    let round = world.frame % LENS;
    let lens = light + vec2(0.0, -30.0);
    if round < 8 {
        d.circle(lens, 3.0, pal::HULL_LIT).tag("lighthouse_lamp", 0);
        d.circle(lens, 1.0, pal::YELLOW).tag("lighthouse_lamp", 0);
    } else if round < 40 {
        d.rect(Rect::new(lens.x - 3.0 + ((round - 8) / 6) as f32, lens.y - 1.0, 1.0, 3.0), pal::HULL_LIT).tag("lighthouse_lamp", 0);
    }
    // Buoys along each bank: green to the north, red to the south, bobbing.
    let mut k = 0;
    let mut x = x0 + 16.0;
    while x < x1 {
        let bob = ((world.frame / 20 + k) % 2) as f32;
        for (y, look, id) in [(NORTH_BANK, 0, k as u32), (SOUTH_BANK, 1, 100 + k as u32)] {
            d.sprite("buoy", vec2(x + 1.0, y + 2.0)).frame(look).blend(Blend::Darker);
            d.sprite("buoy", vec2(x, y + bob)).frame(look).tag("buoy", id);
        }
        k += 1;
        x += 64.0;
    }
}

/// Steps for the lighthouse's lens to go round once.
pub const LENS: u64 = 150;

/// Where the lighthouse's lamp is, once the channel is dredged.
pub fn lighthouse(world: &World) -> Option<Vec2> {
    world.port.panamax().then(|| vec2(world.width().max(CHANNEL_W) - 30.0, QUAY_EDGE + 22.0))
}

/// The headland below the wall from `top`: turf tiles, gorse in flower, and a
/// sandy footpath wandering along it out to the lighthouse at `light`.
fn turf(land: Rect, top: f32, light: Vec2, frame: u64, wind: f32, d: &mut DrawList) {
    let (x0, w, bottom) = (land.x, land.w, land.bottom());
    // Laid up from the foot, so the last row ends where the land does; the wall
    // is drawn over whatever the first has to spare.
    let mut y = bottom - 16.0 * ((bottom - top) / 16.0).ceil();
    while y < bottom {
        let mut x = x0;
        while x < x0 + w {
            d.sprite("turf", vec2(x, y)).frame(scene::hash(x as u32 / 32, y as u32) % 4).tag("headland", 0);
            x += 32.0;
        }
        y += 16.0;
    }
    // The wall's shade on the grass.
    d.rect(Rect::new(x0, top, w, 2.0), pal::INK).blend(Blend::Darker);
    // The footpath, its lower edge worn darker, with a few pebbles in it.
    let path_y = |x: f32| {
        let phase = ((x - x0) as u32 / 4) % 24;
        light.y - 4.0 + (if phase < 12 { phase } else { 24 - phase } as f32 / 4.0).round()
    };
    let mut x = x0;
    while x < light.x - 6.0 {
        let y = path_y(x);
        d.rect(Rect::new(x, y + 1.0, 4.0, 3.0), pal::PLANK).tag("footpath", 0);
        d.rect(Rect::new(x, y, 4.0, 3.0), pal::PLANK_LIT).tag("footpath", 0);
        x += 4.0;
    }
    for i in 0..(w / 10.0) as u32 {
        let k = scene::hash(i, 47);
        let px = x0 + (k % w as u32) as f32;
        if px < light.x - 8.0 {
            let at = vec2(px, path_y(px) + 1.0 + ((k >> 12) % 2) as f32);
            d.line(at, at, if (k >> 14).is_multiple_of(2) { pal::ROPE } else { pal::PLANK });
        }
    }
    // Gorse, clear of the path and the lighthouse.
    let deep = (bottom - top - 18.0).max(1.0);
    for i in 0..(w * deep / 900.0) as u32 {
        let h = scene::hash(i, 151);
        let at = vec2(x0 + (h % w as u32) as f32, top + 10.0 + ((h >> 11) as f32 % deep));
        if (at.y - light.y).abs() < 7.0 || (at.x - light.x).abs() < 14.0 && (at.y - light.y).abs() < 14.0 {
            continue;
        }
        if (h >> 5).is_multiple_of(3) {
            let drift = scene::hash((at.x / 90.0) as u32, 157);
            d.sprite("flowers", at).frame(drift % 4).tag("headland", 1);
        } else {
            d.sprite("tuft", at).frame((h >> 7) % 3).tag("headland", 1);
        }
    }
    // Trees and gorse, what is further down the view in front.
    let mut plants: Vec<(Vec2, u32, bool)> = Vec::new();
    for i in 0..(w * deep / 1700.0) as u32 {
        let k = scene::hash(i, 59);
        let at = vec2(x0 + (k % w as u32) as f32, top + 9.0 + ((k >> 10) as f32 % (deep - 6.0)));
        // One in three is a tree: behind the path, its crown over the wall's
        // foot, or well below it.
        if (k >> 6).is_multiple_of(3) && (at.x - light.x).abs() > 26.0 {
            let foot = if at.y < light.y { light.y - 9.0 } else { at.y.max(light.y + 32.0) };
            plants.push((vec2(at.x, foot), k, true));
            continue;
        }
        if (at.y - light.y).abs() < 10.0 || (at.x - light.x).abs() < 18.0 && at.y < light.y + 8.0 {
            continue;
        }
        plants.push((at, k, false));
    }
    plants.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
    for (i, (at, k, tree)) in plants.into_iter().enumerate() {
        if tree {
            life::tree(d, at, k, frame, wind);
        } else {
            d.sprite("gorse", at + vec2(1.0, 2.0)).frame((k >> 20) % 3).blend(Blend::Darker);
            d.sprite("gorse", at).frame((k >> 20) % 3).tag("gorse", i as u32);
        }
    }
}

/// The berth's turning mark, pilot station and tug stair.
pub fn fixtures(world: &World, d: &mut DrawList) {
    // The turning mark off the berth, where the pilot stops the ship: two
    // yellow buoys north of where its middle should lie, as far apart as it
    // may stop off it.
    let reach = world.tuning.pilot.reach;
    for (k, dx) in [-reach, reach].iter().enumerate() {
        let bob = ((world.frame / 20 + k as u64) % 2) as f32;
        let at = vec2(TURN.x + dx, NORTH_BANK);
        d.sprite("buoy", at + vec2(1.0, 2.0)).frame(2).blend(Blend::Darker);
        d.sprite("buoy", at + vec2(0.0, bob)).frame(2).tag("turn_buoy", k as u32);
    }
    // The pilot's station: a post with its flag, at the quay's east end.
    let post = PILOT_STATION + vec2(10.0, -2.0);
    d.rect(Rect::new(post.x - 6.0, post.y - 1.0, 18.0, 4.0), pal::INK).blend(Blend::Darker);
    d.sprite("pilot_hut", post + vec2(2.0, 0.0)).tag("pilot_station", 0);
    // The pilots' flag, white by the staff and red beyond it.
    let flag = post + vec2(9.0, -10.0);
    d.rect(Rect::new(flag.x, flag.y - 14.0, 1.0, 14.0), pal::IRON_LIT).tag("pilot_station", 0);
    life::flag(d, flag - vec2(0.0, 14.0), vec2(10.0, 6.0), world.frame, life::wind(world), "pilot_station", 0, |x, _| {
        if x < 5 { pal::HULL_LIT } else { pal::RED }
    });
    // The tug's stair, cut into the quay's edge.
    d.sprite("stair", vec2(world.terminal.tug_stair().x, QUAY_EDGE - 1.0)).tag("tug_stair", 0);
}

/// The tug, and its skipper at the wheel.
pub fn tug(world: &World, d: &mut DrawList) {
    let tug = &world.terminal.tug;
    let p = tug.pos;
    let f = if tug.facing_left { -1.0 } else { 1.0 };
    d.sprite("tug", p + vec2(1.0, 2.0)).flip_x(tug.facing_left).blend(Blend::Darker);
    d.sprite("tug", p).flip_x(tug.facing_left).tag("tug", 0);
    let back = vec2(-f, 0.0);
    life::wake(d, p + back * 10.0, back, 6.0, tug.speed(), world.frame, 200);
    life::bow_wave(d, p - back * 11.0, back * -1.0, 6.0, tug.speed(), world.frame, 200);
    if world.workers().iter().any(|w| w.hands == crate::worker::Hands::Tug) {
        // Its stack smokes, thick while it works, and the screw churns the
        // water white where it shoves without getting far.
        life::funnel(d, p + vec2(-3.0 * f, -3.0), vec2(tug.speed() * f, 0.0), tug.speed() > 1.0, world, 200);
        let pushing = world.terminal.feeders.iter().any(|s| s.phase == Phase::Turning && s.push.length() + s.torque.abs() > 0.0);
        if pushing {
            life::wake(d, p + back * 10.0, back, 5.0, 24.0, world.frame, 201);
        }
    }
}

/// Where the Panamax waiting for the tug should lie: a dashed mark at the
/// fenders.
pub fn berth_mark(world: &World, d: &mut DrawList) {
    let Some(ship) = world.terminal.feeders.iter().find(|f| f.phase == Phase::Turning) else {
        return;
    };
    let h = ship.class.half();
    let b = ship.class.berth();
    let y = b.y + h.y + 1.0;
    let mut x = b.x - h.x;
    while x < b.x + h.x {
        d.line(vec2(x, y), vec2(x + 6.0, y), pal::YELLOW).tag("berth_mark", ship.id);
        x += 12.0;
    }
}
