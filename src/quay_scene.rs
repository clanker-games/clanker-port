//! The small quay as it is drawn: its concrete and yard, the breakwater
//! between it and the pier, the coasters, the pallets and the forklift; and,
//! once built, the warehouse south of the yard and the truck at its dock.

use engine::prelude::*;

use crate::{World, vehicles};
use crate::forklift::{self, FORKS, Spot};
use crate::layout::warehouse::{DOOR, SHED};
use crate::layout::{APRON, LOCKS, PORT_W, QUAY_BOTTOM, QUAY_EDGE, SCREEN_W, YARD_SLOTS, at};
use crate::quay::{self, Coaster, Phase};
use crate::scene::{self, pal};

/// Water, the concrete quay and the yard, right of the pier.
pub fn ground(world: &World, d: &mut DrawList) {
    scene::water(world.frame, SCREEN_W, PORT_W, QUAY_EDGE, 13, d);
    scene::lapping(world.frame, world.tide(), SCREEN_W, PORT_W, d);
    scene::edge_tiles("apron", 3, SCREEN_W, PORT_W, 40.0, d);
    scene::fenders(SCREEN_W + 20.0, PORT_W, d);
    scene::paving(SCREEN_W, PORT_W, QUAY_BOTTOM, d);
    d.rect(Rect::new(SCREEN_W, QUAY_BOTTOM, PORT_W - SCREEN_W, 1.0), pal::NIGHT);
    // The seam between the pier's planks and the quay's concrete.
    d.rect(Rect::new(SCREEN_W, QUAY_EDGE, 2.0, QUAY_BOTTOM - QUAY_EDGE), pal::NIGHT);
    for (sprite, frame, at) in [("lamp", 0, at(392.0, 127.0)), ("drum", 1, at(626.0, 164.0)), ("crate", 0, at(616.0, 170.0))] {
        d.rect(Rect::new(at.x - 3.0, at.y - 1.0, 8.0, 2.0), pal::INK).blend(Blend::Darker);
        d.sprite(sprite, at).frame(frame);
    }
}

/// The breakwater's root, where it meets the quay's corner: the middle of
/// its bottom row. The arm runs north from here to a round head.
pub const BREAKWATER: Vec2 = vec2(338.0, QUAY_EDGE + 4.0);
/// Where the harbour light stands on the breakwater's head.
pub const HARBOUR_LIGHT: Vec2 = vec2(338.0, QUAY_EDGE - 38.0);
/// The arm's half-width and the middle of its head.
const ARM_HALF: f32 = 11.0;
const HEAD: Vec2 = vec2(338.0, QUAY_EDGE - 39.0);

/// The breakwater between the pier and the quay: a rubble arm off the
/// quay's corner with a concrete crest to the harbour light. Paler shallows
/// round its foot, its shadow, the swell breaking on it, then the arm.
pub fn breakwater(frame: u64, d: &mut DrawList) {
    let swell = ((frame / 40) % 2) as f32;
    // A band of paler water round its foot, the swell lifting it.
    let half = ARM_HALF + 5.0 + swell;
    d.circle(HEAD, half, pal::WATER).tag("breakwater", 1);
    d.rect(Rect::new(HEAD.x - half - 1.0, HEAD.y, half * 2.0 + 2.0, QUAY_EDGE - HEAD.y), pal::WATER).tag("breakwater", 1);
    d.sprite("breakwater", BREAKWATER + vec2(3.0, 2.0)).blend(Blend::Darker);
    // Foam where the swell runs up the stones: flecks round the head and
    // down each flank, each washing up and draining in its own time.
    let mut k = 0u32;
    let mut foam = |d: &mut DrawList, at: Vec2, out: f32| {
        let h = scene::hash(k, 91);
        k += 1;
        let phase = (frame / 10 + u64::from(h % 12)) % 12;
        if phase < 6 {
            // It runs up against the stones, then slips back out.
            let reach = [0.0, 1.0, 1.0, 2.0, 2.0, 3.0][phase as usize];
            let len = 1.0 + (h >> 4) as f32 % 3.0;
            let at = vec2((at.x + out * reach).round(), at.y.round());
            let (a, b) = if out < 0.0 { (at - vec2(len - 1.0, 0.0), at) } else { (at, at + vec2(len - 1.0, 0.0)) };
            let color = if phase < 3 { pal::FOAM } else { pal::SHALLOW };
            d.line(a, b, color).tag("breakwater", 2);
        }
    };
    for i in 0..11 {
        let a = std::f32::consts::PI * (1.05 + i as f32 * 0.09);
        let (sin, cos) = engine::trig::sin_cos(a);
        let r = ARM_HALF + 1.0;
        foam(d, HEAD + vec2(cos * r, sin * r), if cos < 0.0 { -1.0 } else { 1.0 });
    }
    let mut y = HEAD.y + 3.0;
    let mut i = 0u32;
    while y < QUAY_EDGE - 2.0 {
        let half = ARM_HALF + 1.0 + (y - HEAD.y) / (QUAY_EDGE - HEAD.y) * 1.5;
        foam(d, vec2(HEAD.x - half - 1.0, y), -1.0);
        foam(d, vec2(HEAD.x + half, y + 2.0), 1.0);
        y += 3.0 + (scene::hash(i, 92) % 3) as f32;
        i += 1;
    }
    d.sprite("breakwater", BREAKWATER).tag("breakwater", 0);
    harbour_light(frame, d);
}

