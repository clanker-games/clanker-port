//! The shunting yard (M41). Once it is built, trains no longer run in to the
//! sidings by themselves: at the times a berth's train used to call, a goods
//! train drops a rake on the lead, that berth's flats mixed with vans and
//! tanks bound elsewhere. The yard's engine sorts it: pushed toward the
//! points and let go one at a time, wagons roll on into whichever track the
//! points are set for and buffer up there. Flats go to the berth's siding,
//! vans and tanks to the holding track. Pushed up to the siding's mark, the
//! flats are a cut, and the cut is the berth's train: the stacker loads it
//! and a mainline engine takes it away.
//!
//! Everything here is in world coordinates, along the yard's tracks: each
//! wagon and the engine has an x, a speed and the track it is on.
//!
//! The engine burns coal and uses water as it works, more with wagons on.
//! Low on either it weakens; it takes on coal under the coal stage's chute
//! and water from the water crane, both by its spur, stopped there with Z
//! held. Each morning it starts full.

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::gate::{Train, TrainPhase};
use crate::layout::gate::{TRAIN_STOP, WAGON_PITCH, WAGONS};
use crate::layout::shunt::*;
use crate::mastery::{Job, Mastery};
use crate::terminal::Terminal;
use crate::worker::{Hands, Worker};
use crate::{Event, Ids, Tuning, seconds};

/// What a wagon is: flats carry the berth's boxes, vans and tanks are bound
/// elsewhere and go to the holding track.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    #[default]
    Flat,
    Van,
    Tank,
}

/// A track of the yard: the lead, west of the points, and the three off them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Road {
    #[default]
    Lead,
    /// The box berth's siding.
    Box,
    /// The east berth's siding.
    East,
    /// The holding track.
    Hold,
}

impl Road {
    /// The tracks off the points, top to bottom.
    pub const ROUTES: [Road; 3] = [Road::Box, Road::East, Road::Hold];

    /// Berth `b`'s siding.
    pub fn siding(b: usize) -> Road {
        if b == 0 { Road::Box } else { Road::East }
    }

    /// The berth whose siding this is.
    pub fn berth(self) -> Option<usize> {
        match self {
            Road::Box => Some(0),
            Road::East => Some(1),
            _ => None,
        }
    }

    /// The track's y at `x`: the lead runs down onto the engine's spur at
    /// its west end, and the east siding and the holding track come down
    /// from the points.
    pub fn y(self, x: f32) -> f32 {
        // An easy curve, level at both ends, as rails are laid.
        let ramp = |x0: f32, x1: f32, y0: f32, y1: f32| {
            let k = ((x - x0) / (x1 - x0)).clamp(0.0, 1.0);
            y0 + (y1 - y0) * k * k * (3.0 - 2.0 * k)
        };
        match self {
            Road::Lead => ramp(SPUR_TURN, SPUR_JOIN, EAST_Y, LEAD_Y),
            Road::Box => LEAD_Y,
            Road::East => ramp(POINTS_X, EAST_FROM, LEAD_Y, EAST_Y),
            Road::Hold => ramp(POINTS_X, HOLD_FROM, LEAD_Y, HOLD_Y),
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Road::Lead => "the lead",
            Road::Box => "the box siding",
            Road::East => "the east siding",
            Road::Hold => "the hold track",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Wagon {
    pub id: u32,
    pub kind: Kind,
    /// The berth a flat is for.
    pub berth: u8,
    /// The rake it came in.
    pub rake: u32,
    pub x: f32,
    /// Its speed east, rolling by itself; on the engine it moves with it.
    pub v: f32,
    pub road: Road,
    /// Coupled to the engine.
    pub hooked: bool,
    /// It met wagons too fast: it earns nothing.
    pub rough: bool,
    /// Paid for, sent to its right track.
    pub paid: bool,
    /// The track it was last judged on, standing.
    pub judged: Option<Road>,
}

impl Wagon {
    /// Where a wagon of this kind belongs.
    pub fn home(&self) -> Road {
        match self.kind {
            Kind::Flat => Road::siding(usize::from(self.berth)),
            Kind::Van | Kind::Tank => Road::Hold,
        }
    }

    pub fn pos(&self) -> Vec2 {
        vec2(self.x, self.road.y(self.x))
    }
}

/// Where the engine takes on what it burns: the coal stage or the water
/// crane, by its spur.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Supply {
    Coal,
    Water,
}

impl Supply {
    pub const ALL: [Supply; 2] = [Supply::Coal, Supply::Water];

    /// Where the engine's middle stands to take it on.
    pub fn x(self) -> f32 {
        match self {
            Supply::Coal => COAL_X,
            Supply::Water => WATER_X,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Supply::Coal => "coal",
            Supply::Water => "water",
        }
    }
}

/// The yard's engine: its middle's x, its speed east, its track.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Engine {
    pub x: f32,
    pub v: f32,
    pub road: Road,
}

impl Default for Engine {
    fn default() -> Self {
        Engine { x: ENGINE_HOME, v: 0.0, road: Road::Lead }
    }
}

impl Engine {
    pub fn pos(&self) -> Vec2 {
        vec2(self.x, self.road.y(self.x))
    }

