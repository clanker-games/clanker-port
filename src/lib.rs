//! Port: you work the jobs of a small harbor, then grow it. The pier takes one
//! boat at a time on a day's schedule: tie it off at bow and stern, fill its
//! tank, hand up its stores, cast it off, get paid. Clean work earns mastery.
//!
//! `step` calls each system in a fixed order: the day's clock and arrivals, the
//! boats' motion and pay, the worker's walk, the tide on the lines, then the
//! jobs: mooring, stores, fuel. `draw` draws the world, then the HUD.
//! docs/design.md is the whole game, docs/plan.md the milestones and status.

pub mod autopilot;
pub mod boat;
pub mod day;
pub mod economy;
pub mod fuel;
pub mod hud;
pub mod layout;
pub mod mastery;
pub mod mooring;
pub mod scenarios;
pub mod scene;
pub mod stores;
pub mod worker;

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use boat::{Boat, LineState, Phase};
use day::{Day, Stage};
use economy::Ledger;
use mastery::{Job, Mastery};
use stores::Item;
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
pub struct MasteryTuning {
    pub lines: [u32; 3],
    pub fuel: [u32; 3],
    pub stores: [u32; 3],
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
    BoatWaiting { boat: u32 },
    GaveUp { boat: u32 },
    LineTaut { boat: u32, line: usize },
    LineEased { boat: u32, line: usize },
    LineParted { boat: u32, line: usize },
    ItemTaken { item: Item },
    ItemReturned { item: Item },
    Delivered { boat: u32, item: Item },
    WrongItem { boat: u32, item: Item },
    MasteryUp { job: Job, level: u8 },
    DayStarted { day: u32 },
    DayEnded { day: u32, earned: i64 },
}

/// What the game keeps between launches: the day to play next, the money and
/// the mastery earned.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Kept {
    pub day: u32,
    pub money: i64,
    pub mastery: Mastery,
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
    pub toast: Option<Toast>,
    /// The input of the last step, for `newly_pressed`.
    pub prev_input: Input,
}

