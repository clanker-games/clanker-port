//! The port board (M5): Enter opens it and the day waits; its tabs list the
//! day's ships, the crew and what can be built, and the mouse or the keys
//! work it. The summary's buttons open it and start the next day.

mod common;

use common::{A, B, at, check_saves, play, play_until, press};
use engine::prelude::*;
use port::board::{self, Act, Tab, Target};
use port::boat::Phase;
use port::day::{Day, Logged, Stage};
use port::mastery::Job;
use port::port::Project;
use port::{Event, Tuning, World};

const START: Input = Input { start: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };
const RIGHT: Input = Input { right: true, ..Input::NONE };

/// A click on a target of the board or the summary: the button down, then up.
fn click(world: &mut World, target: Target) -> Vec<Event> {
    let at = board::centre(world, target).unwrap_or_else(|| panic!("{target:?} is not on the board"));
    let mut events = press(world, Input { mouse_left: true, pointer: Some(at), ..Input::NONE });
    events.extend(press(world, Input { pointer: Some(at), ..Input::NONE }));
    events
}

fn tab(world: &World) -> Tab {
    world.board.expect("the board is open").tab
}

#[test]
fn enter_opens_the_board_and_the_day_waits_until_it_closes() {
    let mut world = World::new(1, Tuning::default());
    play(&mut world, 600, |_| Input::NONE);
    assert_eq!(press(&mut world, START), [Event::BoardOpened]);
    assert_eq!(tab(&world), Tab::Ships);
    let clock = world.day.clock;
    let boats: Vec<_> = world.boats.iter().map(|b| b.pos).collect();
    play(&mut world, 600, |_| Input::NONE);
    assert_eq!(world.day.clock, clock, "the day waits");
    assert_eq!(world.boats.iter().map(|b| b.pos).collect::<Vec<_>>(), boats);
    assert_eq!(press(&mut world, START), [Event::BoardClosed]);
    play(&mut world, 60, |_| Input::NONE);
    assert_eq!(world.day.clock, clock + 60);
}

/// A morning with the board opened ten seconds in, clicked through its tabs
/// and closed. Kept as out/board.script for
/// `cargo sim run --input "$(cat out/board.script)" --sheet every:60 --frames 900`.
#[test]
fn the_board_script_clicks_through_the_tabs() {
    let world = World::new(1, Tuning::default());
    let mut board_open = world.clone();
    board_open.board = Some(board::Board::open(Tab::Ships));
    let (cx, cy) = board::centre(&board_open, Target::Tab(Tab::Crew)).unwrap();
    let (bx, by) = board::centre(&board_open, Target::Tab(Tab::Build)).unwrap();
    let (xx, xy) = board::centre(&board_open, Target::Close).unwrap();
    let script = format!(
        "wait:600 start:1 wait@{cx},{cy}:30 mouse_left@{cx},{cy}:2 wait@{cx},{cy}:60 \
         mouse_left@{bx},{by}:2 wait@{bx},{by}:60 mouse_left@{xx},{xy}:2 wait@none:120"
    );
    let parsed = Script::parse_inline(&script).expect("the script parses");
    let mut world = world;
    let events = play(&mut world, parsed.len() as u32, |w| parsed.input_at(w.frame));
    assert_eq!(events.iter().filter(|e| **e == Event::BoardOpened).count(), 1);
    assert_eq!(events.iter().filter(|e| **e == Event::BoardClosed).count(), 1);
    assert!(world.board.is_none());
    common::keep_script("board.script", &script);
}

#[test]
fn tabs_turn_with_the_keys_or_a_click_and_close_shuts_it() {
    let mut world = at("board");
    press(&mut world, RIGHT);
    assert_eq!(tab(&world), Tab::Crew);
    press(&mut world, Input::NONE);
    press(&mut world, RIGHT);
    assert_eq!(tab(&world), Tab::Build);
    press(&mut world, Input::NONE);
    press(&mut world, RIGHT);
    assert_eq!(tab(&world), Tab::Day);
    press(&mut world, Input::NONE);
    press(&mut world, RIGHT);
    assert_eq!(tab(&world), Tab::Goals);
    press(&mut world, Input::NONE);
    press(&mut world, RIGHT);
    assert_eq!(tab(&world), Tab::Ships);
    click(&mut world, Target::Tab(Tab::Build));
    assert_eq!(tab(&world), Tab::Build);
    assert_eq!(click(&mut world, Target::Close), [Event::BoardClosed]);
    assert!(world.board.is_none());
    // X closes it too.
    press(&mut world, START);
    press(&mut world, Input::NONE);
    assert_eq!(press(&mut world, B), [Event::BoardClosed]);
}

