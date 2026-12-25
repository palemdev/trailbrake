#!/bin/bash
# For stock.sh: compiles one crate's tests and runs them.
#   stock_test.sh PROGRAM FLAGS...   FLAGS are for rustc, and make PROGRAM
set -euo pipefail
program=$1
shift
rustc "$@"
result=$("$program" --quiet 2>&1) || { printf '%s\n' "$program failed:" "$result" >&2; exit 1; }
printf '%s: %s\n' "$(basename "$program")" "$(grep "^test result" <<<"$result")"
