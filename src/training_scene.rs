//! Drawing the training shed (M42): the hut on the pier, the
//! shed's cards over the waiting port, the bars over a practice, and the
//! arrows that point the way to the shed and to a job just learned.

use engine::prelude::*;

use crate::World;
use crate::courses;
use crate::layout::training::{DOOR, SHED};
use crate::mastery::Job;
use crate::scene::pal;
use crate::training::{self, ROWS, Stage};

const W: f32 = CANVAS_W as f32;
const H: f32 = CANVAS_H as f32;

/// The panel the shed's cards are drawn on: the port board's.
const PANEL: Rect = crate::board::PANEL;

/// How far down the arrows keep off the bars along a practice's top.
const BARS: f32 = 17.0;

/// The arrows: the hint bar's yellow, kept clear of the bars.
const STYLE: MarkerStyle = MarkerStyle { color: pal::YELLOW, shadow: pal::INK, margin: 14.0, tag: ("marker", 0) };

/// The hut: weatherboard walls under a green roof, a door, and a chalkboard
/// by it; a lamp over the door blinks while a course waits.
pub fn shed(world: &World, d: &mut DrawList) {
    let s = SHED;
    d.rect(Rect::new(s.x + 3.0, s.y + 3.0, s.w, s.h), pal::INK).blend(Blend::Darker);
    // The roof, seen from above, its ridge along the middle.
    let roof = Rect::new(s.x, s.y, s.w, 10.0);
    d.rect(roof, pal::GREEN_DARK).tag("training_shed", 0);
    let mut x = s.x + 3.0;
    while x < s.right() - 1.0 {
        d.line(vec2(x, s.y + 1.0), vec2(x, s.y + 8.0), pal::GREEN).tag("training_shed", 0);
        x += 6.0;
    }
    d.line(vec2(s.x, s.y + 5.0), vec2(s.right() - 1.0, s.y + 5.0), pal::GREEN_LIT).tag("training_shed", 0);
    // The front wall facing the yard.
    let wall = Rect::new(s.x + 1.0, s.y + 10.0, s.w - 2.0, s.h - 10.0);
    d.rect(wall, pal::PLANK).tag("training_shed", 1);
    let mut y = wall.y + 3.0;
    while y < wall.bottom() {
        d.line(vec2(wall.x, y), vec2(wall.right() - 1.0, y), pal::PLANK_DARK).tag("training_shed", 1);
        y += 3.0;
    }
    d.rect_outline(Rect::new(s.x, s.y, s.w, s.h), pal::INK).tag("training_shed", 1);
    // The door, in the middle of the front.
    let door = Rect::new(DOOR.x - 4.0, s.bottom() - 10.0, 8.0, 10.0);
    d.rect(door, pal::NIGHT).tag("training_door", 0);
    d.rect(Rect::new(door.right() - 3.0, door.y + 5.0, 1.0, 1.0), pal::YELLOW).tag("training_door", 0);
    // The chalkboard left of the door: lines of a lesson in chalk.
    let board = Rect::new(s.x + 5.0, s.y + 12.0, 14.0, 8.0);
    d.rect(board, pal::IRON_DARK).tag("training_board", 0);
    d.rect_outline(board, pal::PLANK_LIT).tag("training_board", 0);
    for (k, w) in [8.0, 10.0, 6.0].into_iter().enumerate() {
        d.line(vec2(board.x + 2.0, board.y + 2.0 + 2.0 * k as f32), vec2(board.x + 1.0 + w, board.y + 2.0 + 2.0 * k as f32), pal::FOAM)
            .tag("training_board", 1);
    }
    // A window right of the door.
    let window = Rect::new(s.right() - 16.0, s.y + 12.0, 10.0, 6.0);
    d.rect(window, pal::DEEP).tag("training_shed", 2);
    d.rect_outline(window, pal::PLANK_LIT).tag("training_shed", 2);
    // The lamp over the door, blinking while a course waits.
    let waiting = !training::waiting(world).is_empty();
    let lit = waiting && (world.frame / 30).is_multiple_of(2);
    let lamp = if lit { pal::YELLOW } else { pal::IRON };
    d.rect(Rect::new(DOOR.x - 1.0, door.y - 3.0, 3.0, 2.0), lamp).tag("training_lamp", u32::from(waiting));
}

