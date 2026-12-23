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

echo "== Build and prove"
tools/rbuild ${1:+"$1"} build //...

echo "== Test"
tools/rbuild test --test_tag_filters=-gpu //...

echo "== Stock Rust"
spikes/s2/stock.sh

echo "ci.sh: everything passes"
