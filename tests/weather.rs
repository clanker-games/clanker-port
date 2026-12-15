//! The weather (M17): most days clear; wind gusts swing the cranes'
//! spreaders and set big ships harder in the channel; fog keeps ships slow
//! and leaves only the ground near you clear. Known the evening before.

mod common;

use common::{at, play};
use engine::prelude::*;
use port::day::Stage;
use port::weather::Weather;
use port::{Event, Place, Tuning, World};

#[test]
fn the_first_days_are_clear_and_each_day_keeps_its_weather() {
    let tuning = Tuning::default();
    for day in 1..=tuning.weather.calm_days {
        assert_eq!(Weather::of_day(day, &tuning), Weather::Clear, "day {day}");
    }
    let days: Vec<Weather> = (1..=300).map(|day| Weather::of_day(day, &tuning)).collect();
    let again: Vec<Weather> = (1..=300).map(|day| Weather::of_day(day, &tuning)).collect();
    assert_eq!(days, again);
    let share = |w: Weather| days.iter().filter(|d| **d == w).count() as f32 / days.len() as f32;
    assert!((0.1..0.3).contains(&share(Weather::Wind)), "wind {}", share(Weather::Wind));
    assert!((0.07..0.25).contains(&share(Weather::Fog)), "fog {}", share(Weather::Fog));
    assert!(share(Weather::Clear) > 0.5);
}

#[test]
fn a_morning_brings_its_days_weather_to_both_berths() {
    let tuning = Tuning::default();
    let day = (4..).find(|d| Weather::of_day(*d, &tuning) == Weather::Fog).unwrap();
    let mut world = at("ulcv");
    world.day.number = day - 1;
    world.day.stage = Stage::Summary { since: 0 };
    play(&mut world, port::seconds(1.0) + 1, |_| Input::NONE);
    let events = common::press(&mut world, common::A);
    assert_eq!(world.day.number, day, "{events:?}");
    assert_eq!(world.terminal.weather, Weather::Fog);
    assert_eq!(world.east.weather, Weather::Fog);
    assert!(events.contains(&Event::Fog), "{events:?}");
    assert!(world.toast.as_ref().is_some_and(|t| t.text.contains("Fog")), "{:?}", world.toast);
}

/// The widest the spreader swings along the quay over `frames`, the crane
/// left alone.
fn widest_swing(weather: Weather, frames: u32) -> f32 {
    let mut world = at("crane_load");
    world.terminal.weather = weather;
    world.terminal.crane.swing = Vec2::ZERO;
    world.terminal.crane.sv = Vec2::ZERO;
    let mut widest: f32 = 0.0;
    for _ in 0..frames {
        play(&mut world, 1, |_| Input::NONE);
        widest = widest.max(world.terminal.crane.swing.x.abs());
    }
    widest
}

#[test]
fn wind_swings_a_still_spreader_but_not_past_where_it_can_set_down() {
    let tuning = Tuning::default();
    let frames = port::seconds(tuning.weather.wind_gust * 2.0);
    let calm = widest_swing(Weather::Clear, frames);
    let windy = widest_swing(Weather::Wind, frames);
    assert!(calm < 0.1, "calm {calm}");
    assert!(windy > 1.0, "windy {windy}");
    assert!(windy < tuning.crane.swing_ok, "windy {windy}");
}

/// How far north the ship in the channel drifts in five seconds, its helm
/// left alone.
fn drift(weather: Weather) -> f32 {
    let mut world = at("channel");
    world.terminal.weather = weather;
    let y = world.terminal.feeders[0].pos.y;
    play(&mut world, port::seconds(5.0), |_| Input::NONE);
    y - world.terminal.feeders[0].pos.y
}

#[test]
fn wind_sets_a_ship_harder_in_the_channel() {
    let tuning = Tuning::default();
    let calm = drift(Weather::Clear);
    let windy = drift(Weather::Wind);
    assert!(calm > 0.5, "calm {calm}");
    let ratio = windy / calm;
    assert!((ratio - tuning.weather.wind_set).abs() < 0.2, "{windy} against {calm}");
}

