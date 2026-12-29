# A second track

Status: a plan, reviewed by several models in the night to 2026-12-27. Steps 1 to 6 are built and in `main`. The long races of step 4 are missing. "As built in step 2" and "As built in step 6" in section 4 have what was made. The owner accepted the scenery on 2026-12-27, after pictures and a drive. "Step 4 so far" in section 4 has what is measured of the races, what was missed and what wasn't run. The long races come with the next drivers, whose work the owner has postponed. **Players get the track with the next release,** as the owner decided on 2026-12-28, although it isn't known whether the opponents keep all limits there: a known limitation for now. Section 8 has what was decided that night, for the owner to confirm.

## Overview

A second track that is everything the Falkenbruchring isn't: hilly, flowing and mostly turning left. The proposal is the **Rabenkamm**, a circuit over a ridge with vineyards on one side and a gorge on the other. It is our own invention, not traced from a real one.

![The proposed layout, its height profile and the space kept for pits](track-2.svg)

1. **The physics can do it already.** A rough version with 67 m of height was driven for this plan, by the computer's driver. The roadster laps it cleanly in 1:57.2 and the GT3 car in 1:34.1, about 1.5 s more than on the Falkenbruchring. The layout as built is a little longer, and they lap it cleanly in 1:59.8 and 1:36.1.
2. **Most of the work is that the game knows one track.** It was loaded once at the start, no menu offered another, and the tools and checks name the Falkenbruchring. Step 2 brought the menu.
3. **Races needed one repair for certain:** the first place on the grid was always on the left, and here it belongs on the right. Step 3 repaired it.
4. **There is room for pits** beside the start straight, on land that is nearly level, with an entry and an exit. They aren't planned here.
5. **The owner can drive it after the first step,** before any menu is built. That is on purpose, since so far only the computer has driven it.

## 1. The track

### Character

- **A climb of 46 m** right after the start: three medium-fast bends that flow into each other, uphill at 7 to 8%.
- **Over the ridge,** Kamm, taken at 158 km/h by the roadster and 203 by the GT3 car, where the car gets light. Behind it comes Absturz, the boldest place of the lap. One brakes on the crest for a bend that one can't see yet, and it falls away at 9%.
- **The long descent:** 850 m flat out, down into the valley.
- **Talsohle** at its lowest point: fast, in a dip that presses the car down, then uphill into the only hairpin.
- **The hillside:** five bends of all kinds, up over a second hump and down again.
- **Kessel,** one long banked bowl of 177°, which climbs onto the start straight. A good exit there counts for 700 m.

**How it differs from the first track.** Both have a long stretch into a hairpin and a winding part after it, and a lap takes about as long. The hills, the direction, the linked bends at the start and the bowl at the end make the difference. There is no stadium and hardly a bend between level straights.

### Targets

| | Rabenkamm | Falkenbruchring |
|---|---|---|
| Length | 4.4 to 4.8 km, 4.79 as drawn | 4.38 km |
| Corners | 13 to 15, anticlockwise, 14 as drawn | 15, clockwise |
| Height | 60 to 70 m, 65 as drawn | 4.6 m |
| Slope along the road | up to 10%, 9 as drawn | up to 2.5% |
| Slope of the start straight | 1.3% at most, from 90 m after Kessel to 100 m before Kapelle | nearly level |
| Crests and dips | radius of at least 1,250 and 1,750 m | hardly any |
| Longest stretch flat out | about 850 m | 900 to 1,300 m |
| Slowest bend | 60 km/h in the roadster | 55 to 65 km/h |
| Width | 13 to 15 m | 12 to 15 m |
| Banking | 7° in Kessel, 4° in Absturz, 1.5 to 3° elsewhere | about 6° in one bend |
| Ground between the asphalt and the walls | 25% at its steepest | nearly level |

### Layout

As built. The numbers live in `tools/track/layouts/rabenkamm.py`. Easing curves come on top of each corner's radius.

| No | Corner | Turn | Radius | Easing in, out | Banking | Straight after it | Height in the middle |
|---|---|---|---|---|---|---|---|
| | Start line | | | | | 252 m | 0 m |
| 1 | Kapelle | left 70° | 80 m | 45, 50 m | 3° | 45 m | 5.5 m |
| 2 | Weinberg | right 52° | 120 m | 45, 45 m | 2° | 20 m | 19 m |
| 3 | Rebstock | left 69° | 105 m | 45, 55 m | 3° | 122 m | 32 m |
| 4 | Kamm | right 36° | 210 m | 60, 60 m | 1.5° | 105 m | 45 m |
| 5 | Absturz | left 125° | 46 m | 35, 50 m | 4° | 339 m | 35 m |
| 6 | Lichtung | left 13° | 600 m | 50, 50 m | 1.5° | 265 m | 0 m |
| 7 | Talsohle | right 52° | 190 m | 70, 70 m | 3° | 230 m | −18 m |
| 8 | Schmiede | left 149° | 24 m | 24, 30 m | 2.5° | 250 m | −3.5 m |
| 9 | Hang | left 33° | 160 m | 40, 40 m | 2° | 20 m | 3 m |
| 10 | Viadukt | right 64° | 85 m | 40, 40 m | 2° | 30 m | 11.5 m |
| 11 | Buckel | left 89° | 70 m | 40, 45 m | 2.5° | 112 m, closes the lap | 18 m |
| 12 | Wasserfall | right 142° | 52 m | 35, 45 m | 2.5° | 179 m, closes the lap | 8 m |
| 13 | Hohlweg | right 19° | 170 m | 35, 35 m | 2° | 71 m | −11 m |
| 14 | Kessel | left 177° | 64 m | 50, 90 m | 7° | 478 m, up to the line | −10 m |