#[test]
fn the_ships_tab_lists_every_ship_of_the_day() {
    let mut world = at("board");
    world.day.stats.log.push(Logged { name: "Gull".into(), coaster: false, feeder: false, paid: Some(120) });
    let rows = board::rows(&world, Tab::Ships);
    let due = world.day.schedule.len() + world.quay.due.len();
    assert_eq!(rows.len(), world.boats.len() + due + 1);
    // In sight first: the boat at the berth, the next at anchor, then one to
    // call in.
    assert_eq!(rows[0].cells[2].1, "At berth");
    assert_eq!((rows[1].label.as_str(), rows[1].act), ("Next", None));
    let second = world.boats[2].id;
    assert_eq!(rows[2].act, Some(Act::CallIn { coaster: false, id: second }));
    assert!(rows[3].cells[2].1.starts_with("Due "), "{:?}", rows[3]);
    assert_eq!(rows.last().unwrap().cells[2].1, "Paid $120");
}

#[test]
fn a_waiting_boat_called_in_comes_in_next() {
    let mut world = at("board");
    let second = world.boats[2].id;
    let events = click(&mut world, Target::Button(2));
    assert_eq!(events, [Event::CalledIn { ship: second }]);
    let first_waiting = world.boats.iter().find(|b| b.phase == Phase::Waiting).unwrap();
    assert_eq!(first_waiting.id, second);
    // Calling in the one that is next already does nothing.
    assert!(click(&mut world, Target::Button(1)).iter().all(|e| !matches!(e, Event::CalledIn { .. })));
    // Close the board and free the berth: the called-in boat comes in.
    press(&mut world, B);
    world.boats.remove(0);
    let events = play(&mut world, 1, |_| Input::NONE);
    assert!(events.contains(&Event::BoatArriving { boat: second }), "{events:?}");
}

#[test]
fn a_hand_hired_during_the_day_starts_tomorrow() {
    let mut world = World::new(1, Tuning::default());
    world.mastery.done[Job::Lines.index()] = world.tuning.mastery.lines[2];
    press(&mut world, START);
    press(&mut world, Input::NONE);
    press(&mut world, RIGHT);
    assert_eq!(press(&mut world, A), [Event::Hired { job: Job::Lines }]);
    assert!(world.hires.is_empty(), "not on the pier today");
    let rows = board::rows(&world, Tab::Crew);
    assert!(rows[0].detail.ends_with("starts tomorrow."), "{:?}", rows[0].detail);
    assert_eq!(rows[0].label, "Let go");
    // A job not mastered cannot be hired for: its button shows how it is done.
    assert_eq!(rows[1].act, Some(Act::How(Job::Fuel)));
    assert_eq!(rows[1].label, "How?");
    // Close the board, end the day, start the next: the linesman is there.
    press(&mut world, B);
    world.day.schedule.clear();
    world.day.clock = Day::length(&world.tuning);
    play_until(&mut world, 60, |_| Input::NONE, |w| !w.day.working());
    assert_eq!(world.day.stats.wages, 0, "no wage for a day not worked");
    play_until(&mut world, 200, |w| if w.prev_input.a { Input::NONE } else { A }, |w| w.day.working());
    assert_eq!(world.hires.len(), 1);
}

#[test]
fn building_from_the_board_with_the_mouse() {
    let mut world = World::new(1, Tuning::default());
    world.ledger.money = 3000;
    press(&mut world, START);
    click(&mut world, Target::Tab(Tab::Build));
    let rows = board::rows(&world, Tab::Build);
    assert_eq!(rows[0].act, Some(Act::Buy(Project::Quay)));
    assert_eq!(rows[1].act, None, "the dredge waits on the quay");
    let events = click(&mut world, Target::Button(0));
    assert!(events.contains(&Event::BuildStarted { project: Project::Quay }));
    assert_eq!(world.ledger.money, 3000 - world.tuning.build.quay_cost);
    assert_eq!(world.day.stats.built, world.tuning.build.quay_cost);
    assert_eq!(board::rows(&world, Tab::Build)[0].label, "Building");
}

