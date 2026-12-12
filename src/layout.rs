//! Where things are on the pier: fixed places, in canvas pixels.
//!
//! The water is above `QUAY_EDGE`, the wooden quay below it, and the yard
//! below the quay. The berth holds one boat, its bow to the left.

use engine::prelude::*;

/// The line where water meets the quay.
pub const QUAY_EDGE: f32 = 100.0;
/// The bottom of the quay's planks, where the yard begins.
pub const QUAY_BOTTOM: f32 = 122.0;

/// Where the worker may stand.
pub const WALK: Rect = Rect::new(6.0, 106.0, 308.0, 68.0);

/// The middle of a boat at its berth.
pub const BERTH: Vec2 = vec2(160.0, 89.0);
/// A boat comes in from here and leaves to here, off the right edge.
pub const OFFSHORE_X: f32 = 380.0;

/// The bow bollard, then the stern bollard, on the quay's edge.
pub const BOLLARDS: [Vec2; 2] = [vec2(120.0, 106.0), vec2(200.0, 106.0)];

/// Where each line leaves the boat, from the boat's middle: bow, then stern.
pub const LINE_FROM: [Vec2; 2] = [vec2(-24.0, 5.0), vec2(24.0, 5.0)];

/// The boat's fuel point, from its middle, and the spot on the quay where the
/// worker stands to fill it.
pub const FUEL_POINT: Vec2 = vec2(4.0, 8.0);
pub const FUEL_SPOT: Vec2 = vec2(164.0, 108.0);

/// The fuel pump in the yard, where the hose starts and the nozzle hangs.
pub const PUMP: Vec2 = vec2(44.0, 140.0);

/// Where the worker starts a day.
pub const WORKER_START: Vec2 = vec2(80.0, 130.0);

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
pub const SHED: Rect = Rect::new(228.0, 130.0, 62.0, 22.0);
pub const BINS: [Vec2; 3] = [vec2(240.0, 160.0), vec2(259.0, 160.0), vec2(278.0, 160.0)];

/// Where the worker hands stores up to the boat's crew.
pub const HANDOFF: Vec2 = vec2(146.0, 108.0);

/// The tide board, a post at the quay's edge marked in metres.
pub const TIDE_BOARD: Vec2 = vec2(300.0, 78.0);

/// The canvas is this wide, and so is the port until the small quay is built.
pub const SCREEN_W: f32 = 320.0;
/// The port once the small quay is built: it runs on to the right, and the
/// view follows you along it.
pub const PORT_W: f32 = 640.0;
/// Where the worker may stand once the quay is built.
pub const QUAY_WALK: Rect = Rect::new(6.0, 106.0, 628.0, 68.0);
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
    vec2(420.0, 160.0),
    vec2(450.0, 160.0),
    vec2(480.0, 160.0),
    vec2(510.0, 160.0),
    vec2(540.0, 160.0),
    vec2(570.0, 160.0),
];
/// Where the forklift is parked each morning.
pub const FORKLIFT_HOME: Vec2 = vec2(606.0, 140.0);
