//! The bunker barge (M30): ships alongside the deep berths may want fuel.
//! You board the barge at its stair, steer it to the yellow flag on the
//! ship's seaward side, stop and hold Z to pump. A load fuels one ship; it
//! fills again at its mooring. A ship being fuelled waits for it.

mod common;

use common::{A, at, play, press};
use engine::prelude::*;
use port::bunker::{self, Bunker};
use port::mastery::Job;
use port::port::{Build, Project};
use port::worker::Hands;
use port::{Event, Place, World};

/// Steers the barge toward `target`, slowing as it gets there.
fn steer(world: &World, target: Vec2) -> Input {
    let b = &world.barge;
    let off = target - b.pos;
    let want = off * 1.5 - b.vel;
    let mut input = Input::NONE;
    if want.x > 2.0 {
        input.right = true;
    } else if want.x < -2.0 {
        input.left = true;
    }
    if want.y > 2.0 {
        input.down = true;
    } else if want.y < -2.0 {
        input.up = true;
    }
    input
}

/// Drives the barge to `target` by way of open water north of the ships.
fn sail(world: &mut World, target: Vec2) {
    let lane = 36.0;
    for leg in [vec2(world.barge.pos.x, lane), vec2(target.x, lane), target] {
        for _ in 0..60 * 30 {
            if world.barge.pos.distance(leg) < 2.0 && world.barge.speed() < 1.0 {
                break;
            }
            let input = steer(world, leg);
            play(world, 1, |_| input);
        }
    }
}

#[test]
fn the_barge_is_built_after_the_box_berth_is_dredged() {
    let world = at("berth");
    let mut port = world.port.clone();
    port.deep = Build::Not;
    assert_eq!(port.cannot_buy(Project::Bunker, 1_000_000, &world.tuning), Some("Dredge to 9 m first."));
    assert!(!world.port.jobs().contains(&Job::Bunker));
    let world = at("bunker");
    assert!(world.port.bunkers());
    assert!(world.port.jobs().contains(&Job::Bunker));
}

#[test]
fn some_ships_want_fuel_the_same_ones_every_time() {
    let wanting = (0..1000).filter(|id| bunker::wants(*id, 0.6)).count();
    assert!((520..680).contains(&wanting), "{wanting}");
    assert_eq!(bunker::wants(17, 0.6), bunker::wants(17, 0.6));
    assert!(!bunker::wants(17, 0.0));
}

#[test]
fn you_board_the_barge_steer_to_the_flag_and_pump() {
    let mut world = at("bunker");
    let money = world.ledger.money;
    let events: Vec<Event> = press(&mut world, A).iter().map(Event::unplaced).collect();
    assert_eq!(events, [Event::Mounted { at: Place::NONE }]);
    assert_eq!(world.worker.hands, Hands::Barge);
    let ship = world.terminal.feeders[0].clone();
    assert_eq!(ship.bunker, Bunker::Wants);
    sail(&mut world, bunker::point(&ship, 0.0));
    assert!(world.barge.pos.distance(bunker::point(&ship, 0.0)) <= world.tuning.bunker.reach);
    // Held: the hose goes on, and the ship waits for it.
    let pump = port::seconds(world.tuning.bunker.pump);
    let events = play(&mut world, pump / 2, |_| Input { a: true, ..Input::NONE });
    assert!(events.iter().any(|e| e.unplaced() == Event::HoseOn { at: Place::NONE }));
    assert!(world.terminal.feeders[0].bunkering);
    let events = play(&mut world, pump, |_| Input { a: true, ..Input::NONE });
    let pay = world.tuning.bunker.pay;
    assert!(events.iter().any(|e| e.unplaced() == Event::Bunkered { ship: ship.id, pay, clean: true, at: Place::NONE }), "{events:?}");
    assert_eq!(world.terminal.feeders[0].bunker, Bunker::Fueled);
    assert!(!world.barge.full, "one load a ship");
    assert_eq!(world.ledger.money, money + pay);
    assert_eq!(world.day.stats.bunkered, 1);
    assert_eq!(world.mastery.done[Job::Bunker.index()], 1);
    // Home to fill again, and climb off.
    sail(&mut world, bunker::HOME);
    let fill = port::seconds(world.tuning.bunker.fill) + 2;
    let events = play(&mut world, fill, |_| Input::NONE);
    assert!(events.iter().any(|e| e.unplaced() == Event::BargeFilled { at: Place::NONE }));
    assert!(world.barge.full);
    let events = press(&mut world, Input { b: true, ..Input::NONE });
    assert!(events.iter().any(|e| e.unplaced() == Event::Dismounted { at: Place::NONE }));
    assert_eq!(world.worker.hands, Hands::Empty);
    assert_eq!(world.worker.pos, bunker::STAIR);
}

