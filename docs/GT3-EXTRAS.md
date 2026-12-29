# Three extras for the GT3 car: display, headlamps, liveries

Status: steps 1 to 4 are built on the branch `gt3-extras`, and wait for the owner's test. Step 5, liveries online, is built on the branch `liveries-online`. The text below is the plan of 2026-12-27, put right where it was built differently. Claude Fable 5.2, GPT-6.2 Sol, GPT-6.2 Astra and Gemini 4 Neon reviewed it, and their findings are worked in. Section 9 has the decisions.

## Overview

The owner wants a display in the cabin that works, headlamps that light the road, and several liveries, also for the opponents.

1. **The display** gets real values: gear, speed, engine speed with shift lights, lap time and difference, tyres and aids. It is drawn as small glowing shapes in the car, with no change to the engine. In the trial it was easy to read, and its cost was too small to measure.
2. **Headlamps can't light the road today, since the game has one time of day, a sunny afternoon.** With the brightness of real lamps, a trial changed one pixel of the picture by the smallest possible step. What one can see by day is that the lamps shine, and that costs next to nothing. Light on the road needs another time of day, which isn't built for now ([IDEAS.md](IDEAS.md)).
3. **Liveries** come from cutting the car's paint into eight zones once, and giving each zone one of three colours. So one model gives any number of liveries. In the trial, twelve different cars took as long as twelve alike, as long as the models had no more triangles than before.
4. **All three need something new in the cars' models,** so these are changed once and not three times.
5. **The touring car gets everything with the GT3 car.** The roadster gets liveries and lamps, but not the display, since it has round instruments.

Physics, recordings, kept laps and what the opponents have learnt stay as they are. Only liveries for players online change the protocol: one byte when somebody joins, and one for each car in the server's list of players.

## 1. Where things stand

Read in the code at 6c9d0c0, and measured on the RTX 3080. That was the state of `night-next` on this day. It isn't in `main` yet, and has 57 commits more. It split the game's code and rebuilt the models of the GT3 and the touring car. **So the branch `gt3-extras` begins from `night-next` at 14b0fc8,** and doesn't wait for `main`.

| | Now |
|---|---|
| Display in the cabin | Painted on by `display()` in `assets/cars/modelling/gt3_cabin.py`: ten lamps, a bar and empty fields. The touring car calls the same function. The roadster has three round instruments without needles. |
| Headlamps | Lenses and a line of light, as part of the body, with the material `lamp`. They never shine. |
| Light | One afternoon: `game/view/src/all/light.rs` has its numbers, `SUN` in `game/view/src/all.rs` stands 40° high. The shader knows the sun and the sky, and no other source of light. |
| Paint | `game/view` finds it by its colour, makes it white and gives it a colour for each car. The stripes are always black. |
| Colours of the others | Twelve, by the car's number, in `game/telling/src/all/paint.rs`. Painter, standings and captions each ask for them. The player is orange, and so are the ghost and a kept lap. |
| Start page | The picture behind it is that of the player's camera. That is the cockpit unless they changed it, so one doesn't see one's own car there. |

**What the simulation has for a display:** gear, engine speed and limiter, speed, the best moment to shift for each gear, ABS and traction control with whether they act, and for each tyre temperature, wear and load. From the laps: the present, last and best time, sectors, and the difference to the ghost. In a race: place, lap and gaps.

**What it lacks:** fuel, temperatures of water, oil and brakes, and tyre pressure. The display doesn't show them, not even as an empty field. Fuel comes with longer races ([IDEAS.md](IDEAS.md)), and can get a field then.

**The graphics card is at its limit already.** The slowest view, "beside the forest" with twelve cars, takes 2.25 to 2.30 ms of the 2.3 ms that [M2-LOOKS.md](M2-LOOKS.md) sets. That is with roadsters. With twelve GT3 or touring cars it takes 2.43 to 2.45 ms today, before any of this.

## 2. The trials

All in a copy outside the repository, with the game's own `--looks` and `--measure`. Section 8 says what they don't show.

