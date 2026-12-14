//! The fitter (M31): from a few days after the box berth opens, a quay
//! crane breaks down some days, at a time of its own. It stops where it is
//! and works no more until it is fixed. Whoever is in the cab can only climb
//! down. At the foot of its ladder a gauge sweeps from end to end; press Z
//! while the needle is in the green, three times, to fix it. A press out of
//! the green wastes a part, costs money and starts the sweep again. A fix
//! with no part wasted counts toward the fitter's mastery.

use crate::Place;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::mastery::{Job, Mastery};
use crate::mooring::in_band;
use crate::terminal::Terminal;
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning, seconds};

/// A broken crane: the presses in the green so far, the parts wasted, and
/// the frame its gauge's sweep started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Fault {
    pub steps: u8,
    pub missed: u8,
    pub since: u64,
}

/// The clock at which the crane at the east berth (if `east`) or the box
/// berth breaks down on day `day`, or None on a day it keeps going: about
/// `share` of days from `from_day` on, in a day `length` steps long, the same days every time so the
/// day's other luck does not change.
pub fn breaks_at(day: u32, east: bool, length: u32, tuning: &Tuning) -> Option<u32> {
    let r = &tuning.repair;
    if day < r.from_day || length < 20 {
        return None;
    }
    let h = (day.wrapping_mul(2_654_435_761) ^ u32::from(east).wrapping_mul(0x9e37_79b9)).rotate_right(11);
    if ((h % 1000) as f32) >= r.share * 1000.0 {
        return None;
    }
    // Somewhere in the middle of the working day, when ships are in.
    let lo = length / 5;
    let hi = length - length / 4;
    Some(lo + (h / 1000) % (hi - lo).max(1))
}

/// Each step: the crane breaks down at its time today, once, but only with
/// nothing on its spreader and the hoist still, so no box is left hanging.
pub fn wear(terminal: &mut Terminal, at: Option<u32>, clock: u32, frame: u64, east: bool, events: &mut Vec<Event>) {
    let Some(at) = at else { return };
    let crane = &terminal.crane;
    if crane.broke || clock < at || crane.hoist > 0 || terminal.on_spreader().is_some() {
        return;
    }
    let crane = &mut terminal.crane;
    crane.broke = true;
    crane.fault = Some(Fault { steps: 0, missed: 0, since: frame });
    crane.vx = 0.0;
    crane.tv = 0.0;
    events.push(Event::CraneBroke { east });
}

/// Where the needle stands on the gauge, 0 to 1 and back.
pub fn needle(fault: &Fault, frame: u64, tuning: &Tuning) -> f32 {
    let period = u64::from(seconds(tuning.repair.period).max(2));
    let t = (frame.saturating_sub(fault.since) % period) as f32 / period as f32;
    1.0 - (2.0 * t - 1.0).abs()
}

/// A press of Z at the foot of a broken crane's ladder. Returns whether the
/// press went to the repair.
#[allow(clippy::too_many_arguments)]
pub fn press(
    worker: &Worker,
    terminal: &mut Terminal,
    newly_a: bool,
    frame: u64,
    east: bool,
    ledger: &mut Ledger,
    mastery: &mut Mastery,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    let r = &tuning.repair;
    let Some(mut fault) = terminal.crane.fault else { return false };
    if !newly_a || worker.hands != Hands::Empty || !worker.near(terminal.crane.ladder(), tuning.crane.mount_reach) {
        return false;
    }
    if in_band(needle(&fault, frame, tuning), r.band) {
        fault.steps += 1;
        if u32::from(fault.steps) >= r.steps {
            let clean = fault.missed == 0;
            terminal.crane.fault = None;
            stats.repairs += 1;
            if clean {
                mastery.credit(Job::Fitter, 1, tuning, events);
            }
            events.push(Event::CraneFixed { east, clean });
            return true;
        }
        events.push(Event::RepairStep { step: fault.steps, at: Place::NONE });
    } else {
        fault.missed += 1;
        ledger.money -= r.part_cost;
        stats.earned -= r.part_cost;
        events.push(Event::PartWasted { cost: r.part_cost, at: Place::NONE });
    }
    fault.since = frame;
    terminal.crane.fault = Some(fault);
    true
}
