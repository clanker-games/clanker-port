//! Drawing deep water: the channel east of the box berth with its buoys, the
//! pilot's station, and the tug.

use engine::prelude::*;

use crate::World;
use crate::layout::deep::{CHANNEL_W, CHANNEL_X0, NORTH_BANK, PILOT_STATION, SOUTH_BANK, TUG_STAIR, TURN};
use crate::layout::QUAY_EDGE;
use crate::scene::pal;
use crate::terminal::Phase;

/// The channel's water, its banks' buoys and the breakwater south of it.
pub fn ground(world: &World, d: &mut DrawList) {
    let x0 = CHANNEL_X0;
    let w = CHANNEL_W - x0;
    d.noise(Rect::new(x0, 0.0, w, QUAY_EDGE), &[pal::DEEP, pal::WATER], 24, 11).octaves(2);
    // The shallows outside the south bank, then the breakwater.
    d.rect(Rect::new(x0, SOUTH_BANK + 6.0, w, QUAY_EDGE - SOUTH_BANK - 6.0), pal::SHALLOW).blend(Blend::Lighter);
    let rocks = Rect::new(x0, QUAY_EDGE, w, CANVAS_H as f32 - QUAY_EDGE);
    d.noise(rocks, &[pal::YARD_DARK, pal::NIGHT, pal::YARD], 6, 31);
    for i in 0..8u32 {
        let row = 10.0 + (i * 23 % 62) as f32;
        let span = w as u64 + 40;
        let x = x0 + ((u64::from(i) * 47 + span * 4 - (world.frame * u64::from(2 + i % 3) / 12) % span) % span) as f32 - 20.0;
        d.line(vec2(x, row), vec2(x + 6.0, row), if i % 3 == 0 { pal::FOAM } else { pal::SHALLOW });
    }
    // Buoys along each bank: green to the north, red to the south, bobbing.
    let mut k = 0;
    let mut x = x0 + 16.0;
    while x < CHANNEL_W {
        let bob = ((world.frame / 20 + k) % 2) as f32;
        d.circle(vec2(x, NORTH_BANK + bob), 2.5, pal::GREEN).tag("buoy", k as u32);
        d.circle(vec2(x, SOUTH_BANK + bob), 2.5, pal::RED).tag("buoy", 100 + k as u32);
        k += 1;
        x += 64.0;
    }
    // The turning mark off the berth, where the pilot stops the ship: two
    // yellow buoys north of where its middle should lie.
    for (k, dx) in [-18.0f32, 18.0].iter().enumerate() {
        let bob = ((world.frame / 20 + k as u64) % 2) as f32;
        d.circle(vec2(TURN.x + dx, NORTH_BANK + bob), 2.5, pal::YELLOW).tag("turn_buoy", k as u32);
    }
    // The pilot's station: a post with its flag, at the quay's east end.
    let post = PILOT_STATION + vec2(10.0, -2.0);
    d.rect(Rect::new(post.x, post.y - 16.0, 2.0, 16.0), pal::HULL_LIT).tag("pilot_station", 0);
    d.rect(Rect::new(post.x + 2.0, post.y - 16.0, 4.0, 6.0), pal::HULL_LIT).tag("pilot_station", 0);
    d.rect(Rect::new(post.x + 6.0, post.y - 16.0, 4.0, 6.0), pal::RED).tag("pilot_station", 0);
    // The tug's stair, cut into the quay's edge.
    for k in 0..3 {
        let y = QUAY_EDGE + 1.0 + k as f32 * 2.0;
        d.line(vec2(TUG_STAIR.x - 4.0, y), vec2(TUG_STAIR.x + 4.0, y), pal::IRON_DARK).tag("tug_stair", 0);
    }
}

/// The tug, and its skipper at the wheel.
pub fn tug(world: &World, d: &mut DrawList) {
    let tug = &world.terminal.tug;
    let p = tug.pos;
    let f = if tug.facing_left { -1.0 } else { 1.0 };
    let hull = [p + vec2(-8.0 * f, -4.0), p + vec2(6.0 * f, -4.0), p + vec2(9.0 * f, 0.0), p + vec2(6.0 * f, 4.0), p + vec2(-8.0 * f, 4.0)];
    let shadow: Vec<Vec2> = hull.iter().map(|v| *v + vec2(1.0, 2.0)).collect();
    d.polygon(&shadow, pal::INK).blend(Blend::Darker);
    d.polygon(&hull, pal::RED).tag("tug", 0);
    // Its fender, a black rim round the bow, and the wheelhouse.
    d.line(p + vec2(6.0 * f, -4.0), p + vec2(9.0 * f, 0.0), pal::INK).tag("tug", 0);
    d.line(p + vec2(9.0 * f, 0.0), p + vec2(6.0 * f, 4.0), pal::INK).tag("tug", 0);
    d.rect(Rect::centered(p + vec2(-2.0 * f, -2.0), 6.0, 5.0), pal::HULL_LIT).tag("tug", 0);
    d.rect(Rect::centered(p + vec2(-2.0 * f, -4.0), 4.0, 1.0), pal::NIGHT).tag("tug", 0);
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
