//! The courses of the training shed (M42): for each job, the moment its
//! practice starts from, what changes from it, and the steps a trainee is
//! walked through, each a line and a marker. A course is passed by doing
//! the job once cleanly in its practice: the same clean work that counts
//! toward its mastery, or for the pier's jobs, whose mastery counts only
//! once a boat has paid, the same work seen on the boat.

use engine::prelude::*;

use crate::World;
use crate::boat::LineState;
use crate::forklift::Spot as PalletSpot;
use crate::layout::deep::{PILOT_STATION, TUG_STAIR, TURN};
use crate::layout::terminal::{GROUND, LANE_Y, slot};
use crate::layout::{APRON, BINS, BOLLARDS, FUEL_SPOT, HANDOFF, LOCKS, PUMP, YARD_SLOTS, quay_below};
use crate::mastery::Job;
use crate::terminal::{Boxed, Spot};
use crate::worker::Hands;

type Step = LessonStep<World>;

/// A job's course.
pub struct Course {
    pub job: Job,
    /// The start its practice begins from, a name `scenarios::build` knows.
    pub start: &'static str,
    /// What changes from that start, such as you on foot by the job's place
    /// rather than already at work.
    pub setup: fn(&mut World),
    /// What the trainee is asked to do, in order; the last is the clean
    /// work that passes it.
    pub steps: &'static [Step],
    /// Why the practice can no longer be passed, once it cannot: a slip
    /// that spoils the one clean job it has to offer.
    pub failed: fn(&World) -> Option<&'static str>,
    /// An event of the practice that spoils it at once, and why: for a
    /// practice with one clean chance, the first slip on it.
    pub spoils: fn(&crate::Event) -> Option<&'static str>,
    /// What waits for the trainee, set back before each step of the
    /// practice, so that nobody fails for reading first: the tide, a truck's
    /// patience, a fire not yet fought.
    pub waits: fn(&mut World),
    /// A slip that leaves another chance, and what to do about it: shown
    /// over the practice, where the port itself says nothing.
    pub slip: fn(&crate::Event) -> Option<&'static str>,
}

/// Whether the job has been done once cleanly in its practice.
pub fn passed(p: &World, job: Job) -> bool {
    match job {
        // Both lines, each caught out of the air and wrapped with no slip:
        // the whole of tying off a boat.
        Job::Lines => p.boat().is_some_and(|b| b.lines.iter().all(|l| l.state == LineState::Fast && l.clean && l.slips == 0)),
        Job::Fuel => p.boat().is_some_and(|b| b.fueled && b.spilled == 0.0),
        Job::Stores => p.boat().is_some_and(|b| !b.delivered.is_empty() && b.wrong_items == 0),
        _ => p.mastery.done[job.index()] > 0,
    }
}

/// Why a practice of `job` can no longer be passed, if it cannot: its own
/// course's reason, or its day over or its boat gone.
pub fn failed(p: &World, job: Job) -> Option<&'static str> {
    if passed(p, job) {
        return None;
    }
    if !matches!(p.day.stage, crate::day::Stage::Working) {
        return Some("The practice's day is over.");
    }
    if Job::PIER.contains(&job) && p.boat().is_none() {
        return Some("The boat has gone.");
    }
    (course(job).failed)(p)
}

fn never(_: &World) -> Option<&'static str> {
    None
}

fn unspoilt(_: &crate::Event) -> Option<&'static str> {
    None
}

fn lines_failed(p: &World) -> Option<&'static str> {
    let fast = p.boat()?.lines.iter().all(|l| l.state == LineState::Fast);
    fast.then_some("Both lines are fast, not both cleanly.")
}

fn lines_spoil(e: &crate::Event) -> Option<&'static str> {
    use crate::Event;
    match e {
        Event::LineLanded { .. } => Some("The line hit the quay: catch it."),
        Event::Slipped { .. } => Some("A wrap slipped: Z in the green."),
        _ => None,
    }
}

fn lashing_failed(p: &World) -> Option<&'static str> {
    let c = p.quay.coaster()?;
    c.locks.iter().all(|l| l.free || l.misses > 0).then_some("Every lock was missed once.")
}

fn lashing_slip(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::LockMissed { .. }).then_some("Missed! Try the next lock.")
}

