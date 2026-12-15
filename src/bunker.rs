//! The bunker barge (M30): once it is bought, some of the ships that come
//! alongside the box berth and the east berth want fuel. You board the barge
//! from its stair at the small quay's east end, steer it round to the ship's
//! seaward side, stop at the yellow flag midships and hold Z to pump. A load
//! fuels one ship; back at its mooring it fills again. A ship being fuelled
//! waits for the barge before it sails; one that is not fuelled by the time
//! its boxes are off leaves without. Touching a hull hard costs a repair and
//! the clean job.

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::mastery::{Job, Mastery};
use crate::terminal::{Feeder, Phase, Terminal};
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning, seconds};

/// The barge's mooring, at the small quay's east end clear of the
/// coaster's stern line and the tug, and the stair to it.
pub const HOME: Vec2 = Vec2 { x: 584.0, y: 94.0 };
pub const STAIR: Vec2 = Vec2 { x: 584.0, y: 110.0 };
/// Half its length and half its beam.
pub const HALF: Vec2 = Vec2 { x: 10.0, y: 5.0 };
/// The water it may drive in: from the small quay's east end along the
/// berths, between the bars at the top of the view and the quay's edge.
pub const WEST: f32 = 572.0;
pub const TOP: f32 = 24.0;
pub const BOTTOM: f32 = 96.0;

/// Whether a ship alongside wants fuel from the barge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bunker {
    /// Not yet alongside, or no barge.
    #[default]
    Unasked,
    Wants,
    Fueled,
    No,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Barge {
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing_left: bool,
    /// Carrying a load: enough for one ship.
    pub full: bool,
    /// Steps spent filling at the mooring.
    pub filling: u32,
    /// The ship being fuelled, by berth (true for east) and id, and the steps
    /// pumped into it so far.
    pub at: Option<(bool, u32)>,
    pub pumped: u32,
    /// It touched a hull hard since it last filled: the next ship is not a
    /// clean job.
    pub bumped: bool,
}

impl Default for Barge {
    fn default() -> Self {
        Barge { pos: HOME, vel: Vec2::ZERO, facing_left: false, full: true, filling: 0, at: None, pumped: 0, bumped: false }
    }
}

impl Barge {
    pub fn speed(&self) -> f32 {
        self.vel.length()
    }

    pub fn home(&self, tuning: &Tuning) -> bool {
        self.pos.distance(HOME) <= tuning.bunker.home_reach
    }

    /// The share of the pump done, 0 to 1.
    pub fn progress(&self, tuning: &Tuning) -> f32 {
        self.pumped as f32 / seconds(tuning.bunker.pump).max(1) as f32
    }
}

/// Where the barge lies to fuel `ship`: off its seaward side, midships, in
/// world coordinates (`dx` is the east berth's offset).
pub fn point(ship: &Feeder, dx: f32) -> Vec2 {
    let half = ship.class.half();
    ship.at(vec2(0.0, -(half.y + HALF.y + 1.0))) + vec2(dx, 0.0)
}

/// Whether a ship with id `id` wants fuel: about `share` of them, the same
/// ones every time, so the day's other luck does not change.
pub fn wants(id: u32, share: f32) -> bool {
    let h = id.wrapping_mul(2_654_435_761).rotate_right(13) % 1000;
    (h as f32) < share * 1000.0
}

/// Each step, with the barge bought: ships just alongside say whether they
/// want fuel, and the one being fuelled is held at its berth.
pub fn tend(barge: &Barge, west: &mut Terminal, east: &mut Terminal, tuning: &Tuning) {
    for (is_east, t) in [(false, west), (true, east)] {
        let dx = if is_east { crate::layout::east::DX } else { 0.0 };
        for ship in t.feeders.iter_mut() {
            if ship.phase == Phase::Alongside && ship.bunker == Bunker::Unasked {
                ship.bunker = if wants(ship.id, tuning.bunker.share) { Bunker::Wants } else { Bunker::No };
            }
            ship.bunkering = barge.at == Some((is_east, ship.id))
                && barge.pumped > 0
                && barge.pos.distance(point(ship, dx)) <= tuning.bunker.reach;
        }
    }
}

/// Boards the barge from its stair, while it lies at its mooring and nobody
/// else is on it.
pub fn mount(worker: &mut Worker, barge: &Barge, taken: bool, newly_a: bool, tuning: &Tuning, events: &mut Vec<Event>) -> bool {
    if !newly_a || taken || worker.hands != Hands::Empty {
        return false;
    }
    if !worker.near(STAIR, tuning.bunker.mount_reach) || !barge.home(tuning) {
        return false;
    }
    worker.hands = Hands::Barge;
    worker.pos = barge.pos;
    events.push(Event::Mounted { at: Place::NONE });
    true
}

