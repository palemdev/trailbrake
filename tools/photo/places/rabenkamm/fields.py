"""The farmland around the Rabenkamm: fields, and the hedges, fences, gates, bales and woods between them.

`FieldMap` is the one source for both: `ground` paints what the land looks like, and `place` puts hedges and
all else on the borders of the same fields. Inside the lap and around the valley, meadows lie between lines of the same height, as
a farmer would mow them. On the level land outside are strips of crops, cut in two again and again on a grid that is bent smoothly.
"""
import runpy
from pathlib import Path

import numpy as np
from scipy.ndimage import gaussian_filter, gaussian_filter1d, map_coordinates
from scipy.spatial import cKDTree

# Of the trees' kit only the firs, which the track's woods have too: its other trees would bring sheets that nobody else needs.
KITS = ("fields", "slopes", "trees")

# The middle of the map in land.py.
MIDDLE = np.array([100.0, 520.0])
# What a field is, meadow to lane, and its colour in linear light, by colours.txt. The ground's scans give the structure.
MEADOW, MOWN, DRY, STUBBLE, PLOUGHED, GREEN, RIPE, WOOD, LANE_KIND = range(9)
COLOURS = np.array([(0.116, 0.115, 0.038), (0.110, 0.118, 0.037), (0.136, 0.124, 0.049), (0.300, 0.230, 0.118), (0.135, 0.098, 0.062),
                    (0.094, 0.114, 0.031), (0.300, 0.232, 0.108), (0.040, 0.046, 0.018), (0.215, 0.170, 0.108)])
# The ground that each is painted with.
SHEETS = ("meadow", "meadow", "meadow", "straw", "ploughed", "crop", "straw", "meadow", "ploughed")
OUTSIDE = np.array([0.40, 0.17, 0.12, 0.10, 0.025, 0.10, 0.075, 0.01])
INSIDE = np.array([0.50, 0.17, 0.33])
VERGE = 16.0  # behind the walls no field begins before this

# The valley's lowest place, and the heights of the lines around it between two meadows.
VALLEY, LINES = np.array([-110.0, 900.0]), (-15.0, -8.0, -1.5, 7.0, 16.0, 26.0, 36.0)
# For other groups: the village and the waterfall, and the stream. Nothing of ours stands in these boxes, nor this near to the stream.
KEPT = [(-240, -35, 392, 565), (-80, 55, 260, 355)]
STREAM = np.array([(-75, 310), (-66, 352), (-32, 388), (-12, 440), (-15, 480), (-30, 560), (-28, 600), (-40, 640), (-62, 735)], float)
# The viaduct: from, to, and how far off it we keep. The embankments at its ends are wider, and so is the mound.
VIADUCT = [((-173, 605), (215, 650), 8), ((-242, 597), (-173, 605), 22), ((215, 650), (313, 661), 22), ((313, 661), (408, 672), 36)]
# Lanes: from the village past the stream's culvert and up the slope that one sees from the ridge, with one to a gate at the track.
LANES = [np.array(line, float) for line in ([(-140, 566), (-152, 640), (-118, 706), (-60, 748), (60, 742), (190, 716), (300, 728), (430, 722), (500, 650), (490, 520), (470, 400)],
                                            [(190, 716), (240, 770), (262, 815)], [(430, 722), (500, 745), (575, 742)])]
LANE = 3.0  # m wide
# Orchards: their middle, how far they go to both sides, and how they are turned in degrees.
ORCHARDS = [((60, 480), 45, 34, 20), ((-300, 560), 30, 40, 65), ((330, 520), 42, 30, 128)]
# What particular fields are, by a place in them. On the slope that one sees from the ridge: raked hay, bales, and one yellow field.
CHOSEN = [((290, 560), MOWN), ((420, 640), MEADOW), ((560, 660), RIPE), ((180, 420), MOWN), ((60, 660), MOWN), ((230, 720), MEADOW),
          # In sight of 1300, 1900 and 2000 m: one yellow, one dark and one fresh green each, and nothing pale behind the boards at 2000 m.
          ((85, 980), GREEN), ((125, 920), PLOUGHED), ((95, 1100), RIPE), ((-290, 995), RIPE), ((-97, 660), GREEN), ((-175, 589), PLOUGHED),
          ((605, 926), GREEN), ((713, 925), PLOUGHED), ((724, 1018), RIPE)]
HAY = [(290, 560), (-420, 700)]  # the meadows with raked hay
# Stretches of the track, by its side, that others hold up to so far behind the wall: the farm, and the viaduct.
HELD = [(895, 995, -1, 58), (3095, 3255, 1, 130), (3095, 3255, -1, 130)]


