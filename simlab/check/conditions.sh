#!/bin/bash
# Checks that the car stays one that a player can drive on tyres that aren't warm and new.
#   conditions.sh SIMLAB            the simulator on live tyres, which measures speed too, so it wants to run alone
#   conditions.sh SIMLAB INPUT_LAB  that, and then the input lab on each kind, side by side
#   conditions.sh - INPUT_LAB       only the input lab
#
# On live tyres every check has to pass, as on held ones. On tyres held cold, hot or worn, some of the input lab's fixed
# limits can't be met with so much less grip. How many fail says how far the car has moved from the one that was tuned,
# so each condition has a most: a little above what was measured on 2026-12-23, which stands behind it.
# There is a least too: with fewer, the tyres hardly lose grip any more, or aren't the ones that the name says.
#
# In the rain, on warm, new rain tyres, every check has to pass. The lab has limits of its own for the wet.
set -euo pipefail
simlab=$1
lab=${2:-}
out=$(mktemp -d)
trap 'kill $(jobs -p) 2> /dev/null || true; rm -rf "$out"' EXIT

live() { # PROGRAM
    local said
    said=$out/$(basename "$1")
    "$1" all @live > "$said" || { grep FAIL "$said" >&2; echo "conditions.sh: $(basename "$1") fails on live tyres" >&2; return 1; }
    echo "$(basename "$1") on live tyres: $(tail -n 1 "$said")"
}

held() { # TYRES LEAST MOST MEASURED
    local tyres=$1 least=$2 most=$3 measured=$4 said=$out/$1 status=0 failed
    # It exits with 1 if a check fails, and with 2 if it couldn't start.
    "$lab" all "@$tyres" > "$said" || status=$?
    failed=$(sed -n 's/^[0-9]* checks, \([0-9]*\) failed$/\1/p' "$said")
    if [ "$status" -gt 1 ] || [ -z "$failed" ]; then
        echo "conditions.sh: the input lab didn't finish on $tyres tyres" >&2
        return 1
    fi
    echo "lab on $tyres tyres: $failed failed, from $least to $most (measured: $measured)"
    if [ "$failed" -gt "$most" ] || [ "$failed" -lt "$least" ]; then
        grep FAIL "$said" >&2
        echo "conditions.sh: $failed failures on $tyres tyres, which isn't from $least to $most" >&2
        return 1
    fi
}

rain() { # CAR
    local said=$out/rain-$1
    "$lab" all "content/cars/$1.car" rain > "$said" || { grep FAIL "$said" >&2; echo "conditions.sh: the input lab fails in the rain with the $1" >&2; return 1; }
    echo "lab in the rain, $1: $(tail -n 1 "$said")"
}

[ "$simlab" = - ] || live "$simlab"
[ -n "$lab" ] || exit 0
running=()
live "$lab" & running+=($!)
for car in roadster gt3 touring; do rain "$car" & running+=($!); done
while read -r tyres least most measured; do
    held "$tyres" "$least" "$most" "$measured" & running+=($!)
done <<'END'
cold 2 6 4
hot 5 12 9
worn 1 5 3
front-hot 1 5 3
rear-hot 20 40 31
END
failed=0
for each in "${running[@]}"; do wait "$each" || failed=1; done
exit $failed
