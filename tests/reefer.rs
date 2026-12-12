//! Reefers (M8): power points in the yard, refrigerated boxes among a
//! feeder's cargo, plugged in before their cargo warms, and the reefer tech.

mod common;

use common::{A, at, play, play_until, press, walk_to};
use engine::prelude::*;
use port::autopilot;
use port::day::{Day, Stage};
use port::layout::terminal::slot;
use port::mastery::Job;
use port::port::{Build, Project};
use port::terminal::{REEFER, Terminal};
use port::{Event, Tuning, World};

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

/// The reefer in the yard in the "reefer" start.
fn reefer(world: &World) -> &port::terminal::Boxed {
    world.terminal.boxes.iter().find(|b| b.reefer).expect("a reefer")
}

#[test]
fn power_points_come_after_the_berth_and_bring_reefers() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.ledger.money = 50_000;
    let mut events = Vec::new();
    world.port.quay = Build::Done;
    world.port.dredge = Build::Done;
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    assert_eq!(port.cannot_buy(Project::Reefer, *money, &tuning), Some("Build the berth first."));
    port.berth = Build::Done;
    port.deep = Build::Done;
    // Without power no box comes cold.
    for day in 1..=6 {
        let t = Terminal::for_day(day, port, &tuning);
        assert!(!t.reefers);
    }
    assert!(port.buy(Project::Reefer, money, &tuning, &mut events));
    assert_eq!(*money, 50_000 - tuning.build.reefer_cost);
    for _ in 0..tuning.build.reefer_days {
        port.morning(&mut events);
    }
    assert!(world.port.reefers());
    assert_eq!(world.port.jobs(), &Job::TERMINAL_REEFER);
    // Over a week's feeders about a quarter of the boxes are reefers.
    let (mut cold, mut all) = (0, 0);
    for seed in 1..=12 {
        let mut world = reefer_day(seed);
        assert!(world.terminal.reefers);
        play_until(&mut world, port::seconds(400.0), |_| Input::NONE, |w| !w.terminal.feeders.is_empty());
        for b in world.terminal.feeders.iter().flat_map(|f| f.bays.iter().flatten()) {
            all += 1;
            cold += usize::from(b & REEFER != 0);
        }
    }
    assert!(all > 20, "{all} boxes");
    assert!(cold * 8 > all && cold * 3 < all, "{cold} reefers of {all}");
}

#[test]
fn a_reefer_set_down_is_plugged_in_with_z_for_its_bonus() {
    let mut world = at("reefer");
    let money = world.ledger.money;
    assert_eq!(port::hud::hint(&world), "A reefer in the yard needs power.");
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("reefer").count() > 0, "its white end");
    assert!(list.tagged("warm").count() > 0, "how warm it is");
    walk_to(&mut world, slot(0, 4) + vec2(-4.0, -8.0));
    assert_eq!(port::hud::hint(&world), "Z: plug in the reefer.");
    let events = press(&mut world, A);
    assert_eq!(count(&events, |e| matches!(e, Event::ReeferPlugged { .. })), 1);
    assert!(reefer(&world).plugged);
    let bonus = world.tuning.reefer.bonus;
    assert_eq!(world.ledger.money - money, bonus);
    assert_eq!(world.day.stats.earned, bonus);
    assert_eq!(world.mastery.done[Job::Reefer.index()], 1);
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("plugged").count() > 0, "its light turns green");
    assert_eq!(list.tagged("warm").count(), 0);
    // A second press does nothing more.
    let events = press(&mut world, A);
    assert_eq!(count(&events, |e| matches!(e, Event::ReeferPlugged { .. })), 0);
    // On power, its truck comes for it in time.
    let events = play(&mut world, port::seconds(31.0), |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::BoxCollected { .. })), 1);
}

