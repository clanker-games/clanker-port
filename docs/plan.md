# Plan

## Status (2026-12-12)

M2 is done and tested headless: 61 tests pass and `cargo lint` is clean. A whole day plays in `cargo sim` (`cargo sim run --input "$(cat out/day.script)" --sheet every:1000`): the autopilot serves 10 boats, loses none, earns $1,678 and reaches level 1 in all three jobs. M1 and M2 are on `main` in msholmesdev/clanker-port.

Not checked yet: playing either in the window with `cargo play` (only headless runs were possible where they were built), how the controls feel at full speed, and whether a day of 4 minutes is too busy or too slow for a person rather than the autopilot. No sound yet.

Next: M3.

## Milestones

Each one ends with `cargo test` and `cargo lint` passing and a sheet of a run looked at.

### M1, a pier and a boat: done

- A fishing boat comes in, its crew throws the bow line and then the stern line when you stand by. Catch each one as it lands (Z), or pick it up off the planks, carry it to its bollard and wrap it three times with Z while the meter is in the green. A press outside the green slips; X lets go.
- Take the nozzle from the pump, walk the hose to the fuel spot, hold Z to fill. It slows near full; overfilling spills and costs money. Hang the nozzle back up.
- Cast off both lines; the boat leaves and pays: berth fee, fuel, a tip per clean line, a bonus for a quick turnaround, minus spills.
- Checks: `tests/mooring.rs` (catching, dropping, wrong bollard, wrapping and slips, the leash, casting off), `tests/fuel.rs` (nozzle, hose length, slow fill, spill, done), `tests/economy.rs` (the bill), `tests/visit.rs` (whole visits played by the autopilot, three boats in a row, idling earns nothing, determinism and restore), `tests/world.rs` (every start draws the pier, worker and HUD; every hint fits).

### M2, a day at the pier: done

- A day clock and a schedule of boats, sometimes two waiting at once; the day ends with a summary and saves.
- Mastery 0 to 3 for the linesman and fuel jobs, earned by clean work.
- The chandler job: carry the boat's order from the shed.
- The tide moves the boat at the pier.
- A day runs 06:00 to 18:00 in 4 minutes. Boats come on a schedule, sometimes in pairs; one berth, so the others wait at anchor and give up after 50 s. Boats stop coming at 80% of the day; the day ends when the last one has gone.
- Stores: a boat may order ice, rope or provisions. Take them from the bins at the shed and hand them to the crew at the mark; a wrong offer is refused and costs that visit's chandler credit. Ice is heavy and slows you.
- The tide rises and falls; a line made fast drifts taut as it moves. Z at its bollard eases it; left taut 10 s it parts, the crew throws it again, and the port pays $15.
- Mastery: Linesman, Fuel and Chandler, 0 to 3 stars from clean work (lines caught and wrapped without a slip, fills without a spill, stores with no wrong offer).
- Checks: `tests/day.rs` (schedule, queue order, patience, closing, summary, the whole day as a script ends the same), `tests/stores.rs`, `tests/tide.rs` (taut, ease, part, a tended day parts nothing), `tests/mastery.rs` (levels, only clean work, not level 2 in one day), `tests/save.rs` (the day's end saves the next morning; the per-step save check passes).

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
