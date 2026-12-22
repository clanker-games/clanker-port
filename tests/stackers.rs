//! More reach stackers: buying each berth a second and a third, hiring a
//! driver for each, climbing on whichever is by you, two drivers sharing the
//! work out, a truck's wait with one and with two, and the save.

mod common;

use common::{A, at, play, play_until, press};
use engine::prelude::*;
use port::board::{self, Tab};
use port::mastery::Job;
use port::port::{Build, Project};
use port::terminal::Spot;
use port::worker::Hands;
use port::{Event, Tuning, World, crew, gate};

fn names(world: &World) -> Vec<String> {
    board::rows(world, Tab::Crew).iter().map(|row| row.cells[0].1.clone()).collect()
}

/// `start` with `n` stackers at each berth and a driver hired for each.
fn with(start: &str, n: u8) -> World {
    let mut world = at(start);
    world.port.stacker2 = if n > 1 { Build::Done } else { Build::Not };
    world.port.stacker3 = if n > 2 { Build::Done } else { Build::Not };
    world.terminal.stackers = gate::parked(n);
    world.east.stackers = gate::parked(n);
    for east in [false, true] {
        for unit in 1..n {
            let hand = crew::on_offer(Job::Stacker, east, unit, 1, &world.tuning);
            world.crew.push(hand);
        }
    }
    world.crew.sort_by_key(|hand| (hand.job.index(), hand.east, hand.unit));
    world.hires = crew::turn_out(&world.crew, world.day.number);
    world
}

#[test]
fn a_second_then_a_third_come_after_the_gate() {
    let tuning = Tuning::default();
    let mut world = at("gate_crew");
    world.ledger.money = 90_000;
    let mut events = Vec::new();
    world.port.gate = Build::Not;
    assert_eq!(world.port.cannot_buy(Project::Stacker2, 90_000, &tuning), Some("Build the gate first."));
    world.port.gate = Build::Done;
    assert_eq!(world.port.cannot_buy(Project::Stacker3, 90_000, &tuning), Some("Buy the second one first."));
    assert_eq!(world.port.stackers(), 1);
    assert!(!names(&world).contains(&"Stacker 2".to_string()));
    world.toggle_post(Job::Stacker, false, 1, &mut events);
    assert!(!world.crew.iter().any(|hand| hand.unit == 1), "nobody to hire for one not bought");

    for (project, count) in [(Project::Stacker2, 2), (Project::Stacker3, 3)] {
        assert!(project.upgrade(), "listed with the upgrades");
        let (port, money) = (&mut world.port, &mut world.ledger.money);
        assert!(port.buy(project, money, &tuning, &mut events));
        for _ in 0..project.days(&tuning) {
            port.morning(&mut events);
        }
        assert_eq!(world.port.stackers(), count);
    }
    // A row on the Crew tab for each, at both berths.
    let rows = names(&world);
    for name in ["Stacker", "Stacker 2", "Stacker 3", "Stacker E", "Stacker E2", "Stacker E3"] {
        assert_eq!(rows.iter().filter(|row| *row == name).count(), 1, "{name}: {rows:?}");
    }
    // A hand of their own for each, kept in a save: the next morning both
    // berths have three stackers, each parked clear of the others.
    for east in [false, true] {
        for unit in [1, 2] {
            world.toggle_post(Job::Stacker, east, unit, &mut events);
        }
    }
    let world = World::load(1, tuning, &Save::of(&world.kept())).unwrap();
    let mut drivers: Vec<&str> =
        world.hires.iter().filter(|h| h.hand.job == Job::Stacker).map(|h| h.hand.name.as_str()).collect();
    drivers.sort_unstable();
    drivers.dedup();
    assert_eq!(drivers.len(), 6, "six drivers, no two of a name: {drivers:?}");
    for t in [&world.terminal, &world.east] {
        assert_eq!(t.stackers.len(), 3);
        for (k, s) in t.stackers.iter().enumerate() {
            assert!(t.stackers[k + 1..].iter().all(|o| o.pos.distance(s.pos) >= 14.0), "{:?}", t.stackers);
        }
    }
    world.check_invariants().unwrap();
}

#[test]
fn letting_one_driver_go_keeps_the_others() {
    let mut world = with("gate_crew", 3);
    let mut events = Vec::new();
    world.toggle_post(Job::Stacker, true, 1, &mut events);
    let left: Vec<(bool, u8)> =
        world.crew.iter().filter(|h| h.job == Job::Stacker).map(|h| (h.east, h.unit)).collect();
    assert_eq!(left, [(false, 0), (false, 1), (false, 2), (true, 0), (true, 2)]);
}

/// A hand as saves held them before there could be more than two.
#[derive(serde::Serialize)]
struct OldHand {
    name: String,
    job: Job,
    care: f32,
    wage: i64,
    east: bool,
    second: bool,
    days: u32,
}

