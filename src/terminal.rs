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

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::{DayStats, Logged};
use crate::deep::{self, Tug};
use crate::economy::Ledger;
use crate::layout::terminal::{
    BAY_PITCH, BAY_Y, BERTH, CRANE_HOME, CRANE_MAX, CRANE_MIN, DRIVE, GROUND, LADDER, LANE_Y, OFFSHORE, SLOTS,
    TRACTOR_HOME, TROLLEY_MAX, TROLLEY_MIN, slot,
};
use crate::mastery::{Job, Mastery};
use crate::port::Port;
use crate::worker::{Hands, Worker};
use crate::{Event, Ids, Tuning, seconds};

/// Names painted on Panamaxes.
pub const BIG_NAMES: [&str; 6] = ["Atlantic Star", "Cape Orient", "Morna Hale", "Pacific Lark", "Iris Wren", "Nord Atlas"];

/// Names painted on Neo-Panamaxes' bows.
pub const NEO_NAMES: [&str; 4] = ["Southern Crest", "Hallan Bay", "Orsa Meridian", "Kestrel Prime"];

/// Names painted on ULCVs' bows.
pub const ULCV_NAMES: [&str; 3] = ["Halcyon Dawn", "Tern Majesty", "Albatross Sky"];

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
    /// A Panamax in the channel or the basin, waiting for its pilot or
    /// steered by them.
    Channel,
    /// A Panamax stopped off its berth, for the tug to push alongside.
    Turning,
}

/// The kind of ship at the box berth.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Class {
    #[default]
    Feeder,
    Panamax,
    Neo,
    /// The largest container ship, for the east berth once it is a
    /// Megaberth: twelve bays, and it fills the channel.
    Ulcv,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Class::Feeder => "Feeder",
            Class::Panamax => "Panamax",
            Class::Neo => "Neo-Panamax",
            Class::Ulcv => "ULCV",
        }
    }

    /// A ship for the deep basin, brought in by the pilot and the tug.
    pub fn big(self) -> bool {
        self != Class::Feeder
    }

    pub fn bays(self) -> usize {
        match self {
            Class::Feeder => 6,
            Class::Panamax => 8,
            Class::Neo => 10,
            Class::Ulcv => 12,
        }
    }

    /// How far apart its bays are: a Neo-Panamax's ten fit the same rails.
    pub fn pitch(self) -> f32 {
        match self {
            Class::Neo => 22.0,
            Class::Ulcv => 18.0,
            _ => BAY_PITCH,
        }
    }

    /// Half its length and half its beam.
    pub fn half(self) -> Vec2 {
        match self {
            Class::Feeder => vec2(110.0, 13.0),
            Class::Panamax => vec2(140.0, 14.0),
            Class::Neo => vec2(150.0, 16.0),
            Class::Ulcv => vec2(156.0, 18.0),
        }
    }

    /// Its middle once alongside: its side against the same fenders.
    pub fn berth(self) -> Vec2 {
        match self {
            Class::Feeder => BERTH,
            Class::Panamax => crate::layout::deep::BERTH,
            // A little east, to leave the tug's mooring clear.
            Class::Neo => crate::layout::deep::BERTH + vec2(10.0, -2.0),
            // Its twelve bays between the rails, its stern clear of the tug.
            Class::Ulcv => crate::layout::deep::BERTH + vec2(5.0, -4.0),
        }
    }

    /// How readily it answers the helm and the tug.
    pub fn handling(self, tuning: &Tuning) -> f32 {
        match self {
            Class::Neo => tuning.neo.handling,
            Class::Ulcv => tuning.ulcv.handling,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Feeder {
    pub id: u32,
    pub name: String,
    /// Its middle.
    pub pos: Vec2,
    pub phase: Phase,
    /// The boxes still in each bay, by the row each is for, the top of each
    /// bay last.
    pub bays: Vec<Vec<u8>>,
    /// How many boxes it brought.
    pub cargo: u32,
    /// The clock it came alongside.
    pub berthed_at: u32,
    #[serde(default)]
    pub class: Class,
    /// A Panamax's way on the water: its heading (0 lies along the quay, bow
    /// to the west), velocity and turn.
    #[serde(default)]
    pub heading: f32,
    #[serde(default)]
    pub vel: Vec2,
    #[serde(default)]
    pub spin: f32,
    /// The pilot's orders this step: x ahead (negative) or astern, y the helm.
    #[serde(default)]
    pub helm: Vec2,
    /// The tug's push this step, and its turn.
    #[serde(default)]
    pub push: Vec2,
    #[serde(default)]
    pub torque: f32,
    /// Its hull is against a bank or the quay now; and whether it touched
    /// one on the way in.
    #[serde(default)]
    pub contact: bool,
    #[serde(default)]
    pub touched: bool,
    /// A pilot is on its bridge. Without one a Panamax lies at anchor.
    #[serde(default)]
    pub aboard: bool,
    /// The berth the harbor master picked for it at the anchorage.
    #[serde(default)]
    pub pick: Pick,
    /// The clock by which it expects a berth, and how many steps past that
    /// it waited at anchor: it pays less for each.
    #[serde(default)]
    pub window: u32,
    #[serde(default)]
    pub late: u32,
    /// Whether it wants fuel from the bunker barge (M30), and whether the
    /// barge is pumping it now: it does not sail until that is done.
    #[serde(default)]
    pub bunker: crate::bunker::Bunker,
    #[serde(default)]
    pub bunkering: bool,
}

/// The berth picked for a ship at the anchorage: the first free, or one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Pick {
    #[default]
    Auto,
    West,
    East,
}

impl Pick {
    pub fn name(self) -> &'static str {
        match self {
            Pick::Auto => "Auto",
            Pick::West => "West",
            Pick::East => "East",
        }
    }
}

