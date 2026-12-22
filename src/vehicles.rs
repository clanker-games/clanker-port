//! The port's vehicles as they run: the forklift, the yard tractors and reach
//! stackers, the road trucks, the warehouse's dock truck and the ferry's cars.
//!
//! Nothing here is state of its own. How each one runs, `Run`, is read from
//! the world: its engine is on while someone is at the wheel or it is on the
//! road, and its speed is its own. From that its sprite's frame turns its
//! wheels by how far along it stands and lifts its body a pixel on its
//! springs, shuddering at idle and jolting over the slabs under way; its pipe
//! puffs exhaust; a yard machine's beacon turns; its lamps light the way after
//! dusk (`lamps`); and its engine hums where it is (`voices`), louder and
//! higher the faster it goes.

use engine::prelude::*;

use crate::ferry::{Car, Spot as CarSpot};
use crate::gate::{Phase, Truck};
use crate::scene::pal;
use crate::terminal::Terminal;
use crate::warehouse::DockTruck;
use crate::worker::Hands;
use crate::{World, layout};

/// How far a vehicle goes for its wheels to step on a frame, in pixels: its
/// sprites' hubs go round an eighth of a turn a frame.
pub const TURN_STEP: f32 = 3.0;

/// A vehicle under way jolts a pixel up once in this many pixels, crossing a
/// slab's joint.
pub const JOLT: f32 = 16.0;

/// Steps between a running engine's puffs at idle, and the fewest flat out.
pub const PUFF_IDLE: u64 = 24;
pub const PUFF_FAST: u64 = 7;

/// Steps a puff of exhaust lasts.
pub const PUFF_LIFE: u64 = 28;

/// Steps for a beacon to go round.
pub const BEACON: u64 = 36;

/// How far a headlight's beam reaches after dusk, and a beacon's flash.
pub const HEADLIGHT: f32 = 44.0;
pub const BEACON_GLOW: f32 = 14.0;

/// How a vehicle is running this frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Run {
    /// Its engine is on: someone is at the wheel, or it is on the road.
    pub on: bool,
    /// How fast it goes, in pixels a second.
    pub speed: f32,
    /// The fastest it goes.
    pub top: f32,
}

impl Run {
    pub const OFF: Run = Run { on: false, speed: 0.0, top: 1.0 };

    pub fn moving(&self) -> bool {
        self.speed > 1.0
    }

    /// Its speed as a share of its top, 0 to 1.
    pub fn share(&self) -> f32 {
        (self.speed / self.top.max(1.0)).clamp(0.0, 1.0)
    }
}

fn driven(world: &World, hands: Hands, east: bool) -> bool {
    world.workers().iter().any(|w| w.hands == hands && w.east == east)
}

/// The forklift, or with `second` the second: on while someone drives it.
pub fn forklift(world: &World, second: bool) -> Run {
    let Some(f) = world.quay.lift(second) else {
        return Run { on: false, speed: 0.0, top: world.tuning.forklift.top };
    };
    let on = world.workers().iter().any(|w| w.hands == Hands::Forklift && w.unit == u8::from(second)) || f.speed() > 0.0;
    Run { on, speed: f.speed(), top: world.tuning.forklift.top }
}

/// A berth's yard tractor, `east` for the east berth's: on while someone
/// drives it or it rolls.
pub fn tractor(world: &World, t: &Terminal, east: bool) -> Run {
    let speed = t.tractor.speed();
    Run { on: driven(world, Hands::Tractor, east) || speed > 0.0, speed, top: world.tuning.tractor.top }
}

/// A berth's reach stacker `unit`, as `tractor`.
pub fn stacker(world: &World, t: &Terminal, unit: usize, east: bool) -> Run {
    let speed = t.stackers[unit].speed();
    let driven = world.workers().iter().any(|w| w.hands == Hands::Stacker && w.east == east && usize::from(w.unit) == unit);
    Run { on: driven || speed > 0.0, speed, top: world.tuning.stacker.top }
}

