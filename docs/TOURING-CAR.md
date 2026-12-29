# A touring car

Status: a plan, reviewed by four other models on 2026-12-27. Steps 1 to 5 are built and in `main`. The car can race on all three tracks, and its races keep their limits on two of them, while the 150 races on the Möwenkai haven't been run to the end. The owner has driven the car and accepted its feel and its shape. Step 6 is next. `content/cars/touring.car` has the values, which replace those of sections 3 and 10. Section 11 has what step 2 decided, section 12 what step 5 did, and section 13 is about races. Section 9 has what was decided overnight, for the owner to confirm.

## Overview

A third car: a small front-wheel-drive racing car with a two-litre turbo engine, of the kind that races in TCR, under a name that anybody may use.

1. **The name is "Touring Car".** TCR is a brand, and its owner's rules name sim racing among the rights it keeps. "Touring car" is an ordinary word. Section 1 has what other games do.
2. **Front-wheel drive is the work.** The physics drives the rear wheels only. A trial with 74 new lines in 11 files drives the front ones, and the roadster and the GT3 car stayed the same to the last bit. So best times and lines can stay.
3. **It sits between the two.** A rough touring car laps the Falkenbruchring in 102.2 s. The GT3 car takes 92.7 s and the roadster 115.7 s.
4. **It feels different from both.** It never slides under power, and runs wide instead. Lifting turns the nose in, and the inner rear wheel leaves the road.
5. **Steps 1 to 3 need nothing else,** and each can be merged alone. Races wait for step 4 of the [GT3 car](GT3.md), and the model for its step 5.

## 1. The name

Looked up on 2026-12-26 and 27. This is no legal advice, and "nothing found" doesn't prove that nobody has a right.

