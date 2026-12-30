"""The rows of vines, where the track has its own."""
import numpy as np

KITS = ("vines",)
STANDS_IN = {"vines/*": "vines"}
LONG = 6.25  # m of a row in one shape, as in kits/vines.py
YOUNG = 0.25  # the share of pieces with a young plant
SUNK = 0.03


def pieces(feet):
    """A row cut into pieces of about LONG: the middle of each, how it is turned so that it rises along x, its slope and its size."""
    plant = np.linalg.norm(np.diff(feet[:2, :2], axis=0))
    count = max(1, round(len(feet) * plant / LONG))
    # Half a plant goes on beyond the first and the last foot.
    at = np.linspace(-0.5, len(feet) - 0.5, count + 1)
    inner = np.clip(at, 0, len(feet) - 1)
    number = np.arange(len(feet))
    z = np.interp(inner, number, feet[:, 2])
    way = (feet[-1, :2] - feet[0, :2]) / (len(feet) - 1)
    xy = feet[0, :2] + way * at[:, None]
    slope = np.diff(z) / (np.diff(inner) * plant)
    turn = np.arctan2(way[1], way[0]) + np.pi * (slope < 0)
    # A straight piece on bent land: halfway between its ends and what is below its middle.
    middle = (at[1:] + at[:-1]) / 2
    height = (z[1:] + z[:-1]) / 4 + np.interp(middle, number, feet[:, 2]) / 2
    return (xy[1:] + xy[:-1]) / 2, height, turn, np.abs(slope), np.full(count, (at[1] - at[0]) * plant / LONG)


def soil(land, feet):
    """A ragged round piece of earth below each plant, turned and tilted as the land is there."""
    rng, kinds = land.rng, np.array([[land.kind(f"vines/soil_{letter}_{steep:02}") for steep in range(0, 60, 3)] for letter in "ab"])
    xy = feet[:, :2] + rng.uniform(-0.12, 0.12, (len(feet), 2))
    rise = sum(land.slope(xy + by) for by in ((0.4, 0.4), (-0.4, -0.4), (0.4, -0.4), (-0.4, 0.4))) / 4
    steep = np.minimum(np.round(np.hypot(*rise.T) * 100 / 3).astype(int), kinds.shape[1] - 1)
    rows = land.rows(kinds[rng.integers(2, size=len(xy)), steep], xy, rng.uniform(0.95, 1.2, len(xy)), 0, np.arctan2(rise[:, 1], rise[:, 0]), (0.85, 1.1))
    # On bent land a corner would be below it. Two that lie over each other are never at the same height.
    rows[:, 3] += 0.035 + 0.012 * (np.arange(len(xy)) % 2)
    return rows


def place(land):
    rng, out = land.rng, []
    # Their names end in the slope, in cm for each m.
    kinds = {letter: {int(land.names[i][-2:]): i for i in land.kinds(f"vines/row_{letter}_")} for letter in "ab"}
    every = land.vine_rows()
    out.append(soil(land, np.concatenate(every)))
    for feet in every:
        xy, height, turn, slope, size = pieces(feet)
        step = np.clip(np.round(slope * 20).astype(int) * 5, 0, max(kinds["a"]))
        kind = [kinds["b" if s in kinds["b"] and rng.random() < YOUNG else "a"][s] for s in step]
        rows = land.rows(kind, xy, size, 0, turn, (0.92, 1.08))
        rows[:, 3] = height - SUNK
        out.append(rows)
        way = feet[-1, :2] - feet[0, :2]
        ahead = np.arctan2(way[1], way[0])
        ends = np.array([feet[0, :2], feet[-1, :2]]) + np.array([[-0.75], [0.75]]) * way / np.hypot(*way)
        out.append(land.rows(land.kind("vines/end_post"), ends, rng.uniform(0.94, 1.03, 2), 0.02, np.array([ahead + np.pi, ahead])))
    return [np.concatenate(out)]
