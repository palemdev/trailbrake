#!/bin/bash
# The game's automated check, on an invisible desktop.
#
#   game/check.sh [SECONDS]
#
# It builds the proved game and looks at what its verdict assumes. A script then drives on the default track for 20 s, or
# as long as asked, while the window is resized, hidden, shown and made fullscreen. Short runs follow: many resets and
# pauses on the plane, every way in which a run goes on elsewhere or stops, ABS and traction control switched at every
# kind of moment, hot tyres that are kept or changed, laps with a ghost that are saved, a model that is damaged or missing,
# sound at 60 and 30 Hz with frames that are held up, no sound, files with mistakes, a quit by a signal, a window that is
# closed, and one that loses the focus. Hands press the keys and buttons of the pages: a fault as a pause opens, what is
# held while a page opens and closes, two drives in a second, and reloads around the start screen. Then comes a whole lap,
# which takes over three minutes.
# The recordings have to play back to the same bits. Before all that, the game draws fixed views, which have to look as
# before (tools/looks), and measures the graphics card. Any dropped tick, validation error, bad exit, or fault that nobody
# asked for fails.
set -euo pipefail
cd "$(dirname "$0")/.."

if [ "${1:-}" != --inside ]; then
    tools/rbuild build //game //backend:shaders //sim/replay/tool //simlab/race:races

    echo "== The verdict's assumptions"
    # A build without a verdict leaves an older file, but only if it fails.
    listed=$(sed -n 's/^axiom tb_backend::all::ffi::\([a-z_]*\),.*/\1/p' bazel-bin/game/game.verdict.axioms | sort)
    declared=$(grep -oP '\bfn \Ktb_[a-z_]+' backend/tb_backend/src/all/ffi.rs | sort)
    all=$(grep -c '^axiom ' bazel-bin/game/game.verdict.axioms || true)
    if [ "$listed" != "$declared" ] || [ "$all" != 22 ] || [ "$(wc -l <<< "$listed")" != 22 ]; then
        echo "FAILED check.sh: the verdict doesn't assume just the 22 functions of ffi.rs:"
        diff <(echo "$declared") <(sed -n 's/^axiom \([^,]*\),.*/\1/p' bazel-bin/game/game.verdict.axioms | sort) || true
        exit 1
    fi
    echo "  the 22 functions of tb_backend's ffi, and nothing else"
    exec env SDL_AUDIO_DRIVER=dummy tools/offscreen game/check.sh --inside "${1:-20}"
fi

seconds=$2
out=$(mktemp -d)
trap 'kill -KILL $(jobs -p) 2> /dev/null || true; rm -rf "$out"' EXIT
failed=0
# The scripts drive straight on, so most runs begin just before the longest straight and not in the bend before it.
track=$out/near.track
sed 's/^start = .*/start = -40/' content/tracks/falkenbruch.track > "$track"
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
    timeout -k 5 "$limit" bazel-bin/game/game --validation "${shape[@]}" --track "$track" "$@" > "$out/$name" 2> "$out/$name.err" &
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

