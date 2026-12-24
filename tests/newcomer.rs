//! A newcomer in the training shed: someone who knows only what a course
//! shows them. They go where the arrow points, do what the yellow line says
//! and nothing else, so a course whose arrow or words are wrong stops them,
//! where the autopilot, which knows the job, would pass it all the same.

mod common;

use common::{A, at, play};
use engine::prelude::*;
use engine::{Image, Overlay, render};
use port::courses::{self, COURSES};
use port::mastery::Job;
use port::training::{self, Shed, Stage};
use port::worker::Hands;
use port::{World, autopilot, checks, mooring, quay, repair};

/// A port with everything built, in the practice of `job`.
fn in_practice(job: Job) -> World {
    let mut world = at("full_port");
    world.training = training::Training::pier_known();
    world.training.passed.retain(|j| *j != job);
    let pick = world.port.jobs().iter().position(|j| *j == job).unwrap();
    world.training.open = Some(Shed { pick, stage: Stage::Brief { job } });
    play(&mut world, 1, |_| A);
    play(&mut world, 1, |_| Input::NONE);
    world
}

fn stage(world: &World) -> &Stage {
    &world.training.open.as_ref().expect("in the shed").stage
}

/// Drives a thing with weight at `pos` to `to` and stops it there.
fn drive(pos: Vec2, vel: Vec2, to: Vec2) -> Input {
    let axis = |off: f32, v: f32| {
        let want = (off * 1.2).clamp(-26.0, 26.0);
        if off.abs() < 1.5 && v.abs() < 3.0 { 0 } else if v < want - 1.5 { 1 } else if v > want + 1.5 { -1 } else { 0 }
    };
    let (x, y) = (axis(to.x - pos.x, vel.x), axis(to.y - pos.y, vel.y));
    Input { left: x < 0, right: x > 0, up: y < 0, down: y > 0, ..Input::NONE }
}

