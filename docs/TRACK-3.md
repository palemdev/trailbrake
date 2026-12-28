# A third track: a street circuit

Status: planned on 2026-12-27 and built by 2026-12-28. The owner has driven it, and decided on that day that players get it with the next release. Section 8 has what they decided. What the computer's drivers still miss here is under "What step 3 found", and the owner accepts it as a known limitation for now.

## Overview

The third track goes through a town. The proposal is the **Möwenkai**: along a harbour quay, up into an old town and back down past the shipyard, between walls all the way. It is our own invention, not traced from a real one.

![The draft of the layout, with its two fast corners and its height profile](track-3.svg)

1. **It can be driven already.** All three cars lap the draft cleanly: the roadster in 1:45.8, the touring car in 1:33.5 and the GT3 car in 1:25.0.
2. **It has two fast corners,** as the owner asked. Burgberg is taken at 155 to 193 km/h, uphill, and ends in the braking for the next corner. Promenade is taken at 147 to 188 km/h, onto the quay.
3. **Walls need a rule.** Nothing in the game breaks, so a wall can replace the brakes. In the first draft, whoever drove into the wall at Rosentor without braking was **1.6 s quicker** over that stretch than a clean drive, and the lap would have counted. Section 4 has the cure.
4. **Races mostly work.** Eight races stayed within the limits. But opponents still run into a person who brakes for no reason, more often than on the first track.
5. **Most of the work is the town.** The game can draw woods, stands and vines, but no houses, no water and no paved ground beside the road.
6. **The order:** the bare track, then the rule for walls and the town side by side, then the opponents' lines and races, and at the end servers, replays and pictures. Players were to see nothing of it until all was done, and get it with the next release.

## 1. The track

### Character

- **The quay:** 600 m flat out along the water, then hard on the brakes for Zollhaus, a right angle between walls. It should be the best place to get past.
- **The climb:** 450 m straight up into the town, at up to 4%, and at its top the boldest place of the lap. **Burgberg** is a fast left between walls, and 85 m after it comes Rosentor, a right angle. Whoever is too quick in the one misses the other.
- **The old town:** round the cathedral square, flat out through the kink of Lange Gasse, and into the hairpin at Kornmarkt, which every car takes at 39 to 50 km/h.
- **Down to the harbour** at up to 7%, with Apotheke at the bottom.
- **The shipyard:** 360 m past the warehouses, another right angle, and then a quick left and right between the docks.
- **Leuchtturm and Promenade:** a slow corner at the lighthouse, and then all the way flat out through **Promenade**, the second fast corner, onto the quay. A good exit at Leuchtturm counts for nearly 800 m.

**How it differs from the other two.** They are wide, with grass and gravel beside the road. Here the wall stands 0.6 m behind the kerb. Seven of the 14 corners are about right angles or tighter, and one is slower than any on the other tracks.

### Targets

| | Möwenkai | Rabenkamm | Falkenbruchring |
|---|---|---|---|
| Length | 3.1 to 3.7 km, 3.49 as drawn | 4.79 km | 4.38 km |
| Corners | 13 to 17, clockwise, 14 as drawn | 14, anticlockwise | 15, clockwise |
| Fast corners, above 140 km/h in the roadster | 2, and one kink that is flat out | several | several |
| Height | 14 to 24 m, 19 as drawn | 65 m | 4.6 m |
| Slope along the road | up to 8%, 7 as drawn | up to 10% | up to 2.5% |
| Slowest corner | 40 to 60 km/h, 39 to 50 as drawn | 60 km/h in the roadster | 55 to 65 km/h |
| Width | 11 to 13 m | 13 to 15 m | 12 to 15 m |
| From the kerb to the wall | 0.6 m, paved, and more where a car goes straight on | wide run-off | wide run-off |

### Layout

Easing curves come on top of each corner's radius. The speeds are the slowest in the corner, of the computer's driver.

| No | Corner | Turn | Radius | Easing in, out | Width | Straight after it | Roadster, touring car, GT3 |
|---|---|---|---|---|---|---|---|
| | Start line | | | | 13 m | 170 m | |
| 1 | Zollhaus | right 90° | 18 m | 12, 16 m | 13 m | 451 m, closes the lap | 74, 87, 89 km/h |
| **2** | **Burgberg** | **left 45°** | **115 m** | **38, 38 m** | **12 m** | **85 m** | **155, 179, 193 km/h** |
| 3 | Rosentor | right 90° | 24 m | 14, 18 m | 11 m | 60 m | 75, 89, 91 km/h |
| 4 | Domplatz | right 58° | 65 m | 22, 22 m | 11 m | 95 m | 107, 124, 135 km/h |
| 5 | Lange Gasse | left 21° | 170 m | 25, 25 m | 11 m | 195 m | 147, 166, 187 km/h, flat out |
| 6 | Kornmarkt | right 163° | 14 m | 12, 16 m | 13 m | 195 m | 39, 50, 48 km/h |
| 7 | Apotheke | left 110° | 22 m | 13, 15 m | 11 m | 45 m | 62, 76, 77 km/h |
| 8 | Werfttor | left 45° | 45 m | 16, 20 m | 11 m | 360 m | 98, 112, 122 km/h |
| 9 | Speicher | right 85° | 19 m | 12, 15 m | 12 m | 75 m | 77, 91, 93 km/h |
| 10 | Trockendock | left 50° | 48 m | 18, 14 m | 12 m | 15 m | 106, 124, 133 km/h |
| 11 | Fischmarkt | right 50° | 48 m | 14, 18 m | 12 m | 55 m | 104, 123, 127 km/h |
| 12 | Slip | left 85° | 26 m | 13, 15 m | 12 m | 70 m | 75, 88, 90 km/h |
| 13 | Leuchtturm | right 132° | 24 m | 16, 24 m | 13 m | 235 m | 58, 69, 70 km/h |
| **14** | **Promenade** | **right 48°** | **92 m** | **30, 36 m** | **13 m** | **428 m to the line** | **147, 166, 188 km/h** |

