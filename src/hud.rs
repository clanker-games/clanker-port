//! The HUD: money, day and clock along the top, the berthed boat's jobs under
//! it, a toast for news, the next thing to do along the bottom, the wrap meter
//! and fuel gauge beside the worker, and the day's summary over everything.

use engine::prelude::*;

use crate::World;
use crate::boat::{Boat, LineState, Phase};
use crate::day::Stage;
use crate::fuel::{self, PUMP_REACH};
use crate::forklift::{self, Spot};
use crate::layout::terminal::{GROUND, LANE_Y, SLOTS, slot};
use crate::layout::{APRON, BINS, BOLLARDS, HANDOFF, LOCKS, PUMP, QUAY_END, QUAY_X, YARD_SLOTS, quay_below};
use crate::terminal::{self, Feeder, Phase as FeederPhase, ROW_NAMES};
use crate::quay::{self, Coaster};
use crate::mastery::{Job, TOP};
use crate::mooring::{self, in_band, meter};
use crate::scene::pal;
use crate::shunt::{Kind, Road};
use crate::stores::{BIN_REACH, Item};
use crate::weather::Weather;
use crate::worker::Hands;

const W: f32 = CANVAS_W as f32;
const H: f32 = CANVAS_H as f32;

pub fn draw(world: &World, d: &mut DrawList) {
    d.camera(Vec2::ZERO);
    if !matches!(world.day.stage, Stage::Summary { .. }) {
        toast(world, d);
    }
    top_bar(world, d);
    if let Stage::Summary { .. } = world.day.stage {
        summary(world, d);
        if let Some(board) = &world.board {
            crate::board::draw(world, board, d);
            hint_bar(world, d);
        }
        return;
    }
    // At the east berth, or on its machines, the bars and gauges are its own.
    let view = east_focus(world).then(|| world.east_view());
    let here = view.as_ref().unwrap_or(world);
    if on_terminal(here) {
        if let Some(f) = here.terminal.alongside().or_else(|| crate::deep::underway(&here.terminal)) {
            feeder_bar(f, d);
        }
    } else if on_quay(world) {
        if let Some(c) = world.quay.coaster() {
            coaster_bar(c, d);
        }
    } else if let Some(boat) = world.boat() {
        jobs_bar(world, boat, d);
    }
    d.camera(vec2(world.camera_x(), world.camera_y()));
    gauges(world, d);
    quay_gauges(world, d);
    shunt_gauge(world, d);
    d.camera(vec2(here.camera_x(), world.camera_y()));
    tractor_gauge(here, d);
    stacker_gauge(here, d);
    pilot_gauge(here, d);
    d.camera(Vec2::ZERO);
    if let Some(board) = &world.board {
        crate::board::draw(world, board, d);
    }
    if welcome_shown(world) {
        welcome(d);
    }
    hint_bar(here, d);
}

/// An icon of the HUD's, by its place in `ICONS` in `art/craft.py`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum Icon {
    Coin,
    Sun,
    LowSun,
    Moon,
    Wind,
    Fog,
    Storm,
    Anchor,
    Rope,
    Fuel,
    Box,
    Fish,
    Done,
    Star,
    NoStar,
    Lock,
    Here,
    Wheel,
}

/// Draws `icon`, its top left at `at`.
pub fn icon(d: &mut DrawList, icon: Icon, at: Vec2, tag: &'static str, id: u32) {
    d.sprite("icon", at).frame(icon as u32).tag(tag, id);
}

/// A level of mastery as three stars, those earned lit, 8 pixels apart.
pub fn star_row(d: &mut DrawList, level: u8, at: Vec2, tag: &'static str, id: u32) {
    for k in 0..TOP {
        icon(d, if k < level { Icon::Star } else { Icon::NoStar }, at + vec2(8.0 * f32::from(k), 0.0), tag, id);
    }
}

/// The news of the moment: it drops from under the top bar, stays to be read
/// and goes back up.
fn toast(world: &World, d: &mut DrawList) {
    let Some(toast) = &world.toast else { return };
    let whole = crate::seconds(2.5);
    let (age, left) = (whole.saturating_sub(toast.left), toast.left);
    let out = (age.min(left) as f32 / 9.0).min(1.0);
    // Quick at first, easing into place.
    let out = 1.0 - (1.0 - out) * (1.0 - out);
    let w = 8.0 * toast.text.len() as f32 + 8.0;
    let at = vec2((W - w) / 2.0, 6.0 + (18.0 * out).round());
    d.rect(Rect::new(at.x + 2.0, at.y + 2.0, w, 12.0), pal::INK).blend(Blend::Darker).tag("hud", 4);
    d.rect(Rect::new(at.x, at.y, w, 12.0), pal::INK).tag("hud", 4);
    d.rect_outline(Rect::new(at.x, at.y, w, 12.0), pal::PLANK).tag("hud", 4);
    d.line(vec2(at.x + 1.0, at.y), vec2(at.x + w - 2.0, at.y), pal::PLANK_LIT).tag("hud", 4);
    d.text(at + vec2(4.0, 2.0), &toast.text, pal::YELLOW).tag("hud", 4);
}

/// The lines of the welcome card (M38), the first after the title.
pub const WELCOME: [&str; 8] = [
    "Arrows: walk or steer",
    "Z: use what you stand by",
    "X: put down or step off",
    "Enter: the port board",
    "Each day starts at the shed.",
    "Z at its door: learn a job.",
    "Then work the pier, earn,",
    "build, and hire hands.",
];

/// Whether the welcome card shows: on the first morning of a new game,
/// until you first walk or the boat is near, or the board opens.
pub fn welcome_shown(world: &World) -> bool {
    world.tuning.start == "pier"
        && world.day.number == 1
        && world.ledger.money == 0
        && world.worker.pos == crate::layout::WORKER_START
        && world.board.is_none()
        && world.worker.hands == Hands::Empty
        && world.day.clock < crate::seconds(20.0)
        && matches!(world.day.stage, Stage::Working)
}

/// A card in the middle of the first morning's screen: the game's name and
/// the keys.
fn welcome(d: &mut DrawList) {
    let w = 8.0 * 30.0;
    let h = 14.0 + 10.0 * WELCOME.len() as f32 + 18.0;
    let at = vec2((W - w) / 2.0, 34.0);
    d.rect(Rect::new(at.x + 3.0, at.y + 3.0, w, h), pal::INK).blend(Blend::Darker).tag("welcome", 0);
    d.rect(Rect::new(at.x, at.y, w, h), pal::NIGHT).tag("welcome", 0);
    d.rect_outline(Rect::new(at.x, at.y, w, h), pal::PLANK_LIT).tag("welcome", 0);
    let title = "CLANKER PORT";
    d.text(vec2((W - 8.0 * title.len() as f32) / 2.0, at.y + 4.0), title, pal::YELLOW).tag("welcome", 1);
    d.line(vec2(at.x + 8.0, at.y + 15.0), vec2(at.x + w - 9.0, at.y + 15.0), pal::PLANK).tag("welcome", 0);
    for (k, line) in WELCOME.iter().enumerate() {
        let colour = match k {
            0..4 => pal::HULL_LIT,
            4 | 5 => pal::YELLOW,
            _ => pal::FOAM,
        };
        d.text(vec2(at.x + 8.0, at.y + 19.0 + 10.0 * k as f32), *line, colour).tag("welcome", 2);
    }
    let go = "Walk to start.";
    d.text(vec2((W - 8.0 * go.len() as f32) / 2.0, at.y + h - 12.0), go, pal::GREEN_LIT).tag("welcome", 3);
}