class FieldMap:
    def __init__(self, land):
        self.land, self.rng = land, np.random.default_rng(1200)
        self.waves = [(self.rng.uniform(-1, 1, 2) / size, self.rng.uniform(0, 6.28, 2), much) for size, much in ((420, 55), (300, 32), (120, 7), (70, 3.0))]
        self.loop = land.middle[::4]
        self.heights()
        # Each field: its outline, kind, colour and the way of its rows. Each border: its line, and the fields beside it.
        self.outlines, self.kinds, self.ways, self.borders, self.is_inside = [], [], [], [], []
        self.used = None
        self.strips()
        self.meadows()
        for xy, kind in CHOSEN:
            number, xy = self.meadow_at([xy])[0][0], np.array([xy], float)
            if not self.has_meadows(xy)[0]:
                number = next(i for i, outline in enumerate(self.outlines) if not self.is_inside[i] and in_outline(outline, xy)[0])
            self.kinds[number] = kind
        self.kinds, self.is_inside = np.array(self.kinds), np.array(self.is_inside)
        self.bright = self.rng.uniform(0.86, 1.14, len(self.kinds))
        self.warm = self.rng.uniform(-1, 1, len(self.kinds))

    def heights(self):
        """The hills, smoothly, each 10 m."""
        self.low = np.array([-1000.0, -500.0])
        x, y = np.meshgrid(self.low[0] + np.arange(220) * 10, self.low[1] + np.arange(200) * 10, indexing="ij")
        self.hills = gaussian_filter(self.land.height(np.column_stack([x.ravel(), y.ravel()])).reshape(x.shape), 2.5)
        self.steep = np.hypot(*np.gradient(self.hills, 10.0))

    def of_hills(self, grid, xy):
        return map_coordinates(grid, (np.asarray(xy, float).reshape(-1, 2) - self.low).T / 10, order=1, mode="nearest")

    # ---- Level land: strips

    def out(self, u, turn=np.radians(14)):
        """From the bent grid into the world."""
        u = np.asarray(u, float)
        c, s = np.cos(turn), np.sin(turn)
        p = np.stack([u[..., 0] * c - u[..., 1] * s, u[..., 0] * s + u[..., 1] * c], -1)
        return p + sum(much * np.stack([np.sin(p @ way + at[0]), np.cos(p @ way * 0.9 + at[1])], -1) for way, at, much in self.waves) + MIDDLE

    def line(self, a, b, step=12.0):
        """A border from one place of the grid to another, in the world."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        n = max(2, int(np.ceil(np.linalg.norm(b - a) / step)) + 1)
        return self.out(a + (b - a) * np.linspace(0, 1, n)[:, None])

    def split(self, box, wide, found):
        """Large pieces first, and then each into strips beside each other, of a width and a way of its own."""
        x0, y0, x1, y1 = box
        w, h = x1 - x0, y1 - y0
        if w * h < wide or min(w, h) < 170:
            across = w > h
            if self.rng.random() < 0.25:
                across = not across
            at, end = (x0, x1) if across else (y0, y1)
            while at < end - 1:
                step = self.rng.choice([46, 62, 80, 110, 160]) * self.rng.uniform(0.85, 1.2)
                to = end if at + 1.5 * step > end else at + step
                found.append((at, y0, to, y1) if across else (x0, at, x1, to))
                at = to
            return
        share = self.rng.uniform(0.36, 0.64)
        across = w > h * self.rng.uniform(0.75, 1.3)
        for a, b in ((0, share), (share, 1)):
            self.split((x0 + w * a, y0, x0 + w * b, y1) if across else (x0, y0 + h * a, x1, y0 + h * b), wide, found)

    def strips(self):
        f = []
        self.split((-2700.0, -2700.0, 2700.0, 2700.0), 85000, f)
        f = np.array(f)
        middle, land = self.out((f[:, :2] + f[:, 2:]) / 2), self.land
        kinds = self.rng.choice(len(OUTSIDE), len(f), p=OUTSIDE)
        back = land.past_walls(middle, False)[0]
        clump = np.sin(middle[:, 0] / 260 + 1.0) + np.sin(middle[:, 1] / 210 + 2.2) + np.sin((middle[:, 0] + middle[:, 1]) / 330)
        kinds[(clump > 1.7) & (back > 300)] = WOOD
        kinds[(kinds == WOOD) & (back < 220)] = MEADOW
        near = ((middle > self.low + 50) & (middle < self.low + (2100, 1900))).all(1)
        grassy = near & (self.of_hills(self.steep, middle) > 0.035)
        kinds[grassy] = self.rng.choice(3, grassy.sum(), p=INSIDE)
        touches = lambda i: np.flatnonzero((f[:, 0] <= f[i, 2] + 1) & (f[:, 2] >= f[i, 0] - 1) & (f[:, 1] <= f[i, 3] + 1) & (f[:, 3] >= f[i, 1] - 1))
        for i in range(len(f)):
            if kinds[i] in (STUBBLE, PLOUGHED, GREEN, RIPE) and (kinds[touches(i)] == kinds[i]).sum() > 1:
                kinds[i] = self.rng.choice((MEADOW, MOWN, DRY))
        for i, (x0, y0, x1, y1) in enumerate(f):
            sides = [self.line(a, b) for a, b in (((x0, y0), (x1, y0)), ((x1, y0), (x1, y1)), ((x1, y1), (x0, y1)), ((x0, y1), (x0, y0)))]
            self.outlines.append(np.concatenate([side[:-1] for side in sides]))
            long = sides[0] if x1 - x0 > y1 - y0 else sides[1]
            self.ways.append(np.arctan2(*(long[-1] - long[0])[::-1]) % np.pi)
            self.is_inside.append(False)
        self.kinds += list(kinds)
        for axis in (0, 1):
            other = 1 - axis
            for i in range(len(f)):
                for j in np.flatnonzero(np.abs(f[:, axis] - f[i, axis + 2]) < 1e-6):
                    low, high = max(f[i, other], f[j, other]), min(f[i, other + 2], f[j, other + 2])
                    if high - low > 20:
                        ends = np.zeros((2, 2))
                        ends[:, axis], ends[:, other] = f[i, axis + 2], (low, high)
                        self.borders.append((self.line(*ends), i, j))

    # ---- The valley and the infield: meadows between lines of the same height

    def meadows(self):
        q = np.arange(720) / 720 * 2 * np.pi
        way = np.column_stack([np.cos(q), np.sin(q)])
        r = np.arange(0, 1300, 5.0)
        z = self.of_hills(self.hills, (VALLEY + way[:, None] * r[:, None]).reshape(-1, 2)).reshape(720, -1)
        rings = [np.zeros(720)]
        for number, height in enumerate(LINES):
            above = z >= height
            at = np.where(above.any(1), above.argmax(1) * 5.0, 1300.0)
            at = np.clip(at, rings[-1] + 80, rings[-1] + 210)
            rings.append(gaussian_filter1d(at, 14, mode="wrap") + 7 * np.sin(q * (5 + number) + number))
        self.rings = np.array(rings + [np.full(720, 1500.0)])
        first, self.cuts = len(self.kinds), []
        for k in range(len(self.rings) - 1):
            inner, outer = self.rings[k], np.minimum(self.rings[k + 1], self.rings[k] + 420)
            # A cut goes straight up the slope, each 120 to 260 m.
            cuts, at = [], self.rng.uniform(0, 0.8)
            begin = at
            while at < begin + 2 * np.pi - 0.05:
                cuts.append(at)
                middle = np.interp(at, q, (inner + outer) / 2, period=2 * np.pi)
                at += self.rng.uniform(130, 270) / max(middle, 90)
            cuts.append(begin + 2 * np.pi)
            self.cuts.append((begin, np.array(cuts), len(self.kinds)))
            for a, b in zip(cuts[:-1], cuts[1:]):
                turn = np.linspace(a, b, max(3, int((b - a) * outer.mean() / 12)))
                on = lambda ring: VALLEY + np.column_stack([np.cos(turn), np.sin(turn)]) * np.interp(turn, q, ring, period=2 * np.pi)[:, None]
                low, high = on(inner), on(outer)
                self.outlines.append(np.concatenate([low, high[::-1]]) if k else np.concatenate([[VALLEY], high]))
                before = self.kinds[-1] if len(self.kinds) > first else -1
                self.kinds.append(self.rng.choice([kind for kind in (MEADOW, MOWN, DRY) if kind != before or kind == MEADOW]))
                along = high[-1] - high[0]
                self.ways.append(np.arctan2(along[1], along[0]) % np.pi)
                self.is_inside.append(True)
                number = len(self.kinds) - 1
                if k < len(self.rings) - 2:
                    self.borders.append((high, number, -1))
                if k:
                    n = max(3, int(np.linalg.norm(high[0] - low[0]) / 12))
                    wave = 5 * np.sin(np.linspace(0, np.pi * 2, n))[:, None] * np.array([-np.sin(a), np.cos(a)])
                    self.borders.append((low[0] + (high[0] - low[0]) * np.linspace(0, 1, n)[:, None] + wave, number, -1))

    def in_lap(self, xy):
        """Whether places are inside the lap."""
        xy, a = np.asarray(xy, float).reshape(-1, 2), self.loop
        b = np.roll(a, -1, 0)
        out = np.zeros(len(xy), bool)
        for part in np.array_split(np.arange(len(xy)), len(xy) // 4000 + 1):
            p = xy[part, None]
            crosses = (a[:, 1] > p[..., 1]) != (b[:, 1] > p[..., 1])
            with np.errstate(divide="ignore", invalid="ignore"):
                out[part] = (crosses & (p[..., 0] < a[:, 0] + (p[..., 1] - a[:, 1]) * (b[:, 0] - a[:, 0]) / (b[:, 1] - a[:, 1]))).sum(1) % 2 == 1
        return out

    def meadow_at(self, xy):
        """The number of the meadow at each place, and whether it is in the lap or on the valley's slope north of it."""
        xy = np.asarray(xy, float).reshape(-1, 2)
        way = xy - VALLEY
        q, turn = np.arange(720) / 720 * 2 * np.pi, np.arctan2(way[:, 1], way[:, 0]) % (2 * np.pi)
        rings = np.array([np.interp(turn, q, ring, period=2 * np.pi) for ring in self.rings])
        r = np.hypot(*way.T)
        level = np.clip((r >= rings).sum(0) - 1, 0, len(self.cuts) - 1)
        out = np.zeros(len(xy), int)
        for k, (begin, cuts, number) in enumerate(self.cuts):
            mine = level == k
            at = (turn[mine] - begin) % (2 * np.pi) + begin
            out[mine] = number + np.clip(np.searchsorted(cuts, at, "right") - 1, 0, len(cuts) - 2)
        return out, self.in_lap(xy) | ((r < rings[3]) & (way[:, 1] > -60))

    def has_meadows(self, xy):
        """Where the meadows of the valley are, and not the strips. Each is whole, also where the track goes through it."""
        if self.used is None:
            x, y = np.meshgrid(np.arange(-700, 900, 9.0), np.arange(-60, 1300, 9.0))
            number, good = self.meadow_at(np.column_stack([x.ravel(), y.ravel()]))
            self.used = np.bincount(number[good], minlength=len(self.kinds)) > 6
        r = np.hypot(*(np.asarray(xy, float).reshape(-1, 2) - VALLEY).T)
        return self.used[self.meadow_at(xy)[0]] & (r < 1150)

    # ---- What the ground looks like

    def colour(self, i):
        """Each field a little different, the greens calmly."""
        c = COLOURS[self.kinds[i]] * self.bright[i]
        return c * (1 + 0.07 * self.warm[i], 1, 1 - 0.07 * self.warm[i])

    def paint(self, paint):
        """All fields, strips first and the meadows over them. `paint` is the one of `ground`, or another that has its calls."""
        middles = np.array([outline.mean(0) for outline in self.outlines])
        back = self.land.past_walls(middles, False)[0]
        self.has_meadows(VALLEY)
        for i, outline in enumerate(self.outlines):
            kind = self.kinds[i]
            if self.is_inside[i] and not self.used[i]:
                continue
            colour, way = self.colour(i), np.degrees(self.ways[i])
            paint.area(outline, SHEETS[kind], soft=1.5, colour=tuple(colour), way=way)
            # The mower went there and back, and tractors keep to their lanes in a crop.
            if back[i] < 420 and kind in (MOWN, GREEN, RIPE):
                apart, wide, much = (18.0, 9.0, 1.13) if kind == MOWN else (24.0, 2.4, 0.72)
                for line in lines_in(outline, self.ways[i], apart):
                    paint.line(line, wide, SHEETS[kind], soft=1.0, colour=tuple(colour * much), way=way)
        # Rough grass where two fields meet.
        for line, i, j in self.borders:
            if self.land.past_walls(line[len(line) // 2][None], False)[0][0] < 700 and (not self.is_inside[i] or self.used[i]):
                there = self.has_meadows(line) == self.is_inside[i]
                if there.sum() > 3:
                    paint.line(line[there], 3.0, "meadow", soft=1.5, colour=tuple(COLOURS[DRY] * 0.78))
        for line in LANES:
            paint.line(smooth(line), LANE, "ploughed", soft=0.8, colour=tuple(COLOURS[LANE_KIND]))
        for d, side, away, _ in TROUGHS:
            # Trodden bare.
            foot = self.land.beside(d, side, away)[0]
            q = np.arange(14) / 14 * 2 * np.pi
            r = 3.4 + 0.9 * np.sin(3 * q + d) + 0.4 * np.sin(5 * q)
            paint.area(foot + np.column_stack([r * np.cos(q), r * np.sin(q)]), "ploughed", soft=2.0, much=0.8)
        # Between the walls stays the track's own lawn.
        steps = np.arange(0, self.land.length, 6.0)
        left, right = (np.array([self.land.beside(d, side, 0.3)[0] for d in steps]) for side in (1, -1))
        for i in range(len(steps)):
            j = (i + 1) % len(steps)
            paint.area([left[i], left[j], right[j], right[i]], None, soft=0.0)

    def without_grass(self):
        """Where on the land's grid no meadow may grow: on crops and stubble, where it is mown, and on the lanes."""
        land = self.land
        at = np.flatnonzero((land.behind > 6).ravel())
        xy = land.grid.reshape(-1, 2)[at]
        is_in, out = self.has_meadows(xy), np.zeros(len(xy), bool)
        for i, outline in enumerate(self.outlines):
            if self.kinds[i] in (STUBBLE, PLOUGHED, GREEN, RIPE, MOWN):
                near = np.flatnonzero((is_in == bool(self.is_inside[i])) & (xy >= outline.min(0)).all(1) & (xy <= outline.max(0)).all(1))
                if len(near):
                    out[near] |= in_outline(outline, xy[near])
        for line in LANES:
            out |= cKDTree(smooth(line, 1.0)).query(xy)[0] < LANE / 2 + 0.6
        found = np.zeros(land.behind.size, bool)
        found[at] = out
        return found.reshape(land.behind.shape)


# ---- What stands there

def smooth(line, step=6.0):
    """A line through few places, bent smoothly, with one each few m."""
    run = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(line, axis=0).T))])
    at = np.linspace(0, run[-1], int(run[-1] / step) + 1)
    p = np.column_stack([np.interp(at, run, line[:, axis]) for axis in (0, 1)])
    return gaussian_filter1d(p, 3.0, axis=0, mode="nearest")


