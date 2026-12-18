//! Deep water (M7): the basin dredged to 12 m, a Panamax up the channel
//! under its pilot, pushed alongside by the tug, and whole days with it.

mod common;

use common::{A, B, at, play, play_until, press};
use engine::prelude::*;
use port::autopilot;
use port::day::{Day, Stage};
use port::layout::deep::{BASIN_WEST, BERTH, CHANNEL_W, MOUTH, PILOT_STATION, TUG_HOME, TUG_STAIR, TURN};
use port::mastery::Job;
use port::port::{Build, Project};
use port::terminal::{self, Class, Feeder, Phase, Terminal};
use port::worker::Hands;
use port::{Event, Tuning, World};

const UP: Input = Input { up: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };
const LEFT: Input = Input { left: true, ..Input::NONE };
const RIGHT: Input = Input { right: true, ..Input::NONE };
const UP_LEFT: Input = Input { up: true, left: true, ..Input::NONE };
const DOWN_LEFT: Input = Input { down: true, left: true, ..Input::NONE };

fn count(events: &[Event], f: impl Fn(&Event) -> bool) -> usize {
    events.iter().filter(|e| f(e)).count()
}

/// Plays a day to its summary, checking every step, with `choose`.
fn whole_day(world: &mut World, choose: impl FnMut(&World) -> Input) -> Vec<Event> {
    let limit = Day::length(&world.tuning) + port::seconds(300.0);
    play_until(world, limit, choose, |w| matches!(w.day.stage, Stage::Summary { .. }))
}

fn ship(world: &World) -> &Feeder {
    &world.terminal.feeders[0]
}

#[test]
fn the_basin_comes_after_deep_water_and_brings_a_panamax_every_other_day() {
    let tuning = Tuning::default();
    let mut world = World::empty(1, tuning.clone());
    world.ledger.money = 50_000;
    let mut events = Vec::new();
    world.port.quay = Build::Done;
    world.port.dredge = Build::Done;
    world.port.berth = Build::Done;
    let (port, money) = (&mut world.port, &mut world.ledger.money);
    assert_eq!(port.cannot_buy(Project::Basin, *money, &tuning), Some("Dredge to 9 m first."));
    port.deep = Build::Done;
    assert!(port.buy(Project::Basin, money, &tuning, &mut events));
    assert_eq!(*money, 50_000 - tuning.build.basin_cost);
    assert!(!port.panamax());
    for _ in 0..tuning.build.basin_days {
        port.morning(&mut events);
    }
    assert!(world.port.panamax());
    assert_eq!(world.port.jobs(), &Job::DEEP);
    for day in 1..=6 {
        let t = Terminal::for_day(day, &world.port, &tuning);
        let big = day % tuning.panamax.every == 0;
        assert_eq!(t.big_due.len(), usize::from(big), "day {day}");
        assert_eq!(t.due.is_empty(), big, "day {day}: a Panamax has the berth to itself");
    }
    // The port runs on east to the channel's mouth.
    assert_eq!(world.width(), CHANNEL_W);
}

