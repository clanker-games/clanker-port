//! The port board: the harbor master's desk, worked with the mouse or the
//! keys. Enter opens it during the day, which pauses the day, and at the
//! day's summary. Its three tabs are the day's ships (call a waiting ship in
//! next), the crew (hire and let go) and building.
//!
//! The board's geometry is here once, for drawing and for the mouse alike:
//! [`targets`] lists what can be clicked and where.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::World;
use crate::boat::{self, Phase as BoatPhase};
use crate::crew;
use crate::day::{self, Stage};
use crate::mastery::Job;
use crate::port::{Build, Project};
use crate::quay::Phase as CoasterPhase;
use crate::scene::pal;
use crate::seconds;
use crate::terminal::Phase as FeederPhase;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tab {
    Ships,
    Crew,
    Build,
    /// The day's figures in full (M27), which the evening summary has no
    /// room for once the port has many jobs.
    Day,
    /// The ladder of goals (M35): those met, the one being worked towards,
    /// and those to come.
    Goals,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Ships, Tab::Crew, Tab::Build, Tab::Day, Tab::Goals];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Ships => "Ships",
            Tab::Crew => "Crew",
            Tab::Build => "Build",
            Tab::Day => "Day",
            Tab::Goals => "Goals",
        }
    }

    pub fn index(self) -> usize {
        Tab::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }
}

/// The board while it is open: the tab shown, the row picked, the first
/// row in view when the list is longer than the board, and the job whose
/// guide card is open over it, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub tab: Tab,
    pub pick: usize,
    pub top: usize,
    #[serde(default)]
    pub how: Option<Job>,
}

impl Board {
    pub fn open(tab: Tab) -> Board {
        Board { tab, pick: 0, top: 0, how: None }
    }
}

/// What a row's button does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Bring a ship waiting at anchor in next.
    CallIn { coaster: bool, id: u32 },
    /// Hire the hand on offer, or let the one hired go.
    Hire(Job),
    /// The same, for the east berth's crane or tractor.
    HireEast(Job),
    /// The same, for a further forklift or reach stacker, the first 0.
    HireUnit { job: Job, east: bool, unit: u8 },
    /// Pick the next berth for a ship at the outer anchorage, and call it
    /// in next.
    Pick(u32),
    /// Send the one crane driver or trucker to the other berth, from
    /// tomorrow.
    Move(Job),
    Buy(Project),
    /// Take the shipping line's contract on offer.
    Take,
    /// Take the rail freight firm's haulage deal on offer.
    TakeFreight,
    /// Open a job's guide: how it is done and what counts toward mastery.
    How(Job),
}

/// One row of a tab: its text in columns, its button's label, what the button
/// does (None when it cannot be pressed now), and a line about it for the
/// bottom of the board.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub cells: Vec<(f32, String, Color)>,
    pub label: String,
    pub act: Option<Act>,
    pub detail: String,
}

/// Something on the board or the summary the mouse can click.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Tab(Tab),
    Close,
    /// The list scrolled up or down a row.
    Up,
    Down,
    /// Row `k` of the tab, counted from the first in the list, not in view.
    Row(usize),
    /// Row `k`'s button.
    Button(usize),
    /// The summary's buttons.
    OpenBoard,
    NextDay,
}

pub const PANEL: Rect = Rect { x: 2.0, y: 12.0, w: 316.0, h: 157.0 };
const TAB_Y: f32 = 26.0;
const TAB_W: f32 = 46.0;
const CLOSE: Rect = Rect { x: 258.0, y: TAB_Y, w: 54.0, h: 12.0 };
const ROW_Y: f32 = 44.0;
const ROW_H: f32 = 10.0;
/// Rows in view at once.
pub const VISIBLE: usize = 10;
const BUTTON_X: f32 = 248.0;
const BUTTON_W: f32 = 64.0;
const DETAIL_Y: f32 = 152.0;
const UP: Rect = Rect { x: 276.0, y: 149.0, w: 16.0, h: 12.0 };
const DOWN: Rect = Rect { x: 296.0, y: 149.0, w: 16.0, h: 12.0 };
/// A job's guide card, over the board, and its button back to the board.
const CARD: Rect = Rect { x: 8.0, y: 30.0, w: 304.0, h: 132.0 };
pub const CARD_BACK: Rect = Rect { x: 128.0, y: 146.0, w: 64.0, h: 12.0 };

/// The summary's two buttons.
pub const SUMMARY_BOARD: Rect = Rect { x: 52.0, y: 159.0, w: 110.0, h: 13.0 };
pub const SUMMARY_NEXT: Rect = Rect { x: 170.0, y: 159.0, w: 98.0, h: 13.0 };

fn tab_rect(tab: Tab) -> Rect {
    Rect::new(8.0 + tab.index() as f32 * (TAB_W + 3.0), TAB_Y, TAB_W, 12.0)
}

fn row_rect(slot: usize) -> Rect {
    Rect::new(PANEL.x + 4.0, ROW_Y + slot as f32 * ROW_H, PANEL.w - 8.0, ROW_H)
}

