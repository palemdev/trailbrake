# M4: opponents

Status: draft of 2026-12-24, reviewed and revised the same day. The owner made the decisions in section 8. All steps are built and tested on the Mac, the limits for the races hold there, and what needed the Linux PC was done on 2026-12-26, except for two measurements. Section 4 says what each step has shown, and where the code differs from this design.

## Overview

The player races against up to 11 cars that a computer drives, over a few laps from a standing start. The opponents have the player's car and the player's physics, and touch, block and tow like real ones.

1. **The driver exists already.** `simlab/lap/driver` laps the Falkenbruchring cleanly in 115.6 s. It gets what it lacks: eyes for other cars.
2. **Overtaking is the work, so it comes first.** Not running into others is one simple rule, but with only that rule nobody ever passes anybody (section 1). An experiment on today's driver has to show clean passes before anything is built on it.
3. **Races are run without a picture first.** `simlab` drives them by the dozen and counts contacts and passes, so racecraft is tuned by numbers before the owner judges it.
4. **A race is as deterministic as a lap.** A recording needs only the start and what the player did, and the server of M5 can run the same code.

"AI" here means planning and rules, and no trained network. A network would need a training setup and weights that nobody can read or tune, and what it is good at, a quick lap, the driver does already.

## 1. Where things stand

Read in the code at 1fd0a8a.

| | Now |
|---|---|
| Driver | Follows a `Plan`, a line with a speed at each place, and gives a `ControlInput`. It sees only a `Snapshot`. It finds its way back after a spin, and reverses after standing still for 1.5 s. It knows no other cars. |
| Simulation | `sim::step` moves one car. The body hits walls and the ground by impulses, inside the step (`touch.rs`, `impulse.rs`). A second car doesn't exist for it, and neither does its air. |
| Session | One car, one thread, 1 ms a tick. It decides by itself when a car is put back, and starts once, before the start screen. |
| Laps | `timing::Timer` drops a lap when the car is put back. Every valid lap goes into the time trial's table. |
| Picture | One car and a ghost. `Light` has room for the dark patch below one car. |
| Sound | One `Voice`, mono |
| Recording | Format 4: one car's inputs, and its whole state at each reset, recovery and reload |

Measured with a scratch program on an Apple M1 Pro, all by stock Rust. The Linux PC has to confirm the times.

| Time | |
|---|---|
| Finding the line from nothing, and practising on it | 3.9 s, and 13 s |
| Working out the speeds for a line that is known | 0.31 ms for the whole lap |
| One car in one tick: step, snapshot, driver | 2.1, 0.6 and 0.1 µs |
| **12 cars in one tick**, without racecraft | **37 µs of the 1000 that there are** |
| One car's sound | 0.18 ms for a frame at 60 Hz |

**Skill is one number.** The driver uses only a share of the grip, and laps cleanly at each:

| Share of the grip | 1.00, practised | 1.00 | 0.95 | 0.90 | 0.85 | 0.80 | 0.70 |
|---|---|---|---|---|---|---|---|
| Flying lap | 115.7 s | 117.7 | 119.5 | 121.5 | 123.9 | 126.7 | 133.1 |

The notes of M1 and M2 have 115.6 s for the driver's best lap. Slower hands and feet changed the lap by 0.02 s, so they are no use for this.

**Twelve cars for four minutes,** with shares from 0.90 to 1.00:

| Drivers | Time that cars spent inside each other | Passes after the first 20 s |
|---|---|---|
| Ignore each other | 203 s, summed over all pairs | not counted |
| Brake for a car that is in their way | 5.7 s, all of it at the start | **None**, also with the slowest in front |

The 5.7 s begin within five seconds of the start, nearly all before the line: both columns pull onto the racing line at once.

With two cars, the quicker one gained about 4 s a lap on its own, and still sat 9 m behind the other after four minutes.

**Leaving the line** is safe if it isn't sudden. The driver was sent to a random place across the track every 4 s, bends included, at a share of 0.95 and on the line that it hadn't practised:

| Time for the move | Off its path, 99% of the time below | Wheels off the track |
|---|---|---|
| 1.5 s | 2.3 m | 1.3 s |
| 2.5 s | 1.1 m | none |
| 4 s | 0.2 m | none |

**A tow** with 15% less drag gains 0.27 s, about 15 m, on the kilometre before the hairpin. With 30% it is 0.55 s, about 30 m. That is for a driver who plans with the lower drag. **Today's driver would throw it away:** it holds the speed of its plan, which counts on full drag, and lifts as soon as it is some 0.1 m/s above it.

**Worn tyres:** at the limit, a driver who doesn't allow for wear drifts from 0.5 to 2.0 m off its line in ten laps.

## 2. In and out

**In:** 1 to 11 opponents, 1 to 20 laps, strength, place on the grid, standing start, contact between cars, tow, places and gaps on the display, results, other cars in picture, shadow, sound and rumble, recordings of races.

**Out:** damage, penalties, flags, qualifying, pit stops, championships, other car types, names and characters, saved races and watching one again, and opponents in the time trial. Mirrors stayed out too, so the display has to show who is beside the player. A mirror came later: [MIRROR.md](MIRROR.md).

## 3. Design

### The line

`content/tracks/falkenbruch.roadster.line` has the offset and the share of grip at each of 1,280 places. `simlab/lap` writes it, for the car as it is in its file, which the setups page calls Standard. It names the track and the car by their hashes.

- **`ci.sh` and the game both check it:** the hashes, the number of places, and that every number is finite and on the asphalt. The reader is tested with mutated files, as `car_file` is.
- **The opponents always drive Standard,** since the line and its limits belong to that car. The player drives the setup that they chose. Both are fixed when the race begins.
- **Without a good line there are no races** on that track, and the menu says so.

### Strength

- **The player sets a number from 0 to 100,** which stands for shares of the grip from 0.60 to the practised line. What 0.60 is worth in seconds has yet to be measured. The field spreads around the number, so there is always somebody to fight.
- **The first suggestion comes from the player's best lap,** by the table above. Without one, it is a share of 0.85.
- **The opponents' order on the grid comes from the seed.** Lined up by strength, nobody would ever pass.
- **Laps vary.** Each opponent's share changes a little from corner to corner, by a generator whose seed is part of the race.
- **They allow for their tyres:** the share is multiplied by the lowest `Wheel::condition` of the four, in the plan and in the steering's limit.
- **No help for whoever is behind,** and no extra power for anybody.

