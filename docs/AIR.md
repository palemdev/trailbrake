# Seeing the air

Status: a plan of 2026-12-29, for an experiment that the owner asked for. The same day they decided that it stays off servers, and that they like the lines in the air, perhaps together with the stripes on the road. A prototype on the branch `air-view` draws several kinds of lines, for choosing one. They chose the fine lines. The settings "Air: lines" and "Air: stripes on the road" switch them on, each by itself, and a test version has both.

## Overview

A setting that shows what the air does to the cars, so that people understand how to drive with it. It is off at first.

1. **Show only what the physics does.** It knows three things about the air: drag, downforce, and the tow behind another car. A picture that shows more would teach something wrong.
2. **The tow is drawn behind each car** where it works and as strong as it is, as thin lines in the air, and perhaps as stripes on the road too. A small sign says how much drag it takes off just now.
3. **The g-meter gets an edge that grows with speed:** what the tyres hold right now, and how much of that comes from the air. The brake pedal's bar gets a mark for the same.
4. **From outside,** arrows and lines on the car show it to whoever watches a drive again.
5. **It depends on the car.** The GT3 gains 55% more grip in turns at top speed, the roadster 5%. So in the roadster only the tow has something to teach.
6. **One test version decides.** The first step has points 2 and 3. If they don't help, the experiment ends there.

It works when driving alone, against the computer, and in drives that are watched, but never on a server. Physics, lap times, recordings, network and opponents stay as they are.

The mock-ups are in `~/.cache/trailbrake/air`, painted over real pictures of the game, with the scripts that made them and that calculated the numbers below.

## 1. What the air does here

Calculated from the cars' files with the formulas of `sim/chassis` and `sim/sim`, for a level, dry road and warm tyres.

| | Roadster | Touring car | GT3 |
|---|---|---|---|
| Downforce at 250 km/h, by the car's weight | 7% | 34% | 69% |
| Held in a turn at 80 km/h | 0.97 g | 1.28 g | 1.39 g |
| Held in a turn at 200 km/h | 0.99 g | 1.46 g | 1.78 g |
| Held in a turn at 250 km/h | 1.01 g | 1.59 g | 2.03 g |
| Brake pedal at which the first wheel locks, at 250 and at 80 km/h | 77%, 74% | 69%, 54% | 74%, 53% |
| Slowed by drag alone at 200 km/h | 0.12 g | 0.14 g | 0.16 g |
| Engine power that a full tow saves at 200 km/h | 17 kW | 25 kW | 30 kW |

**The tow** takes up to 25% off the drag, close behind the other car. At 20 m it is half of that, and beyond 40 m there is none. It works fully up to half a car's width to the side, and is gone at one and a half. Of several cars ahead, only the strongest tow counts.

**What isn't in the physics:** wind, downforce that depends on the ride height, and downforce that is lost behind another car. A real GT3 car loses front grip when it follows closely, and ours doesn't ([GT3.md](GT3.md)).

**What the game shows of it today:** nothing. The race page has half a sentence about the tow. The outer ring of the g-meter is 1.5 g, so with the GT3 the dot sticks to its edge just where the air begins to matter.

## 2. What one can learn from it

| Lesson | What one sees | What one does |
|---|---|---|
| **The tow is a place** | The stripes on the road, brighter towards the car ahead | Get into them on the straight, stay in, and pull out late |
| **Fast turns hold more than slow ones** | The edge of the g-meter grows, and the dot is far inside | Trust the car in fast turns. Who slows down too much also loses grip. |
| **Brake hard first, then ease off** | The edge and the pedal's mark shrink as the car slows | Full pressure at once, then less and less. ABS hides the mistake, but the mark shows it. |
| **Drag brakes too** | From outside: the arrow behind the car | Little, so it isn't worth more than an arrow |

Whether people learn quicker with it isn't known. That is what the experiment is for.

## 3. What it looks like

### The tow, in the air

The prototype draws these kinds with the game's own renderer. The setting has the fine ones. `TRAILBRAKE_AIR_LOOKS="fine threads,stripes"` with `--looks` draws pictures of any, by the names in brackets:

| Kind | What it is |
|---|---|
| **Threads** (`threads`) | 91 hairlines of 6 mm behind each car |
| **Fine** (`fine`) | 225 of 3 mm, so more a veil than lines |
| **Carpet** (`carpet`) | One layer of 29, 14 cm above the road. The car ahead stays free. |
| **Outline** (`edges`) | 23, only around the place where the tow is at least half as strong as in its middle |
| **Coloured** (`threads,colour`) | Orange where the tow is strong, and pale blue where it is weak |
| **Streaks** (`streaks`) | 300 short pieces that move backwards |
| **Ribbons** (`ribbons`), **frames** (`tunnel`), **smoke** (`smoke`) | 11 wide lines, arches every 3 m, and puffs |
| **Around the car** (`flow,own`) | 66 lines over and beside the body, for looking from outside |

Pictures and films of them, with the scripts that made them, are in `~/.cache/trailbrake/air/lines`.

- **How strong they are** goes by the formula of the tow, copied into `game/view/src/all/air.rs` for now. How they bend around the body is made up.
- **They fade in with the speed,** from 43 to 144 km/h, and fade out within 8 m of a camera in the car.
- **They lie before the car ahead,** so few and thin ones are better at the wheel. The carpet and the outline hide least.

### The tow, on the road

- **Pale blue stripes behind each car ahead,** 40 m long, pointing where it drives. Each is as solid as the tow is strong there. The colour is used by nothing else on the road: the racing line is green, orange and red.
- **They hide neither the car ahead nor the road's edge,** as lines in the air can. In VR, lines that rush past the eyes may be unpleasant, and nobody has tried it.
- **They lie straight behind the car, also in bends,** since the tow does. Where they leave the asphalt, they aren't drawn.
- **Only when it matters:** they fade in between 80 and 120 km/h, since there is hardly any drag below that. That keeps the start and slow corners clear. Only the nearest four cars ahead have them.
- **Nothing where there is no tow:** behind see-through cars and in qualifying.
- **The sign "TOW −11% drag"** with a bar is above the speed, and only there while one has a tow.

### The edge of the g-meter

- **Sideways and downwards, the edge is what the tyres hold** in a turn and under braking at this speed. The dot is what the car does. The blue part of the area comes from the air.
- **Upwards the engine decides,** so the edge means nothing there and is only faint.
- **The rings are 1 g and 2 g** while the setting is on, so that the GT3 fits.
- **It goes by the car's setup, the weather and the tyres' condition.** It doesn't know pools, kerbs, grass, bumps, crests and banked turns. There the dot can pass the edge, or the car can slide before it. So it is a guide and no measurement, and the setting's help says so.
- **A mark on the brake's bar** says where the first wheel would lock on a straight.

### From outside

- **Two arrows press on the axles, and one pulls at the back,** as long as the forces are strong, with the numbers in kg.
- **A few lines run over and under the car.** Their shape is made up, from the outline of the car's model, and only their brightness is calculated. They keep their place around the car and a slow pulse runs along them. Lines at the true speed would flicker: at 250 km/h they move 1.2 m between two pictures at 60 Hz.
- **Only behind the car, from above and in drives that are watched,** never at the wheel.

### The setting

"Show the air", under Settings, Display, below "Racing line":

| | Shows |
|---|---|
| **Off** | Nothing, as the game comes |
| **Tow** | The chosen lines, perhaps the stripes, and the sign |
| **All of it** | Also the edge, the pedal's mark, and arrows and lines from outside |

**For our own work** it also shows the tow of the car that one watches. So one sees whether an opponent uses it.

## 4. How it is built

| Where | Change |
|---|---|
| `sim/sim/src/all/crash.rs` | The strength of the tow by distance and side becomes a public function, which `tow` calls. So picture and physics can't disagree. The formula stays the same to the last bit, which `simlab hashes` has to show. |
| `game/air`, new | From the cars' snapshots to the stripes, the sign's number, the edge, the mark and the arrows. It knows no window. The edge comes from `driver::Limits`, which already has grip, brakes, drag and downforce for each speed. |
| `game/session/src/all/others.rs` | Each other car says whether it gives a tow, and none does on a server, so nothing is drawn there. |
| `tools/check_packages.py` | What `game/air` may use: `sim/sim`, `sim/driver`, `sim/track`, `sim/car_file` and `types` |
| `game/view/src/all/air.rs`, new | Draws the stripes as the racing line's dashes are drawn, at most 500 pieces, and later the arrows and lines. The backend stays as it is. |
| `game/hud` | The edge in `gauges.rs`, the mark on the pedal, and the sign, which goes along if the player moves the speed |
| `game/settings`, `game/content`, `game/src` | The setting, reading the car's limits, and joining it all |