/// The arrow: in a practice, at its step's place in the practice; with the
/// shed shut, at the shed while a course waits, else at a job just learned.
pub fn marker(world: &World, d: &mut DrawList) {
    if let Some(shed) = &world.training.open {
        if let Stage::Practice { job, world: p, step, age } = &shed.stage {
            let course = courses::course(*job);
            if let Some(marker) = course.steps.get(*step).and_then(|s| (s.marker)(p)) {
                d.camera(vec2(p.camera_x(), p.camera_y()));
                // Clear of the bars along the top: a place up under them is
                // pointed at from just below.
                let view = Rect::new(p.camera_x(), p.camera_y() + BARS, W, H - BARS);
                marker.draw(view, *age, &STYLE, d);
            }
        }
        return;
    }
    if let Some(at) = training::pointing_at(world) {
        let view = Rect::new(world.camera_x(), world.camera_y(), W, H);
        d.camera(vec2(view.x, view.y));
        Marker::Over(at).draw(view, world.frame as u32, &STYLE, d);
    }
}

/// Over a practice: a band along the top naming the course, in place of the
/// port's money and clock, and the step to do above the hint line.
pub fn practice_bars(world: &World, d: &mut DrawList) {
    let Some(shed) = &world.training.open else { return };
    let Stage::Practice { job, world: p, step, age } = &shed.stage else { return };
    d.camera(Vec2::ZERO);
    d.rect(Rect::new(0.0, 0.0, W, 11.0), pal::GREEN_DARK).tag("training_bar", 0);
    d.rect(Rect::new(0.0, 10.0, W, 1.0), pal::INK).tag("training_bar", 0);
    d.text(vec2(4.0, 2.0), format!("TRAINING: {}", job.name().to_uppercase()), pal::YELLOW).tag("training_bar", 1);
    let stop = "Enter: stop";
    d.text(vec2(W - 4.0 - 8.0 * stop.len() as f32, 2.0), stop, pal::FOAM).tag("training_bar", 1);
    let line = format!("{}/{} {}", step + 1, courses::course(*job).steps.len(), training::step_line(*job, p, *step));
    d.rect(Rect::new(0.0, H - 22.0, W, 11.0), pal::NIGHT).tag("training_step", 0);
    d.text(vec2(4.0, H - 20.0), &line, pal::YELLOW).tag("training_step", 1);
    // A step that has gone on a long while: say how to start over.
    if *age >= training::STUCK {
        let line = "Stuck? Enter, then Z: start over.";
        d.rect(Rect::new(0.0, H - 33.0, W, 11.0), pal::NIGHT).tag("training_stuck", 0);
        d.text(vec2(4.0, H - 31.0), line, pal::FOAM).tag("training_stuck", 1);
    }
}

/// The shed's card over the waiting port: the list, a course's card, or a
/// course passed.
pub fn card(world: &World, d: &mut DrawList) {
    let Some(shed) = &world.training.open else { return };
    d.camera(Vec2::ZERO);
    let title = match &shed.stage {
        Stage::List => "TRAINING SHED".to_string(),
        Stage::Brief { job } => format!("{} COURSE", job.name().to_uppercase()),
        Stage::Passed { .. } => "COURSE PASSED".to_string(),
        Stage::Failed { .. } => "NOT CLEAN THIS TIME".to_string(),
        Stage::Practice { .. } => return,
    };
    frame(&title, d);
    match &shed.stage {
        Stage::List => list(world, shed.pick, d),
        Stage::Brief { job } => brief(*job, d),
        Stage::Passed { job, first, .. } => passed(*job, *first, training::waiting(world).first().copied(), d),
        Stage::Failed { why, .. } => failed(why, d),
        Stage::Practice { .. } => {}
    }
}

fn frame(title: &str, d: &mut DrawList) {
    d.rect(Rect::new(0.0, 11.0, W, H - 22.0), pal::INK).blend(Blend::Darker).tag("training_card", 0);
    d.rect(Rect::new(PANEL.x + 2.0, PANEL.y + 2.0, PANEL.w, PANEL.h), pal::INK).blend(Blend::Darker).tag("training_card", 0);
    d.rect(PANEL, pal::INK).tag("training_card", 0);
    d.rect(Rect::new(PANEL.x + 1.0, PANEL.y + 1.0, PANEL.w - 2.0, 11.0), pal::GREEN_DARK).tag("training_card", 0);
    d.rect_outline(PANEL, pal::IRON_DARK).tag("training_card", 0);
    d.rect_outline(Rect::new(PANEL.x + 1.0, PANEL.y + 1.0, PANEL.w - 2.0, PANEL.h - 2.0), pal::PLANK).tag("training_card", 0);
    d.text(vec2(8.0, 15.0), title, pal::YELLOW).tag("training_card", 1);
    let note = "Day paused";
    d.text(vec2(PANEL.right() - 6.0 - 8.0 * note.len() as f32, 15.0), note, pal::YARD_LIT).tag("training_card", 1);
}