#[test]
fn the_summary_opens_the_board_and_starts_the_next_day() {
    let mut world = at("summary");
    assert!(click(&mut world, Target::NextDay).is_empty(), "not as it opens");
    play(&mut world, 60, |_| Input::NONE);
    assert_eq!(click(&mut world, Target::OpenBoard), [Event::BoardOpened]);
    assert_eq!(tab(&world), Tab::Crew);
    // Z on the board is the board's, not the next day.
    press(&mut world, A);
    assert!(matches!(world.day.stage, Stage::Summary { .. }));
    assert!(world.board.unwrap().how.is_some(), "it opened the job's guide");
    click(&mut world, Target::Close);
    click(&mut world, Target::Close);
    assert!(world.board.is_none());
    let events = click(&mut world, Target::NextDay);
    assert!(events.contains(&Event::DayStarted { day: 2 }), "{events:?}");
}

#[test]
fn a_long_list_scrolls_to_keep_the_pick_in_view() {
    let mut world = at("board");
    for k in 0..12 {
        world.day.stats.log.push(Logged { name: format!("Old {k}"), coaster: false, feeder: false, paid: None });
    }
    let count = board::rows(&world, Tab::Ships).len();
    assert!(count > board::VISIBLE);
    for _ in 0..count - 1 {
        press(&mut world, DOWN);
        press(&mut world, Input::NONE);
    }
    let b = world.board.unwrap();
    assert_eq!(b.pick, count - 1);
    assert_eq!(b.top, count - board::VISIBLE);
    click(&mut world, Target::Up);
    let b = world.board.unwrap();
    assert_eq!(b.top, count - board::VISIBLE - 1);
    assert!(b.pick < b.top + board::VISIBLE);
    // Down past the end stays at the end, and wraps the pick to the top.
    press(&mut world, DOWN);
    press(&mut world, Input::NONE);
    press(&mut world, DOWN);
    let b = world.board.unwrap();
    assert_eq!((b.pick, b.top), (0, 0));
}

#[test]
fn the_day_keeps_a_log_of_every_ship_gone() {
    let mut world = World::new(1, Tuning::default());
    let events = play_until(&mut world, 60 * 60 * 8, port::autopilot::next_input, |w| !w.day.working());
    let s = &world.day.stats;
    assert_eq!(s.log.len() as u32, s.served + s.lost);
    let goals: i64 = events.iter().filter_map(|e| if let Event::GoalMet { reward, .. } = e { Some(*reward) } else { None }).sum();
    assert_eq!(s.log.iter().filter_map(|l| l.paid).sum::<i64>() + goals, s.earned);
}

#[test]
fn the_board_draws_its_rows_and_the_cursor_is_drawn_over_it() {
    for start in ["board", "building", "hiring"] {
        let world = at(start);
        let mut list = DrawList::new();
        world.draw(&mut list);
        let rows = board::rows(&world, world.board.unwrap().tab);
        assert!(list.tagged("board").count() > 0, "{start}");
        assert!(list.tagged("board_button").count() > 0, "{start}");
        let shown = rows.len().min(board::VISIBLE);
        let tagged: std::collections::BTreeSet<u32> =
            list.tagged("board_row").filter_map(|c| c.tag.map(|t| t.id)).collect();
        assert_eq!(tagged.len(), shown, "{start}");
        world.draw_cursor(0, Some((100, 60)), &mut list);
        assert!(list.tagged("cursor").count() > 0);
    }
}

#[test]
fn the_board_hints_fit_on_each_tab() {
    let mut world = at("board");
    for _ in 0..Tab::ALL.len() {
        let hint = port::hud::hint(&world);
        assert!(hint.len() <= 39, "{hint:?}");
        press(&mut world, RIGHT);
        press(&mut world, Input::NONE);
    }
}

#[test]
fn a_day_with_the_board_opened_in_it_still_saves_and_adds_up() {
    let mut world = World::new(2, Tuning::default());
    let mut events = play(&mut world, 3000, port::autopilot::next_input);
    events.extend(press(&mut world, START));
    for input in [RIGHT, Input::NONE, DOWN, Input::NONE, RIGHT, Input::NONE, START] {
        events.extend(press(&mut world, input));
    }
    assert!(world.board.is_none());
    events.extend(play_until(&mut world, 60 * 60 * 8, port::autopilot::next_input, |w| !w.day.working()));
    check_saves(&world, &events);
    assert_eq!(world.ledger.money, world.day.stats.earned - world.day.stats.wages);
}