    /// Put away on its spur, out of the goods trains' way.
    pub fn home(&self) -> bool {
        self.road == Road::Lead && self.x <= SPUR_EAST
    }
}

/// A goods train bringing a rake in along the lead, or running back out
/// once it has left it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Goods {
    pub berth: u8,
    pub rake: u32,
    /// Its engine's middle.
    pub x: f32,
    pub leaving: bool,
    /// The rake's wagons, the front (east) one first.
    pub kinds: Vec<Kind>,
}

impl Goods {
    /// The middle of the rake's wagon `k`, the front one 0.
    pub fn wagon_x(&self, k: usize) -> f32 {
        self.x + ENGINE_PITCH + (self.kinds.len() - 1 - k) as f32 * WAGON_PITCH
    }
}

/// A rake left on the lead today.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rake {
    pub id: u32,
    pub berth: u8,
    pub dropped: u32,
    /// The engine has come against it.
    pub touched: bool,
}

/// A rake the railway's crew took off the lead, whose cut they bring to the
/// berth's siding at `ready`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CrewCut {
    pub berth: u8,
    pub ready: u32,
    pub flats: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Yard {
    pub engine: Engine,
    /// The track the points are set for.
    pub points: Road,
    pub wagons: Vec<Wagon>,
    pub goods: Option<Goods>,
    /// Berths whose rake is due and waits for the lead.
    pub waiting: Vec<u8>,
    pub rakes: Vec<Rake>,
    pub crew: Vec<CrewCut>,
    /// Rakes made up today, so each is the same for the same day.
    pub made: u32,
    /// This step's push on the engine, -1 to 1, from whoever drives it.
    pub throttle: f32,
    /// The points lever was held last step.
    pub lever: bool,
    /// The track asked for while something stood over the points: they are
    /// thrown to it as soon as they are clear.
    pub want: Option<Road>,
    /// A wagon was just let go: the engine brakes behind it by itself until
    /// it is past the points, or its driver lets go of the regulator.
    pub hold: bool,
    /// The driver has the brake on.
    pub braking: bool,
    /// How far ahead of the engine the driver's view looks, easing after
    /// the front of its string.
    pub look: f32,
    /// Pixels run since the last chuff.
    pub chuff: f32,
    /// The engine's fire and the water in its tanks, 0 to 1.
    pub fire: f32,
    pub water: f32,
    /// What its driver is taking on, Z held at the stage or crane.
    pub filling: Option<Supply>,
    /// Seconds taken on since the last sound of it.
    pub poured: f32,
}

impl Default for Yard {
    fn default() -> Self {
        Yard {
            engine: Engine::default(),
            points: Road::Box,
            wagons: Vec::new(),
            goods: None,
            waiting: Vec::new(),
            rakes: Vec::new(),
            crew: Vec::new(),
            made: 0,
            throttle: 0.0,
            lever: false,
            want: None,
            hold: false,
            braking: false,
            look: 0.0,
            chuff: 0.0,
            fire: 1.0,
            water: 1.0,
            filling: None,
            poured: 0.0,
        }
    }
}

impl Yard {
    /// How much of its pull and top speed the engine has: all of it until
    /// its fire or its water runs low, then less, down to `weak` with none.
    pub fn steam(&self, tuning: &Tuning) -> f32 {
        let t = &tuning.shunt;
        let of = |level: f32| if level >= t.low { 1.0 } else { t.weak + (1.0 - t.weak) * (level / t.low).max(0.0) };
        of(self.fire).min(of(self.water))
    }

    /// Its pull and brake with what is on it, pixels a second a second.
    pub fn pull_brake(&self, tuning: &Tuning) -> (f32, f32) {
        let t = &tuning.shunt;
        let weight = 1.0 + t.load * self.hooked().len() as f32;
        (t.accel * self.steam(tuning) / weight, t.brake / weight)
    }

    /// Its top speed, with the steam it has.
    pub fn top(&self, tuning: &Tuning) -> f32 {
        tuning.shunt.top * self.steam(tuning)
    }

    /// How full the engine is of what `stage` gives.
    pub fn level(&self, stage: Supply) -> f32 {
        match stage {
            Supply::Coal => self.fire,
            Supply::Water => self.water,
        }
    }

    /// The stage or crane the engine stands at, stopped on its spur.
    pub fn at_supply(&self) -> Option<Supply> {
        let e = &self.engine;
        if e.road != Road::Lead || e.v.abs() > 0.5 {
            return None;
        }
        Supply::ALL.into_iter().find(|s| (e.x - s.x()).abs() <= FILL_REACH)
    }

    /// The wagons on the engine, west to east.
    pub fn hooked(&self) -> Vec<usize> {
        let mut on: Vec<usize> = (0..self.wagons.len()).filter(|&k| self.wagons[k].hooked).collect();
        on.sort_by(|a, b| self.wagons[*a].x.total_cmp(&self.wagons[*b].x));
        on
    }

    /// The wagon at the front of the engine's string, if any.
    pub fn front(&self) -> Option<usize> {
        self.hooked().last().copied()
    }