#[test]
fn an_older_save_loads_with_no_basin_and_the_new_jobs_unmastered() {
    #[derive(serde::Serialize)]
    struct OldMastery {
        done: [u32; 7],
    }
    #[derive(serde::Serialize)]
    struct OldKept {
        day: u32,
        money: i64,
        mastery: OldMastery,
    }
    let old = Save::of(&OldKept { day: 9, money: 4000, mastery: OldMastery { done: [7, 6, 5, 4, 3, 2, 1] } });
    let loaded = World::load(1, Tuning::default(), &old).unwrap();
    assert_eq!(loaded.mastery.done, [7, 6, 5, 4, 3, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(loaded.port.basin, Build::Not);
    assert!(loaded.terminal.big_due.is_empty());
}

#[test]
fn a_panamax_waits_at_the_mouth_and_the_pilot_boards_at_the_station() {
    let mut world = at("basin");
    let events = play_until(&mut world, port::seconds(10.0), |_| Input::NONE, |w| !w.terminal.feeders.is_empty());
    assert_eq!(count(&events, |e| matches!(e, Event::PanamaxArriving { .. })), 1);
    assert_eq!(ship(&world).class, Class::Panamax);
    assert_eq!(ship(&world).phase, Phase::Channel);
    assert_eq!(port::hud::hint(&world), "Z: board as its pilot.");
    press(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Pilot);
    assert_eq!(world.worker.pos, ship(&world).bridge());
    // The view follows the ship out to the mouth.
    assert!(world.camera_x() > 900.0, "{}", world.camera_x());
    // Stopped, X takes the pilot back ashore at the station.
    press(&mut world, B);
    assert_eq!(world.worker.hands, Hands::Empty);
    assert_eq!(world.worker.pos, PILOT_STATION);
}

#[test]
fn the_helm_turns_the_ship_only_with_way_on_and_the_tide_sets_it_north() {
    let mut world = at("channel");
    assert_eq!(ship(&world).pos, MOUTH);
    let y = ship(&world).pos.y;
    play(&mut world, 60, |_| UP);
    assert_eq!(ship(&world).heading, 0.0, "no way on, no turn");
    assert!(ship(&world).pos.y < y - 0.5, "the tide sets it north");
    play(&mut world, 240, |_| LEFT);
    let fore = -ship(&world).vel.x;
    assert!(fore > 8.0, "ahead makes way west: {fore}");
    play(&mut world, 30, |_| UP_LEFT);
    assert!(ship(&world).heading > 0.005, "up turns the bow north: {}", ship(&world).heading);
    play(&mut world, 120, |_| DOWN_LEFT);
    assert!(ship(&world).heading < 0.0, "and down turns it south: {}", ship(&world).heading);
    // Astern takes the way off.
    let fore = -ship(&world).vel.x;
    play(&mut world, 120, |_| RIGHT);
    assert!(-ship(&world).vel.x < fore - 3.0);
}

#[test]
fn let_go_the_helm_comes_back_amidships_and_she_straightens() {
    let mut world = at("channel");
    play(&mut world, 240, |_| LEFT);
    play(&mut world, 60, |_| UP_LEFT);
    let turned = ship(&world).heading;
    assert!(turned > 0.02, "{turned}");
    play(&mut world, 240, |_| LEFT);
    let now = ship(&world).heading;
    assert!(now > 0.0 && now < turned / 3.0, "eases back to straight: {turned} to {now}");
}

#[test]
fn a_pilot_who_never_touches_the_helm_can_still_stop_her_on_the_mark() {
    // Ahead, then astern to stop, the tide setting her north the whole way:
    // pinned to the north bank, her middle can still stop by the buoys, and
    // riding along the bank is one touch, not one a graze.
    let mut world = at("channel");
    let events = play_until(
        &mut world,
        port::seconds(150.0),
        |w| {
            let s = ship(w);
            let (to_go, way) = (s.pos.x - TURN.x, -s.vel.x);
            if to_go > 140.0 || (to_go > 8.0 && way < 1.5) {
                LEFT
            } else if way > 2.5 || to_go < -8.0 {
                RIGHT
            } else {
                Input::NONE
            }
        },
        |w| ship(w).phase == Phase::Turning,
    );
    assert_eq!(count(&events, |e| matches!(e, Event::ShipTurned { .. })), 1);
    assert!(count(&events, |e| matches!(e, Event::BankTouched { .. })) <= 1);
    assert_eq!(ship(&world).spin, 0.0, "it lies as it stopped, for the tug");
}

#[test]
fn a_ship_stopped_close_under_the_top_drifts_down_to_leave_the_tug_room() {
    let mut world = at("turning");
    let half = ship(&world).class.half();
    let room = port::layout::deep::TUG_WATER.y + 2.0 * world.tuning.tug.radius + 2.0;
    let s = &mut world.terminal.feeders[0];
    s.heading = 0.0;
    s.pos.y = room + half.y - 10.0;
    let y = s.pos.y;
    play(&mut world, 1, |_| Input::NONE);
    assert!(ship(&world).pos.y - y < 1.0, "no jump");
    play(&mut world, 240, |_| Input::NONE);
    assert!(ship(&world).pos.y - half.y >= room - 1.0, "{}", ship(&world).pos.y);
}

#[test]
fn touching_a_bank_costs_once_a_touch_and_the_clean_passage() {
    let mut world = at("channel");
    let money = world.ledger.money;
    // Hard up on the helm under way: it swings into the north bank.
    let events = play(&mut world, 900, |w| if ship(w).heading < 0.3 { UP_LEFT } else { LEFT });
    let touches = count(&events, |e| matches!(e, Event::BankTouched { .. }));
    assert!(touches >= 1);
    assert!(touches < 4, "one charge for each touch, not each step: {touches}");
    let cost = world.tuning.pilot.bank_cost * touches as i64;
    assert_eq!(world.ledger.money, money - cost);
    assert!(ship(&world).touched);
    // However well it ends, the passage was not clean.
    let s = &mut world.terminal.feeders[0];
    s.pos = TURN;
    s.vel = Vec2::ZERO;
    s.heading = 0.0;
    s.contact = false;
    let events = play(&mut world, 2, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::ShipTurned { clean: false, .. })));
    assert_eq!(world.mastery.done[Job::Pilot.index()], 0);
    assert_eq!(ship(&world).phase, Phase::Turning);
    assert_eq!(world.worker.hands, Hands::Empty, "the pilot goes ashore");
    assert_eq!(world.worker.pos, PILOT_STATION);
}

