# Splitting the program `game` into smaller crates

Status: a plan of 2026-12-27, reviewed by four models and agreed to by the owner the same day. Steps 1 to 5 are done, and section 9 has what they brought. Sections 1 to 7 are the plan as it was before. The decisions are in section 8.

## Overview

Building `//game` proves the same 12,688 lines twice, side by side, in a build tree with too little memory for both. From the evening of 26 December to the next noon, 39 builds failed that way, half of them after more than four minutes.

1. **It is size, not a few expensive functions.** The ten largest functions make 4% of the proof. `game/src` has more than doubled since 24 December.
2. **One line ends the thrashing.** Bazel believes that each of the two proofs takes 3.5 GB, and starts both. They take 3.5 and 4.4 GB, and there is room for 5.3 GB. A larger reservation for `game` in `game/BUILD.bazel` makes them run one after the other.
3. **The second proof is there only for the tests in `game/src`.** The verdict doesn't read it, and Rattle leaves it out if a crate has no code for tests. So all 74 tests move into packages below, with the code that they test, and are proved there as they are today.
4. **Three crates, `content`, `spectator` and `telling`, take 4,100 lines** out of `game`, 59 of the 74 tests with them. In a rehearsal the game compiled that way without proofs, and the open branches still merged.
5. **The last 15 tests bring the most.** Once they have moved too, a change in `game.rs` proves `game` once and not twice.
6. **Then stop splitting, and keep `game` small.** The largest step is then the verdict, which reads the whole program and gets no smaller by splitting. At today's pace the gain would be gone in days, so new code has to go into the packages below.

One wish can't be met fully: a usual change will still prove `game`, since 99 of the last 106 changes touched something that stays there.

| For a change in `game.rs` | Today | After step 1, measured in a similar way | After step 5, estimated |
|---|---|---|---|
| Time, if nothing else runs in the tree | 100 to 960 s, a failure, then 27 to 46 s alone | 55 to 95 s | 35 to 55 s |
| Largest step | 4.4 GB, with another of 3.5 GB beside it | 4.4 GB | 3.9 GB, the verdict |
| Peak of the tree, whose limit is 6.3 GB | At the limit | 5.3 GB | 4.9 GB |

## 1. What makes the proof large

### How it was measured

- **Memory and time of each step** come from watching the `rattle` processes of other agents' builds, four times a second. Shorter peaks are missed. I proved nothing with `game` or `session` in it.
- **How long steps took before** is in Bazel's shared cache, which notes when each saved step began and ended.
- **Which code makes the proof large** is in the files that a proof leaves in a build tree. They name each function. I shared the size of each file evenly among the declarations in it. That says how much proof there is, and not how long each part takes. The figures for modules are good to about a tenth, and those for single functions are rough.
- **To test the estimate,** I proved four modules of `game/src` (`cameras`, `script`, `servers`, `notice`) as a crate of their own, which I didn't commit. That was a trial by `.dev`, which leaves out a few checks and uses 24 threads instead of 12.

The scripts, the raw figures and the rehearsal are in `~/.local/share/trailbrake-split-game` on the owner's PC.

### What a build of `//game` does

| Step | Memory | Time when it had room | Reads |
|---|---|---|---|
| Contracts of `game` | 1.0 GB | 3 to 6 s | The contracts of the crates below |
| Proof of `game` | 3.5 to 3.6 GB | 14 to 26 s | The same |
| Proof of `game` with its tests | 4.0 to 4.4 GB | 17 to 38 s | The same |
| Types | 0.9 to 1.0 GB | 3 to 5 s | The proof of `game` |
| Verdict | 3.8 to 3.9 GB | 11 to 25 s | The proofs of all crates, but none with tests |

The 2.4 to 2.8 GB for each proof, as noted before, came from builds that ran both at once. I suppose that the limit had cut them short.

A tree may use 6.3 GB (`TREE_MB` counts in units of 1.05 MB), of which Bazel's server takes 0.9 to 1.0. So 5.3 GB are left, and the two proofs want 8. Rattle's rules reserve 3.5 GB for each, and `tools/rbuild` lets steps reserve 8 GB together, so Bazel starts both.

