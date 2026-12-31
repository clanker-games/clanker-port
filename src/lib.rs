//! Port: you work the jobs of a small harbor, then grow it. The pier takes one
//! boat at a time on a day's schedule: tie it off at bow and stern, fill its
//! tank, hand up its stores, cast it off, get paid. Clean work earns mastery.
//!
//! `step` calls each system in a fixed order: the day's clock and arrivals, the
//! quay's coasters, the boats' motion and pay, the tide on the lines, then each worker in turn (you
//! first, then your hires): their walk and their jobs, mooring, stores, fuel.
//! While the port board is open the day waits and `step` works the board
//! instead. `draw` draws the world, then the HUD and the board.
//! docs/design.md is the whole game, docs/plan.md the milestones and status.

pub mod autopilot;
pub mod board;
pub mod boat;
pub mod bunker;
pub mod checks;
pub mod ferry;
pub mod launch;
pub mod market;
pub mod ferry_scene;
pub mod fire;
pub mod goals;
pub mod repair;
pub mod crew;
pub mod day;
pub mod economy;
pub mod forklift;
pub mod gate;
pub mod gate_scene;
pub mod warehouse;
pub mod fuel;
pub mod harbor;
pub mod hud;
pub mod idle;
pub mod layout;
pub mod life;
pub mod mastery;
pub mod menu;
pub mod mooring;
pub mod port;
pub mod quay;
pub mod quay_scene;
pub mod reputation;
pub mod scenarios;
pub mod sounds;
pub use sounds::Place;
pub mod scene;
pub mod stores;
pub mod deep;
pub mod deep_scene;
pub mod dusk;
pub mod terminal;
pub mod terminal_scene;
pub mod contracts;
pub mod storm;
pub mod rail_scene;
pub mod shunt;
pub mod shunt_scene;
pub mod weather;
pub mod vehicles;
pub mod worker;
pub mod training;
pub mod courses;
pub mod training_scene;

use crate::storm::Gale;
use crate::weather::Weather;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use board::{Act, Board, Tab, Target};
use boat::{Boat, LineState, Phase};
use crew::{Hand, Hire};
use day::{Day, Stage};
use economy::Ledger;
use harbor::Harbor;
use mastery::{Job, Mastery};
use port::{Port, Project};
use quay::Quay;
use stores::Item;
use terminal::Terminal;
use training::Training;
use worker::{Hands, Worker};

/// Steps a second.
pub const FRAMES_PER_SECOND: u64 = 60;

/// Seconds as a whole number of steps.
pub fn seconds(s: f32) -> u32 {
    (s * FRAMES_PER_SECOND as f32).round().max(0.0) as u32
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkerTuning {
    pub speed: f32,
    pub reach: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoatTuning {
    pub speed: f32,
    pub fuel_chance: f32,
    pub tank_min: f32,
    pub tank_max: f32,
    pub tank: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LineTuning {
    pub throw_seconds: f32,
    pub catch_seconds: f32,
    pub catch_radius: f32,
    pub length: f32,
    pub wrap_period: f32,
    pub wrap_band: f32,
    pub wraps: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FuelTuning {
    pub hose: f32,
    pub rate: f32,
    pub slow_at: f32,
    pub slow_rate: f32,
    pub done_at: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PayTuning {
    pub berth_fee: i64,
    pub fuel_price: i64,
    pub clean_line_tip: i64,
    pub quick_seconds: f32,
    pub quick_bonus: i64,
    pub spill_cost: i64,
    pub parted_cost: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DayTuning {
    pub seconds: f32,
    pub first_at: f32,
    pub gap_min: f32,
    pub gap_max: f32,
    pub pair_chance: f32,
    pub pair_gap: f32,
    pub last_at: f32,
    pub patience: f32,
    pub start_hour: u32,
    pub end_hour: u32,
    pub overtime: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TideTuning {
    pub period: f32,
    pub slack: f32,
    pub strain: f32,
    pub shift: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoresTuning {
    pub chance: f32,
    pub two_chance: f32,
    pub price: [i64; 3],
    pub pace: [f32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CrewTuning {
    pub care_min: f32,
    pub care_max: f32,
    pub wage_base: i64,
    pub wage_care: i64,
    pub fumble: f32,
    pub late_min: f32,
    pub late_max: f32,
    /// How much a hand's care rises for each day they work, up to `care_top`.
    pub learn: f32,
    pub care_top: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MasteryTuning {
    pub lines: [u32; 3],
    pub fuel: [u32; 3],
    pub stores: [u32; 3],
    pub lashing: [u32; 3],
    pub forklift: [u32; 3],
    pub crane: [u32; 3],
    pub tractor: [u32; 3],
    pub pilot: [u32; 3],
    pub tug: [u32; 3],
    pub reefer: [u32; 3],
    pub customs: [u32; 3],
    pub stacker: [u32; 3],
    pub bunker: [u32; 3],
    pub fitter: [u32; 3],
    pub clerk: [u32; 3],
    pub fire: [u32; 3],
    pub ferry: [u32; 3],
    pub fish: [u32; 3],
    pub launch: [u32; 3],
    pub shunter: [u32; 3],
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BuildTuning {
    pub quay_cost: i64,
    pub quay_days: u32,
    pub dredge_cost: i64,
    pub dredge_days: u32,
    pub berth_cost: i64,
    pub berth_days: u32,
    pub deep_cost: i64,
    pub deep_days: u32,
    pub basin_cost: i64,
    pub basin_days: u32,
    pub reefer_cost: i64,
    pub reefer_days: u32,
    pub neo_cost: i64,
    pub neo_days: u32,
    pub east_cost: i64,
    pub east_days: u32,
    pub mega_cost: i64,
    pub mega_days: u32,
    pub gate_cost: i64,
    pub gate_days: u32,
    pub rail_cost: i64,
    pub rail_days: u32,
    pub warehouse_cost: i64,
    pub warehouse_days: u32,
    pub hoists_cost: i64,
    pub hoists_days: u32,
    pub trains_cost: i64,
    pub trains_days: u32,
    pub store_cost: i64,
    pub store_days: u32,
    pub lift_cost: i64,
    pub lift_days: u32,
    /// A second reach stacker at each berth, then a third.
    pub stacker2_cost: i64,
    pub stacker2_days: u32,
    pub stacker3_cost: i64,
    pub stacker3_days: u32,
    pub lights_cost: i64,
    pub lights_days: u32,
    pub bunker_cost: i64,
    pub bunker_days: u32,
    pub checks_cost: i64,
    pub checks_days: u32,
    pub ferry_cost: i64,
    pub ferry_days: u32,
    pub market_cost: i64,
    pub market_days: u32,
    pub moorings_cost: i64,
    pub moorings_days: u32,
    pub shunt_cost: i64,
    pub shunt_days: u32,
}

/// Once the east berth is built: how many ships come.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EastTuning {
    pub feeders: u32,
    pub big_every: u32,
    pub feeder_first_at: f32,
}

/// The harbor master's work: how long a ship at the outer anchorage will
/// wait for a berth before it pays less.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HarborTuning {
    /// Seconds a ship expects to wait at most.
    pub window: f32,
    /// Past that, it pays `late_cut` less for each `late_step` seconds, up
    /// to `late_max` less.
    pub late_step: f32,
    pub late_cut: f32,
    pub late_max: f32,
}

/// The ULCV, once the east berth is a Megaberth.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UlcvTuning {
    /// Of the big-ship days, one in this many brings a ULCV.
    pub every: u32,
    pub first_at: f32,
    pub per_bay_min: u32,
    pub per_bay_max: u32,
    pub fee: i64,
    pub handling: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CoasterTuning {
    pub per_day: u32,
    pub first_at: f32,
    pub gap: f32,
    pub jitter: f32,
    pub speed: f32,
    pub pallets_min: u32,
    pub pallets_max: u32,
    pub derrick_seconds: f32,
    pub patience: f32,
    pub berth_fee: i64,
    pub pallet_price: i64,
    pub lash_tip: i64,
    pub lash_period: f32,
    pub lash_band: f32,
    pub lash_reach: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ForkliftTuning {
    pub accel: f32,
    pub drag: f32,
    pub top: f32,
    pub pick: f32,
    pub gentle: f32,
    pub reach: f32,
    pub mount_reach: f32,
    pub damage_cost: i64,
    pub truck_seconds: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FeederTuning {
    pub per_day: u32,
    pub first_at: f32,
    pub jitter: f32,
    pub speed: f32,
    pub per_bay_min: u32,
    pub per_bay_max: u32,
    pub fee: i64,
    pub box_price: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CraneTuning {
    pub gantry_accel: f32,
    pub gantry_top: f32,
    pub gantry_drag: f32,
    pub trolley_accel: f32,
    pub trolley_top: f32,
    pub trolley_drag: f32,
    pub period: f32,
    pub damp: f32,
    pub swing_ok: f32,
    pub reach: f32,
    pub hook: f32,
    pub hoist_seconds: f32,
    pub mount_reach: f32,
    pub damage_cost: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TractorTuning {
    pub accel: f32,
    pub drag: f32,
    pub top: f32,
    pub slow: f32,
    pub reach: f32,
    pub mount_reach: f32,
    pub truck_seconds: f32,
}

/// The truck gate: trucks come in for the yard's boxes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct GateTuning {
    /// Seconds between trucks through the gate.
    pub truck_gap: f32,
    pub truck_speed: f32,
    /// Seconds a truck waits in its bay before it leaves empty.
    pub patience: f32,
    /// Loaded within this many seconds of parking earns stacker mastery.
    pub quick: f32,
    /// Paid for each box loaded on a truck.
    pub fee: i64,
}

/// The warehouse: the forklift stores pallets in it, and trucks take them
/// from its dock.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WarehouseTuning {
    /// Pallets it holds.
    pub capacity: usize,
    /// Seconds from one dock truck leaving to the next coming, while there
    /// are pallets inside.
    pub gap: f32,
    /// Seconds the warehouse's hands take to load each pallet on it.
    pub load: f32,
    /// Pallets a dock truck takes at most.
    pub per_truck: u32,
    /// Paid for each pallet a dock truck takes away.
    pub fee: i64,
    /// Pallets it holds once made bigger.
    pub big_capacity: usize,
}

/// Shipping-line contracts (M18): what a day of one pays, and what breaking
/// one costs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContractTuning {
    pub per_day: i64,
    /// Seconds at anchor the line's own ships give the port (M25), in place
    /// of the harbor's window.
    pub window: f32,
    pub forfeit: i64,
    pub min_days: u32,
    pub max_days: u32,
}

/// Rail freight firms' haulage deals (M24): the boxes a day each asks, what
/// each pays, and what breaking one costs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FreightTuning {
    /// Paid for each box asked of each day, at the end of the last.
    pub per_box_day: i64,
    pub forfeit: i64,
    pub min_boxes: u32,
    pub max_boxes: u32,
    pub min_days: u32,
    pub max_days: u32,
}

/// Gate checks (M33): passes read at the gate house.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChecksTuning {
    /// The share of trucks with a forged pass.
    pub forged: f32,
    /// Dollars for a genuine truck waved in, for a forged one turned away,
    /// and charged for a box a forged one drives off with.
    pub fee: i64,
    pub reward: i64,
    pub theft: i64,
    /// How near the gate house you must stand to check a pass.
    pub reach: f32,
}

/// The fish market (M37).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarketTuning {
    /// The share of boats that bring a catch, and the crates each brings.
    pub share: f32,
    pub crates_min: u32,
    pub crates_max: u32,
    /// Paid for a crate at the counter, and more for one brought within
    /// `fresh` seconds of the hatch.
    pub price: i64,
    pub fresh_bonus: i64,
    pub fresh: f32,
    /// How near the hatch or the counter to use it.
    pub reach: f32,
}

/// The yacht moorings and the launch (M40).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LaunchTuning {
    /// Seconds into the day the first yacht comes, and about how often after.
    pub first: f32,
    pub every: f32,
    /// A yacht's speed under sail, pixels a second.
    pub speed: f32,
    /// Seconds an owner stays ashore.
    pub stay_min: f32,
    pub stay_max: f32,
    /// Paid a ride, and more for one picked up within `quick` seconds.
    pub fare: i64,
    pub quick_bonus: i64,
    pub quick: f32,
    pub accel: f32,
    pub drag: f32,
    pub top: f32,
    /// Slower than this to take someone aboard, let them off or step off.
    pub slow: f32,
    /// How near a yacht or the stair to take someone or let them off.
    pub reach: f32,
    pub mount_reach: f32,
    pub home_reach: f32,
}

/// The shunting yard (M41).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ShuntTuning {
    /// The engine's pull and brake, pixels a second a second, alone; each
    /// wagon on it takes `load` of that away again.
    pub accel: f32,
    pub brake: f32,
    pub load: f32,
    /// How fast it slows with nothing pressed, and its top speed.
    pub coast: f32,
    pub top: f32,
    /// How fast a wagon let go slows, rolling by itself.
    pub roll: f32,
    /// How fast a pushed wagon is sent off when let go, at least and at
    /// most: between them, just enough to roll all the way in.
    pub send_min: f32,
    pub send_max: f32,
    /// Faster than this, wagons meeting is a rough shunt, at `rough_cost`.
    pub rough: f32,
    pub rough_cost: i64,
    /// Paid each wagon sent to its right track.
    pub fee: i64,
    /// Through wagons a rake brings, at least and at most, and the flats
    /// over a train's own wagons.
    pub through_min: u32,
    pub through_max: u32,
    pub spare: u32,
    /// The goods train's speed bringing a rake in.
    pub goods_speed: f32,
    /// Seconds from a berth's cut leaving to its next rake being due.
    pub gap: f32,
    /// Seconds a cut stands at its siding before its engine takes it.
    pub dwell: f32,
    /// Seconds a rake waits untouched before the railway's crew sort it,
    /// and how long they take.
    pub crew_after: f32,
    pub crew_takes: f32,
    /// How near the mark a cut's first wagon must stop to be set.
    pub mark_reach: f32,
    pub mount_reach: f32,
    /// The fire burnt down and the water used for each pixel the engine
    /// runs, times its load as for its pull.
    pub burn: f32,
    pub drink: f32,
    /// Below `low` of either the engine weakens, down to `weak` of its pull
    /// and top speed with none.
    pub low: f32,
    pub weak: f32,
    /// A full bunker's and a full tank's share taken on each second.
    pub coal_rate: f32,
    pub water_rate: f32,
}

/// The car ferry (M36).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FerryTuning {
    /// When in the day a ferry calls, as shares of the day.
    pub times: Vec<f32>,
    /// Cars a ferry brings, at least and at most.
    pub cars_min: u32,
    pub cars_max: u32,
    /// Its speed coming and going, pixels a second; seconds to lower its
    /// ramp, and between one car rolling onto the ramp and the next.
    pub speed: f32,
    pub ramp: f32,
    pub roll: f32,
    /// Seconds after docking it waits before its own crew drives the rest
    /// off, and within which cleared it pays the bonus.
    pub wait: f32,
    pub quick: f32,
    /// What it pays as it leaves, and the bonus for a quick turnaround.
    pub fee: i64,
    pub quick_bonus: i64,
    /// Paid for each car parked, and tipped for a neat one.
    pub pay: i64,
    pub tip: i64,
    /// How near the ramp's foot to get in a car; how near a bay's middle to
    /// park in it; how near for a neat one.
    pub reach: f32,
    pub bay_x: f32,
    pub bay_y: f32,
    pub clean_x: f32,
    pub clean_y: f32,
    /// A car's speed, pixels a second.
    pub drive: f32,
    /// Seconds a parked car waits for its owner, at least and at most.
    pub stay_min: f32,
    pub stay_max: f32,
}

/// Yard fires (M34).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FireTuning {
    /// Fires break out from this day, on about `share` of days at each berth.
    pub from_day: u32,
    pub share: f32,
    /// Seconds a fire burns before the box is lost, and seconds of spraying
    /// that put it out.
    pub burn: f32,
    pub douse: f32,
    /// What the line charges for a box lost.
    pub loss: i64,
    /// How near the cabinet to take the extinguisher, and the box to spray it.
    pub reach: f32,
    pub spray_reach: f32,
}

/// Crane breakdowns and the fitter (M31).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepairTuning {
    /// Cranes start breaking down on this day, on about `share` of days.
    pub from_day: u32,
    pub share: f32,
    /// Seconds for the gauge's needle to sweep there and back, the share of
    /// it that is green, and the presses in the green a fix takes.
    pub period: f32,
    pub band: f32,
    pub steps: u32,
    /// What a press out of the green costs.
    pub part_cost: i64,
}

/// The bunker barge (M30).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BunkerTuning {
    /// The share of ships alongside that want fuel, and what each pays.
    pub share: f32,
    pub pay: i64,
    /// Seconds of Z held to pump a load in, and to fill the barge again at
    /// its mooring.
    pub pump: f32,
    pub fill: f32,
    pub accel: f32,
    pub drag: f32,
    pub top: f32,
    /// The speed it must be under to pump, fill or climb off.
    pub slow: f32,
    /// How near the ship's flag it must lie to pump.
    pub reach: f32,
    /// Into a hull faster than this is a bump, which costs `bump_cost`.
    pub bump: f32,
    pub bump_cost: i64,
    pub mount_reach: f32,
    pub home_reach: f32,
}

/// The port's reputation (M22): how fast it follows each day's service, and
/// how much it changes the pier's traffic.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReputationTuning {
    /// The share of the way toward the day's paid share it moves each evening.
    pub pull: f32,
    /// The pier's boats' gaps are this share shorter at 100, and longer at 0.
    pub gap_swing: f32,
}

/// Evening (M20): when the light goes, the lamps, and the floodlights.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DuskTuning {
    /// The share of the working day after which the light starts to go.
    pub from: f32,
    /// The light at closing, and at the end of overtime.
    pub dusk_color: Color,
    pub night_color: Color,
    /// The port's own lamps, at the pump and the shed and on each crane, and
    /// the lantern you carry.
    pub lamp_color: Color,
    pub lamp_radius: f32,
    pub lantern_radius: f32,
    /// The vessels' masthead and bow lights (M23).
    pub ship_color: Color,
    pub ship_radius: f32,
    /// Floodlights on their masts.
    pub flood_color: Color,
    pub flood_radius: f32,
    /// Seconds past closing that work goes on under floodlights, in place of
    /// the day's overtime.
    pub lit_overtime: f32,
}