/// What the newcomer does now: to the arrow, then Z as the line says.
fn newcomer(world: &World) -> Input {
    let Stage::Practice { job, world: p, step, .. } = stage(world) else { return Input::NONE };
    let now = &courses::course(*job).steps[*step];
    if training::step_line(*job, p, *step) == training::AWRY {
        return Input { b: p.frame.is_multiple_of(12), ..Input::NONE };
    }
    let Some(Marker::Over(to)) = (now.marker)(p) else { return Input::NONE };
    let t = &p.terminal;
    let (pos, vel) = match p.worker.hands {
        Hands::Forklift => {
            let lift = &p.quay.forklift;
            (lift.forks(), lift.vel)
        }
        // Not after the box as it swings: the crane itself, then wait.
        Hands::Crane => (vec2(t.crane.x, t.crane.trolley), vec2(t.crane.vx, t.crane.tv)),
        Hands::Tractor => (t.tractor.pos, t.tractor.vel),
        Hands::Stacker => (t.stackers[0].load_at(), t.stackers[0].vel),
        Hands::Barge => (p.barge.pos, p.barge.vel),
        Hands::Launch => (p.moorings.launch.pos, p.moorings.launch.vel),
        // Handling a ship or the points is a skill, not a place to go: here
        // the good hand's.
        Hands::Pilot | Hands::Tug | Hands::Shunter => {
            return autopilot::drive(p, &p.worker, p.prev_input.a, &[*job], port::crew::home(*job), autopilot::Berths::Both);
        }
        _ => (p.worker.pos, Vec2::ZERO),
    };
    let tap = p.frame.is_multiple_of(12);
    // A line in hand and going round its bollard, a light, a needle, a pass:
    // Z when what you see says so.
    if now.text.contains("green") {
        let wrapping = p.boat().and_then(|b| b.lines.iter().find_map(|l| match l.state {
            port::boat::LineState::Wrapping { since, .. } => Some(since),
            _ => None,
        }));
        let ready = match (job, wrapping) {
            (Job::Fitter, _) => {
                let off = |f: &repair::Fault| (repair::needle(f, p.frame, &p.tuning) - 0.5).abs();
                t.crane.fault.as_ref().is_some_and(|f| off(f) < p.tuning.repair.band / 2.0 - 0.02)
            }
            (_, Some(since)) => {
                mooring::in_band(mooring::meter(p.frame, since, &p.tuning), mooring::band(t.weather, &p.tuning))
            }
            _ => tap && pos.distance(to) < 6.0,
        };
        if wrapping.is_some() || *job == Job::Fitter {
            return Input { a: ready && !p.prev_input.a, ..Input::NONE };
        }
        return Input { a: ready, ..autopilot::walk_to(pos, to) };
    }
    if now.text.contains("as it lands") {
        let left = p.boat().and_then(|b| b.lines.iter().find_map(|l| match l.state {
            port::boat::LineState::Thrown { left, .. } => Some(left),
            _ => None,
        }));
        return Input { a: left.is_some_and(|left| left <= 6), ..Input::NONE };
    }
    if now.text.contains("light") {
        let lit = p.quay.coaster().and_then(|c| quay::lit(p.frame, c.berthed_at, t.weather, &p.tuning));
        let here = port::layout::LOCKS.iter().position(|l| l.distance(pos) < 6.0);
        return Input { a: lit.is_some() && lit == here, ..autopilot::walk_to(pos, to) };
    }
    if *job == Job::Clerk {
        let forged = checks::held(t).and_then(|k| t.trucks[k].pass.as_ref()).is_some_and(|p| p.plate != p.shown);
        return Input { a: tap && !forged, b: tap && forged, ..Input::NONE };
    }
    let close = pos.distance(to) < 4.0 && vel.length() < 4.0;
    let mut go = match p.worker.hands {
        // A car: lined up over its bay first, then straight down into it.
        Hands::Car { .. } if (pos.x - to.x).abs() > 1.0 => autopilot::walk_to(pos, vec2(to.x, pos.y)),
        Hands::Forklift | Hands::Crane | Hands::Tractor | Hands::Stacker | Hands::Barge | Hands::Launch => drive(pos, vel, to),
        _ => autopilot::walk_to(pos, to),
    };
    if close && (p.worker.hands != Hands::Crane || t.crane.steady(&p.tuning)) {
        go = Input::NONE;
        // The fuel hand lets go on the line; the rest hold on or press once.
        go.a = if *job == Job::Fuel && p.worker.hands == Hands::Nozzle {
            p.boat().is_some_and(|b| b.tank < p.tuning.fuel.done_at * b.tank_full + 1.0)
        } else {
            now.text.contains("old Z") || tap
        };
    }
    go
}

/// Plays `job`'s practice as the newcomer, having first stood `reading`
/// steps over what it says, and says how it ended.
fn learn(job: Job, reading: u32) -> Result<f32, String> {
    let mut world = in_practice(job);
    play(&mut world, reading, |_| Input::NONE);
    for k in 0..60 * 150 {
        match stage(&world) {
            Stage::Passed { .. } => return Ok(k as f32 / 60.0),
            Stage::Failed { why, .. } => return Err(format!("failed: {why}")),
            _ => {}
        }
        play(&mut world, 1, newcomer);
    }
    let Stage::Practice { step, .. } = stage(&world) else { return Err("left".to_string()) };
    Err(format!("stuck on step {}: {:?}", step + 1, courses::course(job).steps[*step].text))
}

