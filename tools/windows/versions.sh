# What the scripts beside this file agree on. They read it with `source`.

# The toolchain is outside the repository, so that all worktrees share it.
if [ "$(uname)" = Darwin ]; then
    toolchain=${TRAILBRAKE_WINDOWS_TOOLCHAIN:-$HOME/.trailbrake/windows-toolchain}
else
    toolchain=${TRAILBRAKE_WINDOWS_TOOLCHAIN:-/home/pat/Projects/windows-toolchain}
fi

rust=1.100.1       # as the system's rustc, which ci.sh compares with Rattle
llvm_mingw=20261215
sdl=3.4.22         # as the system's

target=x86_64-pc-windows-gnullvm
# If this differs from the file `installed` in the toolchain, setup has to run again.
wanted="rust $rust, llvm-mingw $llvm_mingw, SDL $sdl"

need_toolchain() {
    [ "$(cat "$toolchain/installed" 2> /dev/null)" = "$wanted" ] && return
    echo "$(basename "$0"): there is no toolchain for Windows with $wanted. Run tools/windows/setup first." >&2
    exit 1
}
