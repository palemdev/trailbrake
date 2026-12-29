#!/usr/bin/python3 -I
"""Makes a track's file from its layout, checks it, estimates a lap and draws a map.

    track.py NAME [--out FOLDER]    writes content/tracks/NAME.track, and the pictures into FOLDER
    track.py [NAME] --check         changes nothing, and fails if a file isn't what its layout gives. It draws only with --out.

The layouts are in layouts/, and without a name it takes all of them. If a rule is broken, it says which and where,
writes only the pictures, and exits with 1. The pictures go to target/track/NAME unless you name a folder, which has one
folder for each track if you name none. They are SVG, and PNG too if rsvg-convert is installed.
"""
import argparse
import contextlib
import importlib
import io
import math
import os
import shutil
import subprocess
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import check
import draw
from circuit import Circuit, nearest_corner
from geometry import LEFT, RIGHT, LayoutError
from lap import CLEARANCE, KMH, Car, Lap, racing_line, read_car

TOP = Path(__file__).resolve().parents[2]
LAYOUTS = Path(__file__).resolve().parent / "layouts"
NAMES = sorted(path.stem for path in LAYOUTS.glob("*.py"))


def load(name):
    """The layout with this name."""
    if str(LAYOUTS) not in sys.path:
        sys.path.append(str(LAYOUTS))
    return importlib.import_module(name)


def car_file(name):
    return TOP / f"content/cars/{name}.car"


def laps(circuit, cars):
    """The quickest lap of each car on one of a few lines, from sharp to round ones. `cars` has them by name."""
    points, normals = [], []
    for s in circuit.stations:
        x, y, angle, _ = circuit.line.at(s)
        points.append((x, y))
        normals.append((-math.sin(angle), math.cos(angle)))
    high = [circuit.half_width(s) - CLEARANCE for s in circuit.stations]
    heights = [circuit.heights.at(s) for s in circuit.stations]
    ground = [circuit.lean(s) for s in circuit.stations], [h[1] for h in heights], [h[2] for h in heights]
    # One process for each, since they take most of the time (unless the caller already parallelizes outside).
    powers = (2.5, 3.0, 3.5, 4.0)
    workers = int(os.environ.get("TRACK_LAP_JOBS") or len(powers))
    if workers <= 1:
        tried = [laps_on_line(power, circuit.stations, points, normals, high, ground, cars) for power in powers]
    else:
        with ProcessPoolExecutor(min(workers, len(powers))) as pool:
            tried = list(pool.map(laps_on_line, powers, *([same] * len(powers) for same in (circuit.stations, points, normals, high, ground, cars))))
    return {name: min((its[name] for its in tried), key=lambda lap: lap.total) for name in cars}


def laps_on_line(power, stations, points, normals, high, ground, cars):
    """Each car's lap on the line that bends least by this power."""
    offsets = racing_line(points, normals, [-h for h in high], high, power, 8)
    places = [(p[0] + o * q[0], p[1] + o * q[1]) for p, q, o in zip(points, normals, offsets)]
    result = {name: Lap(car, stations, places, *ground) for name, car in cars.items()}
    for lap in result.values():
        lap.offsets = offsets
    return result


def longest_stretch(circuit, lap):
    """From and to in m: the longest way without braking or waiting for grip in a corner."""
    n, best = len(lap.stations), (0, 0)
    for i in range(n):
        if lap.throttle[i - 1] < 1.0 <= lap.throttle[i]:
            k = i
            # A shift cuts the throttle for a moment.
            while lap.throttle[k % n] >= 1.0 or (lap.throttle[k % n] == 0.0 and k - i < n):
                k += 1
            if k - i > best[1] - best[0]:
                best = (i, k)
    return best[0] * circuit.length / n, best[1] * circuit.length / n


def corner_rows(circuit, lap):
    """Number, name, direction, radius, angle, speed, gear and lateral acceleration."""
    rows = []
    for corner in circuit.corners:
        inside = [i for i, s in enumerate(lap.stations) if corner.start <= s <= corner.end]
        ends, turned = [], 0.0
        for _, angle in corner.arcs:
            turned += angle
            ends.append(corner.start + (corner.end - corner.start) * turned / corner.angle)
        first = corner.start
        for k, ((radius, angle), end) in enumerate(zip(corner.arcs, ends)):
            part = [i for i in inside if first <= lap.stations[i] <= end]
            first = end
            low = min(part, key=lambda i: lap.speed[i])
            most = max(abs(lap.across[i]) for i in part)
            rows.append((corner.number + k, corner.name, "right" if corner.side < 0 else "left", radius, angle,
                         corner.features["bank"], lap.speed[low] * KMH, lap.gear[low], most))
    return rows


