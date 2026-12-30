"""Whether a kit's rail, tyre wall, concrete or fence is where the track has its own one, which it stands in for.

Cars touch the track's own ones, so a new one has to have its face and its top right there.
"""
import numpy as np
from scipy.spatial import cKDTree

SAME = 0.05  # m that a face or a top may be off
SLICE, BAND = 0.5, 0.25  # each piece is looked at in slices along it, and wire in bands above each other
DEEP = 1.2  # so far behind its face a barrier may reach: tyres with a wall behind them do 1.1
POSTS = {"rails": 0.03, "fences": 0.02}  # so far the posts of the track's own ones stand above the beams or the wire
NEAR = 16  # faces that are looked at for each point
RAILS, TYRES = "rails", "tyres"


class Own:
    """The track's own ones of one sort: flat faces, each with its lower and its upper edge."""

    def __init__(self, faces, outward):
        # Corners: the lower edge from a to b, and the upper one from d to c.
        self.a, self.b, self.c, self.d = faces.transpose(1, 0, 2)
        self.outward = outward
        way = (self.b - self.a)[:, :2]
        self.long = np.maximum(np.hypot(*way.T), 1e-6)
        self.way = way / self.long[:, None]
        count = np.maximum(np.ceil(self.long / 0.5).astype(int), 1)
        self.whose = np.repeat(np.arange(len(faces)), count)
        share = (np.arange(count.sum()) - np.repeat(np.cumsum(count) - count, count) + 0.5) / count[self.whose]
        self.line = cKDTree((self.a[self.whose] + (self.b - self.a)[self.whose] * share[:, None])[:, :2])

    def near(self, p):
        """For each point and some faces near it: how far beside the face's end, behind its lower edge and above that the point is,
        and the same of the upper edge there. Infinitely far for those that aren't near."""
        away, which = self.line.query(p[:, :2], k=NEAR, distance_upper_bound=3.0)
        there = np.isfinite(away)
        f = self.whose[np.where(there, which, 0)]
        off = p[:, None, :2] - self.a[f, :2]
        s = (off * self.way[f]).sum(-1)
        within = np.clip(s, 0, self.long[f])
        beside = np.where(there, np.abs(s - within), np.inf)
        share = (within / self.long[f])[..., None]
        low, high = self.a[f] + (self.b - self.a)[f] * share, self.d[f] + (self.c - self.d)[f] * share
        out = self.outward[f]
        behind = lambda q: ((q[..., :2] - low[..., :2]) * out).sum(-1)
        return beside, behind(p[:, None]), p[:, None, 2] - low[..., 2], behind(high), high[..., 2] - low[..., 2]


def outline(three, in_bands):
    """What counts of a shape: in each slice along it its foremost, its rearmost and its highest point. As for the other checks it
    is the one for the middle distance, without bolts and the like."""
    one = three[1] or three[0] or three[2]
    place, t = one[0]["place"].astype(float), one[2].reshape(-1, 3)
    every = [place]
    # Long edges get a point in each slice.
    edges = np.unique(np.sort(np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]]), axis=1), axis=0)
    a, b = place[edges[:, 0]], place[edges[:, 1]]
    parts = np.ceil(np.abs(b - a)[:, [0, 2]].max(1) / (BAND / 2)).astype(int)
    for count in np.unique(parts[parts > 1]):
        mine = parts == count
        every += [a[mine] + (b[mine] - a[mine]) * i / count for i in range(1, count)]
    p = np.concatenate(every)
    # All as long as each other, so that a bolt over the end isn't a slice of its own.
    begin, long = p[:, 0].min(), np.ptp(p[:, 0])
    count = max(int(long / SLICE), 1)
    slices = np.clip(((p[:, 0] - begin) / max(long, 1e-6) * count).astype(int), 0, count - 1)
    bands = np.floor(p[:, 2] / BAND + 1e-6).astype(int) if in_bands else np.zeros(len(p), int)

    def first(keys, by):
        order = np.lexsort((by, *keys))
        table = np.stack(keys)[:, order]
        return p[order[np.r_[True, (np.diff(table) != 0).any(0)]]]

    return first((bands, slices), p[:, 1]), first((slices,), -p[:, 1]), first((slices,), -p[:, 2])