/// No pallet is left that has not been set down once already.
fn forklift_failed(p: &World) -> Option<&'static str> {
    let left = p.quay.pallets.iter().any(|b| !b.paid) || p.quay.coaster().is_some_and(|c| c.aboard() > 0);
    (!left).then_some("Every pallet was set down too fast.")
}

/// The ship is empty, or the lane is full with nobody to clear it.
fn crane_failed(p: &World) -> Option<&'static str> {
    let t = &p.terminal;
    let hung = t.on_spreader().is_some();
    if t.free_ground_near(t.crane.x).is_none() {
        return Some("The lane is full of dropped boxes.");
    }
    (!hung && t.alongside().is_none_or(|f| f.left() == 0)).then_some("Every box landed swinging.")
}

fn stacker_failed(p: &World) -> Option<&'static str> {
    (crate::gate::loadable(&p.terminal) == 0).then_some("Every box went on too late.")
}

fn ferry_failed(p: &World) -> Option<&'static str> {
    use crate::ferry::Spot;
    let aboard = p.ferries.ferry.as_ref().map_or(0, |f| f.aboard);
    let left = aboard > 0 || p.ferries.cars.iter().any(|c| matches!(c.spot, Spot::Ramp | Spot::Driven));
    (!left).then_some("No car was parked square.")
}

fn ferry_slip(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::CarParked { clean: false, .. }).then_some("Not square. Try the next car.")
}

fn fish_failed(p: &World) -> Option<&'static str> {
    let left = matches!(p.worker.hands, Hands::Crate { .. }) || p.boat().is_some_and(|b| crate::market::left(b) > 0);
    (!left).then_some("Every crate came too late.")
}

fn fish_slip(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::CrateSold { fresh: false, .. }).then_some("Too slow to be fresh. Try again.")
}

fn shunter_failed(p: &World) -> Option<&'static str> {
    let left = p.yard.wagons.iter().any(|w| !w.paid && !w.rough);
    (!left).then_some("No wagon was sorted gently.")
}

fn tractor_failed(p: &World) -> Option<&'static str> {
    let t = &p.terminal;
    let left = t.on_trailer().is_some() || t.boxes.iter().any(|b| matches!(b.spot, Spot::Ground { .. }));
    (!left).then_some("The box was not stacked cleanly.")
}

fn pilot_spoil(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::BankTouched { .. }).then_some("She touched the bank.")
}

fn tug_spoil(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::QuayHit { .. }).then_some("She hit the quay too hard.")
}

fn fitter_spoil(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::PartWasted { .. }).then_some("A part was wasted: Z in the green.")
}

fn clerk_spoil(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::PassChecked { right: false, .. }).then_some("That pass did not match its plate.")
}

fn fire_spoil(e: &crate::Event) -> Option<&'static str> {
    use crate::Event;
    matches!(e, Event::FireOut { clean: false, .. } | Event::BoxBurnt { .. }).then_some("The box burnt half through.")
}

fn fuel_failed(p: &World) -> Option<&'static str> {
    (p.boat()?.spilled > 0.0).then_some("Fuel was spilled.")
}

fn stores_failed(p: &World) -> Option<&'static str> {
    (p.boat()?.wrong_items > 0).then_some("The boat was handed the wrong thing.")
}

fn bunker_failed(p: &World) -> Option<&'static str> {
    if p.barge.bumped {
        return Some("The barge hit a hull.");
    }
    let fueled = p.terminal.feeders.iter().chain(&p.east.feeders).any(|f| f.bunker == crate::bunker::Bunker::Fueled);
    fueled.then_some("The ship took its fuel, not cleanly.")
}

/// The course for `job`.
pub fn course(job: Job) -> &'static Course {
    COURSES.iter().find(|c| c.job == job).unwrap_or(&COURSES[0])
}

fn keep(_: &mut World) {}

/// The tide holds still, so a boat's lines never pull taut and part while
/// its trainee is at something else.
fn slack_water(w: &mut World) {
    let tide = w.tide();
    for line in w.boats.iter_mut().flat_map(|b| &mut b.lines) {
        line.tide_at = tide;
        line.taut = 0;
    }
}

