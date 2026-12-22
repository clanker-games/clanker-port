//! The port as you grow it: what is built and what is building. Each project
//! is bought at the end of a day and opens after a number of mornings. The
//! small quay and its dredged berth together bring coasters (M4).

use serde::{Deserialize, Serialize};

use crate::{Event, Tuning};

/// Something you can build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Project {
    /// A concrete quay right of the pier, with a yard and a forklift.
    Quay,
    /// The quay's berth dredged to 5 m, deep enough for a coaster.
    Dredge,
    /// A container berth beyond the quay: a quay crane on rails, a truck
    /// lane, a stacking yard and a yard tractor.
    Berth,
    /// The container berth dredged to 9 m, deep enough for a feeder.
    Deep,
    /// The basin and a channel in from the sea dredged to 12 m, for a
    /// Panamax, with a pilot station and a tug.
    Basin,
    /// The basin and channel dredged on to 15 m, for a Neo-Panamax.
    Neo,
    /// Power points in the box yard: some boxes then come as reefers, to be
    /// plugged in.
    Reefer,
    /// A second deep berth on the channel's south side, east of the box
    /// berth, with its own crane, lane, yard and tractor.
    East,
    /// The east berth dredged to 17 m, for the ULCV.
    Mega,
    /// A road and truck bays below the yards, with a reach stacker: trucks
    /// come in for the boxes, and pay for each one put on them.
    Gate,
    /// A rail siding below the road: trains call for the boxes marked for
    /// rail, and pay for each one on their wagons.
    Rail,
    /// A warehouse by the small quay: the forklift stores the coasters'
    /// pallets in it, and trucks take them from its dock for a fee.
    Warehouse,
    /// Fast hoists on the cranes: each lift and set-down holds the crane
    /// still for less time.
    Hoists,
    /// Long trains at the railhead: more wagons a train.
    Trains,
    /// The warehouse made bigger: more places for pallets.
    Store,
    /// A second forklift at the small quay, and a second driver's post.
    Lift,
    /// A fuel barge moored at the small quay's east end: ships alongside the
    /// deep berths buy fuel from it (M30).
    Bunker,
    /// Floodlights on masts over the pier, the quay and the berths: work goes
    /// on longer after closing (M20).
    Lights,
    /// The gate house staffed: trucks show a pass at the barrier (M33).
    Checks,
    /// A stall on the pier that buys the fishing boats' catch (M37).
    Market,
    Moorings,
    /// A ramp at the pier's west end: a car ferry calls and its cars are
    /// driven off and parked (M36).
    Ferry,
    /// The shunting yard and its engine, west of the sidings (M41).
    Shunt,
    /// A second reach stacker at each berth, then a third.
    Stacker2,
    Stacker3,
}

impl Project {
    pub const ALL: [Project; 25] = [
        Project::Quay,
        Project::Dredge,
        Project::Berth,
        Project::Deep,
        Project::Reefer,
        Project::Gate,
        Project::Rail,
        Project::Warehouse,
        Project::Bunker,
        Project::Ferry,
        Project::Market,
        Project::Moorings,
        Project::Basin,
        Project::Neo,
        Project::East,
        Project::Mega,
        Project::Shunt,
        Project::Hoists,
        Project::Trains,
        Project::Store,
        Project::Lift,
        Project::Stacker2,
        Project::Stacker3,
        Project::Checks,
        Project::Lights,
    ];

    /// Whether it changes what is there rather than adding something: the
    /// board lists these last.
    pub fn upgrade(self) -> bool {
        matches!(
            self,
            Project::Hoists
                | Project::Trains
                | Project::Store
                | Project::Lift
                | Project::Stacker2
                | Project::Stacker3
                | Project::Lights
                | Project::Checks
        )
    }

