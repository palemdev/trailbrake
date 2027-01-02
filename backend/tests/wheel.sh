#!/usr/bin/env bash
# Builds and runs the tests of wheel.c, on Linux and macOS. They need no wheel, window, sound or GPU.
#
#   backend/tests/wheel.sh              plain, and with the address and thread sanitizers
#   backend/tests/wheel.sh plain        one build: plain, address or thread
#   backend/tests/wheel.sh plain hangs  one case of one build
#
# TB_STRICT_PACE=1 fails if more than 0.1% of the rounds are late, for a machine with nothing else to do.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(mktemp -d "${TMPDIR:-/tmp}/tb-wheel.XXXXXX")
trap 'rm -rf "$out"' EXIT
export SDL_VIDEO_DRIVER=dummy SDL_AUDIO_DRIVER=dummy
# What is plugged into this computer stays out of it. On Linux SDL has no such switch, so unplug wheels there.
export SDL_JOYSTICK_HIDAPI=0 SDL_JOYSTICK_MFI=0 SDL_JOYSTICK_IOKIT=0

sources=(src/api.c src/platform.c src/wheel.c src/audio.c tests/platform_stub.c tests/wheel_test.c)
# A short time between two starts of the force, which Linux has no need of.
flags=(-DTB_RESTART_MS=200 -std=c17 -Iinclude -g -O2 -Wall -Wextra -Werror -Wconversion -Wshadow -Wstrict-prototypes -pthread)

run() { # BUILD, CASE or nothing
    local more=()
    case $1 in
        plain) more=(-DTB_PLAIN) ;;
        address) more=(-fsanitize=address,undefined -fno-sanitize-recover=all) ;;
        thread) more=(-fsanitize=thread) ;;
        *) echo "unknown build $1" >&2; return 2 ;;
    esac
    # shellcheck disable=SC2046
    "${CC:-cc}" "${flags[@]}" "${more[@]}" $(pkg-config --cflags sdl3) "${sources[@]}" -o "$out/$1" \
        $(pkg-config --libs sdl3) -lm
    echo "== $1"
    TSAN_OPTIONS=halt_on_error=1:suppressions=$PWD/tests/platform.tsan "$out/$1" "${@:2}"
}

if [ $# -gt 0 ]; then
    run "$@"
else
    failed=0
    for name in plain address thread; do run "$name" || failed=1; done
    exit $failed
fi
