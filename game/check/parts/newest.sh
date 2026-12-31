# A newer version: the start screen says so to an older release and to nobody else, and opens the page with the download

# Beside a release's content is its version. Neither the real network nor the real browser may be asked: curl is a script
# here, and so is what opens the page, which SDL would do by the session bus if there were one.
export DBUS_SESSION_BUS_ADDRESS=unix:path=/nowhere PATH=$out/programs:$PATH
mkdir -p "$out/programs"
printf '%s\n' '#!/bin/sh' "echo \"\$*\" >> '$out/asked'" "cat '$out/releases.txt'" > "$out/programs/curl"
printf '%s\n' '#!/bin/sh' "echo \"\$1\" >> '$out/opened'" > "$out/programs/xdg-open"
chmod +x "$out/programs/"*
printf '%s\n' "2027-01-05 cccccccc windows linux macos" "2026-12-30 aaaaaaaa windows linux macos" > "$out/releases.txt"
touch "$out/asked" "$out/opened"
# The button is at the right of "Drive", which keeps the focus.
{ taps 3500:key:79 3700:key:40; echo "4500 quit 0 0"; } > "$out/older.hands"
cp "$out/older.hands" "$out/newest.hands"
cp "$out/older.hands" "$out/silent.hands"
cp "$out/older.hands" "$out/tests.hands"
mkdir -p "$out/players/silent"
printf '%s\n' "[driving]" "new_versions = off" > "$out/players/silent/settings.txt"
# They run beside each other.
declare -A games
for name in older newest silent tests; do
    mkdir -p "$out/$name.release"
    ln -s "$PWD/content" "$out/$name.release/content"
    commit=aaaaaaaa day=2026-12-30
    [ "$name" != newest ] || commit=cccccccc day=2027-01-05
    echo "alpha $day $commit" > "$out/$name.release/version"
    # A test version for the Mac has the name of a release, but offers all tracks.
    handed "$name" --content "$out/$name.release/content" $([ "$name" != tests ] || echo --all-tracks)
    games[$name]=$running
done
for name in older newest silent tests; do
    running=${games[$name]}
    finish "$name" 0
done
[ "$(sed -n 's/^new version: //p' "$out/older" | paste -sd ' ')" = "yes opened its page, Ok(())" ] ||
    late "an older release said: $(grep "^new version" "$out/older" | paste -sd ';')"
[ "$(cat "$out/opened")" = "https://trailbrake.gg/download.html?linux" ] || late "opened: $(paste -sd ' ' "$out/opened")"
[ "$(sed -n 's/^new version: //p' "$out/newest")" = no ] || late "the newest release said: $(grep "^new version" "$out/newest")"
! grep -q "^new version" "$out/silent" || fail "it looks for new versions though that is off"
! grep -q "^new version" "$out/tests" || fail "a test version looks for new ones"
[ "$(grep -c "https://trailbrake.gg/releases.txt$" "$out/asked")" = 2 ] || late "asked: $(paste -sd ';' "$out/asked")"
