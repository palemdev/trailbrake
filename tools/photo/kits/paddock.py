"""What teams and visitors bring to a race: van, estate car, small car, scooter, tent, tyres, tools and barriers.

A vehicle is made of four smooth sheets of metal: its skirt, all round from the foot to the belt line, the bonnet, the
greenhouse with the windows, and the roof. Numbers at the end of the file say how each one is formed. `a` is in m from
the nose backwards, `b` from the middle to the side, and z up. Gaps, lamps, glass and rims are painted on the first
sheet, and what is on tents, tyres and tool chests on the second. No shape or lamp is that of a real make.
"""
import numpy as np

from lib.files import GRAVEL, SIDE
from lib.shapes import coded, moved, shape, together, unit
from lib.solids import Solids

LEVELS = (0, 1, 2)  # near, further away, afar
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
    "U": "1111111111110E", "V": "11111111110A04", "W": "11111115151B11", "Z": "1F01020408101F", "-": "0000001F000000", " ": "00000000000000",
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
        cover = np.clip(cover, 0, 1)[..., None]
        self.light = self.light * (1 - cover) + np.asarray(colour, float) * cover

    def dim(self, cover, much):
        self.light *= 1 - np.clip(cover, 0, 1)[..., None] * much

    def box(self, x0, y0, x1, y1, round_=0.0, soft=0.7):
        """How much each pixel is inside of it."""
        dx, dy = np.abs(self.x - (x0 + x1) / 2) - (x1 - x0) / 2 + round_, np.abs(self.y - (y0 + y1) / 2) - (y1 - y0) / 2 + round_
        far = np.hypot(np.maximum(dx, 0), np.maximum(dy, 0)) + np.minimum(np.maximum(dx, dy), 0) - round_
        return np.clip(0.5 - far / (2 * soft), 0, 1)

    def ring(self, x, y, r0, r1, soft=0.7):
        r = np.hypot(self.x - x, self.y - y)
        return np.clip(0.5 + (r1 - r) / (2 * soft), 0, 1) * np.clip(0.5 + (r - r0) / (2 * soft), 0, 1)

    def line(self, points, wide=1.3, soft=0.6):
        out = np.zeros((SIDE, SIDE))
        for (ax, ay), (bx, by) in zip(points[:-1], points[1:]):
            t = np.clip(((self.x - ax) * (bx - ax) + (self.y - ay) * (by - ay)) / max((bx - ax) ** 2 + (by - ay) ** 2, 1e-6), 0, 1)
            away = np.hypot(self.x - ax - t * (bx - ax), self.y - ay - t * (by - ay))
            out = np.maximum(out, np.clip(0.5 + (wide / 2 - away) / (2 * soft), 0, 1))
        return out

    def words(self, text, x0, y0, x1, y1, bold=1.0):
        """As large as fits into a box, in its middle."""
        cell = min((x1 - x0) / (6 * len(text) - 1), (y1 - y0) / 7)
        left, top = (x0 + x1 - cell * (6 * len(text) - 1)) / 2, (y0 + y1 - cell * 7) / 2
        out = np.zeros((SIDE, SIDE))
        for i, letter in enumerate(text):
            rows = bytes.fromhex(GLYPHS[letter])
            for r, row in enumerate(rows):
                for c in range(5):
                    if row >> (4 - c) & 1:
                        x, y = left + (6 * i + c) * cell, top + r * cell
                        g = cell * 0.12 * bold
                        out = np.maximum(out, self.box(x - g, y - g, x + cell + g, y + cell + g, soft=0.5))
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


SCALE = 150  # pixels for a m of a vehicle's side
SIDES = {"van": Area(0, 0, 830, 345), "estate": Area(0, 345, 720, 575), "small": Area(0, 575, 580, 805)}
RIMS = {"steel": Area(836, 4, 1020, 188), "alloy": Area(836, 192, 1020, 376), "star": Area(836, 380, 1020, 564)}
GLASS = {"front": Area(0, 812, 300, 936), "door": Area(304, 812, 454, 900), "rear_door": Area(458, 812, 608, 900), "quarter": Area(612, 812, 712, 900), "back": Area(716, 812, 960, 916)}
LAMPS = {"head": Area(726, 580, 846, 640), "tail": Area(852, 580, 902, 660), "tail_high": Area(908, 580, 943, 690), "fog": Area(726, 646, 786, 676), "grille": Area(726, 700, 896, 740), "mesh": Area(726, 746, 896, 790)}
PLATES = [Area(4 + 112 * i, 944, 112 + 112 * i, 969) for i in range(8)]
PLATE_WORDS = ("KR-UT 274", "WM-LO 58", "HB-RA 913", "TE-NN 406", "LU-GO 77", "PA-DE 182", "SO-MM 630", "RU-FE 45")


