# A track like a photo: the first two corners

Status: a plan of 2026-12-29, which the owner asked for. The owner took the three decisions in section 9 that day, as recommended, and said to start. The four pictures of step 1 are drawn since the same day, and the owner approved the look that evening. Step 2 was ready that evening, and the owner then asked for the whole track overnight. It is there since the night to 2026-12-30, with all that stands beside it: see "The whole lap" in section 6. The owner approved it on 2026-12-30 after driving it, and an independent agent reviewed it that day.

## Overview

The Falkenbruchring gets a sample of about 650 m that looks as close to a photo as we can get it: from the braking for Sägewerk to the exit of Weiher. It shows what the whole game could look like, before anybody pays for a whole track.

1. **First a picture, then the game.** Step 1 makes four target pictures of these corners in Blender, with the real road, sun and scans. The game itself doesn't change for them. If the owner doesn't like them, we stop there.
2. **Most of the gain is in what stands there, and not in the renderer.** Today a bare green plane lies behind the rails, the road is one even grey, and all is clean. So most of the work is assets.
3. **The renderer keeps its shape** and learns four things: light with more range, a photographed sky that things also mirror, grass and leaves that light shines through, and a road with a picture of its own.
4. **It becomes a quality level of its own, "Photo",** above High. Low, Medium and High stay as they are, to the last pixel, and so do VR and the browser.
5. **Nothing in the physics changes.** Lap times, recordings and opponents stay valid.
6. **All assets are free scans under CC0,** or made by our own scripts, as before.

**What it won't be:** a still can come close to a photo. In motion, fine leaves and grass will still give it away, since we smooth edges with four samples per pixel and don't blend images over time.

This takes back two earlier decisions, but only for the new level: the look "B, believable" ([RICHER-LOOKS.md](RICHER-LOOKS.md), decision 1), and 60 MB of images at most (decision 5).

## 1. Where things stand

Seen in 15 pictures of e5145323 at 1920x1080, at 15:00 in the dry. They are in `~/.cache/trailbrake/photo-track/today`, and `views.patch` beside them has the places for `--looks`.

**What gives it away, the worst first:**

| | Today | In a photo |
|---|---|---|
| Behind the rails | A thin row of trees, and then a flat green plane to the horizon. On the right no tree stands from 489 to 1,002 m, and on the left none from 644 to 821 m. | Forest that closes the view, clearings, buildings |
| Road | One scan in one shade, with two straight seams and some rubber | Lanes of wear, patches, tar in cracks, bits of rubber off the line, stains, dust at the edge |
| Verge | A flat picture of grass, bright green | Blades, weeds, bare spots, long grass at the rails, duller colours |
| Trees | At most 1,700 triangles. Dark lumps against the sky, since no light comes through their leaves. | Thin twigs, gaps, leaves that shine against the sun, dead wood and young trees below |
| Kerbs, rails, tyres | Spotless, and in one colour each | Chipped paint, black streaks, rust, dents, moss |
| Light | The sky is a formula, and paint mirrors only that. Each surface is brought into the screen's range by itself. | Bright things are much brighter than others, and things mirror what stands around them |
| Colours | Chosen by hand. The scans only vary them. | Those of the scans, which are measured |

**What it costs today,** on the RTX 3080 on Medium. Each is the median of 50 images, in one round at 1920x1080 and two at 3440x1440, while other work kept the PC's processor busy:

| | 1920x1080 | 3440x1440, the owner's monitor |
|---|---|---|
| The driver's views in these corners | 0.60 to 0.84 ms | 1.02 to 1.35 ms |
| Twelve cars at Sägewerk | 1.95 ms | 2.23 ms |
| Beside the forest, the slowest view without smoke | 2.02 ms | 3.11 ms |
| What 144 images a second leave | 6.9 ms | 6.9 ms |

So at the wheel, about 5.5 of 6.9 ms are free on this card. That room is what the plan spends.

## 2. Which way

| | For | Against |
|---|---|---|
| **A. Our renderer gets a level "Photo"** (proposed) | Keeps physics, net, VR and menus. Each part helps the other tracks later. | The most work of our own |
| B. Another engine, such as Unreal | Its renderer has all this already | The game would have to be joined to it or written anew, and it isn't written in Rattle |
| C. Scan a real place with a camera or drone | Is a photo | The track is made up, so there is no such place. Light and shadows would be fixed in it. |
| D. An AI model that paints over each image | Little work | It adds delay and flickers, and may move a kerb or a braking point |

