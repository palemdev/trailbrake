#!/bin/bash
# Runs a server with scripted players, with four who broadcast, and with somebody who sends it rubbish, and beside it one
# whose grid the computer's drivers fill and whose car is the GT3, all on this computer.
#
#   server/check.sh SERVER CROWD FOLDER [SECONDS]
#
# SERVER and CROWD are the programs, and FOLDER gets their files. They play for 20 s, or for SECONDS.
set -euo pipefail
[ $# -ge 3 ] || { sed -n '2,7s/^# \{0,1\}//p' "$0" >&2; exit 2; }
server=$(realpath "$1") crowd=$(realpath "$2") folder=$3 seconds=${4:-20}
cd "$(dirname "$0")/.."
rm -rf "$folder"
mkdir -p "$folder"
fail() {
    cat "$folder"/*.txt >&2
    echo "FAILED server/check.sh: $*" >&2
    exit 1
}
port=$(python3 -c 'import socket
ports = [socket.socket(socket.AF_INET6, socket.SOCK_DGRAM) for _ in range(2)]
for port in ports:
    port.bind(("::", 0))
print(*(port.getsockname()[1] for port in ports))')
read -r port mixed_port <<< "$port"
settings='[server]\nport = %s\nmost_per_address = 12\nrace_laps = 1\npractice_minutes = 5\nqualifying_minutes = 5\nopponents = %s\nmost_casters = 4\ncaster_code = the league 2026\ncar = %s\n'
printf "$settings" "$port" no roadster > "$folder/settings"
printf "$settings" "$mixed_port" yes gt3 > "$folder/mixed-settings"

"$server" --content content --settings "$folder/mixed-settings" --check > "$folder/check.txt" 2>&1 || fail "--check"
"$server" --content content --settings "$folder/settings" > "$folder/server.txt" 2>&1 &
first=$!
"$server" --content content --settings "$folder/mixed-settings" > "$folder/mixed-server.txt" 2>&1 &
second=$!
trap 'kill $first $second 2> /dev/null || true' EXIT
sleep 0.5
"$server" --probe "localhost:$port" > "$folder/probe.txt" 2>&1 || fail "--probe"
"$crowd" "localhost:$mixed_port" 2 "$seconds" ready car gt3 > "$folder/mixed-crowd.txt" 2>&1 &
few=$!
"$crowd" "localhost:$port" 12 "$seconds" ready light flood 1000 casters 4 code "the league 2026" > "$folder/crowd.txt" 2>&1 || fail "the scripted players"
wait $few || fail "the scripted players among the computer's drivers"
kill -0 $first 2> /dev/null && kill -0 $second 2> /dev/null || fail "a server has ended"
! grep -q panicked "$folder/server.txt" "$folder/mixed-server.txt" || fail "a server had a fault"
grep -q "the race begins" "$folder/server.txt" && grep -q "the race begins" "$folder/mixed-server.txt" || fail "there was no race"
grep -q "qualifying begins" "$folder/server.txt" && grep -q "qualifying begins" "$folder/mixed-server.txt" || fail "there was no qualifying"
kill $first $second
wait $first $second 2> /dev/null || true
! grep -q "the league" "$folder"/*server.txt || fail "the code is in the log"
echo "server/check.sh: twelve players, four who broadcast and a flood of rubbish, $(grep -c online "$folder/crowd.txt") of 16 still there"
