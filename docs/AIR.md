# Seeing the air

Status: the lines in the air and the stripes on the road are built, each with a switch of its own. The owner drove with both on 2026-12-29 and keeps both as strong as they are. The sign, the edge of the g-meter, the pedal's mark and the arrows from outside aren't built, and nobody has asked for them.

## Overview

Two settings show the slipstream behind other cars, so that people understand how to drive with it. They are off at first.

1. **Show only what the physics does.** It knows three things about the air: drag, downforce, and the tow behind another car. A picture that shows more would teach something wrong.
2. **The tow is drawn behind each car** where it works and as strong as it is: as thin lines in the air, as stripes on the road, or both.
3. **It depends on the car.** The faster and the more drag, the more a tow is worth.

Ideas that aren't built: a sign that says how much drag the tow takes off, an edge of the g-meter that grows with speed, a mark for the same on the brake pedal's bar, and arrows on the car from outside. The parts below that belong to them say so.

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

**The tow** takes up to 25% off the drag, close behind the other car. At 20 m it is half of that, and beyond 40 m there is none. It works fully up to half a car's width to the side, and is gone at one and a half. Of several cars ahead, only the strongest tow counts. It is less for a car that is faster than the one ahead or drives another way, which the picture doesn't show.

**What isn't in the physics:** wind, downforce that depends on the ride height, and downforce that is lost behind another car. A real GT3 car loses front grip when it follows closely, and ours doesn't ([GT3.md](GT3.md)).

**What the game shows of downforce:** nothing. The outer ring of the g-meter is 1.5 g, so with the GT3 the dot sticks to its edge just where the air begins to matter.

## 2. What one can learn from it

| Lesson | What one sees | What one does |
|---|---|---|
| **The tow is a place** | The stripes on the road, brighter towards the car ahead | Get into them on the straight, stay in, and pull out late |
| **Fast turns hold more than slow ones** | The edge of the g-meter grows, and the dot is far inside | Trust the car in fast turns. Who slows down too much also loses grip. |
| **Brake hard first, then ease off** | The edge and the pedal's mark shrink as the car slows | Full pressure at once, then less and less. ABS hides the mistake, but the mark shows it. |
| **Drag brakes too** | From outside: the arrow behind the car | Little, so it isn't worth more than an arrow |

Whether people learn quicker with it isn't known. That is what the experiment is for.

## 3. What it looks like

### The tow: lines and stripes

- **Lines in the air:** 225 behind each car, 3 mm wide, pale blue, 40 m long. The owner chose them on 2026-12-29 from ten kinds, among them fewer and thicker ones, a layer just above the road, and orange where the tow is strong. How they bend around the body is made up. A slow pulse runs along them.
- **Stripes on the road,** which point at the car ahead. They aren't drawn on grass and gravel. The colour is used by nothing else on the road: the racing line is green, orange and red, and lies on top.
- **Both are as solid as the tow is strong there.** They lie straight along the way that the car moves, also in bends and slides, since the tow does, and go up and down with the road.
- **They fade in from 43 to 144 km/h,** since there is hardly any drag below that. That keeps the start clear. Lines also fade out within 8 m of the camera.
- **Only the five nearest cars ahead of the camera have them,** within 150 m, and never the car that one drives or, in a race of the computer's drivers, the one that is followed.
- **They get paler as the light on the road goes,** from the evening on, or they would glare.
- **None behind see-through cars,** which give no tow, and none on servers.
- **Mirrors don't show them.** In VR nobody has tried them yet: lines that rush past the eyes may be unpleasant.

### The edge of the g-meter (not built)

- **Sideways and downwards, the edge is what the tyres hold** in a turn and under braking at this speed. The dot is what the car does. The blue part of the area comes from the air.
- **Upwards the engine decides,** so the edge means nothing there and is only faint.
- **The rings are 1 g and 2 g** while the setting is on, so that the GT3 fits.
- **It goes by the car's setup, the weather and the tyres' condition.** It doesn't know pools, kerbs, grass, bumps, crests and banked turns. There the dot can pass the edge, or the car can slide before it. So it is a guide and no measurement, and the setting's help says so.
- **A mark on the brake's bar** says where the first wheel would lock on a straight.

### From outside (not built)

- **Two arrows press on the axles, and one pulls at the back,** as long as the forces are strong, with the numbers in kg.
- **A few lines run over and under the car.** Their shape is made up, from the outline of the car's model, and only their brightness is calculated. They keep their place around the car and a slow pulse runs along them. Lines at the true speed would flicker: at 250 km/h they move 1.2 m between two pictures at 60 Hz.
- **Only behind the car, from above and in drives that are watched,** never at the wheel.

### The settings

"Air: lines" and "Air: stripes on the road", under Settings, Display, below "Racing line". Both are off at first.

## 4. How it is built

- **`game/view/src/all/air.rs`** draws both. It has the formula of the tow a second time, since `game/view` doesn't know the physics. A test in `game/content` puts the real GT3 behind another one at 63 places and compares the two, so they can't drift apart.
- **`game/src/game.rs`** switches both off on a server.
- **`tools/looks`** has a picture, `air`, with lines, stripes and the racing line.
- The physics, the backend, recordings and packets haven't changed.

## 5. Decisions

| | Question | Answer of 2026-12-29 |
|---|---|---|
| 1 | Where is the tow? | In the air and on the road, each with a switch |
| 2 | Which lines? | The fine ones |
| 3 | May everybody use it in races on servers? | No, it isn't available there |

## 6. Risks

| Risk | Response |
|---|---|
| Too much on the road, with the racing line on top | Both are switches, and `tools/looks` has a picture with all three |
| People stare at the g-meter in place of the road | It is off at first. If the test shows it, the edge is only for drives that are watched. |
| People expect that following costs grip, as in reality | Not answered yet: the settings' help doesn't say it |
| The edge promises grip that isn't there | It isn't built. See section 3. |
| In the roadster it shows next to nothing | Not answered yet either |

## 7. Out

- **Torn, swirling air behind cars.** It would look like a warning, but here nothing bad happens there. If downforce lost behind another car is ever built ([IDEAS.md](IDEAS.md)), it gets a colour of its own, and this display is the way to check it.
- **A real calculation of the flow** around our models. It would be much work, and its forces wouldn't match the cars' files.
- **Wind and ride height,** which the physics doesn't have.
- **Broadcasts, the browser demo and the player's AI agent,** at first.
