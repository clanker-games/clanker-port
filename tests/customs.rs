//! Customs (M8): a Panamax's boxes from far ports, some flagged for
//! inspection, held in the yard until someone holds Z beside each one.

mod common;

use common::{A, at, play, play_until};
use engine::prelude::*;
use port::autopilot;
use port::day::{Day, Stage};
use port::mastery::Job;
use port::terminal::{FLAGGED, Phase};
use port::{Event, Tuning, World};

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

fn flagged(world: &World) -> &port::terminal::Boxed {
    world.terminal.boxes.iter().find(|b| b.flagged).expect("a flagged box")
}

#[test]
fn only_a_panamax_brings_boxes_customs_wants_to_see() {
    let (mut flags, mut all) = (0, 0);
    for seed in 1..=8 {
        let tuning = Tuning { start: "basin".to_string(), ..Tuning::default() };
        let mut world = World::new(seed, tuning);
        // Each its own day's ship.
        world.terminal.rng = Rng::new(seed * 31);
        world.terminal.big_due = vec![world.day.clock + 1];
        play_until(&mut world, port::seconds(5.0), |_| Input::NONE, |w| !w.terminal.feeders.is_empty());
        let ship = &world.terminal.feeders[0];
        assert_eq!(ship.phase, Phase::Channel);
        for b in ship.bays.iter().flatten() {
            all += 1;
            flags += usize::from(b & FLAGGED != 0);
        }
    }
    assert!(flags > 0 && flags * 3 < all, "{flags} flagged of {all}");
    // A feeder's boxes come from near ports, and none is flagged.
    let tuning = Tuning { start: "deep_crew".to_string(), ..Tuning::default() };
    let mut world = World::new(1, tuning);
    world.terminal.big_due.clear();
    world.terminal.due = vec![world.day.clock + 1];
    play_until(&mut world, port::seconds(5.0), |_| Input::NONE, |w| !w.terminal.feeders.is_empty());
    assert!(world.terminal.feeders[0].bays.iter().flatten().all(|b| b & FLAGGED == 0));
}

#[test]
fn holding_z_beside_a_flagged_box_clears_it_for_its_fee() {
    let mut world = at("customs");
    let money = world.ledger.money;
    assert_eq!(port::hud::hint(&world), "Hold Z to inspect it for customs.");
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("customs").count() > 0, "its seal tape");
    let hold = port::seconds(world.tuning.customs.hold);
    // Held half way and let go, it keeps what was looked at.
    play(&mut world, hold / 2, |_| A);
    play(&mut world, 30, |_| Input::NONE);
    assert_eq!(flagged(&world).looked, hold / 2);
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("looked").count() > 0, "how far the look got");
    let events = play(&mut world, hold - hold / 2, |_| A);
    assert_eq!(count(&events, |e| matches!(e, Event::CustomsCleared { .. })), 1);
    assert!(flagged(&world).cleared);
    let fee = world.tuning.customs.fee;
    assert_eq!(world.ledger.money - money, fee);
    assert_eq!(world.mastery.done[Job::Customs.index()], 1);
    let heard: Vec<&str> = events.iter().filter_map(port::sounds::of).collect();
    assert!(heard.contains(&"stamp"));
    // Holding on does nothing more, and its truck now takes it.
    let events = play(&mut world, port::seconds(31.0), |_| A);
    assert_eq!(count(&events, |e| matches!(e, Event::CustomsCleared { .. })), 0);
    assert_eq!(count(&events, |e| matches!(e, Event::BoxCollected { .. })), 1);
}

#[test]
fn an_uninspected_box_holds_its_truck_and_the_day() {
    let mut world = at("customs");
    world.worker.pos += vec2(-60.0, 0.0);
    assert_eq!(port::hud::hint(&world), "Customs wants a box looked at.");
    let events = play(&mut world, port::seconds(60.0), |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::BoxCollected { .. })), 0);
    assert!(!world.terminal.idle(), "the day waits for customs");
    // Pressing far from it does nothing.
    let events = play(&mut world, port::seconds(3.0), |_| A);
    assert_eq!(count(&events, |e| matches!(e, Event::CustomsCleared { .. })), 0);
}

#[test]
fn you_alone_bring_a_panamax_in_and_clear_its_flagged_boxes() {
    let mut world = at("basin");
    let limit = Day::length(&world.tuning) + port::seconds(300.0);
    let mut flags = 0;
    let events = play_until(
        &mut world,
        limit,
        |w| {
            if let Some(f) = w.terminal.feeders.first() {
                flags = flags.max(f.bays.iter().flatten().filter(|b| *b & FLAGGED != 0).count());
            }
            autopilot::next_input(w)
        },
        |w| matches!(w.day.stage, Stage::Summary { .. }),
    );
    let cleared = count(&events, |e| matches!(e, Event::CustomsCleared { .. }));
    assert!(flags > 0, "this Panamax has flagged boxes");
    assert!(cleared >= flags, "{cleared} cleared of {flags}");
    assert!(world.terminal.boxes.iter().all(|b| !b.held()));
    assert_eq!(world.day.stats.damaged, 0);
}

#[test]
fn a_full_crew_with_an_inspector_clears_every_flagged_box() {
    for seed in 1..=2 {
        let tuning = Tuning { start: "deep_crew".to_string(), ..Tuning::default() };
        let mut world = World::new(seed, tuning);
        assert!(world.hires.iter().any(|h| h.hand.job == Job::Customs));
        let limit = Day::length(&world.tuning) + port::seconds(300.0);
        let events = play_until(&mut world, limit, |_| Input::NONE, |w| matches!(w.day.stage, Stage::Summary { .. }));
        assert!(count(&events, |e| matches!(e, Event::CustomsCleared { .. })) > 0, "seed {seed}");
        assert!(world.terminal.boxes.iter().all(|b| !b.held()), "seed {seed}");
        // The summary fits eleven jobs above its buttons.
        let mut list = DrawList::new();
        world.draw(&mut list);
        let top = port::board::SUMMARY_BOARD.y;
        for c in list.tagged("hud") {
            if let Op::Text { pos, text, .. } = &c.op {
                assert!(pos.y + 8.0 <= top + 0.01 || pos.y >= top, "{text:?} at {pos:?} runs into the buttons");
            }
        }
    }
}
