//! Yard fires (M34): from a few days in, on some days a box in the yard
//! catches fire. The extinguisher in the red cabinet puts it out; left
//! alone, the box burns away and the line charges for it.

mod common;

use common::{A, B, at, play, play_until, press, walk_to};
use engine::prelude::*;
use port::day::{Day, Stage};
use port::fire::{self, CABINET};
use port::mastery::Job;
use port::worker::Hands;
use port::{Event, Place, Tuning, World, seconds};

fn burning(world: &World) -> Vec2 {
    fire::burning_at(&world.terminal).expect("a box on fire")
}

#[test]
fn fires_start_from_day_six_on_about_a_quarter_of_days_mid_shift() {
    let tuning = Tuning::default();
    let length = Day::length(&tuning);
    for day in 0..tuning.fire.from_day {
        assert_eq!(fire::starts_at(day, false, length, &tuning), None);
        assert_eq!(fire::starts_at(day, true, length, &tuning), None);
    }
    let mut days = 0;
    for day in tuning.fire.from_day..tuning.fire.from_day + 400 {
        if let Some(at) = fire::starts_at(day, false, length, &tuning) {
            days += 1;
            assert!((length / 4..=length * 2 / 3).contains(&at), "{at} of {length}");
        }
    }
    assert!((60..140).contains(&days), "{days} of 400");
}

#[test]
fn the_extinguisher_comes_from_the_cabinet_and_goes_back_with_x() {
    let mut world = at("yard_fire");
    assert!(world.port.jobs().contains(&Job::Fire));
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::ExtinguisherTaken { at: Place::NONE }));
    assert_eq!(world.worker.hands, Hands::Extinguisher);
    let events = press(&mut world, B);
    assert!(events.iter().any(|e| e.unplaced() == Event::ExtinguisherBack { at: Place::NONE }));
    assert_eq!(world.worker.hands, Hands::Empty);
}

#[test]
fn spraying_the_burning_box_puts_it_out_and_teaches_the_job() {
    let mut world = at("yard_fire");
    press(&mut world, A);
    let box_at = burning(&world);
    walk_to(&mut world, box_at + vec2(0.0, 14.0));
    let boxes = world.terminal.boxes.len();
    let money = world.ledger.money;
    let events = play_until(&mut world, seconds(10.0), |_| A, |w| w.terminal.fire.is_none());
    assert!(events.contains(&Event::FireOut { east: false, clean: true }), "{events:?}");
    assert_eq!(world.terminal.boxes.len(), boxes, "the box is saved");
    assert!(world.terminal.boxes.iter().all(|b| !b.burning));
    assert_eq!(world.ledger.money, money);
    assert_eq!(world.mastery.done[Job::Fire.index()], 1);
    assert_eq!(world.day.stats.fires, 1);
}

#[test]
fn spraying_from_too_far_does_nothing() {
    let mut world = at("yard_fire");
    press(&mut world, A);
    play(&mut world, seconds(4.0), |_| A);
    let fire = world.terminal.fire.expect("still burning");
    assert_eq!(fire.doused, 0);
}

#[test]
fn a_fire_left_alone_loses_the_box_and_the_line_charges_for_it() {
    let mut world = at("yard_fire");
    let id = world.terminal.fire.unwrap().id;
    let money = world.ledger.money;
    let events = play_until(&mut world, seconds(60.0), |_| Input::NONE, |w| w.terminal.fire.is_none());
    let cost = world.tuning.fire.loss;
    assert!(events.contains(&Event::BoxBurnt { east: false, cost }), "{events:?}");
    assert!(world.terminal.boxes.iter().all(|b| b.id != id));
    assert_eq!(money - world.ledger.money, cost);
    assert_eq!(world.day.stats.burnt, 1);
}

