#!/bin/bash
# Kills a program 200 times while it saves a file. The file has to be whole each time, also with two programs at once.
#   tools/rbuild build //game/store/lab && game/store/lab/check.sh
set -euo pipefail
cd "$(dirname "$0")/../../.."

lab=$PWD/bazel-bin/game/store/lab/lab
out=$(mktemp -d)
trap 'kill -KILL $(jobs -p) 2> /dev/null || true; rm -rf "$out"' EXIT

"$lab" write "$out/data" 1 &
until [ -e "$out/data/deep/file.test" ]; do sleep 0.01; done
kill -KILL $!
wait 2> /dev/null || true
for i in $(seq 200); do
    "$lab" write "$out/data" 1 &
    if [ $((i % 2)) = 1 ]; then "$lab" write "$out/data" 2 & fi
    sleep "0.0$((RANDOM % 40 + 10))"
    kill -KILL $(jobs -p)
    wait 2> /dev/null || true
    "$lab" check "$out/data" >> "$out/seen" || { echo "FAILED store: after kill $i"; exit 1; }
done 2> "$out/errors"

different=$(sort -u "$out/seen" | wc -l)
left=$(find "$out/data" -name '*.part' | wc -l)
# Otherwise nothing was saved in between, or no kill came during a save, and this shows nothing.
[ "$different" -ge 20 ] && [ "$left" -ge 20 ] || { echo "FAILED store: only $different files seen and $left cut short"; exit 1; }
find "$out/data" -name '*.part' -exec touch -d '1 hour ago' {} +
"$lab" check "$out/data" > /dev/null
[ "$(find "$out/data" -name '*.part' | wc -l)" = 0 ] || { echo "FAILED store: leftovers stay"; exit 1; }
echo "store: whole after each of 200 kills, with $different different files, and $left saves that were cut short"
