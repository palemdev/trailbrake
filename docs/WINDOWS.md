# Windows and itch.io

Status: approved by the owner on 2026-12-23. It brings forward the Windows decision that [the plan](PLAN.md) puts at M3. Steps 1 and 2 are done, as far as Proton can tell. Step 3 needs Office One.

**Goal:** someone with a Windows PC gets a link, installs the alpha without help, drives, and can send back a useful report.

## The route

The same source is compiled a second time, with stock Rust and Clang, on this Linux machine. Rattle has no Windows target. The Linux build stays as it is, with its proofs.

A trial on 2026-12-23, at commit `6a5a1c0`, built the whole game this way outside the repository and ran it under Proton:

| Asked | Result |
|---|---|
| Does the C backend compile? | Yes, without warnings. Only `tb_log` in `api.c` used POSIX, for `poll` and `write`. |
| Does the Rattle code compile with stock Rust? | Yes, once three things are translated. See step 1. |
| Do the simulation's tests pass as Windows programs? | Yes, all 326 |
| Does the simulation give the same bits? | Yes, in all 360 seconds of `simlab hashes`, Windows build against Linux build |
| Does the game run? | Yes: 900 frames on the Falkenbruchring, 15,038 steps, 0 dropped, 0 faults, and the picture is right |
| How large is it? | 1.4 MB, plus 5.4 MB for `SDL3.dll`. The download is about 4 MB. |

Proton isn't Windows. The trial says nothing about real graphics drivers, Windows' timers, gamepads or the warnings for unsigned programs. Step 3 covers those.

**What Windows players don't get** is the proof of memory safety, since only Rattle gives one. They run the same source, compiled by stock Rust with its own checks, and the simulation's results are compared bit for bit.

## Steps

### 1. Build it from the repository: done

| Command | What it does |
|---|---|
| `tools/windows/setup` | Gets the toolchain, once per machine, and checks its hashes: Rust 1.100.1 with the target `x86_64-pc-windows-gnullvm`, llvm-mingw 20261215 (UCRT) and SDL 3.4.22. It lives in `/home/pat/Projects/windows-toolchain` and takes 1.4 GB. |
| `tools/windows/build` | Makes `target/windows/Trailbrake`, a folder that is ready to ship, in ten seconds. `--zip` packs it too. |
| `tools/windows/check` | Compares it with the Linux build under Proton: the structs of the backend's interface, 360 seconds of states, and recordings in both directions. `ci.sh` runs it at every merge. |
| `tools/windows/check --window` | Also starts the game on the invisible desktop, plays its recording back on Linux, and provokes six failures to see that each is explained. |
| `tools/windows/wine` | Runs any program for Windows, silent and out of sight |

What differs from the Linux build:

- The crates in `game/`, and `tb_backend`, have a `stock.rs`, as those in `sim/` have. Two have a `stock.py`, as the codec has. Both scripts stop at anything that they don't know:
  - **`session`** loses `#[unconfined]` and the lines that name Rattle's dialect and target.
  - **`tb_backend`** gets its slices taken apart. Rattle passes `&[T]` to C as an address and a length. Stock Rust doesn't promise that, and on Windows it passes a pointer to the pair, so every such call would read rubbish. The script writes the declarations with two arguments and safe wrappers around them.
- Flags that keep Rattle's behaviour: `overflow-checks=on`, `panic=abort`, and a main-thread stack of 8 MiB, since Windows gives 1.

### 2. Make it a proper Windows program: done

`Trailbrake.exe` is a small launcher in C, `tools/windows/launcher.c`. It runs `program\game.exe`, which is the same command-line program as on Linux, and does what the `start` script of `tools/install-test` does there. So the game itself needed no change for Windows, and even a crash or a missing DLL gets a message.

| Before | Now |
|---|---|
| Looked for `content` and the shaders in the current folder | Finds them beside the program |
| Recorded nothing, since Windows doesn't set `$HOME` | `%LOCALAPPDATA%\Trailbrake\recordings` |
| Errors went to a terminal | A message box, and `log.txt` in `%LOCALAPPDATA%\Trailbrake`. The log of the time before stays as `log-before.txt`. |
| Without Vulkan, Windows complained about a missing DLL | Our own message, which says what to install |
| Always a window of 1280 by 720 | Fullscreen, and F11 changes it, as on Linux |
| No icon or version, and a console window | An icon, the version in the title and the file's properties, no console |