def number(value, digits):
    """Without zeros at the end, and never -0."""
    text = f"{value:.{digits}f}"
    if "." in text:
        text = text.rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def file_text(circuit):
    """The file, and the points of the centreline as they are in it."""
    layout, line, spacing = circuit.layout, circuit.line, circuit.length / len(circuit.stations)
    out = []
    add = out.append
    slow = min(circuit.corners, key=lambda c: c.radius)
    for words in layout.HEADER.split("\n"):
        add(f"# {words}")
    add("#")
    add("# The corners, with where they begin and end, easing curves included:")
    for corner in circuit.corners:
        numbers = f"{corner.number}" if len(corner.arcs) == 1 else f"{corner.number} and {corner.number + 1}"
        radii = " then ".join(f"{radius:g}" for radius, _ in corner.arcs)
        add(f"#   {numbers:8}{corner.name:13}{corner.start:7.0f} to {corner.end:4.0f}   {'right' if corner.side < 0 else 'left ':5} by {corner.angle:3g} degrees, radius {radii}")
    add("")
    add("[track]")
    add(f"name = {layout.NAME}")
    add(f"# {layout.SECTORS}")
    add("sector_starts = " + ", ".join(number(s, 1) for s in circuit.sectors))
    add("# The car begins this far before the line.")
    add(f"start = {number(layout.START, 1)}")
    if getattr(layout, "POLE", LEFT) == RIGHT:
        add("# The first car of a race stands on the outside of the first corner.")
        add("pole = right")
    add("")
    add("[centreline]")
    add(f"# {len(circuit.stations)} points, {spacing:.4f} m apart all the way, and {circuit.length:.3f} m once round. In {slow.name}, with a radius of {slow.radius:g} m,")
    add("# a smooth curve through them stays within 1 cm of the design. The digits matter: an error of e in a point bends the")
    shake = 4 * 0.001 / round(spacing)**2 * 60**2
    add(f"# curve by 4 e / {spacing:.0f}^2, so 0.05 mm is {0.05 * shake:.2f} m/s^2 of up and down at 60 m/s, and a whole mm would be {shake:.1f}.")
    add("columns = x, y, z")
    points = []
    for s in circuit.stations:
        x, y, _, _ = line.at(s)
        words = [number(v, 4) for v in (x, y, circuit.height(s))]
        points.append(tuple(float(w) for w in words))
        add(", ".join(words))
    add("")
    add("[profile]")
    add("# The width to each side, and the lean of the surface. Corners lean inwards, and straights by 1 degree (0.0175) to the")
    add("# inside of the next corner, so that water runs off.")
    add("columns = distance, left, right, banking")
    for s, width, lean in circuit.profile.rows:
        corner = nearest_corner(circuit, s)
        where = f"  # {corner.name}, {math.degrees(abs(lean)):.1f} degrees" if circuit.is_within(s, corner.arc_start - 0.01, corner.arc_end + 0.01) else ""
        add(f"{number(s, 2)}, {number(width / 2, 3)}, {number(width / 2, 3)}, {number(lean, 5)}{where}")
    add("")
    add("[kerbs]")
    add("# Flat and wide in fast corners, higher in slow ones.")
    add("columns = from, to, side, width, height, ribs, pitch")
    for start, end, side, width, height, ribs, pitch, what in circuit.kerbs:
        shape = f"{number(width, 2)}, {number(height, 3)}, {number(ribs, 3)}, {number(pitch, 2)}"
        add(f"{number(start, 1)}, {number(end, 1)}, {side}, {shape}  # {what}")
    add("")
    add("[ground]")
    add("# Kind 0 is asphalt, 2 grass and 3 gravel. Rows with the same distances lie side by side, from the track outwards.")
    add("columns = from, to, side, kind, width")
    for start, end, side, layers in circuit.ground:
        corner = nearest_corner(circuit, start + 0.5 * ((end - start) % circuit.length))
        for a, b, _ in circuit.split((start, end, side)):
            for kind, width in layers:
                add(f"{number(a, 1)}, {number(b, 1)}, {side}, {kind}, {number(width, 1)}  # {corner.name}")
    add("")
    add("[bumps]")
    add("# Of the asphalt, which the wheels feel: 0 is as smooth as glass, and 1 a very good public road.")
    add(f"pattern = {layout.PATTERN}")
    add("columns = distance, strength")
    for s, strength in circuit.bumps:
        add(f"{number(s, 1)}, {number(strength, 2)}  # {nearest_corner(circuit, s).name}")
    add("")
    add("[walls]")
    add(f"# The rows of a side follow each other without a gap, and one goes over smoothly into the next. Where a wall comes")
    if layout.NOSES:
        add(f"# closer or goes away, their offsets differ by up to {circuit.targets.wall_step:g} m. Inside {slow.name}, one row joins those of its two")
        add("# legs, which almost meet in a point there.")
    else:
        add(f"# closer or goes away, their offsets differ by up to {circuit.targets.wall_step:g} m.")
    add("columns = from, to, side, offset, height")
    for start, end, side, offset, height in circuit.walls:
        add(f"{number(start, 2)}, {number(end, 2)}, {side}, {number(offset, 2)}, {number(height, 1)}")
    add("")
    add("[stands]")
    add("columns = from, to, side, offset, depth, height")
    for row in circuit.stands:
        for part in circuit.split(row):
            add(", ".join(number(v, 1) for v in part))
    add("")
    add("[trees]")
    add("# The density is in trees for each square metre.")
    add("columns = from, to, side, offset, depth, density")
    for row in circuit.trees:
        for part in circuit.split(row):
            add(", ".join(number(v, 3 if i == 5 else 1) for i, v in enumerate(part)))
    add("")
    add("[water]")
    add("# Pools, which are there only when it is wet: each one's middle, in m along the lap and to the left of the centreline, its")
    add("# length and width in m, and its depth in mm when it rains.")
    add("columns = at, offset, length, width, depth")
    for row in circuit.pools:
        add(", ".join(number(v, 1) for v in row))
    return "\n".join(out) + "\n", points


