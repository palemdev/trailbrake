# Mirror: what is behind the player

Status on 2026-12-26: the owner agreed to all three proposals in section 6. Steps 1 to 5 are built, for the owner to race with. Step 6 comes after that. `ci.sh` and the proofs haven't run, since they need the Linux PC.

## Overview

A rear-view mirror at the top in the middle of the screen shows the road behind the car, as a real picture and not as a drawing.

1. **It is a second, small view of the world,** drawn into the same image as the first one. That needs no new image on the graphics card, no new shader and no new pipeline.
2. **It is part of the display, not of the car's model.** So it looks the same in the cockpit, on the bonnet and from behind the car, and with any car that comes later.
3. **The radar gets smaller and moves below it.** Both want the same place today. The mirror shows who is coming, and the radar who is beside you.
4. **It costs time on the graphics card,** about 1 to 3 ms on the M1 Pro. So it is only there while other cars are, and it has a switch.

Physics, network, recordings and files of cars and tracks stay as they are.

## 1. Where things stand

Read in the code at eeb95cc, and tried with a changed copy that drew the view to the rear by itself. The two pictures were then laid over each other.

| | Now |
|---|---|
| Views | One camera for each image (`Scene`, `tb_frame_draw`). Pieces outside its picture are left out, unless they throw a shadow into it. |
| Top of the screen, in the middle | Starting lights from 24 to 84 down, or the gap to the ghost. The radar from 100 to 400. |
| Shadow maps | The large one is 400 m wide, with its middle 165 m ahead of the camera. So it ends 35 m behind. |
| The car's own mirrors | Two on the doors, which reflect only the sky. There is none in the middle. |
| Flipped pictures | No triangle is left out for facing away, and the shader finds a surface's side in a way that a flip doesn't change |

**Time for the view to the rear alone,** at 640x160 on the M1 Pro. Many other programs ran at the same time, so this is only a rough guide.

| | Medium | Low |
|---|---|---|
| Lap without others, median | 1.1 ms | 1.1 ms |
| Four cars behind | 1.9 ms | 1.6 ms |
| Eleven cars close behind | 3.0 ms | 2.0 ms |
| For comparison: today's whole image at 1920x1080, lap, median | 4.8 to 5.6 ms | 4.5 to 5.1 ms |

Nobody has measured it on an RTX card.

## 2. What the player sees

In units of the design, which are pixels in a window 1080 high.

| | |
|---|---|
| Place | In the middle, from 24 to 154 down, 520 wide, with a dark frame 3 thick |
| View | 60° wide and about 16° high, from the middle of the car at the height of the driver's eyes. It leans with the body. |
| Left and right | As in a real mirror: a car on your left is on the left |
| The player's own car | Not in it, so nothing is in the way. Its shadow on the road stays. |
| Shown | While you drive or watch a race or a server with other cars on the track. Not on pages, in the pause, for a camera beside the track, or from above. |
| Switch | "Show the mirror" under Settings, Display, below the radar. On at first. |

How it gets on with the rest of the display:

| With | Rule |
|---|---|
| Radar | From 162 to 400 down, so its radius is 119 instead of 150. It keeps its present size if the mirror is switched off or has no room. |
| Starting lights and "GO" | They stay where they are, in the mirror's place. The mirror comes 1.5 s after the start. The radar is in its lower place from the beginning, so it doesn't jump. |
| Gap to the ghost | Never at the same time, since a ghost only drives where no other cars are |
| A notice, "Engine stalled" | Below the mirror. A notice may cover the front of the radar, as now. |
| Names above cars, on a server | Left out where they would lie over the mirror. There are none in it. |
| Narrow windows | The mirror shrinks between the panels. Where less than 320 is left for its width, there is none. |

**Out:** mirrors on the doors that work, looking back with a button, moving or resizing the mirror, and a mirror in the car's model.

These sizes are starting values. The first test version decides.

## 3. How it is built

**In each frame:** `hud` says where the mirror's picture goes, `view` makes its camera and its own list of things to draw, and `backend` draws it after the world and before the display.

- **In the same pass as the world.** The backend clears the mirror's rectangle, limits drawing to it, and draws the second list with the second camera. So it is as smooth at the edges as the world, and no image has to follow the window's size. The price: at a scale of 70% the mirror is less sharp too. If the owner finds it too blurry, it gets an image of its own, with a full size at every scale, but also with new cases for lack of memory.
- **Flipped by its matrix.** What is left out is decided before the flip.
- **Its own light block.** Haze and reflections go by the camera's place, so the second view needs a second block and descriptor set for each frame.
- **The same shadow maps,** not drawn again. While there is a mirror, the middle of the large one moves from 165 to 100 m ahead, so it covers 100 m behind and 300 m ahead. Without that, shadows would end 35 m behind the car. The mock-up doesn't show this, since its shadows went with the view to the rear.
- **Less detail.** Other cars lose their cabin beyond 15 m instead of 40, since they are less than half as large in the mirror.

