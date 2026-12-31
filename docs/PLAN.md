# Trailbrake plan

Status: approved by the owner on 2026-12-23, after review by three independent reviewers whose findings are merged below. M0, M1 and M2 are done and accepted by the owner, M2 on 2026-12-24. The testers have M2 since the same day, as `7a761ff`, and M3 to M5 as experiments, with the release `0b8aac8` of 2026-12-28, which has all three tracks, exercises and VR. The first beta is `7cc32624` of 2026-12-31. M4 was merged on 2026-12-25 without `ci.sh` and without proofs, see section 4 of [M4-OPPONENTS.md](M4-OPPONENTS.md). M3 followed on the same day in the same way, and nobody had tried it on Windows or with a real wheel then (on 2026-12-29 the owner said that it was tested with direct drive), see "Owed on the Linux PC" in [M3-WHEELS.md](M3-WHEELS.md). M5 came last, also on that day and in that way, and only scripted players have driven it, see section 10 of [M5-MULTIPLAYER.md](M5-MULTIPLAYER.md). On 2026-12-26, `ci.sh`'s checks and `game/check.sh` passed on the Linux PC, with all proofs of what was made on the Mac. The lists of what was owed say what is still open.

## Overview

Trailbrake is a sim racing game with its own engine and physics, written in Rattle. The first playable milestone (M1) is one fictional car on one fictional track, driven with a gamepad, keyboard or mouse, with believable physics and plain graphics.

The plan rests on four ideas:

1. **Test Rattle before betting on it.** M0 measures build capacity, runs three spikes, and ends with a go/no-go decision.
2. **Put the proofs where they pay.** The simulation and the headless simulator must be proved safe. Screen-side code is proved while that stays cheap. One small part is proved correct in M1.
3. **Keep Vulkan and SDL3 behind a small C backend of our own.** Proved Rattle code cannot soundly call pointer-heavy C interfaces.
4. **Drive first, then fan out.** A minimal drivable slice comes before any interface is frozen. After that, one agent owns one package. Proof builds are the bottleneck: Rattle's own figures suggest three or four fit on this machine at once.

## 1. Goal and constraints

From the owner's brief and decisions of 2026-12-23:

- Realistic driving physics. Engine, physics and everything around them are custom.
- Input: Xbox controller, mouse and keyboard first. Direct-drive wheels must be possible later.
- Cars and tracks are fictional. Tracks may be inspired by real ones.
- Single player first, designed with multiplayer in mind. Racing AI comes after the first iteration.
- Linux, with proofs. Windows since 2026-12-23, without them: Rattle cannot target it, so stock Rust compiles the same source. [WINDOWS.md](WINDOWS.md) has the route, and the plan for an alpha on itch.io.
- Language: Rattle, chosen as an experiment ("let's try").
- Third-party code in the game is limited to SDL3 and Vulkan, plus the GPU driver and C library that they need. With VR switched on, it also loads OpenXR's loader by Khronos, as the owner decided on 2026-12-27 ([VR.md](VR.md)). Build-time tools (Bazel, gcc, the `glslc` shader compiler) are not counted.
- One known exception: Rattle's stock link of a program with foreign code also links Rust's standard library, as trusted code. S1 reports whether a C-only link avoids that.
- First car: a lightweight rear-wheel-drive sports car, about 1000 kg and 200 hp, with little aero.
- Work is run with as many parallel sub-agents as is useful.

## 2. What Rattle imposes

Rattle lives in `/home/pat/Projects/rattle-toolchain` (clone of github.com/anthropics/rattle at commit `3237c1496`). Paths below are relative to `/home/pat/Projects/rattle-toolchain/rattle`. Every row was checked against that tree on 2026-12-23.

Language:

