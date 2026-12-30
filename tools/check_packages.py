#!/usr/bin/python3 -I
"""Checks the BUILD.bazel files: what depends on what, that nothing is left unproved, and that tests are run.

    check_packages.py

docs/CONVENTIONS.md has the reasons. The first rule below whose folder fits a package is the one that counts, so a new
package under sim/ or game/ needs no change here.
"""
import re
import subprocess
import sys
from pathlib import Path

LOWEST = ("sim/elementary", "sim/math")
PLAIN = LOWEST + ("types", "text")
CAR = ("sim/aids", "sim/tyre", "sim/powertrain", "sim/chassis", "sim/sim")
ANY = ("",)
# A folder, and the folders whose packages it may use besides its own. One with a slash at its end has packages that
# may not use each other.
RULES = [
    ("sim/elementary", ()),
    ("sim/math", ("sim/elementary",)),
    ("types", LOWEST),
    ("text/json", ()),
    ("text", LOWEST),
    # What the player's AI agent and its program say to each other.
    ("agent/mcp", ("text/json",)),
    # The agent's program. It has no simulation, and the player's laps and exercises are all that it knows of the game.
    ("agent", ("text/json", "game/coach", "game/laps/head", "game/store", "sim/car_file", "sim/timing", "sim/trace", "sim/track", *PLAIN)),
    # The car sees a track only through the trait `Road`, and timing sees the car only as a `Snapshot`.
    ("sim/track/lab", ANY),
    ("sim/track", PLAIN),
    ("sim/timing", PLAIN),
    # The rules of an exercise. It sees the car as timing does, whose rule for off the track it shares.
    ("sim/exercise", ("sim/timing", *PLAIN)),
    # It is proved correct, and rests on nothing of ours.
    ("sim/codec", ()),
    # A state as bytes, for recordings and for the connection.
    ("sim/fields", ("sim/codec", *CAR, *PLAIN)),
    # A program that records and plays, for the checks.
    ("sim/replay/tool", ("sim", *PLAIN)),
    # A recording holds the text of its car file.
    ("sim/replay", ("sim/codec", "sim/fields", "sim/car_file", *CAR, *PLAIN)),
    # A program that compares paths with the drives that they were made of.
    ("sim/trace/tool", ("sim", *PLAIN)),
    # A path is what the outside sees of a car, so it doesn't know the physics.
    ("sim/trace", ("sim/codec", *PLAIN)),
    # The opponents' driver sees a car as a person does, but works out beforehand what it can do.
    ("sim/driver", (*CAR, *PLAIN)),
    # Recordings of races, which share with those of single drives how inputs are written.
    ("sim/race/tape", ("sim/race", "sim/racecraft", "sim/replay", "sim/codec", "sim/car_file", "sim/track", *CAR, *PLAIN)),
    # The judge of a race. It sees cars as plain numbers, so it knows neither the physics nor the track.
    ("sim/stewards", PLAIN),
    # The rules of a race. A server of people uses them too, so they know neither the opponents nor their line.
    ("sim/race", ("sim/stewards", "sim/track", "sim/car_file", *CAR, *PLAIN)),
    # The way of the computer's driver to where an exercise begins.
    ("sim/approach", ("sim/racecraft", "sim/driver", "sim/track", "sim/car_file", *CAR, *PLAIN)),
    ("sim/racecraft", ("sim/race", "sim/driver", "sim/track", "sim/car_file", *CAR, *PLAIN)),
    # They see the car as its control unit does, through sensors, so they can't reach what else the physics knows.
    ("sim/aids", PLAIN),
    ("sim/", (*CAR, *PLAIN)),
    # Every server drives these before it runs, to see whether its computer gives the same results.
    ("simlab/physics/drives", ("sim/car_file", "sim/timing", "sim/track", *CAR, *PLAIN)),
    # The car, driven through the wheel's own rules.
    ("simlab/wheel", ("sim", "simlab", "game/wheel", *PLAIN)),
    ("simlab", ("sim", "simlab", *PLAIN)),
    # The packets, which know no socket and no clock. Only their tests need a car and a track.
    ("net/wire", ("sim/codec", "sim/fields", "sim/car_file", "sim/timing", "sim/track", *CAR, *PLAIN)),
    # Both sides of a connection, which get the bytes and the time from outside.
    ("net/guest", ("net/wire", "sim/car_file", "sim/track", *CAR, *PLAIN)),
    ("net/host", ("net/wire", "net/guest", "sim/car_file", "sim/race", "sim/racecraft", "sim/timing", "sim/track", *CAR, *PLAIN)),
    # Sockets, which know nothing of what is in a packet.
    ("net/link", ()),
    # Scripted players, who drive as the opponents do.
    ("server/crowd", ("net/guest", "net/link", "net/wire", "simlab/garage", "sim", *PLAIN)),
    ("server", ("net/host", "net/link", "net/wire", "simlab/physics/drives", "sim", *PLAIN)),
    ("backend", ("types", *LOWEST)),
    # Tools to look at one package. They may use everything.
    ("game/view/lab", ANY),
    ("game/hud/lab", ANY),
    ("game/menu/lab", ANY),
    ("game/input/lab", ANY),
    ("game/audio/lab", ANY),
    ("game/store/lab", ANY),
    ("game/firstdrive/lab", ANY),
    # Smoke, dust and marks, from what the picture knows of each car.
    ("game/effects", ("types", *LOWEST)),
    ("game/photo", ("types", *LOWEST)),
    # The fixed places that `--looks` draws.
    ("game/sights", ("game/photo", "game/view", "types", *LOWEST)),
    ("game/view", ("game/day", "game/effects", "types", *LOWEST)),
    ("game/session", ("sim", "types", "game/input", "game/wheel", "net")),
    ("game/laps/head", ("game/store", "sim/timing", "types", "text", *LOWEST)),
    # Which laps count, and how the present one compares. It hears of them from the session.
    ("game/laps", ("game/session", "game/store", "sim", *PLAIN)),
    # What one sees of a track, which may know all that a track is made of.
    ("game/scenery", ("sim/track", "types", "text", *LOWEST)),
    # It reads a file, whose bytes come through the codec.
    ("game/model/lab", ANY),
    ("game/model", ("sim/codec", "types", *LOWEST)),
    # Any package may keep files in it, and it knows nothing of what is in them.
    ("game/store", ()),
    # What draws text and rectangles: the display, the captions and the pages share the canvas, and know nothing of each other.
    ("game/chart", ("game/canvas", "types", *LOWEST)),
    ("game/hud", ("game/canvas", "types", *LOWEST)),
    ("game/caption", ("game/canvas", "types", *LOWEST)),
    ("game/menu", ("game/canvas", "types", *LOWEST)),
    ("game/curtain", ("game/canvas", "types", *LOWEST)),
    # What the game and the player's AI agent write for each other. The agent's program has it too, so it knows no session.
    ("game/coach", ("game/store", "sim/car_file", "text", "types")),
    # What a setup may change is in the car's file. It has a page, and files of the player's.
    ("game/setups", ("game/menu", "game/store", "sim/car_file", "text")),
    # The racing line on the road, which is where the opponents drive.
    ("game/roadline", ("sim/racecraft", "sim/driver", "sim/track", "sim/car_file", "types", *LOWEST)),
    # What the game reads from files: cars and tracks as the physics, the opponents and the picture want them. Only its
    # tests need the menu.
    ("game/content", ("game/coach", "game/laps", "game/menu", "game/model", "game/photo", "game/roadline", "game/scenery", "game/session", "game/settings", "game/setups", "game/store", "game/view", "game/weekend", "sim", "types", *LOWEST)),
    # The cameras for who watches a race. Only its tests need a car.
    ("game/spectator", ("game/caption", "game/content", "game/moment", "game/scenery", "game/session", "game/view", "sim/car_file", "sim/sim", "sim/track", *PLAIN)),
    # What drivers and viewers are told, also on a server. It draws nothing: the display and the captions do.
    ("game/telling", ("game/caption", "game/coach", "game/content", "game/hud", "game/moment", "game/session", "game/settings", "game/store", "game/view", "net", "sim", "types", "text", *LOWEST)),
    # The command line, and the scripts that drive for tests.
    ("game/starting", ("game/content", "game/input", "game/session", "game/settings", "sim/track", "types", *LOWEST)),
    # What a race weekend consists of. It hears of the player's laps and says what comes next.
    ("game/weekend", ("game/hud", "game/session", "sim/race", "sim/timing", "types", *LOWEST)),
    # What a new player drives first, and what they are told. It hears of the attempts and says which start it wants.
    ("game/firstdrive", ("sim/exercise", "types", *LOWEST)),
    # Records drives and races into files, beside the car.
    ("game/recording", ("game/content", "game/laps", "game/session", "sim", "types", *LOWEST)),
    # Which exercise comes next. What it needs of the program, it says itself.
    ("game/training", ("game/coach", "game/content", "game/laps", "game/session", "game/store", "game/telling", "sim", "types", *LOWEST)),
    # What the program's pages need that doesn't know the program: the stack of open ones, the player for laps, the review and
    # what the player's AI agent has made.
    ("game/pages", ("game/canvas", "game/chart", "game/coach", "game/content", "game/hud", "game/laps", "game/menu", "game/session", "game/settings", "game/telling", "game/training", "sim/exercise", "sim/race", "sim/timing", "sim/trace", "types", *LOWEST)),
    # It has a page, a file and the player's keys, and so it uses the packages for these.
    ("game/settings", ("game/menu", "game/store", "game/input", "types", "text", *LOWEST)),
    # The screen, the sound and the devices, which know neither the physics nor the backend.
    # What a wheel pushes, and the limiter with the last word on it, which knows nothing at all.
    ("game/wheel/limit", ()),
    # Where a wheel's numbers, its force and the limiter meet.
    ("game/wheel/seat", ("game/wheel", "game/input", "types", *LOWEST)),
    # The setup of a wheel as a file.
    ("game/wheel/file", ("game/wheel", "game/input", "types", "text", *LOWEST)),
    # The setup's page, and what the game knows of the wheel.
    ("game/wheel/desk", ("game/wheel", "game/input", "game/menu", "types", *LOWEST)),
    ("game/wheel", ("types", *LOWEST)),
    ("game/", ("types", *LOWEST)),
    # The program, which puts everything together.
    ("game", ANY),
    ("spikes", ANY),
    ("", ()),
]
# The only targets that may assume anything are the game and the spike before it, which call the backend.
MAY_ASSUME = {"game", "spikes/s1"}

