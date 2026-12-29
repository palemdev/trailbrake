# Day and night

Status: a plan of 2026-12-28, which the owner asked for. It rests on a throwaway trial that drew and measured all three tracks by day, in the evening and at night. The owner took the first three decisions in section 8 that day: the whole cycle, a low sun that may stand ahead, and an evening that draws no slower than the afternoon. The other three stand as recommended. **Step 1 is built.** The owner drove with it on 2026-12-29 and likes it. **Step 2 is built.** The owner drove at night on 2026-12-29 and approved it. Section 5 says what both found.

## Overview

One chooses the time of day, and time can pass while one drives: from the afternoon into the evening, through the night, and into the next morning.

1. **It can be done, and looks right on all three tracks.** Eight sets of numbers for light and sky are enough for a whole day. The game blends between them by how high the sun stands.
2. **The night is quicker to draw than the day.** The slowest view takes 1.8 ms instead of 2.4 to 2.6. **The low evening sun is the dear part,** with 2.7 to 2.95 ms, since its shadows are long. Step 1 brought it below what the afternoon takes there.
3. **The night needs lamps.** The cars' headlamps light the road, and the lamps that already stand at the tracks get a light of their own.
4. **Only the picture changes.** Physics, tyres, the computer's drivers, valid laps, best times and recordings know nothing of the hour.
5. **Five steps, each with something to try.** First hours by day, then the night, then time that passes, then servers and viewers, and last what only makes it more beautiful.
6. **As the game comes, nothing changes:** it is 15:00, and time stands still.

## 1. Where things stand

Read in the code at 7ad5776.

| | Now |
|---|---|
| Light | One sunny afternoon with the sun 40° high. All numbers are in `game/view/src/all/light.rs`, and go to the graphics card with every image. |
| Sky | A formula in `backend/shaders/light.glsl`, with clouds that only the sun lights |
| Shadows | Three maps of 16, 80 and 400 m and one for the cabin. Their depth is made for a sun at 40°. |
| Painted in afternoon colours | Only what is far away: hills and forests at the horizon, in `sky.rs` and `sea.rs` |
| Headlamps | They always shine, but light nothing |
| Lamps at the tracks | Street lamps on the Möwenkai, seven floodlights on the Falkenbruchring, two on the Rabenkamm. None of them gives light. |
| Windows | Dark glass |
| Brightness | Fixed. The tone curve is applied as each thing is drawn, so there is no glow, and nothing that adapts to the dark. |
| Air | 20 °C for the tyres, always |

**Earlier decisions that this plan touches:**

- The owner put off the hour after sunset on 2026-12-27 ([GT3-EXTRAS.md](GT3-EXTRAS.md), section 9), and now asked for this plan.
- [TRACK-LOOKS.md](TRACK-LOOKS.md) wants "no deep shadows on the track, no sun in the driver's eyes". A low sun breaks that, and the owner allowed it for the evening (decision 2). Kerbs, boards and braking points still have to stay clear.
- [TRACK-3.md](TRACK-3.md) left out night and lit windows for the Möwenkai.

## 2. What the trial showed

A copy of the game outside the repository, with about 220 more lines. It drew the usual places of `tools/looks`, without an error from the graphics driver: the Falkenbruchring from 12:00 to 23:00, the other two at 7:00, 18:00, 18:42 and 22:30.

### How it looks

| Hour | Sun | |
|---|---|---|
| 7:00 | 20° | Good, long soft shadows |
| 12:00 | 56° | Good |
| 15:00 | 40° | As today |
| 18:00 | 10° | Good, very warm. The sun mirrors in the road ahead. |
| 18:42 | 3.5° | Good, the best-looking hour |
| 19:18 | -2° | Good, and one still sees everything without lamps |
| 22:30 | -25° | Good where there are lamps. Between them one sees what the headlamps light, and outlines against the sky. |

**What was wrong, and has to be solved:**

