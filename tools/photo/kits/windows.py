"""Windows, shutters, doors and gates of the Möwenkai's houses, in columns: one shape has all windows above each other.

Nobody can look through a wall, so what is behind the glass is painted: curtains, blinds, plants, dark rooms. The frames, sills and
shutters before it are real. From afar a window is that same picture as a card, so it stays as bright as it was.

Names are SIZE_LOOK_ROWS, such as `town_plaster_3`. SIZES, LOOKS and DOORS below have the parts, and places/moewenkai/windows.py
chooses by the size of the old ones. `church` has a round head, and `entrance` is the hotel's. `band` and `bay` are parts of long strips of glass, set beside each other. A column's foot is the middle of its lowest window's lower edge, on the wall's face at y = 0.

In the sheets, alpha 1 is what is solid and GLASS a pane, which mirrors the sky.
"""
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, shape, together, unit
from lib.solids import Solids

GLASS_SHEETS = (0, 1, 2, 3)  # those with panes
GLASS = 0.75
FINE = 2  # pixels painted for each one of a sheet, along both sides

# ---- How a window is divided. All in shares of its width and height: upright bars (x, from, to), level ones (z, from, to), half as
# thick as said in m, and how far they stand out.

THIN, WING = 0.013, 0.034


def divided(kind):
    """Bars as x0, z0, x1, z1, half of the thickness, and how far out: the middle first, since it covers the others."""
    if kind == "three":  # two wings of three panes each
        return [("v", 0.5, 0, 1, 0.04, 0.034)] + [("h", z, 0, 1, THIN, 0.020) for z in (0.36, 0.68)]
    if kind == "two":
        return [("v", 0.5, 0, 1, 0.04, 0.034), ("h", 0.62, 0, 1, THIN, 0.020)]
    if kind == "cross":  # a light of two parts above two wings
        return [("h", 0.70, 0, 1, 0.036, 0.036), ("v", 0.5, 0, 1, 0.036, 0.032)]
    if kind == "sash":  # the upper half stands before the lower one
        return [("h", 0.52, 0, 1, 0.026, 0.034), ("v", 0.5, 0, 1, THIN, 0.020), ("h", 0.76, 0, 1, THIN, 0.018), ("h", 0.27, 0, 1, THIN, 0.014)]
    if kind == "door":  # of glass, with wood at its foot
        return [("v", 0.5, 0, 0.80, 0.045, 0.034), ("h", 0.80, 0, 1, 0.034, 0.036), ("h", 0.24, 0, 1, 0.03, 0.026), ("h", 0.52, 0, 1, THIN, 0.018)]
    if kind == "small":  # iron bars of a warehouse
        return [("v", x, 0, 1, 0.012, 0.016) for x in (0.25, 0.5, 0.75)] + [("h", z, 0, 1, 0.012, 0.014) for z in (0.2, 0.4, 0.6, 0.8)]
    if kind == "large":  # of our days
        return [("v", 0.36, 0, 1, 0.03, 0.030)]
    return []


