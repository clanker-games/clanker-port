# Plan

## Status (2026-12-12)

M1 is done and tested headless: 31 tests pass and `cargo lint` is clean. A whole visit plays in `cargo sim` (`cargo sim run --input "$(cat out/visit.script)"`) and pays $195 with clean lines and a quick turnaround.

Not checked yet: playing it in the window with `cargo play` (only headless runs were possible where it was built), and how the controls feel at full speed. M1 has no sound. Nothing is committed to git yet.

Next: M2.

## Milestones

Each one ends with `cargo test` and `cargo lint` passing and a sheet of a run looked at.

### M1, a pier and a boat: done

- A fishing boat comes in, its crew throws the bow line and then the stern line when you stand by. Catch each one as it lands (Z), or pick it up off the planks, carry it to its bollard and wrap it three times with Z while the meter is in the green. A press outside the green slips; X lets go.
- Take the nozzle from the pump, walk the hose to the fuel spot, hold Z to fill. It slows near full; overfilling spills and costs money. Hang the nozzle back up.
- Cast off both lines; the boat leaves and pays: berth fee, fuel, a tip per clean line, a bonus for a quick turnaround, minus spills.
- Checks: `tests/mooring.rs` (catching, dropping, wrong bollard, wrapping and slips, the leash, casting off), `tests/fuel.rs` (nozzle, hose length, slow fill, spill, done), `tests/economy.rs` (the bill), `tests/visit.rs` (whole visits played by the autopilot, three boats in a row, idling earns nothing, determinism and restore), `tests/world.rs` (every start draws the pier, worker and HUD; every hint fits).

### M2, a day at the pier

- A day clock and a schedule of boats, sometimes two waiting at once; the day ends with a summary and saves.
- Mastery 0 to 3 for the linesman and fuel jobs, earned by clean work.
- The chandler job: carry the boat's order from the shed.
- The tide moves the boat at the pier.
- Checks: a scripted day ends with the right summary; save and load give the same hash; mastery rises only on clean work.

### M3, the first hire

- Mastery 3 in a job opens hiring for it. A hire walks the pier and does the job by the same rules, with a care rating that sets how often they slip or spill.
- Checks: a pier with a hired linesman and fuel attendant serves a day alone; a careless hire costs money the way you would.

### M4, the small quay

- Upgrades: a longer quay, dredging to 5 m. Coasters arrive. The forklift and lashing jobs.

### M5, the port board

- The mouse-driven board: hires, upgrades, the day's ships.

### M6, the container berth

- Feeders; quay crane, yard tractor, reefer tech; the tug.

### M7, deep water

- Pilot, customs, Panamax; harbor master scheduling.

### M8, the big ships and the art pass

- Neo-Panamax and ULCV, sound, the look.

## Open questions

See the table at the end of `docs/design.md`: each has the default the work follows until Matthew says otherwise.