| Seen | Answer |
|---|---|
| The round gauges in the cockpit are dark at night | They get a light of their own, as in a real car |
| The glow round the low sun ends in a hard edge, seen over the sea | Another formula for it |
| On the Rabenkamm the low sun lights flat ground behind hills, since the ground throws no shadow | Step 1 draws the ground into the largest shadow map and measures it. If that is too slow, the sun fades out earlier there. |
| Street lamps shine by day too | A new material that shines only in the dark, also for floodlights and windows |
| Headlamps shine through cars and fences | Stays. Shadows for them would cost a map for each car. |

### How long an image takes

RTX 3080, 1920x1080, Medium, `--measure`, alone on the card, in ms. Falkenbruchring in two rounds, the others in one.

| Slowest view | Falkenbruchring | Möwenkai | Rabenkamm |
|---|---|---|---|
| `main` today | 2.39 and 2.48 | not measured | not measured |
| 15:00 | 2.38 and 2.60 | 1.84 | 1.90 |
| 18:00 | **2.68 and 2.95** | 1.97 | 2.11 |
| 18:42 | **2.92 and 2.91** | not measured | not measured |
| Night, no lamps | 1.17 | not measured | not measured |
| Night, lamps of the track and one car | 1.31 and 1.30 | not measured | not measured |
| Night, lamps of the track and four cars | 1.80 and 1.83 | 1.39 | 1.63 |

| Falkenbruchring | 15:00 | 18:00 | 18:42 | Night, four cars |
|---|---|---|---|---|
| Usual image of a lap | 0.77 | 0.87 | 1.05 | 0.47 |
| Cockpit | 0.78 | 0.78 | 0.85 | 0.46 |
| Twelve cars close together | 1.66 | 1.73 | 1.80 | 0.92 |

- **The low sun costs shadows.** They take up to 0.99 ms instead of 0.55, since far more trees reach into the maps.
- **The night is quick because it leaves the sun and its shadows out,** by a branch in the shader.
- **All lamps of a track together cost next to nothing:** one map from above holds their light on the ground, and each pixel looks into it once.
- **The limit is 2.3 ms with roadsters** ([M2-LOOKS.md](M2-LOOKS.md)). In these runs today's `main` was 0.1 to 0.2 ms above it already, and nobody has looked into why. The same picture also varied by 0.2 ms between rounds. So this plan compares only within these runs.

### Time that passes, and the shadows

The shadow maps move in whole steps counted from the middle of the world. If the sun turns, those steps shift, the more so the further away the car is, and the shadows' edges shimmer. The trial counted pixels that swing there and back within nine images, out of 921,600, on the worst of four places:

| Speed of time | As today | Steps counted from a point near the car |
|---|---|---|
| As in reality | 117 | 20 |
| 10 times | 2,019 | 407 |
| 60 times | 9,882 | 4,218 |

So the second way is needed. At 60 times some shimmer stays, on about 0.5% of the image, and only an eye on a moving picture can tell whether it disturbs. 30 times wasn't tried.

### Where the low sun dazzles

Share of a lap that leads towards the sun, within 20° to either side:

| | 6:00 | 7:00 | 17:00 | 18:00 | 18:30 |
|---|---|---|---|---|---|
| Falkenbruchring | 3% | 3% | 14% | 14% | 16% |
| Möwenkai | 6% | 8% | 17% | 16% | 16% |
| Rabenkamm | 12% | 11% | 1% | 4% | 6% |

## 3. What the player gets

### Time of day

On the start page, below the track. The picture behind the page shows it at once.

| Choice | Hour | |
|---|---|---|
| Morning | 7:00 | |
| Midday | 12:00 | |
| **Afternoon** | 15:00 | As today, and the usual one |
| Evening | 18:00 | |
| Dusk | 19:15 | Since step 2 |
| Night | 23:00 | Since step 2 |

