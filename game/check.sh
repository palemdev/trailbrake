#!/bin/bash
# The game's automated check, on an invisible desktop.
#
#   game/check.sh [SECONDS]
#
# It builds the proved game and looks at what its verdict assumes. A script then drives for 20 s, or as long as asked,
# while the window is resized, hidden, shown and made fullscreen. Short runs follow: many resets and pauses, a quit by a
# signal, a window that is closed, and one that loses the focus. Any dropped tick, fault, validation error or bad exit fails.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" != --inside ]; then
    tools/rbuild build //game //backend:shaders

    echo "== The verdict's assumptions"
    # A build without a verdict leaves an older file, but only if it fails.
    listed=$(sed -n 's/^axiom tb_backend::all::ffi::\([a-z_]*\),.*/\1/p' bazel-bin/game/game.verdict.axioms | sort)
    declared=$(grep -oP '\bfn \Ktb_[a-z_]+' backend/tb_backend/src/all/ffi.rs | sort)
    all=$(grep -c '^axiom ' bazel-bin/game/game.verdict.axioms || true)
    if [ "$listed" != "$declared" ] || [ "$all" != 19 ] || [ "$(wc -l <<< "$listed")" != 19 ]; then
        echo "FAILED check.sh: the verdict doesn't assume just the 19 functions of ffi.rs:"
        diff <(echo "$declared") <(sed -n 's/^axiom \([^,]*\),.*/\1/p' bazel-bin/game/game.verdict.axioms | sort) || true
        exit 1
    fi
    echo "  the 19 functions of tb_backend's ffi, and nothing else"
    exec env SDL_AUDIO_DRIVER=dummy tools/offscreen game/check.sh --inside "${1:-20}"
fi

seconds=$2
out=$(mktemp -d)
trap 'kill -KILL $(jobs -p) 2> /dev/null || true; rm -rf "$out"' EXIT
failed=0

fail() {
    echo "FAILED check.sh: $*"
    failed=1
}

window() {
    swaymsg "[app_id=\"trailbrake\"] $*" > /dev/null || fail "swaymsg $*"
}

# A hung game ignores SIGTERM, so SIGKILL follows.
start() { # NAME SECONDS ARGS..
    local name=$1 limit=$2
    shift 2
    timeout -k 5 "$limit" bazel-bin/game/game --validation "$@" > "$out/$name" 2> "$out/$name.err" &
    running=$!
    for _ in $(seq 100); do
        swaymsg -t get_tree | grep -q '"app_id": "trailbrake"' && return
        kill -0 "$running" 2> /dev/null || break
        sleep 0.1
    done
    fail "$name opened no window within 10 s"
}

finish() { # NAME LEAST_STEPS
    local name=$1 status=0
    wait "$running" || status=$?
    sed 's/^/  /' "$out/$name" "$out/$name.err"
    [ "$status" = 0 ] || fail "$name ended with $status"
    grep -q " 0 dropped, 0 faults," "$out/$name" || fail "$name dropped ticks or had faults"
    grep -qx "validation errors: 0" "$out/$name" || fail "$name had validation errors"
    # The program can't count those of its shutdown.
    ! grep -q "vulkan error" "$out/$name.err" || fail "$name had validation errors on standard error"
    steps=$(sed -n 's/^ticks: \([0-9]*\) steps.*/\1/p' "$out/$name")
    [ "${steps:-0}" -ge "$2" ] || fail "$name made ${steps:-0} steps, not at least $2"
}

echo "== $seconds s of driving, resizing, hiding and showing"
start drive $((seconds * 3 + 30)) --script drive --frames $((seconds * 60)) --picture "$out/picture"
part=$(awk "BEGIN { print $seconds / 10 }")
sleep "$part"
window resize set 900 500
sleep "$part"
window resize set 400 700
sleep "$part"
window move container to workspace 2
sleep "$part"
window move container to workspace 1
sleep "$part"
for i in $(seq 20); do window resize set $((300 + i * 20)) $((200 + i * 10)); sleep 0.05; done
sleep "$part"
window fullscreen enable
sleep "$part"
window fullscreen disable
# The script pauses for half a second in 24.
finish drive $((seconds * 900))
[ "$(head -c 15 "$out/picture" | tr '\n' ' ')" = "P6 1280 720 255" ] || fail "that isn't a picture"
[ "$(stat -c %s "$out/picture")" = $((1280 * 720 * 3 + 16)) ] || fail "the picture has the wrong size"

echo "== Resets, pauses and cameras, one of them every few frames"
start restless 30 --script restless --frames 300
finish restless 2000

echo "== Told to quit by a signal"
start signal 30 --script drive
sleep 2
kill -TERM "$(pgrep -P "$running")"
finish signal 1000

echo "== Closed, with the devices"
start closed 30
sleep 2
window kill
finish closed 0

echo "== Losing the focus pauses"
# A window has the focus only if there is a keyboard, and wtype makes one.
if command -v wtype > /dev/null; then
    wtype -s 20000 x &
    keyboard=$!
    start focus 30 --go --frames 360
    sleep 2
    swaymsg workspace 2 > /dev/null
    sleep 1
    swaymsg workspace 1 > /dev/null
    finish focus 1000
    kill "$keyboard" 2> /dev/null || true
    # It ran for 6 s, and stayed paused for the last 4.
    [ "$steps" -le 4000 ] || fail "the game went on without the focus"
else
    echo "  skipped, since wtype isn't installed"
fi

[ "$failed" = 0 ] && echo "check.sh: everything passes"
exit "$failed"