def pieces(line, long, gap=0.0):
    """Middles and ways of pieces of a line, `long` m each."""
    run = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(line, axis=0).T))])
    n = int((run[-1] - 2 * gap) / long)
    if n < 1:
        return np.zeros((0, 2)), np.zeros(0)
    ends = np.arange(n + 1) * long + (run[-1] - n * long) / 2
    p = np.column_stack([np.interp(ends, run, line[:, axis]) for axis in (0, 1)])
    way = np.diff(p, axis=0)
    return (p[1:] + p[:-1]) / 2, np.arctan2(way[:, 1], way[:, 0])


def sloping(land, kinds, middle, turn, long, sunk, bright=(0.9, 1.1), slopes=(0, 9, 18), size=None):
    """The same with one of several looks for each piece."""
    kinds = [kinds] if isinstance(kinds, str) else kinds
    which = land.rng.integers(len(kinds), size=len(middle))
    size = np.ones(len(middle)) if size is None else size
    return np.concatenate([np.zeros((0, 8))] + [leaning(land, kind, middle[which == i], turn[which == i], long, sunk, bright, slopes, size[which == i]) for i, kind in enumerate(kinds)])


def leaning(land, kind, middle, turn, long, sunk, bright, slopes, size):
    """Pieces that rise with the land, of the shapes `kind`_0 and so on. Where it is steeper, none stand."""
    if not len(middle):
        return np.zeros((0, 8))
    way = np.column_stack([np.cos(turn), np.sin(turn)]) * (size * long / 2)[:, None]
    low, high = land.height(middle - way), land.height(middle + way)
    rise = (high - low) / (size * long) * 100
    turn = np.where(rise < 0, turn + np.pi, turn)
    nearest = np.abs(np.abs(rise)[:, None] - slopes).argmin(1)
    good = np.abs(rise) < slopes[-1] + 8
    rows = land.rows(np.array([land.kind(f"{kind}_{slope}") for slope in slopes])[nearest], middle, 1.0, 0.0, turn, bright)
    rows[:, 3], rows[:, 5] = (low + high) / 2 - sunk, size
    return rows[good]


