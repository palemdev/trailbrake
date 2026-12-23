#!/bin/bash
# The game's automated check, on an invisible desktop.
#
#   game/check.sh [SECONDS]
#
# It builds the proved game and looks at what its verdict assumes. A script then drives on the default track for 20 s, or
# as long as asked, while the window is resized, hidden, shown and made fullscreen. Short runs follow: many resets and
# pauses on the plane, every way in which a run goes on elsewhere or stops, ABS and traction control switched at every
# kind of moment, hot tyres that are kept or changed, sound at 60 and 30 Hz with frames that are held up, no sound, files with mistakes, a quit by a
# signal, a window that is closed, and one that loses the focus. Then comes a whole lap, which takes over three minutes.
# The recordings have to play back to the same bits. Before all that, the game draws fixed views, which have to look as
# before (tools/looks), and measures the graphics card. Any dropped tick, validation error, bad exit, or fault that nobody
# asked for fails.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" != --inside ]; then
    tools/rbuild build //game //backend:shaders //sim/replay/tool

    echo "== The verdict's assumptions"
    # A build without a verdict leaves an older file, but only if it fails.
    listed=$(sed -n 's/^axiom tb_backend::all::ffi::\([a-z_]*\),.*/\1/p' bazel-bin/game/game.verdict.axioms | sort)
    declared=$(grep -oP '\bfn \Ktb_[a-z_]+' backend/tb_backend/src/all/ffi.rs | sort)
    all=$(grep -c '^axiom ' bazel-bin/game/game.verdict.axioms || true)
    if [ "$listed" != "$declared" ] || [ "$all" != 21 ] || [ "$(wc -l <<< "$listed")" != 21 ]; then
        echo "FAILED check.sh: the verdict doesn't assume just the 21 functions of ffi.rs:"
        diff <(echo "$declared") <(sed -n 's/^axiom \([^,]*\),.*/\1/p' bazel-bin/game/game.verdict.axioms | sort) || true
        exit 1
    fi
    echo "  the 21 functions of tb_backend's ffi, and nothing else"
    exec env SDL_AUDIO_DRIVER=dummy tools/offscreen game/check.sh --inside "${1:-20}"
fi

seconds=$2
out=$(mktemp -d)
trap 'kill -KILL $(jobs -p) 2> /dev/null || true; rm -rf "$out"' EXIT
failed=0
track=content/tracks/falkenbruch.track
# The driver's own recordings stay out of this.
export XDG_DATA_HOME=$out/data

fail() {
    echo "FAILED check.sh: $*"
    failed=1
}

window() {
    swaymsg "[app_id=\"trailbrake\"] $*" > /dev/null || fail "swaymsg $*"
}

# How `start` opens the game. Most runs need a window, to resize it.
shape=(--window)

# A hung game ignores SIGTERM, so SIGKILL follows.
start() { # NAME SECONDS ARGS..
    local name=$1 limit=$2
    shift 2
    timeout -k 5 "$limit" bazel-bin/game/game --validation "${shape[@]}" "$@" > "$out/$name" 2> "$out/$name.err" &
    running=$!
    for _ in $(seq 100); do
        swaymsg -t get_tree | grep -q '"app_id": "trailbrake"' && return
        kill -0 "$running" 2> /dev/null || break
        sleep 0.1
    done
    fail "$name opened no window within 10 s"
}

# Until a line is in what the running game says.
await() { # FILE TEXT
    for _ in $(seq 150); do
        ! grep -q "$2" "$out/$1" || return 0
        sleep 0.1
    done
    fail "$1 never said \"$2\""
}

