//! The container berth (M6): building it, feeders, the quay crane and its
//! swing, the yard tractor and the rows, and whole days with them.

mod common;

use common::{A, B, at, play, play_until, press};
use engine::prelude::*;
use port::autopilot;
use port::day::{Day, Stage};
use port::layout::terminal::{BAY_Y, LANE_Y, slot};
use port::mastery::Job;
use port::port::{Build, Project};
use port::terminal::{Boxed, Spot};
use port::worker::Hands;
use port::{Event, Place, Tuning, World};

const RIGHT: Input = Input { right: true, ..Input::NONE };

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

/// Plays a day to its summary, checking every step, with `choose`.
fn whole_day(world: &mut World, choose: impl FnMut(&World) -> Input) -> Vec<Event> {
    let limit = Day::length(&world.tuning) + port::seconds(300.0);
    play_until(world, limit, choose, |w| matches!(w.day.stage, Stage::Summary { .. }))
}

#[test]
fn the_berth_comes_after_the_quay_and_feeders_once_it_is_dredged() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.ledger.money = 50_000;
    let mut events = Vec::new();
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    assert!(!port.buy(Project::Berth, money, &tuning, &mut events), "the quay comes first");
    assert!(!port.buy(Project::Deep, money, &tuning, &mut events), "the berth comes first");
    port.quay = Build::Done;
    port.dredge = Build::Done;
    assert!(port.buy(Project::Berth, money, &tuning, &mut events));
    assert!(port.buy(Project::Deep, money, &tuning, &mut events));
    assert_eq!(*money, 50_000 - tuning.build.berth_cost - tuning.build.deep_cost);
    assert_eq!(port.jobs().len(), 5);

    for _ in 0..tuning.build.berth_days.max(tuning.build.deep_days) {
        port.morning(&mut events);
    }
    assert!(world.port.terminal_open() && world.port.feeders());
    assert_eq!(world.port.jobs(), &Job::TERMINAL);
    let world = World::load(1, tuning.clone(), &Save::of(&world.kept())).unwrap();
    assert_eq!(world.walk(), port::layout::TERMINAL_WALK);
    assert_eq!(world.terminal.due.len(), tuning.feeder.per_day as usize);
}

#[test]
fn an_older_save_loads_with_no_berth_and_its_jobs_unmastered() {
    #[derive(serde::Serialize)]
    struct OldMastery {
        done: [u32; 5],
    }
    #[derive(serde::Serialize)]
    struct OldKept {
        day: u32,
        money: i64,
        mastery: OldMastery,
    }
    let old = Save::of(&OldKept { day: 9, money: 4000, mastery: OldMastery { done: [40, 30, 20, 10, 5] } });
    let loaded = World::load(1, Tuning::default(), &old).unwrap();
    assert_eq!(loaded.mastery.done, [40, 30, 20, 10, 5, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(loaded.port.berth, Build::Not);
    assert!(loaded.terminal.due.is_empty());
}

#[test]
fn a_push_leaves_the_box_behind_and_the_swing_dies_away() {
    let mut world = at("feeder");
    play(&mut world, 30, |_| RIGHT);
    let c = &world.terminal.crane;
    assert!(c.vx > 0.0);
    assert!(c.swing.x < -1.0, "the spreader lags behind the push: {:?}", c.swing);
    // Let go: it swings on, then settles under the trolley.
    play(&mut world, 60 * 10, |_| Input::NONE);
    assert!(world.terminal.crane.swing.length() < 1.0, "{:?}", world.terminal.crane.swing);
}

#[test]
fn the_spreader_picks_only_when_still_and_over_a_bay() {
    let mut world = at("feeder");
    let tuning = world.tuning.clone();
    // Over the lane: nothing to pick.
    let events = press(&mut world, A);
    assert!(!events.iter().any(|e| matches!(e, Event::BoxPicked { .. })));
    // Over the first bay, swinging: refused.
    let x = world.terminal.alongside().unwrap().bay_x(0);
    world.terminal.crane.x = x;
    world.terminal.crane.trolley = BAY_Y;
    world.terminal.crane.swing = vec2(0.0, tuning.crane.swing_ok + 1.0);
    world.terminal.crane.sv = Vec2::ZERO;
    press(&mut world, Input::NONE);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::Swinging { at: Place::NONE }));
    assert!(world.terminal.on_spreader().is_none());
    // Still: picked, the bay's top box.
    world.terminal.crane.swing = Vec2::ZERO;
    world.terminal.crane.sv = Vec2::ZERO;
    press(&mut world, Input::NONE);
    let before = world.terminal.alongside().unwrap().left();
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::BoxPicked { .. })));
    assert_eq!(world.terminal.alongside().unwrap().left(), before - 1);
    assert!(world.terminal.on_spreader().is_some());
    // The hoist holds the crane still for a moment.
    let x = world.terminal.crane.x;
    play(&mut world, 10, |_| RIGHT);
    assert_eq!(world.terminal.crane.x, x);
}

