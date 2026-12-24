#!/usr/bin/env bash
# Builds and runs the tests of api.c, platform.c, wheel.c and audio.c: plain, with the address and undefined
# behaviour sanitizers, and with the thread sanitizer. Needs no window, sound or GPU.
#
#   backend/tests/platform.sh              all of it
#   backend/tests/platform.sh plain        one build: plain, address or thread
#   backend/tests/platform.sh plain pads   one case of one build
#   backend/tests/platform.sh desktop      a real Wayland window for 2 s, on the invisible desktop of tools/offscreen
#
# TB_FUZZ_SEED and TB_FUZZ_ROUNDS change what the fuzzer does.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(mktemp -d "${TMPDIR:-/tmp}/tb-platform.XXXXXX")
trap 'rm -rf "$out"' EXIT

sources=(src/api.c src/platform.c src/wheel.c src/audio.c tests/platform_stub.c tests/platform_test.c)
wrapped=(SDL_CreateWindow SDL_GetWindowPixelDensity SDL_SetWindowSize SDL_PutAudioStreamData SDL_OpenAudioDeviceStream)
flags=(-std=c17 -Iinclude -g -O2 -Wall -Wextra -Werror -Wconversion -Wshadow -Wstrict-prototypes -pthread)

build() { # name, more flags
    local name=$1
    shift
    # shellcheck disable=SC2046
    "${CC:-gcc}" "${flags[@]}" "$@" $(pkg-config --cflags sdl3) "${sources[@]}" -o "$out/$name" \
        "${wrapped[@]/#/-Wl,--wrap=}" $(pkg-config --libs sdl3) -lm
}

run() { # name, case or nothing
    echo "== $1"
    case $1 in
        plain) build plain && "$out/plain" "${@:2}" ;;
        address)
            build address -fsanitize=address,undefined -fno-sanitize-recover=all &&
            ASAN_OPTIONS=detect_leaks=1:strict_string_checks=1 "$out/address" "${@:2}" ;;
        thread)
            build thread -fsanitize=thread &&
            TSAN_OPTIONS=halt_on_error=1:suppressions=$PWD/tests/platform.tsan "$out/thread" "${@:2}" ;;
        desktop)
            build plain &&
            SDL_AUDIO_DRIVER=dummy ../tools/offscreen "$out/plain" desktop ;;
        *) echo "unknown build $1" >&2; return 2 ;;
    esac
}

if [ $# -gt 0 ]; then
    run "$@"
else
    failed=0
    for name in plain address thread; do
        run "$name" || failed=1
    done
    exit $failed
fi
