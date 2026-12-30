"""The Rabenkamm's vineyard: dry stone walls in pieces for each slope, stone steps, a hut on its terrace, crates, a hand cart, a narrow
tractor, and stones with the made-up names of the vineyards.

A wall's names end in its slope along x in cm for each m, such as `wall_a_+04`. Its face is at y = 0 and it goes back from there, with a
path along the top as in a real terrace. Pieces are LONG m, and places/rabenkamm/vineyard.py puts them end to end.
"""
import bpy
import numpy as np

from lib.files import SIDE
from lib.shapes import dice, shape, together, unit
from lib.solids import FOOT, Solids, whole

LONG, HIGH, DEEP = 5.0, 1.5, 0.46  # of a piece of wall, without its coping
PATH, WIDE_PATH = 0.98, 2.25  # how high the path behind a wall is, and how far from the face it ends in the slope
# The slopes that walls are made for: the common ones in all kinds, the others in a few.
SLOPES = {"a": (3, 5, 7, 9), "b": (3, 5, 9), "c": (5, 7, 9), "d": (5, 7), "e": (7,), "steps": (5, 7, 9), "end_up": (3, 5, 7), "end_down": (5, 8)}
NAMES = ("RABENKAMMER", "KRÄHENSTIEGE", "HOHLER REBSTOCK", "AM KAPELLENRAIN")
# Of the sheet with plants, in 1024ths: left, top, right, bottom. Ivy hangs from its top, the others stand on their foot.
IVY, GRASS, CUSHION, WEEDS = (0, 0, 512, 512), (512, 0, 1024, 512), (0, 512, 512, 1024), (512, 512, 1024, 1024)


