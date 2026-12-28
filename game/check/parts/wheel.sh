# A made-up steering wheel: its setup, rides with it, and what can go wrong
# Alone: it measures forces to a few milliseconds, with many games at once.

game/ride.py "$CHECK_GAME" bazel-bin/backend/shaders "$CHECK_HANDS" "$out/ride" > "$out/ride.txt" 2>&1 ||
    { cat "$out/ride.txt"; late "the steering wheel"; }