/// A road truck at the gate: on unless parked in its bay, and moving until it
/// reaches where the queue or its bay holds it.
pub fn truck(world: &World, t: &Terminal, k: usize) -> Run {
    let top = world.tuning.gate.truck_speed;
    let truck: &Truck = &t.trucks[k];
    let moving = match truck.phase {
        Phase::Parked => return Run { top, ..Run::OFF },
        Phase::Out => true,
        Phase::In => crate::checks::targets(t).get(k).is_some_and(|&to| to != truck.pos),
    };
    Run { on: true, speed: if moving { top } else { 0.0 }, top }
}

/// The warehouse's dock truck, as a road truck.
pub fn dock_truck(world: &World, truck: &DockTruck) -> Run {
    let top = world.tuning.gate.truck_speed;
    let moving = match truck.phase {
        Phase::Parked => return Run { top, ..Run::OFF },
        Phase::Out => true,
        Phase::In => truck.pos.x != crate::warehouse::dock().x,
    };
    Run { on: true, speed: if moving { top } else { 0.0 }, top }
}

/// A ferry's car: on while it is driven, moving while its driver steers.
pub fn car(world: &World, car: &Car) -> Run {
    let top = world.tuning.ferry.drive;
    if car.spot != CarSpot::Driven {
        return Run { top, ..Run::OFF };
    }
    let moving = world.workers().iter().any(|w| w.hands == (Hands::Car { car: car.id }) && w.walked > 0);
    Run { on: true, speed: if moving { top } else { 0.0 }, top }
}

/// How far along a vehicle at `pos` stands, the way it faces: its wheels turn
/// by it, forward as it grows.
fn along(pos: Vec2, facing_left: bool) -> f32 {
    (if facing_left { -pos.x } else { pos.x }) + pos.y
}

/// Whether a running vehicle's body is up a pixel on its springs: a shudder at
/// idle, two steps in eight, and a jolt over each slab's joint under way.
pub fn up(pos: Vec2, facing_left: bool, run: Run, clock: u64, seed: u32) -> bool {
    if !run.on {
        false
    } else if run.moving() {
        along(pos, facing_left).rem_euclid(JOLT) < 2.0
    } else {
        (clock / 2 + u64::from(seed)).is_multiple_of(4)
    }
}

/// The frame of a vehicle's sprite, as `art/make_art.py` draws them: its
/// wheels turned by how far along it stands, and its body up a pixel by `up`.
pub fn frame(pos: Vec2, facing_left: bool, run: Run, clock: u64, seed: u32) -> u32 {
    let turn = (along(pos, facing_left) / TURN_STEP).floor().rem_euclid(4.0) as u32;
    turn + if up(pos, facing_left, run, clock, seed) { 4 } else { 0 }
}

/// How far up the body is drawn, for what rides on it: -1 when `up`.
pub fn lift(pos: Vec2, facing_left: bool, run: Run, clock: u64, seed: u32) -> f32 {
    if up(pos, facing_left, run, clock, seed) { -1.0 } else { 0.0 }
}

/// Puffs of exhaust from a running engine's pipe at `pipe`: one now and then
/// at idle, more under way. Each rises and spreads from where the pipe was,
/// left behind as the vehicle drives on at `vel`: grey as it leaves the pipe,
/// then paler, and at the last only lightening what is under it a shade, as
/// it thins away.
#[allow(clippy::too_many_arguments)]
pub fn exhaust(d: &mut DrawList, pipe: Vec2, vel: Vec2, run: Run, clock: u64, seed: u32, tag: &'static str, id: u32) {
    if !run.on {
        return;
    }
    let gap = if run.moving() {
        PUFF_FAST + ((PUFF_IDLE / 2 - PUFF_FAST) as f32 * (1.0 - run.share())) as u64
    } else {
        PUFF_IDLE
    };
    let first = (clock + u64::from(seed) * 7) % gap;
    let mut age = first;
    while age < PUFF_LIFE {
        let t = age as f32 * DT;
        let old = age as f32 / PUFF_LIFE as f32;
        let at = pipe - vel * t + vec2(3.0 * t, -14.0 * t);
        if old < 0.35 {
            d.rect(Rect::new(at.x.round(), at.y.round(), 1.0, 1.0), pal::IRON_LIT).tag(tag, id);
        } else if old < 0.7 {
            d.rect(Rect::new(at.x.round(), at.y.round(), 2.0, 2.0), pal::HULL_DARK).tag(tag, id);
        } else {
            d.circle(at, 1.5, pal::HULL_DARK).blend(Blend::Lighter).tag(tag, id);
        }
        age += gap;
    }
}

