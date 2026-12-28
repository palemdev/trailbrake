#!/bin/bash
# Compiles the simulation and the server with stock Rust, without Cargo or Rattle, and runs all tests.
# Run it from anywhere.
#   stock.sh        tests of every crate, then the simulator
#   stock.sh test   the same without the simulator, which measures speed and wants to run alone
#   stock.sh build  only the programs, at sim/target/{simlab,lap,races,wheel_lab,net,udp,physics,kerbs,wishes,probe,step_bench,replay_tool,trace_tool,trailbrake_server,crowd}
# STOCK_OUT is another folder for the output, and STOCK_FLAGS are flags in place of the default ones.
set -euo pipefail
out=${STOCK_OUT:-$(dirname "$0")/target}
mkdir -p "$out"
out=$(realpath "$out")
cd "$(dirname "$0")/.."
# From the lowest crate up, each with its folder. Each may use all those before it.
crates=(elementary:sim/elementary math:sim/math tb_types:types tb_text:text json:text/json tyre:sim/tyre aids:sim/aids
    powertrain:sim/powertrain chassis:sim/chassis sim:sim/sim car_file:sim/car_file track:sim/track timing:sim/timing exercise:sim/exercise codec:sim/codec
    fields:sim/fields replay:sim/replay trace:sim/trace garage:simlab/garage telemetry:simlab/telemetry driver:sim/driver
    stewards:sim/stewards race:sim/race racecraft:sim/racecraft approach:sim/approach tape:sim/race/tape
    wire:net/wire guest:net/guest host:net/host link:net/link drives:simlab/physics/drives
    wheel_limit:game/wheel/limit wheel:game/wheel)

read -ra chosen <<<"${STOCK_FLAGS:--C overflow-checks=on}"
flags=(--edition 2024 -C opt-level=3 "${chosen[@]}")
args=(--out "$out" --clean-rlibs)
for flag in "${flags[@]}"; do args+=("--flag=$flag"); done
for entry in "${crates[@]}"; do args+=(--crate "$entry"); done
programs=(probe:sim/elementary/probe step_bench:simlab/bench replay_tool:sim/replay/tool trace_tool:sim/trace/tool
    lap:simlab/lap races:simlab/race wheel_lab:simlab/wheel net:simlab/net udp:simlab/net/udp physics:simlab/physics kerbs:simlab/kerbs wishes:simlab/wishes simlab:simlab
    trailbrake_server:server crowd:server/crowd)
for entry in "${programs[@]}"; do args+=(--program "$entry"); done
if [ "${1:-}" != build ]; then
    args+=(--tests --test-program server_tests:server:src/main.rs)
fi
python3 tools/stock_build.py "${args[@]}"
# It measures speed, so it runs alone.
[ -n "${1:-}" ] || "$out/simlab"
