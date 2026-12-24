//! The training shed (M42), on the pier from the first morning. A job you have not worked before must be learned there before you can do
//! it: the shed lists a course for each job the port has, and a course is a
//! practice of its own, a copy of the port set up for that job, where you
//! are walked through it step by step until you have done it once cleanly.
//! While the shed is open, card or practice, the port's day waits: its
//! clock, its boats and its hands all stand still.
//!
//! Passing a course counts as the job's first clean work, and an arrow then
//! points the way to where the job is done until you have been there.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::courses::{self, Course};
use crate::day::Stage as DayStage;
use crate::layout::training::DOOR;
use crate::mastery::Job;
use crate::worker::Hands;
use crate::{Event, Tuning, World, seconds};

/// The seed every practice starts from, so a course is the same each time.
pub const SEED: u64 = 42;

/// How near the door you must stand to go in.
pub const DOOR_REACH: f32 = 10.0;

/// How near a job's place counts as having found it, and as standing at it
/// untrained.
pub const FOUND_REACH: f32 = 24.0;

/// What you have learned, and the shed while it is open.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Training {
    /// The jobs whose course you have passed. A new game starts with none,
    /// so the pier's three are learned before the first boat; a start made
    /// for testing knows every job.
    pub passed: Vec<Job>,
    /// Jobs passed whose place you have not been to since: an arrow points
    /// the way to the first.
    pub unvisited: Vec<Job>,
    /// The shed, while you are in it.
    pub open: Option<Shed>,
}

impl Default for Training {
    fn default() -> Self {
        Training { passed: Job::ALL.to_vec(), unvisited: Vec::new(), open: None }
    }
}

impl Training {
    /// A new game: no job known yet.
    pub fn new_game() -> Training {
        Training { passed: Vec::new(), ..Training::default() }
    }

    /// A port that knows the pier's jobs and no more: a new game once its
    /// three courses are passed.
    pub fn pier_known() -> Training {
        Training { passed: Job::PIER.to_vec(), ..Training::default() }
    }

    pub fn knows(&self, job: Job) -> bool {
        self.passed.contains(&job)
    }
}

/// The shed while you are in it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shed {
    /// The row picked on the list: an index into the port's jobs.
    pub pick: usize,
    pub stage: Stage,
}

/// Where you are in the shed.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Stage {
    /// The list of courses.
    List,
    /// A course's card: how the job is done, before its practice.
    Brief { job: Job },
    /// The practice under way: its own world, the step shown and the steps
    /// since it showed.
    Practice { job: Job, world: Box<World>, step: usize, age: u32 },
    /// Just passed, `since` steps ago.
    Passed { job: Job, first: bool, since: u32 },
    /// The practice can no longer be passed, `why`, `since` steps ago: held
    /// still under a card that offers it again.
    Failed { job: Job, world: Box<World>, why: String, since: u32 },
}

/// Steps on one step of a practice before the step line says how to start
/// it over.
pub const STUCK: u32 = 60 * 60;

/// The jobs the port has that you have not yet learned.
pub fn waiting(world: &World) -> Vec<Job> {
    world.port.jobs().into_iter().filter(|job| !world.training.knows(*job)).collect()
}

/// The shed is built: it stands on the pier from the first morning.
pub fn built(_world: &World) -> bool {
    true
}

/// You stand at the shed's door with your hands free, the day under way.
pub fn at_door(world: &World) -> bool {
    built(world)
        && world.training.open.is_none()
        && world.board.is_none()
        && matches!(world.day.stage, DayStage::Working)
        && world.worker.hands == Hands::Empty
        && world.worker.near(DOOR, DOOR_REACH)
}

/// Goes in at the door.
pub fn open(world: &mut World, events: &mut Vec<Event>) {
    let jobs = world.port.jobs();
    let pick = jobs.iter().position(|job| !world.training.knows(*job)).unwrap_or(0);
    world.training.open = Some(Shed { pick, stage: Stage::List });
    events.push(Event::ShedOpened);
}

