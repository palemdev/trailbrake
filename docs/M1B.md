# M1b working notes: the real car and track

The owner accepted it on 2026-12-23. It ended with the car lapping a real track: walls, kerbs, grass, lap times and sound, with the vehicle test suite of [the plan](PLAN.md), section 7, passing. Read [CONVENTIONS.md](CONVENTIONS.md) first: it says how to write and add a package, and which traps Rattle has. [TRACK.md](TRACK.md) says what the track is like.

## Pieces

| Piece | Owns | Delivers |
|---|---|---|
| Tyre and powertrain | `sim/tyre`, `sim/powertrain`, `simlab/rig` | Behaviour on kerbs, grass and gravel; a tyre rig and an engine dyno with plots; checks against published data for such a car |
| Chassis | `sim/chassis` | Anti-dive and anti-squat, the wheels' gyroscopic moments, behaviour on bumps, kerbs and landings |
| Simulation | `sim/sim`, `sim/car_file`, `simlab/src` | Walls, the body on the ground, faults and their recovery, the vehicle test suite |
| Track | `sim/track` | Reading a track, its surface, walls and lookups, and its picture as `Piece`s |
| Content | `content/tracks`, `tools/track` | The layout as a file, made and checked by a tool |
| Timing | `sim/timing` | Laps and sectors, by the table in section 6 of the plan |
| Replay | `sim/codec`, `sim/replay`, `spikes/s3` | The proved codec from S3, and recordings that play back bit for bit |
| Telemetry and driver | `simlab/telemetry`, `simlab/lap` | A driver that laps a track at the limit; channels as CSV and plots |
| View | `game/view` | The track, sky, shadows on uneven ground, cameras on slopes and near walls |
| HUD | `game/hud` | Lap and sector times, notices |
| Input | `game/input` | Mouse steering, a filter that goes by `CarInfo` and the tyres, rumble by `grip_used`, kerbs and blows |
| Audio | `game/audio` | Engine, tyres, wind, kerbs and blows as samples |
| Session and program | `game/session`, `game/src`, `game/check.sh`, `tools/play`, `tools/install-test` | A car on a track with a clock, sound, a reload of the car file, recordings |

The orchestrator owns `types`, `sim/math`, `text`, `backend`, `docs` and `ci.sh`. If one of these lacks something, work around it in your own package, and say so in your report.

## Controls

| Does | Gamepad | Keyboard |
|---|---|---|
| Steer | Left stick | A and D, or left and right |
| Throttle | Right trigger | W or up |
| Brake | Left trigger | S or down |
| Shift up, down | Right, left shoulder | E, Q |
| Back to the start | Back (view) | R |
| Back on the track | X | T |
| Pause | Start (menu) | Escape or P |
| Next camera | Y | C |
| Mouse steering | | M |
| Reload the car file | | F5 |
| Fullscreen or window | | F11 |
| Quit, in a pause | | F10 |

With the mouse, the left button is the throttle, the right one the brake, the middle one centres the wheel, and scrolling shifts.

The game opens in fullscreen, or with `--window` in a window. On Hyprland, `tools/play` and the installed test version first go to the next workspace without windows.

## Track files

The track and the content agree on this format of `tb_text`. Distances run along the centreline from the start line, the way one drives, and wrap at the end. A `from` or `to` within 0.1 m of the lap's length is the start line. `side` is `1` for left and `-1` for right. A range whose ends are equal is the whole lap. Offsets and widths are along the surface.

| Section | Holds |
|---|---|
| `[track]` | `name`; `sector_starts`, a list of distances; `start`, the distance at which a car begins, negative for before the line; `pole`, `left` or `right`, the side of the first car in a race. Without it that is the left. |
| `[centreline]` | Rows of `x y z`: points of a closed, smooth curve. The first is on the start line and isn't repeated at the end. |
| `[profile]` | Rows of `distance left right banking`: the asphalt's width on each side in m, and the angle in rad by which the surface leans, positive if its left side is higher. It is blended smoothly between rows. Beside a road that leans by more than 7.5° (0.131), the ground follows the heights of its edges. |
| `[kerbs]` | Rows of `from to side width height ribs pitch`. `height` is to the middle of the ribs, `ribs` is their height from valley to top, up to 0.015 m, and `pitch` is from one top to the next along the kerb's middle, 0.4 to 2 m. It is changed a little so that a whole number of them fits. A smooth kerb has 0 for both. |
| `[ground]` | Rows of `from to side kind width`, from the edge of the asphalt or kerb outwards, in the order in which they lie. `kind` is 0 asphalt (run-off, so a car with all wheels there is off the track), 2 grass and 3 gravel. Beyond the last there is grass. |
| `[water]` | Rows of `at offset length width depth`: pools in the rain, each an ellipse with its middle at `at`, `offset` to the left of the centreline, and `depth` in mm there. It may be missing, and a dry lap doesn't notice it. |
| `[walls]` | Rows of `from to side offset height`, the offset from the centreline. Rows that meet are one wall. |
| `[stands]` | Rows of `from to side offset depth height`: grandstands, for the picture only |
| `[trees]` | Rows of `from to side offset depth density`: forest, for the picture only. The density is trees per m². |
| `[bumps]` | `pattern`, a whole number, since each has bumps of its own; and rows of `distance strength`: small bumps of the asphalt, which wheels feel and the picture doesn't show. 0 is smooth, and 1 a very good public road by ISO 8608. It is blended smoothly between rows, and takes at least 60 m from 0 to 1. |

## Rules for every agent

- **Stay in your files.** Public types and signatures that others use are fixed, in `types` as well as in the stubs of `sim/track`, `sim/timing`, `game/audio`, and `Viewer` and `Hud`. You may add public items. If an interface is wrong, tell the orchestrator in your report, with the smallest change that fixes it.
- **Build only through `tools/rbuild`.** Anything that opens a window or uses the GPU runs through `tools/offscreen`, with `SDL_AUDIO_DRIVER=dummy` and `timeout -k 5 SECONDS`. Nothing may appear or sound on the owner's desktop. Never run `tools/install-test`.
- **Proofs stay automatic,** and nothing is weakened to get one: no `unproved`, no `axioms`, no `requires`, and `proved = False` only for tests and tools of a `lab`.
- **The simulation stays deterministic and quick:** stock Rust gives the same bits, and a step on the plane has a median of at most 2 microseconds, against 1.5 now. Say what your change costs, by `simlab/bench/run.sh`.
- **Hashes may change only for a reason that you name.** On the flat plane, the roadster's behaviour is what the owner drove and liked. If your change alters how it drives there, give the numbers before and after.
- **Done is numeric:** tests with numbers that were worked out by hand or independently, and plots and pictures that you have looked at.
- **`./ci.sh` passes** on your branch. Commit in your own worktree only, in a few commits with plain messages. Never push, and never switch the branch of the main checkout.
- **Report** the branch and commit, what works with its numbers, what doesn't, interface wishes, and what the owner would notice.