| Trial | Result |
|---|---|
| Display of about 100 small shapes in the GT3's cabin, with lap times made up | At 1920x1080 the box is about 300 pixels wide. All text can be read, also at 1280x720 and at a scale of 70% on Low. |
| The same, time in the cockpit | 0.78 to 0.79 ms with and without |
| Light of the own headlamps on the road, by day, as strong as real ones (about 24,000 cd against a sun of 80,000 lx) | One pixel of 921,600 differs, by 1 of 255 |
| The lamps' light in the shader, but switched off | No measurable time: 2.44 against 2.43 to 2.44 ms at the slowest view |
| Light of one car's lamps | 0.14 ms more at the slowest view, 0.04 ms in the cockpit |
| Light of four cars' lamps | 0.6 ms more at the slowest view |
| Lamps that shine by day, without light on the road | Lenses and line turn white. Clear from near, small in the mirror. Only the material `lamp` changed, so the models are as large as before. |
| The hour after sunset, by other numbers for sky and sun | Looks right at once, and the lamps' light on the road is easy to see. Cockpit 0.55 to 0.59 ms instead of 0.75, and 0.58 to 0.63 with the own lamps. The slowest view 1.61 instead of 2.25, and 1.74 with the own lamps. |
| Deep night | Possible, but almost black beyond the lamps: nothing else at the track gives light |
| Paint of the GT3 car in eight zones, cut by its own Blender script | Six clearly different patterns from one model. 1,428 triangles and 57 kB more. |
| Twelve GT3 cars with mixed patterns | 0.01 to 0.02 ms more at the slowest view |
| The same cuts on the touring car, with 10% fewer triangles for its panels to begin with | 44,928 triangles instead of 44,876. It fits, and twelve take the same 2.44 to 2.46 ms as before. From near, one faint streak behind the front arch is new. |
| The same cuts on the roadster | 1,484 triangles more. Twelve take 2.31 ms instead of 2.26 to 2.28, so just over the limit. |

**More zones cost nothing, more triangles do.** So each car's body keeps the number that it has today, and its panels are thinned by what the cuts add.

**After sunset it is only faster if the shader skips the sun.** With the sun's strength at zero, but all its sums still done, the slowest view took 2.24 ms. One branch brought the 1.61. The shadow maps were still drawn in all of these. Nobody needs them then, so 0.5 ms more can go.

## 3. One change to the models for all three

**The format of `.model` becomes version 3** (`game/model`, `tools/model`). New in it:

| | For |
|---|---|
| Paint in zones 0 to 7, as materials 8 to 15. Zone 0 is today's paint, material 8. | Liveries |
| The display's centre, its two axes and its half width and height, or none | Display |

**The shining lamps need no change of the format.** `tools/model/convert.py` turns the material `lamp` into a white `Glow`, which the format has already.

- **Zones go by their number, no longer by their colour.** Else two zones of the same colour would become one. The mirrors and the roadster's dashboard belong to the roof's zone, or the roadster, which has no roof, would have an empty one. The stripe on the driver's helmet is zone 0.
- **The zones:** rest, stripes, the middle between them, a low band, nose, tail, a slanted band before the rear wheel, and the roof. `modelling/paint.py` cuts them along planes for all three cars, each with its own numbers. Before, the GT3 car and the roadster had code of their own for the stripes.
- **In the Blender scripts,** `display()` loses its painted fields and lamps. Two empty nodes, in its middle and at its upper right corner, give its place and size, since the reader takes no size from a node itself. The glass is 188 x 100 mm. The touring car moves its whole cabin, so these nodes have to move along. Else its display would float ahead of the dashboard.
- **A display is optional, all else isn't.** Today the reader demands each node that it knows. It gets a second list for those that may be missing, either both or none. `convert.py` refuses an empty zone, a display with axes that aren't at right angles, and one without a size.
- **The game reads only version 3,** as it reads only version 2 today. Models come with the game. With an older one the car gets the made-up body and a line that says why, as now. That body has only the main colour.
- **Both programs named `fit.py`** know the skin by the names `paint` and `stripe`. They have to learn the zones, or they measure the wrong shape, as in the trial.
- **Each body has about as many triangles after the cuts as before:** 44,142 instead of 43,974 for the GT3 car, 44,776 instead of 44,876 for the touring car, and 37,428 instead of 37,642 for the roadster. The GT3 car's panels don't get thinner than that without losing their shape. The limit of 45,000 stays.
- **The roadster's script stopped with a fault,** also without any cuts: its check for holes found 60 rays, and 51 are allowed. The gaps were as old as the car, and showed only when the racing cars' check moved its rays off round numbers. Behind the rear wheel one saw the diffuser from above, and beside the dashboard its pad from below. Step 1 closed both, which leaves 39 rays, and the check is as it was.
- **Each car's cuts are fitted to its own stripes.** With the GT3 car's planes, the middle between the stripes was nearly empty on the touring car.
- **The owner sees pictures of the cuts before the models are committed,** since each new set of models adds about 7 MB to the repository's history, compressed. Only the cuts are final then. Colours and patterns are in the code, and can change at any time.