/// The weather: how often windy and foggy days come, and what they do.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeatherTuning {
    /// The first days are always clear.
    pub calm_days: u32,
    /// The share of later days that are windy, and foggy.
    pub wind_chance: f32,
    pub fog_chance: f32,
    /// Pixels a second a second the wind pushes a spreader at its strongest,
    /// and the seconds it takes to gust one way and back.
    pub wind_crane: f32,
    pub wind_gust: f32,
    /// How much harder a windy day sets a ship north in the channel.
    pub wind_set: f32,
    /// The share of its top speed a ship keeps to in fog.
    pub fog_speed: f32,
    /// Pixels round you that fog leaves clear.
    pub fog_clear: f32,
    /// The wrap meter's good band in the wind, as a share of the calm one.
    pub wind_wrap: f32,
    /// How far east a heaving line is blown at most.
    pub wind_throw: f32,
    /// The share of later days that are stormy, and the first day one can be.
    pub storm_chance: f32,
    pub storm_from: u32,
}

/// A storm day's squall (M39).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StormTuning {
    /// The squall comes between these shares of the working day.
    pub at_min: f32,
    pub at_max: f32,
    /// Seconds it is called before it comes, and seconds it blows.
    pub warning: f32,
    pub lasts: f32,
    /// Seconds a line not doubled holds in the gusts before it parts.
    pub strain: f32,
}

/// What the upgrades on the board change.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpgradeTuning {
    /// With fast hoists, the share of its time a crane's hoist takes.
    pub hoist_factor: f32,
    /// Wagons a long train brings.
    pub long_wagons: usize,
}

/// The railhead: trains call for the boxes marked for rail.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RailTuning {
    /// The share of boxes marked for rail once the railhead is built.
    pub share: f32,
    /// The first train is due this share of the day after opening; the east
    /// berth's `east_later` after that.
    pub first_at: f32,
    pub east_later: f32,
    /// Seconds from one train leaving to the next coming.
    pub gap: f32,
    /// Seconds a train stands at the siding.
    pub dwell: f32,
    pub speed: f32,
    /// Paid for each box on the train when it leaves.
    pub fee: i64,
}

/// The reach stacker: drives like the tractor, lifts boxes off the yard.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StackerTuning {
    pub accel: f32,
    pub drag: f32,
    pub top: f32,
    pub slow: f32,
    pub reach: f32,
    pub mount_reach: f32,
}