Between these, the heights go through: 1 m at 100 m before Kapelle, 44 m at 40 m before the middle of Kamm, 42 m at 20 m before Absturz, 7 m at the start of Lichtung, −19 m at 60 m before Talsohle, −9 m at 40 m before Schmiede, −8 m at 40 m before Hohlweg, −11.5 m at 45 m before the middle of Kessel, −2.6 m at its end, and −0.5 m at 110 m after it.

### Where one gets past

In 24 trials a car that is 3% quicker started right behind another one, 12 with each car. All got past. In the first layout, nobody did so at Schmiede, although it is the hardest braking of the lap, since Talsohle just before it leaves room for one line only. So the straight between the two is 230 m now and not 144. In the roadster, 2 of 12 then got past into Schmiede and 5 on the way out of it. In the GT3 car, 2 of 12 got past before Talsohle and still none at Schmiede.

### Room for pits

Pit stops are only an idea ([IDEAS.md](IDEAS.md)). The layout keeps free, on the left of the start straight and so inside the lap:

| | Where |
|---|---|
| Entry | On the left in the last part of Kessel. There cars drive at 100 to 130 km/h, and all of them go out to the right. |
| Pit wall and lane | 11.5 to 20 m from the centreline, from 420 m before the line to 160 m after it |
| Garages | 21 to 37 m out, over 390 m. Twelve cars with 15 m each need 180 m. |
| Paddock | Behind them, up to 65 m out |
| Exit | Along the inside of Kapelle, 14 to 20 m from the centreline and so clear of road, kerb and a wall. Onto the road from 480 to 550 m after the line, on the left. |

- **The exit has a lane of its own to gather speed.** After Kapelle, both cars' lines go straight across to the right for Weinberg, and the middle of the car stays 6 m or more from the left edge for 200 m. What is open is whether whoever leaves the pits sees and is seen in time, since the road climbs there.
- **The land there is nearly level by itself:** where the garages would stand, it is within 0.2 m of the height of the road beside it, and up to 65 m out within 1.1 m. Only the paddock's west end, beyond the garages, falls by up to 4 m.
- **Nothing else goes there:** no trees, stands or hills, also not in the file of the scenery. The track's tool checks the pits, the entry, the exit and the ground's height.
- **Until there are pits,** it is grass behind a wall, with a strip of asphalt.
- **Pits will end the best times on this track,** since new ground and walls make it another track to the game. With them, its laps, lines and recordings begin again.

### Going straight on

The tool lets a car leave the road from every place of the lap at racing speed, without braking, and slide until it hits a wall. What counts is its speed across the wall. Slopes count, and so does the kind of ground.

| | Roadster | GT3 car |
|---|---|---|
| The plan had promised | 60 km/h at most | 60 km/h at most |
| What holds now, for every track | 60 | 167, the worst place of the Falkenbruchring |
| Worst places of the Falkenbruchring | 59 before Weiher, 57 before Dachsbau | 167 into Köhlerkehre, 129 before Weiher |
| **Worst places of the Rabenkamm** | 59 at Kapelle, 55 in Talsohle | 158 into Schmiede, 136 at Kapelle, 130 in Talsohle, 124 at Kamm |

**60 can't be kept in the GT3 car.** It reaches 261 km/h, and from there it slides for 400 m. The owner has driven it on the Falkenbruchring and accepted that track, so its worst place there is the most that any other may have. The run-off here is as wide as the land allows without getting too steep.

## 2. Where things stand

Read in the code at 5e594a0. Tried in copies outside the repository, with stock Rust, at 57e7c90 for the roadster and with the GT3 branch before its step 4.

### What works for a hilly track without a change

| | |
|---|---|
| Track file | Slopes up to 20%, banking, widths, walls and ground of any track. Road and ground are one height for each place, so no bridges. |
| Physics | Slopes, crests, dips and banking are exact. `simlab` tests climbs of 20% and humps already. |
| The computer's driver | Plans with slope, banking, crests and dips. It practised this track in 12 to 19 rounds, as on the other. |
| Laps and ghosts | Have a folder for each track and car, and know the track by its content |
| Setups | For each car, on any track. Setups per track are an idea of their own. |
| Cameras | Those beside the track find their places by themselves and look past hills. The one behind the car follows climbs up to 50%. |
| Server | `track = rabenkamm.track` in `server.txt` is enough for people to drive there. With `opponents`, it needs the practised line beside the track, from step 4. |
| Trying a track | `--track FILE` drives any, also in a test version |

### The rough version, measured

| | Roadster | GT3 car |
|---|---|---|
| Lap, and on the Falkenbruchring | 117.2 s, 115.7 s | 94.1 s, 92.7 s |
| Wheels off the road | never | never |
| `lap check`, checks not met | 1 of 25: cold tyres cost 0.09 s, and at least 0.3 are expected | 0 of 25 |
| Load on all wheels over the ridge, by that at rest | 0.89 | 1.1, with downforce |
| The same in the dip of Talsohle | 1.31 | 2.15, with downforce |

