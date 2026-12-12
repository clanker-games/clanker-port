//! The sound each event plays, by its name in `assets/sounds.toml`. A step
//! that names one sound for several events plays it once.

use crate::Event;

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
        | Event::WarehouseFull
        | Event::LockMissed { .. } => "wrong",
        Event::Wrapped { .. } | Event::LineEased { .. } => "wrap",
        Event::Slipped { .. } => "slip",
        Event::LineFast { .. } | Event::CastOff { .. } => "bollard",
        Event::LineTaut { .. } | Event::Swinging => "taut",
        Event::LineParted { .. } => "parted",
        Event::NozzleTaken | Event::NozzleHung | Event::LockFreed { .. } => "clank",
        Event::FuelStarted { .. } => "pump",
        Event::Spilled { .. } => "splash",
        Event::Paid { .. } | Event::FeederLeaving { paid: 1.., .. } => "coin",
        Event::GaveUp { .. } => "gave_up",
        Event::ItemTaken { .. } | Event::ItemReturned { .. } | Event::Delivered { .. } => "crate_down",
        Event::MasteryUp { .. } => "mastery",
        Event::DayStarted { .. } | Event::DayEnded { .. } => "day_bell",
        Event::BuildDone { .. } => "built",
        Event::BoardOpened | Event::BoardClosed | Event::Hired { .. } | Event::Fired { .. } => "click",
        Event::CalledIn { .. } | Event::BuildStarted { .. } => "click",
        Event::PalletLifted { .. } => "lift",
        Event::PalletSet { damaged: true, .. } | Event::BoxSet { damaged: true, .. } => "parted",
        Event::PalletLanded { .. } | Event::PalletSet { .. } => "pallet_down",
        Event::BoxPicked { .. } => "lock_on",
        Event::BoxSet { .. } | Event::BoxStacked { .. } => "box_down",
        Event::BoxLoaded { .. } => "lock_on",
        Event::Mounted | Event::Dismounted => "step_on",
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
        Event::HoseOn => "clank",
        Event::BargeFilled => "pump",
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
        Event::BoxBurnt { .. } => "wrong",
        Event::ExtinguisherTaken | Event::ExtinguisherBack => "clank",
        Event::BargeBumped { .. } => "scrape",
        Event::Reputation { up: true, .. } => "coin",
        Event::PalletStored { .. } | Event::DockLoaded { .. } => "pallet_down",
        Event::DockTruckArriving { .. } => "truck_horn",
        Event::DockTruckLeft { pallets: 1.., .. } => "coin",
        Event::WagonLoaded { .. } => "box_down",
        _ => return None,
    })
}