### Racecraft

Ten times a second, each opponent compares about seven ways through the next 6 s, which are 150 to 400 m: its line, the present offset, and moves to both sides. Following, passing, staying side by side and going back to the line all come from this one comparison.

**What a way costs.** The unit is seconds: the time to its end, plus what is lost to cars in the way, less a bonus for each car that it gets past or gets half beside before the next braking. Without the bonus, following wins for ever, since a car that is 3% quicker gains only 9 m in 300.

**The speeds of a way** begin at the car's own speed, gear and place across the track, and end at a speed from which the plan's next bend can still be made. Today's calculation is only for a closed lap, so this is new code. It knows the share of the air, so a driver in a tow gets quicker, and brakes earlier for it.

| Rule | |
|---|---|
| **Sees what a person could** | Snapshots that are 0.2 s old, moved on to now along the track |
| **Expects** | Opponents to follow the way that they chose. The player to keep their offset, and to be no quicker than the place allows, or every braking zone would be a surprise. |
| **Moves** | Take 2.5 s, and longer where the bend already takes the grip. Down to 1.5 s only to avoid somebody. |
| **Commits** | A pass goes on until the car is clear, or is given up if it isn't half beside at the braking point. Each new comparison goes on from the move under way. |
| **Leaves room** | From the first overlap, bumper to bumper, until clear. Between the sides 1.2 m while one of them moves, and 0.5 m after that. Where three don't fit, the last to arrive brakes. |
| **Brakes for a car ahead** | In every tick, whatever the comparison says, by the same sights. If no way fits, the car stays at its offset and brakes. |
| **Defends** | One move for each straight, before the braking, and never towards a car that overlaps. This comes last, once the rest meets its limits. |
| **Gives way** | A car that comes back after a spin waits until nobody arrives within 4 s |
| **Reverses** | Only with 10 m free behind. Standing in a queue or at the lights isn't being stuck. |

**Cost:** seven ways take an estimated 150 µs. Only one car decides in a tick, so that is 18 µs a tick on average. The buffers are made at the start, since nothing in a tick allocates.

**The cheaper alternative** is tried beside it in step 1: five lanes beside the line, whose speeds are worked out once for each race. A decision then only looks them up. If it passes as well, it is taken. It didn't, so the comparison of ways stays (see section 4).

### Several cars in one step

A new `sim::step_together` moves all cars, and `sim::step` stays as it is.

1. **Air.** Each car's share of it follows from where all cars were after the last tick, so their order doesn't matter.
2. **Forces.** Each car goes as far as today's step does before it looks for walls.
3. **Contact.** Cars that are near each other form a group. All contacts of a group, with cars, walls and the ground, are solved in rounds as `stop` does today, always in the same order. It uses the speeds at the end of the tick, so a blow is found before the cars are inside each other. At 100 m/s they close 10 cm in a tick.
4. **The rest.** Accelerometer, ABS, feedback and the check for faults come after contact, as they do now for walls.

Contact can't come after finished steps. One car would push another into a wall that this one had already dealt with, the second pair would undo the first, and neither the ABS nor the snapshot would feel the blow.

- **Shape:** the body's outline as seen from above, with rounded corners. Cars whose heights don't overlap don't touch. The impulse acts level, and the wheels' travel goes along as with walls.
- **Energy never grows.** The argument in `impulse.rs` holds for a whole group, if both cars give way and the bounce scales all impulses at once.
- **If 40 rounds aren't enough,** what is left of an overlap is pushed out over the next ticks, as `way_out` does.
- **`State::last_blow` gets the blow,** so sound and rumble work as with walls. It hides weaker blows that follow, so the tools count contacts from the solver.

**Tow.** Behind a car, drag falls by up to 25%, less with distance and to the side, and is gone after about 40 m. Of several cars ahead, the strongest tow counts. Downforce stays. A car alone has a share of exactly 1, and multiplying by that changes no bit, so `PHYSICS` stays and **the players' best laps still count**. The ABS keeps counting on full drag, as a real one would. Its tests run once more with a share of 0.75.

### The race

A new crate `sim/race` has a fixed part (track, cars, laps, grid) and a changing one (all that the next tick needs). **Nothing outside decides anything about a race,** so putting back and faults move from the session into it.

**It fits a server too,** as agreed with M5. Its `step` takes an order for each place among the cars: a `ControlInput`, and the wish to be put back or to leave. It doesn't know who gives them. The opponents are in `sim/racecraft`, whose `Contest` asks their drivers and passes their orders on, so that a race still depends only on its start and on what its people did. Places keep their number and may be empty, each car has its own setup, and the race waits for whoever is marked as awaited. Being away and coming back isn't built, and M5 can add it as another state.

| Phase | What happens | Leaves when |
|---|---|---|
| Ready | No tick runs. Each car stands 8 m behind the one before it, left and right by turns, the first one 8 m before the line. The straight there has 121 m, and 12 cars need 96. | The player is ready |
| Lights | 3 to 5 s, by the seed. The race holds all cars on the brakes, in first gear and without throttle, so nobody can start too early. | Lights out |
| Racing | | All people are finished or out, or 60 s after the first of them has finished |
| Over | 3 s later the results open. The race goes on behind them, so that the others can finish. | All are finished or out, but not before the results are open. Or 60 s have passed. When the last person leaves, the race ends in any phase. |

| A car is | | Becomes |
|---|---|---|
| Held | At the lights | Racing, at lights out |
| Racing | | Finished at the line, or waiting after a fault, when stuck, or when the player asks |
| Waiting | Off the road: nobody sees, hits or follows it | Racing, once a place is free. Out, by the rule below |
| Finished | Its time and place are fixed. The driver takes it on at a share of 0.7, the player's too once the results are open. A fault now only takes it off the road. | |
| Out | Off the road for good | |

**Places.** Each car has its progress in metres since the line, below 0 on the grid. It grows and falls with what the car drives, so a car just over the line is ahead of one just before it.

- **A lap counts** if the car went through all sectors in order, also with wheels off or after being put back. It then may have no valid time, but it is a lap of the race.
- **Who misses the start of a sector** stays at that place in the order until they drive through it.
- **The finish:** the first car ends its race after the last lap, and every other one when it next crosses the line, as in real racing. Two in the same tick go by who is further past the line, then by start number.
- **The order:** finished cars by their laps and then by time, the others by progress, and those that are out last. By time alone, a car that was lapped and crosses the line just behind the winner would beat the second one. For the same reason, one that still drives is ahead of a finished one if it will have more laps at the line.

