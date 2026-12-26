# M2: the car model and the lighting

Status: reviewed by four independent reviewers on 2026-12-23, whose findings are merged. The owner made the three decisions in section 8 the same day and had the work begin. Steps 1, 3, L1 to L3, M2 and M3 are done. L4 and M1 are done too, and the kerbs with ribs and the settings in the menu are in. With the detailed model and ribbed kerbs, an RTX 3080 takes 0.64 ms for an image of a lap at 1920x1080 on Medium, and 0.83 ms for the slowest view. On High it is 0.69 and 1.10, and on Low 0.32 and 0.34. The owner saw the car's grey shape on 2026-12-23 and accepted it, and accepted M2 as a whole on 2026-12-24.

## Overview

The car becomes a proper 3D model with a cabin, glass and lamps. The world gets light that behaves like light: stands and trees throw shadows, paint shines and mirrors the sky, and asphalt, grass and metal look different from each other. The style stays clean, without photographs as textures.

1. **Light in one pass.** Materials, sky light and the tone curve are worked out where a surface is drawn, so the renderer keeps its shape and stays fast on weak cards. Only the shadow maps draw the world again.
2. **The model is a file beside the car file.** It is made in Blender, converted by a tool of ours, and read by a reader of ours. The game needs no new library, and a better model can replace the first one without a change to the code.
3. **Measured first, then tried, then built.** Nobody has written down how long the graphics card takes for a frame. That comes first, then a prototype that shows what each part of the light costs.
4. **Two halves in parallel.** After one shared change to the vertices, one agent works on the light with today's car, and another on the model with today's light.

Nothing in the simulation, the recordings or the car and track files changes.

## 1. Where things stand

Read in the code at 6a24a97, counted with a scratch program built by stock Rust, or taken from the log of the owner's last test version.

| | Now |
|---|---|
| Drawing | One pass into the window's 8-bit image, 4x MSAA where the card has it, with two draws for each shadow, then the display. Five pipelines, no uniform buffer, no compute, no HDR. |
| Light | A fixed sun 40° high, plus an even 42% from everywhere, and haze by distance. No highlights, no reflections. |
| Shadows | Only the car and cones throw one: their meshes pressed flat onto the plane below. Trees have dark patches painted on the grass (`picture/trees.rs`). |
| Vertices | 40 bytes: position, normal, RGBA. Alpha is 1 except in the car's shadow shapes. No material, no texture coordinates. |
| Car | About 15,600 triangles with its four wheels, made in code from `CarInfo`, so it follows the car file on F5. Shading is baked into its colours. No glass. Steering, camber, spin and ride height already come from `Snapshot`. `view` has about 2,500 lines without tests. |
| Track | 585 pieces, 1,204,382 vertices (48 MB), 564,356 triangles, drawn in the order of the list. Ground, walls, stands and trees are separate pieces. |
| Frame | 6.94 ms in the median, held by the 144 Hz of the owner's 3440x1440 monitor (RTX 3080). Of that, the graphics card works for less than half a millisecond, see the table below. The window opens after 0.33 s, and the download has about 4 MB. |
| Checks | `gfx_offscreen_test.c` compares single pixels and counts validation errors, synchronisation included. `game/view/lab` draws portraits and an invented road, and nothing compares its pictures. |

Step 1 measured the graphics card on 2026-12-23 with `--measure`, at commit dbe19d0. So the targets in section 3 leave eight to ten times today's cost.

| Median time for an image | Lap | Slowest view, from behind the car | of which world, shadows, display |
|---|---|---|---|
| RTX 2070 (Office One), 1920x1080 | 0.47 ms | 0.57 ms | 0.37, 0.14, 0.06 |
| RTX 2070, 3440x1440 | 0.68 ms | 0.87 ms | 0.62, 0.15, 0.10 |
| RTX 3080, 1920x1080 | 0.24 to 0.28 ms | 0.30 ms | 0.20, 0.07, 0.03 |
| RTX 3080, 3440x1440 | 0.42 ms | | |

