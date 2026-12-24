#!/bin/bash
# Runs all trials side by side and prints what each comes to. What they print goes to target/race.
# The program comes from `sim/stock.sh build`.
#   trials.sh [lanes]
cd "$(dirname "$0")/../.."
out=target/race${1:+-$1}
mkdir -p "$out"
rm -f "$out"/*.txt
run() { sim/target/races "$@" $lanes > "$out/$(echo "$*" | tr ' ' '-').txt" 2>&1 & }
lanes=${1:-}
run tow
for share in 1 0.95 0.9; do run moves $share; done
for side in any left right; do run pass $side; done
for bend in hairpin quick; do run beside $bend; done
wait
for seed in 1 2 3 4 5 6 7 8; do run start 12 $seed; done
wait
for seed in 1 2; do run start 12 $seed 2; done
wait
tail -qn 1 "$out"/pass* "$out"/beside*
cat "$out"/tow* "$out"/moves* "$out"/start*
