# M2 plan: tyre temperature and wear

Status: accepted by the owner on 2026-12-23, with the decisions in section 8. Built, and accepted by the owner the same day without a test drive, so the questions of section 6 are still open. Section 9 has what came out.

## Overview

Each tyre gets three new numbers: the temperature of its tread's surface, the temperature of its core, and its wear. Together they give one factor, which scales the grip of today's tyre formula. Nothing else about the tyre changes.

**On warm tyres, a clean lap stays as it is today.** The owner accepted that car on 2026-12-23, and its aids, steering help and tests are tuned to it. So a tyre has its full grip over the whole range of temperatures that a clean lap reaches, and this holds even if our estimates of heating and cooling are wrong by half.

What the driver feels instead: locked wheels from high speed, hard drifts and burnouts cost 5 to 25% of grip for a few seconds, and a cold tyre has 10% less. Wear shows on the display and is felt only after hours, unless the owner wants it quicker.

## 1. Where things stand

Checked in the code and measured on `main` (6a24a97) with quick builds and changed copies of the car file.

**The code**

- `TyreState` holds two numbers per tyre, the lagging slips. `sim/tyre` has a trait, `TyreModel`, meant for a later thermal model.
- `compose.rs` already scales each wheel's grip by its ground (`Grip::on`). The same call adds the ground's rolling resistance to the tyre's.
- `sim::State` is one plain value, copied in every step. It is hashed, checked for faults and written to recordings field by field. A recording with other fields is refused with a message.
- R, T, F5 and a fault all put the car down through `sim::standing`, which makes a new state. A step that fails leaves the state as it was before.
- A step takes about 1.95 µs in the median. `PLAN.md` allows 10, and `M1B.md` set 2 as a working limit.

**What grip is worth.** Only the grip changed, as a share of today's:

| Grip | Lap of the test driver | `game/input/lab`, failed of 271 |
|---|---|---|
| Today | 115.56 s | 0 |
| All tyres 0.97 / 0.95 / 0.92 / 0.90 | 116.87 / 117.46 / 118.57 / 119.45 s | 0 / 2 / 3 / 6 |
| Rear tyres 0.985 / 0.97 / 0.95 / 0.90 | 115.62 / 115.59 / 115.71 / 116.32 s | 0 / 5 / 26 / 57 |
| Front tyres 0.90 | 119.37 s | 4 |

- **One per cent of grip on all tyres is about 0.4 s a lap.**
- **The rear matters most for handling.** With 3% less there, the car spins in the hairpin on the stick with the brakes on. With 10% less it also spins in `simlab step`.
- **ABS and TC cope with less grip as they are.** With 10% less, stops from 100 km/h take 37.6 m instead of 34.1, which is what the grip explains, and no case spins. With 5% less only at the rear, a stop with one side on grass and hands off turns the car by 32° instead of 25.
- **Changing the tyre's stiffness with temperature brings trouble for nothing.** With 8% less of it on hot tyres, ABS let one of 15 stops spin with one side on grass, while the lap stayed the same. So it is left out.
- **Launching without TC** is fine with 5% less grip and spins the wheels from 7% less.

**Heat.** Estimates, worked out beside the simulation with the model of section 3. Laps use the test driver's telemetry, and slides use today's tyre formula at a fixed angle and speed.

| Drive | Surface | Core | Grip lost | Wear |
|---|---|---|---|---|
| Clean laps from a warm start | 34 to 61 °C | 51 to 57 °C | none | 0.35 to 0.5% a lap |
| Clean laps from 20 °C | 22 to 55 °C in the first | 37 °C after one lap, 45 after two | 8% after 10 s, 3% after 30 s. 0.6 s in the first lap, 0.05 in the second | the same |
| Keys without aids, locking wheels | front up to 102 °C | up to 66 °C | front up to 5%, 0.1 to 0.2 s a lap | front 1% a lap |
| Locked stop from 100 / 160 km/h | front 88 / 126 °C | | 2 / 9%, back after 1 / 3 s | 0.1 / 0.5% |
| 10 s of hard drifting | rear 111 °C | | 8%, back after 3 s | 0.4% |
| Burnout of 5 / 10 s | rear 98 / 130 to 170 °C | | 4 / 12 to 23%, back after 2 / 4 to 6 s | 0.1 / 0.3 to 0.8% |

