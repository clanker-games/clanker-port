//! Coal and water for the yard engine: its fire and tank going down as it
//! works, more with wagons on; a low fire or tank weakening it; taking on
//! coal under the coal stage and water from the water crane with Z held;
//! Z there letting no wagon go; a shunter who keeps it topped up; and a
//! full engine each morning.

mod common;

use common::{A, at, play, play_until};
use engine::prelude::*;
use port::autopilot;
use port::layout::shunt::{COAL_X, FILL_REACH, WATER_X};
use port::shunt::{Kind, Road, Supply, Wagon};
use port::{Event, Tuning, World};

const RIGHT: Input = Input { right: true, ..Input::NONE };
const LEFT: Input = Input { left: true, ..Input::NONE };

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

/// The yard with no rake in it, you on the engine on the lead at `x`.
fn empty_yard(x: f32) -> World {
    let mut world = at("shunt");
    world.yard.wagons.clear();
    world.yard.rakes.clear();
    world.yard.engine.x = x;
    world.worker.pos = world.yard.engine.pos();
    world
}

/// The fire and water used for each pixel the engine runs over `frames`
/// of `input`.
fn used(world: &mut World, frames: u32, input: Input) -> (f32, f32) {
    let (x, fire, water) = (world.yard.engine.x, world.yard.fire, world.yard.water);
    play(world, frames, |_| input);
    let run = (world.yard.engine.x - x).abs();
    assert!(run > 20.0, "it ran {run}");
    ((fire - world.yard.fire) / run, (water - world.yard.water) / run)
}

#[test]
fn the_engine_burns_coal_and_uses_water_as_it_runs_more_with_wagons_on() {
    let mut alone = empty_yard(100.0);
    assert_eq!((alone.yard.fire, alone.yard.water), (1.0, 1.0), "it starts full");
    play(&mut alone, 60, |_| Input::NONE);
    assert_eq!((alone.yard.fire, alone.yard.water), (1.0, 1.0), "standing burns nothing");
    let (fire, water) = used(&mut alone, 90, RIGHT);
    assert!(fire > 0.0 && water > fire, "water goes faster than coal: {fire} {water}");
    let mut loaded = empty_yard(100.0);
    for k in 0..6 {
        let id = loaded.ids.next_id();
        let x = 100.0 + port::layout::shunt::ENGINE_PITCH + k as f32 * port::layout::gate::WAGON_PITCH;
        loaded.yard.wagons.push(Wagon {
            id,
            kind: Kind::Flat,
            berth: 0,
            rake: 0,
            x,
            v: 0.0,
            road: Road::Lead,
            hooked: true,
            rough: false,
            paid: false,
            judged: None,
        });
    }
    let (fire6, water6) = used(&mut loaded, 120, RIGHT);
    assert!(fire6 > fire * 1.5 && water6 > water * 1.5, "six wagons on: {fire6} against {fire}");
}

#[test]
fn a_low_fire_or_tank_weakens_the_engine_and_says_so_once() {
    let mut full = empty_yard(100.0);
    play(&mut full, 60, |_| RIGHT);
    for (fire, water) in [(0.05, 1.0), (1.0, 0.05)] {
        let mut weak = empty_yard(100.0);
        weak.yard.fire = fire;
        weak.yard.water = water;
        play(&mut weak, 60, |_| RIGHT);
        assert!(weak.yard.engine.v < full.yard.engine.v * 0.6, "{} against {}", weak.yard.engine.v, full.yard.engine.v);
        play(&mut weak, 600, |_| RIGHT);
        assert!(weak.yard.engine.v <= weak.yard.top(&weak.tuning) + 0.01);
        assert!(weak.yard.top(&weak.tuning) < weak.tuning.shunt.top * 0.5);
    }
    // Run down past the line, it hisses once.
    let mut world = empty_yard(100.0);
    world.yard.water = world.tuning.shunt.low + 0.002;
    let events = play(&mut world, 300, |_| RIGHT);
    assert!(world.yard.water < world.tuning.shunt.low);
    assert_eq!(count(&events, |e| matches!(e, Event::SteamLow { supply: Supply::Water, .. })), 1);
    assert_eq!(count(&events, |e| matches!(e, Event::SteamLow { supply: Supply::Coal, .. })), 0);
    // Empty, it still crawls, so it can always get back to the spur.
    let mut dry = empty_yard(300.0);
    dry.yard.fire = 0.0;
    dry.yard.water = 0.0;
    play(&mut dry, 300, |_| LEFT);
    assert!(dry.yard.engine.x < 250.0, "{}", dry.yard.engine.x);
}