| Fact | Source |
|---|---|
| Rust-like language; contracts and proofs are written in AnTT. Research preview, "not maintained and not accepting contributions". | `README.md` |
| Targets x86-64 Linux only. Needs AVX2 and 16 GiB of memory. | `rattle/README.md` |
| In plain Rattle (`.rt`), nothing is checked at run time. Each `+`, index, cast and float operation is a proof goal. | `rattle/docs/GUIDE.md`, "Operators need proofs" |
| In the Rust dialect (`.rs`), overflow and bad indices panic, and memory safety is usually proved with no manual proof. Float operations are not checked and may give NaN. | GUIDE, "Starting without proofs"; `rattle/tests/dialect/README.md` |
| A `.rs` file cannot hold a contract. A crate whose root is `.rs` is "unconfined", and `#[total]` code cannot call it. A library avoids this with a plain `.rt` root that re-exports a dialect module. | `rattle/tests/dialect/README.md`; `rattle/docs/REFERENCE.md` lines 134 to 141 |
| A call to a function with a `requires` needs a proof, even from `.rs`. | `rattle/tests/dialect/README.md`, "What still needs a proof" |
| A panic aborts the process. There is no unwinding. | GUIDE, "Panics abort" |
| No `union`, no `repr(C)` on enums, no `repr(packed)`, no `include_bytes!`, no procedural macros, no build scripts, no package manager. The library cannot start a process and lacks `mmap`. | GUIDE, "What is missing" |
| Executables have function names but no line tables. | GUIDE, "What is missing" |
| The compiler cannot generate proofs for some safe code, and very large functions can exceed the prover's step limit. | GUIDE, "What is missing" |
| `sin`, `cos`, `atan`, `atan2`, `exp`, `ln`, `powf` and `sqrt` exist for `f32` and `f64`, implemented in Rattle. Only the operators and `f64::sqrt` rule out NaN. | `rattle/library/core/src/num/elementary/`; GUIDE |

Proofs and what they cover:

| Fact | Source |
|---|---|
| A proved program with no foreign code is verified down to machine code. One with foreign code is verified only down to its intermediate form (MIR). | `rattle/docs/THREAT_MODEL.md` |
| A verified program can still abort on a panic or by running out of stack or heap. | `rattle/docs/THREAT_MODEL.md` |
| An unproved build has no guarantees, even for safe code. A proved crate cannot depend on an unproved one. | GUIDE, "Setting up a crate" |
| The standard library has unproved modules. A program that can reach one gets no verdict. | `rattle/library/std/README.md` line 36 |
| A library's proof alone is weaker than a program's verdict. Rely on contracts only from a verified program. | `rattle/docs/THREAT_MODEL.md`, "Known holes" |
| Known holes include stale proof caches and editing a file while it is being verified. | same |

Foreign code:

| Fact | Source |
|---|---|
| Proved code cannot call an `unsafe` foreign function that has no contract. A `safe` one is assumed safe for any arguments on any thread. One false assumption voids every guarantee. | `rattle/compiler/backend/abi/ffi/README.md`, "What is proved"; THREAT_MODEL |
| A proved binary cannot use `extern "C"` function pointers, and a program that C calls back into cannot be proved. | same |
| Foreign code gets 100 KiB of stack unless `foreign_stack` raises it. | same, "Building" |
| Under Bazel, a program with foreign code is linked with Rust's toolchain and standard library. Rattle's rules load `rules_rust` with a nightly toolchain for this. | same; `rattle/bazel/foreign.bzl`; `rattle/.bazelrc` |

Build:

| Fact | Source |
|---|---|
| A crate is identified by its target name. None may be called `core`, `alloc`, `std`, `os`, `access`, `heap` or `global`. | `rattle/bazel/rules.bzl` line 18; `rattle/bazel/proofs.bzl` line 235 |
| A proof step takes 4.4 GB for a 3,000-line crate and up to 12.5 GB for a large one; a verdict takes 5 GB. Each step has at least 12 threads. | `rattle/bazel/proofs.bzl` lines 33 to 55 |
| Each Bazel server assumes it may use two thirds of the machine's memory, and each worktree gets its own server. | same |
| One build tree takes 7.3 GB of disk. | measured: the playground's Bazel output base |
| Editing a body re-proves that crate and the program's verdict. Editing a contract re-proves every dependent crate. | `rattle/bazel/proofs.bzl` lines 6 to 9 |
| `rattle_binary` has no `data` attribute. | `rattle/bazel/rules.bzl` |
| Recommended order: run, test and time first; prove once the design holds still. Keep crates near 1,000 lines. | `skills/rattle/references/large.md` |

Proof size in Rattle's own examples, by line count:

| Example | Code lines | Spec and proof lines | Ratio |
|---|---|---|---|
| Ray tracer | 10,410 | 28,358 | 2.7 |
| zlib | 7,493 | 19,976 | 2.7 |
| Expression compiler | 858 | 7,485 | 8.7 |
| One quadratic root, proved never NaN | 4 | 192 | 48 |

Nobody on this project has written Rattle beyond the playground example. Effort estimates come from Rattle's documents until the spikes replace them with measurements.

## 3. Assurance

| Level | Written as | Guarantee |
|---|---|---|
| 1. Proved correct | Plain Rattle with contracts, marked `#[total]` | Meets its spec, never panics, and ends |
| 2. Proved safe | Rust dialect, in a library with a plain `.rt` root | No undefined behaviour, which includes memory corruption and data races. It may panic, which aborts the program. |
| 3. Assumed | C | None. The build lists each assumed function. |