fn button_rect(slot: usize) -> Rect {
    Rect::new(BUTTON_X, ROW_Y + slot as f32 * ROW_H, BUTTON_W, ROW_H - 1.0)
}

/// Everything that can be clicked now, the buttons before the rows they sit
/// on, so the first that holds the pointer is the one clicked.
pub fn targets(world: &World) -> Vec<(Rect, Target)> {
    let Some(board) = world.board else {
        return match world.day.stage {
            Stage::Summary { .. } => vec![(SUMMARY_BOARD, Target::OpenBoard), (SUMMARY_NEXT, Target::NextDay)],
            Stage::Working => Vec::new(),
        };
    };
    if board.how.is_some() {
        return vec![(CARD_BACK, Target::Close)];
    }
    let mut out: Vec<(Rect, Target)> = Tab::ALL.iter().map(|t| (tab_rect(*t), Target::Tab(*t))).collect();
    out.push((CLOSE, Target::Close));
    let rows = rows(world, board.tab);
    if rows.len() > VISIBLE {
        out.push((UP, Target::Up));
        out.push((DOWN, Target::Down));
    }
    for (slot, k) in (board.top..rows.len().min(board.top + VISIBLE)).enumerate() {
        if !rows[k].label.is_empty() {
            out.push((button_rect(slot), Target::Button(k)));
        }
    }
    for (slot, k) in (board.top..rows.len().min(board.top + VISIBLE)).enumerate() {
        out.push((row_rect(slot), Target::Row(k)));
    }
    out
}

/// What the pointer is over, if anything.
pub fn target_at(world: &World, pointer: Option<(i32, i32)>) -> Option<Target> {
    let (x, y) = pointer?;
    let at = vec2(x as f32 + 0.5, y as f32 + 0.5);
    targets(world).into_iter().find(|(rect, _)| rect.contains(at)).map(|(_, t)| t)
}

/// The middle of a target, for tests and scripts that click it.
pub fn centre(world: &World, target: Target) -> Option<(i32, i32)> {
    let (rect, _) = targets(world).into_iter().find(|(_, t)| *t == target)?;
    Some(((rect.x + rect.w / 2.0) as i32, (rect.y + rect.h / 2.0) as i32))
}

/// The rows of a tab.
pub fn rows(world: &World, tab: Tab) -> Vec<Row> {
    match tab {
        Tab::Ships => ships(world),
        Tab::Crew => crew_rows(world),
        Tab::Build => build_rows(world),
        Tab::Day => day_rows(world),
        Tab::Goals => goal_rows(world),
    }
}