Blender takes 3 to 4 minutes for one car on the busy PC. No window opens.

## 4. The display

### What the player sees

| Place | On a drive alone | In a race |
|---|---|---|
| Top | Ten lamps, from both ends to the middle. All are blue when the next gear does better, and in the highest gear at the limiter. | The same |
| Below | Bar of the engine's speed | The same |
| Middle | Gear, large. Speed below it, in km/h or mph as set. | The same |
| Left | Lap time, difference to the ghost or the best lap, last lap | Place, lap of how many, gap to the car ahead |
| Right | Temperature of the four tyres, each beside a strip in its colour from the screen, and lamps for ABS and TC: off, waiting, acting | The same |

- **It is there in the cockpit camera,** for whichever car one sits in: one's own, one that is watched in a race, or a kept lap. From outside, and in other cars, it is dark.
- **It shows the values of that car and its driver.** So whether ABS and TC are on comes from what that car is driven with, and not from the settings of whoever watches. The lamps on the screen get this wrong today while one watches somebody, and are put right too. What the lamps remember is forgotten when the picture changes to another car.
- **What isn't known yet is a dash,** as on the screen: the last lap before the first one is done, the gap of the leader, or a difference where there is no lap to compare with. A lap that doesn't count is as pale as on the screen. Without a car in the picture the display is dark.
- **It stays on in a pause,** and when the display on the screen is hidden.
- **It needs no key.** It has the units and values of the display on the screen, since the same code works them out.
- **A switch "Gauges in the cockpit"** at the end of Settings, Display, On the screen: "On the screen too" or "Only in the car". The second one hides the two panels at the bottom, tyres and gauges. Map, laps, flags and radar stay. The panels are hidden only while the display is really drawn, and not in a roadster, in a car with a made-up body or with another camera.
- **No blinking.** All lamps blue is clear enough, and nothing flickers in the corner of the eye.

### How it is built

1. **`game/canvas`** gives its letters as flat shapes, from the same strokes in `face.rs` that it paints for the screen, and a bar and a disc. Each has a number. The strokes are rounded to whole pixels, so the shapes are made from a very large letter, and the slanted ones are cut at their ends as on the screen.
2. **`game/hud`** gets `dash.rs`: `Hud::dash` lists signs, each with the number of a shape, its place on the display in mm, its size and its colour. It uses what the display on the screen uses: `revs.rs`, `lamps.rs`, the tyres' colours, laps and race.
3. **`game/view`** gets `Viewer::set_dash`, and draws the signs as `Material::Glow` in the plane of the display. Signs of one shape follow each other, so the card draws them at once.
4. **`game/src/painter.rs`** loads the shapes once at the start, into `Common` and not with each car, and hands the signs from one to the other. `hud` and `view` may not use each other, so both have a small `Sign` of their own.

Nothing in `types`, `backend` or the shaders changes.

**Why not an image on the display?** The text of the pages could be drawn as an image onto the display. That needs a second pass on the graphics card or a new pipeline, changes `types` and with it every proof, and gets blurred at an angle. The small shapes are sharp at every size.

## 5. The headlamps

- **The lamps shine, always and in every car,** as racing cars do by day. One sees it on the cars behind in the mirror, on the start page and from cameras beside the track.
- There is no key and no setting, since it would change nothing else.
- It is a part of step 1, with no extra shape to draw.