What each program gets:

| Program | Foreign code | Claim |
|---|---|---|
| `simlab`, the headless simulator | None | A verdict down to machine code that it has no undefined behaviour, within Rattle's trusted base and machine assumptions |
| `game` | The C backend | Aim: a verdict down to MIR that lists every backend function it assumes. If S1 shows that is not obtainable, `game` alone is built unproved and has no formal guarantee. |

Priorities:

1. **The simulation crates and `simlab` must be proved.** The same simulation library runs in the game and later in the dedicated server.
2. **Screen-side Rattle crates are proved by default.** One may be marked unproved, with the orchestrator's approval, if its automatic proof turns out to need hand work.
3. **Physics stays at level 2 until it settles.** Float proofs are expensive (see the last row above), and tuning will keep changing the code.

Rules for level 1 code:

- Its public functions have no `requires`. They clamp or return `Option`, so that no caller can break them.
- Anything it calls is also plain Rattle with matching marks.
- It sits at the leaves of the dependency graph and stays small, because it cannot be compiled by stock Rust (section 12).

Level 1 in M1 is `codec` alone: a byte-level reader and writer for integers and float bits. Its claims are that reading back what was written gives the same values, and that the reader ends without panicking on any input and returns `None` for malformed data. The mapping from the simulation's `State` to bytes stays at level 2, since the struct changes whenever the physics does. Candidates after the first drive, depending on S3's measured cost: the lap-timing state machine, the track-grid index and the telemetry ring buffer. The tyre model was to follow in M2, and the owner put that off on 2026-12-23.

Simulation faults. A panic aborts the game, and a check after the step cannot catch one, so faults are prevented inside `step`:

- Car and track files are validated when loaded. `step` may assume valid parameters.
- Every table lookup clamps its index, and every divisor is checked before use.
- A non-finite or out-of-range value sets a fault. `step` returns the fault, and the faulted state stops integrating. The fault is part of the snapshot, so replays agree.
- The session layer recovers: it restores the last good snapshot, resets the car to the track, invalidates the lap and logs the event. Three faults within ten seconds stop the drive, and a page says so.
- Tests treat any fault as a failure.

## 4. Stack

| Piece | Choice |
|---|---|
| Language | Rattle. Each library has a plain `src/lib.rt` root that re-exports a module marked `#![dialect(Rust)]`. The exceptions are the parts of the program that read clocks and files: [CONVENTIONS.md](CONVENTIONS.md) names them under "Adding a package". |
| Build | Bazel 9. Rattle is pulled in with `local_path_override` and an absolute path, so that worktrees anywhere resolve it. |
| Platform backend | `backend/`, our own C library over SDL3 3.4 and Vulkan 1.3 |
| Shaders | GLSL compiled to SPIR-V by `glslc` in a Bazel rule, loaded from files by the backend |
| Data files | Our own text format, parsed by the `tb_text` package |
| Running | `tools/run` stages shaders and data beside the binary, since `rattle_binary` has no `data` attribute |

The backend owns the window, swapchain, pipelines, buffers, command recording, synchronisation, event polling, gamepad, rumble and audio stream. Its interface to Rattle follows these rules:

- **Rattle sees only `safe` functions** that take numbers, slices, small `repr(C)` structs of plain numbers, and integer handles. There are no raw pointers, callbacks or function pointers.
- **The C side validates everything.** It checks each handle, size and the calling thread, and returns an error code. Any argument on any thread must be safe, because Rattle assumes exactly that.
- **Data crosses as plain values.** A frame is a draw list (mesh handle, transform and material numbers; lines; HUD quads). Meshes and textures are uploaded from slices. Events are drained into a slice of flat structs. Audio is pushed as a slice of samples.
- **Each struct that crosses has a layout test.** A verdict doesn't compare Rattle's structs with the C header, so swapped fields would pass it (S1). `//backend/tb_backend/layout:test` compares every size and offset.
- **Every call returns within a bounded time.** A verdict doesn't depend on that, but a hang freezes the game.
- **An offscreen target can be read back** into a caller's byte slice, so that image tests need no window.
- **`foreign_stack` is 4 MiB** for any program that links the backend. The main thread takes it out of `ulimit -s`, which is 8 MiB here, so the 8 MiB first planned crashes at the start (S0).

Vulkan validation messages go to standard error, and are counted by a callback that stays inside the backend, so that tests can require zero.

