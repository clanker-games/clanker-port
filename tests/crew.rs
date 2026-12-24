//! Hires: a job mastered to the top can be hired on the port board.
//! A hire works by the same job rules as you, their care sets how often they
//! fumble, and they are paid at the end of each day.

mod common;

use common::{A, B, at, play, play_until, press, walk_to};
use engine::prelude::*;
use port::crew::{self, Hand, Hire};
use port::layout::PUMP;
use port::mastery::Job;
use port::worker::{Hands, Worker};
use port::{Event, Tuning, World};

/// A whole day played with you standing still: only the hires work.
fn day_alone(start: &str, seed: u64) -> (World, Vec<Event>) {
    let tuning = Tuning { start: start.to_string(), ..Tuning::default() };
    let mut world = World::new(seed, tuning);
    let limit = port::day::Day::length(&world.tuning) * 2;
    let events = play_until(&mut world, limit, |_| Input::NONE, |w| !w.day.working());
    (world, events)
}

#[test]
fn a_pier_of_hired_hands_serves_a_day_alone() {
    let (world, events) = day_alone("hired", 1);
    let due = World::new(1, Tuning { start: "hired".into(), ..Tuning::default() }).day.schedule.len() as u32;
    let stats = &world.day.stats;
    assert_eq!(stats.served, due, "{stats:?}");
    assert_eq!(stats.lost, 0);
    assert_eq!(world.worker.pos, port::layout::WORKER_START, "you never moved");
    assert!(events.iter().any(|e| matches!(e, Event::Fueled { .. })));
    assert!(events.iter().any(|e| matches!(e, Event::Delivered { .. })));
    let wages = world.crew.iter().map(|hand| hand.wage).sum::<i64>();
    assert!(events.contains(&Event::WagesPaid { amount: wages }));
    assert_eq!(stats.wages, wages);
    assert_eq!(world.ledger.money, stats.earned - wages);
}

#[test]
fn careless_hands_cost_money_the_way_you_would() {
    for seed in 1..=3 {
        let (careful, _) = day_alone("hired", seed);
        let (careless, events) = day_alone("careless", seed);
        let slips = events.iter().filter(|e| matches!(e, Event::Slipped { .. })).count();
        assert!(slips > 5, "seed {seed}: only {slips} slips");
        assert!(
            careless.day.stats.earned < careful.day.stats.earned,
            "seed {seed}: careless {:?}, careful {:?}",
            careless.day.stats,
            careful.day.stats
        );
    }
}

#[test]
fn a_careful_hand_is_never_late_and_a_careless_one_often_is() {
    let tuning = Tuning::default();
    let mut hand = crew::candidate(Job::Lines, 1, &tuning);
    let mut late = |care: f32| {
        hand.care = care;
        let mut hire = crew::turn_out(std::slice::from_ref(&hand), 1).remove(0);
        let mut count = 0;
        for k in 0..400 {
            let wanted = Input { a: k % 20 < 10, ..Input::NONE };
            let got = crew::fumble(&mut hire, wanted, &tuning);
            count += usize::from(got.a != wanted.a);
        }
        count
    };
    assert_eq!(late(1.0), 0);
    assert!(late(0.0) > 100);
}

#[test]
fn a_late_press_still_comes() {
    let tuning = Tuning::default();
    let hand = Hand { name: "Test".into(), job: Job::Lines, care: 0.0, wage: 0, east: false, unit: 0, days: 0 };
    let mut hire: Hire = crew::turn_out(&[hand], 1).remove(0);
    hire.late = Some(crew::Late { a: true, left: 3 });
    let got: Vec<bool> = (0..5).map(|_| crew::fumble(&mut hire, Input::NONE, &tuning).a).collect();
    assert_eq!(got, [false, false, false, true, false]);
}

#[test]
fn the_board_hires_for_a_job_mastered_to_the_top_only() {
    let mut world = at("hiring");
    // The board opens on the crew, the cursor on the linesman, mastered to the top.
    let events = press(&mut world, A);
    assert_eq!(events, [Event::Hired { job: Job::Lines }, Event::EveningChanged], "and the evening is saved again");
    assert_eq!(world.crew, [crew::candidate(Job::Lines, 1, &world.tuning)]);
    // Fuel is at level 2: no one to hire yet, only its guide to read.
    press(&mut world, Input { down: true, ..Input::NONE });
    play(&mut world, 1, |_| Input::NONE);
    assert!(press(&mut world, A).is_empty());
    assert_eq!(world.board.unwrap().how, Some(Job::Fuel));
    assert_eq!(world.crew.len(), 1);
    play(&mut world, 1, |_| Input::NONE);
    assert!(press(&mut world, B).is_empty(), "X closes the guide first");
    play(&mut world, 1, |_| Input::NONE);
    // Close the board, and the next morning the linesman is on the pier.
    assert_eq!(press(&mut world, B), [Event::BoardClosed]);
    play(&mut world, 1, |_| Input::NONE);
    press(&mut world, A);
    assert!(world.day.working());
    assert_eq!(world.hires.len(), 1);
    assert_eq!(world.hires[0].worker.pos, crew::home(Job::Lines));
}

