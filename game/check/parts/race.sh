# Pages: a race, left in the middle, then a drive, and then a race with the GT3, whose opponents drive it too

# Down, Enter and Enter begin the race through its page. After some seconds come Escape, two up to "Start screen", Enter,
# "Leave", and "Drive", which has the focus. Then come Escape and "Start screen" again, "Car" five up and one to the right,
# "Race" five below it, and "Start the race". The line is for the real track only, whose start is in a bend.
{ printf '%s\n' "3800 key 81 1" "3840 key 81 0" "4000 key 40 1" "4040 key 40 0" "4300 key 40 1" "4340 key 40 0" \
    "10500 key 41 1" "10540 key 41 0" "10800 key 82 1" "10840 key 82 0" \
    "11000 key 82 1" "11040 key 82 0" "11200 key 40 1" "11240 key 40 0" "11500 key 81 1" "11540 key 81 0" \
    "11700 key 40 1" "11740 key 40 0" "12400 key 40 1" "12440 key 40 0"
  taps 14000:key:41 14100:key:82 14150:key:82 14250:key:40 14550:key:82 14575:key:82 14600:key:82 14650:key:82 14675:key:82 14700:key:79 14750:key:81 14775:key:81 14800:key:81 14850:key:81 14900:key:81 14925:key:81 14950:key:40 \
      16000:key:40
  echo "23000 quit 0 0"; } > "$out/race.hands"
handed race --track content/tracks/falkenbruch.track --race 3
finish race 5000
[ ! -e "$out/players/race/laps" ] || fail "a race left laps"
if [ "$(grep -c "^Race: Racing" "$out/race")" = 2 ]; then
    # In the order in which they were driven. A race only plays with the car that its opponents had.
    races=("$out/players/race/recordings/"*.race)
    bazel-bin/simlab/race/races play "${races[0]}" || fail "the race comes out differently"
    bazel-bin/simlab/race/races car gt3 play "${races[1]}" || fail "the GT3's race comes out differently, or the opponents drove another car"
else
    late "the two races didn't start"
fi