/// The day's ships: those in sight first, as they are the ones to act on,
/// then those still due, then those gone.
fn ships(world: &World) -> Vec<Row> {
    let tuning = &world.tuning;
    let mut out = Vec::new();
    let row = |kind: &str, name: &str, state: String, tone: Color| -> Vec<(f32, String, Color)> {
        // Columns wide enough for the longest names, "Neo" for short.
        let kind = if kind == "Neo-Panamax" { "Neo" } else { kind };
        vec![(8.0, kind.to_string(), pal::YARD_LIT), (70.0, name.to_string(), pal::HULL_LIT), (186.0, state, tone)]
    };
    out.extend(contract_row(world));
    out.extend(freight_row(world));
    let first_boat = world.boats.iter().find(|b| b.phase == BoatPhase::Waiting).map(|b| b.id);
    for b in &world.boats {
        let (state, tone, detail) = match b.phase {
            BoatPhase::Waiting => {
                let detail = format!("Waited {}s of {}s.", b.waited / 60, tuning.day.patience as u32);
                ("Waiting".to_string(), pal::YELLOW, detail)
            }
            BoatPhase::Arriving => ("Coming in".to_string(), pal::HULL_LIT, "On its way to the berth.".to_string()),
            BoatPhase::AtBerth => ("At berth".to_string(), pal::GREEN, boat_wants(b)),
            BoatPhase::Departing if b.served => {
                ("Leaving".to_string(), pal::HULL_LIT, "Worked, it pays as it goes.".to_string())
            }
            BoatPhase::Departing => ("Gave up".to_string(), pal::RED, "It gave up waiting.".to_string()),
        };
        let waiting = b.phase == BoatPhase::Waiting;
        let (label, act) = waiting_button(waiting, first_boat == Some(b.id), false, b.id);
        out.push(Row { cells: row("Boat", &b.name, state, tone), label, act, detail });
    }
    let first_coaster = world.quay.coasters.iter().find(|c| c.phase == CoasterPhase::Waiting).map(|c| c.id);
    for c in &world.quay.coasters {
        let (state, tone, detail) = match c.phase {
            CoasterPhase::Waiting => {
                let detail = format!("Waited {}s of {}s.", c.waited / 60, tuning.coaster.patience as u32);
                ("Waiting".to_string(), pal::YELLOW, detail)
            }
            CoasterPhase::Arriving => ("Coming in".to_string(), pal::HULL_LIT, "On its way alongside.".to_string()),
            CoasterPhase::Unlashing => {
                let left = c.locks.iter().filter(|l| !l.free).count();
                ("Alongside".to_string(), pal::GREEN, format!("{left} locks still on."))
            }
            CoasterPhase::Unloading => {
                ("Alongside".to_string(), pal::GREEN, format!("{} pallets aboard.", c.aboard()))
            }
            CoasterPhase::Departing if c.served => {
                ("Leaving".to_string(), pal::HULL_LIT, "Worked, it pays as it goes.".to_string())
            }
            CoasterPhase::Departing => ("Gave up".to_string(), pal::RED, "It gave up waiting.".to_string()),
        };
        let waiting = c.phase == CoasterPhase::Waiting;
        let (label, act) = waiting_button(waiting, first_coaster == Some(c.id), true, c.id);
        out.push(Row { cells: row("Coaster", &c.name, state, tone), label, act, detail });
    }
    let working = world.day.working();
    for (k, f) in world.harbor.anchored.iter().enumerate() {
        let since = world.harbor.since.get(k).map_or_else(String::new, |at| day::time_at(*at, tuning));
        let clock = world.day.clock;
        let line = line_of(world, f.id);
        let by = day::time_at(f.window, tuning);
        let (state, tone, detail) = if clock > f.window {
            let cut = (crate::terminal::late_cut(clock - f.window, tuning) * 100.0).round();
            let detail = match line {
                Some(name) => format!("{name}'s. Late since {by}."),
                None => format!("Late since {by}: it pays {cut}% less."),
            };
            ("Late".to_string(), pal::RED, detail)
        } else {
            let detail = match line {
                Some(name) => format!("{name}'s. Berth it by {by}."),
                None => format!("Anchored {since}. Wants a berth by {by}."),
            };
            ("Waiting".to_string(), pal::YELLOW, detail)
        };
        let act = working.then_some(Act::Pick(f.id));
        let mut cells = row(f.class.name(), &f.name, state, tone);
        if line.is_some() {
            // The line's ships are marked by their name in the line's yellow.
            cells[1].2 = pal::YELLOW;
        }
        out.push(Row { cells, label: f.pick.name().to_string(), act, detail });
    }
    let east = world.east.feeders.iter().map(|f| (f, true));
    for (f, at_east) in world.terminal.feeders.iter().map(|f| (f, false)).chain(east) {
        let (state, tone, detail) = match f.phase {
            FeederPhase::Arriving => ("Coming in".to_string(), pal::HULL_LIT, "On its way alongside.".to_string()),
            FeederPhase::Alongside => ("Alongside".to_string(), pal::GREEN, format!("{} boxes aboard.", f.left())),
            FeederPhase::Departing => ("Leaving".to_string(), pal::HULL_LIT, "It paid as it left.".to_string()),
            FeederPhase::Channel => ("Pilot".to_string(), pal::YELLOW, "It waits for a pilot to bring it in.".to_string()),
            FeederPhase::Turning => ("Tug".to_string(), pal::YELLOW, "It waits for the tug, off its berth.".to_string()),
        };
        let detail = if at_east { format!("East berth. {detail}") } else { detail };
        out.push(Row { cells: row(f.class.name(), &f.name, state, tone), label: String::new(), act: None, detail });
    }
    let mut due: Vec<(u32, &str)> = world.day.schedule.iter().map(|at| (*at, "Boat")).collect();
    due.extend(world.quay.due.iter().map(|at| (*at, "Coaster")));
    due.extend(world.terminal.due.iter().map(|at| (*at, "Feeder")));
    let big = if world.terminal.neo_day { "Neo-Panamax" } else { "Panamax" };
    due.extend(world.terminal.big_due.iter().map(|at| (*at, big)));
    due.extend(world.harbor.due.iter().map(|(at, class)| (*at, class.name())));
    due.sort();
    for (at, kind) in due {
        let time = day::time_at(at, tuning);
        out.push(Row {
            cells: row(kind, "-", format!("Due {time}"), pal::YARD_LIT),
            label: String::new(),
            act: None,
            detail: format!("Due at {time}."),
        });
    }
    for gone in &world.day.stats.log {
        let kind = if gone.feeder {
            "Feeder"
        } else if gone.coaster {
            "Coaster"
        } else {
            "Boat"
        };
        let (state, tone, detail) = match gone.paid {
            Some(amount) => (format!("Paid ${amount}"), pal::GREEN, format!("It paid ${amount}.")),
            None => ("Gave up".to_string(), pal::RED, "It gave up waiting.".to_string()),
        };
        out.push(Row { cells: row(kind, &gone.name, state, tone), label: String::new(), act: None, detail });
    }
    if out.is_empty() {
        out.push(Row {
            cells: vec![(8.0, "No ships today.".to_string(), pal::YARD_LIT)],
            label: String::new(),
            act: None,
            detail: String::new(),
        });
    }
    out
}

/// The running contract's line's name, if ship `id` is one of its.
fn line_of(world: &World, id: u32) -> Option<&'static str> {
    let c = &world.port.contracts;
    c.is_line_ship(id).then(|| c.running.as_ref().map(|r| r.name())).flatten()
}

