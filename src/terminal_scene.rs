//! The container berth as it is drawn: its water and quay, the truck lane
//! and the yard's two rows, the feeder and its bays, the quay crane with its
//! trolley and swinging spreader, the boxes and the yard tractor.

use engine::prelude::*;

use crate::World;
use crate::layout::terminal::{
    BAY_Y, CRANE_MAX, CRANE_MIN, GROUND, LANE_Y, ROWS, SLOT_PITCH, SLOT_X0, SLOTS, TROLLEY_MIN, slot,
};
use crate::layout::{PORT_W, QUAY_BOTTOM, QUAY_EDGE, TERMINAL_W};
use crate::scene::pal;
use crate::terminal::{self, Feeder, Phase, ROW_NAMES, Spot};

/// Where the crane's cab rides on its boom, and where its driver sits.
pub const CAB_Y: f32 = 94.0;

/// The colour of a box for each row: A blue, B green.
pub const ROW_COLORS: [Color; 2] = [pal::SHALLOW, pal::GREEN];

/// Water, the berth's quay with its crane rails, the lane and the yard.
pub fn ground(world: &World, d: &mut DrawList) {
    let x0 = PORT_W;
    let w = TERMINAL_W - PORT_W;
    d.noise(Rect::new(x0, 0.0, w, QUAY_EDGE), &[pal::DEEP, pal::WATER], 24, 7).octaves(2);
    for i in 0..10u32 {
        let row = 6.0 + (i * 19 % 88) as f32;
        let span = w as u64 + 40;
        let x = x0 + ((u64::from(i) * 61 + span * 4 - (world.frame * u64::from(3 + i % 3) / 12) % span) % span) as f32 - 20.0;
        d.line(vec2(x, row), vec2(x + 6.0, row), if i % 3 == 0 { pal::FOAM } else { pal::SHALLOW });
    }
    d.rect(Rect::new(x0, QUAY_EDGE, w, QUAY_BOTTOM - QUAY_EDGE), pal::YARD_LIT);
    d.rect(Rect::new(x0, QUAY_EDGE, w, 3.0), pal::HULL_LIT);
    for i in 0..8u32 {
        d.rect(Rect::new(x0 + 24.0 + i as f32 * 40.0, QUAY_EDGE - 2.0, 8.0, 4.0), pal::INK);
    }
    let yard = Rect::new(x0, QUAY_BOTTOM, w, CANVAS_H as f32 - QUAY_BOTTOM);
    d.noise(yard, &[pal::YARD_DARK, pal::YARD, pal::YARD_LIT], 10, 19);
    // The crane's rails, on the quay and beyond the lane.
    for y in [104.0, 144.0] {
        d.line(vec2(CRANE_MIN - 14.0, y), vec2(CRANE_MAX + 14.0, y), pal::IRON_DARK).tag("rail", 0);
    }
    // The truck lane, dashed down its middle.
    d.rect(Rect::new(x0 + 4.0, LANE_Y - 7.0, w - 8.0, 14.0), pal::YARD_DARK).tag("lane", 0);
    let mut x = x0 + 8.0;
    while x < TERMINAL_W - 8.0 {
        d.line(vec2(x, LANE_Y), vec2(x + 5.0, LANE_Y), pal::YARD_LIT);
        x += 12.0;
    }
    for (k, gx) in GROUND.iter().enumerate() {
        d.rect_outline(Rect::centered(vec2(*gx, LANE_Y - 1.0), 18.0, 10.0), pal::HULL_LIT).tag("ground", k as u32);
    }
    // The yard's rows, their slots painted, each row's letter at its end.
    for (row, y) in ROWS.iter().enumerate() {
        for s in 0..SLOTS {
            let at = slot(row, s);
            d.rect_outline(Rect::centered(at - vec2(0.0, 1.0), 20.0, 10.0), pal::YELLOW).tag("box_slot", (row * SLOTS + s) as u32);
        }
        let sign = vec2(SLOT_X0 - SLOT_PITCH + 2.0, *y - 4.0);
        d.rect(Rect::new(sign.x - 2.0, sign.y - 1.0, 11.0, 10.0), ROW_COLORS[row]).tag("row_sign", row as u32);
        d.text(sign, ROW_NAMES[row], pal::INK);
    }
    // The seam between the small quay and the berth.
    d.rect(Rect::new(x0, QUAY_EDGE, 2.0, CANVAS_H as f32 - QUAY_EDGE), pal::NIGHT);
}

