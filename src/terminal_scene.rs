//! The container berth as it is drawn: its water and quay, the truck lane
//! and the yard's two rows, the feeder and its bays, the quay crane with its
//! trolley and swinging spreader, the boxes and the yard tractor.

use engine::prelude::*;

use crate::{World, vehicles};
use crate::layout::terminal::{
    BAY_Y, CRANE_MAX, CRANE_MIN, GROUND, LANE_Y, ROWS, SLOT_PITCH, SLOT_X0, SLOTS, TROLLEY_MIN, slot,
};
use crate::layout::{PORT_W, QUAY_BOTTOM, QUAY_EDGE, TERMINAL_W, down};
use crate::scene::{self, pal};
use crate::terminal::{self, Class, Feeder, Phase, ROW_NAMES, Spot};

/// Where the crane's cab rides on its boom, and where its driver sits.
pub const CAB_Y: f32 = 94.0;

/// The colour of a box for each row: A blue, B green.
pub const ROW_COLORS: [Color; 2] = [pal::SHALLOW, pal::GREEN];

/// Water, the berth's quay with its crane rails, the lane and the yard.
pub fn ground(world: &World, d: &mut DrawList) {
    let x0 = PORT_W;
    let w = TERMINAL_W - PORT_W;
    scene::water(world.frame, x0, TERMINAL_W, QUAY_EDGE, 19, d);
    scene::lapping(world.frame, world.tide(), x0, TERMINAL_W, d);
    scene::edge_tiles("apron", 3, x0, TERMINAL_W, 40.0, d);
    scene::fenders(x0 + 24.0, TERMINAL_W, d);
    scene::paving(x0, TERMINAL_W, QUAY_BOTTOM, d);
    d.rect(Rect::new(x0, QUAY_BOTTOM, w, 1.0), pal::NIGHT);
    // The crane's rails, on the quay and beyond the lane.
    for y in [104.0, down(144.0)] {
        let rail = Rect::new(CRANE_MIN - 14.0, y - 1.0, CRANE_MAX - CRANE_MIN + 28.0, 3.0);
        d.rect(rail, pal::INK).blend(Blend::Darker).tag("rail", 0);
        d.line(vec2(rail.x, y), vec2(rail.right(), y), pal::YARD_LIT).tag("rail", 0);
    }
    // The truck lane, its asphalt dashed down the middle.
    let lane = Rect::new(x0 + 4.0, LANE_Y - 7.0, w - 8.0, 14.0);
    d.noise(lane, &[pal::IRON_DARK, pal::YARD_DARK], 3, 23).tag("lane", 0);
    d.line(vec2(lane.x, lane.y), vec2(lane.right(), lane.y), pal::YARD).tag("lane", 0);
    d.line(vec2(lane.x, lane.bottom() - 1.0), vec2(lane.right(), lane.bottom() - 1.0), pal::INK).tag("lane", 0);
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
        d.rect(Rect::new(sign.x - 1.0, sign.y, 11.0, 10.0), pal::INK).blend(Blend::Darker);
        d.rect(Rect::new(sign.x - 2.0, sign.y - 1.0, 11.0, 10.0), ROW_COLORS[row]).tag("row_sign", row as u32);
        d.rect_outline(Rect::new(sign.x - 2.0, sign.y - 1.0, 11.0, 10.0), pal::INK).tag("row_sign", row as u32);
        d.text(sign + vec2(0.0, 0.0), ROW_NAMES[row], pal::HULL_LIT);
    }
    // The seam between the small quay and the berth.
    d.rect(Rect::new(x0, QUAY_EDGE, 2.0, QUAY_BOTTOM - QUAY_EDGE), pal::NIGHT);
}

/// The feeder in sight, if any: its hull and the boxes still in its bays.
pub fn feeders(world: &World, d: &mut DrawList) {
    for f in &world.terminal.feeders {
        feeder(world, f, d);
    }
}

