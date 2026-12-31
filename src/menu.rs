//! The menu Esc opens (the engine's A201), as the owner picked it on
//! 2026-12-31: a stack of boxes under the quay crane, a box a row, the
//! spreader holding the one chosen, and the port's board beside them. The port
//! behind them is drawn again, dimmed, without the HUD's words.

use engine::prelude::*;

use crate::scene::{self, pal};
use crate::{CANVAS_H, CANVAS_W, World, training};

/// The board beside the crane, and the plate at its top with the title.
pub const BOARD: Rect = Rect::new(236.0, 28.0, 78.0, 122.0);
const PLATE: f32 = 14.0;
/// The letters in a line of the board.
const LINE: usize = 9;

/// The crane's beam, the middles of its two legs, and the ledge the stack
/// stands on.
const BEAM: Rect = Rect::new(14.0, 6.0, 212.0, 12.0);
const LEGS: [f32; 2] = [23.0, 213.0];
const LEDGE: Rect = Rect::new(14.0, 154.0, 212.0, 5.0);

/// The least height of a box with room for its ribs, castings and shadow, and
/// for the spreader to come down over the foot of the box above.
const TALL: f32 = 22.0;

/// The colors of the title screen and the controls, and where the boxes are.
pub const LOOK: MenuLook = MenuLook {
    font: MenuFont::Pixel,
    back: 0x1a1c2c,
    row: 0x333c57,
    chosen: 0x1d3f6e,
    edge: 0xe8c040,
    ink: 0xf4f6fa,
    dim: 0xd8dee9,
    warn: 0xe8c040,
    rows: Some(MenuRows { at: (40.0, 46.0), wide: 156.0, pitch: 27.0, gap: 1.0, foot: 154.0 }),
};

/// The boxes' paint from the top down, over again past the last: the shade,
/// the side and the light of each.
const PAINT: [[Color; 3]; 4] = [
    [pal::GREEN_DARK, pal::GREEN, pal::GREEN_LIT],
    [Color::hex(0x29366f), Color::hex(0x3b5dc9), pal::SHALLOW],
    [pal::RED_DARK, pal::RED, pal::RED_LIT],
    [pal::IRON_DARK, pal::IRON, pal::IRON_LIT],
];

