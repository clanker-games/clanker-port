//! The east berth (M9): a second deep berth east of the box berth, ships
//! waiting at the outer anchorage for whichever berth is free, the box berth
//! first, and a big ship for the box berth piloted past a ship at the east
//! berth.

mod common;

use common::{at, play, play_until};
use engine::prelude::*;
use port::autopilot;
use port::harbor::{self, Berth, Harbor};
use port::layout::east::QUAY_X0;
use port::mastery::Job;
use port::port::{Build, Project};
use port::terminal::{self, Class, Phase, Terminal};
use port::{Event, Kept, Tuning, World};

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

/// A ship of `class` made as the harbor master would, at the given phase.
fn ship(world: &mut World, class: Class) -> terminal::Feeder {
    let mut rng = Rng::new(5);
    terminal::make(&mut rng, &mut world.ids, class, false, &world.tuning)
}

#[test]
fn the_east_berth_comes_after_twelve_metres_and_brings_its_own_ships() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.ledger.money = 60_000;
    let mut events = Vec::new();
    world.port.quay = Build::Done;
    world.port.dredge = Build::Done;
    world.port.berth = Build::Done;
    world.port.deep = Build::Done;
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    assert_eq!(port.cannot_buy(Project::East, *money, &tuning), Some("Dredge to 12 m first."));
    port.basin = Build::Done;
    assert!(port.buy(Project::East, money, &tuning, &mut events));
    assert_eq!(*money, 60_000 - tuning.build.east_cost);
    assert!(!port.east_open(), "it takes days to build");
    for _ in 0..tuning.build.east_days {
        port.morning(&mut events);
    }
    assert!(world.port.east_open());
    for day in 1..=6 {
        // The box berth's day has nothing due of its own: the harbor master
        // sends it ships.
        let west = Terminal::for_day(day, &world.port, &tuning);
        assert!(west.due.is_empty() && west.big_due.is_empty(), "day {day}");
        assert_eq!(west.channel_x0(), port::layout::east::QUAY_X1);
        let harbor = Harbor::for_day(day, &world.port, &tuning);
        let feeders = harbor.due.iter().filter(|(_, c)| *c == Class::Feeder).count();
        let big = harbor.due.iter().filter(|(_, c)| c.big()).count();
        assert_eq!(feeders, tuning.east.feeders as usize, "day {day}");
        assert_eq!(big, 1, "day {day}: a big ship every day");
        assert!(harbor.due.windows(2).all(|w| w[0].0 <= w[1].0), "in order");
    }
    // Before it is built there is no harbor master's day.
    world.port.east = Build::Not;
    assert!(Harbor::for_day(2, &world.port, &tuning).done());
}

#[test]
fn ships_wait_at_anchor_and_go_to_the_box_berth_first() {
    let mut world = at("east");
    world.harbor.due = vec![(world.day.clock, Class::Feeder), (world.day.clock, Class::Feeder)];
    let events = play(&mut world, 2, |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::ShipAnchored { .. })), 2);
    assert_eq!(count(&events, |e| matches!(e, Event::FeederArriving { .. })), 2, "one sent in each step");
    assert_eq!(world.terminal.feeders.len(), 1, "the first to the box berth");
    assert_eq!(world.east.feeders.len(), 1, "the second to the east berth");
    assert!(world.harbor.anchored.is_empty());
    // A third waits at anchor until a berth is free.
    world.harbor.due = vec![(world.day.clock, Class::Feeder)];
    play(&mut world, 2, |_| Input::NONE);
    assert_eq!(world.harbor.anchored.len(), 1);
    assert!(port::board::rows(&world, port::board::Tab::Ships).iter().any(|r| r.detail.contains("Wants a berth by")));
}

