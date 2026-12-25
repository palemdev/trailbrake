#!/bin/bash
# Runs the server with scripted players and with somebody who sends it rubbish, all on this computer.
#
#   server/check.sh SERVER CROWD FOLDER [SECONDS]
#
# SERVER and CROWD are the programs, and FOLDER gets their files. They play for 20 s, or for SECONDS.
set -euo pipefail
[ $# -ge 3 ] || { sed -n '2,6s/^# \{0,1\}//p' "$0" >&2; exit 2; }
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
port = socket.socket(socket.AF_INET6, socket.SOCK_DGRAM)
port.bind(("::", 0))
print(port.getsockname()[1])')
printf '[server]\nport = %s\nmost_per_address = 12\nrace_laps = 1\npractice_minutes = 5\n' "$port" > "$folder/settings"

"$server" --content content --check > "$folder/check.txt" 2>&1 || fail "--check"
"$server" --content content --settings "$folder/settings" > "$folder/server.txt" 2>&1 &
trap 'kill $! 2> /dev/null || true' EXIT
sleep 0.5
"$server" --probe "localhost:$port" > "$folder/probe.txt" 2>&1 || fail "--probe"
"$crowd" "localhost:$port" 12 "$seconds" ready light flood 1000 > "$folder/crowd.txt" 2>&1 || fail "the scripted players"
kill -0 $! 2> /dev/null || fail "the server has ended"
! grep -q panicked "$folder/server.txt" || fail "the server had a fault"
grep -q "race" "$folder/server.txt" || fail "there was no race"
kill $!
wait $! 2> /dev/null || true
echo "server/check.sh: twelve players and a flood of rubbish, $(grep -c online "$folder/crowd.txt") of 12 still there"