/// The shipping line's contract on offer, running, or just settled, at the
/// top of the Ships tab once the east berth is open.
fn contract_row(world: &World) -> Option<Row> {
    use crate::contracts::{NAMES, Settled};
    let c = &world.port.contracts;
    let cells = |name: &str, state: String, tone: Color| {
        vec![(8.0, "Line".to_string(), pal::YARD_LIT), (70.0, name.to_string(), pal::HULL_LIT), (186.0, state, tone)]
    };
    if let Some(run) = &c.running {
        let day = world.day.number;
        let (state, detail) = if day < run.from {
            ("Tomorrow".to_string(), format!("Days {} to {} all on time: +${}", run.from, run.to, run.bonus))
        } else {
            (
                format!("Day {} of {}", day + 1 - run.from, run.days),
                format!("{} on time. To day {}: +${}", run.on_time, run.to, run.bonus),
            )
        };
        return Some(Row { cells: cells(run.name(), state, pal::YELLOW), label: String::new(), act: None, detail });
    }
    if let Some(settled) = c.settled {
        let (line, state, tone, detail) = match settled {
            Settled::Kept { line, bonus } => (line, format!("Kept +${bonus}"), pal::GREEN, "All on time: the bonus is paid.".to_string()),
            Settled::Lost { line, forfeit } => (line, format!("Lost -${forfeit}"), pal::RED, "One of its ships was late.".to_string()),
        };
        return Some(Row { cells: cells(NAMES[line % NAMES.len()], state, tone), label: String::new(), act: None, detail });
    }
    let offer = c.offer.as_ref()?;
    let days = offer.days;
    let detail = format!("Its ships on time, {days} day{}. -${}", if days == 1 { "" } else { "s" }, offer.forfeit);
    Some(Row { cells: cells(offer.name(), format!("+${}", offer.bonus), pal::HULL_LIT), label: "Take".to_string(), act: Some(Act::Take), detail })
}

/// The rail freight firm's haulage deal on offer, running, or just settled,
/// under the line's contract once the railhead is built.
fn freight_row(world: &World) -> Option<Row> {
    use crate::contracts::{FIRMS, Settled};
    let h = &world.port.haulage;
    let cells = |name: &str, state: String, tone: Color| {
        vec![(8.0, "Rail".to_string(), pal::YARD_LIT), (70.0, name.to_string(), pal::HULL_LIT), (186.0, state, tone)]
    };
    if let Some(run) = &h.running {
        let day = world.day.number;
        let (state, detail) = if day < run.from {
            ("Tomorrow".to_string(), format!("{} by rail each day {} to {}: +${}", run.boxes, run.from, run.to, run.bonus))
        } else {
            (
                format!("{} of {} today", world.day.stats.railed.min(run.boxes), run.boxes),
                format!("Day {} of {}. To day {}: +${}", day + 1 - run.from, run.days, run.to, run.bonus),
            )
        };
        return Some(Row { cells: cells(run.name(), state, pal::YELLOW), label: String::new(), act: None, detail });
    }
    if let Some(settled) = h.settled {
        let (firm, state, tone, detail) = match settled {
            Settled::Kept { line, bonus } => (line, format!("Kept +${bonus}"), pal::GREEN, "All days met: the bonus is paid.".to_string()),
            Settled::Lost { line, forfeit } => (line, format!("Lost -${forfeit}"), pal::RED, "A day railed too few boxes.".to_string()),
        };
        return Some(Row { cells: cells(FIRMS[firm % FIRMS.len()], state, tone), label: String::new(), act: None, detail });
    }
    let offer = h.offer.as_ref()?;
    let days = offer.days;
    let detail = format!("{} by rail a day, {days} day{}. Short -${}", offer.boxes, if days == 1 { "" } else { "s" }, offer.forfeit);
    Some(Row { cells: cells(offer.name(), format!("+${}", offer.bonus), pal::HULL_LIT), label: "Take".to_string(), act: Some(Act::TakeFreight), detail })
}

/// A waiting ship's button: Call in, or Next for the one that comes next
/// anyway; nothing for a ship that is not waiting.
fn waiting_button(waiting: bool, first: bool, coaster: bool, id: u32) -> (String, Option<Act>) {
    match (waiting, first) {
        (false, _) => (String::new(), None),
        (true, true) => ("Next".to_string(), None),
        (true, false) => ("Call in".to_string(), Some(Act::CallIn { coaster, id })),
    }
}

/// What a boat at the berth still wants, in a line.
fn boat_wants(b: &boat::Boat) -> String {
    let mut wants = Vec::new();
    if !b.moored() {
        wants.push("lines".to_string());
    }
    if b.needs_fuel() {
        wants.push("fuel".to_string());
    }
    let stores = b.stores_left().len();
    if stores > 0 {
        wants.push(format!("{stores} stores"));
    }
    if wants.is_empty() { "Ready to cast off.".to_string() } else { format!("Wants {}.", wants.join(", ")) }
}