| Name | What it is | Rights, as far as found | Fit |
|---|---|---|---|
| **TCR** | The class that is meant | WSC. Page 1 of its [rules for 2026](https://europe.tcr-series.com/pdf/2026_TCR_Tech_Regulations.pdf) claims the brand, sim racing included, and it [acts against use without a licence](https://www.autosport.com/national/news/the-fundamental-question-behind-the-current-row-over-use-of-tcr-cars-in-the-uk/10683917/). Sure. | Not without a licence |
| **Touring Car** | The ordinary word for racing cars made from road cars | No owner found. Fairly sure. | **Recommended** |
| **Tourer** | The same, shorter. A [pack of invented cars](https://www.onlineracedriver.com/2023/01/03/vrc-tourers-pack-released-for-assetto-corsa/) for Assetto Corsa is called Tourers. | No owner found. Fairly sure. | Good, but in English also an open car of the 1920s |
| **TC** | Short for touring car | No owner found, but [SRO](https://www.sro-motorsports.com/tc-america) and [Creventic](https://www.24hseries.com/classes) have classes called TC. Not sure. | Possible, but says little |
| TCX, TCA | Classes of SRO | Not found. Not sure. | No: SRO's TCX is a rear-wheel-drive coupé |
| NGTC | The rules of the British championship | Not found. Not sure. | No: another class |
| Super Touring | Cars of the 1990s, two litres without a turbo | Not found. Not sure. | No: another car |
| Gr.4 | A class of Gran Turismo | Sony's own invention | No |

**What the owner most likely remembers is "Touring Car".** iRacing had four such cars before it had the licence, and called their series the [Touring Car Challenge](https://coachdaveacademy.com/tutorials/iracing-guide-turn-touring-car-challenge/). With the licence, in 2024, it became the [TCR Virtual Challenge](https://www.iracing.com/iracing-and-wsc-announce-partnership-to-bring-tcr-to-iracing/). GRID Legends calls the discipline [Touring](https://www.ea.com/games/grid/grid-legends/news/car-list). I found no other free name for this class that several games share.

**The name is in one place:** the `name` in the list of cars, `game/settings/src/all/cars.rs`. Another name is one line there, and no lap is lost, since the file is `touring.car` and its folders are `touring` whatever the name is. Today the title of the drive and the page of a kept lap show the file's name instead, so step 3 makes them ask the list.

Neither the game nor its pages say "TCR", also not as "like TCR". This plan does, to say what is meant.

## 2. Where things stand

Read in the code at 5e594a0. Measured with a rough car file in a copy outside the repository, built without proofs.

### What works without a change

Tyres, chassis, contact, tow, the engine's sound, laps, setups, changing the car, power steering, and grip and size from the car: steps 1 to 3 of the GT3 car did that work. `sim/powertrain/src/all/friction.rs`, which has the differential, knows no axle.

### Where rear-wheel drive is built in

| Where | What | What the front needs |
|---|---|---|
| `sim/powertrain/src/all/driveline.rs`, `gearbox.rs` | The rear axle turns with the gearbox, and the front one rolls freely. Speed for shifting comes from the wheels. | The axle from the car, for joints, brake share, free wheels and `drive_torque` |
| `sim/car_file/src/all.rs` | No key for it | `drive = front` in `[powertrain]`. Without it, the rear. So no existing file changes, and neither does its number. |
| `sim/aids/src/all/drive.rs`, `reference.rs`, `brakes.rs` | Traction control watches the rear wheels, the car's speed comes from the front ones, and the engine's torque goes off the rear axle | The other axle in each, and section 5 |
| `sim/sim/src/all/compose.rs` | `road_spin`, which guards the shifts down, has the rear radius. The aids get the torque of the rear wheels. | The driven axle's |
| `sim/sim/src/all/info.rs` | `STEADY`, the share of the grip that a steady turn gets, fits a car driven at the rear | It stays, since it errs to the safe side: 12.2 m/s² by this rule, and 13.2 in the steady turn. The GT3 car has 12.9 and 13.6. |
| `sim/driver/src/all/limits.rs`, `control.rs` | The computer's driver spends the rear tyres' grip on the throttle, takes the differential's lever and the gears from the rear axle, and shifts by it | The front ones. The trial left out what the locking does under power, which has to come back for the front. |
| `types/src/all/car.rs`, `game/laps/src/all/head.rs` | `CarInfo` has no driven axle | One more field, which a kept lap may lack |
| `game/input/src/all/shifter.rs`, `rumble.rs` | Shifts by the rear wheel's radius. Traction control shakes for the rear wheels. | From `CarInfo` |
| `game/audio/src/all/scene.rs` | The gears whine with the rear wheels, one of which is often in the air here | From `CarInfo` |
| `sim/chassis/src/all/dynamics.rs` | `rack_force` has no part from the drive | The pull under power, section 5 |
| `game/setups/src/all/words.rs`, `tools/check_setups` | Help, remedies and limits for a car whose tail comes out under power | Texts of their own, section 5 |
| `simlab`: `estimate.rs`, `drive.rs`, `speeds.rs`, `tyres.rs`, `bicycle.rs`, `traction.rs`, `bench`, `rig/src/dyno.rs` and `drive.rs`, `kerbs/src/trip.rs`, `ride/src/plane.rs`; `simlab/check/handling.py`; `game/input/lab`; `tools/track/lap.py` | They hold, start or expect driven rear wheels | The driven axle, and other ways to start a slide |
| `game/view/src/all/coupe.rs` | A made-up body is closed if its grip grows with the square of the speed by more than 0.001 | This car has 0.0007, so it needs a better sign |

The rear axle goes by many names: wheels 2 and 3, `radius[1]`, `rear.wheel_radius`, `rear.tyre_radius`, `rear_radius`, `whole.rear.radius` and `rear_axle.radius`. Step 1 looks at each place with one of them. What means the rear as a place, such as toe or a tail that comes out, stays.

### The rough car, measured

| | Roadster | GT3 | Rough touring car |
|---|---|---|---|
| Lap by the computer's driver | 115.7 s | 92.7 s | 102.2 s, never off the track |
| 0 to 100 km/h | 5.6 s | 3.1 s | 4.5 s with traction control, 5.8 s without |
| **In a steady bend of 60 m, third gear, no aids:** | | | |
| Lifting: the bend gets tighter by | 27 to 37% | 21 to 25% | 21 to 26% |
| Full throttle: the bend changes by | -7 to +15% | -21% | -30%: it runs wide |
| Full throttle: the tail comes out by | up to 22° | 1° | 0.5° |
| A quarter of the brakes: the tail comes out by | 13 to 16° | 3 to 4° | 9 to 14° |
| Inner rear wheel in the air | never | never | nearly always on the brakes, and mostly when lifting |

The bends are taken at 85 and 95% of each car's grip.

What the trials showed:

- **The other two cars don't change.** `simlab hashes` gives the same numbers for both, with and without the change.
- **The front does all the work.** In the middle of a bend the front tyres use 80 to 100% of their grip and the rear ones 40 to 50%. So the front treads reach 132 °C while the rear ones stay at 59 °C, and laps get slower by up to 1.1 s.
- **Traction control chokes the car in a tight turn.** With a full stick and full throttle it falls from 60 to 30 km/h within 3 s, which on a keyboard would be every hairpin. The main cause is found. The control unit forgets the car's speed to the side within a second, so in a steady turn it believes that steered wheels turn too fast. Rear wheels never showed it. With that speed taken from the turn itself, the car ends at 48 km/h, and with 15% slip allowed at 55. Below 40 km/h it still loses speed.
- **The brakes belong further in front.** With 74% there, as first guessed, the car turned round by 57° on half grass. With 84% it is 32°, and the lap is 0.4 s quicker. By hand, the front carries 87% of the weight at 1.5 g.
- **What the differential does isn't settled.** With the foot down in third gear, the bend opens by 39% with 5% locking, 31% with 35% and 29% with 60%. But a lap takes 0.4 s less with 5% than with 60%. More locking pushes the car wide until the inner front wheel spins, and helps only from there on.
- **The help for catching a slide has nothing to catch.** 17 of the 23 checks that fail in `game/input/lab` begin with a slide under power, which this car can't do.
- **Twelve can race.** In five short races they touched once. They change their mind 5.5 times a minute in three of the five, where 4 are allowed, as the GT3 car did.
- **All in all,** 19 of `simlab`'s checks fail, 23 of 277 in the input lab, 4 of the laps', 2 of the steering wheel's, 2 of the kerbs' and 7 of `handling.py`. Most expect a car that is driven at the rear, or have the GT3 car's limits. Real are traction control in a turn, the treads' heat, a rim that swings by itself in 2 of 24 cases, and stops with one side on grass that go 2.7 m aside, where 1.5 are allowed. Steps 1 and 2 have to cure all four.

## 3. The car

**Our own invention:** a five-door hatchback with wide arches, a splitter and a small wing on the edge of the roof or boot. No badge, and nothing that recalls a real make.

Published figures are from the [Audi RS 3 LMS](https://www.audi.com/en/audi-rs-3-lms-2022-14824/technical-data-audi-rs-3-lms-14828), the [Hyundai Elantra N TCR](https://en.wikipedia.org/wiki/Hyundai_Elantra_N_TCR), the [rules for 2026](https://europe.tcr-series.com/pdf/2026_TCR_Tech_Regulations.pdf) and a [thesis on the Honda Civic TCR](https://webthesis.biblio.polito.it/8786/1/tesi.pdf). They say what is usual. No single car is copied.

| | Starting value | From |
|---|---|---|
| Mass | 1305 kg with driver and fuel, 61% on the front axle | 1265 kg with driver and at least 59% (rules), and an estimated 40 kg of fuel |
| Size | 4.60 m long, 1.95 m wide, wheelbase 2.70 m | 4.65 m and 2.67 m (Audi), 4.71 m and 2.75 m (Hyundai), 1.95 m at most (rules) |
| Engine | Four cylinders, 2.0 l, turbo, 250 kW and 420 N m, limit 6900 rpm | 250 kW at 6250 rpm and 420 N m at 2500 rpm (Audi). The limit is an estimate. |
| Gearbox | 6 gears, sequential, a shift takes 50 ms. Ratios 2.85, 2.05, 1.58, 1.27, 1.05 and 0.88, times 3.75. | 6 gears (both). The rest is an estimate. By hand, the power is enough for 256 km/h, and so is sixth. The rough car ended at 235, at the limiter. |
| Differential | Plates, preload 80 N m, locking 35% under power and 15% off it | Plates with adjustable preload (Audi). The values are estimates. |
| Tyres | Slicks, 0.65 m high and 0.27 m wide, the same at all four wheels | 27/65-18 (Audi), 0.675 m and 0.28 m at most (rules) |
| Grip | About 1.45 times the load on the wheel | Estimate: a little less than the GT3 car's |
| Downforce and drag | 0.52 in front and 0.38 at the rear, drag 0.58, in N/(m/s)² | About 0.88 with 57% in front, and 0.58 (thesis, by computer) |
| Springs and bars, front and rear | 105 and 140 kN/m, 15 and 75 kN/m | Estimate: stiff at the rear, so that the car turns. With this rear bar the inner wheel lifts from about 1 g, and a stiffer one does nothing more. So the range has to begin well below. |
| Brakes | 11 kN m, 82% in front, to be set from 78 to 88% | Discs of 378 and 272 mm (Audi). By hand, and tried. |
| Power steering | 30% for the hands, and a pull with an offset of 0.02 m | Electric (Audi). The values are estimates. |

At 250 km/h the air presses with 4.3 kN, a third of the weight. For the GT3 car it is 9.2 kN.

**Is 102 s right?** In a [qualifying session at Zandvoort in 2024](https://resultscdn.getraceresults.com/2024/Circuit%20Zandvoort/Voorjaarsraces/Supercar%20Challenge%20pb%20Hankook%20-%20Qualifying%202%20-%20per%20class.pdf) the best TCR car was 10% slower than the best GT3 car. Here that would be 102 s. That is another track with other rules of balance, so it only says that the whole is plausible.

**What step 2 found out so far:**

- **The front wheels turn by 32 degrees, like the other cars',** and not by 35. With 35, a rim that nobody holds swung by itself. The margin is small: with the pull at the wheel and a `feel` of 0.35, one rim of 60 swings again, so it has 0.30. With twice the pull, two do.
- **ABS hardly braked the light rear wheels on ribbed kerbs.** In a front-driven car the rear brakes now open as fast as they close.
- **The setup changes little.** In hard turns the inner rear wheel is in the air, and then the rear axle can't carry more, whatever its bar. The bars, the locking and the brake balance, each tried near both ends of its range, changed a lap by 0.2 s at most, and how much a bend tightens on lifting hardly at all. The springs and the final drive weren't tried by themselves. The loosest setup within the ranges didn't spin either. What the limits in `[setup]` hold is how far the car goes aside on the brakes with one side on grass.

**No figures found** for the tyres' grip, the springs, 0 to 100 km/h and top speed. As for the GT3 car, the file says of each value whether it is a source, a calculation or an estimate. Section 10 has the rest of the rough car.

## 4. In and out

**In:** front-wheel drive with its aids and its pull at the steering wheel; the car; choosing it; time trial, laps and ghost; the eight values of a setup, with a steady and a lively one, and their own help texts; then races against up to 11 opponents in the same car, a server with this car for everybody, a model with a cabin, and its sound.

**Out, for now:** races with several classes, four-wheel drive, a wing as a setup value, downforce that depends on ride height, a lag of the turbo beyond what the torque curve has, pit stops, damage, liveries.

## 5. Design

### Which wheels are driven

- **One value in `PowertrainParams`,** from `drive = front` in the car's file. The driveline, gearbox, aids and computer's driver ask for the driven axle and the free one, and nobody asks for a car's name.
- **`CarInfo` gets it too,** for shifting, rumble, sound and the setup page. A kept lap without it means the rear.
- **The other cars stay the same to the last bit.** Each change is a branch for the front, with the old expression left as it is for the rear. Nothing is added that is zero for them, since -0 and 0 are different numbers to `simlab hashes`. The trial adds up all four wheels in `compose.rs`, which happened to show nothing, but is what to avoid.
- **No new field in `AidsState`,** nor in any other state that is recorded. No older recording could be played any more.

### What the control unit believes

| When | Rear-wheel drive, as today | Front-wheel drive |
|---|---|---|
| Off the brakes | The mean of the front wheels | The mean of the rear wheels, and in a turn the outer one, since the inner one is often in the air and keeps the speed that it had |
| On the brakes only | The fastest wheel, and front ones that ABS has let go | The fastest wheel, and rear ones that ABS has let go |
| Both pedals | The faster front wheel | The faster rear wheel, and rear ones that ABS has let go |
| All wheels stand | It opens the rear brakes for a moment | The same |
| No wheel can be trusted | It counts on with the push that it measures | The same |
| Speed to the side at the front wheels | From a sum that forgets | From how fast the car turns, times the wheelbase |

- **All of it for the front only,** so the other cars keep their bits.
- **Traction control in a turn** is judged against a limiter that sees the true slip, as `simlab/src/traction.rs` already has one. Without traction control the car speeds up more, but by spinning its wheels and running wider, so that is no measure. The inner front wheel really turns faster in a tight turn because of the locking. So there the unit listens to the outer one, and the inner one's slip counts by 40%. Going by the inner one, even a limiter that sees the true slip would take a full stick from 60 to 30 km/h.
- **The aids stay available** as for the other two cars (decision 3), although the class allows no traction control, and ABS only in long races.
- **ABS with one side on grass:** the front does 82% of the braking, so unequal front brakes turn this car more. How far apart they may be when they begin to differ is `first_apart` in `[abs]`, or 0.15 without it. This car has 0.03.
- **A rear wheel in the air tells nothing about the speed,** also when ABS has let go of it. This car's light tail bounces over a hump, and the control unit then took the car to be 2.7 m/s slower than it was, for the rest of the stop. So with front-wheel drive, a freed wheel only counts while the road slows it down with the car.

### Pull at the steering wheel

Under power, a front-driven car pulls at the wheel when its two front wheels push unequally, and the locked differential makes them do so in every bend.

- **`offset` in `[power_steering]`:** how far outside its steering axis a wheel is pushed, in m, 0 if missing. The rack gets `offset * (right push - left push) / steering_arm`, where a positive force steers to the left. It has to be in this section, because laps and lines leave it out of the car's number. So it can be tuned later without ending a lap.
- **The push is the drive shaft's torque by the wheel's radius,** and not the tyre's whole force, or ABS would tug at the wheel too. A car without the key skips the sum.
- **How much:** by hand, in third gear with full torque the differential holds back 962 N m, which is 3.0 kN between the wheels. With 0.04 m, an estimate, that is 0.9 kN at the rack, where a fast bend has 3.5 kN. It turns round when the inner wheel begins to spin, which is a jump of up to 1.8 kN. So it starts at half of that, 0.02 m, and the owner raises it. Beyond that a rim begins to swing by itself, which `feel` then has to make up for.
- **It comes in step 2,** once the rim no longer swings by itself. It goes through the power steering and the limiter of the motor like every other force.

### Heat of the tyres

One `[tyre_heat]` serves all four tyres, and stays that way. Fronts that run hot and rears that stay cool are true to such cars. The values are tuned so that the front stays within the full grip on a clean lap at the limit, and overheats when somebody slides it. Only if that can't be had, the section may exist once for each axle.

### Setup

The eight values stay. Their texts, remedies and limits depend on the driven axle:

| | Rear-wheel drive | Front-wheel drive |
|---|---|---|
| Rear bar | Stiffer: the tail helps to turn. Softer: earlier on the throttle. | Stiffer: it turns better, and the tail comes round when you lift. Softer: calmer. |
| Locking on the throttle | More: it runs wide out of corners | More: it runs wide under power. Less: it turns better on the throttle. At 100 km/h it turns with 12.91 m/s² with one step less, and 12.78 with one more. |
| "It runs wide when I get on the throttle" | Less locking, then a softer front bar | Less locking, then a stiffer rear bar |
| "The tail comes round on the throttle" | Softer rear bar, then a stiffer front bar | "The tail comes round when I lift": more locking off the throttle, then a softer rear bar |
| The first of the two limits in `[setup]` | Where a slide under power can still be caught | How far it goes aside when it brakes with one side on grass |

- **`tools/check_setups`** has each sentence with the number that it is about. For this car it measures the locking in a hard turn under power, and the bars and springs by how hard the car turns after a lift at 150 km/h. Out of a slow bend one step of locking makes no difference.
- **The limits need numbers of their own.** This car has 39% of a bend's load transfer in front, and the GT3 car's limits are above 46%. With those, `Garage::fit` quietly turned the rough car's "Lively" back into Standard.

### The body that is made up

`coupe.rs` told a racing car by its downforce, of which this one has little. Slicks are the better sign: what a car holds in a slow turn, which is 9.4 m/s² for the roadster, 12.2 for this car and 12.9 for the GT3 car. The sound goes by the same. The centre of mass lies 0.38 m further forward here, so the roof, the driver and all that is inside are placed from the axles. That body is now only for a car file without a model of its own.

### Races, server, model and sound

As for the GT3 car, whose steps 4 and 5 make them ready for any car: `falkenbruch.touring.line`, `car = touring` in `server.txt`, `assets/cars/touring.py`, `touring.model`, and a voice with four cylinders, a turbo's whistle and gears that whine.

**Without a line for this car on a track,** "Race" is against roadsters, and its page says so. That is as the GT3 car's step 4 left it for every car without a line. "Multiplayer" changes to the server's car, so it works too.

### Best times

`PHYSICS` is one number for all cars, and its reference drives had driven rear wheels only. A change to front-wheel drive alone would have passed unnoticed, and this car's times would have stayed although they were no longer comparable. Since 2026-12-27 `simlab/physics` also drives its car with driven front wheels, and smaller ones behind, down a slippery slope without aids and with them. They were written by `physics rounding`, so nobody's times ended. From now on, a change to front-wheel drive ends those of all cars. The release of that day still has the old drives, but its cars drive the same.

## 6. Steps

One branch for each step, each on its own useful and safe to merge. After every step `ci.sh` and `game/check.sh` pass, and both older cars have the same `simlab hashes` as in the commit that the branch began from.

| Step | Needs | Work | Done when |
|---|---|---|---|
| 1. Front-wheel drive | **Nothing** | First the field in `types`, as a commit of its own, since it proves every package again and others build on it. Then the table in section 2 down to the sound, and what the control unit believes. | `physics check` and `races rules check` say what they said. A lap from before is still a best time and a ghost. All proofs pass. The GT3 car's file with `drive = front` drives, shifts, brakes and turns. Traction control in a turn keeps within 10% of the speed that the true slip allows, also with a full stick. ABS holds with a rear wheel in the air, all wheels locked, half on grass, both pedals and in reverse. A tick takes no longer (`simlab/bench/run.sh`). |
| 2. The car | Step 1 | `touring.car` with a reason for each value; `simlab`, `handling.py`, the input lab and the rig ask for the driven axle; the pull at the wheel; heat; ABS on half grass; steady and lively setups, their limits and texts | `tools/check_car` passes but for races, which are step 4's, and `check_setups --all` once. Each limit that differs says why. Live tyres cost at most 0.2 s a lap, and the front treads stay within their full grip. With one side on grass it goes at most 1.5 m aside. No rim swings by itself with the pull on. "Steady" and "Lively" differ from Standard after `fit`. It can be driven with `--car`. |
| 3. Choosing, and **first test drive** | Step 2 | Third in the list of cars and its two arrays, the name in the title and on a kept lap's page, the made-up body | It can be chosen, with its own laps, ghost and setups. `game/check/parts/cars.sh` also takes a third car before the second has come, and a file that can't be read: the old car and its setup stay together, and the setting goes back. The ghost isn't looked at: the laps hear of a car only once it has come. The owner has driven it and says what to change. Steps 2 and 3 repeat until it feels right. **Then the size is fixed.** |
| 4. Races and server | Step 3 and **GT3 step 4** | Line, opponents, the server's `car` | `check_races` keeps its limits with this car. `online.py` joins a server that has it. |
| 5. Model and sound | Step 3 and **GT3 step 5** | `touring.py`, `touring.model`, the voice | First a grey shape to accept, then the whole. `tools/looks` has pictures of it, and the other cars' don't change. |
| 6. Finish | Steps 4 and 5 | The reference drive with front-wheel drive; `CONVENTIONS.md`, `M4-OPPONENTS.md`, `NEWS.md`, the page on itch.io | Merged. The release and the owner's server need their own go-ahead. |

**A lap between 100 and 104 s is plausible, and not a goal.** Tuning the grip to reach it would only hide another mistake.

**To try in the first test drive:** the slow bend at 2150 m: brake late, lift as you turn in, and wait before the throttle. The fast ones at 200 and 1500 m, once with a lift in the middle. A start with and without traction control. A lap by keyboard. Does it pull itself out of a bend, or does it only run wide? Is it fun, although it never slides under power? With a steering wheel: is the pull under power too much?

### What touches the same files

| Work | Files | What to do |
|---|---|---|
| GT3 step 4 | `game/src/racing.rs`, `net`, `server/src/files.rs`, `tools/server/pack`, `tools/check_car`, `simlab/race`, `sim/racecraft`, the line files | Steps 1 to 3 stay out of all of them, but for `check_car`. |
| GT3 step 5 | `assets/cars`, `tools/looks`, the cockpit camera | Its scripts should take the car as an argument, so that step 5 here adds a file. |
| The second track | `content/tracks/*.line`, one for each track and car; `simlab/race`; the start screen; `ci.sh`; `tools/looks` | Whoever merges second makes the missing lines: with three cars and two tracks they are six. |
| Race rules | `sim/race`, `sim/racecraft`, `race_page.rs`, `net/wire` | Only step 4 here touches them, and only by its line and numbers. |
| `types` | `CarInfo`, by everybody who needs a number of the car | Step 1's first commit is announced and merged early. |
| `ci.sh`, `simlab/src/estimate.rs`, `garage::expected` | Everybody adds lines | Keep the additions small, and merge often. |

## 7. Tests

What is new, and which mistake it finds:

| Test | Mistake | Kind and time |
|---|---|---|
| The GT3 car's file with `drive = front`: the engine turns wheels 0 and 1, the rear ones roll freely, shifting goes by the front | A place that still means the rear wheels. Its wheels are 0.340 and 0.355 m, so a wrong radius shows, which with the other two cars it wouldn't. | Unit tests in each package, no time to speak of |
| `simlab hashes` of both older cars, before and after | A change to them that nobody wanted. `physics check` and `races rules check` have a reference car of their own and don't see the GT3 car. | By hand at each merge, seconds |
| The same for this car between Rattle and stock Rust, in the step `same` of `ci.sh` | Other bits on Windows and Mac than on a Linux server | Exists for the roadster, seconds |
| Full throttle in a turn, against the limiter that sees the true slip | The choking of section 2 | Rows in `simlab traction` and `hills`, under 1 s |
| Lift in the middle of a bend: the nose turns in, and the tail stays. With a knock at the tail besides, the car spins, and somebody who reacts after 0.15 s and floors the throttle catches it. | A car that spins when one lifts: 5% less grip at the rear fails already. A filter that countersteers too late or too little shows only with the other two cars, since here the throttle does most of it. | In the input lab, in place of the slide under power, under 2 s |
| The pull: more push on the right steers left, equal push does nothing, and it turns round when one lifts | A wrong sign, which would make the wheel fight the driver | A unit test |
| A lap file without the driven axle is read | Lost laps | A unit test |

**Each is tried once with the mistake planted:** the free axle swapped with the driven one, the rear radius with the front wheels, the sign of the pull reversed, a third car in the list with the second one's folder.

**How long the checks take:** `tools/check_car` for a third car took 84 s here, with the PC more than twice as busy as it has threads, and 330 s of computing in all. `ci.sh` runs it beside its other steps, but takes only 3 minutes today, so this can add more than the 10 s that are allowed without asking (decision 5). `simlab all` repeats `threads`, `bench` and `csv` for every car, which are about the program and not the car. Running them for the roadster only makes some room. Step 2 measures both on a quiet PC. `check_setups` with this car runs by hand, when the car changes, as for the GT3 car.

## 8. Risks

- **It may only run wide.** The first test drive decides. What helps, in this order: a softer front or stiffer rear bar, the locking, brakes further back, more grip in front.
- **Something still means the rear wheels** and no test notices, since the game works. The search in section 2 and the car with two radii are there for that.
- **The control unit is the hardest part.** A wheel in the air, a locked one and a spinning one look alike to it. If traction control or ABS can't be made good in step 1, the step isn't merged with a weaker check.
- **The pull at the wheel with a strong motor.** The limiter of [M3](M3-WHEELS.md) holds it like any other force, but nobody has noted how this car feels with a real wheel.
- **Estimates:** grip and springs. The lap time against the GT3 car, from another track, is the only check from outside.
- **Several build at once.** `types`, `simlab` and `ci.sh` are where they meet.
- **Going back is easy.** Without its line in the list, the car is gone, and its laps and setups stay in their folder. An older version of the game refuses a file with `drive = front`, and doesn't drive it wrongly.

## 9. Decided overnight, for the owner to confirm

The owner asked for the car, under a free name. For the work on the night of 2026-12-27 they wanted the recommendations to be taken, and can still change each of them:

1. **The name is "Touring Car".** Otherwise: "Tourer" or "TC". It is one line to change.
2. **The body is a five-door hatchback.** Otherwise: a saloon with four doors, whose boot carries a larger wing.
3. **ABS and traction control stay available.** Otherwise: neither, as in the real class.
4. **Steps 1 to 3 are built now, beside the GT3 car's steps 4 and 5,** and stay out of `main` until the owner has driven the car. Otherwise: all of it once the GT3 car is finished.
5. **`ci.sh` checks this car in full, also if that takes more than 10 s longer.** Step 2 says how long it is. Otherwise: only by hand when the car changes, which finds a mistake in shared code later.

## 10. The rough car's other values

What section 3 doesn't have, so that the measurements can be repeated. What is missing here is as in `gt3.car` at 5e594a0. All are estimates or worked out by hand, and step 2 replaces them.

```
[chassis]        inertia = 412, 1865, 2002   mass_height = 0.47   steering_lock = 0.61
                 steering_trail = 0.03   steering_arm = 0.13
[front_axle]     track = 1.68   bump_travel = 0.06   roll_centre = 0.04   unsprung_mass = 42
                 bump_damping = 6114   rebound_damping = 9783   brake_slope = 0.04   drive_slope = 0
[rear_axle]      track = 1.68   bump_travel = 0.06   roll_centre = 0.09   unsprung_mass = 38
                 bump_damping = 5505   rebound_damping = 8808   brake_slope = 0.12   drive_slope = 0
                 droop_travel = 0.02, which is wrong: the spring is at rest after 0.015
[powertrain]     torque = 0 : 120, 104.7 : 200, 209.4 : 360, 261.8 : 420, 418.9 : 420, 575.0 : 410,
                          654.5 : 382, 712.1 : 345, 750.0 : 300
                 gear_ratios = 2.85, 2.05, 1.60, 1.31, 1.11, 0.96   engine_inertia = 0.14
[front_tyre] and [rear_tyre]   grip_forward = 1.4935   grip_left = 1.45   nominal_load = 3200
                 stiffness_forward = 34   stiffness_left = 24
[tyre_heat]      surface_capacity = 2200   core_capacity = 15000
```

## 11. What step 2 decided

As of 2026-12-27, with `tools/check_car content/cars/touring.car` passing.

**A. The owner said yes to both limits**

| | Best possible stop | The car | Allowed: 10% more |
|---|---|---|---|
| Stop from 250 km/h, touring car | 141.1 m | 142.7 m | 155.2 m |
| The same, GT3 car | 116.8 m | 119.4 m | 128.5 m |
| The same, roadster | 192.4 m | 194.7 m | 211.6 m |

`simlab` works out the best one for each car. Before, 140 m were allowed for both racing cars, and nobody asked it of the roadster. And the spin with the brakes held begins at 2.0 rad/s for this car in place of 3.0, so that it turns once and has speed left, like the others.

**B. Decided without the owner,** each only for a car with driven front wheels. The roadster and the GT3 car keep every limit.

| | Now | Why |
|---|---|---|
| 3. 0 to 100 km/h, foot flat, no aids | At most 5% quicker than the best start, and no upper limit. It takes 5.77 s. The start with limited slip keeps its 5%, and is 1% off. | First gear pushes harder than the front tyres hold |
| 4. Slip of the driven wheels in the same start | Only asked of the start with limited slip | The same |
| 5. Fastest circle | Only at speeds that the engine can hold there, by calculation. 250 km/h goes, and 100 to 200 stay. The GT3 car has to manage all four. | Flat out it stays at 230 km/h there |
| 6. Grip lost after 10 s of wheelspin | In second gear, and at least 1%. It loses 2.0% at 117 °C. | In first the treads reach 103 °C and hold in full to 110 |
| 7. Treads on a lap | From 50 °C in place of 65. They have 56 to 111. | The rear tyres have little to do, and grip is full from 55 |
| 8. The first lap on cold tyres costs | From 1 s in place of 2. It costs 1.3. | This compound is at its best from 55 °C, the GT3 car's from 70 |
| 9. Slides in the input lab | They begin with a lift and a knock at the tail, and end with full throttle and countersteering. That a slide isn't caught with the foot where it was isn't asked. | It never slides under power. After the knock, who lifts and does nothing spins, and countersteering alone is enough at low speeds. A lift without a knock may not bring the tail out by 10°. |
| 10. A locked wheel in the hairpin | Only the outer rear wheel counts, besides the front ones | The inner one is in the air, and rolls again within 0.1 s of coming down |
| 11. 0.85 of the stick at 30 km/h | 76% of the best turn in place of 82. It gives 78. | The best turn needs the whole lock |
| 12. The gamepad's motors at full throttle in a tight bend | Only the light one | The front wheels slide, and the tail doesn't |

**Setups of this car** may miss five limits by a little, as those of the GT3 car may: 1.889 m aside in the change of lane, where 1.9 are needed (1% is allowed), 1% more grip on a circle with twice the front bar, where the rear one is at its stiffest and the rear tyres give way first (1% is allowed), 20% more time until locked wheels roll again, 16% more time for the stop after driving backwards (2.2 s are allowed, and it takes 2.543 with the longest final ratio and the most brake in front together; the owner agreed on 2026-12-27), and the outer wheels may leave the kerb at full throttle.

Rows 6 to 8 rest on the compound's curve, which is an estimate. The front treads reach 111 °C where full grip ends at 110, so "within their full grip" is missed by 0.3% of grip.

The brake balance goes from 0.78 to 0.85, which is 0.03 more than the car's own, about as much as in the other two cars. With 0.88 it stopped in 8.0 m with its left wheels on a kerb, where 7.1 m are possible on a smooth road, and the check fails.

**C. Faults that were mended:** ABS hardly braked the light rear wheels on ribbed kerbs, a rim swung by itself, and the control unit took a rear wheel in the air for one on the road when the car rolled backwards. The lab's driver with keys let any car drift by half a metre before they pressed one, and now by a third.

**D. The setup changes this car little.** Section 3 has the reason. If it only runs wide in the test drive, the bars won't cure it.

**E. Thin margins**

- One side on grass, furthest aside: 1.481 m, where 1.5 are allowed. It was 1.448 before ABS was mended. The loosest setups reach 1.55, within the 5% that `check_setups` gives them. For that, the limits of this car's setups became narrower, 0.367 and 0.343 in place of 0.355 and 0.331.
- Change of lane on the brakes: 1.926 m, at least 1.9.
- Stop in reverse: 2.145 s, at most 2.2.
- Grip lost in a locked stop: 5.2%, at least 5.
- One step more brake in front, 83%: wheels that were locked take 0.22 s to roll again, where 0.2 are allowed. A setup gets 20% more there.

**F. The seven differences in `handling.py` are solved.** The simulation is right, and the second model lacked something. Spinning wheels resist being turned with the car, which leans it out of the bend: 4 wheels of 1.5 kg m² at 60 rad/s and 0.49 rad/s are 177 N m. It mattered most here, since the stiff rear takes most of it. With that moment in the model all three cars agree. It leaves up to 93 N for this car and 97 for the GT3 car, where about 100 and 113 are allowed. That comes from this model turning 2 to 3% less with this car, and from the weight that shifts as the body rolls, which `handling.py` leaves out and says so.

**G. For step 4:** with a practised line, the strongest opponent gets to 60 m from the grid 0.023 s after somebody who holds the throttle down, where 0.01 are allowed, and the weakest 0.255 s, where 0.21 are. The other two cars are at 0.001 and 0.2. Section 13 has what became of it.

## 12. What step 5 decided

As of 2026-12-27. The owner accepted the shape: longer and flatter than a compact hatchback. The rest was decided without them, and each is a few lines to change.

- **Paint:** the colour is the game's, as for every car. One wide dark stripe runs over the middle, with a thin one on each side.
- **Lamps:** two lenses with a line of light below them in front. Behind, a band of light round two cells, which goes round the car's corners.
- **Inside,** the tub and the roll cage are its own. Dashboard, display, seat and steering wheel are the GT3 car's. The driver sits on the left, 0.33 m further back than in the GT3 car.
- **`[body]` in the car file** follows the accepted shape: the deck is 0.93 m high in place of 0.95, and the roof is wider and its middle further back. These are the points that touch walls and the ground, so the car's laps from before don't count any more.
- **The turbo** whistles from about 2 to 5.4 kHz as it spools up, over about a second, and hisses for a moment when the driver lifts. Under full load at high engine speeds the engine covers it. A racing car with four cylinders or fewer has one, which needs no new line in the car file. The roadster and the GT3 car sound the same to the last bit. The other cars in a race are heard without it.

## 13. Races

As of 2026-12-28. Where nothing else is said, it is about the Falkenbruchring.

- **The lines** are `content/tracks/falkenbruch.touring.line`, `rabenkamm.touring.line` and `moewenkai.touring.line`. `ci.sh` makes them again and compares them, in its steps `touring` and `laps`. After a change to the car or its driver, copy the new ones, from where `ci.sh` says.
- **The start was lost by the driver, not by the car.** The front wheels slip more than driven rear ones, so the engine asks for second gear at 17.9 m/s, where first would still do by the driver's own rule. It shifted straight back down, and up again. And it steered towards its line while the front wheels were spinning, which costs push. Now a driver with driven front wheels never shifts down before the start is over, and steers less the more its wheels spin, unless somebody who is slower by more than 1 m/s is less than 40 m ahead, in any lane. With driven rear wheels it does what it always did.

| 60 m from the grid | Before | Now | Allowed |
|---|---|---|---|
| Throttle held down | 4.417 s | 4.417 s | |
| Strength 100 | 0.023 s later | 0.001 s earlier | 0.01 s later |
| Strength 0 | 0.255 s later | 0.208 s later | 0.21 s later |

- **When somebody stays on the grid,** the others have to turn out of the queue at once, and holding the wheels straight cost them 15 m. So then they don't: 11 opponents behind a car that stands get 294 m far in 12 s on average, over 10 grids, as far as if they always steered in full.
- **A car that is about to shoot past its lane steers in full, too.** Held straight, four cars in 150 races went off the road before the line, for up to 1.5 s: they changed to the outer lane where the road bends, and steered back too little. Now it steers in full once it would be more than 3 m past its lane a second later, if the lane went straight on. A tight bend just after the grid would make it notice later on the outside. At 2 m, a driver at strength 0 loses 0.216 s at the start, and at 3 m nothing.
- **On an outer lane the front tyres ran out of grip.** Driven front wheels have to steer as well, but the driver still opened half the throttle when they were past their peak. Now it gives them the least throttle from 1.05 of their grip on, and all of it only below 0.85. Driven rear wheels keep 1.25 and 0.95. It was measured with one car alone on a lane 5.2 m to either side, at all the grip:

| | Before | Now | GT3 car | Roadster |
|---|---|---|---|---|
| Farthest from the lane, right | 2.98 m | 0.49 m | 0.47 m | 0.35 m |
| Farthest from the lane, left | 17.10 m | 0.45 m | 0.45 m | 0.26 m |
| Lap on the lane, right | 110.54 s | 110.05 s | | |
| Lap on the lane, left | 116.11 s | 109.97 s | | |
| Lap on the practised line | 101.69 s | 101.64 s | | |

- **The planned speed wasn't the cause.** The plan leaves out what the driven wheels push against the air and the rolling tyres. Counting it in changed nothing: 3.05 and 17.57 m.
- **`races rules check` has a race with front-wheel drive,** so that a change to these drivers is noticed before it leaves old recordings that come out differently. One race can't reach every rule: with its first seed it was the same without the rule for a car that shoots past its lane. With the seed that it has now, it isn't.
- **The margin at strength 0 is thin.** 0.2 s of it are the time that this driver waits on purpose, and the rest is what the steering still costs.

### The 150 races

**All nine limits hold on both tracks,** with the opponents' drivers of `e01dc5a`, which are in `main`. `RULES` in `sim/racecraft/src/all/rules.rs` was 501fd75b08eac8ab. With another value the drivers, the rules of a race or the physics have changed, and the numbers may no longer hold. They are the races of `tools/check_races` from the seeds 101, 201 and 501, with limits and seeds as for the other cars. With the drivers of the release `6b46037`, two limits were broken on the Falkenbruchring:

| | Allowed | Falkenbruchring, drivers of `6b46037` | Falkenbruchring, `e01dc5a` | Rabenkamm, `e01dc5a` |
|---|---|---|---|---|
| Contacts a race up to the end of the first bend | 2 | 0.00 | 0.00 | 0.03 |
| Contacts a race after it | 1 | 0.15 | 0.06 | 0.05 |
| Hardest contact after it, by seed | 5 m/s | 3.35, **9.67** and **5.04 m/s** | 3.32, 3.75 and 0.00 m/s | 2.12, 4.13 and 2.70 m/s |
| Stranger hit from behind | 0 | 0 | 0 | 0 |
| Changes of mind, a minute and car | 4 | 1.26 | 1.20 | 1.20 |
| Longest time off the road, by seed | 1 s | **3.00**, **2.37** and **2.03 s** | 0.00 s with each | 0.00, 0.00 and **1.74 s** |
| Cars out, and faults | 0.01, and 0 | None | None | None |
| Pairs side by side that hit each other | 0.04 | 0.01 | 0.01 | 0.01 |
| Hits by the stranger above 2 m/s | no limit | 85 | 63 | 62 |
| Those above 10 m/s | no limit | 9 | 1 | 1 |

Of a greatest number, the middle one of the three seeds counts, and none may be over twice the limit. That is why the Rabenkamm's 1.74 s are allowed.

- **One driver left the road by itself.** In race 519 on the Rabenkamm, nobody touched it. In the first lap it came into the bend at 2650 m on an outer lane, with another car 10 m behind on the inside. Its front tyres were at their grip for 3 s, it ran wide by 6 m and was off the road for 1.74 s. [RACECRAFT.md](RACECRAFT.md) has the cause, a way that it can't slow down for, as open for step 3.
- **The stranger can still ram somebody at the first bend of the Falkenbruchring.** One hit above 10 m/s is left there, 14.0 m/s in race 228, at the same place as those below. That car stayed on the road. No case in 150 races still allows for up to about 2 in 100. If one comes back after a change to the drivers, what follows says where it comes from.
- **On the Möwenkai, the 150 races with this car haven't been run to the end.** The starts, the 20 laps, `rude`, `strangers` and `chase` keep their limits there, with the drivers of `cc1f773`: "What step 3 found" in [TRACK-3.md](TRACK-3.md) has the numbers. With those of `da2f1bd`, one opponent ran into another at 5.3 m/s when somebody stayed on the grid, which has been mended.

**The other trials** of `tools/check_races` that were run hold their limits, with the same drivers:

| | Allowed | Falkenbruchring | Rabenkamm |
|---|---|---|---|
| Start to 60 m at strength 100, against full throttle | 0.01 s later | 0.001 s earlier | The same |
| The same at strength 0 | 0.21 s later | 0.208 s later | 0.200 s later |
| `rude`: hits on who brakes, stands, comes the wrong way or weaves | None, and up to 2 m/s on who weaves | None in 32 trials | None in 160 trials |
| `strangers`, who brakes early: speed of the hits for each trial | 0.5 m/s | 0.02 m/s | 0.02 m/s |
| `strangers`, who comes back onto the road | 1.5 m/s | 0.50 m/s | 0.06 m/s |
| `chase`: a quicker car gets past, of 50 | 45 | 50 | 50 |
| 20 laps with twelve cars: hardest contact | 5 m/s | 2.88 m/s | Not run |
| 20 laps: contacts after the first bend | 1 | 1, just at the limit | Not run |

- **Who comes back onto the road can be hit hard.** On the Falkenbruchring there were 6 hits in 128 trials, at up to 21.8 m/s, and one of the 6 went into that car's tail. Only the average has a limit.
- **Not run:** the 150 races on the Möwenkai, `tools/check_races --rules` with this car on any track, and the 20 laps on the Rabenkamm. Those were stopped on 2026-12-28, when it was decided that these drivers will be replaced. The owner has postponed that since.
- **Who repeats this:** nobody for this car alone. The thread of the opponents' drivers owns the races of every car on every track, and drives them once the owner has tried the new drivers.

### What broke the limits with the drivers before

**The stranger causes every case above 1 s off the road.** It drives a line of its own and brakes only for cars in its own lane. At the first bend it comes in on the outer lane at 45 m/s, and turns in on a car that has been ahead on the inner lane for a while and brakes to about 30 m/s. The last race is one of the four of `ci.sh`, whose step `touring` failed because of it:

| Race | Lap | Speed of the hit | Off the road |
|---|---|---|---|
| 113 | 1 | 16.0 m/s | 2.89 s |
| 131 | 3 | 18.4 m/s | 3.00 s |
| 212 | 4 | 18.0 m/s | 2.37 s |
| 512 | 5 | 10.4 m/s | 2.03 s |
| 4, over three laps | 3 | 19.2 m/s | 9.93 s |

**The hardest contacts** are races 218 and 504. There the stranger comes past at higher speed and turns in across the other car's nose. That one is then behind, so the hit counts as the opponent's.

**The other two cars** in the same 150 races, with the program of `main` at 6b46037:

| | Touring car | Roadster | GT3 |
|---|---|---|---|
| Races with an opponent off the road for more than 1 s, per 100 | 2.7 | 0 | 0 |
| Longest time off the road | 3.00 s | 0.00 s | 0.64 s |
| Hits by the stranger above 2 m/s, per 100 races | 57 | 51 | 27 |
| The hardest of them | 18.4 m/s | 9.9 m/s | 8.9 m/s |

**Two ways out were looked at.** Neither is built, since the new drivers keep the limits without a gentler check. Today's stranger and the drivers before are meant here.

1. **Count time off the road separately after a hit by the stranger:** if it hit that car from behind at more than 2 m/s, without having been beside it in the 2 s before, and the car left the road within 10 s. All five cases would have moved into the second number, which would need a limit of its own. The hardest contact would still have failed, with 5.04 m/s.
2. **Let the stranger also brake for cars on the lane that its own line reaches within 2 s.** This was tried outside the branch, in the same 150 races with this car. "Old mistakes" are opponents who expect of people what they did before `aca3e86`:

| | Today's stranger | The other one | Old mistakes, today's | Old mistakes, the other one |
|---|---|---|---|---|
| Hardest contact, 5 m/s allowed | **5.04 m/s** | 2.98 m/s | **19.51 m/s** | **5.30 m/s** |
| Longest time off the road, 1 s allowed | **3.00 s** | 0.00 s | 0.67 s | 0.67 s |
| Times the stranger was hit from behind, none allowed | 0 | 0 | **1** | **1** |
| Hits by the stranger above 2 m/s | 85 | 5 | 49 | 8 |
| Those from behind, without having been beside | 26 | 0 | 9 | 0 |
| Contacts above 2 m/s that count against the opponents | 22 | 3 | 27 | 12 |

- **It still gets in the way, but less.** In the 50 races from seed 101, somebody is close behind it in its lane for 8.3 s a race instead of 10.0, it cuts in 0.7 times instead of 1.2, and it is beside somebody for 4.6 s instead of 6.1.
- **What the check would lose:** the other stranger never drove into anybody's tail. So nothing would show any more what the others do when somebody has just been rammed. The 19.51 m/s are such a case: in race 543 the stranger rammed a car, and a third one drove into that. The other stranger didn't find it.
- **Not tried:** the roadster and the GT3 with the other stranger. `races judge`, `strangers`, `stalls` and `clean` use the same stranger, so they would have to be judged again as well.
