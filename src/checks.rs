//! Gate checks (M33). Once the gate house is staffed, every truck stops at
//! the barrier and shows its pass. At the gate house you read the pass
//! against the truck's plate: Z waves it in, X turns it away. A genuine pass
//! waved in pays the check fee; a forged one turned away pays a reward from
//! the line. A forged truck waved in takes a box all the same, and the line
//! charges you for it when it drives off with it; a genuine one turned away
//! goes off empty. A truck left at the barrier too long gives up.
//!
//! Without the gate checks built, trucks come and go as before, with no
//! passes and no forged ones.

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::gate::Phase;
use crate::layout::gate::{GATE_X, ROAD_Y, WALK_BOTTOM};
use crate::mastery::{Job, Mastery};
use crate::terminal::Terminal;
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning};

/// Where you stand to check passes: by the barrier, above the road.
pub const BOOTH: Vec2 = Vec2 { x: GATE_X + 10.0, y: WALK_BOTTOM - 4.0 };
/// Where the first truck waits for its check, its cab just short of the
/// barrier; the trucks behind it wait `QUEUE` apart.
pub const HOLD_X: f32 = GATE_X - 26.0;
pub const QUEUE: f32 = 48.0;

/// The letters a plate is made of: none that read like another.
const LETTERS: &[u8] = b"2345679ACDEFHKLMNPRTUVWXY";

/// A truck's pass: the plate on it, the plate it gives, and whether it was
/// checked yet.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pass {
    pub plate: String,
    pub shown: String,
    pub forged: bool,
    pub checked: bool,
    /// The clock it reached the front of the queue, once it has.
    #[serde(default)]
    pub held_since: Option<u32>,
}

fn mix(mut x: u64) -> u64 {
    x ^= x >> 33;
    x = x.wrapping_mul(0xff51_afd7_ed55_8ccd);
    x ^= x >> 33;
    x = x.wrapping_mul(0xc4ce_b9fe_1a85_ec53);
    x ^ (x >> 33)
}

/// The pass of truck `id`, come in at `clock`: about `forged` of them are
/// forged, their pass one letter off the plate.
pub fn issue(id: u32, clock: u32, tuning: &Tuning) -> Pass {
    let h = mix(u64::from(id) * 0x9e37_79b9 + u64::from(clock));
    let letter = |k: u32| LETTERS[((h >> (k * 5)) % LETTERS.len() as u64) as usize];
    let plate: Vec<u8> = (0..4).map(letter).collect();
    let forged = ((h >> 40) % 1000) as f32 / 1000.0 < tuning.checks.forged;
    let mut shown = plate.clone();
    if forged {
        let at = ((h >> 50) % 4) as usize;
        let k = LETTERS.iter().position(|&c| c == plate[at]).unwrap_or(0);
        shown[at] = LETTERS[(k + 1 + ((h >> 52) % (LETTERS.len() as u64 - 1)) as usize) % LETTERS.len()];
    }
    Pass {
        plate: String::from_utf8_lossy(&plate).into_owned(),
        shown: String::from_utf8_lossy(&shown).into_owned(),
        forged,
        checked: false,
        held_since: None,
    }
}

/// Whether the truck still waits for its check.
pub fn unchecked(truck: &crate::gate::Truck) -> bool {
    truck.phase == Phase::In && truck.pass.as_ref().is_some_and(|p| !p.checked)
}

/// Where an unchecked truck `ahead` places from the front waits.
pub fn hold(ahead: usize) -> Vec2 {
    vec2(HOLD_X - QUEUE * ahead as f32, ROAD_Y)
}

/// The truck at the front of the queue, stopped at the barrier, if any.
pub fn held(terminal: &Terminal) -> Option<usize> {
    terminal.trucks.iter().position(|t| unchecked(t) && t.pass.as_ref().is_some_and(|p| p.held_since.is_some()))
}

/// For each truck, where it heads while coming in: its place in the queue
/// if it still waits for a check, otherwise its bay.
pub fn targets(terminal: &Terminal) -> Vec<Vec2> {
    let trucks = &terminal.trucks;
    trucks
        .iter()
        .map(|t| {
            if unchecked(t) {
                let ahead = trucks.iter().filter(|o| unchecked(o) && o.pos.x > t.pos.x).count();
                hold(ahead)
            } else {
                t.parked_at()
            }
        })
        .collect()
}

/// A check at the gate house: Z waves the truck at the barrier in, X turns
/// it away. Returns whether the press went to the check.
#[allow(clippy::too_many_arguments)]
pub fn press(
    worker: &Worker,
    terminal: &mut Terminal,
    newly_a: bool,
    newly_b: bool,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    if !(newly_a || newly_b) || worker.hands != Hands::Empty || !worker.near(BOOTH, tuning.checks.reach) {
        return false;
    }
    let Some(k) = held(terminal) else { return false };
    let c = &tuning.checks;
    let truck = &mut terminal.trucks[k];
    let Some(pass) = truck.pass.as_mut() else { return false };
    pass.checked = true;
    let forged = pass.forged;
    let waved = newly_a;
    let right = waved != forged;
    stats.checks += 1;
    if waved {
        if !forged {
            ledger.money += c.fee;
            stats.earned += c.fee;
        }
    } else {
        truck.phase = Phase::Out;
        if forged {
            stats.caught += 1;
            ledger.money += c.reward;
            stats.earned += c.reward;
        }
    }
    if right {
        mastery.credit(Job::Clerk, 1, tuning, events);
    }
    events.push(Event::PassChecked { truck: truck.id, waved, right, at: Place::NONE });
    true
}

/// A forged truck driving off with a box: the line charges you for it.
pub fn stolen(truck: &crate::gate::Truck, ledger: &mut Ledger, stats: &mut DayStats, tuning: &Tuning, events: &mut Vec<Event>) {
    if truck.cargo.is_some() && truck.pass.as_ref().is_some_and(|p| p.forged && p.checked) {
        let cost = tuning.checks.theft;
        ledger.money -= cost;
        stats.earned -= cost;
        stats.stolen += 1;
        events.push(Event::BoxStolen { truck: truck.id, cost });
    }
}