Banking is 1 to 2° everywhere. The heights above the water go through: 1.5 m on the quay and up to 30 m before Zollhaus, 2.5 m at 10 m after it, 15.5 m at 30 m before Burgberg, 19.5 m at the end of Rosentor, 20.5 m at 60 m after Domplatz, 19.5 m at 60 m before Kornmarkt, 16.5 m at 10 m after it, 6 m at 20 m before Apotheke, 2.8 m at 20 m after Werfttor, 2 m from 200 m after it to Speicher, and 1.5 m at Leuchtturm. In the draft the curve through them dips to 1.34 m on the quay, about 85 m after the line, so the quay gets one more height there.

**The two fast corners are different on purpose.** At Burgberg all three cars lift within its first 12 m, and right at its end they brake for Rosentor. Promenade is flat out except for a lift of about 0.2 s, so it is about courage and about the exit of Leuchtturm. **It is easier than that:** in step 1 all three cars went through without lifting at all, and with no wheel beside the asphalt. A radius of 80 m changes nothing, since the road is wide enough to straighten a bend of only 48°. A radius of 50 m on a road of 11 m does: whoever never lifts then runs wide, and the GT3 car into the wall, twice, while a driver is off the throttle for 1.0 to 1.6 s and still takes it at 139 to 180 km/h. The layout stays as drawn until the owner says otherwise.

### Where one gets past

In 24 trials with the draft before, a car that is quicker started right behind another one, 12 with the roadster and 12 with the GT3 car. All got past, and nobody touched. In the GT3 car, half of them were past by the end of Zollhaus. That draft had the same right angles, but not yet the fast corners.

The hardest braking by the tool's estimate: Zollhaus from 200 to 78 km/h in the roadster, Kornmarkt from 171 to 48, Speicher from 167 to 79 and Apotheke from 131 to 67.

### Room for pits

As on the Rabenkamm, the layout keeps the room free and nobody builds them now: 45 m deep on the right of the quay, inside the lap, from 415 m before the line to 110 m after it. The land there is level.

- **The tool watches over it,** through `Pits` in the layout's targets, as on the Rabenkamm. The draft has a grandstand in that room, which moves to the other side of the road.
- **Entry and exit:** an entry after Promenade, and an exit in the 60 m that are left before Zollhaus. "What step 1 found" in section 2 says that the exit is too short.

### Going straight on

A town has no run-off. So the walls stand back only where a car arrives fast and has to brake hard:

| Corner | More room straight on |
|---|---|
| Zollhaus | 22 m |
| Speicher | 15 m |
| Apotheke | 9 m |
| Kornmarkt | 8 m |
| Rosentor | 6 m, for the reason in section 4 |
| Leuchtturm | 5 m |
| Burgberg, Promenade | 3 m |

The tool lets a car leave the road from every place at racing speed, without braking, and slide until it hits a wall. What counts is its speed across the wall:

| | Roadster | GT3 car |
|---|---|---|
| Allowed on every track today | 60 km/h | 167 km/h |
| **Worst places of the draft** | **88 at Promenade, 81 at Burgberg, 79 at Zollhaus**, 60 at Speicher | 157 at Zollhaus, 129 at Promenade, 127 at Burgberg, 119 at Speicher |

The GT3 car keeps its limit. **The roadster can't keep 60** on a street circuit with fast corners between walls. No car gets damaged in this game, so a hit costs time and nothing else. The touring car has no limit of its own in the tool yet. It gets one the way the GT3 car got its: what it does at the worst place of the Falkenbruchring.

These numbers are from the draft, where most of the strip before the wall is grass. Paved, by the tool in step 1: the roadster stays below its 90 everywhere, the GT3 car hits hardest at Zollhaus with 153, and the touring car stays below its 125.6.

## 2. Where things stand

Read in the code at ea6caba, and tried in a copy of it outside the repository, with stock Rust. None of the repository's own checks ran for this plan.

### What works without a change

| | |
|---|---|
| Track file | Narrow roads, right angles, walls right behind the kerb |
| Physics | Hits walls and slides along them. Hairpins in first gear. |
| The computer's driver | Practised the draft with each car and never touched a wall. It never touched a kerb either, so this says nothing about a person who uses them all. |
| Opponents | Know nothing of walls, but they stay on the asphalt, so 0.6 m behind the kerb is enough for them |
| Trying it | `--track FILE`, also in a test version. `--all-tracks` shows a track that players can't choose yet. |
| Judging hits in races | The race rules know when a car is at a wall |

