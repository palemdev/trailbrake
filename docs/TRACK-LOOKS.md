# A track that looks real

Status: approved by the owner on 2026-12-26, with the decisions in section 7. All seven steps are in `main`. The owner drove step 3 and accepted it on 2026-12-26. Steps 4 to 6 were made in the night after that and wait for the owner's look. Section 7 lists what was decided without them.

## Overview

The car has a detailed model, and the world around it is still made of plain shapes in one colour each. This plan raises the world to the car's level.

1. **Real surfaces:** asphalt, grass and gravel get images of their material, which stay sharp far ahead.
2. **Real trees, and things beside the track:** fences, tyre walls, boards, a pit building and people in the stands.
3. **The renderer keeps its shape:** one pass, 4x MSAA and shadow maps. It learns three things: images on surfaces, leaves with holes, and simpler models for the distance.
4. **Nothing in the physics changes.** Lap times, recordings and the opponents' line stay valid.

Each step ends in a test version, so the owner can stop or change direction after any of them.

## 1. Where things stand

Read in the code at 559bdd0, and measured on an M1 Pro, the only machine at hand.

| | Now | How it looks |
|---|---|---|
| Trees | About 3,600, of at most 26 triangles each | Cones and lumps. They give the game away first. |
| Ground | A colour for each corner, times noise that fades with distance | Sharp for a few metres, then flat. Asphalt shows a patchwork of rectangles. |
| Edges | Asphalt, grass and gravel meet in a straight cut | Like paper |
| Beside the track | A concrete wall, stands, a gantry, braking boards | Empty. The "pit building" is another stand. |
| People | One coloured rectangle for each seat | Confetti |
| Sky | A gradient, without clouds. A pale band where the land ends. | Clean, but dead |
| Shade | Shadow maps. Trees and stands don't darken the ground's light from the sky. | Things float a little |

**Triangles** are spent in the wrong place: of the track's 692,000, ribbed kerbs take 216,000, and all leaves together 54,000.

**Time** for an image at 1920x1080 on Medium:

| | Lap, median | Slowest view | Limit |
|---|---|---|---|
| M1 Pro | 4.6 ms | 7.8 ms, twelve cars close together | 16.7 ms for 60 images a second |
| RTX 3080, before the opponents | 0.64 ms | 0.83 ms | 2.3 ms, the target of [M2-LOOKS.md](M2-LOOKS.md) |

At 480x270, the M1 Pro still needs 2.2 ms. So about half of its time goes with the number of pixels, and half doesn't.

### What a trial with shaders alone showed

Shaders are read from a folder, so a changed copy could be tried without touching the game.

| Trial | Lap, median | Result |
|---|---|---|
| Clouds, only where the sky is drawn | 4.5 ms | Free, and the largest gain for its cost |
| More noise on ground, leaves and walls | 5.2 ms | Better within 10 m. Grass smears at a flat angle, the distance stays flat, and trees are still cones. |
| Both, with clouds also in every reflection | 6.9 ms | Reflections need a finished image of the sky, not the formula |

So noise doesn't fail because it is slow. It fails because the graphics card can't filter a formula as it filters an image. Single views differ by up to 2 ms from run to run on this Mac, so only medians of a lap count here.

## 2. The main trade-offs

### Which look

| | Gain | Price |
|---|---|---|
| A. Clean, but richer: clouds, better shapes, no images | Small download, one style, little new code | The ground stays flat in the distance, as the trial showed |
| **B. Believable: images on surfaces, modelled trees and objects** (proposed) | Most of the gain. Fits the car's model. | Download grows about tenfold. About 40 MB of images to make and keep. |
| C. As close to a photo as possible: glow, automatic exposure, temporal antialiasing, reflections of the track | The best stills | A new renderer. Smears at speed. Out of reach for the weakest card that we aim at. |

A mixture is worst: photographic grass below paper trees looks more wrong than today. So B needs ground **and** trees before a release.

### Where the images come from

