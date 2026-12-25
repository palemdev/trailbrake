#!/bin/bash
# Compiles the simulation with stock Rust, without Cargo or Rattle, and runs its tests. Run it from anywhere.
#   stock.sh        tests of every crate, then the simulator
#   stock.sh build  only the programs, at sim/target/{simlab,lap,races,wheel_lab,physics,kerbs,probe,step_bench,replay_tool,trace_tool}
# STOCK_OUT is another folder for the output, and STOCK_FLAGS are flags in place of the default ones.
set -euo pipefail
out=${STOCK_OUT:-$(dirname "$0")/target}
mkdir -p "$out"
out=$(realpath "$out")
cd "$(dirname "$0")/.."
# From the lowest crate up, each with its folder. Each may use all those before it.
crates=(elementary:sim/elementary math:sim/math tb_types:types tb_text:text tyre:sim/tyre aids:sim/aids
    powertrain:sim/powertrain chassis:sim/chassis sim:sim/sim car_file:sim/car_file track:sim/track timing:sim/timing codec:sim/codec
    replay:sim/replay trace:sim/trace garage:simlab/garage telemetry:simlab/telemetry driver:sim/driver
    race:sim/race racecraft:sim/racecraft tape:sim/race/tape wheel_limit:game/wheel/limit wheel:game/wheel)

read -ra chosen <<<"${STOCK_FLAGS:--C overflow-checks=on}"
flags=(--edition 2024 --out-dir "$out" -C opt-level=3 "${chosen[@]}")
below=(-L "$out") # never empty, which the bash of macOS would refuse
for entry in "${crates[@]}"; do
    crate=${entry%%:*} source=${entry#*:}
    root=$source/src/stock.rs
    if [ -e "$source/stock.py" ]; then
        # Plain Rattle, whose contracts stock Rust can't read. The script writes the same code without them.
        "$source/stock.py" "$out/$crate"
        root=$out/$crate/stock.rs
    fi
    rustc "${flags[@]}" "${below[@]}" --crate-type rlib --crate-name "$crate" "$root"
    below+=(--extern "$crate=$out/lib$crate.rlib")
    if [ "${1:-}" != build ]; then
        rustc "${flags[@]}" "${below[@]}" --test --crate-name "${crate}_tests" "$root"
        "$out/${crate}_tests" --quiet
    fi
done
rustc "${flags[@]}" "${below[@]}" --crate-name probe sim/elementary/probe/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name step_bench simlab/bench/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name replay_tool sim/replay/tool/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name trace_tool sim/trace/tool/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name lap simlab/lap/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name races simlab/race/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name wheel_lab simlab/wheel/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name physics simlab/physics/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name kerbs simlab/kerbs/src/main.rs
rustc "${flags[@]}" "${below[@]}" --crate-name simlab simlab/src/main.rs
[ "${1:-}" = build ] || "$out/simlab"
