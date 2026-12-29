"""Where the plants of the sample stand: python -I tools/photo/places.py EXPORT OUT

Grass on both sides of the first two corners, and of the forest only those trees that one can see from the road. It
writes OUT/plants.places for the kinds that tools/photo/plants.py makes. It takes about 20 s.
"""

import sys
from pathlib import Path

import numpy as np

EXPORT, OUT = Path(sys.argv[1]), Path(sys.argv[2])
# The sample, in m along the lap. ground.bin has a row for each metre, and in it a point for each metre to the left.
START, END, MIDDLE = 150, 800, 120
# Trees further from the road than this stay as they are in the other qualities.
FAR = 350
# A tree counts as seen if fewer than this many stand in front of it, or if it rises above them.
HIDING = 5
# Behind the forest's edge by more than this, trees are flat: their kinds come after the six trees and four squares.
DEEP, FLAT = 14, 10

rng = np.random.default_rng(3)
ground = np.fromfile(EXPORT / "ground.bin", np.float32).reshape(1200, 241, 3).astype(float)


def forest():
    trees = np.load(EXPORT / "plants.npz")["trees"]
    trees = trees[trees[:, 0] < 7]
    middle = ground[100:900:10, MIDDLE, :2]
    trees = trees[np.linalg.norm(trees[:, None, 1:3] - middle[None], axis=2).min(1) < FAR]
    # The broadleaf trees aren't made yet: pines of their size stand for them.
    kind = np.where(trees[:, 0] == 6, 3 + rng.integers(0, 3, len(trees)), trees[:, 0])
    size = np.clip(trees[:, 5], 0.55, 2)
    return np.column_stack([kind, trees[:, 1:5], size, np.ones(len(trees)), np.zeros(len(trees))])


def lawn():
    out = []
    for d in range(START, END):
        for left in [*range(-22, -8), *range(9, 23)]:
            foot = ground[d, MIDDLE + left]
            ahead = ground[d + 1, MIDDLE + left] - foot
            out.append((6 + rng.integers(4), *foot, np.arctan2(ahead[1], ahead[0]), 1.04, 1, 0))
    return np.array(out)


def is_deep(trees):
    d = np.arange(60, 1000)
    apart = np.linalg.norm(trees[:, None, 1:3] - ground[d, MIDDLE, :2][None], axis=2)
    at, away = apart.argmin(1), apart.min(1)
    left = ground[d[at], MIDDLE + 1, :2] - ground[d[at], MIDDLE, :2]
    side = (((trees[:, 1:3] - ground[d[at], MIDDLE, :2]) * left).sum(1) > 0).astype(int)
    edge = np.full((2, len(d)), 1e9)
    np.minimum.at(edge, (side, at), away)
    edge = np.array([[row[max(0, i - 12) : i + 13].min() for i in range(len(d))] for row in edge])
    return away - edge[side, at] > DEEP


def is_seen(trees):
    size, parts = trees[:, 5], 1800
    seen = np.zeros(len(trees), bool)
    for d in range(START - 50, END + 100, 6):
        to = trees[:, 1:4] - ground[d, MIDDLE] - [0, 0, 1.2]
        away = np.hypot(to[:, 0], to[:, 1])
        angle, half = np.arctan2(to[:, 1], to[:, 0]), np.arcsin(np.clip(1.6 * size / np.maximum(away, 2), 0, 1))
        first, last = (((angle + s * half + np.pi) / (2 * np.pi) * parts).astype(int) for s in (-1, 1))
        # Trees are about 20 m high.
        top = (to[:, 2] + 20 * size) / away
        before, highest = np.zeros(parts, int), np.full(parts, -9.0)
        for i in np.argsort(away):
            if away[i] > 450:
                break
            covers = np.arange(first[i], last[i] + 1) % parts
            seen[i] |= before[covers].min() < HIDING or (top[i] > highest[covers] + 0.004).any()
            before[covers] += 1
            highest[covers] = np.maximum(highest[covers], top[i])
    return seen


trees = forest()
seen, deep = is_seen(trees), is_deep(trees)
trees[deep, 0] += FLAT
length = float((EXPORT / "groove.txt").read_text().split()[0])
plants = [[(-1, length, 0, 0, 0, 0, 0, 0)], trees[seen], lawn()]
np.concatenate(plants).astype("<f4").tofile(OUT / "plants.places")
print(f"{seen.sum()} of {len(trees)} trees, and {len(plants[2])} squares of grass")
