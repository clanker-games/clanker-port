//! The linesman's job: take each line from the boat, make it fast on its
//! bollard, and cast it off when the boat is done.
//!
//! The rules here judge a line the same whoever works it: you now, a hire later.

use crate::Place;
use engine::prelude::*;

use crate::boat::{Boat, Line, LineState, Phase};
use crate::layout::{BOLLARDS, quay_below};
use crate::storm::Gale;
use crate::weather::Weather;
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning, seconds};

/// How near the worker stands under a line's origin to call for it.
pub const CALL_REACH: f32 = 22.0;

/// The wrap meter's cursor, 0 at the left to 1 at the right and back, for a
/// line being wrapped since frame `since`.
pub fn meter(frame: u64, since: u64, tuning: &Tuning) -> f32 {
    let period = u64::from(seconds(tuning.lines.wrap_period).max(2));
    let t = ((frame - since) % period) as f32 / period as f32;
    1.0 - (2.0 * t - 1.0).abs()
}

/// The share of the wrap meter that counts as a good wrap today: narrower
/// in the wind, as the line snatches.
pub fn band(weather: Weather, tuning: &Tuning) -> f32 {
    let wind = if weather.windy() { tuning.weather.wind_wrap } else { 1.0 };
    tuning.lines.wrap_band * wind
}

/// The cursor is in the good band, `band` wide, around the middle.
pub fn in_band(cursor: f32, band: f32) -> bool {
    (cursor - 0.5).abs() <= band / 2.0
}

/// Moves thrown lines through the air. Runs every step.
pub fn fly(boat: &mut Boat, events: &mut Vec<Event>) {
    for (i, line) in boat.lines.iter_mut().enumerate() {
        if let LineState::Thrown { to, left } = line.state {
            if left <= 1 {
                line.state = LineState::OnQuay { at: to };
                events.push(Event::LineLanded { boat: boat.id, line: i, at: Place::NONE });
            } else {
                line.state = LineState::Thrown { to, left: left - 1 };
            }
        }
    }
}

