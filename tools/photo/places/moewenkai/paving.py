"""Kerbs, gutters, drains, covers and patches in the streets of the Möwenkai, all behind the walls. The road itself has none of it.

A street here is what the race left of it: its gutter and kerb run right behind the wall, and then comes the pavement. Lanes have a gutter
down their middle.
"""
import numpy as np

from kits.paving import GUTTER, LONG, leaning

KITS = ("paving",)
KERB = 0.88  # m behind the wall, where the kerb begins and the gutter ends
# From, to, side: where a pavement runs along the wall.
STREETS = [(108, 890, -1), (930, 1505, -1), (1512, 2262, -1), (2740, 3085, -1), (236, 870, 1), (935, 1445, 1), (1512, 1845, 1), (1862, 2195, 1), (2740, 2945, 1)]
# From, to, side, m behind the wall: gutters across wide open ground.
OPEN = [(1030, 1112, -1, 9.0), (3112, 3486, -1, 5.6), (2, 100, -1, 5.6), (1880, 2060, 1, 5.0)]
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


class Way:
    """A line beside the track, and places on it so many m from its begin."""

    def __init__(self, land, start, end, side, back):
        tenth = np.arange(round(start * 10), round(end * 10) + 1) % len(land.fine)
        fine = land.fine[tenth]
        wall = np.where(fine[:, 4 if side > 0 else 5] < 90, fine[:, 4 if side > 0 else 5], np.nan)
        # A sudden step of the wall would make the kerb jump.
        away = side * fine[:, 2:4]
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


def laid(land, name, middle, way, long, deep, y=0.0, bright=(0.94, 1.06)):
    """Pieces on the ground, each leaning as the ground does. Those on uneven ground, or on something else than paving, are left out."""
    middle, way = np.asarray(middle, float).reshape(-1, 2), np.asarray(way, float).reshape(-1, 2)
    if not len(middle):
        return np.zeros((0, 8))
    back = np.column_stack([-way[:, 1], way[:, 0]])
    # Nine places below each piece: along it, and across.
    along, across = np.meshgrid([-0.48, 0, 0.48], [y - deep / 2, y, y + deep / 2])
    along, across = along.ravel() * long, across.ravel()
    spots = middle[:, None] + way[:, None] * along[None, :, None] + back[:, None] * across[None, :, None]
    flat = spots.reshape(-1, 2)
    high, paved = land.height(flat).reshape(len(middle), -1), land.is_made_of(flat, "paving").reshape(len(middle), -1).all(1)
    slope = (high * along).sum(1) / (along**2).sum()
    step = np.clip(np.round(slope * 100), -9, 9) / 100
    over = high - step[:, None] * along[None]
    good = paved & (np.ptp(over, axis=1) < BUMPY)
    # As high as its highest place asks for, or it would be below the ground there.
    foot = over.max(1) - 0.3 * np.ptp(over, axis=1)
    kinds = np.array([land.kind(leaning(name, one)) for one in step])
    rows = land.rows(kinds, middle, 1.0, 0.0, np.arctan2(way[:, 1], way[:, 0]), bright)
    rows[:, 3] = foot
    return rows[good]


def dotted(land, names, middle, way, reach):
    """Covers: level, with the middle on the ground. Where it is steep across one, there is none."""
    middle, way = np.asarray(middle, float).reshape(-1, 2), np.asarray(way, float).reshape(-1, 2)
    round_it = [land.height(middle + np.array([np.cos(q), np.sin(q)]) * reach) for q in np.arange(4) * np.pi / 2]
    rows = land.rows([land.kind("paving/" + name) for name in names], middle, 1.0, 0.0, np.arctan2(way[:, 1], way[:, 0]), (0.92, 1.08))
    rows[:, 3] = np.maximum(rows[:, 3], np.max(round_it, 0) - 0.012)
    return rows[(np.ptp(round_it, axis=0) < 0.09) & land.is_made_of(middle, "paving")]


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
        kerb = Way(land, start, end, side, KERB)
        out.append(laid(land, "edge", *kerb.pieces(LONG), LONG, GUTTER + 0.16, -0.12))

        def beside(s, back):
            point, away, _ = kerb.at(s)
            return point + away * np.reshape(back, (-1, 1)), np.column_stack([away[:, 1], -away[:, 0]])

        s = every(land, kerb.long, 24)
        out.append(dotted(land, ["drain"] * len(s), *beside(s, np.full(len(s), -GUTTER / 2)), 0.2))
        # What lies on the pavement keeps apart from what lies there already.
        taken = []

        def free(s, room):
            good = [one for one in s if all(abs(one - other) > room + theirs for other, theirs in taken)]
            taken.extend((one, room) for one in good)
            return np.array(good, float)

        for name, step, deep, room in (("wide", 85, 1.3, 1.6), ("trench", 48, 0.7, 1.6)):
            s = free(every(land, kerb.long, step), room)
            out.append(laid(land, name, *beside(s, land.rng.uniform(0.95, 1.9, len(s))), 2.6, deep, 0.0, (0.88, 1.12)))
        s = free(every(land, kerb.long, 26), 0.5)
        out.append(dotted(land, land.rng.choice(["cover_ribs", "cover_filled", "cover_square"], len(s)), *beside(s, land.rng.uniform(0.75, 1.9, len(s))), 0.35))
        s = free(every(land, kerb.long, 13), 0.2)
        out.append(dotted(land, land.rng.choice(["cap_round", "cap_oval"], len(s)), *beside(s, land.rng.uniform(0.35, 1.6, len(s))), 0.12))
    for start, end, side, back in OPEN:
        way = Way(land, start, end, side, back)
        out.append(laid(land, "runnel", *way.pieces(LONG), LONG, GUTTER))
        s = every(land, way.long, 30)
        point, away, _ = way.at(s)
        along = np.column_stack([away[:, 1], -away[:, 0]])
        out.append(dotted(land, ["drain"] * len(s), point, along, 0.2))
        s = every(land, way.long, 38)
        point, away, _ = way.at(s)
        along = np.column_stack([away[:, 1], -away[:, 0]])
        out.append(dotted(land, land.rng.choice(["cover_ribs", "cover_filled"], len(s)), point - away * land.rng.uniform(1.2, 2.6, (len(s), 1)), along, 0.35))
        out.append(laid(land, "wide", point + away * land.rng.uniform(1.5, 3.0, (len(s), 1)) + along * 6, along, 2.6, 1.3, 0.0, (0.88, 1.12)))
    for lane in land.scene["lanes"]:
        foot, along, away = land.beside(lane["at"], int(lane["side"]), KERB + 0.25)
        # Down the lane: its front is to a side there, since its gutter looks the same from both.
        far = np.arange(LONG / 2, lane["deep"] - 6, LONG)[:, None]
        out.append(laid(land, "runnel", foot + away * far, np.repeat(away[None], len(far), 0), LONG, GUTTER))
        some = np.array([7.0, 21.0, 36.0])
        some = some[some < lane["deep"] - 6][:, None]
        out.append(dotted(land, ["drain"] * len(some), foot + away * some, np.repeat(away[None], len(some), 0), 0.2))
        out.append(dotted(land, land.rng.choice(["cover_ribs", "cover_filled"], len(some)), foot + away * (some + 4) + along * 1.5, np.repeat(away[None], len(some), 0), 0.35))
    return out