**Being put back.** The place is never ahead of where the car was last on the road, so nobody gains. The race looks back from there every 5 m, up to 300 m. A place is free if no car is within 8 m and none arrives within 4 s. After 5 s of waiting, 8 m are enough, and among 60 places there is always one. If two wait, the lower start number goes first, one in a tick. The tyres stay as worn as they were, and the driver starts with a fresh memory.

- **Whoever missed a sector's start** comes back 1 m before it at most, so that they can drive through it.
- **Faults:** the third within 10 s puts a car out, as the session holds it today.
- **Opponents** that lie on their roof or are stuck for 10 s wait too. After the third time in a race they are out.

**In a tick,** the order is: player's order and drivers, the cars' step, faults, progress and finishes, putting back, phase. A car that faults in a tick can't finish in it.

| The player | Lights | Racing | Over |
|---|---|---|---|
| Pauses, or the window loses focus | No tick runs, so the race doesn't know of it | the same | the same |
| Asks to be put back | Nothing | Waits for a place | Nothing |
| Starts again | A new race with another seed | the same, after a question | the same, without one |
| Goes to the start screen, or quits | The race ends | the same, after a question | the same, without one |
| Presses F5 or changes the setup | Refused, with a notice | the same | the same |

If two of these come at once, quitting comes before a new race, and that before being put back.

**Beginning and ending.** The session has either a drive or a race, and changes between them only from the start screen or the race page. Today it starts once and stays. The old one stops completely first. Then the line is read and checked and all buffers are made. If that fails, the player gets a notice and stays on the page.

**The time trial is safe,** since a session with a race gives no notes of laps at all. A tow would make them quicker. There is no ghost, and the pages for laps and for watching the drive aren't offered.

### Recording

A race gets a kind of file of its own. Single drives stay in format 4, so old recordings can still be read.

- **It has the start:** seed, laps, grid, strengths, tyres, all car files, the hashes of the track and of the line, `PHYSICS`, and `racecraft::RULES`. That is a digest like `PHYSICS`, which tells when a change makes drivers or rules behave differently.
- **Then the orders of its people,** who may be several, coded as today's inputs, and a hash of the whole race each second. That covers drivers, sights, generator, clocks and progress, and not only the cars.
- **Another race is another file.** Races are counted apart, so they push no recordings of single drives out.

### Picture, sound, display

- **Colours:** the car's paint becomes a mesh of its own, in white, for body, cabin and driver. `Draw::tint` then gives each car its colour without another upload. For that, the converter marks this paint in the model's file, since stripe, lamps and helmet have the same material.
- **Speed:** cars that share a mesh are drawn together, which the backend does already if they stand in a row. Beyond some distance, the inside of the cabin, the steering wheel and the calipers are left out. Twelve cars have 1.0 million triangles, and the whole track has 0.71. Only if it is still too slow does a simpler model get made. The target on the RTX 2070 was 4.5 ms then, and is 5.5 ms since 2026-12-27 ([M2-LOOKS.md](M2-LOOKS.md)).
- **Shadows:** each car goes into every map that it reaches, by `Shadows::flags`. The smallest map alone counts within 8 m of the player, so a car beside them would have no shadow otherwise. The dark patch gets room for the four nearest cars.
- **Glass** of all cars is drawn from the furthest to the nearest. All cars of an image are from the same tick, each with its own epoch, so one that is put back doesn't slide across the picture.
- **Sound:** the three loudest opponents get a simplified voice, by distance. A voice changes to another car only if that one is clearly louder, and fades in between. It stays mono in M4.
- **Display:** the starting lights, place, lap, gaps to the car ahead and behind, dots on the map, and an arrow at the side when a car is beside the player. Since 2026-12-26 the [radar](RADAR.md) shows that instead, unless the player switches it off. `game/src` turns the race's state into what `hud` shows, since `hud` doesn't know `sim`.

## 4. Steps

| | Package | Delivers | Check |
|---|---|---|---|
| 1. Passing, as an experiment | `simlab/race` | Two to twelve cars on today's driver, without contact, with less drag as a tow. The comparison of ways, and the five lanes. | See below. **If neither passes cleanly, stop and tell the owner.** |
| 2. Groundwork | `sim/driver`, `simlab/lap`, `content` | The driver moves from `simlab`. The line's file. Speeds for a part of the lap. | `lap check` and all hashes as before. A bad line is refused. |
| 3. Several cars | `sim/chassis`, `sim/sim` | `step_together` with contact and tow | See below |
| 4. A race without a picture | `sim/race`, `sim/race/tape`, `simlab/race` | Phases, states, places, putting back, the brake for a car ahead, recordings and `RULES` | Each row of each table in section 3, also two at once. A race plays back to the same hashes, and both compilers and Windows agree. Damaged files never panic. |
| 5. One opponent in the game | `game/session`, `game/view`, `game/src` | `--race 1`: a second car that one sees and hits. It is recorded. | **First test version.** Kept laps are the same bytes after a race, also after quitting in the middle. |
| 6. Racecraft | `sim/racecraft`, `simlab/race` | The winner of step 1, with room, variation and, at the end, defence | The limits below |
| 7a. First | `types`, `backend` | Four dark patches in `Light`. It comes before the rest, since a change there proves everything again. | `tools/looks` unchanged |
| 7b. In parallel | `game/view`, `game/model` | Colours, shadows, glass, less detail far away | `--measure` with 12 cars on both cards; `tools/looks` unchanged for the player's car |
| 7c. In parallel | `game/audio` | Voices of others | 12 cars add at most 0.5 ms to a frame, and no click when a voice changes cars |
| 7d. In parallel | `game/hud`, `game/src/screens` | Display, race page, results | No overlaps at any size; each state by a script |
| 8. Together | all | A whole race | **Second test version** |
| 9. Review | all | An agent that hasn't worked on it plants bugs. Then `ci.sh`, `game/check.sh`, Windows, `NEWS.md`. | Every planted bug is noticed |

Steps 1 to 4 come one after the other, and each ends with `ci.sh`, which also proves the new crates. Step 6 begins beside step 5 and goes on after the owner's first drive.

