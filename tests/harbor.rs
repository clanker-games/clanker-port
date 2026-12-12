//! The harbor master (M10): picking each anchored ship's berth and calling
//! it in, ships' windows and what waiting past them costs, moving a crane
//! driver or trucker to the other berth, and the ULCV at the Megaberth.

mod common;

use common::{A, at, play, play_until, press};
use engine::prelude::*;
use port::autopilot;
use port::board::{self, Act, Tab};
use port::harbor::{self, Berth, Harbor};
use port::layout::terminal::{CRANE_MAX, CRANE_MIN};
use port::mastery::Job;
use port::port::{Build, Project};
use port::terminal::{self, Class, Phase, Pick, Terminal};
use port::{Event, Tuning, World};

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

fn ship(world: &mut World, class: Class) -> terminal::Feeder {
    let mut rng = Rng::new(5);
    terminal::make(&mut rng, &mut world.ids, class, false, &world.tuning)
}

#[test]
fn the_board_shows_each_ships_window_and_what_waiting_costs() {
    let world = at("anchorage");
    let rows = board::rows(&world, Tab::Ships);
    let big = rows.iter().find(|r| r.act == Some(Act::Pick(world.harbor.anchored[0].id))).expect("the Panamax");
    assert_eq!(big.label, "Auto");
    assert_eq!(big.cells[2].1, "Late");
    // 35 s past its window: four steps of ten seconds, 5% each.
    assert!(big.detail.ends_with("it pays 20% less."), "{}", big.detail);
    let small = rows.iter().find(|r| r.act == Some(Act::Pick(world.harbor.anchored[1].id))).expect("the feeder");
    assert_eq!(small.cells[2].1, "Waiting");
    assert!(small.detail.contains("Wants a berth by"), "{}", small.detail);
    let tuning = &world.tuning;
    assert_eq!(terminal::late_cut(0, tuning), 0.0);
    assert_eq!(terminal::late_cut(1, tuning), 0.05);
    assert_eq!(terminal::late_cut(port::seconds(10.0), tuning), 0.05);
    assert_eq!(terminal::late_cut(port::seconds(10.0) + 1, tuning), 0.1);
    assert_eq!(terminal::late_cut(port::seconds(1000.0), tuning), tuning.harbor.late_max);
}

#[test]
fn picking_a_berth_calls_the_ship_in_next_and_it_waits_for_that_berth() {
    let mut world = at("anchorage");
    let (big, small) = (world.harbor.anchored[0].id, world.harbor.anchored[1].id);
    // Pick the feeder's berth from the board: Auto to West, and it is next.
    let rows = board::rows(&world, Tab::Ships);
    let k = rows.iter().position(|r| r.act == Some(Act::Pick(small))).unwrap();
    world.board.as_mut().unwrap().pick = k;
    let events = press(&mut world, Input::NONE);
    assert!(events.is_empty() || !events.iter().any(|e| matches!(e, Event::CalledIn { .. })));
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::CalledIn { ship } if *ship == small)));
    assert_eq!(world.harbor.anchored[0].id, small);
    assert_eq!(world.harbor.anchored[0].pick, Pick::West);
    // The cycle: West, East, Auto; a ULCV only ever East.
    harbor::pick(&mut world.harbor, small);
    assert_eq!(world.harbor.anchored[0].pick, Pick::East);
    harbor::pick(&mut world.harbor, small);
    assert_eq!(world.harbor.anchored[0].pick, Pick::Auto);
    harbor::pick(&mut world.harbor, big);
    assert_eq!(world.harbor.anchored[0].id, big);
    assert_eq!(world.harbor.anchored[0].pick, Pick::West);
    let mut ulcv = ship(&mut world, Class::Ulcv);
    ulcv.pick = Pick::East;
    let id = ulcv.id;
    let mut h = Harbor::default();
    h.anchored.push(ulcv);
    h.since.push(0);
    harbor::pick(&mut h, id);
    assert_eq!(h.anchored[0].pick, Pick::East);

    // A ship picked for the west berth waits while it is busy, though the
    // east berth is free; on Auto it takes the free one.
    let mut feeder = ship(&mut world, Class::Feeder);
    let mut west = Terminal { outer: true, ..Terminal::default() };
    west.feeders.push(feeder.clone());
    let east = Terminal::default();
    feeder.pick = Pick::West;
    assert_eq!(harbor::berth_for(&feeder, &west, &east), None);
    feeder.pick = Pick::Auto;
    assert_eq!(harbor::berth_for(&feeder, &west, &east), Some(Berth::East));
    feeder.pick = Pick::East;
    let west = Terminal { outer: true, ..Terminal::default() };
    assert_eq!(harbor::berth_for(&feeder, &west, &east), Some(Berth::East));
}