/// The practice under way, if any.
pub fn practice(world: &World) -> Option<&World> {
    match &world.training.open.as_ref()?.stage {
        Stage::Practice { world, .. } => Some(world),
        _ => None,
    }
}

/// A practice that went wrong, held still under its card.
pub fn failed(world: &World) -> Option<&World> {
    match &world.training.open.as_ref()?.stage {
        Stage::Failed { world, .. } => Some(world),
        _ => None,
    }
}

/// A practice of `job`'s course: its start, set up.
pub fn practice_of(job: Job, tuning: &Tuning) -> World {
    let course = courses::course(job);
    let tuning = Tuning { start: course.start.to_string(), ..tuning.clone() };
    let mut world = World::new(SEED, tuning);
    (course.setup)(&mut world);
    // Its day is long enough to think in: it never closes on a trainee.
    world.tuning.day.seconds = LONG_DAY;
    // A practice is never saved.
    world.dawn = None;
    world
}

/// Seconds in a practice's day.
const LONG_DAY: f32 = 3600.0;

/// Seconds a slip's word stays up.
const SLIP: f32 = 4.0;

/// A step with the shed open: the port's day waits. On the list, up and
/// down pick a course, Z opens its card and X leaves; on a card Z starts
/// the practice and X goes back; in the practice Enter stops it. A practice
/// that can no longer be passed stops by itself: Z starts it again, X or
/// Enter goes back to the card.
pub fn step(world: &mut World, input: &Input, newly: Input, events: &mut Vec<Event>) {
    let Some(mut shed) = world.training.open.take() else { return };
    let jobs = world.port.jobs();
    let mut close = false;
    shed.stage = match shed.stage {
        Stage::List => {
            let n = jobs.len().max(1);
            if newly.down {
                shed.pick = (shed.pick + 1) % n;
            } else if newly.up {
                shed.pick = (shed.pick + n - 1) % n;
            } else if newly.right && shed.pick + ROWS < n {
                shed.pick += ROWS;
            } else if newly.left && shed.pick >= ROWS {
                shed.pick -= ROWS;
            }
            if newly.b || newly.start {
                close = true;
                Stage::List
            } else if newly.a && let Some(job) = jobs.get(shed.pick) {
                events.push(Event::CardOpened);
                Stage::Brief { job: *job }
            } else {
                Stage::List
            }
        }
        Stage::Brief { job } => {
            if newly.a {
                events.push(Event::CourseStarted { job });
                let p = practice_of(job, &world.tuning);
                Stage::Practice { job, world: Box::new(p), step: 0, age: 0 }
            } else if newly.b || newly.start {
                events.push(Event::CardOpened);
                Stage::List
            } else {
                Stage::Brief { job }
            }
        }
        Stage::Practice { job, world: mut p, mut step, mut age } => {
            if newly.start {
                events.push(Event::CardOpened);
                Stage::Brief { job }
            } else {
                let from = events.len();
                let course = courses::course(job);
                practise(course, &mut p, input, events);
                let spoilt = events[from..].iter().find_map(course.spoils);
                let next = shown(course, &p, step);
                if next != step {
                    step = next;
                    age = 0;
                } else {
                    age += 1;
                }
                if courses::passed(&p, job) {
                    let first = !world.training.knows(job);
                    pass(world, job, first, events);
                    Stage::Passed { job, first, since: 0 }
                } else if let Some(why) = spoilt.or_else(|| courses::failed(&p, job)) {
                    events.push(Event::CourseFailed { job });
                    Stage::Failed { job, world: p, why: why.to_string(), since: 0 }
                } else {
                    Stage::Practice { job, world: p, step, age }
                }
            }
        }
        Stage::Failed { job, world: p, why, since } => {
            if since >= seconds(0.5) && newly.a {
                events.push(Event::CourseStarted { job });
                Stage::Practice { job, world: Box::new(practice_of(job, &world.tuning)), step: 0, age: 0 }
            } else if since >= seconds(0.5) && (newly.b || newly.start) {
                events.push(Event::CardOpened);
                Stage::Brief { job }
            } else {
                Stage::Failed { job, world: p, why, since: since + 1 }
            }
        }
        Stage::Passed { job, first, since } => {
            let next = jobs.iter().copied().find(|j| !world.training.knows(*j));
            if since >= seconds(0.5) && newly.a && let Some(next) = next {
                // Another course waits: straight on to its card.
                events.push(Event::CardOpened);
                shed.pick = jobs.iter().position(|j| *j == next).unwrap_or(shed.pick);
                Stage::Brief { job: next }
            } else if since >= seconds(0.5) && (newly.a || (next.is_some() && newly.b)) {
                // Back to work: Z with nothing left to learn, X with more.
                close = true;
                Stage::List
            } else if since >= seconds(0.5) && newly.b {
                // More courses, to take again.
                events.push(Event::CardOpened);
                Stage::List
            } else {
                Stage::Passed { job, first, since: since + 1 }
            }
        }
    };
    if close {
        events.push(Event::ShedClosed);
    } else {
        world.training.open = Some(shed);
    }
}