#[test]
fn a_reefer_left_without_power_spoils_once_and_its_truck_waits_till_then() {
    let mut world = at("reefer");
    let money = world.ledger.money;
    let grace = port::seconds(world.tuning.reefer.grace);
    let warm = reefer(&world).warm;
    // Its truck would have come in 30 seconds; it waits while the box warms.
    let events = play(&mut world, grace - warm - 2, |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::BoxCollected { .. } | Event::ReeferSpoiled { .. })), 0);
    let events = play(&mut world, 4, |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::ReeferSpoiled { .. })), 1);
    let cost = world.tuning.reefer.spoil_cost;
    assert_eq!(world.ledger.money - money, -cost);
    assert_eq!(world.day.stats.damaged, 1);
    assert!(reefer(&world).damaged);
    assert_eq!(world.toast.as_ref().map(|t| t.text.as_str()), Some(format!("A reefer spoiled! -${cost}").as_str()));
    // Spoiled, it can no longer be plugged in, and its truck takes it away.
    walk_to(&mut world, slot(0, 4) + vec2(-4.0, -8.0));
    let events = press(&mut world, A);
    assert_eq!(count(&events, |e| matches!(e, Event::ReeferPlugged { .. })), 0);
    let events = play(&mut world, port::seconds(31.0), |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::BoxCollected { .. } | Event::ReeferSpoiled { .. })), 1);
}

/// Day `seed` at the berth with power points, its feeder due, you on the quay.
fn reefer_day(seed: u64) -> World {
    let tuning = Tuning { start: "berth".to_string(), ..Tuning::default() };
    let mut world = World::new(seed, tuning);
    world.port.reefer = Build::Done;
    world.day.number = seed as u32;
    world.terminal = Terminal::for_day(world.day.number, &world.port, &world.tuning);
    world.day.schedule = port::day::plan(&mut world.rng, &world.tuning);
    world
}

#[test]
fn you_alone_unload_a_feeder_and_keep_every_reefer_cold() {
    let mut all = 0;
    for seed in 1..=4 {
        let mut world = reefer_day(seed);
        let mut cold = 0;
        let limit = Day::length(&world.tuning) + port::seconds(300.0);
        let events = play_until(
            &mut world,
            limit,
            |w| {
                cold = cold.max(w.terminal.feeders.iter().flat_map(|f| f.bays.iter().flatten()).filter(|b| *b & REEFER != 0).count()
                    + w.terminal.boxes.iter().filter(|b| b.reefer).count());
                autopilot::next_input(w)
            },
            |w| matches!(w.day.stage, Stage::Summary { .. }),
        );
        let plugged = count(&events, |e| matches!(e, Event::ReeferPlugged { .. }));
        assert_eq!(count(&events, |e| matches!(e, Event::ReeferSpoiled { .. })), 0, "seed {seed}");
        assert_eq!(world.day.stats.damaged, 0, "seed {seed}");
        assert!(count(&events, |e| matches!(e, Event::BoxPicked { .. })) > 0, "seed {seed}");
        assert!(plugged >= cold, "seed {seed}: {plugged} plugged of {cold} reefers");
        assert_eq!(world.mastery.done[Job::Reefer.index()], plugged as u32, "seed {seed}");
        all += plugged;
    }
    assert!(all > 0, "some reefers came");
}

#[test]
fn a_full_crew_with_a_reefer_tech_keeps_the_yard_cold_through_a_deep_day() {
    for seed in 1..=2 {
        let tuning = Tuning { start: "deep_crew".to_string(), ..Tuning::default() };
        let mut world = World::new(seed, tuning);
        assert!(world.hires.iter().any(|h| h.hand.job == Job::Reefer));
        let limit = Day::length(&world.tuning) + port::seconds(300.0);
        let events = play_until(&mut world, limit, |_| Input::NONE, |w| matches!(w.day.stage, Stage::Summary { .. }));
        assert!(count(&events, |e| matches!(e, Event::ReeferPlugged { .. })) > 0, "seed {seed}");
        assert_eq!(count(&events, |e| matches!(e, Event::ReeferSpoiled { .. })), 0, "seed {seed}");
        // Nobody is left standing on a box: every yard reefer went on power.
        assert!(world.terminal.boxes.iter().all(|b| !b.needs_power()), "seed {seed}");
    }
}