/// The fastest the ship in the channel goes, full ahead for twenty seconds.
fn fastest(weather: Weather) -> f32 {
    let mut world = at("channel");
    world.terminal.weather = weather;
    let mut top: f32 = 0.0;
    for _ in 0..port::seconds(20.0) {
        play(&mut world, 1, |_| Input { left: true, ..Input::NONE });
        top = top.max(world.terminal.feeders[0].vel.length());
    }
    top
}

#[test]
fn in_fog_a_ship_keeps_to_a_slow_speed() {
    let tuning = Tuning::default();
    let cap = tuning.pilot.top * tuning.weather.fog_speed;
    assert!(fastest(Weather::Clear) > cap + 5.0);
    let foggy = fastest(Weather::Fog);
    assert!(foggy <= cap + 3.0, "{foggy} over {cap}");
    assert!(foggy > cap * 0.8, "{foggy}");
}

fn drawn(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
}

#[test]
fn fog_covers_the_view_but_for_the_ground_round_you() {
    let mut world = at("channel");
    assert_eq!(drawn(&world).tagged("fog").count(), 0);
    world.terminal.weather = Weather::Fog;
    let list = drawn(&world);
    let fog: Vec<Rect> = list
        .tagged("fog")
        .filter_map(|c| if let Op::Rect { rect, .. } = c.op { Some(rect) } else { None })
        .collect();
    assert!(fog.len() > 100, "{}", fog.len());
    let covers = |p: Vec2| fog.iter().any(|r| p.x >= r.x && p.x < r.x + r.w && p.y >= r.y && p.y < r.y + r.h);
    let here = world.focus();
    assert!(!covers(here), "fog over you at {here:?}");
    let r = world.tuning.weather.fog_clear;
    assert!(!covers(here + vec2(r * 0.7, 0.0)));
    // Far from you, across the view, it is foggy.
    let corner = vec2(world.camera_x() + 1.0, world.camera_y() + 178.0);
    assert!((corner - here).length() > r + 8.0);
    assert!(covers(corner), "{corner:?}");
}

#[test]
fn wind_blows_streaks_and_the_top_bar_names_the_weather() {
    let mut world = at("crane_load");
    let text = |l: &DrawList| {
        l.commands().iter().filter_map(|c| if let Op::Text { text, .. } = &c.op { Some(text.clone()) } else { None }).collect::<Vec<_>>()
    };
    let list = drawn(&world);
    assert_eq!(list.tagged("wind").count(), 0);
    assert!(!text(&list).iter().any(|t| t == "WIND"));
    world.terminal.weather = Weather::Wind;
    let list = drawn(&world);
    assert!(list.tagged("wind").count() > 10);
    assert!(text(&list).iter().any(|t| t == "WIND"), "{:?}", text(&list));
}

#[test]
fn the_evening_summary_tells_tomorrows_weather() {
    let tuning = Tuning::default();
    let day = (4..).find(|d| Weather::of_day(*d + 1, &tuning) == Weather::Wind).unwrap();
    let mut world = at("ulcv");
    world.day.number = day;
    world.day.stage = Stage::Summary { since: 0 };
    let mut list = DrawList::new();
    world.draw(&mut list);
    let texts: Vec<String> =
        list.commands().iter().filter_map(|c| if let Op::Text { text, .. } = &c.op { Some(text.clone()) } else { None }).collect();
    assert!(texts.iter().any(|t| t == "NEXT WIND"), "{texts:?}");
}

#[test]
fn on_the_pier_wind_blows_a_thrown_line_east_and_narrows_the_wrap() {
    use port::boat::LineState;
    use port::mooring;
    let tuning = Tuning::default();
    assert_eq!(mooring::band(Weather::Clear, &tuning), tuning.lines.wrap_band);
    assert!(mooring::band(Weather::Wind, &tuning) < tuning.lines.wrap_band * 0.8);
    for (weather, blown) in [(Weather::Clear, false), (Weather::Wind, true)] {
        let mut world = at("lines_waiting");
        world.terminal.weather = weather;
        let me = world.worker.pos;
        common::press(&mut world, common::A);
        let boat = world.boat().expect("the boat");
        let to = boat.lines.iter().find_map(|l| if let LineState::Thrown { to, .. } = l.state { Some(to) } else { None });
        let to = to.expect("a line thrown");
        assert_eq!(to.x - me.x > 5.0, blown, "{weather:?}: {to:?} from {me:?}");
    }
}

