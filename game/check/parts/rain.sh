# A lap in the rain, which goes to the laps of the rain, and no race there

game/ring.sh > "$out/ring.track"
track=$out/ring.track
data=$out/data
start rain 60 --script lap --fast --mute --weather rain --track "$track" --data "$data" --recordings "$out/recordings" --frames 1500
finish rain 15000
grep -q "^Lap of .*, valid" "$out/rain" || fail "no valid lap"
replays rain 0
laps=("$data"/laps/ring/roadster/*.lap)
[ -e "${laps[0]}" ] || fail "no lap is kept"
[ "$(grep -axc "weather = rain" "${laps[0]}")" = 1 ] || fail "the lap doesn't say that it was in the rain"
for wrong in "--race 1" "--weekend 1" "--join localhost" "--plane"; do
    # shellcheck disable=SC2086
    ! $CHECK_GAME --weather damp $wrong > "$out/wrong" 2>&1 || fail "--weather goes with $wrong"
    grep -q "driving alone on a track" "$out/wrong" || fail "$wrong isn't refused for the weather"
done