/// The feeder in sight, if any: its hull and the boxes still in its bays.
pub fn feeders(world: &World, d: &mut DrawList) {
    for f in &world.terminal.feeders {
        feeder(world, f, d);
    }
}

fn feeder(world: &World, f: &Feeder, d: &mut DrawList) {
    let h = f.class.half();
    // Its outline, bow at +x for a feeder (berthed bow out) and at -x for a
    // Panamax (in bow first), in its own frame.
    let sign = if f.class.big() { -1.0 } else { 1.0 };
    let shape = [
        vec2(-h.x, -h.y + 1.0),
        vec2(h.x - 12.0, -h.y + 1.0),
        vec2(h.x, 0.0),
        vec2(h.x - 12.0, h.y),
        vec2(-h.x + 6.0, h.y),
    ];
    let hull: Vec<Vec2> = shape.iter().map(|v| f.at(vec2(v.x * sign, v.y))).collect();
    let shadow: Vec<Vec2> = hull.iter().map(|v| *v + vec2(2.0, 3.0)).collect();
    d.polygon(&shadow, pal::INK).blend(Blend::Darker);
    d.polygon(&hull, pal::NIGHT).tag("feeder", f.id);
    let strip = |a: Vec2, b: Vec2, color, d: &mut DrawList| {
        d.line(f.at(vec2(a.x * sign, a.y)), f.at(vec2(b.x * sign, b.y)), color).tag("feeder", f.id);
    };
    strip(vec2(-h.x + 6.0, h.y - 2.0), vec2(h.x - 14.0, h.y - 2.0), pal::RED, d);
    strip(vec2(-h.x + 6.0, h.y - 3.0), vec2(h.x - 14.0, h.y - 3.0), pal::RED, d);
    strip(vec2(-h.x + 2.0, -h.y + 1.0), vec2(h.x - 12.0, -h.y + 1.0), pal::HULL_LIT, d);
    // The bridge aft, raised: drawn up the screen from the deck.
    let aft = f.at(vec2(-(h.x - 12.0) * sign, -h.y + 2.0));
    d.rect(Rect::new(aft.x - 9.0, aft.y - 18.0, 18.0, 20.0), pal::HULL_LIT).tag("bridge", f.id);
    d.rect(Rect::new(aft.x - 7.0, aft.y - 15.0, 14.0, 3.0), pal::NIGHT).tag("bridge", f.id);
    d.rect(Rect::new(aft.x - 3.0, aft.y - 25.0, 6.0, 7.0), pal::RED).tag("bridge", f.id);
    // Each bay's hatch, and its boxes stacked on it, the top one last.
    let lift = BAY_Y - crate::layout::terminal::BERTH.y - 2.0;
    for k in 0..f.bays.len() {
        let mid = f.at(vec2(f.bay_off(k), 0.0));
        d.rect_outline(Rect::centered(mid, (f.class.pitch() - 2.0).min(24.0), 20.0), pal::IRON_DARK).tag("bay", k as u32);
        for (n, row) in f.bays[k].iter().enumerate() {
            let at = mid + vec2(0.0, lift - n as f32 * 3.0);
            let look = Look { row: usize::from(*row & 1), reefer: *row & terminal::REEFER != 0, damaged: false };
            container(at, look, f.id * 16 + k as u32, d);
        }
    }
    if matches!(f.phase, Phase::Arriving | Phase::Departing) || f.vel.length() > 2.0 {
        let wiggle = (world.frame / 6 % 2) as f32;
        let stern = f.at(vec2(-h.x * sign, 0.0));
        let back = -sign * 10.0;
        d.line(stern + vec2(-2.0 * sign, -4.0 - wiggle), stern + vec2(back, -6.0), pal::FOAM);
        d.line(stern + vec2(-2.0 * sign, 4.0 + wiggle), stern + vec2(back, 6.0), pal::FOAM);
    }
}