`types`, the backend, recordings and packets don't change.

**Touches the work of others:** `rain-help` is changing `sim/sim/src/all.rs` and `info.rs` just now, and `onboarding` is changing `game/hud`. Neither changes the same places, but whoever merges second takes in the other. The opponents' own estimate of the tow, in `sim/racecraft`, stays as it is.

**Checks,** each with the mistake that it finds:

| Mistake | Found by |
|---|---|
| The stripes lie somewhere else than the tow, or show one where there is none | A unit test of `game/air`: at some hundred places behind a car, the sign's number is what `sim::Together` gave the car as its share of drag. Also with two cars ahead and with see-through cars. |
| It shows on a server | The same package: as a guest, the list of what to draw is empty |
| The edge is wrong | The same package: the computer's driver at the limit drives the GT3 through a fast and a slow turn, and the dot comes close to the edge and hardly beyond it. How close is measured first. |
| It shows while it is off | The pictures of `tools/looks` don't change |
| It can't be seen, or covers the racing line | One more picture there, with both on and two cars ahead |
| It costs too much | Measured once with `--measure`, with twelve cars. No new check stays. |

I expect them to take under 5 s together.

## 5. Steps

One agent, on the branch `air-view`. The times are an agent's and rough, mostly for builds and checks. Waiting for the graphics card and for the owner comes on top.

| Step | Work | Done when | About |
|---|---|---|---|
| 0. **Prototype** | Kinds of lines to choose from, without a setting, tests or proofs | The owner has chosen | Drawn |
| 1. **Tow and edge** | `game/air`, the chosen lines, perhaps the stripes, the sign, the edge, the mark, the setting | It runs as "Trailbrake Test Air" | 1 h |
| 2. **The owner drives** | A race in the GT3 on the Falkenbruchring, for the tow on its long straight. Then alone, for the edge, in fast and slow turns. | They say what stays, what changes, and whether to go on | Their time |
| 3. From outside | Arrows and lines, for all three cars | A second test version, with a lap to watch | 45 min |
| 4. Merge | Review, `NEWS.md`, then `tools/merge` | In `main`, after the owner's yes | 30 min |

If step 2 says no, the branch goes and nothing is left behind.

**Better still:** somebody who is new to the GT3 drives ten laps with it and ten without. One person proves nothing, but shows whether they look at the road or at the g-meter.

## 6. Decisions

| | Question | Answer |
|---|---|---|
| 1 | What comes first? | **Lines in the air,** decided on 2026-12-29. The edge of the g-meter is still open. |
| 2 | Where is the tow? | **In the air, and perhaps on the road too.** The lines are the **fine** ones, chosen on 2026-12-29. The stripes are a switch of their own. Open: whether they stay, after the test drive. |
| 3 | May everybody use it in races on servers? | **No.** Decided on 2026-12-29: it isn't available on servers. |

## 7. Risks

| Risk | Response |
|---|---|
| Too much on the road, with the racing line on top | Step 1 has a picture with both. If it is too much, the stripes get thinner where the line is. |
| People stare at the g-meter in place of the road | It is off at first. If the test shows it, the edge is only for drives that are watched. |
| People expect that following costs grip, as in reality | The help says that here the tow only helps |
| The edge promises grip that isn't there | See section 3. If the dot and the edge don't agree well enough in step 1, it doesn't go into the test version. |
| In the roadster it shows next to nothing | The help says that it is mostly for the GT3 and the touring car |

## 8. Out

- **Torn, swirling air behind cars.** It would look like a warning, but here nothing bad happens there. If downforce lost behind another car is ever built ([IDEAS.md](IDEAS.md)), it gets a colour of its own, and this display is the way to check it.
- **A real calculation of the flow** around our models. It would be much work, and its forces wouldn't match the cars' files.
- **Wind and ride height,** which the physics doesn't have.
- **Broadcasts, the browser demo and the player's AI agent,** at first.