#[test]
fn a_big_ship_waits_for_the_channel_and_a_feeder_for_a_big_ship_passing() {
    let mut world = at("east");
    let big = ship(&mut world, Class::Panamax);
    let feeder = ship(&mut world, Class::Feeder);
    let mut west = Terminal { outer: true, ..Terminal::default() };
    let east = Terminal::default();
    assert_eq!(harbor::berth_for(&big, &west, &east), Some(Berth::West));
    // A Panamax at the mouth for the box berth: the next big ship waits, a
    // feeder goes to the east berth while the Panamax is still out east.
    let mut first = big.clone();
    first.phase = Phase::Channel;
    first.pos = west.mouth();
    west.feeders.push(first);
    assert_eq!(harbor::berth_for(&big, &west, &east), None);
    assert_eq!(harbor::berth_for(&feeder, &west, &east), Some(Berth::East));
    // Off the east berth it is in the feeder's way.
    west.feeders[0].pos.x = QUAY_X0 + 200.0;
    assert!(harbor::passing(&west));
    assert_eq!(harbor::berth_for(&feeder, &west, &east), None);
    // In the basin it is past.
    west.feeders[0].pos.x = 800.0;
    assert_eq!(harbor::berth_for(&feeder, &west, &east), Some(Berth::East));
    // A feeder crossing to the east berth holds a big ship for the box berth.
    let mut east = Terminal::default();
    let mut crossing = feeder.clone();
    crossing.phase = Phase::Arriving;
    east.feeders.push(crossing);
    let west = Terminal { outer: true, ..Terminal::default() };
    assert_eq!(harbor::berth_for(&big, &west, &east), None);
}

#[test]
fn ships_still_at_anchor_when_overtime_ends_sail_on_unpaid() {
    let mut world = at("east_busy");
    let money = world.ledger.money;
    let mut events = Vec::new();
    let w = &mut world;
    harbor::step(&mut w.harbor, &mut w.terminal, &mut w.east, w.day.clock, &mut w.ids, &mut w.day.stats, true, &w.tuning, &mut events);
    assert!(world.harbor.anchored.is_empty());
    assert_eq!(world.day.stats.lost, 1);
    assert!(events.iter().any(|e| matches!(e, Event::FeederLeaving { paid: 0, .. })));
    assert_eq!(world.ledger.money, money);
}

#[test]
fn the_east_tug_keeps_its_own_mooring_out_of_the_box_berths_water() {
    use port::layout::east::{TUG_HOME, TUG_STAIR, TUG_WEST};
    let world = at("east");
    assert_eq!(world.east.tug.pos, TUG_HOME);
    assert_eq!(world.east.tug_stair(), TUG_STAIR);
    assert_eq!(world.east.tug_water().x, TUG_WEST);
    // The box berth's tug moors further west, and drives further.
    assert!(world.terminal.tug_home().x < TUG_HOME.x);
    assert!(world.terminal.tug_water().x < TUG_WEST);
    // Its stair is east of the box berth's pilot station.
    const { assert!(TUG_STAIR.x + port::layout::east::DX > port::layout::deep::PILOT_STATION.x + 14.0) };
}

#[test]
fn the_pilot_takes_a_panamax_past_a_ship_at_the_east_berth() {
    let mut world = at("east_passing");
    assert!(!world.terminal.beside.is_empty(), "the east berth's feeder lies beside the way");
    let events = play_until(&mut world, port::seconds(120.0), autopilot::next_input, |w| {
        w.terminal.feeders.iter().any(|f| f.phase == Phase::Turning)
    });
    assert_eq!(count(&events, |e| matches!(e, Event::BankTouched { .. })), 0);
}

#[test]
fn steering_into_the_ship_at_the_east_berth_costs_like_a_bank() {
    let mut world = at("east_passing");
    let money = world.ledger.money;
    let into = Input { left: true, down: true, ..Input::NONE };
    let events = play_until(&mut world, port::seconds(30.0), |_| into, |w| w.terminal.feeders.iter().any(|f| f.touched));
    let cost = world.tuning.pilot.bank_cost;
    assert!(events.iter().any(|e| matches!(e, Event::BankTouched { cost: c, .. } if *c == cost)));
    assert_eq!(world.ledger.money, money - cost);
    // The east berth's feeder is not moved.
    assert_eq!(world.east.feeders[0].pos, port::layout::terminal::BERTH);
}

#[test]
fn the_east_berth_has_its_own_crane_driver_and_trucker() {
    let mut world = at("east");
    let mut events = Vec::new();
    world.mastery.done[Job::Crane.index()] = Job::Crane.levels(&world.tuning)[2];
    world.mastery.done[Job::Pilot.index()] = Job::Pilot.levels(&world.tuning)[2];
    world.toggle_hand(Job::Pilot, true, &mut events);
    assert!(events.is_empty(), "no east pilot: one pilot works both berths");
    world.toggle_hand(Job::Crane, true, &mut events);
    world.toggle_hand(Job::Crane, false, &mut events);
    assert_eq!(world.crew.iter().filter(|h| h.job == Job::Crane).count(), 2);
    assert!(world.crew.iter().any(|h| h.job == Job::Crane && h.east));
    let rows = port::board::rows(&world, port::board::Tab::Crew);
    assert!(rows.iter().any(|r| r.cells.first().is_some_and(|c| c.1 == "Crane E")));
}

