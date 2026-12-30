"""Meadows on hills: tufts in patches, blades for near the road, poppies, daisies, thistles and molehills.

A patch lies on a plane that rises to its +x, so that it fits a hillside once it is turned: SLOPES has how much for each m, by kind. The smaller a patch, the coarser its steps, since its rim is less
far off then. And it is made a certain number of times too small, with its top at 1 m: the game lets what is so low get thinner from about 13 m to 42 m on,
times its size, and draws no shadow of it. So a patch placed at 8 times its size gets thinner from 105 m to 336 m, which nobody can
see as an edge. places/rabenkamm/meadow.py says how to place them.
"""
import numpy as np

from lib.growing import BLADES, Growing
from lib.kit import SIDE
from lib.shapes import shape, together, unit

# The game has room for 512 shapes on a track, so there are only as many as one would miss. What is steeper than the last step of a
# large patch gets small ones.
SLOPES = {
    "tall_12": (0.0, 0.07, 0.14, 0.22, 0.32),
    "dry_12": (0.0, 0.07, 0.14, 0.24),
    "flowers_12": (0.0, 0.07, 0.14),
    "mown_12": (0.0, 0.07),
    "tall_6": (0.0, 0.09, 0.21, 0.37),
    "dry_6": (0.0, 0.09, 0.21, 0.37),
    "flowers_6": (0.0, 0.09, 0.21),
    "mown_6": (0.0, 0.07, 0.15, 0.27),
    # For strips between a wall and the vines.
    "edge": (0.0, 0.10, 0.26, 0.48),
    "near_tall": (0.0, 0.07, 0.17),
    "near_dry": (0.0, 0.07, 0.17),
    "near_flowers": (0.0, 0.09),
}
# How many times too small.
TUFTS = 8.0
BLADES_TIMES = 1.7
WEEDS = 3.5
# How high above the middle of a plane the highest corner may be: TOP m, and REST times its slope and its width.
TOP = 1.6
REST = 0.78
CELLS = ("dry_a", "dry_b", "green_a", "green_b", "poppies", "daisies", "mown", "thistles")
# What makes cut grass as dark and as olive as the lawn below it, so that from above it isn't light streaks.
CUT_TINT = (1.0, 0.93, 0.82)
WIDE, TALL = 2.0, 1.0  # of a cell of the sheet, in m


def small(parts, times, slope=0.0, wide=2.0):
    """The shape `times` smaller, and so high that it ends below 1 m: its plane's middle is `times` - `top` too low, once it is placed."""
    c, t = together(parts)
    c = c.copy()
    c[:, 2] += times - (TOP + REST * slope * wide)
    c[:, :3] /= times
    assert c[:, 2].max() <= 1.0, (c[:, 2].max(), times, slope, wide)
    return c, t