For all other crates that still fits, but at one place only just: the proof of `host` with its tests takes 2.6 GB and the verdict of `server` 2.6 GB. With Bazel's server, that is 6.2 GB.

### What the log shows

From `~/.cache/trailbrake/log.tsv`, 26 December 18:00 to 27 December 13:07:

- 39 builds reached the limit and failed. They took 176 minutes together, half of them more than 247 s, and the longest 964 s. `tools/rbuild` repeated at least 32 of them by itself, which it does only after the kernel has stopped something for its memory.
- The second try, alone with all the memory, mostly took 27 to 46 s. For it, an agent waited until all three trees were free, 97 minutes in sum, and nobody else could build meanwhile.
- 11 more reached the limit and passed, after 34 to 447 s.
- Some agents found a way out by themselves, `--local_resources=memory=7000`. Then no two proofs run side by side in the tree, of any crate. Three such builds with `game` took 56, 87 and 93 s, with peaks of 5.2 to 5.3 GB.
- Nobody has used `tools/rbuild run //game:game.dev` yet, which rechecks only what has changed.

### Size, or a few expensive functions?

Size. The proof of `game` without tests has 272 MB of files for functions:

| Part | Share |
|---|---|
| `game.rs` | 17% |
| `screens.rs` and the pages | 16% |
| `captions`, `standings`, `nearby`, `online`, `notice`, `servers` | 14% |
| `painter`, `loading`, `stage`, `looks`, `measure`, `picture`, `statistics`, `sound`, `rumble`, which are about the backend | 17% |
| `files`, `bodywork`, `cars`, `tracks`, `worn`, `racing` | 10% |
| `watching`, `cameras` | 6% |
| `play.rs` | 6% |
| `options`, `script` | 5% |
| `recording` | 4% |
| `wheel.rs` | 3% |
| What belongs to no module | 2% |

- **No function stands out.** The largest, `play::driven` and `options::parse`, have about 1% each.
- **Contracts and unsafe code play no part.** `game/src` has no `requires`, no `ensures`, no `unsafe` and no foreign function of its own. It calls the safe functions of `tb_backend`.
- **It grows fast.** `game/src` had 5,583 lines early on 24 December, 8,630 at noon on the 26th and 12,688 at noon on the 27th. Another 4,000 lines are about 1 GB more. So in one more day like the last, the proof with the tests won't fit into a tree even alone, and each build of the game will block all three trees.

### How good the estimates are

The estimates in section 4 come from the size of those files. The proof takes 0.84 GB, and 10 MB for each MB of them. With tests it is 1.02 GB, and also 10 MB for each. Only two points give each line: `game`, and the crate for the trial.

- **On `session`, a crate that I hadn't used for it,** the line gives 1.7 GB. Measured were 1.5.
- **Lines of code say less.** Over 84 proofs of all crates they explain three quarters of the differences in memory (r² = 0.75), and without `game` only half. What a crate depends on counts too.
- **So take each figure as good to about 0.3 GB,** and measure after every step.

### `game/session`

It isn't a problem of its own at the moment: 1.5 GB and 4 s, and 2.3 GB and 11 s with its tests. Both fit into a tree side by side. `online` is the largest part, with 26%. Once, both proofs still ran after 489 s, in a build that then left no line in the log. I don't know why. The tree's limit doesn't explain it, and the whole PC had no swap left at the time.

## 2. Is the proof with the tests needed?

**Not for the verdict.** It reads the proofs without tests. The other one is a check that Rattle's rule for a program adds to each build (`_validation` in `bazel/rules.bzl`). It proves the whole crate again together with its tests, since tests may see all that is private.

**It goes away by itself if nothing in the crate is only for tests.** The compiler compares the crate with and without tests, and if they are the same it writes an empty file (`theorem` in `compiler/cli/rattle/src/proofs.rt`). A single `#[cfg(test)]` on anything brings the whole proof back, also without a `#[test]`. For `game` the comparison itself will take a few seconds and about 1 GB, as its contracts do. I saw it only for three small crates, where it took less than 0.3 s.

