# VR: sitting in the car

Status: being built since 2026-12-28, after the owner's go-ahead. It is in `main` since that day, switched off at first. The owner has driven it with a Quest 3, and liked it. What comes next is a release with it, and then testers with other headsets. Section 9 has what was built differently from this plan of 2026-12-27, which four independent reviewers had checked.

## Overview

With a headset on, the player sits in the cockpit at real size and looks around by turning their head.

1. **The game talks to the headset through OpenXR,** the common interface of nearly all PC headsets. On the owner's PC that is WiVRn, which a Quest 3 connected to on 2026-12-28, with Khronos's sample program in it.
2. **The cockpit and the bonnet are in 3D. Everything else is on a big screen in a dark room:** the other cameras, watching a race, and loading. So every page works in VR.
3. **On the RTX 3080, speed should be enough.** Calculated from a mock-up, both eyes take it 4.4 ms on a lap at Medium, at 1.4 times the headset's resolution in each direction. A frame at 90 Hz has 11.1 ms, and WiVRn needs a part of that, which isn't measured yet.
4. **Comfort is the risk.** An even pace, a calm view over bumps and a button to centre the view are part of the first test version, not extras.
5. **A headset can fail at any moment,** so the game never waits for it without a limit, and goes on in the window if it is gone.
6. **It takes an agent about 7 hours,** and the owner three short tests. The first needs no new code. The second, in the car, comes after about 3 hours, since no agent can see whether it feels right.

Physics, network, recordings and files of cars and tracks stay as they are. Without VR, not a pixel changes, and nothing of OpenXR is loaded.

## 1. Where things stand

Read in the code at fe20993.

| | Now | For VR |
|---|---|---|
| Views | One camera for each image, and the mirror as a second view on top | Two eyes, 6 to 7 cm apart, each with a lens that isn't in the middle of its picture |
| Graphics device | The backend makes Vulkan's instance and device itself, once per process. If that fails, it is over for good. | The headset's software makes them, from our wishes. So VR has to be known at the start, and the way back to the monitor has to be inside that one start. |
| Pace | `tb_frame_wait` waits for the monitor, with a limit | The headset sets the pace, and says when the image will be seen |
| The loop | A track change or the end can come after the wait, and then nothing is drawn | Each wait needs its drawing, or else the next wait never ends |
| Movement | The picture is between the last two ticks, for the time when the game woke up | It has to be for the time when the headset shows it |
| Cockpit camera | Fixed to the car's body and tilted down by 5°. The head gives way to acceleration, and the view widens with speed. | The player's own head. Nothing else may move, tilt or widen the view. |
| Display and pages | Rectangles for a window of a given size | The same, on a pane in the car |
| Instruments in the cars | Painted on, without needles or numbers | The display stays necessary |
| Focus | The game pauses when its window loses it | What counts is whether the player wears the headset |

## 2. What the mock-up showed

A changed copy of the game drew what one eye sees: 110° wide and 96° high, from the driver's eyes. These angles are an assumption, and the headset will tell the real ones. The mock-up moves one ordinary camera aside. So it shows how far things shift between the eyes, but doesn't test lenses that are off the middle.

- **All three cabins hold up all round:** ahead, aside, and back over the shoulder, and in the roadster and the GT3 car also down to the pedals. The roofs of the GT3 car and the touring car are nearly black. There are no hands on the steering wheel, as in the cockpit camera today.
- **The dashboard moves between the eyes, and the horizon doesn't,** as it should.

**Time of the graphics card,** RTX 3080, for both eyes. It is calculated from one measured eye: twice the world, once the shadows and the display.

| | Medium, 2880x3088 for each eye | First round: Medium, 2064x2208, the Quest 3's panels | First round: High, 2880x3088 |
|---|---|---|---|
| Lap, median | 4.4 ms | 2.4 ms | 5.4 ms |
| Forest | 4.8 ms | 2.7 ms | 5.9 ms |
| On the grid | 5.3 ms | 3.1 ms | 6.2 ms |
| Slowest from the cockpit, in the pack | 5.9 ms | | |