It uses no instructions beyond the first 64-bit processors, unlike the Linux build, which needs AVX2.

### 3. Test it on real Windows

Proton has shown what it can. Two traps for whoever changes `tools/windows/wine`:

- **Sound:** Wine ignores `SDL_AUDIO_DRIVER=dummy` and played on the owner's speakers in the trial. So its registry has no sound driver, and the script runs nothing before it has seen that.
- **Display:** Xwayland takes the socket of a display that is in use, and deletes it when it ends. It did that to the owner's desktop, where no new X11 program could start until the socket was back. So it now runs with a folder for sockets of its own.

Office One, the owner's Windows PC, runs these before each release. It is linked to T3 Code as `office-1`: Windows 11, a Core i5-9600KF, an RTX 2070 and Vulkan 1.4. A run with a window needs its monitor on and its screen unlocked.

| Check | Why |
|---|---|
| A scripted lap, with its frame and tick statistics | The physics thread wakes every millisecond. Windows' timers are coarser than Linux', and `WAKING` in the session's clock is tuned for Linux. This is the likeliest thing to need work. |
| The recording of that lap plays back here | Then a tester's recording reproduces their problem on this machine |
| Xbox gamepad, rumble, sound, fullscreen on a real screen, Alt+Tab, display scaling | Not covered by Proton |
| Download by browser, and install by the itch app | That is what testers do |

It covers NVIDIA only. Among the first testers there should be an AMD and an Intel graphics card. The game needs Vulkan 1.3, which leaves out older laptops.

**Done when** all of these pass, and the owner has driven it there.

### 4. Put it on itch.io

- **The page** is `strikeside/trailbrake`, beside WW1 Fighters. It doesn't exist yet, and it has to be created on the website, with a cover, screenshots, the controls and what the PC needs. Butler is already installed and logged in.
- **`tools/publish`** follows `Scripts/publish` of WW1 Fighters: clean checkout, build, tests, check that the page is still restricted, `butler validate`, upload. It never runs by itself. A merge doesn't publish.
- **Channels:** `windows-alpha` and `linux-alpha`. The version is the date and the commit, and the game shows the same one.
- **Linux** costs little on top: the proved game with SDL3 beside it. It needs glibc 2.34, so Ubuntu 22.04 or later, and a processor with AVX2.
- **In the download:** the game, a short `README.txt`, the licences of SDL3, Rust and Rattle's library, and `.itch.toml`, so that the itch app knows what to start.
- **AI disclosure:** itch.io asks for it on the page, and enforces it for assets rather than for games. The code was written with AI, so the page should say so.

**Done when** a second person has installed it from the link without help.

### 5. Let people test

- Testers get one link, and one place to report to.
- A report is: the version, what happened, and the newest file from the recordings folder. That file holds the car and every input, so the drive can be repeated here exactly.
- An update is one command. The itch app updates by itself; those who used a browser download again.

## Windows' warning

The program isn't signed, so a browser download shows "Windows protected your PC", and the tester has to choose "More info" and "Run anyway". By reports, the itch app avoids this. Office One will show whether it does. `README.txt` and the page explain both ways.

Signing isn't worth it for the alpha. Microsoft's cheap service (about $10 a month) doesn't list Switzerland, a certificate costs $150 to 300 a year, and the warning stays until enough people have downloaded the game.

## Decisions

By the owner on 2026-12-23:

- **The Windows build has no proofs.** Linux keeps them.
- **The page is restricted, with a password that is part of the link:** one link for everybody, and it can be withdrawn. It can become public once the car's feel is accepted (M1c).
- **There is a Linux download too.**
- **Steps 1 and 2 began at once.** The first upload waits until the owner has accepted M1b and driven the game on Windows. M1b was accepted the same day, so the drive on Windows is what is left.

## Not in this plan

An installer, signing, Steam, macOS, a settings menu, and wheels. Wheels stay in M3.