#[test]
fn letting_go_keeps_the_count_and_moving_off_starts_it_again() {
    let mut world = at("bunker_pumping");
    let half = world.barge.pumped;
    play(&mut world, 30, |_| Input::NONE);
    assert_eq!(world.barge.pumped, half, "let go: the count waits");
    assert!(world.terminal.feeders[0].bunkering, "and the ship still waits");
    // Away from the flag: the hose comes off.
    for _ in 0..60 {
        play(&mut world, 1, |_| Input { up: true, ..Input::NONE });
    }
    assert_eq!(world.barge.pumped, 0);
    assert!(!world.terminal.feeders[0].bunkering);
    assert_eq!(world.terminal.feeders[0].bunker, Bunker::Wants);
}

#[test]
fn a_ship_being_fuelled_waits_and_one_not_fuelled_sails_without() {
    let mut world = at("bunker_pumping");
    world.terminal.feeders[0].bays.iter_mut().for_each(|b| b.clear());
    play(&mut world, 30, |_| Input { a: true, ..Input::NONE });
    assert_eq!(world.terminal.feeders[0].phase, port::terminal::Phase::Alongside, "held for the barge");
    let pump = port::seconds(world.tuning.bunker.pump);
    let events = play(&mut world, pump, |_| Input { a: true, ..Input::NONE });
    assert!(events.iter().any(|e| matches!(e, Event::Bunkered { .. })));
    play(&mut world, 2, |_| Input::NONE);
    assert_ne!(world.terminal.feeders[0].phase, port::terminal::Phase::Alongside, "then sails");

    let mut world = at("bunker");
    world.terminal.feeders[0].bays.iter_mut().for_each(|b| b.clear());
    play(&mut world, 2, |_| Input::NONE);
    assert_ne!(world.terminal.feeders[0].phase, port::terminal::Phase::Alongside, "no barge there: it sails");
}

#[test]
fn a_hard_bump_costs_a_repair_and_the_clean_job() {
    let mut world = at("bunker");
    press(&mut world, A);
    let ship = world.terminal.feeders[0].clone();
    let point = bunker::point(&ship, 0.0);
    sail(&mut world, point + vec2(0.0, -30.0));
    let money = world.ledger.money;
    let mut events = Vec::new();
    for _ in 0..120 {
        events.extend(play(&mut world, 1, |_| Input { down: true, ..Input::NONE }));
    }
    let cost = world.tuning.bunker.bump_cost;
    assert!(events.iter().any(|e| e.unplaced() == Event::BargeBumped { cost, at: Place::NONE }), "{events:?}");
    assert!(world.barge.bumped);
    assert!(world.ledger.money <= money - cost);
    // Held outside the hull all the same.
    assert!(world.barge.pos.y < ship.pos.y - ship.class.half().y);
    sail(&mut world, point);
    let pump = port::seconds(world.tuning.bunker.pump) + 2;
    let events = play(&mut world, pump, |_| Input { a: true, ..Input::NONE });
    assert!(events.iter().any(|e| matches!(e, Event::Bunkered { clean: false, .. })));
    assert_eq!(world.mastery.done[Job::Bunker.index()], 0);
}

#[test]
fn the_barge_only_boards_at_its_mooring() {
    let mut world = at("bunker");
    world.barge.pos = vec2(700.0, 40.0);
    assert!(press(&mut world, A).is_empty() || world.worker.hands != Hands::Barge);
    assert_eq!(world.worker.hands, Hands::Empty);
}

#[test]
fn a_hired_barge_hand_fuels_the_ship_alone() {
    let mut world = at("bunker_crew");
    assert!(world.hires.iter().any(|h| h.hand.job == Job::Bunker));
    let cash = world.ledger.money;
    let mut fuelled = false;
    for _ in 0..60 * 120 {
        play(&mut world, 1, |_| Input::NONE);
        if world.terminal.feeders.iter().any(|f| f.bunker == Bunker::Fueled) {
            fuelled = true;
            break;
        }
    }
    assert!(fuelled, "barge at {:?}, hands {:?}", world.barge.pos, world.hires.iter().map(|h| h.worker.hands).collect::<Vec<_>>());
    assert_eq!(world.worker.hands, Hands::Empty, "you never touched the barge");
    assert!(world.ledger.money > cash);
    // Home again to fill for the next ship.
    for _ in 0..60 * 60 {
        play(&mut world, 1, |_| Input::NONE);
        if world.barge.full && world.barge.home(&world.tuning) {
            return;
        }
    }
    panic!("the hand never brought the barge home to fill");
}
