//! Where things are on the pier: fixed places, in canvas pixels.
//!
//! The water is above `QUAY_EDGE`, the wooden quay below it, and the yard
//! below the quay. The berth holds one boat, its bow to the left.

use engine::prelude::*;

/// The line where water meets the quay.
pub const QUAY_EDGE: f32 = 100.0;
/// The bottom of the quay's planks, where the yard begins.
pub const QUAY_BOTTOM: f32 = 122.0;

/// How much the land below the quay's planks is stretched down (M32), so
/// the yards, the lane, the bays and the road sit further apart than they
/// were first laid out. Every place below `QUAY_BOTTOM` is given as it was
/// first laid out and passed through `down`.
pub const SPREAD: f32 = 1.35;

/// Where a point first laid out at `y` lies once the land is spread: the
/// water and the quay's planks stay put, everything below them moves down
/// by `SPREAD` of its distance from the planks, to the nearest pixel.
pub const fn down(y: f32) -> f32 {
    if y <= QUAY_BOTTOM {
        return y;
    }
    let v = QUAY_BOTTOM + (y - QUAY_BOTTOM) * SPREAD;
    (v + 0.5) as i32 as f32
}

/// `vec2(x, down(y))`.
pub const fn at(x: f32, y: f32) -> Vec2 {
    vec2(x, down(y))
}

/// An area first laid out as `r`, its top and bottom spread.
pub const fn spread(r: Rect) -> Rect {
    let top = down(r.y);
    Rect::new(r.x, top, r.w, down(r.y + r.h) - top)
}

/// How far down the land runs before the truck gate is built: the canvas's
/// bottom as first laid out, spread. The view scrolls down to it.
pub const LAND_H: f32 = down(SCREEN_H);

/// Where the port begins on the west: a strip of pier west of the canvas's
/// first screen, where the training shed stands. The view scrolls over it.
pub const WEST: f32 = -64.0;

/// Where the worker may stand.
pub const WALK: Rect = spread(Rect::new(WEST + 6.0, 106.0, 308.0 - WEST, 68.0));

/// The middle of a boat at its berth.
pub const BERTH: Vec2 = vec2(160.0, 89.0);
/// A boat comes in from here, off the top edge, heading south.
pub const BOAT_IN: Vec2 = vec2(250.0, -40.0);
/// A worked boat leaves to here, off the left edge, the way its bow points:
/// out of sight past the west strip.
pub const BOAT_OUT: Vec2 = vec2(WEST - 60.0, BERTH.y);

/// The bow bollard, then the stern bollard, on the quay's edge.
pub const BOLLARDS: [Vec2; 2] = [vec2(120.0, 106.0), vec2(200.0, 106.0)];

/// Where each line leaves the boat, from the boat's middle: bow, then stern.
pub const LINE_FROM: [Vec2; 2] = [vec2(-24.0, 5.0), vec2(24.0, 5.0)];

/// The boat's fuel point, from its middle, and the spot on the quay where the
/// worker stands to fill it.
pub const FUEL_POINT: Vec2 = vec2(4.0, 8.0);
pub const FUEL_SPOT: Vec2 = vec2(164.0, 108.0);

/// The fuel pump in the yard, where the hose starts and the nozzle hangs.
pub const PUMP: Vec2 = at(44.0, 140.0);

/// Where the worker starts a day: at the training shed's door.
pub const WORKER_START: Vec2 = training::DOOR;

/// Where a good hand waits on the pier between boats, by the pump and the
/// bollards.
pub const PIER_HOME: Vec2 = at(80.0, 130.0);

/// The point on the quay's edge nearest a point of the boat: where a worker
/// stands to take a line from it.
pub fn quay_below(point: Vec2) -> Vec2 {
    vec2(point.x, WALK.y)
}

/// Where boats wait at anchor while the berth is taken: the first slot, and
/// the gap to the next.
pub const ANCHORAGE: Vec2 = vec2(150.0, 40.0);
pub const ANCHOR_GAP: f32 = 62.0;

/// A boat leaving the berth is clear of it, and the next may come in, once it
/// is this far from it.
pub const BERTH_CLEAR: f32 = 80.0;

