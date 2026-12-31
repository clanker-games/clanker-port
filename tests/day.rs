//! The working day: boats come in on a schedule, wait at anchor while the
//! berth is taken and give up if kept too long, and the day ends with a
//! summary once closing time has come and the last boat has gone.

mod common;

use common::{A, B, at, play, play_until, press};
use engine::prelude::*;
use port::autopilot::next_input;
use port::boat::Phase;
use port::day::{Day, Stage, plan};
use port::{Event, Tuning, World, seconds};

fn count(events: &[Event], pick: impl Fn(&Event) -> bool) -> u32 {
    events.iter().filter(|e| pick(e)).count() as u32
}

fn summary_up(w: &World) -> bool {
    matches!(w.day.stage, Stage::Summary { .. })
}

#[test]
fn a_day_worked_well_ends_with_a_summary_that_adds_up() {
    let mut world = World::new(1, Tuning::default());
    let limit = Day::length(&world.tuning) + seconds(180.0);
    let events = play_until(&mut world, limit, next_input, summary_up);
    let stats = world.day.stats.clone();
    let paid: i64 = events.iter().filter_map(|e| match e { Event::Paid { amount, .. } => Some(*amount), _ => None }).sum();
    assert_eq!(stats.served, count(&events, |e| matches!(e, Event::Paid { .. })));
    assert_eq!(stats.lost, count(&events, |e| matches!(e, Event::GaveUp { .. })));
    // Pay for the boats, and the bonuses for the first goals (M35).
    let goals: i64 = events.iter().filter_map(|e| match e { Event::GoalMet { reward, .. } => Some(*reward), _ => None }).sum();
    assert!(goals > 0);
    assert_eq!(stats.earned, paid + goals);
    assert_eq!(world.ledger.money, paid + goals);
    assert!(stats.served >= 3, "a good hand serves most of the day's boats: {stats:?}");
    assert_eq!(stats.spilled, 0, "{stats:?}");
    let ended: Vec<&Event> = events.iter().filter(|e| matches!(e, Event::DayEnded { .. })).collect();
    assert_eq!(ended, [&Event::DayEnded { day: 1, earned: paid + goals }]);
    assert!(world.boats.is_empty());
    assert!(world.day.closing(&world.tuning), "the day ends at closing, not before");
}

#[test]
fn the_schedule_runs_from_morning_to_the_last_share_of_the_day() {
    let tuning = Tuning::default();
    for seed in 0..20 {
        let mut rng = Rng::new(seed);
        let times = plan(&mut rng, &tuning);
        assert!(times.len() >= 4, "seed {seed}: {times:?}");
        assert!(times.windows(2).all(|w| w[0] <= w[1]), "seed {seed}: {times:?}");
        assert_eq!(times[0], seconds(tuning.day.first_at));
        let last = seconds(tuning.day.seconds * tuning.day.last_at);
        assert!(*times.last().unwrap() <= last, "seed {seed}: {times:?}");
    }
}

#[test]
fn a_boat_kept_at_anchor_past_its_patience_gives_up() {
    let mut world = at("two_waiting");
    let patience = seconds(world.tuning.day.patience);
    let events = play(&mut world, patience + 10, |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::GaveUp { .. })), 2, "{events:?}");
    assert_eq!(world.day.stats.lost, 2);
    assert!(!events.iter().any(|e| matches!(e, Event::Paid { .. })));
    // The boat at the berth is still there, waiting for its lines.
    assert_eq!(world.boat().map(|b| b.id), Some(0));
}

#[test]
fn when_the_berth_frees_the_next_boat_at_anchor_comes_in() {
    let mut world = at("two_waiting");
    let events = play_until(&mut world, seconds(120.0), next_input, |w| w.ledger.bills.len() >= 2);
    let berthed: Vec<u32> = events
        .iter()
        .filter_map(|e| match e { Event::BoatBerthed { boat } => Some(*boat), _ => None })
        .collect();
    assert_eq!(berthed[0], 1, "the first boat at anchor comes in first: {berthed:?}");
    assert_eq!(world.ledger.bills[0].boat, 0);
    assert_eq!(world.ledger.bills[1].boat, 1);
}