#[test]
fn no_truck_or_train_takes_a_burning_box() {
    let mut world = at("yard_fire");
    let id = world.terminal.fire.unwrap().id;
    for b in world.terminal.boxes.iter_mut() {
        if let port::terminal::Spot::Yard { row, slot, .. } = b.spot {
            b.spot = port::terminal::Spot::Yard { row, slot, left: 1 };
        }
    }
    play(&mut world, seconds(2.0), |_| Input::NONE);
    assert!(world.terminal.boxes.iter().any(|b| b.id == id), "still in the yard");
    assert_eq!(port::gate::loadable(&world.terminal), world.terminal.boxes.iter().filter(|b| !b.burning && !b.rail).count());
}

#[test]
fn only_one_fire_a_day_and_none_without_a_box_in_the_yard() {
    let mut world = at("yard_fire");
    let mut events = Vec::new();
    let tuning = world.tuning.clone();
    let mut ledger = world.ledger.clone();
    let mut stats = world.day.stats.clone();
    world.terminal.fire = None;
    fire::burn(&mut world.terminal, Some(0), 100, false, &mut ledger, &mut stats, &tuning, &mut events);
    assert!(world.terminal.fire.is_none(), "burned once today already");
    world.terminal.burned_today = false;
    world.terminal.boxes.clear();
    fire::burn(&mut world.terminal, Some(0), 100, false, &mut ledger, &mut stats, &tuning, &mut events);
    assert!(world.terminal.fire.is_none() && events.is_empty());
}

#[test]
fn the_autopilot_fetches_the_extinguisher_and_puts_the_fire_out() {
    let mut world = at("yard_fire");
    let events = play_until(
        &mut world,
        seconds(40.0),
        |w| port::autopilot::drive(w, &w.worker, false, &[Job::Fire], CABINET, port::autopilot::Berths::Both),
        |w| w.terminal.fire.is_none() && w.worker.hands == Hands::Empty,
    );
    assert!(events.iter().any(|e| matches!(e, Event::FireOut { east: false, .. })), "{events:?}");
    assert_eq!(world.worker.hands, Hands::Empty, "put back");
}

#[test]
fn a_hired_fire_warden_puts_out_the_days_fire() {
    let mut world = at("fire_crew");
    assert!(world.day.number >= world.tuning.fire.from_day);
    assert!(world.hires.iter().any(|h| h.hand.job == Job::Fire));
    let (mut started, mut out) = (false, false);
    for _ in 0..Day::length(&world.tuning) + 60 * 120 {
        for event in play(&mut world, 1, |_| Input::NONE) {
            started |= event == Event::FireStarted { east: false };
            out |= matches!(event, Event::FireOut { east: false, .. });
        }
        if matches!(world.day.stage, Stage::Summary { .. }) {
            break;
        }
    }
    assert!(started && out, "started {started}, out {out}");
    assert_eq!(world.day.stats.burnt, 0);
    let ships = world.day.stats.log.iter().filter(|l| l.feeder);
    assert!(ships.clone().count() > 0 && ships.clone().all(|l| l.paid.is_some()), "every feeder worked and paid");
}

#[test]
fn the_cabinet_stands_clear_of_row_a_and_shows_empty_while_the_extinguisher_is_out() {
    use port::layout::terminal::{SLOT_PITCH, SLOT_X0};
    // Its sprite is 9 wide on its post, outlined; row A's sign starts here.
    let sign = SLOT_X0 - SLOT_PITCH;
    assert!(port::fire::CABINET.x + 6.0 < sign, "clear of the row's sign");
    let mut world = common::at("yard_fire");
    let shown = |w: &port::World, id: u32| {
        let mut d = DrawList::new();
        w.draw(&mut d);
        d.tagged("cabinet").filter(|c| c.tag.is_some_and(|t| t.id == id)).count()
    };
    assert!(shown(&world, 0) > 0, "full");
    common::press(&mut world, Input { a: true, ..Input::NONE });
    assert_eq!(world.worker.hands, port::worker::Hands::Extinguisher);
    assert!(shown(&world, 1) > 0, "empty while it is out");
}