**Without the owner and the Linux PC:** the owner can't reach that PC for now, wants to go on without it, and can't drive test versions either. So everything is compiled and tested only with stock Rust on the Mac. Scripted drives, limits and pictures take the place of the test versions, and section 6 lists what only a person can judge.

**Done on the Linux PC on 2026-12-26:** points 1 to 5 and 7, and of point 6 the time of a tick with 12 cars: 67 µs on average and 266 µs in 99.9% of ticks. The slowest took 1004 µs as measured, and 244 µs as the fastest of three tries. `--measure` with 12 cars and `lab cost` are still open. The list as it was:

1. `ci.sh`: it proves every crate again and the new ones for the first time (`sim/driver`, `sim/race`, `sim/race/tape`, `sim/racecraft`), builds the new and changed `BUILD.bazel` files, which nobody has built, and compares both compilers.
2. The line: whether Rattle's build practises to the same bytes as `content/tracks/falkenbruch.roadster.line`.
3. `races rules check` and the recorded hashes of races, in Rattle's build.
4. `game/check.sh`, with the race through its pages and the new positions of its keys and clicks, and `tools/looks` on the RTX 3080, which hasn't drawn `grid` and `pack` yet.
5. `tools/windows/build` and `tools/windows/check`.
6. The time of a tick with 12 cars, by `races ticks`, `--measure` with 12 cars on both cards, and `lab cost` for the sound.
7. `tools/check_races` without `--few`, in Rattle's build.

**Step 1 has to show,** each with its numbers:

- A car whose own lap is 3% quicker gets past at the hairpin, from the left and from the right, and is still ahead 300 m later.
- Two cars go through the hairpin and through a quick bend side by side, without overlapping.
- Twelve cars get away from the grid without overlapping, up to the end of the first bend.
- A car in a tow arrives earlier than alone, and still makes the bend.
- How far off its path the practised line lets a driver be, for moves of 1.5 to 4 s.

**What step 1 showed,** on the Mac with stock Rust, by a script that step 6 has removed again. The comparison of ways works well enough to go on with, and the five lanes don't. Overlaps are counted, since cars still go through each other.

| | Ways | Five lanes |
|---|---|---|
| Past at the hairpin, starting 8 to 24 m behind, free choice | 11 of 12 | 9 of 12 |
| The same with the slow car kept right, so past on the left | 12 of 12 | 5 of 12 |
| The same with the slow car kept left, so past on the right | 11 of 12, one overlap of 0.7 m | 12 of 12 |
| Side by side through the hairpin, and through the quick bend | 12 of 12, 12 of 12 | 7 of 12, 8 of 12 |
| 12 cars from the grid to 550 m, 24 starts | No overlap; two just after 550 m | 13 overlaps, in 8 of the 24 starts, and wheels off the track |
| 1 km in a tow of 25%, against 20.22 s alone | 20.08 s, and it makes the bend | 20.08 s, the same |
| Time of a tick with 12 cars | About 50 µs | About 41 µs |

- The quicker car's lap was 2.9 to 3.4% shorter. From 32 or 40 m behind it often doesn't get to the slow car before the bend.
- **Races of two laps aren't clean yet:** 18 overlaps in 8 races, with 176 passes. Most are in the hairpin, where several cars change their minds many times a second, so that what they announce to the others is worth little. Holding on to a move, more distance and more room were tried. Each only trades overlaps for passes or for wheels off the track. This is the main work of step 6.
- **Moves need time.** Off the path, in 90% of the moves and at most, at the full pace: 4.2 and 9.4 m in moves of 1.5 s, 2.2 and 7.5 m in 2 s, 0.7 and 3.3 m in 3 s, and 0.4 and 1.1 m in 4 s. Without a move it is 0.5 m at most. The worst ones cross the whole track in a bend. So a move in a bend has to take 3 s or more, or be short.
- Drivers have to count on the tow when they plan, or they don't pull out in time.

**What step 2 showed,** so far only with stock Rust on the Mac. `lap check`, also over kerbs, and the hashes are the same as on `main`, and a line that is read back gives the practised plan to the last bit. Refused are a line of another track or car, a wrong number of rows, one that leaves the asphalt, a grip that practice can't give, and damaged files. `ci.sh` practises again and compares the file. It hasn't run yet, so nothing here is proved, and whether Rattle writes the same bytes is open.

**Step 3 has to show:**

- Every hash that today's checks print is unchanged. A car in a race that nobody is near has the same bits as one alone.
- Two cars keep their momentum, and energy never grows in a blow. Swapped or mirrored cars give the same result.
- Three cars in a row, a car pressed against a wall for 10 s, a banked road, a car on its roof, and one that flies over another.
- 100,000 random blows without a fault, and never more than 5 cm inside each other afterwards, up to 130 m/s.

**What step 3 showed,** with stock Rust on the Mac. The step is `sim::Together`, which keeps its room from tick to tick, and the tests are in `sim/sim/src/all/tests/together.rs`.

- All hashes, `PHYSICS`, the laps and the drives over kerbs are the same as on `main`, and a car that nobody is near has the same bits as one alone.
- Momentum is kept and energy never grew in 20,000 random blows. Swapped cars give the same blow to 1e-6 m/s.
- 100,000 random blows at up to 130 m/s left no fault, and no car more than 5 cm inside another one. That test takes 90 s, so it only runs with `--ignored`.
- Three in a row, 10 s against a wall, a bank, a car on its roof, one that flies over another, and the ABS in a tow all have a test.
- In `simlab/race`, cars now really touch. 12 of 12 pairs still get through both bends, and 8 starts have no contact up to 550 m. Two races of two laps have 9 contacts, at up to 6.9 m/s.
- One car's step takes as long as before, 1.7 µs, and beside a wall some 6% longer. Twelve cars take about 42 µs a tick. **Open:** all twelve in one pile that keeps pushing take 243 µs on average and 690 µs at most, which is above the limit for a tick in step 6.
- A car that lands on another one is pushed off to the side, by 5 mm a tick, since blows are level.

**What step 4 showed,** with stock Rust on the Mac. `sim/race` has 40 tests, `sim/racecraft` 12 and `sim/race/tape` 12. They cover the tables in section 3 as far as they concern the race itself: pausing, a new race and F5 belong to the session, in step 5. These also come at once: a fault or the wish to be put back in the tick at the line, both and leaving as the lights go out, two cars over the line in one tick, and three that wait in one tick.