## 2. In and out

**In:** the two temperatures and wear, their effect on grip, the display, telemetry, and tests on cold, hot and worn tyres.

**Out:** stiffness, relaxation and rolling resistance by temperature, pressure, temperatures across the tyre's width, flat spots, graining, lasting damage by heat, heat from the brakes, weather, dirt on the tyres, smoke, visible wear, several compounds, and a proof of the tyre model, which the owner put off on 2026-12-23. Stiffness and pressure could later follow the core's temperature without new state.

## 3. Design

### The model

The Magic Formula stays. A new module in `sim/tyre` has the condition of a tyre, a struct of its own beside `TyreState`, and works out its factor. One public function gives the tyre on a ground in a condition. The step, `observer.rs`, `info.rs` and the estimates of `simlab` all use it, so nobody can forget the condition. It heats the core by the tyre's own rolling resistance, before the ground's is added.

In each step the forces follow from the condition at its start, and then the condition changes by those forces. All flows are worked out from the old temperatures, so what leaves the surface arrives in the core.

| Number | Heats by | Cools by | How quickly |
|---|---|---|---|
| Surface, 900 J/K: about 1.6 mm of tread | Half of the sliding power. The road takes the other half. | Air: 0.36 m² times (16 + 2.7 v) W/m²K. Road: 640 W·√s/m²K times the tyre's width, √(0.1 m · v / π) and √(load / 2500 N). Core: 70 W/K | 4 s at speed, 12 s at rest |
| Core, 11 kJ/K: the rest of the tyre and its air | Rolling resistance times load times the tread's speed, so nothing if the wheel is locked; the surface | Air on the sidewall, 0.4 of the tread's | 2 to 3 minutes |
| Wear, 0 new to 1 used up | Sliding energy: 110 MJ use a tyre up. From 70 °C it goes quicker, twice as fast at 90. | Never | About 200 clean laps |

- **Sliding power** in the wheel's axes is `forward force · (spin · radius − forward speed) − left force · left speed`, and at least 0. The force is the tread's alone, without the stones that a wheel pushes ahead in gravel.
- **Loose ground** heats and wears by the share that `ground::firmness` gives: 0.31 on grass, 0.2 in gravel.
- **A wheel in the air** has no force and no road, and still cools. The early return for it moves behind the heat.
- **Air is 20 °C and the road 30 °C,** constants in the code. Weather would be a track's matter.

### What temperature and wear do

| | |
|---|---|
| **Tread temperature** | 0.7 of the surface and 0.3 of the core. It alone counts for grip, faster wear and the display. |
| Grip by tread temperature | 20 °C: 0.90, **35 to 70: 1**, 90: 0.94, 110: 0.87, 140: 0.76, from 180: 0.65, straight in between |
| Grip by wear | New: 1, half: 0.98, used up: 0.92. It doesn't fall further, and a tyre never bursts. |

The range was planned from 40 °C, but the tread cools to 38 on a clean lap. From 35 on, clean laps without wear are the same to the last bit as on held tyres.

The core's share keeps a clean lap at full grip: at the end of a straight the surface has cooled to 34 °C, and with the surface alone each braking would begin with about 2% less. It also makes a cold set take more than one lap to warm up.

### Where the numbers come from

| Number | Source |
|---|---|
| Two temperatures, heat by sliding power, cooling by air and road, wear by sliding power | West and Limebeer 2022 [1], for a racing car. Our heat share (0.5), capacities and conductances are **estimates** near theirs, scaled to our tyre's size. |
| Grip best up to 70 °C, 6% less at 90 | Goodyear's patent [2] has a fit for road tyres: best at 70 °C, 11% less at 90, with wide bounds. Ours is milder by choice, since those tyres are wide and sporty. The same fit has 13% less at 48 °C and 34% less at 35, so it speaks against full grip from 35 °C on. That is a choice, so that a clean lap stays as it was. |
| About 200 laps a set | Fits 3 to 6 track days for a Michelin Cup 2, by press and dealers. Our tyre is harder, so this is rather too quick. |
| 0.7 and 0.3, loss by cold, start of the range at 35 °C, loose ground, faster wear when hot | **Estimates.** We found no measurements for road tyres. |
| Less grip by wear | **A choice for the game.** Real road tyres often keep their dry grip until they harden. |
| Core of 51 to 57 °C in fast laps | As a check: 60 °C was measured on road tyres after a track session [3]. |

