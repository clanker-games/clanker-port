# Port

A game on Clanker Engine, a 2D engine in Rust made for AI agents: everything is code or plain data, and every frame can be run, read, drawn and checked headless. It is a top-down shipping port: you start on a small pier doing the dock jobs yourself and grow it into a container port. `docs/design.md` is the design and `docs/plan.md` the milestones and where things stand.

## Tools

- Clanker Engine, at `../clanker-engine`, used by path. Its guide, `../clanker-engine/docs/guide.md`, is how to make a game with it: read it first. The reference docs it links, and the source of its crates, are there too. Nothing else in that repository is about making a game.
- `cargo sim`, `cargo play` and `cargo ship`, the engine's tools for this game, in `tools/`.
- Rust 1.99.0, pinned by `rust-toolchain.toml`.
- No other crates in the game: a test fails if `[dependencies]` holds anything but `engine` and `serde`.

## The project

- The canvas is 320×180. The window scales it ×4, and screenshots ×2 unless `--scale` says otherwise.
- The origin is top-left, +x is right, +y is down. Units are pixels and seconds.
- The game steps at a fixed 60 Hz. Frame 0 is the state after `new`, frame N the state after N steps.
- The game saves when a day ends (`Event::DayEnded`): the next day's number, the money, mastery, the hired crew and what is built. A save loads to that morning. A save from before the quay (three mastery counts, no port) still loads.
- Once the small quay is built the port is 640 px wide, 960 px once the box berth is, 1280 px once the basin is dredged to 12 m, and 1600 px once the east berth is built (`World::width`): `World::walk` is where workers may stand and `World::camera_x` is where the view is; `scene` and the HUD's gauges draw with that camera, the HUD's bars without it.
- Every worker on the pier, you and each hire, goes through the same `World::act`: the walk, then mooring, stores and fuel presses. A worker on the forklift drives it instead (`forklift::drive`). A hire's input is `autopilot::drive` for their one job, passed through `crew::fumble`.
- `src/lib.rs` is the game, a `World` that implements the engine's `Game`, whose `NAME` is `port` and `TITLE` `Port`. `tuning.toml` holds its tuning, `bg_color = "#202838"`, the clear color. Asset files are in `assets/`: `palette.txt` and `port.sprites`.
- The buttons are `left`, `right`, `up`, `down`, `a`, `b` and `start`. In the window: arrows or WASD, Space or Z for `a`, X for `b`, Enter for `start`. Game code reads `Input`, never keys.
- The mouse is read only by a game that sets `Game::POINTER`: then `Input` has the left, right and middle buttons and the pointer in canvas pixels, and scripts write it as `mouse_left@120,40`. The guide has the rest.
- Modules: `layout` (where the pier, bollards, pump, berth, anchorage and shed are), `day` (the clock, the boat schedule, the tide and the day's stats), `boat` (arrivals, the anchorage queue, lines, tank, orders, leaving), `worker` (walking, hands, leashes), `mooring` (catching and wrapping lines, casting off), `fuel` (the nozzle and the pump), `stores` (the chandler's bins and handing up), `mastery` (each job's clean work and level), `crew` (hires: the hand on offer, care and fumbles, wages), `port` (what is built and building), `quay` (coasters, their locks and the derrick), `forklift` (the forklift, pallets and the yard), `quay_scene` (drawing the quay), `terminal` (the container berth: feeders, the quay crane and its swinging spreader, the lane, the yard tractor, the box rows, reefers and customs), `terminal_scene` (drawing the berth), `deep` (the Panamax's helm and the tide, the channel's banks, the tug and its push, berthing), `harbor` (the east berth's days: the outer anchorage, ships' windows and the pay cut for lateness, the harbor master's berth picks, sending each ship to a free berth, a ship at the east berth as the channel's south side; `World::east` is the east berth, a second `Terminal` in the box berth's coordinates `layout::east::DX` to the west, and `World::east_view` swaps it in so the box berth's code runs it), `deep_scene` (drawing the channel, its buoys and the tug), `gate` (the truck gate: trucks coming for the yard's boxes, waiting in their bays and leaving, the reach stacker lifting and loading; with the railhead, trains at each berth's siding and boxes marked for rail; its trucks and stacker live in each berth's `Terminal`, laid out in `layout::gate`), `gate_scene` (drawing the land south of the yards, the bays, road, gate house, trucks, stacker, sidings and trains; `World::camera_y` scrolls the view down to it), `board` (the port board: its tabs, rows, buttons and where they are, for drawing and the mouse alike, and the cursor), `economy` (bills and the ledger), `scene` and `hud` (drawing), `scenarios` (named starts for `--set start=`), `sounds` (the sound each event plays, from `assets/sounds.toml`), and `autopilot` (a good hand's input, which the tests play with and every hire works by).
- Tests: `tests/mooring.rs`, `tests/fuel.rs`, `tests/stores.rs`, `tests/tide.rs`, `tests/mastery.rs`, `tests/economy.rs`, `tests/visit.rs` (whole visits, determinism and restore; it writes `out/visit.script`), `tests/day.rs` (the schedule, the queue, closing, the summary; it writes `out/day.script`), `tests/crew.rs` (hiring, a day worked by hires alone, care, stepping in), `tests/quay.rs` (building, coasters, lashing, the forklift, whole days; it writes `out/quay.script`), `tests/board.rs` (the port board, by keys and by clicks), `tests/terminal.rs` (the berth, the crane's swing, the tractor and rows, a feeder unloaded; it writes `out/berth.script`), `tests/deep.rs` (the basin, the pilot and the tide, the tug, a Panamax brought in and unloaded; it writes `out/deep.script`), `tests/reefer.rs` (power points, reefers plugged in or spoiling, days alone and with a reefer tech), `tests/customs.rs` (flagged boxes, inspecting, the held truck and day, days alone and with an inspector), `tests/neo.rs` (15 m, the Neo-Panamax days, its bays and handling, a day alone and with a crew; it writes `out/neo.script`), `tests/east.rs` (building the east berth, the anchorage and dispatch, one big ship on the channel, passing and touching a ship at the east berth, the east crane, a big ship to the east berth, a day with both berths and a crew and its save), `tests/harbor.rs` (the Ships tab's windows and picks, the late pay cut, moving a hand to the other berth, the Megaberth and the ULCV, a ULCV unloaded by a crew), `tests/gate.rs` (the truck gate and the reach stacker: building it, trucks and loading, the view scrolling down, the east stacker hire, a day with a crew and its save), `tests/rail.rs` (the railhead: trains, wagons, rail boxes, a day by road and rail) and `tests/save.rs`, with helpers in `tests/common/`. `tests/dependencies.rs` checks the dependencies, and `tests/world.rs` the assets, the drawing of every start and the length of every hint.
- `Cargo.toml` pins the engine's commit in `[workspace.metadata.engine] rev`, and `.github/workflows/ship.yml` builds the game on GitHub for Windows, Linux and the browser from it.
- `NOTES.md` is what changed for the players, which each release carries and the launcher and the games page show: a draft under `# Next`, then each release's notes, newest first. The guide's "Release notes" has its shape.

## Working rules

- Change only this folder. The engine is read-only.
- Check the engine's API against its guide and source, not memory.
- Write tests with the code. A feature without a headless test is not finished.
- Keep tool output short by default, because it lands in an agent's context. Write full dumps to files.
- `cargo test` and `cargo lint` both pass when the work is done.
- A change a player would notice adds its line under `# Next` in `NOTES.md`, in the player's words, in the commit that makes it. Before a release is tagged, `cargo ship notes TAG` makes the draft that tag's notes: commit it, then tag.

## Environment

- Windows 11. The default shell is PowerShell.
- The folder is a git repository on branch `main`.

## Commands

- `cargo test`: every test of the game.
- `cargo lint`: clippy on the game and its tools with warnings as errors. It enforces the bans that keep game code deterministic.
- `cargo sim run --input "right:40 right+a:20"`: run a script headless. It prints the frames and the hash, and writes the state, the events and the replay in `out/sim`. `--get PATH` prints one field of the end state, `--events all` the events.
- `cargo sim run --input "right:40" --shot end`: the same with a ×2 PNG of the end frame in `out/sim`. `--sheet every:10` puts up to 16 frames on one sheet, and `--pick X,Y` names every draw command that wrote that pixel.
- `cargo play`: the window, to play. R resets, F12 bookmarks the frame on screen, Esc quits. It applies edits to `tuning.toml` and the asset files as they are saved. An agent that opens it gives it `--out out/test/NAME`.
- `cargo sim assets` draws every sprite and map on one sheet, `cargo sim sound NAME` writes a sound as a WAV and a picture, `cargo sim check` and `cargo sim fuzz` check runs, and `cargo sim search` finds input that reaches a goal. `cargo sim run --help` lists every flag, and the guide has the rest.
- `cargo ship`: the game for people without Rust, in `out/ship`: a zip for this machine and a zip of the web page for itch.io. `cargo ship serve` plays the web page on localhost, and `cargo ship pin` pins the engine's commit for CI. The guide's "Shipping" has the rest.
- `python ../clanker-engine/scripts/sound_pick.py "a big dog barking once" --animal dog`: an animal's sound, cut from the engine's library of recordings that are free to use and ordered by the ear; `open` gives the owner a page to click each clip and pick one; `take CLIP ASSET` puts one in the game with its credit in `CREDITS.txt`, which `cargo ship` ships. An animal is a recording, never layers or sfxr. The guide's "Sound" has the rest.
