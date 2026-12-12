//! The HUD: money, day and clock along the top, the berthed boat's jobs under
//! it, a toast for news, the next thing to do along the bottom, the wrap meter
//! and fuel gauge beside the worker, and the day's summary over everything.

use engine::prelude::*;

use crate::World;
use crate::boat::{Boat, LineState, Phase};
use crate::day::Stage;
use crate::fuel::{self, PUMP_REACH};
use crate::forklift::{self, Spot};
use crate::layout::{APRON, BINS, BOLLARDS, HANDOFF, LOCKS, PUMP, QUAY_X, YARD_SLOTS, quay_below};
use crate::port::{Build, Project};
use crate::quay::{self, Coaster};
use crate::mastery::TOP;
use crate::mooring::{self, in_band, meter};
use crate::scene::pal;
use crate::stores::{BIN_REACH, Item};
use crate::worker::Hands;

const W: f32 = CANVAS_W as f32;
const H: f32 = CANVAS_H as f32;

pub fn draw(world: &World, d: &mut DrawList) {
    d.camera(Vec2::ZERO);
    top_bar(world, d);
    if let Stage::Summary { .. } = world.day.stage {
        summary(world, d);
        return;
    }
    if on_quay(world) {
        if let Some(c) = world.quay.coaster() {
            coaster_bar(c, d);
        }
    } else if let Some(boat) = world.boat() {
        jobs_bar(world, boat, d);
    }
    d.camera(vec2(world.camera_x(), 0.0));
    gauges(world, d);
    quay_gauges(world, d);
    d.camera(Vec2::ZERO);
    if let Some(toast) = &world.toast {
        let w = 8.0 * toast.text.len() as f32 + 8.0;
        let at = vec2((W - w) / 2.0, 24.0);
        d.rect(Rect::new(at.x, at.y, w, 12.0), pal::INK).tag("hud", 4);
        d.text(at + vec2(4.0, 2.0), &toast.text, pal::YELLOW).tag("hud", 4);
    }
    let hint = hint(world);
    d.rect(Rect::new(0.0, H - 11.0, W, 11.0), pal::INK).tag("hud", 1);
    d.text(vec2(4.0, H - 9.0), &hint, pal::HULL_LIT).tag("hud", 1);
}

/// Text right-aligned to the canvas's edge.
fn right(d: &mut DrawList, y: f32, text: &str, color: Color, id: u32) {
    let x = W - 4.0 - 8.0 * text.len() as f32;
    d.text(vec2(x, y), text, color).tag("hud", id);
}

fn top_bar(world: &World, d: &mut DrawList) {
    d.rect(Rect::new(0.0, 0.0, W, 11.0), pal::INK).tag("hud", 0);
    let money = format!("${}", world.ledger.money);
    d.text(vec2(4.0, 2.0), &money, pal::YELLOW).tag("hud", 0);
    let when = format!("DAY {} {}", world.day.number, world.day.time_text(&world.tuning));
    d.text(vec2(72.0, 2.0), &when, pal::HULL_LIT).tag("hud", 0);
    let waiting = world.boats.iter().filter(|b| b.phase == Phase::Waiting).count();
    if waiting > 0 {
        right(d, 2.0, &format!("{waiting} AT ANCHOR"), pal::YELLOW, 0);
    } else if world.day.working() && world.day.closing(&world.tuning) {
        right(d, 2.0, "CLOSING", pal::YARD_LIT, 0);
    } else if world.boat().is_none()
        && let Some(bill) = world.ledger.last()
    {
        right(d, 2.0, &format!("+${}", bill.total), pal::GREEN, 0);
    }
}

/// You are on the small quay's side of the port, or driving its forklift.
pub fn on_quay(world: &World) -> bool {
    world.port.quay_open() && (world.worker.pos.x > QUAY_X - 10.0 || world.worker.hands == Hands::Forklift)
}

/// The coaster alongside: its name, its locks, its cargo.
fn coaster_bar(c: &Coaster, d: &mut DrawList) {
    d.rect(Rect::new(0.0, 11.0, W, 10.0), pal::NIGHT).tag("hud", 5);
    d.text(vec2(4.0, 12.0), &c.name, pal::HULL_LIT).tag("hud", 5);
    let free = c.locks.iter().filter(|l| l.free).count();
    let mut at = 4.0 + 8.0 * (c.name.len() as f32 + 1.0);
    let locks = format!("LOCKS {free}/4");
    let color = if free == 4 { pal::GREEN } else { pal::YARD_LIT };
    d.text(vec2(at, 12.0), &locks, color).tag("hud", 5);
    at += 8.0 * (locks.len() as f32 + 1.0);
    let cargo = format!("CARGO {}", c.aboard());
    let color = if c.aboard() == 0 { pal::GREEN } else { pal::YARD_LIT };
    d.text(vec2(at, 12.0), &cargo, color).tag("hud", 5);
}

