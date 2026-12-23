# Trailbrake plan

Status: draft for review, 2026-12-23. No game code exists yet.

## Overview

Trailbrake is a sim racing game with its own engine and physics, written in Rattle. The first playable milestone (M1) is one fictional car on one fictional track, driven with a gamepad, keyboard or mouse, with believable physics and plain graphics.

The plan has three ideas:

1. **Test Rattle before betting on it.** M0 runs four small experiments (spikes) and ends with a go/no-go decision.
2. **Prove only what pays.** Most code is proved memory-safe automatically. A few small, stable parts are proved correct. Third-party libraries are assumed.
3. **Build modules in parallel.** Interfaces are frozen first. Then one agent owns one module, and proves its work with numbers, plots and rendered images.

## 1. Goal and constraints

From the owner's brief and decisions of 2026-12-23:

- Realistic driving physics. Engine, physics and everything around them are custom.
- Input: Xbox controller, mouse and keyboard first. Direct-drive wheels must be possible later.
- Cars and tracks are fictional. Tracks may be inspired by real ones.
- Single player first, designed with multiplayer in mind. Racing AI comes after the first iteration.
- Linux now. Windows is wanted later. Rattle cannot target Windows today; the owner accepted starting with this unresolved and revisiting it at M3.
- Language: Rattle, chosen as an experiment ("let's try").
- Third-party code in the game is limited to SDL3 and Vulkan, plus the GPU driver and C library that they need. Build-time tools (Bazel, gcc, the `glslc` shader compiler) are not counted.
- First car: a lightweight rear-wheel-drive sports car, about 1000 kg and 200 hp, with little aero.
- Work is run with as many parallel sub-agents as is useful.

## 2. What Rattle imposes

Rattle lives in `/home/pat/Projects/rattle-toolchain` (clone of github.com/anthropics/rattle at commit `3237c1496`). Paths below are relative to `/home/pat/Projects/rattle-toolchain/rattle`.

| Fact | Source |
|---|---|
| Rust-like language; contracts and proofs are written in AnTT, a proof assistant. Research preview, "not maintained and not accepting contributions". | `README.md` |
| Targets x86-64 Linux only. Needs AVX2 and 16 GiB of memory. | `rattle/README.md` |
| In plain Rattle (`.rt`), nothing is checked at run time. Each `+`, index, cast and float operation is a proof goal (no overflow, in bounds, result is not NaN). | `rattle/docs/GUIDE.md`, "Operators need proofs" |
| In the Rust dialect (`.rs` files), overflow and bad indices panic, floats may be NaN, and memory safety is usually proved with no manual proof. | `rattle/docs/GUIDE.md`, "Starting without proofs"; `rattle/tests/dialect/README.md` |
| A panic aborts the process. There is no unwinding. | `rattle/docs/GUIDE.md`, "Panics abort" |
| An unproved build (`proved = False`, or `rattle build --unproved`) has no guarantees, even for safe code. | `rattle/docs/GUIDE.md`, "Setting up a crate" |
| C functions are called through `extern "C"`. Their contracts are assumed, and a proved binary must list them. | `rattle/compiler/backend/abi/ffi/README.md` |
| A program that C calls back into cannot be proved. A proved binary cannot use `extern "C"` function pointers. | same, "What is proved"; GUIDE, "What is missing" |
| No `union`, no `repr(C)` on enums, no `repr(packed)`, no `include_bytes!`, no procedural macros, no build scripts, no package manager. | GUIDE, "What is missing" |
| The system-call layer lacks `mmap` and `io_uring`. The library cannot start a process. | GUIDE, "What is missing" |
| Executables have function names but no line tables. | GUIDE, "What is missing" |
| The build system is Bazel. A build re-proves the whole edited crate, so crates should stay near 1,000 lines. | `skills/rattle/references/large.md`, point 7 |
| Recommended order: run, test and time first; prove once the design holds still. | `skills/rattle/references/large.md`, point 2 |
| `sin`, `cos`, `atan`, `atan2`, `exp`, `ln`, `powf` and `sqrt` exist for `f64`, implemented in Rattle. Only the operators and `sqrt` rule out NaN. | `rattle/library/core/src/num/elementary/`; GUIDE |
| Threads, `Mutex`, `Arc`, atomics, `Instant` and files exist in `std`. | `rattle/library/std/README.md` |

Proof size in Rattle's own examples, by line count on 2026-12-23:

| Example | Code lines | Spec and proof lines | Ratio |
|---|---|---|---|
| Ray tracer | 10,410 | 28,358 | 2.7 |
| zlib | 7,557 | 19,976 | 2.6 |
| Expression compiler | 858 | 7,485 | 8.7 |

Nobody on this project has written Rattle beyond the playground example yet. Every effort estimate here comes from Rattle's documents and examples until the spikes replace it with measurements.

