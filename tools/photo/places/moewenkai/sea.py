"""The quay along the Möwenkai's shores, as seen from the sea and along its edge. The boats, what stands on the quay and the beach are
other groups'.
"""
import numpy as np

KITS = ("sea",)

LONG, EDGE, RISE = 12.0, 0.9, 0.16  # as in kits/sea.py and game/scenery/src/all/sea.rs
HEIGHTS = (1.45, 1.68, 1.91, 2.14)
# Of each shore in the track's .scene file, from where to where the wall gets stones, in m along it from its point with the land on the left.
# Beyond that nobody comes near, and the quay climbs.
PARTS = ((0, -228.0, None), (1, None, -113.0), (1, 103.4, None), (2, None, 160.0))
SHORES = ((0, -38, -90), (619, 91, -42), (760, 300, 0))
# Between the two on the second shore, from 2752 to 2965 m of the track, group 25 has a slope of sand. Its rocks lie over the ends of the quay.
BEACH = (-108.0, 101.0)
SURF, SHALLOW = 10.0, 7.1  # as in kits/sea.py
# The lighthouse's foot reaches over the edge there: which shore, and from where to where.
LIGHTHOUSE = ((1, 189.0, 230.0), (2, -80.0, -44.0))
# By shore, m along it. Between the ships, with nothing before them.
STAIRS = ((0, -160.0), (0, 62.0), (0, 262.0), (1, 160.0), (2, 0.0))
LADDERS = ((0, -78.0), (0, -30.0), (0, 20.0), (0, 118.0), (0, 214.0), (0, 318.0), (0, 392.0), (1, -126.0), (1, 138.0), (2, 58.0), (2, 130.0))


class Shore:
    def __init__(self, x, y, out):
        q = np.radians(out)
        self.at, self.out = np.array([x, y], float), np.array([np.cos(q), np.sin(q)])
        self.along = np.array([-self.out[1], self.out[0]])
        # So that -y of a shape looks out to sea.
        self.turn = np.arctan2(self.out[0], -self.out[1])

    def place(self, t):
        return self.at + np.outer(np.atleast_1d(t), self.along)

    def meets(self, other):
        a = (self.at - other.at) @ other.out
        return -a / (self.along @ other.out)


def place(land):
    shores = [Shore(*row) for row in SHORES]
    rows = []

    def top(shore, t):
        """As high as the track's own edge of the quay."""
        at = shore.place(t)
        return np.maximum(land.height(at - 0.02 * shore.out), land.height(at - EDGE * shore.out)) + RISE

    def put(name, shore, t, z, bright=(0.97, 1.03)):
        at = shore.place(t)[0]
        rows.append([land.kind(f"sea/{name}"), *at, z, shore.turn, 1.0, land.rng.uniform(*bright), 0.0])

    for number, begin, end in PARTS:
        shore = shores[number]
        begin = shore.meets(shores[number - 1]) if begin is None else begin
        end = shore.meets(shores[number + 1]) if end is None else end
        # Whole pieces, and the last one lies a little over the one before.
        count = int(np.ceil((end - begin) / LONG))
        middles = np.minimum(begin + LONG * (np.arange(count) + 0.5), end - LONG / 2)
        fixed = [t for which, t in STAIRS + LADDERS if which == number]
        for i, t in enumerate(middles):
            z = top(shore, [t])[0]
            high = next((k for k, one in enumerate(HEIGHTS) if one > z - 0.29), len(HEIGHTS) - 1)
            put(f"wall_{high}{'ab'[i % 2]}", shore, t, 0.0, (0.88, 1.10))
            put(f"weed_{(i * 3 + number) % 4}", shore, t, 0.0, (0.85, 1.12))
            if not any(which == number and low < t < high for which, low, high in LIGHTHOUSE):
                put(f"coping_{(i * 5 // 2 + number) % 4}", shore, t, z)
            free = lambda at, away: all(abs(at - one) > away for one in fixed)
            if free(t - 3.0, 5.5):
                put("ring", shore, t - 3.0, z)
            if i % 3 == 1 and free(t + 2.5, 6.5):
                put(f"fender_{'ab'[i // 3 % 2]}", shore, t + 2.5, z)
    for name, places in (("stairs", STAIRS), ("ladder", LADDERS)):
        for number, t in places:
            put(name, shores[number], t, top(shores[number], [t])[0])
    # Where the beach's sand meets the water, and two low waves that break before it.
    shore = shores[1]
    for i, t in enumerate(np.arange(BEACH[0] + SURF / 2 + 3, BEACH[1] - SURF / 2 - 2, SURF)):
        put("wash", shore, t, 0.0, (0.9, 1.05))
        for line, (out, one_in) in enumerate(((10.6, 1), (14.8, 2))):
            if (i + line) % (one_in + 1):
                at = shore.place(t + land.rng.uniform(-2, 2))[0] + shore.out * (out + land.rng.uniform(-0.5, 0.5))
                rows.append([land.kind("sea/breaker"), *at, 0.0, shore.turn + land.rng.uniform(-0.04, 0.04), land.rng.uniform(0.8, 1.1), 1.0, 0.0])
    return np.array(rows)
