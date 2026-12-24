//! Deep water: a Panamax brought in from the sea. It waits at the channel's
//! mouth for its pilot, who boards from the station at the quay's east end
//! and steers it up the channel against the tide, between the banks, to a
//! stop off its berth. There the tug takes over: a small boat that pushes
//! against the ship's side to move it and turn it, until it lies flat against
//! the fenders. Touching a bank, or the quay too fast, costs money and the
//! clean work that mastery counts.

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::layout::deep::{
    BASIN_BOTTOM, BASIN_TOP, BASIN_WEST, BERTH, CHANNEL_X0, NORTH_BANK, PILOT_STATION, SOUTH_BANK, TUG_HOME,
    TUG_WATER, TURN,
};
use crate::mastery::{Job, Mastery};
use crate::terminal::{Feeder, Phase, Terminal, Water};
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning};

/// The harbor tug, moored by its stair at the basin's west end.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tug {
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing_left: bool,
}

impl Default for Tug {
    fn default() -> Self {
        Tug::at(TUG_HOME)
    }
}

impl Tug {
    /// Moored at `home`.
    pub fn at(home: Vec2) -> Self {
        Tug { pos: home, vel: Vec2::ZERO, facing_left: false }
    }

    pub fn speed(&self) -> f32 {
        self.vel.length()
    }
}

/// The Panamax in the channel or off its berth, if any.
pub fn underway(terminal: &Terminal) -> Option<&Feeder> {
    terminal.feeders.iter().find(|f| matches!(f.phase, Phase::Channel | Phase::Turning))
}

/// Boards the waiting Panamax as its pilot from the station, or the tug from
/// its stair: an empty-handed worker, nobody else at it.
#[allow(clippy::too_many_arguments)]
pub fn mount(
    worker: &mut Worker,
    terminal: &Terminal,
    pilot_taken: bool,
    tug_taken: bool,
    newly_a: bool,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    if !newly_a || worker.hands != Hands::Empty {
        return false;
    }
    let waiting = terminal.feeders.iter().find(|f| f.phase == Phase::Channel);
    if let Some(ship) = waiting
        && !pilot_taken
        && worker.near(PILOT_STATION, tuning.pilot.mount_reach)
    {
        worker.hands = Hands::Pilot;
        worker.pos = ship.bridge();
        events.push(Event::Mounted { at: Place::NONE });
        return true;
    }
    if !tug_taken
        && worker.near(terminal.tug_stair(), tuning.tug.mount_reach)
        && terminal.tug.pos.distance(terminal.tug_home()) <= tuning.tug.home_reach
    {
        worker.hands = Hands::Tug;
        worker.pos = terminal.tug.pos;
        events.push(Event::Mounted { at: Place::NONE });
        return true;
    }
    false
}

/// A step of the pilot on the bridge: the arrows are their orders. Once the
/// ship is handed to the tug, or gone, they go back ashore at the station;
/// `b` with the ship stopped does the same.
pub fn steer(pilot: &mut Worker, terminal: &mut Terminal, input: &Input, newly: Input, tuning: &Tuning, events: &mut Vec<Event>) {
    let ship = terminal.feeders.iter_mut().find(|f| f.phase == Phase::Channel);
    let Some(ship) = ship else {
        ashore(pilot, PILOT_STATION, events);
        return;
    };
    ship.helm = vec2(input.axis_x(), input.axis_y());
    ship.aboard = true;
    pilot.pos = ship.bridge();
    pilot.walked = 0;
    if newly.b && ship.vel.length() <= tuning.pilot.slow {
        ship.helm = Vec2::ZERO;
        ship.aboard = false;
        ashore(pilot, PILOT_STATION, events);
    }
}

fn ashore(worker: &mut Worker, at: Vec2, events: &mut Vec<Event>) {
    worker.hands = Hands::Empty;
    worker.pos = at;
    worker.walked = 0;
    events.push(Event::Dismounted { at: Place::NONE });
}