**Races** were tried on the version before, which differs in Kessel and by a few metres elsewhere: 3 races of 3 laps with twelve of each car. No opponent left the road, was put back or was out. They changed their mind 2.4, 3.3 and 4.8 times a minute in the roadster and 3.7, 4.1 and 6.1 in the GT3 car, where 4 are allowed. On the Falkenbruchring the same trials gave 2.8, 3.1 and 4.7, and 5.2, 4.4 and 6.1. So the hills don't make this worse, and GT3 step 4 works on it.

**The first draft was too rough,** and shows what the tool has to check. Its dip had a radius of 1,000 m, and there one wheel of the GT3 car carried nearly four times its load at rest. Two stretches at different heights were 85 m apart, and the ground between them was up to 45% steep, inside the walls.

### Why cold tyres cost so little here

`lap check` starts the roadster once on tyres as cold as the air and once on warm ones, by the same plan. It expects the first lap to lose 0.3 to 1.2 s. On the Rabenkamm that is 0.063 s. The owner has decided that this track alone expects 0.03 to 1.2 s there.

The laps compared every 50 m show that it is the track and no mistake:

| | Falkenbruchring | Rabenkamm |
|---|---|---|
| Lost in the whole first lap | 0.436 s | 0.063 s |
| Of that in one place | 0.42 s in Köhlerkehre | 0.02 s in Kapelle, and 0.02 s in Schmiede |
| Lost everywhere else | about 0.02 s | about 0.02 s |
| The first braking from over 200 km/h to below 100 | at 2,000 m, after a long straight | at 2,500 m, after seven corners |
| A front tread and its grip there | 33 degrees and 98.5% | 39 degrees and 100% |

Into Köhlerkehre the car brakes too late for its cold tyres, is 3 m off its line after the apex and loses the exit. The rest costs the same on both tracks. On the Rabenkamm the bends of the climb warm the front tyres, so Schmiede finds them warm. So 0.03 to 1.2 s still notices tyres whose cold start costs nothing.

### What the trials found

**The first place on the grid was always on the left** before step 3 (`sim/race/src/all/race.rs`, `begin`, and the painted boxes in `game/scenery/src/all/furniture.rs`). In a lap that goes to the left, the racing line starts on the right. So the first car has to cross over in front of the second one, and `races starts` and `races rude` fail. The mirrored Falkenbruchring fails in the same way, so it isn't the hills. With the first place on the right, both tracks pass.

**Following downhill is a suspicion, and not a finding.** An opponent takes its brakes to be as good downhill as on the level (`Form` in `sim/racecraft`). On the version before, 2 of 16 trials behind a car that brakes as hard as it can ended in a hit, both in descents of 7 to 9%. On the last version none of 16 did, and none without hills. Behind a car that weaves, one trial of 8 with each car ended in a hit at 3 to 4 m/s, and 2 are allowed.

### What assumes one track

| Where | What |
|---|---|
| `game/src/options.rs`, `main.rs`, `play.rs`, `loading.rs`, `game.rs` | One name in the code. The track is loaded once, before the menu, and `Game`, the session, laps, pages, cameras and the label of recordings are built on it. The opponents' `Ring` follows before the first race. |
| `game/src/screens/start.rs`, `game/settings` | No choice of a track |
| `net/guest`, `net/wire`, `game/src/online.rs` | The server's proof holds one number for car and track together. The player reads "another car or track than your game". |
| `simlab/race`, `simlab/net`, `simlab/wheel`, `server/crowd` | The Falkenbruchring's files. `limits.rs` has the end of its first bend at 550 m, and `starts.rs` four marks of its own. |
| `simlab/lap/src/check.rs` | What cold tyres cost is expected for that track. Step 1 gives each track its own number. |
| `tools/track` | One `layout.py`. The targets, the direction (tested twice), one banked bend, the texts and the height of the drawing are those of the Falkenbruchring. |
| `ci.sh`, `game/check`, `tools/looks`, `--measure`, `tools/check_car`, `tools/check_setups`, `tools/macos/check`, `tools/windows/check` | Only that track |

### What large heights do to the picture

Calculated, and what step 1 then found in the game:

- **The land around would lie about 30 m too low.** The game draws it flat, 3 m below the lowest piece of the scenery (`land_height` in `game/view/src/all/scenery.rs`), and here that is the valley. The track's own land ends at the middle height of the lap. So it would end at a step, and the nearer ring of woods, 22 m high, would vanish behind it from most places. On the Falkenbruchring the step is a few metres. Raising the flat land isn't enough, since it would then cover the valley. **Done:** the track's own land now goes on for 6 km, as `game/scenery` draws it since the trees. The flat land lies 3 m below that and has a hole of 3.5 km round the camera, so the woods are back on the horizon and the valley stays open.
- **Absturz is blind.** One brakes 90 m before the bend, and sees the road at its beginning only from 55 m on. A board of 1 m shows from 110 m on, and one of 3 m from 160 m, which is 1.4 s before the roadster brakes. A car that stands in the middle of the bend shows only once one is braking. **Seen since:** the usual boards 150, 100 and 50 m before the bend are enough. Their digits, 1.2 m up, show 229, 165 and 132 m before each board. So one sees the last board 182 m before the bend, and none has to be higher.
- **Grass drawn beside the ground,** which the plan hadn't foreseen. On a hillside it lay up to 0.5 m from what a wheel stands on, and further out it left a long dark slit. Steep cells of the grass are now split, and the strip along the track ends sooner. A test compares the two all over the Rabenkamm, and allows 8 cm up to the walls.
- **The largest shadow map** may end a little early on slopes near 10%.
- **Grandstands lean with the road,** so they only fit where it is nearly level: beside the start straight, at Talsohle and at Hohlweg.
- **Land beside the track follows the track's own heights.** So the ridge doesn't rise above the road.

