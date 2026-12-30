"""What stands in the streets of a town by the sea: lamps, benches, bins, bicycles, letter box, signpost, hydrant and planters.

`level` is 0 from near, 1 from further away and 2 from afar. The front of a thing looks to -y. Lettering, the panes of lamps and
the wheels of bicycles are painted on the kit's first sheet, and leaves with flowers are on the second. The letter box and the
signs are those of no real post or town: their places are those of the track.
"""
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, moved, shape, together, unit
from lib.solids import Solids

FOOT = -0.35  # So deep things go into the ground, which is level where they stand
LAMP = 4.6  # m to the top of a lamp's glass, as in game/scenery/src/all/harbour.rs

# ---- The first sheet

# Letters as strokes on a grid of 4 by 6, from the top left. Each stroke is a row of places, two digits each.
STROKES = {
    "A": "06 20 46|14 34", "B": "00 06 36 45 44 33 03|00 30 41 42 33", "C": "41 30 10 01 05 16 36 45", "D": "00 06 26 45 41 20 00", "E": "40 00 06 46|03 33",
    "F": "40 00 06|03 33", "G": "41 30 10 01 05 16 36 45 43 23", "H": "00 06|40 46|03 43", "I": "20 26", "K": "00 06|40 03 46", "L": "00 06 46", "M": "06 00 23 40 46",
    "N": "06 00 46 40", "O": "10 01 05 16 36 45 41 30 10", "P": "06 00 30 41 42 33 03", "R": "06 00 30 41 42 33 03|23 46", "S": "41 30 10 01 02 13 33 44 45 36 16 05",
    "T": "00 40|20 26", "U": "00 05 16 36 45 40", "V": "00 26 40", "W": "00 16 22 36 40", "Z": "00 40 06 46", " ": "",
}
# From left to right and from top to bottom, in pixels.
WHEEL, PANE, BOX_FRONT, HOLES, PLAIN = (0, 0, 420, 420), (430, 0, 560, 200), (570, 0, 830, 330), (840, 0, 1020, 330), (440, 220, 550, 330)
WORDS = ("LEUCHTTURM", "KORNMARKT", "DOMPLATZ", "ZUM HAFEN", "ZOLLHAUS", "PROMENADE", "SPEICHER", "ROSENTOR")
FINGERS = [(4 + 510 * (i % 2), 440 + 100 * (i // 2), 504 + 510 * (i % 2), 530 + 100 * (i // 2)) for i in range(len(WORDS))]
# What isn't lettering on a finger, and leaves a paint as it is.
GREY = 0.2


class Sheet:
    """Light from 0 to 1, and what is solid. It begins as grey, which leaves a paint as it is."""

    def __init__(self):
        self.light, self.solid = np.full((SIDE, SIDE, 3), GREY), np.ones((SIDE, SIDE))
        self.y, self.x = np.mgrid[0:SIDE, 0:SIDE] + 0.5

    def lay(self, cover, colour):
        cover = np.clip(cover, 0, 1)[..., None]
        self.light = self.light * (1 - cover) + np.asarray(colour, float) * cover

    def box(self, x0, y0, x1, y1, soft=1.0):
        far = np.maximum(np.abs(self.x - (x0 + x1) / 2) - (x1 - x0) / 2, np.abs(self.y - (y0 + y1) / 2) - (y1 - y0) / 2)
        return np.clip(0.5 - far / soft, 0, 1)

    def line(self, a, b, wide):
        (ax, ay), (bx, by), more = a, b, wide / 2 + 2
        out = np.zeros((SIDE, SIDE))
        # Only near the line, since a sheet has many.
        near = tuple(slice(max(int(min(p, q) - more), 0), max(int(max(p, q) + more) + 1, 0)) for p, q in ((ay, by), (ax, bx)))
        x, y = self.x[near], self.y[near]
        t = np.clip(((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / max((bx - ax) ** 2 + (by - ay) ** 2, 1e-6), 0, 1)
        out[near] = np.clip(0.5 + wide / 2 - np.hypot(x - ax - t * (bx - ax), y - ay - t * (by - ay)), 0, 1)
        return out

    def words(self, text, x0, y0, x1, y1, thick=0.16):
        """As large as fits into a box, in its middle."""
        cell = min((x1 - x0) / (5.6 * len(text) - 1.6), (y1 - y0) / 6)
        left, top = (x0 + x1 - cell * (5.6 * len(text) - 1.6)) / 2, (y0 + y1 - 6 * cell) / 2
        out = np.zeros((SIDE, SIDE))
        for i, letter in enumerate(text):
            for stroke in STROKES[letter].split("|"):
                places = [(left + cell * (5.6 * i + int(p[0])), top + cell * int(p[1])) for p in stroke.split()]
                for a, b in zip(places[:-1], places[1:]):
                    out = np.maximum(out, self.line(a, b, 6 * cell * thick))
        return out


def painted(k):
    s, rng = Sheet(), k.rng
    rust, iron = np.array(k.colour("rust_old")) * GREY, np.array(k.colour("galvanised")) * GREY
    # A wheel: tyre, rim, spokes, hub. All else there is a hole.
    x0, y0, x1, y1 = WHEEL
    cx, r = (x0 + x1) / 2, (x1 - x0) / 2 - 4
    far = np.hypot(s.x - cx, s.y - cx)
    wheel = s.box(x0, y0, x1, y1) > 0.5
    ring = lambda a, b: np.clip(0.5 + far - a * r, 0, 1) * np.clip(0.5 + b * r - far, 0, 1)
    spokes = np.zeros((SIDE, SIDE))
    for i in range(28):
        q, lean = 2 * np.pi * i / 28, (0.55, -0.55)[i % 2]
        spokes = np.maximum(spokes, s.line((cx + 0.055 * r * np.cos(q + 2 * lean), cx + 0.055 * r * np.sin(q + 2 * lean)), (cx + 0.88 * r * np.cos(q), cx + 0.88 * r * np.sin(q)), 2.2))
    solid = np.clip(ring(0.855, 1.0) + spokes + ring(0, 0.09), 0, 1)
    s.solid = np.where(wheel, solid, s.solid)
    s.light[wheel] = iron * 0.8
    s.lay(wheel * ring(0.90, 1.1), (0.026, 0.026, 0.027))
    s.lay(wheel * ring(0.955, 0.975) * 0.6, (0.075, 0.062, 0.045))
    s.lay(wheel * ring(0.0, 0.10), (0.07, 0.07, 0.072))
    # A lamp's milky pane, with dust below and the shade of what is inside.
    x0, y0, x1, y1 = PANE
    down = np.clip((s.y - y0) / (y1 - y0), 0, 1)
    inside = s.box(x0, y0, x1, y1)
    s.lay(inside, np.array((0.47, 0.455, 0.40)) * (0.72 + 0.35 * np.sin(np.pi * down) - 0.16 * down**6)[..., None])
    s.lay(inside * 0.22 * np.exp(-(((s.x - (x0 + x1) / 2) / 17) ** 2) - ((down - 0.42) / 0.26) ** 2), (0.25, 0.23, 0.18))
    # The letter box: a flap, a gull in a ring, a word and a card with its times.
    x0, y0, x1, y1 = BOX_FRONT
    cream = np.array((0.40, 0.385, 0.325))
    # What has pale letters gets its own paint here too, since a dark one at the corners would darken the letters as well.
    s.lay(s.box(x0, y0, x1, y1), np.array(k.colour("wood_grey", 1.1)) * GREY)
    s.lay(s.box(0, 434, SIDE, 836), np.array(k.colour("steel_graphite", 0.7)) * GREY)
    s.lay(s.box(x0 + 26, y0 + 34, x1 - 26, y0 + 66), np.array(k.colour("steel_grey", 0.75)) * GREY)
    s.lay(s.box(x0 + 32, y0 + 40, x1 - 32, y0 + 49), (0.012, 0.012, 0.013))
    s.lay(s.box(x0 + 26, y0 + 65, x1 - 26, y0 + 69) * 0.6, (0.02, 0.022, 0.024))
    cx, cy = (x0 + x1) / 2, y0 + 142
    away = np.hypot(s.x - cx, s.y - cy)
    s.lay(np.clip(3.2 - np.abs(away - 50), 0, 1), cream)
    for way in (-1, 1):
        wing = [(cx, cy + 11), (cx + way * 13, cy - 9), (cx + way * 27, cy - 11), (cx + way * 39, cy + 1)]
        for a, b, wide in zip(wing[:-1], wing[1:], (6, 6, 3)):
            s.lay(s.line(a, b, wide), cream)
    s.lay(s.words("BRIEFE", x0 + 46, y0 + 208, x1 - 46, y0 + 240), cream)
    s.lay(s.box(x0 + 78, y0 + 256, x1 - 78, y0 + 312), cream * 1.05)
    for i in range(5):
        s.lay(s.box(x0 + 86, y0 + 263 + 9 * i, x1 - 90 - 9 * (i % 3), y0 + 266 + 9 * i) * 0.7, (0.07, 0.07, 0.075))
    # Steel with holes, for a bin.
    x0, y0, x1, y1 = HOLES
    row = np.floor((s.y - y0) / 15)
    dots = np.hypot((s.x - x0 + 7.5 * (row % 2)) % 15 - 7.5, (s.y - y0) % 15 - 7.5)
    s.lay(s.box(x0, y0 + 14, x1, y1 - 14) * np.clip(5.4 - dots, 0, 1), (0.010, 0.010, 0.010))
    # Fingers of the signpost, with a frame.
    for (x0, y0, x1, y1), text in zip(FINGERS, WORDS):
        s.lay(s.words(text, x0 + 40, y0 + 24, x1 - 62, y1 - 24, 0.15), cream)
        for y in (y0 + 8, y1 - 8):
            s.lay(s.box(x0 + 8, y - 1.6, x1 - 52, y + 1.6), cream * 0.8)
    # Weather on all but the wheel and the panes: pale and dark clouds, runs, and a little rust at the edges of the letter box.
    cloud = np.zeros((SIDE, SIDE))
    for size in (90, 31, 11):
        n = SIDE // size + 3
        raw = rng.standard_normal((n, n))
        fy, fx = s.y / size, s.x / size
        iy, ix, ty, tx = fy.astype(int), fx.astype(int), fy % 1, fx % 1
        cloud += ((raw[iy, ix] * (1 - tx) + raw[iy, ix + 1] * tx) * (1 - ty) + (raw[iy + 1, ix] * (1 - tx) + raw[iy + 1, ix + 1] * tx) * ty) / 3
    worn = np.where(wheel | (inside > 0.5), 0.0, 1.0)
    s.light *= (1 + 0.16 * worn * np.clip(cloud * 1.6, -1, 1))[..., None]
    x0, y0, x1, y1 = BOX_FRONT
    edge = np.minimum.reduce([s.x - x0, x1 - s.x, y1 - s.y])
    s.lay(s.box(x0, y0, x1, y1) * np.clip(1 - edge / 16, 0, 1) * np.clip(cloud * 3 + 0.1, 0, 1), rust)
    return k.add_sheet(coded(np.clip(s.light, 0, 1)), s.solid[..., None])


# ---- The second sheet: four tufts of leaves and flowers, seen from the side

TUFTS = {"red": 0, "pink": 1, "yellow": 2, "ivy": 3}


def tufts(k):
    light, solid = np.zeros((SIDE, SIDE, 3)), np.zeros((SIDE, SIDE))
    rng, half = k.rng, SIDE // 2
    linear = lambda c: np.where(c <= 0.04045, c / 12.92, ((c + 0.055) / 1.055) ** 2.4)

    scans = {name: [k.squared(name, f"{name}_2K-JPG_{part}.jpg") for part in ("Color", "Opacity")] for name in ("LeafSet024", "LeafSet029")}

    def leaf(name, x0, y0, x1, y1):
        """One leaf of a scan, by its place in shares of the picture, cut to a square."""
        seen, hole = scans[name]
        cut = slice(int(y0 * SIDE), int(y1 * SIDE)), slice(int(x0 * SIDE), int(x1 * SIDE))
        colour, there = linear(seen[cut][..., :3]), hole[cut][..., 0]
        mean = colour[there > 0.6].mean(0)
        return colour / (mean @ (0.2126, 0.7152, 0.0722)), there

    def stamp(number, picture, x, y, size, turn, colour, flat=1.0):
        """Lays a picture into a quarter of the sheet. `flat` is how high it looks for its width."""
        corner = np.array([number % 2, number // 2]) * half
        reach = int(size * 0.75) + 2
        x0, x1, y0, y1 = max(int(x) - reach, 3), min(int(x) + reach, half - 3), max(int(y) - reach, 3), min(int(y) + reach, half - 3)
        if x1 <= x0 or y1 <= y0:
            return
        gy, gx = np.mgrid[y0:y1, x0:x1] + 0.5
        dx, dy, c, n = gx - x, (gy - y) / flat, np.cos(turn), np.sin(turn)
        u, v = (c * dx + n * dy) / size + 0.5, (-n * dx + c * dy) / size + 0.5
        seen, there = picture
        i, j = (v * there.shape[0]).astype(int), (u * there.shape[1]).astype(int)
        good = (i >= 0) & (j >= 0) & (i < there.shape[0]) & (j < there.shape[1])
        i, j = np.clip(i, 0, there.shape[0] - 1), np.clip(j, 0, there.shape[1] - 1)
        cover = (good * there[i, j])[..., None]
        at = slice(corner[1] + y0, corner[1] + y1), slice(corner[0] + x0, corner[0] + x1)
        light[at] = light[at] * (1 - cover) + seen[i, j] * np.asarray(colour) * cover
        solid[at] = np.maximum(solid[at], cover[..., 0])

    rounds = [leaf("LeafSet024", x / 3 + 0.03, y / 3 + 0.005, (x + 1) / 3 - 0.03, (y + 1) / 3 - 0.02) for x, y in ((0, 0), (1, 0), (2, 0), (0, 1), (1, 1))]
    ivies = [leaf("LeafSet029", *at) for at in ((0.05, 0.02, 0.34, 0.31), (0.37, 0.03, 0.67, 0.33), (0.69, 0.02, 0.98, 0.31), (0.37, 0.34, 0.67, 0.66), (0.70, 0.33, 0.99, 0.67))]
    # A blossom of five petals round a small eye.
    gy, gx = (np.mgrid[0:64, 0:64] + 0.5) / 32 - 1
    far, q = np.hypot(gx, gy), np.arctan2(gy, gx)
    petals = (far < 0.62 + 0.34 * np.abs(np.cos(2.5 * q))).astype(float)
    seen = (0.80 + 0.35 * far - 0.25 * (np.abs(np.cos(2.5 * q)) < 0.25))[..., None] * np.ones(3)
    seen[far < 0.17] = (1.0, 0.8, 0.3)
    blossom = seen, petals
    green, ivy = np.array(k.colour("shrub")) * GREY, np.array(k.colour("ivy")) * GREY
    grey_of = lambda c: float(c @ (0.2126, 0.7152, 0.0722))
    for name, number in TUFTS.items():
        hangs = name == "ivy"
        for i in range(520 if hangs else 460):
            depth = i / (520 if hangs else 460)  # from the back to the front
            if hangs:
                # It hangs from the top edge in strands of different length.
                x = rng.uniform(20, half - 20)
                long = 0.42 + 0.5 * abs(np.sin(x * 0.021 + 1) * np.cos(x * 0.057))
                y = 12 + (half * long - 20) * rng.uniform(0, 1) ** 1.25
                size, tone, picture = rng.uniform(38, 60), grey_of(ivy) * 1.1, ivies[rng.integers(len(ivies))]
            else:
                # A cushion on the lower edge.
                x = half / 2 + half * 0.42 * np.clip(rng.normal(0, 0.52), -1, 1)
                high = half * 0.86 * np.sqrt(max(1 - ((x - half / 2) / (half * 0.5)) ** 2, 0)) * (0.86 + 0.14 * np.sin(x * 0.045 + number * 2))
                y = half - 8 - high * rng.uniform(0, 1) ** 0.8
                size, tone, picture = rng.uniform(44, 76), 0.7 * grey_of(green), rounds[rng.integers(len(rounds))]
            shade = (0.42 + 0.75 * depth) * rng.uniform(0.75, 1.2)
            stamp(number, picture, x, y, size, rng.uniform(0, 2 * np.pi), tone * shade * np.array((rng.uniform(0.95, 1.2), 1, 0.8)), rng.uniform(0.55, 1))
            if not hangs and depth > 0.35 and rng.uniform() < 0.62:
                kinds = {"red": ("flower_red",), "pink": ("flower_pink", "flower_white"), "yellow": ("flower_yellow", "flower_white", "flower_yellow")}[name]
                paint = np.array(k.colour(kinds[rng.integers(len(kinds))])) * GREY * rng.uniform(0.7, 1.1)
                bx, by = x, half - 14 - high * rng.uniform(0.35, 1.0)
                for _ in range(rng.integers(3, 8)):
                    stamp(number, blossom, bx + rng.normal(0, 10), by + rng.normal(0, 8), rng.uniform(15, 25), rng.uniform(0, 6), paint * rng.uniform(0.75, 1.1), rng.uniform(0.6, 1))
    # What is a hole gets the average colour, so that no dark rim shows from afar.
    for number in range(4):
        at = slice(number // 2 * half, (number // 2 + 1) * half), slice(number % 2 * half, (number % 2 + 1) * half)
        there = solid[at] > 0.5
        light[at] = np.where(there[..., None], light[at], light[at][there].mean(0))
    return k.add_sheet(coded(np.clip(light, 0, 1)), solid[..., None])


# ---- Forms

class Street(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(2201)
        self.sheet = painted(k)
        k.dice(2202)
        self.plants = tufts(k)
        self.iron, self.steel, self.wood, self.stone = (k.surface(name) for name in ("steel_painted", "steel_painted", "planks_painted", "concrete_stained"))
        self.graphite, self.zinc = k.colour("steel_graphite", 0.75), k.colour("galvanised")

    def lathe(self, rows, sides, sheet, colour, about=(0, 0), flutes=0.0, sees=None, caps=True):
        """Round, from below to above: pairs of height and radius. Edges are sharp where two rows have the same height or a steep turn."""
        rows, wide = np.asarray(rows, float), self.k.wide(sheet)
        q = np.linspace(0, 2 * np.pi, sides + 1)
        out = []
        for (z0, r0), (z1, r1) in zip(rows[:-1], rows[1:]):
            if abs(z1 - z0) + abs(r1 - r0) < 1e-6:
                continue
            uneven = 1 - flutes * (np.arange(sides + 1) % 2)
            ring = lambda r, z: np.column_stack([about[0] + r * uneven * np.cos(q), about[1] + r * uneven * np.sin(q), np.full(sides + 1, z)])
            n = unit(np.column_stack([np.cos(q) * (z1 - z0), np.sin(q) * (z1 - z0), np.full(sides + 1, r0 - r1)]))
            round_, along = max(1, round(2 * np.pi * max(r0, r1) / wide * 4)) / 4, np.hypot(z1 - z0, r1 - r0) / wide
            uv = np.concatenate([np.column_stack([q / q[-1] * round_, np.full(sides + 1, along)]), np.column_stack([q / q[-1] * round_, np.zeros(sides + 1)])])
            m = sides + 1
            t = [[i, i + 1, m + i + 1] for i in range(sides)] + [[i, m + i + 1, m + i] for i in range(sides)]
            p = np.concatenate([ring(r0, z0), ring(r1, z1)])
            see = self.open(p, np.concatenate([n, n])) if sees is None else sees
            out.append(shape(p, uv, np.concatenate([n, n]), see, colour, sheet, 1, t))
        if caps and rows[-1][1] > 0.01:
            z, r = rows[-1]
            p = np.column_stack([about[0] + r * np.cos(q[:-1]), about[1] + r * np.sin(q[:-1]), np.full(sides, z)])
            out.append(shape(p, (p[:, :2] - about + r) / wide, (0, 0, 1), 0.95, colour, sheet, 1, [[0, i, i + 1] for i in range(1, sides - 1)]))
        return out

    @staticmethod
    def open(p, n):
        """How much sky it sees: less near the ground, and from below."""
        return np.clip(0.62 + 0.14 * p[:, 2:3] + 0.22 * n[:, 2:3], 0.25, 0.97)

    def tube(self, places, radius, sides, sheet, colour, closed=False):
        """Round and smooth along all places."""
        p, wide = np.asarray(places, float), self.k.wide(sheet)
        way = unit(np.roll(p, -1, 0) - np.roll(p, 1, 0)) if closed else unit(np.gradient(p, axis=0))
        if closed:
            p, way = np.concatenate([p, p[:1]]), np.concatenate([way, way[:1]])
        side = np.cross(way, (0, 0, 1.0))
        side = np.where(np.linalg.norm(side, axis=1, keepdims=True) > 0.05, side, np.cross(way, (0, 1.0, 0)))
        # The same way round all along, or it would be twisted.
        for i in range(1, len(side)):
            side[i] = side[i] if side[i] @ side[i - 1] >= 0 else -side[i]
        side = unit(side)
        up = np.cross(side, way)
        q = np.linspace(0, 2 * np.pi, sides + 1)
        n = np.cos(q)[None, :, None] * side[:, None] + np.sin(q)[None, :, None] * up[:, None]
        long = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]) / wide
        uv = np.stack(np.broadcast_arrays(q[None] / q[-1] * 0.25, long[:, None]), -1)
        m, c = sides + 1, np.asarray(p)[:, None] + radius * n
        t = [t_ for j in range(len(p) - 1) for i in range(sides) for t_ in ([j * m + i, j * m + i + 1, (j + 1) * m + i + 1], [j * m + i, (j + 1) * m + i + 1, (j + 1) * m + i])]
        c, n = c.reshape(-1, 3), n.reshape(-1, 3)
        return [self.outward(shape(c, np.clip(uv.reshape(-1, 2), 0, 15.9), n, self.open(c, n), colour, sheet, 1, t))]

    @staticmethod
    def outward(one):
        """Turns those triangles round whose front looks against their corners' normals."""
        c, t = one
        flat = np.cross(c[t[:, 1], :3] - c[t[:, 0], :3], c[t[:, 2], :3] - c[t[:, 0], :3])
        wrong = (flat * c[t, 5:8].sum(1)).sum(1) < 0
        t = t.copy()
        t[wrong] = t[wrong][:, ::-1]
        return c, t

    def shown(self, corners, area, colour=(1, 1, 1), sheet=None, both=False, bark=1, sees=0.85, normal=None):
        """A part of a sheet on four corners: lower left, lower right, upper right, upper left, as seen from outside."""
        x0, y0, x1, y1 = np.array(area, float) + (1, 1, -1, -1)
        c = np.asarray(corners, float)
        n = unit(np.cross(c[1] - c[0], c[3] - c[0])) if normal is None else normal
        uv = np.array([(x0, y1), (x1, y1), (x1, y0), (x0, y0)]) / SIDE
        sheet = self.sheet if sheet is None else sheet
        out = [shape(c, uv, n, sees, colour, sheet, bark, [[0, 1, 2], [0, 2, 3]])]
        if both:
            out.append(shape(c, uv, -np.asarray(n) if normal is None else n, sees, colour, sheet, bark, [[0, 2, 1], [0, 3, 2]]))
        return out

    # ---- Lamps

    def lamp_old(self, level):
        """Cast iron, with a lantern of six panes."""
        sides, dark = (12, 8, 5)[level], self.graphite
        iron = lambda rows, flutes=0.0, n=sides: self.lathe(rows, n, self.iron, dark, flutes=flutes)
        if level == 2:
            out = iron([(FOOT, 0.17), (0.9, 0.12), (1.0, 0.07), (LAMP - 0.65, 0.045)])
        else:
            out = iron([(FOOT, 0.20), (0.16, 0.20), (0.20, 0.165), (0.72, 0.145), (0.76, 0.17), (0.82, 0.17), (0.90, 0.115), (1.02, 0.085)])
            out += iron([(1.02, 0.074), (2.7, 0.058)], 0.16 if level == 0 else 0)
            out += iron([(2.66, 0.075), (2.72, 0.085), (2.80, 0.062)]) + iron([(2.80, 0.056), (LAMP - 0.95, 0.045)], 0.16 if level == 0 else 0)
            out += iron([(LAMP - 0.97, 0.06), (LAMP - 0.91, 0.075), (LAMP - 0.85, 0.05), (LAMP - 0.72, 0.05), (LAMP - 0.66, 0.15)])
            # The bar for the ladder of whoever cleans it.
            out += self.tube([(-0.36, 0, LAMP - 1.05), (0.36, 0, LAMP - 1.05)], 0.016, 6 if level == 0 else 4, self.iron, dark)
            if level == 0:
                for x in (-0.36, 0.36):
                    out += self.lathe([(LAMP - 1.085, 0.005), (LAMP - 1.05, 0.035), (LAMP - 1.015, 0.005)], 8, self.iron, dark, (x, 0), caps=False)
                    out += self.tube([(np.sign(x) * 0.05, 0, LAMP - 1.30), (np.sign(x) * 0.20, 0, LAMP - 1.24), (np.sign(x) * 0.24, 0, LAMP - 1.06)], 0.010, 5, self.iron, dark)
        low, high, r0, r1 = LAMP - 0.65, LAMP - 0.10, 0.145, 0.235
        corner = lambda i, r, z: (r * np.cos(np.pi / 3 * i), r * np.sin(np.pi / 3 * i), z)
        for i in range(6):
            out += self.shown([corner(i, r0, low), corner(i + 1, r0, low), corner(i + 1, r1, high), corner(i, r1, high)], PANE, sees=0.9)
            if level < 2:
                out += self.beam(corner(i, r0 + 0.004, low), corner(i, r1 + 0.004, high), (0.022, 0.026)[level], self.iron, dark)
        n = 6 if level < 2 else 5
        out += iron([(high - 0.01, r1 + 0.005), (high, 0.275), (high + 0.03, 0.275), (LAMP + 0.10, 0.13), (LAMP + 0.13, 0.10), (LAMP + 0.20, 0.085)] if level < 2 else [(high, 0.27), (LAMP + 0.2, 0.07)], 0, n)
        return together(out + iron([(LAMP + 0.20, 0.045), (LAMP + 0.25, 0.05), (LAMP + 0.34, 0.004)], 0, max(n, sides // 2)))

    def lamp_new(self, level):
        """A plain post of zinc with an opal glass below a flat lid. The door for its fuses looks away from the road."""
        sides = (14, 8, 5)[level]
        out = self.lathe([(FOOT, 0.078), (1.15, 0.076), (1.19, 0.052), (LAMP - 0.62, 0.042)], sides, self.steel, self.zinc)
        out += self.lathe([(LAMP - 0.64, 0.05), (LAMP - 0.58, 0.135), (LAMP - 0.52, 0.135)], sides, self.steel, self.graphite)
        q = np.linspace(0, 2 * np.pi, sides + 1)
        for a, b in zip(q[:-1], q[1:]):
            at = lambda t, r, z: (r * np.cos(t), r * np.sin(t), z)
            out += self.shown([at(a, 0.118, LAMP - 0.53), at(b, 0.118, LAMP - 0.53), at(b, 0.118, LAMP - 0.08), at(a, 0.118, LAMP - 0.08)], PANE, sees=0.9)
        out += self.lathe([(LAMP - 0.09, 0.10), (LAMP - 0.085, 0.34), (LAMP - 0.045, 0.345), (LAMP + 0.02, 0.10)], sides + 2, self.steel, self.graphite)
        if level == 0:
            out += self.box((-0.045, 0.045), (0.06, 0.082), (0.45, 0.95), self.steel, self.k.colour("galvanised", 0.8))
            out += self.lathe([(FOOT, 0.12), (0.03, 0.12), (0.05, 0.08)], sides, self.steel, self.k.colour("galvanised", 0.7))
        return together(out)

    # ---- To sit on

    @staticmethod
    def lying(parts):
        """The same with the grain of its planks along x, and not upright."""
        out = []
        for c, t in parts:
            c = c.copy()
            c[:, [3, 4]] = c[:, [4, 3]]
            out.append((c, t))
        return out

    def bench(self, level, paint):
        """1.8 m of slats between sides of cast iron. One sits 0.45 m high, looking to -y."""
        wood, out = self.k.colour(paint), []
        # Seat and back as a line from the front to the top.
        seat = [(-0.25, 0.440), (-0.13, 0.452), (-0.01, 0.446), (0.11, 0.436)]
        back = [(0.205, 0.56), (0.235, 0.68), (0.268, 0.80)]
        if level == 2:
            out += self.lying(self.box((-0.9, 0.9), (-0.30, 0.16), (0.42, 0.455), self.wood, wood))
            for y, order in ((0.20, 1), (0.215, -1)):
                corners = [(-0.9, y, 0.52), (0.9, y, 0.52), (0.9, y + 0.075, 0.85), (-0.9, y + 0.075, 0.85)]
                out += self.lying([self.face(corners[::order], self.wood, wood)])
            for x in (-0.72, 0.72):
                # Legs, not plates: this is the shape that one mostly sees from a car.
                for places in ([(x, -0.31, -0.1), (x, -0.25, 0.60)], [(x, 0.32, -0.1), (x, 0.19, 0.44)], [(x, -0.25, 0.60), (x, 0.23, 0.63)]):
                    out += self.tube(places, 0.024, 3, self.iron, self.graphite)
            return together(out)
        for i, (y, z) in enumerate(seat):
            out += self.lying(self.box((-0.9, 0.9), (y - 0.049, y + 0.049), (z - 0.032, z), self.wood, self.k.colour(paint, 0.88 + 0.08 * (i * 2 % 3))))
        for i, (y, z) in enumerate(back):
            tilt = np.array([0.026, 0.096]) / 2
            a, b = (y - tilt[0], z - tilt[1]), (y + tilt[0], z + tilt[1])
            tone = self.k.colour(paint, 0.94 + 0.07 * (i % 2))
            slat = [self.face([(-0.9, *a), (0.9, *a), (0.9, *b), (-0.9, *b)], self.wood, tone),
                    self.face([(0.9, a[0] + 0.03, a[1]), (-0.9, a[0] + 0.03, a[1]), (-0.9, b[0] + 0.03, b[1]), (0.9, b[0] + 0.03, b[1])], self.wood, tone),
                    self.face([(-0.9, *b), (0.9, *b), (0.9, b[0] + 0.03, b[1]), (-0.9, b[0] + 0.03, b[1])], self.wood, tone)]
            out += self.lying(slat)
            for x, order in ((-0.9, -1), (0.9, 1)):
                out.append(self.face([(x, *a), (x, a[0] + 0.03, a[1]), (x, b[0] + 0.03, b[1]), (x, *b)][::order], self.wood, tone))
        n = 6 if level == 0 else 3
        for x in (-0.72, 0.72):
            front = [(x, -0.33, FOOT), (x, -0.30, 0.03), (x, -0.235, 0.20), (x, -0.27, 0.40)]
            rear = [(x, 0.36, FOOT), (x, 0.31, 0.03), (x, 0.19, 0.22), (x, 0.185, 0.42), (x, 0.235, 0.60), (x, 0.315, 0.87)]
            out += self.tube(front, 0.022, n, self.iron, self.graphite) + self.tube(rear, 0.022, n, self.iron, self.graphite)
            out += self.tube([(x, -0.27, 0.40), (x, 0.19, 0.395)], 0.020, n, self.iron, self.graphite)
            # Its arm, which ends in a curl.
            arm = [(x, 0.235, 0.62), (x, 0.05, 0.665), (x, -0.16, 0.655), (x, -0.27, 0.60), (x, -0.265, 0.52), (x, -0.245, 0.42)]
            out += self.tube(arm if level == 0 else arm[::2] + arm[-1:], 0.017, n, self.iron, self.graphite)
            if level == 0:
                out += self.tube([(x, -0.235, 0.20), (x, -0.08, 0.30), (x, 0.06, 0.30), (x, 0.19, 0.22)], 0.014, 5, self.iron, self.graphite)
        return together(out)

    def bench_quay(self, level):
        """2.4 m of thick planks on two blocks of concrete, without a back: one sits on both sides, 0.46 m high."""
        out = []
        for x in (-0.75, 0.75):
            out += self.box((x - 0.14, x + 0.14), (-0.22, 0.22), (FOOT, 0.385), self.stone, self.k.colour("concrete_old"))
        count = (4, 2, 1)[level]
        wide = 0.52 / count
        for i in range(count):
            y = -0.26 + wide * (i + 0.5)
            half = wide / 2 - (0.007 if count > 1 else 0)
            out += self.lying(self.box((-1.2, 1.2), (y - half, y + half), (0.385, 0.46), self.k.surface("planks_grey"), self.k.colour("planks_grey", 0.9 + 0.1 * (i % 2))))
        return together(out)

    # ---- Small things of the street

    def bin_round(self, level):
        """Steel with holes in it on three feet, below a lid that keeps the rain out."""
        sides, paint = (16, 9, 6)[level], self.k.colour("steel_graphite")
        q = np.linspace(0, 2 * np.pi, sides + 1)
        at = lambda t, r, z: (r * np.cos(t), r * np.sin(t), z)
        out = []
        for i, (a, b) in enumerate(zip(q[:-1], q[1:])):
            x0, y0, x1, y1 = HOLES
            part = (x0 + 90 * (i % 2), y0, x0 + 90 * (i % 2 + 1), y1)
            four = self.shown([at(a, 0.215, 0.07), at(b, 0.215, 0.07), at(b, 0.225, 0.80), at(a, 0.225, 0.80)], part, paint, sees=[[0.6], [0.6], [0.8], [0.8]])
            out += four
        out += self.lathe([(0.03, 0.19), (0.07, 0.222)], sides, self.steel, paint, caps=False)
        out += self.lathe([(0.78, 0.232), (0.82, 0.236)], sides, self.steel, paint, caps=False) + self.lathe([(0.815, 0.236), (0.80, 0.19), (0.62, 0.18)], sides, self.k.surface("rubber_old"), self.k.colour("rubber"), sees=0.25)
        out += self.lathe([(0.955, 0.10), (0.96, 0.25), (0.985, 0.25), (1.03, 0.12), (1.04, 0.02)], sides, self.steel, self.k.colour("steel_graphite", 1.15), caps=False)
        if level < 2:
            for t in (0.5, 0.5 + 2.094, 0.5 + 4.189):
                out += self.tube([at(t, 0.205, FOOT), at(t, 0.205, 0.80), at(t, 0.205, 0.97)], 0.011, 5 if level == 0 else 3, self.steel, paint)
        return together(out)

    def bin_wood(self, level):
        """A square one with slats of wood round a drum of zinc."""
        out, half = [], 0.245
        paint = self.k.colour("planks_grey")
        plank = self.k.surface("planks_grey")
        if level == 2:
            out += self.box((-half, half), (-half, half), (0.05, 0.84), plank, paint)
        else:
            count = (5, 1)[level]
            for turn in range(4):
                c, s = (1, 0, -1, 0)[turn], (0, 1, 0, -1)[turn]
                for i in range(count):
                    wide = 2 * half / count
                    x = -half + wide * (i + 0.5)
                    piece = self.box((x - wide / 2 + 0.008, x + wide / 2 - 0.008), (-half, -half + 0.022), (0.05, 0.82), plank, self.k.colour("planks_grey", 0.86 + 0.09 * ((i * 2 + turn) % 4)))
                    out += [moved(one, turn=np.arctan2(s, c)) for one in piece]
            for x in (-0.2, 0.2):
                for y in (-0.2, 0.2):
                    out += self.box((x - 0.02, x + 0.02), (y - 0.02, y + 0.02), (FOOT, 0.86), self.steel, self.graphite)
        out += self.lathe([(0.74, 0.18), (0.75, 0.18)], 6 + 4 * (level == 0), self.k.surface("rubber_old"), self.k.colour("rubber"), sees=0.2)
        # Its rim, and the hole in it.
        ring = lambda r, z: [(-r, -r, z), (r, -r, z), (r, r, z), (-r, r, z)]
        a, b, c = ring(half + 0.012, 0.86), ring(0.165, 0.86), ring(half + 0.012, 0.825)
        for i in range(4):
            j = (i + 1) % 4
            out.append(self.face([a[i], a[j], b[j], b[i]], self.steel, self.graphite, sees=0.95))
            out.append(self.face([c[i], c[j], a[j], a[i]], self.steel, self.graphite, sees=0.8))
            out.append(self.face([(*b[j][:2], 0.74), (*b[i][:2], 0.74), b[i], b[j]], self.steel, self.graphite, sees=0.4))
        return together(out)

    def letter_box(self, level):
        """Slate grey on a post, with a rounded lid. Its slot looks to -y."""
        paint, dark = self.k.colour("wood_grey", 1.1), self.graphite
        half, deep, low, high = 0.20, 0.15, 0.72, 1.24
        steps = (8, 4, 2)[level]
        q = np.linspace(0, np.pi, steps + 1)
        # Its lid is round from one side to the other.
        arch = [(half * np.cos(a), high + 0.10 * np.sin(a)) for a in q]
        out = self.shown([(-half, -deep, low), (half, -deep, low), (half, -deep, high), (-half, -deep, high)], BOX_FRONT, sees=0.85)
        out.append(self.face([(half, deep, low), (-half, deep, low), (-half, deep, high), (half, deep, high)], self.steel, paint, sees=0.85))
        for x, order in ((half, 1), (-half, -1)):
            out.append(self.face([(x, -deep, low), (x, deep, low), (x, deep, high), (x, -deep, high)][::order], self.steel, paint, sees=0.85))
        out.append(self.face([(-half, deep, low), (half, deep, low), (half, -deep, low), (-half, -deep, low)], self.steel, dark, sees=0.3))
        for y, order in ((-deep - 0.015, 1), (deep + 0.015, -1)):
            out.append(self.face([(x * 1.04, y, z) for x, z in arch][::order], self.steel, paint, sees=0.9))
        for (x0, z0), (x1, z1) in zip(arch[:-1], arch[1:]):
            y = deep + 0.015
            out.append(self.face([(x0 * 1.04, -y, z0), (x0 * 1.04, y, z0), (x1 * 1.04, y, z1), (x1 * 1.04, -y, z1)], self.steel, paint, sees=0.95))
        out += self.lathe([(FOOT, 0.045), (low, 0.045)], (10, 6, 4)[level], self.steel, dark, caps=False)
        if level < 2:
            out += self.lathe([(FOOT, 0.13), (0.025, 0.13), (0.04, 0.06)], (12, 8)[level], self.steel, dark)
            out += self.lathe([(low - 0.05, 0.05), (low - 0.002, 0.11)], (10, 6)[level], self.steel, dark, caps=False)
        return together(out)

    def signpost(self, level, fingers):
        """A post with arms that point to places of the town: the word, how high, and which way in degrees, 0 to the right."""
        paint = self.k.colour("steel_graphite", 0.7)
        out = self.lathe([(FOOT, 0.065), (0.45, 0.062), (0.50, 0.042), (3.05, 0.036)] if level < 2 else [(FOOT, 0.055), (3.05, 0.038)], (10, 7, 4)[level], self.steel, paint)
        if level < 2:
            out += self.lathe([(3.05, 0.03), (3.10, 0.055), (3.15, 0.045), (3.19, 0.005)], (10, 6)[level], self.steel, paint, caps=False)
        for word, z, turn in fingers:
            x0, y0, x1, y1 = FINGERS[WORDS.index(word)]
            long, tall, thick = 0.86, 0.155, 0.012
            tip, cut = 0.045 + long, 0.045 + long * (1 - 52 / (x1 - x0))
            parts = []
            # From its front the word runs to the tip, and from behind towards the post.
            u = lambda x: (x - 0.045) / long
            for side in (-1, 1):
                five = [(0.045, side * thick, z), (cut, side * thick, z), (tip, side * thick, z + tall / 2), (cut, side * thick, z + tall), (0.045, side * thick, z + tall)]
                if side < 0:
                    uv = [(x0 + 1 + u(x) * (x1 - x0 - 2), y1 - 1 - (h - z) / tall * (y1 - y0 - 2)) for x, _, h in five]
                else:
                    # The same picture must read from left to right there too, so it is moved, not mirrored.
                    uv = [(x0 + 1 + (1 - u(x)) * (x1 - x0 - 2) * 0.93 + 0, y1 - 1 - (h - z) / tall * (y1 - y0 - 2)) for x, _, h in five]
                    five, uv = five[::-1], uv[::-1]
                parts.append(shape(five, np.array(uv) / SIDE, (0, side, 0.12), 0.9, (1, 1, 1), self.sheet, 1, [[0, 1, 2], [0, 2, 3], [0, 3, 4]]))
            if level == 0:
                rim = [(0.045, z), (cut, z), (tip, z + tall / 2), (cut, z + tall), (0.045, z + tall)]
                for (xa, za), (xb, zb) in zip(rim, rim[1:] + rim[:1]):
                    parts.append(self.face([(xa, thick, za), (xb, thick, zb), (xb, -thick, zb), (xa, -thick, za)][::-1], self.steel, paint, sees=0.8))
                parts += self.lathe([(z + 0.01, 0.052), (z + tall - 0.01, 0.052)], 10, self.steel, paint)
            out += [moved(one, turn=np.radians(turn)) for one in parts]
        return together(out)

    def hydrant(self, level):
        """A pillar with two mouths and a cap to turn, in red that the sun and the salt have dulled."""
        n, red, grey = (14, 8, 5)[level], self.k.colour("steel_oxide", 1.05), self.k.colour("steel_grey", 0.8)
        if level == 2:
            return together(self.lathe([(FOOT, 0.10), (0.72, 0.09), (0.74, 0.12), (0.92, 0.02)], n, self.steel, red))
        out = self.lathe([(FOOT, 0.15), (0.05, 0.15), (0.07, 0.10), (0.20, 0.095), (0.62, 0.085), (0.64, 0.125), (0.70, 0.125), (0.72, 0.115), (0.82, 0.09), (0.87, 0.03)], n, self.steel, red)
        out += self.lathe([(0.87, 0.028), (0.93, 0.024)], 5, self.steel, grey)
        for side in (-1, 1):
            mouth = self.lathe([(0.06, 0.055), (0.155, 0.055), (0.16, 0.07), (0.20, 0.07), (0.215, 0.03)], (10, 6)[level], self.steel, grey)
            for c, t in mouth:
                # From upright to lying: it looks to the side.
                for i in (0, 5):
                    x, y, z = c[:, i].copy(), c[:, i + 1].copy(), c[:, i + 2].copy()
                    c[:, i], c[:, i + 1], c[:, i + 2] = side * z, y * side, x + (0.52 if i == 0 else 0)
                out.append(self.outward((c, t)))
        return together(out)

    # ---- Planters

    def tuft(self, name, x, y, z, wide, high, turn, sees=0.8, lean=0.0):
        """One card with leaves, seen from both sides. `lean` moves its upper edge."""
        number, half = TUFTS[name], SIDE // 2
        area = (number % 2 * half, number // 2 * half, (number % 2 + 1) * half, (number // 2 + 1) * half)
        c, s = np.cos(turn), np.sin(turn)
        ends = [(x - c * wide / 2, y - s * wide / 2), (x + c * wide / 2, y + s * wide / 2)]
        corners = [(*ends[0], z), (*ends[1], z), (ends[1][0] - s * lean, ends[1][1] + c * lean, z + high), (ends[0][0] - s * lean, ends[0][1] + c * lean, z + high)]
        up = np.array([(-0.5 * c, -0.5 * s, 0.6), (0.5 * c, 0.5 * s, 0.6), (0.4 * c, 0.4 * s, 1.0), (-0.4 * c, -0.4 * s, 1.0)])
        dark = np.array([[sees * 0.6], [sees * 0.6], [sees], [sees]])
        return self.shown(corners, area, sheet=self.plants, bark=0, sees=dark, normal=unit(up))

    def planter_tub(self, level, flowers):
        """A round tub of concrete, 1 m across."""
        self.k.dice(2210 + TUFTS[flowers])
        n, tone = (18, 10, 7)[level], self.k.colour("concrete_old", 1.1)
        rows = [(FOOT, 0.34), (0.03, 0.34), (0.06, 0.36), (0.40, 0.475), (0.42, 0.50), (0.50, 0.50)] if level < 2 else [(FOOT, 0.34), (0.42, 0.49), (0.50, 0.50)]
        out = self.lathe(rows, n, self.stone, tone, caps=False)
        out += self.lathe([(0.50, 0.50), (0.501, 0.44), (0.44, 0.43)], n, self.stone, tone, sees=0.8, caps=False)
        out += self.lathe([(0.435, 0.44), (0.44, 0.44)], n, self.k.surface("bark"), self.k.colour("earth"), sees=0.45)
        cards = (9, 5, 3)[level]
        for i in range(cards):
            turn = np.pi * i / cards + self.k.rng.uniform(-0.15, 0.15)
            by = self.k.rng.uniform(-0.17, 0.17) if level < 2 else 0.0
            out += self.tuft(flowers, -np.sin(turn) * by, np.cos(turn) * by, 0.42, 1.02 - 0.5 * abs(by), 0.46 * self.k.rng.uniform(0.85, 1.1), turn, 0.9)
        # Ivy over its rim.
        for i in range((5, 3, 0)[level]):
            turn = 2 * np.pi * i / (5, 3, 1)[level] + self.k.rng.uniform(-0.4, 0.4)
            out += self.tuft("ivy", 0.515 * np.sin(turn), -0.515 * np.cos(turn), 0.50 - 0.34, 0.46, 0.36, turn, 0.85, 0.0)
        return together(out)

    def planter_box(self, level, flowers, paint):
        """A trough of planks, 1.5 m long."""
        self.k.dice(2220 + TUFTS[flowers])
        x, y, high, out = 0.75, 0.24, 0.46, []
        plank = lambda i: self.k.colour(paint, 0.88 + 0.08 * (i * 2 % 3))
        if level == 2:
            out += self.lying(self.box((-x, x), (-y, y), (0.02, high), self.wood, self.k.colour(paint), top=False))
        else:
            count = (3, 1)[level]
            tall = (high - 0.04) / count
            for i in range(count):
                gap = 0.005 if count > 1 else 0
                out += self.lying(self.box((-x, x), (-y, y), (0.04 + tall * i + gap, 0.04 + tall * (i + 1) - gap), self.wood, plank(i), top=False))
            for a in (-x, x):
                for b in (-y, y):
                    out += self.box((a - 0.04, a + 0.04), (b - 0.04, b + 0.04), (FOOT, high + 0.03), self.wood, plank(1))
        rim = lambda a, b: [(-a, -b, high), (a, -b, high), (a, b, high), (-a, b, high)]
        outer, inner = rim(x, y), rim(x - 0.04, y - 0.04)
        for i in range(4):
            out.append(self.face([outer[i], outer[(i + 1) % 4], inner[(i + 1) % 4], inner[i]], self.wood, plank(0), sees=0.9))
        out.append(self.face([(a, b, high - 0.03) for a, b, _ in rim(x - 0.03, y - 0.03)], self.k.surface("bark"), self.k.colour("earth"), sees=0.45))
        spots = [(-0.46, -0.05), (0.02, 0.04), (0.47, -0.03)] if level < 2 else [(0, 0)]
        for i, (a, b) in enumerate(spots):
            for j in range((4, 2, 2)[level]):
                turn = np.pi * j / (4, 2, 2)[level] + (0.35 if level < 2 else 0) + self.k.rng.uniform(-0.2, 0.2)
                wide = 0.72 if level < 2 else (1.7, 0.6)[j]
                out += self.tuft(flowers, a, b, high - 0.04, wide, 0.44 * self.k.rng.uniform(0.85, 1.12), turn if level < 2 else np.pi / 2 * j, 0.9)
        if level < 2:
            for a in (-0.42, 0.1, 0.5)[: (3, 2)[level]]:
                out += self.tuft("ivy", a, -y - 0.012, high - 0.30, 0.5, 0.32, 0.0, 0.85)
        return together(out)

    # ---- Bicycles

    def bicycle(self, level, paint, basket=False, steer=0.0, roll=0.0, sporty=False):
        """1.8 m long, along x with its front to the right. `roll` tips it to +y, in degrees, and `steer` turns its front wheel."""
        colour = self.k.colour(paint)
        r, out, front = 0.345, [], []
        n = (6, 3, 3)[level]
        rear, low, seat, head, fork = (np.array(p) for p in ((-0.53, 0, r), (-0.07, 0, 0.28), (-0.235, 0, 0.80), (0.355, 0, 0.84 if sporty else 0.80), (0.555, 0, r)))
        steel = lambda a, b, thick, tone=colour, sheet=self.steel, sides=n: self.tube([a, b], thick, sides, sheet, tone)
        neck = head + (fork - head) * 0.16
        # The frame of a town bicycle has no upper bar, so that one can step through.
        out += steel(low, neck, 0.017) + steel(low, seat, 0.016)
        out += steel(head, seat, 0.014) if sporty else steel(neck + (-0.03, 0, -0.10), low + (seat - low) * 0.42, 0.015)
        for y in (-0.05, 0.05) if level == 0 else (0,):
            out += steel(rear + (0, y, 0), low + (0, y / 2, 0), 0.010) + steel(rear + (0, y, 0), seat + (0.03, y / 3, -0.08), 0.009)
        post = seat + (-0.03, 0, 0.12)
        out += steel(seat, post, 0.012, self.zinc)
        # Saddle
        leather = self.k.colour("varnish", 0.5)
        rubber = self.k.surface("rubber_old")
        top = post + (0, 0, 0.055)
        outline = [(-0.13, -0.085), (-0.06, -0.075), (0.15, -0.02), (0.15, 0.02), (-0.06, 0.075), (-0.13, 0.085)]
        out.append(self.face([(top[0] + a, b, top[2]) for a, b in outline], rubber, leather, sees=0.95))
        for (a, b), (c, d) in zip(outline, outline[1:] + outline[:1]):
            out.append(self.face([(top[0] + a * 0.9, b * 0.7, top[2] - 0.05), (top[0] + c * 0.9, d * 0.7, top[2] - 0.05), (top[0] + c, d, top[2]), (top[0] + a, b, top[2])], rubber, leather, sees=0.7))
        # Fork and handlebar, which turn with the front wheel.
        for y in (-0.05, 0.05) if level == 0 else (0,):
            front += steel(fork + (0, y, 0), neck + (0.01, y * 0.7, -0.02), 0.011)
        stem = head + (head - fork) * 0.30
        front += steel(neck, stem, 0.014, self.zinc)
        bar = [(-0.17, -0.29, 0.02), (-0.04, -0.27, 0.035), (0.0, -0.10, 0.0), (0.0, 0.10, 0.0), (-0.04, 0.27, 0.035), (-0.17, 0.29, 0.02)] if not sporty else [(0.05, -0.28, 0.0), (0.02, 0, 0.0), (0.05, 0.28, 0.0)]
        front += self.tube([stem + p for p in bar], 0.011, n, self.steel, self.zinc)
        if level == 0:
            for a, b in ((bar[0], bar[1]), (bar[-1], bar[-2])):
                a, b = np.array(a), np.array(b)
                front += steel(stem + a, stem + a + (b - a) * (0.8 if not sporty else 0.35), 0.016, self.k.colour("rubber"), rubber)
        # Wheels: a card with spokes, and round it a tyre that has a thickness.
        for middle, into in ((rear, out), (fork, front)):
            corners = [middle + (x * r, 0, z * r) for x, z in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            into += self.shown(corners, WHEEL, both=True, sees=0.75)
            if level < 2:
                count = (24, 12)[level]
                q = np.arange(count) / count * 2 * np.pi
                into += self.tube([middle + (0.955 * r * np.cos(a), 0, 0.955 * r * np.sin(a)) for a in q], 0.019, (6, 3)[level], rubber, self.k.colour("rubber"), True)
        # Mudguards
        if not sporty and level < 2:
            for middle, into, a, b in ((rear, out, 0.25, 3.35), (fork, front, 0.45, 2.75)):
                q = np.linspace(a, b, (9, 5)[level])
                for a0, a1 in zip(q[:-1], q[1:]):
                    at = lambda a, y, s=0: middle + ((1.10 * r - s) * np.cos(a), y, (1.10 * r - s) * np.sin(a))
                    into.append(self.face([at(a0, -0.027), at(a0, 0.027), at(a1, 0.027), at(a1, -0.027)], self.steel, colour, sees=0.85))
                    if level == 0:
                        into.append(self.face([at(a1, -0.027, 0.003), at(a1, 0.027, 0.003), at(a0, 0.027, 0.003), at(a0, -0.027, 0.003)], self.steel, colour, sees=0.4))
        # Cranks, pedals and what covers the chain
        if level < 2:
            q = np.linspace(0, 2 * np.pi, (13, 7)[level])[:-1]
            for y, order in ((-0.055, 1), (-0.048, -1)):
                disc = [low + (0.095 * np.cos(a), y, 0.095 * np.sin(a)) for a in q]
                out.append(self.face(disc[::order], self.steel, self.graphite, sees=0.6))
            if not sporty:
                guard = [low + (0.06, -0.062, 0.075), rear + (-0.03, -0.062, 0.055), rear + (-0.03, -0.062, -0.02), low + (0.06, -0.062, -0.06)]
                out.append(self.face(guard[::-1], self.steel, colour, sees=0.7) if np.cross(guard[1] - guard[0], guard[2] - guard[0])[1] > 0 else self.face(guard, self.steel, colour, sees=0.7))
        if level == 0:
            for y in (-1, 1):
                end = low + (y * 0.12, 0.10 * y, -y * 0.11)
                out += steel(low + (0, 0.07 * y, 0), end, 0.009, self.zinc)
                out += self.box((end[0] - 0.045, end[0] + 0.045), sorted((end[1], end[1] + 0.09 * y)), (end[2] - 0.012, end[2] + 0.012), rubber, self.k.colour("rubber"))
        if not sporty and level < 2:
            # Carrier, stand and a lamp.
            for y in (-0.055, 0.055) if level == 0 else (0,):
                out += self.tube([rear + (-0.24, y, 0.395), rear + (0.02, y, 0.395), seat + (-0.0, y * 0.4, -0.07)], 0.007, 4 if level == 0 else 3, self.steel, self.zinc)
                out += steel(rear + (0, y, 0), rear + (-0.14, y, 0.395), 0.005, self.zinc, sides=3)
            out += steel(rear + (0.08, 0.05, -0.02), (rear[0] + 0.02, 0.17, 0.0), 0.008, self.zinc, sides=3)
            if level == 0:
                lamp = neck + (0.075, 0, 0.0)
                front += self.box((lamp[0] - 0.03, lamp[0] + 0.03), (-0.03, 0.03), (lamp[2] - 0.03, lamp[2] + 0.03), self.steel, self.zinc)
        if basket:
            # Woven willow before the handlebar.
            ropes, tone = self.k.surface("rope_net"), self.k.colour("rope_hemp", 0.75)
            a, b = np.array((stem[0] + 0.06, stem[0] + 0.33)), np.array((-0.17, 0.17))
            z0, z1 = stem[2] - 0.20, stem[2] + 0.03
            bottom = [(a[0] + 0.03, b[0] + 0.03), (a[1] - 0.03, b[0] + 0.03), (a[1] - 0.03, b[1] - 0.03), (a[0] + 0.03, b[1] - 0.03)]
            rim = [(a[0], b[0]), (a[1], b[0]), (a[1], b[1]), (a[0], b[1])]
            for i in range(4):
                j = (i + 1) % 4
                front.append(self.face([(*bottom[i], z0), (*bottom[j], z0), (*rim[j], z1), (*rim[i], z1)], ropes, tone, sees=0.8))
                front.append(self.face([(*rim[i], z1), (*rim[j], z1), (*bottom[j], z0 + 0.01), (*bottom[i], z0 + 0.01)], ropes, tone, sees=0.45))
            front.append(self.face([(*p, z0 + 0.012) for p in bottom], ropes, tone, sees=0.4))
            front.append(self.face([(*p, z0) for p in bottom][::-1], ropes, tone, sees=0.4))
        # The front turns about the line from the head to the fork, or nearly so.
        about = np.array([head[0] + 0.06, 0, 0])
        out += [moved(moved(one, -about), about, np.radians(steer)) for one in front]
        whole = together(out)
        return self.tipped(whole, roll) if roll else whole

    @staticmethod
    def tipped(one, degrees):
        """About the line on which its wheels stand, to +y."""
        c, (cos, sin) = one[0].copy(), (np.cos(np.radians(degrees)), np.sin(np.radians(degrees)))
        for i in (0, 5):
            y, z = one[0][:, i + 1], one[0][:, i + 2]
            c[:, i + 1], c[:, i + 2] = cos * y + sin * z, -sin * y + cos * z
        return c, one[1]

    def rack(self, level, places=5):
        """Hoops of zinc in a row, 0.7 m apart. Bicycles stand between them, across the row."""
        out = []
        for i in range(places):
            x = (i - (places - 1) / 2) * 0.70
            hoop = [(x, -0.38, FOOT), (x, -0.38, 0.62), (x, -0.33, 0.76), (x, -0.22, 0.81), (x, 0.22, 0.81), (x, 0.33, 0.76), (x, 0.38, 0.62), (x, 0.38, FOOT)]
            out += self.tube(hoop if level == 0 else [hoop[k] for k in (0, 1, 3, 4, 6, 7)] if level == 1 else [hoop[k] for k in (0, 2, 5, 7)], 0.024, (8, 4, 3)[level], self.steel, self.zinc)
        return out

    def rack_with(self, level, bicycles):
        """`bicycles` has for each its gap from the left, which way it stands, and how it looks."""
        out = self.rack(level)
        for gap, way, x, look in bicycles:
            one = self.bicycle(level, **look)
            out.append(moved(one, ((gap - 1.5) * 0.70 + x, 0.12 * way, 0), np.pi / 2 * way))
        return together(out)


def make(k):
    s = Street(k)
    levels = lambda what, *rest, **more: [what(level, *rest, **more) for level in range(3)]
    green, grey = dict(paint="door_green", basket=True), dict(paint="steel_graphite", sporty=True)
    cream, plum, blue = dict(paint="steel_white"), dict(paint="wood_red"), dict(paint="wood_blue")
    return {
        "lamp_old": levels(s.lamp_old),
        "lamp_new": levels(s.lamp_new),
        "bench_green": levels(s.bench, "wood_green"),
        "bench_brown": levels(s.bench, "varnish"),
        "bench_quay": levels(s.bench_quay),
        "bin_round": levels(s.bin_round),
        "bin_wood": levels(s.bin_wood),
        "bicycle_green": levels(s.bicycle, **green, steer=22, roll=4),
        "bicycle_cream": levels(s.bicycle, **cream, steer=-18, roll=4),
        "bicycle_wall_plum": levels(s.bicycle, **plum, steer=14, roll=13),
        "bicycle_wall_grey": levels(s.bicycle, **grey, steer=-9, roll=14),
        "rack_a": levels(s.rack_with, [(0, 1, 0.12, dict(blue, steer=8, roll=3)), (1, 1, -0.1, dict(grey, steer=-5, roll=4)), (3, -1, 0.05, dict(green, steer=12, roll=3))]),
        "rack_b": levels(s.rack_with, [(0, -1, 0.0, dict(plum, steer=-14, roll=4)), (2, 1, 0.1, dict(cream, basket=True, steer=10, roll=3))]),
        "letter_box": levels(s.letter_box),
        "signpost_a": levels(s.signpost, [("LEUCHTTURM", 2.80, 12), ("ZUM HAFEN", 2.60, 172), ("KORNMARKT", 2.40, -78)]),
        "signpost_b": levels(s.signpost, [("PROMENADE", 2.80, 5), ("DOMPLATZ", 2.60, 186), ("ZOLLHAUS", 2.40, 96)]),
        "signpost_c": levels(s.signpost, [("ROSENTOR", 2.80, -8), ("SPEICHER", 2.60, 175)]),
        "hydrant": levels(s.hydrant),
        "tub_red": levels(s.planter_tub, "red"),
        "tub_pink": levels(s.planter_tub, "pink"),
        "tub_yellow": levels(s.planter_tub, "yellow"),
        "trough_pink": levels(s.planter_box, "pink", "wood_grey"),
        "trough_yellow": levels(s.planter_box, "yellow", "wood_green"),
    }
