"""The rows of vines, where the track has its own."""
import numpy as np

KITS = ("vines",)
STANDS_IN = {"vines/*": "vines"}
LONG = 6.25  # m of a row in one shape, as in kits/vines.py
YOUNG = 0.25  # the share of pieces with a young plant
SUNK = 0.03
MOST = 54  # shapes of soil, since all groups of a track share 512
PATH = 5.5  # m behind the rail up to which there is a dry wall and the path on it, and the end posts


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


def free_rows(land):
    """The rows without the feet where another group keeps the land free, cut in two there. What is shorter than a piece is left out."""
    for feet in land.vine_rows():
        good = ~land.built[land.cell_of(feet[:, :2])] & (land.past_walls(feet[:, :2])[0] > PATH)
        cuts = np.flatnonzero(np.diff(np.concatenate([[False], good, [False]]).astype(int)))
        yield from (feet[a:b] for a, b in zip(cuts[::2], cuts[1::2]) if b - a >= 5)


def fewer(want):
    """Which of the slopes in `want` are kept, MOST at most, and for each row the one that takes its place. One after the other goes that
    leaves the smallest gaps below the ends and sides of a strip, which is much longer than it is wide."""
    slopes, which, count = np.unique(want, axis=0, return_inverse=True, return_counts=True)
    way = np.abs(slopes[:, None] - slopes[None])
    gap = (way[..., 0] * 0.03 * LONG / 2 + way[..., 1] * 0.06 * 0.6) ** 2
    kept = np.arange(len(slopes))
    while len(kept) > MOST:
        worse = [(count * gap[:, np.delete(kept, k)].min(1)).sum() for k in range(len(kept))]
        kept = np.delete(kept, int(np.argmin(worse)))
    return slopes[kept[gap[:, kept].argmin(1)]][which.ravel()]


def soil(land, pieces_of_all):
    """Ragged earth below each piece, on a plane that fits the land there."""
    xy, turn, size = (np.concatenate(one) for one in zip(*pieces_of_all))
    along, across = np.column_stack([np.cos(turn), np.sin(turn)]), np.column_stack([-np.sin(turn), np.cos(turn)])
    places = [(x, y) for x in np.linspace(-0.5, 0.5, 7) * LONG for y in (-0.5, 0.0, 0.5)]
    z = np.array([land.height(xy + along * (x * size)[:, None] + across * y) for x, y in ((np.full(len(xy), x), y) for x, y in places)])
    x, y = np.array(places).T
    i = np.clip(np.round((x @ z) / (x @ x) / size / 0.03), 0, 13).astype(int)
    j = np.clip(np.round((y @ z) / (y @ y) / 0.06), -9, 9).astype(int)
    i, j = fewer(np.column_stack([i, j])).T
    kind = np.array([land.kind(f"vines/soil_{a:02}_{b + 9:02}") for a, b in zip(i, j)])
    rows = land.rows(kind, xy, size, 0, turn, (0.9, 1.08))
    # High enough that most of it is above the land, also where that is bent.
    rows[:, 3] = np.percentile(z - x[:, None] * size * i * 0.03 - y[:, None] * j * 0.06, 65, axis=0) + 0.03
    return rows


def place(land):
    rng, out, strips = land.rng, [], []
    # Their names end in the slope, in cm for each m.
    kinds = {letter: {int(land.names[i][-2:]): i for i in land.kinds(f"vines/row_{letter}_")} for letter in "ab"}
    for feet in free_rows(land):
        xy, height, turn, slope, size = pieces(feet)
        step = np.clip(np.round(slope * 20).astype(int) * 5, 0, max(kinds["a"]))
        kind = [kinds["b" if s in kinds["b"] and rng.random() < YOUNG else "a"][s] for s in step]
        rows = land.rows(kind, xy, size, 0, turn, (0.92, 1.08))
        rows[:, 3] = height - SUNK
        out.append(rows)
        strips.append((xy, turn, size))
        way = feet[-1, :2] - feet[0, :2]
        ahead = np.arctan2(way[1], way[0])
        # Only towards the track: nobody sees the other end.
        end = feet[:1, :2] - 0.75 * way / np.hypot(*way)
        out.append(land.rows(land.kind("vines/end_post"), end, rng.uniform(0.94, 1.03, 1), 0.02, ahead + np.pi))
    return [*out, soil(land, strips)]
