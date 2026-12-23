#!/bin/bash
# Builds, proves and tests everything, and compiles the simulation crates with stock Rust. Run it before a merge.
#   ci.sh          uses the shared cache, so it proves only what is new
#   ci.sh --cold   uses no cache at all, for a milestone; Rattle's library alone takes three minutes
# Tests tagged `gpu` need the owner's desktop, so they are built and not run.
set -euo pipefail
cd "$(dirname "$0")"

# Rattle doesn't find tests by itself, so a crate without a rattle_test would pass with its tests unrun.
unregistered=0
while IFS= read -r build; do
    package=$(dirname "$build")
    if [ -d "$package/src" ] && grep -rqF '#[test]' "$package/src" && ! grep -q '^rattle_test(' "$build"; then
        echo "ci.sh: $package has tests, but its BUILD.bazel has no rattle_test" >&2
        unregistered=1
    fi
done < <(git ls-files --cached --others --exclude-standard -- 'BUILD.bazel' '*/BUILD.bazel')
[ "$unregistered" = 0 ]

# A crate may list modules that it leaves unproved, and a program still gets a verdict if it reaches nothing in them.
if git grep -nE '\b(unproved|unproved_tests|axioms)\b *=' -- 'spikes/s2/*BUILD.bazel' 'elementary/*BUILD.bazel'; then
    echo "ci.sh: a simulation crate can't leave anything unproved or assume anything" >&2
    exit 1
fi

# The library's elementary functions give other bits with each compiler.
spikes/s2/own_functions.py elementary spikes/s2/s2_* game/input/feel

echo "== Build and prove"
tools/rbuild ${1:+"$1"} build //...

echo "== Verdict"
# A green build doesn't show that the simulator is proved, so this looks at where the program comes from.
spikes/s2_probe/verdict.py //spikes/s2/s2_simlab

echo "== Test"
tools/rbuild test --test_tag_filters=-gpu //...

echo "== Steering and pedals"
tools/rbuild build //game/input/lab
bazel-bin/game/input/lab/lab | tail -n 1

echo "== Stock Rust"
spikes/s2/stock.sh

echo "== The same results from both compilers"
tools/rbuild build //elementary/probe //spikes/s2/s2_simlab
elementary/accuracy.py measure bazel-bin/elementary/probe/probe spikes/s2/target/probe --count 3000
spikes/s2/same_hashes.sh bazel-bin/spikes/s2/s2_simlab/s2_simlab spikes/s2/target/s2_simlab

echo "ci.sh: everything passes"