def trees_of(land):
    """The trees that stand in fields and at the edges of woods. Few kinds, since each one costs the game some time."""
    return [land.kind("slopes/" + name) for name in ("oak_a", "oak_c", "birch_a")]


class Free:
    """Where our things may stand."""

    def __init__(self, land, fields):
        self.land, self.fields = land, fields
        self.taken = land.away_from((land.built & ~kept_clear[land.track] | land.stands_on) & (land.behind > 0))
        self.woods = land.away_from(woods_of(land))
        vines = [row[:, :2] for row in land.vine_rows()]
        self.vines = cKDTree(np.concatenate(vines)) if vines else None
        n = np.linspace(0, 1, 40)[:, None]
        self.lanes = cKDTree(np.concatenate([smooth(line, 1.0) for line in LANES]))
        self.stream = cKDTree(np.concatenate([a + (b - a) * n for a, b in zip(STREAM[:-1], STREAM[1:])]))

    def __call__(self, xy, reach, behind=VERGE, beside_lane=False):
        xy = np.asarray(xy, float).reshape(-1, 2)
        back, at, left = self.land.past_walls(xy, False)
        good = back > behind + reach * 0.5
        near = self.land.on_grid(xy)
        good &= ~near | (self.taken[self.land.cell_of(xy)] > reach + 2) & (self.woods[self.land.cell_of(xy)] > reach + 3)
        for x0, x1, y0, y1 in KEPT:
            good &= ~((xy[:, 0] > x0 - reach) & (xy[:, 0] < x1 + reach) & (xy[:, 1] > y0 - reach) & (xy[:, 1] < y1 + reach))
        good &= self.stream.query(xy)[0] > 8 + reach
        for a, b, off in VIADUCT:
            a, way = np.array(a, float), np.subtract(b, a).astype(float)
            share = np.clip((xy - a) @ way / (way @ way), 0, 1)
            good &= np.hypot(*(xy - a - share[:, None] * way).T) > off + reach
        good &= self.lanes.query(xy)[0] > LANE / 2 + 0.8 + (0 if beside_lane else 0.35 * reach)
        for a, b, side, deep in HELD:
            good &= ~((at > a) & (at < b) & (left == (side > 0)) & (back < deep + reach))
        if self.vines:
            good &= self.vines.query(xy)[0] > 4 + reach
        return good


