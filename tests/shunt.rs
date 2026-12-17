//! The shunting yard (M41): building it after the railhead, rakes left on
//! the lead instead of trains running in, the yard engine and the points,
//! wagons let go rolling into their tracks, rough shunts, cuts set at the
//! mark as the berths' trains, the railway's crew, and days with a shunter.

mod common;

use common::{A, B, at, play, play_until, press};
use engine::prelude::*;
use port::autopilot;
use port::gate::TrainPhase;
use port::layout::SCREEN_H;
use port::layout::shunt::{ENGINE_HOME, ENGINE_PITCH, POINTS_X, YARD_BOTTOM, ZONE_E};
use port::mastery::Job;
use port::port::{Build, Project};
use port::shunt::{self, Kind, Road, Wagon};
use port::worker::Hands;
use port::{Event, Tuning, World};

const RIGHT: Input = Input { right: true, ..Input::NONE };
const LEFT: Input = Input { left: true, ..Input::NONE };
const UP: Input = Input { up: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

/// The yard with no rake in it, you on the engine on the lead at `x`.
fn empty_yard(x: f32) -> World {
    let mut world = at("shunt");
    world.yard.wagons.clear();
    world.yard.rakes.clear();
    world.yard.engine.x = x;
    world.worker.pos = world.yard.engine.pos();
    world
}

/// A wagon put down on `road` at `x`: on the engine's front if `hooked`.
fn put(world: &mut World, kind: Kind, road: Road, x: f32, hooked: bool) -> u32 {
    let id = world.ids.next_id();
    let v = if hooked { world.yard.engine.v } else { 0.0 };
    world.yard.wagons.push(Wagon { id, kind, berth: 0, rake: 0, x, v, road, hooked, rough: false, paid: false, judged: None });
    id
}

fn wagon(world: &World, id: u32) -> &Wagon {
    world.yard.wagons.iter().find(|w| w.id == id).expect("the wagon is in the yard")
}

/// With wagons on the engine at `v`, lets the front one go and brakes the
/// engine to a stop; then plays on until every wagon has come to rest.
fn let_go(world: &mut World, v: f32) -> Vec<Event> {
    world.yard.engine.v = v;
    for w in world.yard.wagons.iter_mut().filter(|w| w.hooked) {
        w.v = v;
    }
    let mut events = press(world, A);
    events.extend(play_until(world, port::seconds(10.0), |_| LEFT, |w| w.yard.engine.v <= 0.0));
    events.extend(play(world, 1, |_| Input::NONE));
    events.extend(play_until(world, port::seconds(90.0), |_| Input::NONE, |w| w.yard.wagons.iter().all(|w| w.v == 0.0)));
    events
}

#[test]
fn the_yard_comes_after_the_railhead_and_opens_the_shunter_job() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.ledger.money = 100_000;
    let mut events = Vec::new();
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    port.quay = Build::Done;
    port.dredge = Build::Done;
    port.berth = Build::Done;
    port.gate = Build::Done;
    assert!(!port.buy(Project::Shunt, money, &tuning, &mut events), "the railhead comes first");
    port.rail = Build::Done;
    assert!(!port.jobs().contains(&Job::Shunter));
    assert!(port.buy(Project::Shunt, money, &tuning, &mut events));
    assert_eq!(*money, 100_000 - tuning.build.shunt_cost);
    for _ in 0..tuning.build.shunt_days {
        port.morning(&mut events);
    }
    assert!(world.port.yard());
    assert!(world.port.jobs().contains(&Job::Shunter));
    let world = World::load(1, tuning, &Save::of(&world.kept())).unwrap();
    assert!(world.terminal.yard, "the yard is in use the next morning");
    assert!(world.yard.wagons.is_empty() && world.yard.engine.home());
}