So the way is to move the tests out together with their code. Nothing is proved less: each function and each test is proved in its new crate, and building `//game` proves the tests of all crates below it (`checks` in `bazel/proofs.bzl`).

What I looked at and don't propose:

- **Leaving the tests out of `game` by a feature,** so that only `game_fast` has them. It would take one line for each module, but the tests' own code would no longer be proved.
- **Switching Bazel's validations off.** It leaves out the tests' proofs of every crate, and nobody would notice if a full build did it too.

## 3. The crates

What stays in `game` is what holds the backend or works on `Game`: `main`, `game`, `play`, `painter`, `loading`, `stage`, `picture`, `looks`, `measure`, `sound`, `wheel`, `statistics`, `options`, `script`, `recording` and the pages. `rumble` stayed too at first. Since 2026-12-29 `game/input` says when a gamepad shakes, and `game` only passes it on.

| Package | Modules | Lines, and without tests | May use | Only for its tests |
|---|---|---|---|---|
| `game/content`: what the game reads from files | `files`, `bodywork`, `cars`, `tracks`, `worn`, `racing`, and `complain` | 1,001, 854 | `game/laps`, `model`, `scenery`, `session`, `settings`, `setups`, `store`, `view`, and `sim` | `game/menu`, from step 5 on |
| `game/spectator`: the cameras for who watches | `cameras`, `watching` | 1,145, 659 | `game/content`, `caption`, `moment`, `scenery`, `session`, `view`, `sim/track` and `text` | `sim/sim`, `sim/car_file` |
| `game/telling`: what drivers and viewers are told | `nearby`, `standings`, `captions`, `online`, `notice`, `servers`, and the paint of the other cars, from `painter` | 2,014, 1,130 | `game/content`, `caption`, `hud`, `moment`, `session`, `settings`, `store`, `view`, and `net`, `sim`, `text` | `sim/sim` |
| `game/pages`: what pages need that knows no `Game` | `screens/player`, and the stack of open pages | about 650, 420 | `game/content`, `hud`, `laps`, `menu`, `session`, `settings`, and `sim/race`, `sim/timing` | `sim/trace` |

All four may also use `types` and `sim/math`, as every package of the game may. `tools/check_packages.py` reads what only tests use as well, so its entries need both columns.

**`spectator` and `telling` don't know each other.** One function stands in the way today: the tests of `watching` use `online::in_window`, which says where something is in the window. It only knows a camera and a direction, so it moves to `game/view`, and both use it from there.

**No rule about foreign code or directions has to be loosened.** Only `tb_backend` and the program still touch foreign code. `tools/check_packages.py` needs one entry for each package, as `laps` and `setups` have, because the entry for all of `game/` allows only `types` and the mathematics.

**One rule needs an exception: the root of these crates is `src/lib.rs`, and not `src/lib.rt`.** In a crate with an `.rt` root, each function that reads a clock, a file or the net needs `#[unconfined]`, which an `.rs` file can't say. My first try failed on that, and with an `.rs` root it passed. The program itself has such a root, so the claim stays what it is today: memory safety, and nothing about input and output. Messages of panics stay too. [PLAN.md](PLAN.md) (section 4) and [CONVENTIONS.md](CONVENTIONS.md) have to name the exception, and `tools/check_packages.py` lists the four packages that may use it, so that none appears below `sim/`.

**The other files keep their names for things.** After `use content::{cars, files, racing};` in `main.rs`, `crate::files::stem` still works in every file of the program. So a move changes no line in the files that stay, apart from a few in three of them.

## 4. The steps

Each is a branch and a merge of its own, with `main` complete after each. In a step, the first commit only moves files with `git mv` and changes how they name each other. What has to be cut out of a file comes in a second commit.