/// The amber beacon on a yard machine's roof, its middle at `at`: dull while
/// the engine is off, turning while it runs, a flash once a round.
pub fn beacon(d: &mut DrawList, at: Vec2, run: Run, clock: u64, seed: u32, tag: &'static str, id: u32) {
    let color = if !run.on {
        pal::BRASS
    } else if flashing(clock, seed) {
        pal::YELLOW
    } else {
        pal::VEST
    };
    d.rect(Rect::new(at.x - 1.0, at.y - 1.0, 2.0, 2.0), color).tag(tag, id);
    if run.on && flashing(clock, seed) {
        d.rect(Rect::new(at.x - 1.0, at.y - 1.0, 1.0, 1.0), pal::HULL_LIT).tag(tag, id);
    }
}

/// Whether a running beacon shows its lamp this step: a quarter of each round.
pub fn flashing(clock: u64, seed: u32) -> bool {
    (clock + u64::from(seed) * 11) % BEACON < BEACON / 4
}

/// A lamp of a running vehicle after dusk: a headlight's beam the way it
/// faces, or a beacon's flash all round.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lamp {
    pub at: Vec2,
    /// The beam's way, in radians, or `None` for a beacon.
    pub toward: Option<f32>,
}

/// Where a point `dx` along a sprite facing right is, mirrored for one
/// facing left as the engine mirrors a sprite about its origin.
pub fn ahead(pos: Vec2, dx: f32, dy: f32, facing_left: bool) -> Vec2 {
    pos + vec2(if facing_left { -dx - 1.0 } else { dx }, dy)
}

fn way(facing_left: bool) -> f32 {
    if facing_left { std::f32::consts::PI } else { 0.0 }
}

/// Where a beacon two pixels wide sits, its middle `dx` along a sprite facing
/// right: mirrored whole, as the sprite under it is.
fn roof(pos: Vec2, dx: f32, dy: f32, facing_left: bool) -> Vec2 {
    pos + vec2(if facing_left { -dx } else { dx }, dy)
}

/// Where the forklift's beacon sits, on its guard.
pub fn forklift_beacon(pos: Vec2, facing_left: bool) -> Vec2 {
    roof(pos, 0.0, -20.0, facing_left)
}

/// Where a tractor's beacon sits, on its cab's roof.
pub fn tractor_beacon(pos: Vec2, facing_left: bool) -> Vec2 {
    roof(pos, 15.0, -10.0, facing_left)
}

/// What sets one stacker's shudder, puffs and beacon off from another's.
pub fn stacker_seed(unit: usize) -> u32 {
    2 + 5 * unit as u32
}

/// Where a stacker's beacon sits, on the engine cover at its back, clear of
/// the driver in the cab.
pub fn stacker_beacon(pos: Vec2, facing_left: bool) -> Vec2 {
    roof(pos, -14.0, -6.0, facing_left)
}

