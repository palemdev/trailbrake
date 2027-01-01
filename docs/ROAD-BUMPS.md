# Bumps in the road

Status on 2026-12-28: the owner agreed to section 7 and to begin. Steps 1 to 3 are built, and step 2 needed no change. The owner drove it on 2026-12-29 and wanted it in `main` before the opponents were looked at, so step 5 belongs to the racecraft thread. In `main` only the practised lines are new. The next opponents had their quick check on the bumps on 2026-12-29: see "What step 3 built" in [RACECRAFT.md](RACECRAFT.md). A tester with a direct drive wheel has yet to compare the roads of an earlier prototype, whose measurements are below.

## Overview

The asphalt of every track gets small bumps that the wheels feel. How strong they are changes smoothly along the lap, from almost smooth on new asphalt to strong on an old road.

1. **It is for the hands.** On a smooth road, the rim of a steering wheel is nearly still on a straight. With bumps it says what the car rolls over, and where on the lap one is.
2. **Each track gets a character.** The Falkenbruchring is mostly good with old patches in the forest, the Rabenkamm is a worn mountain road, and the Möwenkai goes from a smooth quay into a rough old town.
3. **The car really drives over them.** They are in the physics, for everybody alike, and not an effect that only the wheel plays.
4. **All best times begin anew,** since every lap changes a little: by 0.01 to 0.38 s in the prototype, on the strongest bumps all around.
5. **ABS stays as it is.** Once it has rolled for a moment, bumps make its longest stops a few percent longer.

## 1. Where things stand

| | Now |
|---|---|
| The road | As smooth as glass between the kerbs. Only kerbs have ribs. |
| Kerbs' ribs | In the track file, felt by the wheels and not by the car's body (`Ground::base`). Bumps go the same way. |
| The wheel's force | Comes from the front tyres, 1000 times a second. So it has the bumps without any change to it. |
| Picture | Says nothing of bumps. `docs/TRACK-LOOKS.md` allows none that a wheel doesn't feel. |

### What the prototype showed

Its bumps are waves of 0.5 to 20 m in all directions, with the spectrum of the standard for roads, ISO 8608. **100% is a very good public road,** the middle of its class A, whose bumps are 1.8 mm high (the root of the mean square). In this plan a percentage is the share of that height, so 50% has a quarter of the roughness in the standard's sense.

The same strength all around the lap, with the test driver, on tyres held warm. The first two columns are the shake of the rim above 5 Hz in N m, at the full strength of a car without power steering. The game begins at 40% of that.

| Falkenbruchring | Straight, 0 / 25 / 50 / 100% | Corner, 0 / 25 / 50 / 100% | Lap at 100% |
|---|---|---|---|
| Roadster | 0.01 / 0.07 / 0.13 / 0.25 | 0.03 / 0.15 / 0.29 / 0.56 | +0.03 s |
| GT3 car | 0.02 / 0.05 / 0.10 / 0.20 | 0.07 / 0.19 / 0.35 / 0.69 | +0.06 s |
| Touring car | 0.01 / 0.03 / 0.06 / 0.11 | 0.12 / 0.20 / 0.32 / 0.54 | +0.31 s |

- **The other two tracks** give much the same shake. There a lap at 100% costs 0.01 to 0.05 s in the roadster and the GT3 car, and 0.18 and 0.38 s in the touring car. No lap left the road.
- **Wheels in the air:** the GT3 car has one off the ground for 0.2 to 0.4 s of a lap at 100%, and for none at 50%. The touring car lifts one for 7 to 8 s a lap today, and for 11 to 15 s at 100%.
- **A rim that nobody holds** moves by at most 3.2° at 100%, full strength and 216 km/h. That was watched for 4 s only.
- **The step of the physics** takes up to 4% longer, less than the measurement varies by. Kerbs were expected to cost a tenth.
- **ABS** looked like the open point. A stop from each of 12 places, with a full pedal, 0.3 s after the car was put on the road:

| At 100% | Smooth, mean and longest | Bumps, mean and longest | Without ABS, on bumps |
|---|---|---|---|
| Roadster, Möwenkai, from 100 km/h | 33.8 and 33.9 m | 34.4 and 37.0 m | 45.1 m |
| GT3 car, Rabenkamm, from 160 km/h | 57.9 and 58.2 m | 58.5 and 62.1 m | 79.2 m |
| GT3 car, Möwenkai, from 160 km/h | 59.2 and 60.8 m | 59.6 and 65.0 m | 76.6 m |