/// Where row `k` of the list is drawn.
pub fn row_rect(k: usize) -> Rect {
    let (col, row) = (k / ROWS, k % ROWS);
    Rect::new(8.0 + 154.0 * col as f32, 30.0 + 11.0 * row as f32, 150.0, 10.0)
}

fn list(world: &World, pick: usize, d: &mut DrawList) {
    let jobs = world.port.jobs();
    for (k, job) in jobs.iter().enumerate() {
        let r = row_rect(k);
        if k == pick {
            d.rect(r, pal::NIGHT).tag("training_pick", k as u32);
            d.rect(Rect::new(r.x, r.y, 2.0, r.h), pal::YELLOW).tag("training_pick", k as u32);
        }
        let known = world.training.knows(*job);
        d.text(vec2(r.x + 5.0, r.y + 1.0), job.name(), if known { pal::HULL_LIT } else { pal::FOAM }).tag("training_row", k as u32);
        let (mark, color) = if known { ("done", pal::GREEN) } else { ("NEW", pal::YELLOW) };
        d.text(vec2(r.right() - 4.0 - 8.0 * mark.len() as f32, r.y + 1.0), mark, color).tag("training_row", k as u32);
    }
    let detail = match jobs.get(pick) {
        Some(job) if !world.training.knows(*job) => "New: learn it before you work it.",
        Some(_) => "Learned. Take it again any time.",
        None => "",
    };
    d.text(vec2(8.0, PANEL.bottom() - 14.0), detail, pal::HULL_LIT).tag("training_card", 2);
}

fn brief(job: Job, d: &mut DrawList) {
    for (k, line) in job.guide().iter().enumerate() {
        d.text(vec2(10.0, 30.0 + 10.0 * k as f32), *line, pal::HULL_LIT).tag("training_guide", k as u32);
    }
    let y = 30.0 + 10.0 * job.guide().len() as f32 + 8.0;
    d.text(vec2(10.0, y), "In practice, the day stands still.", pal::FOAM).tag("training_card", 2);
    d.text(vec2(10.0, y + 10.0), "Do it once cleanly to pass.", pal::FOAM).tag("training_card", 2);
    d.text(vec2(10.0, PANEL.bottom() - 26.0), "Where it is done:", pal::YARD_LIT).tag("training_card", 3);
    d.text(vec2(10.0, PANEL.bottom() - 16.0), training::whereabouts(job), pal::YELLOW).tag("training_card", 3);
}

fn failed(why: &str, d: &mut DrawList) {
    d.text(vec2(10.0, 34.0), why, pal::HULL_LIT).tag("training_failed", 0);
    d.text(vec2(10.0, 45.0), "This practice can't pass now.", pal::HULL_LIT).tag("training_failed", 1);
    d.text(vec2(10.0, 67.0), "Z: try again from the start.", pal::YELLOW).tag("training_failed", 2);
    d.text(vec2(10.0, 78.0), "X: back to the course card.", pal::FOAM).tag("training_failed", 3);
}

fn passed(job: Job, first: bool, next: Option<Job>, d: &mut DrawList) {
    let lines: Vec<String> = if first {
        let then = match next {
            Some(next) => format!("Next: the {} course.", next.name()),
            None => "An arrow shows the way there.".to_string(),
        };
        vec![
            format!("{} work is yours now.", job.hand_name()),
            "It counts as your first clean one.".to_string(),
            String::new(),
            "Find it at".to_string(),
            training::whereabouts(job).to_string(),
            then,
        ]
    } else {
        vec![format!("{}: done cleanly again.", job.name()), "Practice keeps it sharp.".to_string()]
    };
    for (k, line) in lines.iter().enumerate() {
        let color = if k == 4 { pal::YELLOW } else { pal::HULL_LIT };
        d.text(vec2(10.0, 34.0 + 11.0 * k as f32), line, color).tag("training_passed", k as u32);
    }
}