fn feeder(world: &World, f: &Feeder, d: &mut DrawList) {
    let h = f.class.half();
    // Bow at +x for a feeder (berthed bow out), at -x for a Panamax (in bow
    // first): the sprite, drawn bow to +x, is flipped for those.
    let sign = if f.class.big() { -1.0 } else { 1.0 };
    let (sprite, look) = match f.class {
        Class::Feeder => ("feeder", 0),
        Class::Panamax => ("panamax", 1),
        Class::Neo => ("neo", 2),
        Class::Ulcv => ("ulcv", 2),
    };
    let big = f.class.big();
    d.sprite(sprite, f.pos + vec2(2.0, 3.0)).flip_x(big).rotate(f.heading).blend(Blend::Darker);
    d.sprite(sprite, f.pos).flip_x(big).rotate(f.heading).tag("feeder", f.id);
    // The hull is drawn at its nearest turned copy, so what stands on it
    // goes by that copy's angle and stays on the deck. It is placed from the
    // pixel the hull's middle lands on, each offset whole pixels: placed
    // from the ship's own position, an offset at an angle rounds one way or
    // the other as the ship glides, and the deck would shiver on its hull.
    let (sin, cos) = trig::sin_cos(shown(f.heading));
    let middle = snap(f.pos);
    let at = |local: Vec2| middle + snap(vec2(cos, sin) * local.x + vec2(-sin, cos) * local.y);
    // The bridge aft, raised: drawn up the screen from the deck.
    let aft = at(vec2(-(h.x - 12.0) * sign, -h.y + 2.0));
    d.sprite("bridge", aft).frame(look).tag("bridge", f.id);
    // Each bay's hatch, and its boxes stacked on it, the top one last.
    let lift = BAY_Y - crate::layout::terminal::BERTH.y - 2.0;
    for k in 0..f.bays.len() {
        let mid = at(vec2(f.bay_off(k), 0.0));
        for (n, row) in f.bays[k].iter().enumerate() {
            let at = mid + vec2(0.0, lift - n as f32 * 3.0);
            let look = Look { row: usize::from(*row & 1), reefer: *row & terminal::REEFER != 0, damaged: false, rail: false };
            container(at, look, f.id * 16 + k as u32, d);
        }
    }
    if matches!(f.phase, Phase::Arriving | Phase::Departing) || f.vel.length() > 2.0 {
        let wiggle = (world.frame / 6 % 2) as f32;
        let stern = at(vec2(-h.x * sign, 0.0));
        let back = -sign * 10.0;
        d.line(stern + vec2(-2.0 * sign, -4.0 - wiggle), stern + vec2(back, -6.0), pal::FOAM);
        d.line(stern + vec2(-2.0 * sign, 4.0 + wiggle), stern + vec2(back, 6.0), pal::FOAM);
    }
}

/// The whole pixel a point is drawn on, as the engine snaps it.
fn snap(p: Vec2) -> Vec2 {
    vec2((p.x + 0.5).floor(), (p.y + 0.5).floor())
}

/// Turned copies of each ship's sprite (its `rotsprite` line in the art).
pub const SHIP_STEPS: u32 = 64;

/// The angle a ship at `heading` is drawn at: its nearest turned copy's.
pub fn shown(heading: f32) -> f32 {
    engine::nearest_step(heading, SHIP_STEPS).map_or(heading, |k| engine::step_angle(k, SHIP_STEPS))
}

/// A box: its colour says its row, a red corner that it was landed hard.
pub fn container(at: Vec2, look: Look, id: u32, d: &mut DrawList) {
    let Look { row, reefer, damaged, rail } = look;
    let r = Rect::centered(at, 18.0, 8.0);
    d.sprite("box", at + vec2(1.0, 2.0)).frame(row.min(1) as u32).blend(Blend::Darker);
    d.sprite("box", at).frame(row.min(1) as u32).tag("box", id);
    if reefer {
        // The white machinery end of a refrigerated box.
        d.sprite("reefer_end", vec2(r.x, r.y)).tag("reefer", id);
    }
    if rail {
        // A dark rail tag across its middle, a white track on it: this one
        // goes by train.
        d.rect(Rect::new(r.x + 6.0, r.y + 2.0, 6.0, 4.0), pal::INK).tag("rail_tag", id);
        d.line(vec2(r.x + 6.0, r.y + 3.0), vec2(r.x + 11.0, r.y + 3.0), pal::HULL_LIT);
        d.line(vec2(r.x + 6.0, r.y + 4.0), vec2(r.x + 11.0, r.y + 4.0), pal::HULL_LIT);
        for x in [7.0, 10.0] {
            d.line(vec2(r.x + x, r.y + 2.0), vec2(r.x + x, r.y + 5.0), pal::HULL_LIT);
        }
    }
    if damaged {
        d.rect(Rect::new(r.x, r.y, 4.0, 4.0), pal::RED).tag("dent", id);
        d.line(vec2(r.x + 1.0, r.y + 3.0), vec2(r.x + 3.0, r.y + 1.0), pal::INK).tag("dent", id);
    }
}