/// A box: its colour says its row, a red corner that it was landed hard.
pub fn container(at: Vec2, look: Look, id: u32, d: &mut DrawList) {
    let Look { row, reefer, damaged } = look;
    let r = Rect::centered(at, 18.0, 8.0);
    d.rect(Rect::new(r.x + 1.0, r.y + 2.0, r.w, r.h), pal::INK).blend(Blend::Darker);
    d.rect(r, ROW_COLORS[row.min(1)]).tag("box", id);
    let mut x = r.x + 3.0;
    while x < r.right() - 1.0 {
        d.line(vec2(x, r.y + 1.0), vec2(x, r.bottom() - 2.0), pal::INK).blend(Blend::Darker);
        x += 3.0;
    }
    if reefer {
        // The white machinery end of a refrigerated box.
        d.rect(Rect::new(r.x, r.y, 5.0, r.h), pal::FOAM).tag("reefer", id);
        d.rect(Rect::new(r.x + 1.0, r.y + 2.0, 3.0, 3.0), pal::IRON_DARK).tag("reefer", id);
    }
    d.text(vec2(r.right() - 8.0, r.y), ROW_NAMES[row.min(1)], pal::INK);
    if damaged {
        d.rect(Rect::new(r.x, r.y, 4.0, 4.0), pal::RED).tag("dent", id);
    }
}

/// How a box looks: its row's color, a reefer's white end, a dent.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub row: usize,
    pub reefer: bool,
    pub damaged: bool,
}

impl Look {
    pub fn of(b: &terminal::Boxed) -> Look {
        Look { row: b.row, reefer: b.reefer, damaged: b.damaged }
    }
}

/// Boxes off the ship: on the ground in the lane and in the yard's rows.
pub fn boxes(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    for b in &t.boxes {
        if matches!(b.spot, Spot::Ground { .. } | Spot::Yard { .. }) {
            let at = terminal::box_at(t, b) - vec2(0.0, 1.0);
            container(at, Look::of(b), b.id, d);
            if b.reefer && matches!(b.spot, Spot::Yard { .. }) && !b.damaged {
                power(world, b, at, d);
            }
            if b.held() {
                customs(world, b, at, d);
            }
        }
    }
}

/// A box customs holds: a red seal tape round it, and once someone is
/// looking it over, how far they have got.
fn customs(world: &World, b: &terminal::Boxed, at: Vec2, d: &mut DrawList) {
    let r = Rect::centered(at, 18.0, 8.0);
    d.rect_outline(Rect::new(r.x - 1.0, r.y - 1.0, r.w + 2.0, r.h + 2.0), pal::RED).tag("customs", b.id);
    if b.looked > 0 {
        let hold = crate::seconds(world.tuning.customs.hold).max(1) as f32;
        let w = (18.0 * b.looked as f32 / hold).clamp(1.0, 18.0);
        d.rect(Rect::new(r.x, r.y - 4.0, 18.0, 2.0), pal::NIGHT).tag("looked", b.id);
        d.rect(Rect::new(r.x, r.y - 4.0, w, 2.0), pal::GREEN).tag("looked", b.id);
    }
}

/// A yard reefer's power light, green on, red blinking off, and over an
/// unplugged one the bar of how warm its cargo is getting.
fn power(world: &World, b: &terminal::Boxed, at: Vec2, d: &mut DrawList) {
    let lamp = Rect::new(at.x - 9.0, at.y - 6.0, 3.0, 2.0);
    if b.plugged {
        d.rect(lamp, pal::GREEN).tag("plugged", b.id);
        return;
    }
    if (world.frame / 15).is_multiple_of(2) {
        d.rect(lamp, pal::RED).tag("unplugged", b.id);
    }
    let grace = crate::seconds(world.tuning.reefer.grace).max(1) as f32;
    let w = (14.0 * b.warm as f32 / grace).clamp(1.0, 14.0);
    d.rect(Rect::new(at.x - 5.0, at.y - 6.0, 14.0, 2.0), pal::NIGHT).tag("warm", b.id);
    d.rect(Rect::new(at.x - 5.0, at.y - 6.0, w, 2.0), if w > 10.0 { pal::RED } else { pal::YELLOW }).tag("warm", b.id);
}

