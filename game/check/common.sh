# What the parts of game/check.sh share. game/check/part.sh reads this before a part.
#
# CHECK_GAME is the game, and CHECK_HANDS the library made from game/hands.c.

# The scripts drive straight on, so most runs begin just before the longest straight and not in the bend before it.
track=$out/near.track
sed 's/^start = .*/start = -40/' content/tracks/falkenbruch.track > "$track"
# The driver's own recordings stay out of this.
export XDG_DATA_HOME=$out/data

# What is wrong however busy the computer is.
fail() {
    echo "FAILED $part: $*"
    is_failed=1
}

# What a busy computer can cause as well, since it comes from when something happened. On a quiet one, it is as bad.
late() {
    echo "LATE $part: $*"
    is_late=1
}

window() {
    swaymsg "[app_id=\"trailbrake\"] $*" > /dev/null || late "swaymsg $*"
}

# How `start` opens the game, on `$track` unless that is empty. Most runs need a window, to resize it.
shape=(--window)

# A hung game ignores SIGTERM, so SIGKILL follows.
start() { # NAME SECONDS ARGS..
    local name=$1 limit=$2
    shift 2
    timeout -k 5 "$limit" $CHECK_GAME --validation "${shape[@]}" ${track:+--track "$track"} "$@" > "$out/$name" 2> "$out/$name.err" &
    running=$!
    for _ in $(seq 100); do
        swaymsg -t get_tree | grep -q '"app_id": "trailbrake"' && return
        kill -0 "$running" 2> /dev/null || break
        sleep 0.1
    done
    late "$name opened no window within 10 s"
}

# Until a line is in what the running game says, so many times.
await() { # FILE TEXT [TIMES]
    for _ in $(seq 150); do
        [ "$(grep -c "$2" "$out/$1")" -lt "${3:-1}" ] || return 0
        sleep 0.1
    done
    late "$1 didn't say \"$2\" ${3:-1} times"
}

# The number that a game says of its ticks.
said() { # NAME steps|dropped|faults
    sed -n "s/^ticks: \(.* \)\{0,1\}\([0-9]*\) $2,.*/\2/p" "$out/$1"
}

finish() { # NAME LEAST_STEPS [FAULTS]
    local name=$1 status=0
    wait "$running" || status=$?
    sed 's/^/  /' "$out/$name" "$out/$name.err"
    case $status in
        0) ;;
        # Nothing that follows would mean anything.
        124 | 137) late "$name didn't end in time"; exit 1 ;;
        *) fail "$name ended with $status" ;;
    esac
    # The program can't count those of its shutdown.
    ! grep -q "vulkan error" "$out/$name.err" || fail "$name had validation errors on standard error"
    steps=$(said "$name" steps)
    # A game that didn't come to its end, which is told above, says nothing of all this.
    if [ -n "$steps" ] || [ "$status" = 0 ]; then
        grep -qx "validation errors: 0" "$out/$name" || fail "$name had validation errors"
        [ "$(said "$name" faults)" = "${3:-0}" ] || late "$name had $(said "$name" faults) faults and not ${3:-0}"
        [ "$(said "$name" dropped)" = 0 ] || late "$name dropped $(said "$name" dropped) ticks"
    fi
    steps=${steps:-0}
    [ "$steps" -ge "$2" ] || late "$name made $steps steps, not at least $2"
}

