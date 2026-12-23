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
if git grep -nE '\b(unproved|unproved_tests|axioms)\b *=' -- 'sim/*BUILD.bazel' 'simlab/*BUILD.bazel'; then
    echo "ci.sh: a simulation crate can't leave anything unproved or assume anything" >&2
    exit 1
fi

# The library's elementary functions give other bits with each compiler.
tools/own_functions.py sim simlab types text game/input/src game/session

echo "== Build and prove"
tools/rbuild ${1:+"$1"} build //...

echo "== Verdict"
# A green build doesn't show that the simulator is proved, so this looks at where the program comes from.
tools/verdict.py //simlab

echo "== Test"
tools/rbuild test --test_tag_filters=-gpu //...

echo "== Steering and pedals"
tools/rbuild build //game/input/lab
bazel-bin/game/input/lab/lab | tail -n 1

echo "== Stock Rust"
sim/stock.sh

echo "== The same results from both compilers"
tools/rbuild build //sim/elementary/probe //simlab
sim/elementary/accuracy.py measure bazel-bin/sim/elementary/probe/probe sim/target/probe --count 3000
sim/same_hashes.sh bazel-bin/simlab/simlab sim/target/simlab

echo "ci.sh: everything passes"