impl Feeder {
    /// Boxes still aboard.
    pub fn left(&self) -> u32 {
        self.bays.iter().map(|b| b.len() as u32).sum()
    }

    /// The x of bay `bay` from its middle.
    pub fn bay_off(&self, bay: usize) -> f32 {
        (bay as f32 - (self.bays.len() as f32 - 1.0) / 2.0) * self.class.pitch()
    }

    /// The x of bay `bay` now.
    pub fn bay_x(&self, bay: usize) -> f32 {
        self.pos.x + self.bay_off(bay)
    }

    /// Along its length, and across it toward the quay.
    pub fn axes(&self) -> (Vec2, Vec2) {
        let (sin, cos) = trig::sin_cos(self.heading);
        (vec2(cos, sin), vec2(-sin, cos))
    }

    /// A point `local` from its middle (x along, y across toward the quay).
    pub fn at(&self, local: Vec2) -> Vec2 {
        let (along, across) = self.axes();
        self.pos + along * local.x + across * local.y
    }

    /// Where its bridge is, aft: on a feeder at the west end, on a Panamax,
    /// which comes in bow first, at the east end.
    pub fn bridge(&self) -> Vec2 {
        let half = self.class.half();
        match self.class {
            Class::Feeder => self.at(vec2(-half.x + 10.0, 0.0)),
            Class::Panamax | Class::Neo | Class::Ulcv => self.at(vec2(half.x - 16.0, 0.0)),
        }
    }