/// The parked trucks' bars stay full until a box is lifted for one.
fn trucks_wait(w: &mut World) {
    let clock = w.day.clock;
    if w.terminal.on_stacker(0).is_none() {
        for truck in w.terminal.trucks.iter_mut().filter(|t| t.waiting()) {
            truck.since = clock;
        }
    }
}

/// The truck at the barrier waits for its check as long as it takes.
fn barrier_waits(w: &mut World) {
    let clock = w.day.clock;
    for pass in w.terminal.trucks.iter_mut().filter_map(|t| t.pass.as_mut()) {
        pass.held_since = pass.held_since.map(|_| clock);
    }
}

/// The fire burns no further until someone has the extinguisher.
fn fire_waits(w: &mut World) {
    if !holds(w, Hands::Extinguisher)
        && let Some(fire) = &mut w.terminal.fire
    {
        fire.burnt = fire.burnt.min(crate::seconds(w.tuning.fire.burn) / 8);
    }
}

/// A reefer warms no further than half way.
fn reefer_waits(w: &mut World) {
    let half = crate::seconds(w.tuning.reefer.grace) / 2;
    for b in &mut w.terminal.boxes {
        b.warm = b.warm.min(half);
    }
}

/// The ferry stays at the ramp.
fn ferry_waits(w: &mut World) {
    let clock = w.day.clock;
    if let Some(ferry) = &mut w.ferries.ferry {
        ferry.docked_at = clock;
    }
}

/// The railway's crew leave the rake to the trainee.
fn rake_waits(w: &mut World) {
    let clock = w.day.clock;
    for rake in &mut w.yard.rakes {
        rake.dropped = clock;
    }
}

fn over(at: Vec2) -> Option<Marker> {
    Some(Marker::Over(at))
}

fn holds(w: &World, hands: Hands) -> bool {
    w.worker.hands == hands
}

/// Line `i` of the boat has left `state`.
fn line_past(w: &World, i: usize, state: LineState) -> bool {
    w.boat().is_some_and(|b| b.lines[i].state != state)
}

/// Line `i` is in your hands, or past them, on its bollard.
fn in_hand(w: &World, i: usize) -> bool {
    w.worker.hands == Hands::Line { line: i }
        || w.boat().is_some_and(|b| matches!(b.lines[i].state, LineState::Wrapping { .. } | LineState::Fast))
}

/// Line `i` is fast.
fn fast(w: &World, i: usize) -> bool {
    w.boat().is_some_and(|b| b.lines[i].state == LineState::Fast)
}

/// The lock to free now: the first not missed yet, for only a lock freed at
/// the first try counts.
fn next_lock(w: &World) -> Option<Marker> {
    let locks = &w.quay.coaster()?.locks;
    let k = locks.iter().position(|l| !l.free && l.misses == 0).or_else(|| locks.iter().position(|l| !l.free))?;
    over(LOCKS[k])
}

/// The nearest bay of the ship with a box in it.
fn next_bay(w: &World) -> Option<Marker> {
    let f = w.terminal.alongside()?;
    let x = w.terminal.crane.x;
    let bays = (0..f.bays.len()).filter(|&k| !f.bays[k].is_empty()).map(|k| f.bay_x(k));
    let at = bays.min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))?;
    over(vec2(at, crate::layout::terminal::BAY_Y))
}

/// The yard box to lift for a truck: the nearest to where the stacker is
/// parked, so the arrow stands still as you drive.
fn next_box(w: &World) -> Option<Marker> {
    let t = &w.terminal;
    let home = crate::layout::gate::STACKER_HOME;
    let free = t.boxes.iter().filter(|b| matches!(b.spot, Spot::Yard { .. }) && !b.rail && !b.held() && !b.burning);
    let at = free.map(|b| crate::terminal::box_at(t, b)).min_by(|a, b| a.distance(home).total_cmp(&b.distance(home)))?;
    over(at)
}

/// The box customs holds.
fn held_box(w: &World) -> Option<Marker> {
    let t = &w.terminal;
    t.boxes.iter().find(|b| b.held()).and_then(|b| over(crate::terminal::box_at(t, b)))
}

/// A ship waiting for the tug that does not lie flat to the quay yet.
fn askew(w: &World) -> bool {
    w.terminal.feeders.iter().any(|f| f.phase == crate::terminal::Phase::Turning && f.heading.abs() > 0.03)
}

