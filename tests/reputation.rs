//! The port's reputation (M22): three stars to start, moved each evening
//! toward the share of the day's vessels worked and paid, and bringing more
//! boats, coasters and feeders to a port with a good name.

mod common;

use common::play;
use engine::prelude::*;
use port::board::{Board, Tab};
use port::day::{self, Logged};
use port::harbor::Harbor;
use port::port::{Build, Port};
use port::quay::Quay;
use port::reputation::{self, Reputation};
use port::{Event, Tuning, World};

fn logged(paid: bool) -> Logged {
    Logged { name: "Test".to_string(), coaster: false, feeder: false, paid: paid.then_some(100) }
}

#[test]
fn a_port_starts_at_three_stars_and_counts_one_to_five() {
    assert_eq!(Port::default().reputation, Reputation(reputation::START));
    assert_eq!(reputation::stars(reputation::START), 3);
    let stars: Vec<u32> = [0, 29, 30, 49, 50, 69, 70, 89, 90, 100, 250].map(reputation::stars).to_vec();
    assert_eq!(stars, [1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 5]);
}

#[test]
fn each_evening_it_moves_toward_the_share_of_vessels_paid() {
    let tuning = Tuning::default();
    let mut stats = day::DayStats::default();
    assert_eq!(reputation::after_day(50, &stats, &tuning), 50, "a day with no vessel");
    stats.log = vec![logged(true), logged(true), logged(true), logged(true)];
    let up = reputation::after_day(50, &stats, &tuning);
    assert_eq!(up, (50.0 + 50.0 * tuning.reputation.pull).round() as u32);
    stats.log = vec![logged(false), logged(false)];
    let down = reputation::after_day(50, &stats, &tuning);
    assert_eq!(down, (50.0 - 50.0 * tuning.reputation.pull).round() as u32);
    stats.log = vec![logged(true), logged(false)];
    assert_eq!(reputation::after_day(50, &stats, &tuning), 50, "half paid holds at half");
    // A week of good days takes a new port to five stars, and no further
    // than 100; a vessel lost in five holds it at four.
    stats.log = vec![logged(true)];
    let mut rep = reputation::START;
    for _ in 0..7 {
        rep = reputation::after_day(rep, &stats, &tuning);
    }
    assert_eq!(reputation::stars(rep), 5, "{rep}");
    for _ in 0..30 {
        rep = reputation::after_day(rep, &stats, &tuning);
    }
    assert!(rep <= 100, "{rep}");
    stats.log = vec![logged(true), logged(true), logged(true), logged(true), logged(false)];
    for _ in 0..30 {
        rep = reputation::after_day(rep, &stats, &tuning);
    }
    assert_eq!(reputation::stars(rep), 4, "{rep}");
}

#[test]
fn the_day_ends_with_the_new_reputation_its_toast_and_the_save() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.port.reputation = Reputation(66);
    world.day.stats.log = vec![logged(true), logged(true), logged(true)];
    world.day.schedule.clear();
    world.day.clock = day::Day::length(&tuning) + world.overtime();
    let events = play(&mut world, 3, |_| Input::NONE);
    assert!(!world.day.working(), "the day ended: {events:?}");
    assert_eq!(world.port.reputation, Reputation(73));
    assert!(events.contains(&Event::Reputation { stars: 4, up: true }), "{events:?}");
    assert_eq!(world.toast.as_ref().map(|t| t.text.as_str()), Some("Word gets round: 4 stars."));
    let again = World::load(1, tuning, &Save::of(&world.kept())).unwrap();
    assert_eq!(again.port.reputation, Reputation(73));
}

#[test]
fn a_good_name_brings_more_boats_coasters_and_feeders() {
    let tuning = Tuning::default();
    assert!(reputation::gaps(100, &tuning) < 1.0);
    assert_eq!(reputation::gaps(reputation::START, &tuning), 1.0);
    assert!(reputation::gaps(0, &tuning) > 1.0);
    // The pier: over many days, a good name brings more boats than a poor one.
    let boats = |rep: u32| -> usize {
        (1..=20u64)
            .map(|seed| day::plan_at(&mut Rng::new(seed), reputation::gaps(rep, &tuning), &tuning).len())
            .sum()
    };
    assert!(boats(100) > boats(50) && boats(50) > boats(0), "{} {} {}", boats(100), boats(50), boats(0));

    // The quay: another coaster from four stars, still within the day.
    let mut port = Port { quay: Build::Done, dredge: Build::Done, ..Port::default() };
    let usual = Quay::for_day(5, &port, &tuning).due.len();
    assert_eq!(usual, tuning.coaster.per_day as usize);
    port.reputation = Reputation(75);
    let more = Quay::for_day(5, &port, &tuning).due;
    assert_eq!(more.len(), usual + 1);
    let last = day::Day::length(&tuning) as f32 * tuning.day.last_at;
    assert!(more.iter().all(|at| *at as f32 <= last + 1.0), "{more:?}");

    // The outer anchorage: another feeder at five stars.
    let mut port = Port::default();
    for project in [&mut port.quay, &mut port.berth, &mut port.deep, &mut port.basin, &mut port.east] {
        *project = Build::Done;
    }
    assert!(port.east_open());
    let feeders = |port: &Port| {
        Harbor::for_day(2, port, &tuning).due.iter().filter(|(_, class)| *class == port::terminal::Class::Feeder).count()
    };
    let usual = feeders(&port);
    port.reputation = Reputation(95);
    assert_eq!(feeders(&port), usual + 1);
}

#[test]
fn the_board_shows_the_stars() {
    let mut world = World::empty(1, Tuning::default());
    world.port.reputation = Reputation(75);
    world.board = Some(Board::open(Tab::Ships));
    let mut list = DrawList::new();
    world.draw(&mut list);
    let ids = |kind: &str| {
        let mut ids: Vec<u32> = list.tagged(kind).map(|c| c.tag.unwrap().id).collect();
        ids.dedup();
        ids
    };
    assert_eq!(ids("rep_star"), [0, 1, 2, 3]);
    assert_eq!(ids("rep_star_off"), [4]);
}
