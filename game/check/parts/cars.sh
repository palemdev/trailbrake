# The car: chosen on the start screen, back and forth and while it is read, each with its own setup

player=$out/players/cars
# Up past "Weather", "Time of day" and "Track" to "Livery", three to the right for the white one, and on to "Car", to the GT3, down to "Car setup" before it has come, two steps more on its front bar, and back. Then the
# roadster, the GT3 and "Drive", in the same moment. From the pause to the start screen, and "Drive" right after the
# roadster. Once more to the start screen, and past the GT3 to the touring car and "Drive" before the GT3 has come.
{ taps 3000:key:82 3025:key:82 3050:key:82 3100:key:82 3130:key:79 3160:key:79 3190:key:79 3300:key:82 3350:key:79 3375:key:81 3400:key:81 3450:key:81 3500:key:81 3550:key:81 3600:key:81 3650:key:81 3675:key:81 3687:key:81 3700:key:40 4300:key:81 4350:key:81 \
      4450:key:79 4550:key:79 4700:key:41 4800:key:82 4850:key:82 4900:key:82 4950:key:82 5000:key:82 5050:key:82 5100:key:82 5150:key:82 5175:key:82 5200:key:80 5250:key:79 \
      5260:key:19 6500:key:41 6600:key:82 6650:key:82 6750:key:40 6900:key:82 6925:key:82 6950:key:82 7000:key:82 7025:key:82 7050:key:80 7060:key:19 \
      8300:key:41 8400:key:82 8450:key:82 8550:key:40 8700:key:82 8725:key:82 8750:key:82 8800:key:82 8825:key:82 8850:key:79 8905:key:79 8915:key:19
  echo "10000 quit 0 0"; } > "$out/cars.hands"
mkdir -p "$player"
printf '[display]\ncockpit_gauges = car\n' > "$player/settings.txt"
handed cars --data "$player" --recordings "$out/recordings"
finish cars 1500
! grep -q "^Reload at tick [1-9]" "$out/cars" || fail "a drive began before its car had come"
# The last car of each drive, by its mass and its front bar.
driven() { # NAME
    local file bar
    while read -r file; do
        bar=$(grep -a "^anti_roll" "$file" | tail -n 2 | head -n 1 | sed 's/.*= *//')
        echo "$(grep -a "^sprung_mass" "$file" | tail -n 1 | sed 's/.*= *//') $bar"
    done < <(sed -n 's/^recording: //p' "$out/$1") | tr '\n' ' '
}
[ "$(driven cars)" = "1194 55000 880 12000 1145 15000 " ] || late "the cars and front bars of the three drives were $(driven cars)"
[ "$(ls "$player/setups")" = $'gt3\ngt3.txt' ] || late "the GT3's setup is in $(ls "$player/setups")"
is_set "car = touring" "after the last change"
is_set "livery = white" "after the first page"
grep -qx "livery: White, gauges only in the car" "$out/cars" || late "the last car has $(grep "^livery" "$out/cars")"

# The same player, whose touring car can't be read now. So the roadster takes its place. They choose the GT3, and then the
# broken one again with "Drive" in the same moment: the GT3 stays, with its own setup.
mkdir -p "$out/broken/cars"
ln -s "$PWD"/content/{images,tracks} "$out/broken/"
cp content/cars/{roadster,gt3}.car "$out/broken/cars/"
echo nonsense > "$out/broken/cars/touring.car"
{ taps 3200:key:82 3225:key:82 3250:key:82 3300:key:82 3325:key:82 3350:key:79 4700:key:79 4710:key:19; echo "6200 quit 0 0"; } > "$out/unread.hands"
handed unread --data "$player" --content "$out/broken" --recordings "$out/recordings"
finish unread 300
[ "$(grep -c "touring.car: line 1: " "$out/unread.err")" = 2 ] || late "the broken car wasn't refused twice"
[ "$(driven unread)" = "1194 55000 " ] || late "with a broken car, the drives' cars and front bars were $(driven unread)"
is_set "car = gt3" "after a car that can't be read"
# There are no models beside these cars, so the made-up body has no display.
grep -qx "livery: White, gauges on the screen" "$out/unread" || late "the GT3 has $(grep "^livery" "$out/unread")"
