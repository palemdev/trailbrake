# A richer picture

Status: a plan of 2026-12-28, reviewed by one independent reviewer, whose findings are worked in. A trial outside the repository tried its main ideas. The owner agreed to all of it on 2026-12-28, as recommended in section 9. Of step 1, the tone curve, the shade at the foot of walls and houses and the lighter closed cabins are built. The owner drove with them and approved them on 2026-12-29. The room beside the forest is found too: see section 6.

## Overview

[TRACK-LOOKS.md](TRACK-LOOKS.md) gave the world real surfaces and trees. What is missing now is less a better renderer than three other things: contrast, traces of what the cars do, and detail on what one sees most.

1. **Contrast and colour first.** Another tone curve lifts every picture on every track, and takes no time on the graphics card.
2. **The world answers to the driving:** smoke from locked and spinning tyres, dust and gravel, rubber marks. Today nothing does.
3. **The cars get detail:** start numbers, lettering of made-up brands, carbon and cloth, glowing brake discs, a GT3 cabin that isn't black, dials with needles.
4. **The ground and the houses get material:** meadows on the Rabenkamm, plaster, tiles, brick and cobbles on the Möwenkai, and blades of grass at the verge if a second try convinces.
5. **Life beside the track:** vans, trucks, tents, cones, tools, flags that wave, and marshals with a body instead of a flat picture.
6. **The look stays B, "believable",** and the renderer keeps its shape. Glow and mirrored surroundings are a step of their own, which I recommend only together with the night.

Every step ends in a test version, so the owner can stop or change direction after any of them.

## 1. Where things stand

Seen in 65 pictures of today's game (864f42f) at 1920x1080: all three tracks and all three cars.

| | Now | How it looks |
|---|---|---|
| Light | One soft afternoon, with a gentle tone curve | Flat and a little milky. Walls, houses and cars float a little where they meet the ground. |
| Driving | Leaves no trace. No smoke, dust, marks or sparks. | A locked wheel looks like a rolling one |
| Cars from outside | Good shapes, eight zones of colour | Like toys: no numbers, no lettering, plain tyres. The paint mirrors only the sky. |
| Cars from inside | A display that works | The GT3 cabin is almost black. The roadster's dials have no needles. The door mirrors are blank. |
| Verges and hills | One scan of mown grass | A flat green carpet. The Rabenkamm's hills are the barest place in the game. |
| Houses on the Möwenkai | Good shapes in one colour each | Smooth as paper: neither plaster, tiles nor brick |
| Beside the track | Walls, fences, boards, stands, pits, marshal posts | Tidy, but nobody works there: no vehicles, tents, cones or flags. People are flat pictures that stand still, and the start's lights stay dark. |

**The room that is left:**

| | Now | Limit | Left |
|---|---|---|---|
| RTX 3080, 1920x1080, Medium, slowest view, roadsters | 2.36 and 2.37 ms in two rounds | 2.3 ms | **Nothing** |
| The same with GT3 or touring cars | 2.43 to 2.45 ms (2026-12-27) | 2.5 ms | Hardly anything |
| Every other view, roadsters | 1.8 ms at most | 2.3 ms | 0.5 ms |
| At the wheel: a lap, and the cockpit | 0.76 and 0.77 ms | 2.3 ms | 1.5 ms |
| RTX 2070, slowest view, touring cars | 5.03 ms (2026-12-27) | 5.5 ms | 0.5 ms |
| Images on the graphics card | 31 MB | 60 MB | 29 MB |
| Download | 26 to 28 MB | 50 MB, and about 280 MB since 2026-12-30 with [PHOTO-TRACKS.md](PHOTO-TRACKS.md) | 22 MB |

**The slowest view is "beside the forest":** a camera beside the track with a long lens, twelve cars, and 750 trees behind them. One sees it only when watching a race, never at the wheel. Until 2026-12-29 it was a little over its limit. Section 6 says how that ended.

## 2. What the trial showed

A copy of the game got six changes. All times are the graphics card's, in ms, on the RTX 3080 at 1920x1080 on Medium, with roadsters on the Falkenbruchring.

| | Today | Tone curve | More range (HDR) | HDR and glow | HDR and corner shade | HDR and grass |
|---|---|---|---|---|---|---|
| A lap | 0.76 | 0.76 | 0.89 | 0.91 | 1.20 | 0.95 |
| Cockpit | 0.77 | 0.77 | 0.90 | 0.91 | 1.25 | 0.93 |
| Twelve cars from ahead | 1.64 | 1.64 | 1.76 | 1.75 | 2.14 | 1.77 |
| Beside the forest | 2.37 | 2.35 | 2.42 | 2.44 | 2.99 | 2.61 |