### What was measured

| | Roadster | Touring car | GT3 car |
|---|---|---|---|
| Lap | 105.8 s | 93.5 s | 85.0 s |
| Top speed | 198 km/h | 220 km/h | 249 km/h |
| Wheels off the road, hits | none | none | none |
| `lap check`, not met | 1 of 25 | 0 of 25 | 2 of 25 |

- **Roadster and GT3 car:** with both aids a lap takes 0.32 s longer, and 0.3 are allowed. Step 1 finds out where the aids lose it.
- **GT3 car on cold tyres:** neither of two laps was clean, and the first lost 12.9 s, where 6 are allowed. New tyres are warm unless a player chooses cold ones, so this meets only those. Step 1 finds out where the car leaves the road.
- **No limit was raised to fit without the owner.** Below is what step 1 found, and what they decided.
- **Touring car:** it has a wheel in the air for 7.5% of all trials together. Step 1 looks at where that is, and whether it does harm.

**What step 1 found,** on the paved track with 3 m between its points. All three cars lap it cleanly, also on a line over the kerbs. `lap check` still says no in four places, and with the line over the kerbs in two more. In none of them is the tool or the layout mistaken:

| Limit elsewhere | Measured | Why | **Decided by the owner on 2026-12-28,** for the Möwenkai only |
|---|---|---|---|
| Both aids cost at most 0.3 s | Roadster 0.38, GT3 car 0.34 s, touring car 0.00 s | Traction control costs time on the way out of the slowest corners, here Kornmarkt, Apotheke and Leuchtturm. The Falkenbruchring has one such corner, and costs 0.23 and 0.21 s. | 0.45 s for the roadster and the GT3 car. The touring car keeps 0.3 s. |
| GT3 car from cold tyres: one of two laps clean, the first 2 to 6 s slower | None, 12.6 s. Over the kerbs one of two, 13.7 s | The trial's driver doesn't know that the tyres are cold, and runs wide at Zollhaus, Rosentor, Kornmarkt and Speicher. Elsewhere there is run-off, and here a wall. The game starts on warm tyres. | It has to get round twice by itself and without a fault. No clean lap, the first at most 15 s slower, and the second quicker than the first. |
| Touring car from cold tyres: 1 to 6 s | 0.85 s, and 0.97 s over the kerbs | It loses less, as on the Rabenkamm | From 0.5 s |
| Touring car with both aids and keys for pedals: at most 2.5 s | 2.77 s, and 2.35 over the kerbs | With keys a pedal is either up or down. In which corners that costs the time wasn't looked into | 3 s |
| Over the kerbs: at least 5 s of a lap on ribs | Roadster 3.6 s, the others from 2.7 s | The limit was made for the Falkenbruchring, which has longer kerbs | From 2.5 s |
| Over the kerbs, roadster from cold tyres: 0.3 to 1.2 s | 0.23 s | It drives slower there, with room to the wall | From 0.2 s |

- **Braking boards** stand before five of the seven right angles. The game puts them where a car loses 16 m/s or more, and before Slip and Leuchtturm it loses less, since they follow right after other corners. No fence and no bank is where it would hide a board.
- **The pits' way out is too short.** From the end of the room at 110 m it is 60 m to Zollhaus, where cars brake from 150 m before the corner. Whoever leaves the pits would be in their way. **If pits are ever built, the way out has to go on inside Zollhaus and join after it, or the room ends at the line.** The way in is no problem: the room begins right after Promenade and is 525 m long, and from 188 to 60 km/h a car needs about 140 m.

With these limits all three cars pass, on their own lines and over the kerbs. `ci.sh laps` checks their own lines. Over the kerbs it is `lap content/tracks/moewenkai.track car content/cars/CAR.car kerbs check`, by hand.

**Each limit still finds a fault that was planted for it:** traction control that steps in at 40% of its slip costs the roadster 4.9 s and the GT3 car 4.3 s. ABS that lets go at 30% of its slip costs the touring car 18 s with keys. A trial whose cold tyres are really warm fails with all three cars, and so does one where the GT3 car's tyres never get warm: 22.8 s, and the second lap is slower. Without ribs on the kerbs there are 0 s of them.

**Races** on the draft, with twelve of each car. The touring car wasn't tried.

| Trial | Roadster | GT3 car |
|---|---|---|
| 4 races of 3 laps, with a stranger among them | All limits kept. 14.8 passes for each race, hardest contact 3.3 m/s, nobody off the road or put back | All limits kept. 8.2 passes, no contact by an opponent, nobody off the road or put back |
| Side by side into a corner | 51 pairs, 1 touched | 50 pairs, none touched |
| Coming up behind a stranger who brakes early, or who comes back onto the road, 40 trials each | 2 contacts, within the limit | none |
| **A person who brakes for no reason, 24** | **10 trials with a hit,** at up to 9.2 m/s | **3 trials with a hit,** at up to 12.2 m/s |
| **A car that comes the wrong way, 24** | none | **3 hits,** at up to 29 m/s |
| The same two on the Falkenbruchring | none | none |
| Getting away at the start | Fails by 5 ms, at strength 0 | Fails by 4 ms, at strength 100 |

