//! The fuel attendant's job: take the nozzle from the pump, walk the hose to
//! the boat's fuel point, hold the trigger until the tank is full and no
//! further, and hang the nozzle up again.

use crate::Place;
use engine::prelude::*;

use crate::boat::Boat;
use crate::layout::{FUEL_SPOT, PUMP};
use crate::worker::{Hands, Worker};
use crate::{Event, Tuning};

/// How near the pump the worker stands to take or hang the nozzle.
pub const PUMP_REACH: f32 = 14.0;

/// The worker's presses for the fuel job. Returns whether a press was used.
pub fn press(worker: &mut Worker, a: bool, b: bool, events: &mut Vec<Event>) -> bool {
    match worker.hands {
        Hands::Empty if a && worker.near(PUMP, PUMP_REACH) => {
            worker.hands = Hands::Nozzle;
            events.push(Event::NozzleTaken { at: Place::NONE });
            true
        }
        Hands::Nozzle if b || (a && worker.near(PUMP, PUMP_REACH)) => {
            worker.hands = Hands::Empty;
            events.push(Event::NozzleHung { at: Place::NONE });
            true
        }
        _ => false,
    }
}

/// The worker is in place to fill the boat.
pub fn at_fuel_point(worker: &Worker, boat: &Boat, tuning: &Tuning) -> bool {
    worker.hands == Hands::Nozzle && boat.wants_fuel && boat.moored() && worker.near(FUEL_SPOT, tuning.worker.reach)
}

/// The pump runs while `a` is held at the fuel point. Runs every step.
pub fn pump(worker: &Worker, boat: &mut Boat, holding: bool, tuning: &Tuning, events: &mut Vec<Event>) {
    let was = boat.filling;
    boat.filling = holding && at_fuel_point(worker, boat, tuning);
    if boat.filling {
        if !was {
            events.push(Event::FuelStarted { boat: boat.id, at: Place::NONE });
        }
        let fuel = &tuning.fuel;
        let rate = if boat.tank < fuel.slow_at * boat.tank_full { fuel.rate } else { fuel.slow_rate };
        let amount = rate * DT;
        let room = (boat.tank_full - boat.tank).max(0.0);
        let into = amount.min(room);
        boat.tank += into;
        boat.sold += into;
        let over = amount - into;
        if over > 0.0 {
            if boat.spilled == 0.0 {
                events.push(Event::Spilled { boat: boat.id, at: Place::NONE });
            }
            boat.spilled += over;
        }
    } else if was && !boat.fueled && boat.tank >= tuning.fuel.done_at * boat.tank_full {
        boat.fueled = true;
        events.push(Event::Fueled { boat: boat.id, litres: boat.sold.round() as u32 });
    }
}