/// The Neo-Panamax, once the basin is 15 m: longer, deeper, slower to answer.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NeoTuning {
    /// Every this many big-ship days the big ship is a Neo-Panamax.
    pub every: u32,
    /// The share of the day it is due, give or take a Panamax's jitter.
    pub first_at: f32,
    pub per_bay_min: u32,
    pub per_bay_max: u32,
    pub fee: i64,
    /// How readily it answers the helm and the tug, a Panamax's being 1.
    pub handling: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PanamaxTuning {
    pub every: u32,
    pub first_at: f32,
    pub jitter: f32,
    pub per_bay_min: u32,
    pub per_bay_max: u32,
    pub fee: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PilotTuning {
    pub accel: f32,
    pub drag: f32,
    pub side_drag: f32,
    pub top: f32,
    pub turn: f32,
    /// With the helm let go, how fast the heading eases back to straight.
    pub steady: f32,
    pub current: f32,
    pub slow: f32,
    pub reach: f32,
    pub bank_cost: i64,
    /// How fast the hull must come onto a bank, in pixels a second, for it
    /// to count as a touch: slower, it only leans on it.
    pub bank_ok: f32,
    pub mount_reach: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CustomsTuning {
    /// The share of a Panamax's boxes customs wants to see.
    pub share: f32,
    /// Seconds of holding Z beside a box to inspect it.
    pub hold: f32,
    /// Paid by the shipping line for each box cleared.
    pub fee: i64,
    /// How near its slot to stand to inspect it.
    pub reach: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReeferTuning {
    /// The share of a ship's boxes that come as reefers, once the yard has power.
    pub share: f32,
    /// Seconds a reefer may stand in the yard unplugged before its cargo spoils.
    pub grace: f32,
    /// Paid on top of the box when it is plugged in time; taken off if it spoils.
    pub bonus: i64,
    pub spoil_cost: i64,
    /// How near its slot the tech must stand to plug it in.
    pub reach: f32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TugTuning {
    pub accel: f32,
    pub drag: f32,
    pub top: f32,
    pub radius: f32,
    pub push: f32,
    pub turn: f32,
    pub ship_drag: f32,
    pub spin_drag: f32,
    pub wind: f32,
    pub fender_ok: f32,
    pub hit_cost: i64,
    /// How fast its lines warp a ship along the fenders to its berth.
    pub warp: f32,
    pub mount_reach: f32,
    pub home_reach: f32,
}

/// The numbers a person tunes while watching. `tuning.toml` is where they live.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub start: String,
    pub bg_color: Color,
    pub worker: WorkerTuning,
    pub boat: BoatTuning,
    pub lines: LineTuning,
    pub fuel: FuelTuning,
    pub pay: PayTuning,
    pub day: DayTuning,
    pub tide: TideTuning,
    pub stores: StoresTuning,
    pub mastery: MasteryTuning,
    pub crew: CrewTuning,
    pub build: BuildTuning,
    pub coaster: CoasterTuning,
    pub forklift: ForkliftTuning,
    pub feeder: FeederTuning,
    pub crane: CraneTuning,
    pub tractor: TractorTuning,
    pub panamax: PanamaxTuning,
    pub neo: NeoTuning,
    pub ulcv: UlcvTuning,
    pub harbor: HarborTuning,
    pub pilot: PilotTuning,
    pub tug: TugTuning,
    pub reefer: ReeferTuning,
    pub customs: CustomsTuning,
    pub east: EastTuning,
    pub gate: GateTuning,
    pub stacker: StackerTuning,
    pub rail: RailTuning,
    pub warehouse: WarehouseTuning,
    pub upgrade: UpgradeTuning,
    pub weather: WeatherTuning,
    pub storm: StormTuning,
    pub contract: ContractTuning,
    pub freight: FreightTuning,
    pub bunker: BunkerTuning,
    pub repair: RepairTuning,
    pub checks: ChecksTuning,
    pub fire: FireTuning,
    pub ferry: FerryTuning,
    pub market: MarketTuning,
    pub launch: LaunchTuning,
    pub shunt: ShuntTuning,
    pub dusk: DuskTuning,
    pub reputation: ReputationTuning,
}

impl Default for Tuning {
    /// The embedded `tuning.toml`. Panics if that file is not a complete tuning,
    /// which any test that makes a world would catch.
    fn default() -> Self {
        match parse_tuning(include_str!("../tuning.toml")) {
            Ok(tuning) => tuning,
            Err(error) => panic!("tuning.toml: {error}"),
        }
    }
}

/// A fact the game emits during a step. `line` is 0 for the bow, 1 the stern.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    BoatArriving { boat: u32 },
    BoatBerthed { boat: u32 },
    LineThrown { boat: u32, line: usize, at: Place },
    LineCaught { boat: u32, line: usize, at: Place },
    LineLanded { boat: u32, line: usize, at: Place },
    LinePickedUp { boat: u32, line: usize, at: Place },
    LineDropped { boat: u32, line: usize, at: Place },
    WrongBollard { boat: u32, line: usize, at: Place },
    Wrapped { boat: u32, line: usize, wraps: u32, at: Place },
    Slipped { boat: u32, line: usize, at: Place },
    LineFast { boat: u32, line: usize, at: Place },
    Moored { boat: u32 },
    NozzleTaken { at: Place },
    NozzleHung { at: Place },
    FuelStarted { boat: u32, at: Place },
    Spilled { boat: u32, at: Place },
    Fueled { boat: u32, litres: u32 },
    CastOff { boat: u32, line: usize, at: Place },
    BoatLeaving { boat: u32 },
    Paid { boat: u32, amount: i64 },
    BoatWaiting { boat: u32 },
    GaveUp { boat: u32 },
    LineTaut { boat: u32, line: usize, at: Place },
    LineEased { boat: u32, line: usize, at: Place },
    LineParted { boat: u32, line: usize },
    ItemTaken { item: Item, at: Place },
    ItemReturned { item: Item, at: Place },
    Delivered { boat: u32, item: Item, at: Place },
    WrongItem { boat: u32, item: Item, at: Place },
    MasteryUp { job: Job, level: u8 },
    DayStarted { day: u32 },
    /// The day broke foggy: a horn sounds out in the channel.
    Fog,
    /// The harbor master sent a ship in from the outer anchorage, `late` if
    /// past its window.
    ShipSent { ship: u32, late: bool },
    /// Ships were still at the outer anchorage when overtime ended.
    LeftAtAnchor { ships: u32 },
    /// A shipping line's contract taken, from tomorrow.
    ContractTaken,
    /// A contract broken by a late ship or one left at anchor.
    ContractLost { forfeit: i64 },
    /// A contract kept to its last day, and its bonus paid.
    ContractKept { bonus: i64 },
    /// A rail freight firm's haulage deal taken, from tomorrow.
    FreightTaken,
    /// A haulage deal broken by a day with too few boxes railed.
    FreightLost { forfeit: i64 },
    /// A haulage deal kept to its last day, and its bonus paid.
    FreightKept { bonus: i64 },
    /// The port's reputation went up or down to a new number of stars.
    Reputation { stars: u32, up: bool },
    DayEnded { day: u32, earned: i64 },
    Hired { job: Job },
    Fired { job: Job },
    WagesPaid { amount: i64 },
    BuildStarted { project: Project },
    BuildDone { project: Project },
    CoasterArriving { coaster: u32 },
    CoasterWaiting { coaster: u32 },
    CoasterBerthed { coaster: u32 },
    CoasterLeaving { coaster: u32 },
    LockFreed { coaster: u32, lock: usize, clean: bool, at: Place },
    LockMissed { coaster: u32, lock: usize, at: Place },
    PalletLanded { pallet: u32, at: Place },
    PalletLifted { pallet: u32, at: Place },
    PalletSet { pallet: u32, slot: usize, damaged: bool, at: Place },
    PalletCollected { pallet: u32 },
    Mounted { at: Place },
    Dismounted { at: Place },
    /// The barge's hose went on a ship's manifold.
    HoseOn { at: Place },
    /// A ship fuelled from the barge, and paid.
    Bunkered { ship: u32, pay: i64, clean: bool, at: Place },
    /// The barge touched a hull too hard.
    BargeBumped { cost: i64, at: Place },
    /// The barge filled again at its mooring.
    BargeFilled { at: Place },
    /// A quay crane broke down (M31), and was fixed.
    CraneBroke { east: bool },
    CraneFixed { east: bool, clean: bool },
    RepairStep { step: u8, at: Place },
    PartWasted { cost: i64, at: Place },
    /// A truck's pass checked at the gate house (M33): waved in or turned
    /// away, rightly or not; and a forged truck off with a box.
    PassChecked { truck: u32, waved: bool, right: bool, at: Place },
    BoxStolen { truck: u32, cost: i64 },
    /// A fire in a berth's yard (M34): started, put out, or the box lost;
    /// the extinguisher taken and put back.
    FireStarted { east: bool },
    FireOut { east: bool, clean: bool },
    BoxBurnt { east: bool, cost: i64 },
    ExtinguisherTaken { at: Place },
    ExtinguisherBack { at: Place },
    /// The car ferry (M36): one in sight, on the ramp, a car rolled onto the
    /// ramp, a driver in it, a car parked (tipped if `clean`), a parked car
    /// fetched, and the ferry gone, paid.
    FerryArriving { ferry: u32 },
    FerryDocked { ferry: u32 },
    CarRolled { car: u32 },
    CarTaken { car: u32, at: Place },
    CarParked { car: u32, clean: bool, pay: i64, at: Place },
    CarFetched { car: u32 },
    FerryLeaving { ferry: u32, paid: i64, quick: bool },
    /// The fish market (M37): a crate up from a boat's hold, sold at the
    /// counter, or put back.
    CrateTaken { boat: u32, at: Place },
    CrateSold { fresh: bool, pay: i64, at: Place },
    CrateBack { boat: u32, at: Place },
    /// A storm's squall is called, comes, and passes (M39).
    YachtComing { yacht: u32 },
    YachtMoored { yacht: u32 },
    OwnerWaiting { yacht: u32 },
    RiderAboard { yacht: u32 },
    RiderLanded { yacht: u32, quick: bool, pay: i64 },
    YachtLeft { yacht: u32 },
    StormCalled,
    StormBlowing,
    StormPassed,
    /// A line doubled up against the storm.
    LineDoubled { boat: u32, line: usize },
    /// A goal on the ladder met (M35), its bonus paid.
    GoalMet { goal: u32, reward: i64 },
    BoardOpened,
    BoardClosed,
    /// You went into the training shed (M42): the day waits.
    ShedOpened,
    /// You came out of the training shed.
    ShedClosed,
    /// A card of the shed turned: a course's, or back to the list.
    CardOpened,
    /// A course's practice began.
    CourseStarted { job: Job },
    /// A course passed: its job done once cleanly in practice.
    CoursePassed { job: Job, first: bool },
    /// Something was bought, hired or taken on the evening's board, after the
    /// day was saved: it is saved again.
    EveningChanged,
    /// A course's practice went wrong and can no longer pass.
    CourseFailed { job: Job },
    /// A ship waiting at anchor moved to the head of the queue.
    CalledIn { ship: u32 },
    FeederArriving { feeder: u32 },
    FeederBerthed { feeder: u32 },
    FeederLeaving { feeder: u32, paid: i64 },
    BoxPicked { container: u32, at: Place },
    BoxSet { container: u32, on_trailer: bool, damaged: bool, at: Place },
    BoxLoaded { container: u32, at: Place },
    BoxStacked { container: u32, row: usize, slot: usize, at: Place },
    BoxCollected { container: u32 },
    /// The tractor tried to set a box in the other row.
    WrongRow { row: usize, at: Place },
    /// The crane tried to pick a box with the spreader swinging.
    Swinging { at: Place },
    /// A Panamax is at the channel's mouth, waiting for a pilot.
    PanamaxArriving { ship: u32 },
    /// The ship's hull touched a bank of the channel or the basin.
    BankTouched { ship: u32, cost: i64, at: Place },
    /// The pilot stopped the ship off its berth, for the tug.
    ShipTurned { ship: u32, clean: bool },
    /// The ship came against the quay too fast.
    QuayHit { ship: u32, cost: i64, at: Place },
    /// A reefer in the yard was plugged in.
    ReeferPlugged { container: u32, at: Place },
    /// A reefer stood unplugged too long and its cargo spoiled.
    ReeferSpoiled { container: u32, cost: i64 },
    /// Customs cleared a box it had flagged.
    CustomsCleared { container: u32, at: Place },
    /// A ship came to the outer anchorage, to wait for a berth.
    ShipAnchored { ship: u32 },
    /// A truck came through the gate for a box.
    TruckArriving { truck: u32 },
    /// The reach stacker lifted a box from the yard.
    BoxLifted { container: u32, at: Place },
    /// The reach stacker set a box on a truck; `quick` if soon after it parked.
    TruckLoaded { truck: u32, container: u32, quick: bool, at: Place },
    /// A truck went out through the gate, empty if nobody loaded it in time.
    TruckLeft { truck: u32, empty: bool },
    /// A train came onto the siding for the boxes marked for rail.
    TrainArriving { train: u32 },
    /// The reach stacker set a box on a wagon.
    WagonLoaded { train: u32, container: u32, at: Place },
    /// A box went to the wrong way out: a rail box to a truck, or a road box
    /// to a wagon.
    WrongWay { container: u32, at: Place },
    /// A train left, paid for the boxes it carries.
    TrainLeft { train: u32, boxes: u32, paid: i64 },
    /// The shunting yard (M41): a goods train whistling in with a rake for
    /// a berth, the rake left on the lead, and the railway's crew taking one
    /// nobody touched.
    RakeComing { berth: u8 },
    RakeDropped { berth: u8, wagons: u32 },
    CrewSorting { berth: u8 },
    /// A cut set at a berth's mark as its train, by the engine or the crew.
    CutSet { berth: u8, wagons: u32, crew: bool, at: Place },
    PointsThrown { road: shunt::Road, at: Place },
    /// A wagon let go off the engine, coupled to it, buffering up gently
    /// to others, or meeting them too fast.
    WagonLet { wagon: u32, at: Place },
    Coupled { wagon: u32, at: Place },
    Buffered { wagon: u32, at: Place },
    RoughShunt { wagon: u32, cost: i64, at: Place },
    /// A wagon come to rest on a track: its right one, paid, or not.
    WagonSorted { wagon: u32, right: bool, pay: i64, at: Place },
    /// The yard engine's beat as it works.
    Chuff { at: Place },
    /// The yard engine taking on coal or water, every half second it is
    /// held there and once more as it fills.
    TakingOn { supply: shunt::Supply, full: bool, at: Place },
    /// Its fire or its water run low: it weakens.
    SteamLow { supply: shunt::Supply, at: Place },
    /// The forklift set a pallet inside the warehouse's door.
    PalletStored { pallet: u32, at: Place },
    /// The warehouse is full: the pallet stays on the forks.
    WarehouseFull { at: Place },
    /// A truck pulled up at the warehouse's dock.
    DockTruckArriving { truck: u32 },
    /// The warehouse's hands put a pallet on the dock truck.
    DockLoaded { truck: u32, at: Place },
    /// The dock truck left, paid for the pallets it took.
    DockTruckLeft { truck: u32, pallets: u32, paid: i64 },
}

/// What the game keeps between launches: the day to play next, the money and
/// the mastery earned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub day: u32,
    pub money: i64,
    pub mastery: Mastery,
    /// The hands hired, who turn out each morning.
    #[serde(default)]
    pub crew: Vec<Hand>,
    /// What is built and building.
    #[serde(default)]
    pub port: Port,
    /// The jobs whose course you have passed (M42). A save from before the
    /// training shed has none: it knows every job its port has.
    #[serde(default)]
    pub trained: Option<Vec<Job>>,
    /// The night before `day` has passed: what was building is a morning
    /// nearer, and the day's offers are made. Saves up to v0.13 were written
    /// before it had, and `load` passes it for them.
    #[serde(default)]
    pub risen: bool,
    /// The RNG and the ids as the day begins, so a game continued has the
    /// morning a game played on has, the same boats due. An older save has
    /// none: its boats are drawn anew.
    #[serde(default)]
    pub rng: Option<Rng>,
    #[serde(default)]
    pub ids: Ids,
}

impl Kept {
    /// The night before `day` passes: the projects building come a morning
    /// nearer, those due open, and new offers are made.
    fn rise(&mut self, tuning: &Tuning, events: &mut Vec<Event>) {
        self.port.morning(events);
        if self.port.east_open() {
            self.port.contracts.morning(self.day, tuning);
        }
        if self.port.rail() {
            self.port.haulage.morning(self.day, tuning);
        }
        self.risen = true;
    }
}

/// Who acts: you, or a hire by index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Who {
    You,
    Hire(usize),
}

/// A short message over the pier, for `left` more steps.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Toast {
    pub text: String,
    pub left: u32,
}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    pub ids: Ids,
    /// Steps since the start.
    pub frame: u64,
    pub day: Day,
    pub worker: Worker,
    /// Every boat in sight: waiting at anchor, at the berth, coming or going.
    pub boats: Vec<Boat>,
    pub ledger: Ledger,
    pub mastery: Mastery,
    /// The hands hired, and those at work today.
    pub crew: Vec<Hand>,
    pub hires: Vec<Hire>,
    /// What is built, and the small quay's day.
    pub port: Port,
    pub quay: Quay,
    /// The container berth's day.
    #[serde(default)]
    pub terminal: Terminal,
    /// The east berth's day, in its own coordinates: those of the box berth,
    /// `layout::east::DX` to the west.
    #[serde(default)]
    pub east: Terminal,
    /// The ships at the outer anchorage, once the east berth is open.
    #[serde(default)]
    pub harbor: Harbor,
    pub toast: Option<Toast>,
    /// The port board, while it is open.
    #[serde(default)]
    pub board: Option<Board>,
    /// The bunker barge (M30).
    #[serde(default)]
    pub barge: bunker::Barge,
    /// The car ferry and its cars (M36).
    #[serde(default)]
    pub ferries: ferry::Ferries,
    /// The yachts and the launch (M40).
    #[serde(default)]
    pub moorings: launch::Moorings,
    /// The shunting yard (M41).
    #[serde(default)]
    pub yard: shunt::Yard,
    /// What you have learned at the training shed, and the shed while it is
    /// open (M42).
    #[serde(default)]
    pub training: Training,
    /// What the port was as this day began, with the first clean work of each
    /// course passed since: what a save made during the day keeps.
    #[serde(default)]
    pub dawn: Option<Kept>,
    /// The input of the last step, for `newly_pressed`.
    pub prev_input: Input,
}

impl World {
    /// The morning of day `number`: an empty pier, its boats due.
    pub fn morning(seed: u64, tuning: Tuning, number: u32) -> World {
        let mut rng = Rng::new(seed);
        let day = Day::new(number, &mut rng, 1.0, &tuning);
        World {
            rng,
            ids: Ids::default(),
            frame: 0,
            day,
            worker: Worker::at(layout::WORKER_START),
            boats: Vec::new(),
            ledger: Ledger::default(),
            mastery: Mastery::default(),
            crew: Vec::new(),
            hires: Vec::new(),
            port: Port::default(),
            quay: Quay::for_day(number, &Port::default(), &tuning),
            terminal: Terminal::default(),
            east: Terminal::default(),
            harbor: Harbor::default(),
            toast: None,
            board: None,
            barge: bunker::Barge::default(),
            ferries: ferry::Ferries::default(),
            moorings: launch::Moorings::default(),
            yard: shunt::Yard::default(),
            training: Training::default(),
            dawn: None,
            prev_input: Input::NONE,
            tuning,
        }
    }

    /// The world as the first day starts.
    pub fn empty(seed: u64, tuning: Tuning) -> World {
        World::morning(seed, tuning, 1)
    }

    /// The index of the boat at the berth, if any.
    pub fn berth(&self) -> Option<usize> {
        boat::at_berth(&self.boats)
    }

    /// The boat at the berth, if any.
    pub fn boat(&self) -> Option<&Boat> {
        self.berth().map(|i| &self.boats[i])
    }

    /// The tide now, -1 to 1.
    /// Where the day stands with its storm, if it has one (M39).
    pub fn gale(&self) -> Gale {
        storm::gale(self.terminal.weather, self.day.number, self.day.clock, &self.tuning)
    }

    pub fn tide(&self) -> f32 {
        self.day.tide(&self.tuning)
    }

    /// The port as it stands, kept: on this day while it is worked, and once
    /// it is over on the next, as its morning will be.
    pub fn kept(&self) -> Kept {
        match self.day.stage {
            Stage::Working => self.kept_on(self.day.number),
            Stage::Summary { .. } => {
                let mut kept = self.kept_on(self.day.number + 1);
                kept.rise(&self.tuning, &mut Vec::new());
                kept
            }
        }
    }

    fn kept_on(&self, day: u32) -> Kept {
        Kept {
            day,
            money: self.ledger.money,
            mastery: self.mastery.clone(),
            crew: self.crew.clone(),
            port: self.port.clone(),
            trained: Some(self.training.passed.clone()),
            risen: true,
            rng: Some(self.rng.clone()),
            ids: self.ids.clone(),
        }
    }

    /// What a save keeps now. The day's work is saved only once the day is
    /// over; until then a save is this morning as it began, with the courses
    /// passed since.
    pub fn saved(&self) -> Kept {
        match (&self.day.stage, &self.dawn) {
            (Stage::Working, Some(dawn)) => {
                Kept { trained: Some(self.training.passed.clone()), ..dawn.clone() }
            }
            _ => self.kept(),
        }
    }