/// The chandler's store shed in the yard, and the bins in front of it where
/// the worker takes each kind of stores: ice, rope, provisions.
pub const SHED: Rect = Rect::new(228.0, down(130.0), 62.0, 22.0);
pub const BINS: [Vec2; 3] = [at(240.0, 160.0), at(259.0, 160.0), at(278.0, 160.0)];

/// Where the worker hands stores up to the boat's crew.
pub const HANDOFF: Vec2 = vec2(146.0, 108.0);


/// The canvas is this wide, and so is the port until the small quay is built.
pub const SCREEN_W: f32 = 320.0;
pub const SCREEN_H: f32 = 180.0;
/// The port once the small quay is built: it runs on to the right, and the
/// view follows you along it.
pub const PORT_W: f32 = 640.0;
/// Where the small quay ends and the container terminal begins.
pub const QUAY_END: f32 = PORT_W;
/// The port once the container berth is built: a third screen.
pub const TERMINAL_W: f32 = 960.0;
/// Where the worker may stand once the container berth is built.
pub const TERMINAL_WALK: Rect = spread(Rect::new(WEST + 6.0, 106.0, 948.0 - WEST, 68.0));
/// Where the worker may stand once the quay is built.
pub const QUAY_WALK: Rect = spread(Rect::new(WEST + 6.0, 106.0, 628.0 - WEST, 68.0));
/// Where the quay starts: right of the pier.
pub const QUAY_X: f32 = 330.0;

/// A place a boat lies alongside: where its middle sits, its bollards in line
/// order, and where boats wait at anchor for it.
pub struct BerthSpec {
    pub at: Vec2,
    pub bollards: &'static [Vec2],
    pub anchorage: Vec2,
    pub anchor_gap: f32,
}

/// The pier (0), for fishing boats, and the small quay (1), for coasters.
pub const BERTHS: [BerthSpec; 2] = [
    BerthSpec { at: BERTH, bollards: &BOLLARDS, anchorage: ANCHORAGE, anchor_gap: ANCHOR_GAP },
    BerthSpec {
        at: vec2(480.0, 86.0),
        bollards: &QUAY_BOLLARDS,
        anchorage: vec2(500.0, 34.0),
        anchor_gap: 124.0,
    },
];

/// The quay's bollards, bow to stern: bow line, forward spring, aft spring,
/// stern line.
pub const QUAY_BOLLARDS: [Vec2; 4] =
    [vec2(416.0, 106.0), vec2(452.0, 106.0), vec2(508.0, 106.0), vec2(544.0, 106.0)];

/// Where each of a coaster's lines leaves it, from its middle.
pub const COASTER_LINE_FROM: [Vec2; 4] = [vec2(-50.0, 7.0), vec2(-22.0, 9.0), vec2(22.0, 9.0), vec2(50.0, 7.0)];

/// The quay's edge under each twistlock on the coaster's deck, where the
/// lashing hand stands to free it.
pub const LOCKS: [Vec2; 4] = [vec2(432.0, 110.0), vec2(470.0, 110.0), vec2(490.0, 110.0), vec2(528.0, 110.0)];
/// The lashing marker sweeps between these x as it passes over the locks.
pub const LASH_FROM: f32 = 424.0;
pub const LASH_TO: f32 = 536.0;

/// Where the coaster's derrick sets each pallet down on the quay.
pub const APRON: Vec2 = vec2(480.0, 116.0);
/// The yard's rows, where the forklift sets the pallets down for the trucks.
pub const YARD_SLOTS: [Vec2; 6] = [
    at(420.0, 160.0),
    at(450.0, 160.0),
    at(480.0, 160.0),
    at(510.0, 160.0),
    at(540.0, 160.0),
    at(570.0, 160.0),
];
/// Where the forklift is parked each morning.
pub const FORKLIFT_HOME: Vec2 = at(606.0, 140.0);
/// Where the second forklift is parked, below the first.
pub const SECOND_HOME: Vec2 = at(606.0, 162.0);

