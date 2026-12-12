//! Storm days (M39). Now and then, from the second week, a day's weather is
//! a storm: a squall passes over the port once, part way through the day.
//! It is called a little before it comes. While it is coming and while it
//! blows, Z at a bollard doubles up that line. While it blows no boat comes
//! in to the pier or casts off, and a line that is not doubled strains in
//! the gusts and parts if it is left too long. Like the wind, a storm also
//! pushes the cranes and blows heaving lines wide.

use crate::weather::Weather;
use crate::day::Day;
use crate::{Tuning, seconds};

/// Where the day stands with its storm.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gale {
    /// No storm today, or not yet called, or it has passed.
    Calm,
    /// Called, and on its way.
    Coming,
    /// Blowing now.
    Blowing,
}

impl Gale {
    /// Called or blowing: the lines should be doubled.
    pub fn near(self) -> bool {
        self != Gale::Calm
    }
}

/// When a storm day's squall is called, comes and goes, in steps of the
/// day's clock.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    pub called: u32,
    pub from: u32,
    pub to: u32,
}

/// Day `day`'s squall, if its weather is a storm: the same for the same day.
pub fn window(weather: Weather, day: u32, tuning: &Tuning) -> Option<Window> {
    if weather != Weather::Storm {
        return None;
    }
    let s = &tuning.storm;
    let length = Day::length(tuning) as f32;
    let h = (u64::from(day).wrapping_mul(2_654_435_761) >> 7) % 1000;
    let at = s.at_min + (s.at_max - s.at_min) * h as f32 / 1000.0;
    let from = (at * length) as u32;
    Some(Window { called: from.saturating_sub(seconds(s.warning)), from, to: from + seconds(s.lasts) })
}

/// The storm's state at step `clock` of day `day`.
pub fn gale(weather: Weather, day: u32, clock: u32, tuning: &Tuning) -> Gale {
    match window(weather, day, tuning) {
        Some(w) if clock >= w.from && clock < w.to => Gale::Blowing,
        Some(w) if clock >= w.called && clock < w.from => Gale::Coming,
        _ => Gale::Calm,
    }
}