    /// Where workers may stand: the pier, and the small quay once it is open.
    pub fn walk(&self) -> Rect {
        let walk = self.walk_quay();
        if self.port.rail() {
            Rect::new(walk.x, walk.y, walk.w, layout::gate::RAIL_DRIVE_BOTTOM - walk.y)
        } else if self.port.gate() {
            Rect::new(walk.x, walk.y, walk.w, layout::gate::WALK_BOTTOM - walk.y)
        } else {
            walk
        }
    }

    fn walk_quay(&self) -> Rect {
        if self.port.east_open() {
            layout::east::WALK
        } else if self.port.terminal_open() {
            layout::TERMINAL_WALK
        } else if self.port.quay_open() {
            layout::QUAY_WALK
        } else {
            layout::WALK
        }
    }

    /// How far the port runs to the right now.
    pub fn width(&self) -> f32 {
        if self.port.east_open() {
            layout::east::WIDTH
        } else if self.port.panamax() {
            layout::deep::CHANNEL_W
        } else if self.port.terminal_open() {
            layout::TERMINAL_W
        } else if self.port.quay_open() {
            layout::PORT_W
        } else {
            layout::SCREEN_W
        }
    }

    /// The world's x at the canvas's left edge: the view follows you along the
    /// quay once it is open.
    pub fn camera_x(&self) -> f32 {
        (self.focus().x - layout::SCREEN_W / 2.0).clamp(layout::WEST, self.width() - layout::SCREEN_W)
    }

    /// Steps past closing that work goes on: longer under floodlights.
    pub fn overtime(&self) -> u32 {
        let secs = if self.port.floodlights() { self.tuning.dusk.lit_overtime } else { self.tuning.day.overtime };
        seconds(secs)
    }

    /// Where you are, or what you drive, in world coordinates: what the view
    /// follows, and what you can see in fog.
    pub fn focus(&self) -> Vec2 {
        match self.worker.hands {
            // On the yard engine, the view looks ahead to the string's front
            // and the points.
            Hands::Shunter => vec2(self.yard.engine.x + self.yard.look, self.worker.pos.y),
            _ => self.spot(&self.worker),
        }
    }

    /// Where `worker` works in world coordinates: the crane's trolley, the
    /// ship they pilot, or where they stand or drive. Their work's sounds are
    /// heard from here.
    pub fn spot(&self, worker: &Worker) -> Vec2 {
        let (t, dx) = self.berth_of(worker);
        match worker.hands {
            Hands::Crane => vec2(t.crane.x + dx, t.crane.trolley),
            Hands::Pilot => deep::underway(t).map_or(worker.pos, |ship| ship.pos + vec2(dx, 0.0)),
            // On a tug, a stacker, a tractor or the yard engine you move
            // with it.
            _ => worker.pos,
        }
    }

    /// Where each seat hears from: the middle of the view.
    pub fn ear(&self) -> Vec2 {
        // In a practice you hear its world, not the port's (M42).
        if let Some(p) = training::practice(self) {
            return p.ear();
        }
        vec2(self.camera_x() + layout::SCREEN_W / 2.0, self.camera_y() + layout::SCREEN_H / 2.0)
    }

    /// How far down the view is scrolled: it follows you down the yard
    /// (M32), and once the gate is built on down to the bays and the road.
    pub fn camera_y(&self) -> f32 {
        let (t, _) = self.berth_of(&self.worker);
        let y = match self.worker.hands {
            Hands::Crane | Hands::Pilot | Hands::Tug | Hands::Barge | Hands::Launch => return 0.0,
            // On the yard engine, the whole yard down to the holding track.
            Hands::Shunter => return (self.bottom() - layout::SCREEN_H).max(0.0),
            Hands::Stacker => t.stackers[usize::from(self.worker.unit)].pos.y,
            Hands::Tractor => t.tractor.pos.y,
            _ => self.worker.pos.y,
        };
        (y - 130.0).clamp(0.0, self.bottom() - layout::SCREEN_H)
    }

    /// How far down the port runs: to the road and bays with the gate, the
    /// sidings with the railhead, and the yard's holding track with the yard.
    pub fn bottom(&self) -> f32 {
        if self.port.yard() {
            layout::shunt::YARD_BOTTOM
        } else if self.port.rail() {
            layout::gate::RAIL_BOTTOM
        } else if self.port.gate() {
            layout::gate::LAND_BOTTOM
        } else {
            layout::LAND_H
        }
    }

    /// The berth whose crane, tractor, ship or tug `worker` is on, and how
    /// far east of the box berth its coordinates lie.
    pub fn berth_of(&self, worker: &Worker) -> (&Terminal, f32) {
        if worker.east { (&self.east, layout::east::DX) } else { (&self.terminal, 0.0) }
    }

    /// The world as seen from the east berth: its day in place of the box
    /// berth's, everyone moved `DX` west, and who is on which berth's
    /// machines swapped, so the box berth's code and drawing work it.
    pub fn east_view(&self) -> World {
        let mut view = self.clone();
        std::mem::swap(&mut view.terminal, &mut view.east);
        view.terminal.outer = false;
        view.terminal.beside.clear();
        let mut all: Vec<&mut Worker> = vec![&mut view.worker];
        all.extend(view.hires.iter_mut().map(|hire| &mut hire.worker));
        for w in all {
            w.pos.x -= layout::east::DX;
            w.east = !w.east;
        }
        view
    }

    /// Everyone on the pier: you first, then the hires in order.
    pub fn workers(&self) -> Vec<&Worker> {
        let mut all = vec![&self.worker];
        all.extend(self.hires.iter().map(|hire| &hire.worker));
        all
    }

    /// Everyone on the pier with the jobs they do, and whether it is you.
    pub fn crews(&self) -> Vec<(&Worker, &[Job], bool)> {
        let mut all: Vec<(&Worker, &[Job], bool)> = vec![(&self.worker, &self.training.passed, true)];
        all.extend(self.hires.iter().map(|hire| (&hire.worker, std::slice::from_ref(&hire.hand.job), false)));
        all
    }

    /// Who holds the nozzle, if anyone.
    pub fn nozzle_holder(&self) -> Option<&Worker> {
        self.workers().into_iter().find(|w| w.hands == Hands::Nozzle)
    }

    /// What holds at either berth: one box on each spreader, trailer, mark
    /// and slot, and one ship at the berth.
    fn berth_invariants(t: &Terminal) -> Result<(), String> {
        for spot in [terminal::Spot::Spreader, terminal::Spot::Trailer] {
            let n = t.boxes.iter().filter(|b| b.spot == spot).count();
            if n > 1 {
                return Err(format!("{n} boxes on the one {spot:?}"));
            }
        }
        let mut loaded = vec![0; t.stackers.len()];
        for b in &t.boxes {
            if let terminal::Spot::Stacker { unit } = b.spot {
                match loaded.get_mut(usize::from(unit)) {
                    Some(n) if *n == 0 => *n = 1,
                    Some(_) => return Err(format!("two boxes on reach stacker {}", unit + 1)),
                    None => return Err(format!("a box is on reach stacker {}, which is not there", unit + 1)),
                }
            }
        }
        for g in 0..layout::terminal::GROUND.len() {
            let n = t.boxes.iter().filter(|b| b.spot == terminal::Spot::Ground { spot: g }).count();
            if n > 1 {
                return Err(format!("{n} boxes on ground spot {g}"));
            }
        }
        for row in 0..2 {
            for s in 0..layout::terminal::SLOTS {
                let n = t
                    .boxes
                    .iter()
                    .filter(|b| matches!(b.spot, terminal::Spot::Yard { row: r, slot: k, .. } if r == row && k == s))
                    .count();
                if n > 1 {
                    return Err(format!("{n} boxes in yard row {row} slot {s}"));
                }
            }
        }
        if t.feeders.len() > 1 {
            return Err(format!("{} feeders at the one container berth", t.feeders.len()));
        }
        Ok(())
    }

    /// Hires the hand on offer for `job` today, or lets the one hired go.
    pub fn toggle_hire(&mut self, job: Job, events: &mut Vec<Event>) {
        self.toggle_hand(job, false, events);
    }

    /// Sends the one hand of `job` to the other berth, from tomorrow: only a
    /// crane driver or trucker, and only where that berth has none.
    pub fn move_hand(&mut self, job: Job) {
        if !self.port.east_open() || !crew::east_jobs(&self.port).contains(&job) {
            return;
        }
        let hands: Vec<usize> = (0..self.crew.len()).filter(|&k| self.crew[k].job == job).collect();
        if let [k] = hands[..] {
            self.crew[k].east = !self.crew[k].east;
            self.crew.sort_by_key(|hand| (hand.job.index(), hand.east));
        }
    }

    /// The same, for the box berth's job or, with `east`, the east berth's.
    pub fn toggle_hand(&mut self, job: Job, east: bool, events: &mut Vec<Event>) {
        self.toggle_post(job, east, 0, events);
    }

    /// The same, for the driver of machine `unit` of a job that has more than
    /// one, the first 0.
    pub fn toggle_post(&mut self, job: Job, east: bool, unit: u8, events: &mut Vec<Event>) {
        if east && (!crew::east_jobs(&self.port).contains(&job) || !self.port.east_open()) {
            return;
        }
        if unit >= crew::units(&self.port, job, east) {
            return;
        }
        if let Some(k) = self.crew.iter().position(|hand| hand.job == job && hand.east == east && hand.unit == unit) {
            self.crew.remove(k);
            events.push(Event::Fired { job });
        } else if crew::can_hire(self.mastery.level(job, &self.tuning)) {
            self.crew.push(crew::on_offer(job, east, unit, self.day.number, &self.tuning));
            self.crew.sort_by_key(|hand| (hand.job.index(), hand.east, hand.unit));
            events.push(Event::Hired { job });
        }
    }