- **63 bugs were planted,** and the first tests noticed 49. After more tests, two are left that nobody could notice: lights that last a tick longer, and a tie that can't come up.
- **Whole races on the real track,** with up to 16 cars and 3 laps and a person who looks at nobody, all came to an end and played back to the same hashes. All opponents finished. Among themselves they had no contact in six races of one lap with 12 cars.
- **They only follow each other,** since passing comes in step 6. So they queue behind a player who stands on their line.
- **The brake for a car ahead** was too weak in the experiment: behind a car that brakes fully, it hit at up to 5 m/s. With twice the gain and 0.3 s of distance there is no contact, from 18 to 39 m/s.
- **A tick** of 12 cars with the opponents and the recording takes about 41 µs on average.
- **Recordings** that are cut at any byte, changed or made up never panic, and a changed byte is always noticed.
- `races rules check` tells whether opponents or rules have changed, as `physics check` does for the car.
- **Left for step 6:** shares that vary from corner to corner, and allowing for worn tyres.
- **Open:** neither Rattle's compiler nor Windows has run any of it, so whether they agree is owed. `ci.sh` and `tools/windows/check` now ask for it.

**For step 5,** as agreed with the other milestones: the player's `RawInput` becomes a `ControlInput` in one place, for a drive and a race alike, since M3 connects the wheel there. M3 waits for the commit of step 5. More than one car in the picture is built by M5 or here, by whoever gets there first.

**What step 5 showed,** with stock Rust on the Mac. The game takes `--race N` for 1 to 11 opponents, `--laps N` and `--strength N`.

- **A session holds either a drive or a race,** both behind the private trait `Engine`. `Session::start_race` makes one with a race, and `read_all` gives the other cars, from the same ticks as the player's.
- **A raw input becomes a control input in `game/session/src/all/hands.rs`,** for both. That is where M3 connects the wheel.
- **Kept laps are the same bytes** after a race that was left in the middle, a drive, and quitting. A whole race of one lap, which the player's script finished, left no lap at all.
- **Whole and broken-off races** with 1, 3 and 11 opponents dropped no tick and had no fault, and the longest step was 210 µs. Their recordings play back to the same hashes. The scripted player came second of two, and the results opened 3 s later.
- **The graphics card** of an M1 Pro takes 3.2 ms with one opponent and 5.8 ms with 11, at 1280 by 720 and low quality. That is before step 7b.
- **The pages** were driven by made-up keys, and their pictures looked at: start, pause at the lights, leave, start again, and a refused F5. `tools/macos/check` and `game/check.sh` do a part of it each time.
- **44 bugs were planted** in the session and the view, and the first tests noticed 26. After more tests, one is left: a car that waits off the road on its roof could show the hint to put it back.
- **Not as planned:** the race is prepared before the old session stops, and not after it, so that a failure leaves everything as it was. Closing the window ends the game without a question, and only the button to quit asks one.
- **Still missing until step 7:** all cars are orange, the opponents make no sound, and the display shows the time trial's fields.

**What step 7a showed:** `Light` has `cars` and `car_sizes` for four dark places. The player's car and the three nearest others get one each, and the last fades before another car takes its place. The 22 pictures look as before, and Vulkan's checker finds nothing on the Mac.

**What steps 7b to 7d showed,** with stock Rust on the Mac:

- **Colours:** the marks of the paint changed 4 bytes of the car's file, and the 22 old pictures look as before. There are 12 paints, one for each car, since on a server the player may have any number. Two new pictures for `tools/looks`, `grid` and `pack`, show twelve cars. They are from the M1 Pro, so the RTX 3080 has to confirm them.
- **Speed:** the graphics card of an M1 Pro, at 1920x1080 and medium quality, takes 7.1 ms for twelve cars close together, 5.3 ms for the grid and 4.0 ms at the median of a lap alone.
- **Sound:** eleven others take 229 µs at the median and 258 µs in 99%, for 1/60 s, of the 500 allowed.
- **Display:** the panel of the race takes the place of the lap times, and nothing overlaps in any of the tested windows. The gaps come from when the car ahead was at the same place, so there is none before the first place that both have passed.
- **The page** has the settings for opponents, laps, strength and place at the start, and they are kept. "Race" is now second on the start screen, so the made-up keys and clicks in `game/check.sh` moved. Only those in `tools/macos/check` have run.
- **24 bugs were planted:** ten in the sound, seven in the display and seven in what it is told. The first tests missed 17. After more tests, one is left that nobody could hear: a voice for another car glides from the old one's place while it fades in. Writing the tests also brought up a real fault: who came late to a race would have seen gaps of 0.0 s.

**What step 8 showed,** by scripts in place of the second test version:

- **A race of 3 laps with 11 opponents** in the game, from the grid to the finish: no tick dropped, no fault, and the recording of 386,958 ticks plays back to the same end. The longest step was 1.3 ms, on a busy Mac.
- **The scripted player is slow,** with 185 s for a lap where the opponents need 124 s. It was lapped, so it finished at the line after two laps, in the twelfth place, as section 3 says.
- **The results** with twelve rows fit on their page. Driving scripts have no pages, so a changed copy of the game opened it, and its rows have a test now. A person who never finishes keeps the race open, as section 3 says, until they leave.
- **A very slow person,** with 0.45 of the grip and in front of all eleven opponents, is passed by all of them within 105 s in 14 of 16 races, seeds 501 to 516, and never hit by them. In that crowd they change their minds 7 times a minute, where 4 is the limit for the races of step 6.
- **`game/check.sh` needs three changes** that only show on Linux, and M5 has made them on its branch: three scripts go one entry too few down the start screen, and the numbers of meshes are 21 in place of 19, and 10 in place of 9.

**What step 9 showed.** An agent that hadn't worked on it read everything, planted 59 bugs, and the tests noticed 40.

- **One real fault:** a driver that took a finished person's car home and got stuck could leave the race for them, which ended it for everybody. That is mended, with a test.
- **Smaller ones, mended too:** the race went on behind its results when the player paused or looked away, and the race's hash left out what a driver defends, its way and its plan.
- **The tests now notice** nine more of the bugs, planted again one by one, and a tenth in the results. The other nine hardly matter, but for two: a finished opponent off the road that vanishes from the picture, and a pile whose room is counted one too small.
- **Not mended:** the player isn't told if an earlier session's recording fails while it is still being written.
- **A slow tick at the start** came up while measuring, and is mended. Step 6 has the numbers. After it, all of `tools/macos/check` and all races ran again. The whole race in the game and the very slow person of step 8 are from before it.
- **What the limits don't count:** the stranger's own hits from behind, which are now printed beside them. They also stop when the stranger finishes. The reviewer let ten races run on, and nobody touched.

