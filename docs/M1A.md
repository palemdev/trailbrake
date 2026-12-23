# M1a working notes: the first drive

The S2 car as a box on a flat plane, driven with a gamepad or the keyboard, with a camera that chases it. M1a ends when the owner has driven it and accepts it. It is a slice to learn from, so keep each part small and plain: section 5 and 6 of [the plan](PLAN.md) say what the full versions need later.

## Pieces

Each crate's `src/all.rs` starts as a stub whose public types and signatures are fixed.

| Piece | Owns |
|---|---|
| Elementary functions | `elementary/`, all of `spikes/s2` and `spikes/s2_probe`, `ci.sh` |
| Input | `game/input` |
| Session and program | `game/session`, `game/src`, `game/BUILD.bazel`, `tools/play` |
| View | `game/view` |
| HUD | `game/hud` |

`game/play` holds the shared types and belongs to the orchestrator.

## Controls

| Does | Gamepad | Keyboard |
|---|---|---|
| Steer | Left stick | A and D, or left and right |
| Throttle | Right trigger | W or up |
| Brake | Left trigger | S or down |
| Shift up, down | Right, left shoulder | E, Q |
| Reset | Back (view) | R |
| Pause | Start (menu) | Escape or P |
| Next camera | Y | C |

The game starts paused, in first gear. Reverse is two downshifts at a standstill. Closing the window quits. Losing the focus, or the gamepad in use, pauses.

## Rules for every agent

All rules of [M0.md](M0.md) hold, with these pieces in place of its own, and `m1a` in place of `m0`. In particular:

- **Every build goes through `tools/rbuild`,** and anything that opens a window or uses the GPU through `tools/offscreen`, with `SDL_AUDIO_DRIVER=dummy` and `timeout -k 5 SECONDS`.
- **Proofs stay automatic.** Write the crates in the Rust dialect (`src/all.rs` and files below it), so that Rattle proves them safe by itself. If something doesn't prove, write it more plainly. Never use `proved = False`, `unproved`, `axioms` or a stronger `requires`; the two exceptions stand in `game/BUILD.bazel` already.
- **Tests:** a crate with tests needs a `rattle_test` target beside its library, as in `spikes/s2/s2_tyre/BUILD.bazel`, and can't print. Test what the crate promises, with numbers worked out by hand.
- **Library crates have `src/lib.rt` as their root.** `docs/spikes/S2.md` lists what the dialect lacks, and `docs/spikes/S0.md` what builds cost.
- **Conventions:** x forward, y left, z up; SI units; angles in radians; `f64` in the simulation. Pictures are computed in `f64` relative to the camera, and only then become `f32`.
- **`./ci.sh` passes** before you report, on your branch with `m1a` as it was when you began.
- Commit in your own worktree only, and never push.
- **Report** the branch and commit, what works and the numbers that show it, what doesn't, and changes to an interface.
