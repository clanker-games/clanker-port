# Plan

## Status (2026-12-17)

M1 to M43 are done and tested headless (M17 on are listed below); M8 added sound, reefers, customs, the Neo-Panamax and the art pass, M9 the east berth, M10 the harbor master's board and the ULCV, M11 the truck gate and the reach stacker, M12 the railhead, M13 the warehouse, M14 a long run checking the pace, M15 three upgrades for late money, M16 smoother ships and a framed board; 429 tests pass and `cargo lint` is clean. `cargo sim run --set start=channel` opens with you on a Panamax's bridge at the channel's mouth, `--set start=turning` with you in the tug beside a Panamax off its berth; `cargo sim run --set start=basin --input "$(cat out/deep.script)" --sheet every:900 --frames 14400` (after `cargo test` writes the script) is a whole day where you board a Panamax as its pilot, bring it up the channel, take the tug and push it alongside, then unload it with the crane and the tractor. M1 to M40 are on `main` in clanker-games/clanker-port.

Not checked yet: playing any of it in the window with `cargo play` (only headless runs were possible where it was built), how the controls feel at full speed, whether a 4-minute day is too busy or too slow for a person, whether hires feel worth their wage, how the forklift's weight, the crane's swing, the ship's slow helm and the tug's push feel under real keys, and how the board reads and clicks with a real mouse. No one has heard the sounds yet.

M14, the long run, found the pace right and every day paying, and the money piling up once everything was built; M15 gave it three upgrades to buy. See below. Matthew picked the harbor master work on 2026-12-12 and asked for a warehouse with trucks or trains the same day. On 2026-12-14 he asked for a trainyard as late-game work; M41, the shunting yard, is its first piece and is done. What could follow it is listed after M41. On 2026-12-15 he asked for a training shed where each new job is learned before it is worked, the day standing still inside; that is M42, done. On 2026-12-17 he picked coal and water for the yard engine, the first of those; that is M43, done.

On 2026-12-31 he picked the menu's own look from two mockups, the box stack. `src/menu.rs` draws the menu Esc opens; `tests/menu.rs` checks it. Not seen in a real window yet.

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

### M3, the first hire: done

- Mastery 3 in a job opens hiring for it. A hire walks the pier and does the job by the same rules, with a care rating that sets how often they slip or spill.
- Built: at the end of a day, the summary lists each job with its stars and who is hired. Up and down pick a job; X hires the one person on offer for it (a name, a care rating and a day wage, the same for the same day) if the job is at 3 stars, or lets the hand go. Hires turn out the next morning in white hats and red vests.
- A hire works their job by the autopilot's plan and the same job rules as you. Care sets how often they are late to press or to let go: a late press slips a wrap or misses a catch, a late let-go spills. Wages are paid at the end of each day.
- Step in: a hire leaves a task to anyone already on it, and to you once you stand within 24 px of it. Only one worker holds the nozzle.
- Past closing (30 s), a moored boat stops waiting for fuel and stores, so a day always ends once its lines are cast off.
- Checks: `tests/crew.rs` (a pier of hires serves every boat of a day with you standing still; careless hands earn less on the same days; care 1 is never late; a late press still comes; hiring only at 3 stars; letting go; the offer is fixed per day; the save keeps the crew; stepping in).

### M4, the small quay: done