    pub fn name(self) -> &'static str {
        match self {
            Project::Quay => "Small quay",
            Project::Dredge => "Dredge to 5 m",
            Project::Berth => "Box berth",
            Project::Deep => "Dredge to 9 m",
            Project::Basin => "Dredge to 12 m",
            Project::Neo => "Dredge to 15 m",
            Project::Reefer => "Reefer points",
            Project::East => "East berth",
            Project::Mega => "Megaberth",
            Project::Gate => "Truck gate",
            Project::Checks => "Gate checks",
            Project::Rail => "Railhead",
            Project::Warehouse => "Warehouse",
            Project::Hoists => "Fast hoists",
            Project::Trains => "Long trains",
            Project::Store => "Big warehouse",
            Project::Lift => "Second forklift",
            Project::Stacker2 => "Second stacker",
            Project::Stacker3 => "Third stacker",
            Project::Lights => "Floodlights",
            Project::Bunker => "Bunker barge",
            Project::Ferry => "Ferry ramp",
            Project::Market => "Fish market",
            Project::Moorings => "Yacht moorings",
            Project::Shunt => "Shunting yard",
        }
    }

    pub fn cost(self, tuning: &Tuning) -> i64 {
        match self {
            Project::Quay => tuning.build.quay_cost,
            Project::Dredge => tuning.build.dredge_cost,
            Project::Berth => tuning.build.berth_cost,
            Project::Deep => tuning.build.deep_cost,
            Project::Basin => tuning.build.basin_cost,
            Project::Neo => tuning.build.neo_cost,
            Project::Reefer => tuning.build.reefer_cost,
            Project::East => tuning.build.east_cost,
            Project::Mega => tuning.build.mega_cost,
            Project::Gate => tuning.build.gate_cost,
            Project::Rail => tuning.build.rail_cost,
            Project::Warehouse => tuning.build.warehouse_cost,
            Project::Hoists => tuning.build.hoists_cost,
            Project::Trains => tuning.build.trains_cost,
            Project::Store => tuning.build.store_cost,
            Project::Lift => tuning.build.lift_cost,
            Project::Stacker2 => tuning.build.stacker2_cost,
            Project::Stacker3 => tuning.build.stacker3_cost,
            Project::Lights => tuning.build.lights_cost,
            Project::Bunker => tuning.build.bunker_cost,
            Project::Checks => tuning.build.checks_cost,
            Project::Ferry => tuning.build.ferry_cost,
            Project::Market => tuning.build.market_cost,
            Project::Moorings => tuning.build.moorings_cost,
            Project::Shunt => tuning.build.shunt_cost,
        }
    }

    /// What it gave the port, once built.
    pub fn done_text(self) -> &'static str {
        match self {
            Project::Quay => "A coaster quay, a yard, a forklift.",
            Project::Dredge => "Coasters can come alongside.",
            Project::Berth => "A crane, a lane, a yard, a tractor.",
            Project::Deep => "Feeders can come alongside.",
            Project::Basin => "A channel, a tug: Panamaxes.",
            Project::Neo => "15 m: Neo-Panamaxes come too.",
            Project::Reefer => "Power in the yard: reefers.",
            Project::East => "A second deep berth: more ships.",
            Project::Mega => "17 m at the east berth: ULCVs come.",
            Project::Gate => "Trucks come for the boxes.",
            Project::Rail => "Trains come for rail boxes.",
            Project::Warehouse => "Trucks take pallets from it.",
            Project::Hoists => "The cranes lift and set down faster.",
            Project::Trains => "Trains bring more wagons.",
            Project::Store => "The warehouse holds twice as much.",
            Project::Lift => "A second forklift: hire its driver.",
            Project::Stacker2 => "Two stackers a berth: hire drivers.",
            Project::Stacker3 => "Three stackers a berth.",
            Project::Lights => "Work goes on longer after dark.",
            Project::Bunker => "Ships alongside can buy fuel.",
            Project::Checks => "Trucks show passes; check them.",
            Project::Ferry => "A car ferry calls twice a day.",
            Project::Market => "Boats bring fish to sell.",
            Project::Moorings => "Yachts call; run their owners.",
            Project::Shunt => "Sort rakes: longer trains.",
        }
    }

    pub fn days(self, tuning: &Tuning) -> u32 {
        match self {
            Project::Quay => tuning.build.quay_days,
            Project::Dredge => tuning.build.dredge_days,
            Project::Berth => tuning.build.berth_days,
            Project::Deep => tuning.build.deep_days,
            Project::Basin => tuning.build.basin_days,
            Project::Neo => tuning.build.neo_days,
            Project::Reefer => tuning.build.reefer_days,
            Project::East => tuning.build.east_days,
            Project::Mega => tuning.build.mega_days,
            Project::Gate => tuning.build.gate_days,
            Project::Rail => tuning.build.rail_days,
            Project::Warehouse => tuning.build.warehouse_days,
            Project::Hoists => tuning.build.hoists_days,
            Project::Trains => tuning.build.trains_days,
            Project::Store => tuning.build.store_days,
            Project::Lift => tuning.build.lift_days,
            Project::Stacker2 => tuning.build.stacker2_days,
            Project::Stacker3 => tuning.build.stacker3_days,
            Project::Lights => tuning.build.lights_days,
            Project::Bunker => tuning.build.bunker_days,
            Project::Checks => tuning.build.checks_days,
            Project::Ferry => tuning.build.ferry_days,
            Project::Market => tuning.build.market_days,
            Project::Moorings => tuning.build.moorings_days,
            Project::Shunt => tuning.build.shunt_days,
        }
    }
}