**They don't light the road, and there is no other time of day for now,** as the owner decided on 2026-12-27. By day one wouldn't see that light, as section 2 shows. [IDEAS.md](IDEAS.md) has what the hour after sunset would need, and section 2 what the trials found.

## 6. The liveries

### What the player sees

- **"Livery" on the start page, between "Car" and "Track".** Left and right go through 13 liveries, each named by its main colour: orange, blue, red, white and so on.
- **While "Car" or "Livery" is selected, the picture shows the car from in front, beside the page.** Elsewhere on the page one sees the cockpit. It is a camera of the start page (`BEFORE_THE_CAR` in `game.rs`) and no setting: it ends as soon as something else is selected, another page opens or the drive begins. While a car is loading, or if it can't be loaded, the one before stays in the picture, as now.
- **Every car of a field is different.** Each livery has a main colour of its own, a second and a third one, and a pattern. The dots on the map, the captions and the standings have the main colour. The large dot of the car in the picture stays white.
- **It is one choice for all three cars.** The same number means the same colours, and each car has its own zones.
- **Six patterns** share the 13 liveries: stripes along the middle, nose and tail, the low parts, a wide band over the middle and the roof, the back, and a slanted band with thin stripes. The table `SCHEMES` in `paint.rs` has them.
- **None recalls a real team or sponsor.** That rules out known pairs too, such as light blue with orange, black with gold, or white with stripes in two blues and red.

### Who gets which

One table says it, with an entry for each car's number. `game/telling/src/all/paint.rs` works it out, and `game.rs` keeps it and hands it to everything that shows a colour: cars, ghost, kept lap, map, captions and standings. It changes only when the players or the choice change, and never with the camera.

1. The player has the one that they chose. Without a choice it is orange with black stripes, as today.
2. Every other car has the one of its number, as today.
3. The opponent who would have the player's gets orange.

So 13 liveries are enough for 12 cars, and no two are alike. In a race that one only watches there is no player, so rule 2 is enough.

### Online

**The server gives every car its livery, also the computer's, and keeps the list.** The games only show it. If each game worked it out by itself, cars would change colour in the middle of a race whenever somebody joins or leaves.

- **Whoever joins sends their wish.** They get it if nobody has it, or else the first free one. A wish counts from the next join.
- **The list of players carries the livery of each car.** That is at most 12 bytes. The packets that go out many times a second don't grow.
- **A livery that doesn't exist becomes the first one on reading,** in a wish and in the list, so nothing reads a table beyond its end. It is only a colour, and no reason to refuse anybody.
- **The own choice stays as it is** in the settings, whatever the server gave. A new setup doesn't change the wish.

| Moment | Livery |
|---|---|
| The computer's cars take their seats as the race starts | Each gets the first free one, and keeps it until it leaves |
| Somebody joins and takes the last computer's place | Theirs is given anew. No other car changes. |
| Somebody is accepted, watches, or is away | They hold theirs, so nobody else gets it |
| Somebody loses the connection and comes back while the server keeps their place: 60 s in a race, 5 s in practice | The same as before |
| They come back later, or the server was started again | Given anew, by their wish |
| A broadcast's viewer | Has no car and no wish, and sees the list |
| Before the first list has arrived | By number, as offline |
| The computer's cars, until the first list of a race has arrived | By number too. That is a few hundredths of a second as the grid appears, or longer if packets get lost. |
| A place is taken again at once | The new car can have the old livery until the next list arrives. Name and setup have the same delay today. |

- **Only equal versions play together,** so there is no old format to care for. Two builds without a version both call themselves "development". Whoever tests this step uses `tools/install-test` on both sides, which gives them one.
- **The owner's server has to get the new version with the game.** That needs their go-ahead, as always.

### Old files

| | |
|---|---|
| Settings | A new line `livery = orange`. If it is missing, it is orange. An older game keeps the line and ignores it. |
| Recordings and kept laps | They don't hold a livery, and won't. A kept lap and the ghost show in the player's present one. |
| Race recordings | Only the tool `simlab/race` plays them, without a picture. Nothing changes. |

### How it is built

