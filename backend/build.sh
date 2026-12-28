#!/usr/bin/env bash
# Builds the shaders and the C backend into backend/out, plain and with sanitizers, and runs the tests.
#
#   backend/build.sh             build and test
#   backend/build.sh --no-tests  build only
#   backend/build.sh gfx_slot    build, and run only the tests whose name contains this
#
# Output:  out/shaders/*.spv   out/{plain,asan}/libtb_backend.a   out/{plain,asan}/NAME_test
#
# It builds every src/*.c that exists. Every tests/NAME_test.c is a program, linked with the library and
# with tests/PART_support.c if that exists, where PART is NAME up to its first underscore. It is run as
# `NAME_test SHADER_DIR OUTPUT_DIR` on the invisible desktop of tools/offscreen, and passes if it exits with 0.
# Some use swaymsg to move and resize their window, and grim to look at the screen.
# platform_test.c and wheel_test.c are left out, since tests/platform.sh and tests/wheel.sh build them against a stub
# of the graphics. A line
# "// link: FLAGS" in a test adds linker flags.
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")"

run_tests=1
filter=""
case "${1:-}" in
    --no-tests) run_tests=0 ;;
    *) filter="${1:-}" ;;
esac

jobs=4
read -ra packages <<<"$(pkg-config --cflags sdl3 vulkan)"
read -ra libs <<<"$(pkg-config --libs sdl3 vulkan) -lm -lpthread"
warnings=(-Wall -Wextra -Werror -Wconversion -Wshadow -Wstrict-prototypes -Wmissing-prototypes)
common=(-std=c17 -g -fno-omit-frame-pointer -Iinclude -Isrc "${warnings[@]}" "${packages[@]}")

echo "== shaders"
mkdir -p out/shaders
for source in shaders/*.vert shaders/*.frag; do
    spv="out/shaders/$(basename "$source").spv"
    glslc --target-env=vulkan1.3 -O -Werror "$source" -o "$spv"
    if command -v spirv-val >/dev/null; then
        spirv-val --target-env vulkan1.3 "$spv"
    fi
done

build() { # NAME FLAGS...
    local dir="out/$1"
    shift
    echo "== $dir"
    mkdir -p "$dir/obj"
    # So that a source that is gone leaves nothing behind.
    rm -f "${dir:?}"/obj/*.o "${dir:?}"/*_test "${dir:?}"/libtb_backend.a
    printf '%s\n' src/*.c | xargs -P "$jobs" -I{} sh -c \
        'source=$1 dir=$2; shift 2; exec gcc "$@" -c "$source" -o "$dir/obj/$(basename "$source" .c).o"' \
        sh {} "$dir" "${common[@]}" "$@"
    ar rcs "$dir/libtb_backend.a" "$dir"/obj/*.o
    # The headset that tests/gfx_vr_test.c has instead of a real one.
    gcc "${common[@]}" "$@" -fPIC -shared tests/vr_runtime.c -o "$dir/vr_runtime.so" "${libs[@]}"
    local test name support link
    for test in tests/*_test.c; do
        [ -e "$test" ] && [ "$test" != tests/platform_test.c ] && [ "$test" != tests/wheel_test.c ] || continue
        name="$(basename "$test" .c)"
        support="tests/${name%%_*}_support.c"
        [ -e "$support" ] || support=""
        read -ra link <<<"$(sed -n 's|^// link: ||p' "$test" | tr '\n' ' ')"
        gcc "${common[@]}" "$@" "$test" ${support:+"$support"} -o "$dir/$name" "${link[@]}" \
            "$dir/libtb_backend.a" "${libs[@]}"
    done
}

build plain -O2
build asan -O1 -fsanitize=address,undefined -fno-sanitize-recover=all

[ "$run_tests" = 1 ] || exit 0
export UBSAN_OPTIONS="print_stacktrace=1"
export LSAN_OPTIONS="suppressions=$PWD/tests/gfx_lsan.supp:print_suppressions=0"
export VK_LOADER_DISABLE_DYNAMIC_LIBRARY_UNLOADING=1 # else a leak in the driver has no name to suppress
failed=0
for program in out/plain/*_test out/asan/*_test; do
    case "$program" in *"$filter"*) ;; *) continue ;; esac
    mkdir -p "$program.out"
    echo "== $program"
    status=0
    SDL_AUDIO_DRIVER=dummy ../tools/offscreen timeout -k 5 180 "$program" out/shaders "$program.out" >"$program.log" 2>&1 || status=$?
    if [ "$status" = 0 ]; then
        tail -n 1 "$program.log"
    else
        echo "FAILED ($status), see backend/$program.log:"
        tail -n 30 "$program.log"
        failed=1
    fi
done
exit "$failed"
