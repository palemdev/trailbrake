# The rules of a race: flags, a ruling with its penalty, incident points with the black flag, and a recording that has them

# The script goes backwards at the start, waits until the others come round, and cuts across to the other straight.
cp simlab/race/narrow.track "$out/narrow.track"
bazel-bin/simlab/race/races line "$out/narrow.track"
mkdir "$out/rules-player"
printf '[race]\nrules = penalties\n' > "$out/rules-player/settings.txt"
start rules 60 --data "$out/rules-player" --script rules --fast --mute --race 3 --track "$out/narrow.track" --recordings "$out/recordings" --frames 5900
finish rules 70000
told() { # KINDS
    sed -n "s/^\($1\) at tick [0-9]*: //p" "$out/rules" | sed 's/[0-9.]\{1,\}/N/g' | tr '\n' ';'
}
# Each of the others brings the blue flag along, unless two are close together. On its way across, the car may go the wrong
# way for a moment.
flags=$(told Flag | sed -E 's/(Blue: let them past;none;)+/\1/; s/none;Wrong way;none;$/none;/')
[ "$flags" = "Wrong way;none;Blue: let them past;none;" ] || fail "the driver was shown the flags: $flags"
cut=$(told Ruling)
[ "$cut" = "You gained N s off the road: N s penalty;" ] || fail "the driver was told of the cut: $cut"
grep -qx 'Penalties: [1-9][0-9]* s in all' "$out/rules" || fail "the penalty isn't in the race"
bazel-bin/simlab/race/races play "$(recording_of rules)" "$out/narrow.track" > "$out/played" || fail "the race comes out differently"
grep -qx "with the rules on, and 1 rulings" "$out/played" || fail "the recording hasn't the ruling: $(cat "$out/played")"

# Another script drives into the car ahead, and then from wall to wall until it has too many points.
start rough 60 --data "$out/rules-player" --script rough --fast --mute --race 3 --strength 70 --laps 1 --track content/tracks/moewenkai.track --frames 4200
finish rough 50000
grep -Eq '^Contact at tick [0-9]+: Contact with .*: [24] points$' "$out/rough" || fail "the driver wasn't told of a contact"
flags=$(sed -n 's/^Flag at tick [0-9]*: //p' "$out/rough" | grep -E 'incident|Black' | sed 's/[0-9]\{1,\}/N/g' | tr '\n' ';' | sed -E 's/(N of N incident points;)+/\1/')
[ "$flags" = "N of N incident points;Black flag: your race is over;" ] || fail "with too many points, the driver was shown: $flags"
grep -q '^Race: Over ' "$out/rough" || fail "the race goes on after the black flag"