- Upgrades: a longer quay, dredging to 5 m. Coasters arrive. The forklift and lashing jobs.
- Built: the day's summary has a second page (left and right turn it) for building. The small quay ($2,500, open two mornings later) runs the port on to the right, to 640 px, and the view follows you along it. Dredging its berth to 5 m ($1,500, one morning, after the quay is bought) brings two coasters a day.
- A coaster comes alongside the quay (its lines put out by the quay's gang) with four twistlocks on its deck cargo. A light sweeps the deck; stand at a lock's mark and press Z while the light is on it. A miss costs that lock's tip and its mastery.
- Then its derrick lands 4 to 6 pallets on the apron, one at a time, waiting while the apron is taken. Climb on the forklift (Z beside it): it has weight, rolls on when let go, brakes when pushed back and only turns round once nearly stopped. Lift a pallet and set it down in a free yard slot, slowly: set down too fast and it is damaged ($80 off, no mastery). A truck takes each pallet 25 s later.
- Pay: $60 a pallet as it reaches the yard; $400 berth fee and $25 a clean lock when the coaster leaves. A coaster nobody starts on by closing gives up; well past closing the quay's gang frees what is left and the coaster sails with what is still aboard.
- Lashing and the forklift are jobs with mastery (8/24/48) and hires like the others; their hands wait on the quay.
- Rocks off the end of the pier hide the fishing boats' way in and out.
- Checks: `tests/quay.rs` (buying and building, money, mornings; no coasters before; locks only free under the light; the derrick waits; the forklift's roll, top speed, braking and turning; gentle and damaged set-downs; trucks; climbing on and off; a full crew works the pier and quay through a day on three seeds; you alone work a coaster day (it writes `out/quay.script`); a coaster nobody works gives up; overtime; the view; the anchorage; old saves load).

### M5, the port board: done

- The mouse-driven board: hires, upgrades, the day's ships.
- Built: Enter opens the port board at any time in the day, and the day waits while it is open. At the end of a day the summary shows what the day came to and each job's mastery, with two buttons: the board (Enter) and the next day (Z). The summary's pages are gone; the board does their work.
- Three tabs. Ships: every ship of the day, those in sight first, then those due (with their time), then those gone (with what they paid). A ship waiting at anchor can be called in, to come in next; the first in the queue reads Next. Crew: each job's stars, the hand hired or on offer (care, wage), Hire or Let go. Build: each project's cost and days, Build, Building or Built.
- The mouse clicks tabs, buttons, Close and the scroll arrows, and the row under the pointer is picked; the keys do the same (left and right turn the tab, up and down pick a row, Z presses its button, X or Enter close). The game draws its own arrow cursor.
- A hand hired or let go during the day comes or goes the next morning; the day's wages are for those who worked it.
- The day keeps a log of every ship gone and what it paid.
- Checks: `tests/board.rs` (the day waits; tabs by keys and clicks; the ships list and calling in; hiring mid-day; building with the mouse; the summary's buttons; scrolling; the day's log adds up to the day's earnings; the board and cursor draw; hints; a day with the board opened in it saves and adds up).

### M6, the container berth: done

- Feeders; quay crane, yard tractor. The reefer tech and the tug move to M7, where the bigger ships need them.
- Built: two new projects on the board's Build tab. The box berth ($6,000, 3 days, after the quay) adds a third screen to the port: the berth, a quay crane on rails, a lane under it and a yard of two rows, A and B. Dredge to 9 m ($4,000, 2 days, after the berth) and a feeder comes each day, with 8 to 12 boxes in six bays, each marked for row A or B.
- The quay crane: climb its ladder (`a`). Left and right run the crane along the rails, up and down move the trolley out over the ship and back over the lane. The spreader swings on its cables as you speed up and slow down, and settles by itself. `a` picks the box under it, but only when the swing is small (the outline turns yellow); `a` again sets it on the tractor if the tractor is under it, or on a free spot on the lane. A box set down while still swinging is damaged. `b` climbs down. The view follows the crane.
- The yard tractor: drives with weight like the forklift. `a` takes a box from the lane when slow, and sets it in a free slot of its row; a box in the wrong row is refused with a toast. Each box in its row pays $70 (less $120 if damaged); a truck collects it later.
- A feeder leaves when its boxes are all off and pays its $900 fee; at overtime it leaves anyway and pays for the share it got off. Two new jobs with mastery and hires: Crane driver and Trucker. The board lists the feeder on Ships, and the summary folds into shorter rows with a Boxes line.
- Checks: `tests/terminal.rs` (building in order, an older save, the swing lags and settles, no pick while swinging, setting on the tractor, damage, the row rule, a whole day unloading a feeder alone, a crew of seven, the board and summary).


### M7, deep water: done

- Pilot, tug, Panamax. Customs, the reefer tech and harbor master scheduling move to M8 with the bigger ships.
- Built: dredge the basin to 12 m ($9,000, 3 days, after dredging to 9 m). The port runs on east to the mouth of a buoyed channel (1280 px wide), with a pilot post at the channel's root and the tug's stair by the crane. Every other day a Panamax comes instead of the feeder, with one or two boxes in each of eight bays, and pays $2,400.
- The pilot: the Panamax waits at anchor at the mouth. Z at the pilot post boards it. Left is ahead, right astern, up and down the helm; it gathers way slowly, turns only while moving, slides little sideways, and the tide sets it north, harder in the channel. Touching a bank costs $300 a touch. Stop it between the yellow buoys off the berth and it is handed to the tug; a passage with no touch is clean.
- The tug: Z at the stair takes it. The arrows drive it, it is held outside the ship's hull, and pushing into the hull moves the ship: near an end it turns it, amidships it moves it straight. A breeze sets the ship off the quay. Bring it in flat and slow; against the quay faster than 5 px/s costs $400. Flat and still at the fenders, it is alongside and the crane can start. X at the stair climbs off.
- Two new jobs with mastery and hires: Pilot and Tug skipper. A Panamax not brought in by overtime leaves unpaid and counts as lost. The board lists it as Pilot or Tug while under way; the summary fits nine jobs.
- Checks: `tests/deep.rs` (the basin's order and the Panamax days, an older save, boarding at the post, the helm and the tide, a bank touch charged once and the passage not clean, the tug turning and moving the ship and held off its hull, a hard hit on the quay and a gentle berthing, taking and leaving the tug, a Panamax left at anchor all day, a whole day alone bringing one in and unloading it, a crew of nine, the board and the scene).

### M8, the big ships and the art pass

- Neo-Panamax and ULCV, sound, the look; customs, the reefer tech and scheduling from M7.
- Sound: done. Every event worth hearing names a sound in `src/sounds.rs`, made of layers in `assets/sounds.toml`: horns for ships coming in (a deep one for a Panamax), a rope thrown, caught, wrapped, slipping and parting, iron on iron for the nozzle and the locks, the twistlocks closing on a box and boxes and pallets set down, a coin for a fee, a bell for mastery and the day, a scrape for a hull on the bank or the quay. `cargo sim sound` writes each to out/sound to hear. Sounds play in the middle at their level; placing them by where they happen waits for events that carry a place.
- Reefers: done. Power points in the yard ($3000, a day, after the berth) make about a quarter of each ship's boxes reefers, with a white machinery end. Set in the yard, a reefer's light blinks red and a bar shows its cargo warming; walk up and press Z to plug it in ($40 and clean work for the new Reefer tech job). Left 45 seconds without power it spoils ($150 off), and its truck waits until it is on power or spoiled; the day does not end while one stands unplugged. You alone climb off the crane or tractor to plug one in between lifts; a hired reefer tech waits by the yard. The summary fits ten jobs. `cargo sim run --set start=reefer` opens beside an unplugged reefer. Checks: `tests/reefer.rs`.
- Customs: done. About one in seven of a Panamax's boxes comes flagged (feeders come from near ports, and none is). In the yard a flagged box has a red tape round it, and its truck waits until someone stands beside it and holds Z for two seconds; a green bar shows how far the look has got, and letting go keeps it. Each box cleared pays $30 and is clean work for the new Customs job (an Inspector, once mastered). The day does not end while one is held. You alone climb down from the crane or the tractor to inspect between lifts; the summary fits eleven jobs by moving pallets and boxes off it. `cargo sim run --set start=customs` opens beside a flagged box. Checks: `tests/customs.rs`.
- Neo-Panamax: done. Dredge on to 15 m ($16000, three days, after 12 m) and every other big ship is a Neo-Panamax: a longer, deeper hull with ten bays of two or three boxes, berthed a little east so the tug's mooring stays clear, its bays closer together so all ten lie within the crane's rails. It answers the helm and the tug at three quarters of a Panamax's rate, comes earlier in the day, and pays $4400 in full. Alone you bring it in cleanly but clear only part of it before overtime; a full crew clears it all. `cargo sim run --set start=neo --input "$(cat out/neo.script)"` (after `cargo test`) is that day alone. Checks: `tests/neo.rs`. The ULCV waits for a second deep berth.
- Scheduling: with one berth of each kind there is nothing to assign, so the harbor master's work stays as it is: the Ships tab calls a waiting ship in next, and each berth takes its ships in turn. Assigning ships and crews to berths comes with a second berth of the same kind.
- Art pass: done. A sheet of every start was looked at; the Build tab's costs moved right so "Dredge to 15 m" no longer runs into its price. Nothing else looked wrong at 320 by 180.

### M9, the east berth: done

- A second deep berth, so there is something to manage. Build it on the board: "East berth" ($24,000, 4 days, after dredging to 12 m). It is cut into the channel's south side east of the box berth, with its own quay crane, lane, two yard rows and tractor, laid out like the box berth. The port runs on to 1600 px and the channel's mouth moves out east with it.
- From then ships wait their turn at the outer anchorage off the mouth (off screen; the board lists them). Each day brings a big ship (a Panamax, or a Neo-Panamax on the days it would be one) and three feeders. Each goes to a free berth as soon as there is one, the box berth (west) first. Only one big ship moves in the channel at a time: one comes in once the last is alongside and none is leaving. A feeder for the east berth waits while a big ship is passing it, and a big ship for the box berth while a feeder crosses to or from the east berth.
- A ship at the east berth narrows the channel: a ship for the box berth has to pass it on the north side. Touching it costs what a bank does. A big ship leaving the box berth backs out north first, then runs out along the north side.
- The crane and the tractor at each berth are their own: a second crane driver and a second trucker can be hired for the east berth (the Crew tab has a row for each). You work either berth; a hire works the berth they were hired for. The reefer tech and the inspector work both yards.
- Checks: `tests/east.rs` (building it after 12 m; the anchorage, dispatch to both berths and ships turned away at the end of overtime; one big ship on the channel and the feeders' waits; the pilot passing a ship at the east berth, and touching it; your climbing and driving the east crane; east hands on the Crew tab; a big ship brought to the east berth and unloaded there by a crew; a day worked by a crew at both berths, and its save). `tests/world.rs` draws the four new starts. Four days in a row with a crew, with and without Neo-Panamaxes, touched no bank and lost no ship.
- Starts: `east` (the morning it opens, on its quay), `east_busy` (a feeder at each berth and a Panamax at anchor, you at the east crane), `east_passing` (you piloting a Panamax past a feeder at the east berth) and `east_crew` (a day with every hand at both berths).

### M10, the harbor master: done

- The Ships tab is where the harbor master works: each ship at the outer anchorage shows when it wants a berth by, and its berth button cycles Auto, West, East. Picking a berth also calls that ship in next, and it then waits for that berth even if the other comes free.
- Ships are expected: each has a window of 30 s from when it anchors. One kept past its window pays 5% less for every 10 s more, at most half; the board shows it as Late in red, with the cut.
- The Crew tab moves your crane driver or trucker to the other berth from the next day, when only one of that job is hired.
- The ULCV: build the Megaberth on the board ($40,000, 5 days, after the east berth and 15 m), which dredges the east berth to 17 m. Every third big ship is then a ULCV: twelve bays of two or three boxes, packed close so all twelve lie within the east crane's rails, $6600 in full. It goes only to the east berth, and only while no big ship lies at the box berth; while it is in, no big ship goes to the box berth, as it fills the channel.
- Checks: `tests/harbor.rs` (the board's windows and late rows, picking a berth, the late pay cut, moving a hand, the Megaberth and where the ULCV may go, a ULCV brought in and unloaded by a crew). `tests/world.rs` draws the three new starts.
- Starts: `anchorage` (the board open on two ships at anchor, one late), `ulcv` (a ULCV due, you at the east pilot post) and `ulcv_crew` (a ULCV's day with a full crew at both berths, you on the east quay).

### M11, the truck gate: done

- Build the truck gate on the board ($8000, 2 days, after the box berth). The port then runs down past the yards: a strip of land with five truck bays under each berth's yard, a road along the bottom and a gate house. Once you walk or drive below the yard, the view follows you down; up on the quay it is as before.
- With the gate open, boxes no longer leave the yard by themselves. A truck comes through the gate every 5 s while there are boxes in the yard for it (none for a box customs holds), and parks in a free bay. It waits 60 s; nobody loads it and it leaves empty. A yard nobody empties fills, and the tractor has nowhere to put the next box.
- The reach stacker is parked by the bays: climb on with Z. It drives like the tractor, with weight. Nearly stopped, Z lifts a box off the yard or sets the one on its arms on a waiting truck, or back in a free slot of its row; X climbs off. Each box on a truck pays $30 (box pay on stacking is as before). Loaded within 25 s of the truck parking earns stacker mastery.
- Each berth has its own stacker and bays. Master the stacker and hire a driver for it, and with the east berth open a second for the east (the Crew tab's "Stacker E").
- Checks: `tests/gate.rs` (building it and the stacker job, lifting and loading for the fee, too fast to lift and the customs hold, a truck leaving empty and the yard keeping its boxes, trucks one at a time for the boxes there are, the view following you down, the east stacker hire, a day with the gate and a full crew at both berths, and its save). `tests/world.rs` draws the three new starts.
- Starts: `gate` (two trucks waiting, six boxes in the yard, you by the stacker), `stacker` (you on the stacker with a box, heading for the bays) and `gate_crew` (a day with the gate and a hand at every job, both berths).

### M12, the railhead: done

- Build the railhead on the board ($12000, 3 days, after the truck gate). A siding runs along the port's back edge below the road, and a second beside it once the east berth is open: the west berth's trains use the first, the east berth's the second. The land, the stacker's ground and your walk reach down to the tracks, and the view follows.
- With the railhead built, about 4 in 10 boxes the crane lifts are marked for rail: a dark tag with a white track across the box's middle. Trucks come only for the others.
- A train calls at each berth's siding a few times a day: first at 15% of the day (the east berth's a little later), then 60 s after the last one left. It runs in, stands 45 s with six empty wagons, and leaves when its time is up or its wagons are full, paying $40 a box it carries (a damaged one $40 less half the damage cost). No train comes after closing.
- The reach stacker loads it: lift a rail box from the yard, drive down to an empty wagon and set it on with Z, nearly stopped. A rail box will not go on a truck, nor a road box on a wagon ("That box goes by train."). With no train in, set a rail box back in its row. Each box on a wagon counts toward stacker mastery; a hired driver serves the train before the trucks.
- Checks: `tests/rail.rs` (building it after the gate, setting a rail box on a wagon and the pay as the train leaves, the wrong way refused both ways, trucks only for road boxes, a train running in to its mark, the view down to the sidings and the drawing, a hand setting a rail box back with no train in, and a day with both berths and a full crew sending boxes by road and rail, and its save). `tests/world.rs` draws the two new starts.
- Starts: `rail` (a train standing with two wagons loaded, you on the stacker with a rail box by an empty wagon) and `rail_crew` (a day with the gate, the railhead and a hand at every job, both berths).

### M13, the warehouse: done

- Build the warehouse on the board ($6000, 2 days, after the truck gate, whose road reaches it). It stands south of the small quay's yard, by the road: a red-roofed shed with its door on the east wall and a dock along the road. A board on its roof shows how many of its 12 places are full.
- With the warehouse open, the quay's yard no longer empties itself. The forklift lifts a pallet from the yard (or straight off the apron) and sets it in at the door with Z, nearly stopped; it can drive down to the door, but not through the shed's walls. A pallet straight off the apron is paid for as it goes in, as it would be in the yard. A full warehouse takes no more ("The warehouse is full.").
- While pallets are inside, a truck comes along the road to the dock, 15 s after the last one left. The warehouse's hands load it a pallet every 3 s, up to 4, and it leaves when full or the warehouse is empty, paying $20 a pallet. What is inside at the end of the day goes overnight, unpaid.
- A hired forklift driver takes the apron's pallet first, then the yard's in to the warehouse while it has room.
- Checks: `tests/warehouse.rs` (building it after the gate, setting a pallet in at the door, a pallet off the apron paid as it goes in, the yard keeping its pallets, a dock truck loading and paying, a full warehouse, the walls and the view, a hand taking the yard's pallets in, and a day of coasters with a crew, and its save). `tests/world.rs` draws the two new starts.
- Starts: `warehouse` (three pallets inside, two in the yard, you on the forklift with a pallet by the door, a truck due) and `warehouse_crew` (a day of coasters with the warehouse and a hand at each of the quay's jobs).

### M14, a long run: done

- A headless run of 40 days (44 since M15) from the first morning: the autopilot does every job well, and each evening the owner hires a hand for each mastered job nobody does yet (while the money covers four days' wages) and starts the board's next project once it can pay for it and keep $1000.
- What it found, with today's tuning: every day pays, wages and all (about $1100 a day at first, $4000 by the third week, $12000 with both deep berths). The small quay comes on day 3, the box berth on day 7, the truck gate on day 13, the east berth on day 27 and the Megaberth, last, on day 32. Nothing needed retuning.
- What it shows next: once the board is done, the money piles up (over $100000 by day 40) with nothing left to buy. A later milestone could give it somewhere to go.
- Checks: `tests/progress.rs` (no day loses money or ends in debt; the small quay by day 4, the box berth in days 5 to 12, the Megaberth in days 22 to 38, everything built and a hand at every job, both berths, by day 40 (since M15, the upgrades too by day 44); `--nocapture` prints the day-by-day log).

### M15, upgrades: done

- Three upgrades at the bottom of the board's build list, each after what it improves: fast hoists ($18000, 2 days, after the box berth: each crane's hoist holds it still for 60% of the time), long trains ($14000, 2 days, after the railhead: trains bring ten wagons, not six) and a big warehouse ($9000, 2 days, after the warehouse: 24 places, not 12, with the roof board showing them all). Each works from the morning after it is done, on both berths.
- In the long run the owner buys them on days 37, 39 and 41, after the Megaberth. The money still piles up after (about $117000 by day 44), so more upgrades, or something else to spend on, could follow.
- Checks: `tests/upgrades.rs` (each after what it improves, listed last; open the next morning and kept in a save; the shorter hoist; a long train standing with all its wagons and running clear as it leaves; the big warehouse taking more and drawing a pip a place). `tests/progress.rs` now runs 44 days and checks the upgrades are bought. `tests/world.rs` draws the new start.
- Start: `long_train` (the railhead with long trains: a ten-wagon train standing, you on the stacker with a rail box, $30000 in hand for the other upgrades).

### M16, smoother ships and a framed board: done

- The four box ships (feeder, Panamax, Neo-Panamax, ULCV) have `rotsprite 64` in their art: the engine builds 64 turned copies of each when the assets load, and a turning ship is drawn at the nearest, every 5.6°, with smooth edges instead of the jagged steps of a plain turn. Its bridge, its boxes and its wake go by the copy's angle, so they stay on the drawn deck. Loading takes about a second longer.
- The port board has a frame (dark iron outside, a lit line in), a title band, a shadow, and a yellow mark on the picked row. The top bar has an edge and a thin bar under it that fills as the day goes; the ship bars and the hint bar have edges too; a toast has a frame and a shadow.
- Not changed: the crane, which reads well enough from above in the new pictures, and the summary.
- Checks: `tests/look.rs` (the drawn angle is a step and the nearest one; a turning ship's bridge sits on its drawn hull).

### M17, weather: done

- Each day has weather, the same for the same day: clear most days, windy about one in five, foggy about one in seven. The first three days are always clear. The top bar names a windy or foggy day once the box berth is open, the morning's toast says what it means, and the evening summary says "NEXT WIND" or "NEXT FOG" when tomorrow is not clear.
- Wind: gusts push the cranes' spreaders to and fro, one way then the other every 7 s, by up to about 2 px, under the 3 px a box can be picked or set down at, so it is harder but never stuck. The tide sets a big ship 1.6 times as hard in the channel. Streaks blow across the water.
- Fog: big ships keep to 60% of their top speed under the pilot (and so turn more slowly), a horn sounds out in the channel at daybreak, and a pale veil covers all but a circle 64 px round you, or round what you drive.
- The 44-day run sees its weather days too and still pays every day.
- Checks: `tests/weather.rs` (calm first days, each day's weather the same and about the shares above; the morning sets both berths' weather, horn and toast; wind swings a still spreader but not past the set-down limit; wind sets a ship harder; fog caps the speed; fog covers the view but for you; streaks and the top bar's word; the summary's forecast). `tests/world.rs` draws the new starts.
- Starts: `windy` (the crane with a box on a windy day) and `foggy` (piloting a Panamax up the channel in fog).

### M18, shipping-line contracts: done

- Once the east berth is open, each morning with no contract running a shipping line (Ardent Line, Blue Anchor and others) offers one at the top of the Ships tab: from tomorrow, for 1 to 3 days, send every ship in from the outer anchorage within its window. Z on the row (the "Take" button) takes it.
- Kept to the end of its last day, it pays $2500 a day it covered, with the day's earnings. A ship sent in late, or left at anchor when overtime ends, breaks it at once and costs $2000 ("Contract lost."). The row then shows how it ended until the next morning, when a fresh offer comes.
- In the long run, taking every offer from day 31, a good hand keeps two and loses three: it is a real bet on how well the day goes, not free money.
- Checks: `tests/contracts.rs` (offer, take from tomorrow, kept or lost; the Ships tab's row and Z; a late ship breaking it for the forfeit; ships on time keeping it and the last evening paying; ships left at anchor; none before the east berth). `tests/progress.rs` now takes each contract and checks some are settled.
- Start: `contract` (the anchorage with the board open and an offer at the top).

### M19, weather on the pier: done

- The weather now comes from day 4 on whatever is built, not only once the box berth is open: the top bar names it, the morning toast says what it means on the pier ("Windy: lines blow wide.", "Fog on the water."), the horn sounds, and the summary forecasts tomorrow.
- Wind on the pier: a heaving line is blown up to 14 px east of you as it flies, so you step after it to catch it, and the wrap meter's good band is 70% as wide. Fog on the pier only veils the view.
- Checks: `tests/weather.rs` adds a line blown east in the wind and not in a calm, the narrower band, and fog and streaks drawn on the pier.
- Starts: `pier_wind` (lines waiting on a windy day) and `pier_fog` (a boat moored in fog).

### M20, evening and floodlights: done

- From 70% of the working day (about 14:25 on the port clock) the light goes: warm by closing, blue by the end of overtime, by the engine's light layer, so the HUD stays unlit.
- The port's lamps come up as it gets dark: the street lamps on the pier and the small quay, the pump's, the one over the shed door, each crane's cab, and a lantern round you or what you drive.
- Floodlights ($7000, a day, after the quay; listed with the upgrades): masts on the pier, the quay and each box berth's apron that light the ground round them after dusk, and overtime of 60 s in place of 30, so a boat, a coaster or a big ship has longer to be finished after closing.
- Build toasts for plural names now read "are ready" ("Floodlights are ready!", "Fast hoists are ready!").
- Checks: `tests/dusk.rs`, 5 tests: the light going and its colors, the lamps on at dusk and off in the day, the water darker at night and the top bar the same, floodlights after the quay and last on the Build tab, the masts and only the floodlights in view lit, a moored boat still worked past the day's own overtime under floodlights.
- Starts: `dusk` (a moored boat just before closing), `night_pier` (the same in overtime under floodlights) and `night_yard` (the crane late in overtime under floodlights).

### M21, weather at the quay: done

- Wind at the small quay: the lashing light counts as on a lock over 70% of the calm width, as the wrap band does, so a lasher has to time each press closer. The hands' autopilot times to the narrower band.
- Fog at the quay: coasters come in and go out at 60% of their speed, as big ships do in the channel.
- Checks: `tests/weather.rs` adds a press just inside the calm band that frees a lock on a calm day and misses on a windy one, and a coaster's speed in fog.

### M22, the port's reputation: done

- The port has a name among skippers and lines, shown as five stars on the port board's title. It starts at three, and each evening moves a fifth of the way toward the share of the day's vessels that were worked and paid (boats, coasters, feeders and big ships alike). A week of every vessel paid takes a new port to five stars; one lost in five holds it at four.
- A good name brings trade: the pier's boats come up to a fifth closer together at five stars and up to 30% further apart at none, another coaster comes each day from four stars, and another feeder joins the outer anchorage at five.
- A toast and a coin when the stars change ("Word gets round: 4 stars.", "Your name slips: 2 stars."). Kept in the save; an older save starts at three stars.
- Checks: `tests/reputation.rs`, 5 tests: the stars, the evening's move, the day's end with its toast and the save, the extra boats, coaster and feeder, and the board's stars. The 44-day run logs the stars each evening: three on day 1, four by day 2, five by day 7 under the autopilot.

### M23, vessels' lights at night: done

- Once the light goes, every vessel shows its lights: a masthead light on each pier boat, coaster and the tug, and a light on the bridge and one at the bow of each feeder and big ship, at either berth or out on the channel. Each glows in the light layer and the lamp itself burns bright once it is properly dark, so ships read at night even away from the floodlights.
- Checks: `tests/dusk.rs` adds a test: no lights by day, the moored boat's masthead at closing, and two lights per box ship in the late yard, each with its bright lamp.
- Pictures: `shots-m23/night_pier.png`, `shots-m23/night_yard.png`.

### M24, rail haulage deals: done

- Once the railhead is built, each morning with no deal running a rail freight firm offers one on the Ships tab, a "Rail" row under the line's contract: from tomorrow, put at least 2 to 4 boxes on the trains each day for 2 or 3 days, for $150 a box a day paid at the end of the last. A day that rails fewer breaks it for $600. Z takes it; the row then shows the day's boxes against the deal's.
- Toasts: "From tomorrow: 4 boxes a day by rail.", "Too few boxes by rail. -$600", "Haulage deal kept! +$1800", with a coin when kept. Kept in the save; an older save starts with none.
- Checks: `tests/freight.rs`, 5 tests: the offer, taking it from tomorrow, kept and lost; the Ships tab's row and Z; the last day's bonus and a short day's forfeit in play; none before the railhead. The 44-day run takes each deal offered: the early ones, with one berth's trains, are lost, and most are kept once the east berth is open.
- Start: `freight` (the railhead with a deal on offer, the board open). Picture: `shots-m24/ships-tab.png`.

### M25, the line's own ships: done

- A 44-day run showed shipping-line contracts were lost every time late in the game: with five stars a ship anchors about every minute and a berth takes longer than that, so some ship always waited past its 30 s window.
- A contract now covers the line's own ships only: the first to anchor each day and every other one after it. Their names show in yellow on the Ships tab, with the line named under them ("Ardent Line's. Berth it by 10:42."). The line books ahead, so its ships give 75 s at anchor in place of 30, and other ships late or left at anchor no longer break it. Calling the line's ships in first (the Ships tab's pick) is how to keep one.
- The offer reads "Its ships on time, 2 days. -$2000"; taking it, "From tomorrow: the line's ships on time."
- Checks: `tests/contracts.rs` now has 8 tests: which ships are the line's, their longer window and marked row, and calling the line's ship in ahead of a late one of another line's. The 44-day run calls the line's ships in first and keeps 4 contracts to 1 lost.
- Start: `line_ships`. Picture: `shots-m25/line-ships.png`.

### M26, the whole port to try: done

- Matthew can't play every milestone from day 1 before Monday, so `full_port` starts a fresh, clear morning (the first from day 31) with every project built, every job mastered and ready to hire but nobody hired, five stars, $40000, and the day's line contract and haulage deal on offer.
- `docs/try-it.md`: how to run the window, the keys, and how to start at any moment by setting `start` in `tuning.toml` and pressing R, with the useful starts grouped by milestone. The comment over `start` in `tuning.toml` now points there instead of listing only the early starts.
- Checks: `tests/full_port.rs`, 2 tests: the start is a working morning with everything built, offers made and ships due, and a whole day there played alone still pays.
- Picture: `shots-m26/full_port.png`.

### M27, the board's Day tab: done

- At the grown port the evening summary lists twelve jobs and keeps only two rows of figures; its code spoke of a Day tab that did not exist. The port board now has it, after Build: the day so far, or at its end, in full. Boats served and lost; coasters, pallets in the yard and trucked from the warehouse once the quay is open; ships worked and lost and boxes in the yard once the box berth is; boxes out by road and rail once the gate is; earned, wages, building; mishaps when there were any; and the port's stars.
- Read only: the rows have no buttons. Left and right still turn the tabs, now four.
- Checks: `tests/board.rs` turns through four tabs, checks every tab's hint fits, and adds a test of the Day tab's rows at the pier alone and at the full port, each column clear of the next.
- Picture: `shots-m27/day-tab.png`.

### M28, the evening summary at a grown port: done

- With ten jobs or more the summary had dropped most of its figures to fit the mastery list. The list now goes in two columns, each job's name with its level as marks (green if it rose that day, the name green if the job is hired), so the figures stay: boats served and lost, earned and wages, pallets and boxes, boxes out by road and rail once the gate is built, building, and the weather's lines parted.
- Checks: `tests/full_port.rs` plays the full port's day to its summary and checks every figure row is there and every job is listed once, inside the panel and above its buttons.
- Picture: `shots-m28/summary.png`.

### M29, hands who learn on the job: done

- Until now a hand's care never changed, so letting one go for the next day's offer cost nothing. Now each day a hand works makes them a little steadier (care +1%, up to 97%), on the wage they were hired at. The Crew tab says how many days each has been here, and "as steady as any" once they reach the top.
- Old saves load with every hand at 0 days.
- Tuning: `[crew] learn` and `care_top`.
- Checks: `tests/crew.rs`, 2 tests: care rises by `learn` each day worked up to `care_top` and the wage stays; a whole day worked to its summary counts for every hand, and the Crew tab says so in a line that fits.
- Picture: `shots-m29/crew-tab.png`.

### M30, the bunker barge: done

- A new small job from the design's list. Once the basin is dredged, the Build tab offers a bunker barge ($5,000, 2 days). It lies at a mooring off the quay's east end. Some ships alongside either deep berth want fuel and show a yellow flag on their seaward side (and FUEL on the ship's bar). Board the barge at its stair, steer it to the flag, stop and hold Z until the bar fills: the ship pays $160 and waits for you while you pump. One load fuels one ship; the barge fills again at its mooring. Coming in fast bumps the hull and costs $120.
- Bunker is a 13th job with its own mastery, and a barge hand can be hired: they fuel each wanting ship, go home to fill, and step off if they have other jobs. The Day tab counts ships fuelled.
- Old saves load with no barge and the new job unmastered.
- Tuning: `[bunker]`, `[build] bunker_cost` and `bunker_days`, `[mastery] bunker`.
- Checks: `tests/bunker.rs`, 8 tests: built only after dredging, about 60% of ships want fuel, a whole fuelling by hand (paid, mastered, refilled, climbing off), letting go and moving off, a fuelled ship waiting and an unfuelled one not, a hard bump, boarding only at the mooring, and a hired hand fuelling a ship alone.
- Pictures: `shots-m30/bunker_pumping.png`, `shots-m30/bunker_crew.png`.

### M31, the fitter: done

- The design's maintenance job. From day 4, on about 3 days in 10, a quay crane breaks down once, somewhere in the middle of the day and never with a box on its spreader. It stops where it is: whoever is in the cab can only climb down, and a red light blinks at the cab. At the foot of its ladder a gauge's needle sweeps across; press Z with the needle in the green three times to fix it. A press out of the green wastes a part ($40) and starts the sweep again. Each crane, at either berth, has its own days.
- Fitter is a 14th job, there from the box berth on, with its own mastery for fixes with no part wasted. A hired fitter walks to a broken crane and fixes it; a hired crane driver climbs down for them. The Day tab counts cranes fixed.
- Tuning: `[repair]`, `[mastery] fitter`.
- Checks: `tests/repair.rs`, 6 tests: which days cranes break and when, three presses in the green, a press out of it, a broken crane in the cab, never breaking with a box hanging and once a day, and a day where the crane breaks and a hired fitter fixes it with every ship still worked.
- Picture: `shots-m31/broken_crane.png`.

### M32, a roomier port: done

- Matthew asked for the port to be spread out further down. Everything below the quay edge is stretched down by a third (`layout::SPREAD`, 1.35): more room between the quay and the pier's shed, the crane's lane and the yard rows, the yard and the truck bays, the bays and the road, and the road and the rail siding. Buildings, ships and vehicles keep their size; only the space between them grows. The crane's legs are longer to reach the lower rails.
- The view now scrolls up and down to follow you everywhere, not only once the truck gate is built, so the land below the first screen is always in reach.
- The crane's trolley speeds up a little quicker (`trolley_accel` 90 to 100) so a full crew still clears a Neo-Panamax in a day over the longer lift to the lane.
- Checks: the existing 245 tests, moved to the new layout.
- Pictures: `shots-m32/` (pier, feeder, gate, rail, full port).

### M33, gate checks: done

- An upgrade after the truck gate, $3000. Every truck then stops at the barrier and shows a pass. At the gate house its plate shows over the cab and its pass on a card; about 1 in 5 is forged, one letter off. Z waves the truck in, X turns it away. A good pass waved in pays $15; a forged one turned away pays $40 from the line; a forged one waved in takes a box and costs $200 when it drives off with it; a good one turned away goes off empty. A truck left a minute at the barrier gives up. Both berths' gates work the same.
- Gate clerk is a 15th job, there once the checks are built, with its own mastery for passes rightly called. A hired clerk waits by the gate house and checks every truck. The Day tab counts passes checked and forged ones caught.
- Tuning: `[checks]`, `[build] checks_cost`/`checks_days`, `[mastery] clerk`.
- Checks: `tests/checks.rs`, 10 tests: forged passes one letter off, the checks after the gate, no passes without them, the queue at the barrier, each of the four calls, a truck giving up, and a day with a hired clerk calling every pass rightly.
- Picture: `shots-m33/gate_checks.png`.

### M34, yard fires: done

- From day 6, on about 1 day in 4, a box in a berth's yard catches fire somewhere between a quarter and two thirds of the way through the day. Flames and smoke pour off it and a bar shows how far it has burnt. While it burns, no truck, stacker or train takes it.
- A red cabinet at the yard's west end holds an extinguisher: Z takes it, Z held beside the burning box sprays it out in 3 s, X puts it back. Left 50 s, the box and its cargo are lost and the line charges $300.
- Fire warden is a 16th job, there once the box berth is open, mastered by fires put out before they are half burnt (1, 3, 6). A hired warden waits by the cabinet and runs to any fire. The Day tab counts fires out and boxes lost.
- Tuning: `[fire]`, `[mastery] fire`.
- Checks: `tests/fire.rs`, 9 tests: which days and when, the cabinet, spraying it out with credit, too far to reach, burning out and the charge, no truck takes it, one fire a day, the autopilot, and a day with a hired warden.
- Pictures: `shots-m34/yard_fire.png`, `shots-m34/spraying.png`.

### M35, goals: done

- A ladder of 21 goals from the first rope to the whole port built, worked one at a time: tie off a boat, fuel one, hand up stores, hire a hand, build the quay, free a coaster's locks, yard pallets, build the box berth, crane and row boxes, earn 4 stars, open the basin, pilot and tug a Panamax, build the gate, load trucks, build the east berth, hire 10 hands, dredge for the ULCV, earn 5 stars, build it all.
- Each is a check on the port as it stands (its mastery counts, what is built, the crew, the stars), so a goal already met when it comes up is ticked off at once. Meeting one pays a bonus, $50 at the start up to $10,000 for the last, with a toast; one goal a step, and none while the board is open or the day is over.
- The port board has a fifth tab, Goals: those met ticked, the current one with how far along it is, the rest dim, and a line on how to meet the picked one. The tabs are narrower to fit. While the pier is quiet the hint line names the next goal.
- Goals met are kept in the port, so a save keeps them.
- Checks: `tests/goals.rs`, 9 tests: names and lines fit, the first goal and the pier's hint, the first visits meeting the first three, a goal already met ticked at once, none while the board is open, progress from the port's records, the Goals tab's rows, the tab order, and a save.
- Pictures: `shots-m35/goals_tab.png`, `shots-m35/pier_goal.png`.

### M36, a car ferry: done

- A Ferry ramp on the Build tab once the quay is built ($5,000, two days): a steel landing at the pier's west end and a car park of six bays beside the pump. A car ferry then calls twice a day, comes in from the north stern first and lowers its ramp.
- Its three to five cars roll onto the ramp one at a time. Z at the ramp's foot gets you in; the arrows drive; Z in a free bay parks it, $15, and $5 more for one square in its bay, nose in, which also counts for the new job. Owners fetch their cars after a minute or so, freeing the bay.
- Cleared within 35 seconds of docking, the ferry pays $60 and a $40 bonus as it leaves; left a minute, its own crew drives the rest off and it pays the $60 only. The day waits for the ferry to go.
- A new job, the car driver: mastered by neat parking, hired like the rest. The Day tab and the evening summary count the cars.
- The long run now buys the ramp too, so it runs 46 days to finish the board.
- Checks: `tests/ferry.rs`, 13 tests: what the ramp needs and brings, two calls a day, none without it, getting in, a neat car and a crooked one, a taken bay, staying on the pier, the quick turnaround, the ferry's crew, owners fetching cars, a hired car driver's day, and a save.
- Pictures: `shots-m36/ferry_docked.png`, `shots-m36/driving.png`, `shots-m36/ferry_crew.png`.

### M37, a fish market: done

- A Fish market on the Build tab ($1,500, one day, nothing needed first): a striped stall on the pier road between the shed and the pump.
- Once it is built, about three fishing boats in five come in with two to four crates of fish. The jobs bar shows FISH; crates sit on deck by the hatch and a yellow mark shows where to stand.
- With the boat tied off, Z at the hatch takes a crate; Z at the stall's counter sells it for $6, $2 more if it took under 6 seconds. X at the hatch puts it back. A boat is not done, and will not cast off, until its hold is empty (unless it settled past closing).
- A new job, the fish porter: mastered by fresh crates, hired like the rest. The Day tab counts the crates.
- The long run buys the market after the ferry, so it now runs 48 days to finish the board.
- Checks: `tests/market.rs`, 11 tests: what the stall brings, taking a crate, a fresh sale and a slow one, putting one back, Z in the wrong place, the boat waiting on its hold, no fish without the market, a hired porter's day, the drawing, and a crate dropped at day's end.
- Pictures: `shots-m37/hatch.png`, `shots-m37/carrying.png`, `shots-m37/porter.png`.

### M38, a welcome card: done

- A new game opens with a card over the pier: the game's name, the four keys, and what the game is about. It goes as soon as you walk, after 20 seconds standing still, or when the board opens; no scenario start shows it, and the game runs on underneath it.
- Checks: `tests/welcome.rs`, 5 tests.
- Picture: `shots-m38/welcome.png`.

### M39, storm days: done

- From day 8, about one day in ten is a storm (taken from the clear days): windy all day, as on a windy day, and once, between 30% and 60% of the way through, a squall.
- The squall is called 25 seconds before it comes ("Storm coming! Double the lines.") and the sky darkens. Z at a bollard with a fast line then doubles it up: a second, yellow line beside it, and the bollard's mark goes. For the 40 seconds it blows there is rain, no boat comes in to the pier (they wait at anchor without losing patience) and none casts off; a single line strains in the gusts whatever the tide and parts after 12 seconds. A doubled line still feels the tide and still wants easing.
- The linesman doubles the lines first when a storm is near, and does not try to cast off while it blows.
- Checks: `tests/storm.rs`, 9 tests: which days, the squall's timing, doubling, doubled lines holding, single lines parting, no cast-off in the storm, boats waiting at anchor, a crew's storm day, and the darker sky.
- Pictures: `shots-m39/called.png`, `shots-m39/line_parted.png`, `shots-m39/doubled.png` (the stern doubled in the rain; the bow parted on the tide, not eased).

### M40, yacht moorings and the launch: done

- A new project, Yacht moorings ($3,000, 2 days, nothing needed first): three red buoys in the water west of the pier's berth and a stair down the pier's face with a small launch at its foot. It opens a new job, the boatman.
- Yachts come to free buoys through the day (the first 25 seconds in, then about every 60, not during a squall or after closing). Each owner wants a ride ashore, stays 20 to 45 seconds, then waits at the stair for a ride back; back aboard, the yacht sails away north.
- Z at the stair takes the launch; the arrows drive it, kept to its patch of water; X at the stair steps off. Slow beside someone waiting (alongside a yacht's stern, or at the stair), Z takes them aboard; slow at their stop, Z lets them off for $12, $6 more if they were picked up within 15 seconds. A yellow box marks the next stop. Boatman mastery at 4, 12 and 24 rides.
- At the end of overtime anyone still waiting or ashore is counted as missed and every yacht leaves. The Day tab has a Launch row (rides, missed).
- The evening summary's two job columns sit a pixel closer with 19 jobs; the long run now goes 50 days.
- Checks: `tests/launch.rs`, 13 tests: the project, driving and the water's edge, a ride ashore with a tip, no tip after a wait, too far or too fast, a ride back out and the yacht leaving, stepping on and off, yachts to free buoys, none without the moorings, a hired boatman's day, missed owners at day end, and the drawing.
- Pictures: `shots-m40/pickup.png` (you in the launch, the yacht's owner marked), `shots-m40/ride.png` (the boatman running an owner to the stair), `shots-m40/summary.png` (the full port's evening with 19 jobs).

### M41, the shunting yard: done

- Matthew asked on 2026-12-14 for a trainyard down below as late-game work: fixing the train, coal and water, rearranging the cars, a turntable for parking. M41 is its first piece, the yard and its engine alone, because sorting wagons is the one job in that list the game has nothing like yet. The rest could follow it (see "After M41" below).
- A new project, Shunting yard ($30,000, 4 days, after the railhead). The yard lies on the sidings' own lines: west of the points at x 560 the box siding's track is the lead, the engine's spur curves up to it from the west, the east siding starts at the points (once the east berth is open), and a holding track drops from the points to run east along the bottom to a buffer stop. A signal by the points lights the track they are set for, and a yellow board marks each siding's mark. The port's engine is an old green tank engine. Mainline trains are drawn as before.
- With the yard, no train runs in by itself. When a berth's train is due, a goods train brings a rake down the lead, once the lead is clear and the engine is on its spur, leaves it and runs back out: the berth's wagons and two more (8, or 12 with long trains) and 2 or 3 vans and tanks, in an order fixed by the day. Each drop takes on whatever stands on the holding track.
- The shunter: Z at the engine's step climbs on, X climbs off once it has stopped. Left and right drive, slower to pull with wagons on; it couples to what it meets. Up and down throw the points (a lever: once a press, never with a wagon over them). Z lets the front wagon go at the engine's speed, and it rolls on by itself, slowing, into the set track and buffers up. A wagon or the engine meeting others faster than 20 px/s is a rough shunt, $60 and not clean.
- Each wagon is judged when it comes to rest clear of the points: $25 and a clean wagon on its right track (flats to the berth's siding, vans and tanks to the holding track), nothing on the wrong one. A wagon stopped on the points is pushed on.
- Delivering: the engine couples to the flats on a siding and pushes them to the mark; stopped there, the cut is set and becomes the berth's train. A cut stands 80 s, longer than a train's 45, because its engine has to come for it; then the mainline engine backs on from the east and takes it, paying for the boxes as before. The berth's next rake is due 30 s after it leaves.
- A rake nobody has touched 90 s after its drop is taken by the railway's crew, who set its flats as the cut 25 s later, unpaid. No rake comes after closing; at the day's end the yard is cleared.
- Shunter is the 20th job, there once the yard is built, mastered by clean wagons (12, 36, 72). A hired shunter waits by the engine and works by the autopilot's plan: couple, set the points for the front wagon, push and let it go at a speed worked out from where it must stop, back off, and push the flats to the mark. The Day tab has a Yard row (sorted, rough); the evening summary fits 20 jobs, ten a column. The view shows the whole yard while you drive. The hint line says what to do next; a gauge over the engine turns red above 20 px/s.
- Sounds: whistle (a rake coming, a cut set), chuff, buffers, buffers_hard, points, in `assets/sounds.toml`. Sprites: `tank_engine`, `van`, `tank_wagon` from `art/make_art.py`.
- Old saves load with no yard. The last goal counts the yard among all projects. The long run buys it after the Megaberth (day 42) and now runs 56 days, the three upgrades after it taking the extra days; every day still pays.
- Code: `shunt`, `shunt_scene`, `layout::shunt`, the shunter's plan in `autopilot`; `gate` stands and fetches a cut. Tuning: `[shunt]`, `[build] shunt_cost` and `shunt_days`, `[mastery] shunter`.
- Checks: `tests/shunt.rs`, 16 tests: built after the railhead and saved; no train runs in, a rake dropped instead and no second while its flats are in; a rake the same for the same day; long trains' longer rakes; the engine's weight and gentle coupling; the points; a wagon rolling in and buffering up; a rough shunt charged once; a wagon stopped on the points and pushed on; the wrong tracks; a rake sorted by the autopilot, its cut set, loaded and taken; the railway's crew; a rake waiting for the lead and the engine; climbing on and off; the view and the drawing; a day with a crew at both berths and its save. `tests/world.rs` draws the new starts; `tests/progress.rs` buys the yard.
- Starts: `shunt` and `shunt_crew`, in `docs/try-it.md`.
- Pictures: `out/shots-m41/sorting.png` (letting a tank go for the holding track), `out/shots-m41/cut.png` (the cut set at the box siding's mark), `out/shots-m41/summary.png` (the full port's evening with 20 jobs).
- Settled while building (`docs/design.md`): the lead is the box siding's line west of the points, long enough for a 15-wagon rake; through wagons pay the same as flats; on a full day the crew start and a hired shunter sorts both berths' rakes with no help from the railway's crew.
After M41, each its own milestone if the yard plays well:

- Coal and water: the engine's fire burns down as it works and it goes slower on a low fire. A stop at the coal stage and the water crane is time out of a busy day, the engine's upkeep and not a job of its own, so it does not repeat the fuel pump.
- The turntable and the engine shed: hold to turn, let go as the rails line up; the engine is put away facing out each evening. Part of the shunter's work, not a separate hire.
- The wheel tapper: walk a rake and tap each wheel, and find the one that rings dull (with a mark to see as well as a note to hear) before the train leaves with a hot box. The yard's second job, or the fitter's work extended to the railway.
- Harder rakes: one rake for both berths (a three-way sort), vans for the warehouse's pallets, tanks for the bunker barge, and loaded cuts brought back and made up into the outbound train.

### M42, the training shed: done

- Matthew asked on 2026-12-15 for a training place: each job you unlock has to be learned there first, so you understand how to master it and know it exists (he had not found the pilot post at the far east of the berth), and the day's clock stops while you train.
- A small hut at the small quay's west end, built with the quay (`layout::training`); the forklift's drive now starts east of it. Its lamp blinks while a course waits, and an arrow at the view's edge points to it.
- You can't work a job you haven't learned: `World::act` passes you by its presses and mounts, and standing at its place the hint line says "Pilot: train first, at the shed." Hires know their own job. A new game knows the pier's three jobs; a start made for testing, and an old save, know every job their port has.
- Z at the door opens the shed: a list of the port's jobs, new ones marked, up/down and left/right to pick. A course's card shows the job's guide and where it is done; Z starts its practice, a `World` of its own built from a start in `scenarios` (`courses::COURSES`), with you on foot by the job's place. A band names the course, a line above the hint shows its step, and an arrow its place. Passing is the job done once cleanly (for the pier's jobs, seen on the boat, since their mastery counts only at the bill). Enter stops a practice. While the shed is open the port does not step at all.
- Passing counts as the job's first clean work, and an arrow then points to its place until you get within 24 px. A course can be taken again for practice, with no credit.
- The save keeps the jobs learned (`Kept::trained`); one without it knows its port's jobs.
- Checks: `tests/training.rs`, 10 tests, one of them every course passed by the autopilot (the times run from a second for the gate clerk to 48 s for the tug); `tests/world.rs` draws the new starts.
- Starts: `training` and `course`, in `docs/try-it.md`.

### After v6: the second forklift, fog and a stroll: done

- Asked on 2026-12-15: the warehouse backed up behind one forklift; a hand at the far east strolled into the grass; and a pass on the fog.
- The second forklift is an upgrade after the warehouse (`Project::Lift`, $8000, a day), parked below the first (`layout::SECOND_HOME`). `Quay::second` is the machine, `Worker::second` marks who drives it, a pallet on its forks is `Spot::SecondForks`, and a hand hired for it has `Hand::second` and a `Forklift 2` row on the Crew tab, waiting by it. A driver of either goes for what they would want unless the other forklift's driver wants the same and is nearer (the first wins a tie; the door takes both). On a day of coasters at the warehouse, pallets wait on the apron about half as long. `tests/warehouse.rs` checks it; the start `lift_crew` shows it.
- A hand's stroll that would leave the ground workers stand on goes the other way along their post (`idle::wait_at`): the east stacker driver's ran past the yard's east edge.
- Then: the bunker barge moored on the tug (`bunker::HOME` 614, the tug's 630); it lies at 584 now, between the coaster's stern line and the tug. A practice that can no longer pass stops on a card of its own (`Stage::Failed`, each course's `failed`, `courses::failed` for a day over or a boat gone), Z to try again; after 40 s on one step the step line says Enter, then Z, starts over. Moving the barge showed the long run that the autopilot never left a machine for a fire: an unattended fire is now among `yard_calls`, and the yard engine stops and climbs down for one too.
- Fog is a grey-white veil in four steps out from the clear ground, the edge wobbling row by row, with two banks of value noise drifting east through it, drawn with the camera set back by their drift.

### M43, coal and water: done

- The first of the trainyard's follow-ons after M41, picked by Matthew on 2026-12-17: the engine's fire burns down and its water goes as it works, and it goes slower on a low fire. Its upkeep, not a job of its own.
- The yard's engine has a fire and a tank, each 0 to 1, full each morning (`Yard::fire`, `Yard::water`). Both go down with each pixel it runs, times its load as for its pull (`[shunt] burn`, `drink`); water about twice as fast as coal. Below `low` (a quarter) of either it weakens (`Yard::steam`), down to `weak` (35%) of its pull and top speed with none, so an empty engine still crawls back. Crossing below a quarter it hisses once (`Event::SteamLow`).
- The coal stage stands at the spur's west end (`layout::shunt::COAL_X`), a timber trestle whose chute drops over the cab; the water crane east of home (`WATER_X`), its arm swung round over the tank with its bag hanging. Stopped within `FILL_REACH` of either, Z held takes it on (`Event::TakingOn`, a rattle of coal or a rush of water every half second), and there Z lets no wagon go. Both are by the spur the engine is put away on, so topping up while a goods train runs in costs nothing; running low in the middle of a rake costs the run back.
- Two bars under the speed gauge over the engine, coal orange and water blue, flash red once low. The smoke goes thin and pale on a low fire. The hint line says where to go when low and nothing is on, and "Hold Z" at the stage or crane. The shunter's card has a line for it.
- A hired shunter (the autopilot) tops up with nothing on whenever under 90%, and under 60% before taking on a rake, so a crewed day never runs low. Topping up shifted the crewed day's timing enough to show a flaw in the shunter's plan: braking behind a wagon just let go, the engine carried the next one past the let-go point too slowly, let it go anyway onto the points and coupled it again, over and over. It now backs off for another run.
- Sounds: `coal`, `water`, `hiss` in `assets/sounds.toml`. Tuning: `[shunt] burn`, `drink`, `low`, `weak`, `coal_rate`, `water_rate`.
- Checks: `tests/coal.rs`, 7 tests: running burns both, more with wagons on; a low fire or tank weakens it and hisses once, and an empty one still crawls; Z at the crane takes on water and at the stage coal, and nothing between; Z there lets no wagon go; a shunter on a low engine tops up before the rake, sorts it without running low, and tops up again before climbing off; the stage and crane drawn and the crane swung to work; full each morning. `tests/shunt.rs`'s crewed day never runs low.
- Start: `coal`, in `docs/try-it.md`.
- Not settled: whether a quarter rake's coal is the right pace for a person, and whether the stop should cost money; the stage and crane were looked at only in headless shots. No one has heard the three sounds.

### After v7: the pier's courses first, and a title screen: done

- Matthew asked on 2026-12-17: the training didn't cover the start of the game, the first boat had to be worked out alone, and the shed wasn't on the map (it came with the small quay); and for a menu with new game, continue and load.
- The shed stands on the pier from the first morning (`layout::training`, x 108 to 156, above the ferry's car park, its door at 132, 153), drawn always; `training::built` is always true. The forklift's drive is unchanged.
- A new game knows no job (`Training::new_game`); `Training::pier_known` is the old new game, used by the `training` and `course` starts. `World::act` now bars your own mooring, fuel and stores presses until their course is passed, but lets you finish or put down what is in hand. The hint line says "Learn the jobs at the training shed." until the pier's three are learned, and a waiting course now beats the next goal on a quiet hint line.
- A passed card with another course waiting says "Z: the next course. X: back to work.", Z opening the next waiting course's card; with none waiting it is as before. The card says which course is next in place of the arrow's line.
- The welcome card says to learn each job at the shed first, the arrow showing it.
- `autopilot::next_input` takes the pier's courses first on a new game (`learn_the_pier`), so every test that plays a first morning by it learns the pier before its first boat.
- `Game::SLOTS` is 3 and `Game::summary` is "Day N, $M" of the day a load starts on: the shipped player opens on the engine's title screen (Continue, New game, Load, Delete). The old `save.json` moves to slot 1.
- Asked the same day: one pier job a little quicker to master, so the first hire comes sooner. Fuel's levels are now 4, 11 and 20 clean fills (were 5, 14, 28): the fuel hand can be hired after about 20 boats, not 28, about two good days. 3, 8, 16 was tried first and broke the rule that no job climbs two levels in one day (a perfect first day fills 10).
- Asked the same day: the yard's yellow slots looked unused once the warehouse was built. They were only an overflow for a full warehouse. Now `Quay::yard_open` (no warehouse, or a full one) is when a pallet may be set in a slot, and `Quay::yard_shown` (that, or a pallet still in the yard) when they are painted; with room inside, Z at a slot sets nothing down. `tests/warehouse.rs` checks both.
- Checks: `tests/training.rs` (a new game knows nothing and the shed is on the pier with its arrow; the pier barred before its courses; the three courses in a row by the autopilot, then the first boat paid; the passed card's Z to the next course), `tests/save.rs` (three slots and the summary; a new game's save loads as a new game). `tests/visit.rs`' first visit starts with the pier known, so its events are the visit's own.
- Pictures: `out/shots-start/door.png` (at the shed's door, 3 new courses), `out/shots-start/list.png` (the shed's list on a new game).
- Not settled: the title screen was only read from the engine's guide, not seen; a practice's events still play their sounds and reach the port's toasts.

### After v8: the shed to the west strip, each day starting there: done

- Matthew asked on 2026-12-18: the shed blocked the ferry's car park; make the map a little bigger to the left, put it there, and start each day at it.
- The port now begins at `layout::WEST`, -64: the pier's water, planks and paving, and below them the gate's land, road, verge and fence, are drawn from there. Every walk rect starts at `WEST + 6`, and `World::camera_x` follows you from the first morning, clamped to `WEST`, so before the quay the view scrolls 64 px over the strip and back.
- The shed stands on the strip (`SHED` x -56 to -8, door at -32, 153). `WORKER_START` is its door: each morning starts there, Z going straight in. The autopilot's idle home stays where the day used to start, `layout::PIER_HOME`. A leaving boat's exit, `BOAT_OUT`, moved 64 px further west to stay out of sight.
- The welcome card: "Each day starts at the shed. Z at its door: learn a job."
- Checks: `tests/training.rs` (the day starts at the door with no arrow and an arrow back to it from the pier; each morning at the door, the shed clear of the car park, the view on the strip); `tests/quay.rs`' view checks allow the strip.
- Pictures: `out/shots-west/start.png` (the first morning at the shed), `out/shots-west/full.png` (the grown port's morning), `out/shots-west/full_down.png` (the strip below the yards, by the coal stage).

### After v9: courses that can't dead-end, the big ships' banks, the fire cabinet: done

- Matthew asked on 2026-12-18: the lines course showed one rope but needed the second to pass, with the arrow left on the first; look at the other courses; the big ship says it hit the bank when it didn't; the fire cabinet overlaps the blue row sign.
- The lines course passed on any line caught from the air and wrapped with no slip, so a bow line that landed or slipped could never pass and the course still pointed at it. It now teaches both lines, six steps, the stern's shown once the bow is fast, and passes on both clean.
- Every course has `spoils`, an event that ends a practice with one clean chance at once, with why: lines (a line landed, a slip), pilot (`BankTouched`), tug (`QuayHit`), reefer (`ReeferSpoiled`), fitter (`PartWasted`), clerk (a pass judged wrong), fire (put out late or burnt), launch (a slow ride). Lashing fails once every lock is free with none clean, the tractor once its one box is gone. Courses with more chances (forklift, crane, stacker, ferry, fish, shunter, customs) carry on.
- A course's step is now the one after the latest whose test holds, from the first: a step undone shows again (`training::shown`).
- The banks: a hull was checked by its rectangle's corners, but every hull's bow tapers, 26 px at the rail, so a ULCV's bow swung 6 degrees met the bank with its drawn bow still clear. `deep::outline` is the hull as drawn (stern, both sides every 20 px, the bow's taper from the sprites), and both the push off the banks and the touch use it. A touch now needs the hull coming onto the bank faster than `[pilot] bank_ok` (4 px/s), its turn included, so the tide holding her against it costs nothing.
- The fire cabinet moved 12 px west (`fire::CABINET`, x 634), clear of row A's sign at 644. It is a sprite now, `fire_cabinet` in `port.sprites`, frame 1 empty while anyone has the extinguisher.
- Checks: `tests/training.rs` (both lines, the stern's step and arrow; a landed line fails and says why; a step undone shows again), `tests/deep.rs` (a swung bow past the rectangle but not the drawing; leaning under the tide free, swinging in under way a touch), `tests/fire.rs` (the cabinet clear of the sign, empty while out).
- Pictures: `out/shots-fire/after.png`, `out/shots-fire/cabinet_zoom.png`.

### After v0.11: the shunting yard easier to drive, and the meadow: done

- Matthew asked on 2026-12-21: the train work was clunky to use, could look better, and the grass it runs on was a bland green.
- What was clunky: braking and backing off after every single wagon, waiting for each to clear before the lever would move, wagons let go too slowly stopping on the points, the speed gauge out of view behind a long rake, and the view jumping as wagons came on and off.
- Driving: Z lets go `Yard::cut`, the front wagons bound for one track, at `Yard::send`, the speed that just rolls them in (`[shunt] send_min`, `send_max`), if the engine is pushing; standing, it only uncouples. `Yard::hold` brakes the engine behind them while right is still held. `Yard::want` is a lever pulled while the points are taken or a wagon is rolling up to them, thrown once clear; Z waits for it. The points set themselves for an engine coming back. X held brakes. Tuning is livelier (`accel`, `brake`, `load`, `coast`, `top`, `roll`), and `rough` is 24. A cut meeting others is one meeting, not one a wagon.
- Asked the same day: the mark refuses an unsorted rake (`Yard::unsorted`: anything on the engine that does not belong on that siding). Before, the whole rake could be pushed straight up to it and its flats were paid. Its board turns red, wagons on a wrong track keep their tags, the hint says what to pull back, and the autopilot takes such a string back to the lead and sorts it. The railway's crew take strays away with them.
- The view: `Yard::look` eases from the engine to where the string's front and the points are in view. The gauge is over the front wagon, with a notch at `rough`; `Yard::too_fast` flashes SLOW in time to brake.
- Drawing: `rail_scene` draws the meadow (`meadow`, `tuft`, `flowers`, `bush` in `art/make_art.py`) and every track, bed, sleepers and rails in turn, so joins lie on each other. Each track has a color (`shunt_scene::road_color`) on its board, its lamp, the set way and the wagons' tags. The rail vehicles have four frames that turn their wheels.
- The autopilot sorts the `shunt` start's rake with a plain push and Z; it no longer works out the speed or backs off for a run.
- Checks: `tests/shunt.rs`, each of these headless, one test a rake sorted with right held, the lever and Z.
- Not settled: how it feels in a person's hands, and whether sorting is now too easy; it was driven only headless.

### More reach stackers: done

- Matthew asked on 2026-12-21: loading the trucks and trains takes too long; let us buy more reach stackers and hire more workers to drive them.
- Two upgrades, `Project::Stacker2` ($10000, 1 day, after the gate) and `Project::Stacker3` ($14000, 1 day, after the second): each gives both berths one more. `Terminal::stackers` holds them, `gate::home_of` is where each is parked, `Worker::unit` is which one its driver is on and `Spot::Stacker { unit }` whose arms a box is on. The second forklift goes by `unit` too; a save's old `second` still loads.
- `Hand::unit` is the machine a hand is hired for, `crew::units` how many a job has at a berth, and the Crew tab has a row for each: "Stacker 2", "Stacker E3".
- The drivers (`autopilot::stacker_goes`): the places wanted are shared out, the nearest pair first, one each, so no two go for the same box, truck or wagon. The train still comes first, but with two or more at work the last of them sees to the trucks meanwhile. A driver also takes a box to the bay of a truck still pulling in. They pay no mind to what you are doing on a stacker of your own.
- What it does, in a crew's day at both berths (`rail_crew`, `shunt_crew`, `ulcv_crew` with the railhead): with one stacker a truck waits 9 to 13 s, with two about 1 s. The third takes nothing more off that, and 0 to 23 s off how long trains stand in the day with room and boxes for them. The day earns about the same, for the boxes come off the ships no faster, and each driver's wage is on top.
- Checks: `tests/stackers.rs` (buying, the Crew tab's rows, six drivers and their save, a save from before, climbing on the one by you, a hire on the other while you sit on one, a truck's wait with one and with two); `tests/progress.rs` buys and hires them all in its 56 days.
- Start: `stacker_crew` (the shunting yard's day with three stackers at each berth and a driver for every one).

### After v0.13: every course played by someone new: done

- Matthew asked on 2026-12-24 to double check that all the tutorials work. `tests/training.rs` played them with the autopilot, a hand who already knows the job, so it could not see an arrow or a line of text that misleads. `tests/newcomer.rs` plays them with someone who knows only the buttons, the arrow and the yellow line.
- Four could not be passed that way: the crane (the arrow was not over a lane mark), the stacker (no arrow with a box up), the ferry (the arrow on a taken lane, and "nose in" when only straight counts) and the launch (the arrow on the yacht, not its stern).
- Six more, and the ferry and the stacker again, turned on you while you read: the tide parted the fuel, stores and fish boats' lines at 66 s, the reefer spoiled at 22 s, the fire was past clean at 17 s, the ferry left at 56 s, the railway's crew took the rake at 90 s, and trucks gave up. `Course::waits` sets such a thing back before each step, and a practice's day is an hour long (`training::LONG_DAY`).
- `Course::slip` is the toast for a slip that leaves another chance, and each `failed` now ends a practice with no clean chance left. Carrying something the job has no use for shows `training::AWRY`. A machine step holds only while you are on the machine, so climbing off shows the way back.
- Steps: the tug has one for each push, its arrow at `deep::push_at`, which the autopilot uses too. The shunter starts on foot with the points set wrong, five steps. The practice arrow keeps clear of the top bars (`training_scene::BARS`).
- `training::untrained_here` says "train first" at the nearest station of any unlearned job, not only its first one.
- Checks: `tests/newcomer.rs` and eight more in `tests/training.rs`.
- Not settled: how the pilot, the tug and the yard engine feel in a person's hands.

### A course is saved at once: done

- The game saved only when a day ended, so courses passed on the first morning were lost if you quit before that evening. Matthew asked on 2026-12-24 to save that a tutorial was completed and not the whole day.
- `Event::CoursePassed` has `first`, and `World::saves` takes one that is. `World::dawn` is what `kept` gave as the day began (a new game, a load, `start_day`), and passing a course adds its first clean work there. `World::saved` is the dawn with the courses known now while the day is worked, and `kept` once it is over; `save` and `summary` use it. The save's shape is unchanged, so older saves load, and older builds read the new ones.
- Quitting then goes back to that morning: its clock, boats, money, crew and port as they began. What was bought on the evening's board, after the day was saved, is in the dawn too.
- Checks: `tests/save.rs`, and once by hand the shipped player with its three slots, each closed after a course and opened again.

### Quitting in the evening is the same as playing on: done

- Matthew asked on 2026-12-24 to fix the save bug: what was bought on the evening's board was lost by quitting there, a project building opened a morning late in a game continued, and the morning's offers were not made.
- Two more came up in comparing the mornings: a game continued had clear weather whatever was forecast, and its boats came at the usual gaps whatever the port's name. Its boats were also drawn anew at each load.
- `World::kept` in the evening is the next morning, the night passed on a copy (`Kept::rise`). A press on the evening's board that changes it pushes `Event::EveningChanged`, which saves. `World::set_out` lays a day out, for `start_day` and `load` alike. `Kept` has three new fields: `risen`, and `rng` and `ids` as the day begins.
- Saves up to v0.13 were all written with the night still to come and have no `risen`, so `load` passes it. A save made by main between ea53db4 and this, never in a release, from passing a course has none either: a project building then opens a morning early.
- Checks: `tests/save.rs` compares whole worlds, quit and continued against played on, as the day ends, on the summary, after every press the board takes and with it closed, from seven starts over two evenings each, and a whole day played after. The shipped player's three slots were tried by hand once more.
- Not kept, as before: the arrow to the place of a course just passed, and the last bills on the board.

### After v0.13: a full pass on the art, with more that moves: done

- Matthew asked on 2026-12-24 for a full pass on the art, anything worth redoing, and more animation.
- The ground: `art/craft.py` draws concrete, asphalt, grit, slot drains and puddles, on a new gray ramp (`yard`, the palette's last six colors, so it is full at 32). `scene::paving`, `asphalt`, `road`, `tyre_marks` and `puddles` lay them. The road, rails and meadow run on past the lighthouse, trees and gorse stand on the headland, and a hatched walkway with gear about it (`gate_scene::walkway`) fills the land between the yard and the gate.
- Buildings and small craft, drawn anew: warehouse, gate house, fish stall, coal stage, water crane, lighthouse, car ferry, yachts, launch, mooring buoys.
- People are in `assets/people.sprites`, by `art/people.py`: the player and four looks for hires, with frames for walking with a load, reaching and heaving on a line.
- `src/life.rs` is everything that stirs by itself. It takes the frame and the world and only draws, so nothing new is saved or stepped.
- Panels: an icon sheet (jobs, sky, weather, stars, ticks), key caps in the hint line, a toast that slides from the top bar, timber frames on the board and the summary.
- Checks: `tests/life.rs`. Ten starts run as whole crews for about 6300 frames each end with the same world hash as main at 52a5923 (`port_crew`, `ulcv_crew`, `shunt_crew`, `ferry_crew`, `moorings_crew`, `storm_crew`, `fire_crew`, `market_crew`, `clerk_crew`, `full_port`), so the port plays as it did. Drawing takes 1 to 2 ms a frame more than before on a machine with no graphics card, 2 to 8 of the 16 it has.
- Not settled: it was looked at only in headless shots, never in a window, on a graphics card or in the browser. Weakest still: the big ships' decks and bridges are plain, the fishing boat's and the coaster's hulls and the training shed were not redrawn, and the water reads as patches in calm weather.

### The time played: done

- Matthew asked on 2026-12-30, of every game in the launcher (the engine's A226): "can we show time played for each game? i don't want just how long it was opened, because if i pause a game or i am in the menu, it should not count that as play time", and "Do the rest" once Logger had it.
- The engine counts it, and leaves out its own menu and title screen and the window behind another. The game leaves out the day's summary and the card a practice ends on, passed or not, which wait for a press (`Game::in_play`). The port board, in the evening too, and the shed's list, cards and practices are play.
- Checks: `tests/day.rs` and `tests/training.rs`.

## Open questions

See the table at the end of `docs/design.md`: each has the default the work follows until Matthew says otherwise.
