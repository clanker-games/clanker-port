//! Rail freight haulage deals (M24): once the railhead is built a rail
//! freight firm offers one each morning on the Ships tab. Taken, it covers
//! the next days: put enough boxes on the trains each day and its bonus is
//! paid at the end of the last; a day with too few breaks it for a forfeit.

mod common;

use common::{A, at, play, press};
use engine::prelude::*;
use port::board::{self, Act, Tab};
use port::contracts::{self, Haul, Haulage, Settled};
use port::day::{Day, Stage};
use port::{Event, Tuning, World};

#[test]
fn a_deal_is_offered_taken_from_tomorrow_and_kept_or_lost() {
    let tuning = Tuning::default();
    let t = &tuning.freight;
    let mut h = Haulage::default();
    h.morning(20, &tuning);
    let offer = h.offer.clone().expect("an offer");
    assert_eq!(offer, contracts::freight_offer(20, &tuning), "the same offer for the same day");
    assert!((t.min_days..=t.max_days).contains(&offer.days));
    assert!((t.min_boxes..=t.max_boxes).contains(&offer.boxes));
    assert_eq!(offer.bonus, t.per_box_day * i64::from(offer.boxes * offer.days));
    assert!(h.take(20));
    assert!(h.offer.is_none() && !h.take(20));
    let run = h.running.clone().unwrap();
    assert_eq!((run.from, run.to), (21, 20 + offer.days));
    // Today is not covered: nothing railed today changes nothing.
    assert_eq!(h.evening(20, 0), None);
    // No new offer while one runs.
    h.morning(21, &tuning);
    assert!(h.offer.is_none());
    // Enough each day; paid only at the end of the last.
    for day in 21..run.to {
        assert_eq!(h.evening(day, offer.boxes), None);
    }
    assert_eq!(h.evening(run.to, offer.boxes + 3), Some(Haul::Kept(offer.bonus)));
    assert_eq!(h.settled, Some(Settled::Kept { line: offer.firm, bonus: offer.bonus }));
    assert!(h.running.is_none());

    // A day short breaks it.
    let mut short = Haulage::default();
    short.morning(30, &tuning);
    short.take(30);
    let boxes = short.running.as_ref().unwrap().boxes;
    assert_eq!(short.evening(31, boxes - 1), Some(Haul::Lost(t.forfeit)));
    assert!(matches!(short.settled, Some(Settled::Lost { .. })));
    assert_eq!(short.evening(32, 99), None);
    short.morning(32, &tuning);
    assert!(short.offer.is_some() && short.settled.is_none());
}

#[test]
fn the_ships_tab_offers_the_deal_and_z_takes_it() {
    let mut world = at("freight");
    let day = world.day.number;
    let rows = board::rows(&world, Tab::Ships);
    let k = rows.iter().position(|r| r.act == Some(Act::TakeFreight)).expect("the offer's row");
    assert_eq!(rows[k].label, "Take");
    assert_eq!(rows[k].cells[0].1, "Rail");
    assert!(rows[k].detail.len() <= 38, "{}", rows[k].detail);
    world.board.as_mut().unwrap().pick = k;
    let events = press(&mut world, A);
    assert!(events.contains(&Event::FreightTaken), "{events:?}");
    let run = world.port.haulage.running.clone().expect("taken");
    assert_eq!(run.from, day + 1);
    assert!(world.toast.as_ref().is_some_and(|t| t.text.contains("by rail")));
    let rows = board::rows(&world, Tab::Ships);
    assert_eq!(rows[k].act, None);
    assert_eq!(rows[k].cells[2].1, "Tomorrow");
    for row in &rows {
        assert!(row.detail.len() <= 38, "{}", row.detail);
    }
    assert!(world.kept().port.haulage.running.is_some(), "kept in a save");
}

/// The railhead, with a deal covering today taken yesterday, no train in,
/// and the end of overtime two frames off.
fn last_frames(railed: u32) -> World {
    let mut world = at("freight");
    let day = world.day.number;
    world.port.haulage.take(day - 1);
    world.board = None;
    world.terminal.train = None;
    world.day.stats.railed = railed;
    world.day.clock = Day::length(&world.tuning) + world.overtime() - 2;
    world
}

#[test]
fn enough_boxes_by_rail_on_its_last_day_pay_the_bonus() {
    let mut world = last_frames(9);
    let run = world.port.haulage.running.clone().unwrap();
    world.port.haulage.running.as_mut().unwrap().to = world.day.number;
    let money = world.ledger.money;
    let events = play(&mut world, 10, |_| Input::NONE);
    assert!(matches!(world.day.stage, Stage::Summary { .. }), "{events:?}");
    assert!(events.contains(&Event::FreightKept { bonus: run.bonus }), "{events:?}");
    assert!(world.ledger.money >= money + run.bonus - port::crew::wages(&world.hires));
    let rows = board::rows(&world, Tab::Ships);
    assert!(rows.iter().any(|r| r.cells[2].1 == format!("Kept +${}", run.bonus)));
}

#[test]
fn a_day_with_too_few_boxes_by_rail_breaks_it() {
    let mut world = last_frames(0);
    let money = world.ledger.money;
    let events = play(&mut world, 10, |_| Input::NONE);
    let forfeit = world.tuning.freight.forfeit;
    assert!(events.contains(&Event::FreightLost { forfeit }), "{events:?}");
    assert!(world.ledger.money <= money - forfeit);
    assert!(world.port.haulage.running.is_none());
}

#[test]
fn no_deal_is_offered_before_the_railhead() {
    let world = at("gate");
    assert!(!world.port.rail());
    assert!(world.port.haulage.offer.is_none());
    let early = World::new(1, Tuning::default());
    assert!(board::rows(&early, Tab::Ships).iter().all(|r| r.act != Some(Act::TakeFreight)));
}
