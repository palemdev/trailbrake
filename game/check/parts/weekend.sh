# A race weekend: the laps of qualifying reach the table, and the same opponents race from the grid that comes of it

game/ring.sh > "$out/ring.track"
bazel-bin/simlab/race/races line "$out/ring.track"
start weekend 60 --script lap --fast --mute --weekend 3 --laps 1 --track "$out/ring.track" --recordings "$out/recordings" --frames 4000
finish weekend 60000
sed -n 's/^Qualified: \([0-9]\)  \(.*\): \([0-9:.]*\)\(, .*\)\{0,1\}$/\2 \3/p' "$out/weekend" > "$out/table"
[ "$(wc -l < "$out/table")" = 4 ] || fail "not all four are in the table of qualifying"
# Both laps are over before the race, and the better one counts.
best=$(sed '/^Qualified/q' "$out/weekend" | sed -n 's/^Lap of \([0-9.]*\) s, valid$/\1/p' | sort -n | head -n 1)
[ "$(sed '/^Qualified/q' "$out/weekend" | grep -c '^Lap of .* s, valid$')" = 2 ] || fail "qualifying hadn't two laps"
grep -qx "You 0:$best" "$out/table" || fail "the driver's best lap of $best s isn't in the table"
# The numbers of the cars from the front to the back, where the driver has 0.
order=$(sed 's/^You .*/0/; s/^Opponent \([0-9]*\) .*/\1/' "$out/table" | paste -sd, | sed 's/,/, /g')
[ "$(sed -n 's/^Grid: //p' "$out/weekend")" = "[$order]" ] || fail "the race didn't begin in the order of qualifying, $order"
[ "$(grep '^Opponents: ' "$out/weekend" | uniq -c | awk '{ print $1 }')" = 2 ] || fail "others race than in qualifying"
grep -q "^Race: Racing " "$out/weekend" || fail "the race didn't begin"
bazel-bin/simlab/race/races play "$(sed -n 's/^recording: \(.*\.race\)$/\1/p' "$out/weekend")" "$out/ring.track" || fail "the race comes out differently"

# The same by its pages, against one opponent: "Race", "Start a race weekend", "Qualifying", then "End qualifying" in the
# pause without a lap, "Race" from the last place, "End the race" in its pause, and "End the weekend". Each of the two
# ends of qualifying and of the weekend asks first. Enter is "Drive" on the start screen then, and would be another race on
# the page of the weekend.
taps 2500:key:81 2700:key:40 2900:key:81 3100:key:40 3400:key:40 \
    4400:key:41 4600:key:81 4680:key:81 4760:key:81 4900:key:40 5100:key:81 5250:key:40 \
    5700:key:40 7000:key:41 7200:key:81 7280:key:81 7360:key:81 7500:key:40 \
    7900:key:81 7980:key:81 8060:key:81 8200:key:40 8400:key:81 8550:key:40 9100:key:40 > "$out/pages.hands"
echo "10000 quit 0 0" >> "$out/pages.hands"
handed pages --track "$out/ring.track" --race 1 --laps 1
finish pages 1500
[ "$(grep -c "^Race: Ready" "$out/pages")" = 1 ] || late "the pages of the weekend didn't lead to one race"
[ "$(sed -n 's/^Grid: //p' "$out/pages")" = "[1, 0]" ] || late "without a lap in qualifying, the driver doesn't start last"
grep -qx "Qualified: 2  You: No time" "$out/pages" || late "the table has a time that nobody drove"
[ "$(sed -n 's/^recording: .*\.//p' "$out/pages" | paste -sd' ')" = "replay race replay" ] || late "no drive followed the weekend"
