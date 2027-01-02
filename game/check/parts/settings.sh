# Settings, by the gamepad, the keys and the mouse, that outlast the game

player=$out/players/settings
# To "Settings", ABS off, two tabs on, the volume two steps down, a tab on, down to "Gamepad" and the steering near the
# centre a step down, back twice, and out at once.
{ taps $(rows drive settings 3300 50 button:12 button:11) 3600:button:0 3800:button:0 \
      4000:button:10 4100:button:10 4300:button:13 4400:button:13 4500:button:10 \
      4600:button:12 4700:button:12 4800:button:12 4900:button:0 5100:button:13 5300:button:1 5400:button:1
  echo "5500 quit 0 0"; } > "$out/by-pad.hands"
handed by-pad --data "$player"
finish by-pad 0
is_set "abs = off" "by the gamepad"
is_set "volume = 90" "by the gamepad"
is_set "near_the_centre = 30" "on the page of the gamepad"
is_set "cockpit_gauges = screen" "without a choice"
# With the keys: cold tyres, the quality, the scale and the unit of speed, the field of view on its page, and the fourth
# control, the throttle, on the space bar. Then it drives by that, and 1 switches ABS on, since it was off.
{ taps $(rows drive settings 3300) 3600:key:40 3650:key:81 3700:key:81 3750:key:81 \
      3800:key:79 3850:key:78 \
      3900:key:81 3950:key:79 4000:key:81 4050:key:79 4100:key:81 4150:key:79 \
      4200:key:81 4250:key:81 4350:key:40 4500:key:79 4600:key:41 \
      4700:key:78 4750:key:78 4800:key:81 4850:key:81 \
      4900:key:81 4950:key:81 5000:key:81 5050:key:81 5100:key:40 5300:key:44 5500:key:19 7000:key:30
  printf '%s\n' "4450 until 1 0" "4560 until 2 0" "5700 key 44 1" "7500 quit 0 0"; } > "$out/by-keys.hands"
# The roadster has no display of its own, so the gauges stay on the screen.
sed -i "s/^cockpit_gauges = screen$/cockpit_gauges = car/" "$player/settings.txt"
handed by-keys --data "$player" --recordings "$out/recordings"
# Beside the page for the cockpit, the world shows each step at once.
beside() { # A picture once nothing moves there any more.
    local last="" now
    for _ in $(seq 30); do
        now=$(grim -g "1000,300 500x400" -t ppm - | sha256sum)
        [ "$now" != "$last" ] || break
        last=$now
        sleep 0.2
    done
    echo "$now"
}
await by-keys.err "waiting for go1"
before=$(beside)
touch "$out/by-keys.hands.go1"
await by-keys.err "waiting for go2"
after=$(beside)
touch "$out/by-keys.hands.go2"
[ "$before" != "$after" ] || late "the field of view doesn't reach the picture"
finish by-keys 1700
replays by-keys 0
expect "$(state "$(recording_of by-keys)" 1500 y) > -39" "the new key for the throttle doesn't drive"
[ "$(switches by-keys ABS)" = "on " ] || late "ABS went $(switches by-keys ABS)"
grep -qx "livery: Orange, gauges on the screen" "$out/by-keys" || late "a car without a display has lost its gauges"
grep -qx "quality: low, at a scale of 50%" "$out/by-keys" || late "the picture hasn't the quality of the settings"
before="20 0" after=$(tyre "$(recording_of by-keys)" 1)
holds "a > 19.9 && a < 20.5" "a first drive after cold tyres were set"
for line in "new_tyres = cold" "quality = low" "scale = 50" "speed_unit = mph" "field_of_view = 57" "throttle = 44, 82" "abs = on" "volume = 90"; do
    is_set "$line" "by the keys"
done
# The mouse: "Settings", the switch of traction control, the tab of the sound, and the middle of the bar for the engine.
# A picture of each page by --picture shows where these are.
mouse=()
for spot in 3500:125:520 4000:665:195 4500:460:115 5000:542:195; do
    IFS=: read -r at x y <<< "$spot"
    mouse+=("$at point $x $y" "$((at + 20)) point $((x + 10)) $y" "$((at + 40)) click 1 1" "$((at + 60)) click 1 0")
done
# Then keys again: back to the tab of the display, up over its end to "On the screen", the size a step down, and the times off.
# From there to the page that arranges the display, where the mouse pulls the tyres from the lower left corner to the upper one.
{ printf '%s\n' "${mouse[@]}" "6000 point 130 640" "6020 point 140 640" "6060 click 1 1" "6100 point 300 500" "6140 point 5 5" \
      "6180 click 1 0" "6220 point 400 5" "6400 quit 0 0"
  taps 5200:key:75 5270:key:82 5340:key:82 5410:key:40 5480:key:80 5550:key:81 5620:key:81 5690:key:80 \
      5760:key:82 5830:key:40; } > "$out/by-mouse.hands"
handed by-mouse --data "$player"
finish by-mouse 0
is_set "traction_control = off" "by the mouse"
is_set "size = 95" "on the page of the display"
is_set "times = off" "on the page of the display"
is_set "gap = on" "without a choice"
is_set "tyres = 0, 0, 100" "by a pull of the mouse"
! grep -q "^map = [0-9]" "$player/settings.txt" || fail "a part that nobody touched has a place"
engine=$(sed -n 's/^engine = //p' "$player/settings.txt")
[ "${engine:-0}" -ge 40 ] && [ "${engine:-0}" -le 60 ] || late "the engine is at $engine% after a click in the middle"
# There is a pointer once the mouse moves, and none for who doesn't use it.
grep -q "the pointer is shown" "$out/by-mouse.err" || late "the pointer can't be seen on a page"
! grep -q "the pointer is shown" "$out/by-keys.err" || fail "there is a pointer without a mouse"