## 3. In and out

**In:** the layout with run-off, kerbs, walls, trees and stands; choosing the track; time trial, laps and ghosts; races for each car; a server that names its track; scenery of its own; cameras for replays.

**Out, for now:**

- pits, beyond the room for them
- bridges and tunnels, which the ground can't have
- hills that rise beside the road by themselves. They need heights of their own in the track file, and new proofs in `sim/track`. The first drive shows whether they are missed.
- setups for each track, other times of day, bumps
- anything of the race rules and the touring car

## 4. Design

### The tool for tracks

- **`tools/track/track.py NAME`** reads `tools/track/layouts/NAME.py`. A layout has its elements, heights, kerbs, ground, walls, stands and trees, as now, and also its targets, its direction, how many bends are banked, and its texts.
- **The Falkenbruchring's file has to stay the same to the byte.** Recordings and servers know a track by its whole text, and best laps by most of it.
- **New checks,** each from a mistake of the trials: the radius of crests and dips, the steepest ground inside the walls, and the room for pits with its entry and exit.
- **The boards before corners count the slope too.** `game/scenery/src/all/speed.rs` placed them for braking on the level. Done in step 1: no board moved on either track, and only the rubber before the corners differs a little.
- **Run-off is judged by the faster car, and with the slope.** Today the tool takes the roadster's speeds and slows a car as on level ground, which is too kind at the foot of a descent. So it gets gravity along the way of the car, and the GT3 car's lap as well.

### Choosing a track

What one sees is as for the car, whose pattern is in `main`:

- **A list in the code,** `game/settings/src/all/tracks.rs`, with file, name and one sentence for each, and whether players get it yet. One that isn't ready is offered only with `--all-tracks`, which test versions have. So this step could be in `main` without a release showing half a track. Since 2026-12-28 all three are ready.
- **"Track: Falkenbruchring / Rabenkamm"** on the start screen, below the car, and `track = rabenkamm` in the settings. `--track FILE` still beats it for one run.
- **"Race" is greyed out,** with the reason, where there is no practised line for this track and car.
- **The new row moves those below it,** so the scripts in `game/check/parts` that go through the start screen by keys or mouse change with it, `cars.sh` and `settings.sh` first.

**Changing it begins the game anew in the same window.** `play.rs` builds all that depends on the track in one place, and `Game::leave` puts all of it away: laps, setup, settings and recordings are saved as on quitting. So nothing of the old track can stay behind, and there is no list of parts to swap. What stays is short: the window with its graphics and sound, the gamepads, which the system announces only once, the images of surfaces and trees, and a test's script. With the new trees, `loading.rs` uploaded those images together with the track, so step 2 first took the two apart.

| State | What happens | Goes on to |
|---|---|---|
| Ready | The start screen. In a race or on a server, one can't change the track. | Reading, when another track is chosen |
| Reading | The file is read and the scenery built in the background, while the old track stays. "Drive", "Race" and "Multiplayer" wait for it, as they do for a car. Another choice begins it anew. A car that is on its way comes first. | Ending, once it is built. Ready with the old track, a message and the old setting, if the file is missing or wrong. |
| Ending | The old game ends and saves. The painter gives all meshes back. | Uploading |
| Uploading | The bar that one knows from the start | Ready with the new track, which only now goes into the settings. If the graphics card refuses, once more with the track before, and if that fails too, the game ends with a message as at the start. |

- **A closed window** ends the game in every state, and what the player changed is saved.
- **At the start,** a track of the settings that can't be read gives way to the Falkenbruchring with a message, as a car does.
- **How long it takes:** 0.8 to 1 s from the key to the new track, on the owner's PC with other work going on. The start screen gives way to the bar for only 0.25 to 0.4 s of that.

**As built in step 2:**

- **The code:** `game/src/tracks.rs` numbers the tracks of a run and holds the one that is on its way. In `play.rs`, a `Round` is what a game begins with, and `Next` leads from one track to the next.
- **Laps, ghosts and best times** are kept for each track and car, as before. A lap that ended just before the change is saved before the old game goes. The new track shows its own best, and the ghost is that one.
- **The setup** belongs to the car. The car keeps the one that it had last, on every track.
- **The car stays.** If only the roadster has a practised line on the new track, the opponents drive that one. If there is no line at all, "Race" is greyed out with the reason, and one drives alone. The Rabenkamm has one for each car since step 4.
- **"Drive" waits also on the pages of the settings.** P there used to begin a drive in the old car while another was on its way. If the track can't be had, no drive begins by itself.
- **On a server** nothing is new. One that has another track refuses the player as before, until step 5.
- **A track of `--track` is offered too,** under the name that the file gives it. It never gets into the settings.
- **The row isn't there** if there is only one track to choose, so players saw nothing of it before the Rabenkamm was ready.
- **Eleven changes back and forth** went well, and the memory didn't grow. The graphics card has room for 4096 meshes and each track takes 700 to 1000, so without giving them back, the fifth would have failed.