**How much the estimates matter for a clean lap:** cooling by the road halved or doubled, cooling by air halved, a heat share of 0.4 or 0.6, and another weight of the surface all cost at most 0.01 s. A road at 20 °C costs 0.04 s.

[1] https://repository.up.ac.za/items/574ea0b5-6f6d-4b91-8859-a55942b1cf14 [2] https://patents.google.com/patent/US9434409B2/en [3] https://nasaspeed.news/tech/wheels-tires/setting-air-pressures-for-hpde/

### A set of tyres, from start to end

`sim::initial` and `sim::standing` fit a new set, which for a car with held tyres is the held one. So no lab can forget it. `game/session` alone puts another set in: the old one after T and a fault, and a cold one if the setting says so.

| When | Tyres |
|---|---|
| Start, reset (R), a new car file or setup at the moment it takes effect (F5) | A new set. The setting "Tyres at the start" says whether it is **warm** (the default: 45 °C surface and 55 °C core, from the car file) or **cold** (20 °C). It counts from the next new set on, never for tyres that are on the car. |
| Back on the track (T), a fault | The same set, as warm and worn as before the failed step. The lagging slips start at 0, as today. If any number of the set is out of its limits, a new set. |
| F5 fails, or is still reading the file | The old set stays |
| Several in one turn | As today: F5 first, then R, or else T, which then keeps the set that F5 brought |
| Pause, or stopped after three faults | Nothing changes, since no steps run. After three faults only R goes on, with a new set. |
| Standing still | They cool slowly. After 5 minutes the core is still above 45 °C. |
| Used up | Drives on with the last row's grip. The display says so. |

- **Limits.** Temperatures are cut to 0 to 400 °C, wear to 0 to 1. A number that isn't finite is a fault, and that is checked before the cut, which would hide it.
- **A car file is refused** if a table isn't 1 at 45 and 55 °C without wear, isn't in order, has more than 8 rows, leaves 0.3 to 1.2, or if heat could flow so fast that a step of 1 ms gets unstable. The start temperature may be another.
- **Recordings** hold the state at every jump and the whole car file, so a cold or warm start and the wear rate are in them already. Nothing new goes into the inputs.

### Tests with held tyres

`sim::Car` gets a switch in code: tyres are live, or **held** in a given condition for each axle, where the step doesn't change them. `parse_car` gives live tyres, and `simlab/garage` holds them for the test programs, which name a car as `FILE@TYRES`, such as `@live` or `@worn`. No file, option or key can hold them, so a recording is always of live tyres.

- The vehicle test suite, the input lab and the test driver's practice run on held warm tyres. They test what they test today, with the same results to the last bit.
- The same programs run again on tyres held cold, hot, worn, and with only one axle hot, and once on live tyres.

### Around it

- **Steering help, ABS and TC** stay as they are. The steering help takes the slip of best grip as a constant from `CarInfo`, which is up to 10% too much on a cold axle. Step 3b tests that, and only if a check gets worse than in section 1 does it take the wheels' present grip from the snapshot.
- **Grip used** (`observer.rs`) goes by the tyre's condition. Tyre sound, rumble and `SLIDE` on the display follow it, so they need nothing new.
- **Display.** Beside each tyre picture, the tread temperature takes the place of the load in kN, which the fill shows anyway. The number turns blue or orange once temperature costs more than 3% of grip. A thin bar outside the picture shows the tread that is left. The picture's own colours go on meaning load and slip. The display's letters have no degree sign, so the number stands alone.
- **Cost.** One look-up, a line for wear and about 30 operations per tyre: estimated at 0.05 to 0.1 µs per step, and measured at 0.17. The state grows by 96 bytes. The kerbs plan asks for up to 2.5 µs on kerbs, so M2 gets one new working limit in the shared batch.