**Where the code differs from section 3,** and stays so:

| Section 3 | The code |
|---|---|
| The first strength comes from the best lap | It is always 70, a share of 0.88 |
| The field spreads around the number | No share is above 1.0, so at strength 100 half the field is equally quick. From bend to bend it varies by up to 0.015 more or less. |
| Worn tyres count in the plan and in the steering's limit | Only in the plan |
| A way costs seconds, and there are about seven | It costs metres, and there are six |
| A move takes 2.5 s, or 1.5 s to avoid somebody | 1.3 to 3.5 s, by how far across it goes |
| 1.2 m between the sides while one moves | 0.8 m |
| After a spin, a car waits until nobody arrives within 4 s | There is no such rule |
| Finished cars go on at a share of 0.7 | The player's does. An opponent takes 0.7 of its own share. |
| Never defends towards a car that overlaps | It chooses no such lane, but keeps one that it has chosen before |

**What step 6 showed,** with stock Rust on the Mac. `tools/check_races` drives all of it, and the numbers below are for the seeds that it uses. All limits hold, but two did not before step 9.

| | Seeds 101 to 150 | Fresh seeds, 1001 to 1050 | Limit |
|---|---|---|---|
| Contacts above 2 m/s after the first bend, 50 races of 5 laps | 0.24 a race, the hardest at 3.95 m/s | 0.14, at 3.69 m/s | 1, and 5 m/s |
| From the start to the end of the first bend | None | 0.04 a race | 2 |
| The stranger hit from behind | Never | Never | Never |
| Pairs side by side that hit each other faster than 1 m/s | 11 of 718 | 11 of 802 | 0.04 |
| Changes of mind | 2.6 a minute and car | 2.7 | 4 |
| No wheel on asphalt or a kerb | 0 s | 0 s | 1 s |
| Cars out, and faults | None | None | 1 in 100, and none |

A car that is 3% quicker gets past in 48 of 50 runs without a contact, where 45 are asked for. In 8 runs of each rude script, nobody is hit. The race over 20 laps, seed 301, keeps all limits, and so do three more from seed 302.

- **Two limits were missed before,** and what mended them may be luck. In race 132, the stranger swerved into an opponent and spun it, which then slid over the grass for 5.91 s. Over 20 laps, one of only 21 pairs hit each other. Then step 9 changed when the drivers decide for the first time, for another reason, and every race went differently. Neither fault came back in 100 races of 5 laps and four of 20, but nothing in the program rules out that a stranger spins somebody again.
- **One attempt to mend the first,** before that, was to keep 0.45 m instead of 0.30 m of extra room from a car that one can only guess about. Then nobody left the road, but the hardest contact was 5.66 m/s, in race 101, which breaks another limit. So the room is as it was.
- **Most contacts are with the stranger,** who doesn't look to the side. In the 100 races, opponents hit each other five times above 2 m/s, at up to 3.6 m/s. The stranger also drives into others itself, 39 times and at up to 8.7 m/s, which no limit counts.
- **Whoever brakes hard** in front did so from 38 to 50 m/s and 10 to 25 m ahead, not from 55 m/s and 20 m: the car behind can't get closer than that at such speed.
- **Defence** is one move to the inside, and then the car holds its line. Without it, all limits held as well, but one race had a contact of 6.7 m/s.
- **There are 21 to 24 passes in a race.** On a quiet Mac, a tick takes 54 µs on average and 206 µs in 99.9% of them. Taking the fastest of three equal races, which leaves out the Mac's own delays, the longest is 207 µs. It was 945 µs, in the tick in which the lights go out, when all drivers decided at once. Now each waits for its turn, which comes within 0.1 s. A pile of touching cars takes longer, up to 690 µs in the tests of step 3.
- **`races rules`** now lets a person swerve into others, since the opponents had become so careful that no blow was left in it.

**The launch, changed on 2026-12-26.** The owner found the opponents too slow off the line and too easy to pass until the third bend.

- **Alone, an opponent was 0.07 s later than full throttle after 60 m,** since it only began to press the pedal when the lights went out, and lifted before the first shift. Now it holds the throttle down up to 20 m/s, unless a car is in its way.
- **A field of strength 100 gets away on time.** Below that each driver comes later, by up to 0.2 s at strength 0.
- **`races starts` times it:** 4.625 s for 60 m at full throttle and at strength 100, and 4.825 s at strength 0.
- **It also drives 8 starts with somebody who stays on the grid.** After 30 s, all opponents have to be 150 m away, and have hit nobody faster than 1 m/s. Before, the one right behind them stopped half a metre away, took itself for one in a queue, and stood there for good. Now it stops 9 m earlier and drives round them, at up to 6.4 m/s if there is less than 1.5 m to spare. If it stands too close for that, it first goes back, by 3 m or more if there is room, until its way leads past with 0.6 m to spare.
- **It is no defence.** The owner's own lines and speeds, from six recorded races, were driven again in 72 starts. By the first bend they won 0.1 places instead of 0.3, and by the end of the third bend 1.4 instead of 1.6, with an uncertainty of 0.25. The next section is about that.
- **Limits:** all hold in the 50 races from seed 101, where 14 of 728 pairs hit each other in a bend. Over all runs that were made it is 2.5%, and it was about 2.1% before. Two small runs were above the 4% that are allowed, with 3 of 33 and 1 of 14. So few pairs say little, so since 2026-12-26 only a run of 50 races or more judges this limit, and the others print the number. The quick check of `ci.sh` therefore doesn't notice if it gets worse: run `tools/check_races` without `--few` after a change to the opponents. The table above is from before this change.

**Strangers who brake or weave, changed on 2026-12-27.** On the Rabenkamm, `races rude` and the races found opponents who drove into them. These things are new, and only towards people, the test's stranger and whoever slides, since none of them tells what they are up to:

