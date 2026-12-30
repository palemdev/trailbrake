#!/bin/bash
# Builds, proves and tests everything, and compiles the simulation crates with stock Rust. tools/merge runs it.
#   ci.sh                    uses the shared cache, so it proves only what is new
#   ci.sh --cold             uses no cache at all, for a milestone; Rattle's library alone takes three minutes
#   ci.sh --fail-fast[=S]    stop launching new steps after the first failure, and stop running ones after S s (default 0)
#   ci.sh STEP...            only these steps, and those that they need
#   ci.sh --list             the names of the steps
# Steps that need nothing of each other run side by side, and those that measure time run alone. target/ci/STEP.txt has
# what each one said, and a failure in any fails the whole. Tests tagged `gpu` need the owner's desktop, so they are built
# and not run.
set -euo pipefail
cd "$(dirname "$(realpath "${BASH_SOURCE[0]}")")"

# NAME THREADS MB [AFTER...], as tools/together wants it. Threads and memory are what each was measured to use on average,
# and the long ones come first. What builds with tools/rbuild waits in that queue besides, which has a limit of its own.
steps='
build         8 6000
stock         7 2000
windows       3 2000
files         1  300
track-tests   4  600
track         5  300
model-tests   4  600
platform      2  500
platform-asan 2  500
platform-tsan 2  500
wheels        2  500
setups        9 1000 build
gt3           6 1000 build
touring       6 1000 build
laps          9 1500 build
conditions    7  300 build
opponents     4  500 build
judge         2  500 build
races         2  500 build
tests         8 4000 build
input         1  300 build
wheel         2  300 build stock
kerbs         3  300 build stock
server        2 1000 build
rules         2  300 build
same-rules    4  500 build stock
wine-rules    2  500 windows
rig           1  300 build
handling      1  300 build
wine          3 1000 build windows
same          2  500 build stock
verdict       1 2000 build
store         2  300 build
physics       1  300 build
model         1  300 build
speed       all  300 build
stock-speed all  300 stock
'

# Shows only the last line of what a program says, unless it fails.
last() { # NAME COMMAND...
    local said=target/$1.txt
    shift
    "$@" > "$said" 2>&1 || { cat "$said"; return 1; }
    tail -n 1 "$said"
}