With materials, sky, shadow maps and glass (L1 to L3), the RTX 3080 takes 0.34 ms in the median of a lap at 1920x1080. The slowest view takes 0.46 ms, with a ghost right before the camera: 0.35 for the world, 0.09 for the shadow maps, 0.03 for the display. That is a fifth of its target.

Both cards slow down when they have little to do: the RTX 2070 ran at 1,100 to 1,550 of its 2,100 MHz. So these times are somewhat too long.

## 2. In and out

**In:** a car model and the way it gets in; materials for car and track; light from the sky; shadow maps; tone curve; glass; a see-through car for the ghost; three quality levels and a resolution scale; GPU times; reference pictures.

**Out:** photographic textures and liveries, other times of day and weather, reflections of the track in the paint; a simpler car for the distance, which gains nothing with one car and a ghost; working mirrors (one came later on the display, see [MIRROR.md](MIRROR.md)), damage, glow, motion blur, moving hands; temporal antialiasing, which smears at speed.

## 3. Design

### Where the model comes from

We build it ourselves in Blender, by a script. It costs no money, the rights are ours, and it can look clean and rounded, though a professional's work would look better. itch.io's AI answer has to name the model too, as it does the code today. What spoke against the other ways:

- **Bought:** shop licences forbid the file in a repository that others can read. [TurboSquid](https://www.turbosquid.com/help/en/articles/9937422-royalty-free-license) also wants proprietary formats, and [Sketchfab](https://sketchfab.com/licenses) allows no stand-alone file.
- **Free:** the [CC0 models](https://opengameart.org/content/sports-car-lowpoly) that we found have no cabin and look no better than today's.
- **AI generator:** [Meshy](https://www.meshy.ai/terms-of-use) doesn't promise that a model resembles no existing one, and as a rule wheels and cabin aren't separate parts.
- **Artist:** the best quality, for an estimated 1,000 to 2,500 $. The file format would still allow it later.
- **More code in `game/view`:** no tools for rounded edges or baked shade.

The car stays the open two-seater with two hoops, orange with dark stripes: no badge, no recognisable grille or lamps. `assets/cars/README.md` records who made the model, how, and under which licence.

### How it gets in

```
assets/cars/roadster.py    Blender, run without a window    → assets/cars/roadster.glb    (committed, not shipped)
assets/cars/roadster.glb   tools/model/convert.py (stdlib)  → content/cars/roadster.model (committed, shipped)
content/cars/roadster.model   game/model, a new crate       → parts, uploaded like today's shapes
```

- **glTF** is the exchange format, since Blender writes it and the format is open. After a change to the `.glb` or to `roadster.car`, run `tools/model/convert.py` and commit the new `.model` with it. The converter takes triangles, nodes with their transforms, normals, colours and named materials, and refuses anything else. It uses only `+ − × ÷` and roots, so `convert.py --check` in `ci.sh` gives the same bytes after a Python update.
- **Our own format** is little-endian and independent of the C structs: a version, the wheels' places and sizes, the driver's eye, the bonnet camera, the steering wheel's centre and axis, a table of parts, vertices, indices. About 3 MB, some 1 MB in the download.
- **The reader** gets its numbers through `sim/codec`, which is proved never to panic, and uses no plain index of its own. The rest of the crate is proved memory-safe only, so a fuzz test goes with it: a damaged file has to end in a message and not in an abort. Before anything is allocated it refuses files over 20 MB, 300,000 vertices or 1,000,000 indices. It also refuses a missing, unknown or repeated part, an index that is too high, a number that isn't finite or is beyond 10 m, and an unknown material.
- **Name:** `NAME.model` beside `NAME.car`, or else `roadster.model`, so cars of a `--compare` round have the body too. A field in the car file would make older recordings unreadable.
- **Axes:** glTF has x to the left, y up and z forward, so (x, y, z) there is (z, x, y) here, and the winding stays. The first model is a box car with a marked nose, left side and roof, a turned child node and a different wheel at each corner.

| Part | Triangles, at most | Moves |
|---|---|---|
| Body with lamp housings, mirrors, hoops | 45,000 | with the body |
| Cabin: tub, dashboard, seats, pedals | 16,000 | with the body |
| Driver, hidden in the cockpit camera | 5,000 | with the body |
| Steering wheel | 3,500 | round its axis |
| Glass: windscreen, lamp covers | 500 | with the body, see-through |
| Brake lamps | 600 | with the body, bright while braking |
| Tyre, rim and disc, front and rear; the tyre apart | 5,000 a wheel | steer, lean, spin; the right side is mirrored |
| Caliper, front and rear | 400 a wheel | steer and lean; mirrored |

About 84,000 triangles with all four wheels, and at most 92,000. Soft shade in corners is worked out by Blender and stored per vertex.

**It has to fit the simulation.** The converter reads `roadster.car` too and checks, on triangles and not only on corners: wheel places and sizes to 5 mm; the outline against `[body]`, which is what hits walls, to 30 mm; tyres clear of the arches at full lock and full bump; nothing solid within 15 cm of the eye, nor between it and the road; the driver on the left. The game checks only wheel places and sizes, to 20 mm, since the car file may have been tuned.

| Found at the start or on F5 | Shown |
|---|---|
| A model that fits | The model |
| No file, or one for other wheel places or sizes | Today's generated body, which follows the car file. A line in the log; after F5 also a notice. |
| A file that is refused or can't be read | On F5 the last good model, if it fits. Else the generated body. A notice in the game, the reason in the log. |

So the generated body remains as the stand-in, with materials like everything else.

**F5 changes order.** Today the simulation takes the new car first, and a failed upload then ends the game.

| State | What happens | Then |
|---|---|---|
| Idle | F5 | Reading |
| Reading | Car and model are read on their own thread. A second F5 is ignored, as now. | Uploading, or Idle with a notice |
| Uploading | The whole new set goes to the card. If a part fails, what was uploaded is freed, and the old car stays in the picture and in the simulation. | Waiting, or Idle with a notice |
| Waiting | The session has been told. The sets are swapped when it reports the new car. If it refuses, or the drive ends, the set is freed, or handed to the next drive as menus plans. | Idle |

### Light

What gives the most comes first.

1. **Shadow maps:** the car stands on the road, and stands and trees reach across the track.
2. **Materials:** how rough, how metallic, a clear coat on paint, with highlights by the usual GGX formula.
3. **Light and reflections from the sky:** a formula gives the sky's colour in any direction, blurred by roughness, with a dark band for the tree line. The sky itself is drawn by the same formula.
4. **Tone curve:** bright things keep their colour instead of being cut off at white. Exposure is fixed.
5. **Fine grain on asphalt, gravel and grass,** computed from the place in the world, fading with distance so that it doesn't flicker.

- **The curve is applied in the shader,** before MSAA averages. So there is no HDR image, and edges against the bright sky stay smooth. The price: glow and automatic exposure would need another design, and see-through things blend after the curve, which is close enough for a windscreen and a ghost. A faint fixed pattern keeps the sky from showing steps.
- **Two passes.** The world with 4x MSAA is resolved into the window's image, and the display is drawn over it without MSAA. Below 100% resolution the world is resolved into a smaller image instead, and the second pass begins by drawing that over the window as one triangle. Copying isn't possible, since a window's image needn't allow it.
- **Shadow maps** are squares of 16, 80 and 400 m, 16 bits deep, each with a depth range of its own. The smallest lies around the car, and the others mostly ahead of it. `view` moves them in steps that are whole texels at every quality, so edges don't crawl, and blends from one to the next. What throws a shadow is chosen towards the sun and not by what the camera sees. The ground throws none: under a sun at 40°, only slopes above 84% would.
- **The cabin has a small map of its own,** 3.2 m wide, only in the driver's view. The other maps stand still in the world, so their texels ran over the dashboard as the car drove, and on Low, where one is 16 mm wide, it flickered. This one goes with the car, and takes at least 9 samples at every quality.
- **The dark patch below the car** becomes a term in the shader, worked out from the car's box, so it lies on kerbs and crests too.
- **See-through things** come after the opaque ones, in the order that `view` gives, from far to near. A ghost writes its depth first and its colour second, so one doesn't see its inside, and it has no glass. If it is nearer than the player's car, the player's windscreen is drawn before it.
- **Time of day** is one bright afternoon, with the sun where it is now. It is one value, `Light`, given with every frame, so another hour later needs new numbers and no new code.

**Textures:** none from files. Colours and materials sit in the vertices, and grain is computed. That costs no download, and means no lettering, dirt or liveries.

### Settings, and weak cards

| | Low | Medium | High |
|---|---|---|---|
| Shadow maps, and the cabin's | 16 and 400 m, 1024², 1 sample | three, 2048², 9 samples | three, 3072², 16 samples |
| Grain | off | on | on |
| Resolution, if left to the game | 70% | 100% | 100% |
| Memory at 3440x1440, against today | less | 25 MB more | 57 MB more |

**Two settings on the page Display:** quality (automatic, low, medium, high) and resolution (automatic, 50 to 100% in steps of 10). `--quality` and `--scale` count for one run. Automatic is Medium on a dedicated card and Low on one built into the processor. The game never changes the level because frames are slow. High is the player's choice. Tests always name their level.

The backend keeps what is **wanted** apart from what is **in use**, and `TbStats` tells both. The menu shows it if they differ, and only what is wanted is saved.

| State | What happens |
|---|---|
| A change by the menu, or a new window size | The latest wish counts. The backend waits for the frames under way, frees the old images and makes the new ones. If the wait takes too long, nothing is freed, the frame is skipped, and the next one tries again. |
| Not enough memory after a change of setting | What was made is freed, and the setting before comes back, with a notice |
| Not enough memory at the start, for a new size, or for that setting too | One level lower, down to Low, with a notice. After that the game ends with a message. |
| Window without an area | As now. The wish waits for the next frame that is drawn. |
| Card without 4x MSAA, smooth sampling of shadow maps or a clock | One sample; hard shadow edges; times are "unknown" and not 0 |
| Card stops responding | As now, the game ends with a message |

### Frame time

| Median GPU time in the worst reference view | Target |
|---|---|
| RTX 2070 (Office One), 1920x1080, Medium: **the weakest card we have, so this one decides** | 4.5 ms |
| RTX 3080, 1920x1080, Medium | 2.3 ms |
| RTX 3080, 3440x1440, High (the owner's) | 5 ms of 6.9 |
| Built-in graphics, Low | No promise: it starts and draws correctly |

The aim is 60 frames a second on a GTX 1650 or its like, at 1920x1080 and Medium. We have no such card. It reaches a fifth of the RTX 3080's points in a [test of pure graphics load](https://www.notebookcheck.com/GeForce-GTX-1650-Desktop-vs-NVIDIA-GeForce-RTX-3080_9850_10487.247532.0.html). So 2.3 ms would be about 12 of its 16.7. That is a guide for the work and no proof. Until a tester has run `--measure` on such a card, the itch.io page names the RTX 2070 as the weakest one that we tried. The GTX 1650 is still in 2.4% of the PCs of [Steam's survey](https://store.steampowered.com/hwsurvey/videocard/), where half play at 1920x1080.

If a target is missed: draw near things first, then fewer samples per shadow, smaller maps, no grain, no second highlight.

### How it is checked without anyone looking

- **`tools/looks`** draws 22 fixed views of the shipped car on the shipped track at 640x360: the car from five sides, cockpit, braking, steering, a jump, stands, forest, a crest, a ghost before and behind the car, glass against the sky, the stand-in body, Low and High. Each block of 16x16 pixels may differ from the reference by about 2 of 255 on average. Such a block notices a dark lamp, which a limit for the whole picture would let through. It fails if the game showed the stand-in where the model belongs.
- **The references** (a few MB) belong to this machine and its driver, and are replaced by `--accept`, in a commit of its own, at most once per merge into `main`.
- **Pairs** need no reference: braking and not, with and without the ghost, the shadow with its map moved by parts of a step and across a seam.
- **Exact values** in `gfx_offscreen_test.c`, only in the middle of plain surfaces: plates of known materials, the curve at five brightnesses, inside and outside a shadow, each level and scale. `gfx_window_test.c` covers the second pass, resizing and the display's colours.
- **No validation errors,** as now.

## 4. Steps

| | Package | Delivers | Check |
|---|---|---|---|
| 1, done | `backend`, `game/src`, `tools/looks` | GPU times per pass, read back without waiting. `--measure`: a scripted lap, drawn without a window or a clock, so that every PC draws the same images. It ends with those times, and testers can run it too. It has to work on Office One, which has no monitor and is usually locked. References of today, and today's times on both cards. | Planted faults are noticed: a lamp that stays dark, no shadow below one wheel, a car shifted by a pixel, a colour 5 of 255 off |
| 2 | none | Dropped. The prototype was to find the fields of the shared structs and the cost of each part. Step 1 showed so much room that L1 and L2 were built directly, and measured one after the other. | |
| 3, done | `types`, `backend`, `view`, `sim/track` | The shared changes of section 5, with those of the other plans if they are ready | `tools/looks` finds today's pictures unchanged, `simlab hashes` equals `main`'s |
| L1, done | `backend`, `view`, `sim/track` | Materials, sky and curve, with a uniform buffer per frame. Baked shading goes. | Exact values; new references; hashes |
| L2, done | the same | Shadow maps and the dark patch. The flat shadows, their two pipelines and the painted patches under trees go. | Pairs; a stand outside the picture throws its shadow into it; hashes |
| L3, done | `backend`, `view` | Ghost and glass (`Viewer::set_ghost`), and a windscreen for the generated body | Pairs in both orders |
| L4, done | `backend`, `game/src` | Quality, resolution, the second pass, fallback | Each row of the table of states, with failures planted by `gfx_fault_test.c` |
| M1, done | `assets/cars` | Names of parts, places and materials in its README. The grey shape from outside, **which the owner sees**, and only then the details and the cabin. | The converter's checks |
| M2, done | `tools/model`, `game/model` | Converter and reader, tried with the box car | Each marked corner arrives in its place; cut and mutated files never panic |
| M3, done | `view`, `game/src` | Parts in their places, the stand-in, F5 in its new order | Each row of both tables, with an upload that fails halfway; `game/check.sh` with a good, a damaged and a missing file |
| 4 | all | The model in the new light, colours tuned, kerbs' materials | `--measure` on both cards against the targets |
| 5 | all | A review by an agent that hasn't worked on it, which plants bugs; `ci.sh`; `game/check.sh`; `tools/windows/check --window`; Office One; README, ITCH, NEWS; `tools/install-test` | Every planted bug is noticed |

L steps are the light, M steps the model. **In parallel:** M1 can start at once, beside steps 1 to 3. M2 needs step 3. L1 to L4 come one after the other, since they change the same shaders. M3 needs M2 and comes after L3, since both change `view`. It works with the box car until M1 is done.

## 5. Shared changes

| Where | What |
|---|---|
| `types` | `Vertex`: RGBA becomes RGB and `surface`, a number with the material, the same at all corners of a triangle, and how much of the sky is hidden. It stays at 40 bytes. New: `Light`, a part of `Camera`, with the maps' matrices, the car's underside and the camera's place; `Material` and `Finish`. `Draw` gets a flag for each shadow map that it throws a shadow into, one for things that only throw a shadow, and those for a ghost and for glass. Its flag for flat shadows is gone. |
| `backend` | The same in C; the check for finite numbers skips `surface`. A uniform buffer and a second set of descriptors, since push constants have 32 bytes left. `TbStats` gets the GPU times, the kind of card, and quality wanted and in use. `tb_graphics_set` is new, so with menus' `tb_key_name` the verdict assumes 22 functions instead of 20, a number that `game/check.sh` holds. No compute shaders, and no optional features. |
| `sim/track` | Each colour gets a material, and a piece says whether it throws shadows (`Builder::finish_flat` for those that don't). The faces of walls and stands were inside out, and are turned. |
| `game/model` | New crate, with `stock.rs`, a place in `tools/windows/build`, and a rule in `check_packages.py` that lets it use `sim/codec` |
| `ci.sh`, `game/check.sh` | `convert.py --check`. `tools/looks` runs inside `check.sh`'s own invisible desktop, since a second one would wait for the first one's lock. |
| `sim::State`, recording format, car and track files | Nothing |

With the other plans:

- **Kerbs** gives each surface one of the materials: asphalt, painted line, painted kerb, concrete, gravel, grass, leaves, metal. A new one is a line in the table. Kerbs owns shapes, looks owns colours. Raised kerbs throw no shadow, as part of the ground. A valley between two ribs sees 45% less of the sky, and dirt takes 12% of its colour.
- **Time trial** gives `Viewer::set_ghost` the ghost's `Snapshot` and how solid it is, and decides itself when it fades. At 0 it isn't drawn.
- **Menus** has the two settings on its Display page, as entries in `game/settings/src/all/table.rs`. They take effect at once, also while paused, and the display keeps its colours. Its step 1 splits `play.rs` before M3 changes the reload there.
- **Tyres** and **setup** need nothing: wear stays invisible, and camber and ride height show already. The arches clear a tyre over today's bump travel by 6 mm, so a setup that lets a wheel come up further needs a word to us.

## 6. How the owner accepts it

1. **After L2,** a test version with today's car: a lap, looking at the shadows across the track and the car's own on kerbs and crests. Are boards and braking points as easy to see as before?
2. **During M1,** pictures: first the grey shape, then the finished model from outside and from the driver's seat. Is this the car? The owner accepted the shape on 2026-12-23, with its tail as it is, without a spoiler lip.
3. **At the end:** a lap from behind and one from the cockpit, brake lights, F5, and each quality level.

## 7. Risks

| Risk | Response |
|---|---|
| Our own model doesn't look good enough | The owner sees its shape before the details are made, so a wrong one costs little |
| Only an RTX 3080 and an RTX 2070 are at hand | Nothing optional without a fallback. The first testers should include an AMD and an Intel card, as `docs/WINDOWS.md` says already, and one of the GTX 1650's class. |
| Shadows hide kerbs or boards | They keep the sky's light, and the owner's first look asks for it |
| Pictures and models make the repository grow | About 6 MB for each version of the model, so only versions that the owner sees are committed |

## 8. Decisions

Made by the owner on 2026-12-23:

1. **The car model:** we build it ourselves in Blender.
2. **The look in M2** (changed on 2026-12-26 by [TRACK-LOOKS.md](TRACK-LOOKS.md), which allows photographic textures)**:** a clean style without photographic textures, one sunny afternoon, and paint that mirrors the sky but not the passing track. Other hours and reflections of the track can follow later.
3. **The weakest PC:** a GTX 1650 or its like is the aim for 60 frames a second, at 1920x1080 and medium quality. The owner has no such card, so Office One's RTX 2070 is what we measure on. PCs without a graphics card of their own get the low level without a promise.
