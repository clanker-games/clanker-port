//! The small quay as it is drawn: its concrete and yard, the breakwater
//! between it and the pier, the coasters, the pallets and the forklift.

use engine::prelude::*;

use crate::World;
use crate::forklift::{self, FORKS, Spot};
use crate::layout::{APRON, LOCKS, PORT_W, QUAY_BOTTOM, QUAY_EDGE, SCREEN_W, YARD_SLOTS};
use crate::quay::{self, Coaster, Phase};
use crate::scene::pal;

/// Water, the concrete quay and the yard, right of the pier.
pub fn ground(world: &World, d: &mut DrawList) {
    let w = PORT_W - SCREEN_W;
    d.noise(Rect::new(SCREEN_W, 0.0, w, QUAY_EDGE), &[pal::DEEP, pal::WATER], 24, 7).octaves(2);
    for i in 0..10u32 {
        let row = 6.0 + (i * 17 % 88) as f32;
        let span = w as u64 + 40;
        let x = SCREEN_W + ((u64::from(i) * 53 + span * 4 - (world.frame * u64::from(3 + i % 3) / 12) % span) % span) as f32 - 20.0;
        d.line(vec2(x, row), vec2(x + 6.0, row), if i % 3 == 0 { pal::FOAM } else { pal::SHALLOW });
    }
    // Concrete, with a steel edge and expansion joints.
    d.rect(Rect::new(SCREEN_W, QUAY_EDGE, w, QUAY_BOTTOM - QUAY_EDGE), pal::YARD_LIT);
    d.rect(Rect::new(SCREEN_W, QUAY_EDGE, w, 3.0), pal::HULL_LIT);
    let mut x = SCREEN_W + 24.0;
    while x < PORT_W {
        d.line(vec2(x, QUAY_EDGE + 3.0), vec2(x, QUAY_BOTTOM), pal::YARD);
        x += 40.0;
    }
    for i in 0..8u32 {
        d.rect(Rect::new(SCREEN_W + 20.0 + i as f32 * 40.0, QUAY_EDGE - 2.0, 8.0, 4.0), pal::INK);
    }
    let yard = Rect::new(SCREEN_W, QUAY_BOTTOM, w, CANVAS_H as f32 - QUAY_BOTTOM);
    d.noise(yard, &[pal::YARD_DARK, pal::YARD, pal::YARD_LIT], 10, 13);
    d.rect(Rect::new(SCREEN_W, QUAY_BOTTOM, w, 1.0), pal::NIGHT);
    // The seam between the pier's planks and the quay's concrete.
    d.rect(Rect::new(SCREEN_W, QUAY_EDGE, 2.0, CANVAS_H as f32 - QUAY_EDGE), pal::NIGHT);
}

