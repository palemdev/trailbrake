# A track that looks real

Status: approved by the owner on 2026-12-26, with the decisions in section 7. Step 1 is built, and waits for the owner's look. Its proofs are still to run, since they need the Linux PC.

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
| Seeing the track | Kerbs, boards and braking points stay as clear as now | Less drama: no deep shadows on the track, no sun in the driver's eyes, no wild colours behind boards |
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

If a limit is missed, the trees' distances shrink first, then their shadows in the far map, then the filtering.

**Low** keeps the images at half their size, since they cost little, and has fewer trees and no undergrowth. "Automatic" picks Low at 70% on this Mac, so the owner has to choose Medium to judge a test version.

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

**Out for now:** other hours and weather, wet roads, glow, temporal antialiasing, the track mirrored in the paint, working mirrors, bumps in the road, skid marks that stay.
