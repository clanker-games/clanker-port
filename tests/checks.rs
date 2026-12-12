//! Gate checks (M33): once built, every truck stops at the barrier with a
//! pass. At the gate house Z waves it in, X turns it away. A forged pass is
//! one letter off the truck's plate.

mod common;

use common::{A, B, at, play, play_until, press};
use engine::prelude::*;
use port::autopilot;
use port::checks::{self, BOOTH};
use port::day::{Day, Stage};
use port::gate::Phase;
use port::mastery::Job;
use port::port::{Build, Project};
use port::{Event, Tuning, World};

fn held(world: &World) -> usize {
    checks::held(&world.terminal).expect("a truck at the barrier")
}

#[test]
fn about_a_fifth_of_passes_are_forged_each_one_letter_off() {
    let tuning = Tuning::default();
    let mut forged = 0;
    for id in 0..2000 {
        let pass = checks::issue(id, id * 37, &tuning);
        assert_eq!(pass.plate.len(), 4);
        let off = pass.plate.chars().zip(pass.shown.chars()).filter(|(a, b)| a != b).count();
        if pass.forged {
            forged += 1;
            assert_eq!(off, 1, "{} {}", pass.plate, pass.shown);
        } else {
            assert_eq!(off, 0);
        }
    }
    assert!((300..500).contains(&forged), "{forged} of 2000");
}

#[test]
fn the_checks_come_after_the_gate() {
    let world = at("berth");
    let why = world.port.cannot_buy(Project::Checks, 1_000_000, &world.tuning);
    assert_eq!(why, Some("Build the gate first."));
    assert!(!world.port.jobs().contains(&Job::Clerk));
    let world = at("gate_checks");
    assert!(world.port.jobs().contains(&Job::Clerk));
}

#[test]
fn without_the_checks_trucks_have_no_pass_and_drive_straight_in() {
    let mut world = at("gate");
    let events = play_until(&mut world, port::seconds(30.0), |_| Input::NONE, |w| w.terminal.trucks.len() > 2);
    assert!(events.iter().any(|e| matches!(e, Event::TruckArriving { .. })));
    assert!(world.terminal.trucks.iter().all(|t| t.pass.is_none()));
    play(&mut world, port::seconds(20.0), |_| Input::NONE);
    assert!(world.terminal.trucks.iter().any(|t| t.phase == Phase::Parked && t.bay >= 2));
}

#[test]
fn with_the_checks_a_new_truck_waits_at_the_barrier() {
    let mut world = at("gate");
    world.port.checks = Build::Done;
    world.terminal.checks = true;
    play_until(&mut world, port::seconds(40.0), |_| Input::NONE, |w| checks::held(&w.terminal).is_some());
    let k = held(&world);
    play(&mut world, port::seconds(10.0), |_| Input::NONE);
    let truck = &world.terminal.trucks[k];
    assert_eq!(truck.pos, checks::hold(0), "it stays at the barrier");
    assert_eq!(truck.phase, Phase::In);
}

#[test]
fn a_forged_pass_turned_away_pays_the_lines_reward() {
    let mut world = at("gate_checks");
    let k = held(&world);
    let money = world.ledger.money;
    let events = press(&mut world, B);
    assert!(events.iter().any(|e| matches!(e, Event::PassChecked { waved: false, right: true, .. })));
    assert_eq!(world.ledger.money - money, world.tuning.checks.reward);
    assert_eq!(world.terminal.trucks[k].phase, Phase::Out);
    assert_eq!(world.day.stats.caught, 1);
    assert_eq!(world.mastery.done[Job::Clerk.index()], 1);
}

#[test]
fn a_good_pass_waved_in_pays_the_fee_and_the_truck_goes_to_its_bay() {
    let mut world = at("gate_checks");
    let k = held(&world);
    let pass = world.terminal.trucks[k].pass.as_mut().unwrap();
    pass.shown = pass.plate.clone();
    pass.forged = false;
    let money = world.ledger.money;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::PassChecked { waved: true, right: true, .. })));
    assert_eq!(world.ledger.money - money, world.tuning.checks.fee);
    let id = world.terminal.trucks[k].id;
    play(&mut world, port::seconds(10.0), |_| Input::NONE);
    let truck = world.terminal.trucks.iter().find(|t| t.id == id).expect("still in");
    assert_eq!(truck.phase, Phase::Parked);
    assert_eq!(world.mastery.done[Job::Clerk.index()], 1);
}

#[test]
fn a_good_pass_turned_away_goes_off_empty_for_nothing() {
    let mut world = at("gate_checks");
    let k = held(&world);
    let pass = world.terminal.trucks[k].pass.as_mut().unwrap();
    pass.shown = pass.plate.clone();
    pass.forged = false;
    let money = world.ledger.money;
    let events = press(&mut world, B);
    assert!(events.iter().any(|e| matches!(e, Event::PassChecked { waved: false, right: false, .. })));
    assert_eq!(world.ledger.money, money);
    assert_eq!(world.mastery.done[Job::Clerk.index()], 0);
}

#[test]
fn a_forged_pass_waved_in_costs_you_the_box_it_drives_off_with() {
    let mut world = at("gate_checks");
    let id = world.terminal.trucks[held(&world)].id;
    let events = press(&mut world, A);
    assert!(events.iter().any(|e| matches!(e, Event::PassChecked { waved: true, right: false, .. })));
    let money = world.ledger.money;
    let events = play_until(
        &mut world,
        port::seconds(240.0),
        autopilot::next_input,
        |w| !w.terminal.trucks.iter().any(|t| t.id == id),
    );
    let cost = world.tuning.checks.theft;
    assert!(events.iter().any(|e| matches!(e, Event::BoxStolen { truck, cost: c } if *truck == id && *c == cost)));
    assert_eq!(world.day.stats.stolen, 1);
    assert!(world.ledger.money < money + world.tuning.gate.fee * 10);
}

#[test]
fn a_truck_left_at_the_barrier_gives_up() {
    let mut world = at("gate_checks");
    let id = world.terminal.trucks[held(&world)].id;
    world.worker.pos = BOOTH + vec2(-80.0, 0.0);
    let limit = port::seconds(world.tuning.gate.patience + 40.0);
    let events = play_until(
        &mut world,
        limit,
        |_| Input::NONE,
        |w| !w.terminal.trucks.iter().any(|t| t.id == id),
    );
    assert!(events.iter().any(|e| matches!(e, Event::TruckLeft { truck, empty: true } if *truck == id)));
    assert!(!events.iter().any(|e| matches!(e, Event::PassChecked { .. })));
}

#[test]
fn a_hired_clerk_checks_every_truck_rightly() {
    let mut world = at("clerk_crew");
    assert!(world.hires.iter().any(|h| h.hand.job == Job::Clerk));
    let limit = Day::length(&world.tuning) + port::seconds(300.0);
    let events = play_until(&mut world, limit, |_| Input::NONE, |w| matches!(w.day.stage, Stage::Summary { .. }));
    let checked: Vec<bool> =
        events.iter().filter_map(|e| if let Event::PassChecked { right, .. } = e { Some(*right) } else { None }).collect();
    assert!(checked.len() >= 10, "{} checked", checked.len());
    assert!(checked.iter().all(|&r| r));
    assert!(world.day.stats.caught >= 1);
    assert_eq!(world.day.stats.stolen, 0);
    assert!(world.day.stats.trucked >= 10, "{} trucked", world.day.stats.trucked);
}