    /// The front of the engine's string: its own front, or its front wagon's.
    pub fn front_face(&self) -> f32 {
        match self.front() {
            Some(k) => self.wagons[k].x + WAGON_HALF,
            None => self.engine.x + ENGINE_HALF,
        }
    }

    /// The wagons that go together when the front one is let go: it, and
    /// each behind it on the engine bound for the same track. West to east.
    pub fn cut(&self) -> Vec<usize> {
        let on = self.hooked();
        let Some(home) = on.last().map(|&k| self.wagons[k].home()) else { return on };
        let from = on.iter().rposition(|&k| self.wagons[k].home() != home).map_or(0, |i| i + 1);
        on[from..].to_vec()
    }

    /// With the front of the string on a berth's siding, the wagon nearest
    /// the front that does not belong there: with one on, it is no cut.
    pub fn unsorted(&self) -> Option<usize> {
        let road = self.front_road();
        road.berth()?;
        self.hooked().into_iter().rev().find(|&k| self.wagons[k].home() != road)
    }

    /// The track asked for: the one the points are set for, or will be once
    /// they are clear.
    pub fn asked(&self) -> Road {
        self.want.unwrap_or(self.points)
    }

    /// How fast the front wagon is sent off, let go by an engine pushing it:
    /// just enough to meet the last wagon standing on its track, or
    /// the track's end.
    pub fn send(&self, ends: &[f32; 3], tuning: &Tuning) -> f32 {
        let t = &tuning.shunt;
        let Some(f) = self.front() else { return 0.0 };
        let x = self.wagons[f].x;
        let to = line(self.wagons[f].road, self.points);
        let end = ends[to as usize - 1] - WAGON_HALF;
        let stop = self
            .wagons
            .iter()
            .filter(|w| !w.hooked && w.x > x && line(w.road, self.points) == to)
            .map(|w| w.x + w.v * w.v / (2.0 * t.roll) - WAGON_PITCH)
            .fold(end, f32::min);
        (2.0 * t.roll * (stop - x + 2.0).max(0.0)).sqrt().clamp(t.send_min, t.send_max)
    }

    /// The front of the string is coming up too fast to what stands ahead
    /// of it, a wagon or the track's end, to meet it gently without braking
    /// now.
    pub fn too_fast(&self, ends: &[f32; 3], tuning: &Tuning) -> bool {
        let t = &tuning.shunt;
        let v = self.engine.v;
        if v <= t.rough {
            return false;
        }
        let front = self.front_face();
        let to = line(self.front_road(), self.points);
        let wall = self
            .wagons
            .iter()
            .filter(|w| !w.hooked && w.x > self.engine.x && line(w.road, self.points) == to && v - w.v > t.rough)
            .map(|w| w.x - WAGON_HALF)
            .fold(ends[to as usize - 1], f32::min);
        let (_, brake) = self.pull_brake(tuning);
        // Half a second's warning over the room it takes to brake.
        wall - front < (v * v - t.rough * t.rough) / (2.0 * brake) + v * 0.5
    }

    /// The track the front of the engine's string is on.
    pub fn front_road(&self) -> Road {
        self.front().map_or(self.engine.road, |k| self.wagons[k].road)
    }

    /// Something stands over the points: they cannot be thrown.
    pub fn points_taken(&self) -> bool {
        let over = |x: f32, half: f32| x + half > ZONE_W && x - half < ZONE_E;
        over(self.engine.x, ENGINE_HALF) || self.wagons.iter().any(|w| over(w.x, WAGON_HALF))
    }

    /// A wagon let go is still on its way to the points, or over them.
    pub fn clearing(&self) -> bool {
        self.wagons.iter().any(|w| !w.hooked && w.v > 0.0 && w.x > self.engine.x && w.x - WAGON_HALF < ZONE_E)
    }

    /// Wagons on the lead, on the engine or not.
    pub fn on_lead(&self) -> usize {
        self.wagons.iter().filter(|w| w.road == Road::Lead).count()
    }

    /// Where to stand to climb on.
    pub fn step_at(&self) -> Vec2 {
        let at = self.engine.pos();
        vec2(at.x, (at.y + 4.0).min(crate::layout::gate::RAIL_DRIVE_BOTTOM))
    }

    /// The tracks in use: the east siding only once the east berth is.
    pub fn routes(east: bool) -> Vec<Road> {
        Road::ROUTES.into_iter().filter(|r| east || *r != Road::East).collect()
    }

    /// Nothing left to do: no wagon in the yard, no rake coming or waiting.
    pub fn idle(&self) -> bool {
        self.wagons.is_empty() && self.goods.is_none() && self.waiting.is_empty() && self.crew.is_empty()
    }

    /// Berth `b` still has flats to deliver, or a cut coming from the crew:
    /// its next rake waits for them.
    fn pending(&self, b: usize) -> bool {
        let mine = |w: &Wagon| w.kind == Kind::Flat && usize::from(w.berth) == b;
        self.wagons.iter().any(|w| mine(w) && (w.hooked || w.road == Road::Lead || w.road == Road::siding(b)))
            || self.crew.iter().any(|c| usize::from(c.berth) == b)
            || self.goods.as_ref().is_some_and(|g| usize::from(g.berth) == b)
    }
}

