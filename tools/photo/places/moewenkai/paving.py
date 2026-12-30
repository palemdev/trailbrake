"""Kerbs, gutters, drains, covers and patches in the streets of the Möwenkai, all behind the walls. The road itself has none of it.

A street here is what the race left of it: behind the wall lies some of its old asphalt, then come gutter and kerb, and then the pavement. Lanes have a gutter
down their middle.
"""
import numpy as np
from scipy.ndimage import gaussian_filter1d, maximum_filter1d

from kits.paving import GUTTER, LONG, SHORT, leaning

KITS = ("paving",)
# m behind the wall, where the kerb begins and the gutter ends: where the asphalt ends, but within these
KERB = (1.15, 2.4)
# From, to, side: where a pavement runs along the wall.
STREETS = [(108, 890, -1), (930, 1505, -1), (1512, 2262, -1), (2740, 3085, -1), (236, 870, 1), (935, 1445, 1), (1512, 1845, 1), (1862, 2195, 1), (2740, 2945, 1)]
# From, to, side: where a corner of a house, a tower of the gate or a wall of a garden stands on that line.
GAPS = [(113, 122, -1), (137, 143, -1), (970, 981, -1), (971, 979, 1), (3007, 3034, -1), (3047, 3053, -1), (3065, 3074, -1)]
# From, to, side, m behind the wall: gutters across wide open ground.
OPEN = [(1030, 1112, -1, 9.0), (3112, 3486, -1, 5.6), (2, 100, -1, 5.6),
        # On the quay, over the start line
        (3296, 3592, 1, 8.0), (3380, 3592, 1, 15.0)]
# At, side, m behind the wall, and how long: gutters straight down the steep square. Before 1325 m houses stand in their way.
DOWN = [(1328, -1, 3.2, 38), (1342, -1, 3.2, 38), (1356, -1, 3.2, 38)]
# What the ground is, for the map of the land: from, to, side, m behind the wall from and to, kind. Later rows lie over earlier ones. The first
# ones reach through to the end of the paving, 63 m from the middle of the road.
FAR = 62
PAVED = [
    (3100, 105, 1, -2, FAR, "large"), (3100, 105, -1, -2, FAR, "large"), (105, 330, 1, -2, FAR, "large"),
    (105, 660, -1, 5, FAR, "small"), (330, 690, 1, 5, FAR, "small"), (660, 1862, -1, -2, FAR, "small"), (690, 1855, 1, -2, FAR, "small"),
    (1855, 2262, 1, -2, FAR, "large"), (2262, 2700, 1, -2, FAR, "large"), (2262, 2700, -1, -2, FAR, "large"), (1862, 2262, -1, 5, FAR, "small"),
    (2700, 3100, -1, 5, FAR, "small"), (2700, 2740, 1, 5, FAR, "small"), (2965, 3100, 1, 5, FAR, "small"),
    (105, 660, -1, -2, 5, "slabs"), (330, 690, 1, -2, 5, "slabs"), (1862, 2262, -1, -2, 5, "slabs"), (2700, 3100, -1, -2, 5, "slabs"),
    # From 2740 to 2965 m the sand of the beach begins 3.8 m behind the wall.
    (2700, 2740, 1, -2, 5, "slabs"), (2740, 2965, 1, -2, 3.8, "slabs"), (2965, 3100, 1, -2, 5, "slabs"),
]
SHARP = 0.2  # m, from one paving to the next
BUMPY = 0.022  # m: where the ground isn't as even as this below a piece, there is none
BENT = 0.035  # m: the same for gutters down a slope, since the ground there gets steeper within a piece