def corners_text(circuit):
    """What the player's AI agent hears of the corners. The game itself doesn't need them."""
    out = [f"# The corners of the {circuit.layout.NAME}, for the player's AI agent. MADE BY tools/track/track.py with the .track file: change the",
           "# layout and run the tool, not this file. Units are m and degrees. A corner is from where its easing curve begins to where that",
           "# ends, along the centreline. One with several numbers and radii gets tighter or opens on the way."]
    for number_here, corner in enumerate(circuit.corners, 1):
        numbers = range(corner.number, corner.number + len(corner.arcs))
        out += ["", f"[corner {number_here}]", f"name = {corner.name}", "numbers = " + ", ".join(map(str, numbers)),
                f"from = {number(corner.start % circuit.length, 0)}", f"to = {number(corner.end % circuit.length, 0)}",
                f"side = {'right' if corner.side < 0 else 'left'}", f"angle = {corner.angle:g}",
                "radius = " + ", ".join(f"{radius:g}" for radius, _ in corner.arcs)]
    return "\n".join(out) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("name", nargs="?", choices=NAMES, help="the layout")
    parser.add_argument("--check", action="store_true", help="compare with the file instead of writing it")
    parser.add_argument("--out", type=Path, help="the folder for the pictures")
    options = parser.parse_args()
    names = [options.name] if options.name else NAMES
    if not options.check and not options.name:
        parser.error("which track is to be written?")
    folders = [options.out if options.out and options.name else (options.out or TOP / "target/track") / name for name in names]
    if options.check and not options.out:
        folders = [None] * len(names)
    # Each track has a process of its own, and what it says comes in one piece.
    with ProcessPoolExecutor(len(names)) as pool:
        good = []
        for is_good, said in pool.map(told, names, [options.check] * len(names), folders):
            print(said, end="", flush=True)
            good.append(is_good)
    sys.exit(0 if all(good) else 1)


def told(name, is_check, folder):
    """What `make` gives, and what it says."""
    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        is_good = make(name, is_check, folder)
    return is_good, said.getvalue()


def make(name, is_check, folder):
    """Whether all is well. Without a `folder`, it draws nothing."""
    path = TOP / f"content/tracks/{name}.track"
    try:
        circuit = Circuit(load(name))
    except LayoutError as error:
        print(f"ERROR: {name}: {error}")
        return False
    errors = check.layout_errors(circuit)
    best = laps(circuit, {name: Car(read_car(car_file(name)), circuit.targets.lowest_gear) for name in circuit.targets.impact})
    ways = {}
    crashes = {car: check.run_off(circuit, lap, ways) for car, lap in best.items()}
    lap = best["roadster"]
    stretch = longest_stretch(circuit, lap)
    errors += check.driving_errors(circuit, lap, stretch[1] - stretch[0])
    for car, its in crashes.items():
        errors += check.crash_errors(circuit, its, car)

    text, points = file_text(circuit)
    fits = {kind: check.fit(circuit, points, curve(points)) for kind, curve in (("a cubic spline", check.periodic_spline), ("Catmull-Rom", check.catmull_rom))}
    for kind, (across, high, _) in fits.items():
        if max(across, high) > check.FIT:
            errors.append(f"{kind} through the points is {1000 * across:.1f} mm beside the design and {1000 * high:.1f} mm above it")

    report(circuit, lap, crashes, stretch, fits)
    if folder:
        pictures(circuit, lap, folder)
    for message in errors:
        print(f"ERROR: {message}")
    if errors:
        return False
    for path, text in ((path, text), (path.with_suffix(".corners"), corners_text(circuit))):
        if not is_check:
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(text)
            print(f"wrote {path.relative_to(TOP)}: {len(text) / 1000:.0f} kB, {text.count(chr(10))} lines")
        elif path.exists() and path.read_text() == text:
            print(f"{path.relative_to(TOP)} is what the layout gives")
        else:
            print(f"ERROR: {path.relative_to(TOP)} isn't what the layout gives. Run the tool without --check.")
            return False
    return True