#[test]
fn a_ship_kept_past_its_window_pays_less() {
    let mut world = at("east");
    world.harbor.due.clear();
    let mut feeder = ship(&mut world, Class::Feeder);
    for bay in feeder.bays.iter_mut() {
        bay.clear();
    }
    feeder.pos = Class::Feeder.berth();
    feeder.phase = Phase::Alongside;
    feeder.late = port::seconds(25.0);
    let id = feeder.id;
    world.terminal.feeders.push(feeder);
    let events = play(&mut world, 2, |_| Input::NONE);
    let fee = world.tuning.feeder.fee;
    let paid = events.iter().find_map(|e| match e {
        Event::FeederLeaving { feeder, paid } if *feeder == id => Some(*paid),
        _ => None,
    });
    assert_eq!(paid, Some(fee - (fee as f32 * 0.15).round() as i64));

    // At dispatch a ship's lateness is set from its window.
    let mut world = at("anchorage");
    world.board = None;
    world.terminal.feeders.clear();
    let big = world.harbor.anchored[0].id;
    play(&mut world, 1, |_| Input::NONE);
    let sent = world.terminal.feeders.iter().find(|f| f.id == big).expect("sent to the box berth");
    assert_eq!(sent.late, world.day.clock - port::seconds(25.0));
}

#[test]
fn a_crane_driver_moves_to_the_other_berth_from_tomorrow() {
    let mut world = at("east");
    let mut events = Vec::new();
    world.mastery.done[Job::Crane.index()] = Job::Crane.levels(&world.tuning)[2];
    world.toggle_hire(Job::Crane, &mut events);
    let rows = board::rows(&world, Tab::Crew);
    let row = rows.iter().find(|r| r.act == Some(Act::Move(Job::Crane))).expect("a move row");
    assert_eq!(row.cells[0].1, "Crane to E");
    world.move_hand(Job::Crane);
    assert!(world.crew.iter().any(|h| h.job == Job::Crane && h.east));
    let rows = board::rows(&world, Tab::Crew);
    assert!(rows.iter().any(|r| r.cells[0].1 == "Crane to W"));
    // With a hand at both berths there is nobody to move.
    world.toggle_hand(Job::Crane, false, &mut events);
    assert!(!board::rows(&world, Tab::Crew).iter().any(|r| r.act == Some(Act::Move(Job::Crane))));
    world.move_hand(Job::Crane);
    assert_eq!(world.crew.iter().filter(|h| h.job == Job::Crane && h.east).count(), 1);
    // A pilot has no other berth.
    world.mastery.done[Job::Pilot.index()] = Job::Pilot.levels(&world.tuning)[2];
    world.toggle_hire(Job::Pilot, &mut events);
    world.move_hand(Job::Pilot);
    assert!(world.crew.iter().all(|h| h.job != Job::Pilot || !h.east));
}

