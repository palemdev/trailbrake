# A lap in the rain, which goes to the laps of the rain, and no race there

track=content/tracks/falkenbruch.track
data=$out/data
start rain 200 --script lap --fast --weather rain --data "$data" --recordings "$out/recordings" --frames 14500
finish rain 180000
grep -q "^Lap of .*, valid" "$out/rain" || fail "no valid lap"
replays rain 0
lap=$(ls "$data"/laps/falkenbruch/roadster/*.lap) || fail "the lap isn't kept"
grep -aqx "weather = rain" "$lap" || fail "the lap doesn't say that it was in the rain"
for wrong in "--race 1" "--join localhost" "--plane"; do
    # shellcheck disable=SC2086
    ! $CHECK_GAME --weather damp $wrong > "$out/wrong" 2>&1 || fail "--weather goes with $wrong"
    grep -q "driving alone on a track" "$out/wrong" || fail "$wrong isn't refused for the weather"
done