/// The yard's rakes for berth `b` on day `day`: `flats` flats and a few
/// vans and tanks, mixed in an order fixed by the day and how many rakes
/// came before.
pub fn rake(day: u32, b: usize, made: u32, flats: u32, tuning: &Tuning) -> Vec<Kind> {
    let t = &tuning.shunt;
    let mut rng = Rng::new(u64::from(day) * 4_447 + b as u64 * 7_919 + u64::from(made) * 613 + 11);
    let through = rng.range_i32(t.through_min as i32, t.through_max as i32 + 1) as u32;
    let mut kinds = vec![Kind::Flat; flats as usize];
    for _ in 0..through {
        kinds.push(if rng.chance(0.5) { Kind::Van } else { Kind::Tank });
    }
    for k in (1..kinds.len()).rev() {
        let j = rng.index(k + 1);
        kinds.swap(k, j);
    }
    kinds
}

/// Flats in a rake for `t`'s berth: its train's wagons and the spares.
pub fn flats(t: &Terminal, tuning: &Tuning) -> u32 {
    let wagons = if t.long_trains { tuning.upgrade.long_wagons } else { WAGONS };
    wagons as u32 + tuning.shunt.spare
}

/// The berth has a siding in the yard: the railhead and the yard both open.
fn open(t: &Terminal) -> bool {
    t.rail && t.yard
}

/// A step of the yard's day: rakes falling due at the times trains used to
/// call, goods trains bringing them in when the lead is clear, and the
/// railway's crew taking a rake nobody has touched.
#[allow(clippy::too_many_arguments)]
pub fn step(
    yard: &mut Yard,
    ts: [&mut Terminal; 2],
    day: u32,
    clock: u32,
    closing: bool,
    ids: &mut Ids,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let t = &tuning.shunt;
    for (b, term) in ts.iter().enumerate() {
        let term = &**term;
        let due = open(term) && term.train.is_none() && term.next_train > 0 && clock >= term.next_train;
        if due && !closing && !yard.waiting.contains(&(b as u8)) && !yard.pending(b) {
            yard.waiting.push(b as u8);
        }
    }
    // A goods train comes once the lead is clear and the engine is put away.
    if yard.goods.is_none() && !yard.waiting.is_empty() && yard.on_lead() == 0 && yard.engine.home() {
        let b = yard.waiting.remove(0);
        let kinds = rake(day, usize::from(b), yard.made, flats(&*ts[usize::from(b)], tuning), tuning);
        yard.made += 1;
        let start = -ENGINE_PITCH - kinds.len() as f32 * WAGON_PITCH - 30.0;
        yard.goods = Some(Goods { berth: b, rake: ids.next_id(), x: start, leaving: false, kinds });
        events.push(Event::RakeComing { berth: b });
    }
    if let Some(g) = yard.goods.as_mut() {
        let step = t.goods_speed * DT;
        if g.leaving {
            g.x -= step;
            if g.x < -40.0 {
                yard.goods = None;
            }
        } else {
            // It slows the last stretch in, as a train does at its mark.
            let to = DROP_REAR - ENGINE_PITCH;
            let left = to - g.x;
            g.x += step.min(left).min((left * 2.0 * DT).max(8.0 * DT));
            if to - g.x < 0.05 {
                g.x = to;
                // It takes on whatever stands on the holding track.
                yard.wagons.retain(|w| w.hooked || w.road != Road::Hold);
                for k in 0..g.kinds.len() {
                    yard.wagons.push(Wagon {
                        id: ids.next_id(),
                        kind: g.kinds[k],
                        berth: g.berth,
                        rake: g.rake,
                        x: g.wagon_x(k),
                        v: 0.0,
                        road: Road::Lead,
                        hooked: false,
                        rough: false,
                        paid: false,
                        judged: None,
                    });
                }
                yard.rakes.push(Rake { id: g.rake, berth: g.berth, dropped: clock, touched: false });
                events.push(Event::RakeDropped { berth: g.berth, wagons: g.kinds.len() as u32 });
                g.leaving = true;
            }
        }
    }
    // A rake nobody has touched in time: the railway's crew sort it.
    let after = seconds(t.crew_after);
    let mut k = 0;
    while k < yard.rakes.len() {
        let r = yard.rakes[k].clone();
        let left = yard.wagons.iter().any(|w| w.rake == r.id);
        if !left {
            yard.rakes.remove(k);
            continue;
        }
        if !r.touched && clock >= r.dropped + after {
            let flats = yard.wagons.iter().filter(|w| w.rake == r.id && w.kind == Kind::Flat).count() as u32;
            yard.wagons.retain(|w| w.rake != r.id);
            yard.crew.push(CrewCut { berth: r.berth, ready: clock + seconds(t.crew_takes), flats });
            events.push(Event::CrewSorting { berth: r.berth });
            yard.rakes.remove(k);
            continue;
        }
        k += 1;
    }
    let mut k = 0;
    while k < yard.crew.len() {
        let c = yard.crew[k].clone();
        let b = usize::from(c.berth);
        let road = Road::siding(b);
        let blocked = yard.engine.road == road || yard.wagons.iter().any(|w| w.hooked && w.road == road);
        if clock >= c.ready && !blocked && ts[b].train.is_none() {
            // The crew's flats, and those already on the siding; anything
            // else standing there they take away.
            let on = yard.wagons.iter().filter(|w| w.road == road && w.home() == road).count();
            let kinds = vec![Kind::Flat; c.flats as usize + on];
            yard.wagons.retain(|w| w.road != road);
            if !kinds.is_empty() && open(&*ts[b]) {
                set_cut(&mut *ts[b], kinds, true, clock, ids, c.berth, events);
            }
            yard.crew.remove(k);
            continue;
        }
        k += 1;
    }
}

