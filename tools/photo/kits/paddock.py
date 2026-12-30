"""What teams and visitors bring to a race: van, estate car, small car, scooter, tent, tyres, tools and barriers.

A vehicle is made of four smooth sheets of metal: its skirt, all round from the foot to the belt line, the bonnet, the
greenhouse with the windows, and the roof. Numbers at the end of the file say how each one is formed. `a` is in m from
the nose backwards, `b` from the middle to the side, and z up. Paint and glass are shared surfaces, which
mirror the sky. Lamps, rims and plates are on the kit's first sheet, and tents, tyres and tool chests on the second. No shape or lamp is that of a real make.
"""
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, moved, shape, together, unit
from lib.solids import Solids

# `level` is 0 from near, 1 from further away and 2 from afar.
PLAIN = (0.970, 0.970)  # a place of both sheets that leaves a paint as it is


def smooth(x, keys):
    """Through all keys, without going beyond them. Flat before the first and after the last."""
    keys = np.asarray(keys, float)
    k, v = keys[:, 0], keys[:, 1:]
    x = np.clip(np.asarray(x, float), k[0], k[-1])
    h, d = np.diff(k), np.diff(v, axis=0) / np.diff(k)[:, None]
    m = np.zeros_like(v)
    if len(k) > 2:
        w1, w2 = (2 * h[1:] + h[:-1])[:, None], (h[1:] + 2 * h[:-1])[:, None]
        same = d[1:] * d[:-1] > 0
        with np.errstate(divide="ignore", invalid="ignore"):
            m[1:-1] = np.where(same, (w1 + w2) / (w1 / d[:-1] + w2 / d[1:]), 0)
    m[0], m[-1] = d[0], d[-1]
    i = np.clip(np.searchsorted(k, x, "right") - 1, 0, len(k) - 2)
    t = ((x - k[i]) / h[i])[..., None]
    out = v[i] * (1 + 2 * t) * (1 - t) ** 2 + v[i + 1] * t**2 * (3 - 2 * t) + h[i][..., None] * (m[i] * t * (1 - t) ** 2 - m[i + 1] * t**2 * (1 - t))
    return out[..., 0] if v.shape[1] == 1 else out


def step(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def between(breaks, counts):
    """Numbers from the first of `breaks` to the last, with so many steps in each part."""
    return np.concatenate([np.linspace(a, b, n, endpoint=False) for a, b, n in zip(breaks[:-1], breaks[1:], counts)] + [[breaks[-1]]])


# ---- Sheets

GLYPHS = {
    "A": "0E11111F111111", "B": "1E11111E11111E", "C": "0E11101010110E", "D": "1E11111111111E", "E": "1F10101E10101F", "F": "1F10101E101010",
    "G": "0E11101711110F", "H": "1111111F111111", "I": "0E04040404040E", "K": "11121418141211", "L": "1010101010101F", "M": "111B1515111111",
    "N": "11191513111111", "O": "0E11111111110E", "P": "1E11111E101010", "R": "1E11111E141211", "S": "0F10100E01011E", "T": "1F040404040404",
    "U": "1111111111110E", "X": "11110A040A1111", "Y": "11110A04040404", "V": "11111111110A04", "W": "11111115151B11", "Z": "1F01020408101F", "-": "0000001F000000", " ": "00000000000000",
    "0": "0E11131519110E", "1": "040C040404040E", "2": "0E11010204081F", "3": "1F02040201110E", "4": "02060A121F0202", "5": "1F101E0101110E",
    "6": "0608101E11110E", "7": "1F010204080808", "8": "0E11110E11110E", "9": "0E11110F01020C",
}


class Paper:
    """A sheet to draw on, in light from 0 to 1. It begins as grey, which leaves a paint as it is."""

    def __init__(self):
        self.light = np.full((SIDE, SIDE, 3), 0.2)
        self.y, self.x = np.mgrid[0:SIDE, 0:SIDE] + 0.5

    def lay(self, cover, colour):
        """`cover` is from 0 to 1 for each pixel."""
        near = self.near(cover)
        cover, colour = np.clip(cover[near], 0, 1)[..., None], np.asarray(colour, float)
        self.light[near] = self.light[near] * (1 - cover) + (colour[near] if colour.ndim == 3 else colour) * cover

    def near(self, cover):
        """The rows and columns where there is something."""
        rows, columns = np.flatnonzero((cover > 0).any(1)), np.flatnonzero((cover > 0).any(0))
        return (slice(rows[0], rows[-1] + 1), slice(columns[0], columns[-1] + 1)) if len(rows) else (slice(0), slice(0))

    def dim(self, cover, much):
        near = self.near(cover)
        self.light[near] *= 1 - np.clip(cover[near], 0, 1)[..., None] * much

    def box(self, x0, y0, x1, y1, round_=0.0, soft=0.7):
        """How much each pixel is inside of it."""
        out = np.zeros((SIDE, SIDE))
        near = self.window(x0 - 2 * soft, y0 - 2 * soft, x1 + 2 * soft, y1 + 2 * soft)
        dx, dy = np.abs(self.x[near] - (x0 + x1) / 2) - (x1 - x0) / 2 + round_, np.abs(self.y[near] - (y0 + y1) / 2) - (y1 - y0) / 2 + round_
        far = np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) + np.minimum(np.maximum(dx, dy), 0) - round_
        out[near] = np.clip(0.5 - far / (2 * soft), 0, 1)
        return out

    @staticmethod
    def window(x0, y0, x1, y1):
        return slice(max(int(y0) - 1, 0), max(int(y1) + 2, 0)), slice(max(int(x0) - 1, 0), max(int(x1) + 2, 0))

    def ring(self, x, y, r0, r1, soft=0.7):
        out, more = np.zeros((SIDE, SIDE)), r1 + 2 * soft
        near = self.window(x - more, y - more, x + more, y + more)
        r = np.hypot(self.x[near] - x, self.y[near] - y)
        inner = np.clip(0.5 + (r - r0) / (2 * soft), 0, 1) if r0 > 0 else 1.0
        out[near] = np.clip(0.5 + (r1 - r) / (2 * soft), 0, 1) * inner
        return out

    def line(self, points, wide=1.3, soft=0.6):
        out = np.zeros((SIDE, SIDE))
        for (ax, ay), (bx, by) in zip(points[:-1], points[1:]):
            more = wide + 2 * soft + 1
            near = (slice(max(int(min(ay, by) - more), 0), int(max(ay, by) + more) + 1), slice(max(int(min(ax, bx) - more), 0), int(max(ax, bx) + more) + 1))
            x, y = self.x[near], self.y[near]
            t = np.clip(((x - ax) * (bx - ax) + (y - ay) * (by - ay)) / max((bx - ax) ** 2 + (by - ay) ** 2, 1e-6), 0, 1)
            away = np.hypot(x - ax - t * (bx - ax), y - ay - t * (by - ay))
            out[near] = np.maximum(out[near], np.clip(0.5 + (wide / 2 - away) / (2 * soft), 0, 1))
        return out

    def words(self, text, x0, y0, x1, y1):
        """As large as fits into a box, in its middle."""
        cell = min((x1 - x0) / (6 * len(text) - 1), (y1 - y0) / 7)
        left, top = (x0 + x1 - cell * (6 * len(text) - 1)) / 2, (y0 + y1 - cell * 7) / 2
        out = np.zeros((SIDE, SIDE))
        dots = np.zeros((9, 6 * len(text) + 1))
        for i, letter in enumerate(text):
            for r, row in enumerate(bytes.fromhex(GLYPHS[letter])):
                dots[r + 1, 6 * i + 1 : 6 * i + 6] = [row >> (4 - c) & 1 for c in range(5)]
        # Nine samples in each pixel, so that slanting strokes don't look like steps.
        near = (slice(int(y0), int(y1) + 1), slice(int(x0), int(x1) + 1))
        for dx in (-0.33, 0, 0.33):
            for dy in (-0.33, 0, 0.33):
                u, v = (self.x[near] + dx - left) / cell + 0.5, (self.y[near] + dy - top) / cell + 0.5
                i, j = np.clip(u.astype(int), 0, dots.shape[1] - 2), np.clip(v.astype(int), 0, 7)
                fu, fv = np.clip(u - i, 0, 1), np.clip(v - j, 0, 1)
                much = (dots[j, i] * (1 - fu) + dots[j, i + 1] * fu) * (1 - fv) + (dots[j + 1, i] * (1 - fu) + dots[j + 1, i + 1] * fu) * fv
                out[near] += (much > 0.45) / 9
        return out

    def noise(self, rng, size):
        """From about -1 to 1, in bumps of this size."""
        n = int(SIDE / size) + 3
        raw = rng.standard_normal((n, n))
        fy, fx = self.y / size, self.x / size
        iy, ix = fy.astype(int), fx.astype(int)
        ty, tx = step(0, 1, fy - iy), step(0, 1, fx - ix)
        return (raw[iy, ix] * (1 - tx) + raw[iy, ix + 1] * tx) * (1 - ty) + (raw[iy + 1, ix] * (1 - tx) + raw[iy + 1, ix + 1] * tx) * ty

    def sheet(self, k):
        return k.add_sheet(coded(np.clip(self.light, 0, 1)))


class Area:
    """A part of a sheet, by its pixels."""

    def __init__(self, x0, y0, x1, y1):
        self.at = (x0, y0, x1, y1)

    def uv(self, across, down, edge=1.0):
        x0, y0, x1, y1 = self.at
        return np.stack([x0 + edge + across * (x1 - x0 - 2 * edge), y0 + edge + down * (y1 - y0 - 2 * edge)], -1) / SIDE


RIMS = {"steel": Area(0, 0, 320, 320), "alloy": Area(328, 0, 648, 320), "star": Area(656, 0, 976, 320)}
LAMPS = {"head": Area(0, 330, 240, 450), "tail": Area(250, 330, 350, 490), "tail_high": Area(360, 330, 430, 550), "fog": Area(440, 330, 560, 390), "grille": Area(580, 330, 920, 410), "mesh": Area(580, 420, 920, 508)}
PLATES = [Area(4 + 250 * (i % 4), 570 + 64 * (i // 4), 246 + 250 * (i % 4), 624 + 64 * (i // 4)) for i in range(8)]
PLATE_WORDS = ("KRUT 274", "WAMLO 58", "HUBRA 913", "TEKKN 406", "LOGU 77", "PADERO 182", "SOMMA 630", "RUFEN 45")  # In no country's form.


def paint_vehicles(k):
    p, rng = Paper(), k.rng
    # Rims, with the tyre's side round them.
    for name, area in RIMS.items():
        x0, y0, x1, y1 = area.at
        cx, cy, r = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2
        dx, dy = p.x - cx, p.y - cy
        far, q = np.hypot(dx, dy) / r, np.arctan2(dy, dx)
        near = p.box(x0, y0, x1, y1, soft=0.5)
        p.lay(near, (0.020, 0.020, 0.021))
        p.lay(p.ring(cx, cy, 0.93 * r, 0.955 * r, 1.0) * 0.5, (0.034, 0.033, 0.031))
        metal = {"steel": np.array((0.10, 0.102, 0.105)), "alloy": np.array((0.27, 0.275, 0.28)), "star": np.array((0.17, 0.175, 0.18))}[name]
        lit = 1 + 0.16 * np.cos(q * 2 + 0.7)
        if name == "steel":
            # A steel wheel below a plastic cover with slots.
            p.lay(p.ring(cx, cy, 0, 0.98 * r) * near, (0.028, 0.028, 0.029))
            p.lay(p.ring(cx, cy, 0, 0.93 * r), metal * 2.1 * lit[..., None] * (0.82 + 0.25 * far)[..., None])
            slots = step(0.32, 0.55, np.cos(q * 9)) * p.ring(cx, cy, 0.58 * r, 0.80 * r, 1.2)
            p.lay(slots, (0.014, 0.014, 0.015))
        else:
            p.lay(p.ring(cx, cy, 0, 0.93 * r), (0.013, 0.013, 0.014))
            p.lay(p.ring(cx, cy, 0.87 * r, 0.95 * r), metal * 1.1 * lit[..., None])
            # The brake's disc behind them.
            p.lay(p.ring(cx, cy, 0.2 * r, 0.56 * r) * 0.8, (0.075, 0.070, 0.066))
            count, wide = (10, 0.062) if name == "alloy" else (5, 0.125)
            turn = (q + np.pi / count) % (2 * np.pi / count) - np.pi / count
            across = np.abs(np.sin(turn)) * far
            spoke = np.clip((wide * (0.75 + 0.5 * far) - across) * r / 1.6 + 0.5, 0, 1) * p.ring(cx, cy, 0, 0.90 * r)
            p.lay(spoke, metal * (lit * (1.12 - 2.2 * across))[..., None])
        p.lay(p.ring(cx, cy, 0, 0.17 * r), metal * 0.8)
        for i in range(5):
            p.lay(p.ring(cx + 0.105 * r * np.cos(1.2566 * i), cy + 0.105 * r * np.sin(1.2566 * i), 0, 0.022 * r), (0.02, 0.02, 0.02))
        p.dim(p.ring(cx, cy, 0, 0.93 * r) * (0.35 + 0.35 * p.noise(rng, 23)), 0.25)

    # Lamps: a dark bowl behind clear plastic, with two round lenses and a strip of light, dull by day.
    x0, y0, x1, y1 = LAMPS["head"].at
    near = p.box(x0, y0, x1, y1, soft=0.5)
    p.lay(near, (0.05, 0.052, 0.055))
    p.lay(near * step(y0 + 68, y0, p.y), (0.150, 0.170, 0.190))
    for x, r in ((x0 + 68, 34), (x0 + 152, 28)):
        p.lay(p.ring(x, y0 + 66, 0, r + 7), (0.21, 0.215, 0.22))
        p.lay(p.ring(x, y0 + 66, 0, r), (0.035, 0.040, 0.046))
        p.lay(p.ring(x - 8, y0 + 54, 0, r * 0.45, 6) * 0.7, (0.30, 0.33, 0.36))
    p.lay(p.box(x0 + 196, y0 + 16, x0 + 230, y0 + 58, 10), (0.24, 0.115, 0.035))
    p.lay(p.box(x0 + 16, y1 - 18, x1 - 52, y1 - 10, 4), (0.38, 0.39, 0.40))
    for name in ("tail", "tail_high"):
        x0, y0, x1, y1 = LAMPS[name].at
        near, h = p.box(x0, y0, x1, y1, soft=0.5), y1 - y0
        p.lay(near, (0.200, 0.016, 0.012))
        p.lay(near * p.box(x0 + 8, y0 + 0.06 * h, x1 - 8, y0 + 0.36 * h, 12, 1.5), (0.300, 0.030, 0.020))
        p.lay(near * p.box(x0 + 5, y0 + 0.44 * h, x1 - 5, y0 + 0.62 * h, 4, 1.2), (0.330, 0.125, 0.030))
        p.lay(near * p.box(x0 + 5, y0 + 0.66 * h, x1 - 5, y0 + 0.82 * h, 4, 1.2), (0.330, 0.320, 0.310))
        p.light += (near * step(0.5, 0.0, np.abs((p.x - x0) / (x1 - x0) - 0.3)) * step(y0 + 0.6 * h, y0, p.y) * 0.05)[..., None]
    x0, y0, x1, y1 = LAMPS["fog"].at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.016, 0.016, 0.017))
    p.lay(p.ring((x0 + x1) / 2, (y0 + y1) / 2, 0, 22), (0.18, 0.185, 0.19))
    x0, y0, x1, y1 = LAMPS["grille"].at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.013, 0.013, 0.014))
    for y in np.arange(y0 + 12, y1, 17):
        p.lay(p.box(x0 + 4, y - 2.4, x1 - 4, y + 2.4, 2), (0.055, 0.056, 0.058))
    x0, y0, x1, y1 = LAMPS["mesh"].at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.012, 0.012, 0.013))
    p.lay(p.box(x0, y0, x1, y1, soft=0.5) * (np.maximum(np.abs((p.x + p.y) % 16 - 8), np.abs((p.x - p.y) % 16 - 8)) > 6.2), (0.036, 0.036, 0.038))
    for area, words in zip(PLATES, PLATE_WORDS):
        x0, y0, x1, y1 = area.at
        p.lay(p.box(x0, y0, x1, y1, 0, 0.5), (0.02, 0.02, 0.02))
        p.lay(p.box(x0 + 3, y0 + 3, x1 - 3, y1 - 3, 6), (0.46, 0.455, 0.43))
        p.lay(p.words(words, x0 + 16, y0 + 11, x1 - 16, y1 - 11), (0.018, 0.018, 0.019))
    return p.sheet(k)