    /// A ship with nothing yet aboard to say.
    pub fn new(id: u32, name: String, class: Class, pos: Vec2, phase: Phase, bays: Vec<Vec<u8>>) -> Feeder {
        let cargo = bays.iter().map(|b| b.len() as u32).sum();
        Feeder {
            id,
            name,
            pos,
            phase,
            bays,
            cargo,
            berthed_at: 0,
            class,
            heading: 0.0,
            vel: Vec2::ZERO,
            spin: 0.0,
            helm: Vec2::ZERO,
            push: Vec2::ZERO,
            torque: 0.0,
            contact: false,
            touched: false,
            aboard: false,
            pick: Pick::Auto,
            window: 0,
            late: 0,
            bunker: crate::bunker::Bunker::Unasked,
            bunkering: false,
        }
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
    /// In slot `slot` of yard row `row`; a truck takes it in `left` steps,
    /// until the truck gate is built.
    Yard { row: usize, slot: usize, left: u32 },
    /// On a reach stacker's arms, the berth's first 0.
    Stacker {
        #[serde(default)]
        unit: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Boxed {
    pub id: u32,
    pub spot: Spot,
    /// The yard row it belongs in: 0 for A, 1 for B.
    pub row: usize,
    pub damaged: bool,
    /// On fire in the yard (M34): nobody lifts it until it is out.
    #[serde(default)]
    pub burning: bool,
    /// A refrigerated box: in the yard it needs plugging in before its cargo
    /// warms; `warm` counts the steps it has stood there unplugged.
    #[serde(default)]
    pub reefer: bool,
    #[serde(default)]
    pub plugged: bool,
    #[serde(default)]
    pub warm: u32,
    /// Customs wants to see it before its truck takes it; `looked` counts
    /// the steps someone has held Z beside it.
    #[serde(default)]
    pub flagged: bool,
    #[serde(default)]
    pub looked: u32,
    #[serde(default)]
    pub cleared: bool,
    /// Marked for rail: it leaves on a train, not a truck.
    #[serde(default)]
    pub rail: bool,
}

/// A box in a ship's bay is its row, with `REEFER` added for a reefer and
/// `FLAGGED` for one customs wants to see.
pub const REEFER: u8 = 2;
pub const FLAGGED: u8 = 4;

impl Boxed {
    /// A box just lifted from a bay.
    pub fn new(id: u32, spot: Spot, bay_box: u8) -> Boxed {
        Boxed {
            id,
            spot,
            row: usize::from(bay_box & 1),
            damaged: false,
            burning: false,
            reefer: bay_box & REEFER != 0,
            plugged: false,
            warm: 0,
            flagged: bay_box & FLAGGED != 0,
            looked: 0,
            cleared: false,
            rail: false,
        }
    }

    /// A flagged box in the yard that customs has not cleared.
    pub fn held(&self) -> bool {
        self.flagged && !self.cleared && matches!(self.spot, Spot::Yard { .. })
    }

    /// A reefer standing in the yard with no power.
    pub fn needs_power(&self) -> bool {
        self.reefer && !self.plugged && !self.damaged && matches!(self.spot, Spot::Yard { .. })
    }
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
    /// Broken down and not fixed yet (M31), and whether it broke today.
    #[serde(default)]
    pub fault: Option<crate::repair::Fault>,
    #[serde(default)]
    pub broke: bool,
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
            fault: None,
            broke: false,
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
    /// The clocks at which Panamaxes are due today, once the basin is dredged.
    #[serde(default)]
    pub big_due: Vec<u32>,
    #[serde(default)]
    pub tug: Tug,
    /// The yard has power points, so some boxes come as reefers.
    #[serde(default)]
    pub reefers: bool,
    /// Today's big ship is a Neo-Panamax.
    #[serde(default)]
    pub neo_day: bool,
    /// The east berth is open beyond this one: the channel starts further
    /// east, big ships come in from the new mouth and leave north of a ship
    /// at the east berth.
    #[serde(default)]
    pub outer: bool,
    /// Hulls at the east berth, in this berth's coordinates, as x from, x to
    /// and their north side: a ship passing keeps north of them.
    #[serde(default)]
    pub beside: Vec<[f32; 3]>,
    /// The truck gate is open: trucks come into the bays for the yard's
    /// boxes, and the reach stacker puts them on.
    #[serde(default)]
    pub gate: bool,
    /// A box on fire in the yard, and whether today's fire has been (M34).
    #[serde(default)]
    pub fire: Option<crate::fire::Fire>,
    #[serde(default)]
    pub burned_today: bool,
    /// The gate house checks passes (M33).
    #[serde(default)]
    pub checks: bool,
    #[serde(default)]
    pub trucks: Vec<crate::gate::Truck>,
    /// The berth's reach stackers: one, or up to three.
    #[serde(default = "crate::gate::one_stacker")]
    pub stackers: Vec<crate::gate::Stacker>,
    /// The clock the next truck may come through the gate.
    #[serde(default)]
    pub next_truck: u32,
    /// The railhead is open: some boxes are marked for rail, and a train
    /// calls at this berth's siding, `track`, for them.
    #[serde(default)]
    pub rail: bool,
    #[serde(default)]
    pub track: usize,
    /// The upgrades that reach this berth: fast hoists on its crane, long
    /// trains at its siding.
    #[serde(default)]
    pub fast_hoist: bool,
    #[serde(default)]
    pub long_trains: bool,
    /// The shunting yard is open (M41): this berth's trains are cuts the
    /// yard sets at the siding's mark, not trains that run in.
    #[serde(default)]
    pub yard: bool,
    /// Today's weather.
    #[serde(default)]
    pub weather: crate::weather::Weather,
    /// This is the east berth: its tug keeps its own mooring.
    #[serde(default)]
    pub east: bool,
    #[serde(default)]
    pub train: Option<crate::gate::Train>,
    /// The clock the next train is due, once set.
    #[serde(default)]
    pub next_train: u32,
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
            big_due: Vec::new(),
            tug: Tug::default(),
            reefers: false,
            neo_day: false,
            outer: false,
            beside: Vec::new(),
            gate: false,
            checks: false,
            fire: None,
            burned_today: false,
            trucks: Vec::new(),
            stackers: crate::gate::one_stacker(),
            next_truck: 0,
            rail: false,
            track: 0,
            train: None,
            next_train: 0,
            fast_hoist: false,
            long_trains: false,
            yard: false,
            weather: crate::weather::Weather::Clear,
            east: false,
        }
    }
}

impl Terminal {
    /// The berth on the morning of day `number`: feeders due once they can come.
    pub fn for_day(number: u32, port: &Port, tuning: &Tuning) -> Terminal {
        let mut rng = Rng::new(u64::from(number) * 7_368_787 + 23);
        let p = &tuning.panamax;
        // With the east berth open, the harbor master sends the ships.
        if port.east_open() {
            return Terminal { rng, reefers: port.reefers(), outer: true, ..Terminal::upgraded(port) };
        }
        let big_day = port.panamax() && number.is_multiple_of(p.every.max(1));
        // On a Panamax's day it has the berth to itself.
        let due = if port.feeders() && !big_day { plan(&mut rng, tuning) } else { Vec::new() };
        // Every so many big days, with 15 m dredged, the big ship is a Neo,
        // and comes earlier for all its boxes.
        let neo_day = big_day && port.neo() && (number / p.every.max(1)).is_multiple_of(tuning.neo.every.max(1));
        let big_due = if big_day {
            let first = if neo_day { tuning.neo.first_at } else { p.first_at };
            let at = first * tuning.day.seconds + rng.range_f32(-p.jitter, p.jitter);
            vec![seconds(at.clamp(0.0, tuning.day.last_at * tuning.day.seconds))]
        } else {
            Vec::new()
        };
        Terminal { due, big_due, rng, reefers: port.reefers(), neo_day, ..Terminal::upgraded(port) }
    }

