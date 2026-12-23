#!/bin/bash
# S1's automated check, on an invisible desktop.
#
#   spikes/s1/check.sh [SECONDS] [PROGRAM]
#
# It builds the program with its verdict, and runs it for 60 s while it resizes its window, moves it to a workspace that
# isn't shown and brings it back. Then come two short runs: one is told to quit by a signal, and one has a gamepad that
# only SDL sees. PROGRAM is s1 or s1_fast.
set -euo pipefail
cd "$(dirname "$0")/../.."

if [ "${1:-}" != --inside ]; then
    seconds=${1:-60} program=${2:-s1}
    tools/rbuild build "//spikes/s1:$program" //spikes/s1:virtual_pad.so //backend:shaders
    exec env SDL_AUDIO_DRIVER=dummy tools/offscreen spikes/s1/check.sh --inside "$seconds" "bazel-bin/spikes/s1/$program"
fi

seconds=$2 program=$3
shaders=bazel-bin/backend/shaders
out=$(mktemp -d)
trap 'kill -KILL $(jobs -p) 2> /dev/null || true; rm -rf "$out"' EXIT
failed=0

fail() {
    echo "FAILED check.sh: $*"
    failed=1
}

wait_for() { # LINE FILE
    for _ in $(seq 100); do
        grep -q "^$1" "$2" && return
        sleep 0.1
    done
    fail "no \"$1\" within 10 s"
}

window() {
    swaymsg "[app_id=\"trailbrake\"] $*" > /dev/null || fail "swaymsg $*"
}

# SDL turns SIGTERM into an event, so only SIGKILL ends a program that hangs.
start() { # NAME SECONDS ARGS..
    local name=$1 limit=$2
    shift 2
    timeout -k 5 "$limit" "$program" "$@" > "$out/$name" 2> "$out/$name.err" &
    running=$!
    wait_for ready "$out/$name"
}

finish() { # NAME EXPECTED
    local status=0
    wait "$running" || status=$?
    sed 's/^/  /' "$out/$1" "$out/$1.err"
    [ "$status" = "$2" ] || fail "$1 ended with $status, not $2"
}

echo "== $seconds s of resizing, hiding and showing"
start long $((seconds + 30)) check "$shaders" "$seconds"
part=$(awk "BEGIN { print $seconds / 12 }")
sleep "$part"
sleep "$part"
window resize set 900 500
sleep "$part"
window resize set 400 700
sleep "$part"
window move container to workspace 2
sleep "$part"
window resize set 700 400
sleep "$part"
window move container to workspace 1
sleep "$part"
# Sway merges those that come faster than the window answers.
for i in $(seq 40); do window resize set $((300 + i * 10)) $((200 + i * 5)); sleep 0.05; done
sleep "$part"
window fullscreen enable
sleep "$part"
window fullscreen disable
finish long 0
grep -q "^largest swapchain: 1920 x 1080$" "$out/long" || fail "the swapchain didn't follow the window to fullscreen"
# The program can't count what comes after its last look, so the shutdown's errors are looked for here.
complaints=$(grep -c "vulkan error" "$out/long.err" || true)
[ "$complaints" = 1 ] || fail "$complaints validation errors on standard error, not just the deliberate one"

echo "== SIGTERM on the simulation's thread"
start signal 20 check "$shaders" 15
sleep 1
process=$(pgrep -P "$running")
# The simulation's thread is the one that sleeps a thousand times a second.
python3 - "$process" <<'PYTHON' || fail "no thread to send the signal to"
import ctypes, os, sys, time

process = int(sys.argv[1])

def sleeps():
    counts = {}
    for thread in os.listdir(f"/proc/{process}/task"):
        for line in open(f"/proc/{process}/task/{thread}/status"):
            if line.startswith("voluntary_ctxt_switches"):
                counts[int(thread)] = int(line.split()[1])
    return counts

before = sleeps()
time.sleep(1)
after = sleeps()
rates = {thread: after[thread] - before.get(thread, 0) for thread in after if thread != process}
thread = min(rates, key=lambda it: abs(rates[it] - 1000))
print(f"  thread {thread - process} after the first, which slept {rates[thread]} times in 1 s", flush=True)
SYS_tgkill = 234
sys.exit(abs(rates[thread] - 1000) > 200 or ctypes.CDLL(None).syscall(SYS_tgkill, process, thread, 15) != 0)
PYTHON
finish signal 1
grep -q "^told to quit" "$out/signal" || fail "the signal didn't end the program"
! grep -q "^FAILED" "$out/signal" || fail "the signal disturbed the program"

echo "== A gamepad, rumble and a tone"
# SDL drops a pad's input while the window has no focus, and this desktop has no seat to give it one.
export SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1
export SDL_AUDIO_DRIVER=disk SDL_AUDIO_DISK_OUTPUT_FILE="$out/sound"
export LD_PRELOAD="$PWD/bazel-bin/spikes/s1/virtual_pad.so"
start play 20 play "$shaders"
unset LD_PRELOAD
sleep 3
# To look at. It shows the bars and squares that virtual_pad.c describes.
! command -v grim > /dev/null || grim bazel-bin/spikes/s1/pad.png
sleep 3
kill -TERM "$(pgrep -P "$running")"
finish play 0
for line in "added" "button 0 down" "rumble: Ok" "button 1 down" "button 1 up" "removed"; do
    grep -q "^$line" "$out/play" || fail "no \"$line\""
done
grep -q "^virtual pad: rumble 39321 39321" "$out/play.err" || fail "the pad wasn't told to rumble"
python3 - "$out/sound" <<'PYTHON' || fail "that isn't half a second of 440 Hz"
import array, sys

# The disk driver writes stereo samples of 32-bit floats at 48 kHz.
left = array.array("f", open(sys.argv[1], "rb").read())[::2]
loud = [i for i, sample in enumerate(left) if abs(sample) > 1e-3]
sound = left[loud[0]:loud[-1]] if loud else []
turns = sum(before < 0 <= after for before, after in zip(sound, sound[1:]))
seconds = len(sound) / 48000
print(f"  a tone of {seconds:.3f} s with {turns} turns, as loud as {max(left):.2f}")
sys.exit(not (0.48 < seconds < 0.51 and abs(turns - 440 * seconds) <= 2))
PYTHON

[ "$failed" = 0 ] && echo "check.sh: everything passes"
exit "$failed"