#[test]
fn a_day_with_both_berths_and_every_hand_works_both_and_saves() {
    let mut world = at("east_crew");
    let mut events = Vec::new();
    let mut east = Vec::new();
    for _ in 0..port::seconds(600.0) {
        if !world.day.working() {
            break;
        }
        let step = play(&mut world, 1, autopilot::next_input);
        for e in &step {
            if let Event::FeederBerthed { feeder } = e
                && world.east.feeders.iter().any(|f| f.id == *feeder)
            {
                east.push(*feeder);
            }
        }
        events.extend(step);
    }
    assert!(!world.day.working(), "the day ends");
    assert!(!east.is_empty(), "the east berth took a ship");
    let paid: Vec<i64> = events
        .iter()
        .filter_map(|e| if let Event::FeederLeaving { paid, .. } = e { Some(*paid) } else { None })
        .collect();
    assert_eq!(paid.len(), world.tuning.east.feeders as usize + 1, "every ship came and went");
    assert!(paid.iter().all(|p| *p > 0), "{paid:?}");
    assert_eq!(world.day.stats.lost, 0);
    assert_eq!(count(&events, |e| matches!(e, Event::BankTouched { .. })), 0);
    // The night: east hands and machines go home, and the save brings the
    // east berth and its crew back the next morning.
    assert!(world.workers().iter().all(|w| !w.east));
    let save = world.save().unwrap();
    let kept: Kept = save.read().unwrap();
    assert!(kept.crew.iter().any(|h| h.east));
    let loaded = World::load(7, Tuning::default(), &save).unwrap();
    assert!(loaded.port.east_open());
    assert!(!loaded.harbor.done(), "the next day's ships are due");
    assert!(loaded.east.feeders.is_empty());
    assert!(loaded.hires.iter().any(|h| h.hand.east));
}

#[test]
fn you_climb_the_east_crane_and_drive_it() {
    let mut world = at("east_busy");
    let x = world.east.crane.x;
    let west = world.terminal.crane.x;
    play(&mut world, 1, |_| common::A);
    assert_eq!(world.worker.hands, port::worker::Hands::Crane);
    assert!(world.worker.east, "on the east berth's crane");
    play(&mut world, port::seconds(1.0), |_| Input { right: true, ..Input::NONE });
    assert!(world.east.crane.x > x, "the east crane runs");
    assert_eq!(world.terminal.crane.x, west, "the box berth's crane stays");
    // Climbing down leaves you at the east crane's ladder.
    play_until(&mut world, 120, |w| if w.east.crane.hoist > 0 || w.prev_input.b { Input::NONE } else { common::B }, |w| {
        w.worker.hands == port::worker::Hands::Empty
    });
    assert!(!world.worker.east);
    assert!(world.worker.pos.x > QUAY_X0, "{:?}", world.worker.pos);
}

#[test]
fn a_big_ship_goes_to_the_east_berth_while_the_box_berth_is_busy() {
    let mut world = at("east_crew");
    world.harbor.due.clear();
    world.day.schedule.clear();
    // A feeder alongside the box berth, and a Panamax due.
    let mut feeder = ship(&mut world, Class::Feeder);
    feeder.pos = Class::Feeder.berth();
    feeder.phase = Phase::Alongside;
    world.terminal.feeders.push(feeder);
    world.harbor.due = vec![(world.day.clock, Class::Panamax)];
    let events = play_until(&mut world, port::seconds(200.0), autopilot::next_input, |w| {
        w.east.feeders.iter().any(|f| f.class.big() && f.phase == Phase::Alongside)
    });
    assert_eq!(count(&events, |e| matches!(e, Event::BankTouched { .. })), 0);
    let id = world.east.feeders[0].id;
    let events = play_until(&mut world, port::seconds(300.0), autopilot::next_input, |w| {
        !w.east.feeders.iter().any(|f| f.id == id && f.phase != Phase::Departing)
    });
    let full = world.tuning.panamax.fee;
    assert!(events.iter().any(|e| matches!(e, Event::FeederLeaving { feeder, paid } if *feeder == id && *paid == full)));
}
