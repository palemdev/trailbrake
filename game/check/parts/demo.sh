# The demo of the website, on this PC: it begins at once, drives without a thread, and has no way out but its page's

# F10, F5, F11 and P do nothing. Then a pause, with the settings in it.
taps 300:key:26 2500:key:67 2600:key:62 2700:key:68 2800:key:19 5200:key:41 > "$out/demo.hands"
echo "6200 quit 0 0" >> "$out/demo.hands"
handed demo --demo
finish demo 3500
grep -qx 'recording: none' "$out/demo" || fail "the demo left a recording"
! grep -q "^Reload at tick" "$out/demo" || late "F5 read the car's file again"
{ taps 1000:key:41 1200:key:81 1300:key:81 1400:key:81 1500:key:40 1800:key:20 2000:key:8; echo "2500 quit 0 0"; } > "$out/sheet.hands"
handed sheet --demo
finish sheet 500
