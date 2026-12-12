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
}
