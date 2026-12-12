//! The day's weather (M17, on the pier since M19, at the quay since M21).
//! Most days are clear. On a windy day gusts push the cranes' spreaders to
//! and fro, the wind sets big ships harder in the channel, blows heaving lines
//! east as they fly, and narrows the wrap meter's good band and the lashing
//! light's; on a foggy day you see clearly only near you, and big ships and
//! coasters keep to a slow speed. The first days are always clear, and each
//! day's weather is known the evening before.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::Tuning;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Weather {
    #[default]
    Clear,
    Wind,
    Fog,
    /// A storm day (M39): windy all day, with a squall that passes once.
    Storm,
}

impl Weather {
    /// Day `day`'s weather: the same for the same day, so the evening before
    /// can tell it.
    pub fn of_day(day: u32, tuning: &Tuning) -> Weather {
        let w = &tuning.weather;
        if day <= w.calm_days {
            return Weather::Clear;
        }
        let mut rng = Rng::new(u64::from(day) * 4_256_249 + 101);
        let roll = rng.range_f32(0.0, 1.0);
        if roll < w.wind_chance {
            Weather::Wind
        } else if roll < w.wind_chance + w.fog_chance {
            Weather::Fog
        } else if roll < w.wind_chance + w.fog_chance + w.storm_chance && day >= w.storm_from {
            Weather::Storm
        } else {
            Weather::Clear
        }
    }

    /// As the top bar and the summary write it.
    pub fn name(self) -> &'static str {
        match self {
            Weather::Clear => "CLEAR",
            Weather::Wind => "WIND",
            Weather::Fog => "FOG",
            Weather::Storm => "STORM",
        }
    }

    /// Wind or a storm: the gusts push cranes and blow lines wide.
    pub fn windy(self) -> bool {
        matches!(self, Weather::Wind | Weather::Storm)
    }

    /// How much harder than the tide alone a ship is set north in the
    /// channel.
    pub fn set(self, tuning: &Tuning) -> f32 {
        if self.windy() { tuning.weather.wind_set } else { 1.0 }
    }

    /// The share of its top speed a ship keeps to under the pilot.
    pub fn top(self, tuning: &Tuning) -> f32 {
        if self == Weather::Fog { tuning.weather.fog_speed } else { 1.0 }
    }

    /// The wind's push on a crane's spreader at step `clock`, in pixels a
    /// second a second along the quay: gusting one way, then the other.
    pub fn gust(self, clock: u32, tuning: &Tuning) -> f32 {
        if !self.windy() {
            return 0.0;
        }
        let w = &tuning.weather;
        let t = clock as f32 / crate::seconds(1.0).max(1) as f32;
        w.wind_crane * trig::sin(t * std::f32::consts::TAU / w.wind_gust.max(0.1))
    }
}
