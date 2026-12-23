#!/usr/bin/python3
"""Measures what the lab has rendered: loudness, clicks and aliasing.

    check.py loud SOUND..          level, A-weighted level, peak, and the sharpest click of each file
    check.py alias LOW HIGH        compares a file with a render of the same at a much higher rate
    check.py ribs SOUND..          how evenly the blows of the drive `ribs` come, rendered with `--part tyres`

A click is a jump that the sound around it doesn't explain: the third difference of the samples, by its own usual size
in the 5 ms before and after. A sine or noise gives 3 to 6, and a step in silence gives hundreds.
"""
import csv
import sys

import numpy as np

import hear


def clicks(sound, rate):
    """How sharp each sample is against its surroundings, and where in s the sharpest is."""
    jump = np.abs(np.diff(sound, 3))
    size = int(rate * 0.005)
    total = np.concatenate([[0], np.cumsum(jump**2)])
    at = np.arange(len(jump))
    mean = lambda a, b: (total[np.clip(b, 0, len(jump))] - total[np.clip(a, 0, len(jump))]) / size
    usual = np.sqrt(np.maximum(np.minimum(mean(at - size - 20, at - 20), mean(at + 20, at + size + 20)), 1e-9))
    share = jump / (usual + 2e-4)
    return share.max(), share.argmax() / rate


def loud(paths):
    print(f"{'':>10}   level  A-weighted: median, loudest tenth, quietest tenth    peak   click")
    for path in paths:
        sound, rate = hear.read(path)
        _, _, weighted = hear.loudness(sound, rate)
        heard = weighted[weighted > -75]
        sharp, when = clicks(sound, rate)
        name = path.rsplit("/", 1)[-1].removesuffix(".wav")
        print(
            f"{name:>10}  {hear.level((sound**2).mean()):6.1f}  {np.median(heard):18.1f} {np.percentile(heard, 90):15.1f} "
            f"{np.percentile(heard, 10):15.1f} {np.abs(sound).max():7.2f} {sharp:7.1f} at {when:.2f} s"
        )


def alias(low, high):
    """Thirds of an octave of both. What folds back would lift the lower one near its top, and between the orders."""
    a, rate_a = hear.read(low)
    b, rate_b = hear.read(high)
    print("    Hz   low rate  high rate  difference")
    for f, x, y in zip(hear.THIRDS, hear.thirds(a, rate_a), thirds_of(b, rate_b)):
        print(f"{f:6.0f} {x:10.1f} {y:10.1f} {x - y:11.1f}")


def ribs(paths):
    """Of each speed: how strongly the loudness swings as often as the wheels cross ribs or twice as often, and at rates
    between, and how quiet the quietest four ribs are by the median. Two wheels share the ribs."""
    print(f"{'':>24}   km/h  ribs/s  swing at them  between  quietest")
    is_good = True
    for path in paths:
        sound, rate = hear.read(path)
        with open(path.removesuffix(".wav") + ".csv") as file:
            rows = [(float(row["s"]), float(row["kmh"]) / 3.6) for row in csv.DictReader(file)]
        seconds, speeds = np.array(rows).T
        speed = np.interp(np.arange(len(sound)) / rate, seconds, speeds)
        crossed = np.cumsum(speed) / rate / 0.45
        for part in range(4):
            cut = slice(int((4 * part + 1.0) * rate), int((4 * part + 3.9) * rate))
            loud, turns = np.abs(sound[cut]), crossed[cut]
            swing = lambda order: abs((loud * np.exp(2j * np.pi * order * turns)).mean()) / loud.mean()
            at, between = max(swing(1.0), swing(2.0)), max(swing(order) for order in (0.7, 0.85, 1.2, 1.4, 1.6, 2.3))
            four = np.floor((turns - turns[0]) / 4).astype(int)
            power = np.bincount(four, sound[cut] ** 2) / np.maximum(np.bincount(four), 1)
            quiet = np.sqrt(power[:-1].min() / np.median(power[:-1]))
            is_even = at > 0.1 and at > 3 * between and quiet > 0.5
            is_good = is_good and is_even
            name, mean = path.removesuffix(".wav")[-24:], speed[cut].mean()
            print(f"{name:>24} {3.6 * mean:6.0f} {mean / 0.45:7.1f} {at:14.2f} {between:8.2f} {quiet:9.2f}{'' if is_even else '  FAIL'}")
    return is_good


def thirds_of(sound, rate):
    frequency, power = hear.density(sound, rate, 16384 * round(rate / 48000))
    edges = lambda f: (frequency >= f * 2 ** (-1 / 6)) & (frequency < f * 2 ** (1 / 6))
    return [hear.level(power[edges(f)].sum() * frequency[1]) for f in hear.THIRDS]


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "loud":
        loud(sys.argv[2:])
    elif len(sys.argv) == 4 and sys.argv[1] == "alias":
        alias(sys.argv[2], sys.argv[3])
    elif len(sys.argv) > 2 and sys.argv[1] == "ribs":
        sys.exit(0 if ribs(sys.argv[2:]) else 1)
    else:
        sys.exit(__doc__)