/// The forklift's speed, green when slow enough to set a pallet down gently.
fn quay_gauges(world: &World, d: &mut DrawList) {
    if !world.port.quay_open() {
        return;
    }
    let lift = &world.quay.forklift;
    let driving = world.workers().iter().any(|w| w.hands == Hands::Forklift);
    if !driving {
        return;
    }
    let t = &world.tuning.forklift;
    let at = lift.pos + vec2(-10.0, -22.0);
    d.rect(Rect::new(at.x, at.y, 20.0, 4.0), pal::INK).tag("hud", 8);
    let share = (lift.speed() / t.top).clamp(0.0, 1.0);
    let color = if lift.speed() <= t.gentle {
        pal::GREEN
    } else if lift.speed() <= t.pick {
        pal::YELLOW
    } else {
        pal::RED
    };
    d.rect(Rect::new(at.x + 1.0, at.y + 1.0, (18.0 * share).max(1.0), 2.0), color).tag("hud", 8);
}

/// The berthed boat's name and its jobs, each green when done.
fn jobs_bar(world: &World, boat: &Boat, d: &mut DrawList) {
    let _ = world;
    d.rect(Rect::new(0.0, 11.0, W, 10.0), pal::NIGHT).tag("hud", 5);
    d.text(vec2(4.0, 12.0), &boat.name, pal::HULL_LIT).tag("hud", 5);
    let mut jobs: Vec<(&str, bool)> = vec![
        ("BOW", boat.lines[0].state == LineState::Fast),
        ("STN", boat.lines[1].state == LineState::Fast),
    ];
    if boat.wants_fuel {
        jobs.push(("FUEL", boat.fueled));
    }
    let mut left = boat.stores_left();
    for item in &boat.order {
        let done = match left.iter().position(|i| i == item) {
            Some(at) => {
                left.remove(at);
                false
            }
            None => true,
        };
        jobs.push((item.label(), done));
    }
    let mut at = 4.0 + 8.0 * (boat.name.len() as f32 + 1.0);
    for (label, done) in jobs {
        let color = if done { pal::GREEN } else { pal::YARD_LIT };
        d.text(vec2(at, 12.0), label, color).tag("hud", 5);
        at += 8.0 * (label.len() as f32 + 1.0);
    }
}

/// The wrap meter over a bollard being wrapped, the fuel gauge over the fuel
/// point while the nozzle is there.
fn gauges(world: &World, d: &mut DrawList) {
    let Some(boat) = world.boat() else { return };
    for (i, line) in boat.lines.iter().enumerate() {
        if let LineState::Wrapping { since, wraps } = line.state {
            let at = BOLLARDS[i] + vec2(-16.0, 14.0);
            let bar = Rect::new(at.x, at.y, 32.0, 5.0);
            d.rect(bar, pal::INK).tag("hud", 2);
            let band = world.tuning.lines.wrap_band * 30.0;
            d.rect(Rect::new(at.x + 16.0 - band / 2.0, at.y + 1.0, band, 3.0), pal::GREEN)
                .tag("hud", 2);
            let cursor = meter(world.frame, since, &world.tuning);
            let color = if in_band(cursor, &world.tuning) { pal::HULL_LIT } else { pal::YELLOW };
            d.rect(Rect::new(at.x + 1.0 + cursor * 29.0, at.y, 2.0, 5.0), color).tag("hud", 2);
            for k in 0..world.tuning.lines.wraps {
                let fill = if k < wraps { pal::ROPE } else { pal::NIGHT };
                d.rect(Rect::new(at.x + 34.0 + k as f32 * 4.0, at.y + 1.0, 3.0, 3.0), fill)
                    .tag("hud", 2);
            }
        }
    }
    let filler = world.nozzle_holder().filter(|w| fuel::at_fuel_point(w, boat, &world.tuning));
    if let Some(w) = filler {
        let at = w.pos + vec2(8.0, -16.0);
        let full = boat.tank_full;
        let bar = Rect::new(at.x, at.y, 5.0, 22.0);
        d.rect(bar, pal::INK).tag("hud", 3);
        let level = (boat.tank / full).clamp(0.0, 1.0) * 20.0;
        let color = if boat.spilled > 0.0 { pal::RED } else { pal::YELLOW };
        d.rect(Rect::new(at.x + 1.0, at.y + 21.0 - level, 3.0, level), color).tag("hud", 3);
        let mark = at.y + 21.0 - world.tuning.fuel.done_at * 20.0;
        d.rect(Rect::new(at.x - 1.0, mark, 7.0, 1.0), pal::GREEN).tag("hud", 3);
    }
}