- **Brake first, choose the side afterwards.** If somebody ahead brakes with more than 3 m/s², an opponent brakes too until there are 2 m between their sides, wherever they may move within 0.9 s. Before, it counted on the side that was free just then.
- **1.5 m to the side instead of 0.6 m** of the middle between them, as long as the other is ahead. If they are behind, it stays at 0.6 m: with 1.5 m there too, an opponent under attack lost 0.8 s a lap more, and was passed in 8 of 48 duels instead of 3.
- **It tells the others that it will brake there,** with the way that it plans. In race 234, one opponent braked fully for the stranger, and the one behind only noticed when it did, and ran into it at 6.9 m/s.
- **Beside a stranger who comes nearer, it makes room for where they will be** in 0.8 s, and no longer only for where they are. In the last bends, the stranger passed on the inside, was carried outwards, and touched it at up to 6.6 m/s.
- **Tried and taken out: no hard braking right in front of a quicker stranger** (`41175d0`). In the long bend at 680 m of the Falkenbruchring, an opponent on the inside gets round at 28 m/s, and whoever comes on the line at 45. A way was worth less if a stranger behind would have to brake hard for it. With the roadster, the stranger rammed an opponent 49 times in 100 races with that and 40 times without, and with a trial version of the touring car 24 and 22 times in 50. So a stranger can still run into somebody there hard, at up to 16 m/s.
- **Not told to the others:** that it stops earlier behind somebody who stands and goes round them slowly, since three cars were stuck behind one on the grid when it told that. Nor that it goes back, which nobody has tried. All of that is below 8 m/s.
- **Open: getting round somebody who stands is slow.** If it has stopped right behind them, it takes about 9 s until a way round opens, because `Driver` ends each reversing after 2.5 s (`REVERSING_TIME` in `sim/driver/src/all/control.rs`) and only begins again after standing for 1.5 s. The pilot could tell it to begin at once and go on until the way is free, but that changes `sim/driver`, so all races have to be driven again: a step of its own, after the joint state.
- **What it costs:** 0 to 0.2 s a lap behind a person who is slower, by `races duel`, with either car. Opponents get past as often as before.
- **The 500 races pass on the joint state,** with the rules off, with the work of [RACECRAFT.md](RACECRAFT.md), since 2026-12-28. With these changes alone they didn't. Before these changes the hardest contact in the 500 was 5.74 m/s, with the GT3, where 5 are allowed. With all of them (`7e6599b`), only two groups were driven, both with the roadster:

| Seeds | Hardest contact in m/s, 5 allowed | The other eight limits |
|---|---|---|
| 101 to 150 | **9.70** | hold |
| 201 to 250 | 2.05 | hold |

- **Two hits between opponents came from braking first,** the same origin in two ways, both before the bend at 2100 m of the Falkenbruchring, with the roadster over 5 laps (`races car roadster limits 1 5 SEED trace`):

| | Race 234 of the group from 201 | Race 123 of the group from 101 |
|---|---|---|
| State | `2ee8e5c` | `7e6599b` |
| Hit | car 11 into car 3, 6.9 m/s, after 560.0 s | car 6 into car 7, 9.7 m/s, after 313.5 s |
| Where | 2033 m | 2050 m |
| What happened | Car 3 braked fully behind the stranger, and didn't tell. Car 11 noticed late. | Car 7 braked fully behind the stranger, at 58 m/s. 1.1 s later car 6 was 31 m behind it, 14 m/s quicker and at full throttle, to pass with 2.3 m between their middles. Then it braked for the stranger too. Both looked for ways, and drifted about 1 m each into each other's path. |
| Now | Mended in `a8b5183`: it tells. In a replay from 6 s before, the hit is gone. | Gone with the last room of [RACECRAFT.md](RACECRAFT.md), under "Following". Car 6 wasn't following car 7 but passing it. |

- **`races judge --few` failed with `a8b5183`,** and passes on the joint state: in its trial `Lifts 1001`, a hit after a lift is judged that shouldn't be. The full check judged 0 of 338 such hits. It is the rare mistake that [RACE-RULES.md](RACE-RULES.md) knows, and no player sees it, since the game doesn't rule on hits. The trial is as it was.

**Defending, changed on 2026-12-26.** The cause wasn't a missing move. The cars stand 8 m apart on the grid, but each wanted 0.9 m and 0.3 s of room to the next one, which is 17 m from middle to middle at 40 m/s. So the field braked and lifted for each other on the way to the first bend, down to 27 to 31 m/s, while whoever came from behind drove past at 40.

- **An opponent follows another opponent at 0.15 s now,** and takes the missing metres back more gently, with 0.7 of a m/s for each m instead of 1.5. It may, since they tell each other where they will be. Behind a person, and behind a car that slides, all is as before.
- **`races starts 120` measures it,** with an attacker that has a line of its own and goes for the open side. It starts behind up to 11 opponents of strength 100:

| Places lost by | Before | Now |
|---|---|---|
| 240 m, before the first bend | 0.55 ± 0.07 | 0.08 ± 0.05 |
| 494 m, after it | 0.93 ± 0.11 | 0.22 ± 0.06 |
| 660 m, before the second one | 1.37 ± 0.13 | 0.54 ± 0.07 |
| 942 m, after the third one | 2.00 ± 0.13 | 0.97 ± 0.08 |

- **Checked with other starts too,** since the numbers were found on some of those above. In 120 starts from seed 300, a similar attacker won 0.70 ± 0.16 places less than before, and the owner's own six lines won 0.75 ± 0.15 less.
- **The attacker touches somebody more often.** It hit a car ahead 26 times above 2 m/s, and 24 times before. It touched one level with it or behind 13 times, and 5 times before, at up to 7.0 m/s. Those were looked at one by one: each time it was on its way across the road, towards a car beside it or just behind. It is beside others for longer now.
- **What didn't help enough,** as the difference in places by 942 m over 48 starts, for the scripted attacker and for the owner's lines. Half a place was the least that was worth it:

| Tried | Scripted | Owner's lines |
|---|---|---|
| Tuck in behind if less than half alongside at the braking point | -0.17 ± 0.16 | +0.08 ± 0.14 |
| One early move to the open side, also into the first bend | -0.19 ± 0.27 | -0.12 ± 0.19 |
| Both | -0.35 ± 0.25 | -0.08 ± 0.19 |