#[test]
fn the_megaberth_comes_after_the_east_berth_and_15_m_and_brings_ulcvs() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.ledger.money = 100_000;
    let mut events = Vec::new();
    for b in [&mut world.port.quay, &mut world.port.dredge, &mut world.port.berth, &mut world.port.deep, &mut world.port.basin] {
        *b = Build::Done;
    }
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    assert_eq!(port.cannot_buy(Project::Mega, *money, &tuning), Some("Build the east berth first."));
    port.east = Build::Done;
    assert_eq!(port.cannot_buy(Project::Mega, *money, &tuning), Some("Dredge to 15 m first."));
    port.neo = Build::Done;
    assert!(port.buy(Project::Mega, money, &tuning, &mut events));
    for _ in 0..tuning.build.mega_days {
        port.morning(&mut events);
    }
    assert!(world.port.mega());
    let big: Vec<Class> = (1..=6)
        .map(|day| Harbor::for_day(day, &world.port, &tuning).due.iter().find(|(_, c)| c.big()).unwrap().1)
        .collect();
    assert_eq!(big.iter().filter(|c| **c == Class::Ulcv).count(), 2, "{big:?}");
    assert_eq!(big[2], Class::Ulcv);
    // Its twelve bays lie between the rails alongside.
    let mut ulcv = terminal::Feeder::new(1, "x".into(), Class::Ulcv, Class::Ulcv.berth(), Phase::Alongside, vec![vec![0]; 12]);
    ulcv.heading = 0.0;
    for k in 0..12 {
        let x = ulcv.bay_x(k);
        assert!((CRANE_MIN..=CRANE_MAX).contains(&x), "bay {k} at {x}");
    }
    let fenders = |class: Class| class.berth().y + class.half().y;
    assert_eq!(fenders(Class::Ulcv), fenders(Class::Panamax));
}

#[test]
fn a_ulcv_goes_only_to_the_east_berth_and_fills_the_channel() {
    let mut world = at("ulcv");
    let ulcv = ship(&mut world, Class::Ulcv);
    let big = ship(&mut world, Class::Panamax);
    let feeder = ship(&mut world, Class::Feeder);
    let west = Terminal { outer: true, ..Terminal::default() };
    let east = Terminal::default();
    assert_eq!(harbor::berth_for(&ulcv, &west, &east), Some(Berth::East));
    // A big ship at the box berth, even alongside, keeps it out.
    let mut busy = Terminal { outer: true, ..Terminal::default() };
    let mut alongside = big.clone();
    alongside.phase = Phase::Alongside;
    busy.feeders.push(alongside);
    assert_eq!(harbor::berth_for(&ulcv, &busy, &east), None);
    // While it lies at the east berth no big ship comes to the box berth;
    // a feeder does.
    let mut east = Terminal::default();
    let mut lying = ulcv.clone();
    lying.phase = Phase::Alongside;
    east.feeders.push(lying);
    assert_eq!(harbor::berth_for(&big, &west, &east), None);
    assert_eq!(harbor::berth_for(&feeder, &west, &east), Some(Berth::West));
    // The one due comes in and waits at the east berth's mouth.
    let events = play_until(&mut world, port::seconds(10.0), |_| Input::NONE, |w| !w.east.feeders.is_empty());
    assert_eq!(count(&events, |e| matches!(e, Event::PanamaxArriving { .. })), 1);
    let s = &world.east.feeders[0];
    assert_eq!((s.class, s.phase), (Class::Ulcv, Phase::Channel));
    assert_eq!(s.bays.len(), 12);
    assert!(world.terminal.feeders.is_empty());
}

#[test]
fn a_crew_brings_a_ulcv_in_and_unloads_it_at_the_east_berth() {
    let mut world = at("ulcv_crew");
    let mut events = Vec::new();
    for _ in 0..port::seconds(600.0) {
        if !world.day.working() {
            break;
        }
        events.extend(play(&mut world, 1, autopilot::next_input));
    }
    assert!(!world.day.working(), "the day ends");
    assert_eq!(count(&events, |e| matches!(e, Event::BankTouched { .. })), 0);
    assert_eq!(world.day.stats.lost, 0);
    let ulcv = world.day.stats.log.iter().find(|l| port::terminal::ULCV_NAMES.contains(&l.name.as_str())).expect("the ULCV came");
    let paid = ulcv.paid.expect("alongside");
    assert!(paid >= world.tuning.ulcv.fee / 2, "{paid}");
}
