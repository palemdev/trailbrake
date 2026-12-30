"""The farmland around the Rabenkamm: fields, and the hedges, fences, gates, bales and tracks between them.

`FieldMap` divides 4 km of land into fields. It is the one source for both: what the ground looks like (`picture`, for whoever
paints it), and where hedges and all else stand. Its fields are rectangles, cut in two again and again on a grid that is bent
smoothly, so that no border is quite straight, and rows of a crop follow the borders.
"""
import numpy as np

KITS = ("fields",)

# The map: m on each side, m for each of its pixels, and its middle.
WIDE, CELL, MIDDLE = 4096.0, 2.0, np.array([100.0, 520.0])
# What a field is, and its colour in linear light, by colours.txt. The ground's scans give the structure.
KINDS = ("meadow", "mown", "dry", "stubble", "ploughed", "green", "ripe", "wood", "track")
COLOURS = np.array([(0.110, 0.128, 0.040), (0.150, 0.158, 0.058), (0.180, 0.158, 0.076), (0.300, 0.230, 0.118), (0.135, 0.098, 0.062),
                    (0.078, 0.110, 0.032), (0.300, 0.232, 0.108), (0.040, 0.046, 0.018), (0.230, 0.175, 0.115)])
MEADOW, MOWN, DRY, STUBBLE, PLOUGHED, GREEN, RIPE, WOOD, TRACK = range(9)
SHARE = np.array([0.31, 0.20, 0.10, 0.13, 0.05, 0.10, 0.08, 0.03])
VERGE = 16.0  # behind the walls no field begins before this
SMALLEST = 11000.0  # m2 of a field