## 5. Architecture rules

- **The simulation is a pure library.** `step(state, inputs)` advances a fixed 1 ms and returns a status. It reads no clock, does no IO and knows nothing about rendering. All state is one plain value that can be copied and encoded.
- **Dependencies point one way.** `math` and `tb_types` are below everything. The simulation crates and `simlab` depend only on them and on each other. `view`, `hud`, `audio` and `input` depend only on them too, `view` also on the light in `game/day` and on what cars leave behind in `game/effects`: they see a car as a `Snapshot` and a `CarInfo`, produce plain data and never call the backend. Only `tb_backend`, which declares the C functions, and the `game` binary touch foreign code. `tools/check_packages.py` enforces this.
- **Three threads.** The main thread owns the window, polls events and submits frames. The simulation thread steps. Audio is fed from the main thread at first.
- **Handoff.** The simulation publishes its latest two states under a `Mutex`, with an epoch counter that changes on any discontinuity. The renderer interpolates between the two only when their epochs match.
- **One input struct, one feedback struct.** The main thread reads raw device state. The steering filter runs on the simulation thread once per tick, since it depends on car speed, and produces `ControlInput`. Gear shifts are counters, not levels, so that a 1 ms step neither drops nor repeats one. Each step gives back the steering-rack force from day one, and the `Snapshot` carries it for a wheel later.
- **A racing engine, not a general one.** There is no entity system, editor or general collision engine. The track surface is a grid in track coordinates. Each wheel remembers its last grid segment and searches nearby, which makes the lookup constant-time in practice and settles which stretch of track a wheel is on where two run close together.
- **Deterministic for one binary.** Same binary and same inputs give the same states. Replays record the car and track file hashes, the first snapshot, the `ControlInput` of every tick after the steering filter, and every reset and reload.
- **`f64` in the simulation, camera-relative `f32` in rendering.**
- **Cars and tracks are data.** The track is generated from a centreline plus width, banking and elevation profiles.
- **Conventions:** ISO 8855 vehicle axes (x forward, y left, z up), right-handed, SI units. The rest is in [CONVENTIONS.md](CONVENTIONS.md).

## 6. States and lifecycles

| Area | States | Rules |
|---|---|---|
| Program | Loading, Driving, Menu (a stack of pages), Ending | The car drives only while no page is open. Lost focus, a lost gamepad and a minimised window open the pause, and the third fault in ten seconds opens a page that takes the place of all others. The end saves the settings. |
| Settings file | Read, Changed, Saving, Refused | One save at a time, a second after the last change. A change during a save is saved after it. A damaged file moves aside first. After a refusal, the next change tries again. |
| Session | Loading, Ready, Running, Paused, Resetting, Recovering, Closing | A reset or a fault changes the epoch and invalidates the current lap. A reset requested during recovery replaces it. |
| Simulation clock | Running, Paused, Stopped | Ticks are numbered. If the thread falls more than 20 ticks behind real time, it drops the debt and counts the event. Shutdown stops and joins the simulation thread, then audio, then the backend. |
| Input device | Connected, Disconnected | On disconnect, steering and throttle go to zero and the session pauses. Losing window focus pauses too. |
| Timing | NoLap, OutLap, Timed (sector, valid or invalid) | Crossing the line forward ends a lap. A reverse crossing, a skipped sector, a reset, a fault, a reload, all wheels off the road or a hard hit against a wall invalidates the lap. This table is the spec for the later level 1 proof. |
| Powertrain | Engine Running or Stalled; gearbox Engaged or Shifting | Auto-clutch and anti-stall are on by default. One shift request is queued during a shift; further ones are dropped. |
| Car-file reload | Idle, Validating | The new file is parsed and validated to one side. On success it is swapped in between ticks, with a new epoch. On failure the old car stays and the error is shown. |
| Window and swapchain, in the backend | Ready, ZeroSize, OutOfDate, DeviceLost | ZeroSize skips rendering. OutOfDate and suboptimal results recreate the swapchain. DeviceLost exits with a message. An audio underrun plays silence and is counted. |

## 7. Physics scope for M1