- Added to the shorter distance, they gained nothing either. With 0.1 s instead of 0.15 s, one of 20 races had a contact of 5.65 m/s between two opponents, above the limit.
- **A hard stop in front of a row of opponents** is as safe as before: in 384 stops, the one who stops was hit above 2 m/s 4 times, and 6 times before.
- **Limits:** the whole of `tools/check_races` passes. In the 50 races from seed 101 there are 0.20 contacts a race after the first bend, the hardest at 4.57 m/s, and 15 of 1175 pairs hit each other in a bend. In 50 more from seed 401, on which nothing was chosen, it is 0.14, 3.54 m/s and 11 of 1184.
- `tools/check_races` now fails if the attacker wins more than 1.5 places on average over 100 starts.

**Limits for step 6.** `tools/check_races` drives 150 races of 12 cars over 5 laps with each car, 50 from each of three seeds, mixed grids and live tyres. That is hours of computing on one core, so races run side by side. What is a mean or never allowed is judged over all 150. The hardest contact and the longest time off the road grow with the number of races, so the middle one of the three groups counts, and none may be above twice the limit. `ci.sh` drives four. In each race, one car is a stranger: it has another line and brakes earlier, and the others know as little about it as about the player.

| | Limit |
|---|---|
| Contacts above 2 m/s, from the end of the first bend on | 1 a race on average, none above 5 m/s between opponents and none above 10 m/s with the stranger |
| The same from the start to the end of the first bend | 2 a race on average |
| The stranger is hit from behind | 6 times a race on average |
| A car whose own lap is 3% quicker starts right behind another one | Past within 3 laps, and still ahead 300 m later, in 45 of 50 runs |
| Two cars reach a bend side by side | Both get through without a contact above 1 m/s, in 48 of 50 runs |
| Changes of mind, there and back | At most 4 a minute for each car |
| No wheel on asphalt or a kerb | At most 1 s for each car and race |
| Cars that are out | At most 1 in 100, and no fault at all |
| One race over 20 laps | The same limits |
| Time of a tick on the Linux PC, in Rattle's build | 100 µs on average, 300 µs in 99.9% of ticks, never above 500 µs |

The two limits with the stranger were none above 5 m/s and never, until the owner wanted opponents who don't give way to a person, and loosened them on 2026-12-30.

Rude scripts, all made so that the crash can be avoided:

| Another car | Limit |
|---|---|
| Brakes fully at 55 m/s, 20 m ahead | No contact |
| Stands on the line, in sight for 300 m | No contact |
| Comes the wrong way at 30 m/s, with 4 m free beside it | No contact |
| Weaves by 2 m to both sides every 4 s | None above 2 m/s |

Two more, `races strangers`, where not every crash can be avoided. Each has 128 trials all around the lap, with three opponents behind the stranger:

| The stranger | Limit |
|---|---|
| Brakes earlier and takes another line, for 30 s | Nobody drives into its tail, and the contacts add up to 0.5 m/s for each trial at most |
| Stands beside the road, and drives back across it 2.4 to 4 s before the first opponent gets there | The contacts add up to 1.5 m/s for each trial at most |

## 5. Shared changes

| Where | What |
|---|---|
| `sim/chassis`, `sim/sim` | The share of the air, and `step_together`. The present `step` stays for one car. |
| `types`, `backend` | `Light` gets four dark patches instead of one. With it change the C structs and their size checks, the uniform block and `light.glsl`. |
| `game/model`, `tools/model/convert.py` | A mark for the car's paint, and a new version of the `.model` file |
| `tools/check_packages.py` | Rules for `sim/driver`, `sim/racecraft`, `sim/race` and `sim/race/tape`, which has the recordings. `sim/race` may use neither of the first two. |
| `sim/stock.sh`, `ci.sh`, `tools/windows/build` | The new crates and the program `simlab/race`: its verdict, `tools/check_races --few`, both compilers, and Windows, which takes the crates from `stock.sh` |
| `game/src/measure.rs`, `game/src/looks.rs` | Scenes with 12 cars |
| `docs/CONVENTIONS.md` | In a race, what changes the next tick is in the race's state and not only in `sim::State`. Its seed comes in as data, so "no random numbers" still holds. |
| `docs/PLAN.md` | M4 before M3 |
| Car and track files, settings of the time trial, kept laps, format 4 | Nothing |
| The port to macOS, on branch `macos` | It changes `sim/stock.sh` too. Whoever comes second merges that. |

`sim/racecraft` is a crate of its own, since the driver has about 1,460 lines already.

## 6. How the owner accepts it

The owner can't drive for now. These three are what no script can judge: how a blow and the tow feel, whether the opponents are fun to race and drive fairly, and whether the suggested strength is right.

1. **First test version:** follow the opponent for a lap, then lean on it, hit it from behind, and brake in front of it. Do blows feel like two cars of a ton each? Does the tow help enough to notice?
2. **Second test version:** three races of five laps, from the back, the middle and the front. Did somebody drive into you who shouldn't have? Could you pass, and were you passed? Is the suggested strength right?
3. Go off, get put back, pause during the lights, and quit in the middle of a race. Is that what you expected?

## 7. Risks

| Risk | Response |
|---|---|
| Racecraft takes far longer than the rest | Step 1 tells before anything depends on it. Defence can wait until after the second test version. Fewer than 11 opponents would change decision 2, so that is the owner's to say. |
| The start: with the simple rule, cars only got into each other there | Each car keeps its column until there is room on the line. The start has a limit of its own. |
| The track is hard to pass on: every car has the same speed on the straight | The tow, and the spread of strengths. The hairpin was laid out for it. If both aren't enough, the tow gets stronger. |
| Contact changes how a single car drives | It has its own way through the code, and all hashes are compared |
| Many cars in one heap take too long for a tick | Heaps of 12 cars are among the measured cases. The rounds have an upper limit. |
| 12 detailed cars are too slow on weak cards | Drawing together, less detail far away, then a simpler model |
| Contact makes a car climb or spin wildly | Impulses act level, unless the first test version shows that it looks wrong |
| Good numbers, but no fun | Two test versions, the first before racecraft is built |

## 8. Decisions

Made by the owner on 2026-12-24:

1. **M4 comes before M3.** Opponents need nothing from the wheels.
2. **Up to 11 opponents.** The straight before the line has room for 12 cars.
3. **Honest opponents.** They have the same car and physics as the player, and nobody is sped up or slowed down to keep the field together.
4. **No damage and no penalties in M4.** A blow costs time by itself, and a shortcut only shows as an invalid lap. This is looked at again after the second test version.