#[test]
fn a_steady_box_goes_on_the_waiting_tractor_and_earns_crane_mastery() {
    let mut world = at("crane_load");
    world.terminal.crane.swing = Vec2::ZERO;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::BoxSet { on_trailer: true, damaged: false, .. })));
    assert!(world.terminal.on_trailer().is_some());
    assert_eq!(world.mastery.done[Job::Crane.index()], 1);
}

#[test]
fn a_box_set_down_swinging_is_damaged_and_pays_less() {
    let mut world = at("crane_load");
    let tuning = world.tuning.clone();
    world.terminal.crane.swing = vec2(tuning.crane.swing_ok + 1.0, 0.0);
    world.terminal.crane.sv = Vec2::ZERO;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::BoxSet { damaged: true, .. })));
    assert_eq!(world.mastery.done[Job::Crane.index()], 0);
    assert_eq!(world.day.stats.damaged, 1);

    // Climb down, get on the tractor, and set the box in its row.
    play_until(&mut world, 120, |w| if w.terminal.crane.hoist > 0 || w.prev_input.b { Input::NONE } else { B }, |w| {
        w.worker.hands == Hands::Empty
    });
    world.worker.pos = world.terminal.tractor.pos + vec2(0.0, -4.0);
    press(&mut world, Input::NONE);
    press(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Tractor);
    let row = world.terminal.boxes[world.terminal.on_trailer().unwrap()].row;
    world.terminal.tractor.pos = slot(row, 4);
    let money = world.ledger.money;
    press(&mut world, Input::NONE);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::BoxStacked { .. })));
    assert_eq!(world.ledger.money - money, tuning.feeder.box_price - tuning.crane.damage_cost);
    assert_eq!(world.mastery.done[Job::Tractor.index()], 0, "a damaged box earns no mastery");
}

#[test]
fn the_tractor_sets_a_box_only_in_its_row_and_a_truck_takes_it() {
    let mut world = at("berth");
    let tuning = world.tuning.clone();
    let id = world.ids.next_id();
    world.terminal.boxes.push(Boxed::new(id, Spot::Trailer, 1));
    world.worker.hands = Hands::Tractor;
    world.terminal.tractor.pos = slot(0, 3);
    world.worker.pos = world.terminal.tractor.pos;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::WrongRow { row: 1, at: Place::NONE }));
    assert!(world.terminal.on_trailer().is_some());

    world.terminal.tractor.pos = slot(1, 3);
    press(&mut world, Input::NONE);
    let money = world.ledger.money;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::BoxStacked { container: id, row: 1, slot: 3, at: Place::NONE }));
    assert_eq!(world.ledger.money - money, tuning.feeder.box_price);
    assert_eq!(world.day.stats.boxes, 1);
    assert_eq!(world.mastery.done[Job::Tractor.index()], 1);
    assert!(world.terminal.slot_taken(1, 3));
    let events = play(&mut world, port::seconds(tuning.tractor.truck_seconds) + 2, |_| Input::NONE);
    assert!(events.contains(&Event::BoxCollected { container: id }));
    assert!(!world.terminal.slot_taken(1, 3));
}

