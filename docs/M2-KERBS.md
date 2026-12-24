# M2 working notes: kerbs

Status: the owner took both decisions as recommended on 2026-12-23, and accepted the work the same day without a test drive. So nobody has driven over the ribs by hand yet, and the questions of section 6 are still open. All steps are done. Section 9 has what came out.

## Overview

Kerbs get two kinds: smooth ones, as today, and ribbed ones that rattle. Ribs lie on every exit, and inside the medium corners. Where one brakes, kerbs stay smooth. Wheels, picture, sound and rumble all go by the same ribs.

1. **The track file describes the path of a wheel's centre,** already smoothed by the tyre. So one lookup per wheel stays enough, and nothing is added to `sim::State`.
2. **Ribs are 8 mm high and 45 cm apart.** In a prototype, wheels stay on them up to 240 km/h straight on, the test driver loses no measurable time, and every check of its laps passes.
3. **ABS stays as it is.** On ribs of 8 mm it still stops shorter than locked wheels everywhere. From 10 mm on it would need a change, which is measured and kept in reserve.
4. **Kerbs still count as track** when a lap is judged `[Decision 2]`.

The rest of the road stays smooth, and there are no high "sausage" kerbs `[Decision 1]`.

## 1. Where things stand

Read in the code at 6a24a97, or measured with a throwaway prototype outside the repository. The prototype spaces its ribs along the centreline, not along the kerb as planned below.

| | Now |
|---|---|
| Shape | Kerbs already have height: a smooth hump across, up over 60% of the width, level to 75%, then down to the ground behind. At both ends they rise over 3 m. No ribs (`sim/track/src/all/surface.rs`). |
| Grip | 0.95 of asphalt, a guess, since nobody seems to publish a value |
| Track file | `[kerbs]`: from, to, side, width, height. Written by `tools/track/track.py` from the corners in `layout.py`. |
| Falkenbruchring | 37 kerbs, 2,325 m: fast corners 1.5 m by 25 mm, medium 1.2 m by 35 mm, slow 1.0 m by 50 mm |
| A wheel meets it | At one point below its centre, looked up in every step of 1 ms |
| Sound | Blows every 45 cm on **every** kerb, though none has ribs |
| Rumble | One pulse for each turn of the wheel. It begins to blur at 55 km/h and is a hum from 137. |
| Picture | Red and white blocks of 1.2 m on the true hump, from the same function as the wheels |
| Track limits | A lap is spoilt when no wheel is over asphalt **or kerb** (`sim/timing`). Asphalt run-off is off the track. |
| Checks | The test driver never touches a kerb, and `simlab hashes` drives on planes only. **So no lap and no hash would notice a changed kerb.** |

**What a wheel feels** on ribs, straight on, with a ramp at the start. The least and most load of all four wheels, the worst of eight starting places. At rest the front left wheel carries 2,296 N.

| Ribs, valley to top | 50 km/h | 160 km/h | 240 km/h |
|---|---|---|---|
| **8 mm every 45 cm** | 1,303 to 3,579 N | 1,145 to 3,916 N | 881 to 4,372 N |
| 10 mm every 45 cm | 1,045 to 3,807 N | 861 to 4,198 N | 544 to 4,722 N |
| 15 mm every 45 cm | 406 to 4,362 N | 149 to 4,904 N | 0 to 5,646 N |
| 13 mm every 40 cm, the tightest that the file allows | 655 to 4,118 N | 339 to 4,732 N | 0 to 5,487 N |