## 4. Steps

A branch `m2-tyres` and a worktree per agent.

| Step | Packages | Delivers | Check |
|---|---|---|---|
| 1. The model in the running simulation, one agent | `sim/tyre`, `sim/sim`, `sim/car_file`, `sim/replay`, `simlab`, `simlab/lap`, `simlab/rig` | Condition, state, held tyres, the car file's sections, and the tables of section 1 from live drives | Commit 1 leaves the new state out of `hash.rs`, and `simlab hashes` on held tyres equals `main`'s. Commit 2 adds it. Time per step. **Gate:** clean live laps from a warm start are within 0.1 s of today's. If not, heat share and road cooling are tuned first, before anything is shared. |
| 2. Groundwork, one agent, in M2's batch of shared changes | `types`, `sim/sim`, `game/session`, `simlab/telemetry`, and every crate that builds a `Wheel` | The new fields, the sets of section 3 at each jump, `PHYSICS` | `ci.sh`. Tests of the jumps below. |
| 3a. In parallel: tyres | `simlab`, `simlab/lap`, `simlab/bench` | The rows below, hashed drives and a benchmark on live tyres that overheat | All of today's rows unchanged. The live rows run again after each merge of another plan. The same bits from both compilers and on Windows. The live hashed drives are among those that `PHYSICS` guards. |
| 3b. In parallel: game | `game/input`, `game/hud`, `game/src` | Display, the input lab on other tyres, scripts | `game/check.sh` with a script that overheats tyres and then presses R, T and F5, also in a pause and together, and plays the recording back. Pictures from the display's lab. |
| 4. Test version | `tools/install-test --compare` | Three car files | The owner drives, section 6 |
| 5. Review | All | An agent that hasn't worked on it checks units, signs and sources, and plants bugs, which the checks have to notice | `ci.sh`, `game/check.sh`, `tools/windows/check --window` |
| 6. End | Docs | `PLAN.md`, `CONVENTIONS.md` (°C beside SI units) and this file | The owner accepts, then merge and push |

New checks:

| What | Aim |
|---|---|
| One tyre alone | Heats as worked out by hand when it slides forward, backward, sideways, with its wheel locked, and spinning at rest. Cools in the air. The other three don't change. Wear never falls, and grows faster from 70 °C. Energy in equals energy out plus what is stored. |
| Tyre rig, in four conditions | Peak force as the factor says. Slope at zero slip and relaxation unchanged. |
| Three clean live laps from a warm start | Within 0.1 s of held tyres. Tread 40 to 70 °C, wear 0.3 to 0.7% a lap |
| First live lap from 20 °C | 0.3 to 1.2 s slower, no wheel off the road |
| Live burnout, drift, locked stops from 160 km/h | The right axle heats, and the other one hardly. It loses at least 5%, and is within 1% after 10 s at 90 km/h. Left and right alike. |
| Live on grass and gravel | The core heats no faster than on asphalt |
| Suite and input lab on held tyres at 20 °C, at 110 °C, worn out, and with one axle at 90 °C | Distances within 3% of what the grip explains, no more failures than section 1 has for that grip. The input lab's fixed numbers, such as the time to 100 km/h, follow the grip. |
| Input lab, `simlab step` and skidpad on live tyres | As on held ones |
| Each jump, with four different tyres | Exact values before and after T, a fault, R, F5, a failed F5, and F5 with T. Not by playback, which would repeat the same mistake. |
| Each new field of the state | Changes the hash, and survives a recording |
| Half the timestep, live and hot | Temperatures within 0.5 °C, the growth of wear within 1% |

## 5. Shared changes

