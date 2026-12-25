# What the scripts beside this file share. They read it with `source`, at the top of the repository.
# macOS has bash 3.2, in which an empty array counts as unset under `set -u`.

rust=1.100.1 # as for Windows
packages=(sdl3 molten-vk vulkan-headers shaderc librsvg)
# Homebrew's libraries are made for the system that they were installed on. tools/release/macos sets an older system, and
# an SDL that runs there.
MACOSX_DEPLOYMENT_TARGET=${TRAILBRAKE_MACOS:-$(sw_vers -productVersion | cut -d. -f1).0}
export MACOSX_DEPLOYMENT_TARGET

out=$PWD/target/macos
app=$out/Trailbrake.app

need_toolchain() {
    local missing= package rustc
    for package in "${packages[@]}"; do
        [ -d "$(brew --prefix)/opt/$package" ] || missing="$missing $package"
    done
    rustc=$(rustup which --toolchain "$rust" rustc 2> /dev/null) || missing="$missing rust-$rust"
    [ -z "$missing" ] || { echo "$(basename "$0"): missing:$missing. Run tools/macos/setup first." >&2; exit 1; }
    PATH=$(dirname "$rustc"):$PATH
    brew=$(brew --prefix)
}

# The crates of game/, from the lowest up, on top of those that sim/stock.sh has put into the same folder. Sets `below`
# to what a program needs to use them all.
game_crates() { # FOLDER FLAG...
    local folder=$1 library entry crate source root
    shift
    below=(-L "$folder")
    for library in "$folder"/lib*.rlib; do
        crate=$(basename "$library" .rlib)
        below+=(--extern "${crate#lib}=$library")
    done
    for entry in tb_backend:backend/tb_backend model:game/model view:game/view canvas:game/canvas hud:game/hud \
        menu:game/menu input:game/input wheel_seat:game/wheel/seat wheel_file:game/wheel/file wheel_desk:game/wheel/desk audio:game/audio session:game/session \
        store:game/store laps:game/laps settings:game/settings setups:game/setups; do
        crate=${entry%%:*} source=${entry#*:}
        root=$source/src/stock.rs
        if [ -e "$source/stock.py" ]; then
            # With the files that its tests include.
            mkdir -p "$folder/$crate"
            cp -RL "$source/src/" "$folder/$crate/"
            "$source/stock.py" "$folder/$crate"
            root=$folder/$crate/stock.rs
        fi
        [ "$crate" != session ] || tools/macos/realtime.py "$folder/session/all.rs"
        # What only the tests use isn't worth a warning here.
        rustc "$@" --edition 2024 --out-dir "$folder" -C opt-level=3 "${below[@]}" -A dead_code --crate-type rlib \
            --crate-name "$crate" "$root"
        below+=(--extern "$crate=$folder/lib$crate.rlib")
    done
}