def minutes(seconds):
    return f"{int(seconds // 60)}:{seconds % 60:04.1f}"


def report(circuit, lap, crashes, stretch, fits):
    layout = circuit.layout
    heights = [circuit.height(s) for s in circuit.stations]
    top = max(range(len(lap.speed)), key=lambda i: lap.speed[i])
    print(f"{layout.NAME}: {circuit.length:.0f} m, {layout.CORNER_COUNT} corners, {way_round(circuit)}, {max(heights) - min(heights):.1f} m between its lowest and highest place")
    print(f"Estimated lap {minutes(lap.total)}, on average {circuit.length / lap.total * KMH:.0f} km/h. Top speed {lap.speed[top] * KMH:.0f} km/h at {lap.stations[top]:.0f} m, in gear {lap.gear[top]}.")
    bounds = [0.0, *circuit.sectors, circuit.length]
    n = len(lap.stations)
    times = [lap.total if s >= circuit.length else lap.time[round(s / circuit.length * n)] for s in bounds]
    print("Sectors " + ", ".join(f"{b - a:.1f} s" for a, b in zip(times, times[1:])) + f". Longest flat-out stretch {stretch[1] - stretch[0]:.0f} m, from {stretch[0]:.0f} m.")
    shares = {g: sum(1 for x in lap.gear if x == g) for g in range(circuit.targets.lowest_gear, 7)}
    print("Share of the lap's length by gear: " + ", ".join(f"{g}: {100 * c / n:.0f}%" for g, c in shares.items()))
    print("\n No  Corner        Turn   Radius  Angle  Bank  Speed  Gear  Lateral")
    for no, name, side, radius, angle, bank, speed, gear, across in corner_rows(circuit, lap):
        print(f" {no:2}  {name:13} {side:5} {radius:5g} m  {angle:4g}  {bank:4g}  {speed:5.0f}  {gear:4}  {across:5.2f} g")
    print("\nBraking")
    for a, b in lap.braking_zones():
        end = nearest_corner(circuit, lap.stations[b])
        slowing = (lap.speed[a] ** 2 - lap.speed[b] ** 2) / 2 / (((b - a) % n) * circuit.length / n) / 9.81
        print(f"  {end.name:13} {lap.speed[a] * KMH:4.0f} to {lap.speed[b] * KMH:3.0f} km/h in {((b - a) % n) * circuit.length / n:3.0f} m, {slowing:.2f} g, gear {lap.gear[a]} to {lap.gear[b]}")
    print("\nThe worst that happens to a car that goes straight on, by corner")
    worst = {}
    for car, rows in crashes.items():
        for s, crash in rows:
            name = nearest_corner(circuit, s).name
            if crash and crash[2] > worst.get(name, (0, 0, 0, 0))[3]:
                worst[name] = (s, *crash, car)
    for corner in circuit.corners:
        if corner.name in worst:
            s, way, speed, hard, car = worst[corner.name]
            print(f"  {corner.name:13} from {s:4.0f} m: wall after {way:3.0f} m at {speed * KMH:3.0f} km/h, {hard * KMH:3.0f} km/h across it, in the {car}")
    print()
    for name, (across, high, longer) in fits.items():
        print(f"The file's points with {name}: at most {1000 * across:.1f} mm beside the design, {1000 * high:.1f} mm in height, and {1000 * longer:+.1f} mm in length")


def way_round(circuit):
    return "clockwise" if circuit.targets.turns < 0 else "anticlockwise"


def pictures(circuit, lap, folder):
    layout = circuit.layout
    folder.mkdir(parents=True, exist_ok=True)
    top = max(lap.speed) * KMH
    facts = [f"{circuit.length / 1000:.2f} km, {layout.CORNER_COUNT} corners, {way_round(circuit)}",
             f"Estimated lap of the roadster {minutes(lap.total)}, top speed {top:.0f} km/h"]
    images = {
        "map": draw.draw_map(circuit, lap, layout.NAME, facts),
        "lap": draw.draw_plots(circuit, lap, f"{layout.NAME}: an estimated lap of the roadster in {minutes(lap.total)}"),
    }
    convert = shutil.which("rsvg-convert")
    for name, image in images.items():
        path = folder / f"{name}.svg"
        path.write_text(image)
        if convert:
            subprocess.run([convert, "--zoom", "1.4", str(path), "-o", str(path.with_suffix(".png"))], check=True)
        print(f"drew {path.with_suffix('.png') if convert else path}")


if __name__ == "__main__":
    main()