class FieldMap:
    def __init__(self, land):
        self.land, self.rng = land, np.random.default_rng(1200)
        self.waves = [(self.rng.uniform(-1, 1, 2) / size, self.rng.uniform(0, 6.28, 2), much) for size, much in ((420, 55), (300, 32), (120, 7), (70, 3.0))]
        self.turn = np.radians(14)
        self.fields = []
        self.split((-2700.0, -2700.0, 2700.0, 2700.0), 0)
        self.fields = np.array(self.fields)
        self.kinds = self.chosen()

    # ---- The bent grid

    def out(self, u):
        """From the grid into the world."""
        u = np.asarray(u, float)
        c, s = np.cos(self.turn), np.sin(self.turn)
        p = np.stack([u[..., 0] * c - u[..., 1] * s, u[..., 0] * s + u[..., 1] * c], -1)
        return p + self.bend(p) + MIDDLE

    def bend(self, p):
        return sum(much * np.stack([np.sin(p @ way + at[0]), np.cos(p @ way * 0.9 + at[1])], -1) for way, at, much in self.waves)

    def back(self, xy):
        """From the world into the grid."""
        q = np.asarray(xy, float) - MIDDLE
        p = q.copy()
        for _ in range(12):
            p = q - self.bend(p)
        c, s = np.cos(self.turn), np.sin(self.turn)
        return np.stack([p[..., 0] * c + p[..., 1] * s, -p[..., 0] * s + p[..., 1] * c], -1)

    def split(self, box, deep):
        x0, y0, x1, y1 = box
        w, h = x1 - x0, y1 - y0
        area = w * h
        if area < SMALLEST * 2.1 or (area < 70000 and self.rng.random() < 0.30 + 0.35 * (area < 34000)):
            self.fields.append(box)
            return
        # Mostly across the longer side, but strips may get long.
        across = w > h * self.rng.uniform(0.62, 1.35)
        share = self.rng.uniform(0.34, 0.66)
        for part in ((0, share), (share, 1)):
            self.split((x0 + w * part[0], y0, x0 + w * part[1], y1) if across else (x0, y0 + h * part[0], x1, y0 + h * part[1]), deep + 1)

    def middles(self):
        return self.out((self.fields[:, :2] + self.fields[:, 2:]) / 2)

    def chosen(self):
        """A kind for each field: woods in groups and away from the track, no plough where it is steep, no neighbours alike."""
        middle, land = self.middles(), self.land
        kinds = self.rng.choice(len(SHARE), len(self.fields), p=SHARE)
        back = land.past_walls(middle, False)[0]
        clump = np.sin(middle[:, 0] / 260 + 1.0) + np.sin(middle[:, 1] / 210 + 2.2) + np.sin((middle[:, 0] + middle[:, 1]) / 330)
        kinds[(clump > 1.55) & (back > 260)] = WOOD
        kinds[(kinds == WOOD) & (back < 200)] = MEADOW
        steep = np.hypot(*land.slope(middle).T)
        kinds[(steep > 0.12) & (kinds >= STUBBLE) & (kinds <= RIPE)] = MOWN
        f = self.fields
        for i in range(1, len(f)):
            touch = (f[:i, 0] <= f[i, 2] + 1) & (f[:i, 2] >= f[i, 0] - 1) & (f[:i, 1] <= f[i, 3] + 1) & (f[:i, 3] >= f[i, 1] - 1)
            if kinds[i] != WOOD and (kinds[:i][touch] == kinds[i]).any():
                free = [k for k in ((MEADOW, MOWN, DRY) if steep[i] > 0.12 else range(WOOD)) if k not in kinds[:i][touch]]
                kinds[i] = self.rng.choice(free) if free else kinds[i]
        return kinds

    def field_at(self, xy, chunk=200_000):
        """The number of the field at each place, or -1, and its place in the grid."""
        u = self.back(xy)
        order = np.full(len(u), -1)
        # Squares of 50 m, each with the fields that reach into it.
        cell = np.floor((u + 2700) / 50).astype(int)
        inside = ((cell >= 0) & (cell < 108)).all(1)
        table = {}
        for i, (x0, y0, x1, y1) in enumerate(self.fields):
            for a in range(int((x0 + 2700) // 50), min(107, int((x1 + 2700) // 50)) + 1):
                for b in range(int((y0 + 2700) // 50), min(107, int((y1 + 2700) // 50)) + 1):
                    table.setdefault(a * 108 + b, []).append(i)
        most = max(map(len, table.values()))
        look = np.full((108 * 108, most), -1)
        for key, some in table.items():
            look[key, :len(some)] = some
        mine = look[cell[inside, 0] * 108 + cell[inside, 1]]
        got, at = np.full(len(mine), -1), u[inside]
        for column in mine.T:
            f = self.fields[column]
            hit = (column >= 0) & (at[:, 0] >= f[:, 0]) & (at[:, 0] < f[:, 2]) & (at[:, 1] >= f[:, 1]) & (at[:, 1] < f[:, 3])
            got[hit] = column[hit]
        order[inside] = got
        return order, u

    def borders(self):
        """Each border between two fields once, as its two ends in the grid, and the fields on both sides."""
        out, f = [], self.fields
        for axis in (0, 1):
            other = 1 - axis
            for i in range(len(f)):
                for j in np.flatnonzero(np.abs(f[:, axis] - f[i, axis + 2]) < 1e-6):
                    low, high = max(f[i, other], f[j, other]), min(f[i, other + 2], f[j, other + 2])
                    if high - low > 8:
                        ends = np.zeros((2, 2))
                        ends[:, axis], ends[:, other] = f[i, axis + 2], (low, high)
                        out.append((ends, i, j))
        return out

    # ---- What the ground looks like

    def picture(self):
        """Rows from south to north, columns from west to east: the colour in linear light, the kind of each pixel, and the way
        of its rows in rad."""
        n = int(WIDE / CELL)
        at = np.arange(n) * CELL + CELL / 2 - WIDE / 2
        x, y = np.meshgrid(at + MIDDLE[0], at + MIDDLE[1])
        xy = np.column_stack([x.ravel(), y.ravel()])
        number, u = self.field_at(xy)
        kind = self.kinds[number]
        colour = COLOURS[kind] * np.random.default_rng(3).uniform(0.88, 1.12, len(self.fields))[number][:, None]
        f = self.fields[number]
        edge = np.minimum(np.minimum(u[:, 0] - f[:, 0], f[:, 2] - u[:, 0]), np.minimum(u[:, 1] - f[:, 1], f[:, 3] - u[:, 1]))
        # Rows go along the longer side.
        flat = (f[:, 2] - f[:, 0]) > (f[:, 3] - f[:, 1])
        across = np.where(flat, u[:, 1], u[:, 0])
        rows = np.where(kind == MOWN, 0.09 * np.sign(np.sin(across * 2 * np.pi / 16)), 0) + np.where(np.isin(kind, (STUBBLE, PLOUGHED)), 0.06 * np.sin(across * 2 * np.pi / 9), 0)
        lanes = np.isin(kind, (GREEN, RIPE)) & (np.abs(across % 24 - 12) < 1.1)
        colour = colour * (1 + rows - 0.22 * lanes)[:, None]
        # A strip of rough grass where fields meet, and the headland, ploughed the other way, a little lighter.
        rough = np.clip(1 - np.abs(edge) / 3.0, 0, 1)[:, None]
        colour = colour * (1 - rough) + COLOURS[DRY] * 0.8 * rough
        ends = np.where(flat, np.minimum(u[:, 0] - f[:, 0], f[:, 2] - u[:, 0]), np.minimum(u[:, 1] - f[:, 1], f[:, 3] - u[:, 1]))
        colour *= np.where((ends < 11) & (kind >= STUBBLE) & (kind <= RIPE), 1.07, 1.0)[:, None]
        # Dry places and damp ones, broad and small.
        spots = sum(np.sin(xy @ way + k) for k, way in enumerate(np.random.default_rng(8).normal(0, 1, (9, 2)) / 22)) / 9
        broad = sum(np.sin(xy @ way + k) for k, way in enumerate(np.random.default_rng(9).normal(0, 1, (7, 2)) / 90)) / 7
        colour = colour * (1 + 0.16 * broad + 0.10 * spots)[:, None]
        grassy = np.isin(kind, (MEADOW, MOWN, DRY))[:, None]
        colour = np.where(grassy, colour + (COLOURS[DRY] - colour) * np.clip(broad * 0.9 - 0.12, 0, 0.5)[:, None], colour)
        # The verge stays the game's own grass.
        back = self.land.past_walls(xy, False)[0]
        share = np.clip((back - VERGE) / 5, 0, 1)
        way = self.out(u + np.where(flat[:, None], (1.0, 0.0), (0.0, 1.0))) - self.out(u)
        return colour.reshape(n, n, 3), np.where(share > 0, kind, 255).reshape(n, n).astype(np.uint8), (np.arctan2(way[:, 1], way[:, 0]) % np.pi).reshape(n, n), share.reshape(n, n)


def place(land):
    return []