A frame has 13.9 ms at 72 Hz, 11.1 at 90 and 8.3 at 120.

- **The first round is 6 to 9% too low.** Through a lens as wide as this, `woods.rs` changes trees to their simple shapes at half the usual distance. The first column has them as in the window, and VR has to have that too.
- **The larger size matters,** since the lenses stretch the middle of the picture. A headset's software usually asks for more than its panels have. WiVRn asks for 2476x2594, which is 28% fewer pixels than in the first column.
- **Not in these figures:** the work of WiVRn, which puts the image together and packs it into a video on the same graphics card, the picture in the window, and the slowest single images, which on a lap took up to three times the median while other programs ran.
- **The lists of what to draw** took 0.3 ms of the processor in the median and 0.9 ms in 99 of 100, on a PC under full load. Both eyes share one list.
- **A weaker card isn't measured.** Office One's RTX 2070 can tell, without a headset.

### What the headset said

On 2026-12-28, a Quest 3 over Wi-Fi with WiVRn 26.11, Khronos's `hello_xr` and two small programs of our own. The owner saw the cubes, with the hands in the right places.

| | |
|---|---|
| Size of each eye | 2476x2594 wished for, 4952x5188 at most |
| Rates | 72, 80, 90 and 120 Hz can be had. Which one it runs at isn't known: it said 0 before the session began, with nobody wearing it. |
| Colours | `R8G8B8A8_SRGB` and `B8G8R8A8_SRGB` among others, and depth as `D32_SFLOAT` |
| Video | Two streams of 1280x1344 at 24.6 Mbit/s each, probably one for each eye, and a small third one. So small text may be less sharp than the eyes' size promises. |

**Three things that the game must be ready for:**

- **`xrCreateInstance` can wait for ever.** WiVRn's service always runs on the owner's PC. No headset had connected since it started, and `hello_xr` hung until it was stopped. A stand-in for the service that never answers showed that this call is what waits. If the service can't be reached at all, the call fails at once.
- **"In use" can be untrue.** After the headset had disconnected, WiVRn's session lived on, here for more than two minutes. `hello_xr`, started then, got everything it asked for, and the state "in use", with no headset there. Only `XR_EXT_user_presence` told the truth, to a program of our own: nobody wears it.
- **The eyes can be nothing but zeros.** A small program asked `xrLocateViews` right after its session began, while nobody wore the headset. The call succeeded, but all angles and all four numbers of the rotation were 0. Whether that came from the headset or from asking so early isn't known, and the program didn't read the flags that say whether they count.

**Still open:** the angles of the eyes, the rate, how even it is, and how much of the graphics card WiVRn needs. The first test version writes them down.

The patches, the times and the pictures are in `~/.local/share/trailbrake-vr` on the owner's PC.

## 3. What the player gets

**Settings, Display: "VR headset", off or on.** It counts from the next start of the game, and the page says so. It is off at first and never switches itself on, since asking for a headset can start SteamVR. If a headset's software doesn't answer within 10 s, the game starts in the window, and `--no-vr` starts it without asking.