/// Each job: your mastery, who is hired or on offer, and the hire button.
fn crew_rows(world: &World) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for job in world.port.jobs() {
        // Each further forklift or stacker has its own driver.
        rows.extend((0..crew::units(&world.port, job, false)).map(|unit| crew_row(world, job, false, unit)));
    }
    // The east berth has its own crane driver and trucker.
    if world.port.east_open() {
        for job in crew::east_jobs(&world.port) {
            rows.extend((0..crew::units(&world.port, job, true)).map(|unit| crew_row(world, job, true, unit)));
        }
        // The one hand of a job can go to the other berth.
        for job in crew::east_jobs(&world.port) {
            let hands: Vec<&crew::Hand> = world.crew.iter().filter(|h| h.job == job).collect();
            if let [hand] = hands[..] {
                let (to, berth) = if hand.east { ("W", "box") } else { ("E", "east") };
                rows.push(Row {
                    cells: vec![
                        (8.0, format!("{} to {to}", job.name()), pal::HULL_LIT),
                        (128.0, hand.name.clone(), pal::GREEN),
                    ],
                    label: "Move".to_string(),
                    act: Some(Act::Move(job)),
                    detail: format!("{} works the {berth} berth from tomorrow.", hand.name),
                });
            }
        }
    }
    rows
}

/// A job's row: at the east berth if `east`, for machine `unit` of its kind.
fn crew_row(world: &World, job: Job, east: bool, unit: u8) -> Row {
    let tuning = &world.tuning;
    let working = world.day.working();
    let name = match (east, unit) {
        (false, 0) => job.name().to_string(),
        (true, 0) => format!("{} E", job.name()),
        (false, _) => format!("{} {}", job.name(), unit + 1),
        (true, _) => format!("{} E{}", job.name(), unit + 1),
    };
    let hire = match (east, unit) {
        (false, 0) => Act::Hire(job),
        (true, 0) => Act::HireEast(job),
        _ => Act::HireUnit { job, east, unit },
    };
    let level = world.mastery.level(job, tuning);
    let mut cells = vec![(8.0, name, pal::HULL_LIT), (80.0, crate::hud::stars(level), pal::YELLOW)];
    let post = |hand: &crew::Hand| hand.job == job && hand.east == east && hand.unit == unit;
    let hired = world.crew.iter().find(|hand| post(hand));
    let at_work = world.hires.iter().any(|hire| post(&hire.hand));
    let offer = crew::on_offer(job, east, unit, world.day.number, tuning);
    let can = crew::can_hire(level);
    let (hand, tone) = match hired {
        Some(hand) => (hand, pal::GREEN),
        None => (&offer, if can { pal::HULL_LIT } else { pal::YARD_DARK }),
    };
    if hired.is_some() || can {
        cells.push((128.0, hand.name.clone(), tone));
        cells.push((168.0, format!("{}%", (hand.care * 100.0).round()), tone));
        cells.push((208.0, format!("${}", hand.wage), tone));
    }
    let (label, act, detail) = match hired {
        Some(hand) if working && !at_work => {
            ("Let go".to_string(), Some(hire), format!("{} starts tomorrow.", hand.name))
        }
        Some(hand) => {
            let days = if hand.days == 1 { "1 day".to_string() } else { format!("{} days", hand.days) };
            let detail = if hand.days == 0 {
                format!("{}, care {}%, ${} a day.", hand.name, (hand.care * 100.0).round(), hand.wage)
            } else if hand.care >= tuning.crew.care_top {
                format!("{}, {days} here, as steady as any.", hand.name)
            } else {
                format!("{}, {days} here, steadier each day.", hand.name)
            };
            ("Let go".to_string(), Some(hire), detail)
        }
        None if can => {
            let detail = if working && at_work {
                "Leaves tonight.".to_string()
            } else {
                format!("{} would start tomorrow.", offer.name)
            };
            ("Hire".to_string(), Some(hire), detail)
        }
        // Not yet mastered: its button opens its guide.
        None => {
            let detail = match world.mastery.progress(job, tuning) {
                (done, Some(next)) => format!("Master it to hire: {done}/{next} jobs."),
                (_, None) => "Master it to hire.".to_string(),
            };
            ("How?".to_string(), Some(Act::How(job)), detail)
        }
    };
    Row { cells, label, act, detail }
}