class Way:
    """A line beside the track, and places on it so many m from its begin."""

    def __init__(self, land, start, end, side, back):
        tenth = np.arange(round(start * 10), round(end * 10) + 1) % len(land.fine)
        fine = land.fine[tenth]
        wall = np.where(fine[:, 4 if side > 0 else 5] < 90, fine[:, 4 if side > 0 else 5], np.nan)
        away = side * fine[:, 2:4]
        back = np.broadcast_to(back(start, end, side) if callable(back) else back, len(wall))
        self.points = fine[:, :2] + away * (wall + back)[:, None]
        self.away = away
        steps = np.hypot(*np.diff(self.points, axis=0).T)
        self.broken = np.concatenate([[0], np.cumsum(~(steps < 0.3))])
        self.far = np.concatenate([[0], np.cumsum(np.nan_to_num(steps, nan=0.1))])
        self.long = self.far[-1]

    def at(self, s):
        i = np.clip(np.searchsorted(self.far, s), 0, len(self.points) - 1)
        return self.points[i], self.away[i], self.broken[i]

    def pieces(self, long):
        """The middles of pieces that lie end to end, and the ways along them, with the track to their front."""
        s = np.arange(0, self.long - long, long)
        (a, _, one), (b, _, other) = self.at(s), self.at(s + long)
        good = (one == other) & np.isfinite(a).all(1) & np.isfinite(b).all(1)
        a, b, away = a[good], b[good], self.at(s[good] + long / 2)[1]
        along = np.column_stack([away[:, 1], -away[:, 0]])
        way = (b - a) / np.maximum(np.hypot(*(b - a).T), 1e-6)[:, None]
        return (a + b) / 2, way * np.sign((way * along).sum(1))[:, None]


def border(land):
    """How far behind the wall the old asphalt ends, for each 10 cm of a street, as an even line that has all of the asphalt before it."""
    def of(start, end, side):
        d = np.arange(start, end + 1, 2.0)
        fine = land.fine[(np.round(d * 10).astype(int)) % len(land.fine)]
        far = np.arange(0.9, KERB[1] + 0.8, 0.1)
        spots = fine[:, None, :2] + side * fine[:, None, 2:4] * (fine[:, 4 if side > 0 else 5][:, None] + far)[..., None]
        is_road = land.is_made_of(spots.reshape(-1, 2), "asphalt").reshape(len(d), -1)
        # The last place that is asphalt with nothing else before it.
        ends = far[0] + 0.1 * np.where(is_road.all(1), is_road.shape[1], (~is_road).argmax(1))
        ends = gaussian_filter1d(maximum_filter1d(np.clip(ends, *KERB), 9), 5)
        return np.interp(np.arange(round(start * 10), round(end * 10) + 1) / 10, d, ends)
    return of


def laid(land, name, middle, way, long, deep, y=0.0, bright=(0.94, 1.06), on=("paving",), bumpy=BUMPY):
    """Pieces on the ground, each leaning as the ground does. Those on uneven ground, or on something else than `on`, are left out."""
    middle, way = np.asarray(middle, float).reshape(-1, 2), np.asarray(way, float).reshape(-1, 2)
    if not len(middle):
        return np.zeros((0, 8))
    back = np.column_stack([-way[:, 1], way[:, 0]])
    # Nine places below each piece: along it, and across.
    along, across = np.meshgrid([-0.48, 0, 0.48], [y - deep / 2, y, y + deep / 2])
    along, across = along.ravel() * long, across.ravel()
    spots = middle[:, None] + way[:, None] * along[None, :, None] + back[:, None] * across[None, :, None]
    flat = spots.reshape(-1, 2)
    high, paved = land.height(flat).reshape(len(middle), -1), land.is_made_of(flat, *on).reshape(len(middle), -1).all(1)
    names = np.broadcast_to(name, len(middle))
    kinds, step = zip(*(leaning(*one) for one in zip(names, (high * along).sum(1) / (along**2).sum())))
    kinds, step = np.array([land.kind(one) for one in kinds]), np.array(step)
    over = high - step[:, None] * along[None]
    good = paved & (np.ptp(over, axis=1) < bumpy)
    # As high as its highest place asks for, or it would be below the ground there.
    foot = over.max(1) - 0.3 * np.ptp(over, axis=1)
    rows = land.rows(kinds, middle, 1.0, 0.0, np.arctan2(way[:, 1], way[:, 0]), bright)
    rows[:, 3] = foot
    # Patches and covers lie where chance has put them, and the others on lines that have to be right.
    return rows[good] if names[0] in ("edge", "runnel") else land.fitting(rows[good])


def dotted(land, names, middle, way, on=("paving",)):
    """Covers and the like, each with a name of its own."""
    if not len(names):
        return np.zeros((0, 8))
    return laid(land, names, middle, way, max(SHORT[one][0] for one in names), max(SHORT[one][1] for one in names), 0.0, (0.92, 1.08), on)