#[test]
fn the_tug_turns_the_ship_at_its_end_and_moves_it_amidships() {
    let mut world = at("turning");
    assert_eq!(world.worker.hands, Hands::Tug);
    let heading = ship(&world).heading;
    assert!(heading > 0.1);
    // On the seaward side of the high, west end, pushing.
    world.terminal.tug.pos = ship(&world).at(vec2(-100.0, -21.0));
    let y = ship(&world).pos.y;
    play(&mut world, 120, |_| DOWN);
    assert!(ship(&world).heading < heading - 0.02, "pushing the high end turns it flat: {}", ship(&world).heading);
    assert!(ship(&world).pos.y > y, "and moves it toward the quay");

    // Amidships it moves without turning much.
    let mut world = at("turning");
    world.terminal.feeders[0].heading = 0.0;
    world.terminal.tug.pos = ship(&world).at(vec2(0.0, -21.0));
    play(&mut world, 120, |_| DOWN);
    assert!(ship(&world).heading.abs() < 0.005, "{}", ship(&world).heading);
    assert!(ship(&world).vel.y > 0.5, "{:?}", ship(&world).vel);
    // And the tug is held outside the hull.
    let off = world.terminal.tug.pos - ship(&world).pos;
    let (_, across) = ship(&world).axes();
    let reach = ship(&world).class.half().y + world.tuning.tug.radius;
    assert!(off.dot(across) <= -reach + 0.1, "{}", off.dot(across));
}

#[test]
fn coming_against_the_quay_fast_is_a_hard_hit() {
    let mut world = at("turning");
    let money = world.ledger.money;
    let s = &mut world.terminal.feeders[0];
    s.heading = 0.0;
    s.pos = vec2(BERTH.x, BERTH.y - 4.0);
    s.vel = vec2(0.0, 12.0);
    let events = play(&mut world, 30, |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::QuayHit { .. })), 1);
    assert_eq!(world.ledger.money, money - world.tuning.tug.hit_cost);
    assert!(ship(&world).touched);

    // Gently, it lies flat against the fenders and is alongside.
    let mut world = at("turning");
    let s = &mut world.terminal.feeders[0];
    s.heading = 0.0;
    s.spin = 0.0;
    s.pos = vec2(BERTH.x + 5.0, BERTH.y - 2.0);
    s.vel = vec2(0.0, 1.5);
    let events = play(&mut world, 60, |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::QuayHit { .. })), 0);
    assert!(events.iter().any(|e| matches!(e, Event::FeederBerthed { .. })));
    assert_eq!(ship(&world).phase, Phase::Alongside);
    assert_eq!(ship(&world).pos, BERTH);
    assert_eq!(world.mastery.done[Job::Tug.index()], 1);

    // Stopped well off its berth, its lines warp it along the fenders to it:
    // the tug only pushes across.
    let mut world = at("turning");
    let s = &mut world.terminal.feeders[0];
    s.heading = 0.0;
    s.spin = 0.0;
    s.pos = vec2(BERTH.x + 40.0, BERTH.y - 2.0);
    s.vel = vec2(0.0, 1.5);
    play(&mut world, 60, |_| Input::NONE);
    assert_eq!(ship(&world).phase, Phase::Turning, "too far along to berth yet");
    assert!(ship(&world).pos.x < BERTH.x + 39.0, "warped toward it: {}", ship(&world).pos.x);
    let events = play(&mut world, 60 * 5, |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::QuayHit { .. })), 0);
    assert!(events.iter().any(|e| matches!(e, Event::FeederBerthed { .. })));
}