/// The rows of the list's first column, before the second.
pub const ROWS: usize = 10;

/// The step to show: the one after the latest whose test holds, so a step
/// done early skips those before it, and one undone, such as a box set down
/// roughly that must be picked again, shows again.
fn shown(course: &Course, p: &World, _step: usize) -> usize {
    let last = course.steps.len().saturating_sub(1);
    (0..course.steps.len()).rev().find(|k| (course.steps[*k].done)(p)).map_or(0, |k| (k + 1).min(last))
}

/// The line over a practice: what its step asks, or, with something in hand
/// that has no part in it, to be rid of that first.
pub fn step_line(job: Job, p: &World, step: usize) -> &'static str {
    let on_foot = matches!(
        job,
        Job::Lines
            | Job::Fuel
            | Job::Stores
            | Job::Lashing
            | Job::Reefer
            | Job::Customs
            | Job::Fitter
            | Job::Clerk
            | Job::Fire
            | Job::Fish
    );
    let machine = !matches!(
        p.worker.hands,
        Hands::Empty | Hands::Line { .. } | Hands::Nozzle | Hands::Item { .. } | Hands::Extinguisher | Hands::Crate { .. }
    );
    let carrying = !matches!(p.worker.hands, Hands::Empty | Hands::Line { .. });
    if (step == 0 && carrying) || (on_foot && machine) {
        return AWRY;
    }
    courses::course(job).steps.get(step).map_or("", |s| s.text)
}

/// The line with the wrong thing in hand.
pub const AWRY: &str = "Not for this job. X to let it go.";

/// A step of the practice's own world, as a step of the port's day: no
/// board, no goals, and its day's end is not the port's.
fn practise(course: &Course, p: &mut World, input: &Input, events: &mut Vec<Event>) {
    let newly = input.newly_pressed(&p.prev_input);
    let mut own = Vec::new();
    if matches!(p.day.stage, DayStage::Working) {
        (course.waits)(p);
        p.work(input, newly, &mut own);
    }
    p.toast_for(&own);
    if let Some(text) = own.iter().find_map(course.slip) {
        p.toast = Some(crate::Toast { text: text.to_string(), left: seconds(SLIP) });
    }
    p.prev_input = *input;
    p.frame += 1;
    // What the practice does is heard; its day and its mastery are not the
    // port's.
    events.extend(own.into_iter().filter(|e| {
        !matches!(
            e,
            Event::DayStarted { .. } | Event::DayEnded { .. } | Event::MasteryUp { .. } | Event::GoalMet { .. } | Event::Reputation { .. }
        )
    }));
}

/// The course passed: the job learned, the first time counted as its first
/// clean work, and an arrow to its place.
fn pass(world: &mut World, job: Job, first: bool, events: &mut Vec<Event>) {
    events.push(Event::CoursePassed { job, first });
    if !first {
        return;
    }
    world.training.passed.push(job);
    world.training.unvisited.retain(|j| *j != job);
    world.training.unvisited.push(job);
    let from = events.len();
    world.mastery.credit(job, 1, &world.tuning, events);
    // Kept at once, without the rest of the day (`World::saved`).
    if let Some(dawn) = &mut world.dawn {
        dawn.mastery.credit(job, 1, &world.tuning, &mut Vec::new());
    }
    for event in &events[from..] {
        if let Event::MasteryUp { job, level } = event {
            world.day.stats.mastered.push((*job, *level));
        }
    }
}