class Picture:
    """One window as one sees it from outside, w by h m, in light from 0 to 1."""

    def __init__(self, rng, w, h, wide, high):
        self.rng, self.w, self.h = rng, w, h
        self.rows, self.columns = high * FINE, wide * FINE
        self.z, self.x = np.mgrid[0:self.rows, 0:self.columns] + 0.5
        self.x, self.z = self.x / self.columns * w, (1 - self.z / self.rows) * h
        self.light, self.alpha = np.zeros((self.rows, self.columns, 3)), np.full((self.rows, self.columns), GLASS)

    def noise(self, size):
        """From 0 to 1, in bumps of this size in m."""
        n, m = int(self.h / size) + 3, int(self.w / size) + 3
        raw, fz, fx = self.rng.uniform(0, 1, (n, m)), self.z / size, self.x / size
        i, j = fz.astype(int), fx.astype(int)
        u, v = fz - i, fx - j
        u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
        return (raw[i, j] * (1 - v) + raw[i, j + 1] * v) * (1 - u) + (raw[i + 1, j] * (1 - v) + raw[i + 1, j + 1] * v) * u

    def lay(self, mask, colour, much=1.0):
        cover = np.asarray(mask, float)[..., None] * much
        self.light = self.light * (1 - cover) + np.asarray(colour, float) * cover

    def box(self, x0, z0, x1, z1):
        return (self.x >= x0) & (self.x < x1) & (self.z >= z0) & (self.z < z1)

    # ---- Behind the glass

    def room(self, bright=1.0):
        r = self.rng
        self.light = (np.array([0.0135, 0.0125, 0.011]) * bright * (0.7 + 0.9 * self.noise(0.35)[..., None])) * (1.25 - 0.55 * self.z / self.h)[..., None]
        # The far wall gets some light, and before it stands something: a cupboard, the back of a chair, a picture.
        self.lay(self.box(*sorted(r.uniform(-0.2, 1.2, 2) * self.w)[:1], 0.30 * self.h, self.w * r.uniform(0.7, 1.3), self.h), np.array([0.030, 0.027, 0.022]) * bright, 0.6)
        for _ in range(3):
            x, wide = r.uniform(0, self.w), r.uniform(0.15, 0.5)
            self.lay(self.box(x, 0, x + wide, r.uniform(0.2, 0.7) * self.h), np.array([0.034, 0.026, 0.018]) * r.uniform(0.3, 1.2) * bright, 0.8)
        self.light = soft(self.light, int(0.03 / self.w * self.columns))

    def cloth(self, x0, x1, z0, z1, colour, folds, gather=0.0):
        """A curtain. With `gather` above 0 its foot is drawn to the left, and below 0 to the right."""
        u, v = np.clip((self.x - x0) / (x1 - x0), 0, 1), np.clip((z1 - self.z) / (z1 - z0), 0, 1)
        phase = self.rng.uniform(0, 6)
        waves = np.sin(6.283 * folds * u + 1.2 * np.sin(5 * u + phase) + 0.5 * v) + 0.45 * np.sin(6.283 * folds * 2.3 * u + phase)
        inside = self.box(x0, z0, x1, z1)
        if gather:
            edge = 1 - abs(gather) * np.sin(np.clip(v / 0.7, 0, 1) * 1.5708) ** 2
            inside &= (u < edge) if gather > 0 else (u > 1 - edge)
        shade = (0.62 + 0.22 * waves) * (1.0 - 0.25 * v)
        self.lay(inside, np.asarray(colour)[None, None] * np.clip(shade, 0.12, 1.1)[..., None])

    def slats(self, z0, colour, open_=0.4, z1=None):
        z1 = z1 or self.h
        at = np.mod(z1 - self.z, 0.045) / 0.045
        self.lay(self.box(0, z0, self.w, z1), np.asarray(colour)[None, None] * (0.35 + 0.75 * np.clip(at / 0.6, 0, 1) * (at < 1 - 0.35 * open_))[..., None])
        self.lay(self.box(0, z0 - 0.02, self.w, z0 + 0.012), np.asarray(colour) * 0.8)

    def roller(self, z0, colour):
        self.lay(self.box(0, z0, self.w, self.h), np.asarray(colour)[None, None] * (0.75 + 0.3 * self.noise(0.5))[..., None])
        self.lay(self.box(0, z0 - 0.022, self.w, z0 + 0.008), np.asarray(colour) * 0.45)

    def plant(self, x, size=1.0):
        r = self.rng
        pot = r.uniform(0, 1) < 0.6
        self.lay(self.box(x - 0.07 * size, 0.05, x + 0.07 * size, 0.05 + 0.15 * size), (0.16, 0.070, 0.040) if pot else (0.20, 0.20, 0.19))
        for _ in range(int(60 * size)):
            a, far = r.uniform(-1.25, 1.25), r.uniform(0.05, 0.30) * size
            cx, cz, wide = x + far * np.sin(a), 0.19 * size + far * np.cos(a), r.uniform(0.010, 0.022)
            along = (self.x - cx) * np.sin(a) + (self.z - cz) * np.cos(a)
            beside = (self.x - cx) * np.cos(a) - (self.z - cz) * np.sin(a)
            self.lay((along / (2.4 * wide)) ** 2 + (beside / wide) ** 2 < 1, np.array([0.045, 0.072, 0.022]) * r.uniform(0.35, 1.3))

    def things(self):
        """Bottles, books and a jug on the sill inside."""
        r, x = self.rng, self.rng.uniform(0.1, 0.3) * self.w
        while x < 0.85 * self.w:
            wide, high = r.uniform(0.03, 0.09), r.uniform(0.09, 0.26)
            tone = np.array([(0.12, 0.05, 0.035), (0.05, 0.075, 0.10), (0.16, 0.14, 0.10), (0.04, 0.065, 0.045)][r.integers(4)])
            self.lay(self.box(x, 0.05, x + wide, 0.05 + high), tone * r.uniform(0.5, 1.2))
            x += wide + r.uniform(0.005, 0.12)

    def inside(self, number):
        r, w, h = self.rng, self.w, self.h
        white, cream, warm = (0.40, 0.39, 0.355), (0.36, 0.32, 0.24), [(0.20, 0.13, 0.075), (0.17, 0.060, 0.045), (0.09, 0.115, 0.13), (0.22, 0.18, 0.10)][r.integers(4)]
        self.room(r.uniform(0.7, 1.4))
        kind = number % 12
        if kind == 0:
            self.cloth(0, 0.36 * w, 0, h, white, 3, 0.35), self.cloth(0.64 * w, w, 0, h, white, 3, -0.35)
        elif kind == 1:  # a short one across the lower half, and a strip above
            self.cloth(0, w, 0, 0.50 * h, white, 9), self.cloth(0, w, 0.86 * h, h, white, 8)
        elif kind == 2:
            self.plant(0.32 * w), self.plant(0.70 * w, 0.8)
        elif kind == 3:
            self.slats(r.uniform(0.42, 0.55) * h, cream)
        elif kind == 4:
            self.cloth(0, 0.27 * w, 0, h, warm, 3), self.cloth(0.75 * w, w, 0, h, warm, 3), self.things()
        elif kind == 5:
            self.cloth(0, w, 0, h, white, 11)
        elif kind == 6:
            self.things()
        elif kind == 7:
            self.roller(0.62 * h, cream), self.plant(0.66 * w, 1.0)
        elif kind == 8:  # drawn on one side only
            self.cloth(0, 0.60 * w, 0, h, cream, 6)
        elif kind == 9:
            self.cloth(0, w, 0.80 * h, h, white, 7), self.plant(0.5 * w, 1.1)
        elif kind == 10:
            self.cloth(0, 0.52 * w, 0, h, warm, 5), self.cloth(0.5 * w, w, 0, h, warm, 5)
        # Kind 11 is a dark room, and nothing else.
        # Everything there lies in the shade of the wall: most below the lintel.
        self.light *= (0.55 + 0.45 * np.clip((h - self.z) / (0.30 * h), 0, 1))[..., None]

    def dust(self):
        """On the panes: more in their corners, and streaks of rain."""
        streaks = self.noise(0.05) * 0.5 + self.noise(0.4) * 0.5
        self.light += 0.010 * np.clip(streaks - 0.35, 0, 1)[..., None]

    # ---- The frame

    def bar(self, x0, z0, x1, z1, colour, solid=1.0):
        """Wood that stands out: its lower and right edges are in the shade, and what is right below it as well."""
        self.light *= np.where(self.box(x0 - 0.004, z0 - 0.035, x1 + 0.014, z0) | self.box(x1, z0, x1 + 0.014, z1), 0.55, 1.0)[..., None]
        worn = 0.82 + 0.20 * self.noise(0.22) + 0.07 * self.noise(0.02)
        self.lay(self.box(x0, z0, x1, z1), np.asarray(colour)[None, None] * worn[..., None])
        self.light *= np.where(self.box(x0, z0, x1, z0 + 0.006) | self.box(x1 - 0.006, z0, x1, z1), 0.62, 1.0)[..., None]
        self.alpha[self.box(x0, z0, x1, z1)] = solid

    def frame(self, bars, colour, edge):
        w, h = self.w, self.h
        for way, at, a, b, half, _ in bars[::-1]:
            self.bar(*((at * w - half, a * h, at * w + half, b * h) if way == "v" else (a * w, at * h - half, b * w, at * h + half)), colour)
        for x0, z0, x1, z1 in ((0, 0, w, edge * 1.25), (0, h - edge, w, h), (0, 0, edge, h), (w - edge, 0, w, h)):
            self.bar(x0, z0, x1, z1, colour)
        # What stands before the window throws its shade from above and from the left.
        self.light *= (1 - 0.40 * np.exp(-(h - self.z) / 0.05) - 0.18 * np.exp(-self.x / 0.03))[..., None]

    def small(self):
        part = lambda a: a.reshape(self.rows // FINE, FINE, self.columns // FINE, FINE, -1).mean((1, 3))
        return part(self.light), part(self.alpha)


def soft(light, reach):
    """Blurred by a box of 2 `reach` + 1 pixels, twice, along both ways."""
    for _ in range(2):
        for axis in (0, 1):
            wide = np.pad(light, [(reach + 1, reach) if i == axis else (0, 0) for i in range(3)], mode="edge").cumsum(axis)
            light = (np.take(wide, range(2 * reach + 1, wide.shape[axis]), axis) - np.take(wide, range(0, wide.shape[axis] - 2 * reach - 1), axis)) / (2 * reach + 1)
    return light


class Sheet:
    """Cells of one size beside each other. A cell is known by its number, from the left and from above."""

    def __init__(self, across, down):
        self.across, self.down, self.wide, self.high = across, down, SIDE // across, SIDE // down
        self.light, self.alpha, self.bars, self.number = np.full((SIDE, SIDE, 3), 0.05), np.ones((SIDE, SIDE)), {}, None

    def put(self, i, picture, bars=()):
        y, x = i // self.across * self.high, i % self.across * self.wide
        self.light[y : y + self.high, x : x + self.wide], alpha = picture.small()
        self.alpha[y : y + self.high, x : x + self.wide] = alpha[..., 0]
        self.bars[i] = bars

    def uv(self, i, u, v):
        """Of a place in a cell, from its left lower corner on. A pixel at the edges stays out, or the neighbour would show."""
        e = 1.5
        return ((i % self.across * self.wide + e + np.asarray(u) * (self.wide - 2 * e)) / SIDE,
                (i // self.across * self.high + e + (1 - np.asarray(v)) * (self.high - 2 * e)) / SIDE)


WHITE, GREEN, BROWN, IRON = (0.50, 0.49, 0.46), (0.085, 0.135, 0.105), (0.115, 0.070, 0.042), (0.060, 0.064, 0.068)


def paint(k):
    """The four sheets: windows of the old town, high ones, large ones and those of warehouses, and what is of wood."""
    town = Sheet(6, 4)
    kinds = ("three", "two", "cross", "three", "sash", "three")
    for i in range(24):
        one = Picture(k.rng, 1.0, 1.45, town.wide, town.high)
        one.inside(i * 5 + i // 12), one.dust()
        # A column keeps to one row of the sheet, so a house has one colour of frames. The last row is of brown and green ones.
        bars = divided(kinds[i % 6] if i < 18 else ("two", "cross")[i % 2])
        one.frame(bars, np.array(WHITE if i < 18 else BROWN if i < 21 else GREEN) * k.rng.uniform(0.9, 1.05), 0.055)
        town.put(i, one, bars)
    high = Sheet(6, 3)
    for i in range(18):
        one = Picture(k.rng, 1.12, 2.15, high.wide, high.high)
        one.inside(i * 5 + i // 12)
        bars = divided("cross" if i < 12 else "door")
        if i >= 12:
            one.dust()
            one.bar(0, 0, 1.12, 0.24 * 2.15, np.array(WHITE) * 0.9)
            for x in (0.11, 0.66):
                one.bar(x, 0.12, x + 0.35, 0.44, np.array(WHITE))
        one.frame(bars, np.array(WHITE) * (k.rng.uniform(0.92, 1.05) if i < 6 or i >= 12 else 0.82), 0.055)
        high.put(i, one, bars)
    large = Sheet(4, 4)
    for i in range(16):
        if i < 8:  # warehouses: dark, dusty, and here and there a pane of another colour
            one = Picture(k.rng, 0.84, 1.05, large.wide, large.high)
            one.room(1.5 if i % 3 else 0.8)
            for _ in range(5):
                c, r = k.rng.integers(4), k.rng.integers(5)
                one.lay(one.box(c * 0.21, r * 0.21, c * 0.21 + 0.21, r * 0.21 + 0.21), np.array([0.075, 0.080, 0.074]) * k.rng.uniform(0.3, 1.5), 0.75)
            if i in (2, 6):
                one.slats(0.0, (0.10, 0.085, 0.06), 0.1, 0.5)
            one.dust(), one.dust()
            bars = divided("small")
            one.frame(bars, IRON if i < 4 else np.array(WHITE) * 0.62, 0.035)
        else:  # large panes of our days
            one = Picture(k.rng, 2.3, 2.35, large.wide, large.high)
            one.room(1.3)
            if i in (8, 13):
                one.cloth(0, 0.6, 0, 2.35, (0.33, 0.32, 0.29), 6), one.cloth(1.75, 2.3, 0, 2.35, (0.33, 0.32, 0.29), 6)
            if i in (9, 14):
                one.slats(1.1 if i == 9 else 0.3, (0.30, 0.30, 0.29))
            if i in (10, 13, 15):
                one.plant(1.6, 2.2)
            if i in (11, 15):
                one.cloth(0, 2.3, 0, 2.35, (0.36, 0.355, 0.33), 20)
            bars = divided("large")
            one.frame(bars, IRON, 0.05)
        large.put(i, one, bars)
    # Dice of their own, so that all other pictures stay as they are.
    for i, painter in ((CHURCH[2], church_window), (ENTRANCE[2], entrance)):
        large.put(i, *painter(np.random.default_rng(1400 + i), large))
    wood = Sheet(4, 2)
    for i in range(8):
        # White wood, for a paint of the corner: 0.5 here is the paint as it is, times 2 in WOOD.
        one = Picture(k.rng, 1.04, 2.08, wood.wide, wood.high)
        one.light[:], one.alpha[:] = 0.42, 1.0
        grain = one.rng.uniform(0.9, 1.08, one.columns)
        one.light *= (grain[None] * (0.86 + 0.26 * one.noise(0.5)))[..., None]
        PAINTERS[i](one)
        # Splashes at the foot.
        one.light *= (1 - 0.35 * np.exp(-one.z / 0.16) * (0.6 + 0.6 * one.noise(0.07)))[..., None]
        wood.put(i, one)
    for sheet in (town, high, large, wood):
        sheet.number = k.add_sheet(coded(sheet.light), sheet.alpha[..., None])
    return town, high, large, wood


CHURCH = (2.268, 5.4, 9)  # how wide and high, and its cell among the large ones
ENTRANCE = (4.8, 3.4, 10)
SPLIT = 0.52  # from here up, as a share of its height, the church's window has a circle over its two halves


def church_window(rng, sheet):
    """Two halves below a circle, divided by stone. The glass is leaded, and dark from outside, with a little of its colours."""
    w, h, _ = CHURCH
    p = Picture(rng, w, h, sheet.wide, sheet.high)
    p.light[:] = np.array([0.020, 0.022, 0.024])[None, None] * (0.6 + 0.9 * p.noise(0.5))[..., None]
    row, column = (p.z / 0.27).astype(int), (p.x / 0.21).astype(int)
    tones = np.array([(0.030, 0.045, 0.075), (0.070, 0.022, 0.016), (0.075, 0.056, 0.018), (0.024, 0.050, 0.034), (0.050, 0.052, 0.050), (0.050, 0.052, 0.050)])
    p.light = 0.45 * p.light + 0.55 * tones[rng.integers(0, len(tones), (24, 16))[row, column]] * rng.uniform(0.5, 1.2, (24, 16))[row, column][..., None]
    lead = (np.mod(p.z, 0.27) < 0.030) | (np.mod(p.x, 0.21) < 0.024)
    p.lay(lead, (0.030, 0.031, 0.033), 0.85)
    for z in np.arange(0.81, h, 0.81):  # iron across, which holds the leads
        p.lay(p.box(0, z, w, z + 0.045), (0.022, 0.022, 0.024))
    # The stone is what is left between the two halves, each with a round head, and the circle.
    half, edge = w / 2, 0.10
    wide, foot = half - 1.5 * edge, SPLIT * h
    open_ = np.zeros(p.x.shape, bool)
    for middle in (edge + wide / 2, w - edge - wide / 2):
        open_ |= (np.abs(p.x - middle) < wide / 2) & (p.z > edge) & (p.z < foot)
        open_ |= (np.hypot(p.x - middle, p.z - foot) < wide / 2) & (p.z >= foot)
    open_ |= np.hypot(p.x - half, p.z - (h - half)) < 0.62 * half
    p.lay(~open_, np.array([0.36, 0.34, 0.30])[None, None] * (0.75 + 0.35 * p.noise(0.3))[..., None])
    p.alpha[~open_] = 1.0
    p.light *= np.clip(0.72 + 0.28 * (h - p.z) / 1.2, 0, 1)[..., None]
    return p, [("v", 0.5, 0, SPLIT, edge / 2, 0.06)]


def entrance(rng, sheet):
    """Two wings of glass with handles of brass, a pane on each side, and lights above. Behind them is a lobby with lamps."""
    w, h, _ = ENTRANCE
    p = Picture(rng, w, h, sheet.wide, sheet.high)
    p.light = np.array([0.050, 0.038, 0.024]) * (0.55 + 0.5 * p.noise(0.8))[..., None] * (0.7 + 0.5 * p.z / h)[..., None]
    p.lay(p.box(0, 0, w, 0.45), np.array([0.075, 0.060, 0.044])[None, None] * (0.6 + 0.6 * p.noise(0.4))[..., None])  # the floor
    for x in (0.75, 3.75):  # columns, and a desk between them
        p.lay(p.box(x, 0.35, x + 0.34, h), np.array([0.105, 0.092, 0.070]))
    p.lay(p.box(1.7, 0.40, 3.0, 1.30), (0.045, 0.026, 0.014)), p.lay(p.box(1.65, 1.30, 3.05, 1.37), (0.11, 0.10, 0.085))
    for x, z in ((0.45, 2.15), (2.0, 2.2), (2.75, 2.2), (4.4, 2.15)):
        p.light += np.array([0.22, 0.15, 0.075]) * np.exp(-((p.x - x) ** 2 + (p.z - z) ** 2) / 0.10 ** 2)[..., None]
        p.light += np.array([0.035, 0.023, 0.011]) * np.exp(-((p.x - x) ** 2 + (p.z - z) ** 2) / 0.45 ** 2)[..., None]
    p.light = soft(p.light, 3)
    p.plant(0.62, 2.6), p.plant(4.15, 2.6), p.dust()
    bars = [("h", 2.55 / h, 0, 1, 0.05, 0.05), ("v", 0.25, 0, 1, 0.05, 0.045), ("v", 0.75, 0, 1, 0.05, 0.045), ("v", 0.5, 0, 2.55 / h, 0.06, 0.035)]
    p.bar(1.2, 0, 3.6, 0.30, WHITE)
    p.frame(bars, WHITE, 0.07)
    for x in (2.27, 2.49):
        p.lay(p.box(x, 0.85, x + 0.045, 1.55), (0.42, 0.29, 0.10))
    return p, bars


def panel(p, x0, z0, x1, z1):
    p.light *= np.where(p.box(x0 - 0.012, z0 - 0.012, x1 + 0.012, z1 + 0.012), 0.45, 1)[..., None]
    p.bar(x0, z0, x1, z1, (0.42, 0.42, 0.42))


def pane_in(p, x0, z0, x1, z1, bars=()):
    """A pane in a door."""
    inside = p.box(x0, z0, x1, z1)
    p.light *= np.where(p.box(x0 - 0.02, z0 - 0.02, x1 + 0.02, z1 + 0.02), 0.6, 1)[..., None]
    p.lay(inside, np.array([0.022, 0.020, 0.018])[None, None] * (0.6 + p.noise(0.2))[..., None])
    p.alpha[inside] = GLASS
    for x in bars:
        p.bar(x - 0.012, z0, x + 0.012, z1, (0.40, 0.40, 0.40))


def handle(p, x=0.94):
    p.lay(p.box(x - 0.016, 0.93, x + 0.016, 1.13), (0.17, 0.13, 0.07))
    p.lay(p.box(x - 0.09, 1.02, x + 0.016, 1.045), (0.26, 0.20, 0.10))


def door_of_panels(p):
    for x in (0.10, 0.56):
        for z0, z1 in ((0.16, 0.80), (0.94, 1.50), (1.60, 1.95)):
            panel(p, x, z0, x + 0.38, z1)
    handle(p)


def door_with_light(p):
    panel(p, 0.12, 0.16, 0.92, 0.80), pane_in(p, 0.15, 0.98, 0.89, 1.92, (0.40, 0.64)), handle(p)


def boards(p, wide, posts=True):
    line = np.mod(p.x, wide)
    p.light *= np.where((line < 0.011), 0.30, 1 - 0.12 * np.exp(-line / 0.02))[..., None]
    p.light *= (0.82 + 0.36 * p.rng.uniform(0, 1, 64)[(p.x / wide).astype(int)])[..., None]


def door_of_boards(p):
    boards(p, 0.13)
    for z in (0.30, 1.70):
        p.bar(0.02, z, 0.80, z + 0.07, (0.055, 0.055, 0.055))
    handle(p)


def door_half_glass(p):
    for x in (0.08, 0.55):
        panel(p, x, 0.14, x + 0.41, 0.74), pane_in(p, x + 0.03, 0.90, x + 0.38, 1.94)
    p.light *= np.where(np.abs(p.x - 0.52) < 0.006, 0.3, 1)[..., None]
    handle(p, 0.62)


def louvres(p):
    """Two wings of a shutter beside each other, each 0.52 by 2.08 in the picture, whatever its size will be."""
    at = np.mod(p.z, 0.052) / 0.052
    for x in (0.0, 0.52):
        for z0, z1 in ((0.11, 0.98), (1.10, 1.97)):
            inside = p.box(x + 0.075, z0, x + 0.445, z1)
            p.light *= np.where(inside, 0.22 + 0.95 * np.clip(1.25 * at, 0, 1) * (at < 0.86), 1)[..., None]
        p.light *= np.where(p.box(x + 0.058, 0.09, x + 0.462, 1.99) & ~p.box(x + 0.075, 0.11, x + 0.445, 1.97), 0.55, 1)[..., None]
        p.light *= np.where(np.abs(p.z - 1.04) < 0.05, np.where(np.abs(p.x - x - 0.26) < 0.18, 1.06, 1), 1)[..., None]


def solid_shutters(p):
    """The same of boards, with two cross-pieces and iron bands."""
    boards(p, 0.104)
    for x in (0.0, 0.52):
        for z in (0.26, 1.70):
            p.bar(x + 0.02, z, x + 0.50, z + 0.12, (0.37, 0.37, 0.37))


def gate(p):
    """Of a warehouse: boards, a slanting brace, and bands of iron."""
    boards(p, 0.094)
    for x in (0.03, 0.55):
        inside = p.box(x, 0.30, x + 0.46, 1.78)
        p.light *= np.where(inside & (np.abs((p.z - 0.30) - (p.x - x) * 3.2) < 0.13), 1.22, 1)[..., None]
    for z in (0.18, 1.0, 1.76):
        p.bar(0.02, z, 0.50, z + 0.10, (0.33, 0.33, 0.33)), p.bar(0.54, z, 1.02, z + 0.10, (0.33, 0.33, 0.33))
    p.light *= np.where(np.abs(p.x - 0.52) < 0.008, 0.15, 1)[..., None]
    p.lay(p.box(0.56, 0.86, 0.60, 0.98), (0.03, 0.03, 0.03))


def folding(p):
    """A gate of steel for a hall, of level sheets."""
    line = np.mod(p.z, 0.26)
    p.light *= (0.80 + 0.35 * np.clip(line / 0.26, 0, 1))[..., None] * np.where(line < 0.014, 0.35, 1)[..., None]
    pane_in(p, 0.12, 1.33, 0.92, 1.50, (0.32, 0.52, 0.72))


PAINTERS = (door_of_panels, door_with_light, door_of_boards, door_half_glass, louvres, solid_shutters, gate, folding)
PAINTED = 1 / 0.42  # a corner's paint times this looks like the paint

# ---- Shapes

NEAR, MIDDLE, FAR = 0, 1, 2
GLASS_OUT = 0.055  # m before the wall: some have a plinth of 4 cm, and the track's own stood 5 cm out
# By name: which sheet, how wide and high the glass with its frame is, from one row to the next, up to how many rows, and which cells
# a column may have.
SIZES = {
    "town": ("town", 1.00, 1.45, 3.0, 4),
    "side": ("town", 0.84, 1.25, 3.0, 4),
    "back": ("town", 0.92, 1.30, 3.0, 4),
    "city": ("high", 1.12, 2.15, 3.5, 4),
    "cityside": ("high", 1.00, 1.80, 3.5, 4),
    "slim": ("high", 0.66, 1.90, 3.5, 4),
    "store": ("large", 0.84, 1.05, 2.9, 4),
    "villa": ("high", 1.04, 2.20, 3.3, 3),
    "villaside": ("town", 1.00, 1.60, 3.3, 3),
    "loft": ("large", 2.30, 2.35, 3.3, 1),
    "band": ("large", 1.60, 0.70, 3.0, 1),
    "bay": ("large", 1.60, 1.50, 3.0, 1),
}
LOOKS = {
    "town": ("plaster", "stone", "timber", "green", "red", "blue", "brown"), "side": ("plaster", "timber"), "back": ("bare",),
    "city": ("cornice",), "cityside": ("stone",), "slim": ("stone",), "store": ("brick",), "villa": ("sea", "green", "red", "wood"), "villaside": ("wood",), "loft": ("iron",), "band": ("iron",), "bay": ("iron",),
}
SHUTTERS = {"green": "wood_green", "red": "wood_red", "blue": "wood_blue", "brown": "door_brown", "sea": "wood_blue"}


def rows_of(name, look):
    """How many windows above each other there is a shape for. Longer columns are made of several, since the game takes only so many kinds."""
    if name == "slim" or name == "town" and look in SHUTTERS:
        return 1, 2
    return (1, 2, 4) if name == "cityside" else range(1, SIZES[name][4] + 1)


# A door is a painter's number, its paint, how wide and high it is, and how high the light above it.
DOORS = {
    "door_green": (0, "door_green", 1.04, 2.07, 0.28), "door_red": (1, "door_red", 1.04, 2.07, 0.28), "door_blue": (1, "door_blue", 1.04, 2.07, 0.28),
    "door_oak": (2, "door_brown", 1.04, 2.07, 0.28), "door_brown": (0, "door_brown", 1.04, 2.07, 0.28), "door_old": (3, "door_green", 1.04, 2.07, 0.28),
    "portal_brown": (3, "door_brown", 1.60, 2.40, 0.55), "portal_green": (3, "door_green", 1.60, 2.40, 0.55),
    "gate_green": (6, "wood_green", 1.60, 2.00, 0), "gate_red": (6, "wood_red", 1.60, 2.00, 0), "gate_brown": (6, "door_brown", 1.60, 2.00, 0), "gate_blue": (6, "wood_blue", 1.60, 2.00, 0),
    "hall_blue": (7, "steel_blue_pale", 4.60, 4.20, 0), "hall_grey": (7, "steel_grey", 4.60, 4.20, 0),
}


class Windows(Solids):
    def __init__(self, k):
        super().__init__(k)
        self.sheets = dict(zip(("town", "high", "large", "wood"), paint(k)))

    # Everything lies on a wall at y = 0 and stands out of it to -y. `out` is how far, in m.

    def quad(self, corners, uv, sheet, colour=(1, 1, 1), sees=0.9):
        c = np.asarray(corners, float)
        n = unit(np.cross(c[1] - c[0], c[-1] - c[0]))
        return shape(c, uv, n, sees, colour, sheet, 1, [[0, 1, 2], [0, 2, 3]])

    def card(self, sheet, cell, x0, x1, z0, z1, out, colour=(1, 1, 1), part=(0, 0, 1, 1), sees=0.9):
        """A part of a cell, flat."""
        u, v = sheet.uv(cell, [part[0], part[2], part[2], part[0]], [part[1], part[1], part[3], part[3]])
        return self.quad([(x0, -out, z0), (x1, -out, z0), (x1, -out, z1), (x0, -out, z1)], np.column_stack([u, v]), sheet.number, colour, sees)

    def raised(self, sheet, cell, size, part, low, out, sides="tblr"):
        """A part of a window's picture, further out than the rest, with its edges. So wood looks the same from near and from afar."""
        w, h, x, z = size
        x0, z0, x1, z1 = part
        at = lambda u, v, y: (x + (u - 0.5) * w, -y, z + v * h)
        out_ = [self.card(sheet, cell, x + (x0 - 0.5) * w, x + (x1 - 0.5) * w, z + z0 * h, z + z1 * h, out, part=part)]
        for side, a, b, sees in (("l", (x0, z1), (x0, z0), 0.75), ("r", (x1, z0), (x1, z1), 0.75), ("b", (x0, z0), (x1, z0), 0.40), ("t", (x1, z1), (x0, z1), 0.95)):
            if side not in sides:
                continue
            corners = [at(*a, low), at(*b, low), at(*b, out), at(*a, out)]
            # The colour is that of the middle of the bar, all along it.
            mid = ((x0 + x1) / 2, (z0 + z1) / 2)
            u, v = sheet.uv(cell, *(np.array([(p[0], mid[1]) if side in "tb" else (mid[0], p[1]) for p in (a, b, b, a)]).T))
            out_.append(self.quad(corners, np.column_stack([u, v]), sheet.number, (1, 1, 1), sees))
        return out_

    def ring(self, inner, wide, out, sheet, colour, level, foot=True, back=0.0):
        """Round a window: `inner` is x0, z0, x1, z1. Left, right and above, and below as well with `foot`."""
        x0, z0, x1, z1 = inner
        a, b, c, d = x0 - wide, z0 - (wide if foot else 0), x1 + wide, z1 + wide
        parts = [((a, b), (x0, z0), (x0, z1), (a, d)), ((x1, z0), (c, b), (c, d), (x1, z1)), ((a, d), (x0, z1), (x1, z1), (c, d))]
        if foot:
            parts.append(((a, b), (c, b), (x1, z0), (x0, z0)))
        face = lambda corners, sees: self.face(corners, sheet, colour, sees=sees)
        made = [face([(x, -out, z) for x, z in part], 0.9) for part in parts]
        # The depth in which the window lies: what one sees of it between ring and frame.
        inside = [((x0, z0), (x0, z1), 0.6), ((x1, z1), (x1, z0), 0.6), ((x0, z1), (x1, z1), 0.42)]
        made += [face([(p[0], -out, p[1]), (p[0], -back, p[1]), (q[0], -back, q[1]), (q[0], -out, q[1])], sees) for p, q, sees in inside]
        if level == NEAR:
            for p, q, sees in (((a, d), (a, b), 0.7), ((c, b), (c, d), 0.7), ((c, d), (a, d), 0.95)):
                made.append(face([(p[0], 0, p[1]), (q[0], 0, q[1]), (q[0], -out, q[1]), (p[0], -out, p[1])], sees))
        return made

    def slab(self, x0, x1, z0, z1, out, sheet, colour, level):
        """A sill or a small cornice: its front, its top, and from near its ends and what is below."""
        c = lambda x, y, z: (x, -y, z)
        made = [self.face([c(x0, out, z0), c(x1, out, z0), c(x1, out, z1), c(x0, out, z1)], sheet, colour, sees=0.9),
                self.face([c(x0, out, z1), c(x1, out, z1), c(x1, 0, z1), c(x0, 0, z1)], sheet, colour, sees=0.95)]
        made.append(self.face([c(x0, 0, z0), c(x1, 0, z0), c(x1, out, z0), c(x0, out, z0)], sheet, colour, sees=0.3))
        if level == NEAR:
            made += [self.face([c(x0, 0, z0), c(x0, out, z0), c(x0, out, z1), c(x0, 0, z1)], sheet, colour, sees=0.7),
                     self.face([c(x1, out, z0), c(x1, 0, z0), c(x1, 0, z1), c(x1, out, z1)], sheet, colour, sees=0.7)]
        return made

    def shutters(self, w, h, z, paint, kind, level):
        """Two wings, open, a little away from the wall and never quite flat on it."""
        wood, k, made = self.sheets["wood"], self.k, []
        colour = np.array(k.colour(paint, 0.2)) * PAINTED
        # Of 8 cells the picture has two wings beside each other.
        for side in (-1, 1):
            near, far = w / 2 + 0.05, w / 2 + 0.05 + 0.40
            lean = k.rng.uniform(0.0, 0.05) if level == NEAR else 0.02
            part = (0.0, 0.0, 0.5, 1.0) if side < 0 else (0.5, 0.0, 1.0, 1.0)
            tone = colour * k.rng.uniform(0.92, 1.06)
            (x0, y0), (x1, y1) = ((-far, 0.06 + lean), (-near, 0.06)) if side < 0 else ((near, 0.06), (far, 0.06 + lean))
            u, v = wood.uv(kind, [part[0], part[2], part[2], part[0]], [0, 0, 1, 1])
            made.append(self.quad([(x0, -y0, z), (x1, -y1, z), (x1, -y1, z + h), (x0, -y0, z + h)], np.column_stack([u, v]), wood.number, tone, 0.88))
            if level < FAR:
                u, v = wood.uv(kind, [part[0] + 0.02] * 4, [0.02, 0.02, 0.98, 0.98])
                edges = [((x0, 0.0), (x0, y0)), ((x1, y1), (x1, 0.0))]
                for a, b in edges if level == NEAR else edges[:1] if side < 0 else edges[1:]:
                    made.append(self.quad([(a[0], -a[1], z), (b[0], -b[1], z), (b[0], -b[1], z + h), (a[0], -a[1], z + h)], np.column_stack([u, v]), wood.number, tone * 0.8, 0.6))
                if level == NEAR:
                    u, v = wood.uv(kind, [part[0] + 0.02, part[2] - 0.02] * 2, [0.02] * 4)
                    for up, sees in ((h, 0.9), (0.0, 0.3)):
                        row = [(x0, -y0, z + up), (x1, -y1, z + up), (x1, 0, z + up), (x0, 0, z + up)]
                        made.append(self.quad(row if up else row[::-1], np.column_stack([u, v]), wood.number, tone * 0.9, sees))
        return made

    def window(self, sheet, cell, w, h, z, level, glass=GLASS_OUT):
        """What is inside the ring: the picture, and from near its wood as real bars."""
        made = [self.card(sheet, cell, -w / 2, w / 2, z, z + h, glass)]
        if level != NEAR:
            return made
        size, edge = (w, h, 0.0, z), 0.055
        a, b = edge / w, edge / h
        out = glass + 0.030
        made += self.raised(sheet, cell, size, (0, 0, a, 1), glass, out, "r") + self.raised(sheet, cell, size, (1 - a, 0, 1, 1), glass, out, "l")
        made += self.raised(sheet, cell, size, (a, 0, 1 - a, 1.25 * b), glass, out, "t") + self.raised(sheet, cell, size, (a, 1 - b, 1 - a, 1), glass, out, "b")
        for way, at, p, q, half, far in sheet.bars[cell]:
            if way == "v":
                made += self.raised(sheet, cell, size, (at - half / w, max(p, b), at + half / w, min(q, 1 - b)), glass, glass + far, "lr")
            else:
                made += self.raised(sheet, cell, size, (a, at - half / h, 1 - a, at + half / h), glass, glass + far, "tb")
        return made

    def dressed(self, name, look, cell, z, level):
        """A window with all that belongs to it, its sill `z` up."""
        k = self.k
        kind, w, h, _, _ = SIZES[name]
        sheet, paint = self.sheets[kind], lambda surface, colour, times=1.0: (k.surface(surface), k.colour(colour, times))
        stone, plaster, beam = paint("stone_dressed", "paint_trim"), paint("plaster_smooth", "paint_chalk", 0.86), paint("timber_beam", "timber_tarred", 1.5)
        inner, made = (-w / 2, z, w / 2, z + h), []
        if level == FAR:
            # Two cards: what is round the window, with the shade below its sill in it, and the window.
            tone, wide = {"timber": (beam, 0.09), "wood": (paint("planks_painted", "wood_white"), 0.09), "sea": (paint("planks_painted", "wood_white"), 0.09), "cornice": (stone, 0.20),
                          "bare": (plaster, 0.05), "iron": (paint("steel_painted", "steel_graphite"), 0.07), "plaster": (plaster, 0.11), "brick": (paint("brick_dark", "brick_brown", 0.8), 0.10)}.get(look, (stone, 0.12))
            x0, x1, z0, z1 = -w / 2 - wide, w / 2 + wide, z - 0.13, z + h + (0.34 if look == "cornice" else wide)
            made.append(self.face([(x0, -0.05, z0), (x1, -0.05, z0), (x1, -0.05, z1), (x0, -0.05, z1)], *tone, sees=0.8))
            made.append(self.card(sheet, cell, -w / 2, w / 2, z, z + h, 0.075))
            if look in SHUTTERS:
                made += self.shutters(w, h, z, SHUTTERS[look], 4, level)
            return made
        made += self.window(sheet, cell, w, h, z, level)
        if look == "timber":
            made += self.ring(inner, 0.085, 0.095, *beam, level)
        elif look == "bare":
            made += self.ring(inner, 0.05, 0.08, *plaster, MIDDLE) + self.slab(-w / 2 - 0.08, w / 2 + 0.08, z - 0.09, z, 0.09, *stone, level)
        elif look == "iron":
            made += self.ring(inner, 0.07, 0.105, *paint("steel_painted", "steel_graphite"), level)
        elif look == "brick":
            made += self.ring(inner, 0.10, 0.085, *paint("brick_dark", "brick_brown", 0.8), level, False) + self.slab(-w / 2 - 0.12, w / 2 + 0.12, z - 0.10, z, 0.10, *stone, level)
        elif look in ("wood", "sea"):
            white = paint("planks_painted", "wood_white")
            made += self.ring(inner, 0.09, 0.09, *white, level, False) + self.slab(-w / 2 - 0.12, w / 2 + 0.12, z - 0.07, z, 0.11, *white, level)
        elif look == "cornice":
            made += self.ring(inner, 0.17, 0.105, *stone, level, False) + self.slab(-w / 2 - 0.22, w / 2 + 0.22, z - 0.13, z, 0.13, *stone, level)
            made += self.slab(-w / 2 - 0.26, w / 2 + 0.26, z + h + 0.26, z + h + 0.38, 0.17, *stone, level)
            made.append(self.face([(-w / 2 - 0.17, -0.085, z + h + 0.16), (w / 2 + 0.17, -0.085, z + h + 0.16), (w / 2 + 0.17, -0.085, z + h + 0.27), (-w / 2 - 0.17, -0.085, z + h + 0.27)], *stone, sees=0.6))
        else:
            made += self.ring(inner, 0.045 if look in SHUTTERS else 0.11, 0.085, *(plaster if look == "plaster" else stone), level, False)
            made += self.slab(-w / 2 - 0.12, w / 2 + 0.12, z - 0.11, z, 0.12, *stone, level)
        if look in SHUTTERS:
            made += self.shutters(w, h, z, SHUTTERS[look], 4, level)
        return made

    def church(self):
        """Its picture, cut to a round head, in a surround of stone which leans inwards, and a sill."""
        (w, h, cell), sheet, stone = CHURCH, self.sheets["large"], (self.k.surface("stone_dressed"), self.k.colour("paint_trim"))
        made = []
        for level, parts in ((NEAR, 14), (MIDDLE, 8), (FAR, 4)):
            glass, out, wide = 0.055 if level < FAR else 0.10, 0.16 if level < FAR else 0.09, 0.32

            def outline(more, y):
                turn = np.linspace(0, np.pi, parts + 1)
                r = w / 2 + more
                return np.array([(r, -y, 0)] + [(r * np.cos(a), -y, h - w / 2 + r * np.sin(a)) for a in turn] + [(-r, -y, 0)])

            pane = outline(0 if level < FAR else 0.10, glass)
            u, v = sheet.uv(cell, np.clip(pane[:, 0] / w + 0.5, 0, 1), np.clip(pane[:, 2] / h, 0, 1))
            some = [shape(pane, np.column_stack([u, v]), (0, -1, 0), 0.85, (1, 1, 1), sheet.number, 1, [[0, i, i + 1] for i in range(1, len(pane) - 1)])]
            inner, middle, outer, wall = outline(0, glass), outline(0.10, out), outline(wide, out), outline(wide, 0)
            for a, b, sees in ((inner, middle, 0.65), (middle, outer, 0.9), (outer, wall, 0.7))[(level == FAR) : 3 - (level > NEAR)]:
                some += [self.face([a[i], b[i], b[i + 1], a[i + 1]], *stone, sees=sees) for i in range(len(a) - 1)]
            some += self.slab(-w / 2 - wide - 0.08, w / 2 + wide + 0.08, -0.32, 0, out + 0.10, *stone, level)
            if level == NEAR:
                at = sheet.bars[cell][0]
                some += self.raised(sheet, cell, (w, h, 0, 0), (at[1] - at[4] / w, 0, at[1] + at[4] / w, at[3]), glass, glass + at[5], "lr")
            made.append(together(some))
        return made

    def entrance(self):
        (w, h, cell), sheet, stone = ENTRANCE, self.sheets["large"], (self.k.surface("stone_dressed"), self.k.colour("paint_trim"))
        made = []
        for level in (NEAR, MIDDLE, FAR):
            if level == FAR:
                some = [self.face([(-w / 2 - 0.2, -0.05, 0), (w / 2 + 0.2, -0.05, 0), (w / 2 + 0.2, -0.05, h + 0.2), (-w / 2 - 0.2, -0.05, h + 0.2)], *stone, sees=0.7), self.card(sheet, cell, -w / 2, w / 2, 0, h, 0.10, sees=0.6)]
            else:
                some = self.window(sheet, cell, w, h, 0, level) + self.ring((-w / 2, 0, w / 2, h), 0.2, 0.12, *stone, level, False)
            made.append(together(some))
        return made

    def column(self, name, look, cells):
        storey = SIZES[name][3]
        made = []
        for level in (NEAR, MIDDLE, FAR):
            made.append(together([part for i, cell in enumerate(cells) for part in self.dressed(name, look, cell, i * storey, level)]))
        return made

    def door(self, cell, paint, w, h, light):
        k, wood = self.k, self.sheets["wood"]
        tone = np.array(k.colour(paint, 0.2)) * PAINTED
        stone, step = (k.surface("stone_dressed"), k.colour("paint_trim")), (k.surface("stone_granite"), k.colour("granite"))
        town, out = self.sheets["large"], []
        for level in (NEAR, MIDDLE, FAR):
            made = []
            top = h + (light + 0.06 if light else 0)
            wide = 0.10 if w > 4 else 0.16
            across = 2 if w > 4 else 1
            back = 0.055 if level < FAR else 0.075
            for i in range(across):
                x0, x1 = -w / 2 + w * i / across, -w / 2 + w * (i + 1) / across
                made.append(self.card(wood, cell, x0, x1, 0, h, back, tone, sees=0.75))
            if light:
                made.append(self.card(town, 12, -w / 2, w / 2, h + 0.06, top, back, part=(0.05, 0.55, 0.95, 0.80), sees=0.7))
            if level == FAR:
                made.insert(0, self.face([(-w / 2 - wide, -0.05, 0), (w / 2 + wide, -0.05, 0), (w / 2 + wide, -0.05, top + wide), (-w / 2 - wide, -0.05, top + wide)], *stone, sees=0.75))
            else:
                made += self.ring((-w / 2, 0, w / 2, top), wide, 0.11, *stone, level, False)
                if light:
                    made += self.slab(-w / 2, w / 2, h - 0.01, h + 0.07, 0.095, *stone, MIDDLE)
                if w < 4 and cell != 6:
                    # A worn step. It goes down into the pavement.
                    made += self.slab(-w / 2 - 0.2, w / 2 + 0.2, -0.5, 0.03, 0.30, *step, level)
            out.append(together(made))
        return out


def make(k):
    k.dice(1414)
    s = Windows(k)
    out = {}
    for name in SIZES:
        for number, look in enumerate(LOOKS[name]):
            for rows in rows_of(name, look):
                # All shapes of a look have pictures of their own, so that places/moewenkai/windows.py can keep equal ones apart.
                some = [rows * (rows - 1) // 2 + i for i in range(rows)]
                if name in ("city", "cityside", "slim"):
                    cells = [(3 * len(name) + 5 * i) % 12 for i in some]
                elif name == "villa":
                    cells = [12 + (number + 5 * i) % 6 for i in some]
                elif name in ("store", "band", "bay"):
                    cells = [rows % 2 * 4 + (3 * rows + 3 * i) % 4 for i in range(rows)]
                elif name == "loft":
                    cells = [8]
                else:
                    cells = [(5 * number + 7 * i) % 18 for i in some]
                out[f"{name}_{look}_{rows}"] = s.column(name, look, cells)
    for name, door in DOORS.items():
        out[name] = s.door(*door)
    out["church"], out["entrance"] = s.church(), s.entrance()
    return out