/// Where the tug pushes the ship from.
fn push_from(w: &World) -> Option<Marker> {
    let t = &w.terminal;
    let ship = t.feeders.iter().find(|f| f.phase == crate::terminal::Phase::Turning)?;
    over(crate::deep::push_at(ship, t.tug_water(), &w.tuning))
}

/// Wagons let go off the engine are on their way.
fn rolling(w: &World) -> bool {
    w.yard.wagons.iter().any(|v| !v.hooked && v.v > 0.0)
}

/// The shunting yard's points.
fn points(_: &World) -> Option<Marker> {
    over(vec2(crate::layout::shunt::POINTS_X, crate::layout::shunt::LEAD_Y - 6.0))
}

/// Where line `i` is coming down, while it flies.
fn thrown(w: &World, i: usize) -> Option<Marker> {
    match w.boat()?.lines[i].state {
        LineState::Thrown { to, .. } => over(to),
        _ => None,
    }
}

/// Every job's course, in the order of `Job::ALL`.
pub const COURSES: [Course; 20] = [
    Course {
        job: Job::Lines,
        start: "lines_waiting",
        failed: lines_failed,
        spoils: lines_spoil,
        setup: keep,
        waits: slack_water,
        slip: unspoilt,
        steps: &[
            Step::new("lines_ask", "Z under the bow: ask for its line", |w| line_past(w, 0, LineState::Aboard))
                .marker(|w| w.boat().and_then(|b| over(quay_below(b.line_origin(0))))),
            Step::new("lines_catch", "Catch it: Z just as it lands", |w| in_hand(w, 0))
                .marker(|w| thrown(w, 0)),
            Step::new("lines_wrap", "At the bow bollard, Z in the green", |w| fast(w, 0))
                .marker(|_| over(BOLLARDS[0])),
            Step::new("lines_stern_ask", "Now Z under the stern for its line", |w| {
                fast(w, 0) && line_past(w, 1, LineState::Aboard)
            })
            .marker(|w| w.boat().and_then(|b| over(quay_below(b.line_origin(1))))),
            Step::new("lines_stern_catch", "Catch it: Z just as it lands", |w| fast(w, 0) && in_hand(w, 1))
                .marker(|w| thrown(w, 1)),
            Step::new("lines_stern_wrap", "Stern bollard: Z in the green", |w| passed(w, Job::Lines))
                .marker(|_| over(BOLLARDS[1])),
        ],
    },
    Course {
        job: Job::Fuel,
        start: "moored",
        failed: fuel_failed,
        spoils: unspoilt,
        setup: keep,
        waits: slack_water,
        slip: unspoilt,
        steps: &[
            Step::new("fuel_nozzle", "Z at the pump: take the nozzle", |w| {
                holds(w, Hands::Nozzle) || w.boat().is_some_and(|b| b.fueled)
            })
            .marker(|_| over(PUMP)),
            Step::new("fuel_fill", "Hold Z at the mark, let go on line", |w| passed(w, Job::Fuel))
                .marker(|_| over(FUEL_SPOT)),
        ],
    },
    Course {
        job: Job::Stores,
        start: "stores_order",
        failed: stores_failed,
        spoils: unspoilt,
        setup: keep,
        waits: slack_water,
        slip: unspoilt,
        steps: &[
            Step::new("stores_take", "Z at the bin of what it wants", |w| {
                // Only what the boat wants: anything else goes back first.
                matches!(w.worker.hands, Hands::Item { item } if w.boat().is_some_and(|b| b.still_wants(item)))
            })
                .marker(|w| w.boat().and_then(|b| b.stores_left().first().map(|item| Marker::Over(BINS[item.index()])))),
            Step::new("stores_hand", "Z by the crew to hand it up", |w| passed(w, Job::Stores))
                .marker(|_| over(HANDOFF)),
        ],
    },
    Course {
        job: Job::Lashing,
        start: "coaster_lashing",
        failed: lashing_failed,
        spoils: unspoilt,
        setup: keep,
        waits: keep,
        slip: lashing_slip,
        steps: &[Step::new("lashing_free", "Z as the light crosses the lock", |w| passed(w, Job::Lashing)).marker(next_lock)],
    },
    Course {
        job: Job::Forklift,
        start: "coaster_unloading",
        failed: forklift_failed,
        spoils: unspoilt,
        setup: keep,
        waits: keep,
        slip: unspoilt,
        steps: &[
            Step::new("forklift_on", "Z by the forklift to climb on", |w| holds(w, Hands::Forklift))
                .marker(|w| over(w.quay.forklift.pos)),
            Step::new("forklift_lift", "Forks to the apron's pallet, Z", |w| {
                holds(w, Hands::Forklift) && w.quay.pallets.iter().any(|p| p.spot == PalletSpot::Forks)
            })
            .marker(|_| over(APRON)),
            Step::new("forklift_set", "To a yard slot, slow right down, Z", |w| passed(w, Job::Forklift)).marker(|w| {
                crate::forklift::free_slot_near(&w.quay.pallets, APRON).and_then(|k| over(YARD_SLOTS[k]))
            }),
        ],
    },
    Course {
        job: Job::Crane,
        start: "feeder",
        failed: crane_failed,
        spoils: unspoilt,
        setup: |w| {
            w.worker.hands = Hands::Empty;
            w.worker.pos = w.terminal.crane.ladder() + vec2(-8.0, 6.0);
        },
        waits: keep,
        slip: unspoilt,
        steps: &[
            Step::new("crane_climb", "Z at the crane's ladder to climb", |w| holds(w, Hands::Crane))
                .marker(|w| over(w.terminal.crane.ladder())),
            Step::new("crane_pick", "Out over a box, let it hang, Z", |w| {
                holds(w, Hands::Crane) && w.terminal.on_spreader().is_some()
            })
            .marker(next_bay),
            Step::new("crane_set", "In over a lane mark, let it hang, Z", |w| passed(w, Job::Crane))
                .marker(|w| w.terminal.free_ground_near(w.terminal.crane.x).and_then(|g| over(vec2(GROUND[g], LANE_Y)))),
        ],
    },
    Course {
        job: Job::Tractor,
        start: "feeder",
        failed: tractor_failed,
        spoils: unspoilt,
        setup: |w| {
            let id = w.ids.next_id();
            w.terminal.boxes.push(Boxed::new(id, Spot::Ground { spot: 3 }, 0));
            w.worker.hands = Hands::Empty;
            w.worker.pos = w.terminal.tractor.pos + vec2(-12.0, -6.0);
        },
        waits: keep,
        slip: unspoilt,
        steps: &[
            Step::new("tractor_on", "Z by the tractor to climb on", |w| holds(w, Hands::Tractor))
                .marker(|w| over(w.terminal.tractor.pos)),
            Step::new("tractor_load", "Slow by the box in the lane, Z", |w| holds(w, Hands::Tractor) && w.terminal.on_trailer().is_some())
                .marker(|_| over(vec2(GROUND[3], LANE_Y))),
            Step::new("tractor_stack", "Slow at a slot in its row, Z", |w| passed(w, Job::Tractor)).marker(|w| {
                let k = w.terminal.on_trailer()?;
                let row = w.terminal.boxes[k].row;
                let s = w.terminal.free_slot_near(row, vec2(GROUND[3], LANE_Y))?;
                over(slot(row, s))
            }),
        ],
    },
    Course {
        job: Job::Pilot,
        start: "basin",
        failed: never,
        spoils: pilot_spoil,
        setup: |w| {
            // She waits at the channel's mouth already.
            w.terminal.big_due = vec![w.day.clock];
        },
        waits: keep,
        slip: unspoilt,
        steps: &[
            Step::new("pilot_board", "Z at the pilot post when she waits", |w| holds(w, Hands::Pilot))
                .marker(|_| over(PILOT_STATION)),
            Step::new("pilot_steer", "Stop her between the yellow buoys", |w| passed(w, Job::Pilot))
                .marker(|_| over(TURN)),
        ],
    },
    Course {
        job: Job::Tug,
        start: "turning",
        failed: never,
        spoils: tug_spoil,
        setup: |w| {
            w.worker.hands = Hands::Empty;
            w.worker.pos = TUG_STAIR + vec2(12.0, 4.0);
        },
        waits: keep,
        slip: unspoilt,
        steps: &[
            Step::new("tug_take", "Z at the tug's stair", |w| holds(w, Hands::Tug)).marker(|_| over(TUG_STAIR)),
            Step::new("tug_flat", "Sea side: push the high end down", |w| holds(w, Hands::Tug) && !askew(w))
                .marker(push_from),
            Step::new("tug_push", "Now push her middle in, gently", |w| passed(w, Job::Tug))
                .marker(push_from),
        ],
    },
    Course {
        job: Job::Reefer,
        start: "reefer",
        failed: never,
        spoils: unspoilt,
        setup: keep,
        waits: reefer_waits,
        slip: unspoilt,
        steps: &[Step::new("reefer_plug", "Z by the reefer to plug it in", |w| passed(w, Job::Reefer))
            .marker(|_| over(slot(0, 4)))],
    },
    Course {
        job: Job::Customs,
        start: "customs",
        failed: never,
        spoils: unspoilt,
        setup: |w| {
            // In row A: row B lies under the practice's line of words.
            for b in &mut w.terminal.boxes {
                b.row = 0;
                b.spot = Spot::Yard { row: 0, slot: 6, left: crate::seconds(30.0) };
            }
            w.worker.pos = slot(0, 6) + vec2(-24.0, -20.0);
        },
        waits: keep,
        slip: unspoilt,
        steps: &[Step::new("customs_hold", "Hold Z by the flagged box", |w| passed(w, Job::Customs))
            .marker(held_box)],
    },
    Course {
        job: Job::Stacker,
        start: "gate",
        failed: stacker_failed,
        spoils: unspoilt,
        setup: keep,
        waits: trucks_wait,
        slip: unspoilt,
        steps: &[
            Step::new("stacker_on", "Z by the stacker to climb on", |w| holds(w, Hands::Stacker))
                .marker(|w| over(w.terminal.stackers[0].pos)),
            Step::new("stacker_lift", "Slow by a yard box, Z to lift it", |w| {
                holds(w, Hands::Stacker) && w.terminal.on_stacker(w.worker.unit).is_some()
            })
            .marker(next_box),
            Step::new("stacker_load", "To a truck waiting for it, slow, Z", |w| passed(w, Job::Stacker))
                .marker(|w| w.terminal.trucks.iter().find(|t| t.waiting()).and_then(|t| over(t.pos))),
        ],
    },
    Course {
        job: Job::Bunker,
        start: "bunker",
        failed: bunker_failed,
        spoils: unspoilt,
        setup: keep,
        waits: keep,
        slip: unspoilt,
        steps: &[
            Step::new("bunker_board", "Z at the barge's stair", |w| holds(w, Hands::Barge))
                .marker(|_| over(crate::bunker::STAIR)),
            Step::new("bunker_pump", "Slow at the yellow flag, hold Z", |w| passed(w, Job::Bunker))
                .marker(|w| w.terminal.feeders.first().and_then(|f| over(crate::bunker::point(f, 0.0)))),
        ],
    },
    Course {
        job: Job::Fitter,
        start: "broken_crane",
        failed: never,
        spoils: fitter_spoil,
        setup: keep,
        waits: keep,
        slip: unspoilt,
        steps: &[Step::new("fitter_fix", "Z when the needle is in the green", |w| passed(w, Job::Fitter))
            .marker(|w| over(w.terminal.crane.ladder()))],
    },
    Course {
        job: Job::Clerk,
        start: "gate_checks",
        failed: never,
        spoils: clerk_spoil,
        setup: keep,
        waits: barrier_waits,
        slip: unspoilt,
        steps: &[Step::new("clerk_judge", "Pass matches plate: Z. If not: X", |w| passed(w, Job::Clerk))
            .marker(|_| over(crate::checks::BOOTH))],
    },
    Course {
        job: Job::Fire,
        start: "yard_fire",
        failed: never,
        spoils: fire_spoil,
        setup: keep,
        waits: fire_waits,
        slip: unspoilt,
        steps: &[
            Step::new("fire_take", "Z at the red cabinet", |w| holds(w, Hands::Extinguisher))
                .marker(|_| over(crate::fire::CABINET)),
            Step::new("fire_spray", "Hold Z by the burning box", |w| passed(w, Job::Fire)).marker(|w| {
                let fire = w.terminal.fire.as_ref()?;
                let b = w.terminal.boxes.iter().find(|b| b.id == fire.id)?;
                over(crate::terminal::box_at(&w.terminal, b))
            }),
        ],
    },
    Course {
        job: Job::Ferry,
        start: "ferry",
        failed: ferry_failed,
        spoils: unspoilt,
        setup: keep,
        waits: ferry_waits,
        slip: ferry_slip,
        steps: &[
            Step::new("ferry_take", "Z by the car at the ramp's foot", |w| matches!(w.worker.hands, Hands::Car { .. }))
                .marker(|_| over(crate::layout::ferry::RAMP_END)),
            Step::new("ferry_park", "Line up, then straight down in, Z", |w| passed(w, Job::Ferry))
                .marker(|w| w.ferries.free_bays().first().and_then(|&b| over(crate::layout::ferry::BAYS[b]))),
        ],
    },
    Course {
        job: Job::Fish,
        start: "market",
        failed: fish_failed,
        spoils: unspoilt,
        setup: keep,
        waits: slack_water,
        slip: fish_slip,
        steps: &[
            Step::new("fish_take", "Z at the boat's hatch for a crate", |w| matches!(w.worker.hands, Hands::Crate { .. }))
                .marker(|_| over(crate::layout::market::HATCH)),
            Step::new("fish_sell", "Hurry to the stall and Z", |w| passed(w, Job::Fish))
                .marker(|_| over(crate::layout::market::COUNTER)),
        ],
    },
    Course {
        job: Job::Launch,
        start: "moorings",
        failed: never,
        spoils: unspoilt,
        setup: |w| {
            w.worker.hands = Hands::Empty;
            w.worker.pos = crate::layout::launch::STAIR + vec2(12.0, 6.0);
        },
        waits: keep,
        slip: unspoilt,
        steps: &[
            Step::new("launch_take", "Z at the stair to take the launch", |w| holds(w, Hands::Launch))
                .marker(|_| over(crate::layout::launch::STAIR)),
            Step::new("launch_pick", "Stop by the yacht's stern, Z", |w| holds(w, Hands::Launch) && w.moorings.launch.rider.is_some())
                .marker(|w| w.moorings.waiting().first().and_then(|&at| over(at))),
            Step::new("launch_land", "Back to the stair, stop, Z", |w| passed(w, Job::Launch))
                .marker(|_| over(crate::layout::launch::HOME)),
        ],
    },
    Course {
        job: Job::Shunter,
        start: "shunt",
        failed: shunter_failed,
        spoils: unspoilt,
        setup: |w| {
            w.worker.hands = Hands::Empty;
            w.worker.pos = w.yard.step_at() + vec2(-14.0, 6.0);
            // The points set wrong for the front wagons, for you to throw.
            if let Some(front) = w.yard.wagons.iter().max_by(|a, b| a.x.total_cmp(&b.x)) {
                use crate::shunt::Road;
                w.yard.points = if front.home() == Road::Hold { Road::Box } else { Road::Hold };
            }
        },
        waits: rake_waits,
        slip: unspoilt,
        steps: &[
            Step::new("shunt_climb", "Z by the engine to climb on", |w| holds(w, Hands::Shunter))
                .marker(|w| over(w.yard.step_at())),
            Step::new("shunt_couple", "Hold right: couple to the wagons", |w| {
                holds(w, Hands::Shunter) && w.yard.front().is_some()
            })
            .marker(|w| {
                let v = w.yard.wagons.iter().min_by(|a, b| a.x.total_cmp(&b.x))?;
                over(v.pos() + vec2(0.0, -6.0))
            }),
            Step::new("shunt_points", "Up/down: points to the tag's color", |w| {
                holds(w, Hands::Shunter) && w.yard.front().is_some_and(|k| w.yard.asked() == w.yard.wagons[k].home())
            })
            .marker(points),
            Step::new("shunt_send", "Hold right, Z sends the wagons off", rolling).marker(points),
            Step::new("shunt_roll", "Let them roll in and stop", |w| passed(w, Job::Shunter)),
        ],
    },
];