/// Where a project stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum Build {
    #[default]
    Not,
    /// Paid for; open after `mornings` more mornings.
    Building { mornings: u32 },
    Done,
}

/// What is built, as the save keeps it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    pub quay: Build,
    pub dredge: Build,
    /// The container berth and its dredging to 9 m.
    #[serde(default)]
    pub berth: Build,
    #[serde(default)]
    pub deep: Build,
    /// The basin and channel dredged to 12 m.
    #[serde(default)]
    pub basin: Build,
    #[serde(default)]
    pub reefer: Build,
    #[serde(default)]
    pub neo: Build,
    /// The east berth.
    #[serde(default)]
    pub east: Build,
    /// The east berth dredged to 17 m.
    #[serde(default)]
    pub mega: Build,
    /// The truck gate, its road and bays.
    #[serde(default)]
    pub gate: Build,
    /// The railhead, its siding below the road.
    #[serde(default)]
    pub rail: Build,
    /// The warehouse by the small quay.
    #[serde(default)]
    pub warehouse: Build,
    /// The upgrades: fast hoists, long trains, a bigger warehouse.
    #[serde(default)]
    pub hoists: Build,
    #[serde(default)]
    pub trains: Build,
    #[serde(default)]
    pub store: Build,
    /// The second forklift.
    #[serde(default)]
    pub lift: Build,
    /// Each berth's second and third reach stackers.
    #[serde(default)]
    pub stacker2: Build,
    #[serde(default)]
    pub stacker3: Build,
    /// Floodlights over the port (M20).
    #[serde(default)]
    pub lights: Build,
    /// The bunker barge (M30).
    #[serde(default)]
    pub bunker: Build,
    /// Pass checks at the truck gate (M33).
    #[serde(default)]
    pub checks: Build,
    /// The ferry ramp (M36).
    #[serde(default)]
    pub ferry: Build,
    /// The fish market (M37).
    #[serde(default)]
    pub market: Build,
    /// The yacht moorings and their launch (M40).
    #[serde(default)]
    pub moorings: Build,
    /// The shunting yard (M41).
    #[serde(default)]
    pub shunt: Build,
    /// Goals met so far, in order (M35).
    #[serde(default)]
    pub goals: u32,
    /// The port's name among skippers and lines (M22).
    #[serde(default)]
    pub reputation: crate::reputation::Reputation,
    /// The shipping lines' contracts on offer and running (M18).
    #[serde(default)]
    pub contracts: crate::contracts::Contracts,
    /// The rail freight firms' haulage deals on offer and running (M24).
    #[serde(default)]
    pub haulage: crate::contracts::Haulage,
}

impl Port {
    pub fn build(&self, project: Project) -> Build {
        match project {
            Project::Quay => self.quay,
            Project::Dredge => self.dredge,
            Project::Berth => self.berth,
            Project::Deep => self.deep,
            Project::Basin => self.basin,
            Project::Neo => self.neo,
            Project::Reefer => self.reefer,
            Project::East => self.east,
            Project::Mega => self.mega,
            Project::Gate => self.gate,
            Project::Rail => self.rail,
            Project::Warehouse => self.warehouse,
            Project::Hoists => self.hoists,
            Project::Trains => self.trains,
            Project::Store => self.store,
            Project::Lift => self.lift,
            Project::Stacker2 => self.stacker2,
            Project::Stacker3 => self.stacker3,
            Project::Lights => self.lights,
            Project::Bunker => self.bunker,
            Project::Checks => self.checks,
            Project::Ferry => self.ferry,
            Project::Market => self.market,
            Project::Moorings => self.moorings,
            Project::Shunt => self.shunt,
        }
    }

    pub(crate) fn build_mut(&mut self, project: Project) -> &mut Build {
        match project {
            Project::Quay => &mut self.quay,
            Project::Dredge => &mut self.dredge,
            Project::Berth => &mut self.berth,
            Project::Deep => &mut self.deep,
            Project::Basin => &mut self.basin,
            Project::Neo => &mut self.neo,
            Project::Reefer => &mut self.reefer,
            Project::East => &mut self.east,
            Project::Mega => &mut self.mega,
            Project::Gate => &mut self.gate,
            Project::Rail => &mut self.rail,
            Project::Warehouse => &mut self.warehouse,
            Project::Hoists => &mut self.hoists,
            Project::Trains => &mut self.trains,
            Project::Store => &mut self.store,
            Project::Lift => &mut self.lift,
            Project::Stacker2 => &mut self.stacker2,
            Project::Stacker3 => &mut self.stacker3,
            Project::Lights => &mut self.lights,
            Project::Bunker => &mut self.bunker,
            Project::Checks => &mut self.checks,
            Project::Ferry => &mut self.ferry,
            Project::Market => &mut self.market,
            Project::Moorings => &mut self.moorings,
            Project::Shunt => &mut self.shunt,
        }
    }

