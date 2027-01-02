# Triple screens: one monitor in front and one on each side

Status: part 1 is in `main` since 2026-12-28, by the owner's yes and without a test version, since there was nobody with three monitors then. It was an experiment until the owner said on 2026-12-31 that it has been checked and is fine. Part 2 isn't begun. The plan is of 2026-12-27, and four independent reviewers had checked it. The owner had the work begin on 2026-12-28, before a tester was found. For the other two decisions in section 7, it follows the proposals until the owner says otherwise.

What is in the program now, and what was measured, is in section 8.

## Overview

With three monitors around the driver, the side ones show what is beside the car, in the right perspective for where they stand.

1. **Three pictures of the world in one window.** Each monitor gets a camera of its own, all from the same place. The mirror has already brought a second view into the picture, so the backend needs little that is new.
2. **It goes by the real monitors.** The player enters their width, frame, distance and angle. From the driver's seat, the picture then runs on from one monitor to the next.
3. **Display and pages stay on the middle monitor.**
4. **It comes in two parts.** The first draws the three pictures. That is enough with NVIDIA Surround, AMD Eyefinity, or a window that the player pulls across the monitors. The second lets the game cover three monitors on Windows by itself, and waits for somebody who can try it.
5. **The first part takes an agent 3 to 4 hours,** with its checks, and the owner a short test. The second takes about 2 hours more. What is missing is somebody with three monitors, so finding them comes first.

Physics, network, recordings and files of cars and tracks stay as they are. With one monitor, not a pixel changes.

## 1. Where things stand

Read in the code at c3909df.

| | Now |
|---|---|
| Views | One camera for the whole window, and the mirror as a second view on top of it |
| A window across three monitors | Works, since the window can be pulled to any size, but looks wrong. From a shape of 2.6:1 on, the lens cuts off top and bottom, so at 5760x1080 one sees half as much of the height as usual. What is at the sides is stretched. |
| Display | Its gauges are in the corners of the window, so on the outer monitors. The start page is on the left one. |
| Fullscreen | Covers one monitor. With Surround or Eyefinity, the three are one for the game. |
| Angle of view | Fixed for each camera: 56° to 64° high in the cockpit, more at speed. No setting changes it. |

## 2. What the mock-up showed

Three separate images of 1920x1080 for each place, with the sides turned in by 50°, on the RTX 3080 at Medium, without display and mirror.

- **It fits together.** Edges of the road, fences and the car run on across all three pictures, in the cockpit, on the bonnet and from behind the car.
- **The cabins of the roadster and the GT3 car are good enough to look at sideways,** as far as 95° to each side. The touring car had no model yet.
- **It costs little on this graphics card.** The shadow maps are drawn once for all three.

| Place | Shadows | Left, middle, right | All three | Middle alone |
|---|---|---|---|---|
| Cockpit at the start | 0.17 ms | 0.48, 0.66, 0.67 ms | 2.0 ms | 0.8 ms |
| Eleven cars close by | 0.52 ms | 0.55, 0.73, 0.65 ms | 2.4 ms | 1.3 ms |
| Forest | 0.19 ms | 0.87, 1.02, 0.99 ms | 3.1 ms | 1.2 ms |

"All three" is the sum of the parts, not one measured image. The shadows in the forest will cost more, about 0.3 ms: the narrower angle of view switched on the simple shadows meant for cameras beside the track.

- **Making the lists of what to draw** took 1.8 ms of the processor's time for all three pictures in the forest, on a PC under full load. The mock-up went through all the trees three times. It has to be measured again on a quiet PC.
- **An M1 Pro would only just do it.** It takes 4.8 to 5.6 ms for one picture ([MIRROR.md](MIRROR.md)), so 12 to 16 ms for three is an estimate that nobody has measured. The scale of 70% helps there.
- **One window can lie across three monitors on Wayland,** tried with today's game on the invisible desktop with two more made-up monitors. Vulkan's checker found nothing, and the frames came every 16.8 ms in the median. Whether each monitor showed every frame wasn't measured. The compositor has to put the window there, since Wayland lets no program choose its place.

The patch, the times and a picture are in `~/.local/share/trailbrake-triple-screens` on the owner's PC.

## 3. What the player gets

**Settings, Display: "Monitors", one or three.** With three, a page of its own has the measures. The world stays in sight and undimmed behind it, seen from the cockpit, so one sees at once what each does.

| Setting | Range | At first |
|---|---|---|
| Width of a monitor's picture | 30 to 150 cm | 60, which is 27 inches |
| Frame at one edge | 0 to 50 mm | 10 |
| From the eyes to the middle monitor | 30 to 200 cm | 65 |
| Angle of the side monitors | 0 to 90° | 45 |
| View | 50 to 100% | 100, which is as real **[Decision 3]** |