/// The end of the day: what it came to, then on its first page the mastery
/// of each job and who is hired for it, on its second what you can build.
/// Up and down pick a row, X hires or builds, left and right turn the page.
fn summary(world: &World, d: &mut DrawList) {
    let Stage::Summary { pick, page, .. } = world.day.stage else { return };
    let panel = Rect::new(40.0, 14.0, 240.0, 162.0);
    d.rect(Rect::new(0.0, 11.0, W, H - 11.0), pal::INK).blend(Blend::Darker).tag("hud", 6);
    d.rect(panel, pal::INK).tag("hud", 6);
    d.rect_outline(panel, pal::PLANK_LIT).tag("hud", 6);
    let s = &world.day.stats;
    let x = panel.x + 12.0;
    let edge = panel.right() - 12.0;
    let mut y = panel.y + 8.0;
    d.text(vec2(x, y), format!("END OF DAY {}", world.day.number), pal::YELLOW).tag("hud", 6);
    let tab = if page == 0 { "1/2" } else { "2/2" };
    d.text(vec2(edge - 24.0, y), tab, pal::YARD_LIT).tag("hud", 6);
    y += 14.0;
    let mut rows = vec![
        ("Boats served", s.served.to_string()),
        ("Boats lost", s.lost.to_string()),
        ("Earned", format!("${}", s.earned)),
        ("Wages", format!("-${}", s.wages)),
    ];
    if world.port.coasters() || s.coasters > 0 {
        rows.push(("Coasters, pallets", format!("{}, {}", s.coasters, s.pallets)));
    } else {
        rows.push(("Spilled", format!("{} L", s.spilled)));
    }
    if s.built > 0 {
        rows.push(("Building", format!("-${}", s.built)));
    } else if s.damaged > 0 {
        rows.push(("Pallets damaged", s.damaged.to_string()));
    } else {
        rows.push(("Lines parted", s.parted.to_string()));
    }
    let step = if world.port.quay_open() { 9.0 } else { 10.0 };
    for (label, value) in rows {
        d.text(vec2(x, y), label, pal::HULL_LIT).tag("hud", 6);
        d.text(vec2(edge - 8.0 * value.len() as f32, y), &value, pal::HULL_LIT).tag("hud", 6);
        y += step;
    }
    y += 2.0;
    let (about, keys) = if page == 0 { crew_page(world, pick, x, edge, y, d) } else { build_page(world, pick, x, edge, y, d) };
    d.text(vec2(x, panel.bottom() - 26.0), &about, pal::HULL_LIT).tag("hud", 7);
    let next = format!("{keys}{}Z: day {}", if keys.is_empty() { "" } else { "  " }, world.day.number + 1);
    d.text(vec2(x, panel.bottom() - 14.0), &next, pal::GREEN).tag("hud", 6);
}

/// The jobs, their mastery and who is hired; what X would do for the row.
fn crew_page(world: &World, pick: usize, x: f32, edge: f32, mut y: f32, d: &mut DrawList) -> (String, &'static str) {
    let s = &world.day.stats;
    d.text(vec2(x, y), "MASTERY", pal::YELLOW).tag("hud", 6);
    d.text(vec2(edge - 8.0 * 5.0, y), "HIRED", pal::YELLOW).tag("hud", 6);
    y += if world.port.quay_open() { 11.0 } else { 12.0 };
    let jobs = world.port.jobs();
    let step = if jobs.len() > 3 { 9.0 } else { 10.0 };
    for (k, job) in jobs.iter().copied().enumerate() {
        let level = world.mastery.level(job, &world.tuning);
        let up = s.mastered.iter().any(|(j, _)| *j == job);
        let color = if up { pal::GREEN } else { pal::HULL_LIT };
        if k == pick {
            d.text(vec2(x - 9.0, y), ">", pal::YELLOW).tag("hud", 7);
        }
        d.text(vec2(x, y), job.name(), color).tag("hud", 6);
        d.text(vec2(x + 80.0, y), stars(level), pal::YELLOW).tag("hud", 6);
        let (right, tone) = match world.crew.iter().find(|hand| hand.job == job) {
            Some(hand) => (hand.name.clone(), pal::GREEN),
            None => match world.mastery.progress(job, &world.tuning) {
                (done, Some(next)) => (format!("{done}/{next}"), pal::YARD_LIT),
                (_, None) => ("-".to_string(), pal::YARD_LIT),
            },
        };
        d.text(vec2(edge - 8.0 * right.len() as f32, y), &right, tone).tag("hud", 6);
        y += step;
    }
    let job = jobs[pick.min(jobs.len() - 1)];
    let hired = world.crew.iter().find(|hand| hand.job == job);
    let offer = crate::crew::candidate(job, world.day.number, &world.tuning);
    match hired {
        Some(hand) => (format!("{}: ${} a day", hand.name, hand.wage), "X: let go"),
        None if crate::crew::can_hire(world.mastery.level(job, &world.tuning)) => {
            (format!("{}, care {}%, ${}/day", offer.name, (offer.care * 100.0).round(), offer.wage), "X: hire")
        }
        None => (format!("Master {} to hire.", job.name()), ""),
    }
}