class Vineyard(Solids):
    def __init__(self, k):
        super().__init__(k)
        self.rock, self.dry, self.rubble = (k.surface(name) for name in ("stone_steps", "stone_dry", "stone_rubble"))
        self.tiles, self.planks, self.dark_planks = k.surface("tiles_clay"), k.surface("planks_grey"), k.surface("planks_grey")
        self.painted, self.steel, self.rubber, self.iron = (k.surface(name) for name in ("planks_painted", "steel_painted", "rubber_old", "rust"))
        self.stone = np.array(k.colour("vineyard_stone", 0.86))
        self.coped = 0
        # Which part of a sheet a stone shows. It has its own dice, so that a wall has the same stones from near and from afar.
        self.part = dice(43)
        k.dice(41)
        self.leaves, self.carved = self.plants(), self.names()

    # ---- Sheets

    def plants(self):
        """Four small plants of walls, put together from single leaves and blades of scans."""
        k, out = self.k, np.zeros((SIDE, SIDE, 4), np.float32)

        def scan(folder, part, ending="png"):
            if part:
                return k.pixels(folder, "textures", f"{part}_diff_1k.{ending}"), k.pixels(folder, "textures", f"{part}_alpha_1k.png")[..., :1]
            path = f"{folder}_2K-JPG_"
            return k.pixels(folder, path + "Color.jpg"), k.pixels(folder, path + "Opacity.jpg")[..., :1]

        def lay(box, seen, cut, at, foot, size, turn, bright, flip=1):
            """One leaf: `cut` of the scan in shares of it, whose stalk `foot`, in shares of the cut, comes to `at` in pixels. `size` is its height."""
            colour, alpha = seen
            high, wide = colour.shape[:2]
            x0, y0, x1, y1 = np.array(cut) * (wide, high, wide, high)
            scale = (y1 - y0) / size
            reach = 1.1 * np.hypot(x1 - x0, y1 - y0) / scale
            a0, a1 = int(max(box[0] + 2, at[0] - reach)), int(min(box[2] - 2, at[0] + reach))
            b0, b1 = int(max(box[1] + 2, at[1] - reach)), int(min(box[3] - 2, at[1] + reach))
            if a1 <= a0 or b1 <= b0:
                return
            gy, gx = np.mgrid[b0:b1, a0:a1] + 0.5
            dx, dy = (gx - at[0]) * scale, (gy - at[1]) * scale
            u = x0 + foot[0] * (x1 - x0) + flip * (np.cos(turn) * dx + np.sin(turn) * dy)
            v = y0 + foot[1] * (y1 - y0) - np.sin(turn) * dx + np.cos(turn) * dy
            inside = (u >= x0) & (u < x1 - 1) & (v >= y0) & (v < y1 - 1)
            iu, iv = np.clip(u.astype(int), 0, wide - 1), np.clip(v.astype(int), 0, high - 1)
            a = alpha[iv, iu] * inside[..., None]
            there = out[b0:b1, a0:a1]
            there[..., :3] = there[..., :3] * (1 - a) + a * np.clip(colour[iv, iu, :3] * bright, 0, 1)
            there[..., 3:] = np.maximum(there[..., 3:], a)

        rng = k.rng
        # Ivy: leaves of nine kinds, dense at its top and in strands below. Those in front are the brightest.
        ivy = scan("LeafSet029", "")
        strands = rng.uniform(60, 452, 11), rng.uniform(220, 480, 11)
        for i in range(330):
            s = rng.integers(11)
            y = rng.uniform(1, 16) + strands[1][s] * rng.random() ** 1.3
            x = strands[0][s] + rng.normal(0, 13 + 24 * (1 - y / 512))
            c, r = rng.integers(3), rng.integers(3 if rng.random() < 0.1 else 2)
            lay(IVY, ivy, (c / 3, r / 3, (c + 1) / 3, (r + 1) / 3), (x, y), (0.12, 0.5), rng.uniform(34, 56), rng.uniform(0.7, 2.4), np.array((0.66, 0.50, 0.66)) * (0.36 + 0.40 * i / 330))
        # Dry grass: seed heads behind, blades before them.
        heads, blades = scan("Foliage002", ""), scan("grass_medium_02", "grass_medium_02", "jpg")
        for i in range(26):
            c = rng.integers(4)
            lay(GRASS, heads, (0.02 + 0.25 * c, 0.05, 0.25 + 0.25 * c, 0.97), (768 + rng.normal(0, 38), 510), (0.5, 1), rng.uniform(300, 480), rng.normal(0, 0.24), np.array((0.98, 0.95, 0.84)) * rng.uniform(0.6, 0.95))
        cuts = [(0.045, 0.02, 0.17, 0.97), (0.10, 0.15, 0.31, 0.97), (0.62, 0.13, 0.82, 0.89), (0.83, 0.0, 0.99, 0.99), (0.42, 0.04, 0.60, 0.76)]
        for i in range(120):
            lay(GRASS, blades, cuts[rng.integers(5)], (768 + rng.normal(0, 46), 512), (0.5, 1), rng.uniform(150, 400), rng.normal(0, 0.36), np.array((0.86, 0.86, 0.74)) * rng.uniform(0.45, 0.92), rng.choice((-1, 1)))
        # A cushion of small round leaves that grows out of a gap.
        small = scan("LeafSet025", "")
        for i in range(150):
            q = rng.uniform(0, 2 * np.pi)
            r = 215 * np.sqrt(rng.random()) * (0.62 + 0.25 * np.sin(3 * q + 1) + 0.18 * np.sin(5 * q))
            c, d = rng.integers(3, size=2)
            lay(CUSHION, small, (c / 3, d / 3, (c + 1) / 3, (d + 1) / 3), (256 + r * np.cos(q), 790 + 0.9 * r * np.sin(q)), (0.5, 0.5), rng.uniform(34, 66), rng.uniform(0, 6), np.array((0.72, 0.60, 0.70)) * (0.30 + 0.42 * i / 150))
        # Weeds: ferns, and grass between them.
        fern = scan("fern_02", "fern_02", "jpg")
        for i in range(70):
            lay(WEEDS, blades, cuts[rng.integers(5)], (768 + rng.normal(0, 70), 1022), (0.5, 1), rng.uniform(120, 330), rng.normal(0, 0.4), np.array((0.8, 0.85, 0.66)) * rng.uniform(0.45, 0.8), rng.choice((-1, 1)))
        cuts = [(0.08, 0.08, 0.24, 0.96), (0.31, 0.01, 0.48, 0.76), (0.74, 0.08, 0.89, 0.90)]
        for i in range(13):
            lay(WEEDS, fern, cuts[rng.integers(3)], (768 + rng.normal(0, 45), 1018), (0.5, 1), rng.uniform(210, 400), rng.normal(0, 0.62), np.array((0.95, 0.88, 0.75)) * rng.uniform(0.6, 1.0))
        # What is cut away has the colour of what is beside it, so that no dark edge shows from further away.
        solid = out[..., 3] > 0.3
        for x0, y0, x1, y1 in (IVY, GRASS, CUSHION, WEEDS):
            part, mine = out[y0:y1, x0:x1], solid[y0:y1, x0:x1]
            part[~mine, :3] = part[mine, :3].mean(0)
        return k.add_sheet(out, out[..., 3:])

    def names(self):
        """Four slabs with a name cut into each, below one another. The stone is the shared one."""
        seen = self.k.seen(self.rock)[..., :3].copy()
        for i, words in enumerate(NAMES):
            t = letters(words)
            low, wide = t[..., 0].min(), np.ptp(t[..., 0])
            high = min(118, 900 / wide)
            cover = np.zeros((512, 2 * SIDE), bool)
            for tri in np.stack([(t[..., 0] - low - wide / 2) * high + SIDE / 2, 128 + high / 2 - t[..., 1] * high], -1) * 2:
                (u0, v0), (u1, v1) = np.floor(tri.min(0)).astype(int), np.ceil(tri.max(0)).astype(int) + 1
                y, x = np.mgrid[v0:v1, u0:u1] + 0.5
                side = [(q[0] - o[0]) * (y - o[1]) - (q[1] - o[1]) * (x - o[0]) for o, q in zip(tri, np.roll(tri, -1, 0))]
                cover[v0:v1, u0:u1] |= np.all([s >= 0 for s in side], 0) | np.all([s <= 0 for s in side], 0)
            cover = cover.reshape(256, 2, SIDE, 2).mean((1, 3))
            # The sun comes from above: the upper edge of a cut is dark, and the lower one bright.
            edge = np.roll(cover, -3, 0) - np.roll(cover, 3, 0)
            band = seen[256 * i : 256 * (i + 1)]
            band *= np.clip(1 - 0.52 * cover + 0.22 * edge, 0.2, 1.4)[..., None]
        return self.k.add_sheet(seen)

    # ---- Many flat stones at once

    def patches(self, p, colour, sees, sheet, normal=None, size=1.3, bark=1):
        """`p` has four corners for each, counterclockwise from outside. Each shows another part of the sheet, `size` m of it."""
        p = np.asarray(p, float)
        n = len(p)
        flat = unit(np.cross(p[:, 1] - p[:, 0], p[:, 3] - p[:, 0]))
        a = unit(p[:, 1] - p[:, 0])
        b = np.cross(flat, a)
        from_ = p - p[:, :1]
        uv = np.stack([(from_ * a[:, None]).sum(-1), -(from_ * b[:, None]).sum(-1)], -1) / size + self.part.uniform(3, 9, (n, 1, 2))
        normal = np.repeat(flat[:, None], 4, 1) if normal is None else normal
        colour = np.broadcast_to(np.asarray(colour, float), (n, 3))
        sees = np.broadcast_to(np.asarray(sees, float).reshape(-1, 1) if np.ndim(sees) == 1 else sees, (n, 4))
        t = (np.arange(n)[:, None, None] * 4 + [[0, 1, 2], [0, 2, 3]]).reshape(-1, 3)
        return shape(p.reshape(-1, 3), uv.reshape(-1, 2), normal.reshape(-1, 3), sees.reshape(-1, 1), np.repeat(colour, 4, 0), sheet, bark, t)

    def hues(self, count):
        """Stones from the same quarry: most ochre, some grey with lichen, a few dark."""
        rng = self.k.rng
        light = np.clip(rng.normal(1.0, 0.24, count), 0.5, 1.6)[:, None]
        grey = rng.random(count)[:, None] ** 1.5 * 0.75
        warm = self.stone * (1.07, 0.99, 0.88)
        return light * (warm * (1 - grey) + self.stone.mean() * np.array((1.03, 1.02, 0.94)) * grey)

    def stones(self, x, top, face, detail, low=-0.22, hole=None, coping=True, moss=0.35, bare=None):
        """A dry wall from x[0] to x[1]. `top(x)` is its height, `face(x, z)` how far back it is there. `detail` is 0 for from afar, 1, and
        2 for from near. `hole` is where it is open, such as for steps."""
        rng, rows = self.k.rng, []
        z = low
        most = top(np.linspace(*x, 40)).max()
        while z < most - 0.03:
            high = rng.uniform(0.09, 0.22) * (1.25 if z < 0.1 else 1)
            at = x[0] - rng.uniform(-0.02, 0.14)
            while at < x[1] - 0.06:
                wide = min((0.13 + 0.55 * rng.random() ** 1.5) * (1.2 if z < 0.15 else 1), x[1] + 0.12 - at)
                middle = at + wide / 2
                # Some places in a course are filled with two thin stones, and hardly one is as high as its neighbour.
                split, share, up, down = rng.random() < 0.36, rng.uniform(0.35, 0.65), *rng.uniform(-0.022, 0.016, 2)
                if top(middle) - z > 0.09 and wide > 0.07 and not (hole and hole[0] - 0.05 < middle < hole[1] + 0.05):
                    # The last course reaches up to the coping, also where that is higher.
                    low_, high_ = z + down, top(middle) + 0.025 if top(middle) - z - high < 0.10 else z + high + up
                    if split and high > 0.12 and detail:
                        rows += [(at, at + wide, low_, low_ + share * (high_ - low_)), (at + rng.uniform(-0.03, 0.03), at + wide, low_ + share * (high_ - low_), high_)]
                    else:
                        rows.append((at, at + wide, low_, high_))
                at += wide
            z += high
        r = np.array(rows)
        n = len(r)
        # What follows has dice of its own for each number of stones, and the coping the same ones for all of them.
        after = rng.integers(2**31)
        rng = self.k.rng = dice(after)
        gap = 0.010
        jag = rng.uniform(-0.022, 0.022, (n, 4, 2)) * np.minimum(1, 6 * (r[:, 3] - r[:, 2]))[:, None, None]
        px = r[:, [0, 1, 1, 0]] + np.array([1, -1, -1, 1]) * gap + jag[..., 0]
        pz = r[:, [2, 2, 3, 3]] + np.array([1, 1, -1, -1]) * gap * 0.8 + jag[..., 1]
        # Some stand out, and each one is a little askew.
        out_ = rng.uniform(0, 0.035, (n, 1)) + 0.05 * (rng.random((n, 1)) < 0.07) + rng.uniform(-0.012, 0.012, (n, 4))
        py = face(px, pz) - out_
        p = np.stack([px, py, pz], -1)
        colour = self.hues(n)
        mx, mz = p[..., 0].mean(1), p[..., 2].mean(1)
        # Moss in patches where it is damp, and earth thrown up at the foot.
        a, b, c = rng.uniform(0, 6, 3)
        damp = np.clip(1.4 * (np.sin(1.9 * mx + a) * np.sin(1.3 * mx + 2.1 * mz + b) + 0.35 * np.sin(5 * mx + c)) - 0.55 + moss, 0, 1)[:, None] * rng.uniform(0.3, 0.9, (n, 1))
        colour = colour * (1 - damp) + np.array(self.k.colour("moss", 0.95)) * damp
        earthy = np.clip(0.45 - 1.5 * mz, 0, 0.55)[:, None]
        colour = colour * (1 - earthy) + np.array(self.k.colour("earth", 0.95)) * earthy
        sees = np.clip(0.60 + 0.22 * pz, 0.45, 0.92)
        # As if its edges were worn round.
        round_ = np.array([[-1, 0, -1], [1, 0, -1], [1, 0, 1], [-1, 0, 1]])
        tilt = rng.normal(0, 0.10, (n, 1, 3))
        parts = []
        if detail == 2:
            inner = p + (p.mean(1, keepdims=True) - p) * (0.13, 0, 0.24)
            back = p + (0, 0.045, 0)
            normal = unit(np.array([0, -1, 0.05]) + 0.22 * round_ + tilt)
            corners = np.concatenate([inner, back], 1).reshape(-1, 3)
            normals = np.concatenate([normal, unit(np.array([0, -0.55, 0.0]) + 0.8 * round_ + tilt)], 1).reshape(-1, 3)
            shift = np.repeat(self.part.uniform(4, 9, (n, 1, 2)), 8, 1).reshape(-1, 2)
            uv = np.column_stack([corners[:, 0], -corners[:, 2]]) / 1.1 + shift
            uv = np.clip(uv, 0, 15.9)
            t = np.array([[0, 1, 2], [0, 2, 3], *(q for i in range(4) for q in ([4 + i, 4 + (i + 1) % 4, (i + 1) % 4], [4 + i, (i + 1) % 4, i]))])
            shade = np.concatenate([sees, sees * 0.62], 1).reshape(-1, 1)
            parts.append(shape(corners, uv, normals, shade, np.repeat(colour, 8, 0), self.rock, 1, (np.arange(n)[:, None, None] * 8 + t).reshape(-1, 3)))
        else:
            parts.append(self.patches(p, colour, sees * 0.97, self.rock, unit(np.array([0, -1, 0.05]) + 0.28 * round_ + tilt), 1.1))
        # Behind them it is dark.
        steps = np.linspace(x[0], x[1], 9)
        for a, b in zip(steps[:-1], steps[1:]):
            if hole and b > hole[0] and a < hole[1]:
                a, b = (a, hole[0]) if a < hole[0] else (hole[1], b)
                if b <= a or b - a > 2:
                    continue
            za, zb = top(np.array([a, b])) + 0.01
            y = lambda q, z: face(np.array(q), np.array(z)) + 0.035
            parts.append(self.face([(a, y(a, FOOT), FOOT), (b, y(b, FOOT), FOOT), (b, y(b, zb), zb), (a, y(a, za), za)], self.dry, self.stone * 0.55, sees=0.42))
        if coping:
            self.k.dice(int(1000 * abs(x[0])) + 7 + self.coped)
            parts += self.coping(x, top, face, detail, hole, bare)
        return parts

    def coping(self, x, top, face, detail, hole=None, bare=None):
        """Flat slabs on top, each laid by hand, with some that are missing or stand on edge."""
        rng, out = self.k.rng, []
        at = x[0]
        while at < x[1] - 0.05:
            wide = min(rng.uniform(0.24, 0.62), x[1] + 0.03 - at)
            a, b, at = at + 0.008, at + wide - 0.008, at + wide
            if any(gap and gap[0] - 0.1 < (a + b) / 2 < gap[1] + 0.1 for gap in (hole, bare)):
                continue
            high, back = rng.uniform(0.08, 0.17), rng.uniform(0.47, 0.60)
            za, zb = top(np.array([a, b])) + rng.uniform(-0.015, 0.015, 2)
            y0 = float(face(np.array((a + b) / 2), np.array(za))) - rng.uniform(0.02, 0.10)
            turn = rng.uniform(-0.05, 0.05)
            c = np.array([(a, y0 - turn, za), (b, y0 + turn, zb), (b, y0 + back + turn, zb), (a, y0 + back - turn, za)])
            d = c + (0, 0, high) + rng.uniform(-0.028, 0.028, (4, 3))
            faces = [(c[0], c[1], d[1], d[0]), (d[0], d[1], d[2], d[3])]
            shade = [0.86, 0.98]
            if detail:
                faces += [(c[1], c[2], d[2], d[1]), (c[2], c[3], d[3], d[2]), (c[3], c[0], d[0], d[3])]
                shade += [0.8, 0.8, 0.8]
            if detail == 2:
                faces.append((c[3], c[2], c[1], c[0]))
                shade.append(0.35)
            colour = self.hues(1) * 1.08
            green = rng.random() ** 2 * 0.7
            colour = colour * (1 - green) + np.array(self.k.colour("moss", 0.95)) * green
            out.append(self.patches(faces, np.repeat(colour, len(faces), 0), np.array(shade), self.rock, size=1.2))
        return out

    def loose(self, places, detail):
        """Fallen stones: x, y, z, size."""
        out, rng = [], self.k.rng
        for x, y, z, size in places:
            w, d, h = size * rng.uniform(0.8, 1.4), size * rng.uniform(0.7, 1.1), size * rng.uniform(0.4, 0.7)
            q = rng.uniform(0, 3)
            c, s = np.cos(q), np.sin(q)
            ring = np.array([(-w, -d), (w, -d), (w, d), (-w, d)]) / 2 @ np.array([[c, s], [-s, c]])
            low = np.column_stack([ring + (x, y), np.full(4, z - 0.05)])
            high = np.column_stack([ring * 0.84 + (x, y), z + h * rng.uniform(0.8, 1.15, 4)])
            faces = [(low[i], low[(i + 1) % 4], high[(i + 1) % 4], high[i]) for i in range(4)] + [tuple(high)]
            out.append(self.patches(faces, np.repeat(self.hues(1), 5, 0), np.array([0.6] * 4 + [0.9]), self.rock, size=1.0))
        return out

    def card(self, box, at, wide, high, turn=0.0, lean=0.0, sees=0.8, tint=(1, 1, 1), hangs=False):
        """A flat plant. `at` is its foot, or where it hangs from. At `lean` 0 it is upright, and its upper end comes forward by `lean` m."""
        u0, v0, u1, v1 = np.array(box) / SIDE + np.array((3, 3, -3, -1)) / SIDE
        c, s = np.cos(turn), np.sin(turn)
        across, back = np.array((c, s, 0)) * wide / 2, np.array((s, -c, 0)) * lean
        foot, head = np.array(at, float), np.array(at, float) + back + (0, 0, high)
        if hangs:
            foot, head = np.array(at, float) + back - (0, 0, high), np.array(at, float)
        p = [foot - across, foot + across, head + across, head - across]
        n = unit(np.array((s, -c, 0.9)))
        shade = np.array((0.55, 0.55, 1, 1))[:, None] * sees if not hangs else np.array((0.95, 0.95, 0.8, 0.8))[:, None] * sees
        return shape(p, [[u0, v1], [u1, v1], [u1, v0], [u0, v0]], n, shade, tint, self.leaves, 0, [[0, 1, 2], [0, 2, 3]])

    # ---- Walls

    def path(self, fine, hole=None, x=(-LONG / 2, LONG / 2)):
        """The back of the wall, and the strip of rough grass behind it, which ends below the slope."""
        out, rng = [], self.k.rng
        x = (x[0] - 0.02, x[1] + 0.02)
        spans = [x] if not hole else [(x[0], hole[0]), (hole[1], x[1])]
        for a, b in spans:
            out.append(self.face([(b, DEEP, PATH - 0.3), (a, DEEP, PATH - 0.3), (a, DEEP, HIGH + 0.02), (b, DEEP, HIGH + 0.02)], self.dry, self.stone * 0.85, sees=0.6))
            tint = self.k.colour("blades_dry", 0.62)
            for low, high in (((DEEP, PATH + 0.03), (1.4, PATH - 0.02)), ((1.4, PATH - 0.02), (WIDE_PATH, PATH - 0.1)), ((WIDE_PATH, PATH - 0.1), (WIDE_PATH + 0.7, 0.2))):
                out.append(self.face([(a, *low), (b, *low), (b, *high), (a, *high)], self.k.surface("roof_thatch"), tint, sees=0.85))
            for _ in range(int((b - a) * (2.4 if fine else 1.2))):
                out.append(self.card(GRASS, (rng.uniform(a + 0.3, b - 0.3), rng.uniform(DEEP + 0.15, WIDE_PATH), PATH - 0.06), rng.uniform(0.5, 0.9), rng.uniform(0.3, 0.65), rng.uniform(-0.8, 0.8), 0.1, 0.85))
        return out

    def growth(self, detail, top, face, foot, ivy, cushions, hole=None):
        """What grows at the foot, out of gaps and over the top. The same for all three shapes, but fewer from afar."""
        out, rng = [], self.k.rng
        free = lambda x: not (hole and hole[0] - 0.2 < x < hole[1] + 0.2)
        for i in range(foot):
            x, high, box = rng.uniform(-2.35, 2.35), rng.uniform(0.35, 0.80), GRASS if rng.random() < 0.6 else WEEDS
            turn, shade = rng.uniform(-0.5, 0.5), rng.uniform(0.75, 1.1)
            if free(x) and (detail or i % 3):
                out.append(self.card(box, (x, -0.10 - 0.12 * (i % 3), -0.12), high * rng.uniform(1.0, 1.5), high, turn, 0.1, 0.8, (shade,) * 3))
        for x, wide, high in ivy:
            t = float(top(np.array(x))) + 0.13
            out.append(self.card(IVY, (x, -0.13, t), wide, high, 0, 0.02, 0.95, (0.95, 0.95, 0.95), True))
            out.append(self.card(IVY, (x + 0.3 * wide, -0.17, t - 0.10), wide * 0.7, high * 0.72, 0.12, 0.03, 0.95, (1.1, 1.08, 1.0), True))
            # Over the coping, to the back.
            p = [(x - wide / 2, -0.14, t), (x + wide / 2, -0.14, t), (x + wide / 2, 0.45, t + 0.03), (x - wide / 2, 0.45, t + 0.03)]
            u0, v0, u1, v1 = np.array(IVY) / SIDE
            out.append(shape(p, [[u0 + 0.01, v0 + 0.01], [u1 - 0.01, v0 + 0.01], [u1 - 0.01, v0 + 0.24], [u0 + 0.01, v0 + 0.24]], (0, -0.2, 1), 0.95, (1, 1, 1), self.leaves, 0, [[0, 1, 2], [0, 2, 3]]))
        for x, z, wide in cushions:
            y = float(face(np.array(x), np.array(z)))
            shade = rng.uniform(0.8, 1.15)
            if free(x) and (detail or wide > 0.3):
                out.append(self.card(CUSHION if rng.random() < 0.6 else WEEDS, (x, y - 0.05, z), wide, wide * 0.8, rng.uniform(-0.3, 0.3), 0.10, 0.8, (shade, shade, shade)))
        # Grass that stands on the coping, in the joints.
        for i in range(4):
            x, high = rng.uniform(-2.3, 2.3), rng.uniform(0.18, 0.38)
            if free(x) and (detail or i < 2):
                out.append(self.card(GRASS, (x, rng.uniform(0.0, 0.3), float(top(np.array(x))) + 0.06), high * 1.2, high, rng.uniform(-0.5, 0.5), 0.05, 0.95))
        return out

    def wall(self, detail, seed, wave=0.05, bulge=(), dip=None, foot=9, ivy=(), cushions=5, moss=0.35, hole=None):
        self.k.dice(seed)
        self.coped = seed
        a, b = self.k.rng.uniform(0, 6, 2)

        def top(x):
            # Its ends are as high as those of all the others.
            t = HIGH + wave * (1 - (2 * x / LONG) ** 2) * (np.sin(2.3 * x + a) + 0.6 * np.sin(5.1 * x + b))
            if dip:
                t = t - dip[2] * np.clip(1.35 - np.abs((x - dip[0]) / dip[1]) * 1.35, 0, 1)
            return t

        def face(x, z):
            out_ = 0.085 * np.maximum(z, 0) + 0.02 * np.sin(1.7 * x + a) * (1 - (2 * x / LONG) ** 2)
            for at, up, wide, much in bulge:
                out_ = out_ - much * np.exp(-(((x - at) / wide) ** 2) - ((z - up) / 0.42) ** 2)
            return out_

        out = self.stones((-LONG / 2, LONG / 2), top, face, detail, hole=hole, moss=moss, bare=dip and (dip[0] - 0.75 * dip[1], dip[0] + 0.75 * dip[1]))
        self.k.dice(seed + 500)
        rng = self.k.rng
        gaps = [(rng.uniform(-2.2, 2.2), rng.uniform(0.25, 1.15), rng.uniform(0.16, 0.36)) for _ in range(cushions)]
        out += self.growth(detail, top, face, foot, ivy, gaps, hole)
        out += self.path(detail == 2, hole)
        if dip:
            # What has come down lies before it, and grass grows between.
            self.k.dice(seed + 900)
            many = [(dip[0] + rng.normal(0, 0.6), -abs(rng.normal(0.12, 0.28)) - 0.1, rng.uniform(-0.03, 0.10), rng.uniform(0.14, 0.36)) for _ in range(17)]
            out += self.loose(many, detail)
            out += [self.card(WEEDS, (dip[0] + x, -0.45, -0.1), 0.7, 0.55, 0.2 * x, 0.1) for x in (-0.5, 0.35)]
        return out

    def steps(self, detail):
        """A piece with steps through it, up to the path."""
        hole, rise = (-0.58, 0.58), PATH / 6
        out = self.wall(detail, 77, hole=hole, foot=8, cushions=4)
        self.k.dice(78)
        rng = self.k.rng
        for i in range(6):
            y, z = 0.02 + 0.33 * i, rise * (i + 1)
            front = [(hole[0], y, z - rise - 0.02), (hole[1], y, z - rise - 0.02), (hole[1], y, z), (hole[0], y, z)]
            tread = [(hole[0], y - 0.03, z), (hole[1], y - 0.03, z), (hole[1], y + 0.36, z), (hole[0], y + 0.36, z)]
            colour = self.hues(1) * 1.15
            out.append(self.patches([front, tread], np.repeat(colour, 2, 0), np.array([0.5, 0.85]), self.rock, size=1.6))
        for x, way in ((hole[0], 1), (hole[1], -1)):
            # Its cheeks: the cut through the wall, then lower stones along the steps.
            for y0, y1, z in ((0.0, DEEP + 0.03, HIGH + 0.02), (DEEP + 0.03, 1.95, PATH + 0.14)):
                c = [(x, y0, FOOT), (x, y1, FOOT), (x, y1, z), (x, y0, z)]
                out.append(self.face(c if way > 0 else c[::-1], self.dry, self.stone * 0.9, sees=0.6))
            out += self.box((min(x, x - way * 0.24), max(x, x - way * 0.24)), (DEEP, 1.95), (PATH - 0.2, PATH + 0.14), self.rock, tuple(self.stone * 1.05), sees=0.85)
        out.append(self.card(GRASS, (0.5, -0.05, -0.05), 0.5, 0.35, 0.2, 0.05))
        return out

    def end(self, detail, way):
        """Where a wall runs out: it gets lower towards +x (`way` 1) or -x, and lies in stones there."""
        self.k.dice(91)
        top = lambda x: np.interp(way * x, (-2.5, -1.6, 0.4, 1.9, 2.5), (HIGH, HIGH - 0.03, 0.95, 0.38, 0.05))
        face = lambda x, z: 0.085 * np.maximum(z, 0)
        x = (-LONG / 2, 1.9) if way > 0 else (-1.9, LONG / 2)
        out = self.stones(x, top, face, detail, coping=False)
        self.k.dice(92)
        rng = self.k.rng
        # Its broken top, and its back.
        for a in np.arange(-2.5, 1.7, 0.42):
            a, b = sorted((way * a, way * (a + 0.42)))
            za, zb = top(np.array([a, b])) + rng.uniform(0, 0.05, 2)
            out.append(self.patches([((a, 0.08, za), (b, 0.08, zb), (b, 0.5, zb), (a, 0.5, za)), ((b, 0.5, FOOT), (a, 0.5, FOOT), (a, 0.5, za), (b, 0.5, zb))], self.hues(2), np.array([0.92, 0.6]), self.rock))
        many = [(way * rng.uniform(0.3, 2.7), rng.uniform(-0.45, 0.6), rng.uniform(-0.05, 0.05), rng.uniform(0.16, 0.42)) for _ in range(16)]
        out += self.loose(many, detail)
        out += [self.card(WEEDS if i % 2 else GRASS, (way * (0.4 + 0.42 * i), rng.uniform(-0.4, 0.3), -0.1), rng.uniform(0.7, 1.1), rng.uniform(0.45, 0.8), rng.uniform(-0.6, 0.6), 0.1) for i in range(6)]
        return out

    def stairs(self, detail):
        """3 m of steps up the slope between two rows of vines, which rises by 0.40 for each m to y."""
        self.k.dice(63)
        rng, out = self.k.rng, []
        for i in range(8):
            y, z = 0.375 * i, 0.15 * i
            w0, w1 = -0.48 - rng.uniform(0, 0.10), 0.48 + rng.uniform(0, 0.10)
            c = [(w0, y, z - 0.25), (w1, y, z - 0.25), (w1, y, z + 0.12), (w0, y, z + 0.12)]
            d = [(w0, y, z + 0.12), (w1, y, z + 0.12), (w1, y + 0.40, z + 0.13), (w0, y + 0.40, z + 0.13)]
            e = [[(x, y, z - 0.3), (x, y + 0.4, z - 0.3), (x, y + 0.4, z + 0.13), (x, y, z + 0.12)][:: 1 if x > 0 else -1] for x in (w0, w1)]
            out.append(self.patches([c, d, *e], np.repeat(self.hues(1) * 1.2, 4, 0), np.array([0.6, 0.95, 0.6, 0.6]), self.rock, size=1.4))
            if i % 2 == 0:
                out.append(self.card(GRASS, (rng.choice((-0.62, 0.62)), y + 0.2, z - 0.05), 0.5, rng.uniform(0.25, 0.4), rng.uniform(-0.5, 0.5), 0.05))
        return out

    # ---- The hut

    def pane(self, x, z, y, w, h, wood, shutters):
        """A window in a wall that looks to -y, deep in its frame of stone."""
        white, stone = self.k.colour("wood_white", 0.72), tuple(self.stone * 1.45)
        out = self.box((x - w / 2 - 0.13, x + w / 2 + 0.13), (y - 0.05, y + 0.1), (z + h, z + h + 0.17), self.rock, stone, sees=0.8)
        out += self.box((x - w / 2 - 0.17, x + w / 2 + 0.17), (y - 0.11, y + 0.1), (z - 0.10, z), self.rock, stone, sees=0.85)
        for a, b in ((x - w / 2 - 0.12, x - w / 2), (x + w / 2, x + w / 2 + 0.12)):
            out += self.box((a, b), (y - 0.05, y + 0.1), (z, z + h), self.rock, stone, sees=0.8, top=False)
        out.append(self.face([(x - w / 2, y - 0.012, z), (x + w / 2, y - 0.012, z), (x + w / 2, y - 0.012, z + h), (x - w / 2, y - 0.012, z + h)], self.k.surface("glass"), self.k.colour("glass"), sees=0.7))
        for a, b, c, d in ((x - 0.022, x + 0.022, z, z + h), (x - w / 2, x + w / 2, z + 0.55 * h, z + 0.55 * h + 0.035), (x - w / 2, x - w / 2 + 0.05, z, z + h), (x + w / 2 - 0.05, x + w / 2, z, z + h), (x - w / 2, x + w / 2, z, z + 0.05), (x - w / 2, x + w / 2, z + h - 0.05, z + h)):
            out.append(self.face([(a, y - 0.03, c), (b, y - 0.03, c), (b, y - 0.03, d), (a, y - 0.03, d)], self.planks, white, sees=0.75))
        for side in shutters:
            a, b = sorted((x + side * (w / 2 + 0.05), x + side * (w * 1.04 + 0.05)))
            out += self.box((a, b), (y - 0.10, y - 0.055), (z - 0.03, z + h + 0.03), self.painted, wood, sees=0.85)
            for up in (0.18, 0.75):
                out += self.box((a, b), (y - 0.125, y - 0.10), (z + h * up, z + h * up + 0.07), self.painted, wood, sees=0.8)
        return out

    def sideways(self, parts, x):
        """What was made for a wall that looks to -y at y = 0, on the one that looks to -x (`x` below 0) or +x."""
        out, s = [], 1 if x > 0 else -1
        for c, t in parts:
            c = c.copy()
            for at in (0, 5):
                a, b = c[:, at].copy(), c[:, at + 1].copy()
                c[:, at], c[:, at + 1] = -s * b, s * a
            c[:, 0] += x
            out.append((c, t))
        return out

    def hut(self, fine):
        """5.4 by 4.2 m, set into the slope behind a small terrace. y = 0 is the terrace's edge, and z = 0 its ground."""
        k = self.k
        k.dice(120)
        rng = k.rng
        x, y, eaves, ridge = (-2.7, 2.7), (3.0, 7.2), 2.55, 4.35
        wall = tuple(np.array(k.colour("stone_rubble")) * (1.02, 0.95, 0.86))
        wood, out = k.colour("wood_blue", 0.72), []
        middle = (y[0] + y[1]) / 2
        # Each side in strips, darker at its foot and below the eaves.
        for a, b, side in ((x[0], x[1], "front"), (y[0], y[1], "right"), (x[1], x[0], "back"), (y[1], y[0], "left")):
            at = {"front": lambda u, z: (u, y[0], z), "back": lambda u, z: (u, y[1], z), "right": lambda u, z: (x[1], u, z), "left": lambda u, z: (x[0], u, z)}[side]
            for z0, z1, s0, s1, dark in ((FOOT, 0.35, 0.5, 0.6, 0.78), (0.35, 1.9, 0.6, 0.85, 1.0), (1.9, eaves, 0.85, 0.55, 0.98)):
                out.append(self.face([at(a, z0), at(b, z0), at(b, z1), at(a, z1)], self.rubble, np.array(wall) * dark, sees=np.array([s0, s0, s1, s1])[:, None]))
        # Dressed stones at the corners.
        for cx, sx in ((x[0], -1), (x[1], 1)):
            for cy, sy in ((y[0], -1), (y[1], 1)):
                for i in range(9):
                    long, short = (0.46, 0.26) if i % 2 else (0.26, 0.46)
                    a, b = sorted((cx + sx * 0.025, cx - sx * long)), sorted((cy + sy * 0.025, cy - sy * short))
                    out += self.box(a, b, (0.28 * i + 0.01, 0.28 * i + 0.27), self.rock, tuple(self.hues(1)[0] * 1.25), sees=0.8, top=False)
        out += self.gable(x, y, eaves, ridge, 0.38, self.tiles, k.colour("tile_red_dark", 1.0), 2.3, 0.10, (self.rubble, np.array(wall) * 0.98))
        for i in range(17):
            a = -3.05 + 0.36 * i
            out += self.log((a, middle, ridge + 0.015), (a + 0.38, middle, ridge + 0.03), 0.105, 6, self.tiles, None, k.colour("tile_red_dark", rng.uniform(0.75, 1.05)), sees=0.8)
        # A few tiles that were replaced, and moss below the ridge on the shady side.
        out += self.box((1.35, 1.87), (middle + 0.35, middle + 0.87), (3.3, 5.05), self.rubble, tuple(np.array(wall) * 0.9), sees=0.8)
        out += self.box((1.27, 1.95), (middle + 0.27, middle + 0.95), (5.05, 5.15), self.rock, tuple(self.stone * 1.2))
        # Door, of boards, with a stone above it and a step before it.
        out += self.box((-1.55, -0.57), (y[0] - 0.035, y[0]), (0.12, 2.08), self.painted, wood, sees=0.75)
        for up in (0.45, 1.6):
            out += self.box((-1.55, -0.57), (y[0] - 0.065, y[0] - 0.03), (up, up + 0.11), self.painted, tuple(np.array(wood) * 0.9), sees=0.75)
        out += self.box((-1.75, -0.37), (y[0] - 0.07, y[0] + 0.05), (2.08, 2.32), self.rock, tuple(self.stone * 1.45), sees=0.8)
        for a, b in ((-1.70, -1.55), (-0.57, -0.42)):
            out += self.box((a, b), (y[0] - 0.05, y[0] + 0.05), (0.0, 2.08), self.rock, tuple(self.stone * 1.4), sees=0.75)
        out += self.box((-1.8, -0.32), (y[0] - 0.55, y[0]), (FOOT, 0.13), self.rock, tuple(self.stone * 1.3), sees=0.85)
        out += self.pane(1.15, 0.95, y[0], 0.95, 0.95, wood, (-1, 1))
        for side in (-1, 1):
            out += [(c + np.eye(1, c.shape[1], 1) * middle, t) for c, t in self.sideways(self.pane(0, 1.05, 0, 0.7, 0.85, wood, (-1,)), side * 2.7)]
        # The terrace: a dry wall of its own, with a floor of gravel and grass.
        flat = lambda q: np.full(np.shape(q), -0.02) + 0.03 * np.sin(2 * np.asarray(q))
        for a, b in ((-5.0, 0.0), (0.0, 5.0)):
            out += self.stones((a, b), flat, lambda q, z: 0.09 * (np.asarray(z) + 1.5), 2 if fine else 1, low=-1.75)
        out.append(self.face([(-5, 0.0, -2.4), (5, 0.0, -2.4), (5, 0.08, -1.6), (-5, 0.08, -1.6)], self.dry, self.stone * 0.7, sees=0.5))
        for px, way in ((-5, -1), (5, 1)):
            c = [(px, 0.1, -2.4), (px, 6.5, -2.4), (px, 6.5, 0), (px, 0.1, 0)]
            out.append(self.face(c if way > 0 else c[::-1], self.dry, self.stone * 0.9, sees=0.65))
        out.append(self.face([(-5, 0.3, 0.0), (5, 0.3, 0.0), (5, 7.0, 0.0), (-5, 7.0, 0.0)], self.k.surface("plaster_rough"), self.k.colour("farm_track", 0.9), sees=0.8))
        for i in range(26 if fine else 16):
            a = rng.uniform(-4.8, 4.8)
            out.append(self.card(GRASS, (a, rng.uniform(0.6, 2.7) if abs(a + 1) > 1 else 0.6, -0.04), rng.uniform(0.4, 0.8), rng.uniform(0.2, 0.45), rng.uniform(-0.6, 0.6), 0.08))
        # A bench, and ivy at a corner.
        for a in (0.45, 1.75):
            out += self.box((a, a + 0.14), (y[0] - 0.55, y[0] - 0.15), (-0.05, 0.40), self.rock, tuple(self.stone * 1.2))
        out += self.box((0.3, 2.05), (y[0] - 0.60, y[0] - 0.12), (0.40, 0.46), self.planks, k.colour("planks_grey"))
        out.append(self.card(IVY, (2.3, y[0] - 0.05, 2.5), 1.0, 1.9, 0, 0.02, 0.9, (0.9, 0.9, 0.9), True))
        return out

    # ---- Tools and vehicles

    def crate(self, fine, at, turn, colour):
        """Of thin boards, 0.60 by 0.40 by 0.30 m."""
        out = []
        w, d, h, t = 0.60, 0.40, 0.30, 0.018
        for z in ((0.02, 0.11, 0.20) if fine else (0.02,)):
            high = 0.075 if fine else 0.26
            out += self.box((-w / 2, w / 2), (-d / 2, -d / 2 + t), (z, z + high), self.planks, colour, sees=0.8) + self.box((-w / 2, w / 2), (d / 2 - t, d / 2), (z, z + high), self.planks, colour, sees=0.8)
        for x in (-w / 2, w / 2 - t):
            out += self.box((x, x + t), (-d / 2, d / 2), (0.02, h), self.planks, tuple(np.array(colour) * 0.92), sees=0.8)
        out.append(self.face([(-w / 2, -d / 2, 0.03), (w / 2, -d / 2, 0.03), (w / 2, d / 2, 0.03), (-w / 2, d / 2, 0.03)], self.planks, tuple(np.array(colour) * 0.4), sees=0.45))
        c, s = np.cos(turn), np.sin(turn)
        for corners, _ in out:
            for i in (0, 5):
                x, y = corners[:, i].copy(), corners[:, i + 1].copy()
                corners[:, i], corners[:, i + 1] = c * x - s * y, s * x + c * y
            corners[:, :3] += at
        return out

    def crates(self, fine, seed):
        self.k.dice(seed)
        rng, out = self.k.rng, []
        wood = lambda: tuple(np.array(self.k.colour("planks_raw", rng.uniform(0.5, 0.85))) * (0.94, 1, 1.1))
        columns = ((-0.68, 0, 4), (0, 0.02, 5), (0.69, -0.03, 2)) if seed % 2 else ((-0.35, 0, 2), (0.36, 0.05, 3))
        for x, y, count in columns:
            for i in range(count):
                out += self.crate(fine, (x + rng.normal(0, 0.015), y + rng.normal(0, 0.015), 0.305 * i), rng.normal(0, 0.04), wood())
        out += self.crate(fine, (0.9 if seed % 2 else -1.1, -0.72, 0), 0.5, wood())
        return out

    def wheel(self, at, radius, wide, tyre, rim, fine, spokes=0):
        """Its axle goes along y."""
        out, (x, y, z), sides = [], at, 20 if fine else 12
        q = np.arange(sides) / sides * 2 * np.pi
        ring = lambda r, y_: [(x + r * np.cos(p), y_, z + r * np.sin(p)) for p in q]
        inner = radius * (0.88 if spokes else 0.62)
        for a, b, r in ((y - wide / 2, y + wide / 2, radius),):
            out += self.log((x, a, z), (x, b, z), r, sides, *tyre[:1], None, tyre[1], sees=0.6)
        for y_, way in ((y - wide / 2, -1), (y + wide / 2, 1)):
            o, i = np.array(ring(radius, y_)), np.array(ring(inner, y_ + way * 0.012))
            faces = [(o[j], o[(j + 1) % sides], i[(j + 1) % sides], i[j]) for j in range(sides)]
            out.append(self.patches(faces if way < 0 else [f[::-1] for f in faces], tyre[1], 0.7, tyre[0]))
            if spokes:
                continue
            c = ring(inner, y_ - way * 0.05)
            out.append(self.face(c if way < 0 else c[::-1], rim[0], rim[1], sees=0.7))
            hub = ring(inner * 0.4, y_ - way * 0.005)
            out.append(self.face(hub if way < 0 else hub[::-1], rim[0], tuple(np.array(rim[1]) * 0.55), sees=0.7))
        if spokes:
            # Open: the ring's inside, and the spokes.
            i = [np.array(ring(inner, y_)) for y_ in (y - wide / 2, y + wide / 2)]
            out.append(self.patches([(i[0][j], i[0][(j + 1) % sides], i[1][(j + 1) % sides], i[1][j]) for j in range(sides)], tyre[1], 0.5, tyre[0]))
            for p in np.arange(spokes) / spokes * 2 * np.pi:
                out += self.beam((x, y, z), (x + inner * np.cos(p), y, z + inner * np.sin(p)), 0.04, *rim)
            out += self.log((x, y - 0.09, z), (x, y + 0.09, z), 0.065, 8, rim[0], None, rim[1])
        return out

    def cart(self, fine):
        """A hand cart with two wheels. Its shafts lie on the ground towards +x."""
        self.k.dice(140)
        wood, dark = self.k.colour("planks_grey", 1.05), self.k.colour("planks_grey", 0.8)
        out = []
        tilt = lambda x: 0.50 - 0.13 * x
        for i in range(6):
            y = -0.44 + 0.147 * i
            out += self.beam((-0.85, y + 0.07, tilt(-0.85)), (0.75, y + 0.07, tilt(0.75)), 0.05, self.planks, tuple(np.array(wood) * self.k.rng.uniform(0.8, 1.1)))
        out.append(self.face([(-0.85, -0.45, tilt(-0.85) + 0.02), (0.75, -0.45, tilt(0.75) + 0.02), (0.75, 0.45, tilt(0.75) + 0.02), (-0.85, 0.45, tilt(-0.85) + 0.02)], self.planks, wood))
        for y in (-0.47, 0.47):
            out += self.beam((-0.9, y, tilt(-0.9) - 0.04), (2.35, y * 0.8, 0.06), 0.065, self.planks, dark)
            for up in ((0.12, 0.27) if fine else (0.2,)):
                out += self.beam((-0.85, y, tilt(-0.85) + up), (0.75, y, tilt(0.75) + up), 0.10 if fine else 0.2, self.planks, wood)
            for x in (-0.8, 0, 0.7):
                out += self.beam((x, y * 1.06, tilt(x) - 0.05), (x, y * 1.1, tilt(x) + 0.36), 0.045, self.planks, dark)
            out += self.wheel((-0.15, y * 1.42, 0.43), 0.43, 0.06, (self.iron, self.k.colour("rust_old", 0.9)), (self.planks, dark), fine, 10)
        out += self.log((-0.15, -0.68, 0.43), (-0.15, 0.68, 0.43), 0.03, 6, self.iron, None, self.k.colour("rust_dark"))
        out += self.beam((2.25, -0.40, 0.09), (2.25, 0.40, 0.09), 0.045, self.planks, dark)
        for x, y in ((-0.45, 0), (0.25, 0.02)):
            out += self.crate(fine, (x, y, tilt(x) + 0.03), np.pi / 2, self.k.colour("planks_raw", 0.65))
        return out

    def tractor(self, fine):
        """A narrow one for rows 2.4 m apart: 1.15 m wide, with a roll bar and no cabin. Its nose looks to -x. No make has this one."""
        k = self.k
        k.dice(150)
        paint, dark, cream = k.colour("steel_oxide", 1.25), k.colour("steel_graphite", 0.7), k.colour("steel_white", 0.42)
        black = k.colour("rubber")
        # A bonnet that falls to the front, with chamfered edges, as one ring of corners at each place along x.
        out, rings = [], []
        for x, half, low, high in ((-1.62, 0.23, 0.62, 0.98), (-1.55, 0.27, 0.58, 1.05), (-0.9, 0.29, 0.58, 1.14), (-0.22, 0.31, 0.58, 1.20)):
            rings.append([(x, -half, low), (x, -half, high - 0.10), (x, -half + 0.09, high), (x, half - 0.09, high), (x, half, high - 0.10), (x, half, low)])
        for a, b in zip(rings[:-1], rings[1:]):
            for i in range(5):
                out.append(self.face([a[i], b[i], b[i + 1], a[i + 1]], self.steel, paint, sees=(0.75, 0.9, 0.97, 0.9, 0.75)[i]))
        out.append(self.face([rings[0][i] for i in (0, 5, 4, 3, 2, 1)][::-1], self.steel, paint, sees=0.7))
        out.append(self.face([rings[-1][i] for i in (0, 5, 4, 3, 2, 1)], self.steel, dark, sees=0.6))
        # Grille and lamps, louvres, and a stripe.
        grille = [(-1.632, 0.17, 0.66), (-1.632, -0.17, 0.66), (-1.632, -0.17, 0.88), (-1.632, 0.17, 0.88)]
        out.append(self.face(grille, self.steel, dark, sees=0.6))
        for y in (-0.15, 0.15):
            out += self.log((-1.66, y, 0.93), (-1.60, y, 0.93), 0.05, 8, self.steel, None, cream)
        for side in (-1, 1):
            for i in range(5 if fine else 1):
                a, b = (-1.35 + 0.13 * i, -1.27 + 0.13 * i) if fine else (-1.35, -0.75)
                c = [(a, side * 0.297, 0.72), (b, side * 0.297, 0.72), (b, side * 0.303, 0.92), (a, side * 0.303, 0.92)]
                out.append(self.face(c if side < 0 else c[::-1], self.steel, dark, sees=0.6))
        # Below: axle, engine and gears, dusty and oily.
        out += self.box((-1.45, 0.75), (-0.17, 0.17), (0.36, 0.62), self.steel, dark, sees=0.5)
        out += self.box((-1.33, -1.17), (-0.42, 0.42), (0.30, 0.42), self.steel, dark, sees=0.5)
        out += self.box((-0.25, 0.75), (-0.30, 0.30), (0.45, 0.66), self.steel, dark, sees=0.6)
        earth, rubber = np.array(k.colour("earth", 0.30)), np.array(black) * 1.1
        tyre = (self.rubber, tuple(rubber + 0.5 * earth))
        for side in (-1, 1):
            out += self.wheel((-1.25, side * 0.44, 0.33), 0.33, 0.19, tyre, (self.steel, cream), fine)
            out += self.wheel((0.52, side * 0.45, 0.52), 0.52, 0.26, tyre, (self.steel, cream), fine)
            if fine:
                for wx, r, n, w in ((-1.25, 0.33, 14, 0.19), (0.52, 0.52, 18, 0.26)):
                    for i in range(n):
                        q = 2 * np.pi * i / n
                        way = np.array((np.cos(q), 0, np.sin(q)))
                        mid = np.array((wx, side * (0.44 if r < 0.4 else 0.45), r)) + way * (r - 0.004)
                        aside, on = np.array((0, w / 2, 0)), np.array((-np.sin(q), 0, np.cos(q))) * 0.05 * (1 if i % 2 else -1)
                        out += self.beam(mid - aside + on, mid + aside - on, 0.035, *tyre)
            # Mudguards round the rear wheels.
            q = np.radians(np.linspace(15, 165, 7))
            ring = [(0.52 + 0.60 * np.cos(a), 0.52 + 0.60 * np.sin(a)) for a in q]
            y0, y1 = sorted((side * 0.30, side * 0.59))
            for a, b in zip(ring[:-1], ring[1:]):
                top = [(a[0], y0, a[1]), (a[0], y1, a[1]), (b[0], y1, b[1]), (b[0], y0, b[1])]
                out += [self.face(top, self.steel, paint, sees=0.92), self.face([(x, y, z - 0.012) for x, y, z in top[::-1]], self.steel, dark, sees=0.4)]
            out.append(self.face([(p[0], side * 0.30, p[1]) for p in ring][:: -1 if side > 0 else 1], self.steel, tuple(np.array(paint) * 0.9), sees=0.7))
            out.append(self.face([(p[0], side * 0.30, p[1]) for p in ring][:: 1 if side > 0 else -1], self.steel, tuple(np.array(paint) * 0.8), sees=0.5))
        # Seat, wheel, dashboard, floor, exhaust and roll bar.
        out += self.box((-0.22, -0.08), (-0.27, 0.27), (0.62, 1.28), self.steel, dark, sees=0.75)
        out += self.box((-0.12, 0.25), (-0.50, 0.50), (0.44, 0.48), self.steel, dark, sees=0.6)
        out += self.box((0.28, 0.68), (-0.21, 0.21), (0.80, 0.92), self.rubber, tuple(np.array(black) * 1.6), sees=0.85)
        out += self.beam((0.70, 0, 0.9), (0.80, 0, 1.28), 0.10, self.rubber, tuple(np.array(black) * 1.6)) + self.box((0.70, 0.78), (-0.20, 0.20), (0.95, 1.30), self.rubber, tuple(np.array(black) * 1.6), sees=0.85)
        out += self.beam((-0.12, 0, 1.18), (0.12, 0, 1.36), 0.03, self.steel, dark)
        n = 12 if fine else 6
        q = np.arange(n + 1) / n * 2 * np.pi
        rim = [np.array((0.12, 0, 1.36)) + 0.18 * (np.cos(a) * np.array((0, 1, 0)) + np.sin(a) * np.array((0.6, 0, 0.8))) for a in q]
        for a, b in zip(rim[:-1], rim[1:]):
            out += self.beam(a, b, 0.028, self.rubber, black)
        out += self.log((-0.75, 0.36, 0.75), (-0.75, 0.36, 1.55), 0.03, 7, self.iron, None, k.colour("rust_old"))
        for y in (-0.36, 0.36):
            out += self.beam((0.92, y, 0.55), (0.98, y, 2.12), 0.055, self.steel, dark)
        out += self.beam((0.98, -0.39, 2.12), (0.98, 0.39, 2.12), 0.055, self.steel, dark)
        # Three-point linkage with a small platform of boards, and two crates on it.
        out += self.box((0.95, 1.62), (-0.48, 0.48), (0.42, 0.47), self.planks, k.colour("planks_grey", 0.9))
        for y in (-0.24, 0.22):
            out += self.crate(fine, (1.28, y, 0.47), 0.03, k.colour("planks_raw", 0.65))
        return out

    # ---- Names

    def slab(self, number):
        """A dressed stone with a name, 2.4 by 0.6 m, which is let into a wall. Its middle is at 0, its face at y = -0.075."""
        v0, v1 = number / 4 + 0.012, (number + 1) / 4 - 0.012
        w, h, y = 1.2, 0.29, -0.075
        warm = tuple(self.stone * 1.45)
        p = [(-w, y, -h), (w, y, -h), (w, y - 0.0, h), (-w, y, h)]
        out = [shape(p, [[0.005, v1], [0.995, v1], [0.995, v0], [0.005, v0]], (0, -1, 0), 0.86, warm, self.carved, 1, [[0, 1, 2], [0, 2, 3]])]
        for a, b in ((0, 1), (1, 2), (2, 3), (3, 0)):
            q, r = np.array(p[a]), np.array(p[b])
            out.append(self.face([r, q, q + (0, 0.25, 0), r + (0, 0.25, 0)], self.rock, tuple(self.stone * 1.2), sees=0.6 if a == 0 else 0.85))
        return out

    def standing(self, number, detail):
        """The same name on a rough stone that stands by the path, 1.6 m high."""
        self.k.dice(160 + number)
        rng, sides, out = self.k.rng, 10, []
        v0, v1 = number / 4 + 0.03, (number + 1) / 4 - 0.03
        x = np.array([-1.15, -1.22, -1.12, -0.75, 0.1, 0.85, 1.14, 1.2, 1.16]) + rng.normal(0, 0.05, 9)
        z = np.array([-0.5, 0.35, 1.10, 1.44, 1.60, 1.50, 1.12, 0.4, -0.5]) + np.r_[0, rng.normal(0, 0.05, 7), 0]
        front, back = [(a, -0.13, b) for a, b in zip(x, z)], [(a * 0.96, 0.2, b * 0.97) for a, b in zip(x, z)]
        colour = tuple(self.stone * 1.15)
        out += [self.face(front[::-1], self.rock, colour, 1.7, 0.82), self.face(back, self.rock, colour, 1.7, 0.7)]
        for a, b, c, d in zip(front[:-1], front[1:], back[1:], back[:-1]):
            out.append(self.face([b, a, d, c], self.rock, tuple(self.stone * rng.uniform(1.0, 1.25)), sees=0.9))
        p = [(-1.0, -0.137, 0.74), (1.0, -0.137, 0.74), (1.0, -0.137, 1.24), (-1.0, -0.137, 1.24)]
        out.append(shape(p, [[0.02, v1], [0.98, v1], [0.98, v0], [0.02, v0]], (0, -1, 0), 0.85, colour, self.carved, 1, [[0, 1, 2], [0, 2, 3]]))
        out += [self.card(GRASS if i % 2 else WEEDS, (a, -0.25, -0.08), 0.7, rng.uniform(0.3, 0.5), rng.uniform(-0.3, 0.3), 0.08) for i, a in enumerate((-1.0, -0.4, 0.5, 1.05))]
        return out