/// The training shed on the pier's west strip, west of the pump (M42):
/// there from the first morning, where each day starts and where you take a
/// course before working a job that is new to you.
pub mod training {
    use super::{WEST, down};
    use engine::prelude::*;

    /// The shed's walls, from above.
    pub const SHED: Rect = Rect { x: WEST + 8.0, y: down(126.0), w: 48.0, h: 22.0 };
    /// Where you stand at its door to go in.
    pub const DOOR: Vec2 = Vec2 { x: WEST + 32.0, y: down(126.0) + 26.0 };
}

/// The warehouse by the small quay, south of its yard, built after the gate.
pub mod warehouse {
    use super::down;
    use engine::prelude::*;

    /// The shed's walls, from above.
    pub const SHED: Rect = Rect { x: 360.0, y: down(180.0), w: 100.0, h: 34.0 };
    /// Its door on the east wall, where the forklift sets a pallet in.
    pub const DOOR: Vec2 = Vec2 { x: 462.0, y: down(198.0) };
    /// Where the dock truck stands on the road, its trailer by the dock.
    pub const DOCK_X: f32 = 410.0;
    /// How far down the forklift may drive once the warehouse is built.
    pub const DRIVE_BOTTOM: f32 = DOOR.y + 10.0;
}

/// The container terminal, right of the small quay.
pub mod terminal {
    use super::{down, spread};
    use engine::prelude::*;

    /// The feeder's middle once alongside.
    pub const BERTH: Vec2 = Vec2 { x: 800.0, y: 80.0 };
    /// A feeder comes from, and leaves for, off the top right.
    pub const OFFSHORE: Vec2 = Vec2 { x: 1010.0, y: -60.0 };
    /// The y of a box in a ship's hold, alongside; bays are `BAY_PITCH` apart.
    pub const BAY_Y: f32 = 80.0;
    pub const BAY_PITCH: f32 = 30.0;
    /// The crane runs on rails along the quay between these x.
    pub const CRANE_MIN: f32 = 690.0;
    pub const CRANE_MAX: f32 = 920.0;
    pub const CRANE_HOME: f32 = 700.0;
    /// Its trolley runs out over the ship and in over the lane.
    pub const TROLLEY_MIN: f32 = 64.0;
    pub const TROLLEY_MAX: f32 = down(146.0);
    /// The crane's ladder, from the gantry's x, on the quay.
    pub const LADDER: Vec2 = Vec2 { x: -16.0, y: 118.0 };
    /// The truck lane under the crane, and where a box set on the ground lies.
    pub const LANE_Y: f32 = down(134.0);
    pub const GROUND: [f32; 10] = [690.0, 714.0, 738.0, 762.0, 786.0, 810.0, 834.0, 858.0, 882.0, 906.0];
    /// The yard's two rows, A above B, and their slots.
    pub const ROWS: [f32; 2] = [down(153.0), down(165.0)];
    pub const SLOT_X0: f32 = 668.0;
    pub const SLOT_PITCH: f32 = 24.0;
    pub const SLOTS: usize = 12;
    /// Where the yard tractor may drive, and where it parks.
    pub const DRIVE: Rect = spread(Rect::new(650.0, 124.0, 300.0, 48.0));
    pub const TRACTOR_HOME: Vec2 = Vec2 { x: 934.0, y: down(134.0) };

    /// The middle of yard slot `slot` of row `row`.
    pub fn slot(row: usize, slot: usize) -> Vec2 {
        vec2(SLOT_X0 + slot as f32 * SLOT_PITCH, ROWS[row.min(1)])
    }
}

/// The deep basin and the channel in from the sea, east of the box berth,
/// once dredged to 12 m. A Panamax comes up the channel under a pilot, stops
/// off the berth, and the tug pushes it alongside.
pub mod deep {
    use engine::prelude::*;