def runs(line, good, long, gates):
    """Where hedges go along a line: middles, ways and sizes of pieces that fill each stretch of `good` from end to end, and its ends.
    `gates` are the middles of gaps, as shares of the line."""
    step = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(line, axis=0).T))])
    at = np.arange(0, step[-1] + 1e-6, 2.0)
    on = lambda d: np.column_stack([np.interp(d, step, line[:, axis]) for axis in (0, 1)])
    good = good(on(at))
    for gate in gates:
        good &= np.abs(at - gate * step[-1]) > 3.0
    cuts = np.flatnonzero(np.diff(np.concatenate([[False], good, [False]]).astype(int)))
    spots, turns, sizes, ends = [], [], [], []
    for a, z in zip(cuts[::2], cuts[1::2]):
        far = at[z - 1] - at[a]
        n = max(1, round(far / long))
        if far < 22 or not 0.7 < far / n / long < 1.4:
            continue
        p = on(np.linspace(at[a], at[z - 1], n + 1))
        way = np.diff(p, axis=0)
        spots.append((p[1:] + p[:-1]) / 2)
        turns.append(np.arctan2(way[:, 1], way[:, 0]))
        sizes.append(np.full(n, far / n / long))
        ends += [p[0], p[-1]]
    if not spots:
        return np.zeros((0, 2)), np.zeros(0), np.zeros(0), np.zeros((0, 2))
    return np.concatenate(spots), np.concatenate(turns), np.concatenate(sizes), np.array(ends)