/// The harbour light on the breakwater's head: a white post banded green on
/// a dark plinth, its lantern flashing green.
fn harbour_light(frame: u64, d: &mut DrawList) {
    let p = HARBOUR_LIGHT;
    d.rect(Rect::new(p.x - 2.0, p.y + 1.0, 6.0, 2.0), pal::INK).blend(Blend::Darker);
    d.rect(Rect::new(p.x - 2.0, p.y - 1.0, 5.0, 3.0), pal::IRON_DARK).tag("harbour_light", 0);
    d.rect(Rect::new(p.x - 1.0, p.y - 10.0, 3.0, 10.0), pal::HULL_LIT).tag("harbour_light", 0);
    d.rect(Rect::new(p.x + 1.0, p.y - 10.0, 1.0, 10.0), pal::HULL_DARK).tag("harbour_light", 0);
    d.rect(Rect::new(p.x - 1.0, p.y - 7.0, 3.0, 3.0), pal::GREEN).tag("harbour_light", 0);
    d.rect(Rect::new(p.x - 1.0, p.y - 3.0, 3.0, 1.0), pal::GREEN_DARK).tag("harbour_light", 0);
    let lit = if flashing(frame) { pal::GREEN_LIT } else { pal::GREEN_DARK };
    d.rect(Rect::new(p.x - 1.0, p.y - 13.0, 3.0, 3.0), lit).tag("harbour_lamp", 0);
    d.rect(Rect::new(p.x - 2.0, p.y - 14.0, 5.0, 1.0), pal::INK).tag("harbour_light", 0);
}