SLICK, SLICK_FACE = Area(4, 4, 244, 244), Area(250, 4, 500, 60)
BLANKET, STRAP = Area(250, 66, 500, 200), Area(250, 206, 500, 244)
DRAWERS, DRAWERS_SIDE = Area(506, 4, 806, 244), Area(812, 4, 1020, 244)
BANNERS = [Area(4, 250 + 66 * i, 700, 312 + 66 * i) for i in range(3)]
STRIPES, PANEL, LOUVRES = Area(4, 452, 500, 484), Area(706, 250, 856, 350), Area(862, 250, 1020, 350)
SCREEN, CAN, ROOF = Area(706, 356, 806, 420), Area(812, 356, 900, 476), Area(4, 500, 700, 1016)
CONE = Area(906, 356, 1020, 476)


def paint_things(k):
    p, rng = Paper(), k.rng
    # A slick from its side: worn shoulder, faded letters, and a light rim.
    x0, y0, x1, y1 = SLICK.at
    cx, cy, r = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2
    far, q = np.hypot(p.x - cx, p.y - cy) / r, np.arctan2(p.y - cy, p.x - cx)
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.026, 0.026, 0.027))
    p.lay(p.ring(cx, cy, 0.93 * r, 1.05 * r, 3), (0.040, 0.038, 0.036))
    for middle in (-np.pi / 2, np.pi / 2):
        # Letters round the side, each upright towards the middle.
        text = "GUMMIBERT"
        for i, letter in enumerate(text):
            turn = middle + (i - (len(text) - 1) / 2) * 0.165
            u = ((q - turn + np.pi) % (2 * np.pi) - np.pi) * 0.80 * r / 2.7 + 2.5
            v = (0.90 - far) * r / 2.9
            rows = np.array([[row >> (4 - c) & 1 for c in range(5)] for row in bytes.fromhex(GLYPHS[letter])])
            inside = (u >= 0) & (u < 5) & (v >= 0) & (v < 7)
            hit = np.zeros((SIDE, SIDE))
            hit[inside] = rows[v[inside].astype(int), u[inside].astype(int)]
            p.lay(hit * 0.7, (0.330, 0.215, 0.050))
    p.lay(p.ring(cx, cy, 0, 0.66 * r), (0.012, 0.012, 0.013))
    p.lay(p.ring(cx, cy, 0.60 * r, 0.66 * r), (0.200, 0.205, 0.210))
    turn = (q + np.pi / 7) % (2 * np.pi / 7) - np.pi / 7
    p.lay(np.clip((0.075 * (0.7 + far) - np.abs(np.sin(turn)) * far) * r / 1.6 + 0.5, 0, 1) * p.ring(cx, cy, 0, 0.62 * r), (0.150, 0.152, 0.158))
    p.lay(p.ring(cx, cy, 0, 0.16 * r), (0.045, 0.045, 0.048))
    # Its tread, with rubber that it has picked up.
    x0, y0, x1, y1 = SLICK_FACE.at
    near = p.box(x0, y0, x1, y1, soft=0.5)
    p.lay(near, (0.030, 0.030, 0.031))
    p.lay(near * np.clip(p.noise(rng, 5) - 0.9, 0, 1), (0.055, 0.052, 0.048))
    # A warmer: quilted cloth with straps.
    x0, y0, x1, y1 = BLANKET.at
    near = p.box(x0, y0, x1, y1, soft=0.5)
    p.lay(near, (0.030, 0.034, 0.045))
    puff = np.abs(np.sin((p.x - x0) * np.pi / 25)) * np.abs(np.sin((p.y - y0) * np.pi / 22.3))
    p.light *= 1 + (near * (0.9 * puff**0.5 - 0.45))[..., None]
    for x in (x0 + 62, x0 + 187):
        p.lay(p.box(x - 7, y0, x + 7, y1), (0.150, 0.030, 0.022))
    x0, y0, x1, y1 = STRAP.at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.034, 0.036, 0.044))
    p.lay(p.words("GUMMIBERT", x0 + 40, y0 + 8, x1 - 40, y1 - 8), (0.28, 0.275, 0.26))
    # Drawers of a tool chest: gaps and grips. The chest's own colour comes from its corners.
    x0, y0, x1, y1 = DRAWERS.at
    y = y0 + 8.0
    for high in (24, 24, 24, 34, 34, 34, 46):
        p.lay(p.box(x0 + 8, y - 1.2, x1 - 8, y + 1.2), (0.010, 0.010, 0.010))
        p.lay(p.box(x0 + 14, y + 3, x1 - 14, y + 8, 2), (0.230, 0.235, 0.240))
        p.dim(p.box(x0 + 14, y + 8, x1 - 14, y + 11, 1, 1.5), 0.6)
        y += high + 0.6
    p.lay(p.box(x0 + 8, y - 1.2, x1 - 8, y + 1.2), (0.010, 0.010, 0.010))
    for x in (x0 + 8, x1 - 8):
        p.lay(p.box(x - 1.2, y0 + 7, x + 1.2, y), (0.010, 0.010, 0.010))
    p.dim(p.box(x0, y0, x1, y1, soft=0.5) * np.clip(p.noise(rng, 33) * 0.5 + 0.2, 0, 1), 0.25)
    p.lay(p.box(x0 + 200, y0 + 90, x0 + 262, y0 + 112, 2) * 0.85, (0.40, 0.39, 0.36))
    p.lay(p.words("BOX 7", x0 + 206, y0 + 94, x0 + 256, y0 + 108) * 0.85, (0.03, 0.03, 0.03))
    x0, y0, x1, y1 = DRAWERS_SIDE.at
    p.dim(p.box(x0, y0, x1, y1, soft=0.5) * np.clip(p.noise(rng, 40) * 0.5 + 0.25, 0, 1), 0.25)
    # Names of teams that don't exist, on the rim of a tent.
    for area, words, ground, ink in zip(BANNERS, ("TEAM NORDHANG", "ZAPFLUST RACING", "KURVENWERK"), ((0.44, 0.43, 0.40), (0.055, 0.095, 0.170), (0.250, 0.055, 0.040)), ((0.05, 0.07, 0.11), (0.42, 0.41, 0.38), (0.45, 0.44, 0.41))):
        x0, y0, x1, y1 = area.at
        near = p.box(x0, y0, x1, y1, soft=0.5)
        p.lay(near, ground)
        p.lay(p.words(words, x0 + 90, y0 + 13, x1 - 90, y1 - 13), ink)
        p.lay(p.box(x0, y1 - 5, x1, y1 - 2), ink)
        p.dim(near * np.clip(0.5 + 0.5 * np.sin(p.x / 13 + 1.5 * p.noise(rng, 60)), 0, 1), 0.16)
    # Red and white, faded.
    x0, y0, x1, y1 = STRIPES.at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.46, 0.45, 0.42))
    p.lay(p.box(x0, y0, x1, y1, soft=0.5) * ((p.x + p.y - x0) % 62 < 31), (0.270, 0.055, 0.040))
    p.dim(p.box(x0, y0, x1, y1, soft=0.5) * np.clip(p.noise(rng, 14) * 0.6 + 0.2, 0, 1), 0.35)
    # A generator's switches and sockets, and the slots that its engine breathes through.
    x0, y0, x1, y1 = PANEL.at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.050, 0.051, 0.053))
    for i in range(3):
        p.lay(p.ring(x0 + 30 + 38 * i, y0 + 62, 0, 14), (0.048, 0.090, 0.180))
        p.lay(p.ring(x0 + 30 + 38 * i, y0 + 62, 0, 10), (0.02, 0.022, 0.03))
    p.lay(p.ring(x0 + 28, y0 + 24, 0, 11), (0.36, 0.36, 0.34))
    p.lay(p.line([(x0 + 28, y0 + 26), (x0 + 34, y0 + 17)], 1.5), (0.2, 0.03, 0.02))
    p.lay(p.box(x0 + 60, y0 + 15, x0 + 78, y0 + 33, 2), (0.27, 0.04, 0.03))
    p.lay(p.box(x0 + 90, y0 + 15, x0 + 138, y0 + 33, 2), (0.42, 0.28, 0.05))
    x0, y0, x1, y1 = LOUVRES.at
    for y in np.arange(y0 + 12, y1 - 8, 11):
        p.lay(p.box(x0 + 12, y - 2.6, x1 - 12, y + 2.6, 2), (0.010, 0.010, 0.010))
        p.lay(p.box(x0 + 12, y + 2.8, x1 - 12, y + 4, 1) * 0.3, (0.5, 0.5, 0.5))
    # A computer's screen with curves of a lap.
    x0, y0, x1, y1 = SCREEN.at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.010, 0.010, 0.011))
    p.lay(p.box(x0 + 4, y0 + 4, x1 - 4, y1 - 4), (0.020, 0.030, 0.045))
    for i, ink in enumerate(((0.30, 0.09, 0.05), (0.08, 0.25, 0.30), (0.28, 0.26, 0.08))):
        x = np.arange(x0 + 7, x1 - 6, 4)
        p.lay(p.line(list(zip(x, y0 + 16 + 16 * i + 5 * np.sin(x / (5 + i) + i))), 1.1), ink)
    # The cross that a jerry can is pressed with.
    x0, y0, x1, y1 = CAN.at
    for points in (((14, 26), (74, 106)), ((74, 26), (14, 106))):
        line = [(x0 + x, y0 + y) for x, y in points]
        p.dim(p.line(line, 7, 2), 0.45)
        p.lay(p.line([(x - 2, y - 3) for x, y in line], 2, 1) * 0.25, (0.5, 0.5, 0.5))
    p.dim((p.box(x0, y0, x1, y1, soft=0.5) - p.box(x0 + 8, y0 + 16, x1 - 8, y1 - 8, 6, 2)).clip(0, 1), 0.25)
    x0, y0, x1, y1 = CONE.at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.36, 0.115, 0.032))
    p.lay(p.box(x0, y0 + 0.24 * 120, x1, y0 + 0.44 * 120) + p.box(x0, y0 + 0.60 * 120, x1, y0 + 0.78 * 120), (0.42, 0.41, 0.385))
    p.dim(p.box(x0, y0, x1, y1, soft=0.5) * np.clip(p.noise(rng, 9) * 0.5 + 0.35, 0, 1), 0.45)
    # Cloth of a tent, whose folds run down from its tip, with dirt where the rain stands.
    x0, y0, x1, y1 = ROOF.at
    near = p.box(x0, y0, x1, y1, soft=0.5)
    fold = 0.05 * p.noise(rng, 34) + 0.045 * p.noise(rng, 80) + 0.02 * np.sin(p.x / 17 + 2 * p.noise(rng, 120))
    p.light *= 1 + (near * fold)[..., None]
    p.dim(near * step(y1 - 90, y1, p.y + 25 * p.noise(rng, 45)), 0.22)
    return p.sheet(k)


