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
    c.locks.iter().all(|l| l.free).then_some("Every lock was missed once.")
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

fn reefer_spoil(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::ReeferSpoiled { .. }).then_some("The reefer warmed and spoiled.")
}

fn fitter_spoil(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::PartWasted { .. }).then_some("A part was wasted: Z in the green.")
}

fn clerk_spoil(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::PassChecked { right: false, .. }).then_some("That pass was judged wrong.")
}

fn fire_spoil(e: &crate::Event) -> Option<&'static str> {
    use crate::Event;
    matches!(e, Event::FireOut { clean: false, .. } | Event::BoxBurnt { .. }).then_some("The box burnt half through.")
}

fn launch_spoil(e: &crate::Event) -> Option<&'static str> {
    matches!(e, crate::Event::RiderLanded { quick: false, .. }).then_some("The owner waited too long.")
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
        steps: &[
            Step::new("stores_take", "Z at the bin of what it wants", |w| matches!(w.worker.hands, Hands::Item { .. }))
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
        steps: &[Step::new("lashing_free", "Z as the light crosses the lock", |w| passed(w, Job::Lashing)).marker(|w| {
            let c = w.quay.coaster()?;
            let k = c.locks.iter().position(|l| !l.free)?;
            over(LOCKS[k])
        })],
    },
    Course {
        job: Job::Forklift,
        start: "coaster_unloading",
        failed: never,
        spoils: unspoilt,
        setup: keep,
        steps: &[
            Step::new("forklift_on", "Z by the forklift to climb on", |w| holds(w, Hands::Forklift))
                .marker(|w| over(w.quay.forklift.pos)),
            Step::new("forklift_lift", "Forks to the apron's pallet, Z", |w| {
                w.quay.pallets.iter().any(|p| p.spot == PalletSpot::Forks)
            })
            .marker(|_| over(APRON)),
            Step::new("forklift_set", "To a yard slot, slow right down, Z", |w| passed(w, Job::Forklift)).marker(|w| {
                let taken = |k: usize| w.quay.pallets.iter().any(|p| matches!(p.spot, PalletSpot::Yard { slot, .. } if slot == k));
                (0..YARD_SLOTS.len()).find(|k| !taken(*k)).and_then(|k| over(YARD_SLOTS[k]))
            }),
        ],
    },
    Course {
        job: Job::Crane,
        start: "feeder",
        failed: never,
        spoils: unspoilt,
        setup: |w| {
            w.worker.hands = Hands::Empty;
            w.worker.pos = w.terminal.crane.ladder() + vec2(-8.0, 6.0);
        },
        steps: &[
            Step::new("crane_climb", "Z at the crane's ladder to climb", |w| holds(w, Hands::Crane))
                .marker(|w| over(w.terminal.crane.ladder())),
            Step::new("crane_pick", "Out over the ship, Z on a box", |w| {
                w.terminal.boxes.iter().any(|b| b.spot == Spot::Spreader)
            })
            .marker(|w| w.terminal.feeders.first().and_then(|f| over(vec2(f.bay_x(0), crate::layout::terminal::BAY_Y)))),
            Step::new("crane_set", "Over the lane, let it go still, Z", |w| passed(w, Job::Crane))
                .marker(|w| over(vec2(w.terminal.crane.x, LANE_Y))),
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
        steps: &[
            Step::new("tractor_on", "Z by the tractor to climb on", |w| holds(w, Hands::Tractor))
                .marker(|w| over(w.terminal.tractor.pos)),
            Step::new("tractor_load", "Slow by the box in the lane, Z", |w| w.terminal.on_trailer().is_some())
                .marker(|_| over(vec2(GROUND[3], LANE_Y))),
            Step::new("tractor_stack", "Slow at a slot in its row, Z", |w| passed(w, Job::Tractor)).marker(|w| {
                let k = w.terminal.on_trailer()?;
                let row = w.terminal.boxes[k].row;
                let s = (0..crate::layout::terminal::SLOTS).find(|s| !w.terminal.slot_taken(row, *s))?;
                over(slot(row, s))
            }),
        ],
    },
    Course {
        job: Job::Pilot,
        start: "basin",
        failed: never,
        spoils: pilot_spoil,
        setup: keep,
        steps: &[
            Step::new("pilot_board", "Z at the pilot post when she waits", |w| holds(w, Hands::Pilot))
                .marker(|_| over(PILOT_STATION)),
            Step::new("pilot_steer", "Up the channel to the two buoys", |w| passed(w, Job::Pilot))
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
        steps: &[
            Step::new("tug_take", "Z at the tug's stair", |w| holds(w, Hands::Tug)).marker(|_| over(TUG_STAIR)),
            Step::new("tug_push", "Push her flat, then in on the mark", |w| passed(w, Job::Tug))
                .marker(|_| over(crate::layout::deep::BERTH)),
        ],
    },
    Course {
        job: Job::Reefer,
        start: "reefer",
        failed: never,
        spoils: reefer_spoil,
        setup: keep,
        steps: &[Step::new("reefer_plug", "Z by the reefer to plug it in", |w| passed(w, Job::Reefer))
            .marker(|_| over(slot(0, 4)))],
    },
    Course {
        job: Job::Customs,
        start: "customs",
        failed: never,
        spoils: unspoilt,
        setup: keep,
        steps: &[Step::new("customs_hold", "Hold Z by the flagged box", |w| passed(w, Job::Customs))
            .marker(|_| over(slot(1, 6)))],
    },
    Course {
        job: Job::Stacker,
        start: "gate",
        failed: never,
        spoils: unspoilt,
        setup: keep,
        steps: &[
            Step::new("stacker_on", "Z by the stacker to climb on", |w| holds(w, Hands::Stacker))
                .marker(|w| over(w.terminal.stackers[0].pos)),
            Step::new("stacker_lift", "Slow by a yard box, Z to lift it", |w| {
                w.terminal.boxes.iter().any(|b| matches!(b.spot, Spot::Stacker { .. }))
            }),
            Step::new("stacker_load", "To a truck waiting for it, slow, Z", |w| passed(w, Job::Stacker))
                .marker(|w| w.terminal.trucks.iter().find(|t| t.cargo.is_none()).and_then(|t| over(t.pos))),
        ],
    },
    Course {
        job: Job::Bunker,
        start: "bunker",
        failed: bunker_failed,
        spoils: unspoilt,
        setup: keep,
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
        steps: &[Step::new("fitter_fix", "Z when the needle is in the green", |w| passed(w, Job::Fitter))
            .marker(|w| over(w.terminal.crane.ladder()))],
    },
    Course {
        job: Job::Clerk,
        start: "gate_checks",
        failed: never,
        spoils: clerk_spoil,
        setup: keep,
        steps: &[Step::new("clerk_judge", "Z waves in, X turns away a forgery", |w| passed(w, Job::Clerk))
            .marker(|_| over(crate::checks::BOOTH))],
    },
    Course {
        job: Job::Fire,
        start: "yard_fire",
        failed: never,
        spoils: fire_spoil,
        setup: keep,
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
        failed: never,
        spoils: unspoilt,
        setup: keep,
        steps: &[
            Step::new("ferry_take", "Z by the car at the ramp's foot", |w| matches!(w.worker.hands, Hands::Car { .. }))
                .marker(|_| over(crate::layout::ferry::RAMP_END)),
            Step::new("ferry_park", "Square in a free bay, nose in, Z", |w| passed(w, Job::Ferry))
                .marker(|_| over(crate::layout::ferry::BAYS[0])),
        ],
    },
    Course {
        job: Job::Fish,
        start: "market",
        failed: never,
        spoils: unspoilt,
        setup: keep,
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
        spoils: launch_spoil,
        setup: |w| {
            w.worker.hands = Hands::Empty;
            w.worker.pos = crate::layout::launch::STAIR + vec2(12.0, 6.0);
        },
        steps: &[
            Step::new("launch_take", "Z at the stair to take the launch", |w| holds(w, Hands::Launch))
                .marker(|_| over(crate::layout::launch::STAIR)),
            Step::new("launch_pick", "Stop by the yacht's stern, Z", |w| w.moorings.launch.rider.is_some())
                .marker(|w| w.moorings.yachts.first().and_then(|y| over(y.pos))),
            Step::new("launch_land", "Back to the stair, stop, Z", |w| passed(w, Job::Launch))
                .marker(|_| over(crate::layout::launch::STAIR)),
        ],
    },
    Course {
        job: Job::Shunter,
        start: "shunt",
        failed: never,
        spoils: unspoilt,
        setup: keep,
        steps: &[Step::new("shunt_sort", "Set the points, Z lets a wagon go", |w| passed(w, Job::Shunter))
            .marker(|_| over(vec2(crate::layout::shunt::POINTS_X, crate::layout::shunt::LEAD_Y)))],
    },
];