    /// How far the port runs once the channel is there.
    pub const CHANNEL_W: f32 = 1280.0;
    /// The channel's banks, marked by buoys: east of `CHANNEL_X0` a ship's
    /// hull must stay between these y.
    pub const CHANNEL_X0: f32 = 960.0;
    pub const NORTH_BANK: f32 = 23.0;
    pub const SOUTH_BANK: f32 = 92.0;
    /// In the basin a ship keeps below the bars at the top of the view, and
    /// off the quay.
    pub const BASIN_TOP: f32 = 22.0;
    pub const BASIN_BOTTOM: f32 = 96.0;
    /// The basin's west end: the small quay's water.
    pub const BASIN_WEST: f32 = 642.0;
    /// Where a Panamax comes in from, and goes back to.
    pub const MOUTH: Vec2 = Vec2 { x: 1300.0, y: 57.0 };
    /// Where the pilot stops it, for the tug.
    pub const TURN: Vec2 = Vec2 { x: 810.0, y: 52.0 };
    /// Its middle alongside.
    pub const BERTH: Vec2 = Vec2 { x: 810.0, y: 80.0 };
    /// Where the pilot boards from, on the quay's east end.
    pub const PILOT_STATION: Vec2 = Vec2 { x: 944.0, y: 112.0 };
    /// The tug's mooring, and the stair down to it: at the small quay's east
    /// end, west of `BASIN_WEST`, so a ship stopped short of its mark never
    /// comes down on it.
    pub const TUG_HOME: Vec2 = Vec2 { x: 630.0, y: 92.0 };
    pub const TUG_STAIR: Vec2 = Vec2 { x: 630.0, y: 110.0 };
    /// The water the tug may drive in: west into the small quay's water, room
    /// to round the stern of a ship stopped short.
    pub const TUG_WATER: Rect = Rect::new(590.0, 24.0, 684.0, 70.0);
}

/// The truck gate, once built: a strip of land below the yards, where the
/// view follows you down. A road runs along it the length of the port, and
/// below each berth's yard are truck bays, laid out in the box berth's
/// coordinates as its yard is (the east berth's are `east::DX` further on).
/// The reach stacker lifts boxes from the yard rows onto the trucks.
pub mod gate {
    use super::{down, spread};
    use engine::prelude::*;

    /// How far down the port runs once the gate is built; the view scrolls
    /// down to it.
    pub const LAND_BOTTOM: f32 = down(244.0);
    /// Where the yard's paving ends and the bays begin.
    pub const APRON_Y: f32 = down(176.0);
    /// The middle of a truck parked in a bay, and of the road trucks drive
    /// in and out along.
    pub const BAY_Y: f32 = down(204.0);
    pub const ROAD_Y: f32 = down(226.0);
    /// The bays' x, under the box berth's yard.
    pub const BAYS: [f32; 5] = [690.0, 742.0, 794.0, 846.0, 898.0];
    /// Where trucks come in from and go back to along the road, west of the
    /// yard.
    pub const GATE_X: f32 = 600.0;
    /// Where trucks come from and go back to, far along the road west.
    pub const ENTRY_X: f32 = 140.0;
    /// Where the reach stacker may drive: the yard's rows and the bays.
    pub const DRIVE: Rect = spread(Rect::new(650.0, 150.0, 300.0, 62.0));
    /// Where it is parked each morning.
    pub const STACKER_HOME: Vec2 = Vec2 { x: 940.0, y: down(190.0) };
    /// And where a second and a third are: below the first, and at the
    /// yard's other end.
    pub const MORE_HOMES: [Vec2; 2] = [Vec2 { x: 940.0, y: down(206.0) }, Vec2 { x: 650.0, y: down(190.0) }];
    /// How far down workers may walk once the gate is built.
    pub const WALK_BOTTOM: f32 = down(214.0);

    /// The railhead's sidings below the road, one a berth: the box berth's
    /// track, then the east berth's. The port runs down to `RAIL_BOTTOM`
    /// and the stacker drives down to `RAIL_DRIVE_BOTTOM`.
    pub const TRACKS: [f32; 2] = [down(252.0), down(268.0)];
    pub const RAIL_BOTTOM: f32 = down(284.0);
    pub const RAIL_DRIVE_BOTTOM: f32 = down(272.0);
    /// Where a train's engine stops, its wagons strung out west behind it,
    /// `WAGON_PITCH` apart from `FIRST_WAGON` behind the engine.
    pub const TRAIN_STOP: f32 = 962.0;
    pub const WAGONS: usize = 6;
    pub const FIRST_WAGON: f32 = 34.0;
    pub const WAGON_PITCH: f32 = 28.0;
}

