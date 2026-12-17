//! The sound each event plays, by its name in `assets/sounds.toml`, and
//! where it is heard from. A step that names one sound for several events
//! plays it once.
//!
//! The work on the pier, the quay and the berths is placed where it happens,
//! so a hand working out of sight is heard faintly or not at all: the engine
//! turns a placed sound down with its distance from the middle of the view.
//! What calls you over is heard wherever you are: horns, bells, the board,
//! warnings and the day's pay.

use engine::prelude::*;
use serde::Serialize;

use crate::Event;

/// Where an event's sound is heard from, in the world's pixels: filled in by
/// the step from whoever or whatever made it. `Place::NONE`, until then, is
/// heard in the middle at its full level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize)]
pub struct Place(pub Option<(f32, f32)>);

impl Place {
    pub const NONE: Place = Place(None);
}

/// Every event with a place, its place bound to `$at`.
macro_rules! placed {
    ($at:ident) => {
        Event::LineThrown { at: $at, .. }
            | Event::LineCaught { at: $at, .. }
            | Event::LinePickedUp { at: $at, .. }
            | Event::LineLanded { at: $at, .. }
            | Event::LineDropped { at: $at, .. }
            | Event::WrongBollard { at: $at, .. }
            | Event::WrongItem { at: $at, .. }
            | Event::WrongRow { at: $at, .. }
            | Event::WrongWay { at: $at, .. }
            | Event::WarehouseFull { at: $at, .. }
            | Event::LockMissed { at: $at, .. }
            | Event::Wrapped { at: $at, .. }
            | Event::LineEased { at: $at, .. }
            | Event::Slipped { at: $at, .. }
            | Event::LineFast { at: $at, .. }
            | Event::CastOff { at: $at, .. }
            | Event::LineTaut { at: $at, .. }
            | Event::Swinging { at: $at, .. }
            | Event::NozzleTaken { at: $at, .. }
            | Event::NozzleHung { at: $at, .. }
            | Event::LockFreed { at: $at, .. }
            | Event::FuelStarted { at: $at, .. }
            | Event::Spilled { at: $at, .. }
            | Event::ItemTaken { at: $at, .. }
            | Event::ItemReturned { at: $at, .. }
            | Event::Delivered { at: $at, .. }
            | Event::PalletLifted { at: $at, .. }
            | Event::PalletSet { at: $at, .. }
            | Event::PalletLanded { at: $at, .. }
            | Event::BoxPicked { at: $at, .. }
            | Event::BoxSet { at: $at, .. }
            | Event::BoxStacked { at: $at, .. }
            | Event::BoxLoaded { at: $at, .. }
            | Event::Mounted { at: $at, .. }
            | Event::Dismounted { at: $at, .. }
            | Event::BankTouched { at: $at, .. }
            | Event::QuayHit { at: $at, .. }
            | Event::ReeferPlugged { at: $at, .. }
            | Event::CustomsCleared { at: $at, .. }
            | Event::BoxLifted { at: $at, .. }
            | Event::TruckLoaded { at: $at, .. }
            | Event::Bunkered { at: $at, .. }
            | Event::HoseOn { at: $at, .. }
            | Event::BargeFilled { at: $at, .. }
            | Event::RepairStep { at: $at, .. }
            | Event::PartWasted { at: $at, .. }
            | Event::PassChecked { at: $at, .. }
            | Event::CarTaken { at: $at, .. }
            | Event::CrateTaken { at: $at, .. }
            | Event::CrateBack { at: $at, .. }
            | Event::CrateSold { at: $at, .. }
            | Event::CarParked { at: $at, .. }
            | Event::ExtinguisherTaken { at: $at, .. }
            | Event::ExtinguisherBack { at: $at, .. }
            | Event::BargeBumped { at: $at, .. }
            | Event::PalletStored { at: $at, .. }
            | Event::DockLoaded { at: $at, .. }
            | Event::WagonLoaded { at: $at, .. }
            | Event::CutSet { at: $at, .. }
            | Event::Chuff { at: $at, .. }
            | Event::TakingOn { at: $at, .. }
            | Event::SteamLow { at: $at, .. }
            | Event::Coupled { at: $at, .. }
            | Event::Buffered { at: $at, .. }
            | Event::RoughShunt { at: $at, .. }
            | Event::PointsThrown { at: $at, .. }
            | Event::WagonLet { at: $at, .. }
            | Event::WagonSorted { at: $at, .. }
    };
}

/// Where `event`'s sound is heard from, if it has a place.
pub fn at(event: &Event) -> Option<(f32, f32)> {
    match event {
        placed!(at) => at.0,
        _ => None,
    }
}

/// Whether `event` is work, heard where it happens, rather than a call heard
/// everywhere.
pub fn has_place(event: &Event) -> bool {
    matches!(event, placed!(_at))
}

/// Places each event of `events` not yet placed where `spot` says, if it
/// says.
pub fn place_by(events: &mut [Event], spot: impl Fn(&Event) -> Option<Vec2>) {
    for event in events {
        let here = spot(event);
        if let placed!(at) = event
            && at.0.is_none()
            && let Some(p) = here
        {
            *at = Place(Some((p.x, p.y)));
        }
    }
}

/// Places each event of `events` not yet placed at `spot`.
pub fn place(events: &mut [Event], spot: Vec2) {
    place_by(events, |_| Some(spot));
}