#[test]
fn only_one_boat_at_a_time_comes_into_the_berth() {
    let mut world = at("two_waiting");
    play(&mut world, seconds(60.0), next_input);
    let coming = world.boats.iter().filter(|b| matches!(b.phase, Phase::Arriving | Phase::AtBerth)).count();
    assert!(coming <= 1, "{coming}");
}

#[test]
fn closing_time_ends_the_day_once_the_last_boat_is_gone() {
    let mut world = at("closing");
    let events = play_until(&mut world, seconds(60.0), next_input, summary_up);
    assert!(events.iter().any(|e| matches!(e, Event::Paid { .. })), "the last boat still pays");
    assert!(events.iter().any(|e| matches!(e, Event::DayEnded { day: 1, .. })), "{events:?}");
}

#[test]
fn an_idle_day_loses_its_boats_and_still_ends() {
    let mut world = World::new(5, Tuning::default());
    let limit = Day::length(&world.tuning) + seconds(60.0);
    play_until(&mut world, limit, |_| Input::NONE, summary_up);
    assert_eq!(world.ledger.money, 0);
    assert_eq!(world.day.stats.served, 0);
    assert!(world.day.stats.lost >= 3, "{:?}", world.day.stats);
}

#[test]
fn the_summary_waits_a_moment_then_z_starts_the_next_morning() {
    let mut world = at("summary");
    let early = press(&mut world, A);
    assert!(early.is_empty(), "a press as it opens is not taken: {early:?}");
    play(&mut world, seconds(1.0) + 1, |_| Input::NONE);
    let events = press(&mut world, A);
    assert!(events.contains(&Event::DayStarted { day: 2 }), "{events:?}");
    assert_eq!(world.day.number, 2);
    assert_eq!(world.day.clock, 0);
    assert!(world.day.working());
    assert!(!world.day.schedule.is_empty());
    assert_eq!(world.ledger.money, 412, "money carries over");
    assert_eq!(world.day.stats.served, 0, "the new day's summary starts empty");
}

#[test]
fn the_summary_is_no_time_played_and_the_board_is() {
    const ENTER: Input = Input { start: true, ..Input::NONE };
    let mut world = at("pier");
    assert!(world.in_play(0));
    press(&mut world, ENTER);
    assert!(world.board.is_some());
    assert!(world.in_play(0), "the board is play");

    let mut world = at("summary");
    assert!(!world.in_play(0));
    play(&mut world, seconds(1.0) + 1, |_| Input::NONE);
    assert!(!world.in_play(0));
    // The evening's board: hiring and building.
    press(&mut world, ENTER);
    assert!(world.board.is_some());
    assert!(world.in_play(0));
    press(&mut world, Input::NONE);
    press(&mut world, B);
    assert!(world.board.is_none());
    assert!(!world.in_play(0), "back on the summary");
    press(&mut world, Input::NONE);
    press(&mut world, A);
    assert!(world.day.working());
    assert!(world.in_play(0), "the next morning");
}

#[test]
fn the_clock_reads_from_opening_to_closing() {
    let mut world = World::new(1, Tuning::default());
    assert_eq!(world.day.time_text(&world.tuning), "06:00");
    world.day.clock = Day::length(&world.tuning) / 2;
    assert_eq!(world.day.time_text(&world.tuning), "12:00");
    world.day.clock = Day::length(&world.tuning);
    assert_eq!(world.day.time_text(&world.tuning), "18:00");
}