#[test]
fn with_the_yard_no_train_runs_in_but_a_goods_train_leaves_a_rake() {
    let mut world = at("shunt");
    world.yard = shunt::Yard::default();
    world.worker.hands = Hands::Empty;
    world.worker.pos = port::layout::WORKER_START;
    world.terminal.next_train = world.day.clock + 1;
    let events = play(&mut world, port::seconds(40.0), |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::TrainArriving { .. })), 0, "no train runs in");
    assert!(world.terminal.train.is_none());
    assert_eq!(count(&events, |e| matches!(e, Event::RakeComing { berth: 0 })), 1);
    assert_eq!(count(&events, |e| matches!(e, Event::RakeDropped { berth: 0, .. })), 1, "{:?}", world.yard.goods);
    let flats = world.yard.wagons.iter().filter(|w| w.kind == Kind::Flat).count();
    assert_eq!(flats as u32, shunt::flats(&world.terminal, &world.tuning));
    assert!(world.yard.wagons.iter().all(|w| w.road == Road::Lead && w.v == 0.0 && !w.hooked));
    // The goods train runs back out, and no second rake comes while this
    // one's flats are in the yard.
    let events = play(&mut world, port::seconds(40.0), |_| Input::NONE);
    assert!(world.yard.goods.is_none());
    assert_eq!(count(&events, |e| matches!(e, Event::RakeComing { .. })), 0);
}

#[test]
fn a_rake_is_the_same_for_the_same_day_with_two_or_three_through_wagons() {
    let tuning = Tuning::default();
    let a = shunt::rake(5, 0, 1, 8, &tuning);
    assert_eq!(a, shunt::rake(5, 0, 1, 8, &tuning));
    assert_eq!(a.iter().filter(|k| **k == Kind::Flat).count(), 8);
    let mut differ = false;
    for day in 1..30 {
        let r = shunt::rake(day, 0, 0, 8, &tuning);
        let through = r.iter().filter(|k| **k != Kind::Flat).count();
        assert!((2..=3).contains(&through), "day {day}: {r:?}");
        differ |= r != a;
    }
    assert!(differ, "the order changes from day to day");
}

#[test]
fn with_long_trains_a_rake_brings_more_flats() {
    let mut world = at("shunt");
    let tuning = world.tuning.clone();
    assert_eq!(shunt::flats(&world.terminal, &tuning), 6 + tuning.shunt.spare);
    world.terminal.long_trains = true;
    assert_eq!(shunt::flats(&world.terminal, &tuning), tuning.upgrade.long_wagons as u32 + tuning.shunt.spare);
}

#[test]
fn the_engine_pulls_slower_with_wagons_on_and_couples_gently() {
    let mut alone = empty_yard(100.0);
    play(&mut alone, 60, |_| RIGHT);
    let v_alone = alone.yard.engine.v;
    assert!(v_alone > 20.0, "{v_alone}");
    let mut world = at("shunt");
    let wagons = world.yard.wagons.len();
    let gentle = |w: &World| if w.yard.engine.v < 8.0 { RIGHT } else { Input::NONE };
    let events = play_until(&mut world, port::seconds(10.0), gentle, |w| !w.yard.hooked().is_empty());
    assert_eq!(count(&events, |e| matches!(e, Event::Coupled { .. })), 1);
    assert_eq!(count(&events, |e| matches!(e, Event::RoughShunt { .. })), 0, "coupled gently");
    assert_eq!(world.yard.hooked().len(), wagons, "the whole rake, buffer to buffer");
    assert!(world.yard.rakes[0].touched);
    play_until(&mut world, port::seconds(5.0), |_| LEFT, |w| w.yard.engine.v <= 0.0);
    world.yard.engine.v = 0.0;
    play(&mut world, 60, |_| RIGHT);
    assert!(world.yard.engine.v < v_alone * 0.6, "{} against {v_alone}", world.yard.engine.v);
    // The wagons go with it, buffer to buffer.
    let first = world.yard.hooked()[0];
    assert!((world.yard.wagons[first].x - (world.yard.engine.x + ENGINE_PITCH)).abs() < 0.01);
}

