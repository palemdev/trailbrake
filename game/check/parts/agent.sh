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
{ taps $(rows drive multiplayer 10000) 10150:key:81 10300:key:40 11500:key:40 12500:key:40 13500:key:40; echo "11000 until 0 0"; echo "12000 until 1 0"; echo "13000 until 2 0"; } > "$out/agent.hands"
handed agent --recordings "$out/recordings"
becomes 1-early missed
grep -q "^agent = on" "$box/game.txt" || late "the game doesn't say what it is doing"
plan 2-first roadster "First one" 30
becomes 2-first waiting
# Words alone take nothing away from what waits for the player.
printf '[practice]\nversion = 1\ntrack = near\ncar = roadster\nmessage = Begin it when you like.\n' > "$box/3-say.exercise"
becomes 3-say shown
becomes 2-first running
await agent "^Exercise: attempt 1 "
plan 4-other gt3 "For another car" 30
becomes 4-other refused
# The real program sets the next one, and it looks at what comes of it.
mkdir -p "$out/agent-content/tracks" "$out/agent-content/cars"
cp "$out/near.track" "$out/agent-content/tracks/near.track"
cp content/cars/roadster.car "$out/agent-content/cars/"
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
# At least the first attempt, with its verdict.
[[ "$(row_of 2-first "attempts 1" 1)" == "1, 1, 0, "* ]] || late "the first attempt isn't in the result"
[ ! -e "$box/game.txt" ] || fail "a game that is closed still says that it runs"
replays agent "$(grep -c "^Attempt at tick" "$out/agent")"
