#!/bin/bash
# Compiles the simulation and the server with stock Rust, without Cargo or Rattle, and runs all tests.
# Run it from anywhere.
#   stock.sh        tests of every crate, then the simulator
#   stock.sh build  only the programs, at sim/target/{simlab,lap,races,wheel_lab,net,udp,physics,kerbs,probe,step_bench,replay_tool,trace_tool,trailbrake_server,crowd}
# STOCK_OUT is another folder for the output, and STOCK_FLAGS are flags in place of the default ones.
set -euo pipefail
out=${STOCK_OUT:-$(dirname "$0")/target}
mkdir -p "$out"
out=$(realpath "$out")
cd "$(dirname "$0")/.."
# From the lowest crate up, each with its folder. Each may use all those before it.
crates=(elementary:sim/elementary math:sim/math tb_types:types tb_text:text tyre:sim/tyre aids:sim/aids
    powertrain:sim/powertrain chassis:sim/chassis sim:sim/sim car_file:sim/car_file track:sim/track timing:sim/timing codec:sim/codec
    fields:sim/fields replay:sim/replay trace:sim/trace garage:simlab/garage telemetry:simlab/telemetry driver:sim/driver
    race:sim/race racecraft:sim/racecraft tape:sim/race/tape
    wire:net/wire guest:net/guest host:net/host link:net/link drives:simlab/physics/drives
    wheel_limit:game/wheel/limit wheel:game/wheel)

read -ra chosen <<<"${STOCK_FLAGS:--C overflow-checks=on}"
flags=(--edition 2024 --out-dir "$out" -C opt-level=3 "${chosen[@]}")
below=(-L "$out") # never empty, which the bash of macOS would refuse
jobs=$(mktemp "$out/jobs.XXXXXX")
trap 'rm -f "$jobs"' EXIT
later() { printf '%q ' "$@" >>"$jobs"; echo >>"$jobs"; }
# Libraries need each other in this order. Everything else is done four at a time afterwards.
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
        rm -f "$out/${crate}_tests"
        later sim/stock_test.sh "$out/${crate}_tests" "${flags[@]}" "${below[@]}" --test --crate-name "${crate}_tests" "$root"
    fi
done
programs=(probe:sim/elementary/probe step_bench:simlab/bench replay_tool:sim/replay/tool trace_tool:sim/trace/tool
    lap:simlab/lap races:simlab/race wheel_lab:simlab/wheel net:simlab/net udp:simlab/net/udp physics:simlab/physics kerbs:simlab/kerbs simlab:simlab
    trailbrake_server:server crowd:server/crowd)
for entry in "${programs[@]}"; do
    later rustc "${flags[@]}" "${below[@]}" --crate-name "${entry%%:*}" "${entry#*:}/src/main.rs"
done
tr '\n' '\0' <"$jobs" | xargs -0 -n 1 -P 4 bash -c
[ "${1:-}" = build ] || sim/stock_test.sh "$out/server_tests" "${flags[@]}" "${below[@]}" --test --crate-name server_tests server/src/main.rs
# It measures speed, so it runs alone.
[ "${1:-}" = build ] || "$out/simlab"