/// The lamps of every running vehicle in the world, for the light after dusk:
/// headlights ahead and the yard machines' beacons when they flash. The east
/// berth's are placed where it is.
pub fn lamps(world: &World) -> Vec<Lamp> {
    let clock = world.frame;
    let mut all = Vec::new();
    let machine = |run: Run, pos: Vec2, facing_left: bool, front: Vec2, top: Vec2, seed: u32, all: &mut Vec<Lamp>| {
        if !run.on {
            return;
        }
        all.push(Lamp { at: ahead(pos, front.x, front.y, facing_left), toward: Some(way(facing_left)) });
        if flashing(clock, seed) {
            all.push(Lamp { at: top, toward: None });
        }
    };
    if world.port.quay_open() {
        for (second, f) in world.quay.lifts() {
            let beacon = forklift_beacon(f.pos, f.facing_left);
            machine(forklift(world, second), f.pos, f.facing_left, vec2(7.0, -15.0), beacon, u32::from(second) * 3, &mut all);
        }
    }
    if world.port.terminal_open() {
        let gate = world.port.gate();
        for (t, east, dx) in [(&world.terminal, false, 0.0), (&world.east, true, layout::east::DX)] {
            if east && !world.port.east_open() {
                continue;
            }
            let shift = vec2(dx, 0.0);
            let tr = &t.tractor;
            let p = tr.pos + shift;
            machine(tractor(world, t, east), p, tr.facing_left, vec2(18.0, -2.0), tractor_beacon(p, tr.facing_left), 1, &mut all);
            if gate {
                for (unit, s) in t.stackers.iter().enumerate() {
                    let p = s.pos + shift;
                    let (run, top) = (stacker(world, t, unit, east), stacker_beacon(p, s.facing_left));
                    machine(run, p, s.facing_left, vec2(15.0, -5.0), top, stacker_seed(unit), &mut all);
                }
                for (k, road) in t.trucks.iter().enumerate() {
                    if truck(world, t, k).on {
                        let left = road.phase == Phase::Out;
                        all.push(Lamp { at: ahead(road.pos + shift, 25.0, -1.0, left), toward: Some(way(left)) });
                    }
                }
            }
        }
    }
    if let Some(truck) = &world.quay.dock
        && dock_truck(world, truck).on
    {
        let out = truck.phase == Phase::Out;
        all.push(Lamp { at: ahead(truck.pos, 25.0, -1.0, out), toward: Some(way(out)) });
    }
    for c in &world.ferries.cars {
        if car(world, c).on {
            let (nose, toward) = car_nose(c);
            all.push(Lamp { at: nose, toward: Some(toward) });
        }
    }
    all
}

/// The middle of a car's nose and the way it points, in radians.
pub fn car_nose(car: &Car) -> (Vec2, f32) {
    let back = if car.back { -1.0 } else { 1.0 };
    if car.upright {
        (car.pos + vec2(0.0, 6.0 * back), if car.back { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::FRAC_PI_2 })
    } else {
        (car.pos + vec2(6.0 * back, 0.0), way(car.back))
    }
}

/// Each running engine's hum, heard where it is: the small engines of the
/// forklift and the cars, the diesels of the tractors, stackers and trucks.
/// Each is louder and higher the faster it goes; an engine left off is not
/// named. Named in the same order every frame, by kind and then by id.
pub fn voices(world: &World, voices: &mut Voices) {
    let hum = |voices: &mut Voices, sound: &'static str, run: Run, at: Vec2, level: f32, pitch: f32| {
        if run.on {
            let share = run.share();
            voices.play(sound).level(level * (0.45 + 0.55 * share)).pitch(pitch * (0.85 + 0.5 * share)).at(at.x, at.y);
        }
    };
    if world.port.quay_open() {
        for (second, f) in world.quay.lifts() {
            hum(voices, "small_engine", forklift(world, second), f.pos, 1.0, if second { 1.1 } else { 1.15 });
        }
    }
    if world.port.terminal_open() {
        let gate = world.port.gate();
        for (t, east, dx) in [(&world.terminal, false, 0.0), (&world.east, true, layout::east::DX)] {
            if east && !world.port.east_open() {
                continue;
            }
            let shift = vec2(dx, 0.0);
            hum(voices, "diesel", tractor(world, t, east), t.tractor.pos + shift, 1.0, 1.0);
            if gate {
                for (unit, s) in t.stackers.iter().enumerate() {
                    hum(voices, "diesel", stacker(world, t, unit, east), s.pos + shift, 1.0, 0.8 + 0.04 * unit as f32);
                }
                for (k, road) in t.trucks.iter().enumerate() {
                    hum(voices, "diesel", truck(world, t, k), road.pos + shift, 0.7, 0.9);
                }
            }
        }
    }
    if let Some(truck) = &world.quay.dock {
        hum(voices, "diesel", dock_truck(world, truck), truck.pos, 0.7, 0.9);
    }
    for c in &world.ferries.cars {
        hum(voices, "small_engine", car(world, c), c.pos, 0.8, 1.0);
    }
}
