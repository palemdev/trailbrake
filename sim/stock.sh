#!/bin/bash
# Compiles the simulation with stock Rust, without Cargo or Rattle, and runs its tests. Run it from anywhere.
#   stock.sh        tests of every crate, then the simulator
#   stock.sh build  only the programs, at sim/target/{simlab,probe,step_bench}
# STOCK_OUT is another folder for the output, and STOCK_FLAGS are flags in place of the default ones.
set -euo pipefail
out=$(realpath -m "${STOCK_OUT:-$(dirname "$0")/target}")
cd "$(dirname "$0")/.."
mkdir -p "$out"
# From the lowest crate up. Each may use all those before it.
crates=(sim/elementary sim/math sim/tyre sim/powertrain sim/chassis sim/sim sim/car_file)

read -ra chosen <<<"${STOCK_FLAGS:--C overflow-checks=on}"
flags=(--edition 2024 -L "$out" --out-dir "$out" -C opt-level=3 "${chosen[@]}")
below=()
for source in "${crates[@]}"; do
    crate=$(basename "$source")
    rustc "${flags[@]}" "${below[@]}" --crate-type rlib --crate-name "$crate" "$source/src/stock.rs"
    below+=(--extern "$crate=$out/lib$crate.rlib")
    if [ "${1:-}" != build ]; then
        rustc "${flags[@]}" "${below[@]}" --test --crate-name "${crate}_tests" "$source/src/stock.rs"
        "$out/${crate}_tests" --quiet
    fi
done
rustc "${flags[@]}" "${below[@]}" --crate-name probe sim/elementary/probe/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name step_bench simlab/bench/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name simlab simlab/src/main.rs
[ "${1:-}" = build ] || "$out/simlab"
