//! The container berth: a feeder alongside, a quay crane on rails over it,
//! a truck lane under the crane and a stacking yard behind, worked by a yard
//! tractor.
//!
//! The crane driver runs the crane along the quay and the trolley out over
//! the ship and back over the lane. The box hangs on cables and swings: it
//! lags behind each push and sways on after it, so the driver has to chase
//! the swing out before setting down. Picked from a bay of the feeder, a box
//! goes straight onto the tractor's trailer if it waits in the lane under the
//! crane, or onto the ground in the lane. Set down swinging and it lands
//! hard: it still counts, less the cost of the damage, and earns no mastery.
//!
//! The tractor carries boxes from the lane to the yard. Each box is marked
//! for row A or row B; in the right row a truck takes it a while later and
//! the box is paid for.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::{DayStats, Logged};
use crate::economy::Ledger;
use crate::layout::terminal::{
    BAY_Y, BAYS, BERTH, CRANE_HOME, CRANE_MAX, CRANE_MIN, DRIVE, GROUND, LADDER, LANE_Y, OFFSHORE, SLOTS,
    TRACTOR_HOME, TROLLEY_MAX, TROLLEY_MIN, slot,
};
use crate::mastery::{Job, Mastery};
use crate::port::Port;
use crate::worker::{Hands, Worker};
use crate::{Event, Ids, Tuning, seconds};

/// Names painted on feeders' bows.
pub const NAMES: [&str; 8] =
    ["Nordkap", "Baltic Way", "Sea Wren", "Kestrel", "Hanna B", "Teal Bay", "Orsa", "Mira K"];

