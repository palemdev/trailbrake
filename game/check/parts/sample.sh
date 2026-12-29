# Pages: another drive, which leaves the session's alone

# "Another drive": the first Enter opens it, and Escape closes it.
{ taps $(rows drive sample 3700) 4100:key:40 5000:key:6 6500:key:41 7000:key:19; echo "8500 quit 0 0"; } > "$out/sample.hands"
handed sample --sample-page --recordings "$out/recordings"
finish sample 1300
[ "$steps" -le 2000 ] || late "the session's car drove while a page showed another drive"
replays sample 0