- **Chassis:** one rigid body with six degrees of freedom. Four unsprung masses, each with vertical travel, tyre vertical stiffness, and spin.
- **Suspension:** springs, bump and rebound damping, anti-roll bars, motion ratios, bump and droop stops, roll-centre heights and anti-dive and anti-squat as parameters. Camber and toe change with travel through lookup tables.
- **Steering:** geometry with caster and trail. Tyre aligning torque and trail give the rack force in `Feedback`.
- **Tyres:** a Pacejka-style Magic Formula with load sensitivity, combined slip, aligning torque, relaxation length, rolling resistance and a low-speed treatment. Since M2 each tyre also has a temperature of its surface and of its core, and wear, which together scale its grip and nothing else ([M2-TYRES.md](M2-TYRES.md)).
- **Powertrain:** engine torque curve and inertia, clutch, sequential gearbox, limited-slip differential with preload, brakes with bias, and wheel spin. One package owns every rotating part, since they form one stiff coupled system. Stick-slip is handled explicitly for the clutch, the differential and locked brakes.
- **Driver aids needed on a gamepad:** auto-clutch, anti-stall and shift logic with throttle blip. Automatic shifting is in `game/input`, since it only presses the driver's buttons. ABS and traction control are in `sim/aids`, a control unit that knows only what a car's sensors would tell it.
- **Contact:** projection from world to track coordinates, surface types on and beside the track, normal force that can only push, wheel lift, and impulse collision against walls.
- **Aero:** drag and front and rear downforce.
- **Integration:** semi-implicit Euler at 1000 Hz to start. It is revisited if the standstill, low-speed or timestep tests fail.

Vehicle test suite, run headless in `simlab`. `simlab` also owns the closed-loop test driver that holds a speed and follows a path.

| Test | Pass |
|---|---|
| Static | Ride height at rest within 1 mm of a hand calculation; wheel loads sum to the car's weight within 0.1% |
| Standstill | For 60 s the car moves less than 1 cm on flat ground, on a 10% slope with brakes held, and on a banked surface |
| Symmetry | Mirrored left and right inputs give mirrored results |
| Coast-down | With no throttle the car only ever slows, and stops |
| Launch and acceleration | 0 to 100 km/h within 5% of an independent integration of grip, torque, gearing, drag and shifts |
| Gearing | Wheel speed at the rev limit in each gear within 1% of the gearing calculation; top speed where power meets drag within 3% |
| Braking | 100 to 0 km/h distance within 5% of a per-axle estimate that includes load transfer and brake bias; a locked wheel stays stable down to rest |
| ABS | Full stops on asphalt, a kerb, damp asphalt, grass and gravel are shorter than with locked wheels, and no wheel locks; with grass on one side the car turns less than 10° in the first second, and a driver keeps it within 1.5 m; it follows a bend and changes lane with the pedal down; on a 10% slope it stops and stays; slopes that change, humps and turned wheels don't mislead it |
| Traction control | From rest at most 0.1 s slower to 100 km/h than without it, and faster on damp asphalt, grass and gravel; full throttle out of a tight corner slides the car by at most 10° |
| Skidpad | On a 50 m radius with slowly rising speed, peak lateral acceleration within 5% of an estimate from tyre grip and load transfer; a stiffer front anti-roll bar increases understeer |
| Step steer | Yaw gain and rise time within 10% of a linear bicycle model at low lateral acceleration; no divergence at high |
| Steering torque | Rack force self-centres, with the correct sign on both sides |
| Tyre heat | On tyres held cold, hot or worn, and with one axle hot, stops and turns within 5% of what the grip explains; after a locked stop from high speed or a long slide the axle that slid has lost at least 5% of its grip, and 10 s later at most 1%; loose ground heats no more than asphalt; half the timestep changes the temperatures by at most 0.5 °C |
| Bump and landing | A 5 cm step at speed and a 20 cm drop raise no fault and settle |
| Reverse | The car drives and brakes backwards without a fault |
| Timestep | Halving the step changes a reference lap's end state by less than 1% |
| Determinism | Two runs of one recorded input give identical state hashes |
| Speed | One car step has a median of at most 10 microseconds and a 99th percentile of at most 50, over 60 s of driving |

`simlab/lap` adds that a lap with both aids is at most 0.3 s slower than a clean one without, and that a driver whose pedals are all or nothing stays on the track with them. On live tyres a clean lap changes by at most 0.2 s, and a cold start costs 0.3 to 1.2 s in the first one. All other tests hold the tyres warm and new, and `simlab/check/conditions.sh` runs the suite and the input lab on others.

A player may change eight values of the car within limits, and `tools/check_setups` runs most of this suite, the input lab and laps on setups from all over them ([M2-SETUP.md](M2-SETUP.md)).

The thresholds are starting proposals. The speed budget leaves room for 20 AI cars and for re-simulation in multiplayer.

## 8. Milestones