| Step | What | Proof of `game` | Its second proof, with tests | New crate, without and with tests |
|---|---|---|---|---|
| Today | | 3.5 GB, 14 to 26 s | 4.4 GB, 17 to 38 s | |
| 1. A larger reservation | `proof_megabytes = 6500` for `game` | the same | the same, but not beside the first | |
| 2. `content` | 6 modules, 9 tests | 3.3 GB | 4.0 GB | 1.1 and 1.4 GB |
| 3. `spectator` | 2 modules, 16 tests | 3.1 GB | 3.6 GB | 1.0 and 1.4 GB |
| 4. `telling` | 6 modules and the paint, 34 tests | 2.7 GB | 2.9 GB | 1.2 and 1.8 GB |
| 5a. Single functions | 5 tests | 2.7 GB | 2.8 GB | |
| 5b. `pages`, and a check | 10 tests | 2.7 GB, 10 to 17 s | **None,** only a few seconds to see that | 0.9 and 1.2 GB |
| 6. Only if needed | See section 5 | 1.9 to 2.4 GB | None | 1.0 to 1.4 GB |

The figures of today are measured. All others are estimates, good to about 0.3 GB. A new crate takes 2 to 6 s for each of its two proofs.

### Step 1: a larger reservation

One attribute in `rattle_binary(name = "game")`. It only tells Bazel what may run at the same time, and gives no step more memory or fewer threads.

- **It counts for all five steps of `game`,** also for contracts and types, which take 1 GB. Beside any of them, only 1.5 of the 8 GB can still be reserved. That lets another crate's step for types run, which takes 0.5 GB at most, but no proof, no verdict and no contracts.
- **The figure is larger than what a step takes.** The comment has to say why: the 8 GB that Bazel hands out are more than the tree has. With 4,500, another crate's contracts would run beside the proof with the tests, and together with Bazel's server that is 6.2 of the tree's 6.3 GB.
- **What it costs:** in a build of everything, other proofs wait for the 50 to 95 s that `game` takes. The last such build took 480 s on a busy PC.

**`TREE_STEPS_MB = 7000` in `tools/rbuild`** came in at the same time, so that no two proofs of any crate run side by side in a tree. It doesn't take the attribute's place, since two crates' contracts could still run beside a proof of `game`. Going back to 8,000 brought nothing: after a real change in `types`, `build //...` took 1,043 s with 8,000 and 939 s with 7,000, with peaks of 5.1 and 5.3 GB. Other work kept the PC busy during both, so the difference says little. It stayed at 7,000 until 2026-12-29, when the PC got 64 GB: [S0](spikes/S0.md) has the present limits.

This step moves no file and can be merged at once.

### Steps 2 to 4: `content`, `spectator`, `telling`

**Before step 2,** repeat the rehearsal on the `main` of the day, this time with all 59 tests compiled and proved. The one so far compiled no tests, and left names in them that don't resolve, such as `super::online::in_window` and `super::files`.

`spectator` and `telling` use `content`, so that one comes first. For each:

1. **The package:** move the files. Add `BUILD.bazel`, with `const_eval = True` if a constant calls a function, `src/lib.rs`, `src/all.rs`, `src/stock.rs` and a `rattle_test`, and the entry in `tools/check_packages.py`. Take what is no longer used out of `_DEPS` in `game/BUILD.bazel`.
2. **What the tests include:** `include_str!("shipped/…")` is relative to the file, so the links go to `src/all/shipped/` of the new package. Remove those in `game/src/shipped/` that nobody uses any more.
3. **All four lists of crates for stock Rust,** after `setups`: `tools/windows/build`, `tools/release/stock-linux-inside`, `tools/macos/common.sh`, and the one of tests in `tools/macos/check`. If the last one is forgotten, the tests that moved no longer run on macOS, and nothing says so. So `tools/check_packages.py` also gets a check that each library of the game is in all four. It takes milliseconds.
4. **The documents:** correct what [CONVENTIONS.md](CONVENTIONS.md) says about the files that moved. Plans of finished work stay as they are.

Three things have to be cut:

- `online::invitation` takes the whole `Options`. It gets the car's path, the folder of the cars and the track instead.
- `livery` and its colours go from `painter.rs` into `telling`, with their test, since `captions` and `standings` use them too.
- `in_window` goes from `online.rs` into `game/view`, in step 3.