/// The row letters, for the marks on boxes and the yard's signs.
pub const ROW_NAMES: [&str; 2] = ["A", "B"];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Phase {
    Arriving,
    Alongside,
    Departing,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feeder {
    pub id: u32,
    pub name: String,
    /// Its middle.
    pub pos: Vec2,
    pub phase: Phase,
    /// The boxes still in each bay; each box's row is in `rows`, the top of
    /// each bay last.
    pub bays: [Vec<u8>; 6],
    /// How many boxes it brought.
    pub cargo: u32,
    /// The clock it came alongside.
    pub berthed_at: u32,
}

impl Feeder {
    /// Boxes still aboard.
    pub fn left(&self) -> u32 {
        self.bays.iter().map(|b| b.len() as u32).sum()
    }

    /// The x of bay `bay` now.
    pub fn bay_x(&self, bay: usize) -> f32 {
        self.pos.x + BAYS[bay]
    }
}

/// Where a box is once it is off the ship.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "at", rename_all = "snake_case")]
pub enum Spot {
    /// Hanging under the crane's spreader.
    Spreader,
    /// On the tractor's trailer.
    Trailer,
    /// On the ground in the lane, at `GROUND[spot]`.
    Ground { spot: usize },
    /// In slot `slot` of yard row `row`; a truck takes it in `left` steps.
    Yard { row: usize, slot: usize, left: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Boxed {
    pub id: u32,
    pub spot: Spot,
    /// The yard row it belongs in: 0 for A, 1 for B.
    pub row: usize,
    pub damaged: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Crane {
    /// The gantry's x on its rails, and its speed.
    pub x: f32,
    pub vx: f32,
    /// The trolley's y: out over the ship up the screen, in over the lane.
    pub trolley: f32,
    pub tv: f32,
    /// How far the spreader hangs off from under the trolley, and its speed.
    pub swing: Vec2,
    pub sv: Vec2,
    /// Steps the hoist has left to run; the crane holds still meanwhile.
    pub hoist: u32,
}

impl Crane {
    pub fn parked() -> Crane {
        Crane {
            x: CRANE_HOME,
            vx: 0.0,
            trolley: TROLLEY_MAX - 6.0,
            tv: 0.0,
            swing: Vec2::ZERO,
            sv: Vec2::ZERO,
            hoist: 0,
        }
    }

    /// Where the spreader, and any box on it, is.
    pub fn spreader(&self) -> Vec2 {
        vec2(self.x, self.trolley) + self.swing
    }

    /// The foot of its ladder, on the quay.
    pub fn ladder(&self) -> Vec2 {
        vec2(self.x + LADDER.x, LADDER.y)
    }

    /// The spreader swings little enough to set down gently.
    pub fn steady(&self, tuning: &Tuning) -> bool {
        self.swing.length() <= tuning.crane.swing_ok
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tractor {
    /// The middle of its trailer.
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing_left: bool,
}

impl Tractor {
    pub fn parked() -> Tractor {
        Tractor { pos: TRACTOR_HOME, vel: Vec2::ZERO, facing_left: true }
    }

    pub fn speed(&self) -> f32 {
        self.vel.length()
    }
}

/// The container berth's day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Terminal {
    /// The clocks at which feeders are due today, in order.
    pub due: Vec<u32>,
    pub feeders: Vec<Feeder>,
    pub boxes: Vec<Boxed>,
    pub crane: Crane,
    pub tractor: Tractor,
    pub rng: Rng,
}

impl Default for Terminal {
    fn default() -> Self {
        Terminal {
            due: Vec::new(),
            feeders: Vec::new(),
            boxes: Vec::new(),
            crane: Crane::parked(),
            tractor: Tractor::parked(),
            rng: Rng::new(5),
        }
    }
}

impl Terminal {
    /// The berth on the morning of day `number`: feeders due once they can come.
    pub fn for_day(number: u32, port: &Port, tuning: &Tuning) -> Terminal {
        let mut rng = Rng::new(u64::from(number) * 7_368_787 + 23);
        let due = if port.feeders() { plan(&mut rng, tuning) } else { Vec::new() };
        Terminal { due, rng, ..Terminal::default() }
    }

    /// The feeder alongside, if any.
    pub fn alongside(&self) -> Option<&Feeder> {
        self.feeders.iter().find(|f| f.phase == Phase::Alongside)
    }

    /// The box on the spreader, if any.
    pub fn on_spreader(&self) -> Option<usize> {
        self.boxes.iter().position(|b| b.spot == Spot::Spreader)
    }

    /// The box on the trailer, if any.
    pub fn on_trailer(&self) -> Option<usize> {
        self.boxes.iter().position(|b| b.spot == Spot::Trailer)
    }

    /// The box on ground spot `spot`, if any.
    pub fn on_ground(&self, spot: usize) -> Option<usize> {
        self.boxes.iter().position(|b| b.spot == Spot::Ground { spot })
    }

    /// Whether slot `slot` of row `row` holds a box.
    pub fn slot_taken(&self, row: usize, slot: usize) -> bool {
        self.boxes.iter().any(|b| matches!(b.spot, Spot::Yard { row: r, slot: s, .. } if r == row && s == slot))
    }

    /// The free slot of row `row` nearest `point`.
    pub fn free_slot_near(&self, row: usize, point: Vec2) -> Option<usize> {
        (0..SLOTS)
            .filter(|&s| !self.slot_taken(row, s))
            .min_by(|&a, &b| slot(row, a).distance(point).total_cmp(&slot(row, b).distance(point)))
    }

    /// The free ground spot nearest x `x`.
    pub fn free_ground_near(&self, x: f32) -> Option<usize> {
        (0..GROUND.len())
            .filter(|&k| self.on_ground(k).is_none())
            .min_by(|&a, &b| (GROUND[a] - x).abs().total_cmp(&(GROUND[b] - x).abs()))
    }

    /// Nothing left to do today: no feeder in sight and no box still to move.
    /// Boxes waiting for their truck in the yard do not hold the day.
    pub fn idle(&self) -> bool {
        self.feeders.is_empty() && self.boxes.iter().all(|b| matches!(b.spot, Spot::Yard { .. }))
    }

    /// Where the spreader can pick from now: the top box of the feeder's bay
    /// under it.
    pub fn bay_under(&self, tuning: &Tuning) -> Option<usize> {
        let feeder = self.alongside()?;
        let at = self.crane.spreader();
        if (at.y - BAY_Y).abs() > tuning.crane.hook {
            return None;
        }
        (0..BAYS.len()).find(|&k| !feeder.bays[k].is_empty() && (feeder.bay_x(k) - at.x).abs() <= tuning.crane.reach)
    }
}

/// The day's feeder arrivals, as clocks.
pub fn plan(rng: &mut Rng, tuning: &Tuning) -> Vec<u32> {
    let f = &tuning.feeder;
    let length = tuning.day.seconds;
    let last = tuning.day.last_at * length;
    let gap = if f.per_day > 1 { (tuning.day.last_at - f.first_at) / (f.per_day - 1) as f32 } else { 0.0 };
    let mut due = Vec::new();
    for k in 0..f.per_day {
        let at = (f.first_at + gap * k as f32) * length;
        due.push(seconds((at + rng.range_f32(-f.jitter, f.jitter)).clamp(0.0, last)));
    }
    due.sort();
    due
}

/// A step of the berth's day: feeders come and go, the crane's load swings,
/// trucks take boxes from the yard.
#[allow(clippy::too_many_arguments)]
pub fn step(
    terminal: &mut Terminal,
    clock: u32,
    ids: &mut Ids,
    ledger: &mut Ledger,
    stats: &mut DayStats,
    overtime: bool,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    if terminal.due.first().is_some_and(|&at| clock >= at) && terminal.feeders.is_empty() {
        terminal.due.remove(0);
        arrive(terminal, ids, tuning, events);
    }
    let speed = tuning.feeder.speed * DT;
    for feeder in terminal.feeders.iter_mut() {
        match feeder.phase {
            Phase::Arriving => {
                feeder.pos = toward(feeder.pos, BERTH, speed);
                if feeder.pos == BERTH {
                    feeder.phase = Phase::Alongside;
                    feeder.berthed_at = clock;
                    events.push(Event::FeederBerthed { feeder: feeder.id });
                }
            }
            Phase::Alongside => {
                let busy = terminal.boxes.iter().any(|b| b.spot == Spot::Spreader);
                if (feeder.left() == 0 || overtime) && !busy {
                    feeder.phase = Phase::Departing;
                    let done = feeder.cargo - feeder.left();
                    let fee = tuning.feeder.fee * i64::from(done) / i64::from(feeder.cargo.max(1));
                    ledger.money += fee;
                    stats.earned += fee;
                    stats.log.push(Logged { name: feeder.name.clone(), coaster: false, feeder: true, paid: Some(fee) });
                    events.push(Event::FeederLeaving { feeder: feeder.id, paid: fee });
                }
            }
            Phase::Departing => feeder.pos = toward(feeder.pos, OFFSHORE, speed),
        }
    }
    terminal.feeders.retain(|f| !(f.phase == Phase::Departing && f.pos == OFFSHORE));
    swing(&mut terminal.crane, tuning);
    trucks(&mut terminal.boxes, events);
}

/// `from` moved `step` toward `to`, landing on it once that near.
fn toward(from: Vec2, to: Vec2, step: f32) -> Vec2 {
    let off = to - from;
    if off.length() <= step { to } else { from + off.normalized() * step }
}

/// A feeder due now comes in, loaded bay by bay with boxes for both rows.
fn arrive(terminal: &mut Terminal, ids: &mut Ids, tuning: &Tuning, events: &mut Vec<Event>) {
    let f = &tuning.feeder;
    let rng = &mut terminal.rng;
    let name = NAMES[rng.index(NAMES.len())].to_string();
    let mut bays: [Vec<u8>; 6] = Default::default();
    let lo = f.per_bay_min.min(f.per_bay_max) as i32;
    for bay in bays.iter_mut() {
        let n = rng.range_i32(lo, f.per_bay_max as i32 + 1);
        for _ in 0..n {
            bay.push(rng.index(2) as u8);
        }
    }
    let cargo = bays.iter().map(|b| b.len() as u32).sum();
    let id = ids.next_id();
    terminal.feeders.push(Feeder { id, name, pos: OFFSHORE, phase: Phase::Arriving, bays, cargo, berthed_at: 0 });
    events.push(Event::FeederArriving { feeder: id });
}

/// The spreader hangs from the trolley like a pendulum: pushing the crane or
/// the trolley leaves it behind, and it swings on, dying away slowly.
fn swing(crane: &mut Crane, tuning: &Tuning) {
    let c = &tuning.crane;
    let w = std::f32::consts::TAU / c.period.max(0.1);
    // The push of the crane's own acceleration, worked out in `drive`, is
    // already in `sv`; here the cables pull it back and the air damps it.
    let pull = -crane.swing * (w * w) - crane.sv * c.damp;
    crane.sv += pull * DT;
    crane.swing += crane.sv * DT;
}

/// Trucks take the boxes whose time in the yard is up.
pub fn trucks(boxes: &mut Vec<Boxed>, events: &mut Vec<Event>) {
    for b in boxes.iter_mut() {
        if let Spot::Yard { row, slot, left } = b.spot {
            b.spot = Spot::Yard { row, slot, left: left.saturating_sub(1) };
        }
    }
    boxes.retain(|b| {
        let gone = matches!(b.spot, Spot::Yard { left: 0, .. });
        if gone {
            events.push(Event::BoxCollected { container: b.id });
        }
        !gone
    });
}

/// Climbs into the crane's cab from the foot of its ladder, or onto the
/// tractor beside it: an empty-handed worker, nobody else in it.
pub fn mount(
    worker: &mut Worker,
    terminal: &Terminal,
    crane_taken: bool,
    tractor_taken: bool,
    newly_a: bool,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    if !newly_a || worker.hands != Hands::Empty {
        return false;
    }
    if !crane_taken && worker.near(terminal.crane.ladder(), tuning.crane.mount_reach) {
        worker.hands = Hands::Crane;
        worker.pos = terminal.crane.ladder();
        events.push(Event::Mounted);
        return true;
    }
    if !tractor_taken && worker.near(terminal.tractor.pos, tuning.tractor.mount_reach) {
        worker.hands = Hands::Tractor;
        worker.pos = terminal.tractor.pos;
        events.push(Event::Mounted);
        return true;
    }
    false
}

/// How one of the crane's axes moves: its push, top speed, drag and the
/// ends of its run.
struct Axis {
    accel: f32,
    top: f32,
    drag: f32,
    lo: f32,
    hi: f32,
}

/// One axis of the crane: pushed by `way`, slowed by drag, held to its rails.
/// Returns the acceleration it had, which the load feels the other way.
fn axis(at: &mut f32, v: &mut f32, way: f32, Axis { accel, top, drag, lo, hi }: Axis) -> f32 {
    let before = *v;
    *v += way * accel * DT;
    *v *= (1.0 - drag * DT).max(0.0);
    *v = v.clamp(-top, top);
    if way == 0.0 && v.abs() < 0.5 {
        *v = 0.0;
    }
    *at += *v * DT;
    if *at < lo || *at > hi {
        *at = at.clamp(lo, hi);
        *v = 0.0;
    }
    (*v - before) / DT
}

/// A step of the crane under its driver: left and right run it along the
/// quay, up and down run the trolley, `a` picks up or sets down, `b` climbs
/// down.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    driver: &mut Worker,
    terminal: &mut Terminal,
    ids: &mut Ids,
    input: &Input,
    newly: Input,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let c = &tuning.crane;
    let crane = &mut terminal.crane;
    let (mut wx, mut wy) = (input.axis_x(), input.axis_y());
    if crane.hoist > 0 {
        crane.hoist -= 1;
        (wx, wy) = (0.0, 0.0);
    }
    let gantry = Axis { accel: c.gantry_accel, top: c.gantry_top, drag: c.gantry_drag, lo: CRANE_MIN, hi: CRANE_MAX };
    let trolley =
        Axis { accel: c.trolley_accel, top: c.trolley_top, drag: c.trolley_drag, lo: TROLLEY_MIN, hi: TROLLEY_MAX };
    let ax = axis(&mut crane.x, &mut crane.vx, wx, gantry);
    let ay = axis(&mut crane.trolley, &mut crane.tv, wy, trolley);
    crane.sv -= vec2(ax, ay) * DT;
    driver.pos = crane.ladder();
    driver.walked = 0;

    if newly.a && crane.hoist == 0 {
        match terminal.on_spreader() {
            None => pick(terminal, ids, tuning, events),
            Some(k) => set_down(terminal, k, mastery, stats, tuning, events),
        }
    }
    let crane = &terminal.crane;
    if newly.b && crane.hoist == 0 && crane.vx.abs() < 1.0 && crane.tv.abs() < 1.0 {
        driver.hands = Hands::Empty;
        events.push(Event::Dismounted);
    }
}

/// The spreader takes the top box of the bay under it, if it hangs steady.
fn pick(terminal: &mut Terminal, ids: &mut Ids, tuning: &Tuning, events: &mut Vec<Event>) {
    let Some(bay) = terminal.bay_under(tuning) else {
        return;
    };
    if !terminal.crane.steady(tuning) {
        events.push(Event::Swinging);
        return;
    }
    let Some(row) = terminal.feeders.iter_mut().find(|f| f.phase == Phase::Alongside).and_then(|f| f.bays[bay].pop())
    else {
        return;
    };
    let id = ids.next_id();
    terminal.boxes.push(Boxed { id, spot: Spot::Spreader, row: usize::from(row), damaged: false });
    terminal.crane.hoist = seconds(tuning.crane.hoist_seconds);
    events.push(Event::BoxPicked { container: id });
}

/// The box comes off the spreader: onto the trailer if the tractor waits in
/// the lane under it, else onto the free ground spot under it. Swinging, it
/// lands hard.
fn set_down(
    terminal: &mut Terminal,
    k: usize,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let c = &tuning.crane;
    let at = terminal.crane.spreader();
    if (at.y - LANE_Y).abs() > c.hook {
        return;
    }
    let tractor = &terminal.tractor;
    let on_trailer = terminal.on_trailer().is_none()
        && (tractor.pos.x - at.x).abs() <= c.reach
        && (tractor.pos.y - LANE_Y).abs() <= c.hook
        && tractor.speed() <= tuning.tractor.slow;
    let spot = if on_trailer {
        Spot::Trailer
    } else {
        match (0..GROUND.len()).find(|&g| (GROUND[g] - at.x).abs() <= c.reach && terminal.on_ground(g).is_none()) {
            Some(g) => Spot::Ground { spot: g },
            None => return,
        }
    };
    let damaged = !terminal.crane.steady(tuning);
    let container = &mut terminal.boxes[k];
    container.spot = spot;
    container.damaged = damaged;
    if damaged {
        stats.damaged += 1;
    } else {
        mastery.credit(Job::Crane, 1, tuning, events);
    }
    terminal.crane.hoist = seconds(c.hoist_seconds);
    events.push(Event::BoxSet { container: container.id, on_trailer, damaged });
}

/// A step of the tractor under its driver: the arrows push it, `a` takes a
/// box off the ground or sets one in a yard slot, `b` climbs off.
#[allow(clippy::too_many_arguments)]
pub fn tow(
    driver: &mut Worker,
    terminal: &mut Terminal,
    input: &Input,
    newly: Input,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let t = &tuning.tractor;
    let tractor = &mut terminal.tractor;
    let push = vec2(input.axis_x(), input.axis_y());
    if push.x != 0.0 || push.y != 0.0 {
        tractor.vel += push.normalized() * t.accel * DT;
    }
    tractor.vel *= (1.0 - t.drag * DT).max(0.0);
    if tractor.vel.length() > t.top {
        tractor.vel = tractor.vel.normalized() * t.top;
    }
    if tractor.vel.length() < 0.5 && push.x == 0.0 && push.y == 0.0 {
        tractor.vel = Vec2::ZERO;
    }
    if tractor.vel.x.abs() > 1.0 {
        tractor.facing_left = tractor.vel.x < 0.0;
    }
    let next = tractor.pos + tractor.vel * DT;
    let clamped = vec2(next.x.clamp(DRIVE.x, DRIVE.right()), next.y.clamp(DRIVE.y, DRIVE.bottom()));
    if clamped.x != next.x {
        tractor.vel.x = 0.0;
    }
    if clamped.y != next.y {
        tractor.vel.y = 0.0;
    }
    tractor.pos = clamped;
    driver.pos = tractor.pos;
    driver.facing_left = tractor.facing_left;
    driver.walked = u32::from(tractor.speed() > 1.0);

    let slow = tractor.speed() <= t.slow;
    if newly.a && slow {
        let at = tractor.pos;
        match terminal.on_trailer() {
            None => {
                let ground = (0..GROUND.len())
                    .filter_map(|g| terminal.on_ground(g).map(|k| (g, k)))
                    .find(|&(g, _)| vec2(GROUND[g], LANE_Y).distance(at) <= t.reach);
                if let Some((_, k)) = ground {
                    terminal.boxes[k].spot = Spot::Trailer;
                    events.push(Event::BoxLoaded { container: terminal.boxes[k].id });
                }
            }
            Some(k) => {
                let row = terminal.boxes[k].row;
                let here = (0..2)
                    .flat_map(|r| (0..SLOTS).map(move |s| (r, s)))
                    .find(|&(r, s)| slot(r, s).distance(at) <= t.reach && !terminal.slot_taken(r, s));
                match here {
                    Some((r, s)) if r == row => {
                        stack(&mut terminal.boxes[k], s, ledger, mastery, stats, tuning, events);
                    }
                    Some(_) => events.push(Event::WrongRow { row }),
                    None => {}
                }
            }
        }
    }
    if newly.b && slow {
        driver.hands = Hands::Empty;
        driver.walked = 0;
        events.push(Event::Dismounted);
    }
}

/// A box set in its row: paid for, less any damage, and counted.
#[allow(clippy::too_many_arguments)]
fn stack(
    container: &mut Boxed,
    s: usize,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    container.spot = Spot::Yard { row: container.row, slot: s, left: seconds(tuning.tractor.truck_seconds) };
    let mut pay = tuning.feeder.box_price;
    if container.damaged {
        pay -= tuning.crane.damage_cost;
    } else {
        mastery.credit(Job::Tractor, 1, tuning, events);
    }
    ledger.money += pay;
    stats.earned += pay;
    stats.boxes += 1;
    events.push(Event::BoxStacked { container: container.id, row: container.row, slot: s });
}

/// Where a box is drawn now.
pub fn box_at(terminal: &Terminal, container: &Boxed) -> Vec2 {
    match container.spot {
        Spot::Spreader => terminal.crane.spreader(),
        Spot::Trailer => terminal.tractor.pos,
        Spot::Ground { spot } => vec2(GROUND[spot], LANE_Y),
        Spot::Yard { row, slot: s, .. } => slot(row, s),
    }
}