| | |
|---|---|
| In the car | Cockpit and bonnet, in 3D and at real size. The head moves freely, also while the game is paused. |
| Display | On a clear pane that stays with the driver's seat: gauges, map, radar, mirror, flags and messages, laid out as in a window of 1920x1080. The player can move the parts on it, in a layout for VR alone: see [DISPLAY.md](DISPLAY.md), section 3. Names above other cars are left out, since they would be at the wrong depth. |
| Pages | On the same pane, with the car around it. They work by gamepad, steering wheel, keys and mouse, whose pointer the game then draws itself. |
| On the big screen | The cameras behind and above the car, beside the track, watching a race or a server, another drive's car, and loading |
| "Centre the view" | A control as any other, so also for a button on the steering wheel, and a line on the VR page. V and the D-pad's lower key at first, which have other jobs only while one watches. It puts the eyes where the driver's are, whichever way the player sits. The game also does it when the first drive begins. |
| Headset taken off | The same as Escape: the page for the pause opens, the controls let go, and only the player goes on from there. Online, the car then rolls on without a driver, as it does now. |
| No headset there | The game starts as always, with a notice that says why. If the headset's software says yes but nobody has worn the headset yet, the window says "Put the headset on" and offers to go on without VR. |
| The window | What the left eye sees, cut to its shape, with the display and pages flat on top. While the big screen is on, just what is on that. It never holds the headset up: if the window isn't ready, that image is left out. |

**A page "VR" below Display** has these. They count at once.

| Setting | Range | At first |
|---|---|---|
| Movement of the view | Calm, with the car, level | Calm |
| Seat, up and down | -15 to 15 cm | 0 |
| Seat, forward and back | -20 to 20 cm | 0 |
| Size of the display | 50 to 150% | 100 |
| Distance of the display | 60 to 200 cm | 100 |
| Height of the display | -30 to 30 cm | 0, just above the dashboard |