| | For | Against |
|---|---|---|
| **Free scans under CC0** (proposed for surfaces, bark and leaves) | Real material, no cost, and allowed in a public repository: [Poly Haven](https://polyhaven.com/license), [ambientCG](https://docs.ambientcg.com/license/) | Made by others. Reverses the decision of M2 against photographic textures. |
| Made by our own scripts | All ours, one style | Looks made, and takes long to get right |
| An AI generator | Quick | Seams and odd patterns, and rights that are less clear |

Shapes such as trees, fences and buildings are made by our own scripts in Blender, as the car was. Boards show made-up brands.

### The others

| Question | Proposal | Trade-off |
|---|---|---|
| Size of the images | 1024² for each surface, 2048² for the sheets with leaves, people and boards | About 40 MB on disk and on the card, calculated for eight surfaces at 2.8 MB and three sheets at 5.6 MB. With 2048² for surfaces it is over 100 MB, and one sees that only when standing still. |
| Compression | BC7 and BC5, finished files in the repository | A quarter of the memory, but we need a tool to make them, and each accepted version stays in the history. The repository has 16 MB now. |
| Leaves | Cut out by MSAA ("alpha to coverage") | No sorting and no smearing, but edges have only five steps. Real blending would need sorting. |
| Distant trees | Three models each, down to a flat picture | Without them, 3,600 good trees are too much. With them, one may see the change, so the two fade into each other. |
| Shade from trees and stands | Worked out once at the start, for each corner | Costs nothing while driving. Moving things don't take part. Shade worked out for each image (SSAO) would need a second pass and flickers at speed. |
| Seeing the track | Kerbs, boards and braking points stay as clear as now | Less drama: no deep shadows on the track, no sun in the driver's eyes, no wild colours behind boards. Since 2026-12-28 the low sun may stand ahead in the evening, as [DAY-NIGHT.md](DAY-NIGHT.md) plans it. |
| Honest to the physics | No bumps, puddles or ruts that a wheel doesn't feel. What stands at the wall's face has its shape. | A plainer road. Real bumps are an [idea](IDEAS.md) of their own. |

## 3. Design

**Images on surfaces**
- One stack of images for colours and roughness and one for normals, bound once for the whole world. The `Material` picks the layer. So no draw needs an image of its own, and `Draw` stays as it is.
- Mipmaps, with 4x anisotropic filtering on Medium and 16x on High. The M1 Pro has both formats and up to 16x.
- Two sizes of the same image laid over each other, with slow changes of colour, so that no pattern repeats.

**Vertices stay at 40 bytes.** The normal shrinks from 12 bytes to 4, which frees 8 for the place along and across the track. With that, seams, streaks of rubber and mown stripes follow the road. The 16 free bits of `surface` hold a second material and its share, for soft edges between asphalt, dirt and grass. The car's paint must look as before, so 16 bits for each part of the normal.

**Leaves** get a pipeline of their own, after the solid things, and one for the shadow maps. A hole test in today's shader would slow down everything else.

**Trees:** two conifers, two broadleaf trees and undergrowth, each in a few variants. Near ones have up to 3,000 triangles, those from 40 m about 400, and those from 200 m about 12. The backend already draws equal meshes in a row together.

**Where things stand** goes into a new file, `content/tracks/NAME.scene`. The `.track` file must not change by a single byte, because recordings hold its hash.

**The code moves.** Today `sim/track` makes the picture too, so the server and `simlab` carry it, and each new tree would prove the track again. It becomes the package `game/scenery`, which sees the track through a small public interface. This costs one careful move without any visible gain, and pays off with every step after it.

**If something is missing:** without the image files or the memory for them, the game draws today's plain colours and says so in the log.

## 4. Limits

| | Now | At most |
|---|---|---|
| M1 Pro, 1920x1080, Medium, lap | 4.6 ms | 8 ms |
| The same, slowest view | 7.8 ms | 12 ms |
| RTX 3080, 1920x1080, Medium, slowest view | 0.83 ms, before the opponents | 2.3 ms |
| Images on the card | none | 60 MB |
| Download for Windows | about 4 MB | 50 MB |
| Making the track's picture at the start | 0.7 s | 1.5 s |

**Steps 3 to 7 weren't measured on the M1 Pro,** so nobody knows whether they keep its two limits. The game doesn't officially support the Mac yet, so the owner decided on 2026-12-27 that this is due when it does.

If a limit is missed, the trees' distances shrink first, then their shadows in the far map, then the filtering.

**Low** keeps the images at their full size, since even leaving out the images of normals saved hardly any time. Half the size would save memory, which nobody has lacked yet. Its trees are simpler, without undergrowth, and other cars throw only the shadow of their body. Step 7 says what that saves. "Automatic" picks Low at 70% on this Mac, so the owner has to choose Medium to judge a test version.

## 5. Steps

| | Delivers | Gain | Size | Check |
|---|---|---|---|---|
| 1 | **Sky and quick repairs:** clouds, also in reflections, the pale band at the horizon, the patchwork in the asphalt | High | Small | `tools/looks`, `--measure` |
| 2 | **Foundation:** images, vertices, leaves in `backend` and `types`; `game/scenery`; the tool and the reader for image files | None | Large | Pictures as in step 1 with images switched off; damaged files never panic; hashes of `simlab` unchanged |
| 3 | **Ground:** asphalt with rubber and seams, grass, gravel, soft edges, concrete | High | Medium | The drawn ground still lies where wheels stand. **The owner drives:** are braking points as easy to see? |
| 4 | **Trees:** models, three distances, shadows | Highest | Large | Limits in the forest; no visible jump on a filmed lap |
| 5 | **Beside the track:** guard rails, fences, tyre walls, boards, marshal posts, pit building, light masts; people and seats | High | Large, but in many small parts | Nothing stands inside a wall or blocks a replay camera |
| 6 | **Shade and colours:** the sky's light below trees and stands, all colours tuned together | Medium | Small | Pairs of pictures; the owner's last look |
| 7 | **Finish:** levels of quality, a review by an agent that hasn't worked on it, NEWS and the page on itch.io | None | Medium | All limits of section 4 |

- **Step 1, as built:** the shader works the clouds out, also for paint, glass and mirrors, so there is no image of the sky. Two rows of far forest hide where the land pales. The asphalt's shade changes softly instead of from tile to tile. On the M1 Pro, the old and the new shaders took the same time in two pairs of laps: 6.15 and 5.95 ms before, 6.14 and 5.98 ms after. Other work kept that Mac busy, so these times say nothing about the limits in section 4.
- **Step 2, as built:** images multiply the colours of the corners, and the packer gives each one the same mean, so from afar everything keeps its colour. A trial with four scans of 1024² took 11 MB for colours, roughness and normals. Without images, all is as in step 1, and the track's meshes are the same to the last bit after the move. `Track::parts` is wider than planned: the picture needs the splines, kerbs, strips and walls themselves. Owed on Linux: the backend has one function more, `tb_images_set`, so the verdict's 22 becomes 23, and `backend/tests/platform.sh` checks its arguments there.
- **Speed after step 2:** a lap takes 2.2 ms on the M1 Pro, with four trial images or without. Step 1 took 4.1 ms on the same day. The shader read each material's numbers from a constant array, which MoltenVK copies for every pixel. A `switch` doesn't. Whether other graphics cards gain from it isn't measured.
- **Step 3, as built:** five scans, for asphalt, concrete, gravel, grass and dirt, take 14 MB on disk and on the card. [assets/images](../assets/images/README.md) names them. The vertex keeps its 40 bytes: bits 16 to 31 of `surface` hold a second material and its share, which the shader draws ragged. So gravel spills onto grass and run-off, and dirt lies where grass is worn. Rubber on asphalt is such a second material too, drawn as long marks where most cars drive, and most of all where they brake. The place along the road gives seams, mown stripes and the joints of the walls. The ground's shape is as before, and it has 2% more triangles in all.
- **Speed after step 3,** on the RTX 3080 at 1920x1080 on Medium, two runs each with stock Rust, one after the other: a lap takes 0.65 ms, and the slowest view 1.75 ms, where the version before took 1.58 ms. The track's picture is made in 0.34 s instead of 0.31 s. Not measured on the M1 Pro. A pixel of the ground now reads three images instead of none, and six where a second material lies.
- **For step 3:** a scan with cracks or stains shows at once that it repeats, so choose even ones.
- **Step 4, as built:** two spruces, two pines, two beeches, two oaks, two bushes and a fern, made of seven scans by `tools/trees/build`. [assets/trees](../assets/trees/README.md) names the scans. The shapes come from a script in plain Python, not from Blender, so the same versions of NumPy and FFmpeg give the same bytes again. Near trees have 700 to 1,650 triangles, those from 30 m about 300, and those from 110 m have 6, which show a picture of the near one. These distances are for a tree of 12 m, and higher ones change later. The next shape comes before the last one goes, so no tree jumps. A branch seen from its edge vanishes, or it would be a green streak. Trees stand where they stood before, now at least 4 m behind a wall's face, with undergrowth at the forest's edge. There are 5,500 of them in all. They come from the same `[trees]` of the track as before, so no `.scene` file was needed yet: step 5 brings it. If the file of trees or its sheet is missing, or the graphics card doesn't take the sheet, the old plain trees are back.
- **Speed after step 4,** on the RTX 3080 at 1920x1080 on Medium, two runs with stock Rust: a lap takes 0.72 ms while the card works at full speed. The slowest view takes 2.28 ms, of at most 2.3. It is a new one, "beside the forest": twelve cars through a long lens, before 750 trees. All others take 1.75 ms at most. The track's picture is made in 0.36 s, and all images take 25 MB. Leaves have a short light of their own, without highlights and with one sample of the shadows, and holes get none. A long lens refines trees only up to a point, and their shadows not at all. Not measured on the M1 Pro. Leaves are the part in which Apple's cards may differ. If it is too slow there, lower `CHANGES` in `game/view/src/all/woods.rs` first.
- **Reviewed** by an agent that hadn't worked on it. It found ten things, all mended. The largest were trees as solid squares on a graphics card that refuses the sheet, and 4 ms for the view "beside the forest".
- **Step 5, as built:** `content/tracks/falkenbruch.scene` says what stands where, and it is written by hand. Rails of steel run through the forest, walls of tyres stand where a car ends up that brakes too late, and concrete stays around the stadium. Fences of wire stand on the walls before stands and the outside of fast corners. There are eight kinds of boards of made-up brands, people on the stands, at the pits and at the marshals' posts, a pit building of two floors, 16 posts of marshals, seven masts with lamps, two bridges and a truss with the start's lights. The face of each wall stays where a car touches it, so the `.track` file, all lap times and all recordings are as before. People and boards are drawn by [a script](../assets/beside/README.md), without scans or fonts. The wire of a fence is a material of its own, `Net`: the shader works out how much of each pixel the wires hide, so a fence neither flickers nor vanishes from afar. Without the `.scene` file, all walls are of concrete and nothing else stands there.
- **Speed after step 5,** on the same card and settings: the slowest view is still "beside the forest", with 2.24 ms of at most 2.3. All others take 1.75 ms at most, the stands 0.71 ms and the start 0.77 ms. The track's picture is made in 0.5 s, where the same measurement without the `.scene` file gives 0.47 s. It has 1.0 instead of 0.6 million triangles, which take 73 MB on the card, and all images take 31 MB. Not measured on the M1 Pro.
- **Reviewed** by an agent that hadn't worked on it. The largest things that it found, all mended: boards stood up to 0.8 m before a wall that slants, and so did a marshals' light panel; a long but valid `.scene` file could have filled the card. A second agent looked at the fixes and at step 6, and found boards that cut into each other inside a bend. A test now looks at the shipped files. **Known and left:** wire is drawn before all car glass and ghosts, so a car's window seen through a fence has no wire before it.
- **Step 6, as built:** `game/scenery/src/all/canopy.rs` works out how much of the sky each place sees between trees and stands, on a grid of 3 m. The ground gets that much less of the sky's light, down to a third in the densest forest, and old leaves and earth lie on the grass of a dense forest. Trees get up to 23% darker, most of all in the middle of a forest. Mown grass is a little less green. In the pictures for the distance, trunks are 10 cm thicker to each side, since the crowns of far pines seemed to float. The land's grid is four times finer below trees, and the strip along the track is finer too, which is 90,000 triangles more in all.
- **Speed after step 6:** as after step 5, in pairs of runs one after the other. "Beside the forest" takes 2.25 to 2.3 ms, so nothing more fits into that view. Coarser trees in long lenses would save 0.1 ms (`NEAREST` in `game/view/src/all/woods.rs`, 0.42 instead of 0.25), but one sees it.
- **Known and left after a third review,** none of it visible on the Falkenbruchring:
  - Boards behind a wall that turns sharply can cover each other by up to 0.5 m, since `middles` in `game/scenery/src/all/signs.rs` measures at right angles to the road, and boards stand at right angles to the wall.
  - Inside a bend, a row's last board can reach past the row's end. It does once, by 0.2 m near 2930 m on the right, where the wall goes on. Outside a sharp bend, the first board can be missing where a wall begins in the open.
  - Tyres inside a tight bend would cut into each other by up to 6 cm, since they are measured at the wall's face and stand in front of it.
  - Plain trees that come because the graphics card refuses the images (`game/src/painter.rs`) don't count towards the limit on meshes. That matters only for a very large track.
- **Step 7, as built:** on Low, trees change to their simpler shapes at half the distance, a long lens refines them less, and bushes and ferns are gone (`Detail` in `game/view/src/all/woods.rs`). Of other cars, only the body throws a shadow, which one hardly sees. Medium and High draw as before. Trees still throw their shadows on Low, since the furthest map is the only one there beyond 8 m, and the shade on the road would go for 0.04 ms.
- **Speed on the RTX 2070,** at 1920x1080 on 2026-12-27, the middle one of three rounds in turns, with version aa7fed9. The slowest view is always "beside the forest", twelve cars through a long lens:

  | Cars and quality | Lap | Slowest view | Limit |
  |---|---|---|---|
  | Roadster, Low at 70% | 0.76 ms | 1.86 ms | |
  | Roadster, Medium | 1.57 ms | 4.59 ms | 5.5 ms |
  | GT3 car, Medium | 1.58 ms | 4.88 ms | 5.5 ms |
  | Touring car, Medium | 1.61 ms | 5.03 ms | 5.5 ms |
  | Roadster, High | 2.26 ms | 5.93 ms | |

  - **On Medium, that one view was over the limit of 4.5 ms** that [M2-LOOKS.md](M2-LOOKS.md) had, with all three cars and in every round. All other views take 3.7 ms at most. The owner raised the limit to 5.5 ms on 2026-12-27, rather than thin out the trees: 60 images a second leave 16.7 ms for each.
  - **What step 7 gained on Low:** that view takes 1.85 ms instead of 2.33 ms, measured in the same rounds with the version before and after. A lap takes the same.
  - The view "high" isn't in the table for Low, since it always draws at the high quality. Windows itself was about half busy during the measurement, for a reason that nobody looked for.
- **Reviewed** by an agent that hadn't worked on it. It found no mistake in what is drawn, but that no check would notice if the game forgot to tell the viewer its level. The picture "low" of `tools/looks` now stands in the forest among other cars, and notices it. **Known and left:** on Low, a tree's shadow changes its shape at about 60 m instead of 120, in a map whose texels are 40 cm wide.
- **Tried for Low and left out:** 2 instead of 4 samples per pixel save another 0.3 ms beside the forest, but edges and leaves would be coarser, which nobody has looked at, and the pipelines would have to be made anew at each change of quality. A scale of 60% saves 0.35 ms, and anybody can choose it. Leaving out the images of normals, simpler clouds or less ragged edges of materials saved hardly anything.
- **Step 1 stands alone.** It needs no decision but the look, and can go out by itself.
- **In parallel:** while step 2 is under way, one agent can already model trees and objects. After it, steps 3, 4 and 5 touch different files.
- **If only half gets done,** do 1 to 4. Step 5 can grow over many releases.

## 6. Risks

| Risk | Response |
|---|---|
| Step 2 changes `types`, so everything needs new proofs, and the Linux PC is out of reach | All changes to `types` in one go. The proofs join those that M3 to M5 owe. A new function in the backend raises the number that the verdict assumes from 22. |
| A plan for a GT3 car is being made, which touches the same files | Settle the vertices once for both, since the new car may want images too. |
| Leaves are slow where many lie behind each other, and Apple's cards work differently from others | Measure step 4 with one stretch of forest before all trees are made. A tester with a GTX 1650 or its like runs `--measure`. |
| All 24 pictures of `tools/looks` change several times, by 3 to 5 MB each time | Accept them once for each merge, as now |
| It looks like a mixture of styles halfway | No release between steps 3 and 4 |

## 7. Decisions

Made by the owner on 2026-12-26:

1. **The look:** B, believable. It takes back the decision of M2 for a style without photographic textures.
2. **The download** may grow from about 4 to 50 MB.
3. **The images:** CC0 scans by others are fine for surfaces, bark and leaves. A README names each one.

**Decided overnight, for the owner to confirm** (from 2026-12-27):

- **Trees through a long lens** get coarser than close ones from about 120 m on, in trackside cameras. Full detail there took 4 ms instead of 2.3.
- **Leaves don't shine,** also not in low sun. That made a lap a sixth faster, and in the pictures one hardly sees it.
- **The brands on the boards** are made up: Gummibert, Stehdichein, Schmierulin, Zapflust, Spritzig and Radio Waldkauz, beside Trailbrake and the track's own name. The owner chose the first three on 2026-12-27, after a search of the web found real companies with the names that were there before. No register of trademarks was searched.
- **Which wall is of what:** rails in the forest, tyres at the end of the braking zones, concrete in the stadium. A row in `falkenbruch.scene` changes it.
- **The start's lights** hang there and stay dark. To let them count down needs a signal from the race, which can come later.
- **The forest's floor** is brown with old leaves, and the road looks as before. Grass is a little less green than in step 3, which the owner had accepted.
- **People don't move,** and nobody walks beside the track.

**Out for now:** other hours and weather, wet roads, glow, temporal antialiasing, the track mirrored in the paint, working mirrors, bumps in the road, skid marks that stay.
