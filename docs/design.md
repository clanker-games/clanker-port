# Port: design

A top-down game on Clanker Engine about a small harbor that grows into a deepwater container terminal. You own it, and at first you also work every job on it yourself. Each job is its own small game. When you have mastered a job you can hire someone to do it, which frees you to learn the next one, and the money from a busier port pays for a longer quay, a deeper berth and bigger cranes, which bring bigger ships.

Working title: **Port**. The name is an open question (see the end).

## The idea in one loop

1. A ship arrives and asks for services: lines made fast, fuel, cargo off and on, and so on.
2. You walk the quay and do each job yourself, or a worker you hired does it.
3. The ship pays when it leaves: a berth fee, a fee for each service, a bonus for a quick turnaround, a charge back for anything done badly (a fuel spill, a dropped container).
4. Every job you do earns mastery in that job. At mastery 3 you can hire for it.
5. Money buys upgrades to the port. Upgrades let bigger ships call, which need new jobs (tugs, cranes, a pilot), which you learn and then hire for.
6. Late in the game you are mostly the harbor master: you decide which ship takes which berth and who works it, and step in yourself where a job needs your hands.

The feel to aim for is the early game of a farming game: small, hands-on, a little busy, and then slowly yours to run.

## Research: what people do at a real port

The job ladder is drawn from these roles. Each is reduced to the one thing it does that can be a small game seen from above.

| Real role | What it does | In the game |
|---|---|---|
| Linesman (mooring gang) | Takes the heaving line from the ship, hauls the mooring rope in and drops its eye over a bollard; lets go when the ship leaves | Catch the line, carry it to the right bollard, wrap it; cast off later |
| Bunkering (fuel) | Transfers fuel to the ship from a shore line or a fuel barge, under a supervisor, without spills | Drag the hose to the fuel point, fill to the mark, stop before it overflows |
| Deckhand / longshore laborer | Moves loose cargo, stores, ropes | Carry crates by hand or hand cart, early on |
| Ship chandler | Sells stores and spare parts to ships in port | A small shop on the quay: fetch what a ship asks for |
| Lashing gang | Fits and removes twistlocks, lashing bars and turnbuckles that hold containers on deck | A timing game along a row of containers |
| Reefer technician | Plugs refrigerated containers into power and keeps their temperature right | Plug in, then watch a row of gauges and fix the one that drifts |
| Reach stacker / forklift driver | Lifts containers in the yard | Drive and stack, a yard puzzle |
| Terminal tractor (yard truck) driver | Shuttles containers between the crane and the yard | A driving run under the crane at the right moment |
| Straddle carrier driver | Picks a container up from the quay and stacks it in the yard | Drive over a row and stack to a plan |
| Quay (ship-to-shore) crane operator | Lifts containers between ship and shore | Move the trolley and hoist; damp the sway; set the box on the truck |
| Tug captain | Pushes and pulls large ships off and onto the berth | Drive a tug, push at the right spot of the hull to turn and stop the ship |
| Marine pilot | Boards ships outside the port and guides them in through the channel | Steer a ship up the channel without grounding, with drift and current |
| Customs / inspection | Checks papers and cargo, collects duties | Compare a manifest with what came off; pick the boxes to inspect |
| Port security | Keeps people out who should not be in | The gate: check passes |
| Vessel traffic services | Tracks and directs ship movements by radar and radio | A radar board: hold and clear ships to the channel |
| Harbor master / dock supervisor | Runs berthing, traffic and safety | The manager's board: berths, schedule, crews |
| Maintenance engineer | Repairs cranes, vehicles and vessels | Fix a crane that broke down before the ship waits |
| Dredge operator / port planner | Keeps the channel deep; plans growth | Upgrades: dredging and building, as choices, not minigames |

How ports grow, which sets the upgrades. Ships come in size classes, and what limits a port is mostly the depth of water at the berth and in the channel, the length of the quay, and how far a crane reaches over the ship. A Panamax ship needs about 12 m of water and a Neo-Panamax about 15 to 16 m, and the deep ports cluster at those two depths. Feeder ships carry about 300 to 1,000 containers (TEU), a Panamax about 5,000, a Neo-Panamax up to 14,000, and the largest ships 18,000 to 24,000.