- **Most of the hits are at Speicher,** and some at Zollhaus and Kornmarkt: where one brakes hardest, and the road leaves no way round. The branches `racecraft-2` and `drivers-rabenkamm` are working on how opponents follow people, so this has to be repeated with what they bring.
- **How many places one loses at the start** wasn't measured, since that trial stops when getting away fails.
- **Four races with each car are few.** `check_races` drives 150, and its limit for going side by side needs at least 50. The roadster's stranger was also hit once at 4.4 m/s by one that came from behind.
- **All of this is from ea6caba,** and from before Rosentor got its room. It is measured again on the track that step 1 makes.

**What step 3 found** on 2026-12-28, on the finished track, with all three cars and the drivers that are in `main` since that morning (cc1f773). The table has their numbers. A first round with the drivers of `racecraft-2` (da2f1bd) found two mistakes that have been mended since, see below.

| Trial | Roadster | GT3 car | Touring car |
|---|---|---|---|
| **Getting away,** 60 m. Strength 100 may take 0.01 s longer than a person, and strength 0 0.21 s | **Strength 0 takes 0.215 s longer** | **Strength 100 takes 0.015 s longer** | Within both limits |
| **Somebody stays on the grid, and 100 starts with an attacker** | Within the limits | Within the limits | Within the limits |
| **Braking for no reason, standing on the line, the wrong way, weaving,** 32 trials | No hit | **Two hits with one that comes the wrong way,** at 32.2 and 28.0 m/s | No hit |
| **Coming up behind a stranger who brakes early or comes back onto the road,** 128 trials of each. 0.5 and 1.5 m/s for each trial are allowed | 0.10 and 0.20 m/s, the hardest hit at 19.3 m/s | 0.00 and 0.13 m/s, at up to 10.6 m/s | 0.09 and 0.02 m/s, at up to 5.6 m/s |
| **A car that is 3% quicker,** 50 trials. 90% have to get past | **43 get past.** On the Falkenbruchring all 50 do | 49 get past | 49 get past |
| **150 races of 5 laps with twelve cars** | **Not passed yet:** stopped on 2026-12-28, since the drivers will be replaced. Those of da2f1bd kept all limits, with 18.2 passes a race | **Not passed yet:** stopped as well, and never driven to the end | **Not passed yet:** stopped as well, and never driven to the end |
| **20 laps with twelve cars** | All limits kept, 12 passes | All limits kept, 12 passes | All limits kept, 10 passes |
| **People across the road,** 18 trials | Nobody is hit by an opponent | Nobody is hit | Nobody is hit |

- **The hits at Speicher, Zollhaus and Kornmarkt are gone** in the roadster. The draft had 10 in 24 trials.
- **People across the road** is a new trial, `races pileup`. Four people stand side by side at Zollhaus, Kornmarkt or Speicher, and eight opponents come. All stop, though in the queue some touch each other, at up to 6.3 m/s, which `races starts` wouldn't allow on the grid. Then the people ask to be put back, one after the other. They stand up to 75 m further back, no opponent runs into them, nobody stays stuck or gives up, and all are past after 42 s at most. So being put back needs no change for a street. The trial's people drive roughly. They hit each other and opponents at up to 5.7 m/s, which says little about the opponents. With the rules on, people who stand become see-through before they ask, so the trial is only for races without rules.
- **Whose fault a touch is:** the opponent's, if it came towards the person at more than 1 m/s, from behind, backwards or across the track, whatever the person did. Three versions before this one were wrong. They only asked who was ahead, blamed an opponent that braked on its own side while a person cut across its nose, or let opponents go because the person came faster. In the 27 touches with people above 1 m/s, these drivers came towards them at 0.7 m/s at most. Two plants are found with each car at each of the three places: opponents that steer into a person within 4 m, and opponents that also brake to be the slower one. An opponent that spins into somebody, or brakes hard right in front of them, still goes free.
- **The touring car's hit on the grid, mended since.** With da2f1bd, car 10 ran into car 4 from behind at 5.3 m/s when somebody in place 1 stayed there. A car that stands on its brakes jitters around zero, and at -0.00 m/s the drivers took it for one that comes the wrong way, and didn't brake for it.
- **A car that stood on the straight, mended since.** With da2f1bd, an opponent ran into it at 27.4 m/s in one of the roadster's 50 trials with a quicker car. They saw 120 m ahead, and need about 110 m to stop from 52 m/s. Now nobody is hit in any of the three cars' 50.
- **No limit and no driver was changed. Three things are still missed:** getting away, the roadster's 43 of 50, and the GT3 car's two hits with one that comes the wrong way. The thread that works on the opponents has them, and tests the drivers that come next on this track too. The owner agreed on 2026-12-28 to leave the limits as they are, and to only report touches between opponents in the pile-up's queue until those drivers are there. Later that day they postponed those drivers, and decided that players get the track all the same: **what is missed here is a known limitation for now.**

### What assumes a wide circuit

