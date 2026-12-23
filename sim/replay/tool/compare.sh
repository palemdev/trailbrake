#!/bin/bash
# Checks that two builds of the tool record the same bytes, and that each plays the other's recording to the last bit.
# If not, it names the first tick that differs and the numbers in it.
#   compare.sh RATTLE STOCK [TRACK]    such as bazel-bin/sim/replay/tool/tool and sim/target/replay_tool
# The road is the flat plane, or the track file.
set -euo pipefail
rattle=$(realpath "$1") stock=$(realpath "$2") on=()
[ $# -lt 3 ] || on=(--on "$(realpath "$3")")
cd "$(dirname "$0")/../../.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# The drive reloads the car file midway, with 20 kg more.
sed -E 's/^(sprung_mass *= *)880\b/\1900/' content/cars/roadster.car >"$work/heavier.car"
cars=(content/cars/roadster.car "$work/heavier.car")
if cmp -s "${cars[@]}"; then
    echo "compare.sh: the car's sprung mass isn't 880 any more, so change the line above" >&2
    exit 1
fi

failed=0
"$rattle" record "$work/rattle" "${cars[@]}" "${on[@]}" >/dev/null
"$stock" record "$work/stock" "${cars[@]}" "${on[@]}" >/dev/null
cmp "$work/rattle" "$work/stock" || failed=1
if [ ! -s "$work/rattle" ]; then
    echo "compare.sh: the recording is empty" >&2
    exit 1
fi

for from in rattle stock; do
    for by in rattle stock; do
        if "${!by}" play "$work/$from" "${on[@]}" >"$work/said"; then
            continue
        fi
        failed=1
        echo "recorded by $from, played by $by: $(tail -n 1 "$work/said")"
        # The hash is there once a second. Both play that second again, and say the hash of each tick.
        read -r after by_tick < <(sed -nE 's/^DIVERGED after tick ([0-9]+) and by tick ([0-9]+):.*/\1 \2/p' "$work/said") || continue
        for each in rattle stock; do
            "${!each}" hashes "$work/$from" $((after + 1)) "$by_tick" "${on[@]}" >"$work/$each.hashes"
        done
        tick=$(diff "$work/rattle.hashes" "$work/stock.hashes" | sed -nE 's/^< ([0-9]+) .*/\1/p' | head -n 1 || true)
        if [ -z "$tick" ]; then
            echo "  both builds play it alike, so the recorder's program was another one"
            continue
        fi
        echo "  the first tick that differs is $tick, with - for Rattle's state and + for stock Rust's:"
        for each in rattle stock; do
            "${!each}" state "$work/$from" "$tick" "${on[@]}" >"$work/$each.state"
        done
        diff -U 2 "$work/rattle.state" "$work/stock.state" | tail -n +4 | head -n 40 || true
    done
done
[ "$failed" = 0 ] || exit 1
echo "both builds record the same $(stat -c %s "$work/rattle") bytes, and play them to the same states"