/// A step of the tug under its skipper: the arrows push it; against the
/// ship's side it pushes the ship. `b` at its mooring, slow, climbs off.
pub fn tow(skipper: &mut Worker, terminal: &mut Terminal, input: &Input, newly: Input, tuning: &Tuning, events: &mut Vec<Event>) {
    let t = &tuning.tug;
    let water = terminal.tug_water();
    let (home, stair) = (terminal.tug_home(), terminal.tug_stair());
    let tug = &mut terminal.tug;
    let way = vec2(input.axis_x(), input.axis_y());
    let thrust = if way == Vec2::ZERO { Vec2::ZERO } else { way.normalized() * t.accel };
    tug.vel += thrust * DT;
    tug.vel *= (1.0 - t.drag * DT).max(0.0);
    if tug.vel.length() > t.top {
        tug.vel = tug.vel.normalized() * t.top;
    }
    if way == Vec2::ZERO && tug.vel.length() < 0.5 {
        tug.vel = Vec2::ZERO;
    }
    if tug.vel.x.abs() > 1.0 {
        tug.facing_left = tug.vel.x < 0.0;
    }
    tug.pos += tug.vel * DT;
    let held = vec2(tug.pos.x.clamp(water.x, water.right()), tug.pos.y.clamp(water.y, water.bottom()));
    if held.x != tug.pos.x {
        tug.vel.x = 0.0;
    }
    if held.y != tug.pos.y {
        tug.vel.y = 0.0;
    }
    tug.pos = held;
    for ship in terminal.feeders.iter_mut() {
        fend(tug, ship, thrust, tuning);
    }
    tug.pos = vec2(tug.pos.x.clamp(water.x, water.right()), tug.pos.y.clamp(water.y, water.bottom()));
    skipper.pos = tug.pos;
    skipper.facing_left = tug.facing_left;
    skipper.walked = u32::from(tug.speed() > 1.0);
    if newly.b && tug.speed() <= 2.0 && tug.pos.distance(home) <= t.home_reach {
        tug.pos = home;
        tug.vel = Vec2::ZERO;
        ashore(skipper, stair, events);
    }
}

/// The tug against a ship's hull: it is held outside it, and what it pushes
/// into the hull moves and turns a ship waiting off its berth.
fn fend(tug: &mut Tug, ship: &mut Feeder, thrust: Vec2, tuning: &Tuning) {
    let t = &tuning.tug;
    let half = ship.class.half();
    let (along, across) = ship.axes();
    let off = tug.pos - ship.pos;
    let s = off.dot(along);
    let d = off.dot(across);
    let reach = half.y + t.radius;
    if s.abs() > half.x + t.radius || d.abs() >= reach {
        return;
    }
    // Out the nearer side: the long sides, or past an end.
    let side = if d < 0.0 { -1.0 } else { 1.0 };
    let out = across * side;
    tug.pos += out * (reach - d.abs());
    let into = tug.vel.dot(-out);
    if into > 0.0 {
        tug.vel += out * into;
    }
    if ship.phase != Phase::Turning {
        return;
    }
    let shove = thrust.dot(-out).max(0.0);
    let force = -out * shove * t.push;
    ship.push += force;
    let arm = along * s;
    ship.torque += (arm.x * force.y - arm.y * force.x) * t.turn / t.push.max(0.0001);
}

/// Where the tug pushes a ship waiting off its berth from, on its seaward
/// side: at its high end until it lies flat, then amidships. A high end lifted
/// past the top of the tug's `water` is pushed nearer the middle, where the
/// hull's side is low enough to reach.
pub fn push_at(ship: &Feeder, water: Rect, tuning: &Tuning) -> Vec2 {
    let h = ship.class.half();
    let mut s = if ship.heading.abs() > 0.03 {
        -ship.heading.signum() * 0.75 * h.x
    } else {
        (-ship.heading * 20.0).clamp(-0.3, 0.3) * h.x
    };
    let depth = h.y + tuning.tug.radius + 0.5;
    let (sin, cos) = trig::sin_cos(ship.heading);
    if sin.abs() > 0.001 {
        let reach = (water.y + 1.0 - ship.pos.y + cos * depth) / sin;
        s = if sin > 0.0 { s.max(reach.min(0.0)) } else { s.min(reach.max(0.0)) };
    }
    ship.at(vec2(s, -depth))
}

