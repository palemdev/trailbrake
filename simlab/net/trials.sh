#!/bin/bash
# Runs all trials, seven at a time, and prints what fails and the main numbers. What they print goes to target/net.
# The program comes from `sim/stock.sh build`.
#   trials.sh [RECORDING...]       drives with recordings too
set -uo pipefail
files=()
for file in "$@"; do files+=("$(realpath "$file")"); done
cd "$(dirname "$0")/../.."
out=target/net
mkdir -p "$out"
rm -f "$out"/*.txt
kinds=("smooth" "restless 0.05")
[ $# = 0 ] || kinds+=("recordings")
for kind in "${kinds[@]}"; do
    for round in 20 50 100 150; do
        for line in "calm 0 0" "poor 20 2" "bursts 20 2 bursts" "gap 20 0 gap"; do
            read -r name jitter loss more <<<"$line"
            # shellcheck disable=SC2206
            words=(drive "$round" "$jitter" "$loss" 24 $more crowded)
            case $kind in
                restless*) words+=(restless 0.05) ;;
                recordings) words+=(recordings "${files[@]}") ;;
            esac
            while [ "$(jobs -r | wc -l)" -ge 7 ]; do sleep 0.1; done
            sim/target/net "${words[@]}" > "$out/${kind%% *}-$round-$name.txt" 2>&1 &
        done
    done
done
for kind in lean rear swipe; do
    for round in 20 50 100 150; do
        while [ "$(jobs -r | wc -l)" -ge 7 ]; do sleep 0.1; done
        sim/target/net touch $kind $round 20 2 20 > "$out/touch-$kind-$round.txt" 2>&1 &
    done
done
wait
# The computing time counts only here, with nothing beside it.
sim/target/net drive 150 20 2 16 restless 0.05 > "$out/alone.txt" 2>&1
grep -L "limit" "$out"/*.txt
grep -c "  ok" "$out"/*.txt | awk -F: '{ all += $2 } END { print all " limits met" }'
! grep "FAIL" "$out"/*.txt