The game's day is always the same one, in August: the sun rises at about 5:00 and sets at about 19:00. It is quite dark from about 21:15 to 2:45. There are no seasons and no real places' times.

### Time passes

| Choice | A race of 10 minutes from 18:00 ends at | A whole day takes |
|---|---|---|
| **Stands still,** the usual one | 18:00 | |
| As in reality | 18:10 | 24 h |
| 10 times as fast | 19:40 | 2 h 24 min |
| 30 times as fast | 23:00 | 48 min |
| 60 times as fast | 4:00 | 24 min |

At 30 times the usual short race goes from evening light into the night, which is what this is for.

- **The clock stands** in a pause, and in an exercise, so that all attempts look the same.
- **It never goes back** when one puts the car back on the track. A new drive or race begins at the chosen hour.
- **In a race** it starts when the lights go out.
- **Replays** are drawn at the hour that is chosen on the start page. Recordings stay as they are.

### At night

- **All cars switch their lamps on by themselves** when it gets dark. There is no key for it, and no flashing.
- **How many cars light the road** depends on the quality: only one's own on Low, two on Medium, four on High. The lamps of all others are seen, but light nothing.
- **Tail lamps glow weakly,** and brake lamps clearly brighter, so that one still sees who brakes.
- **The computer's drivers drive as by day.** They don't see, they know the track. So the same strength feels harder at night.
- **Best times count the same** at each hour, since the car does.

### On servers

The server says which hour it is, for all, as a line each in `server.txt`:

| Line | | If it is missing |
|---|---|---|
| `time = 18:00` | Any hour | 15:00 |
| `time_passes = 30` | 0 to 60, where 0 is standing still | 0 |

In practice it is always the hour of `time`. In the race the clock runs from the start, worked out from the race's own ticks. So everybody sees the same, also who joins late and who broadcasts, and nothing has to be sent again and again.

### Out

- **Rain, clouds that gather, fog, seasons**
- **Colder air and road at night.** It would change grip, and with it best times, practised lines, recordings and the limits of all races. If it ever comes, it is a plan of its own.
- **Shadows from lamps,** and a switch for them in the car
- **Glare that blinds,** and eyes that adapt to the dark. The set of numbers for each height of the sun holds the brightness already, so nothing has to adapt.
- **Hours in the browser demo.** It keeps its afternoon.

## 4. How it is built

| Part | Where |
|---|---|
| The clock, the sun's path and the table of light | `game/day`, a new small crate without a window: from start, speed and ticks to the hour, and from the hour to the numbers. Unit tests hold it. |
| Numbers for the graphics card | `Light` in `types` and `TbLight` in the backend got the land far away and the clouds in step 1. Stars, lamps and the lamps' map come with step 2, since nothing would use or test them before. The block for the shaders had room, and grew to 1,280 bytes with the rain. |
| Shaders | `light.glsl` and `mesh.frag`: a branch without the sun, headlamps, the lamps' map, stars, the new glow. `backend/web` translates the same shaders for the browser, so each step keeps it running. |
| Shadows | `shadows.rs`: a depth that follows the sun's height, steps from a point near the car, no maps without a sun |
| The sun near the horizon | Its light fades out between 6° and 1.5°, as if forests stood in front of it. So no shadow gets endlessly long. |
| The sun ahead | Its glow in the sky and its mirror image in the road get an upper limit, so that kerbs, boards and braking points stay clear against it |
| Lamps of the track | `game/scenery` works out one map of 2048x2048 from `[lamps]` and `[masts]` as the track loads, 4 MB. The backend gets a fourth kind of image for it. A vertex has no room left for light of its own. |
| Things that shine in the dark | One new material, for lanterns, floodlights, windows and gauges |
| Settings | Two more in `game/settings`, and `Game::apply` hands them on |
| Servers | Two values in the settings of `net/host` and in `Board`, about 3 bytes |

