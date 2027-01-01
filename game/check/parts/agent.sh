# Exercises from an AI agent: files that come before the game, on the start screen, during an exercise, for another car, and from the real program

player=$out/players/agent
box=$player/practice
mkdir -p "$box"
printf '[driving]\nai_agent = on\n' > "$player/settings.txt"
# As the agent's program does it: under another name first. The start is on the long straight, where nobody has to steer.
plan() { # NAME CAR TITLE SPEED
    printf '[practice]\nversion = 1\ntrack = %s\ncar = %s\n[exercise 1]\ntitle = %s\nnote = Just roll.\ntyres = cold\n[start 1]\nplace = 200\nspeed = %s\n[end 1]\nplace = 260\n' \
        near "$2" "$3" "$4" > "$box/$1.new"
    mv "$box/$1.new" "$box/$1.exercise"
}

plan 1-early roadster Early 30
# The button for it is the one below "Multiplayer". After each attempt the car waits in a review, and Enter goes on: to the agent's new
# exercise the first time, and to the next one of its set once the player has seen the agent's page. In its first 0.3 s it takes no key.
# Before each new exercise the car waits too, beside what to do in it, and Enter starts. Escape does nothing there.
# The agent hears of a review as the attempt ends, and the page opens 1.5 s later.
{ taps $(rows drive multiplayer 2500) 2650:key:81 2800:key:40 3500:key:40 5700:key:40 6400:key:40 6900:key:40 7500:key:41 7900:key:40 9800:key:40; echo "2400 until 3 0"; echo "3600 until 0 0"; echo "6500 until 1 0"; echo "6600 until 5 0"; echo "7000 until 4 0"; echo "8000 until 2 0"; } > "$out/agent.hands"
# It takes about 36 s, and more on a busy PC.
LIMIT=60 handed agent --recordings "$out/recordings"
becomes 1-early missed
grep -q "^agent = on" "$box/game.txt" || late "the game doesn't say what it is doing"
plan 2-first roadster "First one" 30
becomes 2-first waiting
# Words alone take nothing away from what waits for the player.
printf '[practice]\nversion = 1\ntrack = near\ncar = roadster\nmessage = Begin it when you like.\n' > "$box/3-say.exercise"
becomes 3-say shown
await agent "^Agent: 2-first is waiting: It is ready"
touch "$out/agent.hands.go3"
becomes 2-first running
plan 4-other gt3 "For another car" 30
becomes 4-other refused
await agent "^Exercise: attempt 1 "
# The real program sets the next one, and it looks at what comes of it.
mkdir -p "$out/agent-content/tracks" "$out/agent-content/cars"
cp "$out/near.track" "$out/agent-content/tracks/near.track"
cp content/cars/roadster.car "$out/agent-content/cars/"
# On a busy PC the next exercise of the set, and the page before it, may be there only after the times above. Without the one, Enter would
# lead to another attempt, and without the other, Escape would open the pause.
goes_on_at() { # NUMBER TEXT TIMES
    for _ in $(seq 300); do
        [ "$(grep -c "$2" "$out/agent")" -lt "$3" ] || { touch "$out/agent.hands.go$1"; return 0; }
        sleep 0.1
    done
    echo "agent: \"$2\" didn't come $3 times within 30 s"
}
goes_on_at 5 "^The next start is ready" 1 &
goes_on_at 4 "^Exercise: what to do in 2 of 2" 1 &
second=$(game/check/agent.py "$PWD/bazel-bin/agent/agent" "$out/agent-content" "$player" "$out/agent.hands.go") || late "$second"
becomes "$second" running
plan 6-late roadster "Too late" 30
becomes 6-late waiting
kill -TERM "$(pgrep -P "$running")"
finish agent 5000
for line in "2-first over" "4-other refused" "$second over" "6-late missed"; do
    [ "$(state_of "${line% *}")" = "${line#* }" ] || late "at the end, ${line% *} is $(state_of "${line% *}")"
done
speed() { row_of "$1" "starts 1" 1 | cut -d, -f3; }
expect "$(speed 2-first) > 29.5 && $(speed 2-first) < 30.5 && $(speed "$second") > 24.5 && $(speed "$second") < 25.5" "the starts"
# What to do was there before each new exercise, and not again before another start of the last one.
told=$(sed -n 's/^Exercise: what to do in //p' "$out/agent" | paste -sd ';')
[ "$told" = "1 of 1;1 of 2;2 of 2" ] || late "the player was told what to do in $told"
# At least the first attempt, with its verdict.
[[ "$(row_of 2-first "attempts 1" 1)" == "1, 1, 0, "* ]] || late "the first attempt isn't in the result"
[ ! -e "$box/game.txt" ] || fail "a game that is closed still says that it runs"
replays agent "$(grep -c "^Attempt at tick" "$out/agent")"