finish() { # NAME LEAST_STEPS [FAULTS]
    local name=$1 status=0
    wait "$running" || status=$?
    sed 's/^/  /' "$out/$name" "$out/$name.err"
    [ "$status" = 0 ] || fail "$name ended with $status"
    grep -q " 0 dropped, ${3:-0} faults," "$out/$name" || fail "$name dropped ticks or didn't have ${3:-0} faults"
    grep -qx "validation errors: 0" "$out/$name" || fail "$name had validation errors"
    # The program can't count those of its shutdown.
    ! grep -q "vulkan error" "$out/$name.err" || fail "$name had validation errors on standard error"
    steps=$(sed -n 's/^ticks: \([0-9]*\) steps.*/\1/p' "$out/$name")
    [ "${steps:-0}" -ge "$2" ] || fail "$name made ${steps:-0} steps, not at least $2"
}

# The recording has this many jumps, and drives the same again.
replays() { # NAME JUMPS
    local file
    file=$(sed -n 's/^recording: //p' "$out/$1")
    if [ ! -s "$file" ]; then
        fail "$1 left no recording"
    elif ! bazel-bin/sim/replay/tool/tool play "$file" --on "$track" > "$out/replayed"; then
        sed 's/^/  /' "$out/replayed"
        fail "the recording of $1 comes out differently"
    else
        sed 's/^/  /' "$out/replayed"
        grep -qx "the same states, with $(($2 + 1)) epochs" "$out/replayed" || fail "the recording of $1 hasn't $2 jumps"
        ! grep -q "cut off" "$out/replayed" || fail "the recording of $1 has no end"
    fi
}

echo "== The car and the track from fixed places, against earlier pictures"
tools/looks --inside || fail "the game looks different"

echo "== The graphics card's times, over a lap and for each place"
timeout -k 5 120 bazel-bin/game/game --measure --size 640x360 --validation > "$out/measure" 2>&1 || fail "--measure ended with $?"
sed 's/^/  /' "$out/measure"
grep -q "^graphics card: median [0-9.]* ms" "$out/measure" || fail "--measure gave no time"
grep -qx "validation errors: 0" "$out/measure" || fail "--measure had validation errors"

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
grep -qx 'recording: none' "$out/drive" || fail "a script was recorded without being asked to"
[ "$(head -c 15 "$out/picture" | tr '\n' ' ')" = "P6 1280 720 255" ] || fail "that isn't a picture"
[ "$(stat -c %s "$out/picture")" = $((1280 * 720 * 3 + 16)) ] || fail "the picture has the wrong size"

echo "== Resets, pauses and cameras, one of them every few frames"
start restless 30 --script restless --plane --frames 300
finish restless 2000

echo "== Recoveries, reloads with a good and a broken file, resets, faults and pauses"
cp content/cars/roadster.car "$out/test.car"
start lifecycle 60 --script lifecycle --car "$out/test.car" --recordings "$out/recordings" --frames 1200
await lifecycle "^Recovery"
sed -i 's/^sprung_mass *=.*/sprung_mass = 900/' "$out/test.car"
await lifecycle "^Reload"
sed -i 's/^sprung_mass *=.*/sprung_mass = heavy/' "$out/test.car"
await lifecycle.err "the old car stays"
cp content/cars/roadster.car "$out/test.car"
finish lifecycle 12000 3
jumps=$(sed -n 's/ at tick .*//p' "$out/lifecycle" | tr '\n' ' ')
[ "$jumps" = "Recovery Reload Reset Fault Fault Fault Reset Reload Reset Reset " ] || fail "the jumps were: $jumps"
line=$(grep -n '^sprung_mass' content/cars/roadster.car | cut -d: -f1)
grep -q "test.car: line $line: .*heavy" "$out/lifecycle.err" || fail "the broken file's message lacks the file or the line"
grep -q "^sound: 0 underruns" "$out/lifecycle" || fail "lifecycle had gaps in its sound"
# Before each of the three faults, the state is spoilt, and that is a jump too.
replays lifecycle 13