/// The day's figures, so far or at its end: the boats, and the coasters,
/// ships, pallets and boxes once the port works them, the money, and the
/// port's name. Nothing to press.
fn day_rows(world: &World) -> Vec<Row> {
    let s = &world.day.stats;
    let port = &world.port;
    let row = |label: &str, middle: String, right: String, detail: &str| Row {
        // The middle column sits further right than on the other tabs, past
        // the longest label.
        cells: vec![(8.0, label.to_string(), pal::YARD_LIT), (82.0, middle, pal::HULL_LIT), (186.0, right, pal::HULL_LIT)],
        label: String::new(),
        act: None,
        detail: detail.to_string(),
    };
    let mut out = vec![row("Boats", format!("served {}", s.served), format!("lost {}", s.lost), "Fishing boats at the pier.")];
    if port.quay_open() || s.coasters > 0 {
        out.push(row("Coasters", format!("worked {}", s.coasters), String::new(), "Coasters at the small quay."));
        let out_by = if port.build(Project::Warehouse) == Build::Done { format!("trucked {}", s.warehoused) } else { String::new() };
        out.push(row("Pallets", format!("in yard {}", s.pallets), out_by, "Pallets set down; out by truck."));
    }
    let ships = s.log.iter().filter(|l| l.feeder);
    let (paid, lost) = ships.fold((0, 0), |(p, l), ship| if ship.paid.is_some() { (p + 1, l) } else { (p, l + 1) });
    if port.terminal_open() || paid + lost > 0 {
        out.push(row("Ships", format!("worked {paid}"), format!("lost {lost}"), "Feeders and big ships."));
        out.push(row("Boxes", format!("in yard {}", s.boxes), String::new(), "Boxes set in their rows."));
    }
    if port.build(Project::Gate) == Build::Done || s.trucked + s.railed > 0 {
        out.push(row("Out", format!("road {}", s.trucked), format!("rail {}", s.railed), "Boxes away by truck and train."));
    }
    if s.repairs > 0 {
        out.push(row("Cranes", format!("fixed {}", s.repairs), String::new(), "Broken cranes fixed today."));
    }
    if s.fires + s.burnt > 0 {
        out.push(row("Fires", format!("out {}", s.fires), format!("lost {}", s.burnt), "Yard fires put out, and boxes lost."));
    }
    if port.checks() || s.checks > 0 {
        out.push(row("Gate", format!("checked {}", s.checks), format!("caught {}", s.caught), "Passes checked; forged ones caught."));
    }
    if port.bunkers() || s.bunkered > 0 {
        out.push(row("Fuel", format!("ships {}", s.bunkered), String::new(), "Ships fuelled from the barge."));
    }
    if port.ferries() || s.cars + s.cars_lost > 0 {
        out.push(row("Cars", format!("parked {}", s.cars), format!("by crew {}", s.cars_lost), "Cars off the ferry, parked."));
    }
    if port.market() || s.crates > 0 {
        out.push(row("Fish", format!("crates {}", s.crates), String::new(), "Crates of fish sold at the stall."));
    }
    if port.moorings() || s.rides > 0 {
        out.push(row("Launch", format!("rides {}", s.rides), format!("missed {}", s.rides_lost), "Yacht owners run to and fro."));
    }
    if port.yard() || s.sorted + s.rough > 0 {
        out.push(row("Yard", format!("sorted {}", s.sorted), format!("rough {}", s.rough), "Wagons sent to their right track."));
    }
    out.push(row("Earned", format!("${}", s.earned), String::new(), "Paid for the day's work."));
    out.push(row("Wages", format!("-${}", s.wages), String::new(), "Paid to the crew at day's end."));
    if s.built > 0 {
        out.push(row("Building", format!("-${}", s.built), String::new(), "Spent on the Build tab today."));
    }
    if s.damaged > 0 || s.spilled > 0 || s.parted > 0 {
        out.push(row(
            "Mishaps",
            format!("damaged {}", s.damaged),
            format!("spilled {} L", s.spilled),
            &format!("Lines parted: {}.", s.parted),
        ));
    }
    let stars = crate::reputation::stars(port.reputation.0);
    out.push(row("Name", format!("{stars} star{}", if stars == 1 { "" } else { "s" }), String::new(), "What skippers and lines say."));
    out
}

/// The goals in order: those met ticked, the one being worked towards with
/// how far along it is, those to come dim. Nothing to press.
fn goal_rows(world: &World) -> Vec<Row> {
    let met = world.port.goals as usize;
    crate::goals::Goal::ALL
        .iter()
        .enumerate()
        .map(|(k, goal)| {
            let (have, need) = goal.progress(world);
            let (mark, color, state) = if k < met {
                ("+", pal::GREEN, "Done".to_string())
            } else if k == met {
                (">", pal::YELLOW, if need > 1 { format!("{}/{need}", have.min(need)) } else { "Now".to_string() })
            } else {
                (" ", pal::YARD_DARK, String::new())
            };
            let name_color = if k <= met { pal::HULL_LIT } else { pal::YARD_LIT };
            let cells = vec![
                (8.0, mark.to_string(), color),
                (20.0, goal.name().to_string(), name_color),
                (172.0, format!("${}", goal.reward()), name_color),
                (248.0, state, color),
            ];
            Row { cells, label: String::new(), act: None, detail: goal.how().to_string() }
        })
        .collect()
}