### Races

- **The grid's side stands in the track file:** `pole = right` under `[track]`, and left without it. The grid and the painted boxes both go by it. It can't come from the practised line, since a server without opponents has none, and each car has another. The Falkenbruchring's file stays as it is. Done in step 3.
- **A line for each track and car:** `rabenkamm.roadster.line`, `rabenkamm.gt3.line` and `rabenkamm.touring.line`, named as GT3 step 4 does.
- **Following downhill gets a test first:** one car behind another, the same speed and gap, on the level and at 9% down. Only if the slope alone makes it fail do the brakes get the slope, in `Form` and in `Desk::judge`, so that following and choosing a way reckon alike. That would change races on both tracks and end older recordings of races, so it would belong in one release with the opponents' changes of GT3 step 4.
- **`races`, `net` and `crowd` take a track,** and what they expect of it is written beside each other for both, with the reason. As built, `net` doesn't: see below.

**Step 4 so far:**

- **`CAR@TRACK` names a car on another track** in `races`, `check_races` and `crowd`: `races car gt3@rabenkamm starts`. Without a track it is the Falkenbruchring. The places where the trials look at a race, such as the end of the first bend, stand beside each other for all tracks in `simlab/race/src/whole.rs`. `check_races` without names takes every line that lies beside a track.
- **`simlab/net` and `simlab/wheel` stay on the Falkenbruchring.** They test the net and the steering wheel, and another track would find nothing new.
- **A race of twelve plays back on the Rabenkamm** with each car, and is refused on the other track.
- **The practised lines of all three cars are in,** and `ci.sh laps` says if one of them is another line now. So "Race" can be chosen there. The first lap from rest takes 120.7 s in the roadster, 96.7 in the GT3 car and 105.8 in the touring car.
- **The slope wasn't what made following fail.** `races slope` lets a car brake as hard as it can ahead of an opponent that can't pass it, on the level, at 9% down and at 9% up. With the first opponents, the GT3 car hit it from 50 m/s on, also on the level, and the roadster never did. So the brakes don't get the slope, and how opponents follow was mended instead, which [M4-OPPONENTS.md](M4-OPPONENTS.md) and [RACECRAFT.md](RACECRAFT.md) tell. With the drivers of e01dc5a no car hits anybody there, and each stops at least 1.9 m behind.
- **`races rude COUNT` drives more trials than 8,** and with `trace` it tells where each hit was. It shows what 8 don't: with the opponents of 172c293 and 7a0ef9f, cars that braked, stood or weaved were hit at up to 11.7 m/s, most of them behind the dip of Talsohle and near 3000 m.

**With the drivers of e01dc5a** (RULES `501fd75b08eac8ab`), measured on 2026-12-28. The next drivers will replace them, but the owner has postponed those. [RACECRAFT.md](RACECRAFT.md) will have the results of those, for every car and track.

| On the Rabenkamm | Roadster | GT3 car | Touring car | Allowed |
|---|---|---|---|---|
| Start at strength 100, behind full throttle | -0.001 s | 0.001 s | 0.000 s | 0.01 s |
| Start at strength 0, behind full throttle | 0.199 s | 0.201 s | 0.200 s | 0.21 s |
| `rude 160`, a car that brakes, stands or weaves | no hit in 480 trials | no hit in 471 | no hit in 478 | none, and 2 m/s beside one that weaves |
| `rude 160`, a car that comes the wrong way | no hit in 160 | no hit in 160 | no hit in 160 | none |

- **In 9 more trials with the GT3 car and 2 with the touring car** the other car never came to brake, so they don't count.
- **The practised lines of all three cars** come out the same as those in `content/tracks`.
- **Not run:** the 150 races, `strangers` and `chase 50` with the roadster and with the GT3 car, and the race over 20 laps with any car. They were stopped or left out, since these drivers will be replaced. Only the first 50 races with the roadster had ended, from seed 101: no opponent was put back, and none drove into anybody at more than 2 m/s. The test person drove into others 9 times, at up to 3.8 m/s. The other limits weren't printed, so these races say nothing about them.
- **The touring car's 150 races** kept all limits with these same drivers: section 13 of [TOURING-CAR.md](TOURING-CAR.md).
- **Open: on the Falkenbruchring the GT3 car hit a car that comes the wrong way** twice in the 64 trials of `races car gt3 rude 64 trace`, at 34.2 and 29.3 m/s near 2960 m (round 5, trials 4 and 6). That was with the drivers of 37550ce. RACECRAFT.md says that seeing them from further away, as the drivers of e01dc5a do, didn't change it. There is no run with exactly those of e01dc5a.

**The judge there,** by `races car CAR@rabenkamm judge` with the same drivers. Goals that are missed are in bold:

| | Roadster | GT3 car | Touring car | Goal |
|---|---|---|---|---|
| Wrong, of the hits on a car that braked or lifted for nothing | 0 of 364 | 0 of 184 | **1 of 202** | 0 |
| Such hits, to judge by | 364 | **184** | **202** | 300 |
| Wrong, of the hits by the computer's drivers | 0 of 8 | 0 of 5 | nobody was hit | 0 |
| Gains where there was nothing to gain | 0 | 0 | 0 | 0 |
| Cuts across an infield that were found | 18 of 18 | 18 of 18 | 18 of 18 | all |
| Ways over the grass in the first lap, judged as they are | 12 of 12 | 12 of 12 | **5 of 12** | all |
| Found, of the hits by a driver who looks at nobody | **1 of 44** | **6 of 42** | **1 of 7** | a third |
| Found, of the hits on a car that is just slow | 7 of 37 | 5 of 22 | **0 of 13** | at least 1 |

- **Players see none of what is wrong here,** since neither contact nor a place won off the road has a message in the game.
- **The wrong ruling** is a gap in the judge's rule on any track: braking for nothing excuses the car behind only if the one ahead gets slower than it was there a lap earlier. This one was hit at 6.2 m/s while it was still quicker than that (trial `Dabs 9018`).
- **The ways over the grass** are on a made-up track, so they come out the same from the Falkenbruchring. The trial was wrong, and not the judge. In six, the person was past the opponent before the grass began. In the seventh they won the place on the grass without gaining time, which the trial didn't expect.
- **The trial is mended** on the branch `judge-findings`, which isn't in `main` yet. **The gap in the rule is open,** and has to be closed before the game tells anybody of a hit.
- **Too few hits to judge by:** with the GT3 car and the touring car, no wrong ruling among so few says less than it would among 300.
- **That it finds too few hits** is known from the Falkenbruchring: see [RACE-RULES.md](RACE-RULES.md).
- **The trials with a careful driver and with a slow connection say nothing:** the careful driver hit nobody hard from behind, and the one with the slow connection never so hit the car that the trial is about.

### Server

- **The server's first answer, `Proof`, names its track as well as its car,** each as a name from the lists and never as a path. It is there that the player's game finds the difference, before the server refuses anything. GT3 step 4 builds this for the car. If the track's name goes into the same packet right away, `net/wire` changes only once.
- **The game then begins anew** with that track and car, and joins at once, as `--join` does today. It does so once for each wish to join.
- **It ends in words** if the player doesn't have the car or track, if the names are the same and the content isn't, if a file can't be read, or if the server refuses a second time.
- **The player's own choice stays in the settings.** The server's car and track count only until the game is closed or another one is chosen.

**As built in step 5:**

- **The content decides, and names are only for the player.** The server's answer has a checksum of its car and track. If it isn't the player's, the game compares it with each of its cars on each of its tracks, those of the command line too, and changes to the pair that fits. So files of one's own work under any name, and one change for each wish is enough. The game refuses in words if nothing fits.
- **A track that isn't offered yet** counts as one that the game doesn't have. So players couldn't get onto the Rabenkamm by a server before its release, and test versions with `--all-tracks` could.
- **A server that begins anew with another car or track** takes along whoever was on it for 10 s.
- **Cancel** on the way keeps what is there already and drops the rest. While the graphics card gets the new track, for about a second, no key is heard, as with each change of the track.
- **The game's output says why it didn't get in,** in the words that the player reads, and `online.py` looks for them. It has a server with the GT3 on the Rabenkamm and another with it on a track that doesn't come with the game. Five players begin with the roadster: one gets to the Rabenkamm, one has the other track under another name, one lacks it, one has another GT3 with the same name, and for one the graphics card doesn't take the Rabenkamm. A sixth is on a server that begins anew with the Rabenkamm. The part takes 29 s, as before the last of these.
- **Opponents of the computer on a server's Rabenkamm** need the practised lines, which came with step 4.

### Scenery

From the names of the corners: rows of vines at Weinberg and Rebstock, a chapel at Kapelle, steep banks at Hohlweg, open meadow at Lichtung, and forest on the ridge. It goes into `content/tracks/rabenkamm.scene`, the file that [TRACK-LOOKS.md](TRACK-LOOKS.md) brings, so laps, lines and recordings stay valid. Until then, the track has the trees, stands and walls that a track file can have, and these look like those of the Falkenbruchring.

**As built in step 6.** The owner said yes to pictures of a trial, then drove the finished track and accepted it on 2026-12-27: "the track looks very good."

