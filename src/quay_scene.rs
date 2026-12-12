//! The small quay as it is drawn: its concrete and yard, the breakwater
//! between it and the pier, the coasters, the pallets and the forklift; and,
//! once built, the warehouse south of the yard and the truck at its dock.

use engine::prelude::*;

use crate::World;
use crate::forklift::{self, FORKS, Spot};
use crate::layout::warehouse::{DOOR, SHED};
use crate::layout::{APRON, LOCKS, PORT_W, QUAY_BOTTOM, QUAY_EDGE, SCREEN_W, YARD_SLOTS};
use crate::quay::{self, Coaster, Phase};
use crate::scene::{self, pal};

/// Water, the concrete quay and the yard, right of the pier.
pub fn ground(world: &World, d: &mut DrawList) {
    scene::water(world.frame, SCREEN_W, PORT_W, QUAY_EDGE, 13, d);
    scene::lapping(world.frame, SCREEN_W, PORT_W, d);
    scene::edge_tiles("apron", 3, SCREEN_W, PORT_W, 40.0, d);
    scene::fenders(SCREEN_W + 20.0, PORT_W, d);
    scene::paving(SCREEN_W, PORT_W, QUAY_BOTTOM, d);
    d.rect(Rect::new(SCREEN_W, QUAY_BOTTOM, PORT_W - SCREEN_W, 1.0), pal::NIGHT);
    // The seam between the pier's planks and the quay's concrete.
    d.rect(Rect::new(SCREEN_W, QUAY_EDGE, 2.0, QUAY_BOTTOM - QUAY_EDGE), pal::NIGHT);
    for (sprite, frame, at) in [("lamp", 0, vec2(392.0, 127.0)), ("drum", 1, vec2(626.0, 164.0)), ("crate", 0, vec2(616.0, 170.0))] {
        d.rect(Rect::new(at.x - 3.0, at.y - 1.0, 8.0, 2.0), pal::INK).blend(Blend::Darker);
        d.sprite(sprite, at).frame(frame);
    }
}

/// The breakwater's boulders: which size, which of its frames, and where,
/// back to front.
const ROCKS: [(&str, u32, f32, f32); 17] = [
    ("rock_small", 0, 384.0, 63.0),
    ("rock_mid", 0, 356.0, 64.0),
    ("rock_big", 0, 368.0, 73.0),
    ("rock_mid", 2, 392.0, 75.0),
    ("rock_small", 1, 344.0, 75.0),
    ("rock_small", 2, 406.0, 83.0),
    ("rock_big", 1, 380.0, 86.0),
    ("rock_mid", 1, 334.0, 86.0),
    ("rock_big", 2, 352.0, 90.0),
    ("rock_small", 0, 418.0, 92.0),
    ("rock_mid", 0, 402.0, 95.0),
    ("rock_mid", 2, 338.0, 99.0),
    ("rock_small", 1, 368.0, 101.0),
    ("rock_big", 0, 386.0, 100.0),
    ("rock_mid", 1, 366.0, 82.0),
    ("rock_small", 2, 412.0, 103.0),
    ("rock_small", 0, 350.0, 104.0),
];

/// Rocks off the end of the pier, hiding the fishing boats' way in and out:
/// the shallows round them, the wash on them, their shadows, then the rocks.
pub fn breakwater(frame: u64, d: &mut DrawList) {
    for (k, (name, _, x, y)) in ROCKS.iter().enumerate() {
        let r = rock_radius(name);
        let swell = ((frame / 30 + k as u64) % 2) as f32;
        d.circle(vec2(*x, *y + 1.0), r + 4.0 + swell, pal::SHALLOW).blend(Blend::Lighter);
    }
    for (k, (name, _, x, y)) in ROCKS.iter().enumerate() {
        let r = rock_radius(name);
        let swell = ((frame / 30 + k as u64) % 2) as f32;
        for (i, dx) in [-0.7f32, 0.0, 0.6].iter().enumerate() {
            if (frame / 20 + k as u64 + i as u64).is_multiple_of(3) {
                let at = vec2(*x + dx * r, *y + r * 0.7 + 1.0 + swell);
                d.line(at, at + vec2(2.0, 0.0), pal::FOAM).tag("breakwater", 0);
            }
        }
    }
    for (name, frame, x, y) in ROCKS {
        d.sprite(name, vec2(x + 2.0, y + 2.0)).frame(frame).blend(Blend::Darker);
    }
    for (name, frame, x, y) in ROCKS {
        d.sprite(name, vec2(x, y)).frame(frame).tag("breakwater", 0);
    }
}

fn rock_radius(name: &str) -> f32 {
    match name {
        "rock_big" => 10.0,
        "rock_mid" => 7.0,
        _ => 4.0,
    }
}

/// Every coaster in sight, its cargo, its locks and the lashing light.
pub fn coasters(world: &World, d: &mut DrawList) {
    for c in &world.quay.coasters {
        coaster(world, c, d);
    }
}