The mean hardly moves, but single stops do. **The reason was the test:** ABS learns the slope from rolling wheels, and after only 0.3 s it took a bump for a slope of up to 0.3 m/s². With 2.5 s of rolling before the brake, from up to 124 places all around each track (`wheel_lab stops`), against the same stops on a smooth road:

| Longest of all three cars and tracks | On the tracks' own bumps | With 100% all around |
|---|---|---|
| From 60 km/h | +4.4%, which is 0.4 m | +6.2% |
| From 100 km/h | +2.5% | +3.2% |
| From 160 km/h | +1.4% | +3.6%, and one stop of the GT3 car on the Rabenkamm +10.2% |

The means are at most 1.1% longer on the tracks' own bumps. Learning the slope half as fast was tried: it takes away that one stop, and a stop on a steep hill then takes 36 instead of 32 m, beyond its limit. So ABS stays.

**Not known:** how any of it feels, whether a percentage is right for a real wheel, what the opponents do in a pack on bumps, and what live tyres make of it.

## 2. In and out

**In:** bumps on the asphalt of all three tracks, with a strength that changes along the lap; the track tool; what ABS needs; the opponents' lines; a rougher sound of the tyres on rougher road.

**Out:**

- **A setting to switch the bumps off.** Laps and races would no longer be comparable. Whoever finds them too strong in the hands has the strength of the wheel.
- **Cobbles, manhole covers, potholes and joints of bridges.** They are single, hard edges, for which the car's step and the tyre are too coarse without more work.
- **Bumps on grass, gravel and asphalt run-off,** and any that differ from the left to the right of the road or grow while one races.
- **A tug at the steering from the scrub radius.** The prototype had it, and it added at most 0.013 N m in the roadster and the GT3 car. The touring car has a pull from its driveshafts already.

## 3. Design

### How strong it is, and where

A new section of the track file:

```
[bumps]
# Each number has bumps of its own.
pattern = 1
columns = distance, strength
# In m along the centreline, and the share of a very good public road's height.
0, 0.15
1172, 0.60
```

- **Between two rows it goes over smoothly,** as the profile's width and banking do, and it wraps at the end of the lap. So there is never a line where the road changes.
- **At least 60 m from 0 to 1,** and for a smaller change as much less. A car at 200 km/h then has a second for all of it.
- **Strengths go from 0 to 1.** A file without the section is smooth, so the test tracks and their hashes stay as they are.
- **The change of strength is in the slopes too,** so that heights and normals agree.
- `tools/track` writes the section from places in the layouts such as `at.before(6, 90)`, so the bumps move along if a corner does.

### The bumps

As in the prototype: one tile of 64 m, made of 400 waves when the track is read, and a lookup of nine numbers for each wheel. It takes 0.5 MB.

- **Each track has a tile of its own,** by a number in the file. Otherwise the same bumps would lie on all three.
- **The tile repeats every 64 m.** On a long straight that might be felt as a rhythm. The tester is asked, and a second tile of another size is the way out.
- **Beside the edge** they fade out over the last 0.5 m of asphalt, so nothing jumps at kerbs and grass.
- **The wheels feel them and the body doesn't,** as with ribs.
- **The live switch of the test version** stays out. In `main` the bumps depend on the track's file alone, so recordings, ghosts, servers and the comparison of the two compilers work as before.

### What one hears and sees

- **Sound:** the rolling of the tyres gets a little louder and rougher with the strength at the wheel. It is what players with a gamepad or keys notice.
- **Rumble:** none at first. Bumps come too fast for a gamepad's motors, and a constant hum tires.
- **Picture:** a rougher road is a little darker and more worn, with more seams. Then one sees what one feels. It is a step of its own, since it changes the pictures of `tools/looks`.

## 4. The three tracks

First values, to be driven and changed. "Before" is the braking zone. Fast places next to walls and places where the car gets light stay smoother on purpose.

**Falkenbruchring,** a modern circuit with an old part in the forest:

| Place | Strength |
|---|---|
| Start straight, Sägewerk | 15 to 20% |
| Weiher, Försterei | 30% |
| Schneise and Hochsitz, where roots have lifted the road | 60% |
| Before Köhlerkehre | 85% |
| Köhlerkehre, Wildwechsel | 40% |
| Dachsbau, Holzplatz | 50% |
| Steinbruch, where the lorries drove | 70% |
| Stadiontor to Heimkehr, new asphalt | 15 to 20% |

**Rabenkamm,** a mountain road that has seen many winters:

| Place | Strength |
|---|---|
| Start straight, Kapelle, Weinberg | 35% |
| Rebstock | 50% |
| Kamm, where the car gets light | 25% |
| Before Absturz, which is blind | 45% |
| Lichtung | 40% |
| Talsohle | 75% |
| Before Schmiede | 100% |
| Schmiede, Hang | 55% |
| Viadukt, a newer bridge | 15% |
| Buckel, Wasserfall | 65% |
| Hohlweg | 80% |
| Kessel | 40% |

**Möwenkai,** streets that were never made for racing:

| Place | Strength |
|---|---|
| Quay and Promenade, fast and between walls | 25% |
| Before Zollhaus | 75% |
| The climb | 45% |
| Burgberg, fast and between walls | 30% |
| Rosentor, Domplatz | 70% |
| Lange Gasse, Kornmarkt, the old town | 85 to 100% |
| Apotheke, Werfttor, the way down | 60% |
| Speicher to Fischmarkt, the shipyard | 50% |
| Slip | 70% |
| Leuchtturm | 40% |

## 5. Steps

| | Delivers | Check |
|---|---|---|
| 0. **The tester's answers** | Which of smooth, 50% and 100% feels right, and whether the scale has to be moved | A real wheel |
| 1. The road. *Built* | `[bumps]` in the reader, the lookup and `tools/track`, with the values of section 4 for all three tracks | Tests by hand-made numbers: height, slope against height, no seam, no jump at the edge or where the strength changes. `simlab/lap check` for three cars on three tracks. |
| 2. ABS. *Done, without a change* | The reason for the long stops | The longest of 12 stops at most 5% longer than on a smooth road, and the present checks of the brakes |
| 3. Sound. *Built* | Rolling that follows the road | The test of the sound |
| 4. **Test version** | For the owner and the tester with the wheel | They drive all three tracks. Then the values change until they are content. |
| 5. The opponents | Practised lines for nine pairs of car and track, and what the racecraft thread finds | Its quick check, and the long races once, before the merge |
| 6. The merge | `physics driving`, which ends the best times, new hashes, the news | `tools/full-checks` |
| 7. The look | A darker, more worn road where it is rougher | `tools/looks`, `--measure` |

- **Steps 1 to 3 can begin before step 0 is done.** Only the values wait for the answers.
- **Step 5 belongs to the racecraft thread,** which is building new drivers now. The bumps should come before the long races of those drivers, or right after their merge. Otherwise the long races run twice.
- **The checks don't get longer** than about 10 s: the lap checks run on the same laps as today.
- **Servers** have to be renewed together with the release, since both sides need the same track. That is a deployment of its own, with its own go-ahead.

### What the laps showed

On the Falkenbruchring, two limits of the lap checks were just missed, and the owner took both on 2026-12-29. They hold for that track alone:

| | Limit | Smooth | With bumps | Limit now |
|---|---|---|---|---|
| Hottest tread of the GT3 car | 115 °C | 112.7 | 115.1 | 116 °C |
| What cold tyres cost the touring car in the first lap | 1 s at least | 1.17 | 0.67 | 0.5 s at least |

`races rules check` and `physics check` find no change, since both drive on tracks of their own. Best times begin anew because a lap knows its track.

## 6. Risks

| Risk | Answer |
|---|---|
| It feels like noise and not like a road | Step 0 before the values are settled. The scale is one number. |
| Strong wheels rattle | At 40% strength, 100% bumps shake the rim by 0.1 N m on a straight and 0.2 to 0.3 in a corner. The limiter stays as it is, and the checks with the made-up wheel run on the new roads. |
| ABS stops late in the roughest braking zones | Step 2: by a few percent at most, unless one brakes within a moment of being put on the road, as after a recovery |
| The opponents make more mistakes, above all between the walls of the Möwenkai | The fast places there are smooth, and the racecraft thread checks before the merge |
| The touring car loses more than the others, up to 0.4 s | It is noted, and the cars race in classes of their own. If it matters, its dampers are the place to look. |
| Setups were tuned on smooth roads | `tools/check_setups --all` once, 25 minutes |

## 7. Decisions of the owner, 2026-12-28

The owner agreed to the first three, and that places may go up to 100%. Whether 100% itself is right is still for the tester to say.

1. **The characters of the three tracks,** as in section 4. *Recommended: yes, as a beginning.*
2. **All best times and ghosts begin anew, once.** Without that there are no bumps in the physics. *Recommended: together with the new drivers, so that players hear of it one time.*
3. **The same road for everybody, without a switch.** *Recommended.* The other way would be a list of times for each kind of road.
4. **How strong 100% is:** the very good public road of the prototype. *Recommended: decide after the tester's answers.*