/// Makes `kinds` the berth's train, standing at its mark with its engine
/// still to come.
fn set_cut(t: &mut Terminal, kinds: Vec<Kind>, crew: bool, clock: u32, ids: &mut Ids, berth: u8, events: &mut Vec<Event>) {
    let n = kinds.len();
    t.train = Some(Train {
        id: ids.next_id(),
        x: TRAIN_STOP,
        phase: TrainPhase::Standing,
        since: clock,
        wagons: vec![None; n],
        kinds,
        cut: true,
        fetch: FETCH,
    });
    events.push(Event::CutSet { berth, wagons: n as u32, crew, at: Place::NONE });
}

/// How far east the mainline engine comes from to take a cut.
pub const FETCH: f32 = 160.0;

/// Z at the engine's step climbs on, if nobody has it.
pub fn mount(worker: &mut Worker, yard: &mut Yard, taken: bool, newly_a: bool, tuning: &Tuning, events: &mut Vec<Event>) -> bool {
    if !newly_a || taken || worker.hands != Hands::Empty {
        return false;
    }
    if !worker.near(yard.step_at(), tuning.shunt.mount_reach) || yard.engine.v.abs() > 0.5 {
        return false;
    }
    worker.hands = Hands::Shunter;
    worker.pos = yard.engine.pos();
    worker.east = false;
    yard.look = 0.0;
    events.push(Event::Mounted { at: Place::NONE });
    true
}

/// On the engine: left and right drive it, up and down throw the points, or
/// ask for them while something is over them or rolling up to them, Z lets the front wagon go with
/// those behind it bound the same way, or held at the coal stage or the water
/// crane takes it on, X brakes, and climbs off once it has stopped. `ends` is
/// how far each track off the points reaches (`end_of`).
#[allow(clippy::too_many_arguments)]
pub fn drive(
    driver: &mut Worker,
    yard: &mut Yard,
    east: bool,
    ends: &[f32; 3],
    input: &Input,
    newly: Input,
    walk: Rect,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    yard.throttle = input.axis_x();
    if input.axis_x() != 0.0 {
        driver.facing_left = input.axis_x() < 0.0;
    }
    yard.braking = input.b;
    // The lever moves once each time it is pulled. With something over the
    // points they are thrown once it is off them.
    let pulled = input.up != input.down;
    if pulled && !yard.lever {
        let routes = Yard::routes(east);
        let at = routes.iter().position(|r| *r == yard.asked()).unwrap_or(0);
        let to = if input.up { at.saturating_sub(1) } else { (at + 1).min(routes.len() - 1) };
        yard.want = Some(routes[to]).filter(|r| *r != yard.points);
        throw_asked(yard, events);
    }
    yard.lever = pulled;
    // Stopped at the coal stage or the water crane, Z held takes it on.
    let at = yard.at_supply();
    yard.filling = None;
    if let Some(stage) = at
        && input.a
        && yard.level(stage) < 1.0
    {
        let rate = match stage {
            Supply::Coal => tuning.shunt.coal_rate,
            Supply::Water => tuning.shunt.water_rate,
        };
        let level = match stage {
            Supply::Coal => &mut yard.fire,
            Supply::Water => &mut yard.water,
        };
        *level = (*level + rate * DT).min(1.0);
        yard.filling = Some(stage);
        if yard.poured == 0.0 || yard.poured >= 0.5 || *level >= 1.0 {
            yard.poured = 0.0;
            events.push(Event::TakingOn { supply: stage, full: *level >= 1.0, at: Place::NONE });
        }
    }
    // Each time Z is held anew its sound starts at once.
    yard.poured = if yard.filling.is_some() { yard.poured + DT } else { 0.0 };
    // While the points have yet to go over for it, it stays on.
    let waits = yard.want.is_some() && yard.front_road() == Road::Lead;
    if newly.a
        && at.is_none()
        && !waits
        && let Some(k) = yard.front()
    {
        // Pushed, they are sent off to roll all the way in; standing, they
        // are only uncoupled.
        let v = yard.engine.v.max(0.0);
        let v = if v >= PUSHING { v.max(yard.send(ends, tuning)) } else { v };
        for k in yard.cut() {
            yard.wagons[k].hooked = false;
            yard.wagons[k].v = v;
        }
        yard.hold = v > 0.0;
        events.push(Event::WagonLet { wagon: yard.wagons[k].id, at: Place::NONE });
    }
    if newly.b && yard.engine.v.abs() < 0.5 {
        yard.engine.v = 0.0;
        yard.throttle = 0.0;
        driver.hands = Hands::Empty;
        let at = yard.step_at();
        driver.pos = vec2(at.x.clamp(walk.x, walk.right()), at.y.clamp(walk.y, walk.bottom()));
        driver.walked = 0;
        events.push(Event::Dismounted { at: Place::NONE });
    }
}

