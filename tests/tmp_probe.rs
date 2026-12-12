mod common;
use common::{at, play};
use port::{autopilot, Event};
use port::day::Stage;
#[test]
fn probe() {
    for start in ["east_crew", "ulcv_crew", "rail_crew"] {
        let mut world = at(start);
        let mut sent = vec![];
        let mut left = 0;
        let mut arrived = vec![];
        while world.day.stage == Stage::Working {
            let clock = world.day.clock;
            for e in play(&mut world, 1, autopilot::next_input) {
                match e {
                    Event::ShipSent { ship, late } => sent.push((clock / 60, ship, late, world.terminal.feeders.iter().chain(&world.east.feeders).find(|f| f.id == ship).map(|f| f.late / 60))),
                    Event::ShipAnchored { ship } => arrived.push((clock / 60, ship)),
                    Event::LeftAtAnchor { ships } => left = ships,
                    _ => {}
                }
            }
        }
        eprintln!("{start}: arrived {arrived:?}\n sent {sent:?}\n left {left}");
    }
}