**What stays as it is:** `sim/`, `RULES`, `JUDGE`, `PHYSICS`, the lines, all recordings. So no long races and no new lap checks are needed.

### Room in the game's own crate

`tools/check_packages.py` allows 10,000 lines in `game/src`. Step 1 needed all of them and moved `Middle`, the part of the window for the display, into `game/view`. Since race weekends moved the options into `game/starting`, there are about 500 free, which should do for step 2.

### Other work that it meets

| Work | Where they meet |
|---|---|
| Practice goals | `game/src`, and exercises, where the clock stands |
| Race weekends | A weekend could have its race in the evening or at night. For now all its parts begin at the chosen hour. Both plans change the phases and `server.txt`, so whoever comes second merges. |
| Placing the display (a plan) | Nothing. The hour isn't on the display while one drives. |

## 5. Steps

Each lands alone, on a branch of its own. Steps 1 to 3 are the cycle for whoever drives alone.

| Step | Work | Done when |
|---|---|---|
| **1. Hours by day,** first test version | `game/day`, all changes to `types`, the land far away, clouds and glow by the hour, shadows for a low sun, "Time of day" with Morning to Evening | At 15:00 `tools/looks` finds no picture changed. At 18:00 and 18:42 the slowest view takes no longer than at 15:00 in the same runs. The owner has driven in the evening, and finds kerbs, boards and braking points against the sun too. |
| **2. Dusk and night,** second test version | Headlamps, tail lamps, the lamps' map, things that shine in the dark, lit gauges, stars | The owner has driven a lap at night on each track, alone and in a race, in the cockpit too, and finds the way everywhere |
| **3. Time that passes,** third test version | The clock, "Time passes", steady shadows | A race from 18:00 at 30 times goes into the night without a jump in light or shadows. The owner says whether 60 times is steady enough, or 30 is the most. |
| **4. Servers and viewers** | `server.txt`, `Board`, the server's table, broadcasts, `SERVER.md` | On the made-up net somebody who joins late has the same hour as all others, to the second. Then an evening with friends. |
| **5. More beautiful** | Halos round lamps, lit windows in the town and the pits, the moon | The owner likes it, and the night stays within the limit |

- **Step 4 changes the packets,** so game and servers have to be released together, best with another change that does the same. An older server refuses a file with the new lines, as with `rules`.
- **Steps 1 to 3 can be released without it.** On a server it is 15:00 until then.
- **All five are wanted,** but none leaves anything half done. After step 1 there are four hours by day, and dusk and night aren't on the list until they work.

### What step 1 found

RTX 3080, 1920x1080, Medium, `--measure`, alone on the card, in ms. Where there are two numbers, they are of two rounds:

| Slowest view | Falkenbruchring | Rabenkamm | Möwenkai |
|---|---|---|---|
| `main` of 864f42fb, 15:00 | 2.33 and 2.36 | 1.87 | 1.82 |
| 15:00 | 2.37 and 2.36 | 1.93 | 1.84 and 1.84 |
| 7:00 | 2.22 | not measured | 1.96 |
| 18:00 | **2.22** | **1.76** | 1.90 and 1.89 |

`main` was measured in an earlier run, before the bumps in the asphalt. Single views have outliers of 0.1 to 0.3 ms now and then, which don't come back in the next round: one at 18:00 on the Falkenbruchring was 2.58. The usual image of a lap takes as long at 18:00 as at 15:00 on the Falkenbruchring and the Rabenkamm, within 0.02 ms, and 0.03 ms longer on the Möwenkai.

**An exception for the Möwenkai:** its slowest view is 0.03 to 0.05 ms slower at 18:00 than at 15:00, as long shadows of houses take their time. The owner accepted that on 2026-12-29. Leaving houses further than 25 m away out of the smallest map saved 0.01 ms, so that isn't in. 18:42, which one can't choose yet, took 1.96 there. Step 3 has to look at it.