## 3. Three levels of assurance

| Level | Written as | Used for | Guarantee |
|---|---|---|---|
| 1. Proved correct | Plain Rattle with contracts, marked `#[total]` or `#[never_panics]` | Small parts with a crisp spec that will not churn | Meets its spec and never panics |
| 2. Proved safe | Rust dialect (`.rs`) | Physics, renderer logic, game loop, audio, HUD, tools | No undefined behaviour, which includes memory corruption and data races. A bad index or overflow aborts the program. |
| 3. Assumed | C and system libraries | SDL3, Vulkan, the GPU driver, libc, our C shim | None. The build lists each assumed contract. |

Rules that follow:

- **Physics starts at level 2.** Tuning will change the physics code for a long time, and Rattle's guidance is to prove after the design settles. Parts are promoted to level 1 later, starting with the tyre model in M2.
- **A panic aborts the game, so the simulation guards itself.** After each step, a guard checks that the car state is finite and within sane bounds. If not, it restores the last good state, resets the car and logs the event. Tests treat any guard trip as a failure.
- **The headless simulator has no foreign code.** It gets a full safety proof down to machine code, with no assumptions about C. The same simulation library runs in the game and later in the dedicated server.
- **The game binary aims for a proof that lists its C assumptions.** If the foreign-code rules make that impractical (the window spike decides), the game binary alone is built with `proved = False`, and every library below it is still proved as its own build target.

Level 1 targets for M1, to be confirmed by the proof-cost spike:

| Part | Claim |
|---|---|
| `codec` | Decoding an encoded snapshot or input record gives back the original |
| Track-grid lookup in `track` | The cell index is always in bounds and the lookup never panics |
| `timing` | Lap and sector state follows its state-machine spec |
| Ring buffers in `telemetry` | Reads return what was written, in order, and never go out of bounds |

## 4. Stack

| Piece | Choice | Notes |
|---|---|---|
| Language | Rattle | `.rs` files for level 2, `.rt` files with `specs/` and `proofs/` for level 1 |
| Build | Bazel 9, one package per module | Rattle is pulled in with `local_path_override`, as the playground does |
| Graphics | Vulkan 1.3 | Rattle calls the functions that `libvulkan.so` exports, directly. No dispatch tables, since a proved binary cannot call through C function pointers. |
| Window, input, audio device | SDL3 3.4 | Polling only: the event queue, gamepad state, and pushed audio buffers. No SDL or Vulkan callbacks. |
| C shim | Our own, small | Flattens the parts Rattle cannot express, such as the `SDL_Event` union and Vulkan structs that hold unions |
| Shaders | GLSL compiled to SPIR-V by `glslc` in a Bazel rule | Loaded from files at run time, since Rattle has no `include_bytes!` |
| Data files | Our own text format and parser | Car and track definitions |

Vulkan validation messages go to standard error through the validation layer's own settings, not through a debug callback.

## 5. Architecture rules

- **The simulation is a pure library.** `step(state, inputs)` advances a fixed 1 ms. It reads no clock, does no IO and knows nothing about rendering. All state is one plain value that can be copied and encoded.
- **Simulation and rendering run on separate threads.** The renderer interpolates between the last two simulation states. The first handoff is a `Mutex` around the latest two states.
- **One input struct, one feedback struct.** Gamepad, keyboard and mouse produce the same `ControlInput`. Later, wheels, AI drivers, network players and replays do too. The simulation computes steering-rack force from day one in `Feedback`; it drives rumble now and a wheel later.
- **A racing engine, not a general one.** There is no entity system, editor or general collision engine. The track surface is a grid indexed by distance along the track and offset across it, so a tyre contact lookup takes constant time.
- **The simulation is deterministic for one binary.** Same binary and same inputs give the same states. A replay test runs a recorded input twice and compares state hashes.
- **Simulation uses `f64`. Rendering uses camera-relative `f32`.** Tracks are kilometres long.
- **Cars and tracks are data.** The track is generated from a centreline plus width, banking and elevation profiles, so M1 needs no 3D art tool.
- **Conventions:** ISO 8855 vehicle axes (x forward, y left, z up), right-handed, SI units. `docs/CONVENTIONS.md` records them in M0.

## 6. Physics scope for M1

- **Chassis:** one rigid body with six degrees of freedom. Four wheels, each with vertical travel and spin.
- **Suspension:** spring, bump and rebound damping, anti-roll bars, motion ratios. Camber and toe change with travel through lookup tables.
- **Tyres:** a Pacejka-style Magic Formula with load sensitivity, combined slip, relaxation length and a low-speed treatment. It sits behind a trait so a physical thermal model can replace it in M2.
- **Drivetrain:** engine torque curve and inertia, clutch, sequential gearbox, limited-slip differential.
- **Brakes and aero:** brake bias; drag and front and rear downforce.
- **Barriers:** impulse collision against walls.
- **Integration:** semi-implicit Euler at 1000 Hz to start. Wheel spin and tyre relaxation are the stiff parts, and the method is revisited if the standstill or low-speed tests fail.

