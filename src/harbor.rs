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
use crate::terminal::{self, Class, Feeder, Phase, Pick, Terminal};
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
        let feeders = e.feeders + crate::reputation::extra_feeders(port.reputation.0);
        let gap = if feeders > 1 { (last - e.feeder_first_at) / (feeders - 1) as f32 } else { 0.0 };
        for k in 0..feeders {
            let at = (e.feeder_first_at + gap * k as f32) * length + rng.range_f32(-jitter, jitter);
            due.push((seconds(at.clamp(0.0, last * length)), Class::Feeder));
        }
        let every = e.big_every.max(1);
        if number.is_multiple_of(every) {
            let k = number / every;
            let ulcv = port.mega() && k.is_multiple_of(tuning.ulcv.every.max(1));
            let neo = !ulcv && port.neo() && k.is_multiple_of(tuning.neo.every.max(1));
            let p = &tuning.panamax;
            let first = if ulcv {
                tuning.ulcv.first_at
            } else if neo {
                tuning.neo.first_at
            } else {
                p.first_at
            };
            let at = first * length + rng.range_f32(-p.jitter, p.jitter);
            let class = if ulcv {
                Class::Ulcv
            } else if neo {
                Class::Neo
            } else {
                Class::Panamax
            };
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

/// The berths a ship may be sent to: a ULCV only the east berth.
pub fn berths(class: Class) -> &'static [Berth] {
    if class == Class::Ulcv { &[Berth::East] } else { &[Berth::West, Berth::East] }
}

/// The berth `ship` would go to now, if any: the one picked for it, or the
/// first free, west first. A big ship also waits while another is on the
/// channel, and for the box berth while a ship crosses the channel to or
/// from the east berth; a ship for the east berth waits while a big ship
/// passes it. A ULCV fills the channel: it comes in only when the box berth
/// has no big ship, and while it is in no big ship comes to the box berth.
pub fn berth_for(ship: &Feeder, west: &Terminal, east: &Terminal) -> Option<Berth> {
    let big = ship.class.big();
    if big && (west.big_moving() || east.big_moving()) {
        return None;
    }
    let crossing = east.feeders.iter().any(|f| matches!(f.phase, Phase::Arriving | Phase::Departing));
    let ulcv_in = east.feeders.iter().any(|f| f.class == Class::Ulcv);
    let west_ok = west.free() && !(big && (crossing || ulcv_in));
    let east_ok = east.free()
        && !passing(west)
        && !(ship.class == Class::Ulcv && west.feeders.iter().any(|f| f.class.big()));
    let allowed = |b: Berth| {
        berths(ship.class).contains(&b)
            && match ship.pick {
                Pick::Auto => true,
                Pick::West => b == Berth::West,
                Pick::East => b == Berth::East,
            }
    };
    if allowed(Berth::West) && west_ok {
        Some(Berth::West)
    } else if allowed(Berth::East) && east_ok {
        Some(Berth::East)
    } else {
        None
    }
}

/// The harbor master picks the next berth for anchored ship `id`, Auto,
/// West or East as it may go, and calls it in next.
pub fn pick(harbor: &mut Harbor, id: u32) {
    let Some(k) = harbor.anchored.iter().position(|f| f.id == id) else {
        return;
    };
    let ship = &mut harbor.anchored[k];
    let order: &[Pick] = if ship.class == Class::Ulcv { &[Pick::East] } else { &[Pick::Auto, Pick::West, Pick::East] };
    let now = order.iter().position(|p| *p == ship.pick).map_or(0, |i| (i + 1) % order.len());
    ship.pick = order[now];
    to_front(harbor, id);
}

/// Moves ship `id` at anchor to the head of the queue, its berth pick as it
/// was.
pub fn to_front(harbor: &mut Harbor, id: u32) {
    let Some(k) = harbor.anchored.iter().position(|f| f.id == id) else {
        return;
    };
    let ship = harbor.anchored.remove(k);
    let since = harbor.since.remove(k);
    harbor.anchored.insert(0, ship);
    harbor.since.insert(0, since);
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
        let mut ship = terminal::make(&mut harbor.rng, ids, class, west.reefers, tuning);
        ship.window = clock + seconds(tuning.harbor.window);
        if class == Class::Ulcv {
            ship.pick = Pick::East;
        }
        events.push(Event::ShipAnchored { ship: ship.id });
        harbor.anchored.push(ship);
        harbor.since.push(clock);
    }
    if overtime {
        if !harbor.anchored.is_empty() {
            events.push(Event::LeftAtAnchor { ships: harbor.anchored.len() as u32 });
        }
        for ship in harbor.anchored.drain(..) {
            terminal::turn_away(&ship, stats, events);
        }
        harbor.since.clear();
        return;
    }
    let sent = harbor.anchored.iter().enumerate().find_map(|(k, ship)| berth_for(ship, west, east).map(|b| (k, b)));
    if let Some((k, berth)) = sent {
        let mut ship = harbor.anchored.remove(k);
        harbor.since.remove(k);
        ship.late = clock.saturating_sub(ship.window);
        events.push(Event::ShipSent { ship: ship.id, late: ship.late > 0 });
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