def paint_vehicles(k):
    p, rng = Paper(), k.rng
    for name, car in CARS.items():
        x0, y0, x1, y1 = SIDES[name].at
        inside = p.box(x0, y0, x1, y1, soft=0.5)
        a, z = (p.x - x0 - 6) / SCALE, (y1 - 6 - p.y) / SCALE + 0.12
        px = lambda points: [(x0 + 6 + SCALE * a_, y1 - 6 - SCALE * (z_ - 0.12)) for a_, z_ in points]
        # Dust that the wheels throw up, and what the rain has left.
        dust = step(0.75, 0.15, z + 0.05 * p.noise(rng, 37)) + 0.5 * sum(np.exp(-(((a - w - 0.38) / 0.32) ** 2 + ((z - 0.42) / 0.25) ** 2)) for w in car["wheels"])
        p.light = p.light * (1 - 0.30 * (dust * inside)[..., None]) + np.array((0.150, 0.118, 0.080)) * (0.30 * dust * inside)[..., None]
        p.dim(inside * np.clip(p.noise(rng, 90) * 0.5 + 0.3 * p.noise(rng, 21) * step(0.3, 1.2, z), 0, 1), 0.08)
        # Under a crease the metal looks to the ground, and is darker.
        for at, much, wide in car["creases"]:
            p.dim(inside * np.exp(-(((z - at + wide) / wide) ** 2)) * step(0.25, 0.6, a) * step(car["length"] - 0.2, car["length"] - 0.6, a), much)
        for points in car["gaps"]:
            p.lay(p.line(px(points), 1.5) * inside * 0.93, (0.010, 0.010, 0.010))
            # Its lower edge catches light.
            p.lay(p.line([(x + 1.5, y + 0.8) for x, y in px(points)], 0.8) * inside * 0.16, (0.5, 0.5, 0.5))
        for a_, z_, w, h in car["handles"]:
            (hx, hy), = px([(a_, z_)])
            p.lay(p.box(hx - w * SCALE / 2 - 1, hy - h * SCALE / 2 - 1, hx + w * SCALE / 2 + 1, hy + h * SCALE / 2 + 2, 3) * inside * 0.7, (0.03, 0.03, 0.03))
        for a0, z0, a1, z1 in car["bands"]:
            (bx, by), (cx, cy) = px([(a0, z1), (a1, z0)])
            p.lay(p.box(bx, by, cx, cy, 2) * inside, (0.018, 0.018, 0.019))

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

    # Glass, with what is behind it and the sky that it mirrors: brightest at its top, since that leans back most.
    def pane(area, top, bottom, frame, inside):
        x0, y0, x1, y1 = area.at
        near, u, v = p.box(x0, y0, x1, y1, soft=0.5), (p.x - x0) / (x1 - x0), (p.y - y0) / (y1 - y0)
        p.lay(near, (0.012, 0.012, 0.013))
        glass = p.box(x0 + frame, y0 + frame, x1 - frame, y1 - frame, 9, 1.0)
        p.lay(glass, (0.022, 0.024, 0.026))
        inside(u, v, glass, lambda a_, b_: x0 + a_ * (x1 - x0), lambda b_: y0 + b_ * (y1 - y0))
        sky = np.array(top) * step(0.95, 0.0, v)[..., None] + np.array(bottom) * step(0.0, 1.0, v)[..., None]
        streak = 1 + 0.25 * np.sin(7 * u + 2.5 * v) * step(1, 0.2, v) + 0.10 * p.noise(rng, 26)
        p.light += (glass * streak)[..., None] * sky

    def seats(where, wide, through):
        def draw(u, v, glass, x, y):
            # One looks out on the other side, between the seats.
            p.lay(glass * p.box(x(0.06, 0), y(0.10), x(0.94, 0), y(0.86), 12, 5) * through, (0.085, 0.092, 0.078))
            for at in where:
                w = wide
                p.lay(glass * p.box(x(at - w, 0), y(0.22), x(at + w, 0), y(0.52), 8, 1.4), (0.012, 0.012, 0.013))
                p.lay(glass * p.box(x(at - 0.35 * w, 0), y(0.45), x(at + 0.35 * w, 0), y(0.7), 2, 1.4), (0.012, 0.012, 0.013))
                p.lay(glass * p.box(x(at - 1.5 * w, 0), y(0.62), x(at + 1.5 * w, 0), y(1.1), 12, 1.4), (0.014, 0.014, 0.015))
        return draw

    def cabin(u, v, glass, x, y):
        for at in (0.27, 0.73):
            p.lay(glass * p.box(x(at - 0.055, 0), y(0.28), x(at + 0.055, 0), y(0.5), 7, 2) * 0.8, (0.008, 0.008, 0.009))
            p.lay(glass * p.box(x(at - 0.11, 0), y(0.45), x(at + 0.11, 0), y(1.0), 14, 2) * 0.8, (0.009, 0.009, 0.010))
        p.lay(glass * step(0.70, 0.86, v + 0.10 * (2 * u - 1) ** 2), (0.040, 0.040, 0.041))
        p.lay(p.ring(x(0.73, 0), y(0.86), 13, 16.5, 1.0) * glass, (0.010, 0.010, 0.011))
        p.lay(glass * p.box(x(0.46, 0), y(0.05), x(0.54, 0), y(0.17), 4, 1.2), (0.010, 0.010, 0.011))

    pane(GLASS["front"], (0.105, 0.128, 0.155), (0.018, 0.020, 0.020), 6, cabin)
    pane(GLASS["door"], (0.040, 0.047, 0.056), (0.014, 0.015, 0.014), 4, seats((0.66,), 0.10, 0.85))
    pane(GLASS["rear_door"], (0.040, 0.047, 0.056), (0.014, 0.015, 0.014), 4, seats((0.70,), 0.11, 0.70))
    pane(GLASS["quarter"], (0.034, 0.040, 0.048), (0.012, 0.013, 0.012), 4, lambda *_: None)
    pane(GLASS["back"], (0.060, 0.072, 0.086), (0.016, 0.017, 0.017), 6, seats((0.24, 0.76), 0.06, 0.35))
    for i in range(9):
        y = 826 + 9.2 * i
        p.lay(p.line([(724, y), (952, y)], 0.7) * 0.35, (0.05, 0.035, 0.025))

    # Lamps: a dark bowl behind clear plastic, with two round lenses and a strip of light, dull by day.
    x0, y0, x1, y1 = LAMPS["head"].at
    near = p.box(x0, y0, x1, y1, soft=0.5)
    p.lay(near, (0.05, 0.052, 0.055))
    p.lay(near * step(y0 + 34, y0, p.y), (0.150, 0.170, 0.190))
    for x, r in ((x0 + 34, 17), (x0 + 76, 14)):
        p.lay(p.ring(x, y0 + 33, 0, r + 3.5), (0.21, 0.215, 0.22))
        p.lay(p.ring(x, y0 + 33, 0, r), (0.035, 0.040, 0.046))
        p.lay(p.ring(x - 4, y0 + 27, 0, r * 0.45, 3) * 0.7, (0.30, 0.33, 0.36))
    p.lay(p.box(x0 + 96, y0 + 10, x0 + 114, y0 + 52, 5), (0.30, 0.155, 0.045))
    p.lay(p.box(x0 + 8, y1 - 9, x1 - 26, y1 - 5, 2), (0.38, 0.39, 0.40))
    for name in ("tail", "tail_high"):
        x0, y0, x1, y1 = LAMPS[name].at
        near, h = p.box(x0, y0, x1, y1, soft=0.5), y1 - y0
        p.lay(near, (0.200, 0.016, 0.012))
        p.lay(near * p.box(x0 + 4, y0 + 0.06 * h, x1 - 4, y0 + 0.36 * h, 6, 1.5), (0.300, 0.030, 0.020))
        p.lay(near * p.box(x0 + 5, y0 + 0.44 * h, x1 - 5, y0 + 0.62 * h, 4, 1.2), (0.330, 0.125, 0.030))
        p.lay(near * p.box(x0 + 5, y0 + 0.66 * h, x1 - 5, y0 + 0.82 * h, 4, 1.2), (0.330, 0.320, 0.310))
        p.light += (near * step(0.5, 0.0, np.abs((p.x - x0) / (x1 - x0) - 0.3)) * step(y0 + 0.6 * h, y0, p.y) * 0.05)[..., None]
    x0, y0, x1, y1 = LAMPS["fog"].at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.016, 0.016, 0.017))
    p.lay(p.ring((x0 + x1) / 2, (y0 + y1) / 2, 0, 11), (0.18, 0.185, 0.19))
    x0, y0, x1, y1 = LAMPS["grille"].at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.013, 0.013, 0.014))
    for y in np.arange(y0 + 7, y1, 9):
        p.lay(p.box(x0 + 2, y - 1.3, x1 - 2, y + 1.3, 1), (0.055, 0.056, 0.058))
    x0, y0, x1, y1 = LAMPS["mesh"].at
    p.lay(p.box(x0, y0, x1, y1, soft=0.5), (0.012, 0.012, 0.013))
    p.lay(p.box(x0, y0, x1, y1, soft=0.5) * (np.maximum(np.abs((p.x + p.y) % 8 - 4), np.abs((p.x - p.y) % 8 - 4)) > 3.1), (0.036, 0.036, 0.038))
    for area, words in zip(PLATES, PLATE_WORDS):
        x0, y0, x1, y1 = area.at
        p.lay(p.box(x0, y0, x1, y1, 0, 0.5), (0.02, 0.02, 0.02))
        p.lay(p.box(x0 + 1.5, y0 + 1.5, x1 - 1.5, y1 - 1.5, 3), (0.46, 0.455, 0.43))
        p.lay(p.words(words, x0 + 6, y0 + 5, x1 - 6, y1 - 5), (0.018, 0.018, 0.019))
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