#[test]
fn the_points_throw_with_up_and_down_and_not_with_a_wagon_over_them() {
    let mut world = empty_yard(200.0);
    assert_eq!(world.yard.points, Road::Box);
    let events = press(&mut world, DOWN);
    assert_eq!(world.yard.points, Road::Hold, "no east siding before the east berth");
    assert!(events.iter().any(|e| matches!(e, Event::PointsThrown { road: Road::Hold, .. })));
    // Held, the lever throws once.
    play(&mut world, 30, |_| DOWN);
    assert_eq!(world.yard.points, Road::Hold);
    press(&mut world, Input::NONE);
    press(&mut world, UP);
    assert_eq!(world.yard.points, Road::Box);
    press(&mut world, Input::NONE);
    put(&mut world, Kind::Van, Road::Box, POINTS_X + 10.0, false);
    assert!(world.yard.points_taken());
    press(&mut world, DOWN);
    assert_eq!(world.yard.points, Road::Box, "a wagon stands over them");
    let mut east = at("shunt_crew");
    east.hires.retain(|h| h.hand.job != Job::Shunter);
    east.worker.hands = Hands::Shunter;
    east.worker.pos = east.yard.engine.pos();
    press(&mut east, DOWN);
    assert_eq!(east.yard.points, Road::East, "the east siding lies between the two");
}

#[test]
fn a_wagon_let_go_rolls_into_the_set_track_and_buffers_up() {
    let mut world = empty_yard(500.0);
    world.yard.points = Road::Hold;
    let standing = put(&mut world, Kind::Tank, Road::Hold, 760.0, false);
    let id = put(&mut world, Kind::Van, Road::Lead, 500.0 + ENGINE_PITCH, true);
    let money = world.ledger.money;
    let events = let_go(&mut world, 16.0);
    assert!(events.iter().any(|e| matches!(e, Event::WagonLet { wagon, .. } if *wagon == id)));
    assert!(events.iter().any(|e| matches!(e, Event::Buffered { wagon, .. } if *wagon == id)));
    let w = wagon(&world, id);
    assert_eq!(w.road, Road::Hold);
    assert!((w.x - (wagon(&world, standing).x - 28.0)).abs() < 0.01, "buffer to buffer: {}", w.x);
    assert!(w.paid && !w.rough);
    assert!(events.iter().any(|e| matches!(e, Event::WagonSorted { wagon, right: true, .. } if *wagon == id)));
    assert_eq!(world.ledger.money - money, 2 * world.tuning.shunt.fee, "both stand on their right track");
    assert_eq!(world.mastery.done[Job::Shunter.index()], 2);
    assert_eq!(world.day.stats.sorted, 2);
}

#[test]
fn a_wagon_meeting_others_too_fast_is_a_rough_shunt_charged_once() {
    let mut world = empty_yard(500.0);
    world.yard.points = Road::Hold;
    put(&mut world, Kind::Tank, Road::Hold, 650.0, false);
    let id = put(&mut world, Kind::Van, Road::Lead, 500.0 + ENGINE_PITCH, true);
    let money = world.ledger.money;
    let events = let_go(&mut world, 32.0);
    assert_eq!(count(&events, |e| matches!(e, Event::RoughShunt { .. })), 1);
    let w = wagon(&world, id);
    assert!(w.rough && !w.paid, "not clean work");
    let t = &world.tuning.shunt;
    assert_eq!(world.ledger.money - money, t.fee - t.rough_cost, "only the tank standing is paid");
    assert_eq!(world.day.stats.rough, 1);
    assert_eq!(world.mastery.done[Job::Shunter.index()], 1);
}

#[test]
fn a_wagon_let_go_too_slowly_stops_on_the_points_and_is_pushed_on() {
    let mut world = empty_yard(500.0);
    let id = put(&mut world, Kind::Flat, Road::Lead, 500.0 + ENGINE_PITCH, true);
    let_go(&mut world, 7.0);
    assert!(world.yard.points_taken(), "it stands over the points: {}", wagon(&world, id).x);
    assert!(wagon(&world, id).judged.is_none());
    let events = play_until(&mut world, port::seconds(60.0), autopilot::next_input, |w| w.terminal.train.is_some());
    assert_eq!(count(&events, |e| matches!(e, Event::RoughShunt { .. })), 0);
    assert!(events.iter().any(|e| matches!(e, Event::CutSet { berth: 0, wagons: 1, crew: false, .. })), "pushed on, then up to the mark");
}