/// Each project: its cost, how long it takes, and the build button.
fn build_rows(world: &World) -> Vec<Row> {
    let tuning = &world.tuning;
    Project::ALL
        .iter()
        .map(|project| {
            let project = *project;
            let days = project.days(tuning);
            let plural = |n: u32| if n == 1 { "" } else { "s" };
            let cells = vec![
                (8.0, project.name().to_string(), pal::HULL_LIT),
                (128.0, format!("${}", project.cost(tuning)), pal::HULL_LIT),
                (184.0, format!("{days} day{}", plural(days)), pal::YARD_LIT),
            ];
            let why = world.port.cannot_buy(project, world.ledger.money, tuning);
            let (label, act, detail) = match (world.port.build(project), why) {
                (Build::Done, _) => ("Built".to_string(), None, project.done_text().to_string()),
                (Build::Building { mornings }, _) => {
                    ("Building".to_string(), None, format!("Ready in {mornings} day{}.", plural(mornings)))
                }
                (Build::Not, None) => {
                    ("Build".to_string(), Some(Act::Buy(project)), format!("Ready in {days} day{}.", plural(days)))
                }
                (Build::Not, Some(why)) => ("Build".to_string(), None, why.to_string()),
            };
            Row { cells, label, act, detail }
        })
        .collect()
}

/// The board's line along the bottom: at most 39 characters.
pub fn hint(board: &Board) -> String {
    if board.how.is_some() {
        return "Z or X: back to the board.".to_string();
    }
    match board.tab {
        Tab::Ships => "Z: call in or pick berth. X: close.",
        Tab::Crew => "Z: hire, let go, or how. X: close.",
        Tab::Build => "Z: build. Left/right: tab. X: close.",
        Tab::Day => "The day so far. Left/right: tab.",
        Tab::Goals => "One goal at a time. Left/right: tab.",
    }
    .to_string()
}

/// Keeps the pick on a row and in view.
pub fn settle(board: &mut Board, rows: usize) {
    let rows = rows.max(1);
    board.pick = board.pick.min(rows - 1);
    if board.pick < board.top {
        board.top = board.pick;
    }
    if board.pick >= board.top + VISIBLE {
        board.top = board.pick + 1 - VISIBLE;
    }
    board.top = board.top.min(rows.saturating_sub(VISIBLE));
}

/// Whether the summary's buttons take a press yet: not as it opens.
pub fn summary_ready(world: &World) -> bool {
    matches!(world.day.stage, Stage::Summary { since } if since >= seconds(1.0))
}

/// The port's reputation as five small stars, lit up to its count (M22).
pub fn reputation_stars(world: &World, at: Vec2, d: &mut DrawList) {
    let lit = crate::reputation::stars(world.port.reputation.0);
    // A five-pixel star: a point, arms, a body and two feet.
    const STAR: [(f32, f32, f32); 6] =
        [(2.0, 0.0, 1.0), (2.0, 1.0, 1.0), (0.0, 2.0, 5.0), (1.0, 3.0, 3.0), (1.0, 4.0, 1.0), (3.0, 4.0, 1.0)];
    for k in 0..5u32 {
        let x = at.x + k as f32 * 8.0;
        let (color, kind) = if k < lit { (pal::YELLOW, "rep_star") } else { (pal::IRON, "rep_star_off") };
        for (dx, dy, w) in STAR {
            d.rect(Rect::new(x + dx, at.y + dy, w, 1.0), color).tag(kind, k);
        }
    }
}

pub fn draw(world: &World, board: &Board, d: &mut DrawList) {
    d.camera(Vec2::ZERO);
    let hover = target_at(world, world.prev_input.pointer);
    d.rect(Rect::new(0.0, 11.0, 320.0, 169.0), pal::INK).blend(Blend::Darker).tag("board", 0);
    crate::hud::frame(d, PANEL, "board", 0);
    // A title band inside the frame.
    d.rect(Rect::new(PANEL.x + 4.0, PANEL.y + 2.0, PANEL.w - 8.0, 10.0), pal::NIGHT).tag("board", 0);
    d.text(vec2(8.0, 15.0), "PORT BOARD", pal::YELLOW).tag("board", 1);
    reputation_stars(world, vec2(100.0, 15.0), d);
    let note = if world.day.working() { "Day paused" } else { "Day over" };
    d.text(vec2(PANEL.right() - 6.0 - 8.0 * note.len() as f32, 15.0), note, pal::YARD_LIT).tag("board", 1);
    for tab in Tab::ALL {
        let on = tab == board.tab;
        button(d, tab_rect(tab), tab.name(), on, true, hover == Some(Target::Tab(tab)), 2);
    }
    button(d, CLOSE, "Close", false, true, hover == Some(Target::Close), 2);
    let rows = rows(world, board.tab);
    for (slot, k) in (board.top..rows.len().min(board.top + VISIBLE)).enumerate() {
        let row = &rows[k];
        let r = row_rect(slot);
        if k == board.pick {
            d.rect(r, pal::NIGHT).tag("board_pick", k as u32);
            d.rect(Rect::new(r.x, r.y, 2.0, r.h), pal::YELLOW).tag("board_pick", k as u32);
        }
        for (x, text, color) in &row.cells {
            cell(d, vec2(*x, r.y + 1.0), text, *color, k as u32);
        }
        if !row.label.is_empty() {
            let over = hover == Some(Target::Button(k));
            button(d, button_rect(slot), &row.label, false, row.act.is_some(), over, 3);
        }
    }
    if let Some(row) = rows.get(board.pick) {
        d.text(vec2(8.0, DETAIL_Y), &row.detail, pal::HULL_LIT).tag("board", 4);
    }
    if rows.len() > VISIBLE {
        button(d, UP, "^", false, board.top > 0, hover == Some(Target::Up), 5);
        button(d, DOWN, "v", false, board.top + VISIBLE < rows.len(), hover == Some(Target::Down), 5);
    }
    if let Some(job) = board.how {
        guide(world, job, hover == Some(Target::Close), d);
    }
}

