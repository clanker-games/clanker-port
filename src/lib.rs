//! Port: you work the jobs of a small harbor, then grow it. M1 is one pier and
//! one boat at a time: tie it off at bow and stern, fill its tank, cast it
//! off, get paid.
//!
//! `step` calls each system in a fixed order: the boat's motion, the worker's
//! walk, the mooring job, the fuel job. `draw` draws the world, then the HUD.
//! docs/design.md is the whole game, docs/plan.md the milestones and status.

pub mod autopilot;
pub mod boat;
pub mod economy;
pub mod fuel;
pub mod hud;
pub mod layout;
pub mod mooring;
pub mod scenarios;
pub mod scene;
pub mod worker;

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use boat::{Boat, LineState, Phase};
use economy::Ledger;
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
    pub next_after: f32,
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
    LineThrown { boat: u32, line: usize },
    LineCaught { boat: u32, line: usize },
    LineLanded { boat: u32, line: usize },
    LinePickedUp { boat: u32, line: usize },
    LineDropped { boat: u32, line: usize },
    WrongBollard { boat: u32, line: usize },
    Wrapped { boat: u32, line: usize, wraps: u32 },
    Slipped { boat: u32, line: usize },
    LineFast { boat: u32, line: usize },
    Moored { boat: u32 },
    NozzleTaken,
    NozzleHung,
    FuelStarted { boat: u32 },
    Spilled { boat: u32 },
    Fueled { boat: u32, litres: u32 },
    CastOff { boat: u32, line: usize },
    BoatLeaving { boat: u32 },
    Paid { boat: u32, amount: i64 },
}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    pub ids: Ids,
    /// Steps since the start.
    pub frame: u64,
    pub worker: Worker,
    /// The boat at or near the pier, if any.
    pub boat: Option<Boat>,
    /// Steps until the next boat comes in, while there is none.
    pub next_boat_in: u32,
    pub ledger: Ledger,
    /// The input of the last step, for `newly_pressed`.
    pub prev_input: Input,
}

impl World {
    /// The world as a day starts: an empty pier, a boat on its way.
    pub fn empty(seed: u64, tuning: Tuning) -> World {
        World {
            rng: Rng::new(seed),
            ids: Ids::default(),
            frame: 0,
            worker: Worker::at(layout::WORKER_START),
            boat: None,
            next_boat_in: 1,
            ledger: Ledger::default(),
            prev_input: Input::NONE,
            tuning,
        }
    }
}

impl Game for World {
    const NAME: &'static str = "port";
    const TITLE: &'static str = "Port";

    const ASSETS: &'static [AssetFile<'static>] = &[
        AssetFile { name: "palette.txt", bytes: include_bytes!("../assets/palette.txt") },
        AssetFile { name: "port.sprites", bytes: include_bytes!("../assets/port.sprites") },
    ];

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        let start = tuning.start.clone();
        let mut world = World::empty(seed, tuning);
        match start.as_str() {
            "pier" => {}
            name => scenarios::build(&mut world, name),
        }
        world
    }

    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        let newly = input.newly_pressed(&self.prev_input);
        boat::step(
            &mut self.boat,
            &mut self.next_boat_in,
            &mut self.ids,
            &mut self.rng,
            &mut self.ledger,
            self.frame,
            &self.tuning,
            events,
        );
        worker::step(&mut self.worker, self.boat.as_ref(), input, &self.tuning);
        if let Some(boat) = &mut self.boat {
            mooring::fly(boat, events);
        }

        let mut used = false;
        if let Some(boat) = &mut self.boat {
            used = mooring::press(
                &mut self.worker,
                boat,
                newly.a,
                newly.b,
                self.frame,
                &mut self.rng,
                &self.tuning,
                events,
            );
        }
        if !used {
            fuel::press(&mut self.worker, newly.a, newly.b, events);
        }
        if let Some(boat) = &mut self.boat {
            fuel::pump(&self.worker, boat, input.a, &self.tuning, events);
        }

        self.prev_input = *input;
        self.frame += 1;
    }

    fn draw(&self, d: &mut DrawList) {
        d.clear(self.tuning.bg_color);
        scene::draw(self, d);
        hud::draw(self, d);
    }

    fn set_tuning(&mut self, tuning: Tuning) {
        self.tuning = tuning;
    }

    fn check_invariants(&self) -> Result<(), String> {
        let w = &self.worker;
        let walk = layout::WALK;
        if w.pos.x < walk.x - 0.01
            || w.pos.x > walk.right() + 0.01
            || w.pos.y < walk.y - 0.01
            || w.pos.y > walk.bottom() + 0.01
        {
            return Err(format!("the worker is off the quay at {:.1},{:.1}", w.pos.x, w.pos.y));
        }
        let Some(boat) = &self.boat else {
            if let Hands::Line { line } = w.hands {
                return Err(format!("the worker holds line {line} of no boat"));
            }
            return Ok(());
        };
        if boat.tank > boat.tank_full + 0.001 || boat.tank < 0.0 {
            return Err(format!(
                "boat {} has {:.2} litres in a tank of {:.2}",
                boat.id, boat.tank, boat.tank_full
            ));
        }
        for (i, line) in boat.lines.iter().enumerate() {
            let held = w.hands == Hands::Line { line: i };
            let in_hand = matches!(line.state, LineState::Carried | LineState::Wrapping { .. });
            if held != in_hand {
                return Err(format!(
                    "boat {} line {i} is {:?} but the worker's hands are {:?}",
                    boat.id, line.state, w.hands
                ));
            }
        }
        if boat.phase == Phase::Departing
            && boat.lines.iter().any(|line| line.state != LineState::Released)
        {
            return Err(format!("boat {} is leaving with a line still ashore", boat.id));
        }
        Ok(())
    }

    fn goals(&self, goals: &mut Goals) {
        let moored = self.boat.as_ref().is_some_and(Boat::moored);
        let fueled = self.boat.as_ref().is_some_and(|boat| boat.fueled);
        goals.reach("moored", moored);
        goals.reach("fueled", fueled);
        goals.reach("paid", !self.ledger.bills.is_empty());
    }
}