Sources:
- [Jobs in seaports](https://blog.proseafarers.com/jobs-in-seaports), ProSeafarers: pilot, stevedore, crane and tug operators, harbor master, VTS, bunkering supervisor, customs, chandler and the rest.
- [Container terminals](https://hsa.ie/your_industry/docks/hazards_in_ports_and_docks/container_terminals/), Health and Safety Authority (Ireland): lashing, straddle carriers, quay cranes, reefers and reefer engineers, terminal tractors, reach stackers, mooring.
- [Longshoring and marine terminal safety](https://www.osha.gov/sites/default/files/publications/OSHA4182.pdf), OSHA: lashing and unlashing, stevedoring, ro-ro, cranes, yard trucks.
- [Safe mooring of vessels](https://pla.co.uk/sites/default/files/2024-05/The-Safe-Mooring-of-Vessels-Guide-2016.pdf), Port of London Authority: how lines are passed and made fast.
- [Terminal depth at selected ports](https://porteconomicsmanagement.org/terminal-depth-selected-ports/), The Geography of Transport Systems: the 12 m and 15 to 16 m depth clusters.
- [Cargo vessel types and sizes](https://www.dhl.com/us-en/home/global-forwarding/freight-forwarding-education-center/cargo-vessel-types-and-sizes.html), DHL: TEU of each container ship class.

## The view and the controls

- Top-down, the quay along the middle of the screen, the water above it and the land below. Ships come in from the right edge and leave the same way.
- You are a small figure on the quay. Arrows or WASD walk, `a` (Space or Z) does the job in front of you or picks up and puts down, `b` (X) lets go or cancels, `start` (Enter) opens the port board.
- Each job is played in the world, on the quay, never on a separate screen, so the port stays busy around you: your hired linesman walks past while you fuel.
- Later, the port board (mouse) is where you hire, schedule and buy upgrades. The game reads the mouse (`Game::POINTER`) since the board arrived in M5; the keys work the board too.
- Canvas 320×180 to begin with, the camera following you along a quay longer than the screen once the port grows.

## Ships

| Class | Arrives at | Needs | Services it can ask for |
|---|---|---|---|
| Fishing boat / launch | Pier | 2 bollards, 2 m | lines, fuel, ice, stores |
| Coaster (general cargo) | Small quay | 4 bollards, 5 m | lines, fuel, hand and forklift cargo |
| Feeder (300 to 1,000 TEU) | Container berth | 6 bollards, 9 m, 1 crane, a tug | lines, bunkers, lashing, crane, yard, reefers |
| Panamax (about 5,000 TEU) | Deep berth | 8 bollards, 12 m, 2 cranes, 2 tugs, a pilot | all of the above, customs |
| Neo-Panamax (up to 14,000 TEU) | Deep berth, long quay | 10 bollards, 16 m, 3 big cranes, 3 tugs, pilot | all of the above |
| Ultra-large (18,000 TEU and up) | Megaberth | the end of the game | all |

A ship's draft must be less than the berth's depth, its length less than the quay's, and its beam within the crane's outreach. The game shows a locked class with what it still needs: "Panamax: dredge to 12 m, 1 more crane".

## The jobs, each a small game

Each job lasts from a few seconds to about a minute, has one skill in it, and has a clean way to do it badly that costs money but never stops the port. Jobs come in by tier, as the port that needs them is built.

**Tier 1: the pier (fishing boats, launches)**
- **Linesman.** The ship drifts in with a crew figure on deck who throws a heaving line when you stand near. Catch it (`a` as it lands near you), walk it to the bollard the ship marks, and wrap it with three timed presses. Cast off later: walk to each bollard and lift the eye. Badly: the line falls in the water and the crew throws again, slower; a ship that drifts off waits.
- **Fuel attendant.** Pick up the nozzle at the pump, walk the hose to the boat's fuel point (the hose has a length), hold `a` to fill, and let go on the mark. The pump slows near full to make it fair, and the gauge wobbles a little. Badly: an overflow is a spill, charged back and a mark on the port's safety record.
- **Ship chandler.** A boat asks for ice, rope or stores. Fetch them from the store shed on a hand cart; heavier loads steer wider.

**Tier 2: the small quay (coasters)**
- **Forklift.** Lift pallets and small containers off a coaster's deck lane into a marked row in the yard. Turning circle and load height matter.
- **Lashing.** Walk a row of containers on the deck and lock each twistlock as a marker passes over it, a rhythm game along the bay.
- **Reefer tech.** Plug in each reefer as it is set down; then a row of temperature gauges drifts and you walk to the one going wrong.
- **Fuel barge.** Bunkers now come by barge: drive it alongside the ship's fuel point and hold it there while it pumps.

**Tier 3: the container berth (feeders)**
- **Quay crane operator.** Trolley left and right, hoist up and down, the box swings on its cables. Pick from the bay plan, set on the waiting truck. Damping the swing is the skill.
- **Yard tractor.** Drive under the crane when it is ready, take the box to its yard row, come back. Timing and traffic.
- **Straddle carrier.** Stack boxes in the yard to the plan, heavy at the bottom and by departure order, so the next ship's boxes come out without moving others.
- **Tug captain.** The feeder cannot turn by itself in the basin. Push or pull at the bow or stern to turn it, then push it flat against the fenders, slowly.

**Tier 4: the deep berth (Panamax and up)**
- **Pilot.** Steer the ship up a channel with current and wind, at a speed it can stop from, without touching the edge of the dredged channel.
- **Customs inspector.** Compare the manifest with what came off; pick which boxes to open. Too many slows the port, too few lets bad cargo through.
- **Maintenance.** A crane or a straddle carrier breaks down; reach it and do the repair game before the ship waits.
- **Harbor master (the board).** Assign incoming ships to berths and crews to ships, as a schedule. This is where the game ends up.

## Mastery and hiring

- Each job has mastery 0 to 3. A job well done (fast, clean) earns a point toward the next level; a sloppy one earns little. Mastery 3 takes about ten good runs of that job.
- At mastery 3 the job can be hired out. You hire from a short list of people, each with a speed, a care rating and a day wage. A hire does the job on their own, visibly, walking the quay and playing the same small game the way the game's own agent would.
- A hire is never quite as good as you at your best, and better than you on a bad day. You can always step in and do the job yourself, which a hire then leaves to you.
- Hires gain experience slowly, and can be trained (money) or promoted to lead a crew (more jobs in parallel).
- This loop is why the game uses a job's own rule for both the player and the hire: the code that judges a mooring is the same for both, so a hire is just a different source of input.

## Upgrades

Bought with money, each with a build time in days:
- **Quay length** (bollards): longer ships, more berths.
- **Dredging** (depth): 2 m, 5 m, 9 m, 12 m, 16 m. Each step is expensive.
- **Fuel**: a pump, then a fuel line, then a bunker barge.
- **Cranes**: a jib crane, a quay crane, larger outreach.
- **Yard**: paved rows, reefer points, straddle carriers.
- **Tugs and a pilot boat.**
- **Buildings**: store shed, crew hut (more hires), port office (the board), customs house, workshop.

## Economy

- A ship pays a berth fee by its size and the time it stays, plus a fee per service. A turnaround faster than its target earns a bonus; a ship kept past its target costs a delay charge (real ports call it demurrage).
- Mistakes are charged back: a spill, a dropped or damaged box, a line that parted.
- Costs: wages by the day, upkeep of what you built, fuel you buy to resell.
- Reputation, from on-time and clean service, decides which shipping lines send ships and how many. A bigger class calls only when the port can take it and the reputation is high enough.
- A day is a few minutes. The game saves at the end of each day.

## Milestones

See docs/plan.md for the status. In short:

1. **M1, a pier and a boat.** One small pier, one small boat at a time. Tie it off at bow and stern, fill its fuel, cast it off, get paid. Money on screen. Tests for each job and for the whole visit.
2. **M2, a day at the pier.** A schedule of boats, sometimes two at once; days that end and save; mastery for the linesman and the fuel jobs; the chandler job.
3. **M3, the first hire.** Mastery 3 unlocks hiring; a hired linesman and a hired fuel attendant work the pier alone, by the same job rules.
4. **M4, the small quay.** The first upgrades (quay length, dredge to 5 m); coasters; the forklift and lashing jobs.
5. **M5, the port board.** The mouse-driven board: hire, upgrades, the day's ships.
6. **M6, the container berth.** Feeders; the quay crane, yard tractor and reefer jobs; the tug.
7. **M7, deep water.** Pilot, customs, Panamax; harbor master scheduling.
8. **M8, the big ships and the art pass.** Neo-Panamax and ULCV, sound, the look.
9. **M9, the east berth.** A second deep berth on the channel, its own crane, lane, yard and tractor; ships queue at the outer anchorage.
10. **M10, the harbor master.** Pick each ship's berth and order on the board, ship windows, moving crews, the ULCV.
11. **M11, the warehouse and the railhead.** Trucks at a gate and trains at a siding take the cargo away; a warehouse for the pallets.

## Open questions, with the default taken

| Question | Default for now |
|---|---|
| The game's name | "Port", a placeholder |
| Is your worker one figure, or do you switch between hires and play as any of them? | One figure, yours; you step into a job and a hire steps out |
| Real time or a day clock that stops while you do a job? | Real time; a day is a few minutes |
| Does the port lose if money runs out? | No game over; you take a loan and the bank limits upgrades |
| Can hires fail and be fired? | Yes, by the care rating; firing is free |
| Co-op on the engine's rollback netcode, as in clanker-naval? | Not planned; single player first, but jobs are written as input so a second player could be added |
| Container cargo only, or also bulk, tankers and ro-ro? | Containers and small general cargo; tankers, bulk and ro-ro after M8 if wanted |
| Weather and tides? | Tide moves the boat up and down at the pier in M2; weather after M8 |
| How long is a day? (M2) | 4 minutes, 06:00 to 18:00; boats stop coming at 80% and the day ends when the last leaves |
| What happens to boats that cannot berth? (M2) | One berth: they wait at anchor in order, and give up after 50 s; a lost boat pays nothing |
| What does the tide do to a moored boat? (M2) | Lines drift taut; ease one at its bollard, or after 10 s it parts and costs $15 |
| Do the stores run out? (M2) | No, the bins are endless; X anywhere puts an item back |
| How fast does mastery come? (M2) | Lines 10/30/60, fuel and stores 5/14/28 clean jobs: level 1 on the first day, level 3 after about a week |
| When does the game save? (M2) | At the end of each day; loading starts the next morning |
| Where do you hire before the port board exists? (M3) | On the day's summary: one person on offer per job each day, X to hire or let go |
| Do hires have a speed as well as care and wage? (M3) | Care and wage only; since M29 care rises a little for each day a hand works, up to 97%, and the wage stays as hired |
| How do you take over a task from a hire? (M3) | Stand within 24 px of it, or already hold it; the hire goes back to their place |
| Does a hire's clean work count toward your mastery? (M3) | Yes, for now: the port's mastery, not only yours (only matters for jobs not yet at 3) |
| What if wages take money below zero? (M3) | Allowed; no game over, as the money question above says |
| Where do you buy upgrades before the port board exists? (M4) | A second page of the day's summary; the board (M5) takes over |
| Who ties off a coaster? (M4) | The quay's own gang, for now; mooring big ships by hand comes with the tugs (M7) |
| What does a coaster carry, and is there loading? (M4) | 4 to 6 pallets, unloaded only; loading for the trip out can come with containers (M6) |
| How does the forklift drive? (M4) | With weight: arrows push, it rolls on, pushing back brakes and turns it round only when nearly stopped; lift and set down only when slow, and gently or the pallet is damaged |
| Does the view scroll? (M4) | Once the quay is built the port is two screens wide and the view follows you |
| Does the day go on while the board is open? (M5) | No: the board pauses the day, so managing never costs a missed line |
| When does a hand hired during the day start? (M5) | The next morning; one let go works out the day. Wages are for the day worked |
| What can the harbor master do on the ships tab? (M5) | Call a waiting ship in next; assigning ships to berths waits for a second berth of the same kind (M6) |
| Is the board mouse only? (M5) | Mouse or keys: arrows, Z and X work every button too, so the game stays playable on a pad |
| How often do feeders come? (M6) | One a day once dredged to 9 m, at about 15% into the day; more berths or cranes can raise it later |
| Do feeders load boxes for the trip out? (M6) | Not yet: unload only, as with coasters |
| How is the yard planned? (M6) | Two rows, A and B, each box marked for one; stacking by weight and departure order waits for the straddle carrier |
| What does the swing cost? (M6) | A pick is refused until the swing is small; a box set down swinging is damaged ($120 off its $70), never dropped |
| Where does the crane put boxes with no tractor under it? (M6) | On ten spots along the lane; the tractor takes them from there. Boxes left on the lane at day's end are lost and unpaid |
| What if a feeder isn't finished by overtime? (M6) | It leaves and pays its fee in proportion to the boxes taken off |
| When do the reefer tech and the tug come? (M6) | Moved to M7 with the bigger ships; feeders berth by themselves for now |
| How often does a Panamax come? (M7) | Every other day once the basin is dredged to 12 m, and that day it has the berth to itself: no feeder |
| How does the pilot steer? (M7) | Left ahead, right astern, up and down the helm; it turns only while moving and the tide sets it north. A waiting ship lies at anchor until the pilot boards |
| What does touching a bank cost? (M7) | $300 a touch, counted once each time the hull comes against it faster than 4 px/s (a lean under the tide is free), checked against the hull as drawn with its tapering bow, and the passage is no longer clean for mastery |
| How does the tug move the ship? (M7) | By pushing into its hull: off-centre it turns the ship, amidships it moves it straight. A breeze sets the ship off the quay. Against the quay faster than 5 px/s is a hard hit, $400 |
| What if a Panamax isn't brought in by overtime? (M7) | It leaves unpaid and counts as lost; one alongside leaves and pays in proportion, as a feeder does |
| When do customs, the reefer tech and scheduling come? (M7) | Moved to M8 with the bigger ships; for now boxes need no inspection or power and the one berth takes ships in turn |
| How do reefers work? (M8) | Power points are their own build after the berth ($3000, a day). Then about a quarter of the boxes are reefers; one in the yard is plugged in with Z ($40 bonus) and spoils after 45 s without power ($150) |
| What is the Neo-Panamax? (M8) | After dredging to 15 m, every other big-ship day (days 4, 8, 12...) brings one: 10 bays of 2 to 3 boxes, answers helm and tug at 0.75, due at 5% of the day, $4400. Too much for one person in a day on purpose: it is the reason to have a crew |
| Is there harbor master scheduling? (M8) | Not beyond the Ships tab's call in: with one berth of each kind every ship takes its own berth in turn. Assigning ships and crews to berths comes with a second deep berth |
| Is there a ULCV? (M10) | Yes, after the Megaberth (17 m at the east berth, $40,000): every third big ship, twelve bays packed within the crane's rails, east berth only |
| How does customs work? (M8) | Only a Panamax brings flagged boxes (about 15%). Hold Z beside one in the yard for 2 s to clear it, $30 each; its truck waits, and the day waits, until it is cleared. No fine: the cost is the slot and the time |
| Does a truck take an unplugged reefer? (M8) | No: its truck waits until it is on power or spoiled, and the day does not end while one stands unplugged, so none is left warming overnight unless overtime runs out |
| Where does the second deep berth go? (M9) | On the channel's south side east of the box berth, laid out like it; the port runs on to 1600 px |
| How does a ship pass the east berth? (M9) | North of the ship lying there; touching it costs $300, as a bank does |
| How many ships come once there are two berths? (M9) | A big ship every day and three feeders, so one berth alone would leave ships waiting |
| Where do ships wait for a berth? (M9) | At the outer anchorage, off screen east of the mouth, listed on the board. They wait all day; any still there at the end of overtime leave unpaid |
| Which berth does a ship take? (M9, M10) | The first free one, west first, unless you pick its berth on the Ships tab; a pick also calls it in next |
| What does keeping a ship waiting cost? (M10) | Its window is 30 s from anchoring; after that 5% off its fee for every 10 s, at most half |
| Can two big ships use the channel at once? (M9) | No: the next comes in only once the last is alongside and none is leaving, as a port's traffic service would have it |
| Who works the east berth? (M9) | Its own crane driver and trucker, hired as a second hand for those jobs; the reefer tech and inspector cover both yards |
| Do the yards still empty themselves? (M11) | Until the truck gate is built, yes: a truck takes each box after 30 s. With the gate, only real trucks take boxes, loaded by the reach stacker |
| Who loads the trucks? (M11) | The reach stacker, a machine of its own that comes with the gate, and a job you can master and hire for at each berth |
| How many reach stackers? | One at each berth with the gate, then a second and a third at each as two upgrades, with a driver to hire for every one. The drivers share the work out; three is the most, for a third already does little for the trucks |
| How often do trucks come, and how long do they wait? (M11) | One every 5 s while there are more boxes in the yard than trucks for them, five bays a berth; each waits 60 s, then leaves empty |
| What does a truck pay? (M11) | $30 a box on top of the box's pay when it was stacked; a damaged box pays $30 less half the damage cost |
| Where does the gate go? (M11) | On new land south of the yards: the view scrolls down once you go below the yard, and trucks come along a road from the west |
| Where does the railhead go? (M12) | Below the road, along the port's back edge: one siding for the west berth, a second for the east berth once it is open. It needs the gate first |
| Which boxes go by rail? (M12) | About 4 in 10, chosen when the crane lifts the box and marked with a rail tag; the rest go by road |
| How often do trains come, and what do they pay? (M12) | First at 15% of the day (the east berth's 10% later), then 60 s after the last left; six wagons, a 45 s stand, $40 a box paid as it leaves |
| Where does the warehouse go, and what does it do? (M13) | South of the small quay's yard, by the road, after the gate. It holds 12 pallets; with it the yard keeps its pallets for the forklift to take in |
| Who takes pallets from the warehouse? (M13) | A truck at its dock, 15 s after the last left while pallets are inside; up to 4 a truck, one loaded every 3 s, $20 a pallet. What is left at closing goes overnight, unpaid |
| Is the pace right? (M14) | Yes for now: a 44-day run that hires each mastered job and buys the board in order gets the small quay on day 3, the box berth on day 7 and the Megaberth on day 32, and no day loses money. After the board is done the money has nowhere to go yet |
| What can late money buy? (M15) | Three upgrades, listed last on the board: fast hoists ($18000, a crane's hoist takes 60% of the time, after the box berth), long trains ($14000, ten wagons, after the railhead) and a big warehouse ($9000, 24 places, after the warehouse). In the long run they come on days 37 to 41; the money still piles up after, so more could follow |
| What weather, and how often? (M17) | Clear most days, wind about 1 day in 5, fog about 1 in 7, never in the first three days. Wind swings the cranes' spreaders by up to 2 px and sets big ships 1.6 times as hard; fog holds big ships to 60% speed and hides all but 64 px round you. Since M19, on the pier too: wind blows heaving lines up to 14 px east and narrows the wrap band to 70%; fog only veils the view there. Since M21, at the quay too: wind narrows the lashing light's band to 70%, and fog holds coasters to 60% speed |
| When does it get dark, and what do floodlights do? (M20) | The light starts to go at 70% of the day and is darkest at the end of overtime. It only changes the look: lamps and your lantern keep the work readable. Floodlights cost $7000 after the quay and make overtime 60 s instead of 30. A running cost for the lights, or work that can only be done under them, could follow |
| What does the port's reputation do? (M22) | Stars from the share of vessels worked and paid, moving a fifth of the way each evening; it changes traffic only: pier boats closer or further apart, a coaster more from four stars, a feeder more at five. It could also raise fees, gate the biggest ships, or count late ships against you |
| What do shipping-line contracts ask and pay? (M18) | From the east berth on, one offer at a time: since M25 the line's own ships (the first to anchor each day and every other one) on time for the next 1 to 3 days, with 75 s at anchor in place of 30, $2500 a day, $2000 if broken. The bonus is small beside late-game earnings (about $12000 a day); raising it, or other kinds of contract (boxes by rail, a ULCV turned round fast), could follow |
| What do rail haulage deals ask and pay? (M24) | From the railhead on, one offer at a time beside the line's contract: 2 to 4 boxes by rail every day for the next 2 or 3 days, $150 a box a day at the end of the last, $600 if a day falls short. With one berth's trains that is a real stretch; with both berths most deals are kept. Other freight (a warehouse quota, a ULCV turned round fast) could follow |
| How often do cranes break, and what does a fix cost? (M30, M31) | Bunkering: once the basin is dredged, a $5000 barge; about 60% of ships alongside want fuel and pay $160 a load. Breakdowns: from day 4, each quay crane breaks on about 3 days in 10, once, between a fifth and three quarters of the way through the day, never with a box hanging. Three presses in the green of a gauge at its ladder fix it; each press out of the green costs $40. |
| What do gate checks ask and pay? (M33) | A $3000 upgrade after the truck gate. Every truck then stops at the barrier; about 1 in 5 passes is forged, one letter off the plate. A good pass waved in pays $15, a forged one turned away $40 from the line, a forged one waved in costs $200 when it drives off with a box. A truck left 60 s at the barrier gives up. Turned-away trucks mean fewer boxes out by road on a busy day (36 to 23 with a full crew), though the day still earns a little more. |
| How often do yard fires break out, and what do they cost? (M34) | From day 6, each berth's yard has a fire on about 1 day in 4, once, between a quarter and two thirds of the way through the day. Sprayed for 3 s it is out; left 50 s the box is lost and the line charges $300. The warden learns only from fires put out before half burnt, so hiring one takes 6 quick saves; in the 44-day run that came on day 40. |
| What should the goals ask, and pay? (M35) | 21 goals in the order the 44-day run meets them: the pier's three jobs, a first hire, the quay and its work, the box berth and its work, 4 stars, the basin's pilot and tug, the gate and trucks, the east berth, 10 hands, the ULCV dredge, 5 stars, everything. Bonuses from $50 to $10,000, about $30,000 in all, counted as the day's earnings. One goal shows at a time; side goals (a fire put out, a forged pass caught) could be added. |
| How does the car ferry work, and what does it pay? (M36) | A ramp at the pier's west end for $5,000 after the quay. Two calls a day (at a quarter and three fifths of the day), 3 to 5 cars each, one onto the ramp every 2.5 seconds. $15 a car parked, $5 tip for a neat one (square, nose in); $60 a call and $40 more if cleared within 35 seconds; after 60 seconds its own crew drives the rest off. Six bays; owners fetch cars after 40 to 80 seconds. Cars only drive on the pier. Car driver mastery at 4, 12 and 24 neat cars. |
| What does the fish market pay, and how often is there fish? (M37) | A stall for $1,500 with nothing needed first. About 3 boats in 5 bring 2 to 4 crates, fixed by the boat. $6 a crate, $2 more if sold within 6 seconds of taking it off; only fresh crates count for the porter. Porter mastery at 6, 18 and 36 fresh crates. A boat waits for its hold to be emptied unless it settled past closing. |
| How does a new player learn the keys? (M38) | A welcome card on the first morning of a new game, with the keys and one line on the game; it goes when you walk. The hints along the bottom then lead the rest. A full help screen could follow if the card is not enough. |
| How often do storms come, and what do they do? (M39) | From day 8, about 1 day in 10, taken from the clear days. Windy all day; one squall, called 25 s ahead, blows for 40 s somewhere between 30% and 60% of the day. Doubled lines hold; single ones part after 12 s ($15 each, as on the tide). Boats wait at anchor without losing patience and none leaves. Only the pier is affected beyond the wind for now; the quay and berths could get their own storm jobs later. |
| What do the yacht moorings pay, and how busy are they? (M40) | $3,000 and 2 days, nothing needed first. Three buoys; a yacht about every 60 s from 25 s in, none in a squall or after closing. $12 a ride each way, $6 tip if picked up within 15 s. Owners stay ashore 20 to 45 s. Anyone left at the end of overtime is missed (no penalty beyond the lost fare). Boatman mastery at 4, 12 and 24 rides. |
| Steam or diesel in the shunting yard? (M41) | Steam, for the port's own engine only: an old tank engine kept as the yard shunter, so coal and water can be its upkeep later. Mainline trains stay as they are |
| What does the shunting yard take over? (M41) | The trains' running in. $30,000 and 4 days after the railhead. A goods train drops each berth's rake on the yard's lead when its train used to call: the siding's wagons and two more (8, or 12 with long trains) and 2 or 3 through wagons, mixed. Sorted and pushed to the siding's mark, the cut is the train of today |
| How are wagons sorted? (M41) | From the engine: up and down throw the points, Z lets the leading wagon roll into the track set. Flats to the berth's siding, through wagons to the holding track. $25 a wagon on its right track; meeting the others faster than 20 px/s is a rough shunt, $60 and not clean. One rake a berth, not one for both, to keep the lead short |
| How much does the shunter do by hand? (after v0.11) | The sorting, not the braking: which track, when to throw and when to let go. Z sends off a whole cut (the front wagons bound alike) at the speed that rolls it all the way in, the engine holds back behind it, and the lever can be pulled ahead of time. Rough shunts are left for coming up on wagons too fast, over 24 px/s |
| May a cut have other wagons in it? (after v0.11) | No: the mark refuses a string with anything on that belongs elsewhere, unpaid, until it is pulled back and sorted |
| What if nobody shunts? (M41) | After 90 s the railway's own crew sort and deliver the rake, slowly and unpaid, so the port never stops for want of a shunter |
| How many new jobs does the trainyard bring? (M41) | One at first, the Shunter (mastery at 12, 36 and 72 clean wagons), the 20th. The turntable is part of it, coal and water are the engine's upkeep, and a wheel tapper could be a second. The evening summary has no room for five |
| How do coal and water work? (M43) | The engine's upkeep, not a job. Its fire and its water go down with each pixel it runs, times its load as for its pull: a rake sorted and delivered takes about a quarter of the coal and two fifths of the water. Below a quarter of either it weakens, down to 35% of its pull and top speed with none, so it can always crawl home. Stopped under the coal stage's chute (west of home on the spur) or at the water crane (east of it), Z held takes them on, a full bunker in 3.3 s and a full tank in 2.5 s. No charge for either. It starts each morning full. A hired shunter tops up whenever it has nothing on and is under 90%, and before taking on a rake under 60% |
| Where do the lead and the points fit? (M41) | On the sidings' own lines: the box siding's track west of the points at x 560 is the lead, long enough for a 15-wagon rake; the engine's spur joins it from the west and the holding track drops below to run east |
| Do through wagons pay more than flats? (M41) | No, $25 a wagon on its right track either way |
| How long does a cut stand, and when is the next rake due? (M41) | 80 s, since its engine has to come for it; the berth's next rake 30 s after it leaves. A full day with a hired shunter sorts both berths' rakes without the railway's crew |
| How does a player learn a new job, and find where it is done? (M42) | At the training shed, on the pier's west strip from the first morning, where each day starts: a job new to you can't be worked until its course is passed, a practice in a copy of the port set up for it, walked through step by step, passed by doing it once cleanly. The port's day stands still while you are in the shed. Passing counts as the job's first clean work, and an arrow then points to where it is done until you get there. A new game knows no job, so the pier's three courses come first, before the first boat, each passed card leading on to the next; an old save knows every job its port has |