impl World {
    /// The morning of day `number`: an empty pier, its boats due.
    pub fn morning(seed: u64, tuning: Tuning, number: u32) -> World {
        let mut rng = Rng::new(seed);
        let day = Day::new(number, &mut rng, &tuning);
        World {
            rng,
            ids: Ids::default(),
            frame: 0,
            day,
            worker: Worker::at(layout::WORKER_START),
            boats: Vec::new(),
            ledger: Ledger::default(),
            mastery: Mastery::default(),
            toast: None,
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
    pub fn tide(&self) -> f32 {
        self.day.tide(&self.tuning)
    }

    /// What `save` keeps: once the day is over, the next day is the one to play.
    pub fn kept(&self) -> Kept {
        let day = match self.day.stage {
            Stage::Working => self.day.number,
            Stage::Summary { .. } => self.day.number + 1,
        };
        Kept { day, money: self.ledger.money, mastery: self.mastery.clone() }
    }

    /// A step of the working day.
    fn work(&mut self, input: &Input, newly: Input, events: &mut Vec<Event>) {
        let closing = self.day.closing(&self.tuning);
        self.day.clock += 1;
        for _ in 0..day::due(&mut self.day) {
            boat::arrive(&mut self.boats, &mut self.ids, &mut self.rng, &self.tuning, events);
        }
        let first = events.len();
        boat::step(
            &mut self.boats,
            &mut self.ledger,
            &mut self.mastery,
            &mut self.day.stats,
            self.frame,
            closing,
            &self.tuning,
            events,
        );
        for event in &events[first..] {
            if let Event::MasteryUp { job, level } = event {
                self.day.stats.mastered.push((*job, *level));
            }
        }

        let tide = self.tide();
        let berth = self.berth();
        worker::step(&mut self.worker, berth.map(|i| &self.boats[i]), input, &self.tuning);
        if let Some(i) = berth {
            mooring::fly(&mut self.boats[i], events);
            mooring::strain(&mut self.boats[i], tide, &self.tuning, events);
        }

        let mut used = false;
        if let Some(i) = berth {
            used = mooring::press(
                &mut self.worker,
                &mut self.boats[i],
                newly.a,
                newly.b,
                self.frame,
                tide,
                &mut self.rng,
                &self.tuning,
                events,
            );
        }
        if !used {
            let boat = berth.map(|i| &mut self.boats[i]);
            used = stores::press(&mut self.worker, boat, newly.a, newly.b, events);
        }
        if !used {
            fuel::press(&mut self.worker, newly.a, newly.b, events);
        }
        if let Some(i) = berth {
            fuel::pump(&self.worker, &mut self.boats[i], input.a, &self.tuning, events);
        }

        if closing && self.boats.is_empty() {
            self.end_day(events);
        }
    }

    /// The last boat has gone after closing: hang up what is held, show the
    /// summary, and save.
    fn end_day(&mut self, events: &mut Vec<Event>) {
        match self.worker.hands {
            Hands::Nozzle => events.push(Event::NozzleHung),
            Hands::Item { item } => events.push(Event::ItemReturned { item }),
            _ => {}
        }
        self.worker.hands = Hands::Empty;
        self.day.stage = Stage::Summary { since: 0 };
        events.push(Event::DayEnded { day: self.day.number, earned: self.day.stats.earned });
    }

    /// The next morning.
    fn start_day(&mut self, number: u32, events: &mut Vec<Event>) {
        self.day = Day::new(number, &mut self.rng, &self.tuning);
        self.worker = Worker::at(layout::WORKER_START);
        events.push(Event::DayStarted { day: number });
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
                Event::DayStarted { day } => Some(format!("Day {day}. Boats are due.")),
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
        match self.day.stage {
            Stage::Working => self.work(input, newly, events),
            Stage::Summary { since } => {
                self.day.stage = Stage::Summary { since: since + 1 };
                if since >= seconds(1.0) && (newly.a || newly.start) {
                    self.start_day(self.day.number + 1, events);
                }
            }
        }
        self.toast_for(events);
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
        let taking = self
            .boats
            .iter()
            .filter(|b| matches!(b.phase, Phase::Arriving | Phase::AtBerth))
            .count();
        if taking > 1 {
            return Err(format!("{taking} boats are at or coming into the one berth"));
        }
        let berth = self.berth();
        if berth.is_none()
            && let Hands::Line { line } = w.hands
        {
            return Err(format!("the worker holds line {line} with no boat at the berth"));
        }
        for (k, boat) in self.boats.iter().enumerate() {
            if boat.tank > boat.tank_full + 0.001 || boat.tank < 0.0 {
                return Err(format!(
                    "boat {} has {:.2} litres in a tank of {:.2}",
                    boat.id, boat.tank, boat.tank_full
                ));
            }
            for (i, line) in boat.lines.iter().enumerate() {
                let held = berth == Some(k) && w.hands == Hands::Line { line: i };
                let in_hand = matches!(line.state, LineState::Carried | LineState::Wrapping { .. });
                if held != in_hand {
                    return Err(format!(
                        "boat {} line {i} is {:?} but the worker's hands are {:?}",
                        boat.id, line.state, w.hands
                    ));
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
        if !self.day.working() && !self.boats.is_empty() {
            return Err(format!("the day is over with {} boats still in sight", self.boats.len()));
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
        matches!(event, Event::DayEnded { .. })
    }

    fn save(&self) -> Option<Save> {
        Some(Save::of(&self.kept()))
    }

    fn load(seed: u64, tuning: Tuning, save: &Save) -> Result<Self, String> {
        let kept: Kept = save.read()?;
        if kept.day == 0 {
            return Err("the save names day 0, and days start at 1".to_string());
        }
        let mut world = World::morning(seed, tuning, kept.day);
        world.ledger.money = kept.money;
        world.mastery = kept.mastery;
        Ok(world)
    }
}
