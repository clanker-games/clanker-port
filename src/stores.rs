//! The ship chandler's job: a boat orders stores, and the worker fetches each
//! from its bin at the shed and hands it up to the crew at the quay's edge.
//! Ice is heavy and provisions bulky, so the worker walks slower with them.

use crate::Place;
use serde::{Deserialize, Serialize};

use crate::boat::Boat;
use crate::layout::{BINS, HANDOFF};
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning};

/// How near a bin, or the hand-off spot, the worker stands to use it.
pub const BIN_REACH: f32 = 8.0;

/// A kind of stores a boat can order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Item {
    Ice,
    Rope,
    Provisions,
}

impl Item {
    pub const ALL: [Item; 3] = [Item::Ice, Item::Rope, Item::Provisions];

    pub fn index(self) -> usize {
        match self {
            Item::Ice => 0,
            Item::Rope => 1,
            Item::Provisions => 2,
        }
    }

    /// The word on the HUD.
    pub fn label(self) -> &'static str {
        match self {
            Item::Ice => "ICE",
            Item::Rope => "ROPE",
            Item::Provisions => "FOOD",
        }
    }

    pub fn price(self, tuning: &Tuning) -> i64 {
        tuning.stores.price[self.index()]
    }

    /// The share of the worker's speed left while carrying it.
    pub fn pace(self, tuning: &Tuning) -> f32 {
        tuning.stores.pace[self.index()]
    }
}

/// The worker's presses for the chandler job. Returns whether a press was used.
pub fn press(
    worker: &mut Worker,
    boat: Option<&mut Boat>,
    a: bool,
    b: bool,
    events: &mut Vec<Event>,
) -> bool {
    match worker.hands {
        Hands::Empty if a => {
            for item in Item::ALL {
                if worker.near(BINS[item.index()], BIN_REACH) {
                    worker.hands = Hands::Item { item };
                    events.push(Event::ItemTaken { item, at: Place::NONE });
                    return true;
                }
            }
            false
        }
        Hands::Item { item } => {
            // Z at its own bin, or X anywhere, puts it back in stock.
            if b || (a && worker.near(BINS[item.index()], BIN_REACH)) {
                worker.hands = Hands::Empty;
                events.push(Event::ItemReturned { item, at: Place::NONE });
                return true;
            }
            if !a || !worker.near(HANDOFF, BIN_REACH + 4.0) {
                return false;
            }
            let Some(boat) = boat else { return false };
            if !boat.moored() {
                return false;
            }
            if boat.still_wants(item) {
                boat.delivered.push(item);
                worker.hands = Hands::Empty;
                events.push(Event::Delivered { boat: boat.id, item, at: Place::NONE });
            } else {
                boat.wrong_items += 1;
                events.push(Event::WrongItem { boat: boat.id, item, at: Place::NONE });
            }
            true
        }
        _ => false,
    }
}