def every(land, long, step):
    """Places along a way, about `step` m from one to the next."""
    s = np.arange(land.rng.uniform(2, step), long - 3, step)
    return s + land.rng.uniform(-0.3, 0.3, len(s)) * step


def ground(paint):
    for start, end, side, near, far, kind in PAVED:
        paint.beside(start, end, side, near, far, kind, soft=SHARP)


def place(land):
    out = []
    for start, end, side in STREETS:
        kerb = Way(land, start, end, side, border(land))
        middle, way = kerb.pieces(LONG)
        _, at, _ = land.past_walls(middle)
        good = ~np.any([(at >= a) & (at <= b) for a, b, one in GAPS if one == side] or [np.zeros(len(at), bool)], 0)
        out.append(laid(land, "edge", middle[good], way[good], LONG, GUTTER + 0.16, -0.12, on=("asphalt", "paving")))

        def beside(s, back):
            point, away, _ = kerb.at(s)
            return point + away * np.reshape(back, (-1, 1)), np.column_stack([away[:, 1], -away[:, 0]])

        s = every(land, kerb.long, 24)
        out.append(dotted(land, ["drain"] * len(s), *beside(s, np.full(len(s), -GUTTER / 2)), ("asphalt", "paving")))
        # What lies on the pavement keeps apart from what lies there already.
        taken = []

        def free(s, room):
            good = [one for one in s if all(abs(one - other) > room + theirs for other, theirs in taken)]
            taken.extend((one, room) for one in good)
            return np.array(good, float)

        for name, step, deep, room in (("wide", 85, 1.3, 1.6), ("trench", 48, 0.7, 1.6)):
            s = free(every(land, kerb.long, step), room)
            out.append(laid(land, name, *beside(s, land.rng.uniform(0.2 + deep / 2, 0.6 + deep / 2, len(s))), 2.6, deep, 0.0, (0.88, 1.12)))
        s = free(every(land, kerb.long, 26), 0.5)
        out.append(dotted(land, land.rng.choice(["cover_ribs", "cover_filled", "cover_square"], len(s)), *beside(s, land.rng.uniform(0.6, 1.5, len(s)))))
        s = free(every(land, kerb.long, 13), 0.2)
        out.append(dotted(land, land.rng.choice(["cap_round", "cap_oval"], len(s)), *beside(s, land.rng.uniform(0.3, 1.5, len(s)))))
    for start, end, side, back in OPEN:
        way = Way(land, start, end, side, back)
        out.append(laid(land, "runnel", *way.pieces(LONG), LONG, GUTTER))
        s = every(land, way.long, 30)
        point, away, _ = way.at(s)
        along = np.column_stack([away[:, 1], -away[:, 0]])
        out.append(dotted(land, ["drain"] * len(s), point, along))
        s = every(land, way.long, 38)
        point, away, _ = way.at(s)
        along = np.column_stack([away[:, 1], -away[:, 0]])
        out.append(dotted(land, land.rng.choice(["cover_ribs", "cover_filled"], len(s)), point - away * land.rng.uniform(1.2, 2.6, (len(s), 1)), along))
        out.append(laid(land, "wide", point + away * land.rng.uniform(1.5, 3.0, (len(s), 1)) + along * 6, along, 2.6, 1.3, 0.0, (0.88, 1.12)))
    downs = [(lane["at"], int(lane["side"]), KERB[1] + 0.2, lane["deep"] - 6) for lane in land.scene["lanes"]] + DOWN
    for at, side, near, deep in downs:
        foot, along, away = land.beside(at, side, near)
        # Down the lane: its front is to a side there, since its gutter looks the same from both.
        far = np.arange(LONG / 2, deep, LONG)[:, None]
        out.append(laid(land, "runnel", foot + away * far, np.repeat(away[None], len(far), 0), LONG, GUTTER, bumpy=BENT))
        some = np.array([7.0, 21.0, 36.0])
        some = some[some < deep][:, None]
        out.append(dotted(land, ["drain"] * len(some), foot + away * some, np.repeat(away[None], len(some), 0)))
        out.append(dotted(land, land.rng.choice(["cover_ribs", "cover_filled"], len(some)), foot + away * (some + 4) + along * 1.5, np.repeat(away[None], len(some), 0)))
    return out