# There is one recording for each number, which has this many jumps, and each drives the same again.
replays() { # NAME JUMPS..
    local name=$1 file files
    shift
    mapfile -t files < <(sed -n 's/^recording: //p' "$out/$name")
    [ ${#files[@]} = $# ] || late "$name left ${#files[@]} recordings and not $#"
    for file in "${files[@]}"; do
        if [ ! -s "$file" ]; then
            late "$name left no recording"
        elif ! bazel-bin/sim/replay/tool/tool play "$file" --on "$track" > "$out/replayed"; then
            sed 's/^/  /' "$out/replayed"
            fail "a recording of $name comes out differently"
        else
            sed 's/^/  /' "$out/replayed"
            grep -qx "the same states, with $((${1:-0} + 1)) epochs" "$out/replayed" ||
                late "a recording of $name hasn't ${1:-0} jumps"
            ! grep -q "cut off" "$out/replayed" || fail "a recording of $name has no end"
        fi
        shift || true
    done
}

recording_of() { # NAME
    sed -n 's/^recording: //p' "$out/$1" | head -n 1
}

# What the game said of an aid. Two that switch in one frame share a line.
switches() { # NAME AID
    sed 's/\. /\n/g' "$out/$1" | sed -n "s/^$2 is //p" | tr '\n' ' '
}

# What put the car elsewhere, in turn.
jumps() { # NAME
    sed -n 's/ at tick .*//p' "$out/$1" | tr '\n' ' '
}

# Of the car after a tick of a recording: a field, or a coordinate of its place or its velocity.
state() { # FILE TICK FIELD [WHICH]
    bazel-bin/sim/replay/tool/tool state "$1" "$2" --on "$track" | sed -n "s/^ *$3: \([-0-9.e]*\),\$/\1/p" | sed -n "${4:-1}p"
}
expect() { # CONDITION WHAT
    awk "BEGIN { exit !($1) }" || late "$2: $1"
}

# The surface's temperature and the wear of the rear left tyre after this many ticks of a recording.
tyre() { # FILE TICK
    bazel-bin/sim/replay/tool/tool state "$1" "$2" --on "$track" | tr -d ' \n' |
        sed -n 's/.*treads:\[Tread{[^}]*},Tread{[^}]*},Tread{surface:\([0-9.e-]*\),core:[0-9.e-]*,wear:\([0-9.e-]*\).*/\1 \2/p'
}
holds() { # CONDITION WHAT, with b and w of before the jump, and a and v of after it
    awk "BEGIN { b = \"$before\" + 0; w = \"${before#* }\" + 0; a = \"$after\" + 0; v = \"${after#* }\" + 0; exit !($1) }" ||
        late "$2: the tyre went from $before to $after"
}

# Hands press keys and buttons at the times of the list `$out/NAME.hands`, and go through it from the top.
# The game has LIMIT seconds, or 40.
handed() { # NAME ARGS..
    local name=$1
    shift
    sort -n -s -o "$out/$name.hands" "$out/$name.hands"
    HANDS=$out/$name.hands SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS=1 LD_PRELOAD=$CHECK_HANDS \
        start "$name" "${LIMIT:-40}" --data "$out/players/$name" "$@"
}
# What `hands` adds to the command.
options=()
hands() { # NAME LEAST_STEPS LINE..
    local name=$1 least=$2
    shift 2
    printf '%s\n' "$@" > "$out/$name.hands"
    handed "$name" --recordings "$out/recordings" "${options[@]}"
    finish "$name" "$least"
    replays "$name" 0
}
# Lines for such a list. Each word is a time, a key or button, and its number: it is pressed for 40 ms.
taps() {
    local tap at what number
    for tap in "$@"; do
        IFS=: read -r at what number <<< "$tap"
        printf '%s\n' "$at $what $number 1" "$((at + 40)) $what $number 0"
    done
}

# The rows of the start screen, counted from "Drive", which has the focus at first. Its ends are joined, so those below 0 are
# reached upwards, whatever comes between. A new row needs a change only here.
declare -A row_at=([drive]=0 [race]=1 [multiplayer]=2 [car]=3 [livery]=4 [track]=5 [hour]=6 [weather]=7 [quit]=-1 [settings]=-2 [setup]=-3
    [laps]=-4 [sample]=-5)
# Words for `taps`, which move the focus there from one row to another, one press each 50 ms or so many.
rows() { # FROM TO AT [EVERY] [DOWN UP], as key:81 key:82
    local by=$((row_at[$2] - row_at[$1])) at=$3 press=${5:-key:81}
    [ "$by" -ge 0 ] || { by=$((-by)); press=${6:-key:82}; }
    while [ "$by" -gt 0 ]; do
        echo "$at:$press"
        at=$((at + ${4:-50})) by=$((by - 1))
    done
}

# For a list: a pause, back to the start screen, which is two up there, and another drive.
again=("4400 key 41 1" "4420 key 41 0" "4450 key 82 1" "4470 key 82 0" "4500 key 82 1" "4520 key 82 0" "4550 key 40 1"
    "4570 key 40 0" "4650 key 19 1" "4670 key 19 0")

# Whether the settings in the player's folder `$player` have this line.
is_set() { # LINE WHEN
    grep -qx "$1" "$player/settings.txt" || late "$2, \"$1\" isn't in the settings"
}

# What the game says of a plan of the player's AI agent, in the folder `$box`.
state_of() { sed -n 's/^state = //p' "$box/$1.result" 2> /dev/null; }
# A row of a table in it, such as "starts 1", from this number on.
row_of() { # NAME TABLE NUMBER
    sed -n "/^\[$2\]/,/^\[/s/^\($3, .*\)/\1/p" "$box/$1.result" 2> /dev/null
}
becomes() { # NAME STATE
    for _ in $(seq 150); do
        [ "$(state_of "$1")" != "$2" ] || return 0
        sleep 0.1
    done
    late "the plan $1 is \"$(state_of "$1")\" and not \"$2\""
}
