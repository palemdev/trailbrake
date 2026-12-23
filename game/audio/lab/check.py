#!/usr/bin/python3
"""Measures what the lab has rendered: loudness, clicks and aliasing.

    check.py loud SOUND..          level, A-weighted level, peak, and the sharpest click of each file
    check.py alias LOW HIGH        compares a file with a render of the same at a much higher rate

A click is a jump that the sound around it doesn't explain: the third difference of the samples, by its own usual size
in the 5 ms before and after. A sine or noise gives 3 to 6, and a step in silence gives hundreds.
"""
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


def thirds_of(sound, rate):
    frequency, power = hear.density(sound, rate, 16384 * round(rate / 48000))
    edges = lambda f: (frequency >= f * 2 ** (-1 / 6)) & (frequency < f * 2 ** (1 / 6))
    return [hear.level(power[edges(f)].sum() * frequency[1]) for f in hear.THIRDS]


if __name__ == "__main__":
    if len(sys.argv) > 2 and sys.argv[1] == "loud":
        loud(sys.argv[2:])
    elif len(sys.argv) == 4 and sys.argv[1] == "alias":
        alias(sys.argv[2], sys.argv[3])
    else:
        sys.exit(__doc__)