fn coaster(world: &World, c: &Coaster, d: &mut DrawList) {
    let bob = if c.phase == Phase::Waiting { ((world.frame / 50 + u64::from(c.id)) % 2) as f32 } else { 0.0 };
    let p = c.pos + vec2(0.0, bob);
    // Its shadow on the water, then the hull, and the derrick's mast.
    d.rect(Rect::new(p.x - 56.0, p.y + 8.0, 118.0, 4.0), pal::INK).blend(Blend::Darker);
    d.sprite("coaster", p).tag("coaster", c.id);
    let mast = p + vec2(-4.0, -36.0);
    d.rect(Rect::new(mast.x - 1.0, mast.y, 2.0, 27.0), pal::IRON_DARK).tag("derrick", c.id);
    d.line(mast + vec2(-1.0, 0.0), mast + vec2(-1.0, 26.0), pal::YARD_LIT).tag("derrick", c.id);
    // Pallets still aboard, stacked on the hatch, forward of the mast.
    for k in 0..c.aboard() {
        let col = (k / 2) as f32;
        let row = (k % 2) as f32;
        let at = vec2(p.x - 46.0 + col * 11.0, p.y - 15.0 - row * 7.0);
        d.sprite("pallet", at + vec2(5.0, 8.0)).tag("cargo", c.id);
    }
    if c.phase == Phase::Unloading {
        // The boom swung out over the apron, its hook busy or waiting.
        let hook = if c.derrick > crate::seconds(world.tuning.coaster.derrick_seconds) / 2 {
            APRON - vec2(0.0, 14.0)
        } else {
            p + vec2(-30.0, -24.0)
        };
        d.line(mast, hook, pal::IRON_DARK).tag("derrick", c.id);
        d.line(hook, hook + vec2(0.0, 4.0), pal::INK).tag("derrick", c.id);
    }
    if !c.alongside() {
        if matches!(c.phase, Phase::Arriving | Phase::Departing) {
            let wiggle = (world.frame / 6 % 2) as f32;
            let stern = p + vec2(60.0, 0.0);
            d.line(stern + vec2(2.0, -4.0 - wiggle), stern + vec2(12.0, -6.0), pal::FOAM);
            d.line(stern + vec2(2.0, 4.0 + wiggle), stern + vec2(12.0, 6.0), pal::FOAM);
        }
        return;
    }
    // Lines ashore, put out by the quay's gang.
    let bollards = crate::layout::QUAY_BOLLARDS;
    let from = crate::layout::COASTER_LINE_FROM;
    for (k, b) in bollards.iter().enumerate() {
        d.line(p + from[k], *b, pal::ROPE).tag("coaster_line", k as u32);
        d.sprite("bollard", *b).tag("quay_bollard", k as u32);
    }
    // The twistlocks along the deck: red while locked, green once free.
    for (i, at) in LOCKS.iter().enumerate() {
        let lock = c.locks[i];
        let color = if lock.free { pal::GREEN } else { pal::RED };
        d.rect(Rect::centered(vec2(at.x, p.y - 9.0), 3.0, 3.0), color).tag("lock", i as u32);
        if c.phase == Phase::Unlashing && !lock.free {
            // Where the lasher stands for it.
            d.rect(Rect::centered(*at + vec2(0.0, 2.0), 7.0, 2.0), pal::YELLOW).tag("lock_spot", i as u32);
        }
    }
    if c.phase == Phase::Unlashing {
        let x = quay::light(world.frame, c.berthed_at, &world.tuning);
        let lit = quay::lit(world.frame, c.berthed_at, world.terminal.weather, &world.tuning).is_some();
        let color = if lit { pal::HULL_LIT } else { pal::YELLOW };
        d.rect(Rect::centered(vec2(x, p.y - 12.0), 3.0, 3.0), color).tag("lash_light", 0);
        d.line(vec2(x, p.y - 10.0), vec2(x, p.y - 7.0), color).tag("lash_light", 0);
    }
}

/// The yard's slots, painted on the ground, and the pallets on the apron and
/// in the yard.
pub fn yard(world: &World, d: &mut DrawList) {
    for (k, at) in YARD_SLOTS.iter().enumerate() {
        d.rect_outline(Rect::centered(*at - vec2(0.0, 3.0), 14.0, 9.0), pal::YELLOW).tag("slot", k as u32);
    }
    d.rect_outline(Rect::centered(APRON - vec2(0.0, 3.0), 14.0, 9.0), pal::HULL_LIT).tag("apron", 0);
    for p in &world.quay.pallets {
        let at = match p.spot {
            Spot::Apron => APRON,
            Spot::Yard { slot, .. } => YARD_SLOTS[slot],
            Spot::Forks => continue,
        };
        pallet(at, p.damaged, p.id, d);
    }
}

fn pallet(at: Vec2, damaged: bool, id: u32, d: &mut DrawList) {
    d.sprite("pallet", at).frame(u32::from(damaged)).tag("pallet", id);
}