/// The shunting yard (M41), along the port's back edge. The box berth's
/// track runs on west of the sidings as the lead, where goods trains leave
/// their rakes; at the points the lead splits three ways: on east as the
/// box berth's siding, down to the east berth's siding, and down again to
/// a short holding track. The yard's engine lives on a spur at the lead's
/// west end. Everything here is in world coordinates.
pub mod shunt {
    use super::down;
    use super::gate::{FIRST_WAGON, TRACKS, TRAIN_STOP};
    use engine::prelude::*;

    /// The lead's line, and the east berth's siding's.
    pub const LEAD_Y: f32 = TRACKS[0];
    pub const EAST_Y: f32 = TRACKS[1];
    /// The holding track's line, and how far down the port runs with the
    /// yard built.
    pub const HOLD_Y: f32 = down(284.0);
    pub const YARD_BOTTOM: f32 = down(300.0);
    /// The points: a wagon whose middle passes this x going east takes the
    /// track they are set for. They cannot be thrown while anything stands
    /// between `ZONE_W` and `ZONE_E`.
    pub const POINTS_X: f32 = 560.0;
    pub const ZONE_W: f32 = POINTS_X - 4.0;
    pub const ZONE_E: f32 = POINTS_X + 36.0;
    /// Where the east siding and the holding track have come down to their
    /// own lines.
    pub const EAST_FROM: f32 = POINTS_X + 30.0;
    pub const HOLD_FROM: f32 = POINTS_X + 40.0;
    /// The holding track's buffer stop: a wagon's front can go no further.
    pub const HOLD_END: f32 = 1000.0;
    /// The engine's spur: level from its buffer stop to `SPUR_TURN`, then
    /// up to the lead by `SPUR_JOIN`. The engine stands at `ENGINE_HOME`
    /// when put away, and may go no further west than `ENGINE_WEST`.
    pub const SPUR_X0: f32 = 8.0;
    pub const SPUR_TURN: f32 = 64.0;
    pub const SPUR_JOIN: f32 = 88.0;
    pub const ENGINE_HOME: f32 = 36.0;
    pub const ENGINE_WEST: f32 = 24.0;
    /// While a goods train is on the lead the engine keeps to its spur, west
    /// of this.
    pub const SPUR_EAST: f32 = 52.0;
    /// Where the engine's middle stands to take on coal under the coal
    /// stage's chute, west of home, and water from the water crane, east of
    /// it; stopped within `FILL_REACH` of either.
    pub const COAL_X: f32 = 28.0;
    pub const WATER_X: f32 = 50.0;
    pub const FILL_REACH: f32 = 5.0;
    /// Where the engine's step is, to climb on.
    pub const STEP: Vec2 = Vec2 { x: ENGINE_HOME, y: EAST_Y + 4.0 };
    /// The middle of the last wagon of a rake as the goods train leaves it.
    pub const DROP_REAR: f32 = 118.0;
    /// Half the length of the engine and of a wagon, buffer to buffer, and
    /// how far apart the middles of the engine and its first wagon are.
    pub const ENGINE_HALF: f32 = 14.0;
    pub const WAGON_HALF: f32 = 13.0;
    pub const ENGINE_PITCH: f32 = 29.0;
    /// The middle of a cut's first wagon at each berth's mark: where a
    /// train's first wagon stands, in world coordinates.
    pub const MARKS: [f32; 2] = [TRAIN_STOP - FIRST_WAGON, TRAIN_STOP - FIRST_WAGON + super::east::DX];
}

/// The car ferry's ramp at the pier's west end, and the car park its cars
/// are driven to (M36). The ferry comes down from the north, stern first,
/// and lies with its stern on the ramp.
pub mod ferry {
    use super::at;
    use engine::prelude::*;

