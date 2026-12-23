#!/bin/bash
# Compiles S2's crates with stock Rust, without Cargo or Rattle, and runs their tests.
#   stock.sh        tests of every crate, then the simulator
#   stock.sh build  only the simulator, at target/s2_simlab
set -euo pipefail
cd "$(dirname "$0")"
out=${S2_OUT:-target}
mkdir -p "$out"
flags=(--edition 2024 -L "$out" --out-dir "$out" -C opt-level=3 -C overflow-checks=on)
below=()
for crate in s2_math s2_tyre s2_powertrain s2_chassis s2_sim s2_data; do
    rustc "${flags[@]}" "${below[@]}" --crate-type rlib --crate-name "$crate" "$crate/src/stock.rs"
    below+=(--extern "$crate=$out/lib$crate.rlib")
    if [ "${1:-}" != build ]; then
        rustc "${flags[@]}" "${below[@]}" --test --crate-name "${crate}_tests" "$crate/src/stock.rs"
        "$out/${crate}_tests" --quiet
    fi
done
rustc "${flags[@]}" "${below[@]}" --crate-name s2_simlab s2_simlab/src/main.rs
[ "${1:-}" = build ] || "$out/s2_simlab"
