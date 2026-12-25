#!/bin/bash
# Builds, proves and tests everything, and compiles the simulation crates with stock Rust. Run it before a merge.
#   ci.sh          uses the shared cache, so it proves only what is new
#   ci.sh --cold   uses no cache at all, for a milestone; Rattle's library alone takes three minutes
# Tests tagged `gpu` need the owner's desktop, so they are built and not run.
set -euo pipefail
cd "$(dirname "$0")"

# What may depend on what, that no crate assumes anything, and that all tests are run.
tools/check_packages.py

# The library's elementary functions give other bits with each compiler.
tools/own_functions.py sim simlab types text game/input/src game/session net server

# Stock Rust compiles a copy of the clock without its contracts, and the track file is made from its layout.
sim/timing/clock/for_stock.py --check
tools/track/track.py --check
tools/track/test_track.py

# The car's model is made from what Blender wrote, and fits the car file.
tools/model/convert.py --check
tools/model/test_convert.py

# That the comparison of pictures in game/check.sh notices small changes.
tools/looks --test

echo "== Build and prove"
tools/rbuild ${1:+"$1"} build //...

echo "== Verdict"
# A green build doesn't show that the simulator is proved, so this looks at where the program comes from.
tools/verdict.py //simlab
tools/verdict.py //simlab/lap
tools/verdict.py //simlab/race:races
tools/verdict.py //server

echo "== Test"
tools/rbuild test --test_tag_filters=-gpu //...

echo "== Steering and pedals"
mkdir -p target
tools/rbuild build //game/input/lab
bazel-bin/game/input/lab/lab | tail -n 1

echo "== The car's model"
tools/rbuild build //game/model/lab
bazel-bin/game/model/lab/lab content/cars/roadster.model content/cars/roadster.car | tail -n 1

echo "== Window, devices and sound of the backend"
mkdir -p target
backend/tests/platform.sh > target/platform.txt 2>&1 || { cat target/platform.txt; exit 1; }
backend/tests/wheel.sh > target/wheels.txt 2>&1 || { cat target/wheels.txt; exit 1; }
tail -n 1 target/platform.txt

echo "== Saving files"
tools/rbuild build //game/store/lab
game/store/lab/check.sh

echo "== How the car drives"
# The vehicle suite, and a second model of the car in Python that has to agree.
bazel-bin/simlab/simlab all > target/simlab.txt || { cat target/simlab.txt; exit 1; }
tail -n 1 target/simlab.txt
simlab/check/handling.py bazel-bin/simlab/simlab | tail -n 1
simlab/check/conditions.sh bazel-bin/simlab/simlab bazel-bin/game/input/lab/lab

echo "== Whether best laps still count"
# The drives that tell. If they changed, it says what to do.
bazel-bin/simlab/physics/physics check

echo "== Tyres and driveline"
tools/rbuild build //simlab/rig
bazel-bin/simlab/rig/rig all target/rig > target/rig.txt || { cat target/rig.txt; exit 1; }
tail -n 1 target/rig.txt

echo "== Laps of the real track"
bazel-bin/simlab/lap/lap content/tracks/falkenbruch.track check line target/falkenbruch.line > target/lap.txt || { cat target/lap.txt; exit 1; }
tail -n 1 target/lap.txt
# The opponents drive this line, so it has to be the one of today's track, car and driver.
cmp target/falkenbruch.line content/tracks/falkenbruch.line || {
    echo "the practised line has changed: copy target/falkenbruch.line to content/tracks/ and commit it"
    exit 1
}
bazel-bin/simlab/lap/lap content/tracks/falkenbruch.track kerbs laps 4 check > target/lap-kerbs.txt || { cat target/lap-kerbs.txt; exit 1; }
tail -n 1 target/lap-kerbs.txt

echo "== Races against the computer"
# Whether recorded races can still be played. If not, it says what to do.
bazel-bin/simlab/race/races rules check
bazel-bin/simlab/race/races check > target/races.txt || { cat target/races.txt; exit 1; }
tail -n 1 target/races.txt
# How well the opponents race. After a change to them, run it without --few.
tools/check_races bazel-bin/simlab/race/races --few

echo "== The server"
tools/rbuild build //server //server/crowd
server/check.sh bazel-bin/server/server bazel-bin/server/crowd/crowd target/server

echo "== Kerbs"
tools/rbuild build //simlab/kerbs
bazel-bin/simlab/kerbs/kerbs check content/cars/roadster.car > target/kerbs.txt || { cat target/kerbs.txt; exit 1; }
tail -n 1 target/kerbs.txt
bazel-bin/simlab/kerbs/kerbs check @live > target/kerbs-live.txt || { cat target/kerbs-live.txt; exit 1; }
tail -n 1 target/kerbs-live.txt

echo "== A steering wheel"
tools/rbuild build //simlab/wheel
bazel-bin/simlab/wheel/wheel check > target/wheel.txt || { cat target/wheel.txt; exit 1; }
tail -n 1 target/wheel.txt

echo "== Setups of the car"
tools/check_setups > target/setups.txt || { cat target/setups.txt; exit 1; }
tail -n 1 target/setups.txt

echo "== Stock Rust"
sim/stock.sh

echo "== The same results from both compilers"
tools/rbuild build //sim/elementary/probe //simlab //sim/replay/tool //sim/trace/tool
sim/elementary/accuracy.py measure bazel-bin/sim/elementary/probe/probe sim/target/probe --count 3000
sim/same_hashes.sh bazel-bin/simlab/simlab sim/target/simlab
sim/target/physics check
sim/target/races rules check
# With `&&` after it, a difference wouldn't stop this script.
sim/target/kerbs check content/cars/roadster.car | diff target/kerbs.txt -
echo "the same drives over kerbs"
sim/target/wheel_lab check | diff target/wheel.txt -
echo "the same steering wheel"
sim/replay/tool/compare.sh bazel-bin/sim/replay/tool/tool sim/target/replay_tool
sim/replay/tool/compare.sh bazel-bin/sim/replay/tool/tool sim/target/replay_tool content/tracks/falkenbruch.track
sim/trace/tool/compare.sh bazel-bin/sim/trace/tool/tool sim/target/trace_tool

echo "== Windows"
# The game compiles for it, and the simulation gives the same bits there. What needs a window is for
# tools/windows/check --window.
tools/windows/build
tools/windows/check

echo "ci.sh: everything passes"