The picture's height follows from the window. The page says what the measures assume: three equal, flat monitors at the same height, whose frames touch, with the driver in front of the middle. It also says to switch off the frame correction of Surround or Eyefinity, or else the frames count twice and the window isn't cut at the monitors' edges.

- **As real means less height.** At 65 cm, a monitor of 27 inches is 29° high, but the cockpit now shows 56°. So one sees no steering wheel, and all looks larger and slower. That is how sims do it, and it is what makes distances and speed feel right.
- **"View" widens it, at a price.** At 60% it shows 47° and the dashboard, as if one sat closer. The pictures still join at the frames, but from the real seat, lines bend there, and more so with a larger angle. That is so with every picture that isn't as real.
- **With one monitor,** since 2027-01-02, the player sets the cockpit's field of view from 30 to 90° high under Settings, Display, "View from the cockpit", and moves the seat. The seat counts with three monitors too. A tester had asked for both.
- **The measures count in the cockpit and on the bonnet.** There the view no longer widens with speed. Every other camera keeps its own angle for the middle monitor, and the sides follow from it.
- **No picture looks further round than 120°.** At the first settings the sides end at 74°, and with large monitors close by at about 100°. Only a small "View" or odd measures lead beyond 120°. Then the game turns the sides in less, and the page says so. The eyes also count as no nearer than 0.4 times the width, and the page says that too.
- **Display, mirror, radar, pages, notices and the graphics for viewers** are on the middle monitor, at the size that they have on one. When a page dims the world, it dims the sides too.
- **Fullscreen** covers all three monitors with Surround or Eyefinity, as now. From part 2 on, it also does on Windows without them.

**Out:** monitors of different sizes, monitors above each other, curved monitors, gauges and names above cars on the side monitors, and an angle of view to choose with one monitor. With `--picture` and `--film`, the game draws as with one monitor. Gauges on the inner edges of the side monitors can be a later step, once somebody has driven with it.

## 4. How it is built

### Part 1: three pictures

**The geometry,** in one unit. The middle picture is `w` wide, its frame `b`, the eye `d` away, which is the distance times "View", and the side turned in by `A`.

- The side's plane is `D = (w/2 + b) sin A + d cos A` away from the eye.
- From the foot of that line, its picture begins at `(w/2 + b) cos A - d sin A + b` and is `w` wide.
- So its lens isn't in the middle of its picture. `Lens` gets such a shift, and `scenery::is_seen` leaves out by four sides instead of two pairs. What is too small to see goes by the depth ahead and not by the distance, or else too much is missing at the outer edges.
- For cameras without measures, `d` follows from the middle's lens: `w/2` times its `across`.
- Now nothing nearer than 10 cm along the camera's axis is drawn. At the edge of a picture that is far off its axis, this would cut things off much further away. So each picture gets a nearer limit that suits its edges. The depth is a float that is 1 at the limit and 0 far away, so this costs no precision.

**The lists are made in one walk.** For each tree, car and piece, `view` works out distance, detail and shadows once, with the middle's lens. Then it goes into the list of each picture that shows it.

- A tree or car across a frame has the same shape on both monitors. With a lens for each picture, it wouldn't.
- The sides must not take the mirror's way, where `shadows: None` also means less detail: cars there lose their cabin beyond 15 m.
- The simple shadows of trees for a long lens are for cameras beside the track. The rule has to go by the camera's kind, since the real view of a monitor at 65 cm is narrow enough to set it off.

**One light for all three,** since they are at the same place: the same shadow maps and dark places below cars. Cars beside the player already count for both, seen or not. The largest shadow map stays where it is. It ends 35 m behind the car, which only sides beyond 100° would show.

**The backend cuts the image it really got into three.** The two edges between the pictures are rounded to whole pixels, so widths that three doesn't divide work too, and nothing overlaps. The game doesn't send rectangles for the sides, so none can be out of date after a resize. Places of quads and of the mirror count from the middle picture's corner, and the backend moves them there. So the game lays out display and pages for one monitor, and the dark background of a page reaches over the sides.