/// The worker's press of `a` (and `b`) for the mooring job. Returns whether it
/// used the press, so another job does not use it too.
#[allow(clippy::too_many_arguments, clippy::needless_range_loop)]
pub fn press(
    worker: &mut Worker,
    boat: &mut Boat,
    a: bool,
    b: bool,
    frame: u64,
    tide: f32,
    weather: Weather,
    gale: Gale,
    rng: &mut Rng,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) -> bool {
    if boat.phase != Phase::AtBerth {
        return false;
    }
    let reach = tuning.worker.reach;
    match worker.hands {
        Hands::Line { line: i } => {
            if let LineState::Wrapping { since, wraps } = boat.lines[i].state {
                if b {
                    boat.lines[i].state = LineState::Carried;
                    return true;
                }
                if !a {
                    return false;
                }
                if in_band(meter(frame, since, tuning), band(weather, tuning)) {
                    let wraps = wraps + 1;
                    events.push(Event::Wrapped { boat: boat.id, line: i, wraps, at: Place::NONE });
                    if wraps >= tuning.lines.wraps {
                        boat.lines[i].state = LineState::Fast;
                        boat.lines[i].tide_at = tide;
                        boat.lines[i].taut = 0;
                        worker.hands = Hands::Empty;
                        events.push(Event::LineFast { boat: boat.id, line: i, at: Place::NONE });
                        if boat.moored() {
                            events.push(Event::Moored { boat: boat.id });
                        }
                    } else {
                        boat.lines[i].state = LineState::Wrapping { since, wraps };
                    }
                } else {
                    boat.lines[i].slips += 1;
                    events.push(Event::Slipped { boat: boat.id, line: i, at: Place::NONE });
                }
                return true;
            }
            if b {
                boat.lines[i].state = LineState::OnQuay { at: worker.pos };
                worker.hands = Hands::Empty;
                events.push(Event::LineDropped { boat: boat.id, line: i, at: Place::NONE });
                return true;
            }
            if !a {
                return false;
            }
            if worker.near(BOLLARDS[i], reach) {
                boat.lines[i].state = LineState::Wrapping { since: frame, wraps: 0 };
                return true;
            }
            if worker.near(BOLLARDS[1 - i], reach) {
                events.push(Event::WrongBollard { boat: boat.id, line: i, at: Place::NONE });
                return true;
            }
            false
        }
        Hands::Nozzle | Hands::Item { .. } | Hands::Forklift | Hands::Crane | Hands::Tractor | Hands::Pilot | Hands::Tug | Hands::Stacker | Hands::Barge | Hands::Extinguisher | Hands::Car { .. } | Hands::Crate { .. } | Hands::Launch | Hands::Shunter => false,
        Hands::Empty => {
            if !a {
                return false;
            }
            for i in 0..2 {
                match boat.lines[i].state {
                    // A catch out of the air, as it comes down by the worker.
                    LineState::Thrown { to, left } => {
                        if left <= seconds(tuning.lines.catch_seconds)
                            && worker.near(to, tuning.lines.catch_radius)
                        {
                            boat.lines[i].state = LineState::Carried;
                            boat.lines[i].clean = true;
                            worker.hands = Hands::Line { line: i };
                            events.push(Event::LineCaught { boat: boat.id, line: i, at: Place::NONE });
                            return true;
                        }
                    }
                    LineState::OnQuay { at } => {
                        if worker.near(at, reach) {
                            boat.lines[i].state = LineState::Carried;
                            worker.hands = Hands::Line { line: i };
                            events.push(Event::LinePickedUp { boat: boat.id, line: i, at: Place::NONE });
                            return true;
                        }
                    }
                    // Doubling up a line against a storm that is coming or
                    // blowing: a second line from the same bollard.
                    LineState::Fast if gale.near() && !boat.lines[i].doubled && worker.near(BOLLARDS[i], reach) => {
                        let line = &mut boat.lines[i];
                        line.doubled = true;
                        line.taut = 0;
                        line.tide_at = tide;
                        events.push(Event::LineDoubled { boat: boat.id, line: i });
                        return true;
                    }
                    // Easing a line the tide has pulled taut: slack it off and
                    // make it fast again at the new height.
                    LineState::Fast if boat.lines[i].taut > 0 && worker.near(BOLLARDS[i], reach) => {
                        boat.lines[i].tide_at = tide;
                        boat.lines[i].taut = 0;
                        events.push(Event::LineEased { boat: boat.id, line: i, at: Place::NONE });
                        return true;
                    }
                    LineState::Fast if boat.ready_to_go() && gale != Gale::Blowing && worker.near(BOLLARDS[i], reach) => {
                        boat.lines[i].state = LineState::Released;
                        events.push(Event::CastOff { boat: boat.id, line: i, at: Place::NONE });
                        if boat.lines.iter().all(|line| line.state == LineState::Released) {
                            boat.phase = Phase::Departing;
                            boat.cast_off_at = frame;
                            events.push(Event::BoatLeaving { boat: boat.id });
                        }
                        return true;
                    }
                    _ => {}
                }
            }
            // Calling for a line: the crew throws it to where the worker stands.
            for i in 0..2 {
                if boat.lines[i].state == LineState::Aboard
                    && worker.near(quay_below(boat.line_origin(i)), CALL_REACH)
                {
                    let mut wobble = vec2(rng.range_f32(-3.0, 3.0), rng.range_f32(0.0, 3.0));
                    // In the wind it is blown east of you as it flies.
                    if weather.windy() {
                        wobble.x += tuning.weather.wind_throw * rng.range_f32(0.6, 1.0);
                    }
                    let to = crate::worker::clamp_to(worker.pos + wobble, crate::layout::WALK);
                    let left = seconds(tuning.lines.throw_seconds).max(2);
                    boat.lines[i].state = LineState::Thrown { to, left };
                    events.push(Event::LineThrown { boat: boat.id, line: i, at: Place::NONE });
                    return true;
                }
            }
            false
        }
    }
}

/// The tide pulls on the lines of a moored boat. A line made fast at one
/// height goes taut once the water has moved `slack` from it, and parts if it
/// is left taut for `strain` seconds: the crew hauls it back aboard to throw
/// again, and the port pays for it. Runs every step.
pub fn strain(boat: &mut Boat, tide: f32, gale: Gale, tuning: &Tuning, events: &mut Vec<Event>) {
    if boat.phase != Phase::AtBerth {
        return;
    }
    for (i, line) in boat.lines.iter_mut().enumerate() {
        if line.state != LineState::Fast {
            line.taut = 0;
            continue;
        }
        // In a storm's gusts a single line strains whatever the tide.
        let gusts = gale == Gale::Blowing && !line.doubled;
        if !gusts && (tide - line.tide_at).abs() <= tuning.tide.slack {
            line.taut = 0;
            continue;
        }
        line.taut += 1;
        if line.taut == 1 {
            events.push(Event::LineTaut { boat: boat.id, line: i, at: Place::NONE });
        }
        let holds = if gusts { tuning.storm.strain } else { tuning.tide.strain };
        if line.taut > seconds(holds) {
            *line = Line::new();
            boat.parted += 1;
            events.push(Event::LineParted { boat: boat.id, line: i });
        }
    }
}

/// A fast line the tide has pulled taut.
pub fn taut(boat: &Boat, i: usize) -> bool {
    boat.lines[i].state == LineState::Fast && boat.lines[i].taut > 0
}