/// How far clear of a bank a hull must come before touching it again costs
/// again.
const CLEAR: f32 = 3.0;

/// A step of a Panamax on the water: under its pilot's orders in the
/// channel, or pushed by the tug off its berth.
#[allow(clippy::too_many_arguments)]
pub fn sail(
    ship: &mut Feeder,
    water: &Water,
    clock: u32,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    match ship.phase {
        Phase::Channel => helm(ship, water, tuning),
        Phase::Turning => pushed(ship, tuning),
        _ => return,
    }
    ship.pos += ship.vel * DT;
    ship.heading += ship.spin * DT;
    ship.helm = Vec2::ZERO;
    ship.push = Vec2::ZERO;
    ship.torque = 0.0;
    match ship.phase {
        Phase::Channel => {
            if let Some(closing) = banks(ship, water) {
                // Coming onto it under way, turning or sliding, is a touch;
                // leaning on it, as the tide sets her, is not.
                if !ship.contact && closing > tuning.pilot.bank_ok {
                    let cost = tuning.pilot.bank_cost;
                    ledger.money -= cost;
                    stats.earned -= cost;
                    stats.damaged += 1;
                    ship.touched = true;
                    ship.contact = true;
                    events.push(Event::BankTouched { ship: ship.id, cost, at: Place::NONE });
                }
            } else if bank_push(ship, water, CLEAR) == Vec2::ZERO {
                // A graze that has not yet come clear is the same touch.
                ship.contact = false;
            }
            if ship.pos.distance(TURN) <= tuning.pilot.reach && ship.vel.length() <= tuning.pilot.slow {
                // The helm amidships: it lies as it stopped, for the tug.
                ship.phase = Phase::Turning;
                ship.spin = 0.0;
                ship.contact = false;
                let clean = !ship.touched;
                if clean {
                    mastery.credit(Job::Pilot, 1, tuning, events);
                }
                ship.touched = false;
                events.push(Event::ShipTurned { ship: ship.id, clean });
            }
        }
        Phase::Turning => {
            quay(ship, ledger, stats, tuning, events);
            let berth = ship.class.berth();
            // At the fenders, its lines warp it along to its berth: the tug
            // only pushes across, and it may have stopped short or long.
            if ship.contact || (ship.pos.y - berth.y).abs() <= 3.0 {
                let step = tuning.tug.warp * DT;
                ship.pos.x += (berth.x - ship.pos.x).clamp(-step, step);
            }
            let flat = (ship.pos.y - berth.y).abs() <= 3.0
                && ship.heading.abs() <= 0.03
                && ship.vel.length() <= 3.0
                && ship.spin.abs() <= 0.03
                && (ship.pos.x - berth.x).abs() <= 24.0;
            if flat {
                ship.phase = Phase::Alongside;
                ship.pos = berth;
                ship.heading = 0.0;
                ship.vel = Vec2::ZERO;
                ship.spin = 0.0;
                ship.berthed_at = clock;
                if !ship.touched {
                    mastery.credit(Job::Tug, 1, tuning, events);
                }
                events.push(Event::FeederBerthed { feeder: ship.id });
            }
        }
        _ => {}
    }
}

