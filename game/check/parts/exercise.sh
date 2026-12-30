# An exercise: driven, made of a piece of a kept lap by the player and by an AI agent, and made of the end of a drive

game/ring.sh > "$out/ring.track"
# An exercise on the ring: an attempt that is done, one off the track, one that is given up, one with a pause in it, and a
# pause in a lead-in, before which it had begun. Once it is ended, a lap counts, and only that one. Every jump of the
# exercise is in the recording. The ghost is the first drive, and then the first attempt, since no other is quicker. Each
# attempt has a review but the one that is given up. During the fourth, a review is asked for, and a faster start, by the button that switches traction control at other times: the computer drives there, and after that attempt its drive is the first ghost.
start practice 60 --script practice --fast --track "$out/ring.track" --mute --data "$out/players/practice" \
    --recordings "$out/recordings" --frames 4500
finish practice 70000
track="$out/ring.track" replays practice 7
said=$(sed -n 's/^Exercise: //p; s/^\(Lap\) of .* s, \(.*\)$/\1 \2/p; s/^\(\(ABS\|Traction control\) is .*\)$/\1/p; s/^The ghost drives attempt \([0-9]*\) .*/ghost \1/p' "$out/practice" | sed 's/ of [0-9.]* s//' | paste -sd ';')
expected="Started;drive 0, Done;ghost 0;attempt 1, Done;review of attempt 1;ghost 1;attempt 2, Failed(OffTrack);review of attempt 2;attempt 3, Restarted;attempt 4, Done;review of attempt 4, asked for;drive 0, Done;ghost 0;Ended;ABS is off;Lap valid"
faster=$(sed -n 's/^The start is at \([0-9.]*\) m.*/\1/p' "$out/practice" | paste -sd ' ')
awk -v speeds="$faster" 'BEGIN { split(speeds, at, " "); by = at[2] - at[1]; exit !(by > 0.9 && by < 1.9) }' ||
    fail "a start that is to be 5 km/h faster went from and to $faster m/s"
[ "$said" = "$expected" ] || fail "the exercise went \"$said\" and not \"$expected\""
[ "$(find "$out/players/practice/laps" -name "*.lap" | wc -l)" = 1 ] || fail "the lap after the exercise isn't saved, or something else is"

# A piece of that lap by the player's bar, from the start screen: "Laps", the lap, "Watch", and there from 2 to 6 s. The drive
# begins with the exercise then, in the moving car.
track="$out/ring.track"
practised() { sed -n 's/^Exercise: //p' "$out/$1" | paste -sd ';'; }
{ taps $(rows drive laps 3250) 3450:key:40 3800:key:40 4100:key:40 4500:key:40 4600:key:81 4700:key:79 4900:key:81 \
    5000:key:81 5100:key:40 5200:key:82 5300:key:82 5400:key:79 5500:key:79 5600:key:81 5700:key:81 5800:key:79 5900:key:40
    } > "$out/piece.hands"
mkdir -p "$out/players/piece"
cp -r "$out/players/practice/laps" "$out/players/piece"
box=$out/players/piece/practice
mkdir -p "$box"
printf '[driving]\nai_agent = on\n' > "$out/players/piece/settings.txt"
handed piece --recordings "$out/recordings"
# The player's AI agent then wants another piece of that lap, from 3 to 5.5 s, which begins after the present attempt.
await piece "^Exercise: drive 0 "
printf '[practice]\nversion = 1\ntrack = ring\ncar = roadster\n[exercise 1]\ntitle = Piece\n[start 1]\nlap = %s\nfrom = 3\nto = 5.5\n' \
    "$(cd "$out/players/piece/laps/ring/roadster" && basename "$(ls ./*.lap)" .lap)" > "$box/piece.new"
mv "$box/piece.new" "$box/piece.exercise"
becomes piece running
kill -TERM "$(pgrep -P "$running")"
finish piece 200
replays piece "$(grep -c "^Attempt at tick" "$out/piece")"
[[ "$(row_of piece "starts 1" 1)" == "1, 2.500, "* ]] || late "the agent's piece of a lap isn't 2.5 s long"
[ "$(practised piece | cut -d';' -f1)" = "drive 0 of 4.000 s, Done" ] || late "a piece of a lap became \"$(practised piece)\""
# The last 2 s of a drive that waits: throttle for 5 s, "Watch this drive", to its end and back by 2 s, and to the end again.
{ taps 3300:key:40 8600:key:41 8900:key:81 8950:key:81 9000:key:81 9050:key:81 9200:key:40 9500:key:40 9600:key:81 9650:key:79 \
    9700:key:79 9750:key:79 9800:key:80 9850:key:81 9900:key:81 9950:key:40 10000:key:82 10050:key:82 10100:key:79 10150:key:79 \
    10200:key:81 10250:key:81 10300:key:79 10350:key:40
    printf '%s\n' "3400 key 26 1" "8550 key 26 0" "11000 quit 0 0"; } > "$out/last.hands"
track="$out/near.track" handed last --recordings "$out/recordings"
finish last 4000
track="$out/near.track" replays last 1
[ "$(practised last)" = "drive 0 of 2.000 s, Done" ] || late "the end of this drive became \"$(practised last)\""
