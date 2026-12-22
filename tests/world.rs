//! The game: its assets folder is its asset list, and the world clears the
//! canvas with the tuning's color on every frame.

use std::path::Path;

use engine::assets::check_folder;
use engine::prelude::*;
use port::{Tuning, World};

#[test]
fn the_assets_folder_is_the_asset_list_and_it_loads() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if let Err(problems) = check_folder(&folder, World::ASSETS) {
        panic!("assets:\n{problems}");
    }
}

#[test]
fn every_start_draws_the_pier_the_worker_and_the_hud() {
    // "course" draws a practice in the training shed in place of the port;
    // tests/training.rs looks at it.
    for start in std::iter::once("pier").chain(port::scenarios::NAMES.iter().copied()).filter(|s| *s != "course") {
        let tuning = Tuning { start: start.to_string(), ..Tuning::default() };
        let world = World::new(1, tuning);
        let mut list = DrawList::new();
        world.draw(&mut list);
        assert_eq!(list.tagged("worker").count(), 1, "{start}");
        assert_eq!(list.tagged("pump").count(), 1, "{start}");
        assert_eq!(list.tagged("bollard").count(), 2, "{start}");
        assert!(list.tagged("hud").count() >= 2, "{start}");
        let boats = list.tagged("boat").count();
        assert_eq!(boats, world.boats.len(), "{start}");
        let empty = [
            "pier",
            "summary",
            "hiring",
            "hired",
            "careless",
            "building",
            "quay",
            "coaster_lashing",
            "coaster_unloading",
            "forklift",
            "port_crew",
            "berth",
            "feeder",
            "crane_load",
            "berth_crew",
            "basin",
            "channel",
            "turning",
            "deep_crew",
            "reefer",
            "customs",
            "neo",
            "east",
            "east_busy",
            "east_passing",
            "east_crew",
            "anchorage",
            "ulcv",
            "ulcv_crew",
            "gate",
            "gate_crew",
            "stacker",
            "rail",
            "long_train",
            "rail_crew",
            "warehouse",
            "warehouse_crew",
            "lift_crew",
            "windy",
            "night_yard",
            "foggy",
            "contract",
            "freight",
            "line_ships",
            "full_port",
            "bunker",
            "bunker_pumping",
            "bunker_crew",
            "broken_crane",
            "fitter_crew",
            "gate_checks",
            "clerk_crew",
            "yard_fire",
            "fire_crew",
            "goals",
            "ferry",
            "ferry_crew",
            "market_crew",
            "storm_crew",
            "moorings",
            "moorings_crew",
            "shunt",
            "shunt_crew",
            "stacker_crew",
            "coal",
            "training",
        ];
        assert_eq!(boats == 0, empty.contains(&start), "{start}");
        assert_eq!(list.tagged("coaster").count() > 0, !world.quay.coasters.is_empty(), "{start}");
        assert_eq!(list.tagged("forklift").count() > 0, world.port.quay_open(), "{start}");
        assert_eq!(list.tagged("hire").count(), world.hires.len(), "{start}");
        assert_eq!(list.tagged("crane").count() > 0, world.port.terminal_open(), "{start}");
        assert_eq!(list.tagged("feeder").count() > 0, !world.terminal.feeders.is_empty(), "{start}");
        assert_eq!(list.tagged("tug").count() > 0, world.port.panamax(), "{start}");
        assert_eq!(list.tagged("stacker").count() > 0, world.port.gate(), "{start}");
        assert_eq!(list.tagged("barge").count() > 0, world.port.bunkers(), "{start}");
        // The frame renders, and its top-left is the HUD's dark bar.
        let frame = render(&world, Overlay::Off);
        assert_eq!(frame.pixel(0, 0), port::scene::pal::INK, "{start}");
    }
}

#[test]
fn every_hint_fits_on_the_canvas() {
    for start in ["pier", "port_crew", "coaster_lashing", "forklift", "building", "berth", "berth_crew"] {
        let tuning = Tuning { start: start.to_string(), ..Tuning::default() };
        let mut world = World::new(3, tuning);
        for _ in 0..(60 * 120) {
            let hint = port::hud::hint(&world);
            assert!(hint.len() <= 39, "{hint:?} is {} characters", hint.len());
            let input = port::autopilot::next_input(&world);
            world.step(&input, &mut Vec::new());
        }
    }
}

#[test]
fn the_pier_alone_hints_fit() {
    let mut world = World::new(3, Tuning::default());
    for _ in 0..(60 * 120) {
        let hint = port::hud::hint(&world);
        assert!(hint.len() <= 39, "{hint:?} is {} characters", hint.len());
        let input = port::autopilot::next_input(&world);
        world.step(&input, &mut Vec::new());
    }
}