class Meadow:
    def __init__(self, k):
        self.k = k
        self.blade = k.scan("grass_bermuda_01", "grass_bermuda_01", "jpg")
        self.cloth = k.surface("cloth")
        k.dice(5021)
        self.green, self.dry, self.straw = (np.array(k.colour(name)) for name in ("blades", "grass_dry", "straw"))

    # ---- Single plants, in m

    def flat(self, points, colour, sees=1.0, normal=(0, 0, 1.0)):
        """A fan of triangles in one colour."""
        n = len(points)
        return shape(points, np.full((n, 2), 0.3) + self.k.rng.uniform(0, 0.4, 2), normal, sees, colour, self.cloth, 0, [[0, i, i + 1] for i in range(1, n - 1)])

    def leaf(self, foot, tall, wide, tint, rows=2, dark=0.3):
        """A tuft of the scan as a card."""
        rng = self.k.rng
        left, top, right, bottom = np.array(BLADES[rng.integers(len(BLADES))]) / 640
        w = tall * (right - left) / (bottom - top) * wide
        turn, lean = rng.uniform(0, 2 * np.pi), rng.normal(0, 0.3)
        across, ahead = np.array([np.cos(turn), np.sin(turn), 0]), np.array([-np.sin(turn), np.cos(turn), 0])
        p, uv, n, sees = [], [], [], []
        for v in np.linspace(0, 1, rows + 1):
            for u in (0, 1):
                p.append(foot + across * w * (u - 0.5) + ahead * lean * tall * v * v + np.array([0, 0, tall * v]))
                uv.append([left + (right - left) * u, bottom + (top - bottom) * v])
                n.append(np.array([0, 0, 1.0]) + ahead * 0.25 * np.sign(lean) + across * (u - 0.5) * 0.4)
                sees.append(dark + (1 - dark) * v**0.8)
        t = [q for r in range(rows) for q in ([2 * r, 2 * r + 1, 2 * r + 3], [2 * r, 2 * r + 3, 2 * r + 2])]
        return shape(p, uv, unit(np.array(n)), np.array(sees)[:, None], tint, self.blade, 0, t)

    def stalk(self, foot, tall, colour, thick=0.0035, lean=0.16):
        """A thin stem, and its top."""
        rng = self.k.rng
        turn, bent = rng.uniform(0, 2 * np.pi), rng.normal(0, lean) * tall
        across, ahead = np.array([np.cos(turn), np.sin(turn), 0]), np.array([-np.sin(turn), np.cos(turn), 0])
        middle, top = foot + ahead * bent * 0.3 + (0, 0, tall * 0.55), foot + ahead * bent + (0, 0, tall)
        p = [foot - across * thick, foot + across * thick, middle + across * thick * 0.8, top + across * thick * 0.4, top - across * thick * 0.4, middle - across * thick * 0.8]
        return self.flat(p, colour, np.array([0.4, 0.4, 0.8, 1, 1, 0.8])[:, None], unit(np.array([0, 0, 1.0]) + 0.4 * ahead)), top, across, ahead

    def seeds(self, foot, tall, colour, spikes=9):
        """A stem of grass with its seeds."""
        rng = self.k.rng
        stem, top, across, ahead = self.stalk(foot, tall, colour * 0.85)
        out, long = [stem], rng.uniform(0.09, 0.17)
        loose = rng.random() < 0.5
        for i in range(spikes):
            at = top - np.array([0, 0, long * (i / spikes)])
            side = across * rng.uniform(-1, 1) + ahead * rng.uniform(-1, 1)
            tip = at + side * (0.035 if loose else 0.008) * (0.5 + i / spikes) + np.array([0, 0, 0.035])
            w = across * 0.0035 if loose else across * 0.005
            out.append(self.flat([at - w, tip - 0.5 * w, tip + (0, 0, 0.012), at + w], colour * rng.uniform(0.85, 1.15)))
        return out

    def flower(self, foot, tall, colour, wide, middle, upright=0.4):
        """A blossom of six petals on a stem."""
        rng = self.k.rng
        stem, top, across, ahead = self.stalk(foot, tall, self.green * 0.9, 0.0025)
        up = unit(np.array([0, 0, 1.0]) + upright * rng.normal(0, 1, 3) * (1, 1, 0.2))
        a = unit(np.cross(up, across + 0.01))
        b = np.cross(up, a)
        ring = [top + wide / 2 * (a * np.cos(q) + b * np.sin(q)) * rng.uniform(0.85, 1.1) + up * wide * 0.22 for q in np.arange(6) * np.pi / 3]
        dot = [top + up * wide * 0.16 + wide * 0.15 * (a * np.cos(q) + b * np.sin(q)) for q in np.arange(4) * np.pi / 2]
        return [stem, self.flat([top, *ring, ring[0]], np.array(colour) * rng.uniform(0.85, 1.1), 1.0, up), self.flat(dot, middle, 1.0, up)]

    def poppy(self, foot, tall):
        return self.flower(foot, tall, self.k.colour("poppy"), 0.062, self.k.colour("soot"), 0.7)

    def daisy(self, foot, tall):
        return self.flower(foot, tall, self.k.colour("flower_white"), 0.046, self.k.colour("flower_yellow"), 0.3)

    def thistle(self, foot, tall):
        """Three or four stems with prickly leaves and purple heads."""
        rng, out = self.k.rng, []
        grey_green = self.green * (0.85, 0.95, 1.5)
        for _ in range(rng.integers(3, 5)):
            stem, top, across, ahead = self.stalk(foot + rng.normal(0, 0.05, 3) * (1, 1, 0), tall * rng.uniform(0.7, 1), grey_green, 0.006, 0.12)
            out.append(stem)
            for v in np.linspace(0.08, 0.85, 9):
                q = rng.uniform(0, 2 * np.pi)
                way, long = np.array([np.cos(q), np.sin(q), 0.45]), 0.24 * (1.15 - v) * tall
                at, side = foot + (top - foot) * v, np.array([-np.sin(q), np.cos(q), 0])
                # Teeth along both edges.
                left = [at + way * long * u + side * w * long for u, w in ((0.2, 0.05), (0.28, 0.2), (0.42, 0.07), (0.55, 0.19), (0.68, 0.05))]
                right = [at + way * long * u - side * w * long for u, w in ((0.68, 0.05), (0.55, 0.19), (0.42, 0.07), (0.28, 0.2), (0.2, 0.05))]
                out.append(self.flat([at, *left, at + way * long, *right], grey_green * rng.uniform(0.85, 1.15), 0.5 + 0.5 * v))
            for _ in range(rng.integers(1, 4)):
                head = top + rng.normal(0, 0.045, 3) * (1, 1, 0.7)
                r = 0.017
                for w in (across, ahead):
                    out.append(self.flat([head - w * r * 0.6 - (0, 0, 0.02), head + w * r * 0.6 - (0, 0, 0.02), head + w * r, head - w * r], grey_green))
                    out.append(self.flat([head - w * r * 0.8, head + w * r * 0.8, head + w * r * 1.5 + (0, 0, 0.026), head - w * r * 1.5 + (0, 0, 0.026)], (np.array(self.k.colour("flower_pink")) * (0.42, 0.36, 0.62))))
        return out

    # ---- The sheet with whole tufts from the side

    def strip(self, name):
        """What stands on 2 m of meadow, lower and thinner at both ends, so that no card ends with an edge."""
        rng, out = self.k.rng, []

        def places(count, spread=0.93):
            for _ in range(count):
                x = rng.uniform(-spread, spread)
                yield np.array([x, rng.uniform(-0.25, 0.25), -0.01]), 1 - 0.62 * abs(x) ** 2.5 - 0.12 * (1 + np.sin(9 * x + phase))

        phase = rng.uniform(0, 6)
        kind = name.split("_")[0]
        leaves, tall, stems = {"dry": (430, 0.52, 130), "green": (520, 0.52, 45), "poppies": (430, 0.46, 60), "daisies": (430, 0.40, 45),
                               "mown": (620, 0.62, 0), "thistles": (120, 0.30, 12)}[kind]
        for foot, high in places(leaves):
            own = rng.random()
            tint = self.green * rng.uniform(0.75, 1.15) if own > (0.55 if kind == "dry" else 0.16) else self.dry * rng.uniform(0.55, 0.85)
            out.append(self.leaf(foot, tall * high * rng.uniform(0.55, 1.25), rng.uniform(0.45, 0.8), tint / self.mean, 2, 0.12))
        for foot, high in places(stems):
            out += self.seeds(foot, high * rng.uniform(0.6, 0.9), self.dry * rng.uniform(0.6, 1.0) if rng.random() < 0.8 else self.straw * 0.8)
        for foot, high in places({"poppies": 30, "daisies": 70}.get(kind, 0), 0.8):
            out += self.poppy(foot, high * rng.uniform(0.45, 0.72)) if kind == "poppies" else self.daisy(foot, high * rng.uniform(0.35, 0.62))
        if kind == "thistles":
            for x in (-0.55, -0.1, 0.5):
                out += self.thistle(np.array([x, 0.0, 0.0]), rng.uniform(0.7, 0.92))
        return together(out)

    def draw(self):
        # What the scan's blades have on average, so that a tint is their colour.
        seen = self.k.seen(self.blade)
        light = np.where(seen[..., :3] <= 0.04045, seen[..., :3] / 12.92, ((seen[..., :3] + 0.055) / 1.055) ** 2.4)
        self.mean = light[seen[..., 3] > 0.5].mean(0) / 0.2
        self.leaf_green, self.leaf_dry = self.green / self.mean, self.dry / self.mean
        both, (high, wide) = np.zeros((SIDE, SIDE, 4), np.float32), (SIDE // 4, SIDE // 2)
        for number, name in enumerate(CELLS):
            thing, camera = self.k.set_up(self.strip(name), name)
            row, column = divmod(number, 2)
            both[row * high : (row + 1) * high, column * wide : (column + 1) * wide] = self.k.shot(camera, (0, -100, TALL / 2), (np.pi / 2, 0, 0), WIDE, wide, high)
            self.k.remove(thing)
        solid = both[..., 3] > 0.5
        for number, name in enumerate(CELLS):
            row, column = divmod(number, 2)
            cell = np.s_[row * high : (row + 1) * high, column * wide : (column + 1) * wide]
            print("KIT", name, "covers", round(solid[cell].mean(), 2), "is", np.round(both[cell][solid[cell]][:, :3].mean(0), 3), flush=True)
        self.sheet = self.k.as_sheet(both, 1.35)

    def tuft(self, cell, foot, slope, size, tint, rows=1, lies=0.24, dark=0.62):
        """A card with one cell, whose foot follows the plane."""
        rng, number = self.k.rng, CELLS.index(cell)
        row, column = divmod(number, 2)
        turn, lean = rng.uniform(0, 2 * np.pi), rng.normal(0, 0.12) + lies * rng.choice((-1, 1))
        across, ahead = np.array([np.cos(turn), np.sin(turn), 0]), np.array([-np.sin(turn), np.cos(turn), 0])
        u = np.array([0.004, 0.996])[:: 1 if rng.random() < 0.5 else -1]
        p, uv, sees, n = [], [], [], []
        for v in np.linspace(0, 1, rows + 1):
            for side in (0, 1):
                at = foot + across * WIDE * size[0] * (side - 0.5)
                at = at + ahead * lean * v * size[1]
                p.append([at[0], at[1], slope * at[0] - 0.03 + TALL * size[1] * v])
                uv.append([(column + u[side]) / 2, (row + 0.996 - 0.99 * v) / 4])
                sees.append(dark + (1 - dark) * v)
                n.append(np.array([0, 0, 1.0]) + 0.2 * ahead * np.sign(lean))
        t = [q for r in range(rows) for q in ([2 * r, 2 * r + 1, 2 * r + 3], [2 * r, 2 * r + 3, 2 * r + 2])]
        return shape(p, uv, unit(np.array(n)), np.array(sees)[:, None], tint, self.sheet, 0, t)

    def on_disc(self, radius, count):
        """Spread evenly, and not all by chance, which would leave holes."""
        i = np.arange(count) + 0.5
        r, q = radius * np.sqrt(i / count), i * 2.399963 + self.k.rng.uniform(0, 6.28)
        near = 0.6 * radius / np.sqrt(count)
        return np.column_stack([r * np.cos(q), r * np.sin(q), np.zeros(count)]) + self.k.rng.normal(0, near, (count, 3)) * (1, 1, 0)

    # ---- Shapes

    def patch(self, sort, slope, wide):
        """Tufts for a square of `wide` m, which reach a little beyond it."""
        rng = self.k.rng
        mixed = {"tall": ("green_a", "green_b", "green_a", "dry_a", "green_b"), "dry": ("dry_a", "dry_b", "dry_b", "green_a"),
                 "flowers": ("poppies", "daisies", "green_a", "poppies", "dry_a", "green_b"), "mown": ("mown",)}[sort]
        out, is_mown = [], sort == "mown"
        for each, larger in ((0.75, 1.0), (1.9, 1.5)) if is_mown else ((0.55, 0.5), (0.95, 0.66)) if wide < 4 else ((1.35, 1.0), (2.8, 1.5)):
            count = max(4, round((0.62 * wide) ** 2 * np.pi / each))
            parts = []
            for number, foot in enumerate(self.on_disc(0.60 * wide, count)):
                size = np.array([larger, 1.0 + 0.3 * min(larger - 1, 0) + 0.16 * max(larger - 1, 0)]) * rng.uniform(0.6, 1.3)
                if is_mown:
                    # Its cell shows it larger.
                    size = size * (0.62, 0.26)
                parts.append(self.tuft(mixed[number % len(mixed)], foot, slope, size, np.array(CUT_TINT) * rng.uniform(0.92, 1.08) if is_mown else np.ones(3) * rng.uniform(0.86, 1.14),
                                       # Cut grass lies, and from above one would see upright cards as dark lines.
                                       lies=1.6 if is_mown else 0.24, dark=0.9 if is_mown else 0.62))
            out.append(small(parts, TUFTS, slope, wide))
        return [*out, None]

    def near(self, sort, slope, wide):
        """Single blades, stems and flowers between the tufts, close to the road."""
        rng, out = self.k.rng, []
        on = lambda foot: foot + np.array([0, 0, slope * foot[0] - 0.02])
        for count, larger, rows in ((130, 1.2, 2), (48, 1.8, 1)):
            parts = []
            for foot in self.on_disc(0.60 * wide, count):
                is_dry = rng.random() < (0.45 if sort == "dry" else 0.15)
                parts.append(self.leaf(on(foot), rng.uniform(0.28, 0.62), 0.58 * larger, (self.leaf_dry * 0.85 if is_dry else self.leaf_green) * rng.uniform(0.8, 1.15), rows))
            if rows == 2:
                for foot in self.on_disc(0.60 * wide, 34 if sort == "dry" else 12):
                    parts += self.seeds(on(foot), rng.uniform(0.5, 0.88), self.dry * rng.uniform(0.85, 1.2), 5)
            if sort == "flowers":
                for foot in self.on_disc(0.60 * wide, 20):
                    parts += self.poppy(on(foot), rng.uniform(0.4, 0.68)) if rng.random() < 0.55 else self.daisy(on(foot), rng.uniform(0.3, 0.55))
            out.append(small(parts, BLADES_TIMES, slope, wide))
        return [*out, None]

    def thistles(self):
        """A group of them, 2.5 m wide."""
        rng = self.k.rng
        spots = self.on_disc(1.2, 7)
        near = [part for foot in spots for part in self.thistle(foot - (0, 0, 0.03), rng.uniform(0.65, 1.1))]
        far = [self.tuft("thistles", foot, 0, np.array([0.8, 1.05]) * rng.uniform(0.85, 1.1), (1.0, 1.0, 1.0)) for foot in spots]
        return [small(near, WEEDS), small(far, WEEDS), None]

    def molehills(self):
        """A mole's way across the meadow: heaps of fresh earth."""
        rng, out = self.k.rng, []
        spots = [(np.array([i * 0.95 - 2.8, 0.5 * np.sin(i * 1.3), 0]) + rng.normal(0, 0.22, 3) * (1, 1, 0), rng.uniform(0.17, 0.3)) for i in range(7)]
        for around, rings in ((13, (1.0, 0.8, 0.55, 0.27)), (7, (1.0, 0.5))):
            parts = []
            for foot, r in spots:
                p = [foot + (0, 0, r * 0.46)]
                for level in rings:
                    for q in np.arange(around) * 2 * np.pi / around:
                        far = r * level * rng.uniform(0.74, 1.28)
                        p.append(foot + (far * np.cos(q), far * np.sin(q), r * 0.46 * (1 - level**1.6) * rng.uniform(0.65, 1.3) - 0.12 * (level == 1)))
                p, last = np.array(p), len(rings) - 1
                # The innermost ring is the last one.
                t = [[0, 1 + last * around + i, 1 + last * around + (i + 1) % around] for i in range(around)]
                for ring in range(last):
                    a, b = 1 + ring * around, 1 + (ring + 1) * around
                    t += [q for i in range(around) for q in ([a + i, a + (i + 1) % around, b + (i + 1) % around], [a + i, b + (i + 1) % around, b + i])]
                parts.append(shape(p, p[:, :2] / 0.9 + 4, unit(unit(p - foot + (0, 0, 0.12)) + rng.normal(0, 0.38, p.shape)), rng.uniform(0.55, 0.95, (len(p), 1)),
                                   np.array(self.k.colour("earth_wet")) * (0.88, 1.0, 1.1) * rng.uniform(0.75, 1.2, (len(p), 1)), self.k.surface("plaster_rough"), 1, t))
            out.append(together(parts))
        return [*out, None]


def make(k):
    m, kinds = Meadow(k), {}
    m.draw()
    for name, slopes in SLOPES.items():
        for i, slope in enumerate(slopes):
            if name == "edge":
                kinds[f"{name}_{i}"] = m.patch("dry", slope, 2.5)
            elif name.startswith("near_"):
                kinds[f"{name}_{i}"] = m.near(name[5:], slope, 4)
            else:
                sort, wide = name.split("_")
                kinds[f"{name}_{i}"] = m.patch(sort, slope, int(wide))
    for letter in "ab":
        kinds["thistles_" + letter], kinds["molehills_" + letter] = m.thistles(), m.molehills()
    return kinds