#[test]
fn a_van_in_a_siding_and_a_flat_on_hold_are_on_the_wrong_tracks() {
    let mut world = empty_yard(500.0);
    let van = put(&mut world, Kind::Van, Road::Lead, 500.0 + ENGINE_PITCH, true);
    let money = world.ledger.money;
    let events = let_go(&mut world, 14.0);
    assert!(events.iter().any(|e| matches!(e, Event::WagonSorted { wagon, right: false, .. } if *wagon == van)));
    assert_eq!(wagon(&world, van).road, Road::Box);
    world.yard.engine.x = 450.0;
    world.yard.points = Road::Hold;
    let flat = put(&mut world, Kind::Flat, Road::Lead, 450.0 + ENGINE_PITCH, true);
    let events = let_go(&mut world, 14.0);
    assert!(events.iter().any(|e| matches!(e, Event::WagonSorted { wagon, right: false, .. } if *wagon == flat)));
    assert!(wagon(&world, flat).x - 13.0 > ZONE_E);
    assert_eq!(world.ledger.money, money, "neither earns");
    assert_eq!(world.mastery.done[Job::Shunter.index()], 0);
}

#[test]
fn a_rake_sorted_and_its_flats_pushed_to_the_mark_are_the_berths_train() {
    let mut world = at("shunt");
    let flats = world.yard.wagons.iter().filter(|w| w.kind == Kind::Flat).count();
    let wagons = world.yard.wagons.len();
    let mut inputs = Vec::new();
    let record = |w: &World| {
        let input = autopilot::next_input(w);
        inputs.push(input);
        input
    };
    let events = play_until(&mut world, port::seconds(300.0), record, |w| w.terminal.train.is_some());
    common::keep_script("shunt.script", &common::script_of(&inputs));
    assert_eq!(count(&events, |e| matches!(e, Event::WagonSorted { right: true, .. })), wagons);
    assert_eq!(count(&events, |e| matches!(e, Event::RoughShunt { .. })), 0);
    assert!(events.iter().any(|e| matches!(e, Event::CutSet { berth: 0, crew: false, .. })));
    let train = world.terminal.train.as_ref().unwrap();
    assert!(train.cut && train.phase == TrainPhase::Standing);
    assert_eq!(train.wagons.len(), flats);
    assert!(train.kinds.iter().all(|k| *k == Kind::Flat));
    assert!(world.yard.wagons.iter().all(|w| w.road == Road::Hold), "vans and tanks wait on the hold track");
    assert_eq!(world.yard.wagons.len(), wagons - flats);
    // The engine is put away; then, on the stacker, you load the flats, and
    // the mainline's engine backs on and takes them away.
    play_until(&mut world, port::seconds(60.0), autopilot::next_input, |w| w.worker.hands == Hands::Empty);
    assert!(world.yard.engine.home(), "the engine put away");
    world.worker.pos = port::layout::gate::STACKER_HOME - vec2(12.0, 0.0);
    press(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Stacker);
    let events = play_until(&mut world, port::seconds(240.0), autopilot::next_input, |w| {
        w.terminal.train.as_ref().is_none_or(|t| t.phase == TrainPhase::Leaving)
    });
    assert!(events.iter().any(|e| matches!(e, Event::TrainLeft { boxes: 3, .. })), "the three rail boxes");
}

#[test]
fn the_railway_crew_take_a_rake_nobody_touched() {
    let mut world = at("shunt");
    world.worker.hands = Hands::Empty;
    world.worker.pos = port::layout::WORKER_START;
    let flats = world.yard.wagons.iter().filter(|w| w.kind == Kind::Flat).count() as u32;
    let money = world.ledger.money;
    let t = world.tuning.shunt.clone();
    let events = play(&mut world, port::seconds(t.crew_after - 1.0), |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::CrewSorting { .. })), 0);
    let events = play(&mut world, port::seconds(t.crew_takes + 3.0), |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::CrewSorting { berth: 0 })), 1);
    assert!(events.iter().any(|e| matches!(e, Event::CutSet { berth: 0, wagons, crew: true, .. } if *wagons == flats)));
    assert!(world.yard.wagons.is_empty());
    assert_eq!(world.ledger.money, money, "unpaid");
    assert_eq!(world.mastery.done[Job::Shunter.index()], 0);
    assert!(world.terminal.train.as_ref().is_some_and(|t| t.cut));
}

