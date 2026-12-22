//! A long run (M14): 56 days from the first morning, a good hand at the
//! work, hiring each job once it is mastered and buying the board's projects
//! in order as the money allows, taking the lines' contracts and the
//! railhead's haulage deals and calling the line's ships in first, to check
//! that each comes within reach and the port keeps making money as it grows.

mod common;

use common::play;
use port::autopilot;
use port::contracts::Settled;
use port::crew;
use port::day::Stage;
use port::mastery::Job;
use port::port::{Build, Project};
use port::{Tuning, World};

/// What the owner does each evening: hire each mastered job nobody does
/// yet, while the money covers a few days' wages, take a shipping line's
/// contract and a rail freight firm's haulage deal when offered, then start the next project in the board's
/// order once it can be paid for with a little left.
fn evening(world: &mut World, log: &mut Vec<String>) {
    let tuning = world.tuning.clone();
    let mut events = Vec::new();
    let wages: i64 = world.crew.iter().map(|h| h.wage).sum();
    for job in world.port.jobs() {
        for east in [false, true] {
            if east && (!world.port.east_open() || !crew::east_jobs(&world.port).contains(&job)) {
                continue;
            }
            for unit in 0..crew::units(&world.port, job, east) {
                let hired = world.crew.iter().any(|h| h.job == job && h.east == east && h.unit == unit);
                let mastered = crew::can_hire(world.mastery.level(job, &tuning));
                if !hired && mastered && world.ledger.money > (wages + 100) * 4 {
                    let before = world.crew.len();
                    world.toggle_post(job, east, unit, &mut events);
                    assert_eq!(world.crew.len(), before + 1, "hiring {job:?} {unit} east {east}");
                    log.push(format!("hire {}{} {}", job.name(), if east { " E" } else { "" }, unit + 1));
                }
            }
        }
    }
    // The shipping lines' contracts: how the last ended, and the next taken.
    match world.port.contracts.settled {
        Some(Settled::Kept { bonus, .. }) => log.push(format!("contract kept +${bonus}")),
        Some(Settled::Lost { forfeit, .. }) => log.push(format!("contract lost -${forfeit}")),
        None => {}
    }
    let today = world.day.number;
    if world.port.contracts.take(today) {
        log.push("take contract".to_string());
    }
    // The same for the rail freight firms' haulage deals.
    match world.port.haulage.settled {
        Some(Settled::Kept { bonus, .. }) => log.push(format!("freight kept +${bonus}")),
        Some(Settled::Lost { forfeit, .. }) => log.push(format!("freight lost -${forfeit}")),
        None => {}
    }
    if world.port.haulage.take(today) {
        log.push("take freight".to_string());
    }
    if Project::ALL.iter().any(|p| matches!(world.port.build(*p), Build::Building { .. })) {
        return;
    }
    let next = Project::ALL.iter().copied().find(|p| world.port.build(*p) == Build::Not);
    if let Some(project) = next {
        let reserve = 1_000;
        let mut money = world.ledger.money - reserve;
        if world.port.buy(project, &mut money, &tuning, &mut events) {
            world.ledger.money = money + reserve;
            log.push(format!("buy {}", project.name()));
        }
    }
}

/// Plays `days` whole days, the owner's evening after each. Returns, for
/// each day, its number, the money at its end and what the owner did.
fn run(days: u32) -> (World, Vec<(u32, i64, i64, String)>) {
    let mut world = World::empty(7, Tuning::default());
    let mut rows: Vec<(u32, i64, i64, String)> = Vec::new();
    while world.day.number <= days {
        let number = world.day.number;
        while world.day.stage == Stage::Working {
            // A harbor master under contract calls the line's ships in first.
            let line: Vec<u32> =
                world.harbor.anchored.iter().map(|s| s.id).filter(|id| world.port.contracts.is_line_ship(*id)).collect();
            for id in line.into_iter().rev() {
                port::harbor::to_front(&mut world.harbor, id);
            }
            play(&mut world, 1, autopilot::next_input);
        }
        let mut log = vec![format!("{}*", port::reputation::stars(world.port.reputation.0))];
        evening(&mut world, &mut log);
        rows.push((number, world.ledger.money, world.day.stats.earned - world.day.stats.wages, log.join(", ")));
        while world.day.number == number {
            play(&mut world, 1, autopilot::next_input);
        }
    }
    (world, rows)
}

/// The day by which each project was started, in the board's order.
fn bought_by(rows: &[(u32, i64, i64, String)], project: Project) -> Option<u32> {
    let name = format!("buy {}", project.name());
    rows.iter().find(|row| row.3.contains(&name)).map(|row| row.0)
}

#[test]
fn a_long_run_grows_the_port_and_keeps_making_money() {
    let (world, rows) = run(56);
    for (day, money, net, did) in &rows {
        eprintln!("day {day:2}: ${money:6} net {net:5} {did}");
    }
    // Every day pays, wages and all, and the money never runs out.
    for (day, money, net, _) in &rows {
        assert!(*net > 0, "day {day} lost money: {net}");
        assert!(*money >= 0, "day {day} ended in debt: {money}");
    }
    // The small quay comes within the first few days, the box berth in the
    // second week, the Megaberth not before the fourth, and the upgrades
    // and the shunting yard after it, the whole board by day 56.
    assert!(bought_by(&rows, Project::Quay).is_some_and(|d| d <= 4), "small quay");
    assert!(bought_by(&rows, Project::Berth).is_some_and(|d| (5..=12).contains(&d)), "box berth");
    assert!(bought_by(&rows, Project::Mega).is_some_and(|d| (22..=38).contains(&d)), "megaberth");
    assert!(bought_by(&rows, Project::Shunt).is_some_and(|d| d > bought_by(&rows, Project::Mega).unwrap()), "yard");
    for project in Project::ALL {
        assert_eq!(world.port.build(project), Build::Done, "{project:?} built");
    }
    // A hand for every job the port has, on both berths.
    for job in world.port.jobs() {
        assert!(world.crew.iter().any(|h| h.job == job && !h.east), "{job:?} hired");
    }
    for job in crew::east_jobs(&world.port) {
        assert!(world.crew.iter().any(|h| h.job == job && h.east), "{job:?} hired east");
    }
    // Three reach stackers at each berth by then, and a driver for each.
    assert_eq!(world.crew.iter().filter(|h| h.job == Job::Stacker).count(), 6, "stacker drivers");
    // Once the east berth is open, the owner takes each contract offered,
    // and calling the line's ships in first keeps more of them than not.
    let did = |what: &str| rows.iter().filter(|row| row.3.contains(what)).count();
    assert!(did("take contract") >= 3, "contracts taken");
    assert!(did("contract kept") > did("contract lost"), "contracts kept");
    // The railhead's haulage deals are taken, and some kept.
    assert!(did("take freight") >= 3, "haulage deals taken");
    assert!(did("freight kept") >= 2, "haulage deals kept");
}
