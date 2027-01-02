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
starting                                         the command line and the test scripts
pages  telling  spectator                        open pages; what one is told of a race; cameras for who watches
training                                         which exercise comes next, and its starts
content                                          what the program reads from files
roadline                                         the racing line on the road
weekend                                          the rules of a race weekend
coach                                            what the game and the player's AI agent write for each other
chart                                            curves, bars, large numbers and tables on a board, as plain data
agent                                            the program that the player's AI agent starts, beside the game and not in it
laps                                             which laps count, the ghost and the gap
session                                          runs input and sim on a thread
tb_backend | view  settings  audio  store  model | simlab
           |       hud  menu  curtain  input  setups | car_file  codec  trace
           |       canvas   scenery (on track)   |
           |                                     | tape
           |                                     | approach
           |                                     | racecraft
           |                                     | race  driver  exercise (on timing)
           |                                     | sim  chassis  powertrain  tyre  aids  |  track  |  timing
day (below view)                                 the sun's way over the sky and its light, by the hour
types   text                                     plain data; the parser of data files, and `text/json`
math
elementary
```

Each group knows only what is below it.

- **The physics never depends on the screen side,** and `view`, `hud`, `menu`, `input` and `audio` depend on neither the physics nor the backend. They see a car as a `Snapshot` and a `CarInfo`. `model`, which reads the car's model, is like them, but uses `codec`. `track` and `timing` don't know the car's crates: a car finds the ground through the trait `Road`. `tools/check_packages.py` enforces all this in `ci.sh`, from the rules at its top.
- **A race** is `sim/race`: phases, laps, places and putting back, for whoever gives the orders. It doesn't know the opponents, so that a server can use it for people alone. `sim/racecraft` has the opponents, and its `Contest` joins the two, also on a server that fills the grid with them. `sim/race/tape` records what the people did.
- **The judge of a race** is `sim/stewards`. It gets where each car is and which cars hit each other, once a tick, and says who drove into whom, who gained time off the road, which flag a car sees and which car should be see-through. It knows no cars, no track shape and no race, so its tests use made-up ones. A race asks it only after `Race::with_rules`, `Race::with_penalties` or `Race::with_reference`. The game does that for races alone as the setting `rules` says, and a server as its `server.txt` says, but never with penalties. Without it, a race is the same to the last bit as before there was a judge. The game's races also give it a `Reference`, how long each kind of car needs for each 20 m at its best, which `Contest::with_rules` makes of the opponents' line. `races judge` watches races from outside and says how good it is, `races clean` says how often it would blame somebody who never left the road, and `races judged FILE...` lists what it sees in recorded ones. **Set its numbers with `races judge --tune` only,** which has seeds of its own, and look at the others once at the end.
- **Incident points** are in `sim/stewards/src/all/points.rs`: what happened to a car, what it costs by the table of [PENALTIES.md](PENALTIES.md), and the sums. They say nothing about blame. A race counts them with the rules on, and with penalties too many bring the black flag. `races points` counts them from outside with `race::Counted`, in races of opponents or in recorded ones.
- **An exercise,** the same piece of the track again and again, is a mode of the drive alone. `sim/exercise` has its rules and sees only snapshots. `game/session/src/all/practice.rs` keeps the last seconds of the drive for the lead-in, and says who drives in each tick. Meanwhile the lap's clock and the drive's notes hear nothing. `sim/approach` lets the computer's driver drive to another start for it, on a thread of its own. [PRACTICE.md](PRACTICE.md) has the plan.
- **A race weekend** is `game/weekend`: which part is open, which laps are used up, the table and the grid. Servers don't use it: their qualifying is a phase in `net/host`. It drives nothing, and hears of the player's laps by the session's notes. `game/content` has the opponents' laps of practice and qualifying, which they drive on a thread. `Game` keeps the weekend beside the session, since it outlives each of its drives, and `game/src/game/weekend.rs` joins them.
- **Watching a race:** `game/moment` is all that a frame shows of a race, and whose car is watched. `game/spectator` has the cameras and keys, and `view::Shot` what a camera needs. None of them knows whether the race is on this computer or on a server. Whoever broadcasts from a server has no car: the session gives them all cars as others, and `game/src/game.rs` puts one of them in the picture. The lap and sector times of a server are its own, from the board. `game/caption` has the graphics for viewers and draws a `Story`, which `game/telling` makes of the race. A new graphic goes into `Graphic`, and so gets a switch, but needs a key and a line of help in `game/src/screens/graphics.rs`.
- **While a track loads,** `game/curtain` has what is in front of the world: the darkness, the fades, and the track's outline, whose line shows how far things are. It gets the time and a share, and knows no clock. `content::files::Progress` says how far the thread is that makes the track, and `game/src/loading.rs` draws the frames meanwhile. Between two loadings, the outline is on the card of the start screen. A game for tests has no fades and waits for nothing, which `play.rs` decides.
- **The racing line on the road** is `game/roadline`: dashes at fixed places on the opponents' line, and for nine paces how fast one may be at each. Their colour goes by the car's speed. `content::guide` reads it for the player's car and picks the pace when a lap begins, and `view` draws it. The rubber on the road lies on the roadster's line, which `content` puts into the scene, and without a line it goes by the rough sum in `game/scenery/src/all/speed.rs`.
- **What the game reads from files,** cars and tracks with their pictures, the setups that are worn and what a race needs, is `game/content`, on threads of its own. It never draws.
- **A session** (`game/session`) holds a drive or a race and never changes from one to the other: the game stops the old session and starts a new one. A race gives no notes of laps, so nothing that a tow made quicker is ever kept. `Hands` is the one place where a `RawInput` becomes a `ControlInput`. The other cars come from `read_all`, as plain data that doesn't say who drives them.
- **A drive on a server** has its rules in `net/host` and the player's side in `net/guest`. Both get bytes and the time, and know neither a socket nor a clock, so a test can play a whole evening between them on a made-up net. `net/wire` has the packets, `net/link` the sockets, and `server` the program. Whatever arrives is checked in `wire` before anything is calculated with it. A player's result is what the server says, and nothing of it is kept as a lap of their own. `game/online.py` and `server/check.sh` run all of it together.
- **The player's AI agent** starts `agent`, which speaks MCP by `agent/mcp`. It meets the game only through files, by `game/coach`, `game/laps/head` and `sim/trace`. It has no simulation, and `tools/check_packages.py` refuses code in it that connects, starts, changes or deletes anything. [PRACTICE-AGENT.md](PRACTICE-AGENT.md) has the plan.
- **`content/tracks/NAME.corners`** has the corners for that agent, and the loading screen counts them. `tools/track/track.py` writes it with the track.
- **`types` and `math` are below everything,** so each change to a signature there proves every crate again. Only the orchestrator changes `types`.
- **Pages by the player's agent** come as plans with `[page]`, whose form is `game/coach/src/all/page.rs`. The agent's program has taken the curves out of the drives already, so the game looks for nothing. `game/pages` turns a page into a `chart::Board`, and `game/chart` lays that out and draws it. A new kind of block needs all three, and `agent/src/pages.rs` for the agent. [COACH-PAGES.md](COACH-PAGES.md) has the plan.
- **The first drive** of a new player is `game/firstdrive`: which part comes, when it is over, and every word on the display. `game/src/game/first.rs` asks the computer for the starts and follows the car, and `game/pages` has its pages. New is whoever has no laps, no recordings and no settings that say they have driven. After a change to its places or speeds, or to the roadster, run `game/check.sh first`, which makes each of its starts. `tools/install-test --new-player WORDS` adds an entry that starts with an empty folder each time.
- **The program `game` holds only what needs the backend or `Game`.** All else goes into a package below, such as `game/telling` or `game/pages`, and so does whatever has a test. A test in `game/src`, or anything else for tests alone, would make each build prove the whole program twice. `tools/check_packages.py` refuses it, and also more than 10,000 lines there. [SPLIT-GAME.md](SPLIT-GAME.md) says why.
- **A new page** is a file in `game/src/screens/`, whose parent `screens.rs` says how to add it. Which pages are open, and whether the car waits for them, is `game/pages`. `menu` turns its plain data into rectangles and presses into answers.
- **A new setting** is an entry in `game/settings/src/all/table.rs`, which gives it a place on its page and in the file, and a line in `Game::apply` in `game/src/game.rs` that does what follows from it.
- **The player can move eight parts of the display,** so none of them may work out its own place: it draws in the `Grid` that it gets, and `game/hud/src/all/places.rs` says where that is and how much room it takes. What a driver must not miss stays where it is and is drawn after them. [DISPLAY.md](DISPLAY.md) has the rules.
- **The player's test of the graphics card,** under Settings, Display, is `game/src/graphics_test.rs`. It draws at 1920x1080 out of sight, at each quality: 24 places round the track as the driver sees them, and the seven views of twelve cars that `--measure` has too. The words, the advice and the text for Discord are in `telling::graphics_test`. It times the graphics card alone, by the quickest tenth of each view's images, since a card with little to do slows its clock down. So its times are a little shorter than the medians of `--measure`. Compare only results of the same car and track. Nothing is ever sent by itself.
- **A file of the player's** goes through `game/store`, on its thread, since a save takes longer than a frame. The package that owns such files has a constant `Kind`, and checks what it reads.
- **`setups` is the one screen package that reads a car's file,** through `car_file`, since a setup is a changed car file. It never drives.
- **A track's picture** is made by `game/scenery`: meshes, and the cameras beside the track. It alone may use `Track::parts`, which shows what a track is made of. So the server and `simlab` carry no picture.
- **Images of surfaces** are in `content/images`, one file for each `tb_types::Images`. `tools/images/pack` makes them from scans, and `scenery::ImageFile` reads them. An image multiplies the colour of a corner, and its mean changes nothing, so from afar a surface has the colour that the code gives it. Which layer a material has is in `backend/include/tb_material.h`. Without a file, the game draws plain colours.
- **Trees** are `content/images/sheet.images`, with the pictures of their branches, and `trees.shapes`, both made by `tools/trees/build`. `scenery::read_trees` reads the shapes, `scenery::trees` says where they stand, and `game/view/src/all/woods.rs` picks a shape for each distance. [assets/trees](../assets/trees/README.md) says how to change them.
- **Smoke, dust, spray and marks** change only the picture. `game/effects` works out from each car's snapshots what its wheels leave behind, in ticks, so that a slow PC shows as much as a fast one. `game/view` draws it as see-through pieces. There are at most 480 pieces of smoke and dust and 4,000 of marks, and the oldest go first. A car that drives cleanly leaves nothing. On a wet road there is only spray, behind every car that is quick enough, and at most 960 pieces of it. `forest in smoke` in `--measure` is the dearest case: it may take 0.4 ms longer than the limit of the slowest view.
- **The hour of the day** changes only the picture. `game/day` turns an hour into the sun's direction and all colours of light and sky, from a few sets of numbers by the sun's height. At 15:00 they are those that the tracks were painted for. `--hour 18` works with `--looks` and `--measure`, so look at a change to light or shadows in the evening too: a low sun throws far longer shadows. Look at 23 as well: whatever only the sun or the sky lights is nearly black then. [DAY-NIGHT.md](DAY-NIGHT.md) has the plan.
- **What stands beside a track** is in its `.scene` file, which `scenery::read_scene` reads. Things of solid material go into a `Builder` as they are, and a picture on them comes from the third sheet, whose places are in `game/scenery/src/all/sheet.rs`. [assets/beside](../assets/beside/README.md) says how to change people and boards. Wire is `Material::Net`, drawn with `Draw::GLASS`. With that flag, `Material::Plain` is soft shade on the ground, and its colour doesn't show.
- **What lies on a surface:** `Vertex::under` puts a share of a second material over the first, for rubber and for edges that wear into each other, and `Vertex::placed` says where on its material a corner is. `backend/shaders/light.glsl` says what each material makes of its place.
- **Leaves** and other flat things with holes are drawn with `Draw::LEAVES`, in the scene's order together with what is solid, so list first what hides the most.
- **What is drawn** is a `Shape` whose corners have a `Finish`: a colour, a `Material`, and how much of the sky they see. The table of the materials is in `backend/shaders/light.glsl`. What lies flat on the ground throws no shadow.
- **What shines in the dark** is `Material::Lantern`: dull by day, and at night as bright and as warm as `Builder::kindle` says. In a car's model it is what has the material "marking" in the cabin. That lights nothing around it. The light of `[lamps]` and `[masts]` on the ground is one image from above, which `scenery::pools` works out as the track loads, for `Images::Pools`. A car's headlamps are a formula in `light.glsl`, and shine through whatever is in their way.
- **The car's model** is `content/cars/NAME.model`, beside `NAME.car`. [assets/cars](../assets/cars/README.md) says how it is made and converted. Without one, or with one whose wheels don't fit the car, the game draws a made-up body.
- A `lab` folder has a tool to look at one package. It may use everything.

## Determinism

The same program with the same inputs gives the same bits, and stock Rust gives them too. `ci.sh` compares the two. In `sim/`, `simlab/` and all that the simulation's thread runs:

- Call `elementary::sin`, `cos`, `atan` and `atan2` instead of the methods of `f64`, and use no `tan`, `exp`, `powf` or `mul_add`. `sqrt` is fine.
- Read no clock, no file and no random numbers, and don't depend on the order of a hash map. The seed of a race comes in as data, and all that its next tick needs is in `race::Field` and `racecraft::Contest`, not only in `sim::State`.
- Everything that changes the next tick is in `sim::State`, also with several cars in `sim::Together`, and `sim/sim/src/all/hash.rs` hashes each field. `sim/fields/src/all/state.rs` names each one too, so that recordings hold it.
- `simlab/physics` tells when a change makes the car drive differently, or times laps differently. `ci.sh` then fails until you run `physics rounding`, `physics rules`, `physics wet` or `physics driving`, as it explains. `physics rules` is for a change of nothing but which laps count, and refuses if a car drives differently or a lap takes another time. After one that only the wet notices, run `physics wet`, which leaves the dry alone. Only `physics driving` ends the players' best times of the dry, so say so in the commit. After a merge of two such changes, run it once more.
- `simlab/race` does the same for races. If `races rules check` fails, run `races rules write` and commit what it writes. If `racecraft::RULES` has changed, recordings of races from before can't be played then. If only `JUDGE` has, that is so for races with the rules on.
- `a + b + c` in another order has other last bits. If you rewrite a formula, compare the hashes of `simlab hashes`, and say so if they change.

## Tyres in tests

A tyre that warms and wears changes the car during a test. So `simlab`, its programs and the input lab hold the tyres warm and new, unless the car's name asks for others: `@live`, `@cold-start`, `@worn` and more, behind the file or alone, as [garage](../simlab/garage/src/all.rs) says. Only code can hold them, through `sim::Car::with_held_tyres`. The game's tyres are always live, and so is a car straight from `parse_car`. Where a check expects something else of a racing car on slicks, `garage::expected` gives its limit, and a comment says why.

## Data files

[text/src/all.rs](../text/src/all.rs) shows the format with an example, and [roadster.car](../content/cars/roadster.car) is a real file. Units are SI. Write above each value where it comes from, with the calculation. Code reads a file with `tb_text::read`, asks for each field once, checks ranges with `Reader::refuse`, and is tested with mutated files, as in [car_file](../sim/car_file/src/all/tests.rs).

`content/tracks/NAME.CAR.line` is the practised line for `NAME.track` and `CAR.car`, which the opponents drive. It belongs to one track and one car, and names both by a digest. After a change to the track, the car, the physics or the driver, `ci.sh` says if the line is another one now, and what to do.

`content/tracks/NAME.cameras` has the fixed cameras of `NAME.track` for whoever watches a race, and says itself how it is written. A camera that doesn't show the car all along its stretch is left out, and the log names its line. The tests of `game/spectator` want none left out for a shipped track, so run them after a change to a track or its cameras.

`content/tracks/NAME.scene` says what stands beside `NAME.track`: the track's name on the gantry and some boards, what the walls are made of, fences, boards, pits, marshals, masts, bridges, vines, banks, chapels and more trees. For a town by the sea it has rows of houses and of what else stands along a street (containers, halls, gardens, a town wall), quarters that say how the houses there look (`game/scenery/src/all/taste.rs`), lanes and squares that leave a gap in all rows, gates over the road, landmarks at places of the map, lamps, paving up to a distance from the centreline, and shores, beyond which there is water in place of land. Its comments explain each section. It belongs to how things look, never to how a car drives, since recordings and records hold the hash of `.track`. Without it, all walls are of concrete, and no name stands over the start. A bank raises the ground only in the picture, and only behind a wall: trees, vines and chapels stand on it, and marshals, masts, boards and stands don't, so they have to be elsewhere. It needs a wall all along. Below grandstands, pits, chapels and landmarks that would hang over a slope, `game/scenery/src/all/terraces.rs` lays earth by itself, also only in the picture and from 3.5 m behind a wall on, since boards, lamps, masts and marshals stand on the ground before that. It also ends 1.5 m before houses and the sea. So what hangs without a wall in front of it, or close behind one, still does. A house, landmark, lamp or chapel without room is left out, and nothing says so: look at the pictures.

## Setups of the car

`[setup]` in the car's file says which of eight values a player may change, how far, and by which limits, and [M2-SETUP.md](M2-SETUP.md) says why. After a change to the car's values, the tyres, the aids, the kerbs or those ranges, run `tools/check_setups --all`, which takes 25 minutes. If a setup spins too early, tune `limits`. If only Standard has a new number, look first whether the car itself has become loose.

## Adding a package

1. Copy the shape of `sim/tyre`: `BUILD.bazel`; `src/lib.rt`, which only names the target and exports `all`; the code in `src/all.rs` and `src/all/*.rs`. The crate has the target's name, which can't be `core`, `alloc`, `std`, `os`, `access`, `heap` or `global`.
2. Put it into `sim/` if the simulation or `simlab` uses it, and else into `game/`. Each also needs `src/stock.rs`, for stock Rust, and a place in the list of `sim/stock.sh`. If it is in `game/`, put it in `game/stock-crates.txt` instead (read by `tools/windows/build`, `tools/release/stock-linux-inside`, `tools/macos/common.sh`, `tools/macos/check` and `tools/web/build`). `tools/check_packages.py` finds a missing one.
3. Add a `rattle_test`, with `proved = False` as everywhere. Rattle doesn't find tests by itself. If they take more than about 20 s, give it `o3 = True`, which mostly halves that. If they still take a minute, use `rattle_sharded_test` from [tools/shards](../tools/shards/shards.bzl), which runs them side by side and says so if one gets no result. A program that links the backend needs `cc_deps = []` and `foreign_stack = 4 << 20`.
4. Keep a crate near 1,000 lines without its tests.
5. **An `.rs` root** is only for what was once part of the program `game` and reads clocks, files or the net, such as `game/content`. With `src/lib.rs` in place of `src/lib.rt`, no function has to say `#[unconfined]`, so nothing says any more which of them do that. The proof of memory safety is the same. `MAY_HAVE_RS_ROOT` in `tools/check_packages.py` lists these packages.
6. While you change the program, `tools/rbuild run //game:game.dev` proves what has changed in about 15 s, without a verdict.
7. Run `tools/rbuild test //PACKAGE:test` often, and `./ci.sh` before you report.

## Running the checks

[AGENTS.md](../AGENTS.md) says when to run which, and what a new check has to be worth.

On 2026-12-26, on the owner's PC with nothing else to do and with the proofs in the cache, `ci.sh` took 3 minutes, `game/check.sh` just under 6, and the lap in real time 3 and a half more. One part takes from 5 s to 80 s.

**The game,** `game/check.sh`:

| To run | Command |
|---|---|
| Only what a change touches, without the proofs | `game/check.sh settings pad` |
| Only what didn't pass last time | `game/check.sh --failed` |
| Everything, as `tools/merge` does | `game/check.sh` |
| Everything and a whole lap in real time, before a release | `game/check.sh --release` |
| The names | `game/check.sh --list` |

- **A part is a file** in `game/check/parts`. Its first line says what it is about. It makes all the files that it needs, since it runs alone, or beside any other. What the parts share is in `game/check/common.sh`.
- **Up to eight parts run side by side,** each on an invisible screen of its own. A part that measures time has a second line that begins with `# Alone:` and gives the reason, and nothing else runs on an invisible screen then, also none of another worktree.
- **`fail` or `late`:** a part says `fail` for what is wrong however busy the PC is, and `late` for what a busy PC can cause too, such as a dropped tick, a gap in the sound, or a key that came too late. If a part was only late, and ran beside others or while the PC was busy, that is "not measured": it runs again by itself, up to three times. Before the later ones it waits for a quiet PC, for two minutes at most in a whole check. A part that doesn't measure time and says the same twice isn't tried again. None of this counts as passed. If it can't be measured, the whole check fails and says so. A part that is late on a quiet PC has failed.
- **`--fast` for scripts:** the game then waits for no screen and no clock. Each image is a sixtieth of a second for the car, however long it took, so the same script gives the same recording to the last byte. It works only with `--script`, and says nothing about sound or an even pace. Use it for a check that isn't about time.
- **What a part said** is in `target/check/NAME.txt`, and `target/check/history.txt` has how long each run took and how busy the PC was.

**Everything else,** `ci.sh`: its steps run side by side, as far as they allow it. `ci.sh --list` names them, `ci.sh STEP...` runs only these with what they need, and `target/ci/STEP.txt` has what each one said. A new step gets a line in the list at the top, with its threads and memory, and a place in `step`. `all` in place of the threads is for a step that measures time. A whole run that passes is written down with `tools/ci_passed`, and a release then needn't repeat it: see [ITCH.md](ITCH.md). A step that uses something new from outside the repository needs it in the lists at the top of that file.

**Background simulations** (`races`, `check_setups`, labs outside `ci.sh`): run them through `tools/simrun [--threads N] [--] COMMAND` so worktrees share a thread budget, run at low CPU/IO priority, pause new jobs while timing-sensitive checks (`ci.sh` `speed`/`stock-speed`, or the `# Alone:` parts and quiet retries of `game/check.sh`) hold the floor, and let smaller queued jobs backfill idle slots ahead of a larger waiting job during its first 60 s. `tools/simrun status` shows active and queued jobs.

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
