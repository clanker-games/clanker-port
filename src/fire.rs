//! Yard fires (M34). From a few days in, on some days a box in a berth's
//! yard catches fire. Smoke pours off it and it burns down bit by bit: left
//! long enough, the box and its cargo are lost and the line charges you for
//! them. A red cabinet by the yard holds an extinguisher: Z takes it, Z held
//! beside the burning box puts the fire out, X puts the extinguisher back.
//! While it burns, nobody may lift it and no truck takes it.

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::layout::terminal::{ROWS, SLOT_X0};
use crate::mastery::{Job, Mastery};
use crate::terminal::{Spot, Terminal, box_at};
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning, seconds};

/// The red cabinet with the extinguisher, at the yard's west end, clear of
/// row A's sign.
pub const CABINET: Vec2 = Vec2 { x: SLOT_X0 - 34.0, y: ROWS[0] + 6.0 };

/// A box on fire: which, how long it has burnt, and how long it has been
/// sprayed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fire {
    pub id: u32,
    pub burnt: u32,
    pub doused: u32,
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

/// The clock a fire breaks out in a berth's yard on day `day`, if one does:
/// none before `from_day`, then on about `share` of days, somewhere between
/// a quarter and two thirds of the way through a day `length` long.
pub fn starts_at(day: u32, east: bool, length: u32, tuning: &Tuning) -> Option<u32> {
    let f = &tuning.fire;
    if day < f.from_day {
        return None;
    }
    let h = mix(u64::from(day) * 0x2545_f491 + if east { 0x51ed } else { 0x0f1e });
    if (h % 1000) as f32 / 1000.0 >= f.share {
        return None;
    }
    let (from, to) = (length / 4, length * 2 / 3);
    Some(from + ((h >> 20) % u64::from((to - from).max(1))) as u32)
}

/// Sets a box in the yard alight once the day's time has come, if a box is
/// there to catch; then burns the fire on, and loses the box if it burns
/// out. Once a day only.
#[allow(clippy::too_many_arguments)]
pub fn burn(
    terminal: &mut Terminal,
    at: Option<u32>,
    clock: u32,
    east: bool,
    ledger: &mut Ledger,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    if let Some(at) = at
        && clock >= at
        && terminal.fire.is_none()
        && !terminal.burned_today
    {
        let yard: Vec<usize> =
            (0..terminal.boxes.len()).filter(|&k| matches!(terminal.boxes[k].spot, Spot::Yard { .. })).collect();
        if !yard.is_empty() {
            let k = yard[(mix(u64::from(at)) % yard.len() as u64) as usize];
            terminal.boxes[k].burning = true;
            terminal.fire = Some(Fire { id: terminal.boxes[k].id, burnt: 0, doused: 0 });
            terminal.burned_today = true;
            events.push(Event::FireStarted { east });
        }
    }
    let Some(fire) = terminal.fire.as_mut() else { return };
    fire.burnt += 1;
    if fire.burnt >= seconds(tuning.fire.burn) {
        let id = fire.id;
        terminal.fire = None;
        terminal.boxes.retain(|b| b.id != id);
        let cost = tuning.fire.loss;
        ledger.money -= cost;
        stats.earned -= cost;
        stats.burnt += 1;
        events.push(Event::BoxBurnt { east, cost });
    }
}

/// Where the burning box is, if one is.
pub fn burning_at(terminal: &Terminal) -> Option<Vec2> {
    let fire = terminal.fire?;
    terminal.boxes.iter().find(|b| b.id == fire.id).map(|b| box_at(terminal, b))
}

/// On foot at the cabinet, Z takes the extinguisher; holding it, Z held by
/// the burning box sprays it and X puts it back. Returns whether the input
/// went to the fire.
#[allow(clippy::too_many_arguments)]
pub fn act(
    worker: &mut Worker,
    terminal: &mut Terminal,
    held_a: bool,
    newly_a: bool,
    newly_b: bool,
    east: bool,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    let f = &tuning.fire;
    match worker.hands {
        Hands::Empty if newly_a && worker.near(CABINET, f.reach) => {
            worker.hands = Hands::Extinguisher;
            events.push(Event::ExtinguisherTaken { at: Place::NONE });
            true
        }
        Hands::Extinguisher if newly_b => {
            worker.hands = Hands::Empty;
            events.push(Event::ExtinguisherBack { at: Place::NONE });
            true
        }
        Hands::Extinguisher if held_a => {
            // Nothing burning in reach here: the other berth may have it.
            let Some(at) = burning_at(terminal) else { return false };
            if !worker.near(at, f.spray_reach) {
                return false;
            }
            let Some(fire) = terminal.fire.as_mut() else { return false };
            fire.doused += 1;
            if fire.doused >= seconds(f.douse) {
                let clean = fire.burnt < seconds(f.burn) / 2;
                let id = fire.id;
                terminal.fire = None;
                if let Some(b) = terminal.boxes.iter_mut().find(|b| b.id == id) {
                    b.burning = false;
                }
                stats.fires += 1;
                if clean {
                    mastery.credit(Job::Fire, 1, tuning, events);
                }
                events.push(Event::FireOut { east, clean });
            }
            true
        }
        _ => false,
    }
}