HDR means that the picture is first kept with more range than a screen can show, and only then turned into its colours. The trial's grass, shade and smoke were built on top of it, so compare them with that column. Today, HDR and corner shade were measured in two rounds, which differ by 0.02 ms at most, and by 0.17 for corner shade beside the forest. The others were measured in one.

**Smoke behind the rear wheels,** as additional ms. The last column is the spray that the rain plan's thread measured in its own trial, with fewer, larger and thinner pieces, in a grey and wet world:

| | One car, 48 pieces | Twelve cars, 576 pieces | Spray of twelve cars, 384 pieces |
|---|---|---|---|
| A lap, one car alone | 0.05 | 0.04 | 0.01 |
| Cockpit | 0.01 | 0.00 | 0.00 |
| Twelve cars from ahead | 0.04 | 0.15 | 0.10 |
| Two cars from behind, long lens | 0.08 | 1.15 | 0.29 |
| Beside the forest, long lens | 0.12 | **1.51** | 0.36 |

Twelve cars were measured in two rounds, the other two columns in one.

- **The tone curve is free,** and the largest gain for its cost. Colours get 10% stronger, and dark and bright move apart. Kerbs, boards and braking points stay clear in the pictures. Nobody has driven with it.
- **Smoke looks convincing at the first try,** with today's way of drawing glass. From one's own car it costs next to nothing. The price is a long lens behind many cars, where all pieces lie one behind the other. Fewer and thinner ones bring it down to about a quarter.
- **Blades of grass aren't good enough yet.** From close by, the trial's blades look worse than today's flat verge. They cost 0.07 ms over a lap and 0.2 ms beside the forest, and the processor 0.1 to 0.2 ms more for its list.
- **Corner shade worked out for each image isn't worth its price.** It takes 0.3 to 0.65 ms, and one hardly sees it by day. For things that stand still it can be worked out once, as the shade below trees is already.
- **More range is cheap,** and glow on top of it almost free. But by day hardly anything is bright enough to glow. It pays off with lamps at night.

**The trial's faults:** corner shade was neither made at half size nor smoothed, so a careful one would be quicker. The blades of grass are too thin, dark and spiky, and don't lean with a slope. The smoke stands still behind the wheels, whatever the car does, so nobody has seen it move.

The pictures are in `~/.cache/trailbrake/richer-looks`. The code is in `~/.local/share/trailbrake-graphics`. It can go once this plan is settled.

## 3. In and out

**In:** steps 1 to 5 of section 6, for all three tracks and cars. Step 6 only with the owner's word.

**Out:**

- **Anything that changes lap times,** recordings or the opponents. The picture shows nothing that a wheel should feel but doesn't. So there are painted repairs in the asphalt, but no ruts or holes. Real bumps have a plan of their own.
- **Dents, scratches and lost parts.** They belong to a plan for damage.
- **Temporal antialiasing and motion blur.** They smear at speed, and in VR they can make people ill.
- **Door mirrors that work.** Each needs the track drawn once more. The mirror at the top of the screen does the job.
- **Rain and other hours.** Both have plans of their own, see section 5.
- **Bought models, and models by an AI generator.** The licences of bought ones don't allow a public repository, and the rights to generated ones are less clear.

## 4. The assets, and where they come from

**Rule as before:** our own scripts for shapes, CC0 scans for materials, a README that names each source, made-up brands only, and no recognisable make of vehicle.

I looked through Poly Haven's catalogue on 2026-12-28: 878 materials and 522 models, all under CC0 according to the site. It has plenty of materials and small props, and hardly anything of motor sport. So vehicles, tents and marshals have to be our own. Before one is used, its own page is read once more.