`game/menu` tells the start page which row is selected. `view` gets the eight zones as eight white shapes in place of one, and `Look` gets a colour for each zone in place of one. The names are in `game/settings`, beside those of the cars, the colours and patterns in `telling`. How many there are is a number in `net/wire`, and tests see that all three agree.

**Why not images on the paint?** They would allow numbers and drawings. But the paint has no coordinates for an image, each livery would need one for each car, and the shader a new branch. Start numbers on the doors could come later from the display's letters.

## 7. Steps

| Step | Touches | Done when | Size |
|---|---|---|---|
| 1. Models of version 3, and everything that the others build on | `assets/cars`, `tools/model`, `game/model`, `game/content`, `game/view`, `painter.rs` | All cars look as before, but for shining lamps and a dark display. The owner has seen pictures of the cuts. | Medium to large |
| 2. The display's text and layout | `game/canvas`, `game/hud` | Tests on plain data pass, and a picture of all letters looks right. Nothing shows in the game yet. | Small |
| 3. The display in the car, and the switch | `game/view`, `game/settings`, `game/src` | It works in both cars, alone, in a race, for a kept lap and when watching | Small |
| 4. Liveries for player and opponents | `game/telling`, `game/menu`, `game/settings`, `game/src` | Twelve cars differ, and the choice outlasts the game | Medium |
| **Test version for the owner** | `tools/install-test` | They have driven with it: is the display easy to read, which liveries stay? | |
| 5. Liveries online | `net/wire`, `net/host`, `net/guest`, `server/crowd`, `game/session`, `game/telling` | Two games and a viewer on one server see the same, also after somebody left and came back | Small to medium |

**What step 1 fixes for the others,** so that they needn't change the same lines:

| Package | |
|---|---|
| `game/model` | The zones by number, and the display's place or none |
| `game/view` | `Part::Livery(zone)`; a colour for each zone in `Look`, for the own car, the others, the ghost and a kept lap |
| `painter.rs`, `game.rs` | One place that hands on the liveries, filled with what is there today |

`Sign`, `Viewer::set_dash` and `Viewer::has_display` come with step 3, since the same agent does both.

- **Side by side:** steps 1 and 2 can start at once. After both, steps 3 and 4 can run beside each other. Each adds a line to the table of settings, and whoever merges second puts the two together. Step 5 needs step 4.
- **Step 1 begins with the GT3 car alone.** Once its zones, its display and its lamps are right in the game, the other two follow, and all three are committed once.
- **Steps 1 to 4 come together on a branch `gt3-extras`,** each tested and merged there by itself. It goes to `main` once, after the owner's test. So the display is never dark in `main`, and `tools/looks --accept` runs once, for about 3 MB of pictures. Step 5 follows by itself.
- **While step 1 is under way, nobody else may change the cars' models.** Their files can't be merged.

## 8. Limits, tests and risks

### Limits

| | Limit |
|---|---|
| Graphics card, slowest view, steps 1 to 4 together | No car takes more than 0.02 ms longer than before. At most 2.3 ms with roadsters, and 2.5 with GT3 or touring cars, as [M2-LOOKS.md](M2-LOOKS.md) says now. |
| The same on Office One's RTX 2070 | 5.5 ms, as [M2-LOOKS.md](M2-LOOKS.md) says since 2026-12-27. Not measured with these steps. |
| Triangles of a car's body | As many as before, see section 3 |
| A model's file | About 2.6 MB, now 2.3 to 2.5. The game refuses only more than 20. |
| Memory of the proofs | The verdict of `game` was 3.7 to 4.0 GB at the split. It is measured after steps 1, 3 and 4, and that of the network's packages after step 5. I expect 200 to 300 more lines in `game/src`, which has 7,813 of at most 10,000. If the verdict takes more than 4.4 GB, the new code goes into a package below. After step 4 the verdict took 3,985 MB. |

**A time counts only if today's roadster took its usual 2.25 to 2.30 ms in the same run,** and as the middle one of at least three rounds. On a busy card the same GT3 field took 2.8 instead of 2.44.

### Tests