# The player's AI agent starts this one, and gets what it reads. It is to have nothing but the player's files.
AGENTS = ("agent", "text/json", "game/laps/head", "game/coach")
OUTSIDE = re.compile(r"\bstd\s*::\s*net\b|\bnet\s*::|\bprocess\s*::\s*(?:\{[^}]*)?Command\b|\bCommand\s*::|\bos\s*::|\bextern\b|\bremove_(?:file|dir)")
# Of these, only the program itself mustn't do any. It writes exercises, by `store.write` alone.
CHANGES = re.compile(r"\.(?:delete|rename)\s*\(|\bfs\s*::\s*(?:write|rename|copy|create\w*|hard_link|set_\w+|File|OpenOptions)|\bFile\s*::|\bOpenOptions\b")

# In a crate with this root, any function may read a clock, a file or the net. With `lib.rt` each has to say so.
MAY_HAVE_RS_ROOT = {"game/content", "game/pages", "game/recording", "game/spectator", "game/starting", "game/telling", "game/training", "spikes/s3/spring_user"}
# `#[test]`, `#[cfg(test)]` and all other ways to write something for tests alone.
TEST_CODE = re.compile(r"#!?\[\s*(?:cfg\w*\b[^\]]*\btest\b|test\s*\])|\bcfg!\([^;{]*\btest\b")
# Of the program in game/src. docs/SPLIT-GAME.md says why.
MOST_LINES = 10000
# Where stock Rust gets the crates of game/ from. All four read game/stock-crates.txt, and the last one runs their tests.
GAME_STOCK_CRATES = "game/stock-crates.txt"
STOCK_LISTS = ("tools/windows/build", "tools/release/stock-linux-inside", "tools/macos/common.sh", "tools/macos/check")