| Asset | How many | Source | Memory or triangles | Step |
|---|---|---|---|---|
| Start numbers, lettering on cars and tyres | 10 digits, about 6 brands | The display's letters, as small flat shapes. No images. | About 20 to 100 for each letter | 3 |
| Carbon and cloth | 2 patterns | A formula in the shader. No images. | None | 3 |
| Plaster, roof tiles, brick, cobbles, meadow | 5 surfaces of 1024² | CC0 scans (153 of plaster, 124 of brick, 40 of cobbles, 31 of roofs, 22 of grass to choose from) | 2.8 MB each, 14 MB | 4 |
| Rocks, hedges, hay bales, wooden fences for the Rabenkamm | About 6 | CC0 rocks, thinned out; the rest our own | 100 to 1,000 | 4 |
| Skins of props and people | 1 sheet of 2048² | CC0 textures and our own | 5.6 MB | 5 |
| Vehicles: van, truck with trailer, estate car, ambulance, recovery truck, tractor | 6 | Our own scripts | About 3,000 near, 300 far | 5 |
| Tents, awnings, tyre racks, cones, barriers, flags, camera towers | About 10 | Our own scripts | 50 to 1,000 | 5 |
| Tool chest, tool cart, jerrycan, fire extinguisher, generator, barrels, crates, benches, planters | About 10 | CC0 models, thinned out. As they come, some models there have up to 80,000 triangles. | At most 1,500 | 5 |
| Marshals, mechanics, photographers | 3, in a few poses | Our own, starting from the driver who already sits in the cars | About 1,500 near, today's flat picture far | 5 |

- **Together 20 MB of images,** so 51 of 60 MB on the card. The lamps' map of the plan for day and night takes 4 MB more, and rain wants up to 4 MB for its pools. So hardly 2 MB stay free after all three plans.
- **The download grows to about 42 MB** of 50, by how well today's surfaces and sheets pack.
- **The browser demo** stops building above 7.5 MB and has 6.7 now. It gets steps 1 to 3, which add no images. Of step 4 it shows the plain colours of today. Step 5 needs a new rule there: today the game drops all trees and people if a sheet is missing.

## 5. How it is built

**Together with other plans**

| Plan | Where they meet | Proposal |
|---|---|---|
| Day and night, step 1 being built | It changes `types`, the same shaders and the shadows | The tone curve, the shade at the foot of things and the cabin are built beside it, since they touch other places. The room beside the forest waits until it is in `main`, since it makes the trees' shadows cheaper there itself. |
| Rain, a plan | Spray is the same as smoke: flat pieces, drawn like glass | One package for both, `game/effects`. Whichever is built first makes it. Both plans say so. |
| Rain, and this plan | New materials in `types`, and each change there proves every crate again | One change for both, with step 2 |
| Bumps in the road | Repaired patches in the asphalt | They lie where the road is bumpy, once it is |

**Effects**

- **They count in the physics' ticks,** from slip, speed and surface of each wheel over the last seconds. The server sends the slip of the other cars already, so nothing changes in its packets.
- **A leap in a recording clears them.** Smoke is back after a second. Marks from before the leap are missing, and I'd leave that so.
- **Smoke is equally thick for everybody,** on every quality and on servers, as the rain plan has it for spray. Otherwise whoever sets "Low" would see more. So there is no setting for it.
- **The area that smoke covers on the screen is limited.** Beyond it, the pieces furthest away get fewer and larger. That bounds the time in long lenses and right behind a car.
- **A piece of smoke fades where it nears the road,** by its height, so it shows no hard edge there. Against a wall or a car it still can.
- **Marks are strips on the road,** 4,000 at most, together about 2 km of a single tyre's track. A race start of twelve cars takes about half of that. The oldest go first.
- **The mirror shows smoke too.** Today it leaves out everything that one sees through but other cars, so it needs the same list.

**Cars**

- **Numbers and lettering are flat shapes** just above the paint, as the digits on the display are above its glass. So the paint needs no image, which GT3-EXTRAS ruled out for good reasons, and each car can have its own number. They are drawn only from near.
- **The bodies have no triangles to spare:** 44,876 of 45,000 on the touring car. What lies on them counts as parts of its own.
- **Glowing discs** have to be cut out of the wheels in the cars' scripts, since disc and rim are one shape today. The physics have no temperature of the brakes, so the glow is worked out from pedal and speed, only for the picture.
- **Carbon and cloth** need a direction on each corner of the model, so the model file gets a new version.

**Tracks**

- **Houses need a second way to lay an image.** Today's surfaces follow the compass. That is right for asphalt and grass, but bricks would stretch on a wall that stands at an angle, and tiles wouldn't follow the roof. So each corner says where on its wall it is, for which the vertex has room.
- **Shade at the foot of things** is worked out as the track loads: a dark strip that fades out over 0.85 m, along walls and houses. Stands and pits get none: their feet are hidden behind walls.
- **Grass** stands in squares of about 25 m that are left out as a whole, and only close to the camera, so never far off in a long lens.
- **On Low** there is no grass, and props have their far shapes.

