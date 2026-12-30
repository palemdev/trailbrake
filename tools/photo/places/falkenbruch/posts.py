"""Beside each marshals' post, behind the wall."""
import numpy as np

KITS = ("posts",)
# A shape, m along the wall and behind it, and how it is turned in degrees.
POST = [("cabinet", 5.0, 1.0, 180), ("tyres", 6.2, 1.0, 10), ("tyres", 6.9, 1.15, 80), ("block", 9.0, 1.1, 3), ("block", 10.9, 1.2, -4), ("barrel", 4.1, 1.3, 0)]


def place(land):
    # As in sites.py, after its things.
    land.dice(3, 1124277 + 305 - len(POST) * len(land.marshals), 3699205384)
    stands = []
    for d, side in land.marshals:
        for name, x, back, turn in POST:
            foot, along, _ = land.beside(d + x * side, side, back)
            stands.append((land.kind("posts/" + name), *foot, np.arctan2(along[1], along[0]) + np.radians(turn)))
    stands = np.array(stands)
    return land.rows(stands[:, 0], stands[:, 1:3], 1.0, 0.02, stands[:, 3], (0.97, 1.03))
