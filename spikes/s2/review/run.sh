#!/bin/bash
# Builds the crates with stock Rust, and then the review's probe against them. Run it from anywhere.
set -euo pipefail
cd "$(dirname "$0")/.."
./stock.sh build
flags=(--edition 2024 -L target --out-dir target -C opt-level=3)
for crate in elementary s2_math s2_tyre s2_powertrain s2_chassis s2_sim s2_data; do
    flags+=(--extern "$crate=target/lib$crate.rlib")
done
rustc "${flags[@]}" --crate-name s2_probe review/probe.rs
target/s2_probe