/// The tug's skipper, you on the autopilot or a hire, berths every big ship
/// wherever the pilot may hand it over: off the mark either way, angled
/// either way, as far as the banks let it lie. A long ship stopped west has
/// its west end too near the tug's water to pass, and the skipper goes round
/// the east end instead; a high end too near the top to round is pushed down
/// from on top. The box berth is tried with its water whole and cut short by
/// the east berth, and the ULCV at the east berth, where it goes.
#[test]
fn the_tug_skipper_berths_a_big_ship_stopped_anywhere_off_the_mark() {
    let cases = [(Class::Panamax, false), (Class::Panamax, true), (Class::Neo, false), (Class::Neo, true), (Class::Ulcv, false)];
    for (class, outer) in cases {
        for dx in [-36.0, -18.0, 0.0, 18.0, 36.0] {
            for heading in [-0.06, -0.03, 0.0, 0.03, 0.06] {
                let east = class == Class::Ulcv;
                let mut world = if east { at("ulcv") } else { at("turning") };
                if east {
                    world.harbor.due.clear();
                    let mut rng = Rng::new(5);
                    let mut s = terminal::make(&mut rng, &mut world.ids, class, false, &world.tuning);
                    s.phase = Phase::Turning;
                    world.east.feeders.push(s);
                    world.worker.hands = Hands::Tug;
                    world.worker.east = true;
                    world.worker.pos = world.east.tug.pos + vec2(port::layout::east::DX, 0.0);
                }
                world.terminal.outer = outer;
                let t = if east { &mut world.east } else { &mut world.terminal };
                let s = &mut t.feeders[0];
                s.class = class;
                s.pos = TURN + vec2(dx, 0.0);
                s.heading = heading;
                let case = format!("{class:?} {dx} off the mark at {heading}, outer {outer}");
                let berth = |w: &World| if east { w.east.clone() } else { w.terminal.clone() };
                let mut events = Vec::new();
                for _ in 0..120 {
                    if berth(&world).feeders[0].phase == Phase::Alongside {
                        break;
                    }
                    events.extend(play(&mut world, 60, autopilot::next_input));
                }
                let t = berth(&world);
                let (s, tug) = (&t.feeders[0], t.tug.pos);
                assert_eq!(s.phase, Phase::Alongside, "{case}: the ship at {:?} {}, the tug at {tug:?}", s.pos, s.heading);
                assert_eq!(count(&events, |e| matches!(e, Event::QuayHit { .. })), 0, "{case}");
                assert_eq!(world.mastery.done[Job::Tug.index()], 1, "{case}");
            }
        }
    }
}

#[test]
fn the_tug_is_taken_and_left_at_its_stair() {
    let mut world = at("basin");
    world.terminal.big_due.clear();
    world.worker.pos = TUG_STAIR + vec2(4.0, 2.0);
    assert_eq!(port::hud::hint(&world), "Z: take the tug.");
    press(&mut world, A);
    assert_eq!(world.worker.hands, Hands::Tug);
    play(&mut world, 30, |_| UP);
    assert!(world.terminal.tug.pos.y < TUG_HOME.y - 5.0, "it drives on the water");
    // Away from its mooring it will not be left.
    play(&mut world, 60, |_| RIGHT);
    play(&mut world, 120, |_| Input::NONE);
    press(&mut world, B);
    assert_eq!(world.worker.hands, Hands::Tug);
    play_until(&mut world, 900, autopilot::next_input, |w| w.worker.hands == Hands::Empty);
    assert_eq!(world.worker.pos, TUG_STAIR);
    assert_eq!(world.terminal.tug.pos, TUG_HOME);
}

#[test]
fn the_tug_rounds_the_stern_of_a_ship_stopped_short() {
    let mut world = at("turning");
    assert_eq!(world.worker.hands, Hands::Tug);
    let r = world.tuning.tug.radius;
    // Moored west of the basin, no ship can come down on it.
    assert!(TUG_HOME.x + r < BASIN_WEST);
    // A ship stopped as far west as the basin lets it, lying straight.
    let h = ship(&world).class.half();
    let s = &mut world.terminal.feeders[0];
    (s.pos, s.heading, s.vel, s.spin) = (vec2(BASIN_WEST + h.x, TURN.y), 0.0, Vec2::ZERO, 0.0);
    // West into the small quay's water, then up past its stern.
    play(&mut world, 90, |_| LEFT);
    assert!(world.terminal.tug.pos.x < BASIN_WEST - 30.0, "{:?}", world.terminal.tug.pos);
    play(&mut world, 120, |_| UP);
    let (tug, ship) = (world.terminal.tug.pos, ship(&world));
    assert!(tug.y < ship.pos.y - h.y, "the tug is north of the hull: {tug:?}, ship {:?}", ship.pos);
}