/// A cell of a row: its text, but for the marks that have an icon, a level's
/// stars, a goal met and the one you are on.
fn cell(d: &mut DrawList, at: Vec2, text: &str, color: Color, id: u32) {
    use crate::hud::{Icon, icon, star_row};
    match text {
        "+" => icon(d, Icon::Done, at, "board_row", id),
        ">" => icon(d, Icon::Here, at, "board_row", id),
        _ if text.starts_with('[') && text.ends_with(']') && text.len() == 5 => {
            star_row(d, text.matches('#').count() as u8, at + vec2(8.0, 0.0), "board_row", id);
        }
        _ => d.text(at, text, color).tag("board_row", id),
    }
}

/// A job's guide card: its hand's name, how the job is done, what counts as
/// clean work, and how far your mastery has come.
fn guide(world: &World, job: Job, hover: bool, d: &mut DrawList) {
    let r = CARD;
    crate::hud::frame(d, r, "guide", 0);
    d.rect(Rect::new(r.x + 2.0, r.y + 2.0, r.w - 4.0, r.h - 4.0), pal::NIGHT).tag("guide", 0);
    let title = job.hand_name().to_uppercase();
    d.text(vec2(r.x + 8.0, r.y + 4.0), &title, pal::YELLOW).tag("guide", 1);
    let level = world.mastery.level(job, &world.tuning);
    crate::hud::star_row(d, level, vec2(r.right() - 34.0, r.y + 5.0), "guide", 1);
    d.line(vec2(r.x + 8.0, r.y + 15.0), vec2(r.right() - 9.0, r.y + 15.0), pal::PLANK).tag("guide", 0);
    // The lines from "Counts:" on, what mastery counts, stand out.
    let lines = job.guide();
    let counts = lines.iter().position(|l| l.starts_with("Counts:")).unwrap_or(lines.len());
    for (k, line) in lines.iter().enumerate() {
        let colour = if k >= counts { pal::GREEN_LIT } else { pal::HULL_LIT };
        d.text(vec2(r.x + 8.0, r.y + 19.0 + 10.0 * k as f32), *line, colour).tag("guide", 2);
    }
    let progress = match world.mastery.progress(job, &world.tuning) {
        (done, Some(next)) => format!("Clean jobs {done}/{next} to level {}.", level + 1),
        (_, None) => "Mastered: you can hire for it.".to_string(),
    };
    d.text(vec2(r.x + 8.0, r.y + 25.0 + 10.0 * lines.len() as f32), &progress, pal::FOAM).tag("guide", 3);
    button(d, CARD_BACK, "Back", false, true, hover, 6);
}

/// A button: lit when `on` (the tab shown), dim when it cannot be pressed,
/// outlined brighter under the pointer.
pub fn button(d: &mut DrawList, r: Rect, label: &str, on: bool, live: bool, hover: bool, id: u32) {
    let fill = if on { pal::PLANK } else if live { pal::IRON_DARK } else { pal::INK };
    let edge = if hover && live { pal::YELLOW } else if live { pal::PLANK_LIT } else { pal::YARD_DARK };
    let text = if live { pal::HULL_LIT } else { pal::YARD_DARK };
    d.rect(r, fill).tag("board_button", id);
    d.rect_outline(r, edge).tag("board_button", id);
    if live {
        // Raised: lit inside its top edge, in shade along its foot; the tab
        // shown is pressed in, the other way about.
        let (top, foot) = if on { (pal::PLANK_DARK, pal::PLANK_LIT) } else { (pal::IRON, pal::INK) };
        d.line(vec2(r.x + 1.0, r.y + 1.0), vec2(r.right() - 2.0, r.y + 1.0), top).tag("board_button", id);
        d.line(vec2(r.x + 1.0, r.bottom() - 1.0), vec2(r.right() - 2.0, r.bottom() - 1.0), foot).tag("board_button", id);
    }
    let w = 8.0 * label.chars().count() as f32;
    d.text(vec2(r.x + ((r.w - w) / 2.0).round(), r.y + ((r.h - 8.0) / 2.0).round()), label, text)
        .tag("board_button", id);
}

/// The mouse's arrow, drawn over everything: a white point with a dark edge.
pub fn cursor(pointer: Option<(i32, i32)>, d: &mut DrawList) {
    let Some((x, y)) = pointer else { return };
    let at = vec2(x as f32, y as f32);
    d.camera(Vec2::ZERO);
    let tip = [at, at + vec2(0.0, 11.0), at + vec2(8.0, 8.0)];
    d.polygon(&tip, pal::HULL_LIT).tag("cursor", 0);
    for k in 0..3 {
        d.line(tip[k], tip[(k + 1) % 3], pal::INK).tag("cursor", 0);
    }
}
