# Three monitors in one window: the mouse on the middle one, the page with the measures, a drive, and new sizes of the window

swaymsg output HEADLESS-1 mode 3840x720@60Hz > /dev/null || late "the desktop has no room for three monitors"
player=$out/players/monitors
mkdir -p "$player"
printf '%s\n' "[display]" "fullscreen = on" "monitors = three" "camera = behind" > "$player/settings.txt"
# The middle one has 1280x720, so these are the places of `settings`: "Settings" and the switch of traction control.
mouse=()
for spot in 3500:1405:520 4000:1945:195; do
    IFS=: read -r at x y <<< "$spot"
    mouse+=("$at point $x $y" "$((at + 20)) point $((x + 10)) $y" "$((at + 40)) click 1 1" "$((at + 60)) click 1 0")
done
# With the keys to the measures, the first a step up, and from there to the car. That page shows the cockpit, whatever the
# camera is, so the step changes the world in the middle picture. The camera behind the car has its own lens there.
{ printf '%s\n' "${mouse[@]}"
  taps 4300:key:78 4400:key:81 4460:key:81 4520:key:81 4580:key:81 4640:key:81 4700:key:81 4760:key:81 4850:key:40 6200:key:79 7600:key:19
  echo "10400 quit 0 0"; } > "$out/monitors.hands"
shape=()
handed monitors --data "$player" --recordings "$out/recordings"
await monitors.err "the pointer is shown"
middle() { grim -g "2100,200 400x400" -t ppm - | sha256sum; }
sleep 1.7
before=$(middle)
sleep 0.2
still=$(middle)
sleep 1.1
after=$(middle)
[ "$before" = "$still" ] || late "the world moves behind the page"
[ "$before" != "$after" ] || late "the page with the measures doesn't show what they do"
sleep 1.8
window fullscreen disable
for size in "900 500" "2000 300" "301 200" "1501 500"; do window resize set "$size"; sleep 0.2; done
finish monitors 1500
replays monitors 0
is_set "traction_control = off" "by the mouse on the middle monitor"
is_set "width = 61" "by the keys"