#[test]
fn a_hand_can_be_let_go_on_the_board() {
    let mut world = at("hiring");
    press(&mut world, A);
    play(&mut world, 1, |_| Input::NONE);
    let events = press(&mut world, A);
    assert_eq!(events, [Event::Fired { job: Job::Lines }, Event::EveningChanged]);
    assert!(world.crew.is_empty());
}

#[test]
fn the_offer_is_the_same_for_the_same_day_and_names_differ_by_job() {
    let tuning = Tuning::default();
    for day in 1..20 {
        let hands: Vec<Hand> = Job::ALL.iter().map(|job| crew::candidate(*job, day, &tuning)).collect();
        assert_eq!(hands[0], crew::candidate(Job::Lines, day, &tuning));
        assert!(hands[0].name != hands[1].name && hands[1].name != hands[2].name);
        for hand in &hands {
            assert!((tuning.crew.care_min..=tuning.crew.care_max).contains(&hand.care), "{hand:?}");
            assert!(hand.wage >= tuning.crew.wage_base);
        }
    }
}

#[test]
fn the_save_keeps_the_crew_and_they_turn_out_next_morning() {
    let (world, events) = day_alone("hired", 2);
    common::check_saves(&world, &events);
    let loaded = World::load(5, Tuning::default(), &world.save().unwrap()).unwrap();
    assert_eq!(loaded.crew, world.crew);
    assert_eq!(loaded.hires.len(), 3);
    assert!(loaded.hires.iter().all(|hire| hire.worker.hands == Hands::Empty));
}

#[test]
fn step_in_and_the_hire_leaves_the_job_to_you() {
    let mut world = at("hired");
    // Wait at the pump for the first boat to be moored, then take the nozzle.
    walk_to(&mut world, PUMP + vec2(10.0, 0.0));
    play_until(&mut world, 60 * 120, |_| Input::NONE, |w| w.boat().is_some_and(|b| b.moored() && b.needs_fuel()));
    let fuel_hand = world.hires.iter().position(|h| h.hand.job == Job::Fuel).unwrap();
    if world.hires[fuel_hand].worker.hands == Hands::Nozzle {
        panic!("the fuel hand took the nozzle first");
    }
    press(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Nozzle);
    // The fuel hand does not try for it while you hold it.
    play(&mut world, 120, |_| Input::NONE);
    assert_eq!(world.hires[fuel_hand].worker.hands, Hands::Empty);
    // They wait: at their post, or leaning nearby.
    let worker: &Worker = &world.hires[fuel_hand].worker;
    let (wait, _) = port::idle::wait_at(&world.hires[fuel_hand].hand, fuel_hand, world.frame, world.walk());
    assert!(worker.pos.distance(wait) < 2.0, "{:?} not at {wait:?}", worker.pos);
}

#[test]
fn hands_grow_steadier_for_each_day_they_work() {
    let mut world = at("hiring");
    let job = world.port.jobs()[0];
    if !world.crew.iter().any(|h| h.job == job) {
        world.crew.push(crew::candidate(job, world.day.number, &world.tuning));
    }
    let tuning = world.tuning.clone();
    let start = world.crew.iter().find(|h| h.job == job).unwrap().care;
    let hires = crew::turn_out(&world.crew, world.day.number);
    crew::learn(&mut world.crew, &hires, &tuning);
    let hand = world.crew.iter().find(|h| h.job == job).unwrap();
    assert_eq!(hand.days, 1);
    assert!((hand.care - (start + tuning.crew.learn).min(tuning.crew.care_top)).abs() < 1e-6);
    let wage = hand.wage;
    // A long time on: as steady as any, never perfect, on the same wage.
    for _ in 0..100 {
        crew::learn(&mut world.crew, &hires, &tuning);
    }
    let hand = world.crew.iter().find(|h| h.job == job).unwrap();
    assert_eq!(hand.days, 101);
    assert_eq!(hand.care, tuning.crew.care_top);
    assert_eq!(hand.wage, wage);
    // A hand who did not work that day does not learn from it.
    let mut idle = world.crew.clone();
    crew::learn(&mut idle, &[], &tuning);
    assert_eq!(idle[0].days, world.crew[0].days);
}

#[test]
fn a_whole_day_worked_counts_for_the_hands() {
    let tuning = Tuning { start: "hired".to_string(), ..Tuning::default() };
    let mut world = World::new(1, tuning);
    let before = world.crew.clone();
    assert!(!before.is_empty() && !world.hires.is_empty(), "hands at work");
    let limit = port::day::Day::length(&world.tuning) * 3;
    play_until(&mut world, limit, |_| Input::NONE, |w| matches!(w.day.stage, port::day::Stage::Summary { .. }));
    for (was, now) in before.iter().zip(&world.crew) {
        assert_eq!(now.days, was.days + 1, "{}", now.name);
        assert!(now.care > was.care, "{} steadier", now.name);
    }
    // The Crew tab says how long each has been here.
    let rows = port::board::rows(&world, port::board::Tab::Crew);
    let said: Vec<&str> = rows.iter().map(|r| r.detail.as_str()).filter(|d| d.contains("1 day here")).collect();
    assert_eq!(said.len(), world.crew.len(), "{said:?}");
    assert!(said.iter().all(|d| d.len() <= 39), "{said:?}");
}