/// You are at the east berth, or on its crane, tractor, ship or tug.
pub fn east_focus(world: &World) -> bool {
    let w = &world.worker;
    let mounted = matches!(w.hands, Hands::Crane | Hands::Tractor | Hands::Pilot | Hands::Tug | Hands::Stacker);
    world.port.east_open() && if mounted { w.east } else { w.pos.x > crate::layout::east::QUAY_X0 - 2.0 }
}

fn hint_bar(world: &World, d: &mut DrawList) {
    let hint = hint(world);
    d.rect(Rect::new(0.0, H - 11.0, W, 11.0), pal::INK).tag("hud", 1);
    d.rect(Rect::new(0.0, H - 11.0, W, 1.0), pal::IRON_DARK).tag("hud", 1);
    // The keys it names are drawn as key caps, sunk while they are held.
    let held = &world.prev_input;
    let bytes = hint.as_bytes();
    let mut plain = String::with_capacity(hint.len());
    for (k, c) in hint.char_indices() {
        let first = k == 0 || bytes[k - 1] == b' ';
        let colon = bytes.get(k + 1) == Some(&b':');
        let key = first && matches!(c, 'Z' | 'X') && (colon || hint[..k].ends_with("Hold "));
        let after = k > 0 && c == ':' && matches!(bytes[k - 1], b'Z' | b'X');
        plain.push(if key || after { ' ' } else { c });
        if key {
            let sink = if if c == 'Z' { held.a } else { held.b } { 1.0 } else { 0.0 };
            let x = 3.0 + 8.0 * k as f32;
            d.rect(Rect::new(x, H - 10.0, 9.0, 10.0), pal::IRON).tag("hud", 1);
            d.rect(Rect::new(x, H - 10.0 + sink, 9.0, 9.0), pal::HULL_LIT).tag("hud", 1);
            d.text(vec2(x + 1.0, H - 9.0 + sink), &hint[k..=k], pal::INK).tag("hud", 1);
        }
    }
    d.text(vec2(4.0, H - 9.0), plain, pal::HULL_LIT).tag("hud", 1);
}

/// Text right-aligned to the canvas's edge.
fn right(d: &mut DrawList, y: f32, text: &str, color: Color, id: u32) {
    let x = W - 4.0 - 8.0 * text.len() as f32;
    d.text(vec2(x, y), text, color).tag("hud", id);
}

fn top_bar(world: &World, d: &mut DrawList) {
    d.rect(Rect::new(0.0, 0.0, W, 11.0), pal::INK).tag("hud", 0);
    d.rect(Rect::new(0.0, 10.0, W, 1.0), pal::IRON_DARK).tag("hud", 0);
    // The day's clock as a bar under the top line: how far through it is.
    let through = (world.day.clock as f32 / crate::day::Day::length(&world.tuning).max(1) as f32).clamp(0.0, 1.0);
    d.rect(Rect::new(0.0, 10.0, (W * through).round(), 1.0), pal::PLANK).tag("hud", 0);
    let money = format!("${}", world.ledger.money);
    icon(d, Icon::Coin, vec2(3.0, 2.0), "hud", 0);
    d.text(vec2(12.0, 2.0), &money, pal::YELLOW).tag("hud", 0);
    let when = format!("DAY {} {}", world.day.number, world.day.time_text(&world.tuning));
    // The sky by the clock: the sun, the sun going down, the moon.
    let dark = crate::dusk::dark(world);
    let sky = if dark > 0.55 {
        Icon::Moon
    } else if dark > 0.0 {
        Icon::LowSun
    } else {
        Icon::Sun
    };
    icon(d, sky, vec2(82.0, 2.0), "hud", 0);
    d.text(vec2(92.0, 2.0), &when, pal::HULL_LIT).tag("hud", 0);
    let waiting = world.boats.iter().filter(|b| b.phase == Phase::Waiting).count() + world.harbor.anchored.len();
    if waiting > 0 {
        let text = format!("{waiting} AT ANCHOR");
        icon(d, Icon::Anchor, vec2(W - 14.0 - 8.0 * text.len() as f32, 2.0), "hud", 0);
        right(d, 2.0, &text, pal::YELLOW, 0);
    } else if world.day.working() && world.day.closing(&world.tuning) {
        right(d, 2.0, "CLOSING", pal::YARD_LIT, 0);
    } else if world.boat().is_none()
        && let Some(bill) = world.ledger.last()
    {
        right(d, 2.0, &format!("+${}", bill.total), pal::GREEN, 0);
    } else if world.terminal.weather != Weather::Clear {
        let name = world.terminal.weather.name();
        if let Some(look) = weather_icon(world.terminal.weather) {
            icon(d, look, vec2(W - 14.0 - 8.0 * name.len() as f32, 2.0), "hud", 0);
        }
        right(d, 2.0, name, pal::FOAM, 0);
    }
}

/// The weather's icon, on any day but a clear one.
fn weather_icon(weather: Weather) -> Option<Icon> {
    match weather {
        Weather::Clear => None,
        Weather::Wind => Some(Icon::Wind),
        Weather::Fog => Some(Icon::Fog),
        Weather::Storm => Some(Icon::Storm),
    }
}

/// You are at the container berth, or working its crane or tractor.
pub fn on_terminal(world: &World) -> bool {
    let w = &world.worker;
    world.port.terminal_open() && (w.pos.x > QUAY_END - 10.0 || matches!(w.hands, Hands::Crane | Hands::Tractor | Hands::Pilot | Hands::Tug | Hands::Stacker | Hands::Barge))
}

/// The feeder alongside: its name and the boxes still aboard.
fn feeder_bar(f: &Feeder, d: &mut DrawList) {
    d.rect(Rect::new(0.0, 11.0, W, 10.0), pal::NIGHT).tag("hud", 5);
    d.rect(Rect::new(0.0, 20.0, W, 1.0), pal::INK).tag("hud", 5);
    d.text(vec2(4.0, 12.0), &f.name, pal::HULL_LIT).tag("hud", 5);
    let at = 4.0 + 8.0 * (f.name.len() as f32 + 1.0);
    let left = match f.phase {
        FeederPhase::Channel => "PILOT".to_string(),
        FeederPhase::Turning => "TUG".to_string(),
        _ => format!("BOXES {}", f.left()),
    };
    let color = if f.left() == 0 { pal::GREEN } else { pal::YARD_LIT };
    d.text(vec2(at, 12.0), &left, color).tag("hud", 5);
    // It wants fuel from the barge (M30).
    let fuel = match f.bunker {
        crate::bunker::Bunker::Wants => Some(("FUEL", pal::YELLOW)),
        crate::bunker::Bunker::Fueled => Some(("FUELLED", pal::GREEN)),
        _ => None,
    };
    if let Some((text, color)) = fuel {
        d.text(vec2(at + 8.0 * (left.len() as f32 + 1.0), 12.0), text, color).tag("hud", 5);
    }
}

