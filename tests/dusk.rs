//! Evening (M20): the light goes from late in the day, warm at closing and
//! blue by the end of overtime, and the port's lamps come on. Floodlights,
//! built after the quay, light the berths from masts and let work go on
//! longer after closing.

mod common;

use common::{at, play};
use engine::prelude::*;
use port::board::{self, Tab};
use port::day::Day;
use port::dusk;
use port::port::{Build, Port, Project};
use port::{Tuning, World, seconds};

fn drawn(world: &World) -> DrawList {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list
}

#[test]
fn the_light_goes_late_in_the_day_and_is_darkest_at_the_end_of_overtime() {
    let mut world = at("moored");
    let len = Day::length(&world.tuning);
    let from = (world.tuning.dusk.from * len as f32) as u32;
    let over = world.overtime();
    let dark_at = |world: &mut World, clock: u32| {
        world.day.clock = clock;
        dusk::dark(world)
    };
    assert_eq!(dark_at(&mut world, 0), 0.0);
    assert_eq!(dark_at(&mut world, from), 0.0);
    let mut last = 0.0;
    for clock in (from + 1..len + over).step_by(30) {
        let dark = dark_at(&mut world, clock);
        assert!(dark > last, "darker at {clock}");
        last = dark;
    }
    assert!((dark_at(&mut world, len) - 0.5).abs() < 1e-3);
    assert_eq!(dark_at(&mut world, len + over), 1.0);
    assert_eq!(dark_at(&mut world, len + 10 * over), 1.0);
    assert_eq!(dusk::ambient(0.0, &world), Color::WHITE);
    assert_eq!(dusk::ambient(0.5, &world), world.tuning.dusk.dusk_color);
    assert_eq!(dusk::ambient(1.0, &world), world.tuning.dusk.night_color);
}

#[test]
fn the_lamps_come_on_at_dusk_and_the_hud_stays_unlit() {
    let mut world = at("moored");
    world.day.clock = seconds(30.0);
    let noon = drawn(&world);
    assert_eq!(noon.tagged("lamp").count(), 0);
    assert_eq!(noon.tagged("lantern").count(), 0);
    world.day.clock = Day::length(&world.tuning) - seconds(2.0);
    let list = drawn(&world);
    assert_eq!(list.tagged("lamp").count(), 2, "the pump and the shed");
    assert_eq!(list.tagged("street_lamp").count(), 2);
    assert_eq!(list.tagged("lantern").count(), 1);
    assert_eq!(list.tagged("mast").count(), 0, "no floodlights yet");
    assert_eq!(list.tagged("flood").count(), 0);

    // The frame is darker than at noon away from the lamps, but the top
    // bar, drawn after the light layer, is as it was.
    let row = |world: &World, y: u32| -> Vec<Color> {
        let frame = render(world, Overlay::Off);
        (0..CANVAS_W).map(|x| frame.pixel(x, y)).collect()
    };
    let sum = |px: &[Color]| -> u32 { px.iter().map(|c| c.r as u32 + c.g as u32 + c.b as u32).sum() };
    world.day.clock = seconds(30.0);
    let (day_water, day_bar) = (row(&world, 50), row(&world, 2));
    world.day.clock = Day::length(&world.tuning) + world.overtime() - 1;
    let (night_water, night_bar) = (row(&world, 50), row(&world, 2));
    assert!(sum(&night_water) * 2 < sum(&day_water), "the water darkens");
    // The money at the left of the top bar reads the same: the HUD is unlit.
    assert_eq!(night_bar[..40], day_bar[..40], "the top bar is not lit");
}

#[test]
fn floodlights_come_after_the_quay_and_are_listed_with_the_upgrades() {
    let tuning = Tuning::default();
    let mut port = Port::default();
    assert!(Project::Lights.upgrade());
    assert_eq!(port.cannot_buy(Project::Lights, 100_000, &tuning), Some("Build the quay first."));
    port.quay = Build::Done;
    assert_eq!(port.cannot_buy(Project::Lights, 100_000, &tuning), None);
    let mut money = 100_000;
    let mut events = Vec::new();
    assert!(port.buy(Project::Lights, &mut money, &tuning, &mut events));
    assert_eq!(money, 100_000 - tuning.build.lights_cost);
    for _ in 0..tuning.build.lights_days {
        port.morning(&mut events);
    }
    assert!(port.floodlights());

    let mut world = World::empty(1, tuning);
    world.port = port;
    let rows = board::rows(&world, Tab::Build);
    assert_eq!(rows.last().unwrap().cells[0].1, "Floodlights");
}

#[test]
fn under_floodlights_masts_stand_and_light_the_berths_after_dusk() {
    let mut world = at("night_yard");
    assert!(world.port.floodlights());
    let list = drawn(&world);
    assert_eq!(list.tagged("mast_head").count(), dusk::masts(&world).len());
    let floods = list.tagged("flood").count();
    assert!(floods >= 2, "the masts in view light up: {floods}");
    assert!(floods < dusk::masts(&world).len(), "and only those");
    assert_eq!(list.tagged("lamp").count(), 3, "the pump, the shed and the crane's cab");

    world.day.clock = seconds(10.0);
    let list = drawn(&world);
    assert_eq!(list.tagged("flood").count(), 0, "off in the day");
    assert_eq!(list.tagged("mast_head").count(), dusk::masts(&world).len(), "the masts still stand");
}

#[test]
fn floodlights_keep_work_going_longer_after_closing() {
    let short = seconds(Tuning::default().day.overtime);
    for lit in [false, true] {
        let mut world = at("moored");
        if lit {
            world.port.lights = Build::Done;
        }
        assert_eq!(world.overtime() > short, lit);
        let boat = world.boat().unwrap().id;
        // Past the day's own overtime, but not past the floodlit one.
        world.day.clock = Day::length(&world.tuning) + short + seconds(5.0);
        play(&mut world, 10, |_| Input::NONE);
        let settled = world.boats.iter().find(|b| b.id == boat).is_some_and(|b| b.settled);
        assert_eq!(settled, !lit, "lit {lit}: a moored boat still waits to be worked");
    }
}

#[test]
fn after_dusk_each_vessel_shows_its_lights() {
    let mut world = at("moored");
    world.day.clock = seconds(30.0);
    assert_eq!(drawn(&world).tagged("ship_light").count(), 0);
    world.day.clock = Day::length(&world.tuning) - seconds(2.0);
    assert_eq!(world.boats.len(), 1);
    assert_eq!(drawn(&world).tagged("ship_light").count(), 1, "the boat's masthead");

    let yard = at("night_yard");
    let feeders = yard.terminal.feeders.len() + yard.east.feeders.len();
    assert!(feeders > 0, "a box ship at the berth");
    let lights = dusk::vessel_lights(&yard);
    assert!(lights.len() >= 2 * feeders, "a bridge and a bow light on each box ship");
    assert!(drawn(&yard).tagged("ship_light").count() >= 2);
    assert_eq!(drawn(&yard).tagged("ship_lamp").count(), lights.len(), "each lamp burns bright");
}