/// The pilot's orders move the ship: it makes way along its length, slides
/// little sideways, turns with the helm only as fast as it moves, and the
/// tide sets it north in the channel. With no pilot aboard it lies at anchor.
fn helm(ship: &mut Feeder, water: &Water, tuning: &Tuning) {
    let p = &tuning.pilot;
    if !ship.aboard {
        // At anchor, waiting for the pilot: the tide does not move it.
        ship.vel *= (1.0 - 2.0 * DT).max(0.0);
        ship.spin = 0.0;
        return;
    }
    let (along, across) = ship.axes();
    // Ahead is west: the bow is the ship's west end.
    let ahead = -ship.helm.x.clamp(-1.0, 1.0);
    let handling = ship.class.handling(tuning);
    let mut fore = ship.vel.dot(-along) + ahead * p.accel * handling * DT;
    let mut side = ship.vel.dot(across);
    fore *= (1.0 - p.drag * DT).max(0.0);
    side *= (1.0 - p.side_drag * DT).max(0.0);
    // In fog it keeps to a slow speed.
    let top = p.top * water.top;
    fore = fore.clamp(-top / 2.0, top);
    ship.vel = -along * fore + across * side;
    // Up on the helm turns the bow north. The bow is at -along, so its y
    // falls as the heading rises. It answers less the slower it goes, but
    // keeps some steerage when nearly stopped; let go, the helm comes back
    // amidships and the ship eases back to straight.
    let steerage = (fore.abs() / p.top).clamp(0.0, 1.0).sqrt();
    ship.spin = if ship.helm.y == 0.0 {
        -ship.heading * p.steady * steerage
    } else {
        -ship.helm.y.clamp(-1.0, 1.0) * p.turn * handling * steerage
    };
    ship.pos.y -= current_from(ship.pos.x, water.x0, tuning) * water.set * DT;
}

/// How fast the tide sets a ship north at `x`: strong and uneven in the
/// channel, weak in the basin.
pub fn current(x: f32, tuning: &Tuning) -> f32 {
    current_from(x, CHANNEL_X0, tuning)
}

/// The same, with the channel starting at `x0`.
pub fn current_from(x: f32, x0: f32, tuning: &Tuning) -> f32 {
    let set = if x > x0 { 0.6 + 0.4 * trig::sin(x / 50.0) } else { 0.3 };
    tuning.pilot.current * set
}

/// The tug's push and the wind move the ship off its berth; the water slows it.
fn pushed(ship: &mut Feeder, tuning: &Tuning) {
    let t = &tuning.tug;
    let handling = ship.class.handling(tuning);
    ship.vel += ship.push * handling * DT;
    ship.spin += ship.torque * handling * DT;
    ship.vel *= (1.0 - t.ship_drag * DT).max(0.0);
    ship.spin *= (1.0 - t.spin_drag * DT).max(0.0);
    ship.pos.y -= t.wind * DT;
}

/// How far in from its tip the bow's side is, at so many rows in from the
/// rail, as the hulls are drawn: the north side, then the south side.
const BOW: [[(f32, f32); 5]; 2] = [
    [(1.0, 26.0), (2.0, 15.0), (3.0, 11.0), (5.0, 7.0), (8.0, 3.0)],
    [(1.0, 16.0), (2.0, 12.0), (3.0, 10.0), (5.0, 7.0), (8.0, 3.0)],
];

/// The hull's outline as drawn, in its own coordinates (x along, y across):
/// the square stern, points along both sides, and the bow's taper to its
/// tip. A Panamax's bow is to the west, a feeder's to the east.
pub fn outline(ship: &Feeder) -> Vec<Vec2> {
    let h = ship.class.half();
    let bow = if ship.class.big() { -1.0 } else { 1.0 };
    // The deck's rails, a row in from the sprite's edge.
    let side = h.y - 1.0;
    let mut points = vec![vec2(-bow * h.x, -side), vec2(-bow * h.x, side), vec2(bow * (h.x - 1.0), 0.0)];
    // From the stern toward the bow, as far as its taper begins.
    let mut t = 20.0;
    while t < 2.0 * h.x - 26.0 {
        let x = bow * (t - h.x);
        points.push(vec2(x, -side));
        points.push(vec2(x, side));
        t += 20.0;
    }
    for (k, sign) in [(0, -1.0), (1, 1.0)] {
        for (rows, inset) in BOW[k] {
            points.push(vec2(bow * (h.x - inset), sign * (side - rows + 1.0)));
        }
    }
    points
}

/// Keeps the hull off the banks of the channel, the top of the basin, the
/// quay, the small quay's end and any ship at the east berth; whether it
/// met one now, and if so how fast it was coming onto it.
fn banks(ship: &mut Feeder, water: &Water) -> Option<f32> {
    let closing = closing(ship, water);
    let push = bank_push(ship, water, 0.0);
    if push == Vec2::ZERO {
        return None;
    }
    ship.pos += push;
    // It scrapes along: the way into the bank goes, and a little of the rest.
    ship.vel *= 0.995;
    if push.y > 0.0 {
        ship.vel.y = ship.vel.y.max(0.0);
    }
    if push.y < 0.0 {
        ship.vel.y = ship.vel.y.min(0.0);
    }
    if push.x != 0.0 {
        ship.vel.x = ship.vel.x.max(0.0);
    }
    Some(closing)
}