| | Goal | Done when |
|---|---|---|
| M0 | Foundations and the Rattle decision | Build capacity is measured, the three spikes are measured, and the owner has decided go or no-go |
| M1a | First drive of a slice | The owner drives a box car on a flat plane with a gamepad |
| M1b | The real car and track | All M1 packages are merged and the vehicle test suite passes |
| M1c | Feel | ABS and traction control work and can be switched off; the owner accepts the car after driving sessions; `simlab` has its verdict; `codec` is proved |
| M2 | Depth | Tyre temperature and wear, kerbs, replays and ghosts, time trial, imported car model, lighting, menus, car setup |
| M3 | Wheels | Direct-drive force feedback and pedals work. The Windows decision was here, and was made early, on 2026-12-23. |
| M4 | AI opponents | AI cars race through the same `ControlInput`; car-to-car contact |
| M5 | Multiplayer | Dedicated server from the headless simulator, with client prediction |

## 9. M0 in detail

Done on 2026-12-23:

- Rattle moved to `/home/pat/Projects/rattle-toolchain`. Its playground rebuilt from cold in 136 s and ran.
- This repository created, with the Rattle and AnTT skills in `.claude/skills/` and agent notes in `AGENTS.md`.

Setup, one agent, serial:

1. Add the Bazel module: `MODULE.bazel` with an absolute `local_path_override`, `rules_cc`, and the `rules_rust` nightly toolchain that Rattle's foreign-code rules need. Add `.bazelversion` and a `.bazelrc` that carries Rattle's own flags plus a shared `--disk_cache` and `--repository_cache`.
2. Install `vulkan-validation-layers` and `vulkan-tools`, which are missing. This needs the owner's sudo password.
3. Add `tools/rbuild`, the machine-wide build queue described in section 11.
4. Add `ci.sh`. It builds and tests everything, compiles the `.rs` simulation crates with stock Rust if S2 shows that works, and skips tests tagged `gpu`.

S0, build capacity. It runs first and alone, because running several proof builds blind risks exhausting memory.

| Measures | Pass |
|---|---|
| Peak memory and time of a cold build, an incremental check and a failing proof; memory of each Bazel server; disk per build tree | A number N of concurrent proof builds that leaves 6 GB free for the desktop, enforced by `tools/rbuild` |
| Whether Rattle's `--define checked=record` and `take` can reuse the standard library's proofs across build trees | Recorded |

N of 1 is not a no-go. It caps how many builders one build stream can serve, and the owner is told.

Spikes S1 to S3 then run in parallel through the queue. Each has 8 hours of agent time; the owner may extend one once. A spike that has not passed by then counts as failed. S1 and S2 are kept afterwards as regression tests.

| Spike | Builds | Pass |
|---|---|---|
| S1 Backend | The C backend's first version behind the interface rules of section 4, and a Rattle program on it with a second Rattle thread running | An automated 60 s check: an indexed mesh is drawn, the window is resized and minimised, the swapchain is recreated, an offscreen image is read back, a deliberate error proves validation is active, and shutdown is clean. A short owner check: pad input, rumble and a tone. |
| S2 Headless slice | A car of 1,000 to 2,000 lines of `.rs` in several crates, with traits, lookup tables, trigonometry, file IO and a thread, plus a small `simlab` | `simlab` gets a verdict at full optimisation with no foreign assumptions and nothing unproved below it. Hand-written proof is at most 100 lines. Re-checking one edited crate takes at most 2 minutes. The step meets the speed row of section 7, timed with `fallback = False`. |
| S3 Proof cost | The level 1 `codec` of section 3, called from a `.rs` crate; and one float kernel, a spring-damper force on bounded inputs, proved bounded and of the right sign | The `codec` proof checks, with at most 10 proof lines per code line, and a planted bug in each claim makes the build fail. The float kernel is for information only. |

Each spike also records:

- **S1:** whether `game` can get a verdict that lists its assumptions, the list itself, and whether a C-only link avoids Rust's standard library.
- **S2:** whether the same `.rs` files compile with stock Rust, and the speed ratio. Also peak memory, and any function that full optimisation declined.
- **S3:** agent time, number of check runs, and proof lines per code line for both parts.

Go/no-go. Results go in `docs/SPIKES.md`, and the owner decides.

| Result | Response |
|---|---|
| S1 fails | Widen the C backend so that less crosses the interface, and retry once. If no Rattle program can own a window, rethink: Rattle becomes the simulation library inside a host in another language. |
| S2 gets no verdict | Find the construct that blocks the proof, restructure, and retry once. If `simlab` still has no verdict, that is a no-go for Rattle: the same architecture moves to stock Rust. |
| S2 is too slow | Profile and restructure. Moving code to plain Rattle removes only index and overflow checks, and adds a proof for every float operation, so it is a last resort. |
| S3 is over budget | M1 ships with no level 1 part, and the candidates wait for M2. |