/// The tractor's speed, green when slow enough to take or leave a box.
fn tractor_gauge(world: &World, d: &mut DrawList) {
    if !world.workers().iter().any(|w| w.hands == Hands::Tractor) {
        return;
    }
    let tr = &world.terminal.tractor;
    let t = &world.tuning.tractor;
    if !world.workers().iter().any(|w| w.hands == Hands::Tractor && !w.east) {
        return;
    }
    let at = tr.pos + vec2(-10.0, -22.0);
    d.rect(Rect::new(at.x, at.y, 20.0, 4.0), pal::INK).tag("hud", 9);
    let share = (tr.speed() / t.top).clamp(0.0, 1.0);
    let color = if tr.speed() <= t.slow { pal::GREEN } else { pal::RED };
    d.rect(Rect::new(at.x + 1.0, at.y + 1.0, (18.0 * share).max(1.0), 2.0), color).tag("hud", 9);
}

/// The reach stacker's speed, green when slow enough to lift or set down.
fn stacker_gauge(world: &World, d: &mut DrawList) {
    let t = &world.tuning.stacker;
    for w in world.workers().iter().filter(|w| w.hands == Hands::Stacker && !w.east) {
        let s = &world.terminal.stackers[usize::from(w.unit)];
        let at = s.pos + vec2(-10.0, -28.0);
        d.rect(Rect::new(at.x, at.y, 20.0, 4.0), pal::INK).tag("hud", 9);
        let share = (s.speed() / t.top).clamp(0.0, 1.0);
        let color = if s.speed() <= t.slow { pal::GREEN } else { pal::RED };
        d.rect(Rect::new(at.x + 1.0, at.y + 1.0, (18.0 * share).max(1.0), 2.0), color).tag("hud", 9);
    }
}

/// The yard engine's speed over the front of its string, where you look:
/// green while gentle enough to meet wagons without a rough shunt, and a red
/// flash of "SLOW" when it comes up on something too fast. Kept in the view.
fn shunt_gauge(world: &World, d: &mut DrawList) {
    if world.worker.hands != Hands::Shunter {
        return;
    }
    let t = &world.tuning.shunt;
    let e = &world.yard.engine;
    let front = world.yard.front().map_or(e.pos(), |k| world.yard.wagons[k].pos());
    let left = world.camera_x() + 2.0;
    let at = vec2((front.x - 10.0).clamp(left, left + crate::layout::SCREEN_W - 24.0), front.y - 36.0);
    let ends = crate::shunt::ends([&world.terminal, &world.east]);
    if world.yard.too_fast(&ends, &world.tuning) && (world.frame / 8).is_multiple_of(2) {
        d.rect(Rect::new(at.x - 7.0, at.y - 11.0, 34.0, 10.0), pal::RED_DARK).tag("too_fast", 0);
        d.text(at + vec2(-6.0, -10.0), "SLOW", pal::HULL_LIT).tag("too_fast", 0);
    }
    d.rect(Rect::new(at.x, at.y, 20.0, 4.0), pal::INK).tag("hud", 9);
    let share = (e.v.abs() / t.top).clamp(0.0, 1.0);
    let color = if e.v.abs() <= t.rough { pal::GREEN } else { pal::RED };
    d.rect(Rect::new(at.x + 1.0, at.y + 1.0, (18.0 * share).max(1.0), 2.0), color).tag("hud", 9);
    // A notch where gentle ends.
    d.rect(Rect::new(at.x + 1.0 + (18.0 * t.rough / t.top).round(), at.y, 1.0, 4.0), pal::HULL_LIT).tag("hud", 9);
    // Under it, the fire and the water, each flashing red once low.
    let y = &world.yard;
    d.rect(Rect::new(at.x, at.y + 4.0, 20.0, 4.0), pal::INK).tag("hud", 9);
    let flash = (world.frame / 15).is_multiple_of(2);
    for (k, (level, full)) in [(y.fire, pal::VEST), (y.water, pal::SHALLOW)].into_iter().enumerate() {
        let color = if level < t.low && flash { pal::RED } else { full };
        let w = (18.0 * level).round();
        if w > 0.0 {
            d.rect(Rect::new(at.x + 1.0, at.y + 5.0 + k as f32, w, 1.0), color).tag("hud", 9);
        }
    }
}

/// What a wagon is, for the hint line.
fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Flat => "Flat",
        Kind::Van => "Van",
        Kind::Tank => "Tank",
    }
}

/// A track, short, for the hint line.
fn road_name(road: Road) -> &'static str {
    match road {
        Road::Lead => "the lead",
        Road::Box => "box siding",
        Road::East => "east siding",
        Road::Hold => "hold track",
    }
}

/// The wagons the next Z sends off, for the hint line: "the van", "3 flats".
fn cut_name(y: &crate::shunt::Yard, kind: Kind) -> String {
    let cut = y.cut();
    let name = kind_name(kind).to_lowercase();
    match cut.len() {
        0 | 1 => format!("the {name}"),
        n if cut.iter().all(|&k| y.wagons[k].kind == kind) => format!("{n} {name}s"),
        n => format!("{n} wagons"),
    }
}

/// The shunting yard (M41): on its engine, what to do with the front
/// wagon, the points or the cut; on foot by its step, to climb on.
fn shunt_hint(world: &World) -> Option<String> {
    if !world.port.yard() {
        return None;
    }
    let w = &world.worker;
    let y = &world.yard;
    let t = &world.tuning;
    let lead = y.wagons.iter().any(|v| !v.hooked && v.road == Road::Lead);
    let free = |b: usize| [&world.terminal, &world.east][b].train.is_none();
    if w.hands == Hands::Empty {
        let work = lead || y.wagons.iter().any(|v| v.road.berth().is_some_and(free));
        if work && w.near(y.step_at(), t.shunt.mount_reach + 4.0) {
            return Some("Z: climb on the yard engine.".to_string());
        }
        if lead && w.pos.y > crate::layout::gate::ROAD_Y {
            return Some("A rake waits on the yard's lead.".to_string());
        }
        return None;
    }
    if w.hands != Hands::Shunter {
        return None;
    }
    let low = |level: f32| level < t.shunt.low;
    let hint = if let Some(s) = y.filling {
        format!("Taking on {}.", s.name())
    } else if let Some(s) = y.at_supply().filter(|s| y.level(*s) < 1.0) {
        format!("Hold Z: take on {}.", s.name())
    } else if y.front().is_none() && low(y.fire) {
        "Low fire: coal at the spur's end.".to_string()
    } else if y.front().is_none() && low(y.water) {
        "Low water: water crane by the spur.".to_string()
    } else if let Some(f) = y.front() {
        let v = &y.wagons[f];
        if let Some(k) = y.unsorted().filter(|_| !lead) {
            // The mark takes no unsorted rake.
            let wrong = &y.wagons[k];
            if k == f {
                format!("{} for {}. Pull back.", kind_name(wrong.kind), road_name(wrong.home()))
            } else {
                format!("Z: leave {}, then pull back.", cut_name(y, v.kind))
            }
        } else if v.road != Road::Lead {
            match v.road.berth() {
                Some(b) if !lead && free(b) => "Push them to the mark, gently.".to_string(),
                _ => "Z: let it go clear of the points.".to_string(),
            }
        } else if y.asked() != v.home() {
            format!("{} for {}. Up/down: points.", kind_name(v.kind), road_name(v.home()))
        } else if y.want.is_some() {
            if v.x + crate::layout::shunt::WAGON_HALF > crate::layout::shunt::ZONE_W {
                "Back off the points to throw them.".to_string()
            } else {
                "The points go over once clear.".to_string()
            }
        } else {
            format!("Push on, Z sends off {}.", cut_name(y, v.kind))
        }
    } else if lead {
        "Drive on to couple to the rake.".to_string()
    } else if y.wagons.iter().any(|v| v.road.berth().is_some_and(free)) {
        "Couple the flats; push to the mark.".to_string()
    } else if !y.engine.home() {
        if y.waiting.is_empty() { "All sorted. Back to the spur." } else { "A rake waits. Back to the spur." }.to_string()
    } else if y.fire < 1.0 || y.water < 1.0 {
        "Top up coal and water, or X: off.".to_string()
    } else {
        "Nothing to shunt. X: climb off.".to_string()
    };
    Some(hint)
}