## 3. In and out

**In:** the stretch from 150 to 800 m, 60 m to each side and whatever one sees behind that; at 15:00, in the dry; the driver's cameras and those beside the track; the RTX 3080 and the RTX 2070.

**Out, until the owner has judged the sample:**

- **The rest of the lap.** It keeps today's surfaces and trees. The new light has to cover the whole picture, so the rest gets it too and will look a little different there.
- **Other hours, and rain.** With those the game draws today's look. Section 8 says why that can work later.
- **Cars and people.** Cars get the new light and mirror what is around them. Their details are step 3 of RICHER-LOOKS. The flat marshals are left out of these pictures.
- **VR.** By calculation both eyes would take about 16 ms, of the 11.1 that 90 Hz leave.
- **Blending images over time, and motion blur,** as decided before: they smear at speed.
- **Ruts, holes and stones that no wheel feels.** Cracks and patches are only drawn. Real unevenness stays with [ROAD-BUMPS.md](ROAD-BUMPS.md).

## 4. What stands there

The corners' names say what belongs there: Sägewerk is a sawmill, and Weiher a pond.

- **Sägewerk, 240 to 494 m, to the right.** When one brakes, one looks at the outside, 40 m away on the left. The sawmill stands there behind tyres and fence: a shed of planks with a rusty roof, stacks of logs 3 to 4 m high, a heap of sawdust, a forest road. Pines and spruces close the view behind it.
- **From 494 to 659 m,** the dense forest goes on to the left, with long grass, weeds and a few stumps before it. On the right, where nothing stands today, a clearing opens towards the pond.
- **Weiher, 659 to 766 m, to the left.** Straight ahead lie gravel and tyres, then reeds, low trees at the water, and forest.
- **One can't see the water from the car.** The rails are 1 m high, and in today's pictures from the bonnet they reach the horizon. So only what rises above them counts, and the water itself comes last, for the cameras from above.

`.track` stays as it is, to the last byte. All this goes into a file of its own, `falkenbruch.photo`, with places, clearings where trees of the track are left out, and patches in the road.

## 5. The assets