    /// A step of the working day.
    fn work(&mut self, input: &Input, newly: Input, events: &mut Vec<Event>) {
        let closing = self.day.closing(&self.tuning);
        let overtime = self.day.clock >= Day::length(&self.tuning) + self.overtime();
        let was = self.gale();
        self.day.clock += 1;
        let gale = self.gale();
        if gale != was {
            events.push(match gale {
                Gale::Coming => Event::StormCalled,
                Gale::Blowing => Event::StormBlowing,
                Gale::Calm => Event::StormPassed,
            });
        }
        for _ in 0..day::due(&mut self.day) {
            boat::arrive(&mut self.boats, &mut self.ids, &mut self.rng, &self.tuning, events);
            if let Some(b) = self.boats.last_mut() {
                if self.port.market() {
                    b.catch = market::catch_for(b.id, &self.tuning);
                }
                // In a storm a boat waits at anchor for it to pass.
                if gale == Gale::Blowing && b.phase == boat::Phase::Arriving {
                    b.phase = boat::Phase::Waiting;
                }
            }
        }
        if self.port.moorings() || !self.moorings.idle() {
            launch::step(
                &mut self.moorings,
                self.day.clock,
                closing,
                overtime,
                gale != Gale::Blowing,
                &mut self.ids,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
        }
        let first = events.len();
        if self.port.coasters() || !self.quay.coasters.is_empty() {
            quay::step(
                &mut self.quay,
                &mut self.day,
                &mut self.ids,
                &mut self.ledger,
                self.frame,
                closing,
                overtime,
                self.terminal.weather,
                &self.tuning,
                events,
            );
            // A pallet lands on the apron, and goes onto the dock truck.
            sounds::place_by(&mut events[first..], |e| match e {
                Event::DockLoaded { .. } => Some(vec2(layout::warehouse::DOCK_X, layout::warehouse::DOOR.y)),
                _ => Some(layout::APRON),
            });
        }
        let sent_from = events.len();
        let at_anchor: Vec<u32> = self.harbor.anchored.iter().map(|s| s.id).collect();
        if self.port.east_open() || !self.harbor.done() {
            harbor::step(
                &mut self.harbor,
                &mut self.terminal,
                &mut self.east,
                self.day.clock,
                &mut self.ids,
                &mut self.day.stats,
                overtime,
                &self.tuning,
                events,
            );
            self.keep_contract(sent_from, &at_anchor, events);
        }
        if self.port.bunkers() {
            bunker::tend(&self.barge, &mut self.terminal, &mut self.east, &self.tuning);
        }
        let length = Day::length(&self.tuning);
        if self.port.ferries() || !self.ferries.idle() || !self.ferries.cars.is_empty() {
            ferry::step(
                &mut self.ferries,
                self.day.number,
                self.day.clock,
                length,
                closing || !self.port.ferries(),
                overtime,
                &mut self.ids,
                &mut self.ledger,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
        }
        if self.port.terminal_open() {
            let at = repair::breaks_at(self.day.number, false, length, &self.tuning);
            repair::wear(&mut self.terminal, at, self.day.clock, self.frame, false, events);
            let at = fire::starts_at(self.day.number, false, length, &self.tuning);
            let (ledger, stats) = (&mut self.ledger, &mut self.day.stats);
            fire::burn(&mut self.terminal, at, self.day.clock, false, ledger, stats, &self.tuning, events);
        }
        if self.port.east_open() {
            let at = repair::breaks_at(self.day.number, true, length, &self.tuning);
            repair::wear(&mut self.east, at, self.day.clock, self.frame, true, events);
            let at = fire::starts_at(self.day.number, true, length, &self.tuning);
            let (ledger, stats) = (&mut self.ledger, &mut self.day.stats);
            fire::burn(&mut self.east, at, self.day.clock, true, ledger, stats, &self.tuning, events);
        }
        let from = events.len();
        if self.port.east_open() || !self.east.feeders.is_empty() || !self.east.boxes.is_empty() {
            terminal::step(
                &mut self.east,
                self.day.clock,
                &mut self.ids,
                &mut self.ledger,
                &mut self.mastery,
                &mut self.day.stats,
                overtime,
                &self.tuning,
                events,
            );
            Self::place_at_berth(&self.east, layout::east::DX, &mut events[from..]);
        }
        let from = events.len();
        if self.port.feeders() || !self.terminal.feeders.is_empty() || !self.terminal.boxes.is_empty() {
            terminal::step(
                &mut self.terminal,
                self.day.clock,
                &mut self.ids,
                &mut self.ledger,
                &mut self.mastery,
                &mut self.day.stats,
                overtime,
                &self.tuning,
                events,
            );
            Self::place_at_berth(&self.terminal, 0.0, &mut events[from..]);
        }
        if self.port.yard() || !self.yard.idle() {
            let from = events.len();
            let ts = [&mut self.terminal, &mut self.east];
            let (day, clock) = (self.day.number, self.day.clock);
            shunt::step(&mut self.yard, ts, day, clock, closing, &mut self.ids, &self.tuning, events);
            self.place_in_yard(&mut events[from..]);
        }
        boat::step(
            &mut self.boats,
            &mut self.ledger,
            &mut self.mastery,
            &mut self.day.stats,
            self.frame,
            closing,
            overtime,
            gale == Gale::Blowing,
            &self.tuning,
            events,
        );

        let tide = self.tide();
        let berth = self.berth();
        if let Some(i) = berth {
            let from = events.len();
            mooring::fly(&mut self.boats[i], events);
            mooring::strain(&mut self.boats[i], tide, gale, &self.tuning, events);
            // A taut line calls you from anywhere, unless a hand is on the
            // lines to ease it.
            let eased = self.hires.iter().any(|hire| hire.hand.job == Job::Lines);
            let at = self.boats[i].pos;
            sounds::place_by(&mut events[from..], |e| (eased || !matches!(e, Event::LineTaut { .. })).then_some(at));
        }

        // Each hire's input is what a good hand at their job would do, now
        // and then late by their care.
        let wanted: Vec<Input> = self
            .hires
            .iter()
            .enumerate()
            .map(|(k, hire)| {
                let at = autopilot::berths(&hire.hand);
                let (wait, _) = idle::wait_at(&hire.hand, k, self.frame, self.walk());
                autopilot::drive_waiting(self, &hire.worker, hire.prev_a, &[hire.hand.job], crew::place(&hire.hand), wait, at)
            })
            .collect();
        let mut hire_inputs = Vec::with_capacity(wanted.len());
        for (k, want) in wanted.into_iter().enumerate() {
            let was = self.hires[k].prev_a;
            let input = crew::fumble(&mut self.hires[k], want, &self.tuning);
            let newly = Input { a: input.a && !was, b: input.b, ..Input::NONE };
            hire_inputs.push((input, newly));
        }

        // Each worker's work is heard from where they are.
        let mut holding = None;
        let from = events.len();
        self.act(Who::You, input, newly, tide, events, &mut holding);
        sounds::place(&mut events[from..], self.spot(&self.worker));
        for (k, (input, newly)) in hire_inputs.iter().enumerate() {
            let from = events.len();
            self.act(Who::Hire(k), input, *newly, tide, events, &mut holding);
            sounds::place(&mut events[from..], self.spot(&self.hires[k].worker));
        }
        // On foot, nobody is on a machine of either berth.
        for worker in std::iter::once(&mut self.worker).chain(self.hires.iter_mut().map(|h| &mut h.worker)) {
            if !matches!(worker.hands, Hands::Crane | Hands::Tractor | Hands::Tug | Hands::Pilot | Hands::Stacker) {
                worker.east = false;
            }
        }
        if self.port.yard() || !self.yard.idle() {
            let driven = self.workers().iter().any(|w| w.hands == Hands::Shunter);
            let ts = [&mut self.terminal, &mut self.east];
            let (ledger, mastery, stats) = (&mut self.ledger, &mut self.mastery, &mut self.day.stats);
            let from = events.len();
            shunt::roll(&mut self.yard, ts, driven, self.day.clock, &mut self.ids, ledger, mastery, stats, &self.tuning, events);
            self.place_in_yard(&mut events[from..]);
            // Whoever drives the engine rides on it.
            let at = self.yard.engine.pos();
            for worker in std::iter::once(&mut self.worker).chain(self.hires.iter_mut().map(|h| &mut h.worker)) {
                if worker.hands == Hands::Shunter {
                    worker.pos = at;
                }
            }
        }
        if let Some(i) = berth {
            let from = events.len();
            let holder = self.nozzle_holder().cloned();
            let at = holder.as_ref().map_or(self.boats[i].pos, |worker| self.spot(worker));
            match holder {
                Some(worker) => fuel::pump(&worker, &mut self.boats[i], holding.unwrap_or(false), &self.tuning, events),
                None => fuel::pump(&self.worker, &mut self.boats[i], false, &self.tuning, events),
            }
            sounds::place(&mut events[from..], at);
        }

        for event in &events[first..] {
            if let Event::MasteryUp { job, level } = event {
                self.day.stats.mastered.push((*job, *level));
            }
        }
        let east_done = self.east.feeders.is_empty() && (self.east.idle() || overtime);
        let terminal_done =
            self.terminal.feeders.is_empty() && (self.terminal.idle() || overtime) && east_done && self.harbor.done();
        if closing && self.boats.is_empty() && self.quay.coasters.is_empty() && terminal_done && self.ferries.idle() && self.moorings.idle() {
            self.end_day(events);
        }
    }

    /// Places what a berth's own step made: a ship touching a bank or the
    /// quay where the ship is, the rest at the crane. `dx` is how far east of
    /// the box berth its coordinates lie.
    fn place_at_berth(t: &Terminal, dx: f32, events: &mut [Event]) {
        let crane = vec2(t.crane.x + dx, t.crane.trolley);
        sounds::place_by(events, |e| {
            let ship = match *e {
                Event::BankTouched { ship, .. } | Event::QuayHit { ship, .. } => t.feeders.iter().find(|f| f.id == ship),
                _ => None,
            };
            Some(ship.map_or(crane, |f| f.pos + vec2(dx, 0.0)))
        });
    }

    /// Places what the shunting yard made: at the wagon it is about, or the
    /// yard engine.
    fn place_in_yard(&self, events: &mut [Event]) {
        let yard = &self.yard;
        sounds::place_by(events, |e| {
            let wagon = match *e {
                Event::Coupled { wagon, .. }
                | Event::Buffered { wagon, .. }
                | Event::RoughShunt { wagon, .. }
                | Event::WagonSorted { wagon, .. }
                | Event::WagonLet { wagon, .. } => yard.wagons.iter().find(|w| w.id == wagon),
                _ => None,
            };
            Some(wagon.map_or(yard.engine.pos(), |w| w.pos()))
        });
    }

    /// One worker's step: their walk, then their presses for each job in turn.
    /// Records the `a` of whoever holds the nozzle in `holding`, for the pump.
    fn act(
        &mut self,
        who: Who,
        input: &Input,
        newly: Input,
        tide: f32,
        events: &mut Vec<Event>,
        holding: &mut Option<bool>,
    ) {
        let berth = self.berth();
        let nozzle_free = self.nozzle_holder().is_none();
        let forklift_taken =
            [false, true].map(|second| self.workers().iter().any(|w| w.hands == Hands::Forklift && w.unit == u8::from(second)));
        // Each berth has its own crane, tractor and tug; one pilot boards
        // whichever ship waits.
        let on = |hands: Hands, east: bool| self.workers().iter().any(|w| w.hands == hands && w.east == east);
        let crane_taken = on(Hands::Crane, false);
        let tractor_taken = on(Hands::Tractor, false);
        let tug_taken = on(Hands::Tug, false);
        let east_taken = (on(Hands::Crane, true), on(Hands::Tractor, true), on(Hands::Tug, true));
        // Which of each berth's reach stackers have a driver.
        let stackers_on = |east: bool| -> Vec<u8> {
            self.workers().iter().filter(|w| w.hands == Hands::Stacker && w.east == east).map(|w| w.unit).collect()
        };
        let stacker_taken = (stackers_on(false), stackers_on(true));
        let clock = self.day.clock;
        let pilot_taken = self.workers().iter().any(|w| w.hands == Hands::Pilot);
        let east_open = self.port.east_open();
        let barge_taken = self.workers().iter().any(|w| w.hands == Hands::Barge);
        let track_ends = shunt::ends([&self.terminal, &self.east]);
        let launch_taken = self.workers().iter().any(|w| w.hands == Hands::Launch);
        let shunter_taken = self.workers().iter().any(|w| w.hands == Hands::Shunter);
        let width = self.width();
        let walk = self.walk();
        let gale = self.gale();
        // You work only the jobs you have learned at the training shed
        // (M42); a hire knows their own.
        let known: [bool; mastery::JOBS] = std::array::from_fn(|k| who != Who::You || self.training.knows(Job::ALL[k]));
        let can = |job: Job| known[job.index()];
        let worker = match who {
            Who::You => &mut self.worker,
            Who::Hire(k) => &mut self.hires[k].worker,
        };
        if worker.hands != Hands::Empty {
            worker.stood = 0;
        }
        if let Hands::Car { .. } = worker.hands {
            ferry::drive(
                worker,
                &mut self.ferries,
                input,
                newly.a,
                layout::WALK,
                &mut self.ledger,
                &mut self.mastery,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
            return;
        }
        if worker.hands == Hands::Shunter {
            shunt::drive(worker, &mut self.yard, east_open, &track_ends, input, newly, walk, &self.tuning, events);
            return;
        }
        if worker.hands == Hands::Launch {
            launch::drive(
                worker,
                &mut self.moorings,
                input,
                newly,
                clock,
                &mut self.rng,
                &mut self.ledger,
                &mut self.mastery,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
            return;
        }
        if worker.hands == Hands::Barge {
            bunker::drive(
                worker,
                &mut self.barge,
                &mut self.terminal,
                &mut self.east,
                width,
                input,
                newly,
                &mut self.ledger,
                &mut self.mastery,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
            return;
        }
        if worker.hands == Hands::Forklift {
            forklift::drive(
                worker,
                &mut self.quay,
                input,
                newly,
                &mut self.ledger,
                &mut self.mastery,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
            return;
        }
        if matches!(worker.hands, Hands::Crane | Hands::Tractor | Hands::Pilot | Hands::Tug | Hands::Stacker) {
            // The east berth's machines work in its own coordinates.
            let (t, dx) = if worker.east { (&mut self.east, layout::east::DX) } else { (&mut self.terminal, 0.0) };
            worker.pos.x -= dx;
            match worker.hands {
                Hands::Crane => terminal::drive(
                    worker,
                    t,
                    &mut self.ids,
                    input,
                    newly,
                    &mut self.mastery,
                    &mut self.day.stats,
                    &self.tuning,
                    events,
                ),
                Hands::Tractor => terminal::tow(
                    worker,
                    t,
                    input,
                    newly,
                    &mut self.ledger,
                    &mut self.mastery,
                    &mut self.day.stats,
                    &self.tuning,
                    events,
                ),
                Hands::Stacker => gate::drive(
                    worker,
                    t,
                    input,
                    newly,
                    clock,
                    &mut self.ledger,
                    &mut self.mastery,
                    &mut self.day.stats,
                    &self.tuning,
                    events,
                ),
                Hands::Pilot => deep::steer(worker, t, input, newly, &self.tuning, events),
                _ => deep::tow(worker, t, input, newly, &self.tuning, events),
            }
            worker.pos.x += dx;
            return;
        }
        worker::step(worker, berth.map(|i| &self.boats[i]), input, walk, &self.tuning);
        let mut used = false;
        // The pier's own jobs, once learned; what is already in hand can
        // always be finished or put down.
        let lines_ok = can(Job::Lines) || matches!(worker.hands, Hands::Line { .. });
        let stores_ok = can(Job::Stores) || matches!(worker.hands, Hands::Item { .. });
        let fuel_ok = can(Job::Fuel) || worker.hands == Hands::Nozzle;
        if let Some(i) = berth
            && lines_ok
        {
            used = mooring::press(
                worker,
                &mut self.boats[i],
                newly.a,
                newly.b,
                self.frame,
                tide,
                self.terminal.weather,
                gale,
                &mut self.rng,
                &self.tuning,
                events,
            );
        }
        if !used && stores_ok {
            let boat = berth.map(|i| &mut self.boats[i]);
            used = stores::press(worker, boat, newly.a, newly.b, events);
        }
        if !used && ((self.port.market() && can(Job::Fish)) || matches!(worker.hands, Hands::Crate { .. })) {
            let boat = berth.map(|i| &mut self.boats[i]);
            let (ledger, mastery, stats) = (&mut self.ledger, &mut self.mastery, &mut self.day.stats);
            used = market::press(worker, boat, newly.a, newly.b, self.day.clock, ledger, mastery, stats, &self.tuning, events);
        }
        if !used && fuel_ok && (nozzle_free || worker.hands == Hands::Nozzle) {
            used = fuel::press(worker, newly.a, newly.b, events);
        }
        if !used && self.port.quay_open() {
            if can(Job::Lashing) {
                used = quay::lash(worker, &mut self.quay, newly.a, self.frame, self.terminal.weather, &mut self.mastery, &self.tuning, events);
            }
            if !used {
                let taken = forklift_taken.map(|taken| taken || !can(Job::Forklift));
                used = forklift::mount(worker, &self.quay, taken, newly.a, &self.tuning, events);
            }
            if !used && self.port.bunkers() {
                used = bunker::mount(worker, &self.barge, barge_taken || !can(Job::Bunker), newly.a, &self.tuning, events);
            }
        }
        if !used && self.port.moorings() {
            used = launch::board(worker, &self.moorings, launch_taken || !can(Job::Launch), newly.a, &self.tuning, events);
        }
        if !used && self.port.yard() {
            used = shunt::mount(worker, &mut self.yard, shunter_taken || !can(Job::Shunter), newly.a, &self.tuning, events);
        }
        if !used && !self.ferries.cars.is_empty() && can(Job::Ferry) {
            used = ferry::board(worker, &mut self.ferries, newly.a, &self.tuning, events);
        }
        if !used && self.terminal.reefers && can(Job::Reefer) {
            used = terminal::plug(
                worker,
                &mut self.terminal,
                newly.a,
                &mut self.ledger,
                &mut self.mastery,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
        }
        if !used && self.port.terminal_open() && can(Job::Fire) {
            used = fire::act(
                worker,
                &mut self.terminal,
                input.a,
                newly.a,
                newly.b,
                false,
                &mut self.mastery,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
        }
        if !used && self.port.panamax() && can(Job::Customs) {
            used = terminal::inspect(
                worker,
                &mut self.terminal,
                input.a,
                &mut self.ledger,
                &mut self.mastery,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
        }
        if !used && self.terminal.crane.fault.is_some() && can(Job::Fitter) {
            used = repair::press(
                worker,
                &mut self.terminal,
                newly.a,
                self.frame,
                false,
                &mut self.ledger,
                &mut self.mastery,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
        }
        if !used && self.port.terminal_open() {
            used = terminal::mount(worker, &self.terminal, crane_taken || !can(Job::Crane), tractor_taken || !can(Job::Tractor), newly.a, &self.tuning, events);
            worker.east = false;
        }
        if !used && self.terminal.checks && can(Job::Clerk) {
            used = checks::press(
                worker,
                &mut self.terminal,
                newly.a,
                newly.b,
                &mut self.ledger,
                &mut self.mastery,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
        }
        if !used && self.terminal.gate {
            used = can(Job::Stacker) && gate::mount(worker, &self.terminal, &stacker_taken.0, newly.a, &self.tuning, events);
            worker.east = false;
        }
        if !used && self.port.panamax() {
            used = deep::mount(worker, &self.terminal, pilot_taken || !can(Job::Pilot), tug_taken || !can(Job::Tug), newly.a, &self.tuning, events);
            worker.east = false;
        }
        if !used && east_open {
            // The east berth's yard and machines, in its own coordinates.
            let t = &mut self.east;
            worker.pos.x -= layout::east::DX;
            used = can(Job::Fire)
                && fire::act(
                worker,
                t,
                input.a,
                newly.a,
                newly.b,
                true,
                &mut self.mastery,
                &mut self.day.stats,
                &self.tuning,
                events,
            );
            if !used && t.reefers && can(Job::Reefer) {
                used = terminal::plug(
                    worker,
                    t,
                    newly.a,
                    &mut self.ledger,
                    &mut self.mastery,
                    &mut self.day.stats,
                    &self.tuning,
                    events,
                );
            }
            if !used && can(Job::Customs) {
                used = terminal::inspect(
                    worker,
                    t,
                    input.a,
                    &mut self.ledger,
                    &mut self.mastery,
                    &mut self.day.stats,
                    &self.tuning,
                    events,
                );
            }
            let (crane, tractor, tug) = east_taken;
            if !used && t.crane.fault.is_some() && can(Job::Fitter) {
                used = repair::press(
                    worker,
                    t,
                    newly.a,
                    self.frame,
                    true,
                    &mut self.ledger,
                    &mut self.mastery,
                    &mut self.day.stats,
                    &self.tuning,
                    events,
                );
            }
            if !used {
                used = terminal::mount(worker, t, crane || !can(Job::Crane), tractor || !can(Job::Tractor), newly.a, &self.tuning, events);
                worker.east = used;
            }
            if !used && t.checks && can(Job::Clerk) {
                used = checks::press(
                    worker,
                    t,
                    newly.a,
                    newly.b,
                    &mut self.ledger,
                    &mut self.mastery,
                    &mut self.day.stats,
                    &self.tuning,
                    events,
                );
            }
            if !used {
                used = can(Job::Stacker) && gate::mount(worker, t, &stacker_taken.1, newly.a, &self.tuning, events);
                worker.east = used;
            }
            if !used {
                used = deep::mount(worker, t, pilot_taken || !can(Job::Pilot), tug || !can(Job::Tug), newly.a, &self.tuning, events);
                worker.east = used;
            }
            worker.pos.x += layout::east::DX;
        }
        if worker.hands == Hands::Nozzle {
            *holding = Some(input.a);
        }
    }

    /// The last boat has gone after closing: hang up what is held, pay the
    /// hands, show the summary, and save.
    fn end_day(&mut self, events: &mut Vec<Event>) {
        let mut all: Vec<&mut Worker> = vec![&mut self.worker];
        all.extend(self.hires.iter_mut().map(|hire| &mut hire.worker));
        for worker in all {
            match worker.hands {
                Hands::Nozzle => events.push(Event::NozzleHung { at: Place::NONE }),
                Hands::Item { item } => events.push(Event::ItemReturned { item, at: Place::NONE }),
                Hands::Crate { .. } => events.push(Event::CrateBack { boat: 0, at: Place::NONE }),
                Hands::Forklift | Hands::Crane | Hands::Tractor | Hands::Pilot | Hands::Tug | Hands::Stacker | Hands::Barge | Hands::Car { .. } | Hands::Launch | Hands::Shunter => {
                    events.push(Event::Dismounted { at: Place::NONE })
                }
                _ => {}
            }
            // The pilot and the skipper come ashore where they got on.
            let dx = if worker.east { layout::east::DX } else { 0.0 };
            match worker.hands {
                Hands::Pilot => worker.pos = layout::deep::PILOT_STATION + vec2(dx, 0.0),
                Hands::Tug => {
                    let berth = if worker.east { &self.east } else { &self.terminal };
                    worker.pos = berth.tug_stair() + vec2(dx, 0.0);
                }
                Hands::Barge => worker.pos = bunker::STAIR,
                Hands::Launch => worker.pos = layout::launch::STAIR,
                Hands::Shunter => worker.pos = layout::shunt::STEP,
                _ => {}
            }
            worker.hands = Hands::Empty;
            worker.east = false;
            worker.unit = 0;
        }
        self.terminal.tug = deep::Tug::default();
        self.east.tug = deep::Tug::at(self.east.tug_home());
        // Cars left at the wheel or on the ramp are driven off by the
        // ferry's crew; parked ones are fetched overnight.
        self.ferries = ferry::Ferries::default();
        self.moorings = launch::Moorings::default();
        // The yard's wagons go on with the night's goods trains, and its
        // engine is put away.
        self.yard = shunt::Yard::default();
        // The barge is brought home and filled overnight.
        self.barge = bunker::Barge::default();
        self.east.boxes.retain(|b| matches!(b.spot, terminal::Spot::Yard { .. }));
        // Boxes still in the lane at the end of overtime go back on a
        // later ship, unpaid.
        self.terminal.boxes.retain(|b| matches!(b.spot, terminal::Spot::Yard { .. }));
        let wages = crew::wages(&self.hires);
        if wages > 0 {
            self.ledger.money -= wages;
            self.day.stats.wages = wages;
            events.push(Event::WagesPaid { amount: wages });
        }
        crew::learn(&mut self.crew, &self.hires, &self.tuning);
        if let Some(bonus) = self.port.contracts.evening(self.day.number) {
            self.ledger.money += bonus;
            self.day.stats.earned += bonus;
            events.push(Event::ContractKept { bonus });
        }
        match self.port.haulage.evening(self.day.number, self.day.stats.railed) {
            Some(contracts::Haul::Kept(bonus)) => {
                self.ledger.money += bonus;
                self.day.stats.earned += bonus;
                events.push(Event::FreightKept { bonus });
            }
            Some(contracts::Haul::Lost(forfeit)) => {
                self.ledger.money -= forfeit;
                events.push(Event::FreightLost { forfeit });
            }
            None => {}
        }
        let was = self.port.reputation.0;
        let now = reputation::after_day(was, &self.day.stats, &self.tuning);
        self.port.reputation.0 = now;
        let stars = reputation::stars(now);
        if stars != reputation::stars(was) {
            events.push(Event::Reputation { stars, up: now > was });
        }
        self.day.stage = Stage::Summary { since: 0 };
        events.push(Event::DayEnded { day: self.day.number, earned: self.day.stats.earned });
    }

    /// The morning of day `number`.
    fn start_day(&mut self, number: u32, events: &mut Vec<Event>) {
        let mut dawn = self.kept_on(number);
        dawn.rise(&self.tuning, events);
        self.port = dawn.port.clone();
        self.dawn = Some(dawn);
        self.set_out(number);
        events.push(Event::DayStarted { day: number });
        if self.terminal.weather == Weather::Fog {
            events.push(Event::Fog);
        }
    }

    /// Sets the port out for the morning of day `number`, from what is kept:
    /// its boats and ships due, its weather, you and the hands at your places.
    /// A game played on and a game loaded both begin their day here.
    fn set_out(&mut self, number: u32) {
        let gaps = reputation::gaps(self.port.reputation.0, &self.tuning);
        self.day = Day::new(number, &mut self.rng, gaps, &self.tuning);
        self.worker = Worker::at(layout::WORKER_START);
        self.hires = crew::turn_out(&self.crew, number);
        self.quay = Quay::for_day(number, &self.port, &self.tuning);
        self.terminal = Terminal::for_day(number, &self.port, &self.tuning);
        self.east = Terminal::east_for_day(number, &self.port);
        self.harbor = Harbor::for_day(number, &self.port, &self.tuning);
        let weather = Weather::of_day(number, &self.tuning);
        self.terminal.weather = weather;
        self.east.weather = weather;
    }

    fn open_board(&mut self, tab: Tab, events: &mut Vec<Event>) {
        self.board = Some(Board::open(tab));
        events.push(Event::BoardOpened);
    }

    /// A step with the board open: the day waits. Left and right turn the
    /// tab, up and down pick a row, Z presses its button, X or Enter close;
    /// or the mouse clicks.
    fn board_step(&mut self, input: &Input, newly: Input, events: &mut Vec<Event>) {
        let Some(mut board) = self.board else { return };
        if let Stage::Summary { since } = self.day.stage {
            self.day.stage = Stage::Summary { since: since + 1 };
        }
        let clicked = if newly.mouse_left { board::target_at(self, input.pointer) } else { None };
        // A job's guide is open over the board: Z, X, Enter or its button
        // close it, back to the board.
        if board.how.is_some() {
            if newly.a || newly.b || newly.start || clicked == Some(Target::Close) {
                board.how = None;
                self.board = Some(board);
            }
            return;
        }
        if newly.b || newly.start || clicked == Some(Target::Close) {
            self.board = None;
            events.push(Event::BoardClosed);
            return;
        }
        let turn = |tab: Tab, by: usize| Tab::ALL[(tab.index() + by) % Tab::ALL.len()];
        let mut tab = board.tab;
        if newly.right {
            tab = turn(tab, 1);
        } else if newly.left {
            tab = turn(tab, Tab::ALL.len() - 1);
        } else if let Some(Target::Tab(t)) = clicked {
            tab = t;
        }
        if tab != board.tab {
            board = Board::open(tab);
        }
        let rows = board::rows(self, board.tab);
        let count = rows.len().max(1);
        if newly.up {
            board.pick = (board.pick + count - 1) % count;
        } else if newly.down {
            board.pick = (board.pick + 1) % count;
        }
        // The pointer moved onto a row: that row is picked.
        if input.pointer != self.prev_input.pointer
            && let Some(Target::Row(k) | Target::Button(k)) = board::target_at(self, input.pointer)
        {
            board.pick = k;
        }
        let mut press = None;
        match clicked {
            Some(Target::Up) => board.top = board.top.saturating_sub(1),
            Some(Target::Down) => board.top += 1,
            Some(Target::Row(k)) => board.pick = k,
            Some(Target::Button(k)) => {
                board.pick = k;
                press = rows.get(k).and_then(|row| row.act);
            }
            _ => {}
        }
        if newly.a {
            press = rows.get(board.pick).and_then(|row| row.act);
        }
        if matches!(clicked, Some(Target::Up | Target::Down)) {
            board.top = board.top.min(count.saturating_sub(board::VISIBLE));
            board.pick = board.pick.clamp(board.top, board.top + board::VISIBLE - 1);
        }
        board::settle(&mut board, count);
        self.board = Some(board);
        if let Some(act) = press {
            self.board_act(act, events);
        }
    }

    /// The running contract, after the harbor master's step pushed
    /// `events[from..]`, with `at_anchor` the ships at anchor before it: each
    /// ship that anchors may be the line's, each of the line's sent in counts,
    /// late or on time, and one of them left at anchor breaks it.
    fn keep_contract(&mut self, from: usize, at_anchor: &[u32], events: &mut Vec<Event>) {
        let day = self.day.number;
        let mut forfeits = Vec::new();
        for event in &events[from..] {
            let lost = match event {
                Event::ShipAnchored { ship } => {
                    self.port.contracts.anchored(day, *ship);
                    // The line books its berths ahead: its ships give the
                    // port longer at anchor.
                    if self.port.contracts.is_line_ship(*ship)
                        && let Some(k) = self.harbor.anchored.iter().position(|s| s.id == *ship)
                    {
                        self.harbor.anchored[k].window = self.harbor.since[k] + seconds(self.tuning.contract.window);
                    }
                    None
                }
                Event::ShipSent { ship, late } => self.port.contracts.sent(day, *ship, *late),
                Event::LeftAtAnchor { .. } => {
                    // Those anchored this step were left too.
                    let mut left = at_anchor.to_vec();
                    left.extend(events[from..].iter().filter_map(|e| match e {
                        Event::ShipAnchored { ship } => Some(*ship),
                        _ => None,
                    }));
                    self.port.contracts.left(day, &left)
                }
                _ => None,
            };
            forfeits.extend(lost);
        }
        for forfeit in forfeits {
            self.ledger.money -= forfeit;
            events.push(Event::ContractLost { forfeit });
        }
    }

    /// What a board button does.
    fn board_act(&mut self, act: Act, events: &mut Vec<Event>) {
        match act {
            Act::CallIn { coaster, id } => {
                let moved = if coaster { quay::call_in(&mut self.quay, id) } else { boat::call_in(&mut self.boats, id) };
                if moved {
                    events.push(Event::CalledIn { ship: id });
                }
            }
            Act::Hire(job) => self.toggle_hire(job, events),
            Act::HireEast(job) => self.toggle_hand(job, true, events),
            Act::HireUnit { job, east, unit } => self.toggle_post(job, east, unit, events),
            Act::Pick(id) => {
                harbor::pick(&mut self.harbor, id);
                events.push(Event::CalledIn { ship: id });
            }
            Act::Move(job) => self.move_hand(job),
            Act::Take => {
                if self.port.contracts.take(self.day.number) {
                    events.push(Event::ContractTaken);
                }
            }
            Act::TakeFreight => {
                if self.port.haulage.take(self.day.number) {
                    events.push(Event::FreightTaken);
                }
            }
            Act::How(job) => {
                if let Some(board) = &mut self.board {
                    board.how = Some(job);
                }
            }
            Act::Buy(project) => {
                let before = self.ledger.money;
                self.port.buy(project, &mut self.ledger.money, &self.tuning, events);
                self.day.stats.built += before - self.ledger.money;
            }
        }
    }

    /// A short message for what just happened, if it is news.
    fn toast_for(&mut self, events: &[Event]) {
        let name = |id: u32| {
            self.boats.iter().find(|b| b.id == id).map_or_else(|| "boat".to_string(), |b| b.name.clone())
        };
        let mut text = None;
        for event in events {
            text = match event {
                Event::GaveUp { boat } => Some(format!("The {} gave up waiting.", name(*boat))),
                Event::LineParted { .. } => {
                    Some(format!("A line parted! -${}", self.tuning.pay.parted_cost))
                }
                Event::WrongItem { .. } => Some("They didn't order that.".to_string()),
                Event::MasteryUp { job, level } => Some(format!("{} mastery {level}!", job.name())),
                Event::DayStarted { day } => Some(match self.terminal.weather {
                    Weather::Wind if self.port.terminal_open() => format!("Day {day}. Windy: steady the cranes."),
                    Weather::Wind => format!("Day {day}. Windy: lines blow wide."),
                    Weather::Fog if self.port.terminal_open() => format!("Day {day}. Fog: ships come in slow."),
                    Weather::Fog => format!("Day {day}. Fog on the water."),
                    Weather::Storm => format!("Day {day}. A storm is due today."),
                    _ => format!("Day {day}. Boats are due."),
                }),
                Event::Hired { job } => Some(format!("Hired a {}.", job.hand_name().to_lowercase())),
                Event::Reputation { stars, up } => {
                    let plural = if *stars == 1 { "" } else { "s" };
                    Some(if *up {
                        format!("Word gets round: {stars} star{plural}.")
                    } else {
                        format!("Your name slips: {stars} star{plural}.")
                    })
                }
                Event::Fired { job } => Some(format!("Let the {} go.", job.hand_name().to_lowercase())),
                Event::BuildStarted { project } => Some(format!("{} started.", project.name())),
                Event::BuildDone { project } => Some(format!("{} {} ready!", project.name(), if project.name().ends_with('s') { "are" } else { "is" })),
                Event::CoasterArriving { .. } => Some("A coaster is coming in.".to_string()),
                Event::PalletSet { damaged: true, .. } => {
                    Some(format!("Too fast! Damaged. -${}", self.tuning.forklift.damage_cost))
                }
                Event::FeederArriving { .. } => Some("A feeder is coming in.".to_string()),
                Event::BoxSet { damaged: true, .. } => {
                    Some(format!("It swung! Damaged. -${}", self.tuning.crane.damage_cost))
                }
                Event::WrongRow { row, .. } => {
                    Some(format!("That box goes in row {}.", terminal::ROW_NAMES[(*row).min(1)]))
                }
                Event::Swinging { .. } => Some("Steady the spreader first.".to_string()),
                Event::TrainArriving { .. } => Some("A train is coming in to the siding.".to_string()),
                Event::WrongWay { container, .. } => {
                    let rail = self.terminal.boxes.iter().chain(&self.east.boxes).any(|b| b.id == *container && b.rail);
                    Some(if rail { "That box goes by train." } else { "That box goes by road." }.to_string())
                }
                Event::TrainLeft { boxes: 0, .. } => Some("The train left empty.".to_string()),
                Event::WarehouseFull { .. } => Some("The warehouse is full.".to_string()),
                Event::ContractTaken => Some("From tomorrow: the line's ships on time.".to_string()),
                Event::ContractLost { forfeit } => Some(format!("Contract lost. -${forfeit}")),
                Event::FreightTaken => {
                    let boxes = self.port.haulage.running.as_ref().map_or(0, |d| d.boxes);
                    Some(format!("From tomorrow: {boxes} boxes a day by rail."))
                }
                Event::FreightLost { forfeit } => Some(format!("Too few boxes by rail. -${forfeit}")),
                Event::FreightKept { bonus } => Some(format!("Haulage deal kept! +${bonus}")),
                Event::Bunkered { pay, .. } => Some(format!("Fuelled from the barge. +${pay}")),
                Event::BargeBumped { cost, .. } => Some(format!("Bumped the hull! -${cost}")),
                Event::BargeFilled { .. } => Some("The barge is full again.".to_string()),
                Event::CraneBroke { east: false } => Some("The crane has broken down!".to_string()),
                Event::CraneBroke { east: true } => Some("The east crane has broken down!".to_string()),
                Event::CraneFixed { .. } => Some("The crane is working again.".to_string()),
                Event::PartWasted { cost, .. } => Some(format!("A part wasted. -${cost}")),
                Event::PassChecked { waved: true, right: true, .. } => Some(format!("Pass good, waved in. +${}", self.tuning.checks.fee)),
                Event::PassChecked { waved: false, right: true, .. } => Some(format!("A forged pass, turned away! +${}", self.tuning.checks.reward)),
                Event::PassChecked { waved: false, right: false, .. } => Some("That pass was good. The truck went off empty.".to_string()),
                Event::PassChecked { waved: true, right: false, .. } => None,
                Event::BoxStolen { cost, .. } => Some(format!("A forged pass got a box out! -${cost}")),
                Event::FireStarted { east: false } => Some("Fire in the yard!".to_string()),
                Event::FireStarted { east: true } => Some("Fire in the east yard!".to_string()),
                Event::FireOut { .. } => Some("The fire is out.".to_string()),
                Event::YachtMoored { .. } => Some("A yacht's owner wants a ride.".to_string()),
                Event::OwnerWaiting { .. } => Some("An owner waits at the stair.".to_string()),
                Event::RiderLanded { quick: true, pay, .. } => Some(format!("Quick ride! +${pay}")),
                Event::RiderLanded { pay, .. } => Some(format!("Ride paid. +${pay}")),
                Event::StormCalled => Some("Storm coming! Double the lines.".to_string()),
                Event::StormBlowing => Some("The storm is here. Hold on!".to_string()),
                Event::StormPassed => Some("The storm has passed.".to_string()),
                Event::LineDoubled { .. } => Some("Line doubled up.".to_string()),
                Event::CrateSold { fresh: true, pay, .. } => Some(format!("Fresh fish! +${pay}")),
                Event::CrateSold { pay, .. } => Some(format!("Fish sold. +${pay}")),
                Event::FerryDocked { .. } => Some("The ferry is in. Drive the cars off!".to_string()),
                Event::CarParked { clean: true, pay, .. } => Some(format!("Neatly parked. +${pay}")),
                Event::CarParked { pay, .. } => Some(format!("Parked. +${pay}")),
                Event::FerryLeaving { paid, quick: true, .. } => Some(format!("A quick turnaround! +${paid}")),
                Event::FerryLeaving { paid, .. } => Some(format!("The ferry left. +${paid}")),
                Event::GoalMet { goal, reward } => goals::Goal::ALL
                    .get(*goal as usize)
                    .map(|g| format!("Goal met: {}! +${reward}", g.name())),
                Event::BoxBurnt { cost, .. } => Some(format!("A box burnt out. -${cost}")),
                Event::DockTruckLeft { pallets: 1.., paid, .. } => Some(format!("Pallets off to town. +${paid}")),
                Event::TrainLeft { boxes, paid, .. } => Some(format!("The train left with {boxes}. +${paid}")),
                Event::RakeComing { berth } => Some(format!("A rake for the {} siding.", if *berth == 0 { "box" } else { "east" })),
                Event::CrewSorting { .. } => Some("The railway's crew take the rake.".to_string()),
                Event::CutSet { berth, wagons, crew, .. } => {
                    let by = if *crew { "Crew's cut" } else { "Cut set" };
                    Some(format!("{by}: {wagons} for the {} berth.", if *berth == 0 { "box" } else { "east" }))
                }
                Event::RoughShunt { cost, .. } => Some(format!("Rough shunt! -${cost}")),
                Event::WagonSorted { right: true, pay, .. } => Some(format!("Wagon sorted. +${pay}")),
                Event::WagonSorted { right: false, .. } => Some("Wrong track for that wagon!".to_string()),
                Event::PanamaxArriving { ship } => {
                    let class = self.terminal.feeders.iter().find(|f| f.id == *ship).map(|f| f.class.name());
                    Some(format!("A {} waits for its pilot.", class.unwrap_or("Panamax")))
                }
                Event::BankTouched { cost, .. } => Some(format!("Touched the bank! -${cost}")),
                Event::ShipTurned { .. } => Some("Stopped. Over to the tug.".to_string()),
                Event::QuayHit { cost, .. } => Some(format!("Hit the quay hard! -${cost}")),
                Event::ReeferPlugged { .. } => Some(format!("Reefer on power. +${}", self.tuning.reefer.bonus)),
                Event::ReeferSpoiled { cost, .. } => Some(format!("A reefer spoiled! -${cost}")),
                Event::TruckLoaded { quick: true, .. } => Some("Loaded quick: it counts to mastery.".to_string()),
                Event::TruckLoaded { quick: false, .. } => Some("Loaded, but too slow to count.".to_string()),
                Event::CustomsCleared { .. } => Some(format!("Cleared by customs. +${}", self.tuning.customs.fee)),
                _ => continue,
            };
        }
        if let Some(text) = text {
            self.toast = Some(Toast { text, left: seconds(2.5) });
        } else if let Some(toast) = &mut self.toast {
            toast.left = toast.left.saturating_sub(1);
            if toast.left == 0 {
                self.toast = None;
            }
        }
    }
}

impl Game for World {
    const NAME: &'static str = "port";
    const TITLE: &'static str = "Port";
    const MENU: MenuLook = menu::LOOK;
    const ICON: Option<&'static [u8]> = Some(include_bytes!("../icon.png"));
    const POINTER: bool = true;
    /// Three save slots: the shipped game opens on the engine's title
    /// screen, with Continue, New game and Load.
    const SLOTS: u32 = 3;

    const ASSETS: &'static [AssetFile<'static>] = &[
        AssetFile { name: "palette.txt", bytes: include_bytes!("../assets/palette.txt") },
        AssetFile { name: "people.sprites", bytes: include_bytes!("../assets/people.sprites") },
        AssetFile { name: "port.sprites", bytes: include_bytes!("../assets/port.sprites") },
        AssetFile { name: "scenery.sprites", bytes: include_bytes!("../assets/scenery.sprites") },
        AssetFile { name: "sounds.toml", bytes: include_bytes!("../assets/sounds.toml") },
    ];

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn sound(event: &Event) -> Option<&'static str> {
        sounds::of(event)
    }

    /// Work is heard where it happens: at the edge of the view at half its
    /// level, and not at all half a screen past it.
    const HEARING: f32 = layout::SCREEN_W;

    fn sound_at(event: &Event) -> Option<(f32, f32)> {
        sounds::at(event)
    }

    fn ear(&self, _seat: u32) -> Option<(f32, f32)> {
        let ear = self.ear();
        Some((ear.x, ear.y))
    }

    /// The engines running, while the day's work goes on: in a practice its
    /// own, and none while the board, the shed's list or the day's summary
    /// holds the port still.
    fn voices(&self, _seat: u32, voices: &mut Voices) {
        let world = match training::practice(self) {
            Some(p) => p,
            None if self.training.open.is_some() => return,
            None => self,
        };
        if world.board.is_none() && matches!(world.day.stage, Stage::Working) {
            vehicles::voices(world, voices);
        }
    }

    fn new(seed: u64, tuning: Tuning) -> Self {
        let start = tuning.start.clone();
        let mut world = World::empty(seed, tuning);
        match start.as_str() {
            "pier" => world.training = Training::new_game(),
            name => scenarios::build(&mut world, name),
        }
        world.dawn = Some(world.kept());
        if start == "pier" {
            // As the day began: before its boats were drawn.
            world.dawn.iter_mut().for_each(|dawn| dawn.rng = Some(Rng::new(seed)));
        }
        world
    }

    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        let newly = input.newly_pressed(&self.prev_input);
        if self.training.open.is_some() {
            // In the training shed the port's day waits (M42).
            training::step(self, input, newly, events);
        } else if self.board.is_some() {
            // The evening's board: a press that changes what is kept is saved.
            let evening = !self.day.working() && (newly.a || newly.mouse_left);
            let before = evening.then(|| self.kept());
            self.board_step(input, newly, events);
            if before.is_some_and(|before| before != self.kept()) {
                events.push(Event::EveningChanged);
            }
        } else {
            match self.day.stage {
                Stage::Working if newly.start => self.open_board(Tab::Ships, events),
                Stage::Working if newly.a && training::at_door(self) => training::open(self, events),
                Stage::Working => {
                    self.work(input, newly, events);
                    training::look_around(self);
                }
                Stage::Summary { since } => {
                    self.day.stage = Stage::Summary { since: since + 1 };
                    let clicked = if newly.mouse_left { board::target_at(self, input.pointer) } else { None };
                    if newly.start || clicked == Some(Target::OpenBoard) {
                        self.open_board(Tab::Crew, events);
                    } else if since >= seconds(1.0) && (newly.a || clicked == Some(Target::NextDay)) {
                        self.start_day(self.day.number + 1, events);
                    }
                }
            }
        }
        if self.board.is_none() && self.training.open.is_none() && matches!(self.day.stage, Stage::Working) {
            goals::check(self, events);
        }
        self.toast_for(events);
        self.prev_input = *input;
        self.frame += 1;
    }

    fn draw(&self, d: &mut DrawList) {
        d.clear(self.tuning.bg_color);
        // A practice under way is drawn in place of the port (M42).
        if let Some(p) = training::practice(self) {
            scene::draw(p, d);
            training_scene::marker(self, d);
            hud::draw(p, d);
            training_scene::practice_bars(self, d);
            return;
        }
        // One that went wrong is held still under its card.
        if let Some(p) = training::failed(self) {
            scene::draw(p, d);
            hud::draw(self, d);
            training_scene::card(self, d);
            return;
        }
        scene::draw(self, d);
        training_scene::marker(self, d);
        hud::draw(self, d);
        training_scene::card(self, d);
    }

    fn draw_menu(&self, _seat: u32, menu: &MenuView, d: &mut DrawList) {
        menu::draw(self, menu, d);
    }

    fn draw_cursor(&self, _seat: u32, pointer: Option<(i32, i32)>, d: &mut DrawList) {
        board::cursor(pointer, d);
    }

    /// The launcher's time played (the engine's A226) leaves out the day's
    /// summary and the card a practice ends on, passed or not, which wait for
    /// a press with nothing played. The board, in the evening too, and the
    /// shed's courses are play.
    fn in_play(&self, _seat: u32) -> bool {
        let course_over = self
            .training
            .open
            .as_ref()
            .is_some_and(|shed| matches!(shed.stage, training::Stage::Passed { .. } | training::Stage::Failed { .. }));
        let summary = self.board.is_none() && matches!(self.day.stage, Stage::Summary { .. });
        !course_over && !summary
    }

    fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    fn check_invariants(&self) -> Result<(), String> {
        if let Some(p) = training::practice(self) {
            p.check_invariants().map_err(|problem| format!("the practice: {problem}"))?;
        }
        if let Some(shed) = &self.training.open
            && matches!(shed.stage, training::Stage::List)
            && shed.pick >= self.port.jobs().len().max(1)
        {
            return Err(format!("the shed's pick {} is past its {} courses", shed.pick, self.port.jobs().len()));
        }
        let walk = self.walk();
        let workers = self.workers();
        for (k, w) in workers.iter().enumerate() {
            // The pilot is on a ship's bridge, the shunter on the yard's rails.
            if matches!(w.hands, Hands::Pilot | Hands::Shunter) {
                continue;
            }
            let walk = if w.hands == Hands::Tug {
                let (t, dx) = self.berth_of(w);
                let water = t.tug_water();
                Rect::new(water.x + dx, water.y, water.w, water.h)
            } else if w.hands == Hands::Launch {
                layout::launch::WATER
            } else if w.hands == Hands::Barge {
                Rect::new(bunker::WEST, bunker::TOP, self.width() - 12.0 - bunker::WEST, bunker::BOTTOM - bunker::TOP)
            } else {
                walk
            };
            if w.pos.x < walk.x - 0.01
                || w.pos.x > walk.right() + 0.01
                || w.pos.y < walk.y - 0.01
                || w.pos.y > walk.bottom() + 0.01
            {
                return Err(format!("worker {k} is off the quay at {:.1},{:.1}", w.pos.x, w.pos.y));
            }
        }
        let shunters = workers.iter().filter(|w| w.hands == Hands::Shunter).count();
        if shunters > 1 {
            return Err(format!("{shunters} workers drive the one yard engine"));
        }
        // No two wagons on a track stand closer than buffer to buffer.
        for a in &self.yard.wagons {
            for b in &self.yard.wagons {
                if a.id < b.id && a.road == b.road && (a.x - b.x).abs() < 2.0 * layout::shunt::WAGON_HALF - 0.5 {
                    return Err(format!("wagons {} and {} overlap on {:?}", a.id, b.id, a.road));
                }
            }
        }
        let nozzles = workers.iter().filter(|w| w.hands == Hands::Nozzle).count();
        if nozzles > 1 {
            return Err(format!("{nozzles} workers hold the one nozzle"));
        }
        // Each car being driven has the one driver at its wheel, and nobody
        // drives a car that is not there.
        for car in &self.ferries.cars {
            let drivers = workers.iter().filter(|w| w.hands == Hands::Car { car: car.id }).count();
            let driven = car.spot == ferry::Spot::Driven;
            if drivers != usize::from(driven) {
                return Err(format!("car {} has {drivers} drivers", car.id));
            }
        }
        for w in &workers {
            if let Hands::Car { car } = w.hands
                && !self.ferries.cars.iter().any(|c| c.id == car && c.spot == ferry::Spot::Driven)
            {
                return Err(format!("a worker drives car {car}, which is not being driven"));
            }
        }
        // Hired or let go during the day takes effect the next morning, so
        // the crew and those at work may differ; each job has one hand.
        for job in Job::ALL {
            for (east, unit) in [false, true].into_iter().flat_map(|east| (0..3).map(move |unit| (east, unit))) {
                let post = |hand: &Hand| hand.job == job && hand.east == east && hand.unit == unit;
                let at_work = self.hires.iter().filter(|hire| post(&hire.hand)).count();
                let hired = self.crew.iter().filter(|hand| post(hand)).count();
                if at_work > 1 || hired > 1 {
                    return Err(format!("{} has {hired} hands hired and {at_work} at work", job.name()));
                }
            }
        }
        if let Some(hand) = self.crew.iter().find(|hand| hand.unit >= crew::units(&self.port, hand.job, hand.east)) {
            return Err(format!("{} is hired for machine {} of a job, {}, that has fewer", hand.name, hand.unit + 1, hand.job.name()));
        }
        if let Some(hand) = self.crew.iter().find(|hand| hand.east && !crew::EAST_JOBS.contains(&hand.job)) {
            return Err(format!("{} is hired for the east berth, which has no job of its own for it", hand.name));
        }
        let taking = self
            .boats
            .iter()
            .filter(|b| matches!(b.phase, Phase::Arriving | Phase::AtBerth))
            .count();
        if taking > 1 {
            return Err(format!("{taking} boats are at or coming into the one berth"));
        }
        let berth = self.berth();
        for w in &workers {
            if berth.is_none()
                && let Hands::Line { line } = w.hands
            {
                return Err(format!("a worker holds line {line} with no boat at the berth"));
            }
        }
        for (k, boat) in self.boats.iter().enumerate() {
            if boat.tank > boat.tank_full + 0.001 || boat.tank < 0.0 {
                return Err(format!(
                    "boat {} has {:.2} litres in a tank of {:.2}",
                    boat.id, boat.tank, boat.tank_full
                ));
            }
            for (i, line) in boat.lines.iter().enumerate() {
                let holders =
                    workers.iter().filter(|w| berth == Some(k) && w.hands == Hands::Line { line: i }).count();
                let in_hand = matches!(line.state, LineState::Carried | LineState::Wrapping { .. });
                if holders != usize::from(in_hand) {
                    return Err(format!("boat {} line {i} is {:?} and {holders} workers hold it", boat.id, line.state));
                }
            }
            if boat.phase == Phase::Departing
                && boat.lines.iter().any(|line| !matches!(line.state, LineState::Released | LineState::Aboard))
            {
                return Err(format!("boat {} is leaving with a line still ashore", boat.id));
            }
            if boat.delivered.len() > boat.order.len() {
                return Err(format!("boat {} was handed more stores than it ordered", boat.id));
            }
        }
        for second in [false, true] {
            let drivers: Vec<&&Worker> = workers.iter().filter(|w| w.hands == Hands::Forklift && w.unit == u8::from(second)).collect();
            if drivers.len() > 1 {
                return Err(format!("{} workers drive the one forklift", drivers.len()));
            }
            let Some(lift) = self.quay.lift(second) else {
                if !drivers.is_empty() {
                    return Err("a worker drives a second forklift that is not there".to_string());
                }
                if self.quay.pallets.iter().any(|p| p.spot == forklift::Spot::SecondForks) {
                    return Err("a pallet is on a second forklift that is not there".to_string());
                }
                continue;
            };
            if let Some(driver) = drivers.first()
                && driver.pos.distance(lift.pos) > 0.01
            {
                return Err("the forklift's driver is not on it".to_string());
            }
        }
        if let Some(w) = workers.iter().find(|w| w.unit != 0 && !matches!(w.hands, Hands::Forklift | Hands::Stacker)) {
            return Err(format!("a worker holding {:?} is marked as on machine {}", w.hands, w.unit + 1));
        }
        for (t, east, dx) in [(&self.terminal, false, 0.0), (&self.east, true, layout::east::DX)] {
            let drivers: Vec<&&Worker> = workers.iter().filter(|w| w.hands == Hands::Stacker && w.east == east).collect();
            for (unit, s) in t.stackers.iter().enumerate() {
                let on: Vec<&&&Worker> = drivers.iter().filter(|w| usize::from(w.unit) == unit).collect();
                if on.len() > 1 {
                    return Err(format!("{} workers drive reach stacker {}", on.len(), unit + 1));
                }
                if on.first().is_some_and(|w| w.pos.distance(s.pos + vec2(dx, 0.0)) > 0.01) {
                    return Err(format!("reach stacker {}'s driver is not on it", unit + 1));
                }
            }
            if drivers.iter().any(|w| usize::from(w.unit) >= t.stackers.len()) {
                return Err("a worker drives a reach stacker that is not there".to_string());
            }
        }
        for hands in [Hands::Crane, Hands::Tractor, Hands::Tug] {
            for east in [false, true] {
                let n = workers.iter().filter(|w| w.hands == hands && w.east == east).count();
                if n > 1 {
                    return Err(format!("{n} workers drive the one {hands:?}"));
                }
            }
        }
        let pilots = workers.iter().filter(|w| w.hands == Hands::Pilot).count();
        if pilots > 1 {
            return Err(format!("{pilots} pilots aboard"));
        }
        if !self.port.east_open() && workers.iter().any(|w| w.east && w.hands != Hands::Empty) {
            return Err("a worker is on the east berth's machines before it is built".to_string());
        }
        if !self.day.working() && !self.harbor.anchored.is_empty() {
            return Err("the day is over with ships still at anchor".to_string());
        }
        let big = self
            .terminal
            .feeders
            .iter()
            .chain(&self.east.feeders)
            .filter(|f| f.class.big() && matches!(f.phase, terminal::Phase::Channel | terminal::Phase::Turning))
            .count();
        if big > 1 {
            return Err(format!("{big} big ships on the channel at once"));
        }
        for t in [&self.terminal, &self.east] {
            Self::berth_invariants(t)?;
        }
        let t = &self.terminal;
        if !self.port.feeders() && !t.due.is_empty() {
            return Err("feeders are due at a berth that cannot take them".to_string());
        }
        if !self.port.panamax() && !t.big_due.is_empty() {
            return Err("a Panamax is due at a port that cannot take it".to_string());
        }
        if t.neo_day && !self.port.neo() {
            return Err("a Neo-Panamax day at a basin not dredged to 15 m".to_string());
        }
        if t.feeders.iter().any(|f| f.class == terminal::Class::Ulcv) {
            return Err("a ULCV at the box berth".to_string());
        }
        let ulcvs = self.east.feeders.iter().chain(&self.harbor.anchored).filter(|f| f.class == terminal::Class::Ulcv);
        if ulcvs.count() > 0 && !self.port.mega() {
            return Err("a ULCV at an east berth that is no Megaberth".to_string());
        }
        if !self.day.working() && !(t.feeders.is_empty() && self.east.feeders.is_empty()) {
            return Err("the day is over with a feeder still in sight".to_string());
        }
        for spot in [forklift::Spot::Forks, forklift::Spot::SecondForks] {
            let on_forks = self.quay.pallets.iter().filter(|p| p.spot == spot).count();
            if on_forks > 1 {
                return Err(format!("{on_forks} pallets on the one forklift's forks"));
            }
        }
        let on_apron = self.quay.pallets.iter().filter(|p| p.spot == forklift::Spot::Apron).count();
        if on_apron > 1 {
            return Err(format!("{on_apron} pallets on the apron, which holds one"));
        }
        for slot in 0..layout::YARD_SLOTS.len() {
            let n = self
                .quay
                .pallets
                .iter()
                .filter(|p| matches!(p.spot, forklift::Spot::Yard { slot: s, .. } if s == slot))
                .count();
            if n > 1 {
                return Err(format!("{n} pallets in yard slot {slot}"));
            }
        }
        let alongside = self
            .quay
            .coasters
            .iter()
            .filter(|c| matches!(c.phase, quay::Phase::Arriving | quay::Phase::Unlashing | quay::Phase::Unloading))
            .count();
        if alongside > 1 {
            return Err(format!("{alongside} coasters are at or coming into the one quay berth"));
        }
        for c in &self.quay.coasters {
            if c.landed > c.cargo {
                return Err(format!("coaster {} landed {} of {} pallets", c.id, c.landed, c.cargo));
            }
        }
        if !self.port.coasters() && !self.quay.due.is_empty() {
            return Err("coasters are due at a quay that cannot take them".to_string());
        }
        if !self.day.working() && !self.boats.is_empty() {
            return Err(format!("the day is over with {} boats still in sight", self.boats.len()));
        }
        if !self.day.working() && !self.quay.coasters.is_empty() {
            return Err(format!("the day is over with {} coasters still in sight", self.quay.coasters.len()));
        }
        Ok(())
    }

    fn goals(&self, goals: &mut Goals) {
        let moored = self.boat().is_some_and(Boat::moored);
        let fueled = self.boat().is_some_and(|boat| boat.fueled);
        goals.reach("moored", moored);
        goals.reach("fueled", fueled);
        goals.reach("paid", !self.ledger.bills.is_empty());
        goals.reach("day_over", !self.day.working());
    }

    fn saves(event: &Event) -> bool {
        matches!(event, Event::DayEnded { .. } | Event::EveningChanged | Event::CoursePassed { first: true, .. })
    }

    fn save(&self) -> Option<Save> {
        Some(Save::of(&self.saved()))
    }

    /// A slot's line on the title screen: the day to play next and the money.
    fn summary(&self) -> Option<String> {
        let kept = self.saved();
        Some(format!("Day {}, ${}", kept.day, kept.money))
    }

    fn load(seed: u64, tuning: Tuning, save: &Save) -> Result<Self, String> {
        let mut kept: Kept = save.read()?;
        if kept.day == 0 {
            return Err("the save names day 0, and days start at 1".to_string());
        }
        if !kept.risen {
            kept.rise(&tuning, &mut Vec::new());
        }
        let mut world = World::morning(seed, tuning, kept.day);
        world.rng = kept.rng.unwrap_or_else(|| Rng::new(seed));
        world.ids = kept.ids;
        world.ledger.money = kept.money;
        world.mastery = kept.mastery;
        world.crew = kept.crew;
        world.training.passed = kept.trained.unwrap_or_else(|| kept.port.jobs());
        world.port = kept.port;
        world.dawn = Some(world.kept());
        world.set_out(kept.day);
        // The day's word, as a game played on has it: a storm due, say.
        if kept.day > 1 {
            world.toast_for(&[Event::DayStarted { day: kept.day }]);
        }
        Ok(world)
    }
}