/// How a box looks: its row's color, a reefer's white end, a dent, a rail
/// tag.
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub row: usize,
    pub reefer: bool,
    pub damaged: bool,
    pub rail: bool,
}

impl Look {
    pub fn of(b: &terminal::Boxed) -> Look {
        Look { row: b.row, reefer: b.reefer, damaged: b.damaged, rail: b.rail }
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

/// The yard tractor and its trailer, and any box on the trailer, riding its
/// springs; its exhaust and beacon while it runs.
pub fn tractor(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    let tr = &t.tractor;
    let p = tr.pos;
    let run = vehicles::tractor(world, t, false);
    let dir = if tr.facing_left { -1.0 } else { 1.0 };
    let up = vehicles::lift(p, tr.facing_left, run, world.frame, 1);
    d.rect(Rect::centered(p + vec2(3.0 * dir + 1.0, 4.0), 30.0, 3.0), pal::INK).blend(Blend::Darker);
    let frame = vehicles::frame(p, tr.facing_left, run, world.frame, 1);
    d.sprite("tractor", p).frame(frame).flip_x(tr.facing_left).tag("tractor", 0);
    if let Some(k) = t.on_trailer() {
        let b = &t.boxes[k];
        container(p - vec2(0.0, 5.0 - up), Look::of(b), b.id, d);
    }
    vehicles::exhaust(d, vehicles::ahead(p, 11.0, -10.0 + up, tr.facing_left), tr.vel, run, world.frame, 1, "exhaust", 1);
    vehicles::beacon(d, vehicles::tractor_beacon(p, tr.facing_left) + vec2(0.0, up), run, world.frame, 1, "beacon", 1);
}

/// The quay crane: its legs astride the lane, its boom out over the water,
/// the trolley, the cables and the spreader with any box on it. Drawn last,
/// over everything at the berth.
pub fn crane(world: &World, d: &mut DrawList) {
    let t = &world.terminal;
    let c = &t.crane;
    let x = c.x;
    // Legs and their sills on the two rails, each with a shadow.
    for lx in [x - 12.0, x + 12.0] {
        d.rect(Rect::new(lx + 1.0, 98.0, 6.0, 58.0), pal::INK).blend(Blend::Darker);
    }
    for lx in [x - 12.0, x + 12.0] {
        d.sprite("crane_leg", vec2(lx, 96.0)).tag("crane", 0);
    }
    for y in [104.0, down(144.0)] {
        d.sprite("crane_sill", vec2(x, y)).tag("crane", 0);
    }
    // The boom, out over the ship to the top of the water, its machinery
    // house on the back end.
    let top = TROLLEY_MIN - 26.0;
    d.rect(Rect::new(x - 3.0, top + 4.0, 12.0, down(150.0) - top), pal::INK).blend(Blend::Darker);
    let mut y = top;
    while y < down(150.0) {
        d.sprite("boom", vec2(x, y)).tag("boom", 0);
        y += 12.0;
    }
    d.sprite("boom_tip", vec2(x, top)).tag("boom", 0);
    d.sprite("crane_house", vec2(x, down(152.0))).tag("boom", 0);
    // The cab, under the boom over the quay's edge.
    d.sprite("crane_cab", vec2(x + 8.0, CAB_Y)).tag("crane_cab", 0);
    // The trolley, and the cables down to the spreader.
    let trolley = vec2(x, c.trolley);
    let at = c.spreader();
    for dx in [-4.0, 4.0] {
        d.line(trolley + vec2(dx, 0.0), at + vec2(dx, 0.0), pal::INK).tag("cable", 0);
    }
    d.sprite("trolley", trolley).tag("trolley", 0);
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
    if let Some(fault) = &c.fault {
        fault_gauge(world, fault, foot, d);
    }
}

/// The extinguisher's red cabinet by the yard, and a fire if one burns
/// (M34): flames licking over the box, smoke rising off it and a bar of how
/// far it has burnt; a spray of white from whoever is putting it out.
pub fn fire(world: &World, d: &mut DrawList) {
    use crate::fire::{CABINET, burning_at};
    // Empty while someone has the extinguisher out.
    let out = world.workers().iter().any(|w| w.hands == crate::worker::Hands::Extinguisher);
    d.rect(Rect::new(CABINET.x - 3.0, CABINET.y - 1.0, 9.0, 2.0), pal::INK).blend(Blend::Darker);
    d.sprite("fire_cabinet", CABINET).frame(u32::from(out)).tag("cabinet", u32::from(out));
    let t = &world.terminal;
    let (Some(fire), Some(at)) = (t.fire, burning_at(t)) else { return };
    let f = world.frame as u32;
    // Scorch on the box, then smoke rising and drifting off it.
    d.rect(Rect::new(at.x - 9.0, at.y - 3.0, 18.0, 5.0), pal::INK).blend(Blend::Darker).tag("scorch", fire.id);
    for k in 0..9u32 {
        let rise = ((f / 2 + k * 7) % 28) as f32;
        let x = at.x - 6.0 + ((k * 5) % 11) as f32 + rise / 4.0;
        let size = 4.0 + rise / 5.0;
        let color = if rise < 12.0 { pal::IRON_DARK } else { pal::IRON };
        d.rect(Rect::new(x - size / 2.0, at.y - 9.0 - rise, size, size * 0.8), color).tag("smoke", fire.id);
    }
    // Flames licking up the box's length: red at the root, yellow tips.
    for k in 0..7u32 {
        let h = 4.0 + ((f / 3 + k * 7) % 6) as f32;
        let x = at.x - 10.0 + k as f32 * 3.0;
        let root = if (f / 5 + k).is_multiple_of(2) { pal::RED } else { pal::RED_LIT };
        d.rect(Rect::new(x, at.y - 2.0 - h, 3.0, h + 2.0), root).tag("flame", fire.id);
        d.rect(Rect::new(x + 1.0, at.y - 4.0 - h, 1.0, 3.0), pal::YELLOW).tag("flame", fire.id);
    }
    let burn = crate::seconds(world.tuning.fire.burn).max(1) as f32;
    let left = (1.0 - fire.burnt as f32 / burn).clamp(0.0, 1.0);
    d.rect(Rect::new(at.x - 12.0, at.y + 6.0, 24.0, 2.0), pal::NIGHT).tag("burn", fire.id);
    d.rect(Rect::new(at.x - 12.0, at.y + 6.0, (24.0 * left).max(1.0), 2.0), pal::RED).tag("burn", fire.id);
    // Whoever is spraying it.
    for w in world.workers() {
        if w.hands == crate::worker::Hands::Extinguisher && w.near(at, world.tuning.fire.spray_reach) && fire.doused > 0 {
            let from = w.pos + vec2(0.0, -7.0);
            d.line(from, at - vec2(0.0, 3.0), pal::FOAM).tag("spray", fire.id);
        }
    }
}

/// A broken crane (M31): a red light blinking at its cab, and over the foot
/// of its ladder the fitter's gauge, its green middle, the needle sweeping
/// and a pip for each step done.
fn fault_gauge(world: &World, fault: &crate::repair::Fault, foot: Vec2, d: &mut DrawList) {
    let tuning = &world.tuning;
    if (world.frame / 20).is_multiple_of(2) {
        let cab = vec2(world.terminal.crane.x + 8.0, CAB_Y);
        d.rect(Rect::new(cab.x - 1.0, cab.y - 2.0, 3.0, 3.0), pal::RED).tag("crane_fault", 0);
    }
    // On the quay left of the leg, clear of the ship and the lattice.
    let gauge = Rect::new(foot.x - 36.0, foot.y - 14.0, 32.0, 5.0);
    d.rect(Rect::new(gauge.x - 1.0, gauge.y - 1.0, gauge.w + 2.0, gauge.h + 2.0), pal::INK).tag("repair_gauge", 0);
    d.rect(gauge, pal::RED).tag("repair_gauge", 0);
    let green = (gauge.w * tuning.repair.band).round();
    d.rect(Rect::new(gauge.x + ((gauge.w - green) / 2.0).round(), gauge.y, green, gauge.h), pal::GREEN).tag("repair_gauge", 0);
    let n = crate::repair::needle(fault, world.frame, tuning);
    let x = (gauge.x + n * (gauge.w - 1.0)).round();
    d.rect(Rect::new(x, gauge.y - 2.0, 1.0, gauge.h + 4.0), pal::YELLOW).tag("repair_needle", 0);
    for k in 0..tuning.repair.steps {
        let color = if k < u32::from(fault.steps) { pal::GREEN } else { pal::INK };
        d.rect(Rect::new(gauge.x + k as f32 * 5.0, gauge.y - 6.0, 3.0, 3.0), color).tag("repair_step", k);
    }
}

/// Where a crane driver is drawn: in its cab.
pub fn cab(world: &World) -> Vec2 {
    vec2(world.terminal.crane.x + 8.0, CAB_Y + 4.0)
}
