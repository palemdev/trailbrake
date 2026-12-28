# What the scripts beside this file agree on. They read it with `source`.

# The toolchain is outside the repository, so that all worktrees share it.
toolchain=${TRAILBRAKE_WEB_TOOLCHAIN:-$HOME/.local/share/trailbrake-web-toolchain}

rust=1.100.1       # as the system's rustc, which ci.sh compares with Rattle
emscripten=7.0.5   # it brings SDL 3.4.2 along, whose hash it knows
node=24.19.0       # Emscripten's own scripts need it

target=wasm32-unknown-emscripten
# If this differs from the file `installed` in the toolchain, setup has to run again.
wanted="rust $rust, emscripten $emscripten, node $node"

need_toolchain() {
    if [ "$(cat "$toolchain/installed" 2> /dev/null)" != "$wanted" ]; then
        echo "$(basename "$0"): there is no toolchain for browsers with $wanted. Run tools/web/setup first." >&2
        exit 1
    fi
    PATH=$toolchain/rust/bin:$toolchain/emscripten/emscripten:$PATH
    export EM_CONFIG=$toolchain/config EM_CACHE=$toolchain/cache
}
