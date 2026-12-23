#!/bin/bash
# Builds each probe with Rattle, proved at O3, and with stock Rust, and compares what the two print.
#   probe.sh [NAME]...    one line for each, and the messages of a failure in target/NAME.txt
cd "$(dirname "$0")"
mkdir -p target
[ $# -gt 0 ] || set -- $(cd src && ls *.rs | sed 's/\.rs$//')
for name in "$@"; do
    stock=ok
    rustc --edition 2024 -O -A warnings -o "target/$name" "src/$name.rs" 2> "target/$name.stock" || stock=refused
    [ $stock = refused ] || "target/$name" > "target/$name.want" 2> /dev/null
    start=$(date +%s%N)
    if ../../../tools/rbuild build ":p_$name" > "target/$name.txt" 2>&1; then
        rattle=proved
        timeout 20 prlimit --core=1 "../../../bazel-bin/spikes/s2_probe/dialect/p_$name" > "target/$name.got" 2> /dev/null
        code=$?
        if [ $stock = refused ]; then same="exit $code"; elif cmp -s "target/$name.want" "target/$name.got"; then same="same output"; else same="OTHER OUTPUT, exit $code"; fi
    else
        rattle=REFUSED
        same=$(grep -m1 '^error' "target/$name.txt")
    fi
    printf '%-16s stock %-8s rattle %-8s %5d ms  %s\n' "$name" $stock $rattle $((($(date +%s%N) - start) / 1000000)) "$same"
done