#[test]
fn a_rake_due_waits_while_the_lead_is_taken_or_the_engine_is_out() {
    let mut world = at("shunt");
    world.yard.rakes.clear();
    for w in &mut world.yard.wagons {
        w.berth = 1;
    }
    world.terminal.next_train = world.day.clock + 1;
    let events = play(&mut world, port::seconds(5.0), |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::RakeComing { .. })), 0, "the lead is taken");
    world.yard.wagons.clear();
    world.yard.engine.x = 300.0;
    let events = play(&mut world, port::seconds(5.0), |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::RakeComing { .. })), 0, "the engine is out on the lead");
    world.yard.engine.x = ENGINE_HOME;
    world.worker.pos = world.yard.engine.pos();
    let events = play(&mut world, port::seconds(5.0), |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::RakeComing { berth: 0 })), 1);
}

#[test]
fn x_climbs_off_once_stopped_and_z_at_the_step_climbs_back_on() {
    let mut world = at("shunt");
    world.yard.engine.v = 10.0;
    press(&mut world, B);
    assert_eq!(world.worker.hands, Hands::Shunter, "not while moving");
    play_until(&mut world, port::seconds(5.0), |_| LEFT, |w| w.yard.engine.v <= 0.0);
    play(&mut world, 2, |_| Input::NONE);
    let events = press(&mut world, B);
    assert_eq!(world.worker.hands, Hands::Empty);
    assert!(events.iter().any(|e| matches!(e, Event::Dismounted { .. })));
    assert!(world.walk().contains(world.worker.pos));
    press(&mut world, Input::NONE);
    let events = press(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Shunter);
    assert!(events.iter().any(|e| matches!(e, Event::Mounted { .. })));
}

#[test]
fn the_view_goes_down_to_the_yard_and_draws_it() {
    let world = at("shunt");
    assert_eq!(world.camera_y(), YARD_BOTTOM - SCREEN_H);
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("yard_engine").count(), 1);
    assert_eq!(list.tagged("wagon").count(), world.yard.wagons.len());
    assert_eq!(list.tagged("signal_lamp").count(), 2, "box siding and hold track");
    assert_eq!(list.tagged("mark").count(), 2, "one siding's mark: a post and its board");
    assert_eq!(list.tagged("worker").count(), 1, "you, in the cab");
    let world = at("rail");
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert_eq!(list.tagged("yard_engine").count(), 0);
}

#[test]
fn a_day_with_the_yard_and_a_hand_at_every_job_sorts_both_berths_rakes_and_saves() {
    let mut world = at("shunt_crew");
    assert!(world.hires.iter().any(|h| h.hand.job == Job::Shunter));
    let mut events = Vec::new();
    for _ in 0..port::seconds(900.0) {
        if !world.day.working() {
            break;
        }
        events.extend(play(&mut world, 1, autopilot::next_input));
    }
    assert!(!world.day.working(), "the day ends");
    let dropped = |b: u8| count(&events, |e| matches!(e, Event::RakeDropped { berth, .. } if *berth == b));
    let sorted = count(&events, |e| matches!(e, Event::WagonSorted { right: true, .. }));
    let rough = count(&events, |e| matches!(e, Event::RoughShunt { .. }));
    let crew = count(&events, |e| matches!(e, Event::CrewSorting { .. }));
    assert!(dropped(0) >= 1 && dropped(1) >= 1, "a rake for each berth");
    assert!(events.iter().any(|e| matches!(e, Event::CutSet { berth: 0, crew: false, .. })));
    assert!(sorted >= 20, "both rakes sorted: {sorted}");
    assert!(rough <= 2, "{rough}");
    assert_eq!(crew, 0, "the shunter got to every rake");
    assert_eq!(count(&events, |e| matches!(e, Event::SteamLow { .. })), 0, "the shunter kept it topped up");
    assert!(world.day.stats.railed >= 3, "{}", world.day.stats.railed);
    assert_eq!(world.day.stats.sorted as usize, sorted);
    let save = world.save().unwrap();
    let loaded = World::load(3, Tuning::default(), &save).unwrap();
    assert!(loaded.terminal.yard && loaded.east.yard);
    assert!(loaded.yard.wagons.is_empty() && loaded.yard.engine.home(), "a fresh morning");
}