def is_in(package, folder):
    return folder == "" or package == folder or package.startswith(folder if folder.endswith("/") else folder + "/")


def problems(package, text, folder):
    own, allowed = next((own, allowed) for own, allowed in RULES if is_in(package, own))
    if own and not own.endswith("/"):
        allowed = (own, *allowed)
    # A macro from elsewhere could hide what a package depends on, so only this one may be loaded.
    labels = set(re.findall(r'"//([^"]*)"', text)) - {"tools/shards:shards.bzl"}
    for label in sorted({label.partition(":")[0] for label in labels}):
        if label not in (package, "visibility") and not any(is_in(label, prefix) for prefix in allowed):
            yield f"can't depend on //{label}"

    # On one line, or up to a bracket at the beginning of a line.
    rules = re.findall(r"^(rattle_\w+)\(([^\n]*\)$|.*?^\))", text, re.M | re.S)
    names = [rule for rule, _ in rules]
    for word in ("axioms", "unproved", "unproved_tests"):
        if package not in MAY_ASSUME and re.search(rf"^\s*{word} *=", text, re.M):
            yield f"can't have `{word}`"
    for rule, body in rules:
        if rule == "rattle_library" and re.search(r"\bproved *= *False", body):
            yield "a library has to be proved"
        if re.search(r"\bproves_on_build *= *False", body):
            yield "each build has to prove it, with its tests"
    if "rattle_library" in names and (folder / "src/lib.rs").exists() and package not in MAY_HAVE_RS_ROOT:
        yield "its root has to be lib.rt"
    if package == "game":
        yield from problems_of_program(names, folder)
        return
    # Rattle doesn't find tests by itself, so they would pass without being run.
    sources = [f for f in (folder / "src").rglob("*") if f.suffix in (".rs", ".rt")] if (folder / "src").is_dir() else []
    if not {"rattle_test", "rattle_sharded_test"} & set(names) and any("#[test]" in f.read_text() for f in sources):
        yield "has tests, but no rattle_test"
    if package in AGENTS or is_in(package, "agent"):
        for file in sources:
            code = re.sub(r"//.*", "", file.read_text())
            if "tests" not in str(file.relative_to(folder)) and (found := OUTSIDE.search(code) or (is_in(package, "agent") and CHANGES.search(code))):
                yield f"{file.relative_to(folder)} has `{found.group()}`, and the agent's program may neither connect, start, change nor delete anything"