    /// An empty berth with what is built around it: the gate, the railhead
    /// and the upgrades.
    fn upgraded(port: &Port) -> Terminal {
        Terminal {
            gate: port.gate(),
            checks: port.checks(),
            rail: port.rail(),
            fast_hoist: port.fast_hoists(),
            long_trains: port.long_trains(),
            stackers: crate::gate::parked(port.stackers()),
            yard: port.yard(),
            ..Terminal::default()
        }
    }

    /// Steps the crane's hoist holds it still for.
    pub fn hoist_steps(&self, tuning: &Tuning) -> u32 {
        let factor = if self.fast_hoist { tuning.upgrade.hoist_factor } else { 1.0 };
        seconds(tuning.crane.hoist_seconds * factor)
    }

    /// The east berth on the morning of day `number`, once it is open: the
    /// harbor master sends its ships.
    pub fn east_for_day(number: u32, port: &Port) -> Terminal {
        if !port.east_open() {
            return Terminal::default();
        }
        let rng = Rng::new(u64::from(number) * 5_120_917 + 71);
        let tug = crate::deep::Tug::at(crate::layout::east::TUG_HOME);
        Terminal { rng, reefers: port.reefers(), track: 1, east: true, tug, ..Terminal::upgraded(port) }
    }

    /// Where the channel starts, from the west: further east past the east
    /// berth once it is open.
    pub fn channel_x0(&self) -> f32 {
        if self.outer { crate::layout::east::QUAY_X1 } else { crate::layout::deep::CHANNEL_X0 }
    }

    /// Where big ships come in from and go back to.
    pub fn mouth(&self) -> Vec2 {
        if self.outer { crate::layout::east::MOUTH } else { crate::layout::deep::MOUTH }
    }

    /// The water the tug may drive in: up to the east berth's basin once
    /// it is open, where the east berth's own tug works; the east berth's
    /// tug keeps out of the box berth's water to its west.
    pub fn tug_water(&self) -> Rect {
        let w = crate::layout::deep::TUG_WATER;
        let x = if self.east { crate::layout::east::TUG_WEST } else { w.x };
        let right = if self.outer { crate::layout::deep::CHANNEL_X0 - 2.0 } else { w.right() };
        Rect::new(x, w.y, right - x, w.h)
    }

    /// Where the tug moors, and the stair down to it.
    pub fn tug_home(&self) -> Vec2 {
        if self.east { crate::layout::east::TUG_HOME } else { crate::layout::deep::TUG_HOME }
    }

    pub fn tug_stair(&self) -> Vec2 {
        if self.east { crate::layout::east::TUG_STAIR } else { crate::layout::deep::TUG_STAIR }
    }

    /// Nothing here and nothing coming: a berth the harbor master can send
    /// a ship to.
    pub fn free(&self) -> bool {
        self.feeders.is_empty()
    }