#[test]
fn the_tractor_loads_a_box_off_the_ground_only_when_slow() {
    let mut world = at("berth");
    let id = world.ids.next_id();
    world.terminal.boxes.push(Boxed::new(id, Spot::Ground { spot: 2 }, 0));
    world.worker.hands = Hands::Tractor;
    let ground = vec2(port::layout::terminal::GROUND[2], LANE_Y);
    world.terminal.tractor.pos = ground;
    world.terminal.tractor.vel = vec2(40.0, 0.0);
    world.worker.pos = world.terminal.tractor.pos;
    let events = press(&mut world, A);
    assert!(!events.iter().any(|e| e.unplaced() == Event::BoxLoaded { container: id, at: Place::NONE }));
    world.terminal.tractor.pos = ground;
    world.terminal.tractor.vel = Vec2::ZERO;
    press(&mut world, Input::NONE);
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| e.unplaced() == Event::BoxLoaded { container: id, at: Place::NONE }));
    assert_eq!(world.terminal.on_trailer(), Some(0));
}

/// Kept as out/berth.script for
/// `cargo sim run --set start=berth --input "$(cat out/berth.script)" --sheet every:600`.
#[test]
fn you_alone_can_unload_a_feeder() {
    let mut world = at("berth");
    let money = world.ledger.money;
    let mut inputs = Vec::new();
    let events = whole_day(&mut world, |w| {
        let i = autopilot::next_input(w);
        inputs.push(i);
        i
    });
    common::keep_script("berth.script", &common::script_of(&inputs));
    let picked = count(&events, |e| matches!(e, Event::BoxPicked { .. }));
    let s = &world.day.stats;
    assert!(picked >= 6, "{picked} boxes picked");
    assert_eq!(s.boxes as usize, picked, "every box picked reached its row");
    assert_eq!(s.damaged, 0);
    assert_eq!(count(&events, |e| matches!(e, Event::WrongRow { .. })), 0);
    let fee = world.tuning.feeder.fee;
    assert!(events.iter().any(|e| matches!(e, Event::FeederLeaving { paid, .. } if *paid == fee)), "paid in full");
    assert!(world.mastery.done[Job::Crane.index()] > 0);
    assert!(world.mastery.done[Job::Tractor.index()] > 0);
    assert_eq!(world.ledger.money - money, s.earned);
    assert_eq!(s.earned, fee + i64::from(s.boxes) * world.tuning.feeder.box_price);
    assert_eq!(s.log.iter().filter(|l| l.feeder).count(), 1);
}

#[test]
fn a_full_crew_works_the_whole_port_through_a_day() {
    for seed in 1..=2 {
        let tuning = Tuning { start: "berth_crew".to_string(), ..Tuning::default() };
        let mut world = World::new(seed, tuning);
        let money = world.ledger.money;
        let coasters = world.quay.due.len() as u32;
        // You stand still by the shed; the hands do it all.
        let events = whole_day(&mut world, |_| Input::NONE);
        let s = &world.day.stats;
        let picked = count(&events, |e| matches!(e, Event::BoxPicked { .. })) as u32;
        assert!(picked >= 6, "seed {seed}: {picked} boxes picked");
        assert_eq!(s.boxes, picked, "seed {seed}: every box reached its row");
        assert_eq!(s.coasters, coasters, "seed {seed}");
        assert_eq!(s.lost, 0, "seed {seed}");
        assert_eq!(s.damaged, 0, "seed {seed}");
        let fee = world.tuning.feeder.fee;
        assert!(events.iter().any(|e| matches!(e, Event::FeederLeaving { paid, .. } if *paid == fee)), "seed {seed}");
        assert_eq!(world.ledger.money - money, s.earned - s.wages, "seed {seed}");
        common::check_saves(&world, &events);
    }
}

#[test]
fn the_board_lists_the_feeder_and_the_summary_fits_seven_jobs() {
    let world = at("feeder");
    let rows = port::board::rows(&world, port::board::Tab::Ships);
    assert!(rows.iter().any(|r| r.cells.iter().any(|(_, text, _)| text == "Feeder")));

    let mut world = at("berth_crew");
    world.day.stage = Stage::Summary { since: 0 };
    let mut list = DrawList::new();
    world.draw(&mut list);
    // No text of the summary runs into its buttons.
    let top = port::board::SUMMARY_BOARD.y;
    let mut texts = 0;
    for c in list.tagged("hud") {
        if let Op::Text { pos, text, .. } = &c.op {
            texts += 1;
            assert!(pos.y + 8.0 <= top + 0.01 || pos.y >= top, "{text:?} at {pos:?} runs into the buttons");
        }
    }
    assert!(texts > 10);
}