/// At least this fast the engine is pushing, and wagons let go are sent off.
const PUSHING: f32 = 3.0;

/// Throws the points to the track asked for, once nothing is over them and
/// no wagon let go is on its way to them.
fn throw_asked(yard: &mut Yard, events: &mut Vec<Event>) {
    if yard.points_taken() || yard.clearing() {
        return;
    }
    if let Some(to) = yard.want.take() {
        yard.points = to;
        events.push(Event::PointsThrown { road: to, at: Place::NONE });
    }
}

/// Where the driver's view should look, from the engine: at the front of
/// its string and ahead of it, toward the points while it has wagons on the
/// lead or one let go is rolling in.
fn look_to(yard: &Yard) -> f32 {
    let e = yard.engine.x;
    let front = yard.front();
    if front.is_none() && !yard.clearing() {
        return 0.0;
    }
    let f = front.map_or(e, |k| yard.wagons[k].x);
    let mut x = ((e + f) / 2.0).max(f - 60.0);
    if yard.front_road() == Road::Lead {
        x = x.max((f + 130.0).min(POINTS_X + 10.0)).max(f + 40.0);
    }
    x - e
}

/// A step of the yard's wagons and engine: the engine under its throttle,
/// wagons rolling and slowing, buffers meeting and coupling, wagons judged
/// as they come to rest, and a cut set at a siding's mark.
#[allow(clippy::too_many_arguments)]
pub fn roll(
    yard: &mut Yard,
    ts: [&mut Terminal; 2],
    driven: bool,
    clock: u32,
    ids: &mut Ids,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let t = &tuning.shunt;
    let n = yard.wagons.iter().filter(|w| w.hooked).count() as f32;
    let weight = 1.0 + t.load * n;
    let (pull, brake) = yard.pull_brake(tuning);
    let top = yard.top(tuning);
    if !driven {
        yard.filling = None;
        yard.braking = false;
    }
    // Behind a wagon just let go the engine holds back till it is through.
    yard.hold &= driven && yard.throttle > 0.0 && yard.clearing();
    let braked = yard.braking || yard.hold;
    let e = &mut yard.engine;
    let th = if driven { yard.throttle } else { 0.0 };
    let toward_zero = |v: f32, by: f32| if v > 0.0 { (v - by).max(0.0) } else { (v + by).min(0.0) };
    if braked {
        e.v = toward_zero(e.v, brake * DT);
    } else if th != 0.0 && (e.v == 0.0 || th.signum() == e.v.signum()) {
        e.v += th * pull * DT;
    } else if th != 0.0 {
        e.v = toward_zero(e.v, brake * DT);
    } else {
        e.v = toward_zero(e.v, if driven { t.coast } else { brake } * DT);
    }
    // Over its top speed, as when its steam fails, it slows as if braked.
    if e.v.abs() > top {
        e.v = toward_zero(e.v, brake * DT).clamp(-t.top, t.top);
        if e.v.abs() < top {
            e.v = top * e.v.signum();
        }
    }
    yard.throttle = 0.0;
    throw_asked(yard, events);
    // Coming back off a track, the points are set for the engine.
    let e = yard.engine;
    if e.road != Road::Lead && e.road != yard.points && e.v < 0.0 && e.x - ENGINE_HALF < ZONE_E + 12.0 {
        yard.want = Some(e.road);
        throw_asked(yard, events);
    }
    let points = yard.points;
    let cross = |road: Road, x: f32| {
        if road == Road::Lead && x >= POINTS_X {
            points
        } else if road != Road::Lead && x < POINTS_X {
            Road::Lead
        } else {
            road
        }
    };
    // The engine, kept to the yard: no further west than its spur's end, on
    // its spur while a goods train is on the lead, and off the points from
    // a track they are not set for.
    let e = &mut yard.engine;
    e.x += e.v * DT;
    let mut west = ENGINE_WEST;
    let mut east = f32::INFINITY;
    if yard.goods.is_some() {
        east = SPUR_EAST;
    }
    if e.road != Road::Lead && e.road != points {
        west = ZONE_E + ENGINE_HALF;
    }
    if e.x < west || e.x > east {
        e.x = e.x.clamp(west, east);
        e.v = 0.0;
    }
    e.road = cross(e.road, e.x);
    // It burns coal and uses water as it runs, more for what it pulls.
    let run = (e.v * DT).abs() * weight;
    let low = |level: f32| level < t.low;
    let (fire, water) = (yard.fire, yard.water);
    yard.fire = (yard.fire - t.burn * run).max(0.0);
    yard.water = (yard.water - t.drink * run).max(0.0);
    for (stage, was, now) in [(Supply::Coal, fire, yard.fire), (Supply::Water, water, yard.water)] {
        if low(now) && !low(was) {
            events.push(Event::SteamLow { supply: stage, at: Place::NONE });
        }
    }
    yard.chuff += (yard.engine.v * DT).abs();
    if yard.chuff >= 24.0 {
        yard.chuff -= 24.0;
        events.push(Event::Chuff { at: Place::NONE });
    }
    for w in &mut yard.wagons {
        if !w.hooked {
            w.v = (w.v - t.roll * DT).max(0.0);
            w.x += w.v * DT;
            w.road = cross(w.road, w.x);
        }
    }
    // Each track's end: the mark, the holding track's buffer stop, or the
    // berth's train standing on its siding.
    let ends = ends([&*ts[0], &*ts[1]]);
    for _ in 0..16 {
        place_hooked(yard, cross);
        if !settle(yard, &ends, points, t.rough, t.rough_cost, ledger, stats, events) {
            break;
        }
    }
    place_hooked(yard, cross);
    yard.look += ((look_to(yard) - yard.look) * LOOK * DT).clamp(-LOOK_MOST * DT, LOOK_MOST * DT);
    judge(yard, ledger, mastery, stats, tuning, events);
    // Stopped at a siding's mark with only its own flats on, the cut is set.
    let Some(k) = yard.front() else { return };
    let Some(b) = yard.wagons[k].road.berth() else { return };
    if yard.engine.v != 0.0 || yard.wagons[k].x < MARKS[b] - t.mark_reach || !open(&*ts[b]) || ts[b].train.is_some() {
        return;
    }
    if yard.unsorted().is_some() {
        return;
    }
    let on = yard.hooked();
    let mut kinds = Vec::with_capacity(on.len());
    for &k in on.iter().rev() {
        let w = &mut yard.wagons[k];
        if !w.paid && !w.rough {
            pay(w, ledger, mastery, stats, tuning, events);
        }
        kinds.push(w.kind);
    }
    yard.wagons.retain(|w| !w.hooked);
    set_cut(&mut *ts[b], kinds, false, clock, ids, b as u8, events);
}

