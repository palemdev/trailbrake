# macOS

The game for a Mac with Apple's own processors. It is the same source, compiled by stock Rust and Clang, as for [Windows](WINDOWS.md). Rattle has no target for macOS, so **this build has no proof of memory safety**. Linux keeps them.

| Command | What it does |
|---|---|
| `tools/macos/setup` | Gets what the build needs, once per Mac: SDL, MoltenVK, Vulkan's headers, `glslc` and `rsvg-convert` by Homebrew, and Rust 1.100.1 by rustup |
| `tools/macos/build` | Makes `target/macos/Trailbrake.app` in about 20 seconds |
| `tools/macos/check` | Drives off the screen, goes through the pages of a race, compares the pictures and the simulation with those of Linux, provokes four failures, and runs the tests of every crate |
| `tools/macos/install-test Radar` | Installs the checkout for the owner to test as "Trailbrake Test Radar", an app of its own with a blue icon. Say in one or two words what is to be tested. |
| `tools/macos/check --validation` | Runs the graphics under Vulkan's own checker, which it fetches into `target/` |

Neither check opens a window or plays a sound: SDL's `offscreen` driver takes the place of `tools/offscreen`. Never start the app itself without the owner's word.

## What differs from Linux

- **Graphics:** macOS has no Vulkan. MoltenVK translates it to Metal, and the game links with it directly, without Vulkan's loader. A copy of it and of SDL is in the app.
- **The thread of the car** is a real-time one. macOS lets the sleeps of other threads run over: in a trial on an M1 Pro, 1 in 100 was 1.7 to 3.4 ms late, and as a real-time thread 0.04 ms. `tools/macos/realtime.py` adds the call to the copy of `game/session` that stock Rust compiles, so the source that Rattle proves is as it was.
- **The app's program** is `tools/macos/launcher.c`. It becomes the game, and leaves a second process behind that shows a message if the game fails.
- **Files:** settings, recordings and `log.txt` are in `~/Library/Application Support/Trailbrake`. The log of the time before is `log-before.txt`. Test versions share the folder `Trailbrake Test` beside it.
- **Made-up keys:** `tools/macos/hands.c` presses them for the check, as `game/hands.c` does on Linux.
- **F11** shows the desktop on macOS. Fullscreen is in the settings too, under "Display".

## Results on 2026-12-24

On a MacBook Pro with an M1 Pro and macOS 26.7:

| Check | Result |
|---|---|
| The simulation | The reference drives of Linux, to the last bit |
| The 22 pictures of that day | None off by more than 0.91 of 255 in any square, where 2 is allowed |
| A scripted drive, off the screen | No dropped ticks, and the car within 0.1 ms of where it should be in 99 of 100 frames |
| Graphics card at 1920 by 1080, medium | 4.1 ms for an image |
| At 3456 by 2234, medium | 11.6 ms, and 8.1 ms at a scale of 80% |
| A real window, fullscreen, sound, gamepad | Not tested |

"Automatic" quality is low at 70% here, as on every graphics card without memory of its own. This one can do more.

## A download for others

The owner decided on 2026-12-31 to offer one on itch.io, after a no on 2026-12-25, without Apple's check. `tools/publish` uploads it with `--mac-only` or `--from-mac`, as [ITCH.md](ITCH.md) says.

What `tools/macos/build` makes is signed for that Mac only, and needs its version of macOS or a newer one. `tools/release/macos` makes the app for others:

- `build` takes SDL's own release instead of Homebrew's, and sets macOS 12 as the oldest system. It checks that no part needs a newer one. Then `tools/macos/check` can try the app.
- `sign` signs it with the owner's "Developer ID Application" certificate, sends it to Apple for its automatic check, attaches the answer, and puts `target/release/macos/Trailbrake` together. `sign --without-apple` leaves Apple out, which is how it goes out for now.

It has only run on macOS 26 so far. That it starts on macOS 12 to 15 is what its parts say, and nobody has tried it.
