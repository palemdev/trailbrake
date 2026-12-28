# The ghost, over a pause, a lap off the track, a recovery, a reset and changes of the car. Then an exercise

game/ring.sh > "$out/ring.track"
sed 's/^sprung_mass *=.*/sprung_mass = 900/' content/cars/roadster.car > "$out/heavy.car"
# As fast as it can. The fifth lap ends after 10,300 frames or so, and the next would after 1,150 more.
start ghost 120 --script ghost --fast --track "$out/ring.track" --compare "$out/heavy.car" --mute --data "$out/players/laps" --frames 10700
finish ghost 170000
# Each lap goes against the best one before it with the same car, and the car that comes back finds its own again. A lap
# that is the best is the next one's ghost at once, and any other changes nothing.
awk '
    function wrong(what) { print "  " what > "/dev/stderr"; is_wrong = 1; exit 1 }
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
' "$out/ghost" > "$out/events" || fail "a ghost isn't the best lap"
sed 's/^/  /' "$out/events"
expected="lap lap off recovery none ghost reset none ghost reload none lap reload none ghost lap "
[ "$(cat "$out/events")" = "$expected" ] || fail "that isn't: $expected"

valid=$(sed -n 's/^Lap of \([0-9.]*\) s, valid$/\1/p' "$out/ghost" | wc -l)
saved() { find "$out/players/laps/laps" -name "*.lap" | wc -l; }
[ "$(saved)" = "$valid" ] || fail "$valid laps counted, and $(saved) are saved"

# The next game has the ghost, shows a lap again, and deletes one.
# From rest, so that the ghost gets away.
start again 30 --script lap --fast --mute --data "$out/players/laps" --track "$out/ring.track" --frames 480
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
printf '[driving]\nlivery = green\n' > "$out/players/laps/settings.txt"
handed watch --data "$out/players/laps" --track "$out/ring.track"
finish watch 0
[ "$(saved)" = $((before - 1)) ] || late "$before laps became $(saved) by deleting one"
[ "$(as_good)" = $((equals - 1)) ] || late "another lap than the best was deleted"
grep -qx "watched: Green" "$out/watch" || late "the watched lap has the livery $(sed -n "s/^watched: //p" "$out/watch")"
grep -q "^body: .*, 28 meshes of cars" "$out/watch" || fail "the watched lap's car left meshes behind"
# "Laps", the best one, and "Watch", but the graphics card has no room for its car. The page says so, and closes.
{ taps 3300:key:81 3350:key:81 3400:key:81 3450:key:40 3800:key:40 4100:key:40 6000:key:41; echo "7000 quit 0 0"; } > "$out/full-card.hands"
handed full-card --data "$out/players/laps" --track "$out/ring.track" --fail-upload 7
finish full-card 0
[ "$(grep -c "graphics card doesn't take the picture of the car to show" "$out/full-card.err")" = 1 ] ||
    late "a watched car that the graphics card refuses isn't told once"
grep -q "^body: .*, 28 meshes of cars" "$out/full-card" || fail "a refused car left meshes behind"

# An exercise on the ring: an attempt that is done, one off the track, one that is given up, one with a pause in it, and a
# pause in a lead-in, before which it had begun. Once it is ended, a lap counts, and only that one. Every jump of the
# exercise is in the recording.
start practice 60 --script practice --fast --track "$out/ring.track" --mute --data "$out/players/practice" \
    --recordings "$out/recordings" --frames 4500
finish practice 70000
track="$out/ring.track" replays practice 7
said=$(sed -n 's/^Exercise: //p; s/^\(Lap\) of .* s, \(.*\)$/\1 \2/p; s/^\(ABS is .*\)$/\1/p' "$out/practice" | sed 's/ of [0-9.]* s//' | paste -sd ';')
expected="Started;drive 0, Done;attempt 1, Done;attempt 2, Failed(OffTrack);attempt 3, Restarted;IsOn;attempt 4, Done;Ended;ABS is off;Lap valid"
[ "$said" = "$expected" ] || fail "the exercise went \"$said\" and not \"$expected\""
[ "$(find "$out/players/practice/laps" -name "*.lap" | wc -l)" = 1 ] || fail "the lap after the exercise isn't saved, or something else is"
