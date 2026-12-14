//! Yacht moorings and the launch (M40). Once the moorings are laid, three
//! buoys lie in the water west of the pier's berth and yachts come in to
//! them through the day. Each owner wants a ride ashore, and later a ride
//! back out; the launch, moored at a stair on the pier, does both. Z at the
//! stair takes it; the arrows drive; Z beside a yacht or at the stair, slow,
//! takes someone aboard or lets them off. Picked up quickly, a rider tips.

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::layout::launch::{BUOYS, HOME, STAIR, WATER};
use crate::mastery::{Job, Mastery};
use crate::worker::{Hands, Worker};
use crate::{Event, Ids, Tuning, seconds};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Sailing in to its buoy.
    Coming,
    Moored,
    /// Sailing away north.
    Going,
}

/// Where a yacht's owner is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Owner {
    /// Aboard, wanting a ride ashore once moored.
    Aboard,
    /// In the launch: ashore-bound when `ashore`, else going back out.
    Riding { ashore: bool },
    /// Ashore until the clock reaches `until`.
    Ashore { until: u32 },
    /// At the stair, wanting a ride back out.
    Waiting,
    /// Back aboard; the yacht sails.
    Home,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Yacht {
    pub id: u32,
    pub buoy: usize,
    pub pos: Vec2,
    pub phase: Phase,
    pub owner: Owner,
    /// The clock when the owner began to wait, at the buoy or the stair.
    pub since: u32,
    pub paint: u8,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Launch {
    pub pos: Vec2,
    pub vel: Vec2,
    pub facing_left: bool,
    /// The yacht whose owner is aboard, and whether they were picked up
    /// quickly.
    pub rider: Option<u32>,
    pub quick: bool,
}

impl Default for Launch {
    fn default() -> Self {
        Launch { pos: HOME, vel: Vec2::ZERO, facing_left: false, rider: None, quick: false }
    }
}

impl Launch {
    pub fn speed(&self) -> f32 {
        self.vel.length()
    }

    pub fn home(&self, tuning: &Tuning) -> bool {
        self.pos.distance(HOME) <= tuning.launch.home_reach
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Moorings {
    pub yachts: Vec<Yacht>,
    pub launch: Launch,
    /// The clock at which the next yacht comes, once the first is due.
    pub next: Option<u32>,
}

impl Moorings {
    /// Nothing left to do today: no yacht in, no rider aboard.
    pub fn idle(&self) -> bool {
        self.yachts.is_empty() && self.launch.rider.is_none()
    }

    pub fn yacht(&self, id: u32) -> Option<&Yacht> {
        self.yachts.iter().find(|y| y.id == id)
    }

    /// Every pick-up waiting, as the point the launch goes to for it.
    pub fn waiting(&self) -> Vec<Vec2> {
        let mut out = Vec::new();
        for y in &self.yachts {
            match y.owner {
                Owner::Aboard if y.phase == Phase::Moored => out.push(alongside(y.buoy)),
                Owner::Waiting => out.push(HOME),
                _ => {}
            }
        }
        out
    }

    /// Where the rider aboard is going, if there is one.
    pub fn destination(&self) -> Option<Vec2> {
        let y = self.yacht(self.launch.rider?)?;
        match y.owner {
            Owner::Riding { ashore: true } => Some(HOME),
            Owner::Riding { ashore: false } => Some(alongside(y.buoy)),
            _ => None,
        }
    }
}

/// Where the launch lies to take someone off or put them aboard a yacht at
/// buoy `k`: alongside it, to the south.
pub fn alongside(k: usize) -> Vec2 {
    BUOYS[k] + vec2(0.0, 14.0)
}

fn mix(x: u32) -> u32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ 0x2545_F491;
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}

/// A share from 0 to 1, the same for the same `x`.
fn share(x: u32) -> f32 {
    (mix(x) % 1000) as f32 / 1000.0
}

/// A step of the yachts: one comes to a free buoy now and then, sails in,
/// its owner waits for the launch, goes ashore a while, waits at the stair,
/// and once back aboard sails away. After the day's overtime, everyone left
/// takes the harbour's own boat and every yacht sails.
#[allow(clippy::too_many_arguments)]
pub fn step(
    m: &mut Moorings,
    clock: u32,
    closing: bool,
    overtime: bool,
    calm: bool,
    ids: &mut Ids,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let t = &tuning.launch;
    let next = *m.next.get_or_insert(seconds(t.first));
    let free = (0..BUOYS.len()).find(|k| m.yachts.iter().all(|y| y.buoy != *k));
    if !closing && calm && clock >= next {
        if let Some(buoy) = free {
            let id = ids.next_id();
            m.yachts.push(Yacht {
                id,
                buoy,
                pos: BUOYS[buoy] - vec2(0.0, 110.0),
                phase: Phase::Coming,
                owner: Owner::Aboard,
                since: clock,
                paint: (mix(id) % 4) as u8,
            });
            events.push(Event::YachtComing { yacht: id });
        }
        m.next = Some(clock + seconds(t.every * (0.7 + 0.6 * share(clock))));
    }
    for y in &mut m.yachts {
        match y.phase {
            Phase::Coming => {
                let off = BUOYS[y.buoy] - y.pos;
                let step = t.speed * DT;
                if off.length() <= step {
                    y.pos = BUOYS[y.buoy];
                    y.phase = Phase::Moored;
                    y.since = clock;
                    events.push(Event::YachtMoored { yacht: y.id });
                } else {
                    y.pos += off.normalized() * step;
                }
            }
            Phase::Moored => match y.owner {
                Owner::Ashore { until } if clock >= until => {
                    y.owner = Owner::Waiting;
                    y.since = clock;
                    events.push(Event::OwnerWaiting { yacht: y.id });
                }
                Owner::Home if clock >= y.since + seconds(2.0) => {
                    y.phase = Phase::Going;
                }
                _ => {}
            },
            Phase::Going => y.pos.y -= t.speed * DT,
        }
    }
    if overtime {
        for y in &mut m.yachts {
            let lost = match y.owner {
                Owner::Aboard | Owner::Waiting | Owner::Ashore { .. } => true,
                Owner::Riding { .. } => {
                    m.launch.rider = None;
                    true
                }
                Owner::Home => false,
            };
            if lost {
                stats.rides_lost += 1;
                y.owner = Owner::Home;
            }
            y.phase = Phase::Going;
        }
    }
    m.yachts.retain(|y| {
        let gone = y.phase == Phase::Going && y.pos.y < -30.0;
        if gone {
            events.push(Event::YachtLeft { yacht: y.id });
        }
        !gone
    });
}

/// Z at the stair takes the launch, if it lies there and nobody has it.
pub fn board(worker: &mut Worker, m: &Moorings, taken: bool, newly_a: bool, tuning: &Tuning, events: &mut Vec<Event>) -> bool {
    if !newly_a || taken || worker.hands != Hands::Empty {
        return false;
    }
    if !worker.near(STAIR, tuning.launch.mount_reach) || !m.launch.home(tuning) {
        return false;
    }
    worker.hands = Hands::Launch;
    worker.pos = m.launch.pos;
    events.push(Event::Mounted { at: Place::NONE });
    true
}

/// A step of the launch under its boatman: the arrows push it, kept to its
/// water; Z, slow, by someone waiting takes them aboard, and Z, slow, where
/// the rider is going lets them off, paid. X, slow, at the stair steps off.
#[allow(clippy::too_many_arguments)]
pub fn drive(
    boatman: &mut Worker,
    m: &mut Moorings,
    input: &Input,
    newly: Input,
    clock: u32,
    rng: &mut Rng,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let t = &tuning.launch;
    let l = &mut m.launch;
    let way = vec2(input.axis_x(), input.axis_y());
    let thrust = if way == Vec2::ZERO { Vec2::ZERO } else { way.normalized() * t.accel };
    l.vel += thrust * DT;
    l.vel *= (1.0 - t.drag * DT).max(0.0);
    if l.vel.length() > t.top {
        l.vel = l.vel.normalized() * t.top;
    }
    if way == Vec2::ZERO && l.vel.length() < 0.5 {
        l.vel = Vec2::ZERO;
    }
    if l.vel.x.abs() > 1.0 {
        l.facing_left = l.vel.x < 0.0;
    }
    l.pos += l.vel * DT;
    let held = vec2(l.pos.x.clamp(WATER.x, WATER.right()), l.pos.y.clamp(WATER.y, WATER.bottom()));
    if held.x != l.pos.x {
        l.vel.x = 0.0;
    }
    if held.y != l.pos.y {
        l.vel.y = 0.0;
    }
    l.pos = held;
    boatman.pos = l.pos;
    boatman.facing_left = l.facing_left;
    boatman.walked = u32::from(l.speed() > 1.0);

    let slow = l.speed() <= t.slow;
    if newly.a && slow {
        if let Some(id) = l.rider {
            // Letting the rider off where they are going.
            if let Some(y) = m.yachts.iter_mut().find(|y| y.id == id)
                && let Owner::Riding { ashore } = y.owner
            {
                let to = if ashore { HOME } else { alongside(y.buoy) };
                if l.pos.distance(to) <= t.reach {
                    let pay = t.fare + if l.quick { t.quick_bonus } else { 0 };
                    ledger.money += pay;
                    stats.earned += pay;
                    stats.rides += 1;
                    mastery.credit(Job::Launch, 1, tuning, events);
                    y.owner = if ashore {
                        let stay = rng.range_f32(t.stay_min, t.stay_max);
                        Owner::Ashore { until: clock + seconds(stay) }
                    } else {
                        y.since = clock;
                        Owner::Home
                    };
                    events.push(Event::RiderLanded { yacht: id, quick: l.quick, pay });
                    l.rider = None;
                    l.quick = false;
                }
            }
        } else {
            // Taking aboard whoever waits here.
            let near = m.yachts.iter_mut().find(|y| match y.owner {
                Owner::Aboard => y.phase == Phase::Moored && l.pos.distance(alongside(y.buoy)) <= t.reach,
                Owner::Waiting => l.pos.distance(HOME) <= t.reach,
                _ => false,
            });
            if let Some(y) = near {
                let ashore = y.owner == Owner::Aboard;
                l.quick = clock.saturating_sub(y.since) <= seconds(t.quick);
                y.owner = Owner::Riding { ashore };
                l.rider = Some(y.id);
                events.push(Event::RiderAboard { yacht: y.id });
            }
        }
    }
    if newly.b && slow && l.home(tuning) {
        l.pos = HOME;
        l.vel = Vec2::ZERO;
        boatman.hands = Hands::Empty;
        boatman.pos = STAIR;
        boatman.walked = 0;
        events.push(Event::Dismounted { at: Place::NONE });
    }
}