# ---- Shapes that aren't flat

def sheet_of(place, uv, colour, sheet, outside, sees=0.8, gloss=0.0, middle=False, normal=None):
    """A smooth grid of n by m places. `outside` is a direction for each place, or a point that it looks away from.
    With `middle` its last column lies in a car's middle, where both halves have to look the same way.
    `normal` is for where the light should see another curve than the pieces have."""
    n, m = place.shape[:2]
    p = place.reshape(-1, 3)
    i = np.arange(n * m).reshape(n, m)
    a, b, c, d = i[:-1, :-1].ravel(), i[1:, :-1].ravel(), i[1:, 1:].ravel(), i[:-1, 1:].ravel()
    t = np.concatenate([np.column_stack([a, b, c]), np.column_stack([a, c, d])])
    flat = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
    full = np.linalg.norm(flat, axis=1) > 1e-9
    t, flat = t[full], flat[full]
    out = np.asarray(outside, float)
    way = p[t].mean(1) - out if out.ndim == 1 else out.reshape(-1, 3)[t[:, 0]]
    if (flat * way).sum() < 0:
        t, flat = t[:, ::-1], -flat
    if normal is None:
        normal = np.zeros_like(p)
        for k in range(3):
            np.add.at(normal, t[:, k], flat)
    normal = np.array(normal, float).reshape(-1, 3)
    if middle:
        normal[i[:, -1], 0] = 0
    normal = unit(normal)
    colour = np.broadcast_to(np.asarray(colour, float), (n * m, 3)) if np.ndim(colour) < 3 else np.asarray(colour, float).reshape(-1, 3)
    return shape(p, np.asarray(uv, float).reshape(-1, 2), normal, np.asarray(sees, float).reshape(-1, 1) if np.ndim(sees) else sees, colour, sheet, 1, t)


def mirrored(parts):
    """These, and the same on the other side of the middle."""
    out = []
    for c, t in parts:
        other = c.copy()
        other[:, [0, 5]] *= -1
        out += [(c, t), (other, t[:, ::-1])]
    return out


def turned(one, about, turn, axis=0):
    """Turned about an axis through a point, by rad."""
    c, t = one[0].copy(), one[1]
    i, j = [(1, 2), (2, 0), (0, 1)][axis]
    cos, sin = np.cos(turn), np.sin(turn)
    for at, by in ((0, about), (5, (0, 0, 0))):
        x, y = c[:, at + i] - by[i], c[:, at + j] - by[j]
        c[:, at + i], c[:, at + j] = by[i] + cos * x - sin * y, by[j] + sin * x + cos * y
    return c, t