In the rehearsal, 39 lines changed in `game/src` besides the moves: in `main.rs`, `painter.rs` and `game.rs`.

### Step 5: the last tests

**5a, single functions.** They only move, and become `pub`:

| Tests | Now in | New place |
|---|---|---|
| 1, of the flag's banner | `game.rs` | `telling`, with `banner_of`, `ruling_text` and the 50 m of `STEP` |
| 2, of places and results | `screens/results.rs` | `telling`, with `rows`, `title_of` and `ordinal` |
| 1, of the order of the cameras | `painter.rs` | `content`, with `ANGLES`, which the painter then takes from there. `content` knows both `settings` and `view`. |
| 1, of what the wheel's motor is asked for | `wheel.rs` | `game/wheel/desk`, with `use_for`, which decides by that package's `Want`. What calls the backend stays. |

**5b, `game/pages`.** This is the only new code of the plan, so it gets a review of its own.

- **The player for laps,** with its 8 tests, `side` and `Shown`. It answers with a small type of its own, and `screens.rs` turns that into a `Step`.
- **The stack of open pages,** with the 2 tests of `screens.rs`. They check more than two flags: which page opens, what is closed for it, and that the key that pauses a race doesn't also wake it. So the whole stack moves, as `Stack<S>` for any kind of page `S`, which says of itself whether it is the results. `Pages` keeps the fault, the wheel and all that needs `Game`, and has a `Stack<Screen>` inside. The tests keep every assertion, with a small kind of page of their own.

The stack has these states, which today are spread over `stack`, `is_waiting` and `has_seen_results`:

| State | The car | Leaves it when |
|---|---|---|
| No page | Drives | A page opens |
| A page | Waits | It is closed, or another one opens |
| The results, and the race goes on | Drives | They are closed, another page opens, or the player pauses |
| The results, and the race waits | Waits | The player is back, by a key, a button or the focus, or as above |

- **The results of a race open once.** They close all other pages. If the player closes them, they stay closed until there is a race without results again, or another track.
- **Opening any page forgets the waiting,** also if the results open again.
- **An event wakes the race only if it already waited before that event.** So the key that pauses it doesn't wake it at once, but does when it is pressed again.
- **Another track** forgets the waiting and that the results were open, but leaves the pages.

**Then the second proof can go:** remove `rattle_test` from `game/BUILD.bazel`, since a test target without tests doesn't build. `tools/check_packages.py` then refuses `cfg(test)`, `#[test]` and a `rattle_test` for `game`, and says in which packages the test belongs. Without that, it would say "has tests, but no rattle_test", and the next agent would add one. A single test there brings back 3 GB and 10 to 25 s in each build. The check takes milliseconds.

**And the reservation goes down to 4,500.** It lets one other crate's contracts run beside the verdict, which takes 3.9 GB, but not two. No proof runs beside it anyway since `TREE_STEPS_MB` is 7,000. (Since 2026-12-29 a tree has 12 GB and does two proofs at a time: see [S0](spikes/S0.md).)

## 5. How to measure it, and when to stop

**After each step,** on `main` before and after, with nothing else in the tree:

1. Change a number in `game.rs`, run `tools/rbuild build //game`, and read time and peak in `log.tsv`.
2. The same with a function's body in the new crate. `game` itself must not be proved again then. Bazel's profile in the tree (`base/command.profile.gz`) lists the steps.
3. For memory of single steps, run `watch.py` from the folder of section 1 meanwhile. Note the verdict each time, since nobody knows yet how fast it grows.

If a step brings less than half of what the table says, stop and find out why before the next one.

**Stop splitting after step 5.** The proof of `game` then takes about as long as the verdict, 10 to 17 s against 11 to 25 s, and less memory. The verdict comes after it in every build and no split makes it smaller, so another crate would save 2 to 5 s of 35 to 55.

**Keep `game` small from then on.** In the last day, what stays in `game` grew by 1,500 lines without tests, and what moves out by as many. At that pace its proof is at 3.5 GB about two days after step 5. So:

- New code goes into a package below, unless it needs the backend or `Game`. CONVENTIONS.md says so.
- `tools/check_packages.py` refuses more than 10,000 lines in `game/src` (section 8). About 8,000 are left after step 5, and at 10,000 the proof takes 3.2 to 3.5 GB.

**Go on with step 6 when** the proof of `game` alone takes more than 3.5 GB, or more than 20 s on a quiet PC. There are two ways, and the first needs no decision:

- **`options` with `script`, and `recording`,** as two more crates: about 0.3 GB.
- **A package for the picture,** `game/stage`, with `painter`, `loading`, `picture`, `stage`, `looks`, `measure`, `statistics`, `sound` and `wheel`: about 0.5 GB. It would need the backend, and so a change of the rule in section 5 of [PLAN.md](PLAN.md). `stage.rs` also uses `play::scene_of`, which would have to move with it. The verdict would assume the same functions as today. I don't recommend it now, since it saves 3 to 5 s.

**The next limit is the verdict.** Its 3.9 GB grow with the whole program, and in a tree there are 5.3 GB. When it reaches 4.8 GB, `TREE_MB` in `tools/rbuild` has to be measured anew. (Since 2026-12-29 a tree has 12 GB and does two proofs at a time: see [S0](spikes/S0.md).)

**For everyday work,** `tools/rbuild run //game:game.dev` and the `.dev` of each new crate recheck only what has changed, without a verdict. How long that takes for `game` isn't measured. Whoever does step 1 measures it, and writes it into CONVENTIONS.md if it helps.

## 6. When, without disturbing others

What the open branches change against `main` (d22ffbe), at 13:35 on 27 December. `racecraft-duel` is merged.

| Branch | In `game/src` | Affected by |
|---|---|---|
| `abs-mend` | Nothing | |
| `touring-car-5` | Nothing, only `game/audio` | |
| `off-the-track` | `game.rs`, `notice.rs`, with 2 new tests, 1 in each | Steps 4 and 5 |
| `second-track-6` | `cameras`, `files`, `loading`, `looks`, `painter`, `stage`, two new links in `shipped/` | Steps 2, 3 and 4 |
| `night` | The same, since it holds `second-track-6`. More is to come, probably in `painter`, `stage`, `looks` and `options`. | Steps 2, 3 and 4 |

**The rehearsal:** in a separate clone I moved all 14 files at once and then merged `main`, `night`, `off-the-track` and `touring-car-5` into it, one after the other. All merged without a conflict, and Git carried the changes over into the moved files. `abs-mend` merges with the moves too, but not with `off-the-track`: both change `sim/racecraft/src/all/rules.rs`, which has nothing to do with this plan. What isn't committed yet isn't covered.

So:

1. **Step 1 now.** No branch touches `game/BUILD.bazel`.
2. **Steps 2 to 4 right after it, on one day, without waiting for a branch.** The branches merge over the moves, and with every day the proof comes closer to what a tree can hold. If `off-the-track` or `night` is ready on that day anyway, it goes first.
3. **Step 5 right after step 4,** when nobody else is in the middle of `screens.rs`, `player.rs` or `wheel.rs`. Look for new tests in `game/src` first: the 15 are those of c3909df, and `off-the-track` adds one in `game.rs`.
4. **One agent does all the steps, one at a time.** The orchestrator tells the others before the first merge which files move. They merge `main` into their branches before they go on in one of those files.
5. **What doesn't merge by itself:** a new link in `game/src/shipped/` that a moved test includes, as `second-track-6` has two, and a new `use crate::…` in a moved file. Both stop the build with a clear message.

## 7. Risks

**What has to pass before each merge:** `ci.sh`, `game/check.sh`, `tools/looks` without a changed picture, the build for Windows, and the comparisons in this table. Once other branches are built on a step, it can only be repaired and no longer undone.