/// A whole day played by the autopilot, as a script the engine's runner plays
/// to the same end. Kept as out/day.script for
/// `cargo sim run --input "$(cat out/day.script)" --sheet every:900`.
#[test]
fn a_day_played_as_a_script_ends_the_same() {
    let mut world = World::new(1, Tuning::default());
    let mut inputs = Vec::new();
    let limit = port::day::Day::length(&world.tuning) * 2;
    play_until(&mut world, limit, |w| {
        let i = port::autopilot::next_input(w);
        inputs.push(i);
        i
    }, |w| !w.day.working());
    let text = common::script_of(&inputs);
    common::keep_script("day.script", &text);
    let script = Script::parse_inline(&text).expect("the autopilot writes a valid script");
    let run = Run::<World>::new(1, Tuning::default(), script);
    let mut runner = run.runner();
    runner.run_to(run.end());
    assert_eq!(runner.state().ledger.money, world.ledger.money);
    assert!(!runner.state().day.working());
}

/// Whether any of a fishing boat's hull, 58 long, could be seen at `pos`
/// from anywhere the view can go along the port.
fn in_sight(world: &World, pos: Vec2) -> bool {
    pos.x > -30.0 && pos.x < world.width() + 30.0 && pos.y > -30.0
}

/// Steps `frames` times, or until the day's summary is up, checking that
/// each boat comes into the world and leaves it out of sight; returns how
/// many came and how many went.
fn watch_boats(world: &mut World, frames: u32, mut choose: impl FnMut(&World) -> Input) -> (u32, u32) {
    let (mut came, mut went) = (0, 0);
    for _ in 0..frames {
        if summary_up(world) {
            break;
        }
        let before: Vec<(u32, Vec2)> = world.boats.iter().map(|b| (b.id, b.pos)).collect();
        play(world, 1, &mut choose);
        for b in &world.boats {
            if !before.iter().any(|(id, _)| *id == b.id) {
                came += 1;
                assert!(!in_sight(world, b.pos), "the {} appeared in sight at {:?}", b.name, b.pos);
            }
            if b.phase == Phase::AtBerth {
                assert_eq!(b.dir, vec2(-1.0, 0.0), "the {} lies bow west at the berth", b.name);
            }
        }
        for (id, pos) in before {
            if !world.boats.iter().any(|b| b.id == id) {
                went += 1;
                assert!(!in_sight(world, pos), "boat {id} vanished in sight at {pos:?}");
            }
        }
    }
    (came, went)
}

#[test]
fn boats_sail_in_from_the_north_and_out_to_the_west_never_popping_in_sight() {
    let mut world = World::new(1, Tuning::default());
    let frames = Day::length(&world.tuning) + world.overtime() + seconds(120.0);
    let (came, went) = watch_boats(&mut world, frames, next_input);
    assert!(world.boats.is_empty());
    assert!(came >= 3, "{came} boats came");
    assert_eq!(went, came, "every boat that came has gone");
}

#[test]
fn a_boat_that_gives_up_at_anchor_turns_back_north_out_of_sight() {
    let mut world = at("two_waiting");
    let patience = seconds(world.tuning.day.patience);
    let (_, went) = watch_boats(&mut world, patience + seconds(30.0), |_| Input::NONE);
    assert_eq!(went, 2, "both boats at anchor gave up and sailed off");
}

#[test]
fn with_the_quay_built_boats_still_come_and_go_out_of_sight_and_clear_the_breakwater() {
    let mut world = at("quay");
    // The quay's morning has only coasters due: bring the pier's boats too.
    world.day.schedule = plan(&mut world.rng, &world.tuning);
    let arm = Rect::new(324.0, 48.0, 28.0, 56.0);
    let mut came = 0;
    for _ in 0..Day::length(&world.tuning) / 600 {
        came += watch_boats(&mut world, 600, next_input).0;
        for b in &world.boats {
            let near = vec2(b.pos.x.clamp(arm.x, arm.right()), b.pos.y.clamp(arm.y, arm.bottom()));
            assert!(near.distance(b.pos) >= 9.0, "the {} ran onto the breakwater at {:?}", b.name, b.pos);
        }
    }
    assert!(came >= 2, "{came} boats came");
}