| Where | What |
|---|---|
| `tools/track/check.py` | `IMPACT` allows the roadster 60 km/h across a wall. `JERK` refuses 19 places where the road bends too quickly for its 25 m/s³, up to 58 at the entry of Zollhaus, though all cars drive them cleanly. `FIT` allows 10 mm between the file and the design, and tight corners have 19 mm at points 5 m apart. Between the paved ground and a wall it wants half a metre of grass. |
| `tools/track/circuit.py` | Walls that stand back do so in steps of 3 m. Beside a street such a step stands on the road, and the game refuses the file. With 0.4 m it works, with 420 rows of at most 2,000. |
| `tools/track/lap.py` | The estimate never takes first gear, and Kornmarkt needs it |
| The strip beside the road | The draft has paved only the places where the wall stands back. Everywhere else, 1.6 to 2.1 m of **grass** lie between asphalt and wall where there is no kerb. |
| `game/scenery/src/all/furniture.rs` | Braking boards are 1.9 m wide and stand between road and wall. Here they and the gantry's legs would stand over the road. |
| `game/scenery/src/all/posts.rs` | The replay's cameras need 3 m between road and wall, and take every wall as endlessly high. So nearly all of them would hang above the road. |
| `game/settings/src/all/tracks.rs`, `game/check/parts/tracks.sh` | Three lists for exactly two tracks, and a check that names both |
| `simlab/lap/src/check.rs`, `simlab/race/src/whole.rs` | Where a race trial begins is a row for each track |
| `sim/driver/src/all/control.rs` | A driver counts as lost 9 m from its line. This street is 5.5 to 6.5 m wide on each side, so here only the angle tells. |
| `game/scenery`, `game/view/src/all/sky.rs` | Beyond the asphalt there is grass, the land goes on for 6 km at the height of the road, and two rings of forest stand around it. So there is no water, no quay wall, no pavement and no horizon over the sea. |

## 3. In and out

**In:** the layout, walls and kerbs; a rule for hitting walls; the town by day; time trial, laps and ghosts; races with each car; servers; cameras for replays.

**Out, for now:**

- damage to the cars
- bridges over water, tunnels and roads that cross. The ground has one height for each place. A footbridge over the road works, since it is only a picture.
- cobbles, manhole covers and other bumps
- night, rain, and lit windows
- pits, beyond the room for them

## 4. Design

### Hitting a wall must not pay

For each corner, a program drove with too much speed, 66 ways of doing so, and slid along the outer wall with full throttle. This is the quickest way with a hit, against a clean drive through the same stretch:

| Corner | GT3 car | Roadster | Would the lap count? |
|---|---|---|---|
| **Rosentor, without more room** | **1.6 s quicker,** into the wall at 108 km/h | **1.7 s quicker,** at 77 km/h | yes |
| **Fischmarkt** | 0.3 s quicker, though 7 km/h slower at the end | no gain | yes |
| **Slip** | 0.2 s quicker, at up to 103 km/h | 0.2 s quicker, at up to 81 km/h | yes |
| Domplatz | 0.1 s quicker, but 21 km/h slower at the end | no gain | yes |
| Rosentor with 6 m more room | 0.2 s slower, and 27 km/h slower at the end | not tried | no |
| Zollhaus, Kornmarkt, Apotheke, Speicher, Leuchtturm | 1.0 to 3.8 s slower | 0.8 to 3.5 s slower | mostly no |
| Werfttor, Trockendock | 1.6 and 2.1 s slower | 1.9 and 2.8 s slower | mostly no |
| Burgberg, Lange Gasse, Promenade | No try hit a wall, so this says nothing yet | | |

**What this trial can't see.** It left out every try without a hit above 2 km/h. So a car that reaches the wall at a shallow angle and then leans on it with full throttle never showed. That way may pay too, most of all at the exit of Leuchtturm, before 800 m flat out. And some of the quickest ways above begin with a hit of only 11 to 16 km/h across the wall. The touring car wasn't tried, and the roadster's run ended before Promenade.

So the plan has two parts:

- **Room at Rosentor,** 6 m. It is in the draft. The laps and races above are from just before, without it.
- **A rule: a hard hit makes the lap invalid,** on every track. A light touch stays free, since one brushes a wall in a town. The limit starts at **15 km/h across the wall**.

**How the rule works:**

| | |
|---|---|
| **What it goes by** | `last_blow` won't do. It mixes walls with other cars, and hides a weaker hit for 0.1 s after a harder one. So each step says how fast the body closed on a **wall** in that tick, for a car alone and for cars that touch each other. This goes through `sim::Feedback` into the snapshot. It isn't part of the state, so no hash, recording or packet changes. |
| **Where it is judged** | In `sim/timing`, which game and server both use, together with "all wheels off the road". The proved clock behind it stays as it is. |
| **In the tick at the line** | A hit spoils the lap that ends and the one that begins, as leaving the road does |
| **Pushed by another car** | Counts too, if the car had any way to go before the wall. One that already stands against it and is pushed there hardly moves, so its lap counts. The clock doesn't know whose fault it was. In races, the race rules judge that, and nothing changes in them. |
| **On the screen** | One's own game says that it was the wall. Laps from a server say "invalid" as today, so `net/wire` doesn't change. The game's log names each hit of a drive alone against the clock with its place and speed, so that a person's own touches can help to set the limit. |
| **Leaning on a wall** | Only if the trials find that it pays. Then a lap also ends as invalid after a certain time on a wall, and brushing it once stays free. |