/// How far east a wagon's front may go on a track off the points: to the
/// siding's mark, or the berth's train standing there, or the holding
/// track's buffer stop.
pub fn end_of(road: Road, ts: [&Terminal; 2]) -> f32 {
    let Some(b) = road.berth() else { return HOLD_END };
    let dx = if b == 1 { crate::layout::east::DX } else { 0.0 };
    match &ts[b].train {
        Some(train) if !train.wagons.is_empty() => {
            train.wagon_at(train.wagons.len() - 1, ts[b].track).x + dx - WAGON_HALF - GAP
        }
        _ => MARKS[b] + WAGON_HALF,
    }
}

/// How fast the driver's view eases to where it should look, each second.
const LOOK: f32 = 3.0;
/// And the most it moves by itself, pixels a second.
const LOOK_MOST: f32 = 240.0;

/// How far each track off the points reaches, as `Road::ROUTES`.
pub fn ends(ts: [&Terminal; 2]) -> [f32; 3] {
    Road::ROUTES.map(|road| end_of(road, ts))
}

/// The space between buffers.
const GAP: f32 = WAGON_PITCH - 2.0 * WAGON_HALF;

/// Sets the wagons on the engine in a string east of it, each on the track
/// it has reached.
fn place_hooked(yard: &mut Yard, cross: impl Fn(Road, f32) -> Road) {
    let on = yard.hooked();
    for (i, &k) in on.iter().enumerate() {
        let w = &mut yard.wagons[k];
        w.x = yard.engine.x + ENGINE_PITCH + i as f32 * WAGON_PITCH;
        w.v = yard.engine.v;
        w.road = cross(w.road, w.x);
    }
}

/// Which line of rails a unit on `road` is on, with the points as they are:
/// the lead runs on into the track they are set for.
fn line(road: Road, points: Road) -> Road {
    if road == Road::Lead { points } else { road }
}

