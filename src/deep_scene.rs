//! Drawing deep water: the channel east of the box berth with its buoys, the
//! pilot's station, and the tug.

use engine::prelude::*;

use crate::World;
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
    let land = Rect::new(x0, QUAY_EDGE, w, world.bottom().max(crate::layout::gate::RAIL_BOTTOM) - QUAY_EDGE);
    let light = vec2(x1 - 30.0, QUAY_EDGE + 52.0);
    d.rect(land, pal::GREEN_DARK).tag("headland", 0);
    turf(land, QUAY_EDGE + 17.0, light, d);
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
    if (world.frame / 30).is_multiple_of(3) {
        d.circle(light + vec2(0.0, -30.0), 2.0, pal::YELLOW);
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

/// The headland below the wall from `top`: turf tiles, gorse in flower, and a
/// sandy footpath wandering along it out to the lighthouse at `light`.
fn turf(land: Rect, top: f32, light: Vec2, d: &mut DrawList) {
    let (x0, w, bottom) = (land.x, land.w, land.bottom());
    let mut y = top;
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
    for i in 0..(w / 30.0) as u32 {
        let k = scene::hash(i, 59);
        let at = vec2(x0 + (k % w as u32) as f32, top + 9.0 + ((k >> 10) % 54) as f32);
        if (at.y - light.y).abs() < 10.0 || (at.x - light.x).abs() < 18.0 && at.y < light.y + 8.0 {
            continue;
        }
        d.sprite("gorse", at + vec2(1.0, 2.0)).frame((k >> 20) % 3).blend(Blend::Darker);
        d.sprite("gorse", at).frame((k >> 20) % 3).tag("gorse", i);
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
    let flag = post + vec2(10.0, -14.0);
    d.rect(Rect::new(flag.x, flag.y - 10.0, 1.0, 10.0), pal::IRON_DARK).tag("pilot_station", 0);
    let wave = (world.frame / 15 % 2) as f32;
    d.rect(Rect::new(flag.x + 1.0, flag.y - 10.0, 3.0, 5.0 - wave), pal::HULL_LIT).tag("pilot_station", 0);
    d.rect(Rect::new(flag.x + 4.0, flag.y - 10.0 + wave, 3.0, 5.0 - wave), pal::RED).tag("pilot_station", 0);
    // The tug's stair, cut into the quay's edge.
    for k in 0..3 {
        let y = QUAY_EDGE + 1.0 + k as f32 * 2.0;
        let x = world.terminal.tug_stair().x;
        d.line(vec2(x - 4.0, y), vec2(x + 4.0, y), pal::IRON_DARK).tag("tug_stair", 0);
    }
}

/// The tug, and its skipper at the wheel.
pub fn tug(world: &World, d: &mut DrawList) {
    let tug = &world.terminal.tug;
    let p = tug.pos;
    let f = if tug.facing_left { -1.0 } else { 1.0 };
    d.sprite("tug", p + vec2(1.0, 2.0)).flip_x(tug.facing_left).blend(Blend::Darker);
    d.sprite("tug", p).flip_x(tug.facing_left).tag("tug", 0);
    if tug.speed() > 2.0 {
        let wiggle = (world.frame / 6 % 2) as f32;
        let stern = p + vec2(-9.0 * f, 0.0);
        d.line(stern, stern + vec2(-5.0 * f, -2.0 - wiggle), pal::FOAM);
        d.line(stern, stern + vec2(-5.0 * f, 2.0 + wiggle), pal::FOAM);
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