**`game/src` has 2 lines left** of its 10,000. The branch `practice-goals` frees about 400, but other plans want them too. So the table of places for `tools/looks` moves into a package below first, which makes room for the new places.

## 6. Steps

| | Delivers | Gain | Size |
|---|---|---|---|
| **1. Light and colour** | Tone curve, shade at the foot of walls and houses, a brighter GT3 cabin. **And room** beside the forest. | High | Small, but the room is uncertain |
| **2. Traces of driving** | Smoke, dust, gravel and bits of grass, rubber marks | **Highest** | Medium |
| **3. Cars** | Numbers, lettering on cars and tyres, carbon and cloth, glowing discs, needles in the roadster's dials, details in all three cabins | High | Large |
| **4. Ground and houses** | Meadow, rocks and hedges on the Rabenkamm, repaired patches in the asphalt; plaster, tiles, brick and cobbles on the Möwenkai; grass, if it convinces | High | Large |
| **5. Life beside the track** | Vehicles, tents, props, flags in the wind, marshals and mechanics with a body, start lights that count down | Medium | Large, in many small parts |
| **6. Glow and mirrored surroundings,** only with the owner's word | More range, glow round lamps and the sun, houses and trees mirrored in the paint | Low by day, high at night | Medium |

**What each step may take beside the forest,** where nothing is left:

| After step | Roadsters, limit 2.3 ms | GT3 and touring cars, limit 2.5 ms | |
|---|---|---|---|
| Today | 2.37 | 2.45 | |
| 1 | 2.1 | 2.2 | Found, and a little more: 1.91 for roadsters, 2.02 for touring cars |
| 2 and 3 | 2.1 | 2.2 | While nobody smokes. Smoke is decision 4. |
| 4 | 2.2 | 2.3 | |
| 5 | 2.3 | 2.4 | |

These are budgets, not measurements. If step 1 finds less, grass goes first, then props in long lenses. Step 6 would add 0.1 ms, for which there is no room there by day.

- **Measured for step 1** on the RTX 3080, against `main` in turn: 0.77 ms over a lap as before, and at most 0.04 ms more beside the forest.
- **The room beside the forest is found,** on 2026-12-29, without coarser trees. Of 66 pictures, 63 are the same to the last bit, and the others differ in at most 38 values by 1 of 255. The game drew the furthest car first, the ground before the trees that hide it, and its pieces in no order, so the graphics card shaded much that something nearer then covered. Now the nearest cars come first, then walls and houses, the trees, and the ground at last. Backends draw solid things and leaves in the scene's order for that. Beside the forest on the RTX 3080, at 15:00: 2.31 to 1.91 ms for roadsters, 1.97 for GT3 and 2.02 for touring cars, and 1.87 for roadsters at 18:00. Each of the other views takes as long as before or up to a third less, the cockpit 0.72 instead of 0.78 ms. Not measured: the RTX 2070, VR, three monitors, a Mac and the browser.
- **Step 1 can go out by itself,** within a small release. It changes every picture of `tools/looks` once.
- **Step 2, as built** on 2026-12-29: smoke from tyres that slide well beyond their grip, dust from grass and a paler one from gravel, and marks of rubber on asphalt and kerbs. It is in `game/effects`, which rain's spray can use too. The three cars' laps by the script leave nothing. The owner drove it and approved how it looks and how much of it there is. Bits of grass and stones that fly aren't in it. Marks also stay after a reset, until 4,000 newer pieces have pushed them out or another track is loaded. A kept lap has smoke and marks of its own, and a leap in it wipes them away. Known limits: smoke behind a wire fence is drawn over the wire, which the cameras beside the track don't see since they stand before the fences, and with four or more cars that smoke fully, old pieces go early. In the dark, headlamps and street lamps light the smoke, from behind too. Where smoke lies many deep, as in a long lens behind many cars, up to half of its pieces go and the others hide more: that saves 0.3 ms at dusk, where the lamps' light and long shadows come together. On a wet track there is no smoke, dust or mark.
- **Cost of step 2** on the RTX 3080, with twelve cars that lock all wheels beside the forest: at dusk, the dearest hour, 2.51 and 2.57 ms for roadsters, 2.49 for GT3 and 2.51 for touring cars, and at 15:00 2.23, 2.25 and 2.30, where 2.7 and 2.9 are allowed. 4,000 marks take the card at most 0.04 ms, and the processor 0.05 to 0.17 ms. On the RTX 2070 the same view took 5.03 to 5.09 ms at 15:00, where 5.5 are allowed, before deep smoke got fewer pieces. Not measured there: dusk. The browser demo builds with it, but nobody has seen its smoke, nor smoke in VR.
- **Steps 3, 4 and 5 touch mostly different files** and can run side by side after step 2, or in any order.
- **If only half gets done,** do 1 to 3. They improve what one looks at all the time, on every track.
- **Each step** is done when its checks pass, every limit holds, and the owner has driven the test version.

