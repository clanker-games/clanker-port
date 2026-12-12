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
