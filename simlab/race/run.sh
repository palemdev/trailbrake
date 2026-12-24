#!/bin/bash
# Compiles this experiment with stock Rust, on top of the crates of `sim/stock.sh build`, which has to have run.
set -euo pipefail
cd "$(dirname "$0")/../.."
below=(-L sim/target)
for library in sim/target/lib*.rlib; do
    crate=$(basename "$library" .rlib)
    below+=(--extern "${crate#lib}=$library")
done
rustc --edition 2024 --out-dir sim/target -C opt-level=3 -C overflow-checks=on "${below[@]}" --crate-name race \
    simlab/race/src/main.rs