- **The low sun was dear because of the trees round the car.** Up to 47 of them threw a shadow into the map of 16 m, each over all of it. With a mere limit to the nearest ones, shadows were missing beside the car, and would have jumped while driving.
- **So trees are only in the larger maps while the sun is lower than 25°,** and near the car the shader looks into both. Their shadows are a little softer there. Behind the two nearest trees of each strip of 8 m, the flat shapes for afar throw the shadow.
- **What throws no shadow into the picture is left out of the maps** at every hour. That also saves a little in the afternoon.
- **At a low sun the edges of shadows in the larger maps take 4 samples instead of 9.**
- **The lowest quality keeps its trees in the smallest map.** It has no middle one.
- **The ground throws shadows** into the two larger maps below 25°, so hills hide the sun on the Rabenkamm, near the car too.
- **A map ends towards the sun as well as at its sides,** and there the next larger one takes over. Before, shadows of trees were missing 100 to 200 m ahead when one drove towards the sun.
- **Ground that is nowhere steeper than the sun's rays stays out of the maps.** It can't hide the sun. That saved 0.05 ms, and no picture changed.
- **Wide pieces of ground needed a change in `map.vert`.** It moved corners below a map up to its edge. That tilted level ground towards the sun, which then shaded a road in full sunlight.
- **The glow round a low sun has a formula of its own,** without the edge over the sea.
- **No limit for the sun's mirror image was needed.** Kerbs, lines and boards stay clear against the sun in the pictures of all three tracks.
- **On a server it is 15:00 for all** until step 4, whatever somebody has chosen.

### What step 2 found

RTX 3080, 1920x1080, Medium, `--measure`, alone on the card, in ms. The two numbers by day are of two rounds each, in turns with `main` of d4edad01. That has the faster drawing order, so these times are lower than those of step 1:

| Slowest view | Falkenbruchring | Rabenkamm | Möwenkai |
|---|---|---|---|
| By day, `main` | 1.90 and 1.90 at 15:00 | 1.78 and 1.91 at 15:00 | 1.77 and 1.77 at 18:00 |
| By day | 1.96 and 1.90 | 2.25 and 1.73 | 1.77 and 1.78 |
| Dusk, 19:15 | 2.23 | 1.50 | 0.95 |
| Night, 23:00 | 1.25 | 1.54 | 0.92 |

The usual image of a lap takes as long as on `main` by day, 0.62 ms on the Falkenbruchring, and 0.42 at night. The Rabenkamm's rounds by day were disturbed, for `main` too: its usual image went from 0.70 to 0.91 ms. The 2.23 at dusk looks like such an outlier: the next slowest view took 1.43 there, and an earlier run gave 1.54.

- **The first headlamps were too short, and cars ahead shone like lamps themselves.** Now each car has a wide low beam and a narrow one for far ahead, which reach 240 m, and nothing gets more than about a third of daylight from all of them together.
- **The floodlights were first far too bright,** more than daylight. The owner saw it: colours looked bright and mirrored. They have a fifth of that now, colours in the light of lamps are paler, and a test in `game/scenery` holds the limit.
- **The way between the lamps** shows by the outlines against the sky, which is a little brighter than in reality, and by white lines and kerbs, which throw more of the headlamps' light back.
- **At dusk** one sees the whole track without lamps, and they are on already.
- **A car behind lights the road ahead of the player,** but never the inside of the car that one sits in. Without that rule, its light came through the seats onto the dashboard.
- **The last of the cars that light the road dims** as the next one comes nearer, over 10 m, so that no light goes out at once.
- **The gauges of the roadster** shine at night. The GT3 and the touring car have a display, which shone already.
- **Nothing changes by day.** At 15:00 and 18:00 `tools/looks` finds every picture as it was, but for the glass of the floodlights, which no longer mirrors the sky.
- **The code for lamps cost 0.03 ms by day too,** although it was skipped. So the shader of the world is made twice: by day without that code, and once with it. Each view of an image takes the second if any lamp or star shines there.
- **The browser demo stays in its afternoon,** without the lamps' map.

