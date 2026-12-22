//! The railhead (M12): building it after the gate, boxes marked for rail,
//! trains calling at each berth's siding, the reach stacker loading wagons,
//! the pay as a train leaves, and whole days with both berths sending boxes
//! by road and by rail.

mod common;

use common::{A, at, play, play_until};
use engine::prelude::*;
use port::autopilot;
use port::gate::{self, TrainPhase};
use port::layout::gate::{RAIL_BOTTOM, TRAIN_STOP, WAGONS};
use port::layout::SCREEN_H;
use port::mastery::Job;
use port::port::{Build, Project};
use port::terminal::Spot;
use port::{Event, Tuning, World};

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

#[test]
fn the_railhead_comes_after_the_gate() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.ledger.money = 50_000;
    let mut events = Vec::new();
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    port.quay = Build::Done;
    port.dredge = Build::Done;
    port.berth = Build::Done;
    assert!(!port.buy(Project::Rail, money, &tuning, &mut events), "the gate comes first");
    port.gate = Build::Done;
    assert!(port.buy(Project::Rail, money, &tuning, &mut events));
    assert_eq!(*money, 50_000 - tuning.build.rail_cost);
    for _ in 0..tuning.build.rail_days {
        port.morning(&mut events);
    }
    assert!(world.port.rail());
    let world = World::load(1, tuning, &Save::of(&world.kept())).unwrap();
    assert!(world.terminal.rail, "the sidings are in use the next morning");
}

#[test]
fn you_set_a_rail_box_on_a_wagon_and_the_train_pays_as_it_leaves() {
    let mut world = at("rail");
    let money = world.ledger.money;
    let events = play(&mut world, 1, |_| A);
    assert!(events.iter().any(|e| matches!(e, Event::WagonLoaded { .. })), "{events:?}");
    assert!(world.terminal.on_stacker(0).is_none());
    let train = world.terminal.train.as_ref().unwrap();
    assert_eq!(train.wagons.iter().flatten().count(), 3);
    assert_eq!(world.mastery.done[Job::Stacker.index()], 1);
    // Its time up, it leaves with three and pays for them.
    let events = play_until(&mut world, port::seconds(60.0), |_| Input::NONE, |w| {
        w.terminal.train.as_ref().is_some_and(|t| t.phase == TrainPhase::Leaving)
    });
    let paid = 3 * world.tuning.rail.fee;
    assert!(events.iter().any(|e| matches!(e, Event::TrainLeft { boxes: 3, paid: p, .. } if *p == paid)));
    assert_eq!(world.ledger.money - money, paid);
    assert_eq!(world.day.stats.railed, 3);
    // And runs off east, the siding clear for the next.
    play_until(&mut world, port::seconds(30.0), |_| Input::NONE, |w| w.terminal.train.is_none());
    assert!(world.terminal.train.is_none());
    assert!(world.terminal.next_train > world.day.clock);
}

#[test]
fn a_rail_box_will_not_go_on_a_truck_nor_a_road_box_on_a_wagon() {
    let mut world = at("rail");
    // The box on the arms goes by rail: over a waiting truck, it stays.
    let truck = world.terminal.trucks[0].parked_at();
    world.terminal.stackers[0].pos = truck - (world.terminal.stackers[0].load_at() - world.terminal.stackers[0].pos);
    let events = play(&mut world, 1, |_| A);
    assert!(events.iter().any(|e| matches!(e, Event::WrongWay { .. })));
    assert!(world.terminal.on_stacker(0).is_some());
    assert!(world.terminal.trucks[0].cargo.is_none());
    // A road box by the train stays on the arms too.
    let k = world.terminal.on_stacker(0).unwrap();
    world.terminal.boxes[k].rail = false;
    world.terminal.stackers[0].pos = port::layout::at(846.0, 258.0);
    play(&mut world, 1, |_| Input::NONE);
    let events = play(&mut world, 1, |_| A);
    assert!(events.iter().any(|e| matches!(e, Event::WrongWay { .. })));
    assert_eq!(world.terminal.train.as_ref().unwrap().wagons.iter().flatten().count(), 2);
}

