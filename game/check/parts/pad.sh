# A gamepad that is there from the start, and a mouse that moves in a pause

# Start, and then the right trigger.
hands pad 1500 "4000 button 6 1" "4100 button 6 0" "4500 axis 5 32767" "6500 quit 0 0"
hands mouse 2000 "3500 key 16 1" "3600 key 16 0" "4000 key 26 1" "4000 key 19 1" "4100 key 19 0" \
    "6000 key 41 1" "6100 key 41 0" "6300 mouse 900 0" "6500 key 41 1" "6600 key 41 0" "8000 quit 0 0"
# The straight goes along y from x = 0, and nothing steered. The pointer would have taken the car metres aside.
file=$(recording_of mouse)
across=$(bazel-bin/sim/replay/tool/tool state "$file" "$steps" --on "$track" | sed -n 's/^ *x: \([-0-9.e]*\),$/\1/p' | head -n 1)
echo "  the car is $across m aside"
awk "BEGIN { exit !(\"$across\" != \"\" && $across < 0.3 && $across > -0.3) }" || late "a mouse that moved in a pause steered the car"

echo "== ABS and traction control by the D-pad and the keys, held for a while, from both off"
# The right trigger is a quarter down all the while, which is within the dead zone that the player has set.
mkdir -p "$out/players/switches"
printf '[gamepad]\ntrigger_dead_zone = 30\n' > "$out/players/switches/settings.txt"
options=(--no-abs --no-tc)
hands switches 3000 "4000 button 6 1" "4100 button 6 0" "4500 axis 5 -16384" "5000 button 13 1" "5600 button 13 0" "6000 key 31 1" \
    "6600 key 31 0" "7000 key 30 1" "7100 key 30 0" "7500 button 14 1" "7600 button 14 0" "8000 quit 0 0"
options=()
[ "$(switches switches ABS)" = "on off " ] || late "ABS went $(switches switches ABS)"
[ "$(switches switches "Traction control")" = "on off " ] ||
    late "traction control went $(switches switches "Traction control")"
read -r from to <<< "$(echo $(state "$(recording_of switches)" 100 y) $(state "$(recording_of switches)" 2900 y))"
expect "$to - $from < 0.05 && $from - $to < 0.05" "the car drives by a trigger within its dead zone, from $from to $to"