## 7. Checks

| Check | The mistake that it finds | Takes |
|---|---|---|
| Unit tests in `game/effects` | Smoke from a wheel that rolls freely, none from a locked one, a list that grows without end, marks on grass, smoke that survives a leap | Under 1 s, a guess |
| Three more places in `tools/looks`: a locked wheel with a made-up past, a house from close by, the paddock | An effect or a material that is drawn wrongly or not at all | About 1 s, a guess |
| A test in `game/scenery`, as for the boards today | A van or a tent inside a wall, on the road, or in front of a replay camera | Under 1 s, a guess |
| The tests of damaged files, for the new model file | A broken file that makes the game panic | As today |
| `simlab`'s hashes, in the full checks already | A picture that changed the physics | As today |
| `--measure` with all three cars, by hand before each merge, with twelve cars in smoke as a new place | A step over its limit | About 25 s for each car |

Each new check gets its mistake planted once. Together they stay below the 10 s that need the owner's word.

## 8. Risks, and what is not measured

| Risk | Response |
|---|---|
| Smoke hides too much of the road | It is thinnest right before one's own camera. The owner tries it in a race of twelve before it is merged. |
| More contrast makes the shade under trees too dark to find a braking point | The owner drives the forest first. The strength is one number. |
| It looks like a mixture of styles: detailed vans beside flat people | Step 5 goes out only when vehicles, props and people are there together, one track at a time |
| People from our own scripts look like puppets | They stand behind walls, 5 m away and more. If they don't convince, the flat pictures stay. |
| With more range, edges against the bright sky get rougher, which is why M2-LOOKS decided against it | Step 6 begins with pictures of that |
| The pictures of `tools/looks` (16 MB) change with each step, and every version stays in the repository (175 MB) | Accept them once for each merge, as now |

**Not measured:** driving right behind a car that smokes, the RTX 2070, a GTX 1650, a Mac, the browser, VR, three monitors, 3440x1440, High, the GT3 and the touring car, and the other two tracks with the trial's changes. **Not tried at all:** marks, dust, gravel, glowing discs, lettering, the new house materials, props, and mirrored surroundings.

## 9. Decisions

The owner took all seven on 2026-12-28, as recommended.

| | Question | Decided | Instead |
|---|---|---|---|
| 1 | **How far does the look go?** | **It stays B, believable,** with more contrast. The gains above need no new renderer. | C, close to a photo, with step 6 right after step 1. By day one sees little of it. |
| 2 | **What comes first after step 1?** | **Traces of driving.** No other step changes so much of how it feels to drive, on all tracks and for all cars. | The cars, which gain most in pictures for Steam and the website |
| 3 | **May rubber marks stay?** TRACK-LOOKS ruled out "skid marks that stay". | **Until about 2 km of newer ones push them out,** and they are gone after a restart. They change no grip. | They fade within a minute |
| 4 | **May smoke take longer than the limit?** | **Yes, by up to 0.4 ms, only for the cameras of whoever watches a race.** At the wheel it has to stay within. On a GTX 1650, which has about a fifth of the RTX 3080's speed, that view would then take about 13.5 ms of the 16.7 that 60 images a second leave, by calculation. | Smoke stays within 2.3 ms, so in long lenses there is almost none |
| 5 | **Do 20 MB more images fit in?** | **Yes,** but with the night and the rain that makes 58 of 60 MB. Whatever comes after these three plans has to replace something. | Three new surfaces instead of five, which saves 5.6 MB |
| 6 | **Who makes vehicles and people?** | **Our own scripts,** as for the cars, and CC0 only for small props. TRACK-LOOKS noted that people don't move, and they still won't walk. | A paid artist, under a licence that allows a public repository. Better people, but it costs money. |
| 7 | **When does step 6 come?** TRACK-LOOKS ruled out glow and the track mirrored in the paint. | **With step 2 of the plan for day and night,** when there are lamps that can glow. That plan does without more range so far and would have to agree. | Never, or now |
