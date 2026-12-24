//! Idle life: what a worker does with nothing to do. Standing still and
//! empty-handed a while, anyone breathes, glances about, stretches, folds
//! their arms, puts their hands on their hips or sips from a mug. A hire also
//! has a spot or two near where they wait, a pump or a lamp post to lean on,
//! a bollard to sit on, and now and then strolls to one and back.
//!
//! The routines are drawing only, picked from how long the worker has stood
//! and who they are. Where a hire waits is the one thing that changes play,
//! and every spot is a step or two from their post.

use engine::prelude::*;

use crate::crew::{self, Hand};
use crate::layout::{BOLLARDS, PUMP, at};
use crate::mastery::Job;
use crate::worker::{Hands, Worker};

/// Steps standing still before the routines start.
pub const AFTER: u32 = 150;
/// Steps a routine lasts before the next is picked.
const CYCLE: u32 = 360;
/// Steps a breath in or out lasts.
const BREATH_STEPS: u32 = 50;
/// How far up a seat is from the ground before it: a bollard's top.
const SEAT: f32 = 4.0;
/// Steps a hire keeps to one place to wait, at least: each hire's own is a
/// little longer, so two hands do not stroll in step.
const PERIOD: u64 = 720;

/// The worker sprites' frames.
pub const STAND: u32 = 0;
pub const STRETCH: u32 = 3;
pub const BREATH: u32 = 4;
pub const CROSSED: u32 = 5;
pub const CROSSED_BREATH: u32 = 6;
pub const HIPS: u32 = 7;
pub const SIP: u32 = 8;
pub const LEAN: u32 = 9;
pub const LEAN_BREATH: u32 = 10;
pub const SIT: u32 = 11;
pub const SIT_CROSSED: u32 = 12;

/// How a worker rests at a spot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rest {
    /// Stands, and runs the routines.
    Stand,
    /// Leans on something beside them.
    Lean,
    /// Sits on something under them.
    Sit,
}

/// A place a hire may wait other than their post.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    /// Where their feet are, on the west berth.
    pub at: Vec2,
    pub rest: Rest,
    /// Faces left: a lean leans the way they face.
    pub left: bool,
}

const fn spot(at: Vec2, rest: Rest, left: bool) -> Spot {
    Spot { at, rest, left }
}

/// The lamp posts on the pier, where they stand.
const LAMPS: [Vec2; 2] = [at(102.0, 127.0), at(218.0, 127.0)];

/// The spots near a job's post.
pub fn spots(job: Job) -> Vec<Spot> {
    let home = crew::home(job);
    match job {
        // Sits on the west bollard, watching the berth, or stands at the
        // quay's edge.
        Job::Lines => vec![
            spot(BOLLARDS[0] + vec2(0.0, 2.0), Rest::Sit, false),
            spot(home + vec2(22.0, -6.0), Rest::Stand, false),
        ],
        // Leans on the pump's west side, out of the way of whoever takes
        // the nozzle, or on the lamp post east of it.
        Job::Fuel => vec![
            spot(PUMP + vec2(-8.0, 0.0), Rest::Lean, false),
            spot(LAMPS[0] + vec2(-5.0, 1.0), Rest::Lean, false),
        ],
        // Leans on the lamp post by the shed.
        Job::Stores => vec![spot(LAMPS[1] + vec2(5.0, 1.0), Rest::Lean, true), spot(home + vec2(-20.0, 0.0), Rest::Stand, true)],
        // The rest stroll a few steps either way along their post.
        _ => vec![spot(home + vec2(-16.0, 0.0), Rest::Stand, true), spot(home + vec2(16.0, 0.0), Rest::Stand, false)],
    }
}