    /// The quay is open: you can walk it and drive the forklift.
    pub fn quay_open(&self) -> bool {
        self.quay == Build::Done
    }

    /// Coasters come: the quay is open and its berth dredged.
    pub fn coasters(&self) -> bool {
        self.quay == Build::Done && self.dredge == Build::Done
    }

    /// The container berth is open: its crane and tractor can be worked.
    pub fn terminal_open(&self) -> bool {
        self.berth == Build::Done
    }

    /// Feeders come: the berth is open and dredged to 9 m.
    pub fn feeders(&self) -> bool {
        self.berth == Build::Done && self.deep == Build::Done
    }

    /// Panamaxes come: the basin is dredged, beside a working box berth. The
    /// channel, the tug and the pilot's station open with it.
    pub fn panamax(&self) -> bool {
        self.feeders() && self.basin == Build::Done
    }

    /// Neo-Panamaxes come too: the basin is dredged on to 15 m.
    pub fn neo(&self) -> bool {
        self.panamax() && self.neo == Build::Done
    }

    /// The east berth is open, beside a dredged basin: ships wait at the
    /// outer anchorage for whichever berth is free.
    pub fn east_open(&self) -> bool {
        self.panamax() && self.east == Build::Done
    }

    /// ULCVs come: the east berth is open and dredged to 17 m, and the
    /// channel to 15 m.
    pub fn mega(&self) -> bool {
        self.east_open() && self.neo() && self.mega == Build::Done
    }

    /// The truck gate is open beside the box berth: trucks come for the
    /// boxes, and the reach stacker loads them.
    pub fn rail(&self) -> bool {
        self.gate() && self.rail == Build::Done
    }

    /// The warehouse open: built, with the gate's road to reach it.
    pub fn warehouse(&self) -> bool {
        self.gate() && self.warehouse == Build::Done
    }

    /// Trucks show passes at the gate house.
    pub fn checks(&self) -> bool {
        self.gate() && self.checks == Build::Done
    }

    /// The cranes have fast hoists.
    pub fn fast_hoists(&self) -> bool {
        self.terminal_open() && self.hoists == Build::Done
    }

    /// Trains bring more wagons.
    pub fn long_trains(&self) -> bool {
        self.rail() && self.trains == Build::Done
    }

    /// The warehouse is the bigger one.
    pub fn big_store(&self) -> bool {
        self.warehouse() && self.store == Build::Done
    }

    /// A second forklift works the small quay, beside the warehouse.
    pub fn second_lift(&self) -> bool {
        self.warehouse() && self.lift == Build::Done
    }

    /// How many reach stackers each berth has, once the gate is built.
    pub fn stackers(&self) -> u8 {
        match (self.stacker2, self.stacker3) {
            (Build::Done, Build::Done) => 3,
            (Build::Done, _) => 2,
            _ => 1,
        }
    }

    /// Floodlights are up: the port works on longer after closing.
    pub fn floodlights(&self) -> bool {
        self.lights == Build::Done
    }

    /// The bunker barge is in the water, and ships come to the box berth.
    /// Boats bring fish: the market is built (M37).
    pub fn market(&self) -> bool {
        self.market == Build::Done
    }

    pub fn moorings(&self) -> bool {
        self.moorings == Build::Done
    }

    /// The shunting yard is open beside the railhead (M41): goods trains
    /// leave rakes on its lead instead of running in to the sidings.
    pub fn yard(&self) -> bool {
        self.rail() && self.shunt == Build::Done
    }

    /// The car ferry calls: its ramp is built (M36).
    pub fn ferries(&self) -> bool {
        self.ferry == Build::Done
    }

    pub fn bunkers(&self) -> bool {
        self.feeders() && self.bunker == Build::Done
    }

    pub fn gate(&self) -> bool {
        self.terminal_open() && self.gate == Build::Done
    }

    /// The yard has power points: some boxes come as reefers.
    pub fn reefers(&self) -> bool {
        self.terminal_open() && self.reefer == Build::Done
    }

