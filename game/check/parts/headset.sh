# A headset, made up: its pictures, taking it off, losing it, and ending the game there
# Alone: it measures how evenly the car moves in the headset.

made=$out/made
mkdir -p "$made" "$out/ended"
printf '{"file_format_version": "1.0.0", "runtime": {"library_path": "%s"}}\n' "$PWD/target/check/headset.so" > "$out/headset.json"
export XR_RUNTIME_JSON=$out/headset.json MADE_SIZE=640x686
order() { touch "$made/$1"; }

# By the setting, as a player has it. The other run has the option.
player=$out/players/headset
mkdir -p "$player"
printf '%s\n' "[display]" "headset = on" "camera = cockpit" > "$player/settings.txt"
# A window has the focus only if there is a keyboard, and wtype makes one.
keyboard=
if command -v wtype > /dev/null; then
    wtype -s 20000 x &
    keyboard=$!
fi
MADE_FOLDER=$made start headset 30 --go --data "$player" --recordings "$out/recordings"
MADE_FOLDER=$out/ended XR_RUNTIME_JSON=$out/headset.json timeout -k 5 20 $CHECK_GAME --mute --vr --go --plane --window \
    --data "$out/players/ended" > "$out/ended.txt" 2>&1 &
ended=$!
await headset.err "the right eye sees"
sleep 0.5
# Nobody with a headset on looks at the window, so it may lose the focus, and even be out of sight.
swaymsg workspace 2 > /dev/null
sleep 1.5
order take
for _ in $(seq 50); do [ ! -e "$made/pane.pam" ] || break; sleep 0.1; done
touch "$out/ended/end"
if [ -e "$made/pane.pam" ]; then
    game/check/worn.py "$made" || fail "the headset shows something else"
else
    late "the headset got no pictures"
fi
# Off the head it pauses, and nothing else does.
sleep 0.5
order off
sleep 2.5
swaymsg workspace 1 > /dev/null
order gone
await headset.err "headset: lost"
sleep 0.5
# This closes each window that is still there.
! kill -0 "$ended" 2> /dev/null || late "the game goes on after its end in the headset"
window kill
finish headset 1800
[ -z "$keyboard" ] || kill "$keyboard" 2> /dev/null || true
[ "$steps" -le 4200 ] || late "the game went on without anybody who wears the headset"
replays headset 0
grep -q "^headset: [0-9]* pictures" "$out/headset" || fail "the report says nothing of the headset"
! grep "mistake" "$out/headset.err" "$out/ended.txt" || fail "the game uses the headset in a wrong way"
# The car moves on by as much as the time between two pictures.
uneven=$(sed -n 's/^car against time: .*99% \([0-9]*\) us.*/\1/p' "$out/headset")
[ "${uneven:-9999}" -le 60 ] || late "the car's motion is uneven in the headset, by $uneven us"
wait "$ended" || fail "the game didn't end from the headset"
grep -q "the player has ended the game there" "$out/ended.txt" || fail "the game didn't hear that it should end"