# There is one recording for each number, which has this many jumps, and each drives the same again.
replays() { # NAME JUMPS..
    local name=$1 file files
    shift
    mapfile -t files < <(sed -n 's/^recording: //p' "$out/$name")
    [ ${#files[@]} = $# ] || fail "$name left ${#files[@]} recordings and not $#"
    for file in "${files[@]}"; do
        if [ ! -s "$file" ]; then
            fail "$name left no recording"
        elif ! bazel-bin/sim/replay/tool/tool play "$file" --on "$track" > "$out/replayed"; then
            sed 's/^/  /' "$out/replayed"
            fail "a recording of $name comes out differently"
        else
            sed 's/^/  /' "$out/replayed"
            grep -qx "the same states, with $((${1:-0} + 1)) epochs" "$out/replayed" ||
                fail "a recording of $name hasn't ${1:-0} jumps"
            ! grep -q "cut off" "$out/replayed" || fail "a recording of $name has no end"
        fi
        shift || true
    done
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
start aids 60 --script aids --car "$out/test.car" --recordings "$out/recordings" --frames 1465
await aids "^Reset"
sed -i 's/^sprung_mass *=.*/sprung_mass = 900/' "$out/test.car"
await aids "^Reload"
sed -i 's/^sprung_mass *=.*/sprung_mass = heavy/' "$out/test.car"
await aids.err "the old car stays"
# The last switches are after 23.8 s. The invisible screen isn't always as fast: 1465 frames took it 24.0 to 25.2 s, of
# which 0.8 are a pause.
finish aids 22900 1
jumps=$(sed -n 's/ at tick .*//p' "$out/aids" | tr '\n' ' ')
[ "$jumps" = "Reset Reload Fault " ] || fail "the jumps were: $jumps"
# Both start on, and what is switched twice in one frame says nothing.
[ "$(switches aids ABS)" = "off on off on off on off on off on " ] || fail "ABS went $(switches aids ABS)"
# After 25 s the script's first switch comes again, which a slow screen still gets to.
[[ "$(switches aids "Traction control")" =~ ^"off on off on off on off "("on ")?$ ]] ||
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
for jump in $(sed -n 's/^\(Recovery\|Fault\|Reload\|Reset\) at tick \([0-9]*\)$/\1:\2/p' "$out/tyres"); do
    tick=${jump#*:}
    # A reset starts the state's ticks again, so it is as far before the script's 17 s as the state then counts.
    if [ "${jump%:*}" = Reset ]; then
        late=$(bazel-bin/sim/replay/tool/tool state "$file" 17000 --on "$track" | sed -n 's/^ *tick: \([0-9]*\),$/\1/p' | head -n 1)
        tick=$((17000 - ${late:-0}))
    fi
    # The game tells of a jump up to a frame later.
    before=$(tyre "$file" $((tick - 40))) after=$(tyre "$file" $((tick + 2)))
    echo "  ${jump%:*} at tick $tick: $before, then $after"
    if [[ ${jump%:*} = Re[ls]* ]]; then
        holds "b > 30 && w > 1e-4 && a < 20.5 && v < 1e-5" "a ${jump%:*}"
    else
        holds "b > 30 && w > 1e-4 && a > b - 3 && a < b + 3 && v >= w && v < w + 1e-4" "a ${jump%:*}"
    fi
done

echo "== The ghost, over a pause, a lap off the track, a recovery, a reset and changes of the car"
game/ring.sh > "$out/ring.track"
sed 's/^sprung_mass *=.*/sprung_mass = 900/' content/cars/roadster.car > "$out/heavy.car"
start ghost 240 --script ghost --track "$out/ring.track" --compare "$out/heavy.car" --mute --data "$out/players/laps"
await_lap() { # COUNT
    for _ in $(seq 2000); do
        [ "$(grep -c "^Lap of" "$out/ghost")" -lt "$1" ] || return 0
        sleep 0.1
    done
    fail "there were no $1 laps"
}
await_lap 5
sleep 2
kill -TERM "$(pgrep -P "$running")"
finish ghost 60000
# Each lap goes against the best one before it with the same car, and the car that comes back finds its own again. A lap
# that is the best is the next one's ghost at once, and any other changes nothing.
awk '
    function wrong(what) { print "FAILED check.sh: " what; is_wrong = 1; exit 1 }
    BEGIN { car = 0 }
    is_due && !/^The ghost drives/ { wrong("no ghost came of the best lap, of " best[car] " s") }
    /^Lap of/ {
        time = $3
        is_due = !/not valid/ && (!(car in best) || time < best[car])
        if (is_due) best[car] = time
        events = events (/not valid/ ? "off " : "lap ")
    }
    /^Reload/ { car = 1 - car }
    /^(Recovery|Reset|Reload)/ { events = events tolower($1) " " }
    /^There is no ghost/ { events = events "none " }
    /^The ghost drives/ {
        if ($7 != best[car]) wrong("the ghost drives " $7 " s and not " best[car])
        if (!is_due) events = events "ghost "
        is_due = 0
    }
    END { if (!is_wrong) print events }
' "$out/ghost" > "$out/events" || failed=1
sed 's/^/  /' "$out/events"
expected="lap lap off recovery none ghost reset none ghost reload none lap reload none ghost lap "
[ "$(cat "$out/events")" = "$expected" ] || fail "that isn't: $expected"

valid=$(sed -n 's/^Lap of \([0-9.]*\) s, valid$/\1/p' "$out/ghost" | wc -l)
saved() { find "$out/players/laps/laps" -name "*.lap" | wc -l; }
[ "$(saved)" = "$valid" ] || fail "$valid laps counted, and $(saved) are saved"

echo "== The car's model: good, damaged, for other wheels, missing, and one that the graphics card doesn't take"
# Which bodies the car got with F5, in turn.
bodies() { sed -n "s/^The car's body is //p" "$out/$1" | tr '\n' ' '; }
# Until the car's file has been read again so many times.
reloaded() { # NAME TIMES
    for _ in $(seq 150); do
        [ "$(grep -c "^The car's body is " "$out/$1")" -lt "$2" ] || return 0
        sleep 0.1
    done
    fail "$1 didn't read the car $2 times"
}
mkdir -p "$out/no-content"
cp content/cars/roadster.car "$out/test.car"
cp content/cars/roadster.model "$out/test.model"
start models 60 --plane --script models --car "$out/test.car" --content "$out/no-content" --frames 1080
sleep 1
head -c 100000 content/cars/roadster.model > "$out/test.model"
reloaded models 1
cp content/cars/roadster.model "$out/test.model"
sed -i 's/^track *= 1.48.*/track = 1.40/' "$out/test.car"
reloaded models 2
cp content/cars/roadster.car "$out/test.car"
reloaded models 3
rm "$out/test.model"
reloaded models 4
cp content/cars/roadster.model "$out/test.model"
finish models 16500
[ "$(bodies models)" = "test.model made up test.model made up test.model " ] || fail "the bodies were: $(bodies models)"
for text in "test.model can't be used: .*cut off" "test.model doesn't fit .*front wheel's" "test.car has no model"; do
    [ "$(grep -c "$text" "$out/models.err")" = 1 ] || fail "the log doesn't say once: $text"
done
# As many as one car has, so none was left behind.
grep -qx "body: test.model, 21 meshes of cars" "$out/models" || fail "there is another body, or old meshes are left"

# The model from before doesn't stay either if the car has other wheels since.
start tuned 30 --plane --script models --car "$out/test.car" --content "$out/no-content" --frames 300
head -c 100000 content/cars/roadster.model > "$out/test.model"
sed -i 's/^track *= 1.48.*/track = 1.40/' "$out/test.car"
finish tuned 4000
[ "$(bodies tuned)" = "made up " ] || fail "a car with other wheels got the body: $(bodies tuned)"
cp content/cars/roadster.car "$out/test.car"
cp content/cars/roadster.model "$out/test.model"

# The old car stays, and none of the new one's meshes.
start upload 60 --plane --script models --car "$out/test.car" --fail-upload 7 --frames 420
finish upload 6000
[ "$(grep -c "the old car stays: .*graphics card" "$out/upload.err")" = 2 ] || fail "an upload that fails isn't told"
[ "$(grep -c "^Reload" "$out/upload")" = 0 ] || fail "the simulation took a car that the graphics card didn't"
grep -qx "body: test.model, 21 meshes of cars" "$out/upload" || fail "a failed upload left meshes behind"

# At the start, there is no model from before. One that is common to all cars is beside the content's.
echo nonsense > "$out/test.model"
start damaged 30 --plane --script drive --car "$out/test.car" --frames 60
finish damaged 500
grep -qx "body: made up, 10 meshes of cars" "$out/damaged" || fail "a damaged model doesn't give the made-up body"
# Far too large a file isn't read.
truncate -s 30000000 "$out/test.model"
start huge 30 --plane --script drive --car "$out/test.car" --frames 60
finish huge 500
grep -qx "body: made up, 10 meshes of cars" "$out/huge" || fail "a huge model doesn't give the made-up body"
grep -q "test.model can't be used: it has 30000000 bytes" "$out/huge.err" || fail "the log doesn't say that the model is too large"
rm "$out/test.model"
start common 30 --plane --script drive --car "$out/test.car" --frames 60
finish common 500
grep -qx "body: roadster.model, 21 meshes of cars" "$out/common" || fail "the car didn't get the common model"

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
cc -shared -fPIC -Wall -Werror -o "$out/hands.so" game/hands.c -lSDL3 -lm
# What `hands` adds to the command.
options=()
hands() { # NAME LEAST_STEPS LINE..
    local name=$1 least=$2
    shift 2
    printf '%s\n' "$@" > "$out/$name.hands"
    HANDS=$out/$name.hands SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1 LD_PRELOAD=$out/hands.so \
        start "$name" 40 --data "$out/players/$name" --recordings "$out/recordings" "${options[@]}"
    finish "$name" "$least"
    replays "$name" 0
}
# Start, and then the right trigger.
hands pad 1500 "4000 button 6 1" "4100 button 6 0" "4500 axis 5 32767" "6500 quit 0 0"
hands mouse 2000 "3500 key 16 1" "3600 key 16 0" "4000 key 26 1" "4000 key 19 1" "4100 key 19 0" \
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

echo "== Pages: what is held while one opens and closes"
# Of the car after a tick of a recording: a field, or a coordinate of its place or its velocity.
state() { # FILE TICK FIELD [WHICH]
    bazel-bin/sim/replay/tool/tool state "$1" "$2" --on "$track" | sed -n "s/^ *$3: \([-0-9.e]*\),\$/\1/p" | sed -n "${4:-1}p"
}
expect() { # CONDITION WHAT
    awk "BEGIN { exit !($1) }" || fail "$2: $1"
}
# The arrow up moves the focus from "Drive", so it doesn't drive until it is pressed anew. It is then held over a pause,
# where it moves nothing, so Enter goes on. A shift, a reset, a switch and a camera there do nothing, also not later.
options=(--manual)
hands arrow 2400 "3500 key 82 1" "4000 key 19 1" "4100 key 19 0" "5000 key 41 1" "5100 key 41 0" "5150 key 82 0" \
    "5200 key 41 1" "5300 key 41 0" "5400 key 82 1" "6000 key 19 1" "6100 key 19 0" "6200 key 8 1" "6250 key 8 0" \
    "6300 key 21 1" "6350 key 21 0" "6400 key 30 1" "6450 key 30 0" "6500 key 6 1" "6550 key 6 0" "6900 key 40 1" \
    "7000 key 40 0" "8000 quit 0 0"
options=()
file=$(sed -n 's/^recording: //p' "$out/arrow")
# The car starts at y = -40.
expect "$(state "$file" 900 y) < -39.9" "an arrow that the menu used drove the car"
expect "$(state "$file" $((steps - 10)) y 2) > $(state "$file" 1600 y 2) + 2" "an arrow held over a pause didn't drive on"
[ "$(state "$file" $((steps - 10)) seen_up)" = 0 ] || fail "a shift in a pause counted later"
[ -z "$(switches arrow ABS)" ] || fail "a key on a page switched ABS"
# The trigger drives on as it stands. The stick is down when the pause opens, so it moves nothing, and A goes on.
hands trigger 1700 "3600 axis 5 32767" "4000 button 6 1" "4100 button 6 0" "4500 axis 1 32767" "5000 button 6 1" \
    "5100 button 6 0" "6000 button 0 1" "6100 button 0 0" "7000 quit 0 0"
file=$(sed -n 's/^recording: //p' "$out/trigger")
expect "$(state "$file" 900 y) > -39" "a trigger that was pulled on a page didn't drive"

echo "== Pages: a fault as a pause opens, the third of which stops the drive, and a start from there"
printf '%s\n' "4000 key 19 1" "4050 key 19 0" "4500 key 41 1" "4550 key 41 0" "5000 key 19 1" "5050 key 19 0" \
    "5500 key 41 1" "5550 key 41 0" "6000 key 19 1" "6050 key 19 0" "6500 key 41 1" "6550 key 41 0" "6600 key 19 1" \
    "6650 key 19 0" "7300 key 40 1" "7350 key 40 0" "9000 quit 0 0" > "$out/stopped.hands"
handed() { # NAME ARGS..
    local name=$1
    shift
    # Hands go through the list from the top.
    sort -n -s -o "$out/$name.hands" "$out/$name.hands"
    HANDS=$out/$name.hands SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1 LD_PRELOAD=$out/hands.so \
        start "$name" 40 --data "$out/players/$name" "$@"
}
handed stopped --recordings "$out/recordings" --fault-at-pause
finish stopped 2700 3
jumps=$(sed -n 's/ at tick .*//p' "$out/stopped" | tr '\n' ' ')
[ "$jumps" = "Fault Fault Fault Reset " ] || fail "the jumps were: $jumps"
replays stopped 7

echo "== Pages: two drives within a second, and one whose file can't be written before one whose can"
# From the pause, two up is "Start screen".
again=("4400 key 41 1" "4420 key 41 0" "4450 key 82 1" "4470 key 82 0" "4500 key 82 1" "4520 key 82 0" "4550 key 40 1"
    "4570 key 40 0" "4650 key 19 1" "4670 key 19 0")
hands_twice=("4000 key 19 1" "4050 key 19 0" "${again[@]}")
printf '%s\n' "${hands_twice[@]}" "4900 quit 0 0" > "$out/twice.hands"
handed twice --recordings "$out/recordings"
finish twice 450
grep -qx "Start at tick 0" "$out/twice" || fail "there was no second drive"
replays twice 0 0
echo "in the way" > "$out/blocked"
printf '%s\n' "${hands_twice[@]}" "8000 quit 0 0" > "$out/late.hands"
handed late --recordings "$out/blocked"
await late "^Start at tick 0"
rm "$out/blocked"
finish late 3000
[ "$(grep -c "this drive isn't recorded: " "$out/late.err")" = 1 ] || fail "a failed recording isn't told once"
replays late 0

echo "== Pages: the car's file read on the start screen, and as a drive ends"
cp content/cars/roadster.car "$out/test.car"
printf '%s\n' "3950 key 62 1" "3960 key 62 0" "4000 key 19 1" "4050 key 19 0" "4380 key 62 1" "4390 key 62 0" \
    "${again[@]}" "6500 quit 0 0" > "$out/reload.hands"
handed reload --car "$out/test.car" --recordings "$out/recordings"
finish reload 1900
[ "$(grep -c "^Reload at tick" "$out/reload")" = 2 ] || fail "the car wasn't read twice"
[ "$(grep -c "^Start at tick 0" "$out/reload")" = 1 ] || fail "there was no second drive"
# The second car arrives in whichever drive is on by then.
sed -n 's/^recording: //p' "$out/reload" > "$out/files"
[ "$(wc -l < "$out/files")" = 2 ] || fail "two drives left $(wc -l < "$out/files") recordings"
while read -r file; do
    bazel-bin/sim/replay/tool/tool play "$file" --on "$track" | grep "^the same states" || fail "$file comes out differently"
done < "$out/files"

echo "== Pages: another drive, which leaves the session's alone"
# Three down is "Another drive". The first Enter opens it, and Escape closes it.
printf '%s\n' "3800 key 81 1" "3850 key 81 0" "3900 key 81 1" "3950 key 81 0" "4000 key 81 1" "4050 key 81 0" \
    "4100 key 40 1" "4150 key 40 0" "5000 key 6 1" "5050 key 6 0" \
    "6500 key 41 1" "6550 key 41 0" "7000 key 19 1" "7050 key 19 0" "8500 quit 0 0" > "$out/sample.hands"
handed sample --sample-page --recordings "$out/recordings"
finish sample 1300
[ "$steps" -le 2000 ] || fail "the session's car drove while a page showed another drive"
replays sample 0

echo "== Pages: a race, left in the middle, and then a drive"
# Down, Enter and Enter begin the race through its page. After some seconds come Escape, two up to "Start screen", Enter,
# "Leave", and "Drive", which has the focus. The line is for the real track only, whose start is in a bend.
printf '%s\n' "3800 key 81 1" "3840 key 81 0" "4000 key 40 1" "4040 key 40 0" "4300 key 40 1" "4340 key 40 0" \
    "10500 key 41 1" "10540 key 41 0" "10800 key 82 1" "10840 key 82 0" \
    "11000 key 82 1" "11040 key 82 0" "11200 key 40 1" "11240 key 40 0" "11500 key 81 1" "11540 key 81 0" \
    "11700 key 40 1" "11740 key 40 0" "12400 key 40 1" "12440 key 40 0" \
    "14000 quit 0 0" > "$out/race.hands"
handed race --track content/tracks/falkenbruch.track --race 3
finish race 5000
grep -q "^Race: Racing" "$out/race" || fail "the race didn't start"
[ ! -e "$out/players/race/laps" ] || fail "a race left laps"
bazel-bin/simlab/race/races play "$out/players/race/recordings/"*.race || fail "the race comes out differently"

echo "== Settings, by the gamepad, the keys and the mouse, that outlast the game"
# Each of these is a time, a key or button, and its number: it is pressed for 40 ms.
taps() {
    local tap at what number
    for tap in "$@"; do
        IFS=: read -r at what number <<< "$tap"
        printf '%s\n' "$at $what $number 1" "$((at + 40)) $what $number 0"
    done
}
player=$out/players/settings
is_set() { # LINE WHEN
    grep -qx "$1" "$player/settings.txt" || fail "$2, \"$1\" isn't in the settings"
}
# Down past "Race", "Multiplayer", "Laps" and "Car setup" to "Settings", ABS off, two tabs on, the volume two steps down,
# back, and out at once.
{ taps 3300:button:12 3350:button:12 3400:button:12 3450:button:12 3500:button:12 3600:button:0 3800:button:0 \
      4000:button:10 4100:button:10 4300:button:13 4400:button:13 4600:button:1
  echo "4700 quit 0 0"; } > "$out/by-pad.hands"
handed by-pad --data "$player"
finish by-pad 0
is_set "abs = off" "by the gamepad"
is_set "volume = 90" "by the gamepad"
# With the keys: cold tyres, the quality, the scale and the unit of speed, and the fourth control, the throttle, on the
# space bar. Then it drives by that, and 1 switches ABS on, since it was off.
{ taps 3300:key:81 3350:key:81 3400:key:81 3450:key:81 3500:key:81 3600:key:40 3650:key:81 3700:key:81 3750:key:81 \
      3800:key:79 3850:key:78 \
      3900:key:81 3950:key:79 4000:key:81 4050:key:79 4100:key:81 4150:key:79 4200:key:78 4250:key:78 4300:key:81 4350:key:81 \
      4400:key:81 4450:key:81 4600:key:40 4800:key:44 5000:key:19 6500:key:30
  printf '%s\n' "5200 key 44 1" "7000 quit 0 0"; } > "$out/by-keys.hands"
handed by-keys --data "$player" --recordings "$out/recordings"
finish by-keys 1700
replays by-keys 0
expect "$(state "$(sed -n 's/^recording: //p' "$out/by-keys")" 1500 y) > -39" "the new key for the throttle doesn't drive"
[ "$(switches by-keys ABS)" = "on " ] || fail "ABS went $(switches by-keys ABS)"
grep -qx "quality: low, at a scale of 50%" "$out/by-keys" || fail "the picture hasn't the quality of the settings"
after=$(tyre "$(sed -n 's/^recording: //p' "$out/by-keys")" 1)
holds "a > 19.9 && a < 20.5" "a first drive after cold tyres were set"
for line in "new_tyres = cold" "quality = low" "scale = 50" "speed_unit = mph" "throttle = 44, 82" "abs = on" "volume = 90"; do
    is_set "$line" "by the keys"
done
# The mouse: "Settings", the switch of traction control, the tab of the sound, and the middle of the bar for the engine.
# A picture of each page by --picture shows where these are.
mouse=()
for spot in 3500:125:317 4000:665:195 4500:460:115 5000:542:195; do
    IFS=: read -r at x y <<< "$spot"
    mouse+=("$at point $x $y" "$((at + 20)) point $((x + 10)) $y" "$((at + 40)) click 1 1" "$((at + 60)) click 1 0")
done
printf '%s\n' "${mouse[@]}" "5500 quit 0 0" > "$out/by-mouse.hands"
handed by-mouse --data "$player"
finish by-mouse 0
is_set "traction_control = off" "by the mouse"
engine=$(sed -n 's/^engine = //p' "$player/settings.txt")
[ "${engine:-0}" -ge 40 ] && [ "${engine:-0}" -le 60 ] || fail "the engine is at $engine% after a click in the middle"
# There is a pointer once the mouse moves, and none for who doesn't use it.
grep -q "the pointer is shown" "$out/by-mouse.err" || fail "the pointer can't be seen on a page"
! grep -q "the pointer is shown" "$out/by-keys.err" || fail "there is a pointer without a mouse"

echo "== Settings: the mouse speed, by the same push on two speeds"
aside=()
for speed in 50 200; do
    mkdir -p "$out/players/speed$speed"
    printf '[controls]\nmouse_speed = %s\n' "$speed" > "$out/players/speed$speed/settings.txt"
    { taps 3500:key:19 4000:key:16; echo "4100 key 26 1"; echo "5000 mouse 60 0"; echo "7000 quit 0 0"; } > "$out/speed$speed.hands"
    handed "speed$speed" --recordings "$out/recordings"
    finish "speed$speed" 2500
    aside+=("$(state "$(sed -n 's/^recording: //p' "$out/speed$speed")" 3000 x)")
done
expect "${aside[0]} > 0.02 && ${aside[1]} > 2 * ${aside[0]}" "the mouse speed changes nothing"

echo "== A minimised window pauses"
{ taps 3500:key:19; printf '%s\n' "4500 small 1 0" "5000 small 0 0" "7500 quit 0 0"; } > "$out/small.hands"
handed small --recordings "$out/recordings"
finish small 700
[ "$steps" -le 1300 ] || fail "the game went on while it was minimised"
replays small 0

echo "== Settings: a gamepad that goes on each page, also while one waits for a new button"
for tab in 0 1 2 3; do
    {
        taps 3400:button:12 3450:button:12 3500:button:12 3600:button:0
        for i in $(seq "$tab"); do taps $((3700 + 60 * i)):button:10; done
        [ "$tab" != 3 ] || taps 4000:button:12 4050:button:12 4100:button:14 4150:button:14 4200:button:0
        # The key can't become a button, and moves nothing. Escape twice, and "Quit?" stays unanswered.
        echo "4400 unplug 0 0"
        taps 4600:key:44 4800:key:41 5000:key:19
        echo "6000 quit 0 0"
    } > "$out/unplugged$tab.hands"
    handed "unplugged$tab" --recordings "$out/recordings"
    finish "unplugged$tab" 800
    replays "unplugged$tab" 0
    [ ! -e "$out/players/unplugged$tab/settings.txt" ] || fail "a gamepad that went changed a setting"
done

echo "== Settings: a damaged file, and a folder that can't be written"
printf '[controls]\nrumble = loud\nwheel = 900\n[driving]\nabs = off\n' > "$player/settings.txt"
cp "$player/settings.txt" "$out/damaged-before"
echo "4000 quit 0 0" > "$out/damaged.hands"
handed damaged --data "$player"
finish damaged 0
grep -q "settings.txt, line 2: .rumble. needs a number" "$out/damaged.err" || fail "a wrong line isn't told"
cmp -s "$player/settings.txt" "$out/damaged-before" || fail "a damaged file changed without need"
{ taps 3500:key:19 4000:key:30; echo "6000 quit 0 0"; } > "$out/mended.hands"
handed mended --data "$player" --recordings "$out/recordings"
finish mended 2000
cmp -s "$player/settings.txt.damaged" "$out/damaged-before" || fail "the damaged file is gone"
for line in "abs = on" "rumble = 100" "wheel = 900"; do is_set "$line" "after a damaged file"; done
{ taps 3500:key:19 4000:key:30 6000:key:30; echo "8000 quit 0 0"; } > "$out/nowhere.hands"
handed nowhere --data /proc/none-such --recordings "$out/recordings"
finish nowhere 4000
[ "$(grep -c "settings can't be saved" "$out/nowhere.err")" = 1 ] || fail "settings that can't be saved aren't told once"
[ "$(switches nowhere ABS)" = "off on " ] || fail "without a folder, ABS went $(switches nowhere ABS)"

echo "== The car's setup: changed on the start screen and in a pause, kept over a reload, and on again in the next game"
player=$out/players/setups
# The front bar of each car that a recording has, in N/m.
bars() { # NAME
    grep -a "^anti_roll" "$(sed -n 's/^recording: //p' "$out/$1")" | sed -n 's/.*= *//p' | awk 'NR % 2' | tr '\n' ' '
}
cp content/cars/roadster.car "$out/test.car"
# Down to "Car setup", down to the front bar, two steps up, back, and drive. Then the same in a pause with one step, and
# on. F5 reads the car's file. The first of these new cars comes before the drive has a step.
taps 3300:key:81 3350:key:81 3400:key:81 3450:key:81 3500:key:40 3600:key:81 3650:key:81 3750:key:79 3850:key:79 3950:key:41 4100:key:19 5500:key:41 \
    5600:key:81 5645:key:81 5690:key:81 5735:key:81 5780:key:81 5830:key:40 5900:key:81 5950:key:81 6050:key:79 6200:key:41 6350:key:41 \
    7500:key:62 > "$out/setup.hands"
echo "9000 quit 0 0" >> "$out/setup.hands"
handed setup --data "$player" --car "$out/test.car" --recordings "$out/recordings"
finish setup 3500
[ "$(grep -c "^Reload at tick" "$out/setup")" = 3 ] || fail "two setups and a reload aren't three new cars"
replays setup 3
[ "$(bars setup)" = "12000 14000 15000 15000 " ] || fail "the front bars were $(bars setup)"
own=$(find "$player/setups" -mindepth 2 -type f)
grep -qx "front_axle.anti_roll = 15000" "$own" || fail "the setup isn't in one file: $own"
{ taps 3500:key:19; echo "5500 quit 0 0"; } > "$out/dressed.hands"
handed dressed --data "$player" --car "$out/test.car" --recordings "$out/recordings"
finish dressed 1500
replays dressed 0
[ "$(bars dressed)" = "15000 " ] || fail "in the next game, the front bars were $(bars dressed)"

echo "== Laps: the next game has the ghost, shows a lap again, and deletes one"
# From rest, so that the ghost gets away.
start again 30 --script lap --mute --data "$out/players/laps" --track "$out/ring.track" --frames 480
finish again 7000
# The script's first car is this one, and "best" is what the ghost drives in its last lap there.
best=$(find "$out/players/laps/laps/ring/roadster" -name "*.lap" -printf '%f\n' | sort | head -n 1 | sed 's/^0*\([0-9]*\)-.*/\1/')
drives=$(sed -n 's/^The ghost drives a lap of \([0-9.]*\) s$/\1/p' "$out/again" | tr -d . | tr '\n' ' ')
[ "$drives" = "$best " ] || fail "the next game's ghost drives $drives and not $best"
# "Laps", the best one, and "Watch". There it is stopped, goes on at a quarter, leaps on by the slider, has another
# camera, and stops once more. Then back to the lap, and "Delete" with a yes.
# Another lap may have taken just as long.
as_good() { find "$out/players/laps/laps/ring/roadster" -name "*$best-*" | wc -l; }
before=$(saved) equals=$(as_good)
taps 3300:key:81 3350:key:81 3400:key:81 3450:key:40 3800:key:40 4100:key:40 5000:key:40 5200:key:79 5300:key:40 5400:key:80 5500:key:40 6000:key:81 \
    6100:key:79 6200:key:79 6300:key:79 6500:key:6 7000:key:19 7500:key:41 7800:key:81 7850:key:81 7950:key:40 8700:key:81 \
    8800:key:40 > "$out/watch.hands"
echo "9500 quit 0 0" >> "$out/watch.hands"
handed watch --data "$out/players/laps" --track "$out/ring.track"
finish watch 0
[ "$(saved)" = $((before - 1)) ] || fail "$before laps became $(saved) by deleting one"
[ "$(as_good)" = $((equals - 1)) ] || fail "another lap than the best was deleted"
grep -q "^body: .*, 21 meshes of cars" "$out/watch" || fail "the watched lap's car left meshes behind"
# "Laps", the best one, and "Watch", but the graphics card has no room for its car. The page says so, and closes.
{ taps 3300:key:81 3350:key:81 3400:key:81 3450:key:40 3800:key:40 4100:key:40 6000:key:41; echo "7000 quit 0 0"; } > "$out/full-card.hands"
handed full-card --data "$out/players/laps" --track "$out/ring.track" --fail-upload 7
finish full-card 0
[ "$(grep -c "graphics card doesn't take the picture of the car to show" "$out/full-card.err")" = 1 ] ||
    fail "a watched car that the graphics card refuses isn't told once"
grep -q "^body: .*, 21 meshes of cars" "$out/full-card" || fail "a refused car left meshes behind"

echo "== Fullscreen, a window, fullscreen again, and out by F10, which does nothing while the car drives"
size() { swaymsg -t get_tree | jq -r '.. | objects | select(.app_id? == "trailbrake") | "\(.rect.width)x\(.rect.height)"'; }
is_size() { # WANTED WHEN
    for _ in $(seq 20); do
        [ "$(size)" != "$1" ] || return 0
        sleep 0.1
    done
    fail "$2, the game is $(size) and not $1"
}
printf '%s\n' "5000 key 68 1" "5100 key 68 0" "9000 key 68 1" "9100 key 68 0" "10000 key 19 1" "10100 key 19 0" \
    "11000 key 67 1" "11100 key 67 0" "12500 key 41 1" "12600 key 41 0" "13000 key 67 1" > "$out/full.hands"
shape=()
HANDS=$out/full.hands SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1 LD_PRELOAD=$out/hands.so \
    start full 40 --data "$out/players/full" --recordings "$out/recordings"
is_size 1920x1080 "at the start"
sleep 5
is_size 1280x720 "after F11"
finish full 2000
shape=(--window)

echo "== A made-up steering wheel: its setup, rides with it, and what can go wrong"
game/ride.py "$PWD/bazel-bin/game/game" bazel-bin/backend/shaders "$out/hands.so" "$out/ride" > "$out/ride.txt" 2>&1 ||
    { cat "$out/ride.txt"; fail "the steering wheel"; }

echo "== On a server: the pages, a race, and who can't play"
tools/rbuild build //server //server/crowd
game/online.py "$PWD/bazel-bin/game/game" bazel-bin/backend/shaders "$out/hands.so" "$PWD/bazel-bin/server/server" \
    "$PWD/bazel-bin/server/crowd/crowd" "$out/online" > "$out/online.txt" 2>&1 ||
    { cat "$out/online.txt"; fail "playing on a server"; }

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

track=content/tracks/falkenbruch.track
echo "== A lap of $track"
start lap 300 --script lap --recordings "$out/recordings" --frames 11800
finish lap 180000
grep -q "^sound: 0 underruns" "$out/lap" || fail "there were gaps in the sound on the track"
! grep -q " 0 pieces with" "$out/lap" || fail "the track has no picture"
grep -q "^Lap of .*, valid" "$out/lap" || fail "no valid lap"
replays lap 0

[ "$failed" = 0 ] && echo "check.sh: everything passes"
exit "$failed"
