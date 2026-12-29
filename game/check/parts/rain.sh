# A lap in the rain, which goes to the laps of the rain, no race there, and the weather on the start screen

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

# On the start screen: up to "Weather", to the rain, and P in the same moment, so that the drive waits for the wet road. Then
# back there, where Enter on "Race" does nothing. In the end to "Damp", and at once two up to another track, which has to
# come in the new weather.
player=$out/players/chosen
{ taps 3300:key:82 3350:key:79 3400:key:79 3410:key:19 6000:key:41 6100:key:82 6150:key:82 6250:key:40 \
      6500:key:81 6600:key:40 6900:key:82 6950:key:82 7000:key:80 7050:key:82 7100:key:82 7150:key:79 7160:key:19
  echo "10000 quit 0 0"; } > "$out/chosen.hands"
track=content/tracks/falkenbruch.track
handed chosen --recordings "$out/recordings"
finish chosen 1500
is_set "weather = damp" "after the last change"
# Each recording names the weather of the page, in its seventh byte, and gives the same states on that road.
for drive in falkenbruch:2 rabenkamm:1; do
    IFS=: read -r name weather <<< "$drive"
    last=$(sed -n "s/^recording: \(.*$name.*\)/\1/p" "$out/chosen" | tail -n 1)
    [ -e "$last" ] || { late "there is no drive on $name"; continue; }
    [ "$(od -An -tu1 -j 6 -N 1 "$last" | tr -d ' ')" = "$weather" ] || fail "$last has another weather than the page"
    bazel-bin/sim/replay/tool/tool play "$last" --on "content/tracks/$name.track" | grep "^the same states" || fail "$last can't be replayed"
done