/// What to do next on the reach stacker.
fn stacker_hint(world: &World) -> String {
    let t = &world.terminal;
    let tuning = &world.tuning;
    let unit = world.worker.unit;
    let s = &t.stackers[usize::from(unit)];
    let slow = s.speed() <= tuning.stacker.slow;
    let at = s.load_at();
    let reach = tuning.stacker.reach;
    if let Some(k) = t.on_stacker(unit)
        && t.boxes[k].rail
    {
        let train = t.train.as_ref().filter(|train| train.room().next().is_some());
        let Some(train) = train else {
            return "No train in. Set it back in its row.".to_string();
        };
        let near = train.room().any(|w| train.wagon_at(w, t.track).distance(at) <= reach + 4.0);
        if !near {
            return "Rail box: take it to an empty wagon.".to_string();
        }
        return if slow { "Z: set it on the wagon.".to_string() } else { "Slow down to set it on.".to_string() };
    }
    if t.on_stacker(unit).is_some() {
        let truck = t.trucks.iter().find(|truck| truck.waiting());
        let Some(truck) = truck else {
            return "No truck yet. Wait, or set it back.".to_string();
        };
        if truck.parked_at().distance(at) > reach + 4.0 {
            return format!("Take it to the truck in bay {}.", truck.bay + 1);
        }
        return if slow { "Z: set it on the truck.".to_string() } else { "Slow down to set it on.".to_string() };
    }
    let near = t.boxes.iter().any(|b| {
        matches!(b.spot, crate::terminal::Spot::Yard { .. }) && !b.held() && terminal::box_at(t, b).distance(at) <= reach
    });
    if near {
        return if slow { "Z: lift the box.".to_string() } else { "Slow down to lift it.".to_string() };
    }
    if crate::gate::train_room(t) && crate::gate::for_rail(t) > 0 {
        return "Train in. Lift a box with a rail tag.".to_string();
    }
    if t.trucks.iter().any(|truck| truck.waiting()) {
        return "A truck waits. Lift a box in the yard.".to_string();
    }
    "Nothing waiting. X: climb off.".to_string()
}

/// What to do next at the wheel of a car off the ferry, or by its ramp
/// (M36).
fn ferry_hint(world: &World) -> Option<String> {
    use crate::layout::ferry::RAMP_END;
    let w = &world.worker;
    let f = &world.ferries;
    if let Hands::Car { car } = w.hands {
        let at = f.cars.iter().find(|c| c.id == car).map_or(w.pos, |c| c.pos);
        let square = |bay: usize| {
            let off = at - crate::layout::ferry::BAYS[bay];
            let t = &world.tuning.ferry;
            f.cars.iter().any(|c| c.id == car && c.upright) && off.x.abs() <= t.clean_x && off.y.abs() <= t.clean_y
        };
        let hint = if let Some(bay) = crate::ferry::bay_at(f, at, &world.tuning) {
            if square(bay) { "Z: park here." } else { "Z: park here, but it isn't square." }
        } else if f.free_bays().is_empty() {
            "The car park is full. Wait for one."
        } else {
            "Park it in a free bay, Z."
        };
        return Some(hint.to_string());
    }
    if w.hands != Hands::Empty || f.on_ramp().is_none() {
        return None;
    }
    if w.near(RAMP_END, world.tuning.ferry.reach + 4.0) {
        return Some("Z: drive the car off.".to_string());
    }
    if world.boat().is_none() && w.pos.x < crate::layout::SCREEN_W {
        return Some("A car waits at the ferry ramp.".to_string());
    }
    None
}

/// What to do next on the bunker barge, or by its stair (M30).
fn barge_hint(world: &World) -> Option<String> {
    use crate::bunker::{self, Bunker, STAIR};
    let w = &world.worker;
    let b = &world.barge;
    let t = &world.tuning.bunker;
    if !world.port.bunkers() {
        return None;
    }
    let wanting: Vec<Vec2> = [(0.0, &world.terminal), (crate::layout::east::DX, &world.east)]
        .into_iter()
        .flat_map(|(dx, term)| {
            term.feeders
                .iter()
                .filter(|s| s.phase == FeederPhase::Alongside && s.bunker == Bunker::Wants)
                .map(move |s| bunker::point(s, dx))
        })
        .collect();
    if w.hands == Hands::Empty {
        if w.near(STAIR, t.mount_reach + 4.0) && b.home(&world.tuning) && world.workers().iter().all(|o| o.hands != Hands::Barge) {
            return Some(if wanting.is_empty() { "Z: the barge. No ship wants fuel." } else { "Z: board the bunker barge." }.to_string());
        }
        return None;
    }
    if w.hands != Hands::Barge {
        return None;
    }
    let slow = b.speed() <= t.slow;
    let hint = if b.pumped > 0 {
        "Hold Z until the bar is full."
    } else if !b.full {
        if b.home(&world.tuning) { "Hold still here to fill up." } else { "Empty. Back to the mooring to fill." }
    } else if wanting.iter().any(|p| p.distance(b.pos) <= t.reach) {
        if slow { "Hold Z to pump the fuel in." } else { "Slow down by the yellow flag." }
    } else if !wanting.is_empty() {
        "Steer to the yellow flag on its side."
    } else if b.home(&world.tuning) {
        "No ship wants fuel. X: climb off."
    } else {
        "Nothing to fuel. Back to the mooring."
    };
    Some(hint.to_string())
}

/// The ship's way under its pilot, green when slow enough to stop on the
/// mark.
fn pilot_gauge(world: &World, d: &mut DrawList) {
    if !world.workers().iter().any(|w| w.hands == Hands::Pilot) {
        return;
    }
    let Some(ship) = crate::deep::underway(&world.terminal) else {
        return;
    };
    let p = &world.tuning.pilot;
    let at = ship.bridge() + vec2(-10.0, -34.0);
    d.rect(Rect::new(at.x, at.y, 20.0, 4.0), pal::INK).tag("hud", 9);
    let speed = ship.vel.length();
    let share = (speed / p.top).clamp(0.0, 1.0);
    let color = if speed <= p.slow { pal::GREEN } else { pal::RED };
    d.rect(Rect::new(at.x + 1.0, at.y + 1.0, (18.0 * share).max(1.0), 2.0), color).tag("hud", 9);
    // A mark at its middle, the point to stop between the yellow buoys:
    // green once it is near enough.
    let near = ship.pos.distance(crate::layout::deep::TURN) <= p.reach;
    let color = if near { pal::GREEN } else { pal::YELLOW };
    // Under its south side, pointing up at it, clear of the top bar.
    let mid = ship.at(vec2(0.0, ship.class.half().y + 2.0));
    let mid = vec2(mid.x.round(), mid.y.round());
    for k in 0..3 {
        let w = k as f32;
        let y = mid.y + k as f32;
        d.line(vec2(mid.x - w, y), vec2(mid.x + w, y), color).tag("pilot_mark", 0);
    }
}

