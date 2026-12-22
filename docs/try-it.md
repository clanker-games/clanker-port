# Trying the port

How to play the game, and how to jump straight to any part of it without
playing a month of days first.

## Running it

- `cargo play` opens the window. It needs Rust (the version in
  `rust-toolchain.toml`) and, on Linux, `libasound2-dev` and `libudev-dev`.
- Keys: arrows or WASD to walk or steer, Z or Space to use what you stand
  by, X to step off a forklift, crane, tug or bridge, Enter to open the port board. On the board,
  arrows pick a tab and a row, Z presses the row's button, X or Enter
  close it; the mouse works the board too.
- R starts again, F12 bookmarks the frame on screen, Esc quits.
- The window keeps an autosave in `out/live`; `cargo play --resume` goes on
  from it.
- The shipped game opens on the engine's title screen: Continue, New game
  and Load, three save slots, each row the day to play next and the money.
  `cargo play` has no title screen.
- A new game starts knowing no job: the arrow leads to the training shed
  on the pier, where the pier's three courses are taken before the first
  boat.

## Starting somewhere else

The first line of `tuning.toml` that matters is `start = "pier"`: the
morning of day 1. Change it to any name below, save, and press R in the
window (it reloads `tuning.toml` as you save it). Set it back to `"pier"`
for a normal game.

The quickest way to see the grown port is `full_port`: a clear morning
from day 31 on, with everything built, every job ready to hire on the Crew tab, five
stars, $40000, and a line's contract and a haulage deal on the Ships tab.

### The pier (M1 to M4)

- `lines_waiting`: a boat in, its lines waiting to be caught and wrapped.
- `moored`: a boat tied up, ready to fuel at the pump.
- `stores_order`: a boat wanting stores from the shed.
- `hiring`, `hired`: the first hires.

### The small quay and warehouse (M6, M13)

- `quay`: the morning the quay opens, coasters due.
- `coaster_lashing`: unlocking a coaster's lashings.
- `forklift`: on the forklift with a pallet.
- `warehouse`: pallets at the warehouse door, the dock truck coming.
- `lift_crew`: a day of coasters with the warehouse and the second forklift,
  a driver on each.

### The container berth and the deep basin (M7, M8)

- `feeder`: in the crane's cab over a full feeder.
- `crane_load`: a box on the spreader, the tractor waiting.
- `channel`: piloting a Panamax up the channel.
- `turning`: on the tug, a Panamax waiting to be pushed in.
- `reefer`, `customs`, `neo`: power for reefers, a flagged box, a
  Neo-Panamax.

### Harbor master (M9, M10, M25)

- `east`: the morning the east berth opens.
- `anchorage`: ships at the outer anchorage on the Ships tab, one late.
- `contract`: a shipping line's contract on offer.
- `line_ships`: under contract, the line's ship marked in yellow.
- `ulcv`: the Megaberth and the biggest ship.

### Trucks, trains and freight (M11, M12, M24)

- `gate`, `stacker`: the truck gate and the reach stacker. `stacker_crew`: a day with three at each berth, all driven.
- `rail`: a train at the siding.
- `freight`: a rail haulage deal on offer.

### The bunker barge (M30)

- `bunker`: a feeder alongside wants fuel; you by the barge's stair.
- `bunker_pumping`: on the barge at the flag, half pumped.

### Breakdowns (M31)

- `broken_crane`: the crane broken over a feeder; you at its ladder.

### Gate checks (M33)

- `gate_checks`: a truck at the barrier with a forged pass; you at the gate house.

### Yard fires (M34)

- `yard_fire`: a box alight in the yard; you by the red cabinet with the extinguisher.
- `fire_crew`: a whole day with the box berth and a hired fire warden, on a day a fire breaks out.

### Goals (M35)

- `goals`: fifteen goals met, the truck gate built, and the board open on the Goals tab.
- `pier` names the first goal in the hint line.

### Car ferry (M36)

- `ferry`: the ferry at the ramp, a car waiting at its foot; Z, drive to a bay, Z.
- `ferry_crew`: a whole day at the pier and quay with the ramp built and a hired car driver.

### The shunting yard (M41)

- `shunt`: a rake just left on the yard's lead, you on the engine behind it, the points set for the box siding. Drive right to couple; up and down set the points for the front wagon (its tag has its track's color, and the hint names it); push on and Z sends it off with those behind it bound the same way. Right can stay held: the engine holds back until they are through, and a lever pulled meanwhile throws the points once they are clear. X brakes. Gently: meeting wagons at over 24 px/s is a rough shunt, and SLOW flashes before it. Then couple to the flats on the siding and push them to the yellow mark.
- `shunt_crew`: a whole day with both berths, the railhead and the yard, a hand at every job, the shunter included.
- `coal`: you on the yard engine at the water crane, its fire and water nearly gone, a rake waiting on the lead. Hold Z to take on water; then back west to the coal stage at the spur's end, stop under its chute and hold Z for coal. Run low and the engine crawls; the two bars under its speed gauge flash red.
- `training`: a new game's port the morning the small quay opens, the pier's jobs learned and the quay's two courses waiting; walk right to the training shed's door on the pier and press Z.
- `course`: the whole port built, you in the training shed in the pilot's course, at the post as the Panamax comes. Enter stops it.

### Yacht moorings and the launch (M40)

- `moorings`: a yacht on its buoy with its owner waiting, you in the launch at the stair; drive up beside the yacht's stern, stop, Z, then back to the stair, Z.
- `moorings_crew`: a whole day with the moorings laid and a hired boatman.

### Storm days (M39)

- `storm`: a storm just called, a boat tied off with single lines, you by the bow bollard; Z, walk to the stern bollard, Z.
- `storm_crew`: a whole storm day at the pier and quay with a crew.

### Fish market (M37)

- `market`: a tied-off boat with three crates of fish, you at its hatch; Z, walk to the stall, Z.
- `market_crew`: a whole day at the pier with the market built and a hired fish porter.

### Weather, night and reputation (M17 to M23)

- `windy`, `foggy`, `pier_wind`, `pier_fog`.
- `dusk`, `night_pier`, `night_yard`: evening, floodlights, ships' lights.

### Whole days run by a crew

- `port_crew`, `berth_crew`, `deep_crew`, `east_crew`, `gate_crew`,
  `rail_crew`, `warehouse_crew`, `ulcv_crew`, `bunker_crew`, `fitter_crew`, `clerk_crew`, `shunt_crew`: a hand at every job; watch,
  or step in.

Every name is in `NAMES` in `src/scenarios.rs`, with a line above each
saying what it sets up.