| File | Change |
|---|---|
| `types/src/all/picture.rs`, `backend/include/tb_backend.h` | `Side`: a matrix, and how many of `side_draws` are its. `Scene` gets none or two sides. |
| `backend/tb_backend/src/all.rs`, `ffi.rs`, `layout.rs`, `layout/layout.c` | The same in the two drawing functions. A struct that goes to C can't hold a list, so the draws are a list beside it, as with the mirror. |
| `backend/src/api.c`, `gfx_render.c`, `gfx_internal.h`, `backend/shaders/quad.vert` | Checks of the new arguments, the three areas, the sides drawn before the mirror, and an offset for quads. No new pipeline or image. |
| `game/view/src/all/screens.rs`, new; `all.rs`, `camera.rs`, `scenery.rs`, `woods.rs`, `others.rs`, `ground.rs` | The geometry above, the shifted lens, and the walk for all pictures. The lines on the plane without a track cover the sides too. The camera's springs move once in each frame. |
| `game/src/painter.rs`, `play.rs`, `loading.rs`, `game/menu/src/all/drawing.rs` | Display and pages get the middle monitor's size, the dark background the whole window's. The pointer's place moves by the middle's edge, in one place. Its steps don't, since they steer. |
| `game/settings/src/all/table.rs`, `sheet.rs`, `file.rs` | The settings above, and a range with a unit such as cm |
| `game/src/screens/monitors.rs`, new; `screens.rs` | The page, also among those that may be open above the start screen |
| `game/src/options.rs`, `measure.rs`, `stage.rs`, `looks.rs` | `--measure` with three pictures, with the processor's time for the lists, and one more picture for `tools/looks`, 960x180 |
| `game/hud/lab`, `game/menu/lab`, `game/view/lab`, `spikes/s1`, `backend/tests` | They fill in a `Scene` or call the drawing functions |

### Part 2: across three monitors on Windows [Decision 1]

`tb_window_set_fullscreen` can then also cover a row: a window without a border over three monitors that are beside each other, with the same resolution, scale and refresh rate. The game's one yes or no becomes three states, and a change between them takes time. What the player wants, what is under way and what the window really is are kept apart.

| Change | How | If it doesn't work |
|---|---|---|
| Window to three | Remember place, size and border. Take away the border and the limits for the size, and place it in the desktop's coordinates, where the left monitor can be below 0. | Back to what was remembered, with one notice |
| One monitor to three | Leave SDL's fullscreen first and wait for its event. That event must not change the setting. | A window |
| Three to window | Give back place, size and border | |
| F11 while a change is under way | The last wish counts, once the change is over | |
| Start with three | The window opens on one monitor, then goes to three | One monitor |
| A monitor is gone, or has another resolution | Cover one. The setting and the measures stay. | |
| Minimised | Check nothing until it is back | |

SDL sends no event for a window without a border. So the backend compares the place and size of the window and of Vulkan's image with the row, and only then says that it is there. A row that can't be reached after a second counts as failed.

| File | Change |
|---|---|
| `backend/src/platform.c`, `api.c`, `tb_backend.h` | The search for the row, the changes above, SDL's events about monitors, and `TB_EVENT_FULLSCREEN` with three values |
| `game/src/game.rs`, `play.rs` | The setting as a wish, and the answer of the window system |

- **On Wayland,** a rule in the compositor's settings can place the window, with Fullscreen off in the game. The notes for players would show one. Hyprland still has to be tried.
- **On macOS,** a window can't cross monitors unless the player switches off that each has its own space. This isn't tried. Part 2 leaves the Mac out.
- **Without Surround, frames may not follow a monitor's changing refresh rate.** iRacing's help says that NVIDIA doesn't officially support G-SYNC on several monitors without it, and that [a window across all three is usually the easiest way](https://support.iracing.com/support/solutions/articles/31000171395-setting-up-three-monitors) all the same. The game's own pace goes by the refresh rate of one monitor, the one that SDL names for the window.

### Not planned: a window for each monitor

It would work everywhere without a rule or Surround, but it needs three swapchains that keep the same pace. `gfx_swapchain.c` and its tests of faults are the most delicate part of the backend. Only worth it if somebody on Linux or a Mac needs it. I expect it to double the effort.

## 5. Steps and effort

The times are an agent's, on a PC that isn't busy, and estimates. The mirror touched the same parts: 1,270 new lines in 48 files took about 100 minutes on the Mac, but the proofs and the tests that only run on Linux came on top.

**Part 1,** one agent on one branch, merged by itself:

| Step | Work | Done when | Time |
|---|---|---|---|
| 1. **Somebody with three monitors [Decision 2]** | Ask the testers on Discord. They pull today's game across their monitors and say whether it runs evenly, tears, or has the title bar or taskbar in the way. That costs nothing and tells whether part 2 is needed. | One has answered, best on Windows | |
| 2. Sides in the backend | `types`, `backend` | Tests: the three areas fill the image without a gap, also at 50 and 70%, and at widths that three doesn't divide; quads and mirror are in the middle; a scene without sides gives today's bytes; bad handles and numbers are refused; Vulkan's checker is silent | 45 min |
| 3. What they show | `game/view` | Tests: with an angle and frame of 0, the three pictures are those of one wide camera; a point on the edge between two monitors is at the same height on both, for several angles and distances; nothing that shows is left out, also small things at the outer edge and things close to the eye; a tree across a frame has one shape. Each car's cabin has been looked at up to 120°, or the limit is lower. | 60 min |
| 4. Display and pages | `game/src`, `game/menu` | Tests: nothing of them leaves the middle monitor except the dark background; a click lands where the pointer is, also when dragged off the middle; a resize ends nothing | 30 min |
| 5. Settings | `game/settings`, the page | Tests: saved, read again, bad numbers refused, and the limit of 120° | 30 min |
| 6. Checks and measuring | Proofs, `ci.sh`, `game/check.sh`, `--measure` with one and three | All pass, and the limits below hold | 60 min |
| 7. **Test version** | `tools/install-test` | The owner has tried it in a wide window on one monitor, about 15 min | |
| 8. **On three monitors** | A build for Windows, called an experiment | The tester has driven it, with Surround or in a window pulled across | |

**Part 2 [Decision 1],** later and merged by itself, about 2 hours and as many rounds with the tester as it takes:

| Step | Work | Done when |
|---|---|---|
| 9. Which monitors are a row | `backend/src/platform.c` | Tests in `platform_test.c` with made-up monitors: in a row, one too low, of another size, scale or refresh rate, left of 0, two or four of them |
| 10. The changes of the table above | The backend and `game/src` | Tests of the states without a window, with late, missing and refused answers |
| 11. On real Windows | A build for the tester | They have gone through each row of that table |

`game/check/parts/fullscreen.sh` can't test part 2. Its desktop is a Wayland one, where the game can't place its window. The Windows PC could, with made-up monitors, but that needs a driver there and so the owner's go-ahead.

**Limits** at Medium on the RTX 3080, with three times 1920x1080, display and mirror included: 5 ms of the graphics card at each of the places of `--measure`, and 2 ms of the processor for all lists, on a quiet PC. If it is more, small things far away go first, on all three alike, so that nothing ends at a frame.

**The new checks** are one more picture in `tools/looks`, and tests in packages that have some. Together they should take less than 10 s.

## 6. What to know before

- **Nobody here can test it for real.** The owner's PC has one monitor of 3440x1440, and the Windows PC has none. Whether the angles feel right, and whether Windows keeps three monitors in step, needs somebody with such a rig.
- **Memory:** smooth edges and depth take 200 MB at 5760x1080 and 350 MB at 7680x1440, by calculation. With 3440x1440 it is 160 MB. The window's own images come on top. If it doesn't fit, the quality falls by itself, as now, but a card with little memory may fail even at Low.
- **Three 4K monitors** are 11520 wide. A window may be that wide, but an image without a window ends at 8192, so tests and measurements can't cover it.
- **A plan to split the game's code** is being written on the branch `split-game-plan`. Both would change `game/src`, so they should come one after the other.
- **`types` changes,** so nearly every crate is proved again.

## 7. Decisions

| | Proposal | Other way |
|---|---|---|
| 1. How much? | Part 1 now, and part 2 once a tester on Windows needs it and can try it. Until then, players use Surround, Eyefinity or a window pulled across. | Both at once. Everybody on Windows gets it without setting anything up, but that code first runs on a stranger's PC. |
| 2. When does the work begin? | Once somebody with three monitors has answered. Nobody else can say whether it feels right. | Now, and release it as an experiment |
| 3. The view at first | As real, as other sims do it, with "View" to widen it | 60%, which shows the dashboard as today, but bends lines at the frames |

## 8. What was built

- **To use it:** Settings, Display, "Monitors: Three". Below that, "Measures of the monitors" opens the page. The window has to lie across all three monitors, with Surround or Eyefinity, or pulled there.
- **Measured** on the RTX 3080 at Medium with 5760x1080, by `--measure --size 5760x1080 --three`, on 2026-12-28. The worst place is a camera beside the forest, with a long lens. The measures were those that the settings begin with.

| | One monitor | Three | Limit |
|---|---|---|---|
| Graphics card, over a lap, median | 0.76 ms | 1.85 ms | |
| Graphics card, worst place, median | 2.30 ms | 4.18 ms | 5 ms |
| Graphics card, from the cockpit among eleven cars | 1.44 ms | 2.67 ms | 5 ms |
| Processor for the lists and the display, worst place, median | 0.59 ms | 0.74 ms | 2 ms |

- **With one monitor,** 20 pictures of the GT3 and the touring car are the same to the last bit as before the change, and those of `tools/looks` show no difference.
- **The cabins** of all three cars were looked at up to 120° to each side, and nothing is missing there.
- **Checks:** the part `monitors` of `game/check.sh` takes 9 s beside the others, and `tools/looks` has the picture `three`.
- **Not tried by anybody:** real monitors, Surround, Eyefinity, and Windows.