echo "== ABS and traction control, switched while driving, in a pause, and around a reset, reloads and a fault"
# What the game said of an aid. Two that switch in one frame share a line.
switches() { # NAME AID
    sed 's/\. /\n/g' "$out/$1" | sed -n "s/^$2 is //p" | tr '\n' ' '
}
# Whether ABS holds a brake back after this many ticks of a recording.
abs_acts() { # FILE TICK
    bazel-bin/sim/replay/tool/tool state "$1" "$2" --on "$track" | tr -d ' \n' |
        grep -o 'caps:Caps{brakes:\[[^]]*' | grep -q '[[,]0\.'
}
cp content/cars/roadster.car "$out/test.car"
start aids 60 --script aids --car "$out/test.car" --recordings "$out/recordings" --frames 1425
await aids "^Reset"
sed -i 's/^sprung_mass *=.*/sprung_mass = 900/' "$out/test.car"
await aids "^Reload"
sed -i 's/^sprung_mass *=.*/sprung_mass = heavy/' "$out/test.car"
await aids.err "the old car stays"
# 1425 frames at 60 Hz are 23.75 s, of which 0.8 are a pause. The screen may be a little faster than that.
finish aids 22900 1
jumps=$(sed -n 's/ at tick .*//p' "$out/aids" | tr '\n' ' ')
[ "$jumps" = "Reset Reload Fault " ] || fail "the jumps were: $jumps"
# Both start on, and what is switched twice in one frame says nothing.
[ "$(switches aids ABS)" = "off on off on off on off on off on " ] || fail "ABS went $(switches aids ABS)"
[ "$(switches aids "Traction control")" = "off on off on off on off " ] ||
    fail "traction control went $(switches aids "Traction control")"
# The fault is a jump of its own after the state is spoilt.
replays aids 4
# All of these are while the driver brakes. The script's times lack the 0.8 s of its pause here.
file=$(sed -n 's/^recording: //p' "$out/aids")
for tick in 3200 4300 8300 13400 18400 23000; do
    abs_acts "$file" $tick || fail "ABS doesn't act at tick $tick, though it is on"
done
# Off while braking, since the pause, after the reset, after the good reload, and after the broken one and the fault.
for tick in 3700 7500 12700 17700 22500; do
    ! abs_acts "$file" $tick || fail "ABS acts at tick $tick, though it is off"
done