/// A step of the day with the shed shut: a job's place you were sent to,
/// once reached, is found.
pub fn look_around(world: &mut World) {
    if world.training.unvisited.is_empty() {
        return;
    }
    let here = world.worker.pos;
    let found: Vec<Job> =
        world.training.unvisited.iter().copied().filter(|job| place(world, *job).distance(here) <= FOUND_REACH).collect();
    world.training.unvisited.retain(|job| !found.contains(job));
}

/// Where a job is done or started: what the arrow points at, and where
/// standing untrained earns a word on the hint line.
pub fn place(world: &World, job: Job) -> Vec2 {
    use crate::layout;
    match job {
        Job::Lines => layout::BOLLARDS[0],
        Job::Fuel => layout::PUMP,
        Job::Stores => layout::BINS[1],
        Job::Lashing => vec2(480.0, 110.0),
        Job::Forklift => world.quay.forklift.pos,
        Job::Crane | Job::Fitter => world.terminal.crane.ladder(),
        Job::Tractor => world.terminal.tractor.pos,
        Job::Pilot => layout::deep::PILOT_STATION,
        Job::Tug => layout::deep::TUG_STAIR,
        Job::Reefer | Job::Customs => crate::crew::home(job),
        Job::Stacker => world.terminal.stackers[0].pos,
        Job::Bunker => crate::bunker::STAIR,
        Job::Clerk => crate::checks::BOOTH,
        Job::Fire => crate::fire::CABINET,
        Job::Ferry => layout::ferry::RAMP_END,
        Job::Fish => layout::market::COUNTER,
        Job::Launch => layout::launch::STAIR,
        Job::Shunter => layout::shunt::STEP,
    }
}

/// Where a job's place is, in words for the passed card.
pub fn whereabouts(job: Job) -> &'static str {
    match job {
        Job::Lines => "the pier's bollards",
        Job::Fuel => "the yellow pump, by this shed",
        Job::Stores => "the chandler's shed, on the pier",
        Job::Lashing => "a coaster's locks, on the quay",
        Job::Forklift => "the forklift, east on the quay",
        Job::Crane => "the crane's ladder, at the berth",
        Job::Tractor => "the tractor, east of the berth",
        Job::Pilot => "the pilot post, east of the berth",
        Job::Tug => "the tug's stair, by the quay's end",
        Job::Reefer => "the power points, box yard",
        Job::Customs => "flagged boxes, in the box yard",
        Job::Stacker => "the stacker, south of the yard",
        Job::Bunker => "the barge's stair, quay's east end",
        Job::Fitter => "a broken crane's ladder",
        Job::Clerk => "the gate house, by the road",
        Job::Fire => "the red cabinet, by the box yard",
        Job::Ferry => "the ferry ramp, by the pump",
        Job::Fish => "the fish stall, on the pier",
        Job::Launch => "the launch's stair, on the pier",
        Job::Shunter => "the yard engine, south of the pump",
    }
}

