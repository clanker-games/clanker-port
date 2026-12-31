//! The menu Esc opens, boxes under the crane (the engine's A201).

mod common;

use common::at;
use engine::prelude::*;
use port::{World, menu, training};

fn drawn(world: &World, view: &MenuView) -> DrawList {
    let mut d = DrawList::new();
    world.draw_menu(0, view, &mut d);
    d
}

/// Every word the menu draws over the port, and the box its letters fill.
fn words(d: &DrawList) -> Vec<(String, Rect)> {
    let over = d.commands().iter().rposition(|command| matches!(command.op, Op::Camera { .. })).unwrap();
    (d.commands()[over..].iter())
        .filter_map(|command| match &command.op {
            // The last column of a letter is its gap.
            Op::Text { pos, text, .. } => Some((text.clone(), Rect::new(pos.x, pos.y, text.len() as f32 * 8.0 - 1.0, 7.0))),
            _ => None,
        })
        .collect()
}

#[test]
fn every_word_is_on_its_box_or_the_board_with_any_number_of_rows() {
    let world = at("crane_load");
    let rows = World::MENU.rows.unwrap();
    for (count, chosen) in (1..=8).flat_map(|count| (0..count).map(move |chosen| (count, chosen))) {
        for (title, note) in [
            ("Paused", None),
            ("Settings", Some("Unsaved play is lost")),
            ("The match goes on", Some("Saved")),
            ("Paused by player 2", Some("Unsaved play is lost")),
        ] {
            let all = (0..count)
                .map(|row| match row {
                    1 => ("Effects".to_string(), Some("off".to_string())),
                    2 => ("Sound".to_string(), Some("100%".to_string())),
                    _ => ("Quit to title".to_string(), None),
                })
                .collect();
            let note = note.map(|note| (note.to_string(), note.starts_with("Unsaved")));
            let view = menu_view(&rows, title, all, chosen, note.clone());
            let all = words(&drawn(&world, &view));
            for (index, (text, on)) in all.iter().enumerate() {
                let on_row = view.rows.iter().any(|row| {
                    // The first box, chosen, is lifted off the stack.
                    let [x, y, w, h] = row.at;
                    Rect::new(x + 17.0, y - 5.0, w - 34.0, h + 5.0).contains_rect(*on)
                });
                let on_board = menu::BOARD.contains_rect(*on);
                assert!(on_row || on_board, "{count} rows, {title}: `{text}` is off its place at {on:?}");
                for (other, beside) in &all[..index] {
                    assert!(!on.overlaps(*beside), "{count} rows, {title}: `{text}` is over `{other}`");
                }
            }
            let board: Vec<&str> = (all.iter())
                .filter(|(_, on)| menu::BOARD.contains_rect(*on))
                .map(|(text, _)| text.as_str())
                .collect();
            let board = board.join(" ");
            assert!(board.contains(&title.to_uppercase()), "{board}");
            assert!(note.is_none_or(|(note, _)| board.contains(&note)), "{board}");
        }
    }
}

#[test]
fn the_board_has_the_days_own_numbers() {
    let mut world = at("crane_load");
    world.day.number = 12;
    world.ledger.money = 4820;
    world.day.stats.boxes = 11;
    let of = |a: &str, b: &str, c: (&'static str, &str)| {
        [("Day", a.to_string()), ("Money", b.to_string()), (c.0, c.1.to_string())]
    };
    assert_eq!(menu::numbers(&world), of("12", "$4820", ("Boxes", "11")));
    let all = words(&drawn(&world, &menu_of(&world, 0, false).unwrap()));
    for number in ["12", "$4820", "11"] {
        assert!(all.iter().any(|(text, _)| text == number), "{number} is not on the board");
    }

    // A port with no box berth counts what it does work.
    let mut quay = at("quay");
    quay.day.stats.pallets = 5;
    assert_eq!(menu::numbers(&quay)[2], ("Pallets", "5".to_string()));
    let mut pier = at("moored");
    pier.day.stats.served = 3;
    assert_eq!(menu::numbers(&pier)[2], ("Boats", "3".to_string()));
}

/// The port shows behind the menu with none of the HUD's words, a practice's
/// own port while one is under way.
#[test]
fn behind_the_menu_is_the_port_without_its_hud() {
    let world = at("crane_load");
    let view = menu_of(&world, 0, false).unwrap();
    assert_eq!(drawn(&world, &view).tagged("hud").count(), 0);
    let camera = |d: &DrawList| {
        d.commands().iter().find_map(|command| match command.op {
            Op::Camera { pos } => Some(pos),
            _ => None,
        })
    };
    let course = at("course");
    let practice = training::practice(&course).expect("a practice is under way");
    let mut own = DrawList::new();
    port::scene::draw(practice, &mut own);
    let shown = camera(&drawn(&course, &view));
    assert_eq!(shown, camera(&own));
    assert_ne!(shown, camera(&drawn(&world, &view)));
}