I looked through the catalogues on 2026-12-29. [Poly Haven](https://polyhaven.com/license) has 522 models, 878 surfaces and 1,088 skies, and [ambientCG](https://docs.ambientcg.com/license/) further surfaces, leaves and road damage. Both say on their licence pages that all of it is CC0 and may be passed on. I saw the names and sizes, but haven't tried any of it in a scene.

| For | Found | Left to do |
|---|---|---|
| Road | `asphalt_track`, `asphalt_pit_lane`, `road_damaged_clean`; AsphaltDamageSet001 and 002, TireTracks001 | Lay them together into the road's own picture, by a script |
| Verge and meadow | `grass_medium_01` and `_02`, `grass_bermuda_01`, `dandelion_01`, `nettle_plant`, `celandine_01`, `weed_plant_02` | They have up to 1.7 million triangles. Make tufts of 20 to 200 from them. |
| Conifers | `pine_tree_01` (17 million triangles), `fir_tree_01` (8 million, three trees), young pines and firs | Pictures of their branches, on new models of about 12,000 triangles |
| **Broadleaf trees** | **No European one.** Only leaves (30 sets) and bark. | Our own, grown by a better script. In the sample, conifers stand in front and these behind. |
| Forest floor | `forest_floor`, `pine_bark`, `bark_debris_01`, stumps, roots, dead trunks, ferns, moss, stones | Thin them out |
| Sawmill | Planks, `corrugated_iron`, `rusty_metal`, bark, cut ends of logs (TreeEnd003) | The shapes by our own script |
| Tyres, fence, concrete | `old_tyre`, `modular_chainlink_fence`, `concrete_road_barrier` | Rails, posts and belts by our own script |
| Boards, marshals' post | Only stains that run down a wall (Leaking001 to 019) | Today's made-up brands, now printed on a sheet that hangs and has dirt on it |
| Sky | At least 48 without any ground, and among them a series from one place, from sunrise to night | Measure the sun's height in the image itself: the times in the catalogue contradict the names |

- **Bought libraries stay out.** The terms of Fab, where Megascans are, forbid to pass on the files by themselves, [by its own summary](https://www.fab.com/eula), and ours is a public repository.
- **The packed files don't go into the repository** while this is a sample. It gets the scripts, the list of the scans with address and SHA-256 (`tools/photo/scans.txt`) and the hashes of the results (`tools/photo/files.txt`). The results lie in a folder that Git ignores.
- **The disk has 35 GB free.** The scans take a few GB: the pine alone 1 GB at medium size.

**Memory on the card,** by calculation:

| | |
|---|---|
| 12 surfaces of 2048², colour and lean | 134 MB |
| The road's own picture, 800 by 50 m at 5 cm a pixel | 22 MB |
| 6 sheets of plants, with lean and the light that comes through | 101 MB |
| 8 sheets for what stands beside the track | 89 MB |
| Sky, and 13 pictures of the surroundings | 18 MB |
| **Images together** | **about 365 MB**, where all of today's take 31 |
| Shapes | 150 MB at most |

If these pack as well as today's, that is about 200 MB more to download. Nobody has to, since the sample isn't released.

## 6. How it is built

**Light**

- **More range:** the picture is kept in 16-bit colours and brought into the screen's range at the end, with a soft glow round what is very bright. The earlier trial did this for 0.13 ms at 1920x1080. The edges are smoothed in the screen's range and not before, or trees would get jagged edges against the sky.
- **A photographed sky** in place of the formula. Its sun is taken out, and ours stays, since it throws the shadows. The sky's image also gives the light from all sides.
- **Pictures of the surroundings,** one for each 50 m, made as the track loads. Paint and glass then mirror rails and trees and not only the sky.
- **Shade in corners** at half size. The trial took 0.3 to 0.65 ms at full size, and one hardly saw it, on bare ground. With grass, rails and tyres there is more for it to do. If one still doesn't see it, it goes.

**Ground**

- **The road has a picture of its own,** laid along it: where it is worn, patched, cracked, stained or dusty. The scans give the grain below it. Each vertex already says how far along and across the road it is.
- **Surfaces keep the scans' own colours,** and wear into each other by height, so that gravel lies in the gaps of the asphalt first.
- **Grass** stands in squares of a few metres that are drawn as one, in three heights: mown, rough, and long at the rails. Near ones have blades, those further off are flat cards, and beyond about 60 m the ground takes over in the same colour. The trial's blades looked bad: too thin, dark and spiky. Scanned tufts, light through the blades and leaning with the ground are the answer to that, and step 2 tries it first.

**Trees:** near ones as above, and from about 80 m on a flat picture, taken from several sides, with the lean of its leaves, so that the sun still lights it rightly. Light comes through leaves in both.

**Code**

- **`game/src` has 28 lines left** of its 10,000. So all of this goes into a new package, `game/photo`, and into the backend.
- **`types` changes once,** for the new level and the new kinds of images, since each change there proves every crate again.
- **A key flips between today's look and the new one** while one drives. Only the test version has it. It is the fairest way to judge.

**What it may take** at the wheel on the RTX 3080, at 3440x1440. These are budgets and not measurements:

| | ms |
|---|---|
| Today, at most | 1.35 |
| More range, glow, sky, surroundings | 0.4 |
| Shade in corners | 0.4 |
| Ground and road | 0.6 |
| Grass and undergrowth | 0.8 |
| Trees | 0.7 |
| What else stands there | 0.2 |
| **Together** | **4.45, of at most 4.5** |

With twelve cars around, 5.5 ms are the limit, which still gives 144 images a second. The RTX 2070 would then take about 6 ms at 1920x1080 at the wheel, by calculation from how the two compare today.

### What step 2 has shown so far

- **The new light costs about 0.8 ms** at 3440x1440 on the RTX 3080: 1.8 to 2.4 ms for an image, where the high quality takes at most 1.35 ms.
- **The clouds stand elsewhere than in the target pictures.** Blender had the sky turned by half there, so its bright side was opposite the sun. In the game both are on the same side.
- **`tools/photo/sky.py` and `tools/photo/build`** make the files in `content/photo`, which stay out of the repository. Without them, or if the graphics card refuses them, the game draws with the quality "high" and doesn't offer "Photo".
- **The whole forest and all the grass were tried at once,** with pines where the broadleaf trees will stand: 3.9 to 4.6 ms for an image at the eight places on the road, with the road, ground and walls of today. The limit is 4.5.
  - Grass costs about 0.5 to 0.8 ms, as planned. Trees cost about 1.5 to 2 ms, where 0.7 was planned. So the rest has next to no room, unless trees get cheaper still.
  - The first try took 6.4 to 7.9 ms. Shadows from simpler shapes, flat trees deep in the forest, and leaving out those that nobody sees from the road (11,000 of 16,000) made the difference.
  - The processor needs 1 to 2 ms to list the plants, where it needed 0.3 to 0.6. Larger squares of grass would help.
- **`TRAILBRAKE_SAMPLE=all`,** or the beginnings of some names in `game/photo/src/all/places.rs`, makes `--looks` and `--measure` use the places of the sample only.

### The whole lap

Since the night to 2026-12-30 the look goes round all 4.4 km. The costs above are those of the first sample.

- **What is new there:** forest of conifers and broadleaf trees behind the walls, with undergrowth and old leaves, grass on every verge, a worn road with marks, seams and dust, worn kerbs, dirty gravel, and rust and dirt on rails and concrete.
- **It costs 3.5 ms** for an image over a lap (median, 3440x1440, RTX 3080), 5.1 ms in the worst hundredth and 5.5 at most. Of 23 fixed places at the wheel, 22 keep the limit of 4.5 ms, and the straight before the avenue takes 4.53. Before the things beside the track came, a lap took 3.3 ms, and 4.9 at most.
- **From outside it costs more:** 7.7 ms where a camera stands beside the forest, and 8.6 with smoke there. No limit was set for that.
- **What made it cheaper:** wider rows of trees, fewer and larger sprays of leaves, simpler shapes from nearer on, and pictures of dense forest behind the first 15 m.
- **`tools/photo/build`** makes all of it from the scans in about 75 s, and in under 10 s once the shapes are there. `export.rs` writes the track as numbers for it, `ground.py` makes the ground's sheets, `kits/` the shapes, and `places/falkenbruch/` says where they stand. [README.md](../tools/photo/README.md) explains how to add to it.
- **What stands beside it,** which the owner asked for on 2026-12-30: a sawmill at Sägewerk, a pond with reeds and a jetty at Weiher, a house at Försterei, a hunter's seat at 1690 m, kilns and a hut at Köhlerkehre, rocks at Dachsbau, stacks of logs at Holzplatz, a quarry at Steinbruch, and trucks, tents and covered cars behind the pits. `kits/sites.py` makes them, and `places/falkenbruch/sites.py` says where they stand, for this track only. Beside each marshals' post stand a cabinet, tyres and blocks.
- **The forest goes on for 420 m** behind the walls. Its inside is only drawn for a camera more than 14 m above it, since it took 0.5 to 1 ms at the wheel.
- **The lawn has no edge that goes along with the car.** The owner saw one on 2026-12-30. The blades now stand on the painted lawn itself, which has their colour and mirrors no sky, and thin out slowly up to some 40 m. The tone curve also takes less colour (1.12 and not 1.4). A lap took 3.51 ms in the middle after the review, 99% 5.16, longest 5.65: solid things have a shader of their own there, which lets the graphics card leave out early what is hidden.
- **Only worn, and not made anew:** tyre walls, rails, boards, stands, pits, bridges and the marshals' posts have the shapes of the other levels, with dust, dirt, rust and bleached colours from the shader. The people are the same flat pictures.
- **Not measured:** flicker in motion, twelve cars around one, VR and three monitors. Nobody has compared the lap with the target pictures side by side.
- **No pause any more:** the driver translates the shaders beside the game, which goes on in the level before until they are ready. That takes about five seconds the first time, and less once the driver has kept them. Whoever quits meanwhile waits for one shader at most. The backend's tests `random` and `gfx_window` check it.

## 7. Steps

| | Delivers | The owner decides | Size |
|---|---|---|---|
| **1. Target pictures** | Four pictures from Blender: turning in to Sägewerk, its apex, the way to Weiher, a kerb from close by. The game's own ground, road and walls, the same sun, the first scans. | **Is this the look?** If not, change it here, where it is cheap, or stop. | Medium |
| **2. Light, and the largest risk** | The new light in the game. And one patch of 25 m of grass with 100 new trees, only to measure and to look at. | Nothing. If grass and trees miss their budget or look bad, I say so before all others are made. | Large |
| **3. Ground** | Road, kerbs, gravel, verge, grass, forest floor | **First drive,** with steps 1 and 2 in it | Large |
| **4. Forest** | Conifers, broadleaf trees, undergrowth, and no more bare plane | | Large |
| **5. What stands there** | Rails, fences, tyres, boards, the marshals' post, sawmill, reeds, and last the pond | **Second drive** | Large, in many small parts |
| **6. Tune and compare** | The game's pictures beside the target pictures, all limits measured, a short film | **Go on, and how far?** See section 8. | Small |

- **The pictures of step 1** are in `~/.cache/trailbrake/photo-track/target`, each also below the game's own picture from the same place (`pair_A.jpg` to `pair_D.jpg`). `blender/draw ABCD 100 160 FOLDER` beside them draws them again, in about two and a half minutes. They show the forest, the sawmill, worn kerbs and tyre walls with belts, but not yet the pond or the marshals. The forest hides the grandstand that one sees from Weiher today.
- **Steps 3, 4 and 5** make assets that don't depend on each other, so they can run side by side after step 2.
- **All of it stays on its branch** until the last decision. `main` gets only this plan.
- **If only half gets done,** 1 to 3 already show road, light and verge, which fill most of the driver's view.

**Checks:** few, since nothing is released.

| Check | The mistake that it finds |
|---|---|
| `tools/looks`, as it is | A change to Low, Medium or High: no picture may differ |
| `simlab`'s hashes, as they are | A picture that changed the physics |
| Unit tests in `game/photo` | A tree on the road or inside a wall; a damaged file that makes the game panic |
| `--measure` with the places of `views.patch`, by hand after each step | A step over its budget |

## 8. After the sample

If the owner wants more, that is a plan of its own. What is known so far:

- **The rest of the Falkenbruchring** can use the same surfaces, plants and rails. New are the road's picture, about 120 MB for the whole lap, and things of its own for each corner.
- **Other hours:** the series of skies goes from sunrise to night, so the light can blend between images as it blends between numbers today. **Rain** needs grey skies and wet versions of the new surfaces.
- **The download** had a limit of 50 MB. The owner let it be raised on 2026-12-30, so "Photo" is in the one download that everybody gets: the zip for Windows takes 106 MB with it and 32 without. The limit was 120 MB then. Since the same day it is about 280 MB, with the files of all three tracks: see [PHOTO-TRACKS.md](PHOTO-TRACKS.md), section 10.
- **The files stay outside the repository.** `tools/photo/files --take FOLDER` keeps them in `~/.cache/trailbrake/photo-files` under their hashes, which `tools/photo/files.txt` has. The builds for Windows and Linux pack exactly those, and `tools/publish` stops if one is missing. A build on another PC goes without them, and that game doesn't offer the quality.
- **Every quality loads them,** also Low, as one can change it while driving. On the owner's PC that took 0.2 s, 90 MB on the graphics card and at most 260 MB of memory more. Weak PCs aren't measured. Loading them only for "Photo" would save it.
- **The other levels** could get some of it in a smaller size: the forest that closes the view, the road's picture and the new kerbs cost them little.

## 9. Decisions

The owner took all three on 2026-12-29, as recommended.

| | Question | Decided | Instead |
|---|---|---|---|
| 1 | **For whom is the new look?** | **A level of its own, "Photo".** It may take 4.5 ms at the wheel on your PC. Weak cards, VR and the browser stay as they are. | Replace today's look for everybody. Then it has to run on a GTX 1650, and most of this plan doesn't fit. |
| 2 | **What happens to steps 4 and 5 of RICHER-LOOKS,** ground and life beside the track? | **They wait until the sample is judged.** Otherwise we make rails, grass and props twice. Step 3, the cars, can go on. | Go on with both, and throw some of it away |
| 3 | **May the assets stay outside the repository** while this is a sample? | **Yes.** Every version would stay in its history, which has 160 MB now. | Put them in from the start |

## 10. Risks, and what nobody has measured

| Risk | Response |
|---|---|
| Grass and leaves flicker, or look cut out | Step 2 tries them first. More samples per pixel would help and cost time. |
| The target pictures look better than the game ever can | Blender follows every ray of light, and the game can't. I say with each picture what the game will miss, such as light that bounces from grass to rail. |
| The sample looks fine, and the car in it like a toy | Step 3 of RICHER-LOOKS. I would do it before a film for the public. |
| Braking points are harder to see in a richer picture | Boards and kerbs keep their colours. The owner drives with it after step 3. |
| Broadleaf trees from our own script don't convince | More conifers, which fit a German forest too |
| Other threads change the same shaders | The branch takes in `main` often, and changes to `types` come at one time |

**Not measured:** everything about the new look, but for more range, shade in corners and thin blades of grass in the trial of 2026-12-28. The computer's processor, which has to list all the new things. The RTX 2070 and AMD's cards. How long loading takes with ten times the images.