| Risk | What speaks against it, or what to do |
|---|---|
| Something is proved less | Compare the names of all tests before and after: they may only move. The file `NAME.tests.theorem` of each new crate exists and isn't empty, that of `game` is empty after step 5, and `game.verdict.axioms` stays the same. A list of tests in the source alone doesn't show that they were proved. `check_packages.py` allows a library no `proved = False`. It should refuse `proves_on_build = False` too, which would drop a crate's tests from the build. |
| A test finds less in step 5 | Each keeps its assertions. The reviewer plants one mistake for each of the 15, and for the stack one for each row of its table. |
| Recordings no longer play | No file of `sim`, `types`, `net` or `game/session` changes, and the physics' and the rules' numbers stay. For each step, one script with `--fast` and the same `--name` has to give the same recording to the last byte before and after. |
| Slower code, since less is inlined across crates | Rattle's optimizer also sees the bodies of the crates below. Stock Rust, for Windows and macOS, inlines less across crates. What moves runs once a frame, and never in the simulation's step. Before and after step 4, compare what `--measure` says and the times of frames in `game/check.sh drive`. |
| Longer builds because of more steps | Each crate adds about 5 to 12 s of proofs, only when it has changed. They wait while a step of `game` runs. Together the proofs should take less: 360 s of processor time for `game` today, and about 230 s by estimate for all five crates after step 5. |
| A change in a new crate proves `game` too | If it changes a signature, as with every crate. A changed body does so only if it is a `const fn`, gives a public constant its value, or changes which thread locals a function needs. |
| macOS no longer builds | Nobody can build it on this PC. The check of the four lists finds a forgotten entry, and the next build on a Mac finds the rest. |
| `use content::files` hides a module from the reader | A comment above those lines in `main.rs` says where the files are now. Once the branches of today are merged, one commit writes `content::files` everywhere. |

## 8. Decided by the owner on 2026-12-27

1. **Steps 1 to 5 are done now,** without waiting for a branch.
2. **`content`, `spectator`, `telling` and `pages` may have an `.rs` root,** since the claim is the one of the program today. The other way was to turn the files that read a clock, a file or the net into `.rt` and to mark each function, which makes the moves larger and merges harder.
3. **`game/src` gets a limit of 10,000 lines,** since otherwise the gain is gone in a few days. It stops every agent who reaches it, until something has moved out.

The rule about foreign code stays as it is.

## 9. What it brought

Measured on 27 December, each step once or twice, while other agents kept the PC busy. So memory and processor time say more than seconds.

| | Before | After step 2 | After step 4 | After step 5 |
|---|---|---|---|---|
| Proof of `game`: memory | 3.4 to 3.6 GB | 3.1 to 3.2 GB | 2.9 GB | 3.0 to 3.2 GB |
| The same: processor time | 146 s | 125 to 135 s | 99 s | 106 s |
| Its proof with the tests: memory | 4.0 to 4.4 GB | 3.5 to 3.6 GB | 3.0 GB | **None** |
| A change in `game.rs`, all steps: processor time | 442 s | 387 s | not measured alone | 209 s |
| The same: time | 116 s | 105 s | not measured alone | 59 s |

- **The big gain came as planned:** the second proof is gone, so a change in `game.rs` takes half of the time. `game.tests.theorem` is empty, and the comparison for it took less than a second.
- **The proof of `game` itself got smaller by less than planned:** by 0.2 to 0.6 GB in place of 0.8. The line in section 1 counts the size of the files alone, and what a crate depends on takes memory too.
- **A change in one of the new packages** takes 38 to 40 s where the PC had room, and doesn't prove `game`. With their tests they take 1.5 GB (`content`), 1.8 GB (`spectator`), 1.7 GB (`telling`) and 1.2 GB (`pages`).
- **The largest step is now the verdict,** with 3.7 to 4.0 GB. The peak of a tree was 5.2 GB, which is no lower than after step 1.
- **`tools/rbuild run //game:game.dev`** took 14 s after a change in `game.rs`, with 4.0 GB for the tree. It gives no verdict.
- **Nothing is proved less:** all tests and assertions are there, `game.verdict.axioms` is the same, and a lap by the script gives the same recording to the last byte.
- **Step 6 isn't needed yet.** `game/src` has 7,800 lines.