#[derive(serde::Serialize)]
struct OldKept {
    day: u32,
    money: i64,
    mastery: port::mastery::Mastery,
    crew: Vec<OldHand>,
    port: port::port::Port,
}

#[test]
fn a_save_from_before_still_has_its_second_forklift_driver() {
    let world = at("lift_crew");
    let kept = world.kept();
    let old = kept.crew.iter().map(|h| OldHand {
        name: h.name.clone(),
        job: h.job,
        care: h.care,
        wage: h.wage,
        east: h.east,
        second: h.unit == 1,
        days: h.days,
    });
    let old = OldKept { day: kept.day, money: kept.money, mastery: kept.mastery.clone(), crew: old.collect(), port: kept.port.clone() };
    let loaded = World::load(1, Tuning::default(), &Save::of(&old)).unwrap();
    assert_eq!(loaded.crew, world.crew);
    assert_eq!(loaded.crew.iter().filter(|h| h.unit == 1).count(), 1);
}

#[test]
fn you_climb_on_the_one_by_you_and_the_others_stay_put() {
    let mut world = with("gate_crew", 3);
    world.hires.clear();
    let parked: Vec<Vec2> = world.terminal.stackers.iter().map(|s| s.pos).collect();
    world.worker.pos = parked[2] + vec2(8.0, 0.0);
    world.worker.hands = Hands::Empty;
    press(&mut world, A);
    assert_eq!((world.worker.hands, world.worker.unit), (Hands::Stacker, 2));
    play(&mut world, 60, |_| Input { right: true, ..Input::NONE });
    assert!(world.terminal.stackers[2].pos.x > parked[2].x + 10.0);
    assert_eq!(world.terminal.stackers[0].pos, parked[0]);
    assert_eq!(world.terminal.stackers[1].pos, parked[1]);
    assert_eq!(world.worker.pos, world.terminal.stackers[2].pos);
    play_until(&mut world, port::seconds(5.0), |w| Input { b: w.frame % 2 == 0, ..Input::NONE }, |w| {
        w.worker.hands == Hands::Empty
    });
    assert_eq!(world.worker.unit, 0, "marked as on none");
}

#[test]
fn a_hired_driver_takes_the_other_while_you_sit_on_one() {
    let mut world = with("gate_crew", 2);
    world.hires.retain(|h| h.hand.job != Job::Stacker || (!h.hand.east && h.hand.unit == 0));
    world.worker.pos = world.terminal.stackers[0].pos;
    world.worker.hands = Hands::Empty;
    press(&mut world, A);
    assert_eq!((world.worker.hands, world.worker.unit), (Hands::Stacker, 0));
    let mut loaded = 0;
    for _ in 0..port::seconds(200.0) {
        let events = play(&mut world, 1, |_| Input::NONE);
        loaded += events.iter().filter(|e| matches!(e, Event::TruckLoaded { .. })).count();
        assert!(world.hires.iter().all(|h| h.worker.hands != Hands::Stacker || h.worker.unit == 1));
    }
    assert!(loaded >= 3, "loaded {loaded} on the second");
}

/// A day worked by hires alone: the boxes loaded on trucks and wagons, and
/// how long each truck stood waiting, in seconds. No two stackers ever carry
/// more to the trucks than there are trucks to take it.
fn day(n: u8) -> (usize, usize, f32) {
    let mut world = with("rail_crew", n);
    let (mut trucks, mut wagons, mut waited) = (0, 0, 0);
    while world.day.working() {
        for event in play(&mut world, 1, |_| Input::NONE) {
            trucks += usize::from(matches!(event, Event::TruckLoaded { .. }));
            wagons += usize::from(matches!(event, Event::WagonLoaded { .. }));
        }
        for t in [&world.terminal, &world.east] {
            waited += t.trucks.iter().filter(|truck| truck.waiting()).count();
            let carried = t.boxes.iter().filter(|b| !b.rail && matches!(b.spot, Spot::Stacker { .. })).count();
            let wanting = t.trucks.iter().filter(|k| k.phase != gate::Phase::Out && k.cargo.is_none()).count();
            assert!(carried <= wanting.max(1), "{carried} boxes carried for {wanting} trucks");
        }
    }
    (trucks, wagons, waited as f32 / 60.0 / trucks.max(1) as f32)
}

#[test]
fn a_second_driver_at_each_berth_leaves_trucks_waiting_far_less() {
    let ((trucks, wagons, waited), (trucks2, wagons2, waited2)) = (day(1), day(2));
    assert!(trucks2 >= trucks && wagons2 >= wagons, "{trucks} and {wagons}, then {trucks2} and {wagons2}");
    assert!(waited2 < waited * 0.4, "each truck waited {waited} s, then {waited2} s");
}