## 6. Checks

| Check | The mistake that it finds | Takes |
|---|---|---|
| Unit tests in `game/day` | An hour that jumps at midnight or runs in a pause, a sun that rises in the west, light that jumps between two sets of numbers, 15:00 that isn't today's afternoon | Under 1 s, a guess |
| Unit tests in `game/view`, beside those of the shadows today | A tall thing whose shadow is cut off at a low sun, steps that shift as the sun turns | Under 1 s, a guess |
| Three more places in `tools/looks`: low sun (`evening`), night with cars ahead and behind (`night`), night in the town (`moewenkai_night`) | A shader or a material that is wrong only at another hour. The browser's shaders are checked as today. | About 1 s, a guess |
| `test_lamps` in the backend, and unit tests in `game/scenery` | Headlamps that light what is behind them or the inside of the own car, a lamps' map that lies the wrong way round or beside its lamps | Under 1 s |
| Tests in `net/wire` and `net/host`, in what is there | Someone who joins late with another hour, a line in `server.txt` that is ignored | Under 1 s, a guess |
| `--measure` at 15:00, 18:00, 18:42 and at night, by hand before each merge | An evening slower than the afternoon, or a night over the limit | About 10 s for each hour |

Each gets its mistake planted once. Together they stay far below the 10 s that need the owner's word.

## 7. Risks, and what is not measured

| Risk | Response |
|---|---|
| The low sun stays slower than the afternoon, which decision 3 rules out | Step 1 begins with this, before anything is built on it. It tries two things: leaving out what throws no shadow into the picture, and drawing the largest map only every second image, since the sun hardly moves. If both are too little, shadows end earlier at a low sun. If that isn't enough either, the owner decides again. |
| One can't find the way at night | The lamps' strength is one number. Boards and posts could reflect the headlamps more strongly. |
| Faint rings in the darkest light, as in the trial of 2026-12-27 | Fine noise in the last step of the shader |
| The night looks different on each monitor | The owner tries it on theirs, and testers on others. A setting for brightness only if they need it. |
| Night in VR feels too dark, or its lamps too harsh | Nobody has tried. Step 2 asks a tester with a headset. |

**Not measured:** the RTX 2070, a Mac, VR, 3440x1440, the GT3 and the touring car at another hour, the limits of High, halos and windows, and how long the lamps' map takes as a track loads. The trial had no real motion either: its nine images for the shimmer came from a car that stood still.

The trial's pictures are in `~/.cache/trailbrake/day-night`, `day.png` and `night.png`.

## 8. Decisions

The owner decided on 2026-12-28:

| | Decided | Instead |
|---|---|---|
| 1 | **The whole cycle with a real night,** in the five steps above | Only until dusk, with less work. Time could then pass only until about 19:30. |
| 2 | **The low sun may stand ahead,** softer than in reality, for whoever chooses the evening or lets time pass until then. The afternoon stays as clear as it is. | The sun's path is turned for each track so that it hardly ever stands ahead |
| 3 | **The evening may not draw slower than the afternoon.** So step 1 has to save 0.3 to 0.5 ms at the slowest view. If it can't, the owner decides again with its numbers. | Up to 3 ms in the evening on the RTX 3080 |

These stand as recommended unless the owner says otherwise. None of them holds up step 1.

| | Recommended | Instead | Needed for |
|---|---|---|---|
| 4 | **The server decides the hour for all.** At night one sees less, so it is only fair if all have it. | Everybody chooses for themselves. It needs no change to the packets. | Step 4 |
| 5 | **As the game comes, it is 15:00 and time stands still** | A livelier start, for instance the evening with 10 times | Step 1 for the hour, step 3 for the time |
| 6 | **Temperature and grip don't change with the hour** | They do, as a plan of its own after this one | Nothing in this plan |