/// The next thing to do bringing a Panamax in, if anything.
fn deep_hint(world: &World) -> Option<String> {
    use crate::layout::deep::{PILOT_STATION, TURN};
    let w = &world.worker;
    let t = &world.terminal;
    let tuning = &world.tuning;
    let ship = crate::deep::underway(t);
    match w.hands {
        Hands::Pilot => {
            let ship = ship?;
            if ship.contact {
                return Some("On the bank! Steer off it.".to_string());
            }
            if ship.heading.abs() > 0.08 {
                let way = if ship.heading > 0.0 { "down" } else { "up" };
                return Some(format!("Hold left and {way} to straighten her."));
            }
            if ship.pos.distance(TURN) > 60.0 {
                return Some("Left ahead, right astern, up/down helm".to_string());
            }
            if ship.vel.length() > tuning.pilot.slow {
                return Some("Slow down. Right is astern.".to_string());
            }
            Some("Stop its mark between the buoys.".to_string())
        }
        Hands::Tug => {
            let Some(ship) = ship.filter(|s| s.phase == FeederPhase::Turning) else {
                if t.tug.pos.distance(t.tug_home()) <= tuning.tug.home_reach {
                    return Some("X: climb off at the stair.".to_string());
                }
                return Some("Back to the stair, at the west end.".to_string());
            };
            let near = ship.class.berth().y - ship.pos.y < 12.0;
            if near && ship.vel.y > tuning.tug.fender_ok * 0.7 {
                return Some("Easy! Let it slow near the quay.".to_string());
            }
            if ship.heading.abs() > 0.03 {
                return Some("Push the high end to turn it flat.".to_string());
            }
            Some("Push the ship flat to the fenders.".to_string())
        }
        Hands::Empty => {
            let home = t.tug.pos.distance(t.tug_home()) <= tuning.tug.home_reach;
            if home && world.port.panamax() && w.near(t.tug_stair(), tuning.tug.mount_reach) {
                return Some("Z: take the tug.".to_string());
            }
            let ship = ship?;
            match ship.phase {
                FeederPhase::Channel => {
                    if w.near(PILOT_STATION, tuning.pilot.mount_reach) {
                        return Some("Z: board as its pilot.".to_string());
                    }
                    Some(format!("{} waits. To the pilot post.", ship.name))
                }
                _ => {
                    if w.near(t.tug_stair(), tuning.tug.mount_reach) {
                        return Some("Z: take the tug.".to_string());
                    }
                    Some(format!("The {} waits for the tug.", ship.class.name()))
                }
            }
        }
        _ => None,
    }
}

/// The next thing to do at the container berth.
fn terminal_hint(world: &World) -> String {
    let w = &world.worker;
    let t = &world.terminal;
    let tuning = &world.tuning;
    let c = &t.crane;
    let steady = c.steady(tuning);
    match w.hands {
        Hands::Crane if c.fault.is_some() => "The crane has broken down. X: climb down.".to_string(),
        Hands::Crane => {
            if t.on_spreader().is_some() {
                let at = c.spreader();
                if (at.y - LANE_Y).abs() > tuning.crane.hook {
                    return "Bring it in over the lane.".to_string();
                }
                let tr = &t.tractor;
                let under = t.on_trailer().is_none()
                    && (tr.pos.x - at.x).abs() <= tuning.crane.reach
                    && (tr.pos.y - LANE_Y).abs() <= tuning.crane.hook;
                let ground = (0..GROUND.len())
                    .any(|g| (GROUND[g] - at.x).abs() <= tuning.crane.reach && t.on_ground(g).is_none());
                if !under && !ground {
                    return "Line up on a free mark in the lane.".to_string();
                }
                if !steady {
                    return "Let the swing die, then Z.".to_string();
                }
                return if under { "Z: set it on the tractor.".to_string() } else { "Z: set it down.".to_string() };
            }
            if t.alongside().is_some_and(|f| f.left() > 0) {
                if t.bay_under(tuning).is_none() {
                    return "Run out over a bay of the ship.".to_string();
                }
                return if steady { "Z: pick up the box.".to_string() } else { "Let the swing die, then Z.".to_string() };
            }
            "No boxes aboard. X: climb down.".to_string()
        }
        Hands::Pilot | Hands::Tug => "Back to the quay.".to_string(),
        Hands::Tractor => {
            let tr = &t.tractor;
            let slow = tr.speed() <= tuning.tractor.slow;
            if let Some(k) = t.on_trailer() {
                let row = t.boxes[k].row;
                let name = ROW_NAMES[row];
                let near = (0..SLOTS)
                    .any(|s| slot(row, s).distance(tr.pos) <= tuning.tractor.reach && !t.slot_taken(row, s));
                if !near {
                    return format!("Take it to a slot in row {name}.");
                }
                return if slow { format!("Z: set it in row {name}.") } else { "Slow down to set it down.".to_string() };
            }
            let near = (0..GROUND.len()).any(|g| {
                t.on_ground(g).is_some() && vec2(GROUND[g], LANE_Y).distance(tr.pos) <= tuning.tractor.reach
            });
            if near {
                return if slow { "Z: load the box.".to_string() } else { "Slow down to load it.".to_string() };
            }
            if (0..GROUND.len()).any(|g| t.on_ground(g).is_some()) {
                return "Drive up to a box in the lane.".to_string();
            }
            if t.alongside().is_some() {
                return "Wait in the lane under the crane.".to_string();
            }
            "Nothing to move. X: climb off.".to_string()
        }
        Hands::Stacker => stacker_hint(world),
        _ => {
            let reefers: Vec<_> = t.boxes.iter().filter(|b| b.needs_power()).collect();
            if w.hands == Hands::Empty
                && reefers.iter().any(|b| w.near(terminal::box_at(t, b), tuning.reefer.reach))
            {
                return "Z: plug in the reefer.".to_string();
            }
            let held: Vec<_> = t.boxes.iter().filter(|b| b.held()).collect();
            if w.hands == Hands::Empty && held.iter().any(|b| w.near(terminal::box_at(t, b), tuning.customs.reach)) {
                return "Hold Z to inspect it for customs.".to_string();
            }
            if c.fault.is_some() && w.hands == Hands::Empty {
                return if w.near(c.ladder(), tuning.crane.mount_reach) {
                    "Z when the needle is in the green.".to_string()
                } else {
                    "The crane is broken. Fix it at its ladder.".to_string()
                };
            }
            if w.near(c.ladder(), tuning.crane.mount_reach) {
                return "Z: climb up to the crane.".to_string();
            }
            if w.near(t.tractor.pos, tuning.tractor.mount_reach) {
                return "Z: climb on the tractor.".to_string();
            }
            let taken: Vec<u8> =
                world.workers().iter().filter(|o| o.hands == Hands::Stacker && !o.east).map(|o| o.unit).collect();
            let stacker = crate::gate::free_near(t, &taken, w.pos);
            if t.gate && stacker.is_some_and(|(_, s)| w.near(s.pos, tuning.stacker.mount_reach)) {
                return "Z: climb on the reach stacker.".to_string();
            }
            if !reefers.is_empty() {
                return "A reefer in the yard needs power.".to_string();
            }
            if !held.is_empty() {
                return "Customs wants a box looked at.".to_string();
            }
            if (0..GROUND.len()).any(|g| t.on_ground(g).is_some()) {
                return "Boxes are down. Get the tractor.".to_string();
            }
            if crate::gate::train_room(t) && crate::gate::for_rail(t) > 0 {
                return "The train is in. Get the stacker.".to_string();
            }
            if crate::checks::held(t).is_some() {
                return "A truck waits at the gate house.".to_string();
            }
            if t.trucks.iter().any(|truck| truck.waiting()) {
                return "A truck waits. Get the stacker.".to_string();
            }
            if t.alongside().is_some_and(|f| f.left() > 0) {
                return "A feeder is in. Climb the crane.".to_string();
            }
            if let Some(f) = t.feeders.iter().find(|f| f.phase == FeederPhase::Arriving) {
                return format!("The {} is coming in.", f.name);
            }
            if !world.port.feeders() {
                return "Dredge to 9 m to bring feeders.".to_string();
            }
            "The berth is quiet.".to_string()
        }
    }
}