#[test]
fn z_held_at_the_crane_takes_on_water_and_at_the_stage_coal() {
    let mut world = at("coal");
    let fire = world.yard.fire;
    assert_eq!(world.yard.at_supply(), Some(Supply::Water));
    let events = play_until(&mut world, port::seconds(5.0), |_| A, |w| w.yard.water >= 1.0);
    assert_eq!(world.yard.water, 1.0);
    assert_eq!(world.yard.fire, fire, "no coal at the water crane");
    let frames = events.len();
    assert!(count(&events, |e| matches!(e, Event::TakingOn { supply: Supply::Water, full: false, .. })) >= 3, "{frames}");
    assert_eq!(count(&events, |e| matches!(e, Event::TakingOn { supply: Supply::Water, full: true, .. })), 1);
    let events = play(&mut world, 30, |_| A);
    assert_eq!(count(&events, |e| matches!(e, Event::TakingOn { .. })), 0, "full, it takes no more");
    // To the coal stage: nothing while moving, then coal once stopped there.
    play_until(&mut world, port::seconds(10.0), |w| if w.yard.engine.x > COAL_X + 10.0 { LEFT } else { Input::NONE }, |w| {
        w.yard.engine.v == 0.0 && (w.yard.engine.x - COAL_X).abs() <= FILL_REACH
    });
    assert_eq!(world.yard.at_supply(), Some(Supply::Coal));
    let water = world.yard.water;
    play_until(&mut world, port::seconds(5.0), |_| A, |w| w.yard.fire >= 1.0);
    assert_eq!(world.yard.fire, 1.0);
    assert_eq!(world.yard.water, water);
    // Between them, Z takes nothing on.
    let mut world = at("coal");
    world.yard.engine.x = (COAL_X + WATER_X) / 2.0;
    assert_eq!(world.yard.at_supply(), None);
    let events = play(&mut world, 60, |_| A);
    assert_eq!(count(&events, |e| matches!(e, Event::TakingOn { .. })), 0);
    assert_eq!(world.yard.water, 0.1);
}

#[test]
fn z_at_the_crane_lets_no_wagon_go() {
    let mut world = at("coal");
    let id = world.ids.next_id();
    world.yard.wagons.push(Wagon {
        id,
        kind: Kind::Van,
        berth: 0,
        rake: 0,
        x: WATER_X + port::layout::shunt::ENGINE_PITCH,
        v: 0.0,
        road: Road::Lead,
        hooked: true,
        rough: false,
        paid: false,
        judged: None,
    });
    let events = play(&mut world, 30, |_| A);
    assert_eq!(count(&events, |e| matches!(e, Event::WagonLet { .. })), 0);
    assert!(world.yard.wagons.iter().find(|w| w.id == id).unwrap().hooked);
    assert!(world.yard.water > 0.1);
}

#[test]
fn a_shunter_on_a_low_engine_tops_it_up_before_taking_on_the_rake() {
    let mut world = at("coal");
    let events = play_until(&mut world, port::seconds(30.0), autopilot::next_input, |w| !w.yard.hooked().is_empty());
    assert!(!world.yard.hooked().is_empty(), "coupled to the rake");
    assert!(events.iter().any(|e| matches!(e, Event::TakingOn { supply: Supply::Coal, full: true, .. })));
    assert!(events.iter().any(|e| matches!(e, Event::TakingOn { supply: Supply::Water, full: true, .. })));
    assert!(world.yard.fire > 0.95 && world.yard.water > 0.95);
    // The whole rake sorted and delivered on that, never running low.
    let events = play_until(&mut world, port::seconds(300.0), autopilot::next_input, |w| w.terminal.train.is_some());
    assert!(world.terminal.train.is_some(), "the cut is set");
    assert_eq!(count(&events, |e| matches!(e, Event::SteamLow { .. })), 0);
    assert!(world.yard.fire < 0.95 && world.yard.water < 0.9, "it worked: {} {}", world.yard.fire, world.yard.water);
    // With nothing left to do, it tops up again before climbing off.
    play_until(&mut world, port::seconds(60.0), autopilot::next_input, |w| w.worker.hands == port::worker::Hands::Empty);
    assert!(world.yard.engine.home());
    assert!(world.yard.fire >= 0.9 && world.yard.water >= 0.9, "{} {}", world.yard.fire, world.yard.water);
}

#[test]
fn the_stage_and_the_crane_are_drawn_and_swing_to_work() {
    let draw = |world: &World| {
        let mut list = DrawList::new();
        world.draw(&mut list);
        list
    };
    let mut world = at("coal");
    let list = draw(&world);
    assert!(list.tagged("coal_stage").count() > 0);
    assert!(list.tagged("water_crane").count() > 0);
    assert_eq!(list.tagged("water_splash").count(), 0, "the bag tied up");
    play(&mut world, 10, |_| A);
    let list = draw(&world);
    assert_eq!(list.tagged("water_splash").count(), 1, "the bag in the tank");
    assert_eq!(port::hud::hint(&world), "Taking on water.");
    // Nothing drawn without the yard.
    let list = draw(&at("rail"));
    assert_eq!(list.tagged("coal_stage").count(), 0);
}

#[test]
fn each_morning_the_engine_starts_full() {
    let mut world = at("shunt_crew");
    world.yard.fire = 0.2;
    world.yard.water = 0.3;
    let save = world.save().unwrap();
    let loaded = World::load(3, Tuning::default(), &save).unwrap();
    assert_eq!((loaded.yard.fire, loaded.yard.water), (1.0, 1.0));
}