- **Banks** (`[banks]`) raise the ground behind a wall, only in the picture. No car gets there, so the track's file stays as it is, and so does all that depends on it. At Hohlweg they are 7 and 8 m high and steep, with trees on them. At Weinberg and Rebstock they are gentle slopes, since vines on flat land are only a green strip. At Lichtung nothing stands.
- **Vines** (`[vines]`) stand in straight rows. Their leaves begin right above the ground, and no post stands at the end of a row: from the road one looks up at them, and they looked like small trees. A row ends before its slope gets flat, or it bends over the top and stands as an arch against the sky. The leaves are the oak's, from the sheet of the trees.
- **The chapel** (`[chapels]`) stands straight ahead at the end of the start straight, on a small hill 19 m behind the wall. Without room for it, there is none. It is 1.7 times as large as a small one, so that one sees it from the start.
- **Nothing stands on the left from Kessel to Weinberg,** which is kept for pits.
- **The reader refuses** numbers that make no sense, and more vines and banks than a card and a player's patience can take. Tests in `game/spectator/src/all/cameras.rs` look at the shipped files of both tracks: nothing stands before a wall or hides a car from a replay camera. They found that the leg of the gantry over the start hid it on the Rabenkamm, so the cameras now look past that too.
- **Known and left:** the back of the banks at Weinberg and Rebstock on the left ends in a step of up to 5 m, more than 100 m from the road, where another part of the lap is nearer. Nobody can see it from the road.
- **Speed** on an RTX 3080 at 1920x1080 on Medium: the slowest view takes 1.85 ms, and 1.79 ms without the scenery, of at most 2.3. The track's picture takes 0.95 s to make on a busy PC, and 0.57 s without the scenery, of at most 1.5. It has 1.6 million triangles, which take 108 MB, where the Falkenbruchring has 1.0 million and 73 MB.

## 5. Steps

One branch for each step. Each leaves the game whole, so it can land by itself.

| Step | Needs | Work | Done when |
|---|---|---|---|
| 1. The track | nothing | `tools/track` for several layouts, with the new checks. `rabenkamm.track` with run-off, kerbs, walls, trees, stands and boards that show in time before Absturz. The straight before Schmiede. The land around at the right height. Places for `--measure`, and the cost of cold tyres for each track. | The Falkenbruchring's file is the same to the byte. The Rabenkamm meets its targets, and going straight on, no car hits a wall harder than section 1 allows. Both cars lap it cleanly, and `lap check` passes for each. No wheel stays on its bump stop in Talsohle, also with the softest setup. Pictures of the ridge, the dip, the pits' exit and from the helicopter show no holes, gaps or steps in the land. |
| **First test version** | 1 | Started with `--track`, so it needs no menu | The owner has driven both cars there, and the layout is settled. Steps 2 and 3 needn't wait for it. |
| 2. Choosing it | 1, and the new trees, which change the same files | The list, setting, start screen and the new beginning in the same window | One changes back and forth ten times without meshes or memory growing. A lap finished just before is on its own track afterwards. A missing file, a wrong one and a failed upload end as in the table. |
| 3. The grid's side | nothing | `pole` in `sim/track`, `sim/race` and the painted boxes, with proofs and a small track for the test | The first car stands on the right where the file says so, and `races rules check` finds races on its track, whose file says nothing of it, unchanged. The Falkenbruchring's file stays the same to the byte. |
| 4. Races | 1 to 3, the owner's yes to the layout, and GT3 step 4 | Two lines. `races` and the others take a track. The test downhill, and its repair if it is needed. | `check_races` keeps its limits on both tracks with both cars, `starts` and `rude` included. A recorded race plays back for each. **Second test version.** |
| 5. Server | 2 and 4, and GT3 step 4 with its new packet | The track's name in the server's answer, and the new beginning that joins | `online.py` joins a server with the other car on the other track, and gets the right words in each of the cases above. |
| 6. Scenery of its own | 1, and the things beside the track with their `.scene` file | Vines, chapel, banks | The owner accepts pictures and a drive. Images stay within the limits of `TRACK-LOOKS.md`. **Third test version.** Players get the track after steps 4 and 5: see section 8. |
| 7. Finish | all | Cameras for replays: `rabenkamm.cameras` is made, and tested in `game/spectator`. `tools/looks`, `TRACK.md`, `CONVENTIONS.md`, `NEWS.md` | Merged. A release needs its own go-ahead. |

**Side by side:** 1 with 3, then 2 with 3, and 4 with 6.

**To try in the first test version:** braking for Absturz without seeing it. Is it exciting or unfair? What does the dip at Talsohle do to the car? Is the climb after the start fun with 200 hp? Does the long bowl of Kessel get boring?

### Where others work too

| Work | The same files | So |
|---|---|---|
| GT3 step 4, being built | `ci.sh`, `simlab/race`, `racing.rs`, `server/src/files.rs`, the line files; soon `net/wire`, `game.rs`, `start.rs` | Step 1 leaves `ci.sh laps` alone until it has landed. Step 3 keeps out of `simlab/race`. Steps 4 and 5 wait. In step 2, whoever lands second joins `start.rs` and `game.rs`. |
| Trees and things beside the track, being built | `game/src/files.rs`, `play.rs`, `loading.rs`, `painter.rs`, `stage.rs`, `looks.rs`, `game/view/src/all.rs`, `game/scenery` with `furniture.rs` | Step 2 starts once the trees have landed. Step 1 leaves the land around for last, since it changes `game/view` and `game/scenery`. Step 3 changes one line of `furniture.rs`. |
| Touring car, planned | The start screen, `simlab/race`, `ci.sh`, one line file for each track | Whoever lands second makes the missing lines. |
| Race rules, planned on branch `race-rules-plan` | `sim/race`, `simlab/race`, `net/wire`, `racing.rs`, the race page, `server.txt` | Step 3 only touches the grid and should land before the judge does. Its new packets and step 5 come one after the other. |

