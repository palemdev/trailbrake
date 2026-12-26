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
    ("text", LOWEST),
    # The car sees a track only through the trait `Road`, and timing sees the car only as a `Snapshot`.
    ("sim/track/lab", ANY),
    ("sim/track", PLAIN),
    ("sim/timing", PLAIN),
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
    # The rules of a race. A server of people uses them too, so they know neither the opponents nor their line.
    ("sim/race", ("sim/track", "sim/car_file", *CAR, *PLAIN)),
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
    ("net/wire", ("sim/codec", "sim/fields", "sim/car_file", "sim/track", *CAR, *PLAIN)),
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
    ("game/session", ("sim", "types", "game/input", "game/wheel", "net")),
    # Which laps count, and how the present one compares. It hears of them from the session.
    ("game/laps", ("game/session", "game/store", "sim", *PLAIN)),
    # It reads a file, whose bytes come through the codec.
    ("game/model/lab", ANY),
    ("game/model", ("sim/codec", "types", *LOWEST)),
    # Any package may keep files in it, and it knows nothing of what is in them.
    ("game/store", ()),
    # What draws text and rectangles: the display and the pages share the canvas, and know nothing of each other.
    ("game/hud", ("game/canvas", "types", *LOWEST)),
    ("game/menu", ("game/canvas", "types", *LOWEST)),
    # What a setup may change is in the car's file. It has a page, and files of the player's.
    ("game/setups", ("game/menu", "game/store", "sim/car_file", "text")),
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


def is_in(package, folder):
    return folder == "" or package == folder or package.startswith(folder if folder.endswith("/") else folder + "/")


def problems(package, text, folder):
    own, allowed = next((own, allowed) for own, allowed in RULES if is_in(package, own))
    if own and not own.endswith("/"):
        allowed = (own, *allowed)
    for label in sorted(set(re.findall(r'"//([^":]*)', text))):
        if label not in (package, "visibility") and not any(is_in(label, prefix) for prefix in allowed):
            yield f"can't depend on //{label}"

    rules = re.findall(r"^(rattle_\w+)\((.*?)^\)", text, re.M | re.S)
    names = [rule for rule, _ in rules]
    for word in ("axioms", "unproved", "unproved_tests"):
        if package not in MAY_ASSUME and re.search(rf"^\s*{word} *=", text, re.M):
            yield f"can't have `{word}`"
    for rule, body in rules:
        if rule == "rattle_library" and re.search(r"\bproved *= *False", body):
            yield "a library has to be proved"
    # Rattle doesn't find tests by itself, so they would pass without being run.
    sources = [f for f in (folder / "src").rglob("*") if f.suffix in (".rs", ".rt")] if (folder / "src").is_dir() else []
    if "rattle_test" not in names and any("#[test]" in f.read_text() for f in sources):
        yield "has tests, but no rattle_test"


def main():
    top = Path(__file__).resolve().parents[1]
    listed = subprocess.run(
        ["git", "ls-files", "--cached", "--others", "--exclude-standard", "--", "BUILD.bazel", "*/BUILD.bazel"],
        cwd=top, check=True, capture_output=True, text=True,
    ).stdout.split()
    failed = False
    for name in sorted(set(listed)):
        file = top / name
        if not file.exists():
            continue
        package = str(Path(name).parent).removeprefix(".")
        text = re.sub(r"#.*", "", file.read_text())
        for problem in problems(package, text, file.parent):
            print(f"{name}: {problem}", file=sys.stderr)
            failed = True
    return failed


if __name__ == "__main__":
    sys.exit(main())