def hedges(land, fields, free):
    """From corner to corner of the fields, with gaps only at gates, bushes at their ends and a tree now and then."""
    rng, out = np.random.default_rng(41), []
    lines = []
    # Along the lanes, now on one side and now on the other.
    for number, line in enumerate(LANES):
        line = smooth(line)
        way = np.gradient(line, axis=0)
        aside = np.column_stack([-way[:, 1], way[:, 0]]) / np.hypot(*way.T)[:, None]
        for part, at in enumerate(np.array_split(np.arange(len(line)), max(1, len(line) // 32))):
            if part % 3 != 2 and len(at) > 3:
                lines.append((line[at] + aside[at] * (4.2 if (part + number) % 2 else -4.2), None, 0.0))
    for line, i, j in fields.borders:
        back = land.past_walls(line[len(line) // 2][None], False)[0][0]
        # Far away to the south and east nobody looks.
        if back < (950 if line[len(line) // 2][1] > 300 else 420) and rng.random() < (0.72 if fields.is_inside[i] else 0.46):
            lines.append((line, bool(fields.is_inside[i]), back))
    # Those nearest to the track first: where another would run beside one, it isn't there.
    lines.sort(key=lambda one: one[2])
    stand, ways = np.zeros((0, 2)), np.zeros(0)
    trees, bushes, wild = [], [], []
    for line, is_in, back in lines:
        is_far = back > 330
        long = 24.0 if is_far else 12.0

        def good(xy):
            fits = free(xy, 3.5, beside_lane=is_in is None)
            if is_in is not None:
                fits &= fields.has_meadows(xy) == is_in
            if len(stand):
                near, which = cKDTree(stand).query(xy)
                way = np.gradient(xy, axis=0)
                turn = np.arctan2(way[:, 1], way[:, 0]) - ways[which]
                fits &= (near > 34) | (np.abs(np.sin(turn)) > 0.60) & (near > 1.0)
            return fits

        far = np.hypot(*np.diff(line, axis=0).T).sum()
        spots, turn, size, ends = runs(line, good, long, [rng.uniform(0.12, 0.88)] if far > 90 and is_in is not None else [])
        if not len(spots):
            continue
        # In steps of some 6 m, as others ask how near they come.
        for by in ((-9, -3, 3, 9) if is_far else (-3, 3)):
            stand = np.concatenate([stand, spots + by * np.column_stack([np.cos(turn), np.sin(turn)])])
            ways = np.concatenate([ways, turn])
        if is_far:
            rows = land.rows(land.kind("fields/hedge_far_b"), spots, 1.0, 0.15, turn, (0.85, 1.1))
            rows[:, 5] = size
            out.append(rows)
        else:
            out.append(sloping(land, ["fields/hedge_b", "fields/hedge_c"], spots, turn, long, 0.12, (0.88, 1.1), size=size))
            bushes.append(ends)
            some = spots[rng.random(len(spots)) < 0.25]
            wild.append(some + rng.uniform(-4, 4, some.shape))
        if back > 60 or is_in:
            trees.append(spots[rng.random(len(spots)) < (0.13 if is_far else 0.11)])
    # Bushes that nobody has cut for years, and lower ones where a hedge ends.
    bushes, wild, trees = np.concatenate(bushes), np.concatenate(wild), np.concatenate(trees)
    bushes, wild = bushes[free(bushes, 2, beside_lane=True)], wild[free(wild, 3)]
    out.append(land.rows(land.kind("slopes/young_b"), bushes, rng.uniform(0.42, 0.66, len(bushes)), 0.45, bright=(0.8, 1.05)))
    out.append(land.rows(land.kind("slopes/young_b"), wild, rng.uniform(0.70, 1.15, len(wild)), 0.5, bright=(0.8, 1.05)))
    # None where they would hide the village from the ridge.
    trees = trees[~(fields.has_meadows(trees) & (trees[:, 0] < 330) & (trees[:, 1] > 380) & (trees[:, 1] < 800)) & free(trees, 3)]
    out.append(land.rows(rng.choice(trees_of(land), len(trees)), trees, rng.uniform(0.55, 0.95, len(trees))))
    return out


def woods(land, fields, free):
    """Small woods outside: trees at their edges, and firs that are only pictures behind them."""
    rng, out = np.random.default_rng(42), []
    # So far off, no fir needs to be more than a picture.
    firs, broad = land.kinds("trees/flat_fir_")[:2], trees_of(land)
    for i in np.flatnonzero(fields.kinds == WOOD):
        outline = fields.outlines[i]
        middle = outline.mean(0)
        back = land.past_walls(middle[None], False)[0][0]
        if back > (1150 if middle[1] > 300 else 500) or fields.has_meadows(middle[None])[0]:
            continue
        closed = np.concatenate([outline, outline[:1]])
        spots, turn = pieces(closed, 11.0)
        inwards = np.column_stack([-np.sin(turn), np.cos(turn)])
        spots = spots + inwards * rng.uniform(2, 9, len(spots))[:, None] + rng.normal(0, 1.5, (len(spots), 2))
        spots = spots[free(spots, 6)]
        kind = np.where(rng.random(len(spots)) < 0.22, rng.choice(firs, len(spots)), rng.choice(broad, len(spots)))
        out.append(land.rows(kind, spots, rng.uniform(0.65, 1.15, len(spots))))
        # A second row only where one sees the woods from less far.
        for inside, apart in ((13, 8.0), (20, 11.0))[: 2 if back < 450 else 1]:
            spots, turn = pieces(closed, apart, inside / 5)
            spots = spots + np.column_stack([-np.sin(turn), np.cos(turn)]) * inside + rng.normal(0, 1.2, (len(spots), 2))
            spots = spots[free(spots, 5)]
            out.append(land.rows(rng.choice(firs, len(spots)), spots, rng.uniform(0.70, 0.95, len(spots)), 0.3, bright=(0.85, 1.0)))
    return out


def orchards(land, free):
    """Old fruit trees in rows, some of them missing."""
    rng, out, broad = np.random.default_rng(44), [], [land.kind("slopes/young_b")]
    for middle, a, b, turn in ORCHARDS:
        c, s = np.cos(np.radians(turn)), np.sin(np.radians(turn))
        x, y = (v.ravel() for v in np.meshgrid(np.arange(-a, a + 1, 9.0), np.arange(-b, b + 1, 10.0)))
        x, y = x + rng.normal(0, 0.5, len(x)), y + rng.normal(0, 0.5, len(y))
        spots = np.array(middle) + np.column_stack([c * x - s * y, s * x + c * y])
        spots = spots[(rng.random(len(spots)) > 0.12) & free(spots, 3)]
        out.append(land.rows(rng.choice(broad, len(spots)), spots, rng.uniform(0.95, 1.35, len(spots)), bright=(0.95, 1.25)))
    return out


# From, to, side, m behind the wall, and where the gate is.
FENCES = [(905, 1090, 1, 13, 0.6), (1680, 2010, 1, 12, 0.35), (1700, 1890, -1, 14, 0.7), (2690, 2960, 1, 12, 0.5)]  # none from 3300 to 3420 m, where it would hide boards
# Along the track, side, m behind the wall, and how it is turned.
TROUGHS = [(1010, 1, 17, 20), (1822, 1, 17, -8), (2850, 1, 16, 12)]
WRAPPED = [(1770, -1, 30, 6), (2905, 1, 27, -10), (1055, 1, 32, 15)]


def fences(land, free):
    out = []
    for start, end, side, back, share in FENCES:
        line = np.array([land.beside(d, side, back)[0] for d in range(start, end, 3)])
        run = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(line, axis=0).T))])
        # Whole pieces up to the gate and behind it.
        gate = 10 * round(run[-1] * share / 10)
        for a, b in ((0, gate), (gate + 4.2, run[-1])):
            ends = np.arange(a, b + 0.1, 10)
            p = np.column_stack([np.interp(ends, run, line[:, axis]) for axis in (0, 1)])
            way = np.diff(p, axis=0)
            spots, turn = (p[1:] + p[:-1]) / 2, np.arctan2(way[:, 1], way[:, 0]) + (np.pi if side < 0 else 0)
            good = free(spots, 4, 6)
            out.append(sloping(land, "fields/fence", spots[good], turn[good], 10.0, 0.0, slopes=(0, 5, 10, 15, 20)))
        at = np.array([[np.interp(gate + 2.1 + by, run, line[:, axis]) for axis in (0, 1)] for by in (-1, 0, 1)])
        if free(at[1:2], 3, 6)[0]:
            out.append(land.rows(land.kind("fields/gate"), at[1:2], 1.0, 0.02, np.arctan2(*(at[2] - at[0])[::-1]) + (np.pi if side < 0 else 0), (0.95, 1.05), 1.0))
    return out


def in_outline(outline, xy):
    a, b = outline, np.roll(outline, -1, 0)
    p = xy[:, None]
    with np.errstate(divide="ignore", invalid="ignore"):
        return (((a[:, 1] > p[..., 1]) != (b[:, 1] > p[..., 1])) & (p[..., 0] < a[:, 0] + (p[..., 1] - a[:, 1]) * (b[:, 0] - a[:, 0]) / (b[:, 1] - a[:, 1]))).sum(1) % 2 == 1


def lines_in(outline, way, apart):
    """Lines through a field, so far from each other, that go its way."""
    along, across = np.array([np.cos(way), np.sin(way)]), np.array([-np.sin(way), np.cos(way)])
    middle, out = outline.mean(0), []
    reach = np.abs((outline - middle) @ np.column_stack([along, across])).max(0)
    for b in np.arange(-reach[1] + apart / 2, reach[1], apart):
        p = middle + np.arange(-reach[0], reach[0], 4.0)[:, None] * along + b * across
        good = in_outline(outline, p)
        cuts = np.flatnonzero(np.diff(np.concatenate([[False], good, [False]]).astype(int)))
        out += [p[[a, z - 1]] for a, z in zip(cuts[::2], cuts[1::2]) if z - a > 3]
    return out


def rows_in(outline, way, apart, step, rng=None):
    """Places in a field, in rows that go its way."""
    along, across = np.array([np.cos(way), np.sin(way)]), np.array([-np.sin(way), np.cos(way)])
    middle = outline.mean(0)
    reach = np.abs((outline - middle) @ np.column_stack([along, across])).max(0)
    a, b = np.arange(-reach[0], reach[0], step), np.arange(-reach[1], reach[1], apart)
    a, b = (v.ravel() for v in np.meshgrid(a, b))
    if rng is not None:
        a, b = a + rng.uniform(-0.3, 0.3, len(a)) * step, b + rng.normal(0, 0.04, len(b)) * apart
    xy = middle + a[:, None] * along + b[:, None] * across
    return xy[in_outline(outline, xy)]


def harvest(land, fields, free):
    """Round bales on stubble and on some mown meadows, raked hay on others, and wheat where one sees it from near."""
    rng, out = np.random.default_rng(43), []
    bales = land.kinds("fields/bale_")
    raked = {int(number) for number in fields.meadow_at(HAY)[0]}
    for i, kind in enumerate(fields.kinds):
        if kind not in (STUBBLE, MOWN, RIPE):
            continue
        outline, way = fields.outlines[i], fields.ways[i]
        back = land.past_walls(outline, False)[0].min()
        is_in = bool(fields.is_inside[i])
        if back > (300 if kind == STUBBLE else 180) or (fields.has_meadows(outline.mean(0)[None])[0] != is_in):
            continue
        if kind == RIPE:
            spots = rows_in(outline, way, 4.0, 4.0)
            spots = spots[(land.past_walls(spots, False)[0] < 55) & free(spots, 2.5) & (fields.has_meadows(spots) == is_in)]
            if len(spots):
                # Each square looks the same from all sides, so it is turned up the slope.
                rise = land.slope(spots)
                steep = np.hypot(*rise.T)
                turn = np.where(steep > 0.025, np.arctan2(rise[:, 1], rise[:, 0]), way + rng.integers(4, size=len(spots)) * np.pi / 2)
                out.append(sloping(land, "fields/wheat", spots, turn, 4.0, 0.05, (0.97, 1.03)))
        elif i in raked:
            spots = rows_in(outline, way, 10.0, 8.0)
            good = free(spots, 4) & (fields.has_meadows(spots) == is_in) & (land.past_walls(spots, False)[0] < 320)
            out.append(sloping(land, "fields/swath", spots[good], np.full(good.sum(), way), 8.0, 0.03))
        elif kind == STUBBLE or rng.random() < (0.6 if is_in else 0.3):
            spots = rows_in(outline, way, 30.0, 25.0, rng)
            good = free(spots, 1.5) & (fields.has_meadows(spots) == is_in) & (np.hypot(*land.slope(spots).T) < 0.16) if len(spots) else np.zeros(0, bool)
            # The baler drives along the rows and drops them behind itself.
            if good.any():
                out.append(land.rows(rng.choice(bales, good.sum()), spots[good], rng.uniform(0.95, 1.05, good.sum()), 0.03, way + np.pi / 2 + rng.normal(0, 0.25, good.sum()), (0.88, 1.08)))
    return out


# One map for `clear`, `ground` and `place` of a build.
made, kept_clear = {}, {}


def fields_of(land):
    if land.track not in made:
        made[land.track] = FieldMap(land)
    return made[land.track]


def woods_of(land):
    """Where on the grid the track's own trees stand, which are those of places/rabenkamm/trees.py too."""
    out, at = np.zeros(land.shape, bool), land.cell_of(land.trees[:, 1:3])
    out[at] = True
    # As in land.py, whose plan comes after `clear`: on the ridge most of them go.
    plan = runpy.run_path(str(Path(__file__).with_name("land.py")))
    (a, b), (c, d) = plan["RIDGE"], plan["INFIELD"]
    return out & ~((land.at >= a) & (land.at < b) | (land.at >= c) & (land.at < d) & (land.side == 1))


def clear(land):
    # The track's own woods stay whole, also where they are in one of our fields.
    mine = fields_of(land).without_grass() & ~land.built & (land.away_from(woods_of(land)) > 9)
    kept_clear[land.track] = mine
    land.built |= mine


def ground(paint):
    fields_of(paint.land).paint(paint)


def place(land):
    fields = fields_of(land)
    free = Free(land, fields)
    some = hedges(land, fields, free) + woods(land, fields, free) + harvest(land, fields, free) + orchards(land, free)
    some = [one for one in some if len(one)]
    put = fences(land, free) + [land.put("fields/trough", d, side, back, turn, reach=1.0) for d, side, back, turn in TROUGHS]
    put += [land.put("fields/wrapped_row", d, side, back, turn, reach=4.0) for d, side, back, turn in WRAPPED]
    return [land.fitting(np.concatenate(some))] + put