/// The sound `event` plays, if any.
pub fn of(event: &Event) -> Option<&'static str> {
    Some(match event {
        Event::BoatArriving { .. } | Event::CoasterArriving { .. } | Event::FeederArriving { .. } => "horn",
        Event::PanamaxArriving { .. } | Event::ShipTurned { .. } => "big_horn",
        Event::LineThrown { .. } => "throw",
        Event::LineCaught { .. } | Event::LinePickedUp { .. } => "catch",
        Event::LineLanded { .. } | Event::LineDropped { .. } => "crate_down",
        Event::WrongBollard { .. }
        | Event::WrongItem { .. }
        | Event::WrongRow { .. }
        | Event::WrongWay { .. }
        | Event::WarehouseFull { .. }
        | Event::LockMissed { .. } => "wrong",
        Event::Wrapped { .. } | Event::LineEased { .. } => "wrap",
        Event::Slipped { .. } => "slip",
        Event::LineFast { .. } | Event::CastOff { .. } => "bollard",
        Event::LineTaut { .. } | Event::Swinging { .. } => "taut",
        Event::LineParted { .. } => "parted",
        Event::NozzleTaken { .. } | Event::NozzleHung { .. } | Event::LockFreed { .. } => "clank",
        Event::FuelStarted { .. } => "pump",
        Event::Spilled { .. } => "splash",
        Event::Paid { .. } | Event::FeederLeaving { paid: 1.., .. } => "coin",
        Event::GaveUp { .. } => "gave_up",
        Event::ItemTaken { .. } | Event::ItemReturned { .. } | Event::Delivered { .. } => "crate_down",
        Event::MasteryUp { .. } => "mastery",
        Event::DayStarted { .. } | Event::DayEnded { .. } => "day_bell",
        Event::BuildDone { .. } => "built",
        Event::BoardOpened | Event::BoardClosed | Event::Hired { .. } | Event::Fired { .. } => "click",
        Event::ShedOpened | Event::ShedClosed | Event::CardOpened | Event::CourseStarted { .. } => "click",
        Event::CoursePassed { .. } => "mastery",
        Event::CourseFailed { .. } => "wrong",
        Event::CalledIn { .. } | Event::BuildStarted { .. } => "click",
        Event::PalletLifted { .. } => "lift",
        Event::PalletSet { damaged: true, .. } | Event::BoxSet { damaged: true, .. } => "parted",
        Event::PalletLanded { .. } | Event::PalletSet { .. } => "pallet_down",
        Event::BoxPicked { .. } => "lock_on",
        Event::BoxSet { .. } | Event::BoxStacked { .. } => "box_down",
        Event::BoxLoaded { .. } => "lock_on",
        Event::Mounted { .. } | Event::Dismounted { .. } => "step_on",
        Event::BankTouched { .. } | Event::QuayHit { .. } => "scrape",
        Event::ReeferPlugged { .. } => "lock_on",
        Event::ReeferSpoiled { .. } => "gave_up",
        Event::CustomsCleared { .. } => "stamp",
        Event::BoxLifted { .. } => "lift",
        Event::TruckLoaded { .. } => "box_down",
        Event::TruckArriving { .. } => "truck_horn",
        Event::TrainArriving { .. } | Event::TrainLeft { .. } => "train_horn",
        Event::Fog => "foghorn",
        Event::ContractKept { .. } | Event::FreightKept { .. } | Event::Bunkered { .. } => "coin",
        Event::HoseOn { .. } => "clank",
        Event::BargeFilled { .. } => "pump",
        Event::CraneBroke { .. } => "parted",
        Event::CraneFixed { .. } => "built",
        Event::RepairStep { .. } => "clank",
        Event::PartWasted { .. } => "wrong",
        Event::PassChecked { right: true, waved: true, .. } => "coin",
        Event::PassChecked { right: true, waved: false, .. } => "built",
        Event::PassChecked { right: false, waved: true, .. } => "clank",
        Event::PassChecked { right: false, .. } | Event::BoxStolen { .. } => "wrong",
        Event::FireStarted { .. } => "parted",
        Event::FireOut { .. } => "built",
        Event::GoalMet { .. } => "coin",
        Event::FerryArriving { .. } | Event::FerryDocked { .. } => "truck_horn",
        Event::CarTaken { .. } => "clank",
        Event::CrateTaken { .. } | Event::CrateBack { .. } => "pallet_down",
        Event::CrateSold { .. } => "coin",
        Event::CarParked { clean: true, .. } | Event::FerryLeaving { .. } => "coin",
        Event::CarParked { .. } => "box_down",
        Event::BoxBurnt { .. } => "wrong",
        Event::ExtinguisherTaken { .. } | Event::ExtinguisherBack { .. } => "clank",
        Event::BargeBumped { .. } => "scrape",
        Event::Reputation { up: true, .. } => "coin",
        Event::PalletStored { .. } | Event::DockLoaded { .. } => "pallet_down",
        Event::DockTruckArriving { .. } => "truck_horn",
        Event::DockTruckLeft { pallets: 1.., .. } => "coin",
        Event::WagonLoaded { .. } => "box_down",
        Event::RakeComing { .. } | Event::CutSet { .. } => "whistle",
        Event::Chuff { .. } => "chuff",
        Event::TakingOn { supply: crate::shunt::Supply::Coal, .. } => "coal",
        Event::TakingOn { supply: crate::shunt::Supply::Water, .. } => "water",
        Event::SteamLow { .. } => "hiss",
        Event::Coupled { .. } | Event::Buffered { .. } => "buffers",
        Event::RoughShunt { .. } => "buffers_hard",
        Event::PointsThrown { .. } => "points",
        Event::WagonLet { .. } => "clank",
        Event::WagonSorted { right: true, .. } => "coin",
        Event::WagonSorted { right: false, .. } => "wrong",
        _ => return None,
    })
}

impl Event {
    /// The event with no place: what it is, wherever it was heard.
    pub fn unplaced(&self) -> Event {
        let mut event = self.clone();
        if let placed!(at) = &mut event {
            *at = Place::NONE;
        }
        event
    }
}
