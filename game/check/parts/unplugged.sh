# Settings: a gamepad that goes on each page, also while one waits for a new button

for tab in 0 1 2 3; do
    {
        taps $(rows drive settings 3400 50 button:12 button:11) 3600:button:0
        for i in $(seq "$tab"); do taps $((3700 + 60 * i)):button:10; done
        [ "$tab" != 3 ] || taps 4000:button:12 4050:button:12 4100:button:14 4150:button:14 4200:button:0
        # The key can't become a button, and moves nothing. Escape twice, and "Quit?" stays unanswered.
        echo "4400 unplug 0 0"
        taps 4600:key:44 4800:key:41 5000:key:19
        echo "6000 quit 0 0"
    } > "$out/unplugged$tab.hands"
    handed "unplugged$tab" --recordings "$out/recordings"
    finish "unplugged$tab" 800
    replays "unplugged$tab" 0
    [ ! -e "$out/players/unplugged$tab/settings.txt" ] || fail "a gamepad that went changed a setting"
done