class Things(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(30)
        self.car, self.kit = paint_vehicles(k), paint_things(k)
        self.metal, self.glass, self.rubber, self.plastic, self.cloth = (k.surface(name) for name in ("steel_painted", "glass", "rubber_old", "plastic_worn", "cloth"))
        self.dark = k.colour("rubber", 0.75)

    def tube(self, points, radius, sheet, colour, sides=8, sees=0.75, ends=True, flat=1.0, level=0):
        """Round, along a line of points, with one radius or one for each. `flat` is its height for each m of width."""
        p = np.asarray(points, float)
        sides = max(4, sides - 2 * level)
        r = np.broadcast_to(np.asarray(radius, float), len(p))
        along = unit(np.gradient(p, axis=0))
        first = np.array([0, 0, 1.0]) if abs(along[:, 2]).max() < 0.9 else np.array([1.0, 0, 0]) if abs(along[:, 0]).max() < 0.9 else np.array([0, 1.0, 0])
        side = unit(np.cross(along, first))
        up = np.cross(side, along)
        q = np.linspace(0, 2 * np.pi, sides + 1)
        way = np.cos(q)[None, :, None] * side[:, None] + flat * np.sin(q)[None, :, None] * up[:, None]
        place = p[:, None] + r[:, None, None] * way
        wide = self.k.wide(sheet, 1.0)
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=1))]) / wide
        uv = np.stack(np.broadcast_arrays(np.linspace(0, max(2 * np.pi * r.max() / wide, 0.02), sides + 1)[None], far[:, None]), -1)
        out = [sheet_of(place, uv, colour, sheet, way, np.clip(sees + 0.18 * unit(way)[..., 2], 0, 1))]
        if ends:
            for i, sign in ((0, -1), (-1, 1)):
                if r[i] > 0.004:
                    out.append(self.disc(place[i, :-1], along[i] * sign, sheet, colour, sees))
        return out

    def disc(self, ring, way, sheet, colour, sees=0.75, area=None, centre=None):
        """A flat polygon. `area` puts a picture on it, as large as the ring."""
        ring = np.asarray(ring, float)
        if np.cross(ring[1] - ring[0], ring[2] - ring[1]) @ way < 0:
            ring = ring[::-1]
        if area is None:
            uv = np.full((len(ring), 2), 0.3) if sheet not in (self.car, self.kit) else np.full((len(ring), 2), PLAIN[0])
        else:
            mid = ring.mean(0)
            right = unit(np.cross((0, 0, 1.0), way))
            up, r = np.cross(way, right), np.linalg.norm(ring - mid, axis=1).max()
            uv = area.uv(0.5 + 0.5 * (ring - mid) @ right / r, 0.5 - 0.5 * (ring - mid) @ up / r)
        return shape(ring, uv, way, sees, colour, sheet, 1, [[0, i, i + 1] for i in range(1, len(ring) - 1)])

    def plate(self, corners, area, sheet, colour=(1, 1, 1), sees=0.8):
        """A picture on four corners: below left as seen, below right, above right, above left."""
        c = np.asarray(corners, float)
        n = unit(np.cross(c[1] - c[0], c[3] - c[0]))
        return shape(c, area.uv(np.array([0, 1, 1, 0.0]), np.array([1, 1, 0, 0.0])), n, sees, colour, sheet, 1, [[0, 1, 2], [0, 2, 3]])

    def block(self, x, y, z, round_, sheet, colour, level=0, sees=0.8):
        """A box with round edges. Far away it is an even one."""
        if level or round_ <= 0:
            return self.box(x, y, z, sheet, colour, sees=sees)
        centre = np.array([(x[0] + x[1]) / 2, (y[0] + y[1]) / 2, (z[0] + z[1]) / 2])
        half = np.array([(x[1] - x[0]) / 2, (y[1] - y[0]) / 2, (z[1] - z[0]) / 2])
        r = min(round_, half.min() * 0.95)
        q = np.concatenate([np.array([0, 45, 90]) + 90 * i for i in range(4)] + [[360]]) * np.pi / 180
        corner = np.concatenate([np.repeat(np.array([[1, 1], [-1, 1], [-1, -1], [1, -1]]), 3, 0), [[1, 1]]])
        rows = [(-half[2], -r), (-half[2] + r * 0.3, -r * 0.3), (-half[2] + r, 0), (half[2] - r, 0), (half[2] - r * 0.3, -r * 0.3), (half[2], -r)]
        ring = lambda more: np.column_stack([corner * (half[:2] - r) + np.column_stack([np.cos(q), np.sin(q)]) * (r + more)])
        place = np.array([np.column_stack([ring(more), np.full(len(q), up)]) for up, more in rows]) + centre
        wide = self.k.wide(sheet, 1.0)
        uv = np.stack([np.broadcast_to(np.linspace(0, 4 * half[:2].sum() / wide, len(q))[None], place.shape[:2]), place[..., 2] / wide], -1)
        uv -= np.floor(uv.min((0, 1)))
        out = [sheet_of(place, uv, colour, sheet, place - centre, np.clip(sees + 0.1 * (place[..., 2] - centre[2]) / half[2], 0, 1))]
        out += [self.disc(place[-1, :-1], np.array([0, 0, 1.0]), sheet, colour, min(1, sees + 0.12)), self.disc(place[0, :-1], np.array([0, 0, -1.0]), sheet, colour, 0.35)]
        return out

    def wheel(self, centre, radius, wide, side, rim, level, sheet=None, colour=None):
        """Its axle goes along x, and `side` says to which end it shows its face. `rim` is a picture's area."""
        sheet, x, y, z = sheet or self.car, *centre
        count = (20, 12, 8)[level]
        q = np.linspace(0, 2 * np.pi, count + 1)
        rows = {0: [(-0.5, 0.82), (-0.42, 0.95), (-0.28, 1.0), (0.28, 1.0), (0.42, 0.955), (0.485, 0.86), (0.5, 0.76), (0.47, 0.665), (0.36, 0.63)],
                1: [(-0.5, 0.85), (-0.3, 1.0), (0.32, 1.0), (0.5, 0.82), (0.42, 0.64)], 2: [(-0.5, 0.95), (0.42, 1.0), (0.5, 0.9)]}[level]
        place = np.array([[(x + side * w * wide, y + r * radius * np.cos(a), z + r * radius * np.sin(a)) for a in q] for w, r in rows])
        way = np.array([[(side * w * 0.6, np.cos(a), np.sin(a)) for a in q] for w, r in rows])
        black = self.k.colour("rubber") if colour is None else colour
        worn = np.array(black)[None, None] * np.array([1.0 if abs(w) > 0.35 else 1.35 for w, _ in rows])[:, None, None]
        uv = np.stack(np.broadcast_arrays(q[None] * radius / 1.5, np.arange(len(rows))[:, None] * 0.04), -1)
        out = [sheet_of(place, uv, np.broadcast_to(worn, place.shape), self.rubber, way, np.clip(0.55 + 0.25 * np.sin(q)[None] * np.ones((len(rows), 1)), 0.2, 0.9))]
        # The picture has the tyre's side to 1, and the rim up to 0.93 of a disc that ends at the bead.
        w, r = rows[-1]
        if level < 2:
            dish = [(w, r, 0.93), (w - 0.06, r * 0.86, 0.80), (w - (0.13 if rim != "steel" else 0.02), r * 0.2, 0.17), (w - (0.10 if rim != "steel" else -0.01), 0.0, 0.0)]
        else:
            dish = [(w + 0.01, r, 0.99), (w, 0.0, 0.0)]
        face = np.array([[(x + side * w_ * wide, y + r_ * radius * np.cos(a), z + r_ * radius * np.sin(a)) for a in q] for w_, r_, _ in dish])
        middle = np.array([[(0.5 + 0.5 * on * np.cos(a) * side, 0.5 - 0.5 * on * np.sin(a)) for a in q] for _, _, on in dish])
        area = RIMS[rim] if isinstance(rim, str) else rim
        out.append(sheet_of(face, area.uv(middle[..., 0], middle[..., 1]), (1, 1, 1), sheet, np.broadcast_to((side, 0, 0.0), face.shape), 0.72))
        return out

    # ---- What stands round them

    def slick(self, level, hot=False):
        """A racing tyre on its rim, 30 cm wide, with its axle along x through 0. `hot` is one in its warmer."""
        count, r, wide = (20, 12, 8)[level], 0.335, 0.30
        q = np.linspace(0, 2 * np.pi, count + 1)
        rows = [(-0.5, 0.95), (-0.42, 1.0), (0.42, 1.0), (0.5, 0.95)] if level == 0 else [(-0.5, 0.97), (0.5, 0.97)]
        more = 1.05 if hot else 1.0
        ring = lambda w, by: np.stack([np.full(len(q), w), by * more * r * np.cos(q), by * more * r * np.sin(q)], -1)
        place = np.array([ring(w * wide * more, by) for w, by in rows])
        way = place * [0.3, 1, 1]
        sees = np.clip(0.6 + 0.3 * np.sin(q)[None] * np.ones((len(rows), 1)), 0.2, 0.9)
        # The picture goes round it twice, there and back, so that it has no seam.
        across = np.abs(1 - 2 * ((q / np.pi) % 1))[None] * np.ones((len(rows), 1))
        down = np.linspace(0, 1, len(rows))[:, None] * np.ones((1, len(q)))
        out = [sheet_of(place, (BLANKET if hot else SLICK_FACE).uv(across, down), (1, 1, 1), self.kit, way, sees)]
        for side in (-1, 1):
            dish = [(0.5, 0.95 if level == 0 else 0.97, 0.95), (0.51, 0.80, 0.80), (0.47, 0.64, 0.64), (0.36, 0.55, 0.55), (0.30, 0.18, 0.18), (0.32, 0, 0)] if level == 0 else [(0.5, 0.97, 0.97), (0.46, 0.62, 0.62), (0.32, 0, 0)]
            if hot:
                dish = [(0.5, 0.95 if level == 0 else 0.97, 0.9), (0.52, 0.45, 0.3), (0.40, 0.40, 0.3), (0.38, 0, 0.3)]
            face = np.array([ring(side * w * wide * more, by) for w, by, _ in dish])
            on = np.array([[(0.5 + 0.5 * o * np.cos(a) * side, 0.5 - 0.5 * o * np.sin(a)) for a in q] for _, _, o in dish])
            uv = BLANKET.uv(0.40 + 0.2 * on[..., 0], on[..., 1]) if hot else SLICK.uv(on[..., 0], on[..., 1])
            shade = 1.0 if not hot else np.array([1.0, 0.9, 0.35, 0.2])[:, None, None] * np.ones((*face.shape[:2], 3))
            out.append(sheet_of(face, uv, (1, 1, 1) if not hot else shade, self.kit, np.broadcast_to((side, 0, 0.0), face.shape), 0.72))
        return together(out)

    def rack(self, level):
        """Two rows of tyres on a trolley of steel tube."""
        steel, out = self.k.colour("steel_grey"), []
        for z in (0.24, 1.02):
            for i in range(6):
                # Two in the upper row are out.
                if z > 1 and i in (2, 3):
                    continue
                out.append(moved(turned(self.slick(level, z > 1 and i > 3), (0, 0, 0), 0.7 * i + z), (-0.88 + 0.352 * i, 0, z + 0.27)))
            for y in (-0.21, 0.21):
                out += self.tube([(-1.12, y, z), (1.12, y, z)], 0.02, self.metal, steel, 6, level=level, ends=False)
        for x in (-1.13, 1.13):
            for y in (-0.33, 0.33):
                out += self.tube([(x, y, 0.13), (x, y, 1.42)], 0.02, self.metal, steel, 6, level=level)
                if level == 0:
                    out += self.wheel((x, y, 0.065), 0.065, 0.035, 1, "steel", 2)
            for z in (0.24, 1.02, 1.40):
                out += self.tube([(x, -0.33, z), (x, 0.33, z)], 0.016, self.metal, steel, 6, level=level, ends=False)
        return together(out)

    def warmers(self, level):
        """A set in its warmers on a board, a bare one that leans on it, and the cable."""
        out = self.box((-0.80, 0.80), (-0.42, 0.42), (-0.05, 0.10), self.k.surface("planks_raw"), self.k.colour("planks_raw", 0.8))
        up = lambda one, x, y, z, turn: moved(turned(one, (0, 0, 0), np.pi / 2, 1), (x, y, z), turn)
        for x, count in ((-0.38, 3), (0.38, 2)):
            for i in range(count):
                out.append(up(self.slick(level, True), x + 0.02 * np.sin(3 * i), 0.015 * np.cos(5 * i), 0.26 + 0.325 * i, 1.3 * i + x))
        out.append(moved(turned(self.slick(level), (0, 0, 0), -0.22, 1), (0.98, -0.1, 0.335), 0.3))
        if level == 0:
            t = np.linspace(0, 1, 9)
            for x in (-0.38, 0.38):
                out += self.tube(np.column_stack([x + 0.3 * np.sin(5 * t) * t, -0.36 - 0.35 * t, 0.62 * (1 - t) ** 2 + 0.012]), 0.009, self.rubber, self.k.colour("rubber", 0.6), 5)
        return together(out)

    def chest(self, level, paint):
        """Seven drawers on castors, with a rubber top and what was left on it."""
        paint = np.array(self.k.colour(paint))
        x, y, z = (-0.56, 0.56), (-0.24, 0.24), (0.14, 0.92)
        out = [self.plate([(x[0], y[0], z[0]), (x[1], y[0], z[0]), (x[1], y[0], z[1]), (x[0], y[0], z[1])], DRAWERS, self.kit, paint, 0.75)]
        for c in ([(x[1], y[0]), (x[1], y[1])], [(x[1], y[1]), (x[0], y[1])], [(x[0], y[1]), (x[0], y[0])]):
            out.append(self.plate([(*c[0], z[0]), (*c[1], z[0]), (*c[1], z[1]), (*c[0], z[1])], DRAWERS_SIDE, self.kit, paint, 0.75))
        out += self.block((x[0] - 0.02, x[1] + 0.02), (y[0] - 0.02, y[1] + 0.02), (z[1], z[1] + 0.035), 0.012, self.rubber, self.k.colour("rubber", 1.3), level, 0.9)
        out += self.box((x[0] + 0.03, x[1] - 0.03), (y[0] + 0.03, y[1] - 0.03), (0.09, z[0]), self.metal, self.dark, top=False, sees=0.3)
        if level < 2:
            for a in (x[0] + 0.09, x[1] - 0.09):
                for b in (y[0] + 0.07, y[1] - 0.07):
                    out += self.wheel((a, b, 0.06), 0.06, 0.035, 1, "steel", 2)
            grip = [(x[1], y[0] + 0.05, 0.82), (x[1] + 0.07, y[0] + 0.05, 0.84), (x[1] + 0.07, y[1] - 0.05, 0.84), (x[1], y[1] - 0.05, 0.82)]
            out += self.tube(grip, 0.012, self.metal, self.k.colour("steel_grey", 1.4), 6, level=level)
        if level == 0:
            t = z[1] + 0.035
            out += self.tube([(-0.38, -0.08, t + 0.02), (0.05, 0.06, t + 0.02)], [0.012, 0.016], self.metal, self.k.colour("steel_grey", 1.6), 6)
            out += self.tube([(-0.40, -0.13, t + 0.03), (-0.37, -0.05, t + 0.03)], 0.022, self.metal, self.k.colour("steel_grey", 1.2), 8)
            out += self.block((0.16, 0.44), (-0.12, 0.08), (t, t + 0.13), 0.015, self.plastic, self.k.colour("steel_oxide"), 0)
            out += self.tube([(-0.12, 0.13, t), (-0.12, 0.13, t + 0.19), (-0.12, 0.13, t + 0.21), (-0.12, 0.13, t + 0.25)], [0.033, 0.033, 0.012, 0.012], self.metal, self.k.colour("steel_blue"), 8)
        return together(out)

    def generator(self, level):
        """An engine and its tank in a frame of tubes."""
        k, out = self.k, []
        frame = k.colour("iron", 1.1)
        for y in (-0.25, 0.25):
            line = [(-0.38, y, 0.05), (-0.38, y, 0.50), (-0.34, y, 0.56), (0.34, y, 0.56), (0.38, y, 0.50), (0.38, y, 0.05)]
            out += self.tube(line, 0.016, self.metal, frame, 6, level=level)
        for x, z in ((-0.38, 0.09), (0.38, 0.09), (-0.34, 0.56), (0.34, 0.56)):
            out += self.tube([(x, -0.25, z), (x, 0.25, z)], 0.014, self.metal, frame, 6, level=level, ends=False)
        out += self.block((-0.31, 0.31), (-0.21, 0.21), (0.40, 0.555), 0.05, self.metal, k.colour("steel_yellow", 0.75), level, 0.85)
        out += self.block((-0.34, 0.02), (-0.17, 0.17), (0.08, 0.38), 0.04, self.metal, k.colour("steel_graphite"), level, 0.6)
        out += self.block((0.04, 0.33), (-0.15, 0.19), (0.08, 0.37), 0.07, self.metal, k.colour("steel_grey", 0.8), level, 0.6)
        out.append(self.plate([(-0.35, -0.225, 0.12), (0.10, -0.225, 0.12), (0.10, -0.225, 0.38), (-0.35, -0.225, 0.38)], PANEL, self.kit))
        out.append(self.plate([(0.40, -0.17, 0.12), (0.40, 0.17, 0.12), (0.40, 0.17, 0.38), (0.40, -0.17, 0.38)], LOUVRES, self.kit, k.colour("steel_grey", 0.9), 0.6))
        if level < 2:
            out += self.tube([(0.0, 0, 0.55), (0.0, 0, 0.585)], 0.045, self.plastic, k.colour("rubber"), 8, level=level)
            out += self.wheel((-0.42, 0.18, 0.09), 0.09, 0.05, -1, "steel", 2) + self.wheel((0.42, 0.18, 0.09), 0.09, 0.05, 1, "steel", 2)
        return together(out)

    def can(self, level, paint, sheet=None):
        """A jerry can of 20 l, its narrow side to -y."""
        k = self.k
        paint, (x, y, h) = np.array(k.colour(paint)), (0.0825, 0.1725, 0.42)
        out = self.block((-x, x), (-y, y), (0, h), 0.035, sheet or self.metal, paint, level)
        for side in (-1, 1):
            c = [(side * (x + 0.003), -side * (y - 0.03), 0.03), (side * (x + 0.003), side * (y - 0.03), 0.03), (side * (x + 0.003), side * (y - 0.03), h - 0.03), (side * (x + 0.003), -side * (y - 0.03), h - 0.03)]
            out.append(self.plate(c, CAN, self.kit, paint, 0.75))
        if level < 2:
            for a in (-0.045, 0, 0.045):
                out += self.tube([(a, -0.02, h - 0.01), (a, -0.01, h + 0.05), (a, 0.12, h + 0.05), (a, 0.14, h - 0.01)], 0.009, sheet or self.metal, paint * 0.9, 5, level=level, ends=False)
            out += self.tube([(0, -0.12, h - 0.03), (0, -0.155, h + 0.045)], 0.028, self.metal, paint * 0.7, 7, level=level)
        return together(out)

    def cans(self, level):
        return together([moved(self.can(level, "steel_green"), (-0.24, 0.02, 0), 0.1), moved(self.can(level, "steel_green"), (0.0, 0, 0), -0.06),
                         moved(self.can(level, "plastic_red", self.plastic), (0.30, -0.10, 0), 0.7)])

    def cone(self, level, lie=False):
        """50 cm high, on a square foot."""
        q = np.linspace(0, 2 * np.pi, (13, 8, 5)[level])
        rows = [(0.115, 0.03), (0.030, 0.485), (0.024, 0.50)] if level == 0 else [(0.115, 0.03), (0.026, 0.50)]
        place = np.array([[(r * np.cos(a), r * np.sin(a), z) for a in q] for r, z in rows])
        down = np.array([1 - (z - 0.03) / 0.47 for _, z in rows])
        across = np.abs(1 - q / np.pi)[None] * np.ones((len(rows), 1))
        out = [sheet_of(place, CONE.uv(across, down[:, None] * np.ones((1, len(q)))), (1, 1, 1), self.kit, place * [1, 1, 0] + [0, 0, 0.0], 0.8)]
        out.append(self.disc(place[-1, :-1], np.array([0, 0, 1.0]), self.rubber, self.dark))
        out += self.block((-0.15, 0.15), (-0.15, 0.15), (0, 0.035), 0.012, self.rubber, self.k.colour("rubber", 1.5), level)
        one = together(out)
        return moved(turned(one, (0, 0, 0), 1.35), (0, 0, 0.147)) if lie else one

    def cones(self, level):
        """Four in a stack, and three beside it, of which one has fallen."""
        parts = [moved(self.cone(level), (0.01 * i, 0, 0.075 * i), 0.3 * i) for i in range(4)]
        return together([*parts, moved(self.cone(level), (0.52, -0.16, 0), 0.4), moved(self.cone(level), (0.86, 0.22, 0), 1.0), moved(self.cone(level, True), (-0.55, 0.25, 0.0), 2.2)])

    def barrier(self, level):
        """A trestle that folds: two pairs of legs with a hinge above, and striped boards on both sides."""
        out, white = [], self.k.colour("steel_white", 0.85)
        lean = lambda z, sign: sign * 0.30 * (1 - z / 1.02)
        for sign in (-1, 1):
            for x in (-0.68, 0.68):
                out += self.beam((x, lean(0, sign), -0.03), (x, lean(1.02, sign), 1.02), 0.035, self.metal, white)
            for low, high in ((0.74, 0.94), (0.38, 0.54)):
                a, b = lean(low, sign) + sign * 0.026, lean(high, sign) + sign * 0.026
                line = [(-0.80, a, low), (0.80, a, low), (0.80, b, high), (-0.80, b, high)]
                back = [(x, y - sign * 0.018, z) for x, y, z in line]
                out.append(self.plate(line if sign < 0 else [line[1], line[0], line[3], line[2]], STRIPES, self.kit))
                out.append(self.face(back[::-1] if sign < 0 else back, self.k.surface("planks_painted"), white, sees=0.45))
                top = [line[3], line[2], back[2], back[3]]
                out.append(self.face(top if sign < 0 else top[::-1], self.metal, white, sees=0.9))
        return together(out)

    def chair(self, level):
        """A folding chair of tubes and cloth, its front to -y."""
        k, out = self.k, []
        for x in (-0.24, 0.24):
            out += self.tube([(x, -0.20, 0.0), (x, 0.18, 0.44), (x, 0.24, 0.86)], 0.011, self.metal, k.colour("steel_grey"), 5, level=level)
            out += self.tube([(x, 0.22, 0.0), (x, -0.20, 0.44)], 0.011, self.metal, k.colour("steel_grey"), 5, level=level, ends=False)
        blue = k.colour("cloth_blue", 0.8)
        seat, back = [(-0.24, -0.20, 0.45), (0.24, -0.20, 0.45), (0.24, 0.18, 0.42), (-0.24, 0.18, 0.42)], [(-0.24, 0.185, 0.52), (0.24, 0.185, 0.52), (0.24, 0.235, 0.86), (-0.24, 0.235, 0.86)]
        for c in (seat, back):
            out += [self.face(c, self.cloth, blue, sees=0.75), self.face([(x, y + 0.006 * (c is back), z - 0.006 * (c is seat)) for x, y, z in c[::-1]], self.cloth, blue, sees=0.45)]
        return together(out)

    def tent(self, level, cloth, banner):
        """4.5 by 3 m, open in front, with a team's table, chairs and boxes."""
        k, out = self.k, []
        cloth, steel = np.array(k.colour(*cloth)), k.colour("galvanised")
        hx, hy, eaves, tip = 2.25, 1.5, 2.22, 3.28
        for x in (-hx, hx):
            for y in (-hy, hy):
                out += self.beam((x * 0.985, y * 0.985, -0.1), (x * 0.985, y * 0.985, eaves), 0.045, self.metal, steel)
                if level < 2:
                    out += self.box((x * 0.985 - 0.09, x * 0.985 + 0.09), (y * 0.985 - 0.09, y * 0.985 + 0.09), (0, 0.10), self.metal, k.colour("steel_graphite"))
        # The roof hangs a little between its edges and its ridge.
        ridge, n, m = 0.62, (12, 5, 2)[level], (6, 3, 2)[level]
        i, j = np.meshgrid(np.linspace(0, 1, n + 1), np.linspace(0, 1, m + 1), indexing="ij")
        for side in range(4):
            sign = -1 if side < 2 else 1
            if side % 2 == 0:
                low = np.stack([hx * (2 * i - 1), np.full(i.shape, sign * hy)], -1)
                high = np.stack([ridge * (2 * i - 1), np.zeros(i.shape)], -1)
            else:
                low = np.stack([np.full(i.shape, sign * hx), hy * (2 * i - 1)], -1)
                high = np.stack([np.full(i.shape, sign * ridge), np.zeros(i.shape)], -1)
            flat = low * (1.02 - 0.02 * j)[..., None] * (1 - j)[..., None] + high * j[..., None]
            z = eaves + (tip - eaves) * (0.62 * j + 0.38 * j**2.2) - 0.045 * np.sin(np.pi * i) * (1 - j) ** 2 - 0.02 * np.abs(np.sin(np.pi * 3 * i)) * (1 - j)
            place = np.concatenate([flat, z[..., None]], -1)
            uv = ROOF.uv(np.clip(0.5 + (i - 0.5) * (0.95 if side % 2 == 0 else 0.65), 0, 1), 1 - 0.95 * j)
            up = np.broadcast_to((0, 0, 1.0), place.shape)
            out.append(sheet_of(place, uv, cloth, self.kit, up, 0.97))
            # Light comes through the cloth, so it isn't dark from below.
            out.append(sheet_of(place - [0, 0, 0.012], uv, cloth * 1.35, self.kit, -up, 0.75))
            edge = place[:, 0]
            drop = np.stack([edge - [0, 0, 0.26], edge], 1)
            across = np.stack([np.linspace(0, 1, n + 1)] * 2, 1)
            if side % 2:
                across = 0.02 + 0.07 * across
            way = np.broadcast_to(((0, sign, 0.0) if side % 2 == 0 else (sign, 0, 0.0)), drop.shape)
            if side == 2:
                across = 1 - across
            here = BANNERS[banner].uv(across, np.stack([np.ones(n + 1), np.zeros(n + 1)], 1))
            out.append(sheet_of(drop, here, (1, 1, 1), self.kit, way, 0.85))
            out.append(sheet_of(drop - way * 0.01, ROOF.uv(across, np.full(across.shape, 0.4)), cloth * 1.2, self.kit, -way, 0.6))
        # Walls behind and half of one side.
        n = (18, 6, 2)[level]
        for points, way in (([(-hx, hy), (hx, hy)], (0, 1, 0.0)), ([(-hx, 0.1), (-hx, hy)], (-1, 0, 0.0))):
            t = np.linspace(0, 1, n + 1)[:, None]
            foot = np.array(points[0]) * (1 - t) + np.array(points[1]) * t
            wave = 0.03 * np.sin(np.arange(n + 1) * 2.1)[:, None] * np.array(way)[None, :2] * (level == 0)
            place = np.stack([np.column_stack([foot + wave, np.full(n + 1, 0.03)]), np.column_stack([foot + wave * 0.3, np.full(n + 1, eaves - 0.05)])], 1)
            uv = ROOF.uv(np.stack([np.linspace(0, 1, n + 1)] * 2, 1), np.stack([np.ones(n + 1), np.full(n + 1, 0.55)], 1))
            sees = np.array([0.5, 0.8])[None] * np.ones((n + 1, 1))
            out.append(sheet_of(place, uv, cloth, self.kit, np.broadcast_to(way, place.shape), sees))
            out.append(sheet_of(place - np.array(way) * 0.01, uv, cloth * 1.3, self.kit, -np.broadcast_to(way, place.shape), sees * 0.9))
        if level == 2:
            return together(out)
        if level == 0:
            for a, b in (((-hx, -hy), (hx, -hy)), ((-hx, hy), (hx, hy)), ((-hx, -hy), (-hx, hy)), ((hx, -hy), (hx, hy))):
                a, b = np.array(a) * 0.985, np.array(b) * 0.985
                for t0, t1, z0, z1 in ((0, 0.5, 2.16, 1.80), (0, 0.5, 1.80, 2.16), (0.5, 1, 2.16, 1.80), (0.5, 1, 1.80, 2.16)):
                    out += self.beam((*(a + (b - a) * t0), z0), (*(a + (b - a) * t1), z1), 0.022, self.metal, steel)
        # The table, below a cloth, and what is on it.
        out += self.block((-1.35, 0.45), (0.45, 1.15), (0.70, 0.735), 0.01, self.cloth, k.colour("canvas", 0.8), level, 0.7)
        out += self.box((-1.34, 0.44), (0.46, 1.14), (0.32, 0.70), self.cloth, k.colour("canvas", 0.7), top=False, sees=0.5)
        for x in (-1.25, 0.35):
            for y in (0.52, 1.08):
                out += self.beam((x, y, 0), (x, y, 0.4), 0.03, self.metal, steel)
        for x, turn in ((-0.95, 0.2), (-0.20, -0.15)):
            c, s_ = np.cos(turn), np.sin(turn)
            to = lambda a, b, z: (x + c * a - s_ * b, 0.80 + s_ * a + c * b, z)
            out.append(self.face([to(-0.17, -0.13, 0.75), to(0.17, -0.13, 0.75), to(0.17, 0.10, 0.75), to(-0.17, 0.10, 0.75)], self.plastic, k.colour("rubber", 1.2), sees=0.7))
            line = [to(-0.17, 0.10, 0.76), to(0.17, 0.10, 0.76), to(0.17, 0.16, 0.98), to(-0.17, 0.16, 0.98)]
            out += [self.plate(line, SCREEN, self.kit), self.face([(a, b + 0.008, z) for a, b, z in line[::-1]], self.plastic, k.colour("steel_grey"), sees=0.5)]
        for x, y, turn in ((-0.95, -0.02, 3.3), (-0.15, 0.05, 2.9), (0.95, -0.35, 1.2), (1.25, 0.60, 0.9)):
            out.append(moved(self.chair(level), (x, y, 0), turn))
        for x, y, z, paint in ((1.70, 1.10, 0, "steel_graphite"), (1.70, 1.10, 0.36, "steel_blue"), (-1.85, 1.05, 0, "plastic_red"), (-1.80, 0.45, 0, "steel_graphite")):
            out += self.block((x - 0.30, x + 0.30), (y - 0.20, y + 0.20), (z, z + 0.35), 0.02, self.plastic, k.colour(paint, 0.85), level, 0.55)
        if level == 0:
            # A helmet, bottles, and papers.
            q, v = np.meshgrid(np.linspace(0, 2 * np.pi, 13), np.linspace(-1.2, np.pi / 2, 7), indexing="ij")
            ball = np.stack([0.13 * np.cos(v) * np.cos(q), 0.155 * np.cos(v) * np.sin(q), 0.14 * np.sin(v)], -1) + [0.22, 0.85, 0.87]
            out.append(sheet_of(ball, np.stack([q / 7, v / 4 + 0.5], -1), k.colour("steel_white", 0.95), self.metal, np.array([0.22, 0.85, 0.87]), 0.7))
            for x, y in ((-0.55, 0.95), (-0.48, 0.90), (0.36, 0.62)):
                out += self.tube([(x, y, 0.735), (x, y, 0.90), (x, y, 0.93), (x, y, 0.965)], [0.032, 0.032, 0.013, 0.013], self.plastic, k.colour("paint_ice_blue", 0.7), 7)
            out.append(self.face([(-0.62, 0.55, 0.738), (-0.42, 0.52, 0.738), (-0.38, 0.79, 0.738), (-0.58, 0.82, 0.738)], self.cloth, k.colour("paint_white"), sees=0.8))
        return together(out)

    def scooter(self, level, paint):
        """With small wheels and a flat floor, on its stand."""
        k, out = self.k, []
        paint, black = np.array(k.colour(*paint)), k.colour("rubber")
        for y in (-0.64, 0.62):
            for side in (-1, 1):
                out += self.wheel((side * 0.012, y, 0.215), 0.215, 0.095, side, "star", level + 1)
        t = lambda points, r, sheet=self.metal, colour=paint, sides=10 - 2 * level, flat=1.0, sees=0.75: self.tube(points, r, sheet, colour, sides, sees, flat=flat, level=level)
        # The shield before the knees, the floor, and the body below the seat.
        out += t([(0, -0.42, 0.26), (0, -0.46, 0.42), (0, -0.44, 0.62), (0, -0.39, 0.80), (0, -0.36, 0.93)], [0.045, 0.060, 0.060, 0.052, 0.030], flat=3.6)
        out += t([(0, -0.45, 0.27), (0, -0.20, 0.26), (0, 0.08, 0.27)], [0.14, 0.155, 0.13], self.plastic, black, flat=0.3)
        out += t([(0, 0.02, 0.38), (0, 0.09, 0.53), (0, 0.35, 0.60), (0, 0.62, 0.64), (0, 0.90, 0.70)], [0.10, 0.15, 0.17, 0.145, 0.05], flat=0.95)
        out += t([(0, 0.04, 0.745), (0, 0.14, 0.765), (0, 0.42, 0.775), (0, 0.55, 0.81), (0, 0.84, 0.83)], [0.08, 0.13, 0.14, 0.13, 0.08], self.plastic, k.colour("rubber", 0.8), flat=0.42)
        out += t([(0, 0.36, 0.30), (0, 0.62, 0.27)], [0.11, 0.09], self.metal, k.colour("steel_graphite"), 8, sees=0.4)
        # The fork, a mudguard, the bars with the lamp, and mirrors.
        out += t([(0, -0.62, 0.20), (0, -0.50, 0.60)], 0.030, self.metal, k.colour("steel_grey"), 6)
        q = np.linspace(0.1, 2.6, 7)
        out += t(np.column_stack([0 * q, -0.64 + 0.25 * np.cos(q), 0.215 + 0.25 * np.sin(q)]), 0.022, flat=3.2)
        out += t([(0, -0.40, 0.88), (0, -0.41, 0.97), (0, -0.38, 1.05)], [0.06, 0.085, 0.05], flat=1.4)
        out += t([(-0.33, -0.24, 1.02), (-0.20, -0.32, 1.05), (0, -0.36, 1.03), (0.20, -0.32, 1.05), (0.33, -0.24, 1.02)], 0.016, self.rubber, black, 6)
        out.append(self.plate([(-0.09, -0.497, 0.91), (0.09, -0.497, 0.91), (0.09, -0.482, 1.01), (-0.09, -0.482, 1.01)], LAMPS["fog"], self.car))
        tail = [(0.07, 0.915, 0.66), (-0.07, 0.915, 0.66), (-0.07, 0.905, 0.74), (0.07, 0.905, 0.74)]
        out.append(self.plate(tail, LAMPS["tail"], self.car))
        out.append(self.plate([(0.10, 0.90, 0.47), (-0.10, 0.90, 0.47), (-0.10, 0.92, 0.61), (0.10, 0.92, 0.61)], PLATES[4], self.car))
        out.append(self.face([(-0.10, 0.895, 0.47), (0.10, 0.895, 0.47), (0.10, 0.915, 0.61), (-0.10, 0.915, 0.61)], self.metal, black, sees=0.4))
        if level == 0:
            for side in (-1, 1):
                out += t([(side * 0.20, -0.32, 1.06), (side * 0.27, -0.33, 1.24)], 0.007, self.metal, black, 5)
                out += self.block((side * 0.30 - 0.055, side * 0.30 + 0.055), (-0.345, -0.32), (1.21, 1.30), 0.012, self.plastic, black)
                out.append(self.face([(side * 0.30 + 0.045, -0.318, 1.22), (side * 0.30 - 0.045, -0.318, 1.22), (side * 0.30 - 0.045, -0.318, 1.29), (side * 0.30 + 0.045, -0.318, 1.29)], self.glass, k.colour("glass", 3.0)))
            out += t([(0.12, 0.30, 0.24), (0.15, 0.55, 0.26), (0.16, 0.86, 0.33)], [0.02, 0.045, 0.045], self.metal, k.colour("steel_graphite", 0.8), 8)
            out += t([(0.0, 0.30, 0.22), (0.13, 0.36, 0.01)], 0.012, self.metal, black, 5) + t([(0.0, 0.30, 0.22), (-0.13, 0.36, 0.01)], 0.012, self.metal, black, 5)
        return together(out)

    def ground(self):
        """Grass that wheels and feet have worn off, 13 by 8 m, with a ragged edge that goes into the land."""
        q, rings = np.arange(40) / 40 * 2 * np.pi, [(0.0, 0.035), (0.5, 0.035), (0.86, 0.03), (1.0, -0.04)]
        edge = 1 + 0.10 * np.sin(3 * q + 1) + 0.07 * np.sin(7 * q) + 0.05 * np.sin(13 * q + 2)
        place = np.concatenate([np.column_stack([6.5 * r * edge * np.cos(q), 4.0 * r * edge * np.sin(q), np.full(40, z)]) for r, z in rings])
        t = [w for k in range(3) for i in range(40) for a, b in [(k * 40 + i, k * 40 + (i + 1) % 40)] for w in ([a, a + 40, b + 40], [a, b + 40, b])]
        return shape(place, (place[:, :2] + 9) / 3.0, (0, 0, 1), 0.85, (0.56, 0.52, 0.34), self.k.surface("plaster_rough"), 1, t)


    # ---- Vehicles

    def vehicle(self, level, name, paint, plate=0):
        # Years in the sun and the dust of the road: a seventh of each paint is a dull white.
        faded = 0.86 * np.array(self.k.colour(*paint)) + 0.14 * np.array(self.k.colour("canvas_white", 0.55))
        return together(Body(self, CARS[name], level, faded, plate).parts())