**Saved laps keep what they have.** `simlab/physics` ends all best times when laps are timed differently, on every track, and then old recordings can't be played either. That is right when a car drives differently, but here only some laps stop counting. So `PHYSICS` stays, and the tool gets a word of its own for this, `physics rules`. It refuses if anything but the validity of laps has changed. Its reference drives wouldn't notice the rule today, because their lap into the wall is already invalid from the grass. They get one that hits a wall with a wheel on the road. If this can't be done without ending the best times, the owner decides first.

**The trials of step 2,** with each of the three cars, on the track from step 1 and with the real clock:

1. Too fast on the practised line, as above, and now with the tries that hit nothing hard
2. A gentle approach, and then leaning on the outer wall with full throttle, at the exit of every corner
3. Several light touches in one corner
4. Burgberg, Lange Gasse and Promenade, aimed at the wall on purpose

Each is compared with a clean drive up to the end of the next straight, and whatever is quicker there over a whole lap. The limit is right when none of these ways is more than 0.05 s quicker and still valid. That is no proof that no other way exists, and a person may find one.

**What step 2 found.** 406 tries at each of the 14 corners with each of the three cars:

- 60 too fast on the practised line, by 3% more grip than there is up to 4.5 times as much, and with full throttle after the first hit
- 117 too fast, and braking or turning in on the wall after the first hit
- 90 gently onto the outer wall at five angles and then leaning on it with full throttle, from 40 m before the corner to its end
- 124 light touches one after the other, with the outer wall or the inner one, and 15 a little too fast and then leaning

Each ran to the end of the next corner, so that arriving there too fast costs what it costs, and not a whole lap. A difference in speed at that place counts as the time that it takes to win it back, 2 s for the whole of the speed. The best drive that touches a wall, and that counts, against the best one of the same tries that touches none:

| Limit across the wall | Quicker with the wall | Which |
|---|---|---|
| None | Roadster 0.22 s, touring car 0.38 s, GT3 car never | Slip, with hits of 81 and 76 km/h |
| 70 km/h | Touring car 0.04 s, roadster 0.01 s, GT3 car never | Slip, with hits of 61 and 65 km/h |
| 60 km/h and less | Never | |
| **15 km/h** | Never | The nearest is 0.04 s slower: the GT3 car at Domplatz, with a touch at 3.5 km/h |

- **15 km/h stays.** Leaning on a wall never pays, so it needs no rule of its own.
- **Burgberg, Lange Gasse and Promenade:** whoever aims at the wall there hits it too hard for a lap that counts, and still loses 0.6 s or more. At Lange Gasse the car is off the road before it reaches the wall.
- **It is no proof.** The tries follow the computer's line, and a person may find another way. When one drives alone against the clock, the game's log says of each hit where and how hard it was. Races and drives on a server don't.

### The tool for tracks

A layout says what it wants in its `Targets`, each number with its reason. What it doesn't say is as today, so the other two files stay the same to the byte.

| New in `Targets` | For the Möwenkai |
|---|---|
| The most speed across a wall, for each car | Roadster 90, GT3 car 167.5, the touring car as on the Falkenbruchring |
| How quickly the road may bend | 60 m/s³, just above what the entry of Zollhaus needs. It still finds a corner whose easing is too short by half. |
| Steps of a wall that stands back | 0.4 m |
| Distance between the file's points | 3 m, which gives about 1,160 of at most 5,000 and brings the 19 mm below 10 |
| Ground up to the wall | Paved, without the strip of grass |
| Slowest gear | First |

- **Paved from wall to wall:** straights, gutters and tapers too. It counts as run-off, so a car with all wheels there is still off the road. The walls stay where the draft has them.
- **A check that no wall stands on the road or a kerb,** made with the rows that go into the file, in words that name the corner. Today only the game notices.
- **Braking boards and gantry legs** stand behind or above the wall where there is no room before it.
- **A first `moewenkai.scene`** from things that exist: tyres where one goes straight on, fences, and high banks behind the inside walls. The walls are 1 m high, so without these one would look across every right angle, and the bare track would drive easier than the town. Houses take the banks' place later.
- **`track.py --check`** goes through the layouts side by side and draws no pictures, so a third track makes it no slower than today.

### Opponents and people

- **Lines** for each car, `moewenkai.CAR.line`, once step 1 has fixed the layout.
- **Being put back** looks for a free place in the last 300 m, 8 m from any other car, and takes one that others come to after 5 s. In a street with a pile-up it may put a car behind a blind corner. Step 3 tries it with several cars across the road at Zollhaus, Kornmarkt and Speicher.
- **Yellow flags and see-through cars** exist and help here more than elsewhere. No new rules.

### The town

It goes into `content/tracks/moewenkai.scene`, so laps, lines and recordings stay valid when it changes. In this order, so that each part can be looked at by itself:

| Part | What | New |
|---|---|---|
| 1. Ground | Paving from the wall to the houses, the quay's edge, water beside it, and a horizon over the sea | Land that ends at the quay, a surface for water, and no forest on that side. The hardest part, so it is tried first, with one picture from the quay. |
| 2. Houses | Rows of town houses with gables along the old town, warehouses at the harbour. A few shapes, with images of fronts and different colours. | Houses, and images of fronts |
| 3. Landmarks | One for each part of the lap, so that one knows where one is: the cathedral at Domplatz, the gate at Rosentor, cranes at the shipyard, the lighthouse | Four models |
| 4. Street | Lamps, high fences on the walls, boards, tyres where one goes straight on, a footbridge, stands on the quay | Only the lamps. The rest exists. |