/// The forklift, parked or driven.
pub fn forklift(world: &World, d: &mut DrawList) {
    let f = &world.quay.forklift;
    let p = f.pos;
    let dir = if f.facing_left { -1.0 } else { 1.0 };
    d.rect(Rect::new(p.x - 8.0, p.y - 1.0, 19.0, 3.0), pal::INK).blend(Blend::Darker);
    d.sprite("forklift", p).flip_x(f.facing_left).tag("forklift", 0);
    // The mast and forks at the front, the forks raised under a load.
    let mast = p + vec2(dir * 9.0, 0.0);
    d.rect(Rect::new(mast.x - 1.0, mast.y - 17.0, 2.0, 17.0), pal::IRON_DARK).tag("forklift", 0);
    d.line(mast + vec2(-dir.max(0.0), -17.0), mast + vec2(-dir.max(0.0), -1.0), pal::YARD).tag("forklift", 0);
    let lifted = forklift::on_forks(&world.quay.pallets).is_some();
    let fork_y = if lifted { -5.0 } else { -2.0 };
    d.line(mast + vec2(0.0, fork_y), p + vec2(dir * FORKS, fork_y), pal::IRON_DARK).tag("forks", 0);
    d.line(mast + vec2(0.0, fork_y - 1.0), mast + vec2(dir * 2.0, fork_y - 1.0), pal::IRON_DARK).tag("forks", 0);
}

/// The pallet riding the forks, drawn over the driver.
pub fn load_on_forks(world: &World, d: &mut DrawList) {
    let f = &world.quay.forklift;
    if let Some(k) = forklift::on_forks(&world.quay.pallets) {
        let dir = if f.facing_left { -1.0 } else { 1.0 };
        let p = &world.quay.pallets[k];
        pallet(f.pos + vec2(dir * (FORKS - 3.0), -3.0), p.damaged, p.id, d);
    }
}

/// The warehouse from above: its roof, the door on its east wall with a
/// mark where the forklift sets pallets in, the dock along the road, and a
/// board on the roof with how full it is.
pub fn warehouse(world: &World, d: &mut DrawList) {
    let q = &world.quay;
    let cap = q.capacity(&world.tuning);
    d.rect(Rect::new(SHED.x + 3.0, SHED.y + 3.0, SHED.w, SHED.h), pal::INK).blend(Blend::Darker);
    // The dock: a concrete lip along the south wall, by the road.
    d.rect(Rect::new(SHED.x + 8.0, SHED.bottom(), SHED.w - 16.0, 3.0), pal::YARD_LIT).tag("dock", 0);
    // The roof, in red sheeting with its ridge along the middle.
    d.rect(SHED, pal::RED_DARK).tag("warehouse", 0);
    d.rect(Rect::new(SHED.x + 1.0, SHED.y + 1.0, SHED.w - 2.0, SHED.h / 2.0 - 1.0), pal::RED);
    let mut x = SHED.x + 3.0;
    while x < SHED.right() - 1.0 {
        d.line(vec2(x, SHED.y + 1.0), vec2(x, SHED.bottom() - 2.0), pal::RED_DARK);
        x += 4.0;
    }
    let ridge = SHED.y + SHED.h / 2.0;
    d.line(vec2(SHED.x, ridge), vec2(SHED.right() - 1.0, ridge), pal::RED_LIT).tag("ridge", 0);
    d.rect_outline(SHED, pal::INK);
    // The door, open on the east wall, and the yellow mark before it.
    d.rect(Rect::centered(vec2(SHED.right() - 1.0, DOOR.y - 2.0), 3.0, 12.0), pal::NIGHT).tag("door", 0);
    d.rect(Rect::centered(DOOR + vec2(6.0, -2.0), 2.0, 10.0), pal::YELLOW).tag("door_mark", 0);
    // How full: a board on the roof, a pip a pallet.
    let board = Rect::new(SHED.x + 6.0, SHED.y + 4.0, 4.0 + cap as f32 * 3.0, 6.0);
    d.rect(board, pal::INK).tag("stock_board", 0);
    for k in 0..cap {
        let color = if k < q.stock.len() { pal::YELLOW } else { pal::NIGHT };
        d.rect(Rect::new(board.x + 2.0 + k as f32 * 3.0, board.y + 2.0, 2.0, 2.0), color).tag("stock", u32::from(k < q.stock.len()));
    }
}

/// The truck at the warehouse's dock, with the pallets on its trailer.
pub fn dock_truck(world: &World, d: &mut DrawList) {
    let Some(truck) = &world.quay.dock else {
        return;
    };
    let p = truck.pos;
    let out = truck.phase == crate::gate::Phase::Out;
    d.rect(Rect::centered(p + vec2(4.0, 4.0), 40.0, 3.0), pal::INK).blend(Blend::Darker);
    d.sprite("truck", p).flip_x(out).tag("dock_truck", truck.id);
    let dir = if out { 1.0 } else { -1.0 };
    for (k, pl) in truck.pallets.iter().enumerate() {
        let at = p + vec2(dir * (k as f32 * 7.0 - 10.0) + 2.0 * dir, -2.0);
        pallet(at, pl.damaged, pl.id, d);
    }
}