#[test]
fn a_panamax_never_brought_in_leaves_at_overtime_unpaid() {
    let mut world = at("channel");
    world.worker.hands = Hands::Empty;
    world.worker.pos = PILOT_STATION;
    let money = world.ledger.money;
    let events = whole_day(&mut world, |_| Input::NONE);
    assert!(events.iter().any(|e| matches!(e, Event::FeederLeaving { paid: 0, .. })));
    let s = &world.day.stats;
    assert_eq!(s.lost, 1);
    assert_eq!(s.log.iter().filter(|l| l.feeder && l.paid.is_none()).count(), 1);
    assert_eq!(world.ledger.money, money);
}

#[test]
fn you_alone_can_bring_a_panamax_in_and_unload_it() {
    let mut world = at("basin");
    let money = world.ledger.money;
    let mut cargo = 0;
    let mut inputs = Vec::new();
    let events = whole_day(&mut world, |w| {
        if let Some(f) = w.terminal.feeders.first() {
            cargo = f.cargo;
        }
        let i = autopilot::next_input(w);
        inputs.push(i);
        i
    });
    common::keep_script("deep.script", &common::script_of(&inputs));
    assert!(events.iter().any(|e| matches!(e, Event::ShipTurned { clean: true, .. })), "a clean passage");
    assert_eq!(count(&events, |e| matches!(e, Event::BankTouched { .. } | Event::QuayHit { .. })), 0);
    assert_eq!(world.mastery.done[Job::Pilot.index()], 1);
    assert_eq!(world.mastery.done[Job::Tug.index()], 1);
    let s = &world.day.stats;
    let picked = count(&events, |e| matches!(e, Event::BoxPicked { .. })) as u32;
    assert!(cargo >= 8, "a box or two in each of its eight bays: {cargo}");
    assert_eq!(picked, cargo, "every box");
    assert_eq!(s.boxes, picked);
    assert_eq!(s.damaged, 0);
    let fee = world.tuning.panamax.fee;
    assert!(events.iter().any(|e| matches!(e, Event::FeederLeaving { paid, .. } if *paid == fee)), "paid in full");
    assert_eq!(world.ledger.money - money, s.earned);
    // And it is heard: the big ship's horn, the twistlocks, boxes down, the fee.
    let heard: Vec<&str> = events.iter().filter_map(port::sounds::of).collect();
    for name in ["big_horn", "step_on", "scrape", "lock_on", "box_down", "coin", "mastery"] {
        assert_eq!(heard.contains(&name), name != "scrape", "{name}");
    }
}

#[test]
fn a_full_crew_brings_the_panamax_in_through_a_day() {
    for seed in 1..=2 {
        let tuning = Tuning { start: "deep_crew".to_string(), ..Tuning::default() };
        let mut world = World::new(seed, tuning);
        let money = world.ledger.money;
        let events = whole_day(&mut world, |_| Input::NONE);
        let s = &world.day.stats;
        assert!(events.iter().any(|e| matches!(e, Event::ShipTurned { .. })), "seed {seed}");
        assert!(events.iter().any(|e| matches!(e, Event::FeederBerthed { .. })), "seed {seed}");
        let picked = count(&events, |e| matches!(e, Event::BoxPicked { .. })) as u32;
        assert!(picked >= 8, "seed {seed}: {picked} boxes picked");
        assert_eq!(s.boxes, picked, "seed {seed}");
        assert_eq!(s.lost, 0, "seed {seed}");
        assert_eq!(world.ledger.money - money, s.earned - s.wages, "seed {seed}");
        common::check_saves(&world, &events);
    }
}

#[test]
fn the_board_and_the_scene_show_the_panamax_and_the_tug() {
    let world = at("channel");
    let rows = port::board::rows(&world, port::board::Tab::Ships);
    let has = |rows: &[port::board::Row], want: &str| rows.iter().any(|r| r.cells.iter().any(|(_, text, _)| text == want));
    assert!(has(&rows, "Panamax"));
    assert!(has(&rows, "Pilot"));
    let world = at("turning");
    let rows = port::board::rows(&world, port::board::Tab::Ships);
    assert!(has(&rows, "Tug"));
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("tug").count() > 0);
    assert!(list.tagged("berth_mark").count() > 0);
    assert!(list.tagged("buoy").count() > 4);

    // The summary still fits with nine jobs.
    let mut world = at("deep_crew");
    world.day.stage = Stage::Summary { since: 0 };
    let mut list = DrawList::new();
    world.draw(&mut list);
    let top = port::board::SUMMARY_BOARD.y;
    for c in list.tagged("hud") {
        if let Op::Text { pos, text, .. } = &c.op {
            assert!(pos.y + 8.0 <= top + 0.01 || pos.y >= top, "{text:?} at {pos:?} runs into the buttons");
        }
    }
}