echo "== Tyres that get hot, and are kept or changed"
# The surface's temperature and the wear of the rear left tyre after this many ticks of a recording.
tyre() { # FILE TICK
    bazel-bin/sim/replay/tool/tool state "$1" "$2" --on "$track" | tr -d ' \n' |
        sed -n 's/.*treads:\[Tread{[^}]*},Tread{[^}]*},Tread{surface:\([0-9.e-]*\),core:[0-9.e-]*,wear:\([0-9.e-]*\).*/\1 \2/p'
}
holds() { # CONDITION WHAT, with b and w of before the jump, and a and v of after it
    awk "BEGIN { b = \"$before\" + 0; w = \"${before#* }\" + 0; a = \"$after\" + 0; v = \"${after#* }\" + 0; exit !($1) }" ||
        fail "$2: the tyre went from $before to $after"
}
cp content/cars/roadster.car "$out/test.car"
start tyres 60 --script tyres --no-abs --no-tc --cold-tyres --car "$out/test.car" --recordings "$out/recordings" --frames 1080
await tyres "^Reload"
sed -i 's/^start_core *=.*/start_core = 1000/' "$out/test.car"
await tyres.err "the old car stays"
finish tyres 16500 1
grep -q "tyre_heat" "$out/tyres.err" || fail "the broken file's message doesn't name the tyres"
jumps=$(sed -n 's/ at tick .*//p' "$out/tyres" | tr '\n' ' ')
[ "$jumps" = "Recovery Fault Recovery Reload Reset " ] || fail "the jumps were: $jumps"
replays tyres 6
file=$(sed -n 's/^recording: //p' "$out/tyres")
before="20 0" after=$(tyre "$file" 1)
holds "a > 19.9 && a < 20.5 && v < 1e-5" "a cold start"
for jump in $(sed -n 's/^\(Recovery\|Fault\|Reload\) at tick \([0-9]*\)$/\1:\2/p' "$out/tyres"); do
    tick=${jump#*:}
    # The game tells of a jump up to a frame later.
    before=$(tyre "$file" $((tick - 40))) after=$(tyre "$file" $((tick + 2)))
    echo "  ${jump%:*} at tick $tick: $before, then $after"
    if [ "${jump%:*}" = Reload ]; then
        holds "b > 30 && w > 1e-4 && a < 20.5 && v < 1e-5" "a reload"
    else
        holds "b > 30 && w > 1e-4 && a > b - 3 && a < b + 3 && v >= w && v < w + 1e-4" "a ${jump%:*}"
    fi
done

echo "== Sound, also with frames that are held up by 50 ms"
gaps() { sed -n 's/^sound: \([0-9]*\) underruns.*/\1/p' "$out/$1"; }
for rate in 60 30; do
    # Even frames leave no gap. A frame that is held up may leave one, and the queue then expects those that follow.
    # Other work on this machine can hold a frame up for longer, but hardly three times in a row.
    for stall in 0 50; do
        most=$((stall / 25))
        for attempt in 1 2 3; do
            start "sound$rate" 40 --script drive --frame-rate $rate --stall $stall --frames $((rate * 8))
            finish "sound$rate" 7000
            [ "$(gaps "sound$rate")" -gt "$most" ] || break
            echo "  attempt $attempt had $(gaps "sound$rate") gaps"
        done
        [ "$(gaps "sound$rate")" -le "$most" ] || fail "there were gaps in the sound at $rate Hz, held up by $stall ms"
    done
done
# With 105 older recordings, of which 99 and the new one stay, and a file that is none of ours.
mkdir "$out/many"
for i in $(seq 105); do echo old > "$out/many/2026-01-01-$(printf %06d "$i")Z-old.replay"; done
echo mine > "$out/many/best.replay"
start mute 30 --script drive --mute --recordings "$out/many" --frames 120
finish mute 1500
[ "$(find "$out/many" -name '*-old.replay' | sort | head -n 1)" = "$out/many/2026-01-01-000007Z-old.replay" ] &&
    [ "$(find "$out/many" -type f | wc -l)" = 101 ] || fail "the folder of recordings keeps the wrong ones"
grep -qx "sound: none" "$out/mute" || fail "--mute isn't silent"
SDL_AUDIO_DRIVER=none-such start deaf 30 --script drive --recordings /proc/none-such --frames 120
finish deaf 1500
[ "$(grep -c "this drive isn't recorded: " "$out/deaf.err")" = 1 ] || fail "a failed recording isn't told once"
grep -qx "sound: none" "$out/deaf" || fail "the game thinks that it has a sound device"

echo "== Files with mistakes, before a window opens"
refused() { # EXPECTED ARGS..
    local expected=$1 status=0
    shift
    timeout -k 5 30 bazel-bin/game/game "$@" > "$out/refused" 2>&1 || status=$?
    sed 's/^/  /' "$out/refused"
    [ "$status" = 1 ] && grep -q "$expected" "$out/refused" || fail "$* ended with $status and not with $expected"
}
printf '[chassis]\nsprung_mass 900\n' > "$out/broken"
refused "broken: line 2: " --car "$out/broken"
refused "broken: " --track "$out/broken"
refused "can't read the track file $out/missing: " --track "$out/missing"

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
grep -qx 'recording: none' "$out/closed" && [ ! -e "$XDG_DATA_HOME" ] || fail "a game without a drive left a recording"

echo "== A gamepad that is there from the start, and a mouse that moves in a pause"
cc -shared -fPIC -Wall -Werror -o "$out/hands.so" game/hands.c -lSDL3
# What `hands` adds to the command.
options=()
hands() { # NAME LEAST_STEPS LINE..
    local name=$1 least=$2
    shift 2
    printf '%s\n' "$@" > "$out/$name.hands"
    HANDS=$out/$name.hands SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1 LD_PRELOAD=$out/hands.so \
        start "$name" 40 --recordings "$out/recordings" "${options[@]}"
    finish "$name" "$least"
    replays "$name" 0
}
# Start, and then the right trigger.
hands pad 1500 "4000 button 6 1" "4100 button 6 0" "4500 axis 5 32767" "6500 quit 0 0"
hands mouse 2000 "3500 key 16 1" "3600 key 16 0" "4000 key 26 1" "4000 key 41 1" "4100 key 41 0" \
    "6000 key 41 1" "6100 key 41 0" "6300 mouse 900 0" "6500 key 41 1" "6600 key 41 0" "8000 quit 0 0"
# The straight goes along y from x = 0, and nothing steered. The pointer would have taken the car metres aside.
file=$(sed -n 's/^recording: //p' "$out/mouse")
across=$(bazel-bin/sim/replay/tool/tool state "$file" "$steps" --on "$track" | sed -n 's/^ *x: \([-0-9.e]*\),$/\1/p' | head -n 1)
echo "  the car is $across m aside"
awk "BEGIN { exit !(\"$across\" != \"\" && $across < 0.3 && $across > -0.3) }" || fail "a mouse that moved in a pause steered the car"

echo "== ABS and traction control by the D-pad and the keys, held for a while, from both off"
options=(--no-abs --no-tc)
hands switches 3000 "4000 button 6 1" "4100 button 6 0" "5000 button 13 1" "5600 button 13 0" "6000 key 31 1" \
    "6600 key 31 0" "7000 key 30 1" "7100 key 30 0" "7500 button 14 1" "7600 button 14 0" "8000 quit 0 0"
options=()
[ "$(switches switches ABS)" = "on off " ] || fail "ABS went $(switches switches ABS)"
[ "$(switches switches "Traction control")" = "on off " ] ||
    fail "traction control went $(switches switches "Traction control")"

echo "== Fullscreen, a window, fullscreen again, and out by F10, which does nothing while the car drives"
size() { swaymsg -t get_tree | jq -r '.. | objects | select(.app_id? == "trailbrake") | "\(.rect.width)x\(.rect.height)"'; }
is_size() { # WANTED WHEN
    for _ in $(seq 20); do
        [ "$(size)" != "$1" ] || return 0
        sleep 0.1
    done
    fail "$2, the game is $(size) and not $1"
}
printf '%s\n' "5000 key 68 1" "5100 key 68 0" "9000 key 68 1" "9100 key 68 0" "10000 key 41 1" "10100 key 41 0" \
    "11000 key 67 1" "11100 key 67 0" "12500 key 41 1" "12600 key 41 0" "13000 key 67 1" > "$out/full.hands"
shape=()
HANDS=$out/full.hands SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1 LD_PRELOAD=$out/hands.so start full 40 --recordings "$out/recordings"
is_size 1920x1080 "at the start"
sleep 5
is_size 1280x720 "after F11"
finish full 2000
shape=(--window)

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
    replays focus 0
    [ "$(ls "$XDG_DATA_HOME/trailbrake/recordings" | wc -l)" = 1 ] || fail "the driver's recording is in the wrong place"
else
    echo "  skipped, since wtype isn't installed"
fi

echo "== A lap of $track"
start lap 300 --script lap --track "$track" --recordings "$out/recordings" --frames 11800
finish lap 180000
grep -q "^sound: 0 underruns" "$out/lap" || fail "there were gaps in the sound on the track"
! grep -q " 0 pieces with" "$out/lap" || fail "the track has no picture"
grep -q "^Lap of .*, valid" "$out/lap" || fail "no valid lap"
replays lap 0

[ "$failed" = 0 ] && echo "check.sh: everything passes"
exit "$failed"
