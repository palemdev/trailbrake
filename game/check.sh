#!/bin/bash
# The game's automated check, on an invisible desktop.
#
#   game/check.sh                   everything, as tools/merge does
#   game/check.sh --release         the same with the lap in real time too, before a release
#   game/check.sh --no-build [...]  skip `tools/rbuild build` (when the caller just built `//...`)
#   game/check.sh NAME...           only these parts, without the proofs
#   game/check.sh --failed          only the parts that didn't pass last time, also without the proofs
#   game/check.sh --list            the names of the parts
#   game/check.sh SECONDS [NAME...] the part `drive` for longer than its 20 s
#
# Without names, it builds the proved game and looks at what its verdict assumes. Each part is a file in game/check/parts,
# whose first line says what it is about. It starts the game on a desktop of its own and drives it by a script, or by hands
# that press keys and buttons. Recordings have to play back to the same bits. A dropped tick, a validation error, a bad
# exit, or a fault that nobody asked for fails, in any part.
# What each part said is in target/check/NAME.txt.
set -euo pipefail
cd "$(dirname "$0")/.."

no_build=0
filtered=()
for arg in "$@"; do
    if [ "$arg" = --no-build ]; then
        no_build=1
    else
        filtered+=("$arg")
    fi
done
set -- "${filtered[@]}"
if [[ ${1:-} =~ ^[0-9]+$ ]]; then
    export CHECK_SECONDS=$1
    shift
fi
case ${1:-} in
    -h | --help) sed -n '2,/^set/{/^set/d;s/^# \{0,1\}//;p}' "$0"; exit ;;
    --list) exec game/check/run.py --list ;;
esac
all=$(game/check/run.py --list | cut -d' ' -f1)
is_whole=0
if [ "${1:-}" = --failed ]; then
    [ $# = 1 ] || { echo "check.sh: --failed takes no names" >&2; exit 2; }
    parts=$(cat target/check/failed.txt 2> /dev/null || true)
    [ -n "$parts" ] || { echo "check.sh: nothing failed last time"; exit; }
elif [ "${1:-}" = --release ]; then
    [ $# = 1 ] || { echo "check.sh: --release takes no names" >&2; exit 2; }
    parts=$all is_whole=1
elif [ $# = 0 ]; then
    parts=$(grep -vx real-lap <<< "$all") is_whole=1
else
    parts=$*
fi
# shellcheck disable=SC2086
for name in $parts; do
    grep -qx -- "$name" <<< "$all" || { echo "check.sh: there is no part $name. \`game/check.sh --list\` names them" >&2; exit 2; }
done

# Without proofs it is the same program, and ready much sooner after a change.
game=game_fast
[ $is_whole = 0 ] || game=game
targets=("//game:$game" //backend:shaders //sim/replay/tool)
! grep -qxE 'race|rules|weekend' <<< "${parts// /$'\n'}" || targets+=(//simlab/race:races)
! grep -qx online <<< "${parts// /$'\n'}" || targets+=(//server //server/crowd)
! grep -qx agent <<< "${parts// /$'\n'}" || targets+=(//agent)
! grep -qx first <<< "${parts// /$'\n'}" || targets+=(//game/firstdrive/lab)
if [ "$no_build" = 0 ]; then
    tools/rbuild build "${targets[@]}"
else
    [ -x "bazel-bin/game/$game" ] || { echo "check.sh: bazel-bin/game/$game is missing (run without --no-build)" >&2; exit 1; }
    [ -d bazel-bin/backend/shaders ] || { echo "check.sh: bazel-bin/backend/shaders is missing (run without --no-build)" >&2; exit 1; }
    [ -x bazel-bin/sim/replay/tool/tool ] || { echo "check.sh: bazel-bin/sim/replay/tool/tool is missing (run without --no-build)" >&2; exit 1; }
    ! grep -qxE 'race|rules|weekend' <<< "${parts// /$'\n'}" || [ -x bazel-bin/simlab/race/races ] || { echo "check.sh: bazel-bin/simlab/race/races is missing" >&2; exit 1; }
    ! grep -qx online <<< "${parts// /$'\n'}" || { [ -x bazel-bin/server/server ] && [ -x bazel-bin/server/crowd/crowd ]; } || { echo "check.sh: bazel-bin/server binaries are missing" >&2; exit 1; }
    ! grep -qx agent <<< "${parts// /$'\n'}" || [ -x bazel-bin/agent/agent ] || { echo "check.sh: bazel-bin/agent/agent is missing" >&2; exit 1; }
    ! grep -qx first <<< "${parts// /$'\n'}" || [ -x bazel-bin/game/firstdrive/lab/lab ] || { echo "check.sh: bazel-bin/game/firstdrive/lab/lab is missing" >&2; exit 1; }
fi

if [ $is_whole = 1 ]; then
    whole_lock=${TRAILBRAKE_WHOLE_LOCK:-$HOME/.cache/trailbrake/whole-game-check.lock}
    mkdir -p "$(dirname "$whole_lock")"
    exec 8> "$whole_lock"
    flock --shared 8
    export TRAILBRAKE_HOLDING_WHOLE=1
    echo "== The verdict's assumptions"
    # A build without a verdict leaves an older file, but only if it fails.
    listed=$(sed -n 's/^axiom tb_backend::all::ffi::\([a-z_]*\),.*/\1/p' bazel-bin/game/game.verdict.axioms | sort)
    declared=$(grep -oP '\bfn \Ktb_[a-z_]+' backend/tb_backend/src/all/ffi.rs | sort)
    count=$(grep -c '^axiom ' bazel-bin/game/game.verdict.axioms || true)
    if [ "$listed" != "$declared" ] || [ "$count" != 33 ] || [ "$(wc -l <<< "$listed")" != 33 ]; then
        echo "FAILED check.sh: the verdict doesn't assume just the 33 functions of ffi.rs:"
        diff <(echo "$declared") <(sed -n 's/^axiom \([^,]*\),.*/\1/p' bazel-bin/game/game.verdict.axioms | sort) || true
        exit 1
    fi
    echo "  the 33 functions of tb_backend's ffi, and nothing else"
fi

mkdir -p target/check
cc -shared -fPIC -Wall -Werror -o target/check/hands.so game/hands.c -lSDL3 -lm 8>&-
# The made-up headset of the backend's own test, for the part `headset`, which needs OpenXR's headers.
[ ! -e /usr/include/openxr/openxr.h ] || cc -std=c17 -shared -fPIC -O2 -Wall -Werror -o target/check/headset.so backend/tests/vr_runtime.c -lvulkan 8>&-
# shellcheck disable=SC2086
game/check/run.py --game "$PWD/bazel-bin/game/$game" --hands "$PWD/target/check/hands.so" $parts 8>&-
[ $is_whole = 0 ] || echo "check.sh: everything passes"