Vehicle test suite, run headless in `simlab`. The thresholds are starting proposals.

| Test | Pass |
|---|---|
| Static | Ride height at rest within 1 mm of a hand calculation; wheel loads sum to the car's weight within 0.1% |
| Standstill | On flat ground for 60 s the car moves less than 1 cm and does not oscillate |
| Acceleration | 0 to 100 km/h within 5% of a traction-limited hand calculation; top speed per gear within 1% of the gearing calculation |
| Braking | 100 to 0 km/h distance within 5% of an estimate from peak tyre grip |
| Skidpad | Steady lateral acceleration within 5% of an estimate from tyre grip and load transfer; a stiffer front anti-roll bar increases understeer |
| Step steer | Yaw rate settles and does not diverge |
| Kerb strike and top speed | The state guard never trips |
| Determinism | Two runs of one recorded input give identical state hashes |
| Speed | One car step takes at most 50 microseconds at full optimisation |

## 7. Milestones

| | Goal | Done when |
|---|---|---|
| M0 | Foundations and the Rattle decision | Spikes are measured, the owner has decided go or no-go, and the shared contract and math packages compile |
| M1 | First drive | The owner can drive timed laps with chase and cockpit cameras; the vehicle test suite passes; the headless simulator has its safety proof; the level 1 targets are proved |
| M2 | Depth | Tyre temperature and wear, kerbs and bumps, replays and ghosts, time trial, imported car model, lighting, menus, car setup; tyre model promoted to level 1 |
| M3 | Wheels, and the Windows decision | Direct-drive force feedback and pedals work; the owner has chosen a Windows route or dropped it |
| M4 | AI opponents | AI cars race through the same `ControlInput`; car-to-car contact |
| M5 | Multiplayer | Dedicated server from the headless simulator, with client prediction |

## 8. M0 in detail

Done on 2026-12-23:

- Rattle moved to `/home/pat/Projects/rattle-toolchain`, and its playground rebuilt and run from there.
- This repository created, with the Rattle and AnTT skills in `.claude/skills/` and agent notes in `AGENTS.md`.

Setup, one agent, serial:

1. Add the Bazel module: `MODULE.bazel` with `local_path_override` to `../rattle-toolchain/rattle/rattle`, `.bazelversion`, and a `.bazelrc` with a shared disk cache so that every worktree reuses the standard library's proofs.
2. Install `vulkan-validation-layers` and `vulkan-tools`, which are missing. This needs the owner's sudo password.
3. Add `ci.sh`, which runs `bazel build //...` and `bazel test //...`. It runs locally before every merge. Hosted CI is not practical, since bootstrapping Rattle takes four to six hours.

Spikes, four agents in parallel, each in its own worktree with throwaway code under `spikes/`:

| Spike | Builds | Pass | Also records |
|---|---|---|---|
| S1 Window | A Rattle program that opens an SDL3 window, draws a Vulkan triangle, reads the Xbox pad, triggers rumble and plays a tone | Runs at display refresh rate on this machine (Wayland, NVIDIA RTX 3080) for 10 minutes without a validation error | Whether the binary gets a proof that lists its C assumptions, or needs `proved = False`; how large the C shim has to be |
| S2 Speed | A simple four-wheel car model in the Rust dialect, at full optimisation | One step takes at most 50 microseconds | Whether the same `.rs` files compile with the stock Rust compiler, and the speed ratio. This is the exit route, and a possible Windows route. |
| S3 Proof cost | A level 1 `codec` for a small snapshot struct, and one float kernel (a spring-damper force on bounded inputs, proved never NaN) | Both proofs check, and each survives a planted bug by failing | Agent time, number of check runs, and proof lines per code line |
| S4 Build farm | A script that runs N proof builds at once in separate worktrees | A measured N that fits in 31 GB of memory | Cold build time, incremental check time, peak memory per build |

Go/no-go. Results go in `docs/SPIKES.md`, and the owner decides.

| Result | Response |
|---|---|
| S1 fails | Move the platform layer into a wider C shim, or into Rust called through `extern "Rust"`, and retry. If no Rattle process can own a window, rethink: Rattle becomes the simulation library inside a host written in another language. |
| S2 is too slow | Profile, and move the hot loops to plain Rattle, which has no run-time checks. If still too slow, rethink. |
| S3 costs too much | Cut the M1 level 1 list to `codec` alone and defer float proofs. |
| S4 gives a low N | Keep the agent count, and queue their builds. |

After a go, one agent, serial:

4. Write `docs/CONVENTIONS.md`.
5. Write the contract package `core`: shared types only (`ControlInput`, `Feedback`, `CarState`, `Snapshot`, the `TyreModel` and `SurfaceQuery` traits, units). The owner signs it off. After that, only the orchestrator changes it.
6. Write `math`: vectors, quaternions, matrices and splines for `f64` and `f32`.
7. Create an empty package for each M1 module, so that everything compiles as stubs.

## 9. M1 work packages

Wave 1. Every package depends only on `core` and `math`, and ships stand-ins (a flat surface, a constant-grip tyre, scripted inputs) so that it can be tested before the others exist. One agent per package, in parallel.

| Package | Delivers | Level | Proved by |
|---|---|---|---|
| `shim` | C layer over SDL3 and the Vulkan structs Rattle cannot express | 3 | S1's program rebuilt on it |
| `tyre` | Tyre model and a tyre test rig | 2 | Force-versus-slip plots; peak-grip and shape assertions |
| `vehicle` | Chassis, suspension, steering, brakes, aero, state guard | 2 | Static test on a flat surface |
| `drivetrain` | Engine, clutch, gearbox, differential | 2 | Virtual dyno; top speed per gear |
| `track` | Track file format, surface grid, contact lookup, walls, render mesh | 2, lookup at 1 | Lookup accuracy and a speed benchmark |
| `gpu` + `render` | Vulkan bring-up, meshes, camera, sky, debug lines, offscreen image output | 2 over 3 | Rendered images compared with references |
| `platform` + `input` | Window, devices to `ControlInput`, gamepad steering filter, rumble | 2 over 3 | Replayed recorded inputs |
| `simlab` + `telemetry` | Headless runner, channel recording, standard manoeuvres, plots | 2, buffers at 1 | Runs against a stub car |
| `codec` | Snapshot and input encoding for replays and later netcode | 1 | Round-trip proof |
| `timing` | Lap and sector timing | 1 | State-machine proof |
| `audio` | Procedural engine note and tyre scrub, pushed to SDL3 | 2 | Rendered audio checks |
| `hud` | Text, speed, revs, gear, lap timer, live graphs | 2 | Rendered images compared with references |
| `content` | The car's data file and the track layout | data | Loads and validates |

Wave 2, two or three agents:

- `sim`: composes `tyre`, `vehicle`, `drivetrain` and `track` into one `step`.
- `game`: threads, the loop, interpolation, cameras, lap timing, reset to track, and reloading the car data file on a key press for tuning.
- Wall collisions.

Wave 3, parallel again:

- One agent per row of the vehicle test suite in section 6.
- A performance pass on the simulation step and the frame time.
- An independent physics review that looks for sign, unit and reference-frame errors.
- Then the owner's driving sessions, with tuning rounds between them.

## 10. How the agents are run

- **One agent, one package, one git worktree.** The orchestrator merges in dependency order and runs `ci.sh` after each merge.
- **Two kinds of agent.** Builders write level 2 code and tests. Provers write contracts and proofs for level 1 parts, one prover per part.
- **Every agent reads the Rattle skill first.** Provers also read the AnTT skill. Both are in `.claude/skills/`.
- **"Done" is numeric.** Agents cannot feel a car. Acceptance is passing tests, plots, and rendered images that the agent inspects.
- **No shortcut to a passing proof.** An agent may not weaken a contract, strengthen a `requires`, or add `proved = False`, `unproved` or `axioms` unless its task says so. A reviewer plants a bug in each proved part and confirms that the build rejects it.
- **Builds go through a queue.** S4 sets how many run at once. The agent count can be higher, since much of an agent's time is not spent building.
- **Fast loop for tuning.** Unproved incremental builds are used while iterating. Proved builds run in `ci.sh`.

## 11. Risks

| Risk | Response |
|---|---|
| Rattle is an unmaintained research preview with known holes. A compiler bug has no upstream fix. | The M0 gate. Most code is in `.rs` files; if S2 shows they compile with stock Rust, that is the exit. |
| No Windows target. | Accepted by the owner for now. Decided at M3 with S2's result. |
| A panic aborts the game. | State guard, tests, and promotion of hot parts to `#[never_panics]` over time. |
| No line-level debug information. | Telemetry, logging, and reproducing every problem headless from a recorded input. |
| Proof cost is unknown. | S3 measures it before any level 1 work is scheduled. |
| Driving feel cannot be judged by agents. | The owner's driving sessions gate M1. Realistic physics on a gamepad depends on the steering filter, so several rounds are expected. |
| Concurrent proof builds may exhaust 31 GB of memory. | S4 measures it; the build queue enforces the limit. |
| Losing the built toolchain costs four to six hours. | `/home/pat/Projects/rattle-toolchain` (9.3 GB) is outside git; keep a backup copy. |

## 12. Open decisions

None before M0 starts. The go/no-go on Rattle follows the spikes.