/// Every place `job` is worked at now, at either berth: each lock of a
/// coaster, each forklift and stacker, each box to plug in or look at. A
/// fitter has none until a crane breaks.
fn stations(world: &World, job: Job) -> Vec<Vec2> {
    use crate::layout;
    let east = if world.port.east_open() { Some((layout::east::DX, &world.east)) } else { None };
    let berths: Vec<(f32, &crate::terminal::Terminal)> = std::iter::once((0.0, &world.terminal)).chain(east).collect();
    let each = |at: &dyn Fn(&crate::terminal::Terminal) -> Vec<Vec2>| -> Vec<Vec2> {
        berths.iter().flat_map(|(dx, t)| at(t).into_iter().map(move |p| p + vec2(*dx, 0.0))).collect()
    };
    let boxes = |t: &crate::terminal::Terminal, wanted: fn(&crate::terminal::Boxed) -> bool| -> Vec<Vec2> {
        t.boxes.iter().filter(|b| wanted(b)).map(|b| crate::terminal::box_at(t, b)).collect()
    };
    match job {
        Job::Lines => layout::BOLLARDS.to_vec(),
        Job::Stores => layout::BINS.to_vec(),
        Job::Lashing => layout::LOCKS.to_vec(),
        Job::Forklift => world.quay.lifts().map(|(_, lift)| lift.pos).collect(),
        Job::Crane => each(&|t| vec![t.crane.ladder()]),
        Job::Fitter => each(&|t| t.crane.fault.iter().map(|_| t.crane.ladder()).collect()),
        Job::Tractor => each(&|t| vec![t.tractor.pos]),
        Job::Tug => each(&|t| vec![t.tug_stair()]),
        Job::Reefer => each(&|t| boxes(t, |b| b.needs_power())),
        Job::Customs => each(&|t| boxes(t, |b| b.held())),
        Job::Stacker => each(&|t| t.stackers.iter().map(|s| s.pos).collect()),
        Job::Clerk => each(&|_| vec![crate::checks::BOOTH]),
        Job::Fire => each(&|_| vec![crate::fire::CABINET]),
        Job::Fish => vec![layout::market::HATCH, layout::market::COUNTER],
        Job::Shunter => vec![world.yard.step_at()],
        Job::Fuel | Job::Pilot | Job::Bunker | Job::Ferry | Job::Launch => vec![place(world, job)],
    }
}

/// An unlearned job you stand at, on foot, if any: the job whose place is
/// nearest you, so a job you know beside it keeps its own words.
pub fn untrained_here(world: &World) -> Option<Job> {
    if world.worker.hands != Hands::Empty {
        return None;
    }
    let here = world.worker.pos;
    let near = |job: &Job| stations(world, *job).into_iter().map(|at| at.distance(here)).min_by(f32::total_cmp);
    let (job, _) = world
        .port
        .jobs()
        .into_iter()
        .filter_map(|job| near(&job).filter(|d| *d <= FOUND_REACH).map(|d| (job, d)))
        // At one place, such as a broken crane's ladder, the unlearned first.
        .min_by(|a, b| a.1.total_cmp(&b.1).then(world.training.knows(a.0).cmp(&world.training.knows(b.0))))?;
    (!world.training.knows(job)).then_some(job)
}

/// What the arrow points at with the shed shut: the shed's door while a
/// course waits, else the place of a job just learned.
pub fn pointing_at(world: &World) -> Option<Vec2> {
    if world.training.open.is_some() || world.board.is_some() || !matches!(world.day.stage, DayStage::Working) {
        return None;
    }
    if built(world) && !waiting(world).is_empty() {
        return (!world.worker.near(DOOR, DOOR_REACH)).then_some(DOOR);
    }
    world.training.unvisited.first().map(|job| place(world, *job))
}

/// The hint line for the shed while it is open, outside a practice.
pub fn hint(world: &World) -> Option<String> {
    let shed = world.training.open.as_ref()?;
    Some(
        match shed.stage {
            Stage::List => "Z: take the course. X: leave.",
            Stage::Brief { .. } => "Z: start the practice. X: back.",
            Stage::Practice { .. } => return None,
            Stage::Passed { .. } if !waiting(world).is_empty() => "Z: the next course. X: back to work.",
            Stage::Passed { .. } => "Z: back to work. X: more courses.",
            Stage::Failed { .. } => "Z: try again. X: back to the card.",
        }
        .to_string(),
    )
}

/// The hint line with the shed shut, where it has a word to say.
pub fn door_hint(world: &World) -> Option<String> {
    if at_door(world) {
        let n = waiting(world).len();
        return Some(match n {
            0 => "Z: the training shed.".to_string(),
            1 => "Z: the training shed. 1 new course.".to_string(),
            n => format!("Z: the training shed. {n} new courses."),
        });
    }
    let job = untrained_here(world)?;
    Some(format!("{}: train first, at the shed.", job.name()))
}
