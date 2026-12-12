//! The Neo-Panamax (M8): the basin dredged on to 15 m, and every other big
//! ship a longer, deeper one with ten bays that answers the helm slowly.

mod common;

use common::{at, play, play_until};
use engine::prelude::*;
use port::autopilot;
use port::day::{Day, Stage};
use port::layout::deep::PILOT_STATION;
use port::layout::terminal::{CRANE_MAX, CRANE_MIN};
use port::mastery::Job;
use port::port::{Build, Project};
use port::terminal::{Class, Phase, Terminal};
use port::{Event, Tuning, World};

const LEFT: Input = Input { left: true, ..Input::NONE };

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

#[test]
fn fifteen_metres_comes_after_the_basin_and_brings_a_neo_every_other_big_day() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.ledger.money = 80_000;
    let mut events = Vec::new();
    world.port.quay = Build::Done;
    world.port.dredge = Build::Done;
    world.port.berth = Build::Done;
    world.port.deep = Build::Done;
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    assert_eq!(port.cannot_buy(Project::Neo, *money, &tuning), Some("Dredge to 12 m first."));
    port.basin = Build::Done;
    assert!(port.buy(Project::Neo, money, &tuning, &mut events));
    assert_eq!(*money, 80_000 - tuning.build.neo_cost);
    for _ in 0..tuning.build.neo_days {
        port.morning(&mut events);
    }
    assert!(world.port.neo());
    let neo: Vec<u32> = (1..=12).filter(|&day| Terminal::for_day(day, &world.port, &tuning).neo_day).collect();
    assert_eq!(neo, [4, 8, 12]);
    for day in [2, 6, 10] {
        let t = Terminal::for_day(day, &world.port, &tuning);
        assert_eq!(t.big_due.len(), 1, "day {day}: a Panamax");
        assert!(!t.neo_day);
    }
    // Without 15 m no day is a Neo's.
    world.port.neo = Build::Not;
    assert!((1..=12).all(|day| !Terminal::for_day(day, &world.port, &tuning).neo_day));
}

#[test]
fn a_neo_waits_at_the_mouth_with_ten_bays_and_more_boxes() {
    let mut world = at("neo");
    let events = play_until(&mut world, port::seconds(10.0), |_| Input::NONE, |w| !w.terminal.feeders.is_empty());
    assert_eq!(count(&events, |e| matches!(e, Event::PanamaxArriving { .. })), 1);
    let ship = &world.terminal.feeders[0];
    assert_eq!(ship.class, Class::Neo);
    assert_eq!(ship.phase, Phase::Channel);
    assert_eq!(ship.bays.len(), 10);
    assert!(ship.cargo >= 20, "two or three boxes a bay: {}", ship.cargo);
    assert_eq!(world.toast.as_ref().map(|t| t.text.as_str()), Some("A Neo-Panamax waits for its pilot."));
    // Alongside, every bay lies within the crane's rails.
    let mut berthed = ship.clone();
    berthed.pos = Class::Neo.berth();
    for k in 0..berthed.bays.len() {
        let x = berthed.bay_x(k);
        assert!((CRANE_MIN..=CRANE_MAX).contains(&x), "bay {k} at {x}");
    }
    // Its side lies against the same fenders as a Panamax's.
    let fenders = |class: Class| class.berth().y + class.half().y;
    assert_eq!(fenders(Class::Neo), fenders(Class::Panamax));
    world.worker.pos = PILOT_STATION + vec2(-60.0, 0.0);
    let name = world.terminal.feeders[0].name.clone();
    assert_eq!(port::hud::hint(&world), format!("{name} waits. To the pilot post."));
}

#[test]
fn a_neo_answers_the_helm_more_slowly_than_a_panamax() {
    let way = |class: Class| {
        let mut world = at("channel");
        world.terminal.feeders[0].class = class;
        play(&mut world, 240, |_| LEFT);
        -world.terminal.feeders[0].vel.x
    };
    let (panamax, neo) = (way(Class::Panamax), way(Class::Neo));
    assert!(neo < panamax * 0.85, "neo {neo} against panamax {panamax}");
    assert!(neo > 4.0, "it still makes way: {neo}");
}

#[test]
fn you_alone_can_bring_a_neo_in_and_unload_it() {
    let mut world = at("neo");
    let money = world.ledger.money;
    let mut cargo = 0;
    let mut inputs = Vec::new();
    let limit = Day::length(&world.tuning) + port::seconds(300.0);
    let events = play_until(
        &mut world,
        limit,
        |w| {
            if let Some(f) = w.terminal.feeders.first() {
                cargo = f.cargo;
            }
            let i = autopilot::next_input(w);
            inputs.push(i);
            i
        },
        |w| matches!(w.day.stage, Stage::Summary { .. }),
    );
    common::keep_script("neo.script", &common::script_of(&inputs));
    assert!(events.iter().any(|e| matches!(e, Event::ShipTurned { clean: true, .. })), "a clean passage");
    assert_eq!(count(&events, |e| matches!(e, Event::BankTouched { .. } | Event::QuayHit { .. })), 0);
    assert_eq!(world.mastery.done[Job::Pilot.index()], 1);
    assert_eq!(world.mastery.done[Job::Tug.index()], 1);
    // Alone you cannot clear all of it before overtime: it leaves paying
    // for the boxes taken off. A Neo wants a crew.
    let picked = count(&events, |e| matches!(e, Event::BoxPicked { .. })) as u32;
    assert!(picked >= 12 && picked < cargo, "{picked} of {cargo}");
    let fee = world.tuning.neo.fee * i64::from(picked) / i64::from(cargo);
    assert!(events.iter().any(|e| matches!(e, Event::FeederLeaving { paid, .. } if *paid == fee)), "paid {fee}");
    assert_eq!(world.ledger.money - money, world.day.stats.earned);
    assert_eq!(world.day.stats.damaged, 0);
}

#[test]
fn a_full_crew_brings_a_neo_in_and_clears_it_for_its_whole_fee() {
    for seed in 1..=2 {
        let tuning = Tuning { start: "deep_crew".to_string(), ..Tuning::default() };
        let mut world = World::new(seed, tuning);
        world.port.neo = Build::Done;
        world.terminal.neo_day = true;
        // A big ship's day: no feeder.
        world.terminal.due.clear();
        world.terminal.big_due = vec![port::seconds(world.tuning.neo.first_at * world.tuning.day.seconds)];
        let limit = Day::length(&world.tuning) + port::seconds(300.0);
        let events = play_until(&mut world, limit, |_| Input::NONE, |w| matches!(w.day.stage, Stage::Summary { .. }));
        assert!(events.iter().any(|e| matches!(e, Event::FeederBerthed { .. })), "seed {seed}");
        let fee = world.tuning.neo.fee;
        let paid: Vec<i64> = events
            .iter()
            .filter_map(|e| if let Event::FeederLeaving { paid, .. } = e { Some(*paid) } else { None })
            .collect();
        assert_eq!(paid, [fee], "seed {seed}");
    }
}