step() {
    case $1 in
        files)
            # What may depend on what, that no crate assumes anything, and that all tests are run.
            tools/check_packages.py
            # The library's elementary functions give other bits with each compiler.
            tools/own_functions.py sim simlab types text game/input/src game/session net server
            # Stock Rust compiles a copy of the clock without its contracts.
            sim/timing/clock/for_stock.py --check
            # Whether the game cuts the letters of a track's name where they are on the sheet.
            python3 assets/beside/beside.py --check
            # That the shader and the names for whoever builds shapes go by the list of the photo's surfaces.
            backend/shaders/scans.py --check
            # That the shaders of the demo in a browser, which are made from the game's, still compile.
            backend/web/shaders.py --check
            # That the comparison of pictures in game/check.sh notices small changes.
            tools/looks --test
            # That tools/full-checks's diff scoping stays conservative.
            tools/check_scope.py --test
            # That tools/merge puts nothing on main but what was approved and checked.
            tools/merge --test
            # That tools/publish skips this file only after a whole pass, with nothing but documents changed since.
            tools/ci_passed --test
            # That tools/cleanup-merged removes only clean, merged worktrees and test versions.
            tools/cleanup-merged --test
            # That tools/stock_build.py's LRU cache eviction keeps fresh artifacts and stays bounded.
            python3 tools/stock_build.py --test-gc
            # That tools/check_races's input hash, stamp and parallel long-race handling work.
            tools/check_races --test
            # That tools/rbuild's queue fast-lane priority and anti-starvation aging work.
            tools/rbuild --test
            # That tools/simrun pauses on timing-checks.lock, ignores GPU locks, and backfills without starving large jobs.
            timeout 30 tools/simrun --test
            # That game/check/run.py leaves timing-checks.lock free during beside and holds it cleanly for # Alone: / retries.
            timeout 30 python3 game/check/run.py --test
            # That tools/together's --fail-fast grace window stops long steps cleanly.
            tools/together --test
            ;;
        # The track file is made from its layout.
        track) tools/track/track.py --check ;;
        track-tests) TRACK_TEST_JOBS=4 tools/track/test_track.py ;;
        # Each car's model is made from what Blender wrote, and fits the car file.
        model-tests)
            local failed=0
            MODEL_CONVERT_JOBS=3 tools/model/convert.py --check > target/model-convert.txt 2>&1 & local p1=$!
            MODEL_TEST_JOBS=2 tools/model/test_convert.py > target/model-unit.txt 2>&1 & local p2=$!
            wait "$p1" || failed=1
            wait "$p2" || failed=1
            cat target/model-convert.txt target/model-unit.txt
            return "$failed"
            ;;
        build) tools/rbuild ${CI_COLD:+--cold} build //... ;;
        verdict)
            # A green build doesn't show that the simulator is proved, so this looks at where the programs come from.
            tools/verdict.py --no-build //simlab //simlab/lap //simlab/race:races //server
            ;;
        tests) tools/rbuild test --test_tag_filters=-gpu //... ;;
        input) last input bazel-bin/game/input/lab/lab ;;
        model)
            for car in roadster gt3 touring; do last "model-$car" bazel-bin/game/model/lab/lab "content/cars/$car.model" "content/cars/$car.car"; done
            ;;
        # Window, devices and sound of the backend, and then its steering wheels.
        platform) last platform backend/tests/platform.sh plain ;;
        platform-asan) last platform-asan backend/tests/platform.sh address ;;
        platform-tsan) last platform-tsan backend/tests/platform.sh thread ;;
        wheels) last wheels backend/tests/wheel.sh ;;
        # Saving files.
        store) game/store/lab/check.sh ;;
        # The vehicle suite, which also measures how long a step takes.
        speed)
            mkdir -p "$HOME/.cache/trailbrake"
            exec 8> "$HOME/.cache/trailbrake/timing-checks.lock"
            flock --shared 8
            last simlab bazel-bin/simlab/simlab all 8>&-
            simlab/check/conditions.sh bazel-bin/simlab/simlab 8>&-
            ;;
        # A second model of the car in Python that has to agree.
        handling) simlab/check/handling.py bazel-bin/simlab/simlab | tail -n 1 ;;
        conditions) simlab/check/conditions.sh - bazel-bin/game/input/lab/lab ;;
        # Whether best laps still count: the drives that tell. If they changed, it says what to do.
        physics) bazel-bin/simlab/physics/physics check ;;
        # The racing cars get the same checks as the roadster. The touring car is the only one with driven front wheels.
        gt3|touring)
            tools/check_car "content/cars/$1.car"
            cmp "target/$1/falkenbruch.line" "content/tracks/falkenbruch.$1.line" || {
                echo "its practised line has changed: copy target/$1/falkenbruch.line to content/tracks/falkenbruch.$1.line"
                return 1
            }
            ;;
        # Tyres and driveline.
        rig) last rig bazel-bin/simlab/rig/rig all target/rig ;;
        laps)
            local tracks=content/tracks lap=bazel-bin/simlab/lap/lap line job jobs=() failed=
            last lap-kerbs $lap $tracks/falkenbruch.track kerbs laps 4 check & jobs+=($!)
            last lap $lap $tracks/falkenbruch.track check line target/falkenbruch.roadster.line & jobs+=($!)
            # Whether each car can be driven on the Rabenkamm, with its hills, and on the Möwenkai, between its walls.
            for line in {rabenkamm,moewenkai}.{roadster,gt3,touring}; do
                last lap-$line $lap $tracks/${line%.*}.track car content/cars/${line#*.}.car check line target/$line.line & jobs+=($!)
            done
            for job in "${jobs[@]}"; do
                wait "$job" || failed=1
            done
            [ -z "$failed" ] || return 1
            # The opponents drive these lines, so they have to be those of today's tracks, cars and driver.
            for line in falkenbruch.roadster {rabenkamm,moewenkai}.{roadster,gt3,touring}; do
                cmp target/$line.line $tracks/$line.line || {
                    echo "the practised line has changed: copy target/$line.line to $tracks/ and commit it"
                    failed=1
                }
            done
            [ -z "$failed" ] || return 1
            ;;
        # Whether recorded races can still be played. If not, it says what to do.
        rules) bazel-bin/simlab/race/races rules check ;;
        races) last races bazel-bin/simlab/race/races check ;;
        # How well the opponents race. After a change to them, run it without --few.
        opponents) tools/check_races bazel-bin/simlab/race/races --few ;;
        # How well the judge of races judges. After a change to it or to the drivers, run it without --few.
        judge) last judge bazel-bin/simlab/race/races judge --few ;;
        server) server/check.sh bazel-bin/server/server bazel-bin/server/crowd/crowd target/server ;;
        # Setups of the car.
        setups) last setups tools/check_setups --no-build --no-nice ;;
        stock) sim/stock.sh test ;;
        stock-speed)
            mkdir -p "$HOME/.cache/trailbrake"
            exec 8> "$HOME/.cache/trailbrake/timing-checks.lock"
            flock --shared 8
            sim/target/simlab 8>&-
            ;;
        # From here on: the same results from both compilers.
        same)
            sim/elementary/accuracy.py measure bazel-bin/sim/elementary/probe/probe sim/target/probe --count 3000
            sim/same_hashes.sh bazel-bin/simlab/simlab sim/target/simlab
            sim/target/physics check
            local tool=sim/replay/tool
            $tool/compare.sh bazel-bin/$tool/tool sim/target/replay_tool
            $tool/compare.sh bazel-bin/$tool/tool sim/target/replay_tool content/tracks/falkenbruch.track
            sim/trace/tool/compare.sh bazel-bin/sim/trace/tool/tool sim/target/trace_tool
            ;;
        # Races with the rules off, and two with them on. `rules` holds Rattle's build to the same two numbers.
        same-rules) sim/target/races rules check ;;
        kerbs)
            last kerbs-live bazel-bin/simlab/kerbs/kerbs check @live & live=$!
            sim/target/kerbs check content/cars/roadster.car > target/kerbs-stock.txt & stock=$!
            last kerbs bazel-bin/simlab/kerbs/kerbs check content/cars/roadster.car
            wait $live
            wait $stock
            diff target/kerbs.txt target/kerbs-stock.txt
            echo "the same drives over kerbs from both compilers"
            ;;
        wheel)
            sim/target/wheel_lab check > target/wheel-stock.txt &
            last wheel bazel-bin/simlab/wheel/wheel_lab check
            wait $!
            diff target/wheel.txt target/wheel-stock.txt
            echo "the same steering wheel from both compilers"
            ;;
        # The game compiles for Windows, and the simulation gives the same bits there. What needs a window is for
        # tools/windows/check --window.
        windows) tools/windows/build ;;
        wine) tools/windows/check --no-rules --no-build ;;
        wine-rules) tools/windows/check --rules ;;
        *) echo "ci.sh: there is no step $1" >&2; return 2 ;;
    esac
}

