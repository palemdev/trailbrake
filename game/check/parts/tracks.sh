# The track: chosen on the start screen, back and forth and while it is built, and one that can't be had

player=$out/players/tracks
# Up past "Weather" and "Time of day" to "Track", from the check's own one over the Möwenkai to the Rabenkamm, on to the Falkenbruchring, back, and at once down to
# "Settings", where P asks for the drive. Escape, and from the pause to the start screen. Then the Falkenbruchring, and a
# click on "Drive".
{ taps 3300:key:82 3325:key:82 3350:key:82 3400:key:80 3450:key:80 3500:key:80 3600:key:79 3625:key:81 3650:key:81 3700:key:81 3750:key:81 3800:key:81 3850:key:81 3900:key:81 3925:key:81 3950:key:40 4050:key:19 6000:key:41 6100:key:82 6150:key:82 6250:key:40 \
      6500:key:82 6525:key:82 6550:key:82 6600:key:80
  printf '%s\n' "6640 point 110 246" "6660 point 120 246" "6700 click 1 1" "6740 click 1 0" "9000 quit 0 0"; } > "$out/tracks.hands"
handed tracks --data "$player" --recordings "$out/recordings"
finish tracks 1500
[ "$(sed -n 's/^track: \([a-z]*\),.*/\1/p' "$out/tracks" | tr '\n' ' ')" = "rabenkamm falkenbruch " ] ||
    late "it went to other tracks: $(grep "^track: " "$out/tracks")"
# Each drive was on the track of its name. What the start screen recorded before is without a step.
driven=0
for name in rabenkamm falkenbruch; do
    for file in "$out"/recordings/*"$name"*; do
        [ -e "$file" ] || continue
        bazel-bin/sim/replay/tool/tool play "$file" --on "content/tracks/$name.track" | grep "^the same states" ||
            fail "$file isn't a drive on $name"
        driven=$((driven + 1))
    done
done
[ "$driven" = 2 ] || late "there are $driven recordings of the two tracks"
is_set "track = falkenbruch" "after the last change"
[ "$(grep "the pointer is" "$out/tracks.err" | tail -n 2 | sed 's/.* //' | tr '\n' ' ')" = "shown hidden " ] ||
    late "the pointer didn't go when the drive began"

# The graphics card refuses the Rabenkamm, and the Falkenbruchring's file is damaged. Both times the old track stays, and
# a drive that was asked for meanwhile doesn't begin on it, but only the one of the last P. The old track has so many parts
# that the card has no room for them twice, so it doesn't come back unless all of them were given back.
mkdir -p "$out/content/tracks"
ln -s "$PWD"/content/{cars,images} "$out/content/"
# The Möwenkai is on the way to the last one. If it weren't there, it would be refused before the next key counts.
cp content/tracks/{rabenkamm,moewenkai}.track "$out/content/tracks/"
echo nonsense > "$out/content/tracks/falkenbruch.track"
cp "$track" "$out/full.track"
for section in "boards:from, to, side, up" "bridges:at" "masts:at, side:1" "marshals:at, side:-1"; do
    IFS=: read -r name columns rest <<< "$section"
    printf '[%s]\ncolumns = %s\n' "$name" "$columns"
    for at in $(seq 10 21 4189); do
        if [ "$name" = boards ]; then echo "$at, $((at + 18)), 1, 1.15"; else echo "$at${rest:+, $rest}"; fi
    done
done > "$out/full.scene"
{ taps 3300:key:82 3325:key:82 3350:key:82 3390:key:80 3400:key:80 3410:key:19 6000:key:80 6025:key:80 6050:key:80 6060:key:19 6700:key:19; echo "7700 quit 0 0"; } > "$out/refused.hands"
handed refused --track "$out/full.track" --content "$out/content" --fail-track 7 --recordings "$out/recordings"
finish refused 300
grep -q "^track: full," "$out/refused" || late "the old track didn't come back"
grep -q "the old track stays: .*falkenbruch" "$out/refused.err" || late "the damaged track wasn't refused"
[ "$(grep -c "^recording: .*full" "$out/refused")" = 1 ] || late "there wasn't one drive on the old track"
