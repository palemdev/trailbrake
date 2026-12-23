#!/bin/bash
# Times one step with Rattle and with stock Rust, on one recorded input, and compares their states.
#   run.sh [ROUNDS]    writes to bench/target
set -euo pipefail
cd "$(dirname "$0")"
rounds=${1:-5}
top=../../..
car=$top/spikes/s2/data/roadster.car

$top/tools/rbuild build :s2_bench 2>&1 | tee target.txt
mkdir -p target && mv target.txt target/build.txt
cp $top/bazel-bin/spikes/s2_probe/bench/s2_bench target/rattle

stock() { # NAME FLAG...
    local out=target/$1 below=() source crate; shift
    mkdir -p "$out"
    local flags=(--edition 2024 -L "$out" --out-dir "$out" -C opt-level=3 "$@")
    for source in elementary spikes/s2/{s2_math,s2_tyre,s2_powertrain,s2_chassis,s2_sim,s2_data}; do
        crate=$(basename "$source")
        rustc "${flags[@]}" "${below[@]}" --crate-type rlib --crate-name $crate "$top/$source/src/stock.rs"
        below+=(--extern "$crate=$out/lib$crate.rlib")
    done
    rustc "${flags[@]}" "${below[@]}" --crate-name s2_bench src/main.rs
}
whole=(-C lto=fat -C codegen-units=1)
stock checked -C overflow-checks=on
stock unchecked -C overflow-checks=off
stock checked_whole -C overflow-checks=on "${whole[@]}" -C target-cpu=x86-64-v3
stock unchecked_whole -C overflow-checks=off "${whole[@]}" -C target-cpu=x86-64-v3

target/checked/s2_bench record $car target/inputs
target/rattle hashes $car target/inputs target/rattle.hashes
target/checked/s2_bench hashes $car target/inputs target/checked.hashes
differs=$(cmp target/rattle.hashes target/checked.hashes 2>&1 || true)
echo "first state that differs: ${differs:-none}"
for round in $(seq "$rounds"); do
    echo "round $round, load $(cut -d' ' -f1 /proc/loadavg)"
    for each in rattle checked/s2_bench unchecked/s2_bench checked_whole/s2_bench unchecked_whole/s2_bench; do
        printf '  %-24s ' "${each%/s2_bench}"
        target/$each time $car target/inputs
    done
done
