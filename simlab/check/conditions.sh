#!/bin/bash
# Checks that the car stays one that a player can drive on tyres that aren't warm and new.
#   conditions.sh SIMLAB INPUT_LAB    the two programs
#
# On live tyres every check has to pass, as on held ones. On tyres held cold, hot or worn, some of the input lab's fixed
# limits can't be met with so much less grip. How many fail says how far the car has moved from the one that was tuned,
# so each condition has a most: a little above what was measured on 2026-12-23, which stands behind it.
# There is a least too: with fewer, the tyres hardly lose grip any more, or aren't the ones that the name says.
set -euo pipefail
simlab=$1
lab=$2
out=$(mktemp)
trap 'rm -f "$out"' EXIT

for program in "$simlab" "$lab"; do
    "$program" all @live > "$out" || { grep FAIL "$out" >&2; echo "conditions.sh: $(basename "$program") fails on live tyres" >&2; exit 1; }
    echo "$(basename "$program") on live tyres: $(tail -n 1 "$out")"
done

while read -r tyres least most measured; do
    # It exits with 1 if a check fails, and with 2 if it couldn't start.
    status=0
    "$lab" all "@$tyres" > "$out" || status=$?
    failed=$(sed -n 's/^[0-9]* checks, \([0-9]*\) failed$/\1/p' "$out")
    if [ "$status" -gt 1 ] || [ -z "$failed" ]; then
        echo "conditions.sh: the input lab didn't finish on $tyres tyres" >&2
        exit 1
    fi
    echo "lab on $tyres tyres: $failed failed, from $least to $most (measured: $measured)"
    if [ "$failed" -gt "$most" ] || [ "$failed" -lt "$least" ]; then
        grep FAIL "$out" >&2
        echo "conditions.sh: $failed failures on $tyres tyres, which isn't from $least to $most" >&2
        exit 1
    fi
done <<'END'
cold 2 6 4
hot 5 12 9
worn 1 5 3
front-hot 1 5 3
rear-hot 20 40 31
END