/// You are on the small quay's side of the port, or driving its forklift.
pub fn on_quay(world: &World) -> bool {
    world.port.quay_open() && (world.worker.pos.x > QUAY_X - 10.0 || world.worker.hands == Hands::Forklift)
}

/// The coaster alongside: its name, its locks, its cargo.
fn coaster_bar(c: &Coaster, d: &mut DrawList) {
    d.rect(Rect::new(0.0, 11.0, W, 10.0), pal::NIGHT).tag("hud", 5);
    d.rect(Rect::new(0.0, 20.0, W, 1.0), pal::INK).tag("hud", 5);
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
    let t = &world.tuning.forklift;
    for (second, lift) in world.quay.lifts() {
        let driving = world.workers().iter().any(|w| w.hands == Hands::Forklift && w.unit == u8::from(second));
        if !driving {
            continue;
        }
        // Over the guard and its beacon.
        let at = lift.pos + vec2(-10.0, -27.0);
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
}

/// The berthed boat's name and its jobs, each green when done.
fn jobs_bar(world: &World, boat: &Boat, d: &mut DrawList) {
    let _ = world;
    d.rect(Rect::new(0.0, 11.0, W, 10.0), pal::NIGHT).tag("hud", 5);
    d.rect(Rect::new(0.0, 20.0, W, 1.0), pal::INK).tag("hud", 5);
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
    if boat.catch > 0 {
        jobs.push(("FISH", crate::market::left(boat) == 0));
    }
    let mut at = 4.0 + 8.0 * (boat.name.len() as f32 + 1.0);
    for (label, done) in jobs {
        let color = if done { pal::GREEN } else { pal::YARD_LIT };
        d.text(vec2(at, 12.0), label, color).tag("hud", 5);
        at += 8.0 * (label.len() as f32 + 1.0);
        if done {
            // A tick in the space after it.
            icon(d, Icon::Done, vec2(at - 8.0, 12.0), "hud", 5);
        }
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
            let width = mooring::band(world.terminal.weather, &world.tuning);
            let band = width * 30.0;
            d.rect(Rect::new(at.x + 16.0 - band / 2.0, at.y + 1.0, band, 3.0), pal::GREEN)
                .tag("hud", 2);
            let cursor = meter(world.frame, since, &world.tuning);
            let color = if in_band(cursor, width) { pal::HULL_LIT } else { pal::YELLOW };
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

/// A panel: dark, in a timber frame lit along its top, a brass stud at each
/// corner.
pub fn frame(d: &mut DrawList, r: Rect, tag: &'static str, id: u32) {
    d.rect(Rect::new(r.x + 3.0, r.y + 3.0, r.w, r.h), pal::INK).blend(Blend::Darker).tag(tag, id);
    d.rect(r, pal::INK).tag(tag, id);
    d.rect_outline(r, pal::PLANK_DARK).tag(tag, id);
    d.rect_outline(Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0), pal::PLANK).tag(tag, id);
    d.line(vec2(r.x, r.y), vec2(r.right() - 1.0, r.y), pal::PLANK_LIT).tag(tag, id);
    d.line(vec2(r.x, r.y), vec2(r.x, r.bottom() - 1.0), pal::PLANK_LIT).tag(tag, id);
    for x in [r.x + 1.0, r.right() - 4.0] {
        for y in [r.y + 1.0, r.bottom() - 4.0] {
            d.rect(Rect::new(x, y, 3.0, 3.0), pal::BRASS).tag(tag, id);
            d.rect(Rect::new(x, y, 2.0, 2.0), pal::YELLOW).tag(tag, id);
            d.rect(Rect::new(x, y, 1.0, 1.0), pal::HULL_LIT).tag(tag, id);
        }
    }
}

/// The end of the day: what it came to, and the mastery of each job and who
/// is hired for it. The port board opens from here for hiring and building.
fn summary(world: &World, d: &mut DrawList) {
    let panel = Rect::new(40.0, 14.0, 240.0, 162.0);
    d.rect(Rect::new(0.0, 11.0, W, H - 11.0), pal::INK).blend(Blend::Darker).tag("hud", 6);
    frame(d, panel, "hud", 6);
    let s = &world.day.stats;
    let x = panel.x + 12.0;
    let edge = panel.right() - 12.0;
    let mut y = panel.y + 8.0;
    d.text(vec2(x, y), format!("END OF DAY {}", world.day.number), pal::YELLOW).tag("hud", 6);
    // Tomorrow's weather, when it is anything but clear.
    let next = Weather::of_day(world.day.number + 1, &world.tuning);
    if next != Weather::Clear {
        let text = format!("NEXT {}", next.name());
        let left = edge - 8.0 * text.len() as f32;
        if let Some(look) = weather_icon(next) {
            icon(d, look, vec2(left - 10.0, y), "hud", 6);
        }
        d.text(vec2(left, y), text, pal::FOAM).tag("hud", 6);
    }
    // Nine jobs, with the deep basin, leave less room under the title.
    let nine = world.port.jobs().len() > 7;
    y += if nine { 11.0 } else { 14.0 };
    // With the container berth there are seven jobs to list, so the day's
    // figures fold into fewer rows.
    let big = world.port.terminal_open();
    let jobs = world.port.jobs().len();
    let ten = jobs > 9;
    let mut rows = if ten {
        // Ten jobs or more: the mastery list goes into two columns below, so
        // the figures keep their rows, two to a row.
        let mut rows = vec![
            ("Boats served, lost", format!("{}, {}", s.served, s.lost)),
            ("Earned, wages", format!("${}, -${}", s.earned, s.wages)),
            ("Pallets, boxes", format!("{}, {}", s.pallets, s.boxes)),
        ];
        if world.port.build(crate::port::Project::Gate) == crate::port::Build::Done {
            rows.push(("Out by road, rail", format!("{}, {}", s.trucked, s.railed)));
        }
        rows
    } else if big {
        vec![
            ("Boats served, lost", format!("{}, {}", s.served, s.lost)),
            ("Earned", format!("${}", s.earned)),
            ("Wages", format!("-${}", s.wages)),
            ("Pallets, boxes", format!("{}, {}", s.pallets, s.boxes)),
        ]
    } else {
        vec![
            ("Boats served", s.served.to_string()),
            ("Boats lost", s.lost.to_string()),
            ("Earned", format!("${}", s.earned)),
            ("Wages", format!("-${}", s.wages)),
        ]
    };
    if !big {
        if world.port.coasters() || s.coasters > 0 {
            rows.push(("Coasters, pallets", format!("{}, {}", s.coasters, s.pallets)));
        } else {
            rows.push(("Spilled", format!("{} L", s.spilled)));
        }
    }
    if s.built > 0 {
        rows.push(("Building", format!("-${}", s.built)));
    } else if s.damaged > 0 {
        rows.push(("Damaged", s.damaged.to_string()));
    } else {
        rows.push(("Lines parted", s.parted.to_string()));
    }
    let step = if big {
        8.0
    } else if world.port.quay_open() {
        9.0
    } else {
        10.0
    };
    for (label, value) in rows {
        d.text(vec2(x, y), label, pal::HULL_LIT).tag("hud", 6);
        d.text(vec2(edge - 8.0 * value.len() as f32, y), &value, pal::HULL_LIT).tag("hud", 6);
        y += step;
    }
    y += 2.0;
    if ten {
        mastery_columns(world, x, edge, y, d);
    } else {
        mastery_list(world, x, edge, y, d);
    }
    if world.board.is_none() {
        let hover = crate::board::target_at(world, world.prev_input.pointer);
        let live = crate::board::summary_ready(world);
        let next = format!("Day {}  Z", world.day.number + 1);
        let open = hover == Some(crate::board::Target::OpenBoard);
        crate::board::button(d, crate::board::SUMMARY_BOARD, "Board  Enter", false, true, open, 8);
        let over = hover == Some(crate::board::Target::NextDay);
        crate::board::button(d, crate::board::SUMMARY_NEXT, &next, false, live, over, 9);
    }
}

/// Each job, its mastery, and who is hired for it or how far to the next level.
fn mastery_list(world: &World, x: f32, edge: f32, mut y: f32, d: &mut DrawList) {
    let s = &world.day.stats;
    d.text(vec2(x, y), "MASTERY", pal::YELLOW).tag("hud", 6);
    d.text(vec2(edge - 8.0 * 5.0, y), "HIRED", pal::YELLOW).tag("hud", 6);
    let jobs = world.port.jobs();
    y += match jobs.len() {
        0..=3 => 12.0,
        4..=7 => 11.0,
        _ => 10.0,
    };
    let step = match jobs.len() {
        0..=3 => 10.0,
        4..=5 => 9.0,
        _ => 8.0,
    };
    for job in jobs.iter().copied() {
        let level = world.mastery.level(job, &world.tuning);
        let up = s.mastered.iter().any(|(j, _)| *j == job);
        let color = if up { pal::GREEN } else { pal::HULL_LIT };
        d.text(vec2(x, y), job.name(), color).tag("hud", 6);
        star_row(d, level, vec2(x + 88.0, y), "hud", 6);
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
}

/// The same in two columns, for a port of ten jobs or more: each job's name,
/// green if it is hired, and its level as marks, green if it rose today. The
/// Crew tab has who is hired and how far each job is from its next level.
fn mastery_columns(world: &World, x: f32, edge: f32, mut y: f32, d: &mut DrawList) {
    let s = &world.day.stats;
    d.text(vec2(x, y), "MASTERY", pal::YELLOW).tag("hud", 6);
    let legend = "HIRED";
    d.text(vec2(edge - 8.0 * legend.len() as f32, y), legend, pal::GREEN).tag("hud", 6);
    y += 10.0;
    let jobs = world.port.jobs();
    let half = jobs.len().div_ceil(2);
    let column = (edge - x) / 2.0;
    // Nine rows a column, with the ferry, sit a pixel closer; ten, with the
    // launch, closer still.
    let pitch = match half {
        0..=8 => 9.0,
        9 => 8.0,
        _ => 7.0,
    };
    for (k, job) in jobs.iter().copied().enumerate() {
        let at = vec2(x + column * (k / half) as f32, y + pitch * (k % half) as f32);
        let hired = world.crew.iter().any(|hand| hand.job == job);
        let name = if hired { pal::GREEN } else { pal::HULL_LIT };
        d.text(at, job.name(), name).tag("summary_job", job.index() as u32);
        let level = world.mastery.level(job, &world.tuning);
        let up = s.mastered.iter().any(|(j, _)| *j == job);
        star_row(d, level, at + vec2(72.0, 0.0), if up { "hud_risen" } else { "hud" }, 6);
        if up {
            // It rose today: a green line under its stars.
            d.line(at + vec2(72.0, 7.0), at + vec2(95.0, 7.0), pal::GREEN).tag("hud", 6);
        }
    }
}

/// A level as filled and empty marks: "[##-]".
pub fn stars(level: u8) -> String {
    let filled = usize::from(level.min(TOP));
    format!("[{}{}]", "#".repeat(filled), "-".repeat(usize::from(TOP) - filled))
}

/// The next thing to do, in a line of at most 39 characters.
/// A fire in either yard, or the extinguisher in hand (M34).
fn fire_hint(world: &World) -> Option<String> {
    let w = &world.worker;
    let tuning = &world.tuning;
    let dx = crate::layout::east::DX;
    let fires: Vec<Vec2> = [(0.0, &world.terminal), (dx, &world.east)]
        .into_iter()
        .filter_map(|(dx, t)| crate::fire::burning_at(t).map(|at| at + vec2(dx, 0.0)))
        .collect();
    match w.hands {
        Hands::Extinguisher => Some(if fires.iter().any(|&at| w.near(at, tuning.fire.spray_reach)) {
            "Hold Z to spray the fire.".to_string()
        } else if fires.is_empty() {
            "The fire is out. X puts it back.".to_string()
        } else {
            "Take it to the burning box.".to_string()
        }),
        Hands::Empty if !fires.is_empty() => {
            let near = [0.0, dx].iter().any(|&dx| w.near(crate::fire::CABINET + vec2(dx, 0.0), tuning.fire.reach));
            Some(if near { "Z: take the extinguisher.".to_string() } else { "Fire in the yard! Get the extinguisher.".to_string() })
        }
        _ => None,
    }
}

/// At either gate house with a truck at its barrier: the pass and the
/// plate to read against each other (M33).
fn pass_hint(world: &World) -> Option<String> {
    let w = &world.worker;
    if w.hands != Hands::Empty {
        return None;
    }
    [(0.0, &world.terminal), (crate::layout::east::DX, &world.east)].into_iter().find_map(|(dx, t)| {
        let k = crate::checks::held(t)?;
        let p = t.trucks[k].pass.as_ref()?;
        w.near(crate::checks::BOOTH + vec2(dx, 0.0), world.tuning.checks.reach)
            .then(|| format!("Pass {}, plate {}. Z in, X away.", p.shown, p.plate))
    })
}

/// Carrying a crate of fish: where to take it.
/// The launch (M40): at its stair, whether anyone wants a ride; aboard,
/// where to go next and what Z does there.
pub fn launch_hint(world: &World) -> Option<String> {
    use crate::launch::Owner;
    use crate::layout::launch::STAIR;
    if !world.port.moorings() {
        return None;
    }
    let w = &world.worker;
    let m = &world.moorings;
    let t = &world.tuning.launch;
    if w.hands == Hands::Empty {
        let free = world.workers().iter().all(|o| o.hands != Hands::Launch);
        if w.near(STAIR, t.mount_reach + 4.0) && free && m.launch.home(&world.tuning) {
            let hint = if m.waiting().is_empty() { "Z: the launch. Nobody wants a ride." } else { "Z: take the launch." };
            return Some(hint.to_string());
        }
        return None;
    }
    if w.hands != Hands::Launch {
        return None;
    }
    let l = &m.launch;
    let slow = l.speed() <= t.slow;
    if let Some(to) = m.destination() {
        let ashore = m.yacht(l.rider?).is_some_and(|y| y.owner == (Owner::Riding { ashore: true }));
        let hint = if l.pos.distance(to) <= t.reach {
            if slow { "Z: let them off." } else { "Slow down to let them off." }
        } else if ashore {
            "Take them to the stair."
        } else {
            "Take them back to their yacht."
        };
        return Some(hint.to_string());
    }
    let waiting = m.waiting();
    if waiting.iter().any(|p| l.pos.distance(*p) <= t.reach) {
        return Some(if slow { "Z: take them aboard." } else { "Slow down to take them aboard." }.to_string());
    }
    if let Some(near) = waiting.iter().min_by(|a, b| a.distance(l.pos).total_cmp(&b.distance(l.pos))) {
        let hint = if near.distance(crate::layout::launch::HOME) < 1.0 { "Someone waits at the stair." } else { "A yacht wants a ride ashore." };
        return Some(hint.to_string());
    }
    Some(if l.home(&world.tuning) { "Nobody waits. X: step ashore." } else { "Nobody waits. Back to the stair." }.to_string())
}

fn market_hint(world: &World) -> Option<String> {
    let Hands::Crate { .. } = world.worker.hands else { return None };
    if world.worker.near(crate::layout::market::COUNTER, world.tuning.market.reach) {
        return Some("Z: sell the fish.".to_string());
    }
    Some("Take the fish to the market stall.".to_string())
}

pub fn hint(world: &World) -> String {
    if let Some(hint) = crate::training::hint(world) {
        return hint;
    }
    if let Some(board) = &world.board {
        return crate::board::hint(board);
    }
    if let Stage::Summary { .. } = world.day.stage {
        return "Z: next day. Enter: the port board.".to_string();
    }
    if let Some(hint) = crate::training::door_hint(world) {
        return hint;
    }
    // Before the pier's jobs are learned, the shed comes first.
    if Job::PIER.iter().any(|job| !world.training.knows(*job)) {
        return "Learn the jobs at the training shed.".to_string();
    }
    let hint = work_hint(world);
    // With nothing to do here, a course waiting at the shed is (M42).
    let quiet = QUIET.contains(&hint.as_str()) || hint.starts_with("Next goal:");
    if quiet && crate::training::built(world) && !crate::training::waiting(world).is_empty() {
        return "New course: go to the training shed.".to_string();
    }
    hint
}

/// The hint line's words when there is nothing to do where you are.
const QUIET: [&str; 3] = ["The berth is quiet.", "A boat is due soon.", "The quay is quiet."];

/// The hint line for the work about you.
fn work_hint(world: &World) -> String {
    if let Some(hint) = shunt_hint(world) {
        return hint;
    }
    if let Some(hint) = barge_hint(world) {
        return hint;
    }
    if let Some(hint) = ferry_hint(world) {
        return hint;
    }
    if let Some(hint) = market_hint(world) {
        return hint;
    }
    if let Some(hint) = launch_hint(world) {
        return hint;
    }
    if let Some(hint) = pass_hint(world) {
        return hint;
    }
    if let Some(hint) = fire_hint(world) {
        return hint;
    }
    if on_terminal(world) {
        if let Some(hint) = deep_hint(world) {
            return hint;
        }
        return terminal_hint(world);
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
        if world.gale() == crate::storm::Gale::Blowing {
            return "The storm is here. Boats wait.".to_string();
        }
        if world.day.closing(&world.tuning) {
            return "Closing time. The day is nearly done.".to_string();
        }
        return match world.ledger.last() {
            Some(bill) => format!("Paid ${}. The next boat is due.", bill.total),
            None => match crate::goals::current(world) {
                Some(goal) => format!("Next goal: {}.", goal.name()),
                None => "A boat is due soon.".to_string(),
            },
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
        Hands::Empty | Hands::Forklift | Hands::Crane | Hands::Tractor | Hands::Pilot | Hands::Tug | Hands::Stacker | Hands::Barge | Hands::Extinguisher | Hands::Car { .. } | Hands::Crate { .. } | Hands::Launch | Hands::Shunter => {}
    }
    let gale = world.gale();
    if gale.near() && boat.moored() {
        for (i, line) in boat.lines.iter().enumerate() {
            if line.state == LineState::Fast && !line.doubled {
                if w.near(BOLLARDS[i], world.tuning.worker.reach) {
                    return format!("Z: double up the {} line.", end_name(i));
                }
                return "Storm! Double up both lines.".to_string();
            }
        }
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
    if world.port.market() && crate::market::left(boat) > 0 && !boat.settled {
        if w.near(crate::layout::market::HATCH, world.tuning.market.reach) {
            return "Z: take a crate of fish.".to_string();
        }
        return "It has fish. Go to its hatch.".to_string();
    }
    if gale == crate::storm::Gale::Blowing {
        return "No boat leaves in the storm.".to_string();
    }
    "All done. Cast off: Z at each bollard.".to_string()
}

/// The next thing to do on the small quay.
fn quay_hint(world: &World) -> String {
    let w = &world.worker;
    let t = &world.tuning.forklift;
    let pallets = &world.quay.pallets;
    // The forklift you drive, or the nearest nobody does.
    let driven = |second: bool| world.workers().iter().any(|o| o.hands == Hands::Forklift && o.unit == u8::from(second));
    let free = world
        .quay
        .lifts()
        .filter(|(second, _)| !driven(*second))
        .min_by(|a, b| a.1.pos.distance(w.pos).total_cmp(&b.1.pos.distance(w.pos)));
    let lift = match (w.hands, free) {
        (Hands::Forklift, _) => world.quay.lift(w.unit == 1).unwrap_or(&world.quay.forklift),
        (_, Some((_, lift))) => lift,
        _ => &world.quay.forklift,
    };
    if w.hands == Hands::Forklift {
        let store = world.quay.warehouse && crate::warehouse::room(&world.quay, &world.tuning);
        let loaded = forklift::on_forks(pallets, w.unit == 1).is_some();
        if loaded && store {
            if lift.forks().distance(crate::layout::warehouse::DOOR) > t.reach {
                return "Take it in at the warehouse door.".to_string();
            }
            return if lift.speed() <= t.gentle {
                "Z: set it inside.".to_string()
            } else {
                "Slow down to set it in gently.".to_string()
            };
        }
        if loaded {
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
        let yard = pallets.iter().any(|p| matches!(p.spot, forklift::Spot::Yard { .. }));
        if store && yard {
            return "Lift a yard pallet for the warehouse.".to_string();
        }
        if world.quay.warehouse && yard {
            return "The warehouse is full. Wait for a truck.".to_string();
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
        if pallets.iter().any(|p| p.spot == Spot::Apron) && free.is_some() {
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