    /// A big ship moving on the water here: waiting for its pilot, under
    /// the tug, or leaving.
    pub fn big_moving(&self) -> bool {
        self.feeders
            .iter()
            .any(|f| f.class.big() && matches!(f.phase, Phase::Channel | Phase::Turning | Phase::Departing))
    }

    /// The feeder alongside, if any.
    pub fn alongside(&self) -> Option<&Feeder> {
        self.feeders.iter().find(|f| f.phase == Phase::Alongside)
    }

    /// The box on the spreader, if any.
    pub fn on_spreader(&self) -> Option<usize> {
        self.boxes.iter().position(|b| b.spot == Spot::Spreader)
    }

    /// The box on reach stacker `unit`, if any.
    pub fn on_stacker(&self, unit: u8) -> Option<usize> {
        self.boxes.iter().position(|b| b.spot == Spot::Stacker { unit })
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
    /// Boxes waiting for their truck in the yard do not hold the day, but a
    /// reefer with no power does.
    pub fn idle(&self) -> bool {
        self.feeders.is_empty()
            && self.boxes.iter().all(|b| matches!(b.spot, Spot::Yard { .. } | Spot::Stacker { .. }))
            && !self.boxes.iter().any(|b| b.needs_power() || b.held())
            && self.train.as_ref().is_none_or(|train| train.wagons.iter().all(Option::is_none))
    }

    /// Where the spreader can pick from now: the top box of the feeder's bay
    /// under it.
    pub fn bay_under(&self, tuning: &Tuning) -> Option<usize> {
        let feeder = self.alongside()?;
        let at = self.crane.spreader();
        if (at.y - BAY_Y).abs() > tuning.crane.hook {
            return None;
        }
        (0..feeder.bays.len()).find(|&k| !feeder.bays[k].is_empty() && (feeder.bay_x(k) - at.x).abs() <= tuning.crane.reach)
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

/// A step of the berth's day: ships come and go, a Panamax makes its way
/// in, the crane's load swings, trucks take boxes from the yard.
#[allow(clippy::too_many_arguments)]
pub fn step(
    terminal: &mut Terminal,
    clock: u32,
    ids: &mut Ids,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    overtime: bool,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    if terminal.feeders.is_empty() {
        if terminal.due.first().is_some_and(|&at| clock >= at) {
            terminal.due.remove(0);
            arrive(terminal, ids, Class::Feeder, tuning, events);
        } else if terminal.big_due.first().is_some_and(|&at| clock >= at) {
            terminal.big_due.remove(0);
            let class = if terminal.neo_day { Class::Neo } else { Class::Panamax };
            arrive(terminal, ids, class, tuning, events);
        }
    }
    let speed = tuning.feeder.speed * DT;
    let water = Water {
        x0: terminal.channel_x0(),
        beside: terminal.beside.clone(),
        set: terminal.weather.set(tuning),
        top: terminal.weather.top(tuning),
    };
    let (outer, mouth) = (terminal.outer, terminal.mouth());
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
            Phase::Channel | Phase::Turning => {
                if overtime {
                    leave(feeder, ledger, stats, tuning, events);
                } else {
                    deep::sail(feeder, &water, clock, ledger, mastery, stats, tuning, events);
                }
            }
            Phase::Alongside => {
                let busy = terminal.boxes.iter().any(|b| b.spot == Spot::Spreader);
                if (feeder.left() == 0 || overtime) && !busy && !(feeder.bunkering && !overtime) {
                    leave(feeder, ledger, stats, tuning, events);
                }
            }
            Phase::Departing => {
                feeder.heading *= 0.98;
                feeder.pos = toward(feeder.pos, out_by(feeder, outer, mouth), speed);
            }
        }
    }
    terminal.feeders.retain(|f| !(f.phase == Phase::Departing && f.pos == away(f.class, mouth)));
    let gust = terminal.weather.gust(clock, tuning);
    swing(&mut terminal.crane, gust, tuning);
    warm(&mut terminal.boxes, ledger, stats, tuning, events);
    if terminal.gate {
        crate::gate::step(terminal, clock, ids, overtime, ledger, stats, tuning, events);
    } else {
        trucks(&mut terminal.boxes, events);
    }
}

/// Reefers in the yard with no power warm; past the grace their cargo spoils.
fn warm(boxes: &mut [Boxed], ledger: &mut Ledger, stats: &mut DayStats, tuning: &Tuning, events: &mut Vec<Event>) {
    let grace = seconds(tuning.reefer.grace);
    for b in boxes.iter_mut().filter(|b| b.needs_power()) {
        b.warm += 1;
        if b.warm >= grace {
            let cost = tuning.reefer.spoil_cost;
            b.damaged = true;
            ledger.money -= cost;
            stats.earned -= cost;
            stats.damaged += 1;
            events.push(Event::ReeferSpoiled { container: b.id, cost });
        }
    }
}

/// Plugs in the reefer by an empty-handed worker who presses `a` at its
/// slot: paid its bonus, and clean work for the reefer tech.
#[allow(clippy::too_many_arguments)]
pub fn plug(
    worker: &Worker,
    terminal: &mut Terminal,
    newly_a: bool,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    if !newly_a || worker.hands != Hands::Empty {
        return false;
    }
    let Some(b) = terminal.boxes.iter_mut().find(|b| b.needs_power() && worker.near(box_spot(b), tuning.reefer.reach))
    else {
        return false;
    };
    b.plugged = true;
    let pay = tuning.reefer.bonus;
    ledger.money += pay;
    stats.earned += pay;
    mastery.credit(Job::Reefer, 1, tuning, events);
    events.push(Event::ReeferPlugged { container: b.id, at: Place::NONE });
    true
}

/// Inspects the flagged box beside an empty-handed worker who holds `a`:
/// once held long enough it is cleared, its fee paid.
#[allow(clippy::too_many_arguments)]
pub fn inspect(
    worker: &Worker,
    terminal: &mut Terminal,
    a: bool,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    if !a || worker.hands != Hands::Empty {
        return false;
    }
    let Some(b) = terminal.boxes.iter_mut().find(|b| b.held() && worker.near(box_spot(b), tuning.customs.reach))
    else {
        return false;
    };
    b.looked += 1;
    if b.looked >= seconds(tuning.customs.hold) {
        b.cleared = true;
        let fee = tuning.customs.fee;
        ledger.money += fee;
        stats.earned += fee;
        mastery.credit(Job::Customs, 1, tuning, events);
        events.push(Event::CustomsCleared { container: b.id, at: Place::NONE });
    }
    true
}

/// Where a box in the yard stands.
fn box_spot(b: &Boxed) -> Vec2 {
    match b.spot {
        Spot::Yard { row, slot: s, .. } => slot(row, s),
        _ => Vec2::ZERO,
    }
}

/// Where a ship goes when it leaves.
fn away(class: Class, mouth: Vec2) -> Vec2 {
    match class {
        Class::Feeder => OFFSHORE,
        Class::Panamax | Class::Neo | Class::Ulcv => mouth,
    }
}

/// The next point a leaving ship makes for: with the east berth open, a big
/// ship backs north off its berth first, then runs east north of whatever
/// lies at the east berth, then out to sea.
fn out_by(ship: &Feeder, outer: bool, mouth: Vec2) -> Vec2 {
    use crate::layout::east::{OUT_X, OUT_Y};
    if !outer || !ship.class.big() || ship.pos.x >= OUT_X {
        return away(ship.class, mouth);
    }
    if ship.pos.y > OUT_Y { vec2(ship.pos.x, OUT_Y) } else { vec2(OUT_X, OUT_Y) }
}

/// The water a big ship sails: where the channel starts, and the hulls at
/// the east berth it passes north of.
#[derive(Clone, Debug, PartialEq)]
pub struct Water {
    pub x0: f32,
    pub beside: Vec<[f32; 3]>,
    /// The day's weather: how hard it sets a ship, and how fast it may go.
    pub set: f32,
    pub top: f32,
}

/// A ship that waited all day at the outer anchorage and was never sent
/// in: it sails on unpaid, and counts as lost.
pub fn turn_away(ship: &Feeder, stats: &mut DayStats, events: &mut Vec<Event>) {
    stats.lost += 1;
    stats.log.push(Logged { name: ship.name.clone(), coaster: false, feeder: true, paid: None });
    events.push(Event::FeederLeaving { feeder: ship.id, paid: 0 });
}

/// The ship casts off, paying its fee for the share of its boxes taken off;
/// a Panamax never brought alongside pays nothing.
/// The share of its fee a ship keeps back for waiting `late` steps at
/// anchor past its window: so much for each so many seconds, up to a most.
pub fn late_cut(late: u32, tuning: &Tuning) -> f32 {
    let h = &tuning.harbor;
    let steps = (late as f32 / seconds(h.late_step).max(1) as f32).ceil();
    (steps * h.late_cut).min(h.late_max)
}

fn leave(feeder: &mut Feeder, ledger: &mut Ledger, stats: &mut DayStats, tuning: &Tuning, events: &mut Vec<Event>) {
    let was_in = matches!(feeder.phase, Phase::Alongside);
    feeder.phase = Phase::Departing;
    let done = feeder.cargo - feeder.left();
    let full = match feeder.class {
        Class::Feeder => tuning.feeder.fee,
        Class::Panamax => tuning.panamax.fee,
        Class::Neo => tuning.neo.fee,
        Class::Ulcv => tuning.ulcv.fee,
    };
    let fee = full * i64::from(done) / i64::from(feeder.cargo.max(1));
    let fee = fee - (fee as f32 * late_cut(feeder.late, tuning)).round() as i64;
    ledger.money += fee;
    stats.earned += fee;
    if !was_in {
        stats.lost += 1;
    }
    let paid = if was_in { Some(fee) } else { None };
    stats.log.push(Logged { name: feeder.name.clone(), coaster: false, feeder: true, paid });
    events.push(Event::FeederLeaving { feeder: feeder.id, paid: fee });
}

/// `from` moved `step` toward `to`, landing on it once that near.
fn toward(from: Vec2, to: Vec2, step: f32) -> Vec2 {
    let off = to - from;
    if off.length() <= step { to } else { from + off.normalized() * step }
}

/// A ship due now comes in, loaded bay by bay with boxes for both rows: a
/// feeder straight to its berth, a Panamax to the channel's mouth, to wait
/// for its pilot.
fn arrive(terminal: &mut Terminal, ids: &mut Ids, class: Class, tuning: &Tuning, events: &mut Vec<Event>) {
    let ship = make(&mut terminal.rng, ids, class, terminal.reefers, tuning);
    place(terminal, ship, events);
}

/// A ship of `class`, loaded bay by bay with boxes for both rows, some
/// reefers where the yard has power, some flagged for customs on big ships.
pub fn make(rng: &mut Rng, ids: &mut Ids, class: Class, reefers: bool, tuning: &Tuning) -> Feeder {
    let (lo, hi) = match class {
        Class::Feeder => (tuning.feeder.per_bay_min, tuning.feeder.per_bay_max),
        Class::Panamax => (tuning.panamax.per_bay_min, tuning.panamax.per_bay_max),
        Class::Neo => (tuning.neo.per_bay_min, tuning.neo.per_bay_max),
        Class::Ulcv => (tuning.ulcv.per_bay_min, tuning.ulcv.per_bay_max),
    };
    let name = match class {
        Class::Feeder => NAMES[rng.index(NAMES.len())],
        Class::Panamax => BIG_NAMES[rng.index(BIG_NAMES.len())],
        Class::Neo => NEO_NAMES[rng.index(NEO_NAMES.len())],
        Class::Ulcv => ULCV_NAMES[rng.index(ULCV_NAMES.len())],
    }
    .to_string();
    let mut bays = vec![Vec::new(); class.bays()];
    let lo = lo.min(hi) as i32;
    for bay in bays.iter_mut() {
        let n = rng.range_i32(lo, hi as i32 + 1);
        for _ in 0..n {
            bay.push(rng.index(2) as u8);
        }
    }
    if reefers {
        for b in bays.iter_mut().flatten() {
            if rng.range_f32(0.0, 1.0) < tuning.reefer.share {
                *b += REEFER;
            }
        }
    }
    // Ships from far ports carry boxes customs wants to see.
    if class.big() {
        for b in bays.iter_mut().flatten() {
            if rng.range_f32(0.0, 1.0) < tuning.customs.share {
                *b += FLAGGED;
            }
        }
    }
    let id = ids.next_id();
    Feeder::new(id, name, class, OFFSHORE, Phase::Arriving, bays)
}

/// Sends `ship` in to this berth: a feeder straight to it, a big ship to
/// the channel's mouth, to wait for its pilot.
pub fn place(terminal: &mut Terminal, mut ship: Feeder, events: &mut Vec<Event>) {
    let id = ship.id;
    if ship.class.big() {
        ship.pos = terminal.mouth();
        ship.phase = Phase::Channel;
        terminal.feeders.push(ship);
        events.push(Event::PanamaxArriving { ship: id });
    } else {
        ship.pos = OFFSHORE;
        ship.phase = Phase::Arriving;
        terminal.feeders.push(ship);
        events.push(Event::FeederArriving { feeder: id });
    }
}

/// The spreader hangs from the trolley like a pendulum: pushing the crane or
/// the trolley leaves it behind, and it swings on, dying away slowly.
fn swing(crane: &mut Crane, gust: f32, tuning: &Tuning) {
    let c = &tuning.crane;
    let w = std::f32::consts::TAU / c.period.max(0.1);
    // The push of the crane's own acceleration, worked out in `drive`, is
    // already in `sv`; here the cables pull it back, the air damps it, and
    // on a windy day the wind pushes it along the quay.
    let pull = -crane.swing * (w * w) - crane.sv * c.damp + vec2(gust, 0.0);
    crane.sv += pull * DT;
    crane.swing += crane.sv * DT;
}

/// Trucks take the boxes whose time in the yard is up. A reefer's truck
/// waits until it is on power, or its cargo has spoiled, and a flagged
/// box's until customs has cleared it.
pub fn trucks(boxes: &mut Vec<Boxed>, events: &mut Vec<Event>) {
    for b in boxes.iter_mut() {
        if b.needs_power() || b.held() || b.burning {
            continue;
        }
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
        events.push(Event::Mounted { at: Place::NONE });
        return true;
    }
    if !tractor_taken && worker.near(terminal.tractor.pos, tuning.tractor.mount_reach) {
        worker.hands = Hands::Tractor;
        worker.pos = terminal.tractor.pos;
        events.push(Event::Mounted { at: Place::NONE });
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
    let broken = crane.fault.is_some();
    if broken {
        (wx, wy) = (0.0, 0.0);
    }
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

    if newly.a && crane.hoist == 0 && !broken {
        match terminal.on_spreader() {
            None => pick(terminal, ids, tuning, events),
            Some(k) => set_down(terminal, k, mastery, stats, tuning, events),
        }
    }
    let crane = &terminal.crane;
    if newly.b && crane.hoist == 0 && crane.vx.abs() < 1.0 && crane.tv.abs() < 1.0 {
        driver.hands = Hands::Empty;
        events.push(Event::Dismounted { at: Place::NONE });
    }
}

/// The spreader takes the top box of the bay under it, if it hangs steady.
fn pick(terminal: &mut Terminal, ids: &mut Ids, tuning: &Tuning, events: &mut Vec<Event>) {
    let Some(bay) = terminal.bay_under(tuning) else {
        return;
    };
    if !terminal.crane.steady(tuning) {
        events.push(Event::Swinging { at: Place::NONE });
        return;
    }
    let Some(bay_box) = terminal.feeders.iter_mut().find(|f| f.phase == Phase::Alongside).and_then(|f| f.bays[bay].pop())
    else {
        return;
    };
    let id = ids.next_id();
    let mut container = Boxed::new(id, Spot::Spreader, bay_box);
    // With the railhead, some boxes go on by train.
    container.rail = terminal.rail && terminal.rng.range_f32(0.0, 1.0) < tuning.rail.share;
    terminal.boxes.push(container);
    terminal.crane.hoist = terminal.hoist_steps(tuning);
    events.push(Event::BoxPicked { container: id, at: Place::NONE });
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
    terminal.crane.hoist = terminal.hoist_steps(tuning);
    let container = &mut terminal.boxes[k];
    container.spot = spot;
    container.damaged = damaged;
    if damaged {
        stats.damaged += 1;
    } else {
        mastery.credit(Job::Crane, 1, tuning, events);
    }
    events.push(Event::BoxSet { container: container.id, on_trailer, damaged, at: Place::NONE });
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
                    events.push(Event::BoxLoaded { container: terminal.boxes[k].id, at: Place::NONE });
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
                    Some(_) => events.push(Event::WrongRow { row, at: Place::NONE }),
                    None => {}
                }
            }
        }
    }
    if newly.b && slow {
        driver.hands = Hands::Empty;
        driver.walked = 0;
        events.push(Event::Dismounted { at: Place::NONE });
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
    events.push(Event::BoxStacked { container: container.id, row: container.row, slot: s, at: Place::NONE });
}

/// Where a box is drawn now.
pub fn box_at(terminal: &Terminal, container: &Boxed) -> Vec2 {
    match container.spot {
        Spot::Spreader => terminal.crane.spreader(),
        Spot::Trailer => terminal.tractor.pos,
        Spot::Ground { spot } => vec2(GROUND[spot], LANE_Y),
        Spot::Yard { row, slot: s, .. } => slot(row, s),
        Spot::Stacker { unit } => terminal.stackers[usize::from(unit)].load_at(),
    }
}