/// The fastest any point of the hull past a bank is moving onto it, its
/// turn included: the bow swung into a bank moves fast though the ship
/// barely makes way.
fn closing(ship: &Feeder, water: &Water) -> f32 {
    let (along, across) = ship.axes();
    let mut fastest = 0.0f32;
    for local in outline(ship) {
        let c = ship.at(local);
        let v = ship.vel + (across * local.x - along * local.y) * ship.spin;
        let (top, bottom) = limits(c.x, water);
        if c.y < top {
            fastest = fastest.max(-v.y);
        }
        if c.y > bottom {
            fastest = fastest.max(v.y);
        }
        if c.x < BASIN_WEST {
            fastest = fastest.max(-v.x);
        }
    }
    fastest
}

/// The north and south limits at `x`: the channel's banks or the basin's,
/// and the north side of a ship beside.
fn limits(x: f32, water: &Water) -> (f32, f32) {
    let (top, mut bottom) = if x > water.x0 { (NORTH_BANK, SOUTH_BANK) } else { (BASIN_TOP, BASIN_BOTTOM) };
    for [x0, x1, north] in &water.beside {
        if x >= *x0 && x <= *x1 {
            bottom = bottom.min(*north);
        }
    }
    (top, bottom)
}

/// How far the hull must move to lie `margin` clear of every bank: zero
/// when it does.
fn bank_push(ship: &Feeder, water: &Water, margin: f32) -> Vec2 {
    let mut push = Vec2::ZERO;
    // The hull as drawn: its bow tapers, so a bow swung toward a bank does
    // not meet it before the bow you see does.
    for local in outline(ship) {
        let c = ship.at(local);
        let (top, bottom) = limits(c.x, water);
        let (top, bottom, west) = (top + margin, bottom - margin, BASIN_WEST + margin);
        if c.y < top {
            push.y = push.y.max(top - c.y);
        }
        if c.y > bottom {
            push.y = push.y.min(bottom - c.y);
        }
        if c.x < west {
            push.x = push.x.max(west - c.x);
        }
    }
    push
}

/// The quay stops the hull at the fenders; coming against them faster than
/// the fenders take is a hard hit.
fn quay(ship: &mut Feeder, ledger: &mut Ledger, stats: &mut DayStats, tuning: &Tuning, events: &mut Vec<Event>) {
    let h = ship.class.half();
    let line = BERTH.y + crate::terminal::Class::Panamax.half().y;
    let lows = [ship.at(vec2(-h.x, h.y)), ship.at(vec2(h.x, h.y))];
    let (k, deepest) = if lows[0].y > lows[1].y { (0, lows[0]) } else { (1, lows[1]) };
    // Off its berth the ship keeps room north of it for the tug: stopped
    // further north, it drifts down to leave it.
    let top = TUG_WATER.y + 2.0 * tuning.tug.radius + 2.0;
    let short = top - (ship.pos.y - h.y);
    if short > 0.0 {
        ship.vel.y = ship.vel.y.max(short.min(8.0) * 1.5);
    }
    if deepest.y <= line {
        ship.contact = false;
        return;
    }
    ship.pos.y -= deepest.y - line;
    let end = if k == 0 { -h.x } else { h.x };
    let closing = ship.vel.y + ship.spin * end * trig::cos(ship.heading);
    if !ship.contact && closing > tuning.tug.fender_ok {
        let cost = tuning.tug.hit_cost;
        ledger.money -= cost;
        stats.earned -= cost;
        stats.damaged += 1;
        ship.touched = true;
        events.push(Event::QuayHit { ship: ship.id, cost, at: Place::NONE });
    }
    ship.contact = true;
    if ship.vel.y > 0.0 {
        ship.vel.y *= -0.2;
    }
    ship.spin *= 0.8;
}
