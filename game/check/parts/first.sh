# The first drive: offered to somebody new and to nobody else, each part skipped to the end, and every start of it driven

bazel-bin/game/firstdrive/lab/lab > "$out/starts" || { grep FAILED "$out/starts"; fail "the first drive has a start that can't be made"; }
# It isn't offered to whoever names a track.
track=
player=$out/players/first
# Enter for "Let's go", again and again, since how long the track takes to load differs. It does nothing in the car.
presses=()
for at in $(seq 4000 500 11000); do presses+=("$at:key:40"); done
# Three times the pause and "Skip this part", which is two below "Continue". Then "Drive a whole lap".
for at in 12500 14500 16500; do
    presses+=("$at:key:41" "$((at + 200)):key:81" "$((at + 300)):key:81" "$((at + 400)):key:40")
done
{ taps "${presses[@]}" 17700:key:40; echo "19000 quit 0 0"; } > "$out/first.hands"
handed first --recordings "$out/recordings"
# Beside it, somebody who has a lap, but whose settings are lost.
mkdir -p "$out/players/known/laps/ring"
touch "$out/players/known/laps/ring/kept.lap"
first=$running
echo "9000 quit 0 0" > "$out/known.hands"
handed known --recordings "$out/recordings"
finish known 0
running=$first
finish first 1000
[ "$(sed -n 's/^First drive: //p' "$out/first" | paste -sd ' ')" = "offered Rolling Corner Ghosts over" ] ||
    late "the first drive went: $(grep "^First drive\|^Exercise" "$out/first" | paste -sd ';')"
grep -q "^Exercise: Ended" "$out/first" || late "the whole lap didn't end the exercise"
is_set "first_drive = done" "after the last part"
is_set "racing_line = braking" "for somebody new"
! grep "^First drive" "$out/known" || fail "the first drive was offered to somebody who has a lap"