class Barriers:
    def __init__(self, land, shapes):
        self.land, self.shapes, self.outlines = land, shapes, {}
        faces = land.faces[:, 1:].reshape(-1, 4, 3).copy()
        is_wall = land.faces[:, 0] == 0
        middle = faces[:, :2, :2].mean(1)
        _, at = land.fine_line.query(middle)
        left = ((middle - land.fine[at, :2]) * land.fine[at, 2:4]).sum(-1) > 0
        # The way out is across the face, away from the road.
        way = faces[:, 1, :2] - faces[:, 0, :2]
        out = np.column_stack([-way[:, 1], way[:, 0]]) / np.maximum(np.hypot(*way.T), 1e-6)[:, None]
        out *= np.where((out * land.fine[at, 2:4]).sum(-1) * np.where(left, 1, -1) > 0, 1, -1)[:, None]
        faces[is_wall, 2:, 2] += land.fine[at, np.where(left, 6, 7)][is_wall, None]
        kind = np.zeros(len(faces), int)
        for row in land.scene.get("barriers", []):
            mine = (left == (row["side"] > 0)) & ((at / 10 - row["from"]) % land.length < (row["to"] - row["from"]) % land.length)
            kind[mine] = row["kind"]
        self.own = {}
        for name, mine in ((RAILS, is_wall & (kind != 2)), (TYRES, is_wall & (kind == 2)), ("fences", ~is_wall)):
            if mine.any():
                self.own[name] = Own(faces[mine], out[mine])

    def wrong(self, rows, sorts):
        for sort in sorted({one for one in sorts if one}):
            mine = np.flatnonzero(sorts == sort)
            if sort not in self.own:
                yield from ((number, 9.0, f"the track has no {sort} of its own") for number in mine)
                continue
            worst = {}
            for part, (p, whose) in enumerate(self.placed(rows, mine, sort == "fences")):
                for begin in range(0, len(p), 20_000):
                    some = slice(begin, begin + 20_000)
                    off, why = self.off(p[some], self.own[sort], part, sort)
                    for i in np.flatnonzero(off > 0):
                        number = whose[some][i]
                        if off[i] > worst.get(number, (0,))[0]:
                            worst[number] = off[i], why[i]
            yield from ((number, much, why) for number, (much, why) in worst.items())

    def placed(self, rows, mine, in_bands):
        """The foremost, the rearmost and the highest points in the world, and which row each is of."""
        found = [([], []) for _ in range(3)]
        for kind in np.unique(rows[mine, 0]).astype(int):
            if (kind, in_bands) not in self.outlines:
                self.outlines[kind, in_bands] = outline(self.shapes[kind], in_bands)
            who = mine[rows[mine, 0] == kind]
            r = rows[who]
            cos, sin = np.cos(r[:, 4])[:, None], np.sin(r[:, 4])[:, None]
            for (all_points, all_rows), p in zip(found, self.outlines[kind, in_bands]):
                x, y, z = (p[None, :, axis] * r[:, 5:6] for axis in range(3))
                all_points.append(np.stack([r[:, 1:2] + cos * x - sin * y, r[:, 2:3] + sin * x + cos * y, r[:, 3:4] + z], -1).reshape(-1, 3))
                all_rows.append(np.repeat(who, len(p)))
        return [(np.concatenate(p), np.concatenate(who)) for p, who in found]

    def off(self, p, own, part, sort):
        """How far each point is from where it should be, 0 if that is all right, and in words."""
        beside, behind, above, top_behind, top_above = own.near(p)
        # On the face's slant, which for all but wire is upright.
        share = np.clip((behind * top_behind + above * top_above) / np.maximum(top_behind**2 + top_above**2, 1e-9), 0, 1)
        if part == 0:
            level = behind - share * top_behind
            # What is below or above the face is judged by the highest points.
            gap = np.hypot(beside, np.where((above < 0) | (above > top_above), level, np.hypot(level, above - share * top_above)))
            best = gap.argmin(1)
            row = np.arange(len(p))
            off, level = gap[row, best], level[row, best]
            if sort == "fences":
                # The posts below the wire are behind it.
                lowest = np.where(np.isfinite(beside), above, np.inf)[row, np.where(np.isfinite(beside), beside + np.abs(behind), np.inf).argmin(1)]
                off = np.where(lowest < 0, 0, off)
            if sort == RAILS:
                # The drawn face is straight for up to 4 m. In bends the wall that a car touches is a little beside it, and is as good,
                # as long as there is a drawn one of this sort.
                there = np.where(np.abs(behind) < 0.5, beside, np.inf).min(1)
                off = np.minimum(off, np.maximum(np.abs(self.land.past_walls(p[:, :2], True)[0]), there))
            side = np.where(level < 0, "before", "behind")
            beyond = beside[row, best]
            words = [f"the track has no {sort} there" if not a < 1.5 else f"it goes on {c:.2f} m where the track's own {sort} have ended" if c > 0.7 * a
                     else f"its face is {a:.2f} m {b} that of the track's own {sort}" for a, b, c in zip(off, side, beyond)]
        elif part == 1:
            best = (beside + np.abs(behind)).argmin(1)
            deep = behind[np.arange(len(p)), best]
            off = np.where(np.isfinite(deep) & (deep > DEEP), deep - DEEP + SAME, 0)
            words = [f"it reaches {a:.2f} m behind the face of the track's own {sort}" for a in deep]
        else:
            gap = beside + np.maximum(np.abs(behind - top_behind) - 0.5, 0)
            # Of the two parts of a fence the upper one.
            order = gap + np.where(np.abs(top_behind) < 0.1, 1.0, 0) if sort == "fences" else gap
            best = order.argmin(1)
            row = np.arange(len(p))
            high = (above - top_above)[row, best]
            high = np.where(high > 0, np.maximum(high - POSTS.get(sort, 0), 0), high)
            off = np.where(np.isfinite(gap[row, best]), np.abs(high), 0)
            words = [f"its top is {abs(a):.2f} m {'above' if a > 0 else 'below'} that of the track's own {sort}" for a in high]
        return np.where(off > SAME, off, 0), words
