//! Goals (M35): a ladder of goals from the first rope to the whole port,
//! one at a time, each paying a bonus when met.

mod common;

use common::{at, play, play_until, press};
use engine::prelude::*;
use port::autopilot::next_input;
use port::board::{self, Tab};
use port::goals::{self, Goal};
use port::mastery::Job;
use port::port::Project;
use port::{Event, Tuning, World, seconds};

const RIGHT: Input = Input { right: true, ..Input::NONE };

#[test]
fn names_and_lines_fit_the_screen() {
    for goal in Goal::ALL {
        assert!(goal.name().len() <= 18, "{goal:?}");
        assert!(goal.how().len() <= 39, "{goal:?}");
        assert!(goal.reward() > 0);
        assert!(format!("Goal met: {}! +${}", goal.name(), goal.reward()).len() <= 39, "{goal:?}");
    }
    let rewards: Vec<i64> = Goal::ALL.iter().map(|g| g.reward()).collect();
    assert!(rewards.windows(2).all(|w| w[0] <= w[1]), "bonuses grow up the ladder: {rewards:?}");
}

#[test]
fn a_new_port_starts_on_the_first_goal_and_the_pier_says_so() {
    let mut world = World::new(1, Tuning::default());
    assert_eq!(goals::current(&world), Some(Goal::TieOff));
    // Once the pier's courses are passed at the training shed.
    world.training = port::training::Training::pier_known();
    world.worker.pos = port::layout::PIER_HOME;
    assert_eq!(port::hud::hint(&world), "Next goal: Tie off a boat.");
}

#[test]
fn the_first_visits_meet_the_first_three_goals_one_at_a_time() {
    let mut world = World::new(1, Tuning::default());
    let events = play_until(&mut world, 60 * 600, next_input, |w| w.port.goals >= 3);
    let met: Vec<u32> = events.iter().filter_map(|e| if let Event::GoalMet { goal, .. } = e { Some(*goal) } else { None }).collect();
    assert_eq!(met, [0, 1, 2]);
    assert_eq!(goals::current(&world), Some(Goal::Hire));
    let paid: i64 = events.iter().filter_map(|e| if let Event::Paid { amount, .. } = e { Some(*amount) } else { None }).sum();
    assert_eq!(world.ledger.money, paid + 150);
    assert!(events.iter().any(|e| matches!(e, Event::GoalMet { goal: 0, reward: 50 })));
}

#[test]
fn a_goal_already_met_is_ticked_off_at_once_and_pays() {
    let mut world = at("gate");
    world.port.goals = 4;
    assert_eq!(goals::current(&world), Some(Goal::Quay));
    let money = world.ledger.money;
    let events = play(&mut world, 1, |_| Input::NONE);
    assert!(events.contains(&Event::GoalMet { goal: 4, reward: 200 }));
    assert_eq!(world.ledger.money, money + 200);
    assert_eq!(world.port.goals, 5);
    assert_eq!(world.toast.as_ref().map(|t| t.text.as_str()), Some("Goal met: Build the quay! +$200"));
    // The next is the coaster's locks, not met yet: it waits.
    let events = play(&mut world, 5, |_| Input::NONE);
    assert!(!events.iter().any(|e| matches!(e, Event::GoalMet { .. })));
}

#[test]
fn goals_wait_while_the_board_is_open_or_the_day_is_over() {
    let mut world = at("goals");
    world.mastery.done[Job::Stacker.index()] = 6;
    play(&mut world, 3, |_| Input::NONE);
    assert_eq!(world.port.goals, 15, "the board is open");
    world.board = None;
    play(&mut world, 1, |_| Input::NONE);
    assert_eq!(world.port.goals, 16);
}

#[test]
fn progress_counts_the_ports_own_records() {
    let mut world = at("gate");
    assert_eq!(Goal::Trucks.progress(&world), (0, 6));
    world.mastery.done[Job::Stacker.index()] = 4;
    assert_eq!(Goal::Trucks.progress(&world), (4, 6));
    assert!(Goal::Gate.met(&world));
    assert!(!Goal::East.met(&world));
    let (built, all) = Goal::Everything.progress(&world);
    assert_eq!(all, Project::ALL.len() as u32);
    assert!(built < all);
    assert!(Goal::Everything.met(&at("full_port")));
}

#[test]
fn the_goals_tab_ticks_what_is_met_and_shows_how_far_the_next_is() {
    let world = at("goals");
    let rows = board::rows(&world, Tab::Goals);
    assert_eq!(rows.len(), Goal::ALL.len());
    assert_eq!(rows[0].cells[3].1, "Done");
    assert_eq!(rows[14].cells[3].1, "Done");
    assert_eq!(rows[15].cells[1].1, "Load 6 trucks");
    assert_eq!(rows[15].cells[3].1, "2/6");
    assert_eq!(rows[16].cells[3].1, "");
    assert_eq!(rows[15].detail, Goal::Trucks.how());
    assert!(rows.iter().all(|r| r.act.is_none()));
}

#[test]
fn the_goals_tab_comes_after_the_day_tab() {
    let mut world = at("board");
    for _ in 0..4 {
        press(&mut world, RIGHT);
        press(&mut world, Input::NONE);
    }
    assert_eq!(world.board.unwrap().tab, Tab::Goals);
    assert_eq!(board::hint(&world.board.unwrap()), "One goal at a time. Left/right: tab.");
    let rects: Vec<(i32, i32)> = Tab::ALL.iter().map(|t| board::centre(&world, board::Target::Tab(*t)).unwrap()).collect();
    assert!(rects.windows(2).all(|w| w[0].0 < w[1].0));
    let close = board::centre(&world, board::Target::Close).unwrap();
    assert!(rects.last().unwrap().0 + 23 < close.0 - 27, "the last tab clears Close");
}

#[test]
fn goals_are_kept_in_a_save() {
    let mut world = at("goals");
    world.board = None;
    play(&mut world, seconds(1.0), |_| Input::NONE);
    let save = world.save().unwrap();
    let loaded = World::load(7, Tuning::default(), &save).unwrap();
    assert_eq!(loaded.port.goals, world.port.goals);
}