## 6. Checks and what they cost

| Check | Finds | Time |
|---|---|---|
| `track.py --check` for each track, in `ci.sh` as now | A crest that throws the car, steep ground, pits without room, a wall too close | 13 s for the whole tool with its drawings, beside other parts |
| `lap check` on the new track with each car, in `ci.sh laps` | A layout or physics that the cars can't drive | About 8 s more on a busy PC, since it runs beside the laps there: 84 s instead of 76. It is 300 s more work for the processor, over all its threads. |
| A test of the grid with `pole = right` | The first place, or its painted box, on the wrong side | none to speak of |
| `races slope` | Following too closely from high speed, on the level or on a slope | 30 s for each car on a busy PC, by hand |
| `check_races` on the new track | Opponents that race badly there | Minutes, so only after changes to them, as now. The four races of `ci.sh` stay on the first track. |
| A new part `tracks` in `game/check.sh`, as `cars` is | Laps, map or ghost of the wrong track, a lap lost in the change, a bad file | Aim: 10 s, beside other parts. It changes the track two or three times and counts the meshes exactly. The ten changes back and forth are done once, and not each time. |
| Five places in `tools/looks` | Broken scenery | Under 5 s, and 0.6 MB of pictures |

The times are from a busy PC, and what counts is how much longer the whole run takes. If `ci.sh` or `game/check.sh` gets more than 10 s longer, the GT3 car's lap goes to `tools/check_car` alone, or else the owner decides.

**Planted mistakes,** as before: swap the two tracks' lines, free the meshes of only one track, put the grid's first place on the wrong side, and raise a hill in the room for pits.

## 7. Risks

- **It drives well for the computer and badly for a person.** That is why the first test version comes right after step 1. The layout may still change then, and the lines are only made afterwards.
- **The GT3 car off the road is a hard hit** at some places, though none is worse than on the first track. The places are in section 1.
- **A car that comes the wrong way** was hit head-on by a GT3 opponent in 3 of 8 trials with the final layout, each time between Hang and Viadukt, where the road is narrow and fast. One cause was that opponents saw only 120 m ahead, too little for two cars that near each other at 65 m/s and more. With the drivers of e01dc5a no car does it there any more, in 160 trials each. On the Falkenbruchring it is open with the GT3 car (section 4).
- **The dip at Talsohle** may press the outer wheels onto their bump stops, in both cars. That was an estimate, and step 1 has measured it: the dip stays as it is. On a practised lap a wheel uses at most 64% of its way to the stop in the roadster and 76% in the GT3 car, and 73% and 87% with the softest springs. Only with the softest anti-roll bars too does one wheel of the GT3 car touch its stop, for 0.14 s and by 0.5 mm. With that setup the roadster leans on a stop for 1.0 s in Kessel, by 1.2 mm, which is the long bend and not the dip.
- **The new beginning in the same window** ends and starts the car's thread, sound and wheel, which today happens once for each run. A steering wheel must not jerk, and the sound must not crack.
- **Speed of the picture:** from the ridge one sees more of the track at once than anywhere on the Falkenbruchring. `--measure` has to get places of its own there, and tells in step 1.

## 8. Decided overnight, for the owner to confirm

**One promise of the plan didn't hold.** It said that no car that goes straight on hits a wall faster than 60 km/h. That holds for the roadster. The GT3 car may now hit as hard as at the worst place of the Falkenbruchring, 167 km/h. On the Rabenkamm its worst places are Schmiede with 158, Kapelle with 136, Talsohle with 130 and Kamm with 124. The owner decided on 2026-12-27 that these walls stay as they are.

The owner has since agreed to the layout and decided when players get it, and the others stay as decided. The owner was asleep, so the option that seemed best was taken for each. All of them can still be changed, the first six at the least cost before step 4.

| | Decided | Instead |
|---|---|---|
| 1. The layout | As drawn, anticlockwise | Mirrored, clockwise. It saves step 3, but feels more like the first track. |
| 2. The name | Rabenkamm | Silberkamm or Hochkammring. A short search on the web found no race track with any of the three names. |
| 3. The braking at Absturz | It stays blind, with the usual boards, which show in time (section 2) | The crest 100 m earlier, so that one sees the bend. It is easier, and the lap loses its boldest place. |
| 4. The last bend | One long banked bowl. The first draft had a double left, too much like the end of the first track. | The double left, with two bends to get right |
| 5. Hills beside the road | None of their own at first. The first drive shows whether they are missed. | Heights of their own in the track file, now. A grander view, for new proofs. |
| 6. Pits later | Best times on this track then begin again | Build the lane, its entry and exit and the final walls now, which nobody uses yet |
| 7. Changing the track | The game begins anew in the same window, with the bar for a moment | Only from the next start on, which is less work, but clumsy |
| 8. The server's car and track | Only for that visit, and the player's own choice stays | They become the player's choice |
| 9. When players get it | Once all that is being worked on is in, so after the races and the server (steps 4 and 5), with a release that the owner announces. Until then only test versions show it. **The owner decided this on 2026-12-27.** Before, it was planned for after step 6. **On 2026-12-28 they decided: with the next release,** without waiting for the long races, since the new opponents are postponed. | After step 5, with trees and stands like those of the first track |