#[test]
fn fog_banks_drift_east_and_thin_toward_you() {
    let mut world = at("moored");
    world.terminal.weather = Weather::Fog;
    // The bank's field over one row, far from you, read by where its pattern
    // sits: the camera it is drawn with, against the view's.
    let bank = |world: &World| {
        let list = drawn(world);
        let mut camera = Vec2::ZERO;
        let mut found = None;
        for c in list.commands() {
            match &c.op {
                Op::Camera { pos } => camera = *pos,
                Op::Noise { .. } if c.tag.as_ref().is_some_and(|t| t.kind == "fog_bank" && t.id == 0) => {
                    found.get_or_insert(camera);
                }
                _ => {}
            }
        }
        found.expect("a fog bank")
    };
    let first = bank(&world);
    play(&mut world, 300, |_| Input::NONE);
    let later = bank(&world);
    assert!(first.x - later.x > 10.0, "{first:?} then {later:?}");
    // The veil is thinner in the ring round the clear ground than far off.
    let list = drawn(&world);
    let levels: Vec<u32> = list.tagged("fog").filter_map(|c| c.tag.as_ref().map(|t| t.id)).collect();
    assert!(levels.contains(&1) && levels.contains(&4), "{levels:?}");
}

#[test]
fn weather_shows_on_the_pier_too() {
    let mut world = at("moored");
    world.terminal.weather = Weather::Fog;
    assert!(drawn(&world).tagged("fog").count() > 100);
    world.terminal.weather = Weather::Wind;
    assert!(drawn(&world).tagged("wind").count() > 10);
}

#[test]
fn wind_at_the_quay_narrows_the_lashing_light() {
    let tuning = Tuning::default();
    let calm = port::quay::lash_band(Weather::Clear, &tuning);
    let windy = port::quay::lash_band(Weather::Wind, &tuning);
    assert_eq!(calm, tuning.coaster.lash_band);
    assert!((windy / calm - tuning.weather.wind_wrap).abs() < 1e-5);
    // A press with the light just inside the calm band frees the lock on a
    // calm day and misses it on a windy one.
    for weather in [Weather::Clear, Weather::Wind] {
        let mut world = at("coaster_lashing");
        world.terminal.weather = weather;
        let c = world.quay.coaster().unwrap().clone();
        let lock = port::layout::LOCKS[0].x;
        common::play_until(&mut world, 600, |_| Input::NONE, |w| {
            let off = (port::quay::light(w.frame, c.berthed_at, &tuning) - lock).abs();
            off > windy + 0.1 && off <= calm
        });
        let events = common::press(&mut world, common::A);
        let freed = events.iter().any(|e| e.unplaced() == Event::LockFreed { coaster: c.id, lock: 0, clean: true, at: Place::NONE });
        assert_eq!(freed, weather == Weather::Clear, "{weather:?}: {events:?}");
    }
}

#[test]
fn fog_at_the_quay_brings_coasters_in_slowly() {
    let travelled = |weather: Weather| {
        let mut world = at("quay");
        world.terminal.weather = weather;
        world.quay.due = vec![world.day.clock + 1];
        play(&mut world, 2, |_| Input::NONE);
        let start = world.quay.coasters.last().expect("a coaster came").pos;
        play(&mut world, port::seconds(3.0), |_| Input::NONE);
        world.quay.coasters.last().unwrap().pos.distance(start)
    };
    let (clear, fog) = (travelled(Weather::Clear), travelled(Weather::Fog));
    let tuning = Tuning::default();
    assert!(clear > 0.0);
    assert!((fog / clear - tuning.weather.fog_speed).abs() < 0.05, "{fog} against {clear}");
}