class Body:
    """One vehicle, its nose to -y and its middle at 0. Its right half is made, and mirrored."""

    def __init__(self, things, car, level, paint, plate):
        self.s, self.c, self.level, self.paint, self.plate = things, car, level, np.array(paint), plate
        self.long = car["length"]
        q = np.linspace(0, np.pi / 2, 60)
        self.ends = []
        for deep, power in (car["nose"], car["tail"]):
            self.ends.append((deep * (1 - np.cos(q) ** (2 / power)), np.sin(q) ** (2 / power)))

    # Where its sides are. `u` is 0 to 1 round the nose, from the middle to the side, 1 to 2 along the side, and 2 to 3 round the tail.
    def plan(self, u):
        u = np.asarray(u, float)
        (fa, fb), (ra, rb) = self.ends
        on = np.linspace(0, 1, 60)
        front, back = self.c["nose"][0], self.long - self.c["tail"][0]
        a = np.where(u < 1, np.interp(u, on, fa), np.where(u > 2, self.long - np.interp(3 - u, on, ra), front + (np.clip(u, 1, 2) - 1) * (back - front)))
        b = np.where(u < 1, np.interp(u, on, fb), np.where(u > 2, np.interp(3 - u, on, rb), 1.0))
        return a, b

    def u_of(self, a):
        """On the side only."""
        front, back = self.c["nose"][0], self.long - self.c["tail"][0]
        return 1 + (np.asarray(a, float) - front) / (back - front)

    def belt(self, u):
        return smooth(self.plan(u)[0], self.c["belt"])

    def skin(self, u, z):
        """A place of the skirt."""
        c = self.c
        u, z = np.broadcast_arrays(np.asarray(u, float), np.asarray(z, float))
        a, b = self.plan(u)
        t = np.clip((z - c["sill"]) / (self.belt(u) - c["sill"]), -0.2, 1)
        half = c["wide"] / 2 * smooth(t, c["section"]) * smooth(a / self.long, c["taper"])
        front = np.clip(1 - a / (c["nose"][0] * 1.2), 0, 1) ** 1.2
        back = np.clip(1 - (self.long - a) / (c["tail"][0] * 1.5), 0, 1) ** 1.2
        a = a + front * smooth(t, c["face"]) - back * smooth(t, c["rump"])
        # The arches stand out a little.
        for w in c["wheels"]:
            r = np.hypot(a - w, z - c["radius"])
            half = half + 0.022 * np.exp(-(((r - c["arch"]) / 0.055) ** 2)) * (r > c["arch"] - 0.02)
        return np.stack([half * b, a - self.long / 2, z], -1)

    def panel(self, u, z):
        """The same on the flat pieces that are drawn, so that what lies on them neither sinks in nor floats."""
        u, z = np.broadcast_arrays(np.asarray(u, float), np.asarray(z, float))
        us, rows, place, low, top = self.drawn
        i = np.clip(np.searchsorted(us, u, "right") - 1, 0, len(us) - 2)
        x = np.clip((u - us[i]) / np.maximum(us[i + 1] - us[i], 1e-9), 0, 1)
        t = np.clip((z - low[i] * (1 - x) - low[i + 1] * x) / ((top[i] - low[i]) * (1 - x) + (top[i + 1] - low[i + 1]) * x), 0, 1)
        j = np.clip(np.searchsorted(rows, t, "right") - 1, 0, len(rows) - 2)
        y, x = ((t - rows[j]) / (rows[j + 1] - rows[j]))[..., None], x[..., None]
        return (place[i, j] * (1 - y) + place[i, j + 1] * y) * (1 - x) + (place[i + 1, j] * (1 - y) + place[i + 1, j + 1] * y) * x

    def low(self, a):
        """Where the skirt ends below, for places on the side."""
        c = self.c
        z = np.full(np.shape(a), c["sill"])
        for w in c["wheels"]:
            d = np.abs(np.asarray(a) - w)
            z = np.where(d < c["arch"] - 1e-6, np.maximum(z, c["radius"] + np.sqrt(np.maximum(c["arch"] ** 2 - d**2, 0))), z)
        return z

    def metal(self, place, colour=None, dirt=1.0):
        """Paint with dust on it, and how much sky each place sees."""
        z, a = place[..., 2], place[..., 1] + self.long / 2
        colour = np.broadcast_to(self.paint if colour is None else colour, place.shape)
        dust = 0.75 * step(0.85, 0.18, z)
        for w in self.c["wheels"]:
            dust = dust + 0.45 * np.exp(-(((a - w - 0.40) / 0.30) ** 2 + ((z - 0.42) / 0.26) ** 2))
        dust = (0.36 * dirt * np.clip(dust, 0, 1))[..., None]
        return colour * (1 - dust) + np.array(self.s.k.colour("farm_track", 0.75)) * dust, np.clip(0.50 + 0.36 * z, 0.45, 0.97)

    def sheet(self, place, outside, colour=None, sheet=None, middle=False, dirt=1.0, normal=None):
        shown, sees = self.metal(place, colour, dirt)
        uv = np.stack([place[..., 1] + self.long / 2 + 0.7 * place[..., 0], 4 - place[..., 2]], -1) / 2.0
        return sheet_of(place, uv, shown, sheet or self.s.metal, outside, sees, middle=middle, normal=normal)

    def pane(self, g, last):
        """Which way the windscreen and the rear window look at g: one bent pane each, so that the sky in them has no crease.
        None for the windows at the side."""
        front = g[-1] <= 2
        if not front and g[0] < last - 2:
            return None
        def flat(a):
            a = a if front else last - a
            way = np.cross(self.house(a + 0.45, 0.5) - self.house(a - 0.45, 0.5), self.house(a, 0.9) - self.house(a, 0.1))
            return unit(way * (1 if way[2] > 0 else -1))
        ways = np.array([flat(0.5) * [0, 1, 1], flat(0.5) + flat(1.5), flat(1.5)])
        h = np.abs(g if front else last - g)
        return unit(np.column_stack([np.interp(h, (0, 1, 2), unit(ways)[:, k]) for k in range(3)]))

    def patch(self, on, u, v, area=None, colour=(1, 1, 1), lift=0.0045, steps=(4, 2), sheet=None):
        """Something that lies on a surface: `on(u, v)` is a place of it, for u from u[0] to u[1], and v may depend on u.
        `area` is its picture."""
        n, m = (max(1, -(-s // (1, 2, 4)[self.level])) for s in steps)
        i, j = np.meshgrid(np.linspace(0, 1, n + 1), np.linspace(0, 1, m + 1), indexing="ij")
        uu = u[0] + (u[1] - u[0]) * i
        low, high = (f(uu) if callable(f) else f for f in v)
        vv = low + (high - low) * j
        e = 1e-3
        way = np.cross(on(uu + e, vv) - on(uu - e, vv), on(uu, vv + e) - on(uu, vv - e))
        place = on(uu, vv)
        way = unit(way)
        # Out is away from the middle of the car.
        sign = np.sign((way * (place - np.array([0, 0, 0.7]))).sum(-1).mean()) or 1.0
        way = way * sign
        # The pieces below are coarser from afar, so that their ridges stand out further.
        place = place + way * lift * (1, 3.5, 6)[self.level]
        if area is None:
            uv = np.full((*place.shape[:2], 2), PLAIN[0]) if (sheet or self.s.car) == self.s.car else np.stack([place[..., 1] + 3 + place[..., 0], 4 - place[..., 2]], -1) / 3
        else:
            uv = area.uv(i, 1 - j)
        return sheet_of(place, uv, colour, sheet or self.s.car, way, np.clip(0.5 + 0.33 * place[..., 2], 0, 0.95))

    def seam(self, on, points, wide=0.007):
        """A gap between two sheets of metal, from one place (u, v) of a surface to the next."""
        if self.level > 1:
            return []
        out = []
        for a, b in zip(points[:-1], points[1:]):
            n = max(1, min(14, int(np.linalg.norm(np.ptp(on(np.array([a[0], b[0]]), np.array([a[1], b[1]])), 0)) / 0.08))) if self.level == 0 else 3
            t = np.linspace(0, 1, n + 1)
            uv = np.array(a)[None] * (1 - t[:, None]) + np.array(b)[None] * t[:, None]
            p, e = on(uv[:, 0], uv[:, 1]), 1e-3
            way = unit(np.cross(on(uv[:, 0] + e, uv[:, 1]) - on(uv[:, 0] - e, uv[:, 1]), on(uv[:, 0], uv[:, 1] + e) - on(uv[:, 0], uv[:, 1] - e)))
            way *= np.where((way * (p - np.array([0, 0, 0.7]))).sum(-1, keepdims=True) < 0, -1, 1)
            side = unit(np.cross(way, np.gradient(p, axis=0))) * wide * (0.5 if self.level == 0 else 0.9)
            place = np.stack([p - side, p + side], 1) + way[:, None] * (0.004, 0.009)[self.level]
            out.append(sheet_of(place, np.full((*place.shape[:2], 2), PLAIN[0]), self.s.k.colour("rubber", 0.35), self.s.car, np.repeat(way[:, None], 2, 1), 0.5))
        return out

    # The greenhouse. `g` goes round it from the middle of the windscreen, 2 at its edge, to the middle of the rear window.
    def base(self, g):
        c, keys = self.c, self.c["green"]
        rows = []
        for i, key in enumerate(keys):
            foot = key[0]
            if len(foot) == 3:
                rows.append(foot)
            else:
                u = self.u_of(foot[0]) if foot[0] != "tail" else foot[1]
                p = self.skin(u, self.belt(u))
                rows.append((p[1] + self.long / 2, p[0], p[2]))
        return smooth(g, [(i, *row) for i, row in enumerate(rows)])

    def rail(self, g):
        return smooth(g, [(i, *key[1]) for i, key in enumerate(self.c["green"])])

    def house(self, g, v):
        """A place of the greenhouse, `v` from its foot to the edge of the roof."""
        g, v = np.broadcast_arrays(np.asarray(g, float), np.asarray(v, float))
        low, high = self.base(g), self.rail(g)
        p = low + (high - low) * v[..., None]
        bulge = self.c["bulge"] * 4 * v * (1 - v)
        side = step(1.4, 2.6, g) * step(len(self.c["green"]) - 1.4, len(self.c["green"]) - 2.6, g)
        p = p + np.stack([-(1 - side) * bulge * np.where(g < 4, 1, -1), side * bulge, 0 * v], -1)
        return np.stack([p[..., 1], p[..., 0] - self.long / 2, p[..., 2]], -1)

    def cover(self, side, middle, front, back, crown, outside, counts, colour=None):
        """What four lines go round: `side(h)` from front to back, `middle(h)`, `front(w)` and `back(w)` from the side to the middle."""
        h, w = np.meshgrid(np.linspace(0, 1, counts[0] + 1), np.linspace(0, 1, counts[1] + 1), indexing="ij")
        place = (1 - w)[..., None] * side(h) + w[..., None] * middle(h) + (1 - h)[..., None] * front(w) + h[..., None] * back(w)
        for i, j, share in ((0, 0, (1 - h) * (1 - w)), (0, 1, (1 - h) * w), (1, 0, h * (1 - w)), (1, 1, h * w)):
            place = place - share[..., None] * (front(np.array(float(j))) if i == 0 else back(np.array(float(j))))
        place[..., 2] += crown * np.sin(np.pi * h) ** 0.7 * np.sin(np.pi / 2 * w) ** 0.8
        return self.sheet(place, np.broadcast_to(outside, place.shape), colour, middle=True, dirt=0.6), place

    def parts(self):
        c, s, k, level = self.c, self.s, self.s.k, self.level
        half, last = [], len(c["green"]) - 1
        black = np.array(k.colour("rubber", 0.9))
        # The skirt. Its columns stand closer at the arches, and each arch begins with a step.
        front, back = c["nose"][0], self.long - c["tail"][0]
        us, lows = [np.linspace(0, 1, (10, 5, 3)[level] + 1)[:-1]], []
        lows.append(np.full(len(us[0]), c["sill"]))
        at = front
        for w in c["wheels"]:
            a = np.linspace(at, w - c["arch"], (6, 3, 2)[level] + 1)
            arch = w - c["arch"] * np.cos(np.linspace(0, np.pi, (15, 8, 5)[level]))
            us += [self.u_of(a), self.u_of(arch)]
            up = self.low(arch)
            up[[0, -1]] = c["radius"]
            lows += [np.full(len(a), c["sill"]), up]
            at = w + c["arch"]
        a = np.linspace(at, back, (4, 2, 2)[level] + 1)
        us += [self.u_of(a), 3 - np.linspace(1, 0, (9, 5, 3)[level] + 1)[1:]]
        lows += [np.full(len(a), c["sill"]), np.full(len(us[-1]), c["sill"])]
        u, low = np.concatenate(us), np.concatenate(lows)
        rows = np.array(((0, 0.10, 0.22, 0.36, 0.50, 0.62, 0.72, 0.84, 0.93, 1.0), (0, 0.10, 0.45, 0.72, 0.93, 1.0), (0, 0.5, 1.0))[level])
        z = low[:, None] + (self.belt(u) - low)[:, None] * rows[None]
        place = self.skin(np.broadcast_to(u[:, None], z.shape), z)
        self.drawn = u, rows, place, low, self.belt(u)
        out = place * [1, 1, 0]
        out[..., 1] *= 0.25
        if level < 2:
            half.append(self.sheet(place[:, 1:], out[:, 1:]))
            half.append(self.sheet(place[:, :2], out[:, :2], np.array(k.colour("plastic_worn", c["trim"])), s.plastic))
        else:
            half.append(self.sheet(place, out))
        # Inside of the arches it is dark, and so it is below the floor.
        for w in c["wheels"]:
            q = np.linspace(-0.25, np.pi + 0.25, (13, 7, 4)[level])
            y, zz = w - c["arch"] * np.cos(q) - self.long / 2, c["radius"] + c["arch"] * np.sin(q)
            edge = self.skin(self.u_of(np.clip(w - c["arch"] * np.cos(q), front, back)), np.maximum(zz, c["sill"]))[:, 0] - 0.004
            tunnel = np.stack([np.column_stack([edge, y, zz]), np.column_stack([edge * 0 + c["wide"] / 2 - 0.42, y, zz])], 1)
            half.append(sheet_of(tunnel, np.full((*tunnel.shape[:2], 2), 0.3), self.s.dark, s.rubber, np.array([0, w - self.long / 2, c["radius"]]) * 2 - tunnel, 0.12))
            half.append(s.disc(tunnel[:, 1], np.array([1.0, 0, 0]), s.rubber, self.s.dark, 0.1))
        floor = [(c["wide"] / 2 - 0.42, front * 0.6), (c["wide"] / 2 - 0.42, self.long - c["tail"][0] * 0.6)]
        for a_, b_ in ((c["wheels"][0] + c["arch"], c["wheels"][1] - c["arch"]),):
            half += [s.face([(c["wide"] / 2 - 0.10, a_ - self.long / 2, c["sill"] - 0.07), (c["wide"] / 2 - 0.10, b_ - self.long / 2, c["sill"] - 0.07), (c["wide"] / 2 - 0.05, b_ - self.long / 2, c["sill"] + 0.04), (c["wide"] / 2 - 0.05, a_ - self.long / 2, c["sill"] + 0.04)], s.rubber, self.s.dark, sees=0.2)]
        for (x, a_), way in zip(floor, (-1, 1)):
            line = [(0, a_ - self.long / 2, c["sill"] - 0.05), (x, a_ - self.long / 2, c["sill"] - 0.05), (x, a_ - self.long / 2, c["sill"] + 0.12), (0, a_ - self.long / 2, c["sill"] + 0.12)]
            half.append(s.face(line if way < 0 else [line[1], line[0], line[3], line[2]], s.rubber, self.s.dark, sees=0.15))
        # The bonnet, from the skirt's edge to the foot of the windscreen.
        corner, cowl = c["corner"], self.u_of(c["green"][2][0][0]) if len(c["green"][2][0]) < 3 else self.u_of(c["cowl"])
        edge = lambda u_: self.skin(u_, self.belt(u_))
        side = lambda h: edge(corner + (cowl - corner) * h)
        nose = lambda w: edge(corner * (1 - w))
        foot = lambda w: self.house(2 - 2 * np.asarray(w), 0.0)
        middle = lambda h: nose(np.array(1.0)) * (1 - h)[..., None] + foot(np.array(1.0)) * h[..., None]
        bonnet, there = self.cover(side, middle, nose, foot, c["bonnet"], (0, 0, 1.0), ((12, 7), (5, 3), (2, 2))[level])
        half.append(bonnet)
        # The greenhouse in parts: each has its colour, and the panes are glass.
        v = np.array(((0, 0.06, 0.3, 0.6, 0.88, 1.0), (0, 0.06, 0.5, 0.88, 1.0), (0, 0.06, 0.88, 1.0))[level])
        for g, what in zip(range(last), c["parts"]):
            counts = {0: 7 if g < 2 or g > last - 3 else 3, 1: 3 if g < 2 or g > last - 3 else 1, 2: 1}[level]
            gs = np.linspace(g, g + 1, counts + 1)
            place = self.house(gs[:, None], v[None])
            way = place * [1, 1, 0]
            way[..., 1] = np.where((g < 2) | (g > last - 3), way[..., 1] * 3, 0)
            normal = self.pane(gs, last)
            if normal is not None:
                # It is bent a little from its foot to the roof too, or else the clouds in it are drawn out.
                normal = unit(normal[:, None] + 0.35 * (v[None, :, None] - 0.5) * np.array([0, 0, 1.0]))
            if what == "paint":
                half.append(self.sheet(place, way, dirt=0.5))
                continue
            for a_, b_, sheet, colour in ((0, 1, s.metal, black), (1, len(v) - 2, s.glass, k.colour("glass")), (len(v) - 2, len(v) - 1, s.metal, self.paint)):
                if what == "black":
                    sheet, colour = s.metal, black if a_ < len(v) - 2 else self.paint
                part = place[:, a_ : b_ + 1]
                half.append(self.sheet(part, way[:, a_ : b_ + 1], colour, sheet, dirt=0.3 if sheet == s.glass else 0.0, normal=normal if normal is None else normal[:, a_ : b_ + 1]))
        # The roof.
        ga, gb = 2.0, last - 2.0
        rail = lambda g: self.house(g, 1.0)
        side = lambda h: rail(ga + (gb - ga) * h)
        front_, back_ = (lambda w: rail(2 - 2 * np.asarray(w))), (lambda w: rail(last - 2 + 2 * np.asarray(w)))
        middle = lambda h: front_(np.array(1.0)) * (1 - h)[..., None] + back_(np.array(1.0)) * h[..., None]
        roof, there = self.cover(side, middle, front_, back_, c["crown"], (0, 0, 1.0), ((14, 6), (6, 3), (2, 2))[level])
        half.append(roof)
        half += self.details()
        for w in c["wheels"]:
            half += s.wheel((c["wide"] / 2 - c["inset"] - c["tyre"] / 2, w - self.long / 2, c["radius"]), c["radius"], c["tyre"], 1, c["rim"], level)
        return mirrored(half) + self.once()

    def details(self):
        """Lamps, gaps, handles and mirrors, on one side."""
        c, s, k, level = self.c, self.s, self.s.k, self.level
        out = []
        for name, u, low, high in c["lamps"]:
            tail = name.startswith("tail")
            # Of a picture, the left is where the car's middle is.
            out.append(self.patch(self.panel, u if u[0] < 1 else u[::-1], (low, high), LAMPS[name], steps=(8, 4) if name == "head" or tail else (4, 2)))
        for name, g, v in c.get("house_lamps", ()):
            out.append(self.patch(self.house, g, v, LAMPS[name], lift=0.007, steps=(4, 2)))
        for points in c["gaps"]:
            out += self.seam(self.panel, [(self.u_of(a), z if z < 9 else self.belt(self.u_of(a)) - 0.004) for a, z in points])
        for points in c["round_gaps"]:
            out += self.seam(self.panel, points)
        # Round the bonnet.
        us = np.concatenate([np.linspace(0, c["corner"], 7), self.u_of(np.linspace(c["nose"][0] + 0.1, c["cowl"] - 0.05, 4))])
        out += self.seam(self.panel, [(u, self.belt(u) - 0.012) for u in us])
        for points in c["house_gaps"]:
            out += self.seam(self.house, points)
        if level < 2:
            for a, z in c["handles"]:
                p = self.skin(self.u_of(a), z)
                out.append(self.patch(self.panel, (self.u_of(a - 0.09), self.u_of(a + 0.09)), (z - 0.028, z + 0.022), colour=k.colour("rubber", 0.6), lift=0.004, steps=(1, 1)))
                out += s.block((p[0] - 0.005, p[0] + 0.030), (p[1] - 0.10, p[1] + 0.10), (z + 0.002, z + 0.030), 0.012, s.metal, self.paint, level, 0.85)
            for a0, z0, a1, z1 in c["bands"]:
                out.append(self.patch(self.panel, (self.u_of(a0), self.u_of(a1)), (z0, z1), colour=k.colour("rubber", 1.1), lift=0.008, steps=(5, 1)))
            # See-through: the light of the other side's windows, and the seats before it.
            for g, v, much in c["through"]:
                out.append(self.patch(self.house, g, v, colour=np.array(k.colour("glass", 1.0)) * much, lift=0.003, steps=(2, 1), sheet=s.glass))
        a, z, size = c["mirror"]
        root = self.house(a, 0.10)
        x, y, z = root[0], root[1], root[2] + z
        if level < 2:
            out += s.tube([(x - 0.02, y, z - 0.05), (x + 0.09, y - 0.01, z - 0.03)], 0.022, s.plastic, k.colour("rubber"), 6, level=level)
        out += s.block((x + 0.06, x + 0.06 + 0.2 * size, ), (y - 0.055 * size, y + 0.045 * size), (z - 0.06, z - 0.06 + 0.15 * size * c.get("tall", 1)), 0.04, s.metal, black_or(self.paint, c, k), level, 0.85)
        glass = [(x + 0.225 * size + 0.02, y + 0.047 * size, z - 0.05), (x + 0.075, y + 0.047 * size, z - 0.05), (x + 0.075, y + 0.047 * size, z - 0.07 + 0.15 * size * c.get("tall", 1)), (x + 0.225 * size + 0.02, y + 0.047 * size, z - 0.07 + 0.15 * size * c.get("tall", 1))]
        out.append(s.face(glass, s.glass, k.colour("glass", 3.0), sees=0.8))
        if c.get("rails") and level < 2:
            g = np.linspace(3.2, len(c["green"]) - 3.4, 7)
            p = self.house(g, 1.0) + [-0.05, 0, 0]
            lift = np.array([0.0, 0.045, 0.05, 0.05, 0.05, 0.045, 0.0])[:, None] * [0, 0, 1]
            out += s.tube(p + lift, 0.014, s.metal, k.colour("steel_graphite", 0.7), 6, level=level)
        return out

    def once(self):
        """What a car has only in its middle, or on one side."""
        c, s, k, level = self.c, self.s, self.s.k, self.level
        out = []
        both = {}
        for where in (True, False):
            both[where] = lambda u, v, where=where: self.panel(np.abs(u) if where else 3 - np.abs(u), v) * np.stack([np.where(np.asarray(u) < 0, -1.0, 1.0) * (1 if where else -1), np.ones(np.shape(u)), np.ones(np.shape(u))], -1)
        for name, where, reach, low, high in c["middle"]:
            out.append(self.patch(both[where], (-reach, reach), (low, high), LAMPS[name] if name in LAMPS else None, k.colour("rubber", 1.2) if name not in LAMPS else (1, 1, 1), steps=(20, max(1, round((high - low) / 0.045)))))
        for where, low in ((True, c["plates"][0]), (False, c["plates"][1])):
            on, sign = both[where], -1 if where else 1
            y = on(np.array(0.0), np.array(low + 0.055))[1] + sign * 0.022
            line = [(-0.26, y, low), (0.26, y, low), (0.26, y, low + 0.11), (-0.26, y, low + 0.11)]
            out.append(s.plate(line if where else [line[1], line[0], line[3], line[2]], PLATES[self.plate], s.car))
        if level == 0:
            # Wipers, an aerial, and the pipe below the tail.
            for g0, g1 in ((1.15, 0.35), (-0.1, -0.95)):
                on = lambda g, v: self.house(np.abs(g), v) * [1 if g >= 0 else -1, 1, 1]
                a, b = on(g0, 0.03) + [0, -0.02, 0.012], on(g1, 0.10) + [0, -0.022, 0.012]
                out += s.beam(a, b, 0.014, s.rubber, k.colour("rubber", 0.7))
            top = self.house(len(c["green"]) - 1.0, 1.0)
            out += s.tube([(0, top[1] - 0.16, top[2] + 0.0), (0, top[1] - 0.10, top[2] + 0.055), (0, top[1] - 0.02, top[2] + 0.062)], [0.032, 0.018, 0.006], s.metal, k.colour("rubber"), 6)
            tail = self.long / 2 - 0.10
            out += s.tube([(0.42, tail - 0.3, c["sill"] - 0.01), (0.42, tail + 0.05, c["sill"] - 0.01)], 0.03, s.metal, k.colour("rust_dark"), 8, ends=False)
        return out


def black_or(paint, car, k):
    return k.colour("rubber", 1.2) if car.get("plain") else paint


# ---- How each vehicle is formed. The numbers of `green` go round the greenhouse: the foot, as a place of its own (a, b, z), or as m
# along the belt line, or as a place round the tail, and the edge of the roof above it, always a place of its own.

CARS = {
    "estate": {
        "length": 4.68, "wide": 1.80, "sill": 0.20, "radius": 0.325, "arch": 0.365, "tyre": 0.205, "inset": 0.035, "wheels": (0.90, 3.62), "rim": "alloy",
        "nose": (0.53, 2.6), "tail": (0.42, 3.2), "corner": 0.80, "cowl": 1.48, "bonnet": 0.045, "crown": 0.045, "bulge": 0.028, "trim": 0.16,
        "section": ((-0.2, 0.88), (0, 0.925), (0.12, 0.965), (0.42, 0.995), (0.66, 1.0), (0.78, 0.988), (0.92, 0.962), (1, 0.930)),
        "taper": ((0, 0.955), (0.18, 0.99), (0.45, 1.0), (0.75, 0.992), (1, 0.945)),
        "face": ((-0.2, 0.09), (0, 0.05), (0.18, 0.01), (0.42, 0.0), (0.6, 0.03), (0.85, 0.12), (1, 0.24)),
        "rump": ((-0.2, 0.12), (0, 0.07), (0.15, 0.015), (0.42, 0.0), (0.50, 0.045), (0.8, 0.085), (1, 0.14)),
        "belt": ((0, 0.70), (0.35, 0.775), (0.8, 0.865), (1.5, 0.945), (3.0, 0.975), (4.68, 1.02)),
        "green": (((1.18, 0.0, 0.965), (2.02, 0.0, 1.425)), ((1.24, 0.46, 0.962), (2.06, 0.36, 1.418)), ((1.48,), (2.16, 0.585, 1.392)), ((1.62,), (2.24, 0.605, 1.390)),
                  ((2.50,), (2.56, 0.622, 1.402)), ((2.60,), (2.66, 0.623, 1.404)), ((3.38,), (3.32, 0.618, 1.396)), ((3.47,), (3.42, 0.616, 1.394)),
                  ((4.12,), (3.94, 0.603, 1.376)), (("tail", 2.42), (4.17, 0.56, 1.362)), (("tail", 2.55), (4.21, 0.50, 1.362)), (("tail", 3.0), (4.24, 0.0, 1.385))),
        "parts": ("glass", "glass", "paint", "glass", "black", "glass", "black", "glass", "paint", "paint", "glass"),
        "lamps": (("head", (0.50, 1.02), lambda u: 0.590 + 0.075 * step(0.5, 1.05, u), lambda u: 0.70 + 0.060 * step(0.45, 1.0, u)), ("fog", (0.50, 0.72), 0.30, 0.38),
                  ("tail", (1.93, 2.62), lambda u: 0.70 + 0.03 * step(2.0, 2.6, u), lambda u: 0.90 + 0.02 * step(2.0, 2.6, u))),
        "middle": (("grille", True, 0.40, 0.58, 0.68), ("mesh", True, 0.56, 0.255, 0.42), ("strip", False, 0.62, 0.40, 0.408)),
        "plates": (0.435, 0.66),
        "gaps": (((1.40, 9), (1.37, 0.55), (1.42, 0.27)), ((2.55, 9), (2.56, 0.55), (2.55, 0.27)), ((3.42, 9), (3.44, 0.86), (3.31, 0.70)), ((1.42, 0.265), (2.55, 0.265), (3.22, 0.265)),
                 ((3.74, 0.90), (3.90, 0.90), (3.90, 0.76), (3.74, 0.76), (3.74, 0.90))),
        "round_gaps": (((0.98, 0.555), (1.09, 0.555)), ((2.62, 0.96), (2.60, 0.50), (3.0, 0.50)), ((1.93, 0.62), (2.60, 0.50))),
        "house_gaps": (((4.5, 0.0), (4.5, 0.93)), ((6.5, 0.0), (6.5, 0.93)), ((9.5, 0.0), (9.5, 1.0))),
        "handles": ((2.36, 0.845), (3.25, 0.865)), "bands": ((1.50, 0.42, 2.50, 0.455), (2.60, 0.42, 3.22, 0.455)),
        "through": (((3.35, 3.72), (0.14, 0.78), (1.9, 2.1, 1.7)), ((5.12, 5.55), (0.14, 0.80), (1.8, 2.0, 1.6)), ((3.76, 3.90), (0.16, 0.66), (0.45, 0.45, 0.45)), ((5.64, 5.84), (0.10, 0.60), (0.45, 0.45, 0.45))),
        "mirror": (3.12, 0.06, 1.0), "rails": True,
    },
    "small": {
        "length": 3.68, "wide": 1.66, "sill": 0.20, "radius": 0.295, "arch": 0.335, "tyre": 0.180, "inset": 0.035, "wheels": (0.765, 3.05), "rim": "steel",
        "nose": (0.425, 2.3), "tail": (0.29, 2.7), "corner": 0.84, "cowl": 1.08, "bonnet": 0.060, "crown": 0.050, "bulge": 0.030, "trim": 0.16,
        "section": ((-0.2, 0.86), (0, 0.915), (0.14, 0.965), (0.40, 0.998), (0.60, 1.0), (0.80, 0.980), (0.92, 0.950), (1, 0.915)),
        "taper": ((0, 0.95), (0.2, 0.99), (0.5, 1.0), (0.78, 0.99), (1, 0.93)),
        "face": ((-0.2, 0.08), (0, 0.04), (0.2, 0.0), (0.42, 0.01), (0.65, 0.05), (0.85, 0.13), (1, 0.24)),
        "rump": ((-0.2, 0.10), (0, 0.05), (0.2, 0.0), (0.42, 0.01), (0.52, 0.04), (0.8, 0.07), (1, 0.11)),
        "belt": ((0, 0.74), (0.3, 0.82), (0.65, 0.905), (1.1, 0.965), (2.3, 0.995), (3.68, 1.055)),
        "green": (((0.80, 0.0, 1.000), (1.52, 0.0, 1.455)), ((0.86, 0.42, 0.995), (1.56, 0.34, 1.448)), ((1.08,), (1.66, 0.535, 1.422)), ((1.22,), (1.76, 0.555, 1.420)),
                  ((2.26,), (2.28, 0.572, 1.432)), ((2.37,), (2.38, 0.572, 1.432)), ((2.94,), (2.80, 0.560, 1.420)), ((2.99,), (2.85, 0.558, 1.418)),
                  ((3.05,), (2.92, 0.555, 1.415)), (("tail", 2.40), (3.20, 0.50, 1.385)), (("tail", 2.55), (3.24, 0.44, 1.385)), (("tail", 3.0), (3.28, 0.0, 1.405))),
        "parts": ("glass", "glass", "paint", "glass", "black", "glass", "black", "paint", "paint", "paint", "glass"),
        "lamps": (("head", (0.46, 0.985), lambda u: 0.60 + 0.045 * step(0.5, 1.0, u), lambda u: 0.755 + 0.060 * step(0.45, 1.0, u)), ("fog", (0.55, 0.76), 0.30, 0.375),
                  ("tail_high", (1.99, 2.52), lambda u: 0.68 + 0.02 * step(2.0, 2.5, u), lambda u: 0.945 + 0.01 * step(2.0, 2.5, u))),
        "middle": (("grille", True, 0.30, 0.655, 0.70), ("mesh", True, 0.62, 0.265, 0.44), ("strip", False, 0.66, 0.44, 0.448)),
        "plates": (0.46, 0.60),
        "gaps": (((1.06, 9), (1.02, 0.6), (1.06, 0.27)), ((2.32, 9), (2.33, 0.6), (2.31, 0.27)), ((1.06, 0.265), (2.31, 0.265)), ((2.62, 0.90), (2.76, 0.90), (2.76, 0.77), (2.62, 0.77), (2.62, 0.90))),
        "round_gaps": (((2.58, 1.02), (2.56, 0.54), (3.0, 0.54)), ((2.0, 0.60), (2.56, 0.54))),
        "house_gaps": (((4.5, 0.0), (4.5, 0.93)), ((9.5, 0.0), (9.5, 1.0))),
        "handles": ((2.13, 0.870),), "bands": ((1.12, 0.43, 2.26, 0.475),),
        "through": (((3.35, 3.72), (0.14, 0.80), (1.9, 2.1, 1.7)), ((5.12, 5.75), (0.14, 0.75), (1.5, 1.7, 1.4)), ((3.76, 3.90), (0.16, 0.68), (0.45, 0.45, 0.45))),
        "mirror": (3.10, 0.06, 0.92), "plain": True,
    },
    "van": {
        "length": 5.42, "wide": 1.98, "sill": 0.24, "radius": 0.345, "arch": 0.395, "tyre": 0.215, "inset": 0.040, "wheels": (0.96, 4.42), "rim": "steel",
        "nose": (0.56, 2.9), "tail": (0.22, 4.5), "corner": 0.84, "cowl": 1.30, "bonnet": 0.040, "crown": 0.040, "bulge": 0.026, "trim": 0.17,
        "section": ((-0.2, 0.92), (0, 0.950), (0.14, 0.980), (0.40, 1.0), (0.62, 1.0), (0.74, 0.990), (0.92, 0.985), (1, 0.978)),
        "taper": ((0, 0.93), (0.16, 0.975), (0.30, 1.0), (0.8, 1.0), (1, 0.985)),
        "face": ((-0.2, 0.08), (0, 0.04), (0.16, 0.0), (0.40, 0.0), (0.6, 0.05), (0.82, 0.14), (1, 0.27)),
        "rump": ((-0.2, 0.05), (0, 0.02), (0.12, 0.0), (0.28, 0.0), (0.33, 0.05), (0.8, 0.055), (1, 0.06)),
        "belt": ((0, 0.93), (0.35, 1.00), (0.8, 1.10), (1.3, 1.175), (2.4, 1.20), (5.42, 1.20)),
        "green": (((0.88, 0.0, 1.205), (1.62, 0.0, 1.985)), ((0.95, 0.50, 1.200), (1.66, 0.44, 1.978)), ((1.30,), (1.80, 0.760, 1.950)), ((1.44,), (1.92, 0.785, 1.955)),
                  ((2.36,), (2.36, 0.812, 1.985)), ((2.46,), (2.46, 0.815, 1.990)), ((3.70,), (3.70, 0.822, 2.000)), ((4.40,), (4.40, 0.822, 1.996)),
                  ((5.05,), (5.03, 0.815, 1.985)), (("tail", 2.42), (5.22, 0.785, 1.975)), (("tail", 2.52), (5.26, 0.74, 1.975)), (("tail", 3.0), (5.30, 0.0, 2.000))),
        "parts": ("glass", "glass", "paint", "glass", "paint", "paint", "paint", "paint", "paint", "paint", "paint"),
        "lamps": (("head", (0.56, 1.04), lambda u: 0.72 + 0.06 * step(0.5, 1.0, u), lambda u: 0.90 + 0.09 * step(0.5, 1.0, u)), ("fog", (0.55, 0.74), 0.36, 0.44),
                  ("tail_high", (2.02, 2.36), 0.72, 1.12)),
        "middle": (("grille", True, 0.46, 0.76, 0.87), ("mesh", True, 0.60, 0.33, 0.50), ("strip", False, 0.72, 0.30, 0.50)),
        "plates": (0.56, 0.60),
        "gaps": (((1.26, 9), (1.38, 0.72), (1.40, 0.32)), ((2.41, 9), (2.42, 0.72), (2.40, 0.32)), ((3.70, 9), (3.70, 0.32)), ((1.40, 0.315), (2.40, 0.315), (3.70, 0.315)),
                 ((2.10, 0.70), (2.24, 0.70), (2.24, 0.56), (2.10, 0.56), (2.10, 0.70))),
        "round_gaps": (((2.42, 1.198), (2.42, 0.52), (3.0, 0.52)), ((3.0, 1.198), (3.0, 0.52))),
        "house_gaps": (((4.5, 0.0), (4.5, 0.94)), ((6.0, 0.0), (6.0, 0.92), (4.5, 0.94)), ((9.4, 0.0), (9.4, 0.96), (11, 0.96)), ((11, 0), (11, 0.96))),
        "handles": ((2.22, 1.055), (2.62, 1.055)), "bands": ((1.46, 0.56, 2.36, 0.64), (2.46, 0.56, 3.66, 0.64), (3.72, 1.06, 5.0, 1.085)),
        "through": (((3.35, 3.72), (0.14, 0.72), (1.9, 2.1, 1.7)), ((3.74, 3.92), (0.12, 0.66), (0.45, 0.45, 0.45))),
        "mirror": (3.10, 0.10, 1.15), "plain": True, "tall": 1.7,
    },
}


ONLY = None  # for a look at a few shapes: their names

# Each paint has a plate of its own.
PAINTS = {
    "van": (("steel_white", 1.0), ("steel_grey", 1.1), ("steel_blue", 1.0), ("steel_graphite", 0.9)),
    "estate": (("steel_graphite", 1.0), ("steel_blue_pale", 0.8), ("steel_grey", 1.25), ("steel_red", 0.62)),
    "small": (("steel_red", 0.95), ("steel_white", 0.95), ("steel_blue", 1.3), ("steel_green", 0.9)),
}


def make(k):
    s = Things(k)
    kinds = {f"{name}_{'abcd'[i]}": lambda level, name=name, paint=paint, i=i: s.vehicle(level, name, paint, (i + 3 * len(name)) % 8)
             for name, paints in PAINTS.items() for i, paint in enumerate(paints)}
    for i, cloth in enumerate((("canvas_white", 0.95), ("cloth_blue", 1.15), ("steel_grey", 1.25))):
        kinds["tent_" + "abc"[i]] = lambda level, cloth=cloth, i=i: s.tent(level, cloth, i)
    for i, paint in enumerate((("steel_red", 0.9), ("steel_blue_pale", 1.0), ("steel_graphite", 1.0))):
        kinds["scooter_" + "abc"[i]] = lambda level, paint=paint: s.scooter(level, paint)
    kinds |= {"rack": s.rack, "warmers": s.warmers, "chest_a": lambda level: s.chest(level, "steel_red"), "chest_b": lambda level: s.chest(level, "steel_graphite"),
              "generator": s.generator, "cans": s.cans, "cone": s.cone, "cones": s.cones, "barrier": s.barrier, "ground": lambda level: s.ground()}
    # These are too small to be seen from afar.
    small = ("scooter", "warmers", "chest", "generator", "cans", "cone", "barrier")
    return {name: [one(0), one(1), None if name.startswith(small) else one(2)] for name, one in kinds.items() if ONLY is None or name in ONLY}