/// Buffers meeting along each line, east to west: a wagon that runs into
/// the one ahead stops behind it, the engine's string couples to a wagon it
/// meets, and nothing goes past a track's end. Returns whether the engine
/// coupled anything, so the string is set again.
#[allow(clippy::too_many_arguments)]
fn settle(
    yard: &mut Yard,
    ends: &[f32; 3],
    points: Road,
    rough: f32,
    cost: i64,
    ledger: &mut Ledger,
    stats: &mut DayStats,
    events: &mut Vec<Event>,
) -> bool {
    let chain_line = line(yard.front_road(), points);
    let end = |road: Road| if road == Road::Lead { f32::INFINITY } else { ends[road as usize - 1] };
    let mut bump = |w: &mut Wagon, events: &mut Vec<Event>| {
        w.rough = true;
        ledger.money -= cost;
        stats.rough += 1;
        events.push(Event::RoughShunt { wagon: w.id, cost, at: Place::NONE });
    };
    for road in Road::ROUTES {
        let mut free: Vec<usize> =
            (0..yard.wagons.len()).filter(|&k| !yard.wagons[k].hooked && line(yard.wagons[k].road, points) == road).collect();
        free.sort_by(|a, b| yard.wagons[*b].x.total_cmp(&yard.wagons[*a].x));
        let chain_here = chain_line == road;
        let mut chain_done = !chain_here;
        // What stands east of the next unit: its west face, speed and wagon.
        let mut wall = f32::INFINITY;
        let mut wall_v = 0.0;
        let mut wall_wagon: Option<usize> = None;
        // The last wagon was stopped this step: those rolling with it stop
        // behind it as one, a single meeting.
        let mut met = false;
        let mut iter = free.iter().copied().peekable();
        loop {
            let next = iter.peek().copied();
            let chain_next = !chain_done && next.is_none_or(|k| yard.wagons[k].x < yard.engine.x);
            if chain_next {
                chain_done = true;
                let front = yard.front_face();
                let limit = end(yard.front_road()).min(wall);
                if front > limit {
                    match wall_wagon.filter(|_| wall <= end(yard.front_road())) {
                        Some(k) => {
                            // Coupled: the wagon met and every wagon standing
                            // buffer to buffer beyond it.
                            yard.engine.x -= front - limit;
                            let closing = yard.engine.v - yard.wagons[k].v;
                            let mut joined = vec![k];
                            let mut ahead: Vec<usize> = free.iter().copied().filter(|&j| yard.wagons[j].x > yard.wagons[k].x).collect();
                            ahead.sort_by(|a, b| yard.wagons[*a].x.total_cmp(&yard.wagons[*b].x));
                            let mut last = yard.wagons[k].x;
                            for j in ahead {
                                if yard.wagons[j].x - last <= WAGON_PITCH + 0.5 {
                                    joined.push(j);
                                    last = yard.wagons[j].x;
                                } else {
                                    break;
                                }
                            }
                            for &j in &joined {
                                yard.wagons[j].hooked = true;
                                let rake = yard.wagons[j].rake;
                                if let Some(r) = yard.rakes.iter_mut().find(|r| r.id == rake) {
                                    r.touched = true;
                                }
                            }
                            if closing > rough {
                                bump(&mut yard.wagons[k], events);
                            }
                            events.push(Event::Coupled { wagon: yard.wagons[k].id, at: Place::NONE });
                            return true;
                        }
                        None => {
                            yard.engine.x -= front - limit;
                            if yard.engine.v > rough
                                && let Some(k) = yard.front()
                            {
                                bump(&mut yard.wagons[k], events);
                            }
                            yard.engine.v = yard.engine.v.min(0.0);
                        }
                    }
                }
                wall = yard.engine.x - ENGINE_HALF - GAP;
                wall_v = yard.engine.v.min(0.0);
                wall_wagon = None;
                met = false;
                continue;
            }
            let Some(k) = next else { break };
            iter.next();
            let w = &mut yard.wagons[k];
            let road_end = end(w.road);
            let (limit, limit_v) = if wall < road_end { (wall, wall_v) } else { (road_end, 0.0) };
            let behind = met && wall < road_end;
            met = w.x + WAGON_HALF > limit;
            if met {
                let closing = if behind { 0.0 } else { w.v - limit_v };
                if closing > rough {
                    bump(w, events);
                } else if closing > 0.5 {
                    events.push(Event::Buffered { wagon: w.id, at: Place::NONE });
                }
                w.x = limit - WAGON_HALF;
                w.v = w.v.min(limit_v.max(0.0));
            }
            wall = w.x - WAGON_HALF - GAP;
            wall_v = w.v;
            wall_wagon = Some(k);
        }
    }
    false
}

/// Pays for a wagon sent to its right track.
fn pay(w: &mut Wagon, ledger: &mut Ledger, mastery: &mut Mastery, stats: &mut DayStats, tuning: &Tuning, events: &mut Vec<Event>) {
    let fee = tuning.shunt.fee;
    w.paid = true;
    ledger.money += fee;
    stats.earned += fee;
    stats.sorted += 1;
    mastery.credit(Job::Shunter, 1, tuning, events);
    events.push(Event::WagonSorted { wagon: w.id, right: true, pay: fee, at: Place::NONE });
}

/// Each wagon come to rest on a track off the points, clear of them, judged
/// once there: paid if it is where it belongs and met nothing hard.
fn judge(yard: &mut Yard, ledger: &mut Ledger, mastery: &mut Mastery, stats: &mut DayStats, tuning: &Tuning, events: &mut Vec<Event>) {
    for w in &mut yard.wagons {
        if w.hooked || w.v > 0.0 || w.road == Road::Lead || w.x - WAGON_HALF < ZONE_E || w.judged == Some(w.road) {
            continue;
        }
        w.judged = Some(w.road);
        if w.home() == w.road {
            if !w.paid && !w.rough {
                pay(w, ledger, mastery, stats, tuning, events);
            }
        } else {
            events.push(Event::WagonSorted { wagon: w.id, right: false, pay: 0, at: Place::NONE });
        }
    }
}
