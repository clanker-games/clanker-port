//! The harbor master's day, once the east berth is open: ships due wait at
//! the outer anchorage, out of sight, and are sent in to whichever berth is
//! free, the box berth first. A feeder sails straight in; a big ship goes to
//! the channel's mouth for its pilot, one big ship on the channel at a time.
//! A ship still at anchor when overtime ends sails on unpaid.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::layout::east::{DX, QUAY_X0, QUAY_X1};
use crate::port::Port;
use crate::terminal::{self, Class, Feeder, Phase, Terminal};
use crate::{Event, Ids, Tuning, seconds};

/// Which berth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Berth {
    /// The box berth, west of the east berth.
    West,
    East,
}

/// The harbor master's day.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Harbor {
    /// The ships due today, by clock, in order.
    pub due: Vec<(u32, Class)>,
    /// Ships at the outer anchorage, in the order they came.
    pub anchored: Vec<Feeder>,
    /// The clock each anchored ship came, in the same order.
    pub since: Vec<u32>,
    pub rng: Rng,
}

impl Default for Harbor {
    fn default() -> Self {
        Harbor { due: Vec::new(), anchored: Vec::new(), since: Vec::new(), rng: Rng::new(9) }
    }
}

impl Harbor {
    /// The day's ships, once the east berth is open: feeders spread over the
    /// day, and on its days a big ship, a Neo-Panamax on every so many.
    pub fn for_day(number: u32, port: &Port, tuning: &Tuning) -> Harbor {
        if !port.east_open() {
            return Harbor::default();
        }
        let mut rng = Rng::new(u64::from(number) * 3_301_919 + 41);
        let e = &tuning.east;
        let length = tuning.day.seconds;
        let last = tuning.day.last_at;
        let jitter = tuning.feeder.jitter;
        let mut due = Vec::new();
        let gap = if e.feeders > 1 { (last - e.feeder_first_at) / (e.feeders - 1) as f32 } else { 0.0 };
        for k in 0..e.feeders {
            let at = (e.feeder_first_at + gap * k as f32) * length + rng.range_f32(-jitter, jitter);
            due.push((seconds(at.clamp(0.0, last * length)), Class::Feeder));
        }
        let every = e.big_every.max(1);
        if number.is_multiple_of(every) {
            let neo = port.neo() && (number / every).is_multiple_of(tuning.neo.every.max(1));
            let p = &tuning.panamax;
            let first = if neo { tuning.neo.first_at } else { p.first_at };
            let at = first * length + rng.range_f32(-p.jitter, p.jitter);
            let class = if neo { Class::Neo } else { Class::Panamax };
            due.push((seconds(at.clamp(0.0, last * length)), class));
        }
        due.sort_by_key(|(at, _)| *at);
        Harbor { due, anchored: Vec::new(), since: Vec::new(), rng }
    }

    /// Nothing due and nobody waiting.
    pub fn done(&self) -> bool {
        self.due.is_empty() && self.anchored.is_empty()
    }
}

/// The berth `ship` would go to now, if any: the first free, west first. A
/// big ship also waits while another is on the channel, and for the box
/// berth while a ship crosses the channel to or from the east berth; a ship
/// for the east berth waits while a big ship passes it.
pub fn berth_for(ship: &Feeder, west: &Terminal, east: &Terminal) -> Option<Berth> {
    if ship.class.big() && (west.big_moving() || east.big_moving()) {
        return None;
    }
    let crossing = east.feeders.iter().any(|f| matches!(f.phase, Phase::Arriving | Phase::Departing));
    if west.free() && !(ship.class.big() && crossing) {
        Some(Berth::West)
    } else if east.free() && !passing(west) {
        Some(Berth::East)
    } else {
        None
    }
}

/// A big ship bound for or from the box berth off the east berth now, where
/// a feeder for the east berth would cross its way.
pub fn passing(west: &Terminal) -> bool {
    west.feeders.iter().any(|f| {
        let h = f.class.half().x;
        f.class.big()
            && matches!(f.phase, Phase::Channel | Phase::Departing)
            && f.pos.x + h > QUAY_X0
            && f.pos.x - h < QUAY_X1 + 120.0
    })
}

/// A step of the harbor master's day: ships due come to anchor, the first
/// that has a berth free is sent in, and at the end of overtime those left
/// sail on.
#[allow(clippy::too_many_arguments)]
pub fn step(
    harbor: &mut Harbor,
    west: &mut Terminal,
    east: &mut Terminal,
    clock: u32,
    ids: &mut Ids,
    stats: &mut DayStats,
    overtime: bool,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    west.beside = beside(east);
    while harbor.due.first().is_some_and(|(at, _)| clock >= *at) {
        let (_, class) = harbor.due.remove(0);
        let ship = terminal::make(&mut harbor.rng, ids, class, west.reefers, tuning);
        events.push(Event::ShipAnchored { ship: ship.id });
        harbor.anchored.push(ship);
        harbor.since.push(clock);
    }
    if overtime {
        for ship in harbor.anchored.drain(..) {
            terminal::turn_away(&ship, stats, events);
        }
        harbor.since.clear();
        return;
    }
    let sent = harbor.anchored.iter().enumerate().find_map(|(k, ship)| berth_for(ship, west, east).map(|b| (k, b)));
    if let Some((k, berth)) = sent {
        let ship = harbor.anchored.remove(k);
        harbor.since.remove(k);
        let to = match berth {
            Berth::West => west,
            Berth::East => east,
        };
        terminal::place(to, ship, events);
    }
}

/// The east berth's hulls lying at or off it, in the box berth's
/// coordinates: x from, x to, and their north side.
pub fn beside(east: &Terminal) -> Vec<[f32; 3]> {
    east.feeders
        .iter()
        .filter(|f| matches!(f.phase, Phase::Alongside | Phase::Turning))
        .map(|f| {
            let h = f.class.half();
            let corners = [f.at(vec2(-h.x, -h.y)), f.at(vec2(h.x, -h.y)), f.at(vec2(h.x, h.y)), f.at(vec2(-h.x, h.y))];
            let x0 = corners.iter().map(|c| c.x).fold(f32::MAX, f32::min);
            let x1 = corners.iter().map(|c| c.x).fold(f32::MIN, f32::max);
            let north = corners.iter().map(|c| c.y).fold(f32::MAX, f32::min);
            [x0 + DX, x1 + DX, north]
        })
        .collect()
}