| File | Change |
|---|---|
| `types/src/all/picture.rs`, `backend/include/tb_backend.h` | `Mirror`: a `Camera` and its rectangle in pixels, where a width of 0 means none. `Scene` gets it and its draws. |
| `backend/tb_backend/src/all.rs`, `ffi.rs`, `layout.rs`, `layout/layout.c` | The same in the two drawing functions. There are still 22 functions. |
| `backend/src/api.c`, `gfx_render.c`, `gfx_pipeline.c`, `gfx_internal.h` | Checks of the new arguments, the second block, the second view |
| `game/view/src/all/mirror.rs`, new; `all.rs`, `camera.rs`, `others.rs`, `shadows.rs` | `Viewer::set_mirror` with a size, the camera to the rear, and its draws in `Picture` |
| `game/hud/src/all/mirror.rs`, new; `all.rs`, `radar.rs`, `tags.rs` | The place, the frame, and the rules above |
| `game/src/painter.rs`, `game.rs`, `play.rs`, `stage.rs` | When there is one, and handing it over |
| `game/settings/src/all/table.rs` | `Setting::Mirror`, after `Radar`, `mirror = on` in the file |
| `game/src/looks.rs` | One more picture, with cars behind and the mirror |

## 4. Steps

One agent, on this branch. Each step ends with `tools/macos/check`.

| Step | Work | Done when |
|---|---|---|
| 1. A second view | `types`, `backend` | Tests: a plate on the left is on the left; nothing is drawn outside the rectangle, also at 50 and 70%; a scene without a mirror gives today's bytes; bad sizes, handles and numbers are refused; Vulkan's checker is silent |
| 2. What it shows | `game/view` | Tests: a car behind on the left is on the left, with the car level, on a slope and on its roof; the player's car isn't in it; shadows of the main view change only beyond 300 m |
| 3. In the display | `game/hud`, `game/settings`, `game/src` | Tests: nothing overlaps in any size of window, in a race, on a server, at the lights and with a notice; the switch is saved. Pictures of a race from the cameras, drawn without a window. |
| 4. Measure | `--measure` with and without the mirror, one after the other, while the Mac is idle | Within the limits below |
| 5. **Test version** | `tools/macos/install-test Mirror` | The owner has raced with it |
| 6. Finish | Sizes as the owner wants them, the new reference picture, `NEWS.md`, and the places in `M4-OPPONENTS.md`, `M2-LOOKS.md` and `RADAR.md` that leave mirrors out | Merged |

**Limits** for what the mirror adds, on the M1 Pro at 1920x1080 on Medium: 1.5 ms in a lap, and 3 ms with eleven cars close behind. If it is more, first leave out the small parts of cars sooner, then small things far away, then the grain on the ground.

**Measured on 2026-12-26,** in the same build with and without the mirror. Other programs used the graphics card as well, so single runs differ by about 1 ms. Time for the world, median over a lap at 1920x1080 on Medium:

| | With | Without |
|---|---|---|
| One car close behind, four runs each | 4.4 to 6.4 ms | 4.0 to 5.0 ms |
| Eleven cars close behind, two runs each | 5.3 ms | 4.0 to 4.1 ms |

So it adds about 1.2 ms with eleven cars. With one car the four pairs differ by -0.4 to 2.4 ms, which says too little about the limit of 1.5 ms. That has to be measured again on an idle Mac.

**To try in step 5:** a race from the front of the grid, in the cockpit and from behind the car. Do you see early enough who attacks, and on which side? Is the mirror large enough, or in the way? Is the smaller radar still easy to read? Does the game stay smooth with 11 opponents?

## 5. What to know before

- **`t3/increase-track-visual-fidelity` changes the same parts.** Its first step only touches shaders and the sky, which doesn't matter here. Its second one rebuilds `backend`, `types` and the scenery, so the mirror should be merged before that begins. Better trees will also cost twice where the mirror shows them.
- **The test version can't join the owner's server,** which needs the same version. Racing the computer is enough.
- **Owed on the Linux PC,** as for the radar: `ci.sh`, the proofs, and the tests `gfx_fault` and `gfx_window`, which don't run on the Mac. This change is larger there than the radar was, since it changes `types`, and with it every crate is proved again.

## 6. Decisions

| | Proposal | Other way |
|---|---|---|
| 1. When is it there? | Only while other cars are on the track. Alone, it would show an empty road and cost time. | Always |
| 2. In which cameras? | Cockpit, bonnet and behind the car | Only cockpit and bonnet, which is more realistic. From behind the car, one sees a little of what is near anyway. |
| 3. On or off at first? | On, as the radar. Whoever has a slow PC can switch it off. | Off with the low quality, on otherwise |