/// Rocks off the end of the pier, hiding the fishing boats' way in and out.
pub fn breakwater(d: &mut DrawList) {
    let rocks = [
        (vec2(342.0, 92.0), 10.0),
        (vec2(360.0, 86.0), 13.0),
        (vec2(382.0, 90.0), 14.0),
        (vec2(404.0, 94.0), 9.0),
        (vec2(372.0, 74.0), 10.0),
        (vec2(352.0, 70.0), 7.0),
        (vec2(392.0, 72.0), 8.0),
        (vec2(372.0, 98.0), 8.0),
    ];
    for (at, r) in rocks {
        d.circle(at + vec2(1.0, 2.0), r, pal::INK).blend(Blend::Darker);
    }
    for (at, r) in rocks {
        d.circle(at, r, pal::IRON_DARK).tag("breakwater", 0);
        d.circle(at - vec2(r * 0.3, r * 0.3), r * 0.5, pal::YARD).tag("breakwater", 0);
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
    // Shadow, hull, boot-top, deck.
    d.rect(Rect::new(p.x - 58.0, p.y - 6.0, 120.0, 18.0), pal::INK).blend(Blend::Darker);
    d.polygon(
        &[p + vec2(-64.0, -8.0), p + vec2(60.0, -8.0), p + vec2(56.0, 10.0), p + vec2(-56.0, 10.0)],
        pal::RED,
    )
    .tag("coaster", c.id);
    d.rect(Rect::new(p.x - 58.0, p.y + 6.0, 114.0, 3.0), pal::INK).tag("coaster", c.id);
    d.rect(Rect::new(p.x - 62.0, p.y - 9.0, 120.0, 2.0), pal::HULL_LIT).tag("coaster", c.id);
    // The bridge aft, with its funnel.
    d.rect(Rect::new(p.x + 34.0, p.y - 24.0, 22.0, 15.0), pal::HULL_LIT).tag("coaster", c.id);
    d.rect(Rect::new(p.x + 36.0, p.y - 21.0, 18.0, 3.0), pal::NIGHT).tag("coaster", c.id);
    d.rect(Rect::new(p.x + 44.0, p.y - 31.0, 6.0, 7.0), pal::INK).tag("coaster", c.id);
    d.rect(Rect::new(p.x + 44.0, p.y - 29.0, 6.0, 2.0), pal::YELLOW).tag("coaster", c.id);
    // The derrick's mast amidships.
    let mast = p + vec2(-4.0, -36.0);
    d.line(p + vec2(-4.0, -9.0), mast, pal::IRON_DARK).tag("derrick", c.id);
    // Pallets still aboard, stacked on the hatch, forward of the mast.
    for k in 0..c.aboard() {
        let col = (k / 2) as f32;
        let row = (k % 2) as f32;
        let at = vec2(p.x - 46.0 + col * 11.0, p.y - 15.0 - row * 7.0);
        d.rect(Rect::new(at.x, at.y, 10.0, 6.0), pal::PLANK_LIT).tag("cargo", c.id);
        d.line(at + vec2(0.0, 3.0), at + vec2(9.0, 3.0), pal::PLANK_DARK).tag("cargo", c.id);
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
        d.circle(*b, 3.0, pal::IRON_DARK).tag("quay_bollard", k as u32);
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
        let lit = quay::lit(world.frame, c.berthed_at, &world.tuning).is_some();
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
    let top = if damaged { pal::RED } else { pal::PLANK_LIT };
    d.rect(Rect::new(at.x - 5.0, at.y - 8.0, 10.0, 7.0), top).tag("pallet", id);
    d.line(vec2(at.x - 5.0, at.y - 5.0), vec2(at.x + 4.0, at.y - 5.0), pal::PLANK_DARK).tag("pallet", id);
    d.rect(Rect::new(at.x - 5.0, at.y - 1.0, 10.0, 1.0), pal::PLANK_DARK).tag("pallet", id);
}

/// The forklift, parked or driven.
pub fn forklift(world: &World, d: &mut DrawList) {
    let f = &world.quay.forklift;
    let p = f.pos;
    let dir = if f.facing_left { -1.0 } else { 1.0 };
    d.rect(Rect::new(p.x - 8.0, p.y - 2.0, 18.0, 3.0), pal::INK).blend(Blend::Darker);
    d.rect(Rect::new(p.x - 8.0, p.y - 10.0, 16.0, 7.0), pal::YELLOW).tag("forklift", 0);
    // The cab's roof on its posts.
    d.line(p + vec2(-6.0, -10.0), p + vec2(-6.0, -18.0), pal::INK).tag("forklift", 0);
    d.line(p + vec2(5.0, -10.0), p + vec2(5.0, -18.0), pal::INK).tag("forklift", 0);
    d.rect(Rect::new(p.x - 7.0, p.y - 19.0, 13.0, 2.0), pal::INK).tag("forklift", 0);
    // The mast and forks at the front.
    let mast = p + vec2(dir * 9.0, 0.0);
    d.line(mast + vec2(0.0, -16.0), mast + vec2(0.0, -1.0), pal::IRON_DARK).tag("forklift", 0);
    let lifted = forklift::on_forks(&world.quay.pallets).is_some();
    let fork_y = if lifted { -5.0 } else { -2.0 };
    d.line(mast + vec2(0.0, fork_y), p + vec2(dir * FORKS, fork_y), pal::IRON_DARK).tag("forks", 0);
    for x in [-5.0, 5.0] {
        d.circle(p + vec2(x, -2.0), 2.0, pal::INK).tag("forklift", 0);
    }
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
