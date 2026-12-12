//! The welcome card (M38): the game's name and its keys on the first
//! morning of a new game, gone once you walk.

mod common;

use common::{at, play};
use engine::prelude::*;
use port::layout::WORKER_START;

fn card(world: &port::World) -> usize {
    let mut list = DrawList::new();
    world.draw(&mut list);
    list.tagged("welcome").count()
}

#[test]
fn a_new_game_opens_on_the_welcome_card() {
    let world = at("pier");
    assert!(port::hud::welcome_shown(&world));
    assert!(card(&world) > 0);
}

#[test]
fn walking_puts_the_card_away() {
    let mut world = at("pier");
    play(&mut world, 10, |_| Input { right: true, ..Input::NONE });
    assert_ne!(world.worker.pos, WORKER_START);
    assert_eq!(card(&world), 0);
}

#[test]
fn the_card_goes_by_itself_if_you_stand_still() {
    let mut world = at("pier");
    play(&mut world, port::seconds(21.0), |_| Input::NONE);
    assert_eq!(card(&world), 0);
}

#[test]
fn no_other_start_shows_it() {
    for start in port::scenarios::NAMES {
        assert_eq!(card(&at(start)), 0, "{start}");
    }
}

#[test]
fn its_lines_fit_inside_the_card() {
    for line in port::hud::WELCOME {
        assert!(line.len() <= 28, "{line}");
    }
}