## 10. M1 in detail

### M1a: first drive of a slice

Three agents, building on S1 and S2:

| Package | Delivers |
|---|---|
| `backend` and `tb_backend` | The C backend grown from S1, and the Rattle crate that declares its functions |
| `sim` and `simlab` | The S2 car as one `step`, on a flat plane, with a fixed gear and a basic tyre |
| `game` and `input` | Threads, the `Mutex` handoff, a chase camera, and the gamepad mapped to `ControlInput` |

The owner drives it. Then, one agent, serial:

1. Write `docs/CONVENTIONS.md`.
2. Write `tb_types` from what the slice taught: `ControlInput`, `Snapshot` and `CarInfo` in place of the physics' own state, the `Road` that wheels and walls are looked up on, the draw-list and vertex types, event types and units. The owner signs it off. After that only the orchestrator changes it, in batches, since each change re-proves every dependent crate.
3. Write `math` (vectors, quaternions, matrices, splines, clamped lookup tables) and `tb_text` (the data-file parser).
4. Create an empty package for each M1b module.

### M1b: the real car and track

One agent per package, in parallel. Every package depends only on `tb_types`, `math` and `tb_text`, and ships stand-ins so that it can be tested before the others exist. The physics packages meet behind internal traits that the `sim` owner holds; those are not frozen.

| Package | Delivers | Checked by |
|---|---|---|
| `tyre` | Tyre forces, aligning torque, relaxation; a tyre test rig | Force-versus-slip plots; peak-grip and shape assertions |
| `chassis` | Body, suspension, steering geometry, aero | Static, symmetry and steering-torque tests on a flat surface |
| `powertrain` | Engine, clutch, gearbox, differential, brakes, wheel spin, driver aids | Virtual dyno; gearing, launch and locked-wheel tests |
| `track` | Track file to centreline, surface grid, projection, walls, surface types, render mesh as plain vertices | Lookup accuracy against a brute-force search; a speed benchmark |
| `sim` | Composition into `step`, faults, wall collisions, snapshots | The vehicle test suite |
| `simlab` and `telemetry` | Manoeuvres, the test driver, channel recording, CSV and SVG output written directly | Runs against the M1a car |
| `codec` | The level 1 byte codec, and the level 2 snapshot mapping | Proof; round-trip tests |
| `timing` | The lap and sector state machine of section 6 | Scripted line-crossing tests |
| `view` | Cameras, scene to draw list, sky, debug lines | Draw lists compared as data; a few offscreen images |
| `hud` | Text, speed, revs, gear, lap timer | Draw lists compared as data |
| `input` | Steering filters for gamepad, keyboard and mouse; rumble from `Snapshot` | Replayed recorded inputs |
| `audio` | Procedural engine note and tyre scrub as sample buffers | Rendered audio checks |
| `content` | The car's data file and the track layout | Loads and validates |
| `game` | Session state machine, cockpit camera, reload, lap display | The lifecycle table of section 6, scripted |

Audio, live HUD graphs and the cockpit camera start after the first full-car drive, so that the owner sees the real car early.

### M1c: feel

Done by the plan in [M1C.md](M1C.md), and accepted by the owner on 2026-12-23. The owner moved ABS and traction control here from M2 on 2026-12-23, since on a gamepad one hardly feels a wheel that locks or spins.

- **ABS and traction control.** They work in the simulation's tick, on the brake torque of each wheel and on the throttle. The driver can switch each of them off, the display shows when they act, and a recording holds their settings, so that it plays back alike. They keep the slip near the tyre's peak and use only what a real car's sensors would tell. `simlab` compares both ways:
  - Full braking in a straight line, in a bend, with the left wheels on grass, and on gravel. With ABS the car can still be steered.
  - Full throttle from rest and out of a slow corner. With traction control the car doesn't spin.
- **Balance.** The test driver's laps of the Falkenbruchring use 73% of the front tyres' grip in the middle of slow corners and 50% of the rear ones'. The physics review proposed anti-roll bars of 7,000 in front and 8,000 at the back instead of 12,000 and 3,000, with less preload in the differential. It also asked whether the weight split, the yaw inertia, the load sensitivity, the caster and the rebound damping fit such a car. The owner accepted the car with its bars of 12,000 and 3,000, and [chassis.md](physics/chassis.md) says why the other values stay.
- **Sound.** The owner finds it good enough for a first build. It can get better here or later.
- One agent per row of the vehicle test suite that still fails.
- A performance pass on the simulation step and the frame time.
- An independent physics review that looks for sign, unit and reference-frame errors.
- The owner's driving sessions, with tuning rounds between them.
- A clean rebuild with no caches, which re-proves everything before M1 is declared done.