/// The harbour light shows a green flash, two seconds in every three.
pub fn flashing(frame: u64) -> bool {
    (frame / 60) % 3 != 2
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

/// The yard's slots, painted on the ground while they are in use (with the
/// warehouse, only once it is full or a pallet waits in the yard), and the
/// pallets on the apron and in the yard.
pub fn yard(world: &World, d: &mut DrawList) {
    if world.quay.yard_shown(&world.tuning) {
        for (k, at) in YARD_SLOTS.iter().enumerate() {
            d.rect_outline(Rect::centered(*at - vec2(0.0, 3.0), 14.0, 9.0), pal::YELLOW).tag("slot", k as u32);
        }
    }
    d.rect_outline(Rect::centered(APRON - vec2(0.0, 3.0), 14.0, 9.0), pal::HULL_LIT).tag("apron", 0);
    for p in &world.quay.pallets {
        let at = match p.spot {
            Spot::Apron => APRON,
            Spot::Yard { slot, .. } => YARD_SLOTS[slot],
            Spot::Forks | Spot::SecondForks => continue,
        };
        pallet(at, p.damaged, p.id, d);
    }
}

fn pallet(at: Vec2, damaged: bool, id: u32, d: &mut DrawList) {
    d.sprite("pallet", at).frame(u32::from(damaged)).tag("pallet", id);
}

/// The forklifts, parked or driven: their wheels turning as they go, their
/// bodies on their springs, their exhaust and their beacons while they run.
pub fn forklifts(world: &World, d: &mut DrawList) {
    for (second, f) in world.quay.lifts() {
        forklift(world, f, second, d);
    }
}

/// One forklift, tagged 0 for the first and 1 for the second.
fn forklift(world: &World, f: &crate::forklift::Forklift, second: bool, d: &mut DrawList) {
    let p = f.pos;
    let run = vehicles::forklift(world, second);
    let id = u32::from(second);
    let seed = id * 3;
    // The tractor and stacker have 1 and 2 among the exhausts and beacons.
    let lamp = if second { 3 } else { 0 };
    let dir = if f.facing_left { -1.0 } else { 1.0 };
    let up = vehicles::lift(p, f.facing_left, run, world.frame, seed);
    d.rect(Rect::new(p.x - 8.0, p.y - 1.0, 19.0, 3.0), pal::INK).blend(Blend::Darker);
    let frame = vehicles::frame(p, f.facing_left, run, world.frame, seed);
    d.sprite("forklift", p).frame(frame).flip_x(f.facing_left).tag("forklift", id);
    // The mast and forks at the front, the forks running up under a load,
    // and the chain over the mast's top to the carriage.
    let mast = p + vec2(dir * 9.0, up);
    d.rect(Rect::new(mast.x - 1.0, mast.y - 17.0, 2.0, 17.0), pal::IRON_DARK).tag("forklift", id);
    d.line(mast + vec2(-dir.max(0.0), -17.0), mast + vec2(-dir.max(0.0), -1.0), pal::YARD).tag("forklift", id);
    let fork_y = -2.0 - 3.0 * f.lift;
    let chain = mast + vec2(dir * 2.0 - dir.max(0.0), 0.0);
    d.line(chain + vec2(0.0, -16.0), chain + vec2(0.0, fork_y - 2.0), pal::IRON).tag("chain", id);
    d.line(mast + vec2(0.0, fork_y), p + vec2(dir * FORKS, fork_y + up), pal::IRON_DARK).tag("forks", id);
    d.line(mast + vec2(0.0, fork_y - 1.0), mast + vec2(dir * 2.0, fork_y - 1.0), pal::IRON_DARK).tag("forks", id);
    vehicles::exhaust(d, vehicles::ahead(p, -8.0, -15.0 + up, f.facing_left), f.vel, run, world.frame, seed, "exhaust", lamp);
    vehicles::beacon(d, vehicles::forklift_beacon(p, f.facing_left) + vec2(0.0, up), run, world.frame, seed, "beacon", lamp);
}

/// The pallets riding the forks, drawn over the drivers.
pub fn load_on_forks(world: &World, d: &mut DrawList) {
    for (second, f) in world.quay.lifts() {
        if let Some(k) = forklift::on_forks(&world.quay.pallets, second) {
            let dir = if f.facing_left { -1.0 } else { 1.0 };
            let seed = u32::from(second) * 3;
            let up = vehicles::lift(f.pos, f.facing_left, vehicles::forklift(world, second), world.frame, seed);
            let p = &world.quay.pallets[k];
            pallet(f.pos + vec2(dir * (FORKS - 3.0), -3.0 * f.lift + up), p.damaged, p.id, d);
        }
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
    let run = vehicles::dock_truck(world, truck);
    let up = vehicles::lift(p, out, run, world.frame, truck.id);
    d.rect(Rect::centered(p + vec2(4.0, 4.0), 40.0, 3.0), pal::INK).blend(Blend::Darker);
    let frame = vehicles::frame(p, out, run, world.frame, truck.id);
    d.sprite("truck", p).frame(frame).flip_x(out).tag("dock_truck", truck.id);
    let dir = if out { 1.0 } else { -1.0 };
    for (k, pl) in truck.pallets.iter().enumerate() {
        let at = p + vec2(dir * (k as f32 * 7.0 - 10.0) + 2.0 * dir, -2.0 + up);
        pallet(at, pl.damaged, pl.id, d);
    }
    let vel = vec2(if run.moving() { -dir * run.speed } else { 0.0 }, 0.0);
    vehicles::exhaust(d, vehicles::ahead(p, 14.0, -12.0 + up, out), vel, run, world.frame, truck.id, "exhaust", truck.id);
}
