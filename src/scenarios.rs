//! The starts that tests and `sim` begin from, named by the tuning's `start`.
//!
//! `cargo sim run --set start=moored --shot end` shows one. Each clears the
//! day's schedule, so no other boat comes in unless the scenario says so:
//! "hired", "careless" and "port_crew" keep a whole day's boats, for the hands
//! to work; "quay" keeps the day's coasters, "berth" the day's feeder, and
//! "berth_crew" everything.

use engine::prelude::*;

use crate::board::{Board, Tab};
use crate::mastery::Job;
use crate::{World, crew, day, seconds};
use crate::boat::{self, Boat, LineState, Phase};
use crate::day::{Day, Stage};
use crate::layout::{ANCHORAGE, BERTH, BOLLARDS, PUMP, quay_below};
use crate::forklift::{Pallet, Spot};
use crate::layout::{BERTHS, LOCKS};
use crate::port::Build;
use crate::quay::{Coaster, Lock, Phase as Phase2, Quay};
use crate::layout::deep::{MOUTH, PILOT_STATION, TURN};
use crate::layout::terminal::LANE_Y;
use crate::stores::Item;
use crate::terminal::{Boxed, Class, Feeder, Phase as FeederPhase, Spot as BoxSpot, Terminal};
use crate::weather::Weather;
use crate::worker::Hands;

/// The names `build` knows, besides "pier".
pub const NAMES: [&str; 80] = [
    "lines_waiting",
    "moored",
    "fueled",
    "stores_order",
    "taut",
    "two_waiting",
    "closing",
    "summary",
    "hiring",
    "hired",
    "careless",
    "building",
    "quay",
    "coaster_lashing",
    "coaster_unloading",
    "forklift",
    "port_crew",
    "board",
    "berth",
    "feeder",
    "crane_load",
    "berth_crew",
    "basin",
    "channel",
    "turning",
    "deep_crew",
    "reefer",
    "customs",
    "neo",
    "east",
    "east_busy",
    "east_passing",
    "east_crew",
    "anchorage",
    "ulcv",
    "ulcv_crew",
    "gate",
    "gate_crew",
    "stacker",
    "rail",
    "long_train",
    "rail_crew",
    "warehouse",
    "warehouse_crew",
    "lift_crew",
    "windy",
    "foggy",
    "contract",
    "pier_wind",
    "pier_fog",
    "dusk",
    "night_yard",
    "night_pier",
    "freight",
    "line_ships",
    "full_port",
    "bunker",
    "bunker_pumping",
    "bunker_crew",
    "broken_crane",
    "fitter_crew",
    "gate_checks",
    "clerk_crew",
    "yard_fire",
    "fire_crew",
    "goals",
    "ferry",
    "ferry_crew",
    "market",
    "market_crew",
    "storm",
    "storm_crew",
    "moorings",
    "moorings_crew",
    "shunt",
    "shunt_crew",
    "stacker_crew",
    "coal",
    "training",
    "course",
];

