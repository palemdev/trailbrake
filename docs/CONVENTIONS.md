# Conventions

What every package keeps to. [PLAN.md](PLAN.md) has the reasons for the architecture, and the comments in [types/](../types/src/all.rs) say what each field means, down to its unit, sign and range.

## Quantities

- **Axes:** x forward, y left, z up, right-handed. This holds for the world, the body and a wheel, whose axle is y. Rotations follow the right-hand rule, and whatever has a side is positive to the left: steering, yaw, lean, slip, the offset from the centreline, and the torque at the rim of a steering wheel. The body's origin is its centre of mass.
- **Units:** SI, with angles in radians and engine speeds in rad/s. Torque at the rim is in N m, and only `game/wheel` turns it into the share of its strength that a motor is told. Only the last step before a person converts, with the constants of `tb_types`: km/h, rpm and degrees exist on the screen, and in comments and reports. The one exception is the temperature of tyres, which is in degrees Celsius everywhere.
- **Numbers:** `f64`. Pictures and sound are `f32`, and places in a picture are relative to the camera before they are narrowed.
- **Wheels** are arrays of four: front left, front right, rear left, rear right. Colours are linear RGBA. Matrices are stored column by column.
- **Names** are whole words in British English, without the unit: `engine_speed`, not `engine_rpm`. Booleans begin with `is_`, `has_` or `wants_`. The comment on a field gives its unit and sign, unless they follow from this page.
- **Ranges:** steering is -1 to 1, and pedals are 0 to 1. A public function takes any number without panicking and says in its comment what it does with one that isn't finite. `math::clamp_finite` and `math::divide_or` help.

## Time

- A tick is `DT`, which is 1 ms. Time in the simulation is a count of ticks, never a sum of seconds. Lap times are ticks too.
- A `Snapshot` is the car at the end of a tick. Its `epoch` changes with every jump: a reset, a recovery or a reload. Never blend, difference or time across two epochs.
- Shifts are counters that wrap, not levels. Compare them by `wrapping_sub`.

## Packages

```
game                                             the program: window, threads, files
laps                                             which laps count, the ghost and the gap
session                                          runs input and sim on a thread
tb_backend | view  settings  audio  store  model | simlab
           |       hud  menu  input  setups      | car_file  codec  trace
           |       canvas                        |
           |                                     | tape
           |                                     | racecraft
           |                                     | race  driver
           |                                     | sim  chassis  powertrain  tyre  aids  |  track  |  timing
types   text                                     plain data; the parser of data files
math
elementary
```

Each group knows only what is below it.

- **The physics never depends on the screen side,** and `view`, `hud`, `menu`, `input` and `audio` depend on neither the physics nor the backend. They see a car as a `Snapshot` and a `CarInfo`. `model`, which reads the car's model, is like them, but uses `codec`. `track` and `timing` don't know the car's crates: a car finds the ground through the trait `Road`. `tools/check_packages.py` enforces all this in `ci.sh`, from the rules at its top.
- **A race** is `sim/race`: phases, laps, places and putting back, for whoever gives the orders. It doesn't know the opponents, so that a server can use it for people alone. `sim/racecraft` has the opponents, and its `Contest` joins the two, also on a server that fills the grid with them. `sim/race/tape` records what the people did.
- **A session** (`game/session`) holds a drive or a race and never changes from one to the other: the game stops the old session and starts a new one. A race gives no notes of laps, so nothing that a tow made quicker is ever kept. `Hands` is the one place where a `RawInput` becomes a `ControlInput`. The other cars come from `read_all`, as plain data that doesn't say who drives them.
- **A drive on a server** has its rules in `net/host` and the player's side in `net/guest`. Both get bytes and the time, and know neither a socket nor a clock, so a test can play a whole evening between them on a made-up net. `net/wire` has the packets, `net/link` the sockets, and `server` the program. Whatever arrives is checked in `wire` before anything is calculated with it. A player's result is what the server says, and nothing of it is kept as a lap of their own. `game/online.py` and `server/check.sh` run all of it together.
- **`types` and `math` are below everything,** so each change to a signature there proves every crate again. Only the orchestrator changes `types`.
- **A new page** is a file in `game/src/screens/`, whose parent `screens.rs` says how to add it. `menu` turns its plain data into rectangles and presses into answers.
- **A new setting** is an entry in `game/settings/src/all/table.rs`, which gives it a place on its page and in the file, and a line in `Game::apply` in `game/src/game.rs` that does what follows from it.
- **A file of the player's** goes through `game/store`, on its thread, since a save takes longer than a frame. The package that owns such files has a constant `Kind`, and checks what it reads.
- **`setups` is the one screen package that reads a car's file,** through `car_file`, since a setup is a changed car file. It never drives.
- **What is drawn** is a `Shape` whose corners have a `Finish`: a colour, a `Material`, and how much of the sky they see. The table of the materials is in `backend/shaders/light.glsl`. What lies flat on the ground throws no shadow.
- **The car's model** is `content/cars/NAME.model`, beside `NAME.car`. [assets/cars](../assets/cars/README.md) says how it is made and converted. Without one, or with one whose wheels don't fit the car, the game draws a made-up body.
- A `lab` folder has a tool to look at one package. It may use everything.

## Determinism

The same program with the same inputs gives the same bits, and stock Rust gives them too. `ci.sh` compares the two. In `sim/`, `simlab/` and all that the simulation's thread runs:

- Call `elementary::sin`, `cos`, `atan` and `atan2` instead of the methods of `f64`, and use no `tan`, `exp`, `powf` or `mul_add`. `sqrt` is fine.
- Read no clock, no file and no random numbers, and don't depend on the order of a hash map. The seed of a race comes in as data, and all that its next tick needs is in `race::Field` and `racecraft::Contest`, not only in `sim::State`.
- Everything that changes the next tick is in `sim::State`, also with several cars in `sim::Together`, and `sim/sim/src/all/hash.rs` hashes each field. `sim/fields/src/all/state.rs` names each one too, so that recordings hold it.
- `simlab/physics` tells when a change makes the car drive differently, or times laps differently. `ci.sh` then fails until you run `physics rounding` or `physics driving`, as it explains. The second one ends the players' best times, so say so in the commit. After a merge of two such changes, run it once more.
- `simlab/race` does the same for races. If `races rules check` fails, run `races rules write` and commit what it writes. Recordings of races from before can't be played then.
- `a + b + c` in another order has other last bits. If you rewrite a formula, compare the hashes of `simlab hashes`, and say so if they change.

## Tyres in tests

A tyre that warms and wears changes the car during a test. So `simlab`, its programs and the input lab hold the tyres warm and new, unless the car's name asks for others: `@live`, `@cold-start`, `@worn` and more, behind the file or alone, as [garage](../simlab/garage/src/all.rs) says. Only code can hold them, through `sim::Car::with_held_tyres`. The game's tyres are always live, and so is a car straight from `parse_car`.

## Data files

[text/src/all.rs](../text/src/all.rs) shows the format with an example, and [roadster.car](../content/cars/roadster.car) is a real file. Units are SI. Write above each value where it comes from, with the calculation. Code reads a file with `tb_text::read`, asks for each field once, checks ranges with `Reader::refuse`, and is tested with mutated files, as in [car_file](../sim/car_file/src/all/tests.rs).

`content/tracks/NAME.line` is the practised line for `NAME.track`, which the opponents drive. It belongs to one track and one car, and names both by a digest. After a change to the track, the car, the physics or the driver, `ci.sh` says if the line is another one now, and what to do.

## Setups of the car

`[setup]` in the car's file says which of eight values a player may change, how far, and by which limits, and [M2-SETUP.md](M2-SETUP.md) says why. After a change to the car's values, the tyres, the aids, the kerbs or those ranges, run `tools/check_setups --all`, which takes 25 minutes. If a setup spins too early, tune `limits`. If only Standard has a new number, look first whether the car itself has become loose.

## Adding a package

1. Copy the shape of `sim/tyre`: `BUILD.bazel`; `src/lib.rt`, which only names the target and exports `all`; the code in `src/all.rs` and `src/all/*.rs`. The crate has the target's name, which can't be `core`, `alloc`, `std`, `os`, `access`, `heap` or `global`.
2. Put it into `sim/` if the simulation or `simlab` uses it, and else into `game/`. Each also needs `src/stock.rs`, for stock Rust, and a place in the list of `sim/stock.sh`, or of `tools/windows/build` and `tools/macos/common.sh` if it is in `game/`.
3. Add a `rattle_test`, with `proved = False` as everywhere. Rattle doesn't find tests by itself. A program that links the backend needs `cc_deps = []` and `foreign_stack = 4 << 20`.
4. Keep a crate near 1,000 lines without its tests.
5. Run `tools/rbuild test //PACKAGE:test` often, and `./ci.sh` before you report.

## Windows

The game for Windows is the same source, compiled by stock Rust and Clang without proofs. [WINDOWS.md](WINDOWS.md) has the details, and `ci.sh` builds and compares it. `tools/windows/setup` gets the toolchain once per machine.

- C in `backend/` uses SDL and standard C. What only Linux has goes behind `#ifndef _WIN32`.
- C functions are declared only in the one block of `backend/tb_backend/src/all/ffi.rs`, with numbers, references to structs, and slices as arguments. `stock.py` beside it stops at anything else, because stock Rust passes a slice to C in another way.
- Run programs for Windows with `tools/windows/wine`, and never with Wine itself, which would play sound. Never start Xwayland without a folder for its sockets of its own, as that script has: it breaks the owner's desktop.

## Traps in Rattle

Write plain Rust, as in the crates here, and the proofs are automatic. The [spikes](SPIKES.md) have the details. What has cost time so far:

- **A proof shows memory safety and nothing else.** Wrong physics, a bad index, an overflow and an endless loop all pass it. A panic ends the program, and `catch_unwind` can't stop it.
- **A green build is no evidence of a proof,** since `proved = False` builds green too. `tools/verdict.py` looks. A failed build also leaves the old program in `bazel-bin/`, so read the build's result before you measure.
- **Tests can't print** in a library, and a failure only says that something panicked, without the message or line. Split a test to find the place. A test that doesn't compile breaks the crate itself.
- **Not in the dialect:** `include_bytes!`, `std::arch`, constants that depend on a type parameter, and some rarer methods. A method exists if `rattle/library/{core,alloc,std}/src` in the toolchain has it.
- **Not proved automatically:** raw pointers, `UnsafeCell`, `from_raw_parts`, and `Send` or `Sync` written by hand. Copy with `to_le_bytes`, and hand over between threads with a `Mutex`. `Any` and a few other parts of `std` aren't proved at all.
- **Closures, iterators, generics, trait objects, hash maps and `?` work.** Code in the step stays generic, without `dyn`, and without allocating.
- **A clock or a sleep needs `#[unconfined]`,** which only a `.rt` file can say. See `game/session`.
- **`println!` panics** if nobody reads the output. The game uses `writeln!` and drops the error.
- **Structs that cross to C** need a line in `backend/tb_backend/layout`, since a verdict doesn't compare them with the header.
- **Returning more from the step costs time:** 96 more bytes took 1.5% longer. Measure with `simlab/bench/run.sh`.