/// A step of the barge under its skipper: the arrows push it, held off the
/// ships' hulls; Z held at a ship's flag pumps; at the mooring it fills, and
/// `b` there, slow, climbs off.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    skipper: &mut Worker,
    barge: &mut Barge,
    west: &mut Terminal,
    east: &mut Terminal,
    width: f32,
    input: &Input,
    newly: Input,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let t = &tuning.bunker;
    let way = vec2(input.axis_x(), input.axis_y());
    let thrust = if way == Vec2::ZERO { Vec2::ZERO } else { way.normalized() * t.accel };
    barge.vel += thrust * DT;
    barge.vel *= (1.0 - t.drag * DT).max(0.0);
    if barge.vel.length() > t.top {
        barge.vel = barge.vel.normalized() * t.top;
    }
    if way == Vec2::ZERO && barge.vel.length() < 0.5 {
        barge.vel = Vec2::ZERO;
    }
    if barge.vel.x.abs() > 1.0 {
        barge.facing_left = barge.vel.x < 0.0;
    }
    barge.pos += barge.vel * DT;
    keep_in(barge, width);
    for (is_east, terminal) in [(false, &*west), (true, &*east)] {
        let dx = if is_east { crate::layout::east::DX } else { 0.0 };
        for ship in &terminal.feeders {
            if fend(barge, ship, dx) > t.bump {
                barge.bumped = true;
                ledger.money -= t.bump_cost;
                stats.earned -= t.bump_cost;
                events.push(Event::BargeBumped { cost: t.bump_cost, at: Place::NONE });
            }
        }
    }
    keep_in(barge, width);
    skipper.pos = barge.pos;
    skipper.facing_left = barge.facing_left;
    skipper.walked = u32::from(barge.speed() > 1.0);

    pump(barge, west, east, input.a, ledger, mastery, stats, tuning, events);

    if !barge.full && barge.home(tuning) && barge.speed() <= t.slow {
        barge.filling += 1;
        if barge.filling >= seconds(t.fill) {
            barge.full = true;
            barge.filling = 0;
            barge.bumped = false;
            events.push(Event::BargeFilled { at: Place::NONE });
        }
    } else {
        barge.filling = 0;
    }
    if newly.b && barge.speed() <= t.slow && barge.home(tuning) {
        barge.pos = HOME;
        barge.vel = Vec2::ZERO;
        skipper.hands = Hands::Empty;
        skipper.pos = STAIR;
        skipper.walked = 0;
        events.push(Event::Dismounted { at: Place::NONE });
    }
}

fn keep_in(barge: &mut Barge, width: f32) {
    let held = vec2(barge.pos.x.clamp(WEST, width - 12.0), barge.pos.y.clamp(TOP, BOTTOM));
    if held.x != barge.pos.x {
        barge.vel.x = 0.0;
    }
    if held.y != barge.pos.y {
        barge.vel.y = 0.0;
    }
    barge.pos = held;
}

/// The barge against a ship's hull: held outside it. Returns how fast it was
/// going into the hull, 0 if it is clear.
fn fend(barge: &mut Barge, ship: &Feeder, dx: f32) -> f32 {
    let half = ship.class.half();
    let (along, across) = ship.axes();
    let off = barge.pos - (ship.pos + vec2(dx, 0.0));
    let s = off.dot(along);
    let d = off.dot(across);
    let reach = half.y + HALF.y;
    if s.abs() > half.x + HALF.x || d.abs() >= reach {
        return 0.0;
    }
    let side = if d < 0.0 { -1.0 } else { 1.0 };
    let out = across * side;
    barge.pos += out * (reach - d.abs());
    let into = barge.vel.dot(-out);
    if into > 0.0 {
        barge.vel += out * into;
    }
    into.max(0.0)
}

/// Z held at a ship's flag, the barge full and stopped, pumps its load in;
/// moving off the flag takes the hose off, and the ship's count starts again.
#[allow(clippy::too_many_arguments)]
fn pump(
    barge: &mut Barge,
    west: &mut Terminal,
    east: &mut Terminal,
    held: bool,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let t = &tuning.bunker;
    let here = [(false, &mut *west), (true, &mut *east)].into_iter().find_map(|(is_east, terminal)| {
        let dx = if is_east { crate::layout::east::DX } else { 0.0 };
        terminal
            .feeders
            .iter()
            .find(|ship| {
                ship.phase == Phase::Alongside
                    && ship.bunker == Bunker::Wants
                    && barge.pos.distance(point(ship, dx)) <= t.reach
            })
            .map(|ship| (is_east, ship.id))
    });
    if barge.at.is_some() && barge.at != here {
        barge.at = None;
        barge.pumped = 0;
    }
    let Some((is_east, id)) = here else { return };
    if !held || !barge.full || barge.speed() > t.slow {
        return;
    }
    if barge.at.is_none() {
        barge.at = Some((is_east, id));
        barge.pumped = 0;
        events.push(Event::HoseOn { at: Place::NONE });
    }
    barge.pumped += 1;
    if barge.pumped < seconds(t.pump) {
        return;
    }
    let terminal = if is_east { east } else { west };
    if let Some(ship) = terminal.feeders.iter_mut().find(|s| s.id == id) {
        ship.bunker = Bunker::Fueled;
        ship.bunkering = false;
    }
    barge.full = false;
    barge.at = None;
    barge.pumped = 0;
    ledger.money += t.pay;
    stats.earned += t.pay;
    stats.bunkered += 1;
    let clean = !barge.bumped;
    if clean {
        mastery.credit(Job::Bunker, 1, tuning, events);
    }
    events.push(Event::Bunkered { ship: id, pay: t.pay, clean, at: Place::NONE });
}
