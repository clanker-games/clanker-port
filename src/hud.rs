//! The HUD: money and the boat's jobs along the top, the next thing to do
//! along the bottom, and the wrap meter and fuel gauge beside the worker.

use engine::prelude::*;

use crate::World;
use crate::boat::{LineState, Phase};
use crate::fuel::{self, PUMP_REACH};
use crate::layout::{BOLLARDS, PUMP, quay_below};
use crate::mooring::{self, in_band, meter};
use crate::scene::pal;
use crate::worker::Hands;

const W: f32 = CANVAS_W as f32;
const H: f32 = CANVAS_H as f32;

pub fn draw(world: &World, d: &mut DrawList) {
    d.camera(Vec2::ZERO);
    top_bar(world, d);
    gauges(world, d);
    let hint = hint(world);
    d.rect(Rect::new(0.0, H - 11.0, W, 11.0), pal::INK).tag("hud", 1);
    d.text(vec2(4.0, H - 9.0), &hint, pal::HULL_LIT).tag("hud", 1);
}

fn top_bar(world: &World, d: &mut DrawList) {
    d.rect(Rect::new(0.0, 0.0, W, 11.0), pal::INK).tag("hud", 0);
    let money = format!("${}", world.ledger.money);
    d.text(vec2(4.0, 2.0), &money, pal::YELLOW).tag("hud", 0);
    if let Some(boat) = &world.boat {
        // The boat's jobs, each ticked green when done.
        let name = boat.name.as_str();
        let x = W - 4.0 - 8.0 * (name.len() as f32 + 14.0);
        d.text(vec2(x, 2.0), name, pal::HULL_LIT).tag("hud", 0);
        let jobs = [
            ("BOW", boat.lines[0].state == LineState::Fast || boat.phase == Phase::Departing),
            ("STN", boat.lines[1].state == LineState::Fast || boat.phase == Phase::Departing),
            ("FUEL", boat.fueled),
        ];
        let mut at = x + 8.0 * (name.len() as f32 + 1.0);
        for (label, done) in jobs {
            let color = if done { pal::GREEN } else { pal::YARD_LIT };
            d.text(vec2(at, 2.0), label, color).tag("hud", 0);
            at += 8.0 * (label.len() as f32 + 1.0);
        }
    } else if let Some(bill) = world.ledger.last() {
        let line = format!("{} paid ${}", bill.name, bill.total);
        let x = W - 4.0 - 8.0 * line.len() as f32;
        d.text(vec2(x, 2.0), &line, pal::GREEN).tag("hud", 0);
    }
}

/// The wrap meter over a bollard being wrapped, the fuel gauge over the fuel
/// point while the nozzle is there.
fn gauges(world: &World, d: &mut DrawList) {
    let Some(boat) = &world.boat else { return };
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
    if fuel::at_fuel_point(&world.worker, boat, &world.tuning) || boat.filling {
        let at = world.worker.pos + vec2(8.0, -16.0);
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

/// The next thing to do, in a line of at most 39 characters.
pub fn hint(world: &World) -> String {
    let Some(boat) = &world.boat else {
        return match world.ledger.last() {
            Some(bill) => format!("Paid ${}. The next boat is coming.", bill.total),
            None => "A boat is on its way.".to_string(),
        };
    };
    match boat.phase {
        Phase::Arriving => return format!("The {} is coming in.", boat.name),
        Phase::Departing => return format!("The {} is leaving.", boat.name),
        Phase::AtBerth => {}
    }
    let w = &world.worker;
    match w.hands {
        Hands::Line { line } => {
            if matches!(boat.lines[line].state, LineState::Wrapping { .. }) {
                return "Press Z in the green to wrap it.".to_string();
            }
            return format!("Take it to the {} bollard, Z.", end_name(line));
        }
        Hands::Nozzle => {
            if boat.fueled {
                return "Full! Hang the nozzle: Z at pump, or X.".to_string();
            }
            if !boat.moored() {
                return "Tie the boat off first. X drops it.".to_string();
            }
            if fuel::at_fuel_point(w, boat, &world.tuning) {
                return "Hold Z to fill. Let go on the line.".to_string();
            }
            return "Walk the hose to the yellow mark.".to_string();
        }
        Hands::Empty => {}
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
    if !boat.fueled {
        if w.near(PUMP, PUMP_REACH) {
            return "Z: take the fuel nozzle.".to_string();
        }
        return "It wants fuel. Go to the pump.".to_string();
    }
    "All done. Cast off: Z at each bollard.".to_string()
}

fn end_name(line: usize) -> &'static str {
    if line == 0 { "bow" } else { "stern" }
}