## 11. How the agents are run

- **One agent, one package, one git worktree.** Each shared source file has one owner, also during proof work.
- **Builds go through `tools/rbuild`.** It is a machine-wide lock with N permits, with N from S0. It covers proof checks, verdicts and `ci.sh` alike, and passes Bazel a memory limit. It builds from a snapshot of the agent's tree in one of N fixed build trees. That bounds memory and disk, and stops an edit during a build from corrupting the result.
- **Fast loop for tuning.** Unproved incremental builds are used while iterating, if S0 shows they are light enough to run outside the queue.
- **Window and GPU tests stay off the owner's screens.** They run through `tools/offscreen`, which gives them an invisible desktop on the real GPU and holds a second lock, so one runs at a time. They are tagged `gpu`. Only checks that the owner runs by hand, such as a real gamepad, use the real desktop.
- **Merging.** The orchestrator runs `ci.sh` on the merge candidate, and `main` advances only if it passes. The last passing `game` binary is kept. Exception: while the Linux PC is out of reach, from 2026-12-25 on, finished milestones are merged on the checks of the Mac, and each plan lists what is owed. `ci.sh` is still due for them.
- **Two kinds of agent.** Builders write level 2 code and tests. Provers write contracts and proofs for level 1 parts. Both read the Rattle skill first; provers also read the AnTT skill.
- **"Done" is numeric.** Agents cannot feel a car. Acceptance is passing tests, plots, and images that the agent inspects.
- **No shortcut to a passing proof.** An agent may not weaken a contract, add a `requires`, or add `proved = False`, `unproved` or `axioms` unless its task says so. A reviewer plants a bug in each proved claim and confirms that the build rejects it.
- **Tests are registered.** Each package declares its `rattle_test` target, since Rattle does not find tests by itself.

## 12. Risks

| Risk | Response |
|---|---|
| Rattle is an unmaintained research preview with known holes. A compiler bug has no upstream fix. | The M0 gate. If S2 shows the `.rs` simulation crates compile with stock Rust, `ci.sh` keeps them compiling on every merge. That is the exit route and a possible Windows route. Level 1 `.rt` crates would have to be ported by hand, which is why they stay few and small. |
| No Windows target. | Stock Rust builds the game for Windows, without proofs, which the owner accepted on 2026-12-23. `ci.sh` compares its results with those of Rattle's build. |
| Proof builds limit parallel work. | S0 measures the limit and `tools/rbuild` enforces it. Agents beyond it still write and test with unproved builds. |
| A panic aborts the game. | Fault prevention inside `step` (section 3), tests, and level 1 promotion of hot parts over time. |
| No line-level debug information in Rattle code. | Telemetry, logging, and reproducing every problem headless from a recorded input. The C backend keeps normal C tooling. |
| A false assumption about a backend function voids the game's guarantees. | The interface rules of section 4, and a review of the printed assumption list at every milestone. |
| Stale proof caches can accept a false proof. | Milestones end with a clean rebuild that uses no cache. |
| Replay files and, later, network data are untrusted input. | The level 1 `codec` reader is proved to end without panicking on any bytes. Nothing else is claimed about hostile input yet. |
| Driving feel cannot be judged by agents. | The owner drives at M1a, again early in M1b, and gates M1c. |
| Losing the built toolchain costs four to six hours. | `/home/pat/Projects/rattle-toolchain` (9.3 GB) is outside git; keep a backup copy. |

## 13. Decisions

None are open.

Decided by the owner on 2026-12-23:

- **Go on Rattle,** after M0. The results and the conditions are in [SPIKES.md](SPIKES.md).
- **Accepted work is merged to `main` and pushed** to GitHub, for every feature and milestone that the owner accepts.
- **The Vulkan and SDL3 backend is our own C library,** estimated at a few thousand lines, with Rattle calling a small validated interface. Proved Rattle code cannot soundly call pointer-heavy C interfaces, and Rattle's own compiler wraps its foreign code the same way. All the Rattle code above the backend can then be proved, and the backend keeps normal C debugging tools.
- **Rejected: an unproved Rattle crate with raw bindings.** Everything would stay in Rattle, but the game binary would have no safety guarantee, and that code would have neither run-time checks nor line-level debugging.