| Mistake | Found by | New time |
|---|---|---|
| A sign outside the display or over another, at the longest texts, in both units | New unit test in `hud` | under 0.1 s |
| The display says something else than the one on the screen | The same code works both out. One test compares gear, speed and times. | under 0.1 s |
| The shift lamps come on out of order, or too late | Unit test beside that of the bar | under 0.1 s |
| Somebody who watches sees their own ABS and TC, or those of the car before | Unit test in `hud`: two cars with different aids, one after the other | under 0.1 s |
| Signs aren't drawn, are beside the display, or the gauges are hidden without one | Unit test in `game/view`: how many draws, and where, for each camera and without a display | under 0.1 s |
| A letter is missing or looks wrong | New pictures `display` in `tools/looks`, one for each car that has it, close to the display, with times and gaps set. In the usual pictures the letters are so small that the comparison might miss one. | about 0.1 s |
| A zone is missing or has the wrong colour | `convert.py` refuses an empty one. New pictures `liveries` show all six patterns from near, for the GT3 and the touring car. | about 0.1 s |
| Two cars look alike, for any choice of the player | The test in `paint.rs`, for all 13 choices and without a player | none |
| Ghost, kept lap, map or captions have another colour than the car, or paint changes with the camera | Unit test of the table in `telling`. The game says at its end which livery the watched lap had, and `laps.sh` looks at it. | under 0.1 s |
| The models don't fit any more | `convert.py --check` and `test_convert.py`, extended by two zones of the same colour and a display that is moved and turned | none |
| A damaged file brings the reader down | The tests of `game/model`, extended | none |
| Meshes are left behind after another car | `models.sh` and `laps.sh` count 21 meshes for the roadster today, and get the new number | none |
| The choice isn't kept | `cars.sh` chooses a livery, and looks at the settings after the next start, which it has already | about 0.2 s |
| The list of players has a wrong livery, or a full one doesn't fit any more | Tests in `net/wire` that are there, extended: the longest list, and values beyond their limits | none |
| The server gives one livery twice, changes one in a race, or takes it away after a break | Tests in `net/host` that are there, extended: a late player takes the last computer's place, a lost connection comes back in time and too late, the server starts anew, most packets get lost. New is one for two players with the same wish. | under 0.1 s |

Together about 1 s, which is an estimate. Each test sees its mistake planted once.

**Existing scripts:** `cars.sh` and `race.sh` go up from "Drive" to "Car", which is one step more now. `tracks.sh` clicks on "Drive" and `settings.sh` on "Settings" at fixed places, which move down by a row. The other scripts with arrow keys are looked through. The new switch is the last one on its page, so no step in `settings.sh` changes.

By hand before the merge: `--measure` with all three cars, on a quiet card, against the version before.

### Risks

- **The display is small on a small window.** In 1280x720 the small numbers are about 7 pixels high. So "On the screen too" stays the default.
- **Patterns that look odd on the real car.** The six from the trial were the first try.
- **Fewer triangles can show in the shading.** The touring car had patches of light behind its rear arches once, from thinning. In the trial they didn't come back.
- **If the cuts look bad on a car,** it gets fewer zones, or keeps today's two, paint and stripes. The format stays the same.
- **Ghosts have eight more shapes,** which one sees through. The pictures `ghost` and `ghost_near` would show seams, but only with the roadster. The GT3 car's is looked at by hand once.

### Measured, and not measured

**Measured or tried:** all of section 2, on one RTX 3080. Load was high, and another program used the graphics card at times. I compared only versions that ran in turn, and repeated the most important ones on a quiet card.

**Not measured:** the RTX 2070 and the M1 Pro; the memory of the proofs after the changes; letters from `face.rs` as shapes, since the trial had simple ones of its own; the hour after sunset without shadow maps, with GT3 cars and on the Rabenkamm; and how it feels to drive with any of it.

## 9. Decisions

The owner's, of 2026-12-27.

1. **The gauges on the screen stay, and a switch hides them** while one sits in a car with a working display.
2. **No hour after sunset and no light on the road for now.** The lamps shine by day. Until then they were steps 6 and 7 of this plan.
3. **Liveries online: yes,** as step 5.
4. **A field of GT3 or touring cars may take 2.5 ms** at the slowest view on the RTX 3080, and one of roadsters 2.3, as before.