- **"Calm" follows hills, banking and turns, but not the short jolts.** The seat turns with the car at once, and follows its nodding, rolling and heaving a little later. It is never more than 3° or 3 cm off, so the head can't get into the dashboard, and a rolling car takes the player along. After a reset, a recovery or a reload it begins anew. The car then moves a little around the player. [Meta's advice](https://developers.meta.com/vr/resources/locomotion-design-reduce-optic-flow/) names DiRT Rally as a good example of this.
- **"Level" keeps the horizon level,** as other games' "lock to horizon" does. It leaves out the short jolts like "Calm", and the car's nodding and rolling altogether, so the car tilts around the player on hills and banking. The view turns about the driver's eyes, which so stay where they are in the car. The display stays level too, and moves against the dashboard. From a tilt of 25° on, the view goes back to the car, and at 90° it is the car's, so that nothing jumps when the car rolls over.
- **"Resolution of the world"** counts for the eyes as for the window: a share of what the headset asks for.

**Out:** hands and the headset's own controllers, names above cars, instruments in the car that move, hiding the car's steering wheel, the camera behind the car in 3D, sound from a direction, headsets with four pictures or eye tracking, macOS, and a game that runs on the headset itself. Moving instruments would be the best next step, since the display could then shrink.

## 4. How it is built

### The way to the headset

- **OpenXR needs its loader,** a small library by Khronos that finds the headset's software. The backend loads it at run time, and only if VR is on. So the game still starts on a PC without it. The downloads for Windows and Linux bring it along, pinned by its hash and loaded by its full path. On Linux the system's own goes first. Its [licence is Apache 2.0 or MIT](https://github.com/KhronosGroup/OpenXR-SDK).
- **Vulkan through `XR_KHR_vulkan_enable2`.** The library of the installed WiVRn 26.11 names it. The headset's software says which graphics card to use and makes instance and device. The backend asks for the needed version first, checks both results of each call, and that this card can do all that the game needs, the window included.
- **A thread of its own calls `xrCreateInstance`,** since that can wait for ever, see section 2. After 10 s the game goes on in the window, with a notice to connect the headset first and start again. The thread is left as it is, and the loader stays loaded until the program ends. If its call still comes back, nobody uses the result. The 10 s are a guess, since starting SteamVR may take longer. A tester has to tell.
- **If anything there fails,** all of it, except what a hanging thread may still use, is taken down and made anew the usual way, within the same `tb_init`. The player gets the window and the reason.
- **All of it is in one new file, `backend/src/vr.c`.** It turns OpenXR's axes into ours, so nothing above it knows OpenXR. On macOS it only says that there is no VR.

| New in the interface | What it does |
|---|---|
| `TB_INIT_VR` | Asks for a headset at the start |
| `tb_vr_state` | How the headset is, why there is none, when the next image will be seen by the game's clock, and the size of the eyes |
| `tb_vr_eyes` | Places and angles of both eyes, from the centred seat, for that moment |
| `tb_vr_centre` | Centres the view |
| `Scene` | Two eyes, and place and size of the pane. `tb_draw_offscreen` draws both eyes beside each other, without OpenXR, so that tests, `tools/looks` and `--measure` need no headset. |

That makes 31 functions instead of 28, which `game/check.sh` counts.

### One frame

| Step | What happens |
|---|---|
| 1. `tb_frame_wait` | Reads the headset's news, and waits until it wants an image |
| 2. Input, car, pages | As now |
| 3. `tb_vr_eyes` | Where head and eyes will be when this image is seen, asked as late as possible |
| 4. `view` | One list for both eyes, relative to the middle between them |
| 5. `tb_frame_draw` | The shadows once, the world for each eye, the pane, and the window if it is ready |

**No wait is without a limit.**

- **A thread of its own calls `xrWaitFrame`,** since that has [no time limit](https://registry.khronos.org/OpenXR/specs/1.1/man/html/xrWaitFrame.html), and input and sound hang on the main thread. The specification allows it, and says that this call [never touches the graphics queue](https://registry.khronos.org/OpenXR/specs/1.1/man/html/XR_KHR_vulkan_enable-concurrency.html). At most one call is under way. All other calls, except `xrCreateInstance` at the start, stay on the main thread, which owns the queue.
- **`tb_frame_wait` waits for that thread for 0.1 s at most.** Then the game goes on without an image, and after 1 s it pauses.
- **If the thread never comes back,** the session is left as it is and the game goes on in the window. At the end, nothing that the thread may still use is freed, as `wheel.c` does with a motor that hangs.
- **Waiting for an image to draw into has the same limit.** If it isn't free by then, it stays ours for the next frame.

**Each frame that was begun is ended.** `vr.c` knows whether one is open. If the game waits again without having drawn, or the session ends, or drawing fails, it hands in an empty one first. Before it draws, it looks again whether the session still runs, since that can change after the wait.

**The states of the headset,** and what the game does:

| State | The game |
|---|---|
| None: VR is off, or can't be had | Plays in the window |
| Asleep | Pauses, and goes at the window's pace |
| Wakes up | Begins the session. The player goes on from the pause. |
| Runs, but nobody sees it | Pauses, and hands in empty frames |
| Seen, with a menu of its software in front | Pauses, but goes on drawing, and the head still moves |
| In use, and somebody wears it | Plays |
| In use, but nobody has worn it yet | Pauses, and the window offers to go on without VR. That does the same as when the headset is lost. |
| Wants to stop | Ends the session, and is asleep then |
| Lost, by itself or with its software | Pauses, frees the images of the eyes, and goes on in the window. It calls nothing of OpenXR any more, so VR comes back with the next start. If the graphics device is lost too, it saves and ends, as now. |
| The player ends the game from the headset | As when the window closes, so all is saved. Both at once are one end. |

"Taken off" comes from `XR_EXT_user_presence`, which WiVRn names. It decides, also while the session is "in use", since that can be untrue. Until it has said that somebody wears the headset, the headset counts as taken off. Where it is missing, or `supportsUserPresence` says that the headset can't tell, losing "in use" stands for it. The window's focus no longer pauses the game in VR, but still lets go of keys and mouse, and gamepads work without it.

### The time of the car

The picture must show the car where it is at an even pace of the headset's clock. If it is off by 1 ms, the road jumps by 5 cm at 200 km/h.

- **`session` keeps the last 16 ticks of all cars,** now 2, and gives the two around a wanted time, with the share between them. The own car, the others, their wheels, the ghost and the mirror all go by that already, so they stay together, and nothing has to be guessed ahead.
- **The wanted time is when the image will be seen, less a fixed lag.** The lag is what lies between waking up and being seen, and 3 ms more, so that these ticks are there. It adapts by 1 ms per second at most, and jumps only after a stall, a pause or a new session. Section 9 has how it follows. The car is thus shown about 3 ms later than now. The head isn't, since the headset predicts it.
- **The headset's time becomes the game's** by `XR_KHR_convert_timespec_time`, which WiVRn names, and its twin on Windows. Without it, VR is refused with a notice.
- **A paused car stands still,** and nothing is blended across a reset, as now.

### Where the head is

- **The place is OpenXR's "local" space,** made for sitting. Centring sets the game's own offset in place and direction only, so a head that nods stays nodding. If the player centres by the headset's own button, the game's offset goes.
- **The headset gets the eyes back exactly as it gave them,** for the same moment. Then it can correct for the last movement of the head.
- **If the headset doesn't know where it is,** the last known place counts, and centring waits. The flags of `xrLocateViews` tell, and a rotation whose four numbers are all 0, or four angles that are all 0, count as not known, whatever the flags say. Until a first place is known, the game hands in empty frames.
- **Nothing else moves the eyes:** no tilt, no sway, no wider view at speed, and no lift to 0.3 m above the ground, which would pull the eyes apart after a roll-over.

### Drawing

- **Two passes, one for each eye,** which share one set of images to draw into. Drawing both at once (multiview) would save time, but changes every pipeline, and the figures don't ask for it.
- **The number of pictures is a value, not a fixed two,** in `vr.c`, `tb_vr_eyes`, `Scene` and the backend's idea of a view. Only two are built. That keeps the way open for [four pictures with eye tracking](IDEAS.md#sharp-only-where-the-eye-looks-in-vr).
- **One lens with four sides decides what is in the list.** It holds what either eye sees, with half the distance between the eyes to spare, also if the eyes aren't parallel. [Triple screens](TRIPLE-SCREENS.md) need the same lens. The backend gets one idea of a view, for the eyes, the mirror and later the side monitors.
- **Haze and reflections go by each eye, shadows and grain by the middle.** The shaders now take them all from one place, so each eye's offset from the middle is taken off for the first two. Else reflections would seem painted on, or the asphalt's grain would differ between the eyes.
- **Things as near as 3 cm are drawn,** now 10, since a player can lean towards the dashboard. That is so in VR only.
- **The shadow maps go by the car's direction,** not the head's, and reach 100 m behind it, as with the mirror now. Else shadows would come and go as one looks around.
- **The pane is an image of its own,** which the headset's software lays over the world (a quad layer). So its text is as sharp as it can be, and stays still even if a frame is late. The rectangles already write the transparency that this needs. Where the mirror is, the pane has to be made solid, since leaves and glass write their own. The big screen is the same pane, larger, with today's whole picture on it.
- **The pane lies over everything,** also over a steering wheel that is nearer than it, and eyes can't join those two. So it begins above the dashboard. If that isn't enough in the first test, the backend draws it into the world instead, with some loss of sharpness.
- **The colours have two orders of bytes.** The pipelines go by the eyes', and the window gets one more pipeline if its own differs. It reads the finished image of the left eye before that is handed over.
- **Too little graphics memory** makes the eyes' images smaller first, and then lowers the quality. They need about 500 MB at 2880x3088, by calculation.

### Files

Paths are those of fe20993. The split of the game's code has moved some of them since, and new code goes into the packages below `game/src`, which gets a limit of 10,000 lines.

| File | Change |
|---|---|
| `backend/src/vr.c`, new; `api.c`, `tb_backend.h` | Loader, session, states, the waiting thread, images for the eyes and the pane, centring |
| `backend/src/gfx.c`, `gfx_device.c` | Instance, graphics card and device from the headset's software, and the way back |
| `backend/src/gfx_render.c`, `gfx_pipeline.c`, `gfx_quality.c`, `gfx_internal.h`, `shaders/light.glsl`, `mesh.frag`, `line.frag` | The world for each eye, the pane, the picture for the window, each eye's offset, less memory |
| `backend/src/gfx_swapchain.c`, `platform.c` | The window never waits, and gamepads work without its focus |
| `types/src/all/picture.rs`, `driver.rs` | `Eyes` and the pane in `Scene`. `Command::Centre`. |
| `backend/tb_backend/src/all.rs`, `ffi.rs`, `layout.rs`, `layout/layout.c` | The new functions and structs |
| `game/session/src/all.rt`, `all/clock.rs`, `others.rs` | The last 16 ticks, and the two around a time |
| `game/view/src/all/headset.rs`, new; `camera.rs`, `scenery.rs`, `woods.rs`, `shadows.rs`, `all.rs` | Seat, eyes, the lens with four sides, calm view, the trees' distances |
| `game/src/play.rs`, `painter.rs`, `game.rs`, `loading.rs`, `options.rs`, `measure.rs` | In the car or on the big screen, the pane's size in place of the window's, the pointer, `--measure` with two eyes, `--vr` and `--no-vr` |
| `game/input/src/all/controls.rs`, `devices.rs`; `game/wheel/desk`, `game/wheel/file` | The new control, also for a wheel's button, and no pause for the window's focus |
| `game/settings/src/all/table.rs`, `sheet.rs`, `file.rs`; a page "VR" | The settings above. The key for centring takes a free one if V is in use, as new controls do now. |
| `backend/tests/vr_runtime.c` and `vr_test.c`, new; `game/check/parts/vr.sh`, new; `game/check.sh`, `tools/offscreen` | See section 5 |
| `tools/windows/setup`, `build`; `tools/release/linux`, `stock-linux`, `stock-linux-inside`; `tools/macos/build` | OpenXR's headers for all of them, since they compile every file of the backend. The loader and its licence for Windows and Linux. |

## 5. How it is tested

**What the eyes see, without OpenXR,** through `tb_draw_offscreen`:

| Check | The mistake that it finds |
|---|---|
| Both eyes at one place, with today's lens, give today's bytes | A wrong matrix or light |
| A post at a known distance is as far apart in the two pictures as calculated | Eyes swapped, wrong scale, wrong axes |
| A turned and shifted head sees what a camera there sees | Axes and order of the turns |
| Nothing at the edge of either eye is missing, with four different angles for each eye, eyes that aren't parallel, and something close by | A shared lens that is too narrow |
| One more picture in `tools/looks`, with both eyes and the pane | Later changes that nobody looks at in VR |

**The time of the car** is a unit test in `session`: even steps although the game wakes at uneven times, all cars at one moment, and no blend across a pause or a reset.

**The loop and the failures, by a made-up headset.** `vr_runtime.c` is a small library that takes the place of the headset's software. The real loader finds it by `XR_RUNTIME_JSON`. It has only what `vr.c` calls. Told by a script, it refuses, sleeps, stops, vanishes or never answers.

- It covers each row of the table of states, and these: the game ends or changes the track after the wait, the second eye's image isn't free, the headset is lost while the window changes its size, the wait never comes back, `xrCreateInstance` never answers, and the session is "in use" while nobody wears the headset and the eyes are zeros.
- **Two checkers of Khronos look on.** They come with the package `openxr`, which is installed, and have to be switched on. One checks every value, the other the order of the calls, and whether the eyes were handed back as they were given. An error of either fails the check, as with the checker for Vulkan now.
- **It must not share our misreadings.** So Khronos's own sample program `hello_xr` has to run on it once, and the first test version writes down what the real WiVRn says, for the made-up one to repeat.
- The waiting thread also runs with the thread checker, as the wheels' do.

Before each check stays, its mistake is planted once. Together they should take less than 10 s.

**Agents stay away from the owner's headset.** `tools/offscreen` sets `XR_RUNTIME_JSON` to nothing, and `--measure`, `--looks`, `--script` and `--picture` ignore the setting and take VR only from `--vr`. Else an agent's run could reach the headset that the owner is wearing.

**With a headset, by the owner.** Only a person can judge size, comfort and whether text is easy to read. The tests need a quiet PC: agents' builds take the processor time that an even picture needs.

## 6. Steps and effort

The times are an agent's, on a PC that isn't busy, and estimates. They come from the mirror, which took about 100 minutes for 1,270 lines on the Mac, without the proofs and tests on Linux. This will be about 3,500 lines. The headset's software is new to us, so it could also take 10 hours. One agent, one branch, once the owner wants it built.

| Step | Work | Done when | Time |
|---|---|---|---|
| 0. **Does the headset answer?** Done on 2026-12-28. | Nothing new. The owner connected the headset, and `hello_xr`, which is installed, showed a few cubes. | WiVRn works, and section 2 has the sizes and colours | |
| 1. The way to the headset | Two eyes in the backend, then `vr.c` with states, limits and the thread, and a made-up headset that runs the loop | The checks of the eyes pass, a frame goes round, and all checkers are silent | 105 min |
| 2. The cockpit | `types`, `session`, `view`: ticks, seat, centring, calm view. The pane with display and pages, still without the mirror. A record of what the headset says, with the angles and the rate, of late images and of the longest wait. | The checks of the time and the edges pass | 75 min |
| 3. **First test version** | `tools/install-test` | The owner has driven, about 20 min: kerbs, banking, a reset, a look back, the headset off and on, and at the end the Wi-Fi off. Is the size right? Is it even? Can the text be read, and does the pane fit above the dashboard? | |
| 4. Pane and big screen | Mirror, pointer, the other cameras, loading, the window | Every page can be used, and a race can be driven and watched | 60 min |
| 5. Settings and failures | The page, the control, each row of the table of states | Its checks pass | 75 min |
| 6. Checks and measuring | Proofs, `ci.sh`, `game/check.sh`, `--measure` with two eyes, also on Office One | All pass, and the limits below hold | 60 min |
| 7. **Second test version** | `tools/install-test` | The owner has driven a race, about 20 min, and is content with the view over bumps and the display | |
| 8. Windows and the downloads | The loader, builds for Windows and Linux, a run without a headset on Office One | It starts there with VR on and off | 45 min |
| 9. Testers | A release, called an experiment, with a go-ahead of its own | Somebody has driven it with SteamVR, and somebody with Meta's software. The page names only what somebody has driven with. | |

After step 3 the work can stop at little cost, if it doesn't feel right.

**Limits** on the RTX 3080 at Medium with 2880x3088 for each eye: 7 ms of the graphics card at each place of `--measure`, with mirror, pane and window, and 1 ms of the processor for the lists in 99 of 100 frames on a quiet PC. That leaves 4 ms at 90 Hz. Whether this is enough for WiVRn, the count of late images in step 3 will tell. If it isn't, first what lies in the corners that no lens shows is left out (`XR_KHR_visibility_mask`), then the eyes get a smaller size, and only then both are drawn at once.

## 7. Decided by the owner on 2026-12-27

1. **The game may use OpenXR's loader.** It is loaded only with VR. The rule in [PLAN.md](PLAN.md), which allows only SDL3 and Vulkan, gets this exception when VR is built. The other way was a loader of our own, about 200 lines, which leaves out the add-ons that many sim racers use with OpenXR.
2. **VR is built after triple screens.** The owner said so on 2026-12-28, and gave the go-ahead once those were merged.
3. **Cockpit and bonnet are in 3D, and nothing else.** The camera behind the car would be little work, but it swings after the car, which makes more people sick.

The owner's tests settle the view over bumps and the place of the display.

## 8. What to know before

- **Not beside [triple screens](TRIPLE-SCREENS.md) or the split of the game's code.** All three change `game/src/play.rs`, `painter.rs` or the backend's drawing. Both are in `main` now, and VR is built on top of them.
- **Read the code again first.** This plan goes by fe20993.
- **It works on Windows with a headset,** as the owner said on 2026-12-29. Which headset and software that was isn't noted here. SteamVR, Meta's software and Virtual Desktop should all take Vulkan through OpenXR and tell the time as the game needs it, but only testers can say. Office One would need such software and the Quest 3 for a time, if the owner wants to try it there.
- **What stays usable once the headset's software is gone,** such as the graphics device that it made, only the test without Wi-Fi can tell. If it doesn't, the game saves and ends.
- **A start with VR can take seconds,** since it may start SteamVR first.
- **The code for the headset is C, so nothing about it is proved,** as with the rest of the backend. The proofs take its functions as safe for any arguments, so each one checks what it gets.
- **`types` changes,** so nearly every crate is proved again.

## 9. What was built differently

- **The names:** `types` has `Headset` in `Scene.headset`, with an `EyeView` for each eye. `session` keeps 24 ticks and not 16. The game's part is `game/src/headset.rs`, and its check `game/check/parts/headset.sh`, on the made-up headset of `backend/tests/vr_runtime.c`.
- **The lag of the car's time** also jumps after more than five pictures in a row that leave too little time. Following slowly, it left a race uneven for some frames.
- **The mirror, the big screen and the control for centring** came with step 2 already. Left for steps 4 and 5: the mouse's pointer on the pane, and the offer to go on without VR.
- **The page "Seat and display in VR"** came right after the owner's first drive on 2026-12-28, who liked it and asked for just that. It opens from Display once VR is on, and is the only page that leaves the display in sight. The display looks as large at any distance, so size and distance don't disturb each other.
- **Placing the map, the times and the gauges each by itself** came on 2026-12-29, on the one pane: see [DISPLAY.md](DISPLAY.md), section 3.
- **The first drive** with the Quest 3 ran at 90 Hz, with 15 of 7,156 pictures late. The graphics card took 3.5 ms in the median and 5.6 ms in 99 of 100. The car was off by 0.01 ms in the median, but by 2.6 ms in 99 of 100, which the made-up headset doesn't show. Most likely, the headset's software wakes the game several ms early now and then, and the latest tick wasn't there yet for such a picture. The made-up headset does the same since then, by 4 ms for one picture in 16, and was off by 1.9 ms too.
- **So the lag follows the longest times from waking to being seen,** not the usual ones: the second longest of each 128 pictures, over the last 4 to 6 s, and 2.5 ms more. It begins with 7 ms to spare. The made-up headset's car is off by 0.02 ms in 99 of 100 since then. The car is shown a few ms later for it, where the software is uneven, and the head isn't. The report says how much the time varies, and how often the lag was too short. In the owner's third drive with the Quest 3, the car was off by 0.11 ms in 99 of 100. WiVRn did wake the game a whole picture early at times, 53 ms ahead instead of 42.
- **After a loss,** Vulkan's device and instance are left to the end of the process, since what is left of the headset's software may still use them.
- **The setting shows in every build,** also in the one for macOS, which has no VR. There, a notice says that this version has none.
- **The loader for Linux is our own build of Khronos's source,** since there is none to download that is both current and runs on Ubuntu 22.04. `tools/openxr` gets both loaders and the headers, each file pinned by its hash, and the builds of the downloads call it.
- **Nobody tests the graphics card with a headset on,** since that test holds the pictures up.
- **On the made-up headset,** a race at 90 Hz and 1440x1544 for each eye took the RTX 3080 3.2 ms in the median, and the car was off by about 0.02 ms. The real one, which nobody wore, gave the game its device and the size of 2476x2594 without an error.
