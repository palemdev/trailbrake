# The car's setup: changed on the start screen and in a pause, kept over a reload, and on again in the next game

player=$out/players/setups
# The front bar of each car that a recording has, in N/m.
bars() { # NAME
    grep -a "^anti_roll" "$(recording_of $1)" | sed -n 's/.*= *//p' | awk 'NR % 2' | tr '\n' ' '
}
cp content/cars/roadster.car "$out/test.car"
# Down to "Car setup", down to the front bar, two steps up, back, and drive. Then the same in a pause with one step, and
# on. F5 reads the car's file. The first of these new cars comes before the drive has a step.
taps $(rows drive setup 3300) 3500:key:40 3600:key:81 3650:key:81 3750:key:79 3850:key:79 3950:key:41 4100:key:19 5500:key:41 \
    5600:key:81 5645:key:81 5690:key:81 5735:key:81 5780:key:81 5830:key:40 5900:key:81 5950:key:81 6050:key:79 6200:key:41 6350:key:41 \
    7500:key:62 > "$out/setup.hands"
echo "9000 quit 0 0" >> "$out/setup.hands"
handed setup --data "$player" --car "$out/test.car" --recordings "$out/recordings"
finish setup 3500
[ "$(grep -c "^Reload at tick" "$out/setup")" = 3 ] || late "two setups and a reload aren't three new cars"
replays setup 3
[ "$(bars setup)" = "12000 14000 15000 15000 " ] || late "the front bars were $(bars setup)"
own=$(find "$player/setups" -mindepth 2 -type f)
grep -qx "front_axle.anti_roll = 15000" "$own" || late "the setup isn't in one file: $own"
{ taps 3500:key:19; echo "5500 quit 0 0"; } > "$out/dressed.hands"
handed dressed --data "$player" --car "$out/test.car" --recordings "$out/recordings"
finish dressed 1500
replays dressed 0
[ "$(bars dressed)" = "15000 " ] || late "in the next game, the front bars were $(bars dressed)"