- **If the water takes too much,** the quay gets a solid wall, with masts and cranes behind it, and water only in the gaps.
- **Houses stand 4 m or more behind the wall,** so that there is a pavement, light on the road, and room for the replay cameras.
- **Houses hide things.** `scenery::sees` has to know them, and how high a wall is, or the cameras beside the track look at a wall. The same goes for the shade on the ground, which today paints a forest's floor.
- **Everything new in the file has limits,** as the rest has. A scene with a mistake in it still opens the track, bare, and the log says why.
- **Speed is measured after the first full row of houses,** not at the end. A town may draw faster than a forest, since houses hide what is behind them, but that is a hope. The limits stay those of [TRACK-LOOKS.md](TRACK-LOOKS.md): the slowest view takes at most 2.3 ms on the RTX 3080 and 5.5 ms on the RTX 2070, and the track's picture 1.5 s to make.
- **Images** come from Poly Haven and ambientCG, which are free of rights (CC0). The licence is read on each one's page, and a README names each image. From anywhere else there is only a list, and the owner decides.

**What step 4 built,** in all four parts:

- **Nothing cuts into anything else.** Landmarks have their places first, then the houses in the order of the file. A house without room gets less deep or is left out, and trees keep 3 m away.
- **No images were needed.** Houses, ships and the lighthouse are shapes with colours, windows included. Only the materials that the game already has give them their surface.
- **Two new materials,** `Water` and `Paving`. The water is a disc to the horizon with waves that the card works out. Everything beyond a shore is cut off the land.
- **The cathedral stands on the outside of Domplatz,** straight ahead of who comes from Rosentor. On the square inside the bend one only saw it by looking sideways.
- **Speed at 1920x1080 on Medium:** the slowest view takes 1.8 ms on the RTX 3080, of 2.3 that are allowed, and 3.4 ms on the RTX 2070, of 5.5. The Falkenbruchring takes as long on the first and 4.6 ms on the second. Loading the whole track took 0.54 s.
- **Cameras for replays** came with step 5. Where a street has no room before a wall, they stand at its face, above its top, and see over walls, but not through the fences behind them. The Möwenkai has 21 of them, 17 of which stand so, and `moewenkai.cameras` has 12 fixed ones for whoever watches a race. None loses the car. Those of the other two tracks are the same as before. `tools/looks` draws five places of the town.

### On a server

**Tried on 2026-12-28,** all on one PC, with `track = moewenkai.track` in the server's settings, and with the drivers of da2f1bd:

- **A race of one lap with each car,** with four scripted players and eight opponents of the computer. All players stayed online to the end, and all finished. The server was busy 10 to 12% of the time, and no input came too late. In the roadster's race each player was put back once: they drive without looking at others, and Zollhaus comes 190 m after the line.
- **The real game joined** with `--all-tracks` while it still had the roadster on the first track. It changed to the GT3 car and the Möwenkai by itself, and raced among twelve cars without a fault.
- **Without `--all-tracks`** it says: "Everybody drives the GT3 on the track Möwenkai there, and your game has no Möwenkai." That was before players got the track.
- **No new check.** `online.py` already plays all of this on the Rabenkamm, and nothing in it depends on which track it is.
- **Places for `--measure`** came with step 4: 14 on this track besides the common ones.

## 5. Steps

Each leaves the game whole, so it can land by itself. A fresh agent reviews each step before it is handed over. Where pictures have to be judged, a fresh agent looks at them too, and they are kept for the owner.

| Step | Needs | Work | Done when |
|---|---|---|---|
| 1. The track | nothing | `tools/track` as in section 4. The layout, paved, with its walls, room straight on and room for pits. The first scene. The game's lists, hidden from players. Where the aids lose time, and where the GT3 car leaves the road on cold tyres. | The other two files are the same to the byte. All three cars lap it cleanly, also over the kerbs, and `lap check` passes for each, or the owner has numbers and a proposal. The boards before each right angle that has some can be seen in time. |
| 2. Hitting walls | 1 | The rule, words on the screen, `physics rules`, and the trials | None of the ways in section 4 pays with any car. A clean lap and a light touch stay valid, and so do the players' saved laps. |
| 4. The town | 1 | Ground and water first, then houses, landmarks and the street | Pictures after each part have been looked at. The limits for speed hold on both cards. |
| The lines | 1 | One for each car | `ci.sh` accepts them |
| 3. Races | The lines, and `racecraft-2` when it is final, which brings `drivers-rabenkamm` with it | Following people in a narrow street, the start, being put back. How long a step takes with twelve cars and 420 rows of walls. | `check_races` keeps its limits with all three cars, `starts` and `rude` included |
| 5. Finish | all | A race on a server on this PC, cameras for replays, `tools/looks`, places for `--measure`, `TRACK.md`, `NEWS.md` | All checks pass. A release, and a deploy to the owner's server, each need their own go-ahead. |

**Side by side:** 2 with 4, and later 3 with 4. The numbers of the steps are older than their order.

