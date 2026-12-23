#!/bin/bash
# Turns drives into paths and compares every tick with the drive, with Rattle's build of the tool and another one.
# Both have to keep to the limits, and to print the same.
#   sim/trace/tool/compare.sh RATTLE_TOOL OTHER_TOOL
set -euo pipefail
cd "$(dirname "$(realpath "${BASH_SOURCE[0]}")")/../../.."
for drive in sim/trace/tool/testdata/*.path; do
    name=$(basename "$drive" .path)
    first=$("$1" check "$drive") || { echo "$first"; echo "compare: $1 misses the limits on $name" >&2; exit 1; }
    second=$("$2" check "$drive" | tr -d '\r') || { echo "$second"; echo "compare: $2 misses the limits on $name" >&2; exit 1; }
    if [ "$first" != "$second" ]; then
        diff <(echo "$first") <(echo "$second") || true
        echo "compare: the tools differ on $name" >&2
        exit 1
    fi
done
echo "compare: the paths of $(ls sim/trace/tool/testdata/*.path | wc -l) drives are the same and keep to the limits"