    /// Where the ferry comes in from and goes back to, and where it lies.
    pub const START: Vec2 = Vec2 { x: 30.0, y: -60.0 };
    pub const DOCK: Vec2 = Vec2 { x: 30.0, y: 62.0 };
    /// Its hull's size, across and along.
    pub const BEAM: f32 = 26.0;
    pub const LENGTH: f32 = 72.0;
    /// The foot of the ramp, where each car waits for a driver.
    pub const RAMP_END: Vec2 = Vec2 { x: 30.0, y: 114.0 };
    /// The middle of each bay in the car park.
    pub const BAYS: [Vec2; 6] = [
        at(92.0, 150.0),
        at(106.0, 150.0),
        at(120.0, 150.0),
        at(134.0, 150.0),
        at(148.0, 150.0),
        at(162.0, 150.0),
    ];
    /// A bay's lines, across and along.
    pub const BAY_W: f32 = 12.0;
    pub const BAY_H: f32 = 18.0;
}

/// The fish market's stall on the pier, west of the chandler's shed, and the
/// boat's hatch on the planks where its crates come up (M37).
pub mod launch {
    use engine::prelude::*;

    /// The yacht buoys, in the water west of the pier's berth.
    pub const BUOYS: [Vec2; 3] = [Vec2 { x: 66.0, y: 34.0 }, Vec2 { x: 98.0, y: 50.0 }, Vec2 { x: 70.0, y: 68.0 }];
    /// Where the launch lies at the foot of its stair, and the stair on the
    /// pier's edge.
    pub const HOME: Vec2 = Vec2 { x: 104.0, y: 92.0 };
    pub const STAIR: Vec2 = Vec2 { x: 104.0, y: 108.0 };
    /// The water it may drive in.
    pub const WATER: Rect = Rect::new(50.0, 22.0, 66.0, 72.0);
}

pub mod market {
    use super::down;
    use engine::prelude::*;

    pub const STALL: Rect = Rect::new(178.0, down(127.0), 42.0, 22.0);
    /// Where the porter stands to sell a crate: the counter's front.
    pub const COUNTER: Vec2 = Vec2 { x: 199.0, y: down(127.0) + 26.0 };
    pub const HATCH: Vec2 = Vec2 { x: 172.0, y: 108.0 };
}

/// The east berth, once built: a second deep berth cut into the channel's
/// south side, laid out exactly as the box berth is, `DX` further east. Its
/// crane, lane, yard and tractor keep the box berth's coordinates in their
/// own `Terminal`; the world adds `DX` where the two meet (workers, ships
/// coming in from the channel, drawing). The channel runs on east past it to
/// a new mouth.
pub mod east {
    use engine::prelude::*;

    /// How far east of the box berth's layout the east berth lies.
    pub const DX: f32 = 320.0;
    /// How far the port runs once it is built.
    pub const WIDTH: f32 = 1600.0;
    /// Where big ships come in from and go back to, once it is built.
    pub const MOUTH: Vec2 = Vec2 { x: 1620.0, y: 57.0 };
    /// Its quay: from the box berth's east end to here.
    pub const QUAY_X0: f32 = 960.0;
    pub const QUAY_X1: f32 = 1280.0;
    /// Where workers may stand.
    pub const WALK: Rect = super::spread(Rect::new(super::WEST + 6.0, 106.0, 1268.0 - super::WEST, 68.0));
    /// The east berth's tug, in its own (the box berth's) coordinates: its
    /// mooring and stair, and how far west it may drive. West of that lies
    /// the box berth's water and its pilot station, so it keeps the berth's
    /// first spots.
    pub const TUG_HOME: Vec2 = Vec2 { x: 652.0, y: 92.0 };
    pub const TUG_STAIR: Vec2 = Vec2 { x: 652.0, y: 110.0 };
    pub const TUG_WEST: f32 = 646.0;
    /// The line a big ship leaving the box berth runs out along, north of a
    /// ship at the east berth, and where it turns for the mouth.
    pub const OUT_Y: f32 = 44.0;
    pub const OUT_X: f32 = 1290.0;
}