#[test]
fn the_headland_is_turf_and_gorse_with_a_path_to_the_lighthouse() {
    let world = at("channel");
    let mut list = DrawList::new();
    world.draw(&mut list);
    let sprites = |tag: &str, want: &str| {
        list.tagged(tag).filter(|c| matches!(c.op, Op::Sprite { name, .. } if name == want)).count()
    };
    assert!(sprites("headland", "turf") > 40, "the grass is laid in turf tiles");
    assert!(sprites("gorse", "gorse") > 3, "gorse grows on it");
    // No flat bright green under it any more.
    let bright = list.tagged("headland").filter(|c| matches!(c.op, Op::Rect { color, .. } if color == port::scene::pal::GREEN)).count();
    assert_eq!(bright, 0);
    // The footpath runs to the lighthouse and stops at it.
    let lighthouse = list.tagged("lighthouse").find_map(|c| match c.op {
        Op::Sprite { pos, .. } => Some(pos),
        _ => None,
    });
    let path_end = list
        .tagged("footpath")
        .filter_map(|c| match c.op {
            Op::Rect { rect, .. } => Some(rect.right()),
            _ => None,
        })
        .fold(f32::MIN, f32::max);
    let light = lighthouse.expect("the lighthouse");
    assert!((light.x - 12.0..=light.x).contains(&path_end), "path ends at {path_end}, light at {}", light.x);
}

/// The highest (least y) point of the hull as drawn, and of its rectangle.
fn tops(s: &Feeder) -> (f32, f32) {
    let drawn = port::deep::outline(s).into_iter().map(|p| s.at(p).y).fold(f32::MAX, f32::min);
    let h = s.class.half();
    let boxed = [vec2(-h.x, -h.y), vec2(h.x, -h.y)].into_iter().map(|p| s.at(p).y).fold(f32::MAX, f32::min);
    (drawn, boxed)
}

#[test]
fn a_big_ships_bow_meets_a_bank_only_where_it_is_drawn() {
    let mut world = at("channel");
    let north = port::layout::deep::NORTH_BANK;
    let s = &mut world.terminal.feeders[0];
    // Bow swung north: the rectangle's corner is past the bank, the drawn
    // bow, tapering to its tip, is not.
    s.heading = 0.15;
    s.pos = vec2(1150.0, 60.0);
    s.vel = Vec2::ZERO;
    s.spin = 0.0;
    let lift = s.pos.y - tops(s).0;
    s.pos.y = north + 1.0 + lift;
    let (drawn, boxed) = tops(s);
    assert!(boxed < north && drawn > north, "drawn {drawn}, rectangle {boxed}");
    let at = s.pos;
    let events = play(&mut world, 1, |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::BankTouched { .. })), 0);
    assert!(ship(&world).pos.distance(at) < 0.5, "not pushed off a bank it does not meet");
    let outline = port::deep::outline(ship(&world));
    let tip = outline.iter().map(|p| p.x).fold(f32::MAX, f32::min);
    let half = ship(&world).class.half().x;
    assert!(tip < 2.0 - half, "the outline runs to the bow's tip: {tip}");
}

#[test]
fn leaning_on_a_bank_as_the_tide_sets_her_costs_nothing() {
    let mut world = at("channel");
    let north = port::layout::deep::NORTH_BANK;
    let s = &mut world.terminal.feeders[0];
    s.heading = 0.0;
    s.pos = vec2(1150.0, north + s.class.half().y + 1.0);
    s.vel = Vec2::ZERO;
    let money = world.ledger.money;
    // The tide sets her north onto the bank and holds her there.
    let events = play(&mut world, 600, |_| Input::NONE);
    assert_eq!(count(&events, |e| matches!(e, Event::BankTouched { .. })), 0);
    assert_eq!(world.ledger.money, money);
    assert!(!ship(&world).touched);
    assert!(tops(ship(&world)).0 >= north - 0.5, "held off the bank");
    // Swung hard into it under way, it touches.
    let events = play(&mut world, 900, |w| if ship(w).heading < 0.3 { UP_LEFT } else { LEFT });
    assert!(count(&events, |e| matches!(e, Event::BankTouched { .. })) >= 1);
}
