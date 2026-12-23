#!/usr/bin/python3 -I
"""Draws the files of `ride ground CAR_FILE FOLDER` into FOLDER/*.svg, one picture for each case.

    plot.py FOLDER [FROM TO]    of these seconds, or of all
"""
import csv
import sys
from pathlib import Path

WIDTH, HEIGHT, LEFT, GAP = 1100, 190, 70, 34
WHEELS = ("fl", "fr", "rl", "rr")
COLOURS = ("#1f6fd6", "#e07b00", "#16906a", "#b0368c")
PANELS = [
    ("load of each wheel, N", [f"load_{w}" for w in WHEELS], 1, WHEELS),
    ("travel, mm", [f"travel_{w}" for w in WHEELS], 1000, WHEELS),
    ("height of the body's centre and of the ground, m", ["z", "ground"], 1, ("body", "ground")),
    ("roll to the right and nose down, deg", ["roll", "pitch"], 57.296, ("roll", "nose down")),
    ("rack force, N", ["rack"], 1, ("",)),
]


def panel(rows, top, title, names, scale, labels):
    times = [row["time"] for row in rows]
    lines = [[row[name] * scale for row in rows] for name in names]
    low, high = min(map(min, lines)), max(map(max, lines))
    high = high if high > low + 1e-9 else low + 1
    across = lambda t: LEFT + (WIDTH - LEFT - 10) * (t - times[0]) / (times[-1] - times[0])
    up = lambda v: top + HEIGHT - HEIGHT * (v - low) / (high - low)
    yield f'<text x="{LEFT}" y="{top - 8}" font-weight="bold">{title}</text>'
    yield f'<rect x="{LEFT}" y="{top}" width="{WIDTH - LEFT - 10}" height="{HEIGHT}" fill="none" stroke="#999"/>'
    for value in (low, (low + high) / 2, high):
        yield f'<text x="{LEFT - 6}" y="{up(value) + 4:.1f}" text-anchor="end">{value:.4g}</text>'
    if low < 0 < high:
        yield f'<line x1="{LEFT}" x2="{WIDTH - 10}" y1="{up(0):.1f}" y2="{up(0):.1f}" stroke="#bbb"/>'
    for i, (line, label) in enumerate(zip(lines, labels)):
        points = " ".join(f"{across(t):.1f},{up(v):.1f}" for t, v in zip(times, line))
        yield f'<polyline points="{points}" fill="none" stroke="{COLOURS[i]}" stroke-width="1.3"/>'
        yield f'<text x="{WIDTH - 260 + 62 * i}" y="{top - 8}" fill="{COLOURS[i]}">{label}</text>'
    yield f'<text x="{LEFT}" y="{top + HEIGHT + 14}">{times[0]:g} s</text>'
    yield f'<text x="{WIDTH - 10}" y="{top + HEIGHT + 14}" text-anchor="end">{times[-1]:g} s</text>'


def main():
    start, end = map(float, sys.argv[2:4]) if len(sys.argv) > 3 else (0, float("inf"))
    for file in sorted(Path(sys.argv[1]).glob("*.csv")):
        rows = [{k: float(v) for k, v in row.items()} for row in csv.DictReader(file.open())]
        rows = [row for row in rows if start <= row["time"] <= end]
        parts, top = [], GAP
        for each in PANELS:
            parts += panel(rows, top, *each)
            top += HEIGHT + 2 * GAP - 10
        body = "\n".join(parts)
        file.with_suffix(".svg").write_text(
            f'<svg xmlns="http://www.w3.org/2000/svg" width="{WIDTH}" height="{top}" font-family="sans-serif" '
            f'font-size="12"><rect width="100%" height="100%" fill="white"/>{body}</svg>\n'
        )


main()