/// What the board says: the day, the money, and the most the port handles
/// today, boxes once it has the box berth, pallets with the small quay, and
/// boats served before either.
pub fn numbers(world: &World) -> [(&'static str, String); 3] {
    let today = &world.day.stats;
    let work = if world.port.terminal_open() {
        ("Boxes", today.boxes)
    } else if world.port.quay_open() {
        ("Pallets", today.pallets)
    } else {
        ("Boats", today.served)
    };
    [
        ("Day", world.day.number.to_string()),
        ("Money", format!("${}", world.ledger.money)),
        (work.0, work.1.to_string()),
    ]
}

fn block(d: &mut DrawList, x: f32, y: f32, w: f32, h: f32, color: Color) {
    if w > 0.0 && h > 0.0 {
        d.rect(Rect::new(x, y, w, h), color);
    }
}

/// `text` in lines of the board's width.
fn lines(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.len() + 1 + word.len() <= LINE => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// The legs, the beam over them and the ledge under the stack.
fn crane(d: &mut DrawList) {
    for middle in LEGS {
        for y in [1.0, 58.0, 115.0] {
            d.sprite("crane_leg", vec2(middle, y));
        }
    }
    let Rect { x, y, w, h } = BEAM;
    block(d, x, y, w, h, pal::INK);
    block(d, x, y + 1.0, w, 9.0, pal::RED);
    block(d, x, y + 1.0, w, 2.0, pal::RED_LIT);
    block(d, x, y + 8.0, w, 2.0, pal::RED_DARK);
    let mut at = x + 4.0;
    while at + 10.0 < x + w {
        d.line(vec2(at, y + 7.0), vec2(at + 5.0, y + 3.0), pal::RED_DARK);
        d.line(vec2(at + 5.0, y + 3.0), vec2(at + 10.0, y + 7.0), pal::RED_DARK);
        at += 12.0;
    }
    block(d, LEDGE.x, LEDGE.y, LEDGE.w, LEDGE.h, pal::INK);
    block(d, LEDGE.x + 1.0, LEDGE.y + 1.0, LEDGE.w - 2.0, 2.0, pal::IRON);
}

/// A box: its ribs at both ends, its castings, and its row's words on the
/// panel between them.
fn container(d: &mut DrawList, row: &MenuRow, index: usize, lift: f32) {
    let [x, y, w, h] = row.at;
    let y = y - lift;
    let [dark, side, lit] = PAINT[index % PAINT.len()];
    let tall = h >= TALL;
    let (top, foot) = if tall { (2.0, 3.0) } else { (1.0, 1.0) };
    block(d, x, y, w, h, pal::INK);
    block(d, x + 1.0, y + 1.0, w - 2.0, h - 2.0, side);
    block(d, x + 1.0, y + 1.0, w - 2.0, top, lit);
    block(d, x + 1.0, y + h - 1.0 - foot, w - 2.0, foot, dark);

    let (inset, less) = if tall { (4.0, 9.0) } else { (2.0, 4.0) };
    for first in [x + 5.0, x + w - 14.0] {
        for rib in 0..3 {
            let at = first + rib as f32 * 4.0;
            block(d, at, y + inset, 2.0, h - less, dark);
            block(d, at + 2.0, y + inset, 1.0, h - less, lit);
        }
    }
    let panel = if row.chosen { pal::INK } else { dark };
    block(d, x + 17.0, y + inset, w - 34.0, h - less, panel);
    if tall {
        for left in [x, x + w - 4.0] {
            for corner in [y, y + h - 4.0] {
                block(d, left, corner, 4.0, 4.0, pal::HULL_DARK);
                block(d, left + 1.0, corner + 1.0, 2.0, 2.0, pal::INK);
            }
        }
    }

    let ink = if row.chosen { pal::YELLOW } else { pal::HULL_LIT };
    let words = if tall { y + 9.0 - ((26.0 - h) / 2.0).floor() } else { y + ((h - 7.0) / 2.0).ceil() };
    d.text(vec2(x + 22.0, words), &row.words, ink);
    if let Some(value) = &row.value {
        let value = format!("<{value}>");
        d.text(vec2(x + w - 19.0 - value.len() as f32 * 8.0, words), value, ink);
    }
}

/// The trolley on the beam, and the spreader on the box at `row`, its ropes
/// down past the ends of the boxes over it.
fn spreader(d: &mut DrawList, row: &MenuRow, lift: f32) {
    let [x, y, w, h] = row.at;
    let y = y - lift;
    let (hold, thick) = if h >= TALL { (y - 8.0, 6.0) } else { (y - 1.0, 3.0) };
    let (left, wide) = (x - 5.0, w + 10.0);
    for rope in [x - 4.0, x + w + 1.0] {
        block(d, rope, BEAM.bottom(), 3.0, hold - BEAM.bottom(), pal::INK);
        block(d, rope + 1.0, BEAM.bottom(), 1.0, hold - BEAM.bottom(), pal::HULL_DARK);
    }
    block(d, left - 1.0, 14.0, wide + 2.0, 6.0, pal::INK);
    block(d, left, 15.0, wide, 3.0, pal::YELLOW);
    block(d, left, 18.0, wide, 1.0, pal::BRASS);
    block(d, 98.0, 14.0, 40.0, 10.0, pal::INK);
    block(d, 99.0, 15.0, 38.0, 7.0, pal::YELLOW);
    block(d, 99.0, 20.0, 38.0, 2.0, pal::BRASS);

    block(d, left, hold, wide, thick, pal::INK);
    block(d, left + 1.0, hold + 1.0, wide - 2.0, thick - 2.0, pal::YELLOW);
    if h >= TALL {
        block(d, left + 1.0, hold + 4.0, wide - 2.0, 1.0, pal::BRASS);
    }
    // The claws, down on the box's upper corners.
    let claw = if h >= TALL { 13.0 } else { 7.0 };
    for at in [left, x + w - 1.0] {
        block(d, at, hold, 6.0, claw, pal::INK);
        block(d, at + 1.0, hold + 1.0, 4.0, claw - 2.0, pal::YELLOW);
    }
}

/// The board: the title, and under it the numbers, the last of them making
/// room for a note.
fn board(world: &World, menu: &MenuView, d: &mut DrawList) {
    let Rect { x, y, w, h } = BOARD;
    for post in [x + 8.0, x + 66.0] {
        block(d, post, y + h, 4.0, 12.0, pal::INK);
    }
    block(d, x, y, w, h, pal::INK);
    block(d, x + 1.0, y + 1.0, w - 2.0, h - 2.0, pal::NIGHT);
    let title = lines(&menu.title.to_uppercase());
    let plate = PLATE + (title.len().max(1) - 1) as f32 * 9.0;
    block(d, x + 1.0, y + 1.0, w - 2.0, plate, pal::DEEP);
    for (row, line) in title.iter().enumerate() {
        let left = x + ((w - line.len() as f32 * 8.0 + 1.0) / 2.0).floor();
        d.text(vec2(left, y + 5.0 + row as f32 * 9.0), line, pal::YELLOW);
    }

    let note = menu.note.as_ref().map(|(note, warns)| (lines(note), *warns));
    let shown = if note.is_some() { 2 } else { 3 };
    let top = y + plate + 1.0;
    let pitch = if title.len() > 1 { 29.0 } else { 32.0 };
    for (row, (name, value)) in numbers(world).into_iter().take(shown).enumerate() {
        let at = top + 7.0 + row as f32 * pitch;
        d.text(vec2(x + 7.0, at), name, pal::HULL_DARK);
        d.text(vec2(x + w - 6.0 - value.len() as f32 * 8.0, at + 11.0), value, pal::HULL_LIT);
    }
    if let Some((note, warns)) = note {
        let high = note.len() as f32 * 9.0 + 5.0;
        let foot = y + h - 1.0;
        let (ground, ink) = if warns { (pal::YELLOW, pal::INK) } else { (pal::DEEP, pal::HULL_LIT) };
        block(d, x + 1.0, foot - high - 1.0, w - 2.0, 1.0, pal::INK);
        block(d, x + 1.0, foot - high, w - 2.0, high, ground);
        for (row, line) in note.iter().enumerate() {
            d.text(vec2(x + 4.0, foot - high + 3.0 + row as f32 * 9.0), line, ink);
        }
    }
    d.sprite("gull_stand", vec2(x + 35.0, y));
}

pub fn draw(world: &World, menu: &MenuView, d: &mut DrawList) {
    let seen = training::practice(world).or_else(|| training::failed(world)).unwrap_or(world);
    scene::draw(seen, d);
    d.camera(vec2(0.0, 0.0));
    d.rect(Rect::new(0.0, 0.0, CANVAS_W as f32, CANVAS_H as f32), Color::rgba(0, 0, 0, 128));

    crane(d);
    board(world, menu, d);
    let chosen = menu.rows.iter().position(|row| row.chosen);
    // The first box is lifted clear of the stack; one under others has no room.
    let lift = |index: usize, row: &MenuRow| match row.at[3] >= TALL && row.chosen {
        true if index == 0 => 5.0,
        true => 1.0,
        false => 0.0,
    };
    for (index, row) in menu.rows.iter().enumerate() {
        container(d, row, index, lift(index, row));
    }
    if let Some(index) = chosen {
        spreader(d, &menu.rows[index], lift(index, &menu.rows[index]));
    }
}