only=
fail_fast=()
while [ $# -gt 0 ]; do
    case $1 in
        --cold) export CI_COLD=1; shift ;;
        --fail-fast) fail_fast=(--fail-fast=0); shift ;;
        --fail-fast=*)
            val=${1#--fail-fast=}
            [[ $val =~ ^[0-9]+([.][0-9]+)?$ ]] || { echo "ci.sh: invalid --fail-fast value: $val" >&2; exit 2; }
            fail_fast=("$1")
            shift
            ;;
        --list) awk 'NF { print $1 }' <<< "$steps"; exit ;;
        --step)
            [ $# -ge 2 ] || { echo "ci.sh: --step needs a step name" >&2; exit 2; }
            # For tools/together, in a shell of its own: a failure in the middle of a step has to end it.
            trap 'kill $(jobs -p) 2> /dev/null || true' EXIT
            step "$2"
            exit
            ;;
        -*) sed -n '2,10s/^# \{0,1\}//p' "$0" >&2; exit 2 ;;
        *) break ;;
    esac
done
if [ $# -gt 0 ]; then
    # With what each needs, and what that needs.
    only=" $* "
    for name in "$@"; do
        line=$(awk -v name="$name" '$1 == name' <<< "$steps")
        [ -n "$line" ] || { echo "ci.sh: there is no step $name. \`ci.sh --list\` names them" >&2; exit 2; }
        read -r _ _ _ after <<< "$line"
        only+="$after "
    done
    steps=$(awk -v only="$only" 'index(only, " " $1 " ")' <<< "$steps")
fi
mkdir -p target
exec 9> target/ci.lock
flock -n 9 || { echo "ci.sh: it already runs in this folder" >&2; exit 2; }
rm -rf target/ci
# Only a whole run counts for tools/publish. If this can't tell what the run is about, the run goes on and doesn't count.
began=
[ -n "$only" ] || began=$(tools/ci_passed begin) || began=
# Whoever waits for this waits longer than for other work, so it gets more of the processor. game/check.sh gets the most.
first=(systemd-run --user --scope --quiet --collect -p CPUWeight=1000 --)
"${first[@]}" true 2> /dev/null || first=()
"${first[@]}" tools/together "${fail_fast[@]}" target/ci ./ci.sh --step <<< "$steps"
if [ -z "$only" ]; then
    [ -z "$began" ] || tools/ci_passed record "$began" || true
    echo "ci.sh: everything passes"
fi