/// Sets up the moment `name` names. Panics on a name it does not know.
pub fn build(world: &mut World, name: &str) {
    world.day.schedule.clear();
    match name {
        // The crane with a box on its spreader, on a windy day.
        "windy" => {
            build(world, "crane_load");
            world.terminal.weather = Weather::Wind;
        }
        // Piloting a Panamax up the channel, on a foggy day.
        "foggy" => {
            build(world, "channel");
            world.terminal.weather = Weather::Fog;
        }
        // Ships at the outer anchorage, the board open on the Ships tab with
        // a shipping line's contract on offer at the top.
        "contract" => {
            build(world, "anchorage");
            world.port.contracts.offer = Some(crate::contracts::offer(world.day.number, &world.tuning));
        }
        // The railhead built and a rail freight firm's haulage deal on offer,
        // the board open at the Ships tab.
        "freight" => {
            build(world, "rail");
            world.port.haulage.offer = Some(crate::contracts::freight_offer(world.day.number, &world.tuning));
            world.board = Some(Board::open(Tab::Ships));
        }
        // The anchorage under a contract taken yesterday: the feeder still in
        // its window is the line's, marked on the Ships tab.
        "line_ships" => {
            build(world, "contract");
            let day = world.day.number;
            world.port.contracts.take(day - 1);
            let k = 1.min(world.harbor.anchored.len() - 1);
            let ship = &mut world.harbor.anchored[k];
            ship.window = world.harbor.since[k] + seconds(world.tuning.contract.window);
            let id = ship.id;
            if let Some(run) = &mut world.port.contracts.running {
                run.ships.push(id);
                run.seen = (day, 1);
            }
        }
        // A clear morning from day 31 on with everything on the Build tab
        // built, every job mastered but nobody hired, five stars, $40000 in
        // hand, and the day's contract and haulage deal on offer: the whole
        // port to try.
        "full_port" => {
            for project in crate::port::Project::ALL {
                *world.port.build_mut(project) = Build::Done;
            }
            for job in world.port.jobs() {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
            }
            world.port.reputation.0 = 95;
            world.ledger.money = 40_000;
            let clear = (31..).find(|day| Weather::of_day(*day, &world.tuning) == Weather::Clear).unwrap_or(31);
            let mut events = Vec::new();
            world.start_day(clear, &mut events);
        }
        // A new game's port the morning its small quay opens (M42): only the
        // pier's jobs learned, the quay's two courses waiting at the training
        // shed; you a few steps west of its door.
        "training" => {
            open_quay(world);
            world.quay.due.clear();
            world.training = crate::training::Training::pier_known();
            world.worker.pos = crate::layout::training::DOOR + vec2(-20.0, 0.0);
        }
        // The whole port built and only the pier's jobs learned, you in the
        // shed in the pilot's course, at the post as the Panamax comes.
        "course" => {
            build(world, "full_port");
            world.training = crate::training::Training::pier_known();
            world.worker.pos = crate::layout::training::DOOR;
            let p = crate::training::practice_of(Job::Pilot, &world.tuning);
            let pick = world.port.jobs().iter().position(|j| *j == Job::Pilot).unwrap_or(0);
            let stage = crate::training::Stage::Practice { job: Job::Pilot, world: Box::new(p), step: 0, age: 0 };
            world.training.open = Some(crate::training::Shed { pick, stage });
        }
        // The boat's lines waiting on a windy day: a thrown line blows east.
        "pier_wind" => {
            build(world, "lines_waiting");
            world.terminal.weather = Weather::Wind;
        }
        // A boat moored at the pier in fog.
        "pier_fog" => {
            build(world, "moored");
            world.terminal.weather = Weather::Fog;
        }
        // Just before closing on the pier: the light going, the lamps on.
        "dusk" => {
            build(world, "moored");
            world.day.clock = Day::length(&world.tuning) - seconds(4.0);
        }
        // In overtime on the pier, under floodlights.
        "night_pier" => {
            build(world, "moored");
            world.port.lights = Build::Done;
            world.day.clock = Day::length(&world.tuning) + world.overtime() / 2;
        }
        // Late in overtime at the box berth, under floodlights.
        "night_yard" => {
            build(world, "crane_load");
            world.port.lights = Build::Done;
            world.day.clock = Day::length(&world.tuning) + world.overtime() * 4 / 5;
        }
        "lines_waiting" => {
            let boat = berthed(world);
            world.worker.pos = quay_below(boat.line_origin(0));
            world.boats.push(boat);
        }
        "moored" => {
            let boat = moored(world);
            world.worker.pos = PUMP + vec2(10.0, 0.0);
            world.boats.push(boat);
        }
        "fueled" => {
            let mut boat = moored(world);
            boat.sold = boat.tank_full - boat.tank;
            boat.tank = boat.tank_full;
            boat.fueled = true;
            boat.order.clear();
            world.worker.pos = BOLLARDS[0] + vec2(0.0, 4.0);
            world.boats.push(boat);
        }
        "stores_order" => {
            // Moored, fueled, and wanting ice and rope.
            let mut boat = moored(world);
            boat.wants_fuel = false;
            boat.order = vec![Item::Ice, Item::Rope];
            world.worker.pos = crate::layout::at(200.0, 140.0);
            world.boats.push(boat);
        }
        "taut" => {
            // Moored at a tide that has since moved past the slack.
            let mut boat = moored(world);
            boat.wants_fuel = false;
            boat.order.clear();
            let tide = world.tide();
            let off = world.tuning.tide.slack + 0.2;
            boat.lines[0].tide_at = if tide > 0.0 { tide - off } else { tide + off };
            world.worker.pos = BOLLARDS[0] + vec2(20.0, 6.0);
            world.boats.push(boat);
        }
        "two_waiting" | "board" => {
            // One boat at the berth, two more at anchor; for "board", the
            // day's boats still due and the port board open on the ships.
            let boat = berthed(world);
            world.boats.push(boat);
            for k in 0..2 {
                let mut boat = Boat::new(world.ids.next_id(), &mut world.rng, &world.tuning);
                boat.phase = Phase::Waiting;
                boat.pos = vec2(ANCHORAGE.x + k as f32 * 58.0, ANCHORAGE.y);
                world.boats.push(boat);
            }
            if name == "board" {
                world.day.clock = seconds(60.0);
                world.day.schedule = day::plan(&mut world.rng, &world.tuning);
                world.day.schedule.retain(|at| *at > seconds(60.0));
                world.board = Some(Board::open(Tab::Ships));
            }
        }
        "closing" => {
            // Closing time, the last boat moored and fueled.
            world.day.clock = Day::length(&world.tuning) - 1;
            let mut boat = moored(world);
            boat.wants_fuel = false;
            boat.order.clear();
            world.worker.pos = BOLLARDS[0] + vec2(0.0, 4.0);
            world.boats.push(boat);
        }
        "summary" => {
            world.day.clock = Day::length(&world.tuning);
            world.day.stats.served = 4;
            world.day.stats.lost = 1;
            world.day.stats.earned = 412;
            world.ledger.money = 412;
            world.day.stage = Stage::Summary { since: 0 };
        }
        "hiring" => {
            world.mastery.done[Job::Lines.index()] = world.tuning.mastery.lines[2];
            world.mastery.done[Job::Fuel.index()] = world.tuning.mastery.fuel[1];
            world.day.clock = Day::length(&world.tuning);
            world.day.stage = Stage::Summary { since: seconds(1.0) };
            world.board = Some(Board::open(Tab::Crew));
        }
        // A whole day with a hand at every job, and the boats due as usual.
        "hired" | "careless" => {
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            for job in Job::PIER {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                let mut hand = crew::candidate(job, 1, &world.tuning);
                if name == "careless" {
                    hand.care = 0.1;
                }
                world.crew.push(hand);
            }
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // The board's building tab at the end of a day, with money to build.
        "building" => {
            world.ledger.money = 5000;
            world.day.clock = Day::length(&world.tuning);
            world.day.stage = Stage::Summary { since: seconds(1.0) };
            world.board = Some(Board::open(Tab::Build));
        }
        // The morning the quay opens, its coasters due; no fishing boats.
        "quay" => {
            open_quay(world);
            world.worker.pos = crate::layout::at(440.0, 130.0);
        }
        // A coaster alongside, its locks still on, you at the first.
        "coaster_lashing" => {
            open_quay(world);
            world.quay.due.clear();
            let c = alongside(world, Phase2::Unlashing);
            world.quay.coasters.push(c);
            world.worker.pos = LOCKS[0];
        }
        // A coaster unloading, a pallet on the apron, you by the forklift.
        "coaster_unloading" => {
            open_quay(world);
            world.quay.due.clear();
            let mut c = alongside(world, Phase2::Unloading);
            c.landed = 1;
            c.derrick = seconds(world.tuning.coaster.derrick_seconds);
            world.quay.coasters.push(c);
            let id = world.ids.next_id();
            world.quay.pallets.push(Pallet { id, spot: Spot::Apron, damaged: false, paid: false });
            world.worker.pos = world.quay.forklift.pos + vec2(-10.0, -2.0);
        }
        // You on the forklift with a pallet on the forks, near the yard.
        "forklift" => {
            open_quay(world);
            world.quay.due.clear();
            let id = world.ids.next_id();
            world.quay.pallets.push(Pallet { id, spot: Spot::Forks, damaged: false, paid: false });
            world.quay.forklift.pos = crate::layout::at(520.0, 140.0);
            world.worker.hands = Hands::Forklift;
            world.worker.pos = world.quay.forklift.pos;
        }
        // A whole day at the grown port, a hand at every job.
        "port_crew" => {
            open_quay(world);
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            for job in Job::QUAY {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                world.crew.push(crew::candidate(job, 1, &world.tuning));
            }
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // The morning the container berth opens, dredged, its feeder due;
        // nothing else comes. You stand by the crane's ladder.
        "berth" => {
            open_berth(world);
            world.quay.due.clear();
            world.worker.pos = world.terminal.crane.ladder() + vec2(-8.0, 6.0);
        }
        // The bunker barge at its mooring (M30), a feeder alongside the box
        // berth wanting fuel and nothing else due; you by the barge's stair.
        "bunker" => {
            world.port.bunker = Build::Done;
            open_berth(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            let mut f = feeder_alongside(world);
            f.bunker = crate::bunker::Bunker::Wants;
            world.terminal.feeders.push(f);
            world.worker.pos = crate::bunker::STAIR + vec2(0.0, 4.0);
        }
        // On the barge off the feeder's flag, the hose on and half pumped.
        "bunker_pumping" => {
            build(world, "bunker");
            let f = &world.terminal.feeders[0];
            world.barge.pos = crate::bunker::point(f, 0.0);
            world.barge.at = Some((false, f.id));
            world.barge.pumped = crate::seconds(world.tuning.bunker.pump) / 2;
            world.worker.hands = Hands::Barge;
            world.worker.pos = world.barge.pos;
        }
        // The "bunker" morning with a barge hand hired and turned out; you
        // up by the crane, out of the way.
        "bunker_crew" => {
            build(world, "bunker");
            world.mastery.done[Job::Bunker.index()] = Job::Bunker.levels(&world.tuning)[2];
            world.crew.push(crew::candidate(Job::Bunker, 1, &world.tuning));
            world.hires = crew::turn_out(&world.crew, world.day.number);
            world.worker.pos = world.terminal.crane.ladder() + vec2(-8.0, 6.0);
        }
        // A feeder alongside and the crane broken down over it (M31), its
        // gauge sweeping; you at the foot of its ladder.
        "broken_crane" => {
            open_berth(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            let f = feeder_alongside(world);
            world.terminal.crane.x = f.bay_x(0);
            world.terminal.feeders.push(f);
            world.terminal.crane.broke = true;
            world.terminal.crane.fault = Some(crate::repair::Fault { steps: 0, missed: 0, since: world.frame });
            world.worker.pos = world.terminal.crane.ladder() + vec2(-4.0, 2.0);
        }
        // "berth_crew" on the first day the crane breaks down, a fitter
        // among the hands.
        // A box alight in the yard, smoke pouring off it, and you by the
        // red cabinet with the extinguisher.
        "yard_fire" => {
            build(world, "gate");
            world.terminal.trucks.clear();
            let id = world.terminal.boxes[2].id;
            world.terminal.boxes[2].burning = true;
            world.terminal.fire = Some(crate::fire::Fire { id, burnt: seconds(8.0), doused: 0 });
            world.terminal.burned_today = true;
            world.worker.pos = crate::fire::CABINET + vec2(4.0, 10.0);
        }
        // A whole day with the box berth on a day a fire breaks out in the
        // yard, a hand at every job, the fire warden among them.
        "fire_crew" => {
            let length = Day::length(&world.tuning);
            let from = world.tuning.fire.from_day;
            world.day.number =
                (from..from + 100).find(|&d| crate::fire::starts_at(d, false, length, &world.tuning).is_some()).unwrap_or(from);
            build(world, "berth_crew");
        }
        // The car ferry at the pier's ramp (M36), three cars still aboard,
        // one at the ramp's foot and one parked; you beside the ramp. Nothing
        // else is due.
        "ferry" => {
            open_quay(world);
            world.quay.due.clear();
            world.port.ferry = Build::Done;
            let length = Day::length(&world.tuning);
            world.day.clock = (world.tuning.ferry.times[0] * length as f32) as u32 + seconds(6.0);
            let id = world.ids.next_id();
            world.ferries.ferry = Some(crate::ferry::Ferry {
                id,
                name: crate::ferry::NAMES[0].to_string(),
                pos: crate::layout::ferry::DOCK,
                phase: crate::ferry::Phase::Docked,
                aboard: 3,
                docked_at: world.day.clock - seconds(4.0),
                ramp: seconds(world.tuning.ferry.ramp),
                roll: seconds(world.tuning.ferry.roll),
                late: false,
            });
            world.ferries.calls = 1;
            use crate::ferry::{Car, Spot};
            use crate::layout::ferry::{BAYS, RAMP_END};
            let (a, b) = (world.ids.next_id(), world.ids.next_id());
            world.ferries.cars.push(Car { id: a, pos: RAMP_END, paint: 4, upright: true, back: false, spot: Spot::Ramp });
            let left = seconds(world.tuning.ferry.stay_max);
            world.ferries.cars.push(Car { id: b, pos: BAYS[1], paint: 0, upright: true, back: false, spot: Spot::Parked { bay: 1, left } });
            world.worker.pos = RAMP_END + vec2(10.0, 4.0);
        }
        // A storm day (M39), its squall just called: a fishing boat tied off,
        // fuelled and with no stores wanted, its lines single; you by the
        // bow bollard.
        "storm" => {
            world.day.number = world.tuning.weather.storm_from;
            world.terminal.weather = Weather::Storm;
            let w = crate::storm::window(Weather::Storm, world.day.number, &world.tuning).unwrap();
            world.day.clock = w.called + seconds(1.0);
            let mut boat = moored(world);
            boat.sold = boat.tank_full - boat.tank;
            boat.tank = boat.tank_full;
            boat.fueled = true;
            boat.order.clear();
            world.worker.pos = BOLLARDS[0] + vec2(0.0, 4.0);
            world.boats.push(boat);
        }
        // A whole storm day at the pier and the small quay with a hand at
        // each of their jobs, the linesman among them.
        "storm_crew" => {
            build(world, "port_crew");
            world.day.number = world.tuning.weather.storm_from;
            world.terminal.weather = Weather::Storm;
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // The yacht moorings laid (M40), a yacht on the first buoy with its
        // owner waiting for a ride ashore, and you in the launch at the
        // stair.
        "moorings" => {
            world.port.moorings = Build::Done;
            world.day.clock = crate::seconds(30.0);
            let clock = world.day.clock;
            let m = &mut world.moorings;
            m.next = Some(clock + crate::seconds(60.0));
            let id = world.ids.next_id();
            m.yachts.push(crate::launch::Yacht {
                id,
                buoy: 0,
                pos: crate::layout::launch::BUOYS[0],
                phase: crate::launch::Phase::Moored,
                owner: crate::launch::Owner::Aboard,
                since: clock,
                paint: 0,
            });
            world.worker.hands = Hands::Launch;
            world.worker.pos = m.launch.pos;
        }
        // A whole day with the moorings laid, a hand at every job, the
        // boatman among them.
        "moorings_crew" => {
            build(world, "port_crew");
            world.port.moorings = Build::Done;
            for job in world.port.jobs() {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                if !world.crew.iter().any(|c| c.job == job) {
                    world.crew.push(crew::candidate(job, 1, &world.tuning));
                }
            }
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // The fish market built (M37) and a fishing boat tied off with three
        // crates in its hold, fuel and stores already seen to; you at its
        // hatch.
        "market" => {
            world.port.market = Build::Done;
            let mut boat = moored(world);
            boat.sold = boat.tank_full - boat.tank;
            boat.tank = boat.tank_full;
            boat.fueled = true;
            boat.order.clear();
            boat.catch = 3;
            world.worker.pos = crate::layout::market::HATCH + vec2(2.0, 2.0);
            world.boats.push(boat);
        }
        // A whole day with the fish market built, a hand at every pier job,
        // the fish porter among them.
        "market_crew" => {
            world.port.market = Build::Done;
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            for job in world.port.jobs() {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                world.crew.push(crew::candidate(job, 1, &world.tuning));
            }
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // A whole day with the ferry ramp built and the quay open, a hand at
        // every job, the car driver among them.
        "ferry_crew" => {
            open_quay(world);
            world.port.ferry = Build::Done;
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            for job in world.port.jobs() {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                world.crew.push(crew::candidate(job, 1, &world.tuning));
            }
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // Fifteen goals met with the truck gate built, two trucks loaded of
        // the six the next goal asks; the board open on the Goals tab.
        "goals" => {
            build(world, "gate");
            world.port.goals = 15;
            world.mastery.done[Job::Stacker.index()] = 2;
            let mut board = Board::open(Tab::Goals);
            board.pick = 15;
            crate::board::settle(&mut board, crate::goals::Goal::ALL.len());
            world.board = Some(board);
        }
        "fitter_crew" => {
            let length = Day::length(&world.tuning);
            let from = world.tuning.repair.from_day;
            world.day.number =
                (from..from + 100).find(|&d| crate::repair::breaks_at(d, false, length, &world.tuning).is_some()).unwrap_or(from);
            build(world, "berth_crew");
        }
        // A feeder alongside, full; you in the crane's cab.
        "feeder" => {
            open_berth(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            let f = feeder_alongside(world);
            world.terminal.crane.x = f.bay_x(0);
            world.terminal.feeders.push(f);
            world.worker.hands = Hands::Crane;
            world.worker.pos = world.terminal.crane.ladder();
        }
        // You in the cab with a box on the spreader over the lane, swinging,
        // the tractor waiting under it.
        "crane_load" => {
            open_berth(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            let mut f = feeder_alongside(world);
            let row = f.bays[0].pop().unwrap_or(0);
            world.terminal.feeders.push(f);
            let id = world.ids.next_id();
            let t = &mut world.terminal;
            t.boxes.push(Boxed::new(id, BoxSpot::Spreader, row));
            t.crane.x = 760.0;
            t.crane.trolley = LANE_Y;
            t.crane.swing = vec2(0.0, 8.0);
            t.tractor.pos = vec2(760.0, LANE_Y);
            world.worker.hands = Hands::Crane;
            world.worker.pos = world.terminal.crane.ladder();
        }
        // A whole day at the port with its container berth, a hand at every
        // job: the day's boats, coasters and feeder.
        "berth_crew" => {
            open_berth(world);
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            for job in Job::TERMINAL {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                world.crew.push(crew::candidate(job, 1, &world.tuning));
            }
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // The morning the basin opens, dredged to 12 m: a Panamax due in a
        // few seconds, nothing else. You stand at the pilot's post.
        "basin" => {
            open_basin(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            world.terminal.big_due = vec![world.day.clock + seconds(3.0)];
            world.worker.pos = PILOT_STATION + vec2(-6.0, 2.0);
        }
        // A Panamax at the channel's mouth, you on its bridge as pilot.
        "channel" => {
            open_basin(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            let ship = panamax(world, MOUTH, FeederPhase::Channel);
            world.worker.hands = Hands::Pilot;
            world.worker.pos = ship.bridge();
            world.terminal.feeders.push(ship);
        }
        // A Panamax stopped off its berth at an angle, waiting for the tug;
        // you at the tug's wheel, at its mooring.
        "turning" => {
            open_basin(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            let mut ship = panamax(world, TURN, FeederPhase::Turning);
            ship.heading = 0.15;
            world.terminal.feeders.push(ship);
            world.worker.hands = Hands::Tug;
            world.worker.pos = world.terminal.tug.pos;
        }
        // A whole day with the deep basin, a hand at every job, a Panamax due.
        "deep_crew" => {
            open_basin(world);
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            world.terminal.big_due = vec![seconds(world.tuning.panamax.first_at * world.tuning.day.seconds)];
            for job in Job::ALL.into_iter().filter(|job| !matches!(job, Job::Stacker | Job::Clerk | Job::Shunter)) {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                world.crew.push(crew::candidate(job, 1, &world.tuning));
            }
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // Power in the yard: a reefer just set down in row A with no power,
        // its cargo half warm; you a few steps off.
        "reefer" => {
            world.port.reefer = Build::Done;
            open_berth(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            let id = world.ids.next_id();
            let mut b = Boxed::new(id, BoxSpot::Yard { row: 0, slot: 4, left: seconds(30.0) }, crate::terminal::REEFER);
            b.warm = seconds(world.tuning.reefer.grace) / 2;
            world.terminal.boxes.push(b);
            world.worker.pos = crate::layout::terminal::slot(0, 4) + vec2(-30.0, -24.0);
        }
        // Off a Panamax: a box customs has flagged in row B, you beside it.
        "customs" => {
            open_basin(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            world.terminal.big_due.clear();
            let id = world.ids.next_id();
            let b = Boxed::new(id, BoxSpot::Yard { row: 1, slot: 6, left: seconds(30.0) }, 1 + crate::terminal::FLAGGED);
            world.terminal.boxes.push(b);
            world.worker.pos = crate::layout::terminal::slot(1, 6) + vec2(-4.0, -8.0);
        }
        // Dredged to 15 m: a Neo-Panamax due in a few seconds, you at the
        // pilot's post.
        "neo" => {
            world.port.neo = Build::Done;
            open_basin(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            world.terminal.neo_day = true;
            world.terminal.big_due = vec![world.day.clock + seconds(3.0)];
            world.worker.pos = PILOT_STATION + vec2(-6.0, 2.0);
        }
        // The morning the east berth opens: the day's ships due at the outer
        // anchorage, nothing else. You stand on the east berth's quay.
        "east" => {
            open_east(world);
            world.quay.due.clear();
            world.worker.pos = vec2(crate::layout::east::QUAY_X0 + 60.0, 118.0);
        }
        // Both berths working: a feeder alongside each, a Panamax at anchor
        // outside, you at the foot of the east crane.
        "east_busy" => {
            open_east(world);
            world.quay.due.clear();
            world.harbor.due.clear();
            let west = feeder_alongside(world);
            world.terminal.feeders.push(west);
            let mut east = feeder_alongside(world);
            east.name = crate::terminal::NAMES[2].to_string();
            world.east.feeders.push(east);
            let big = panamax(world, crate::layout::east::MOUTH, FeederPhase::Arriving);
            world.harbor.anchored.push(big);
            world.harbor.since.push(world.day.clock);
            world.east.crane.x = world.east.feeders[0].bay_x(1);
            world.worker.pos = world.east.crane.ladder() + vec2(crate::layout::east::DX, 0.0);
        }
        // A Panamax for the box berth coming up the channel past a feeder at
        // the east berth, you on its bridge.
        "east_passing" => {
            open_east(world);
            world.quay.due.clear();
            world.harbor.due.clear();
            let east = feeder_alongside(world);
            world.east.feeders.push(east);
            world.terminal.beside = crate::harbor::beside(&world.east);
            let mut ship = panamax(world, vec2(1340.0, 52.0), FeederPhase::Channel);
            ship.vel = vec2(-12.0, 0.0);
            ship.aboard = true;
            world.worker.hands = Hands::Pilot;
            world.worker.pos = ship.bridge();
            world.terminal.feeders.push(ship);
        }
        // A whole day with both berths, a hand at every job and the east
        // berth's own crane driver and trucker.
        "east_crew" => {
            open_east(world);
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            for job in world.port.jobs() {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                world.crew.push(crew::candidate(job, 1, &world.tuning));
            }
            for job in crew::east_jobs(&world.port) {
                world.crew.push(crew::east_candidate(job, 1, &world.tuning));
            }
            world.crew.sort_by_key(|hand| (hand.job.index(), hand.east));
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // The harbor master's board: a feeder alongside each berth, and at the
        // anchorage a Panamax past its window and a feeder still within it.
        "anchorage" => {
            open_east(world);
            world.quay.due.clear();
            world.harbor.due.clear();
            world.day.clock = seconds(60.0);
            let west = feeder_alongside(world);
            world.terminal.feeders.push(west);
            let east = feeder_alongside(world);
            world.east.feeders.push(east);
            let mut big = panamax(world, crate::layout::east::MOUTH, FeederPhase::Arriving);
            big.window = seconds(25.0);
            world.harbor.anchored.push(big);
            world.harbor.since.push(seconds(5.0));
            let mut small = feeder_alongside(world);
            small.name = crate::terminal::NAMES[3].to_string();
            small.window = seconds(80.0);
            world.harbor.anchored.push(small);
            world.harbor.since.push(seconds(50.0));
            world.board = Some(Board::open(Tab::Ships));
        }
        // The east berth a Megaberth: a ULCV due at the anchorage in a few
        // seconds, you at the east berth's pilot post.
        "ulcv" => {
            open_mega(world);
            world.quay.due.clear();
            world.harbor.due = vec![(world.day.clock + seconds(3.0), Class::Ulcv)];
            world.worker.pos = PILOT_STATION + vec2(crate::layout::east::DX - 6.0, 2.0);
        }
        // A ULCV's day with a hand at every job, both berths.
        "ulcv_crew" => {
            open_mega(world);
            world.harbor = crate::harbor::Harbor::for_day(world.day.number, &world.port, &world.tuning);
            for due in world.harbor.due.iter_mut().filter(|(_, c)| c.big()) {
                due.1 = Class::Ulcv;
            }
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            for job in world.port.jobs() {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                world.crew.push(crew::candidate(job, 1, &world.tuning));
            }
            for job in crew::east_jobs(&world.port) {
                world.crew.push(crew::east_candidate(job, 1, &world.tuning));
            }
            world.crew.sort_by_key(|hand| (hand.job.index(), hand.east));
            world.hires = crew::turn_out(&world.crew, world.day.number);
            world.worker.pos = PILOT_STATION + vec2(crate::layout::east::DX - 160.0, 2.0);
        }
        // On the reach stacker with a box on its arms, the trucks waiting
        // in the bays below.
        "stacker" => {
            build(world, "gate");
            world.worker.hands = Hands::Stacker;
            world.terminal.stackers[0].pos = crate::layout::at(780.0, 196.0);
            world.terminal.stackers[0].facing_left = true;
            world.worker.pos = world.terminal.stackers[0].pos;
            world.terminal.boxes[3].spot = BoxSpot::Stacker { unit: 0 };
        }
        // The truck gate built: six boxes in the yard, two trucks parked
        // waiting for them, you beside the reach stacker.
        "gate" => {
            world.port.gate = Build::Done;
            open_berth(world);
            world.quay.due.clear();
            world.terminal.due.clear();
            for (k, slot) in [2usize, 3, 4, 5, 6, 7].into_iter().enumerate() {
                let id = world.ids.next_id();
                let row = k % 2;
                world.terminal.boxes.push(Boxed::new(id, BoxSpot::Yard { row, slot, left: 0 }, row as u8));
            }
            for bay in 0..2 {
                let id = world.ids.next_id();
                let mut truck = crate::gate::Truck {
                    id,
                    bay,
                    pos: Vec2::ZERO,
                    phase: crate::gate::Phase::Parked,
                    since: world.day.clock,
                    cargo: None,
                    pass: None,
                };
                truck.pos = truck.parked_at();
                world.terminal.trucks.push(truck);
            }
            world.terminal.next_truck = world.day.clock + seconds(world.tuning.gate.truck_gap);
            world.worker.pos = crate::layout::gate::STACKER_HOME - vec2(12.0, 0.0);
        }
        // The gate checks built: a truck at the barrier with a forged pass,
        // and you at the gate house.
        "gate_checks" => {
            world.port.checks = Build::Done;
            build(world, "gate");
            world.terminal.checks = true;
            let id = world.ids.next_id();
            let mut pass = crate::checks::issue(id, 0, &world.tuning);
            pass.forged = true;
            pass.shown = format!("{}{}", &pass.plate[..3], if pass.plate.ends_with('7') { "9" } else { "7" });
            pass.held_since = Some(world.day.clock);
            world.terminal.trucks.push(crate::gate::Truck {
                id,
                bay: 2,
                pos: crate::checks::hold(0),
                phase: crate::gate::Phase::In,
                since: world.day.clock,
                cargo: None,
                pass: Some(pass),
            });
            world.worker.pos = crate::checks::BOOTH;
        }
        // A whole day with both berths, the gate and its checks, a hand at
        // every job.
        "clerk_crew" => {
            world.port.checks = Build::Done;
            build(world, "gate_crew");
        }
        // A whole day with both berths and the gate, a hand at every job.
        "gate_crew" => {
            world.port.gate = Build::Done;
            open_east(world);
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            for job in world.port.jobs() {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                world.crew.push(crew::candidate(job, 1, &world.tuning));
            }
            for job in crew::east_jobs(&world.port) {
                world.crew.push(crew::east_candidate(job, 1, &world.tuning));
            }
            world.crew.sort_by_key(|hand| (hand.job.index(), hand.east));
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // The railhead built and a train standing at the siding, two wagons
        // loaded; you on the reach stacker with a rail box, by an empty one.
        "rail" => {
            world.port.rail = Build::Done;
            build(world, "gate");
            for k in [0usize, 3, 4] {
                world.terminal.boxes[k].rail = true;
            }
            let mut wagons = vec![None; crate::layout::gate::WAGONS];
            for (w, wagon) in wagons.iter_mut().take(2).enumerate() {
                let mut b = Boxed::new(world.ids.next_id(), BoxSpot::Stacker { unit: 0 }, w as u8);
                b.rail = true;
                *wagon = Some(b);
            }
            world.terminal.train = Some(crate::gate::Train {
                id: world.ids.next_id(),
                x: crate::layout::gate::TRAIN_STOP,
                phase: crate::gate::TrainPhase::Standing,
                since: world.day.clock,
                wagons,
                kinds: Vec::new(),
                cut: false,
                fetch: 0.0,
            });
            world.terminal.next_train = world.day.clock + seconds(world.tuning.rail.gap);
            world.worker.hands = Hands::Stacker;
            world.terminal.stackers[0].pos = crate::layout::at(846.0, 258.0);
            world.terminal.stackers[0].facing_left = true;
            world.worker.pos = world.terminal.stackers[0].pos;
            world.terminal.boxes[3].spot = BoxSpot::Stacker { unit: 0 };
        }
        // The railhead with long trains: the same train standing, with all
        // its wagons, and money in hand for the other upgrades.
        "long_train" => {
            world.port.trains = Build::Done;
            build(world, "rail");
            world.terminal.long_trains = true;
            let wagons = world.tuning.upgrade.long_wagons;
            if let Some(train) = &mut world.terminal.train {
                train.wagons.resize(wagons, None);
            }
            world.ledger.money = 30_000;
        }
        // A whole day with both berths, the gate and the railhead, a hand at
        // every job.
        "rail_crew" => {
            world.port.rail = Build::Done;
            build(world, "gate_crew");
        }
        // The shunting yard open (M41): a rake for the box berth just left on
        // the lead, three rail boxes in the yard, and you on the engine behind
        // the rake, the points set for the box siding.
        "shunt" => {
            world.port.rail = Build::Done;
            world.port.shunt = Build::Done;
            build(world, "gate");
            for k in [0usize, 3, 4] {
                world.terminal.boxes[k].rail = true;
            }
            let tuning = world.tuning.clone();
            let flats = crate::shunt::flats(&world.terminal, &tuning);
            let kinds = crate::shunt::rake(world.day.number, 0, 0, flats, &tuning);
            let rake = world.ids.next_id();
            let n = kinds.len();
            for (k, kind) in kinds.into_iter().enumerate() {
                let x = crate::layout::shunt::DROP_REAR + (n - 1 - k) as f32 * crate::layout::gate::WAGON_PITCH;
                world.yard.wagons.push(crate::shunt::Wagon {
                    id: world.ids.next_id(),
                    kind,
                    berth: 0,
                    rake,
                    x,
                    v: 0.0,
                    road: crate::shunt::Road::Lead,
                    hooked: false,
                    rough: false,
                    paid: false,
                    judged: None,
                });
            }
            world.yard.made = 1;
            world.yard.rakes.push(crate::shunt::Rake { id: rake, berth: 0, dropped: world.day.clock, touched: false });
            world.yard.engine.x = crate::layout::shunt::DROP_REAR - crate::layout::shunt::ENGINE_PITCH - 6.0;
            world.terminal.next_train = world.day.clock + seconds(world.tuning.shunt.gap);
            world.worker.hands = Hands::Shunter;
            world.worker.pos = world.yard.engine.pos();
        }
        // The yard engine low on coal and water (after M42): the rake on
        // the lead as in `shunt`, and you on the engine at the water crane,
        // its fire and tank nearly gone.
        "coal" => {
            build(world, "shunt");
            world.yard.engine.x = crate::layout::shunt::WATER_X;
            world.yard.engine.road = crate::shunt::Road::Lead;
            world.yard.fire = 0.15;
            world.yard.water = 0.1;
            world.worker.pos = world.yard.engine.pos();
        }
        // A whole day with both berths, the gate, the railhead and the yard,
        // a hand at every job.
        "shunt_crew" => {
            world.port.rail = Build::Done;
            world.port.shunt = Build::Done;
            build(world, "gate_crew");
        }
        // The same with three reach stackers at each berth and a driver for
        // every one.
        "stacker_crew" => {
            world.port.stacker2 = Build::Done;
            world.port.stacker3 = Build::Done;
            build(world, "shunt_crew");
            for east in [false, true] {
                for unit in 1..crew::units(&world.port, Job::Stacker, east) {
                    world.crew.push(crew::on_offer(Job::Stacker, east, unit, 1, &world.tuning));
                }
            }
            world.crew.sort_by_key(|hand| (hand.job.index(), hand.east, hand.unit));
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // The warehouse built, three pallets inside and two in the yard; you
        // on the forklift with a pallet, by the warehouse's door.
        "warehouse" => {
            world.port.warehouse = Build::Done;
            build(world, "gate");
            world.terminal.trucks.clear();
            for slot in [1usize, 3] {
                let id = world.ids.next_id();
                let spot = Spot::Yard { slot, left: 0 };
                world.quay.pallets.push(Pallet { id, spot, damaged: false, paid: true });
            }
            for _ in 0..3 {
                let id = world.ids.next_id();
                world.quay.stock.push(Pallet { id, spot: Spot::Apron, damaged: false, paid: true });
            }
            world.quay.next_dock = world.day.clock + seconds(4.0);
            let id = world.ids.next_id();
            world.quay.pallets.push(Pallet { id, spot: Spot::Forks, damaged: false, paid: true });
            world.quay.forklift.pos = crate::layout::at(480.0, 198.0);
            world.quay.forklift.facing_left = true;
            world.worker.hands = Hands::Forklift;
            world.worker.pos = world.quay.forklift.pos;
        }
        // A whole day of coasters with the warehouse built, a hand at each
        // of the quay's jobs; the box berth stands idle.
        "warehouse_crew" => {
            world.port.warehouse = Build::Done;
            world.port.gate = Build::Done;
            open_berth(world);
            world.terminal.due.clear();
            world.day.schedule = day::plan(&mut world.rng, &world.tuning);
            for job in Job::QUAY {
                world.mastery.done[job.index()] = job.levels(&world.tuning)[2];
                world.crew.push(crew::candidate(job, 1, &world.tuning));
            }
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        // The same with the second forklift bought and its driver hired.
        "lift_crew" => {
            world.port.lift = Build::Done;
            build(world, "warehouse_crew");
            world.crew.push(crew::on_offer(Job::Forklift, false, 1, 1, &world.tuning));
            world.crew.sort_by_key(|hand| (hand.job.index(), hand.east, hand.unit));
            world.hires = crew::turn_out(&world.crew, world.day.number);
        }
        other => panic!("no scenario named {other:?}: the starts are \"pier\" and {NAMES:?}"),
    }
    let empty = matches!(
        name,
        "summary"
            | "hiring"
            | "hired"
            | "careless"
            | "building"
            | "quay"
            | "coaster_lashing"
            | "coaster_unloading"
            | "forklift"
            | "port_crew"
            | "berth"
            | "feeder"
            | "crane_load"
            | "berth_crew"
            | "basin"
            | "channel"
            | "turning"
            | "deep_crew"
            | "reefer"
            | "customs"
            | "neo"
            | "east"
            | "east_busy"
            | "east_passing"
            | "east_crew"
            | "anchorage"
            | "ulcv"
            | "ulcv_crew"
            | "gate"
            | "gate_crew"
            | "stacker"
            | "rail"
            | "long_train"
            | "rail_crew"
            | "warehouse"
            | "warehouse_crew"
            | "lift_crew"
            | "windy"
            | "foggy"
            | "contract"
            | "night_yard"
            | "freight"
            | "line_ships"
            | "full_port"
            | "bunker"
            | "bunker_pumping"
            | "bunker_crew"
            | "broken_crane"
            | "fitter_crew"
            | "gate_checks"
            | "clerk_crew"
            | "yard_fire"
            | "fire_crew"
            | "goals"
            | "ferry"
            | "ferry_crew"
            | "market_crew"
            | "storm_crew"
            | "moorings"
            | "moorings_crew"
            | "shunt"
            | "shunt_crew"
            | "stacker_crew"
            | "coal"
            | "training"
            | "course"
    );
    debug_assert!(boat::at_berth(&world.boats).is_some() || empty);
}

/// The quay built and dredged, and today's coasters due.
pub fn open_quay(world: &mut World) {
    world.port.quay = Build::Done;
    world.port.dredge = Build::Done;
    world.quay = Quay::for_day(world.day.number, &world.port, &world.tuning);
}

/// Everything built: the quay and the container berth, both dredged, and
/// today's coasters and feeder due.
pub fn open_berth(world: &mut World) {
    world.port.berth = Build::Done;
    world.port.deep = Build::Done;
    open_quay(world);
    world.terminal = Terminal::for_day(world.day.number, &world.port, &world.tuning);
}

/// Everything built, the basin dredged to 12 m too.
pub fn open_basin(world: &mut World) {
    world.port.basin = Build::Done;
    world.port.reefer = Build::Done;
    open_berth(world);
}

/// Everything built, the east berth too: today's ships due at the outer
/// anchorage.
pub fn open_east(world: &mut World) {
    world.port.east = Build::Done;
    open_basin(world);
    world.east = Terminal::east_for_day(world.day.number, &world.port);
    world.harbor = crate::harbor::Harbor::for_day(world.day.number, &world.port, &world.tuning);
}

/// Everything built, the east berth a Megaberth and the channel 15 m.
pub fn open_mega(world: &mut World) {
    world.port.neo = Build::Done;
    world.port.mega = Build::Done;
    open_east(world);
}

/// A Panamax at `at`, two boxes in each of its eight bays.
pub fn panamax(world: &mut World, at: Vec2, phase: FeederPhase) -> Feeder {
    let id = world.ids.next_id();
    let bays = (0..8).map(|k| vec![(k % 2) as u8, ((k / 2) % 2) as u8]).collect();
    let name = crate::terminal::BIG_NAMES[0].to_string();
    Feeder::new(id, name, Class::Panamax, at, phase, bays)
}

/// A feeder alongside the container berth, two boxes in each bay.
fn feeder_alongside(world: &mut World) -> Feeder {
    let id = world.ids.next_id();
    let bays = vec![vec![0, 1], vec![1, 0], vec![0, 0], vec![1, 1], vec![0, 1], vec![1, 0]];
    let name = crate::terminal::NAMES[0].to_string();
    let mut f = Feeder::new(id, name, Class::Feeder, crate::layout::terminal::BERTH, FeederPhase::Alongside, bays);
    f.berthed_at = world.day.clock;
    f
}

/// A coaster at the quay's berth.
fn alongside(world: &mut World, phase: Phase2) -> Coaster {
    let id = world.ids.next_id();
    let unloading = phase == Phase2::Unloading;
    Coaster {
        id,
        name: crate::quay::NAMES[0].to_string(),
        pos: BERTHS[crate::quay::BERTH].at,
        phase,
        locks: [Lock { free: unloading, misses: 0, by_gang: false }; 4],
        cargo: 5,
        landed: 0,
        derrick: 0,
        waited: 0,
        berthed_at: world.frame,
        served: true,
    }
}

/// A boat already at the berth, its lines aboard.
fn berthed(world: &mut World) -> Boat {
    let id = world.ids.next_id();
    let mut boat = Boat::new(id, &mut world.rng, &world.tuning);
    boat.pos = BERTH;
    boat.phase = Phase::AtBerth;
    boat.berthed_at = world.frame;
    boat
}

/// A boat at the berth with both lines fast at today's tide.
fn moored(world: &mut World) -> Boat {
    let tide = world.tide();
    let mut boat = berthed(world);
    boat.wants_fuel = true;
    boat.order.clear();
    for line in &mut boat.lines {
        line.state = LineState::Fast;
        line.tide_at = tide;
    }
    boat
}