- With half and a quarter of the timestep, the greatest load changes by less than 1%. At 240 km/h such a rib gets 6 to 7 steps.
- Sharp edges of 15 mm every 15 cm, looked up at one point, threw the car up to 10 m off its line, and half the timestep gave another result. Averaged over the tyre's footprint of 10 cm, such edges come close to the smooth wave. So the file holds the wave. Pacejka's rule is the same: below two or three footprints, a tyre at one point needs a [filtered profile](https://www.scribd.com/document/535583154/70165-10).
- **Across every kind of kerb** at 5 to 90° and 50 to 200 km/h, both ways, rolling and with a full pedal: no fault, no launch. With 8 mm of ribs a wheel is in the air for at most 110 ms rolling and 157 braking, against 103 and 150 on a smooth kerb. The bump stops are reached only while braking, on smooth kerbs too.
- **The floor must not feel ribs.** It is 12 cm above the ground and can touch a 50 mm kerb under braking. With the ribs' own slope that threw the car up with 300 m/s² and leaned it by 4°. When the body slides over ribs as over a smooth kerb, it is 30 m/s² and 2.5°, and 13 and 2.5° without ribs.

**What it does to laps.** With today's test driver: nothing, to the last bit. With a line that puts the inner wheels on the kerbs, and ribs on 15 kerbs:

| Ribs | Flying lap | A wheel in the air |
|---|---|---|
| None | 115.56 s | 0 s |
| **8 mm** | 115.58 s | 1.5 of 469 s |
| 10 mm | 115.62 s | 4.3 of 469 s |

That driver spent 31 s on ribs. Its laps passed all 21 checks with today's ABS: two equal runs, half the timestep, both aids, keys for pedals, nudges and spins. Differences below 0.05 s mean nothing, since rounding alone changes its practice by that much. It doesn't find the gain that the kerbs' width offers, so its laps show what ribs cost, and not what kerbs are worth to a player.

**What it does to the aids.** A full pedal down to 10 km/h, in metres, the mean of eight starting places:

| | 100 km/h, left wheels | 100, all | 50, left | 50, all | 30, left |
|---|---|---|---|---|---|
| Locked wheels, 8 mm | 46.9 | 48.4 | 11.0 | 11.5 | 3.9 |
| ABS, smooth kerb | 34.9 | 35.7 | 8.7 | 8.9 | 3.2 |
| **ABS, 8 mm** | 36.0 | 36.3 | 9.6 | 9.0 | 3.5 |
| ABS, 10 mm | 37.2 | 36.6 | **11.2** | 9.7 | **4.0** |

- No wheel locked, and the car turned by at most 3°. Traction control isn't disturbed by ribs of up to 20 mm.
- **In reserve:** averaging over 12 instead of 8 ms and opening at 20 instead of 12 per second in `brakes.rs` brings 10 mm to about the figures of 8 mm. All 116 checks of ABS, traction control and slopes pass with it. But it changes the brakes everywhere, a little for the worse in gravel and with a pumped pedal, and 20 ms already put the driver with keys off the road.

## 2. In and out

**In:** ribs in the track file, the lookup and the picture; smooth and ribbed kerbs corner by corner; sound and rumble by the ribs; checks that drive over kerbs.

**Out:**

- **Sausage kerbs** `[Decision 1]`. The FIA's [list of kerbs](https://www.fia.com/sites/default/files/regulation/file/List%20of%20Requirements%20for%20the%20Circuit%20Drawing%20-%20published%20on%2018.12.2012_0.pdf) has them 12 cm high, which is this car's ground clearance.
- **Roughness of the rest of the road.** The same means could do it, but it would change every lap and the car that the owner has just accepted, and ABS would need work first. It goes to `docs/IDEAS.md`.
- Changes to ABS, damage, wet or dirty kerbs, and a measured value for their grip.

## 3. Design

### Which corner has what `[Decision 1]`

**Ribs on every exit, none where one brakes.**

| Kerb | Kind | Why |
|---|---|---|
| Every exit, 12 kerbs | ribbed | The edge can be heard and felt while one accelerates, above all where one is fast |
| Apex of Weiher, Försterei, Holzplatz, Stadiontor, Kanzel, Heimkehr | ribbed | Invites one to lean on it, and tells one that one does |
| Every other apex, 8 kerbs | smooth | Fast corners would lift the light inner wheel. The slow ones are 50 mm high and narrow already. |
| Every entry, 11 kerbs | smooth | One brakes there |

That makes 18 ribbed kerbs with 1,300 m, and 19 smooth ones. Kanzel's exit and Heimkehr's entry are one kerb, which is ribbed. `circuit.py` joins kerbs of the same width and height, and gets the rule that a joined kerb has ribs if either had. Widths and heights stay.

### The track file

`[kerbs]` gets two columns in m, `ribs` and `pitch`: the height from valley to top, and the distance between two tops along the kerb's middle. A smooth kerb has 0 and 0. The kerb's height is the middle of its ribs.

| In the file | The reader |
|---|---|
| One of the two without the other, a missing column, or kerbs that overlap or are out of order | refuses it, with the line. Every track in the repository changes in the same commit. |
| A kerb whose length isn't a whole number of ribs | rounds the count, at least 1. **The limits below hold for the pitch after that.** |
| Pitch below 0.4 or above 2 m; ribs above 15 mm, a thirtieth of the pitch, or twice the kerb's height | refuses it. At 0.4 m a rib still gets 6 steps at 240 km/h. |

### The shape

- **Along the kerb** a rib is `step` up and down, the cubic that kerbs are made of already: no trigonometry, and at most 3.1° steep. **Across,** ribs grow with the kerb's own rise. So they are 0 at the asphalt's edge and behind the kerb, and there is no step anywhere.
- **Ribs lie evenly at the kerb, not along the centreline,** where the inside of the Köhlerkehre would squeeze them to two thirds. The reader adds up the length along the kerb's middle and keeps it as one `Cubic` for every 2 m, whose slope is its own derivative. So heights and normals agree, and a lookup takes the same time everywhere.
- **`Ground::base`** is the ground's normal without ribs. The body goes by it, both in the quick check whether it is near the ground and in the contact itself. With the ribs' own normal the quick check took each rib for a hill, and lookups on kerbs rose from 4.9 to 10.6 a step. With `base` it is 4.9 again, and laps equal, bit for bit, those that always look at the ground.

| State or overlap | What happens |
|---|---|
| Wheel half on the kerb | It counts where its centre is, as today. The ribs begin with the height, so nothing jumps. |
| Car at rest on ribs, or put down there by a reset or recovery | It settles in its springs as on any slope |
| Car on its side or roof | It slides as over a smooth kerb, give or take 4 mm |
| Kerb shorter than twice its ramp, or across the finish line | Ribs follow the kerb's own rise and range, as its height does today |
| Points that aren't finite, or far away | As today: grass, and no ribs. `base` is checked like `normal`. |

### What one hears, feels and sees

`Wheel` in the snapshot gets `ribs: Ribs { height, rate }`: how high the ribs are under that wheel, and how many it crosses in a second. The observer gets both with the surface from one new method, `Road::under`, in place of today's lookup. The rate follows from the wheel's motion along the kerb, so crossing a kerb at a right angle doesn't buzz.

The load on ribs swings up to 150 times a second, and the game looks 60 to 144 times. So sound and rumble go by height, rate and the load at rest, and never by the load of the moment.

| | On ribs | On a smooth kerb |
|---|---|---|
| Sound | Blows at `rate`, louder with height and speed. Rate is held while the height fades, or the pitch would sweep. | Rolling on concrete, and a soft tick at each block of paint |
| Rumble | As on a smooth kerb, and up to today's strength as ribs reach 8 mm. One pulse for each turn of the wheel stays: at 50 km/h ribs come 31 times a second, which no motor follows. Of several wheels, the strongest counts and not the first. | A third of today's |
| Chase camera and display | As now. Ribs move the camera by at most 2 mm. | As now |

**Picture.** Ribbed kerbs get pieces of their own, below the limit of 4,000 triangles each: four rows for each rib, today's ten points across, true normals, and valleys that are a little darker. Blocks of paint are three ribs long. The edges are stitched to the points of the coarse mesh, so no gap opens. About 2,900 ribs make some 210,000 triangles and 7 MB, against 564,000 and 55 MB for the track today. That is an estimate. Fewer points across are the way out if it costs frame time.

### Track limits `[Decision 2]`

The rule stays: one wheel over asphalt or kerb keeps the lap valid. In real racing the [white line](https://api.fia.com/sites/default/files/f1_driving_standards_guidelines_version_4.1_feb_20_2025.pdf) is the limit, and kerbs are outside.

Seven corners have asphalt run-off behind the exit kerb, so our rule lets three wheels run on it at full grip. The test driver was allowed that, once with the inner wheels on the kerb and once on the white line. It took 115.43 to 115.51 s in both cases, against 115.58 without, which is hardly more than its noise. So the rule made no difference to it. But it doesn't look for the best line there, and a player might find one.

## 4. Steps

| | Package | Delivers | Check |
|---|---|---|---|
| 1. Yardstick, can start at once | `simlab`, `simlab/lap`, `simlab/bench` | `Style::KERBS`, a driver whose inner wheels run on kerbs, also with keys for pedals; the rows below for smooth kerbs; hashes and times of step and whole tick on kerbs | On `main`'s shape. It counts the time on kerbs, so a lap beside them fails. A kerb 1 mm higher changes the hash. |
| 2. Groundwork, in the batch of shared changes | `types`, about 25 places that build a `Ground` | `Ribs`, `Road::under`, `Ground::base`, `Wheel::ribs` | Every hash of step 1 as before |
| 3. Shape | `sim/track`, `sim/sim`, `tools/track` | Columns, reader, lookup, `base` for the body; files with 0 ribs first, then with ribs | With 0 ribs: hashes as before. With ribs: normals match heights at every joint, edge and bank; ribs even within 5%; laps equal those that always look at the ground, also for a car 2 cm lower; damaged rows never panic. **Time of step and tick, now.** |
| 4a. In parallel | `simlab`, `simlab/lap` | The rows below on ribs | Their limits |
| 4b. In parallel | `sim/track/src/all/picture` | Mesh of the ribs | Within 3 mm of the wheels' ground, also inside triangles; no gap or sparkle at the edges; a moving camera in the lab shows no flicker, or the darker valleys go |
| 4c. In parallel | `game/audio`, `game/input` | Sound and rumble | Labs with a recorded drive, sampled at 144, 60 and 50 Hz: no dropouts, blows equal `rate`, front wheels on a smooth kerb don't hide rear ones on ribs |
| 5. Together, then **the owner drives** | all | `game/check.sh`, frame time over a lap, `sim/trace/tool measure` on a new recording, `tools/install-test` | Frame time as before; ghosts follow ribs within the time trial's limits; section 6 |
| 6. Review | all | An agent that hasn't worked on it plants bugs: signs, normals, edges, pitch, order. Then `ci.sh`, Windows, docs. | Every planted bug is noticed |

**If the step gets too slow** in step 3 (more than 0.05 µs off kerbs, or beyond M2's common limit on them), the ribs move only the height, and the normal stays smooth. Then `base` isn't needed. That loses a little drag and hasn't been tried.

**Rows of the suite:**

| Row | Limit |
|---|---|
| Straight over ribs, 20 to 240 km/h, eight starting places, every wheel | No fault; no wheel in the air up to 160 km/h; greatest load within 2% with half the timestep |
| In a bend at 0.9 g with the inner or outer wheels on ribs | No fault, at most 0.5 m further off the line than on a smooth kerb |
| Across every kind of kerb, rolling and braking | No fault; a wheel in the air at most 15% longer than on a smooth kerb; no jolt above 50 m/s² |
| ABS on ribs from 200 to 30 km/h, left or all wheels, and in the 60 m bend | At most 12% longer than on a smooth kerb and shorter than with locked wheels; no wheel locks; turns by at most 5° when straight |
| Traction control out of a corner with a wheel on ribs | At most 2% slower than on a smooth kerb, and at most 10° of slide |
| Laps with `Style::KERBS` | The limits of today's laps, with at least 5 s a lap on ribs |
| A wheel just inside and just beyond a kerb's edge, and a car that flies over it | The lap counts, doesn't, and is judged on landing |
| Drives over smooth and ribbed kerbs in the hashes | The same bits from both compilers |

## 5. Shared changes

| Where | What |
|---|---|
| `types` | `Ribs { height, rate }`, `Road::under` with a default, `Ground::base`, `Wheel::ribs` |
| `sim::State`, recording format, car file, backend, display, shaders | Nothing |
| Track file | Two columns in `[kerbs]`. Recordings of the old track are refused, as after any change of it. |
| Step time | One limit for all of M2 in the shared batch, as the tyres' plan proposes. We ask for 2.5 µs in the median on kerbs. |

- **Time trial.** Its step 1 has to be done before ours is merged, since nothing can play the owner's recordings after that. The new track starts a new table, and laps from before no longer drive as ghosts. So both our commits go out in one release, together with the other changes of the physics. `Wheel::ribs` becomes a channel. Its reference drives over kerbs and our hashes should be the same ones.
- **Tyres.** On ribs the load swings by up to 2,000 N, up to 150 times a second, and can be 0. Heat and wear should go by force and sliding in each step. The grip hardly falls on ribs because force follows load at once: a lag there would make ribs far slipperier. Above 170 km/h the swing comes mostly from the tyre's damping of 300 N s/m, which nobody has checked at such speeds. After a change of either, our rows run again.
- **Setup.** With a floor at 9 cm or more, no kerb is struck from an even ride. At 8 cm strikes begin, and at 5 cm a kerb throws the car up. Stiffer springs, dampers and bars lift wheels sooner. Our rows have to hold without a fault for every setup that a player can choose.
- **Looks.** We own shapes and normals, you own colours. The darker valleys can be your "how much of the sky is hidden". Painted kerb is one material for both kinds. Your change of the vertices comes before our step 4b. **Menus:** nothing, their setting for the rumble multiplies ours.

## 6. What the owner drives and looks at

`tools/install-test`, on a gamepad, with sound:

1. Lean on the inside kerbs of Weiher and Holzplatz, and run out over the exits, also the fast one of Sägewerk. Does one hear and feel the ribs without looking, from the first touch on? Is it pleasant after ten laps, or too much?
2. Brake across the smooth entries, hard on a ribbed exit, and between Kanzel and Heimkehr. Does ABS do what one expects, and do smooth kerbs still feel like kerbs?
3. Stop on a ribbed kerb and look at it from close by. Does the picture match?

If the ribs are too weak, sound and rumble come first, since they need no change of the physics. After that, 10 mm with the change of ABS that is in reserve.

## 7. Risks

| Risk | Response |
|---|---|
| Ribs feel like noise and not like a kerb | Height, pitch and place are numbers in `layout.py`, and the owner drives before the review |
| Tyres and setup take away what ABS has left on ribs | Our rows run after each merge. The change in reserve gives it back. |

## 8. Decisions

Both taken by the owner on 2026-12-23, as recommended.

1. **Which kinds of kerb, and where?** Recommended: ribs on every exit and inside the medium corners, smooth kerbs elsewhere, and no sausage kerbs. Those would keep players from cutting corners, but they are as high as the car's floor, and `docs/TRACK.md` asks for flat kerbs.
2. **Do kerbs count as track?** Recommended: yes, as today. The red and white edge is easy to see and now to feel, and it forgives small errors on a gamepad. The white line would be true to real racing, but it is stricter by the width of the kerb and spoils more laps. Changing it later would make kept lap times unfair, so it should be settled before the time trial is released.

## 9. What came out

| | Planned | Measured |
|---|---|---|
| Ribbed kerbs | 18 with 1,300 m | 18 with 1,302 m |
| Least and most load of a wheel on ribs, 50 / 160 / 240 km/h | 1,303 to 3,579 / 1,145 to 3,916 / 881 to 4,372 N | 1,146 to 3,604 / 953 to 4,379 / 800 to 5,195 N, on a kerb that also lifts the car by 1 cm |
| Drives of `simlab/kerbs` | The limits of section 4 | All 64 checks hold, also with tyres that heat and wear. ABS needs about 3% more way than on a smooth kerb, and at least 13% less than locked wheels. |
| Laps on kerbs | The limits of today's laps | They hold, also with both aids, with keys and both aids, and with tyres that heat and wear: 14.5 s of each lap on kerbs, 7.6 s of it on ribs |
| Ordinary laps | Unchanged | To the last bit. Only a car that was made to spin comes back 0.02 s later. |
| Body and `base` | As if it always looked at the ground | To the last bit, in laps and in all drives |
| Time of the simulation | Not slower off kerbs | Four laps take the same 5.7 s as before, on kerbs too |
| Picture | 210,000 triangles, within 3 mm | 149,000 more triangles in 73 more pieces, within 3 mm |
| Sound | Blows equal `rate` | At 29 to 190 km/h and 144, 60 and 50 Hz, with no gap |

- **The kerb's edges in the picture.** The rows of points next to an edge fan out from the points that the asphalt has there, so both sides share every edge and no gap can open. A test compares them one by one.
- **A car with a lower floor** differs from one that always looks at the ground when it brakes across a high kerb. That is so on smooth kerbs too, and on `main`: the quick check looks below the wheels, and a kerb between them can be 5 cm higher. The car of today isn't concerned. Setup should know, if its floor may come down.
- **`simlab/kerbs` with a floor at 10 cm** fails where the car brakes across kerbs of 35 and 50 mm, with ribs or without: the floor strikes the kerb.
- **The limits are for tyres with all of their grip.** With cold, hot or worn ones the car slides off the line at 0.9 g, on smooth kerbs just as much.

**The review.** An agent that hadn't worked on the kerbs planted 85 bugs. 58 were noticed and 27 weren't, among them a dark side that was on top of the ribs, a car put down on the slope of a rib, and checks of `simlab/kerbs` that had stopped checking. Each of the 27 has a test or a control now, and was planted again to see it noticed. It also found real mistakes, which are corrected:

- **The car's shadow and the chase camera followed single ribs.** With the car's middle over a ribbed kerb, the shadow tilted by up to 8 cm at the car's nose, and the camera nodded by 5° at 95 km/h. Both go by `Ground::base` now.
- **A light inner wheel lost its rattle in a fast bend,** since it leaves the ground between two ribs, and snapshots saw it there. On ribs a load now counts for about 0.1 s.
- **`ci.sh` went on if the two compilers gave other drives over kerbs.** It stops now.