fn all(reading: u32) {
    let mut wrong = Vec::new();
    for course in &COURSES {
        match learn(course.job, reading) {
            Ok(took) => println!("{:?}: {took:.1} s", course.job),
            Err(why) => wrong.push(format!("{:?}: {why}", course.job)),
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn every_course_is_passed_by_doing_only_what_it_shows() {
    all(0);
}

#[test]
fn every_course_waits_for_someone_who_reads_it_first() {
    // A minute and a half over the first line, then the work.
    all(90 * 60);
}

#[test]
fn nobody_gets_stuck_however_they_fumble() {
    for course in &COURSES {
        for seed in 0..16u64 {
            let mut world = in_practice(course.job);
            let mut rng = Rng::new(seed * 31 + course.job.index() as u64);
            // Half a minute of pressing anything between tries at the line.
            let mut any = Input::NONE;
            for k in 0..60 * 30 {
                if k % 12 == 0 {
                    let mut press = |share: f32| rng.chance(share);
                    any = Input {
                        left: press(0.3),
                        right: press(0.3),
                        up: press(0.3),
                        down: press(0.3),
                        a: press(0.4),
                        b: press(0.1),
                        ..Input::NONE
                    };
                }
                if !matches!(stage(&world), Stage::Practice { .. }) {
                    break;
                }
                play(&mut world, 1, |w| if k / 200 % 2 == 0 { newcomer(w) } else { any });
            }
            // From there the line and arrow still lead to the end, or the
            // card says why not.
            let mut left = 60 * 150;
            while matches!(stage(&world), Stage::Practice { .. }) && left > 0 {
                play(&mut world, 1, newcomer);
                left -= 1;
            }
            assert!(left > 0, "{:?}, seed {seed}: stuck, the line {:?}", course.job, line(&world));
        }
    }
}

/// The yellow line now.
fn line(world: &World) -> &'static str {
    match stage(world) {
        Stage::Practice { job, world, step, .. } => training::step_line(*job, world, *step),
        _ => "",
    }
}

/// Draws every step of `job`'s course as the newcomer meets it, on one sheet:
/// its card, each step soon after it shows and just before it is done, and
/// how it ends.
fn sheet(job: Job) {
    let mut world = at("full_port");
    world.training = training::Training::pier_known();
    let pick = world.port.jobs().iter().position(|j| *j == job).unwrap();
    world.training.open = Some(Shed { pick, stage: Stage::Brief { job } });
    let mut shots = vec![render(&world, Overlay::Off)];
    let mut world = in_practice(job);
    let shown = |w: &World| match stage(w) {
        Stage::Practice { step, .. } => Some(*step),
        _ => None,
    };
    let (mut last, mut since) = (shown(&world), 0);
    let mut before = render(&world, Overlay::Off);
    for _ in 0..60 * 150 {
        if since == 30 {
            shots.push(render(&world, Overlay::Off));
        }
        play(&mut world, 1, |w| if since < 30 { Input::NONE } else { newcomer(w) });
        since += 1;
        let now = shown(&world);
        if now != last {
            shots.push(before);
            (last, since) = (now, if now == Some(0) { 0 } else { 20 });
        }
        before = render(&world, Overlay::Off);
        if now.is_none() {
            break;
        }
    }
    play(&mut world, 40, |_| Input::NONE);
    shots.push(render(&world, Overlay::Off));
    let (across, w, h) = (3, CANVAS_W + 4, CANVAS_H + 4);
    let mut image = Image::new(across * w, (shots.len() as u32).div_ceil(across) * h, Color::rgb(90, 90, 90));
    for (k, shot) in (0..).zip(&shots) {
        image.paste(k % across * w, k / across * h, shot);
    }
    let out = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("out/courses");
    std::fs::create_dir_all(&out).unwrap();
    image.write_png(out.join(format!("{:02}_{job:?}.png", job.index())), 2).unwrap();
}

/// Pictures to look at, not a check: `cargo test --test newcomer -- --ignored`
/// writes a sheet of each course in `out/courses`.
#[test]
#[ignore = "draws pictures to look at"]
fn sheets_of_every_course() {
    std::thread::scope(|s| {
        for k in 0..4 {
            s.spawn(move || COURSES.iter().skip(k).step_by(4).for_each(|c| sheet(c.job)));
        }
    });
}