    /// The jobs there are now: the pier's, the quay's once it is open, the
    /// container berth's once that is, and each one its building brings.
    pub fn jobs(&self) -> Vec<crate::mastery::Job> {
        use crate::mastery::Job;
        Job::ALL
            .into_iter()
            .filter(|job| match job {
                Job::Lines | Job::Fuel | Job::Stores => true,
                Job::Lashing | Job::Forklift => self.quay_open(),
                Job::Crane | Job::Tractor => self.terminal_open(),
                Job::Pilot | Job::Tug | Job::Customs => self.panamax(),
                Job::Reefer => self.reefers(),
                Job::Stacker => self.gate(),
                Job::Bunker => self.bunkers(),
                Job::Fitter => self.terminal_open(),
                Job::Clerk => self.checks(),
                Job::Fire => self.terminal_open(),
                Job::Ferry => self.ferries(),
                Job::Fish => self.market(),
                Job::Launch => self.moorings(),
                Job::Shunter => self.yard(),
            })
            .collect()
    }

    /// Why `project` cannot be bought with `money`, or None if it can.
    pub fn cannot_buy(&self, project: Project, money: i64, tuning: &Tuning) -> Option<&'static str> {
        match self.build(project) {
            Build::Done => Some("Built."),
            Build::Building { .. } => Some("Building."),
            Build::Not if project == Project::Dredge && self.quay == Build::Not => Some("Build the quay first."),
            Build::Not if project == Project::Berth && self.quay == Build::Not => Some("Build the quay first."),
            Build::Not if project == Project::Deep && self.berth == Build::Not => Some("Build the berth first."),
            Build::Not if project == Project::Basin && self.deep == Build::Not => Some("Dredge to 9 m first."),
            Build::Not if project == Project::Reefer && self.berth == Build::Not => Some("Build the berth first."),
            Build::Not if project == Project::Gate && self.berth == Build::Not => Some("Build the berth first."),
            Build::Not if project == Project::Checks && self.gate == Build::Not => Some("Build the gate first."),
            Build::Not if project == Project::Rail && self.gate == Build::Not => Some("Build the gate first."),
            Build::Not if project == Project::Warehouse && self.gate == Build::Not => Some("Build the gate first."),
            Build::Not if project == Project::Hoists && self.berth == Build::Not => Some("Build the berth first."),
            Build::Not if project == Project::Shunt && self.rail == Build::Not => Some("Build the railhead first."),
            Build::Not if project == Project::Trains && self.rail == Build::Not => Some("Build the railhead first."),
            Build::Not if project == Project::Store && self.warehouse == Build::Not => Some("Build the warehouse first."),
            Build::Not if project == Project::Lift && self.warehouse == Build::Not => Some("Build the warehouse first."),
            Build::Not if project == Project::Stacker2 && self.gate == Build::Not => Some("Build the gate first."),
            Build::Not if project == Project::Stacker3 && self.stacker2 == Build::Not => Some("Buy the second one first."),
            Build::Not if project == Project::Bunker && self.deep == Build::Not => Some("Dredge to 9 m first."),
            Build::Not if project == Project::Ferry && self.quay == Build::Not => Some("Build the quay first."),
            Build::Not if project == Project::Lights && self.quay == Build::Not => Some("Build the quay first."),
            Build::Not if project == Project::Neo && self.basin == Build::Not => Some("Dredge to 12 m first."),
            Build::Not if project == Project::East && self.basin == Build::Not => Some("Dredge to 12 m first."),
            Build::Not if project == Project::Mega && self.east == Build::Not => Some("Build the east berth first."),
            Build::Not if project == Project::Mega && self.neo == Build::Not => Some("Dredge to 15 m first."),
            Build::Not if money < project.cost(tuning) => Some("Not enough money."),
            Build::Not => None,
        }
    }

    /// Pays for `project` and starts it, if it can be bought. The money comes
    /// off `money`.
    pub fn buy(&mut self, project: Project, money: &mut i64, tuning: &Tuning, events: &mut Vec<Event>) -> bool {
        if self.cannot_buy(project, *money, tuning).is_some() {
            return false;
        }
        *money -= project.cost(tuning);
        let mornings = project.days(tuning).max(1);
        *self.build_mut(project) = Build::Building { mornings };
        events.push(Event::BuildStarted { project });
        true
    }

    /// A morning passes on every project building; those due open.
    pub fn morning(&mut self, events: &mut Vec<Event>) {
        for project in Project::ALL {
            let build = self.build_mut(project);
            if let Build::Building { mornings } = *build {
                *build = if mornings <= 1 { Build::Done } else { Build::Building { mornings: mornings - 1 } };
                if *build == Build::Done {
                    events.push(Event::BuildDone { project });
                }
            }
        }
    }
}