def letters(words):
    """Triangles of a line in Blender's own font, with capitals 1 high."""
    curve = bpy.data.curves.new("words", "FONT")
    curve.body, curve.resolution_u, curve.space_character, curve.fill_mode = words, 4, 1.12, "FRONT"
    thing = bpy.data.objects.new("words", curve)
    bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    mesh.calc_loop_triangles()
    v, t = np.empty(len(mesh.vertices) * 3, np.float32), np.empty(len(mesh.loop_triangles) * 3, np.int32)
    mesh.vertices.foreach_get("co", v)
    mesh.loop_triangles.foreach_get("vertices", t)
    bpy.data.objects.remove(thing)
    return (v.reshape(-1, 3)[t.reshape(-1, 3)][..., :2] / 0.70).astype(float)


def outside(one):
    """What is solid and round, with all its triangles counterclockwise as its normals have it. `log` turns them the other way."""
    c, t = one
    flat = np.cross(c[t[:, 1], :3] - c[t[:, 0], :3], c[t[:, 2], :3] - c[t[:, 0], :3])
    wrong = ((flat * c[t][:, :, 5:8].sum(1)).sum(-1) < 0) & (c[t[:, 0], 13] > 0)
    return c, np.where(wrong[:, None], t[:, ::-1], t)


def sheared(one, slope):
    """The same shape on land that rises by `slope` along x."""
    c = one[0].copy()
    c[:, 2] += c[:, 0] * slope
    return c, one[1]


