//! The warehouse by the small quay (M13). Once it is built, the quay's yard
//! no longer empties itself: the forklift lifts each pallet from the yard, or
//! straight off the apron, and sets it in at the warehouse's door. Every so
//! often while pallets are inside, a truck comes along the road to the
//! warehouse's dock; its hands load it a pallet at a time and it leaves,
//! paying for each one it takes. A full warehouse takes no more, and the yard
//! fills behind it.

use crate::Place;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::day::DayStats;
use crate::economy::Ledger;
use crate::forklift::Pallet;
use crate::gate::Phase;
use crate::layout::gate::{ENTRY_X, ROAD_Y};
use crate::layout::warehouse::DOCK_X;
use crate::quay::Quay;
use crate::{Event, Ids, Tuning, seconds};

/// The truck at the warehouse's dock, coming, loading or going.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct DockTruck {
    pub id: u32,
    pub pos: Vec2,
    pub phase: Phase,
    /// The clock it last took a pallet, or parked.
    pub since: u32,
    pub pallets: Vec<Pallet>,
}

/// Where the dock truck stands while it loads.
pub fn dock() -> Vec2 {
    vec2(DOCK_X, ROAD_Y)
}

/// Whether there is room inside for another pallet.
pub fn room(quay: &Quay, tuning: &Tuning) -> bool {
    quay.stock.len() < quay.capacity(tuning)
}

/// A step of the warehouse: a truck sent to the dock while there are pallets
/// inside, loaded a pallet at a time, and paid off as it leaves.
#[allow(clippy::too_many_arguments)]
pub fn step(
    quay: &mut Quay,
    clock: u32,
    ids: &mut Ids,
    overtime: bool,
    ledger: &mut Ledger,
    stats: &mut DayStats,
    tuning: &Tuning,
    events: &mut Vec<Event>,
) {
    let w = &tuning.warehouse;
    if quay.dock.is_none() && !overtime && !quay.stock.is_empty() && clock >= quay.next_dock {
        let id = ids.next_id();
        quay.dock = Some(DockTruck {
            id,
            pos: vec2(ENTRY_X, ROAD_Y),
            phase: Phase::In,
            since: clock,
            pallets: Vec::new(),
        });
        events.push(Event::DockTruckArriving { truck: id });
    }
    let Some(truck) = quay.dock.as_mut() else {
        return;
    };
    let step = tuning.gate.truck_speed * DT;
    match truck.phase {
        Phase::In => {
            let to = dock().x - truck.pos.x;
            truck.pos.x += to.clamp(-step, step);
            if (dock().x - truck.pos.x).abs() < 0.01 {
                truck.pos = dock();
                truck.phase = Phase::Parked;
                truck.since = clock;
            }
        }
        Phase::Parked => {
            let full = truck.pallets.len() as u32 >= w.per_truck;
            if !full && !quay.stock.is_empty() && clock.saturating_sub(truck.since) >= seconds(w.load) {
                truck.pallets.push(quay.stock.remove(0));
                truck.since = clock;
                events.push(Event::DockLoaded { truck: truck.id, at: Place::NONE });
            }
            let waited = clock.saturating_sub(truck.since) >= seconds(w.load);
            if full || (quay.stock.is_empty() && waited) || overtime {
                truck.phase = Phase::Out;
                let pallets = truck.pallets.len() as u32;
                let paid = w.fee * i64::from(pallets);
                ledger.money += paid;
                stats.earned += paid;
                stats.warehoused += pallets;
                events.push(Event::DockTruckLeft { truck: truck.id, pallets, paid });
            }
        }
        Phase::Out => {
            truck.pos.x -= step;
            if truck.pos.x <= ENTRY_X {
                quay.dock = None;
                quay.next_dock = clock + seconds(w.gap);
            }
        }
    }
}
