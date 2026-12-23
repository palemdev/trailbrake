#!/usr/bin/python3
"""Draws recordings: a spectrogram with the frequency on a linear or a logarithmic scale, and the loudness below it.

    look.py SOUND.. [--out FOLDER] [--top HZ] [--log] [--from S] [--to S]

A SOUND is a WAV file, or anything else that ffmpeg reads. Each becomes NAME.png. If the lab has written NAME.csv next
to it, the engine speed is drawn over the loudness.
"""
import argparse
from pathlib import Path

import numpy as np

import hear
from picture import Canvas, heat

WIDTH, HEIGHT, LEFT, TOP, LOUD = 1400, 520, 60, 24, 170
RANGE = 75


def nice(step):
    ten = 10 ** np.floor(np.log10(step))
    return next(ten * f for f in (1, 2, 5, 10) if ten * f >= step)


def draw(sound, rate, name, top, is_log, speeds=None, start=0.0):
    size = 8192 if is_log else 4096
    times, frequency, power = hear.spectrogram(sound, rate, size, max(1, len(sound) // WIDTH))
    level = hear.level(power)
    loudest = np.percentile(level, 99.9)
    rows = np.arange(HEIGHT)[::-1] / HEIGHT
    wanted = 30 * (top / 30) ** rows if is_log else rows * top
    columns = np.clip(np.linspace(0, len(times) - 1, WIDTH), 0, len(times) - 1).astype(int)
    picked = level[:, np.clip((wanted / frequency[1]).round().astype(int), 0, len(frequency) - 1)][columns].T
    canvas = Canvas(LEFT + WIDTH + 20, TOP + HEIGHT + LOUD + 40)
    canvas.image(LEFT, TOP, heat((picked - loudest + RANGE) / RANGE))
    canvas.text(LEFT, 6, f"{name}   0 to -{RANGE} db   loudest {loudest:.0f} db")
    ticks = [50, 100, 200, 500, 1000, 2000, 5000, 10000] if is_log else np.arange(0, top, nice(top / 10))
    for tick in ticks:
        if tick <= top:
            share = np.log(tick / 30) / np.log(top / 30) if is_log else tick / top
            y = int(TOP + HEIGHT * (1 - share))
            canvas.text(4, min(y - 4, TOP + HEIGHT - 10), f"{tick:.0f}")
            canvas.box(LEFT - 6, y, 6, 1, (0, 0, 0))
    length = len(sound) / rate
    base = TOP + HEIGHT + LOUD
    for tick in np.arange(0, length, nice(length / 12)):
        x = int(LEFT + WIDTH * tick / length)
        canvas.text(x, base + 12, f"{start + tick:g}")
        canvas.box(x, TOP + HEIGHT, 1, LOUD, (225, 225, 225))
    for step in range(0, 61, 10):
        y = TOP + HEIGHT + 10 + int((LOUD - 20) * step / 60)
        canvas.text(4, y - 4, f"-{step} db")
        canvas.box(LEFT, y, WIDTH, 1, (225, 225, 225))
    place = lambda t: LEFT + WIDTH * t / length
    height = lambda db: TOP + HEIGHT + 10 + (LOUD - 20) * np.clip(-db, 0, 60) / 60
    times, plain, weighted = hear.loudness(sound, rate)
    canvas.curve(place(times), height(plain), (40, 90, 200))
    canvas.curve(place(times), height(weighted), (210, 90, 20))
    canvas.text(LEFT + 6, base - 12, "level", (40, 90, 200))
    canvas.text(LEFT + 80, base - 12, "a-weighted", (210, 90, 20))
    if speeds is not None:
        canvas.curve(place(speeds[:, 0]), TOP + HEIGHT + LOUD - 10 - (LOUD - 20) * speeds[:, 1] / 8000, (90, 90, 90), 1)
        canvas.text(LEFT + 200, base - 12, "rpm up to 8000", (90, 90, 90))
    return canvas


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("sounds", nargs="+", type=Path)
    parser.add_argument("--out", type=Path)
    parser.add_argument("--top", type=float, default=6000)
    parser.add_argument("--log", action="store_true")
    parser.add_argument("--from", dest="start", type=float, default=0)
    parser.add_argument("--to", type=float)
    options = parser.parse_args()
    if options.out:
        options.out.mkdir(parents=True, exist_ok=True)
    for path in options.sounds:
        sound, rate = hear.read(path)
        sound = sound[int(options.start * rate) : None if options.to is None else int(options.to * rate)]
        table = path.with_suffix(".csv")
        speeds = None
        if table.exists():
            speeds = np.atleast_2d(np.genfromtxt(table, delimiter=",", skip_header=1))[:, :2]
            speeds = speeds[(speeds[:, 0] >= options.start) & (speeds[:, 0] <= options.start + len(sound) / rate)]
            speeds[:, 0] -= options.start
        out = (options.out or path.parent) / (path.stem + (".log" if options.log else "") + ".png")
        draw(sound, rate, path.stem, options.top, options.log, speeds, options.start).save(out)
        print(out)


if __name__ == "__main__":
    main()