/// What can be built, its cost and where it stands; what X would do.
fn build_page(world: &World, pick: usize, x: f32, edge: f32, mut y: f32, d: &mut DrawList) -> (String, &'static str) {
    d.text(vec2(x, y), "BUILD", pal::YELLOW).tag("hud", 6);
    d.text(vec2(edge - 8.0 * 4.0, y), "COST", pal::YELLOW).tag("hud", 6);
    y += 12.0;
    for (k, project) in Project::ALL.into_iter().enumerate() {
        if k == pick {
            d.text(vec2(x - 9.0, y), ">", pal::YELLOW).tag("hud", 7);
        }
        let (right, tone) = match world.port.build(project) {
            Build::Done => ("built".to_string(), pal::GREEN),
            Build::Building { mornings } => (format!("{mornings} day{}", if mornings == 1 { "" } else { "s" }), pal::YELLOW),
            Build::Not => (format!("${}", project.cost(&world.tuning)), pal::HULL_LIT),
        };
        d.text(vec2(x, y), project.name(), pal::HULL_LIT).tag("hud", 6);
        d.text(vec2(edge - 8.0 * right.len() as f32, y), &right, tone).tag("hud", 6);
        y += 10.0;
    }
    let project = Project::ALL[pick.min(Project::ALL.len() - 1)];
    match world.port.cannot_buy(project, world.ledger.money, &world.tuning) {
        None => {
            let days = project.days(&world.tuning);
            (format!("Ready in {days} day{}.", if days == 1 { "" } else { "s" }), "X: build")
        }
        Some(why) => {
            let why = match (project, world.port.build(project)) {
                (Project::Quay, Build::Not) => why.to_string(),
                (Project::Quay, _) => "A coaster quay, a yard, a forklift.".to_string(),
                (Project::Dredge, Build::Done) => "Coasters can come alongside.".to_string(),
                _ => why.to_string(),
            };
            (why, "")
        }
    }
}

/// A level as filled and empty marks: "[##-]".
pub fn stars(level: u8) -> String {
    let filled = usize::from(level.min(TOP));
    format!("[{}{}]", "#".repeat(filled), "-".repeat(usize::from(TOP) - filled))
}