/// Where hire `k` waits now with nothing to do, and the spot if it is not
/// their post: a stroll that would leave `walk`, the ground workers may stand
/// on, goes the other way along the post, or not at all.
pub fn wait_at(hand: &Hand, k: usize, frame: u64, walk: Rect) -> (Vec2, Option<Spot>) {
    let post = crew::place(hand);
    let spots = spots(hand.job);
    let k64 = k as u64;
    let period = PERIOD + 150 * (k64 % 4);
    let cycle = (frame + k64 * 211) / period;
    let pick = mix(k as u32 + 1, cycle as u32) as usize % (spots.len() + 1);
    match spots.get(pick) {
        Some(s) => {
            let east = post - crew::home(hand.job);
            let mut s = Spot { at: s.at + east, ..*s };
            if !walk.contains(s.at) && s.rest == Rest::Stand {
                s = Spot { at: post * 2.0 - s.at, left: !s.left, ..s };
            }
            if walk.contains(s.at) { (s.at, Some(s)) } else { (post, None) }
        }
        None => (post, None),
    }
}

/// Walking with something held up, the stride and the pass.
pub const CARRY: [u32; 2] = [13, 14];
/// Working something with an arm out, and the same a breath later.
pub const REACH: [u32; 2] = [15, 16];
/// Heaving on a rope: leaning back on it, then reaching out along it.
pub const HEAVE: [u32; 2] = [17, 18];

/// How an idle worker is drawn: the frame, whether it faces left and where.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub frame: u32,
    pub left: bool,
    pub at: Vec2,
}

/// How `w` is drawn standing still and empty-handed, `seed` telling one
/// worker from another, at `spot` if they wait at one and are on it. `None`
/// when they are not idle, so they are drawn as ever.
pub fn look(w: &Worker, seed: u32, spot: Option<Spot>) -> Option<Look> {
    if w.walked > 0 || w.hands != Hands::Empty || w.stood == 0 {
        return None;
    }
    let spot = spot.filter(|s| w.pos.distance(s.at) <= 2.0);
    let t = w.stood.saturating_sub(AFTER);
    let breath = (t / BREATH_STEPS) % 2 == 1;
    let cycle = t / CYCLE;
    let pick = mix(seed, cycle);
    if let Some(s) = spot {
        match s.rest {
            Rest::Lean => {
                return Some(Look { frame: if breath { LEAN_BREATH } else { LEAN }, left: s.left, at: s.at });
            }
            Rest::Sit => {
                let frame = if pick.is_multiple_of(2) { SIT } else { SIT_CROSSED };
                // Now and then a look over the other shoulder.
                let glance = pick.is_multiple_of(3) && (60..150).contains(&(t % CYCLE));
                return Some(Look { frame, left: s.left != glance, at: s.at - vec2(0.0, SEAT) });
            }
            Rest::Stand => {}
        }
    }
    if w.stood < AFTER {
        return None;
    }
    let (frame, glance) = routine(pick, t % CYCLE, breath);
    Some(Look { frame, left: w.facing_left != glance, at: w.pos })
}

/// A standing routine `s` steps in: the frame, and whether they look the
/// other way.
fn routine(pick: u32, s: u32, breath: bool) -> (u32, bool) {
    let plain = if breath { BREATH } else { STAND };
    let crossed = if breath { CROSSED_BREATH } else { CROSSED };
    match pick % 6 {
        // A look over the shoulder.
        1 => (plain, (40..130).contains(&s)),
        // A stretch, arms up.
        2 => (if s < 60 { STRETCH } else { plain }, false),
        // Arms folded.
        3 => (crossed, false),
        // Hands on hips.
        4 => (if s < 240 { HIPS } else { plain }, false),
        // A sip from a mug, arms folded between.
        5 => (if (30..90).contains(&s) || (200..250).contains(&s) { SIP } else { crossed }, false),
        // Only breathing.
        _ => (plain, false),
    }
}

/// Two numbers stirred into one, the same for the same pair.
fn mix(a: u32, b: u32) -> u32 {
    let mut x = u64::from(a).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ u64::from(b).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    (x >> 32) as u32
}