#[test]
fn trucks_come_only_for_road_boxes() {
    let mut world = at("gate");
    for b in &mut world.terminal.boxes {
        b.rail = true;
    }
    world.terminal.trucks.clear();
    assert_eq!(gate::loadable(&world.terminal), 0);
    assert_eq!(gate::for_rail(&world.terminal), 6);
    play(&mut world, port::seconds(20.0), |_| Input::NONE);
    assert!(world.terminal.trucks.is_empty(), "no truck for rail boxes");
}

#[test]
fn a_train_runs_in_to_its_mark_and_stands_with_empty_wagons() {
    let mut world = at("rail");
    world.terminal.train = None;
    world.terminal.next_train = world.day.clock + 1;
    let events = play_until(&mut world, port::seconds(40.0), |_| Input::NONE, |w| {
        w.terminal.train.as_ref().is_some_and(|t| t.phase == TrainPhase::Standing)
    });
    assert_eq!(count(&events, |e| matches!(e, Event::TrainArriving { .. })), 1);
    let train = world.terminal.train.as_ref().unwrap();
    assert_eq!(train.x, TRAIN_STOP);
    assert_eq!(train.wagons.len(), WAGONS);
    assert!(gate::train_room(&world.terminal));
}

#[test]
fn the_view_goes_down_to_the_sidings_and_draws_the_train() {
    let world = at("rail");
    assert_eq!(world.camera_y(), RAIL_BOTTOM - SCREEN_H, "the stacker is down by the tracks");
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("train").count(), 1);
    assert_eq!(list.tagged("wagon").count(), WAGONS);
    assert_eq!(list.tagged("siding").count(), 2, "one siding till the east berth opens");
    assert!(list.tagged("rail_tag").count() >= 3, "rail boxes carry their tag");
    let world = at("gate");
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("siding").count(), 0);
}

#[test]
fn a_hand_puts_a_rail_box_back_when_no_train_is_in() {
    let mut world = at("rail");
    world.terminal.train = None;
    world.terminal.next_train = world.day.clock + port::seconds(500.0);
    world.terminal.stackers[0].pos = vec2(800.0, 200.0);
    let events = play_until(&mut world, port::seconds(30.0), autopilot::next_input, |w| {
        w.terminal.on_stacker(0).is_none()
    });
    assert!(events.iter().any(|e| matches!(e, Event::BoxStacked { .. })), "set back in its row");
    assert!(world.terminal.boxes.iter().filter(|b| b.rail).all(|b| matches!(b.spot, Spot::Yard { .. })));
}

#[test]
fn a_day_with_the_railhead_and_every_hand_sends_boxes_by_road_and_rail_and_saves() {
    let mut world = at("rail_crew");
    let mut events = Vec::new();
    for _ in 0..port::seconds(700.0) {
        if !world.day.working() {
            break;
        }
        events.extend(play(&mut world, 1, autopilot::next_input));
    }
    assert!(!world.day.working(), "the day ends");
    let wagons = count(&events, |e| matches!(e, Event::WagonLoaded { .. }));
    let trucked = count(&events, |e| matches!(e, Event::TruckLoaded { .. }));
    assert!(wagons >= 6, "trains took boxes: {wagons}");
    assert!(trucked >= 6, "trucks took boxes: {trucked}");
    assert_eq!(world.day.stats.railed as usize, wagons);
    assert_eq!(world.day.stats.lost, 0);
    assert!(count(&events, |e| matches!(e, Event::TrainLeft { .. })) >= 2);
    let save = world.save().unwrap();
    let loaded = World::load(3, Tuning::default(), &save).unwrap();
    assert!(loaded.terminal.rail && loaded.east.rail);
    assert!(loaded.terminal.train.is_none(), "a fresh morning");
    assert_eq!(loaded.east.track, 1);
}