**Test versions** have as much of it as is ready, bare at first. **To try there:** Are the walls exciting or only annoying? Is Burgberg fast enough, and is Promenade too easy? Can one see into the right angles in time? Is Kornmarkt too tight? Is there room to get past?

### Where others work too

| Work | The same files | So |
|---|---|---|
| Opponents (`racecraft-2`, `drivers-rabenkamm`) | `sim/racecraft`, `simlab/race` | Step 3 waits for both |
| Races and servers on the Rabenkamm | `simlab/race/src/whole.rs`, `net/wire` | Step 1 adds one entry. Step 5 comes after them. |
| Race rules on servers (`rules-on-server`) | `sim/race`, the server | Step 2 changes `sim/sim`, `types`, `sim/timing` and the screen, but neither `sim/race` nor `net/wire` |

## 6. Checks and what they cost

| Check | Finds | Time |
|---|---|---|
| `track.py --check` for the third track | A wall on the road, a hit that is too hard, a file that isn't what its layout gives | 21 s for one track with its drawings on a busy PC. Side by side and without drawings, the aim is no more than today for all three. |
| `lap check` with each car and the three lines, in `ci.sh laps` | A layout, physics, car or driver with which the cars no longer get round well, and a line that isn't today's any more | 7 to 9 s more than with the lines alone, which took 3 s, on a busy PC |
| Unit tests in `sim/sim` and `sim/timing` | Just below and above the limit, a wall hit right after one with a car, both in one tick, the tick at the line, ticks that were left out, being put back | Under a second |
| Sliding along the wall | A hit that pays, after a change to the walls, the tyres or the rule | About 2 minutes for each car over all corners, on one thread of a busy PC. So all corners by hand, and only Rosentor, Slip and Fischmarkt in `ci.sh`. Aim: 10 s. |
| `check_races` on the third track | Opponents that race badly there | Minutes, so only after changes to them, as now |
| `races pileup` with each car, in `check_races` on this track only | Opponents that don't stop for cars across the road, and a rule for putting back that puts a car in somebody's way or lets nobody out. Both were planted and found. | 24 to 50 s for each car on 4 threads, only in the full run without rules |
| Places in `tools/looks` | Broken scenery | Aim: under 5 s |

If `ci.sh` or `game/check.sh` gets more than 10 s longer, the owner decides what goes. Until then, what is over stays a check by hand.

**Planted mistakes:** take away the room at Rosentor, set the limit for hits to 200 km/h, let a hit with a car count as one with a wall, put a wall onto a kerb, halve the easing of Zollhaus, and place a house before a replay camera.

## 7. Risks

- **It drives well for the computer and badly for a person.** The driver knows every wall. A person has 0.6 m behind the kerb for a mistake, and no damage doesn't mean no frustration. The rest is built before the owner has driven it, as they wished. If the first drive then changes the layout, lines, limits and some houses have to be made again.
- **A race may end in a pile-up** in the first right angle. Eight races had none, but the computer's drivers are more careful than people on a server.
- **Water and the edge of the land** are new to the game's picture. Section 4 has the simpler way.
- **The rule for walls touches every track.** A mistake in it takes valid laps from players on the other two as well. So their own walls are part of its tests, and a clean lap there stays valid.

## 8. Decisions

**Decided by the owner on 2026-12-27:**

| | Decided | Instead |
|---|---|---|
| 1. The layout | As drawn, clockwise, with Burgberg and Promenade as the fast corners. A drive shows whether Promenade has to be tighter. | Promenade tighter from the start, so that one has to lift |
| 2. Hitting walls | A hard hit makes the lap invalid, on every track. The limit starts at 15 km/h across the wall, and step 2 tries it. | Only on this track. Or no rule and only more room, which leaves small gains at Slip and Fischmarkt. Or damage, which is a project of its own. |
| 3. Going straight on in the roadster | Up to 90 km/h across the wall, on street circuits only | Keep 60, with much more room at Promenade, Burgberg and Zollhaus. Then it is less of a street. |
| 4. The order | All of it is built now, without waiting for the owner's drive. Only step 3 waits, for the opponents' new racecraft. | Step 1 first, and the rest after the second track, as it was planned at first |

**Confirmed by the owner on 2026-12-28,** as built:

| | Decided | Instead |
|---|---|---|
| 5. The town | An old harbour town by day, in the four parts of section 4 | A modern town with glass and concrete. Simpler shapes, but less to recognize. |
| 6. The name | Möwenkai. The other tracks have birds in their names too. A short search on the web found no race track of this name. | Another name. None was searched for yet. |
| 7. Room for pits | Kept free, as on the Rabenkamm | Houses on both sides of the quay, which looks better and rules pits out |
| 8. When players get it | With the next release, as the owner decided later on 2026-12-28, although the opponents miss limits here | After step 3, bare |
| 9. Promenade | 92 m as drawn, though it turned out to be flat out for all three cars | 50 m, on a road of 11 m instead of 13. One then has to lift. Lines and the houses there would be made again. |
| 10. Pushed into a wall | The lap is invalid too, no matter whose fault it was | Only one's own mistakes count. The clock would have to judge who caused it. |
| 11. Best times from before the rule | They stay, also if a wall helped | All best times on every track begin again |