def make(k):
    v, kinds = Vineyard(k), {}
    walls = {
        "a": lambda d: v.wall(d, 11, cushions=6),
        "b": lambda d: v.wall(d, 12, wave=0.07, foot=6, cushions=3, moss=0.15, bulge=((1.1, 0.7, 0.8, 0.10),)),
        "c": lambda d: v.wall(d, 13, foot=12, cushions=8, moss=0.6),
        "d": lambda d: v.wall(d, 14, foot=8, cushions=4, moss=0.55, ivy=((-0.9, 1.5, 1.15), (0.5, 1.1, 0.75)), bulge=((-0.8, 0.6, 1.0, 0.07),)),
        "e": lambda d: v.wall(d, 15, foot=7, cushions=4, dip=(0.4, 1.3, 0.62)),
        "steps": v.steps,
        "end_up": lambda d: v.end(d, 1),
        "end_down": lambda d: v.end(d, -1),
    }
    for name, make_one in walls.items():
        # Nobody comes nearer than 8 m to a wall, and the first shape is gone at 6. So it is the middle one, without bevels.
        middle, far = (together(make_one(detail)) for detail in (1, 0))
        for slope in SLOPES[name]:
            for sign in (1, -1) if slope else (1,):
                kinds[f"wall_{name}_{sign * slope:+03d}"] = [sheared(one, sign * slope / 100) for one in (middle, middle, far)]
    three = lambda one: [together(one(d)) for d in (2, 1, 0)]
    kinds["stairs"] = three(v.stairs)
    kinds["hut"] = whole(lambda fine: together(v.hut(fine)))
    for letter, seed in (("a", 131), ("b", 132)):
        kinds["crates_" + letter] = whole(lambda fine: together(v.crates(fine, seed)))
    kinds["cart"], kinds["tractor"] = whole(lambda fine: together(v.cart(fine))), whole(lambda fine: together(v.tractor(fine)))
    for i in range(len(NAMES)):
        slab = together(v.slab(i))
        for slope in (-9, -7, -5, -3, 3, 5, 7, 9):
            kinds[f"slab_{i}_{slope:+03d}"] = [sheared(slab, slope / 100)] * 3
        kinds[f"name_{i}"] = three(lambda d: v.standing(i, d))
    return {name: [one and outside(one) for one in three] for name, three in kinds.items()}
