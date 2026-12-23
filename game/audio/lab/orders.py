#!/usr/bin/python3
"""Measures a recording of a four-cylinder engine by engine orders: multiples of the crankshaft's speed.

    orders.py SOUND [--from S] [--to S] [--low RPM] [--high RPM] [--step RPM]

The engine speed comes from NAME.csv if the lab has written it, and else from the sound, by the comb of orders 2, 4, 6
and 8 that has the most power between --low and --high. It prints, for each range of engine speed: the level, plain and
A-weighted, that of order 2, that of each order against it, and the thirds of an octave against the loudest one.

What `engine.rs` was tuned against are recordings of a Honda S2000 (F20C), a Lotus Elise, a Mazda MX-5, a Peugeot 106
Rallye, a Ford Escort RS2000, an Opel Calibra and a Toyota AE86 on Wikimedia Commons. At full load and 5000 to 6000 rpm,
by order 2: order 4 has -2 to -12 dB, 6 has -5 to -14, 8 has -4 to -15, 10 has -5 to -12, 12 has -11 to -20, 1 and 5 about
-20, 3 about -15. By the loudest third of an octave: about -8 dB at 1 kHz, -14 at 2 kHz, -19 at 4 kHz and -20 to -25 at
8 kHz. Off the throttle, 2 kHz has -22 to -30 dB and 4 kHz -36 to -44, and the whole is 6 to 10 dB(A) quieter.
"""
import argparse
from pathlib import Path

import numpy as np

import hear

ORDERS = [0.5, 1, 1.5, 2, 2.5, 3, 3.5, 4, 5, 6, 7, 8, 10, 12, 14, 16, 20]
SIZE = 8192


def tracked(frequency, power, low, high):
    """The crankshaft's turns per second in each frame, on a path without jumps."""
    guesses = np.arange(low / 60, high / 60, 0.1)
    smooth = np.sqrt(power)
    score = np.zeros((len(power), len(guesses)))
    for order, weight in ((2, 1), (4, 0.9), (6, 0.8), (8, 0.7), (10, 0.5), (12, 0.5)):
        for shift, part in ((0, weight), (1, -0.5 * weight), (-1, -0.5 * weight)):
            at = np.clip(np.round(guesses * (order + shift) / frequency[1]).astype(int), 0, len(frequency) - 1)
            score += part * smooth[:, at]
    score /= np.abs(score).max(1, keepdims=True) + 1e-12
    # The best path, by dynamic programming: it costs to change the speed.
    reach = 25
    total = score[0].copy()
    back = np.zeros(score.shape, int)
    for i in range(1, len(score)):
        padded = np.pad(total, reach, constant_values=-1e9)
        choices = np.stack([padded[reach + s : reach + s + len(guesses)] - 0.004 * abs(s) for s in range(-reach, reach + 1)])
        best = choices.argmax(0)
        back[i] = np.clip(np.arange(len(guesses)) + best - reach, 0, len(guesses) - 1)
        total = choices.max(0) + score[i]
    path = [int(total.argmax())]
    for i in range(len(score) - 1, 0, -1):
        path.append(back[i][path[-1]])
    return guesses[np.array(path[::-1])]


def order_levels(sound, rate, turns, times):
    """For each frame, the power near each order, and that of the frame. The sound is stretched to a steady speed."""
    clock = np.arange(len(sound)) / rate
    angle = np.cumsum(np.interp(clock, times, turns)) / rate
    per_turn = 512
    even = np.interp(np.arange(0, angle[-1], 1 / per_turn), angle, sound)
    size, step = per_turn * 16, per_turn * 4
    cut = hear.frames(even, size, step)
    window = np.hanning(size)
    power = np.abs(np.fft.rfft(cut * window, axis=1)) ** 2 * 2 / (window.sum() ** 2)
    at = lambda order: power[:, int(order * 16) - 1 : int(order * 16) + 2].sum(1) * 2 / 3
    middle = np.interp((np.arange(len(cut)) * step + size / 2) / per_turn, angle, clock)
    return middle, np.stack([at(order) for order in ORDERS], 1), power


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("sound", type=Path)
    parser.add_argument("--from", dest="start", type=float, default=0)
    parser.add_argument("--to", type=float)
    parser.add_argument("--low", type=float, default=1000)
    parser.add_argument("--high", type=float, default=8500)
    parser.add_argument("--step", type=float, default=1000)
    parser.add_argument("--short", action="store_true", help="leave out the thirds")
    options = parser.parse_args()
    sound, rate = hear.read(options.sound)
    sound = sound[int(options.start * rate) : None if options.to is None else int(options.to * rate)]
    table = options.sound.with_suffix(".csv")
    if table.exists():
        known = np.genfromtxt(table, delimiter=",", skip_header=1)[:, :2]
        times = np.arange(0, len(sound) / rate, 0.01)
        turns = np.interp(times + options.start, known[:, 0], known[:, 1]) / 60
    else:
        times, frequency, power = hear.spectrogram(sound, rate, SIZE, 1024)
        turns = tracked(frequency, power, options.low, options.high)
    middle, orders, _ = order_levels(sound, rate, np.maximum(turns, 1), times)
    speeds = np.interp(middle, times, turns) * 60
    print("rpm        s   level    A  second " + "".join(f"{o:>6g}" for o in ORDERS))
    for low in np.arange(0, 9000, options.step):
        chosen = (speeds >= low) & (speeds < low + options.step)
        if chosen.sum() < 3:
            continue
        mean = orders[chosen].mean(0)
        inside = np.interp(np.arange(len(sound)) / rate, times, turns * 60)
        part = sound[(inside >= low) & (inside < low + options.step)]
        whole = (part**2).mean()
        spectrum = hear.density(part, rate, min(8192, len(part)))
        weighted = (spectrum[1] * hear.a_weight(spectrum[0])).sum() / spectrum[1].sum()
        # Of all orders up to 20 in steps of a half.
        line = " ".join(f"{v:5.0f}" for v in hear.level(mean) - hear.level(mean[3]))
        print(f"{low:4.0f}+ {len(part) / rate:6.1f}  {hear.level(whole):6.1f} {hear.level(whole * weighted):5.1f} {hear.level(mean[3]):7.1f} {line}")
        if options.short:
            continue
        bands = hear.thirds(part, rate) if len(part) > 20000 else None
        if bands is not None:
            peak = bands.max()
            print("      thirds " + " ".join(f"{f:.0f}:{b - peak:.0f}" for f, b in zip(hear.THIRDS, bands)))


if __name__ == "__main__":
    main()