/// The next thing to do, in a line of at most 39 characters.
pub fn hint(world: &World) -> String {
    if let Stage::Summary { page, .. } = world.day.stage {
        let rows = if page == 0 { "a job" } else { "a build" };
        return format!("Up/down: {rows}. Left/right: page.");
    }
    if on_quay(world) {
        return quay_hint(world);
    }
    let Some(boat) = world.boat() else {
        if let Some(coming) = world.boats.iter().find(|b| b.phase == Phase::Arriving) {
            return format!("The {} is coming in.", coming.name);
        }
        if let Some(going) = world.boats.iter().find(|b| b.phase == Phase::Departing && b.served) {
            return format!("The {} is leaving.", going.name);
        }
        if world.day.closing(&world.tuning) {
            return "Closing time. The day is nearly done.".to_string();
        }
        return match world.ledger.last() {
            Some(bill) => format!("Paid ${}. The next boat is due.", bill.total),
            None => "A boat is due soon.".to_string(),
        };
    };
    let w = &world.worker;
    match w.hands {
        Hands::Line { line } => {
            if matches!(boat.lines[line].state, LineState::Wrapping { .. }) {
                return "Press Z in the green to wrap it.".to_string();
            }
            return format!("Take it to the {} bollard, Z.", end_name(line));
        }
        Hands::Nozzle => {
            if boat.fueled || !boat.wants_fuel {
                return "Done! Hang the nozzle: Z at pump, or X.".to_string();
            }
            if !boat.moored() {
                return "Tie the boat off first. X hangs it up.".to_string();
            }
            if fuel::at_fuel_point(w, boat, &world.tuning) {
                return "Hold Z to fill. Let go on the line.".to_string();
            }
            return "Walk the hose to the yellow mark.".to_string();
        }
        Hands::Item { item } => {
            let name = item_name(item);
            if !boat.still_wants(item) {
                return format!("No {name} wanted. X puts it back.");
            }
            if !boat.moored() {
                return "Tie the boat off first. X puts it back.".to_string();
            }
            if w.near(HANDOFF, BIN_REACH + 4.0) {
                return format!("Z: hand up the {name}.");
            }
            return format!("Take the {name} to the crew.");
        }
        Hands::Empty | Hands::Forklift => {}
    }
    for (i, line) in boat.lines.iter().enumerate() {
        match line.state {
            LineState::Thrown { .. } => return "Catch the line! Z as it lands.".to_string(),
            LineState::OnQuay { .. } => return "Pick up the line, Z.".to_string(),
            LineState::Aboard => {
                if w.near(quay_below(boat.line_origin(i)), mooring::CALL_REACH) {
                    return format!("Z: ask for the {} line.", end_name(i));
                }
                return format!("Stand by the {} for its line.", end_name(i));
            }
            _ => {}
        }
    }
    for i in 0..2 {
        if mooring::taut(boat, i) {
            let end = if i == 0 { "Bow" } else { "Stern" };
            return format!("{end} line taut! Z at its bollard.");
        }
    }
    if boat.needs_fuel() {
        if w.near(PUMP, PUMP_REACH) {
            return "Z: take the fuel nozzle.".to_string();
        }
        return "It wants fuel. Go to the pump.".to_string();
    }
    if let Some(item) = boat.stores_left().first().copied() {
        let name = item_name(item);
        if w.near(BINS[item.index()], BIN_REACH) {
            return format!("Z: take the {name}.");
        }
        return format!("It wants {name}. Go to the shed.");
    }
    "All done. Cast off: Z at each bollard.".to_string()
}

/// The next thing to do on the small quay.
fn quay_hint(world: &World) -> String {
    let w = &world.worker;
    let lift = &world.quay.forklift;
    let t = &world.tuning.forklift;
    let pallets = &world.quay.pallets;
    if w.hands == Hands::Forklift {
        if forklift::on_forks(pallets).is_some() {
            let near = YARD_SLOTS
                .iter()
                .enumerate()
                .any(|(k, at)| at.distance(lift.forks()) <= t.reach && !forklift::slot_taken(pallets, k));
            if !near {
                return "Take it to a free slot in the yard.".to_string();
            }
            return if lift.speed() <= t.gentle {
                "Z: set it down.".to_string()
            } else {
                "Slow down to set it down gently.".to_string()
            };
        }
        if forklift::on_apron(pallets).is_some() {
            if lift.forks().distance(APRON) > t.reach {
                return "Drive the forks to the pallet.".to_string();
            }
            return if lift.speed() <= t.pick { "Z: lift it.".to_string() } else { "Slow down to lift it.".to_string() };
        }
        return "Nothing to move. X: climb off.".to_string();
    }
    if let Some(c) = world.quay.coaster() {
        if c.phase == quay::Phase::Unlashing {
            if let Some(i) = LOCKS.iter().position(|at| w.near(*at, world.tuning.coaster.lash_reach))
                && !c.locks[i].free
            {
                return "Z as the light crosses the lock.".to_string();
            }
            return "Free its locks: stand at each mark.".to_string();
        }
        let driving = world.workers().iter().any(|w| w.hands == Hands::Forklift);
        if pallets.iter().any(|p| p.spot == Spot::Apron) && !driving {
            if w.near(lift.pos, t.mount_reach) {
                return "Z: climb on the forklift.".to_string();
            }
            return "A pallet is down. Get the forklift.".to_string();
        }
        return "The derrick is unloading.".to_string();
    }
    if let Some(c) = world.quay.coasters.iter().find(|c| c.phase == quay::Phase::Arriving) {
        return format!("The {} is coming in.", c.name);
    }
    if !world.port.coasters() {
        return "Dredge the berth to bring coasters.".to_string();
    }
    "The quay is quiet.".to_string()
}

fn end_name(line: usize) -> &'static str {
    if line == 0 { "bow" } else { "stern" }
}

/// An item in a sentence.
pub fn item_name(item: Item) -> &'static str {
    match item {
        Item::Ice => "ice",
        Item::Rope => "rope",
        Item::Provisions => "provisions",
    }
}