#[test]
fn the_day_tab_lists_the_days_figures_as_the_port_grows() {
    let mut world = at("board");
    world.day.stats.served = 3;
    world.day.stats.lost = 1;
    world.day.stats.earned = 250;
    let rows = board::rows(&world, Tab::Day);
    let labels: Vec<&str> = rows.iter().map(|r| r.cells[0].1.as_str()).collect();
    assert_eq!(labels, ["Boats", "Earned", "Wages", "Name"], "the pier alone");
    assert_eq!(rows[0].cells[1].1, "served 3");
    assert_eq!(rows[0].cells[2].1, "lost 1");
    assert_eq!(rows[1].cells[1].1, "$250");
    assert!(rows.iter().all(|r| r.act.is_none()), "nothing to press");

    // The grown port has a row for each kind of work.
    let mut full = at("full_port");
    full.day.stats.railed = 4;
    full.day.stats.built = 7000;
    let rows = board::rows(&full, Tab::Day);
    let labels: Vec<&str> = rows.iter().map(|r| r.cells[0].1.as_str()).collect();
    for want in ["Boats", "Coasters", "Pallets", "Ships", "Boxes", "Out", "Earned", "Wages", "Building", "Name"] {
        assert!(labels.contains(&want), "{want} in {labels:?}");
    }
    let out = rows.iter().find(|r| r.cells[0].1 == "Out").unwrap();
    assert_eq!(out.cells[2].1, "rail 4");
    for row in &rows {
        assert!(row.detail.len() <= 39, "{}", row.detail);
        // Each column clear of the next, at 8 px a letter.
        assert!(8.0 + 8.0 * row.cells[0].1.len() as f32 <= row.cells[1].0 - 6.0, "{}", row.cells[0].1);
        assert!(row.cells[1].0 + 8.0 * row.cells[1].1.len() as f32 <= row.cells[2].0 - 4.0, "{}", row.cells[1].1);
    }
    assert_eq!(rows.last().unwrap().cells[1].1, "5 stars");
}

#[test]
fn a_job_not_yet_mastered_shows_its_guide_from_the_crew_tab() {
    let mut world = World::new(1, Tuning::default());
    press(&mut world, START);
    press(&mut world, Input::NONE);
    press(&mut world, RIGHT);
    assert_eq!(tab(&world), Tab::Crew);
    assert_eq!(board::rows(&world, Tab::Crew)[0].label, "How?");
    // Z opens the linesman's guide over the board; the day still waits.
    assert!(press(&mut world, A).is_empty());
    assert_eq!(world.board.unwrap().how, Some(Job::Lines));
    assert_eq!(board::hint(&world.board.unwrap()), "Z or X: back to the board.");
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("guide").count() > 0);
    // The arrows do nothing under it; Z, X or its button close it, back
    // to the board.
    press(&mut world, Input::NONE);
    press(&mut world, RIGHT);
    assert_eq!(world.board.unwrap().how, Some(Job::Lines));
    assert_eq!(tab(&world), Tab::Crew);
    press(&mut world, Input::NONE);
    press(&mut world, B);
    assert_eq!(world.board.unwrap().how, None, "the board stays open");
    press(&mut world, Input::NONE);
    press(&mut world, A);
    assert_eq!(world.board.unwrap().how, Some(Job::Lines));
    click(&mut world, Target::Close);
    assert_eq!(world.board.unwrap().how, None);
    assert_eq!(tab(&world), Tab::Crew);
}

#[test]
fn every_job_has_a_guide_that_fits_its_card_and_says_what_counts() {
    use port::mastery::GUIDE_WIDTH;
    for job in Job::ALL {
        let lines = job.guide();
        assert!((3..=6).contains(&lines.len()), "{job:?}");
        for line in lines {
            assert!(line.len() <= GUIDE_WIDTH, "{job:?}: {line:?} is {} characters", line.len());
        }
        assert_eq!(lines.iter().filter(|l| l.starts_with("Counts:")).count(), 1, "{job:?}");
    }
}