/// The yard tractor and its trailer, and any box on the trailer.
pub fn tractor(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    let tr = &t.tractor;
    let p = tr.pos;
    let dir = if tr.facing_left { -1.0 } else { 1.0 };
    d.rect(Rect::new(p.x - 12.0, p.y + 1.0, 26.0, 3.0), pal::INK).blend(Blend::Darker);
    // The trailer's flat bed, then the cab at the front.
    d.rect(Rect::new(p.x - 10.0, p.y - 3.0, 20.0, 5.0), pal::IRON_DARK).tag("tractor", 0);
    let cab = p + vec2(dir * 14.0, 0.0);
    d.rect(Rect::centered(cab - vec2(0.0, 4.0), 8.0, 10.0), pal::YELLOW).tag("tractor", 0);
    d.rect(Rect::centered(cab - vec2(-dir, 7.0), 4.0, 3.0), pal::NIGHT).tag("tractor", 0);
    for x in [-7.0, 7.0] {
        d.circle(p + vec2(x, 2.0), 2.0, pal::INK).tag("tractor", 0);
    }
    d.circle(cab + vec2(0.0, 2.0), 2.0, pal::INK).tag("tractor", 0);
    if let Some(k) = t.on_trailer() {
        let b = &t.boxes[k];
        container(p - vec2(0.0, 5.0), Look::of(b), b.id, d);
    }
}

/// The quay crane: its legs astride the lane, its boom out over the water,
/// the trolley, the cables and the spreader with any box on it. Drawn last,
/// over everything at the berth.
pub fn crane(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    let c = &t.crane;
    let x = c.x;
    // Legs and their sills on the two rails.
    for lx in [x - 12.0, x + 12.0] {
        d.rect(Rect::new(lx - 2.0, 96.0, 4.0, 50.0), pal::RED).tag("crane", 0);
    }
    for y in [104.0, 144.0] {
        d.rect(Rect::centered(vec2(x, y), 30.0, 3.0), pal::IRON_DARK).tag("crane", 0);
    }
    // The boom, out over the ship to the top of the water.
    let top = TROLLEY_MIN - 26.0;
    d.rect(Rect::new(x - 5.0, top, 2.0, 150.0 - top), pal::RED).tag("boom", 0);
    d.rect(Rect::new(x + 3.0, top, 2.0, 150.0 - top), pal::RED).tag("boom", 0);
    let mut y = top + 4.0;
    while y < 148.0 {
        d.line(vec2(x - 3.0, y), vec2(x + 3.0, y + 6.0), pal::RED).tag("boom", 0);
        y += 12.0;
    }
    // The cab, under the boom over the quay's edge.
    d.rect(Rect::centered(vec2(x + 8.0, CAB_Y), 8.0, 8.0), pal::HULL_LIT).tag("crane_cab", 0);
    d.rect(Rect::centered(vec2(x + 8.0, CAB_Y + 1.0), 6.0, 3.0), pal::NIGHT).tag("crane_cab", 0);
    // The trolley, and the cables down to the spreader.
    let trolley = vec2(x, c.trolley);
    let at = c.spreader();
    d.rect(Rect::centered(trolley, 12.0, 6.0), pal::YELLOW).tag("trolley", 0);
    for dx in [-4.0, 4.0] {
        d.line(trolley + vec2(dx, 0.0), at + vec2(dx, 0.0), pal::INK).tag("cable", 0);
    }
    if let Some(k) = t.on_spreader() {
        let b = &t.boxes[k];
        container(at, Look::of(b), b.id, d);
    }
    let steady = c.steady(&world.tuning);
    let color = if steady { pal::YELLOW } else { pal::RED };
    d.rect_outline(Rect::centered(at, 20.0, 10.0), color).tag("spreader", u32::from(steady));
    // The ladder up a leg, on the quay side.
    let foot = c.ladder();
    d.line(foot, foot - vec2(0.0, 12.0), pal::HULL_LIT).tag("ladder", 0);
    d.line(foot + vec2(3.0, 0.0), foot - vec2(-3.0, 12.0), pal::HULL_LIT).tag("ladder", 0);
}

/// Where a crane driver is drawn: in its cab.
pub fn cab(world: &World) -> Vec2 {
    vec2(world.terminal.crane.x + 8.0, CAB_Y + 4.0)
}
