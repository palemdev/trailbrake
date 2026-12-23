# Ideas

Things that the owner wants to keep in mind. None of them is decided or planned. [PLAN.md](PLAN.md) has what is.

## Run more of `ci.sh` at the same time

Noted on 2026-12-23, at the release after M1c. Once everything is built and proved, `ci.sh` does the rest one after another: the input lab, how the car drives, tyres and driveline, laps, stock Rust, the comparison of both compilers, and Windows. Several of these need nothing from each other.

- **First measure** what each part takes. Building and proving without a cache took under 5 minutes of it, and nobody has timed the rest.
- **What has to wait:** the comparison of both compilers needs what stock Rust has built. `tools/rbuild` lets 3 builds run at a time, for the sake of memory.
- **What can't be parallel:** tests with a window, in `game/check.sh` and `tools/windows/check --window`. They share one invisible desktop and measure times, so they would disturb each other. `game/check.sh` also drives a whole lap in real time, which takes over 3 minutes.
- **It still has to show** which part failed, and to fail as a whole then.
- `tools/publish` runs `ci.sh` too, so each release would gain from it.

## More of the car's setup

Left out of [M2-SETUP.md](M2-SETUP.md) on 2026-12-23, where the measurements behind the first two are.

- **Dampers and ride height,** once the road is rough enough that they do something.
- **Camber, toe and tyre pressure,** once the tyre's grip depends on them.
- **Brake balance on a button while driving,** with the wheels in M3.
- **Setups per track,** names that are typed, and taking over the setup of an old lap or of a ghost.
- **A calmer Standard.** It spins if one brakes halfway into a bend from 110 km/h with ABS, or from 90 without, at nearly full stick and never answers the slide. Steady does so from 105, and with ABS not at all up to 120.