def problems_of_program(rules, folder):
    texts = {f.relative_to(folder): f.read_text() for f in sorted((folder / "src").rglob("*")) if f.suffix in (".rs", ".rt")}
    below = "put what it tests into a package below, as game/pages, game/telling, game/spectator or game/content"
    if {"rattle_test", "rattle_sharded_test"} & set(rules):
        yield f"can't have a rattle_test: {below}"
    for name, text in texts.items():
        if TEST_CODE.search(re.sub(r"//.*", "", text)):
            yield f"{name} has code for tests, so each build would prove the whole program twice: {below}"
    lines = sum(text.count("\n") for text in texts.values())
    if lines > MOST_LINES:
        yield (
            f"src has {lines} lines, and {MOST_LINES} is the most, since its proof grows with them: "
            "put something that needs neither the backend nor `Game` into a package below"
        )


def left_out(top, libraries):
    """The crates of game/ that a list for stock Rust lacks. `sim/stock.sh` builds some of them before."""
    before = (top / "sim/stock.sh").read_text()
    shared = re.sub(r"#.*", "", (top / GAME_STOCK_CRATES).read_text())
    for name in STOCK_LISTS:
        own = re.sub(r"(?m)^\s*#.*", "", (top / name).read_text())
        if GAME_STOCK_CRATES not in own:
            yield f"{name}: doesn't read {GAME_STOCK_CRATES}"
        listed = own + "\n" + shared + ("" if name.endswith("/check") else "\n" + re.sub(r"(?m)^\s*#.*", "", before))
        for package, crate in libraries:
            if not re.search(rf"\b{crate}:{package}(?![\w/])", listed):
                yield f"{name}: lacks {crate}:{package}"


def main():
    top = Path(__file__).resolve().parents[1]
    listed = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "--", "BUILD.bazel", "*/BUILD.bazel"],
        cwd=top, check=True, capture_output=True, text=True,
    ).stdout.split()
    failed, libraries = False, []
    for name in sorted(set(listed)):
        file = top / name
        if not file.exists():
            continue
        package = str(Path(name).parent).removeprefix(".")
        text = re.sub(r"#.*", "", file.read_text())
        for problem in problems(package, text, file.parent):
            print(f"{name}: {problem}", file=sys.stderr)
            failed = True
        if package.startswith("game/"):
            libraries += [(package, crate) for crate in re.findall(r'^rattle_library\([^)]*?\bname = "(\w+)"', text, re.M)]
    for problem in left_out(top, libraries):
        print(problem, file=sys.stderr)
        failed = True
    return failed


if __name__ == "__main__":
    sys.exit(main())
