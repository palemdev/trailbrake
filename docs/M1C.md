# M1c working notes: feel

## Overview

The car gets ABS and traction control (TC), each with its own switch. The owner's drives settle its balance. M1 then ends with an independent review and a full rebuild without a cache.

The control laws are the only part that may not work as designed. So they come first, in a prototype that is measured in `simlab` and that the owner drives, and the shared types, the recording format and the display are built after that. Scope and "done when" are those of `docs/PLAN.md`, "M1c: feel" and section 8.

The owner accepted M1c on 2026-12-23, after two test versions and with automatic shifting, which they asked for. They named no change to the car, so it keeps its anti-roll bars of 12,000 and 3,000. Those of 10,000 and 5,000 were in both comparisons and can be tried again at any time.

## 1. Where things stand

Measured on `main` (a234216) with the programs of the last full check. Car data was changed by piping it in, so nothing in the repository changed.

| | Now |
|---|---|
| Vehicle test suite | 15 of 15 rows met, 149 checks, none failed. "One agent per failing row" has nothing to do. |
| 100 to 0 km/h, dry asphalt | 36.2 m at the limit, 48.2 m with the pedal down and the wheels locked |
| 100 to 10 km/h, best steady trigger / S key / full trigger | asphalt 37.8 / 43.1 / 46.0 m; damp 53.3 / 52.7 / 64.1; kerb 40.3 / 43.1 / 49.0; grass 88.7 / 86.3 / 98.8; gravel 47.2 / 49.9 / 48.2 |
| Left wheels on grass, the same | 53.7 / 58.7 / 58.4 m |
| 0 to 100 km/h, plain full throttle | 5.56 s with at most 0.12 of rear slip. The automatic clutch already prevents wheelspin on dry asphalt, so TC gains nothing there. |
| Full throttle in second gear in a slow corner (45 or 55 km/h), steering held | Spins, unless the driver countersteers within about 0.3 s. This is the case for TC. A driver who opens the steering along with the throttle doesn't spin. |
| One step | Median 1.81 µs, 99th percentile 1.99 µs. `docs/M1B.md` asks for at most 2 µs in the median. |

Slip with the most force: 0.12 on asphalt, 0.16 on grass, 0.36 in gravel (`target/rig.txt`).

**Balance.** Best lap of the test driver, and the 186 checks of `game/input/lab`:

| Anti-roll bars front/rear, preload | Lap | Failed checks |
|---|---|---|
| 12,000 / 3,000, 60 N m (now) | 115.57 s | 0 |
| **10,000 / 5,000** | **115.16 s** | **0** |
| 9,000 / 4,000 | 115.19 s | 0 |
| 9,000 / 5,000, 9,000 / 6,000 or 8,000 / 5,000 | 115.0 to 115.2 s | 1 |
| 10,000 / 5,000 or 9,000 / 4,000, preload 30 | 115.1 to 115.3 s | 2 |
| 7,000 / 8,000 (the M1b physics review's proposal) | 114.75 s | 12 |

- The review's proposal spins in the hairpin on the stick with only 40% of the brakes, while no wheel has more than 0.10 of slip. ABS can't help there: the car itself has become loose on the brakes. It is off the table.
- 10,000 / 5,000 brings the front axle's share of the load transfer from about 51% to 47%, which is also its share of the weight. It is the candidate.
- The bars are a weak lever: mid-corner understeer in slow corners only falls from 2.9° to 2.8° with the candidate, and to 2.6° at the extreme.

## 2. Design

### Where the aids work

A new crate `sim/aids`, without allocation, called by `sim/sim/src/all/compose.rs` between the tyres and the powertrain:

```
aids::step(params, &mut AidsState, settings, &Sensors, dt) -> Caps { brakes: [f64; 4], throttle: f64 }
```

- **Sensors:** each wheel's signed speed, the accelerometer forward and sideways, yaw rate, steering, both pedals, engine speed, gear, and whether a shift is under way. Not slip, load, surface or true speed. The crate gets its own rule in `tools/check_packages.py` (only `math`, `elementary`, `types`, `text`), and is added to the list `CAR`, so that `sim/sim`, `car_file` and `replay` may use it. The rule stops it from reaching the physics by itself. That `compose.rs` puts nothing else into `Sensors` is a point for the review.
- **Accelerometer:** the reading of the tick before, kept in the aids' state. It has gravity in it on slopes, and wall hits, so it is limited to ±15 m/s².
- **Brakes:** `PowertrainInput.brake` becomes one value per wheel, multiplied into today's limits with the 70/30 bias, both where friction is solved and where the reaction on the body is worked out (`driveline.rs`).
- **Throttle:** TC's cap is a value of its own beside the driver's throttle. Fuel, and the torque that a slipping clutch passes on, follow the cap. The starter, the shifts and the launch speed go by the driver's foot. The cap never goes below the throttle at which the engine neither pulls nor brakes, since a closed throttle in second gear would drag the rear wheels into the slide that TC is catching.
- An aid only takes away what the driver asked for. One that is off gives the driver's pedal bit for bit.

### Reference speed, shared by both

It is the car's forward speed as a real control unit would work it out. It always runs, also with the aids off, so an aid that is switched on in mid-slide has it.

| State | Speed comes from | Leaves when |
|---|---|---|
| Rolling | Wheels, corrected for yaw and steering. The accelerometer's offset from slope and pitch is learnt here. | The wheels fall faster than the accelerometer allows: Estimated |
| Estimated | The accelerometer less that offset, both axes with the yaw rate, and never below the fastest wheel that is credible | A wheel agrees again: Rolling. After about 1 s: Probing |
| Probing | As before, while the front wheel with the least slip is let go for a moment to roll up | It agrees, or the time is up: Rolling or Estimated |
| Standing | Zero. Entered only when the wheels are slow **and** the accelerometer shows no braking | Over 10 km/h, or over 0.3 g: Estimated |

At all times the reference falls no faster than the accelerometer says, or four wheels that sink together would take it down with them. The first tick, and a car that starts rolling, take the speed of the wheels. Rolling backwards has a negative speed, whatever the gear.

### ABS

As the prototype showed, one law for every wheel does better than switching between applying, holding and releasing.

- **What turns a wheel** follows from its own acceleration and its brake's torque: the road, and at the back also the engine. A brake of just that torque holds the slip where it is, and a little less or more brings it to the target. So a wheel that is already locked is let go too. The rate is limited by the tyre's lag, a relaxation length of 0.15 m.
- **Front wheels each for itself, rear wheels by the worse one,** so that the rear keeps the car straight. With one side on grass, the front brakes part at a limited rate, and less the more the car turns beyond what the steering explains. If the tail comes out, the rear wheels get less slip.
- **The target falls with cornering,** by a function that TC shares.
- **Loose ground** slows the car by more than the air, the tyres and turned front wheels explain. The target rises with that, up to 0.32 in gravel, where a fixed one needed 57.7 m from 100 km/h instead of 43.3.
- **Below 7 km/h ABS lets go,** and takes hold again above 10 km/h, so the car stops fully and holds on a slope. This applies to ABS alone, not to TC. ABS doesn't work backwards.

### TC

- Each rear wheel's speed is compared with the reference, corrected for the turn. The target is a slip ratio that falls with cornering, but never less than a slip speed of 0.7 m/s, and more on loose ground, or the car would dig itself into gravel.
- The cap follows the slip and its change. It doesn't rise during a shift.
- **A tail that comes out takes back more.** One target for turning is too much on a damp road or too little on a dry one, so it falls with the car's slide as the control unit estimates it, down to 30% at 0.07 rad.
- It never brakes a wheel and never steers. A slide with the foot off the throttle is still the driver's.

### Settings

- `types` gets `Aids { has_abs, has_traction_control }` in `RawInput` and `ControlInput`. The game owns the setting and stamps it on every `RawInput`, a script's too. The filter passes it on and the recorder writes it. So a switch in mid-lap plays back alike.
- `NONE` has both off, so existing manoeuvres and labs go on testing the bare car. The game starts with both on; `--no-abs` and `--no-tc` start without. The setting survives resets, recoveries and reloads, and isn't saved between runs, since there is no settings file until M2.
- Switching takes effect on the next tick, on and off, without a ramp. Twice within one frame is no change. Letting go of a pedal opens its caps at once.
- A reset, a recovery or a reload starts the aids from `aids::initial`, with the car at rest. Numbers in their state that aren't finite are a fault (`fault.rs`). The caps can't leave 0 to 1, whatever the state is.
- `Snapshot` gets `aids: AidsReport { brakes, throttle, reference_speed }`, read from the state and not returned by the step, which would cost time.
- Target slips and rates go into the car file as `[abs]` and `[traction_control]`, required like every other field.

### Around it

- **Controls.** ABS: key 1 and D-pad left. TC: key 2 and D-pad right. The game handles these two before it hands over the frame's input. The other commands stay after it.
- **Automatic shifting,** which the owner asked for on 2026-12-23 so that test drives need no shifting. Key 3 and D-pad up switch it, it is on at the start, and `--manual` starts without it. `Shifter` in `game/input` presses the buttons in the driver's place, so neither the simulation nor the recordings know of it. It shifts up at the car's `shift_speeds` with the throttle pressed, and down when the gear below would turn at less than 75% of that. It goes by the road's speed, so wheels that spin or lock don't fool it. A shift by hand counts for 3 s, and neutral and reverse are always the driver's. `lab gears` checks it on asphalt, grass, gravel and slopes.
- **Display.** Two lamps: dim when on, lit while acting and for a moment after, struck out when off. Whether an aid is on comes from the game and not from the snapshot, which stands still in a pause and says "off" at the start. It is set again after F5, which makes a new `Hud`.
- **Rumble.** The heavy motor pulses at about 12 Hz while ABS acts, and the light one buzzes for TC. With the aids off it feels as now.
- **Keys and mouse.** Their brake stops at 0.66 of the pedal and eases off by the tyres' true slip. With ABS on it goes to the full pedal, at 4 instead of 2 per second, and that limiter rests, but keeps following the slip, so that switching ABS off doesn't make it jump. With ABS off it stays as it is.
- **Recordings.** `VERSION` 3. A tick's byte gets a fifth flag for changed settings, so the reader's mask changes, followed by a checked byte with the two settings. Old recordings are refused with a message, as after any change of the state.

## 3. Steps

A branch `m1c`, a worktree per agent, and working notes in `docs/M1C.md`, with the rules of `docs/M1B.md`.

### Step 1: a prototype of the control laws

One agent, on a branch that isn't merged, without touching `types`: the car file says whether each aid works.

1. The rows of section 4 in `simlab`, for the bare car first. Each comparison has the same start, gear, pedal and end.
2. A limiter that sees the true slip, only in `simlab`. It shows the best that each row allows, and the final thresholds are set from it.
3. Reference speed, then ABS, then TC by slip, and yaw only if needed.

It delivers the table with and without aids, the final layout of `Sensors`, state and parameters, and the time per step. A row that can't be met comes back with its numbers and the reason before anything is built on it.

**Done,** on the branch `m1c-prototype`: `simlab aids` prints the rows there, and `simlab abs` and `simlab traction` check them now. Metres with a full pedal:

| | Bare | With ABS | Limiter with true slip |
|---|---|---|---|
| Asphalt, 100 to 0 km/h | 47.5 | 34.4 | 34.1 |
| 100 to 10 km/h: asphalt / kerb / damp | 45.4 / 48.4 / 63.7 | 34.1 / 35.7 / 44.7 | 34.0 / 35.6 / 44.4 |
| 100 to 10 km/h: grass / gravel | 98.5 / 47.7 | 77.2 / 43.3 | 74.8 / 43.0 |
| Left wheels on grass, hands off | 57.8, spins | 48.3, turns 7° | |
| Left wheels on grass, steered | 57.9, spins | 50.6, 0.9 m aside | 45.0, 1.6 m aside |
| 60 m bend: metres, and off the line | 19.0, 2.63 m | 16.1, 0.07 m | 15.2, 0.10 m |

| | Bare | With TC | Limiter |
|---|---|---|---|
| 0 to 100 km/h: asphalt / damp | 5.56 / 6.71 s | 5.56 / 6.45 s | 5.56 / 6.18 s |
| Grass to 60 km/h / gravel to 30 km/h | 17.1 / 7.3 s | 8.9 / 5.9 s | 8.4 / 4.2 s |
| Out of a corner at 45 / 55 km/h, after 3 s | spins | 56 / 74 km/h | 64 / 78 km/h |

- **Laps:** the clean driver takes 115.55 s with the aids and 115.57 without. One whose fingers only press or let go, at most every 0.15 s, laps cleanly in 117 s with them, and has a wheel off the road for 5 to 16 s of every lap without.
- **One step** takes 1.95 to 1.97 µs in the median with the aids, 0.14 more than before. That leaves nearly nothing up to 2 µs.
- **Bare car:** with both aids off, the hashes equal `main`'s and all 149 checks pass.
- **Missed:** the 45 km/h corner reaches 88% of the limiter's speed after 3 s, not 90%. More slip there costs margin on damp ground, so it waits for what the owner says about TC.
- **Slopes:** the prototype's uphill stop began below 100 km/h. From 100 it takes 32.6 m (41.2 bare), and 37.9 downhill (52.7 bare).
- **For step 4:** partly pressed pedals belong in the split-grip rows, since the full pedal hid a spin at 140 km/h. Two groups of `game/input/lab` need a car without aids: with TC the slides that they catch never start.

### Step 2: the owner's first drive

- `--compare FILE` for the game, once or more: F5 then goes through the car files in turn, and a notice names the one in use. `tools/install-test --compare FILE...` installs them with it. This serves every later tuning round too. It is in the prototype's commits and moves over in step 3.
- Three cars: with the aids, without them, and with them on the 10,000 / 5,000 bars.
- Questions: does braking hard feel right, does TC take too much power away, and does the car run wide in slow corners?

### Step 3: groundwork, by the orchestrator, in one batch

A change to `types` proves every crate again, so all shared changes come together:

1. `types`: the settings, the report, two commands. The new fields touch roughly 100 places in about 30 files, including the labs, `simlab`, the lap driver and `simlab/bench`'s recorded inputs.
2. `sim/aids` with its final interface and open caps, `src/stock.rs`, `sim/stock.sh`, `tools/check_packages.py`.
3. A brake per wheel and TC's cap in `powertrain`; state, `fields.rs`, `fault.rs`; the car file's sections in every copy of the car.
4. Recording format 3. Tests: settings on the first tick, a switch during `Same` entries and at a 1,000-tick check, a jump while an aid acts, a cut file, and bytes that no recorder writes.

**Check:** the aids' state stays out of `hash.rs` in the first commit, and `simlab hashes` has to equal `main`'s. The next commit adds it. All existing checks pass unchanged, and so does `./ci.sh`.

### Step 4: in parallel

| Agent | Owns | Delivers |
|---|---|---|
| Aids | `sim/aids`, `simlab/src`, `simlab/telemetry`, `simlab/lap` | The laws from step 1, proved and tested; the rows of section 4 in `simlab all` and the lap rows in `simlab/lap`; channels for the reference speed and the caps; a hashed drive, a recording and a benchmark with both aids acting, so that both compilers and the time are tested on them |
| Game | `game/input`, `game/hud`, `game/src`, tests of `game/session`, `game/check.sh` | Controls, lamps, rumble, options, keys and mouse with ABS; a script that switches while driving, in a pause, twice in a frame, and around a reset, a good reload and a failed one |

### Step 5: review, then the second test version

An agent that hasn't worked on it reviews before the owner drives: signs, units and frames, what goes into `Sensors`, slopes and banking, and everything in the physics that changed since the M1b review. It plants bugs, and the checks have to notice them. Then `./ci.sh`, `game/check.sh` and `tools/install-test`.

**Done.** The review planted 60 bugs. The checks missed 17 of them, and tests notice each now. It found five faults, all in what the control unit believes:

| It took | Which cost | Now |
|---|---|---|
| Turned front wheels on asphalt for loose ground, since a part of their push to the side goes backwards | 17 to 22° of slide at full throttle and full stick; the car didn't steer under full brakes | At most 4°. The balance of forces has the front wheels' angle in it. |
| A slope for loose ground, or gravel for a slope | 76.9 m on gravel 20% downhill, where locked wheels take 64.5 m; slower up a damp hill than without TC | At 15%, 50.1 m against 56.8 m, and quicker up the hill than without |
| The slope before braking for the slope during it | Up to 46% longer stops than with locked wheels, from 160 km/h | With a full pedal shorter in every case of `simlab hills`, and with 30% of it at most 2% longer. A wheel that ABS has let go of puts the speed and the slope right. |
| A wheel that hops over a hump for a faster car | 8 m from 100 km/h | 2.6 m, where the true speed would lose 2.1 m |
| A car parked on more than 21% for one that rolls | Crept with the brake held | Stands |

Two more came up on the way. The control unit took the unloaded tyre's radius, and so 1.7% too much speed. And a foot that let up and came down again found the brakes nearly shut, which took 85 m instead of 63 m with a pumped pedal.

TC was tuned with the first fault in it. With `slip_turning` at 0.095 and the rule for the tail, the car leaves dry corners at 58 and 77 km/h where it was 56 and 74, and slides by at most 10° up to 65 km/h on damp asphalt, where 65 gave 17° before.

**Known limits.** Half a pedal, pumped four times a second, stops 9% later with ABS than without. After a second of steady braking below the limit, the control unit takes the car for 1 m/s slower than it is, since those wheels slip by 7% and it can't tell that from a slope. A full pedal then brakes 2 to 3% less hard, and ABS lets go at 11 km/h instead of 7. At 75 km/h on damp asphalt, full throttle with the steering held slides the car by 12°. The control unit knows the torque on the driveshafts exactly, where a real one would estimate it from the engine.

### Step 6: balance and speed

- **Balance.** The owner's answer from step 2 decides between the two set-ups. If the car still runs wide, the next levers are the differential's coast ramp and preload, front camber and front grip, one at a time, with the bare car's checks as the limit. ABS and TC are measured again on the chosen car.
- **The M1b review's other questions.** Weight split, yaw inertia and rebound stay, since the owner liked how the car drives. Load sensitivity stays too: 0.12 costs half a second a lap and leads to no better balance. Caster waits for the wheel in M3. `docs/physics` gets the reasons. "Mid-engined" goes from `PLAN.md`, since the car file doesn't say where the engine sits.
- **Speed.** Median and 99th percentile of the step with both aids acting, and of the frame time over a lap, against today's. The step stays at or below 2 µs in the median. A frame time without a problem is left alone.

### Step 7: tuning rounds and the end

- Rounds with `--compare` until the owner accepts the car. Sound changes only if the owner asks for it.
- On the final commit: `./ci.sh --cold`, which builds and proves everything without a cache, `codec` included, and checks the verdicts of `simlab` and `lap`. Then `game/check.sh`, which checks what the game's verdict assumes.
- `PLAN.md`, `CONVENTIONS.md` and `M1C.md` are brought up to date. After the owner accepts, merge to `main` and push.

## 4. Criteria for ABS and TC

The numbers are aims. Step 1 fixes them from the limiter with true slip, and reports each one that moves.

**ABS**, with the pedal pressed fully at once:

| Case | Aim |
|---|---|
| Dry asphalt, 100 to 0 km/h | At most 38 m (now 48.2, limit 36.2), without a steady swing in the deceleration |
| Every ground, 100 to 10 km/h | At most 3% longer than today's S key; on asphalt, kerb and damp within 5% of the limiter |
| Left or right wheels on grass, hands off | No longer than with locked wheels; turns less than 10° in the first second |
| The same, with a driver who countersteers | Stops within its lane; the strip is wide enough that the split lasts |
| 60 m bend from 68 km/h, driver follows the line | Within 1 m of it, with at least 70% of the limiter's deceleration |
| 3 m lane change from 80 km/h, through gates that the limiter just makes | Makes them, and stops within 1.3 times the straight distance. With locked wheels it doesn't. |
| Switched on with four locked wheels at 80 km/h; one wheel in the air; grass back to asphalt | Every wheel rolls again within 0.2 s; 90% of asphalt's deceleration within 0.3 s |
| A full turn from 100 km/h with the pedal held | ABS works again once the car slides on straight |
| Stop on a 10% slope, up and down, then 60 s | As short as the slope allows within 5%, then under 1 cm |
| In neutral, in gear, and with a downshift, on asphalt and grass | Same limits. If engine braking alone keeps the rear wheels slipping on grass, that is noted as a known limit. |

**TC**, in both directions where there is a turn:

| Case | Aim |
|---|---|
| Full throttle from rest | At most 0.1 s slower to 100 km/h on asphalt; not slower on damp asphalt and grass |
| Out of gravel, from rest to 30 km/h | At most 20% slower than without |
| Full throttle in second gear at 45 and 55 km/h, steering held | No spin: body slip at most 10°. Speed after 3 s at least 90% of the limiter's. |
| The same with an upshift, with both pedals, and through an S-bend | No spin, no lasting loss of power |
| Reverse, a stalled engine | Drives off as without |

**Both:** clean laps of the test driver at most 0.3 s slower; a driver with all-or-nothing pedals stays on the track, within about 2 s of the clean lap; distances and speeds change by less than 2% with half the timestep while the aids act.

## 5. Risks

| Risk | Response |
|---|---|
| The reference speed gets lost when all wheels slip for long. | Step 1 tests it first, and logs its error against the true speed on every row. |
| TC feels like a car without power. | The owner feels it in step 2. Targets and rates are car data. |
| The aids hide a bad set-up. | The suite and the labs go on testing the bare car, and the balance has to pass them. |
| The step has only 0.19 µs to spare. | Timed in step 1, before the interface is fixed. |
| `t3/windows-build` (5 commits, not merged) also changes `ci.sh`, the docs and `game/src/{main,options,picture,play}.rs`. | If it is ready first, merge it before step 3. Otherwise the second to merge resolves it. New crates have `stock.rs` from the start. |
| An edited car file no longer loads. | `tools/install-test` sets edited files aside and installs the new one. |

`main` stays as it is until the owner accepts, and both aids can be switched off.

## 6. Not in M1c

Stability control by braking single wheels, several levels of ABS or TC, saved settings, a cure for engine braking on slippery ground, launch control, and sound work that the owner hasn't asked for.
