//! The whole port to try (M26): the `full_port` start is a fresh morning
//! with everything built, every job ready to hire, and the day's contract
//! and haulage deal on offer, so the later milestones can be played without
//! a month of days first.

mod common;

use common::{at, play};
use port::autopilot;
use port::day::Stage;
use port::port::{Build, Project};
use port::reputation;
use engine::prelude::*;

#[test]
fn the_full_port_starts_a_fresh_morning_with_everything_built() {
    let world = at("full_port");
    assert!(world.day.number >= 31);
    assert_eq!(world.terminal.weather, port::weather::Weather::Clear, "a clear day to start");
    assert_eq!(world.day.stage, Stage::Working);
    for project in Project::ALL {
        assert_eq!(world.port.build(project), Build::Done, "{project:?}");
    }
    assert_eq!(reputation::stars(world.port.reputation.0), 5);
    assert!(world.crew.is_empty(), "nobody hired yet");
    for job in world.port.jobs() {
        assert!(port::crew::can_hire(world.mastery.level(job, &world.tuning)), "{job:?} can be hired");
    }
    assert!(world.port.contracts.offer.is_some(), "a line's contract on offer");
    assert!(world.port.haulage.offer.is_some(), "a haulage deal on offer");
    assert!(world.terminal.long_trains && world.east.long_trains, "the upgrades in place");
    assert!(!world.day.schedule.is_empty() && !world.harbor.due.is_empty(), "boats and ships due");
}

#[test]
fn a_day_at_the_full_port_alone_still_pays() {
    let mut world = at("full_port");
    let money = world.ledger.money;
    while world.day.stage == Stage::Working {
        play(&mut world, 1, autopilot::next_input);
    }
    assert!(world.day.stats.earned > 0);
    assert!(world.ledger.money > money, "{} then {}", money, world.ledger.money);
    // The evening summary (M28) keeps its figures and lists every job in two
    // columns, all inside the panel and above its buttons.
    while !matches!(world.day.stage, Stage::Summary { .. }) {
        play(&mut world, 1, autopilot::next_input);
    }
    let mut list = DrawList::new();
    world.draw(&mut list);
    let texts: Vec<(f32, f32, String)> = list
        .commands()
        .iter()
        .filter_map(|c| match &c.op {
            Op::Text { pos, text, .. } => Some((pos.x, pos.y, text.clone())),
            _ => None,
        })
        .collect();
    for label in ["Boats served, lost", "Earned, wages", "Pallets, boxes", "Out by road, rail"] {
        assert!(texts.iter().any(|t| t.2 == label), "{label} on the summary");
    }
    let jobs: Vec<_> = list.tagged("summary_job").collect();
    assert_eq!(jobs.len(), world.port.jobs().len(), "every job listed");
    let mut spots = Vec::new();
    for job in jobs {
        let Op::Text { pos, text, .. } = &job.op else { panic!("a job's name is text") };
        let marks = 72.0 + 8.0 * 3.0;
        assert!(pos.x + 8.0 * (text.len() as f32).max(marks / 8.0) <= 280.0, "{text} inside the panel");
        assert!(pos.y + 8.0 <= 159.0, "{text} above the buttons");
        assert!(8.0 * text.len() as f32 <= 72.0, "{text} clear of its marks");
        spots.push((pos.x as i32, pos.y as i32));
    }
    spots.sort();
    spots.dedup();
    assert_eq!(spots.len(), world.port.jobs().len(), "no two jobs in one place");
}
