#!/bin/bash
# Checks that two compilers' programs simulate the same drive to the last bit.
#   same_hashes.sh RATTLE STOCK    two builds of simlab
set -euo pipefail
car=$(dirname "$0")/../content/cars/roadster.car
one=$("$1" hashes "$car")
other=$("$2" hashes "$car")
if [ "$one" != "$other" ]; then
    echo "same_hashes.sh: Rattle and stock Rust simulate different drives. They part here, Rattle first:" >&2
    parts=$(diff <(echo "$one") <(echo "$other") || true)
    grep -m1 '^<' <<<"$parts" >&2
    grep -m1 '^>' <<<"$parts" >&2
    echo "Something in the step gives other bits, such as a function of the standard library: see docs/spikes/S2.md" >&2
    exit 1
fi
echo "the same states in all $(grep -c ' m/s, ' <<<"$one") seconds"