| Where | What |
|---|---|
| `types` | `Wheel`: `tread_temperature`, `wear`, and `condition`, the share of grip that both leave. `AxleInfo`: `warm_from` and `warm_to`, the temperatures between which grip is above 97%, always finite. |
| `sim::State` | Surface, core and wear for each of four tyres, with `hash.rs`, `fault.rs`, `fields.rs` |
| Recording format | No new version for us. Old recordings are refused by themselves. |
| Car file | `[tyre_heat]` and `[tyre_wear]`, required. The copies of the car in `sim/replay` and `simlab/garage` are links to it. An edited car file without them no longer loads, and `tools/install-test` sets it aside, as before. |
| `sim::PHYSICS` (time trial) | Counts up once, when live tyres come in |
| Step time | One working limit for all of M2, with the kerbs |
| `docs/PLAN.md` | Tyres in section 7 (the formula stays and gets temperature), and the promotion to level 1 in sections 3 and 8, which is put off |
| **From the time trial** | The three values per wheel in its path, and "unknown" instead of 0 for older paths, which the display then leaves out. After R, tyres are new, and warm unless the player wants them cold. A cold start only ever costs time, so it doesn't split the table of laps. After an hour without R, wear costs about 0.2 s a lap. |
| **From the setup** | No tyre value is a setup value. A change of setup fits a new set. |
| **From the kerbs** | One contact point per wheel, as planned there. Its grip per ground and our factor multiply. |
| **From the menus** | A setting on the Driving page, "Tyres at the start": warm or cold, warm by default, saved. Until the menus are merged, the option `--cold-tyres` sets it. |
| **From the looks** | Nothing |

## 6. Acceptance by the owner

The test version has three car files, and F5 goes through them: **as planned**, **cold start** at 20 °C, and **as today**, where heat and wear show but do nothing.

1. Three clean laps as planned: does the car still drive like the one you accepted?
2. Lock the wheels at high speed, drift, or do a burnout: does the loss of grip, and its return, feel like a tyre and not like a fault?
3. Drive off with the cold start: is that interesting or annoying?
4. Can you read the tyre temperatures while driving?

## 7. Risks

| Risk | Response |
|---|---|
| In clean driving, nobody notices any of this | It is meant so. All numbers are car data and can be sharpened after the test drive. |
| After a long drift or burnout, the rear has about 10% less grip, and the car spins more easily for some seconds | That is what tyres do. The display shows it, and the owner judges it in question 2. If it annoys, the hot end of the table gets flatter. |
| Live tyres get warmer or colder than worked out | Step 1 measures it before anything is shared |

## 8. Decisions

The owner decided on 2026-12-23:

1. **Tyres are warm at the start and after a reset, and a setting can make them cold.** A cold start costs about 0.6 s in the first lap.
2. **Wear goes at its real speed.** A set lasts about 200 laps. The races of M4 may want it quicker, which is a number in the car file.
3. **Tyre pressure isn't part of M2.**

## 9. What came out

Measured on 2026-12-23 on the branch, with the car file as it is there.

**Clean laps.** Three flying laps on live tyres are within 0.12 s of the same on held ones. Heat has no part in that, since without wear the laps are the same to the last bit. It is the test driver, whose laps scatter by 0.1 s when wear changes the grip by as little as 0.01%. The treads stay between 38 and 57 °C, and the most worn tyre loses 0.5% a lap. A cold start costs 0.59 s in the first lap and nothing after it.

**Slides,** with live tyres:

| Drive | Tread | Grip lost |
|---|---|---|
| Locked stop from 160 km/h | front 100 °C | 9%, and nothing after 10 s at 90 km/h |
| 10 s of full throttle and full lock | rear 132 °C | 21%, and nothing after the same 10 s |

**Stops and turns on held tyres** are within 1% and 2% of what the grip explains.

**The input lab,** checks failed of 271:

| Live | Cold | 110 °C | Worn out | Front at 90 °C | Rear at 90 °C |
|---|---|---|---|---|---|
| 0 | 4 | 9 | 3 | 3 | 31 |

These agree with section 1, so the steering help stays as it is. `simlab/check/conditions.sh` keeps the counts from growing. The vehicle suite passes on live tyres as well.

**Time.** A step takes 1.79 µs in the median instead of 1.62, turn by turn with `main` on a busy machine, both compiled by stock Rust.

**What differs from the plan**

- The range of full grip begins at 35 °C instead of 40.
- The check of loose ground compares only the core, as planned, and not wear. On grass the driven wheels spin all the time and on asphalt hardly, so they wear more there.
- `PHYSICS` and the setting in the menus wait for the time trial and the menus to be merged. Until then there is the option `--cold-tyres`.
