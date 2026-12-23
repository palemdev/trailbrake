#!/bin/bash
# Times one step with Rattle and with stock Rust, on one recorded input, and compares their states.
#   run.sh [ROUNDS]    writes to simlab/bench/target
set -euo pipefail
cd "$(dirname "$0")/../.."
rounds=${1:-5}
car=content/cars/roadster.car
out=simlab/bench/target
mkdir -p "$out"

tools/rbuild build //simlab/bench:step_bench 2>&1 | tee "$out/build.txt"
cp bazel-bin/simlab/bench/step_bench "$out/rattle"

stock() { # NAME FLAG...
    STOCK_OUT=$out/$1 STOCK_FLAGS=${*:2} sim/stock.sh build
}
whole="-C lto=fat -C codegen-units=1 -C target-cpu=x86-64-v3"
stock checked -C overflow-checks=on
stock unchecked -C overflow-checks=off
stock checked_whole -C overflow-checks=on $whole
stock unchecked_whole -C overflow-checks=off $whole

for drive in record aided; do
    inputs=$out/$drive.inputs
    "$out/checked/step_bench" $drive $car "$inputs"
    "$out/rattle" hashes $car "$inputs" "$out/rattle.hashes"
    "$out/checked/step_bench" hashes $car "$inputs" "$out/checked.hashes"
    differs=$(cmp "$out/rattle.hashes" "$out/checked.hashes" 2>&1 || true)
    echo "first state that differs: ${differs:-none}"
    for round in $(seq "$rounds"); do
        echo "round $round, load $(cut -d' ' -f1 /proc/loadavg)"
        for each in rattle checked/step_bench unchecked/step_bench checked_whole/step_bench unchecked_whole/step_bench; do
            printf '  %-24s ' "${each%/step_bench}"
            "$out/$each" time $car "$inputs"
        done
    done
done
echo "with walls, by Rattle"
"$out/rattle" walls $car "$out/record.inputs"
