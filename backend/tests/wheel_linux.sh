#!/usr/bin/env bash
# Tests the force of a wheel all the way: the backend, SDL, the kernel of Linux, and a base that is a program,
# wheel_device.c. It runs in a container of Docker, so it works on a Mac too, and what it plugs in exists only there.
#
#   backend/tests/wheel_linux.sh
#
# It fetches a compiler and SDL 3.4 into the container each time. The kernel needs `uinput`, which Docker Desktop's has.
# How late the thread is says nothing there.
set -euo pipefail
if [ "${1:-}" != inside ]; then
    cd "$(dirname "$0")/../.."
    # 10:223 is uinput, and 13 are the input devices.
    exec docker run --rm --device-cgroup-rule 'c 10:223 rwm' --device-cgroup-rule 'c 13:* rwm' \
        -v "$PWD/backend:/backend:ro" alpine:3.24 sh -c \
        'apk add -q bash gcc musl-dev linux-headers sdl3-dev eudev-libs pkgconf && exec bash /backend/tests/wheel_linux.sh inside'
fi

cd /backend
out=$(mktemp -d)
export SDL_VIDEO_DRIVER=dummy SDL_AUDIO_DRIVER=dummy
flags=(-std=c17 -Iinclude -g -O2 -Wall -Wextra -Werror -pthread)
gcc -std=gnu17 -O2 -Wall -Wextra -Werror tests/wheel_device.c -o "$out/device" -lm
# shellcheck disable=SC2046
gcc "${flags[@]}" -DTB_REAL_FORCE src/api.c src/platform.c src/wheel.c src/audio.c tests/platform_stub.c \
    tests/wheel_test.c -o "$out/test" $(pkg-config --cflags --libs sdl3) -lm
mknod /dev/uinput c 10 223
mkdir -p /dev/input

try() { # WHAT, WHAT THE GAME'S EXIT CODE SHOULD BE, WORDS FOR THE DEVICE, WORDS FOR THE TEST
    echo "== $1"
    mkfifo "$out/stdin"
    # shellcheck disable=SC2086
    "$out/device" $3 < "$out/stdin" > "$out/name" 2> "$out/said" &
    local device=$! input event code=0
    exec {input}> "$out/stdin"
    until [ -s "$out/name" ]; do sleep 0.05; done
    event=$(basename /sys/class/input/"$(cat "$out/name")"/event*)
    # There is no udev here to make the file and to say that it is a joystick.
    # shellcheck disable=SC2046
    mknod "/dev/input/$event" c $(tr : ' ' < "/sys/class/input/$event/dev")
    # shellcheck disable=SC2086
    SDL_JOYSTICK_DISABLE_UDEV=1 SDL_JOYSTICK_DEVICE=/dev/input/$event "$out/test" $4 || code=$?
    sleep 0.3
    exec {input}>&-
    wait "$device"
    cat "$out/said"
    rm "$out/stdin" "$out/name" "/dev/input/$event"
    [ "$code" = "$2" ] || { echo "FAIL: it ended with $code and not $2"; exit 1; }
    [ "$(tail -n 1 "$out/said")" = rest ] || { echo "FAIL: the base still pushes"; exit 1; }
}
try "a wheel" 0 "" "3"
try "a base that answers nothing for 1.5 s" 0 "0.5 1.5" "4"
try "the game is killed while it pushes" 137 "" "1.5 dies"
echo "backend/tests/wheel_linux.sh: everything passes"
