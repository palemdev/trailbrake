"""What stands in and around fields: hedges, a pasture fence and its gate, bales, a trough, rows of hay, and ripe wheat.

hedge_LOOK_SLOPE    12 m of a hedge that rises by SLOPE hundredths towards its right end: turned round, it falls
hedge_far_LOOK      24 m of it on level land, for more than some 300 m away
fence_SLOPE         10 m of a pasture fence, whose last post is the first one of the next
swath_SLOPE         8 m of raked hay
wheat_SLOPE         4 m square of ripe wheat
gate, bale_, wrapped, wrapped_row, trough
"""
import numpy as np

from lib.files import SIDE
from lib.growing import Growing
from lib.shapes import coded, shape, together, unit
from lib.solids import FOOT, Solids

THREADS = 2
SLOPES = (0, 5, 10, 15, 20)  # of the fence, which one sees from near
COARSE = (0, 9, 18)  # of hedges, hay and wheat
HALF = SIDE // 2
LONG = 12.0  # m of a hedge, and of its picture, which is 3 m high
# For each look: how high, how deep, how even its top is, and how many of its sprays stand out.
LOOKS = {"b": (2.05, 1.9, 0.24, 0.34), "c": (2.05, 1.9, 0.27, 0.38)}
# Both are as high at their ends, so that they go on in each other. Its picture ends at 3 m, and no hedge reaches that.
WAVES = {"b": ((1, 0.9, 2.2), (2, 0.5, 0.3), (5, 0.35, 1.9), (11, 0.22, 0.7), (17, 0.14, 2.6)), "c": ((1, 0.7, 5.0), (3, 0.6, 1.0), (4, 0.35, 4.0), (9, 0.24, 2.0), (19, 0.13, 0.4))}
HIGHEST = 2.85

light = lambda screen: np.where(screen <= 0.04045, screen / 12.92, ((screen + 0.055) / 1.055) ** 2.4)


def leaning(one, slope):
    """The same on a slope: each upright stays upright."""
    c = one[0].copy()
    c[:, 2] += c[:, 0] * slope / 100
    return c, one[1]


class Fields(Solids):
    def __init__(self, k):
        super().__init__(k)
        self.g = Growing(k)
        k.dice(21)
        self.paint_sheet()

    # ---- The sheet with leaves, ears and the end of a bale, a quarter each

    def paint_sheet(self):
        k = self.k
        single = k.scan("tree_small_02", "tree_small_02_leaves")
        sprays, _ = self.g.sprays_of("tree_small_02", [f"tree_small_02_leaves_{c}_LOD1" for c in "abcd"], single)
        sheet = np.zeros((SIDE, SIDE, 4), np.float32)
        sheet[:HALF] = k.sheets[sprays - 60][:HALF]
        sheet[HALF:, :HALF] = self.ears()
        sheet[HALF:, HALF:] = self.end_of_bale()
        self.sheet = k.add_sheet(sheet[..., :3], sheet[..., 3:])
        self.whole = k.sheets[-1]

    def ears(self):
        """A stand of wheat, 1.1 m wide and as high: painted stalks, with ears of a scan at the top."""
        k = self.k
        seen, solid = k.pixels("Foliage002", "Foliage002_2K-JPG_Color.jpg"), k.pixels("Foliage002", "Foliage002_2K-JPG_Opacity.jpg")
        step = len(seen) // 1024
        seen, solid = seen[::step, ::step, :3], solid[::step, ::step, :1]
        out = np.zeros((HALF, HALF, 4), np.float32)
        plants = [(110, 215), (400, 465), (625, 700), (855, 920)]

        def lay(high, x0, c, a):
            # What goes out at one end comes in at the other, so that no gap is between two pictures.
            rows, x = slice(HALF - high, HALF - high + len(c)), (np.arange(c.shape[1]) + x0) % HALF
            part = out[rows, x]
            out[rows, x] = np.concatenate([part[..., :3] * (1 - a) + c * a, np.maximum(part[..., 3:], a)], -1)

        # Straw so close that it stays a wall from afar, dark between the stalks and at the foot, and short ears above it.
        for i in range(420):
            back = i / 420
            high = int(HALF * k.rng.uniform(0.66, 0.86))
            shade = k.rng.uniform(0.45, 1.35) * (0.40 + 0.60 * back)
            wide = k.rng.integers(2, 6)
            down = np.linspace(1.15, 0.40, high)[:, None, None]
            lay(high, k.rng.integers(HALF), coded(np.array([0.30, 0.23, 0.12]) * shade * down * np.ones((high, wide, 1))).astype(np.float32), np.ones((high, wide, 1), np.float32))
            if i % 3 == 0:
                left, right = plants[k.rng.integers(4)]
                tall, broad = int(HALF * k.rng.uniform(0.13, 0.19)), k.rng.integers(13, 20)
                at = np.ix_(np.linspace(150, 520, tall).astype(int), np.linspace(left, right, broad).astype(int))
                c = light(seen[at]).mean(-1, keepdims=True)
                c = coded(c * np.array([1.25, 0.96, 0.50]) * shade * 1.5)
                lay(min(HALF, high + tall - 14), k.rng.integers(HALF), c, np.clip(solid[at] * 1.8, 0, 1))
        empty = out[..., 3:] < 0.05
        out[..., :3] = np.where(empty, out[..., :3].sum((0, 1)) / max((~empty).sum(), 1), out[..., :3])
        return out

    def end_of_bale(self):
        """Hay wound up, on a round picture."""
        k = self.k
        straw = k.seen(k.surface("roof_thatch"))[..., :3]
        at = (np.arange(HALF) + 0.5) / HALF * 2 - 1
        x, y = np.meshgrid(at, at)
        r, q = np.hypot(x, y), np.arctan2(y, x)
        turn = r * 9 + q / (2 * np.pi) + 0.30 * np.sin(2 * q + 4 * r) + 0.16 * np.sin(5 * q - 9 * r) + 0.10 * np.sin(11 * q + 23 * r)
        # The straws lie along the turns.
        u, v = ((q / np.pi * 0.5 + 0.5) * 3 * SIDE).astype(int) % SIDE, (turn * 115).astype(int) % SIDE
        c = straw[u, v] * (0.90 + 0.13 * np.abs(np.sin(turn * np.pi)))[..., None] * np.clip(0.78 + 0.35 * r, 0, 1)[..., None]
        return np.dstack([np.clip(c, 0, 1), np.clip((0.985 - r) * 60, 0, 1)]).astype(np.float32)

    def paint(self, name, part, times=1.0):
        """What brings a part of the sheet to a colour of colours.txt. `part` is left, top, right and bottom from 0 to 1."""
        x0, y0, x1, y1 = (int(p * SIDE) for p in part)
        seen = self.whole[y0:y1, x0:x1]
        mean = light(seen[..., :3])[seen[..., 3] > 0.5].mean(0)
        return np.array(self.k.colour(name, times)) * 0.2 / mean

    # ---- Hedges

    def outline(self, look, x):
        """How high and how deep it is along its length. It is the same at both ends, so that pieces go on in each other."""
        tall, deep, uneven, _ = LOOKS[look]
        q = x / LONG * 2 * np.pi
        wave = sum(much * np.sin(n * q + at) for n, much, at in WAVES[look])
        start = sum(much * np.sin(n * np.pi + at) for n, much, at in WAVES[look])
        high, bend = tall * (1 + uneven * (wave - start)), HIGHEST - 0.7
        high = np.where(high > bend, bend + 0.7 * np.tanh((high - bend) / 0.7), high)
        return high, deep * (1 + 0.6 * uneven * np.sin(3 * q + 0.5))

    def sprays(self, look, count, size, colour, out_by=0.0):
        """Leaves all over its sides and top, a few standing out."""
        k, out = self.k, []
        apart = LOOKS[look][3]
        for _ in range(count):
            x = k.rng.uniform(-LONG / 2, LONG / 2)
            tall, deep = self.outline(look, x)
            # From the foot in front over the top to the foot behind.
            way = k.rng.uniform(0, 1)
            side = 2 * tall / (2 * tall + deep)
            if way < side:
                z = tall * way / side * 1.0
                front = -1 if k.rng.random() < 0.5 else 1
                at, n = np.array([x, front * deep / 2 * (1 - 0.25 * (z / tall) ** 4), z]), np.array([0, front, 0.35])
            else:
                at, n = np.array([x, k.rng.uniform(-0.42, 0.42) * deep, tall]), np.array([0, 0, 1.0])
            n = unit(n + k.rng.normal(0, 0.45, 3))
            if k.rng.random() < apart:
                at = at + n * k.rng.uniform(0.05, 0.38)
            at = at + n * out_by
            half = 0.5 * size * k.rng.uniform(0.7, 1.3)
            across = unit(np.cross(n, k.rng.normal(0, 1, 3)))
            ahead = np.cross(n, across)
            left = 0.5 * k.rng.integers(2)
            p = at + half * np.array([-across - ahead, across - ahead, across + ahead, -across + ahead])
            p[:, 2] = np.maximum(p[:, 2], -0.1)
            uv = np.array([left, 0]) + 0.5 * np.array([[0.02, 0.98], [0.98, 0.98], [0.98, 0.02], [0.02, 0.02]])
            sees = np.clip(0.32 + 0.60 * at[2] / tall, 0, 0.98)
            out.append(shape(p, uv, unit(0.35 * n + unit(np.array([0, at[1] * 1.6, 0.4 + at[2] / tall]))), sees, colour * k.rng.uniform(0.78, 1.22) * (k.rng.uniform(0.92, 1.12), 1, 1), self.sheet, 0, [[0, 1, 2], [0, 2, 3]]))
        return out

    def body(self, look, sheet, colour, parts=6, long=LONG, repeat=1):
        """Its two sides and top as pictures. The rows of the sheet are the looks, and the last one is the top."""
        row = list(LOOKS).index(look)
        out = []
        x = np.linspace(-long / 2, long / 2, parts * repeat + 1)
        deep = LOOKS[look][1]
        for a, b in zip(x[:-1], x[1:]):
            u0 = ((a + long / 2) / LONG) % 1
            u1 = u0 + (b - a) / LONG
            ua, ub = 0.002 + 0.996 * u0, 0.002 + 0.996 * u1
            for sign in (-1, 1):
                # Upright, and then leaning towards the other side, so that from the side there is one edge and not two.
                y0, y1, z0 = sign * deep * 0.48, sign * deep * 0.08, 0.60 * LOOKS[look][0]
                c = [(a, y0, 0), (b, y0, 0), (b, y0, z0), (a, y0, z0), (b, y1, 3), (a, y1, 3)]
                v = [(row + 1 - z / 3 * 0.99 - 0.005) / 4 for _, _, z in c]
                uv = [(q, w) for q, w in zip((ua, ub, ub, ua, ub, ua), v)]
                n = unit(np.array([(0, sign, 0.35)] * 2 + [(0, sign * 0.6, 0.8)] * 2 + [(0, sign * 0.15, 1)] * 2, float))
                t = np.array([[0, 1, 2], [0, 2, 3], [3, 2, 4], [3, 4, 5]])
                out.append(shape(c, uv, n, np.array([0.72, 0.72, 0.9, 0.9, 1, 1])[:, None], colour, sheet, 1, t if sign < 0 else t[:, ::-1]))
            tall = self.outline(look, np.array([a, b]))[0] * 0.72
            c = [(a, -deep * 0.36, tall[0]), (b, -deep * 0.36, tall[1]), (b, deep * 0.36, tall[1]), (a, deep * 0.36, tall[0])]
            out.append(shape(c, [(ua, 0.985), (ub, 0.985), (ub, 0.765), (ua, 0.765)], (0, 0, 1), 0.95, colour, sheet, 1, [[0, 1, 2], [0, 2, 3]]))
        # Its two ends, a piece of the same picture.
        for sign in (-1, 1):
            c = [(sign * long / 2 * 0.985, y, z) for y, z in ((-deep * 0.5, 0), (deep * 0.5, 0), (deep * 0.34, LOOKS[look][0] * 0.95), (-deep * 0.34, LOOKS[look][0] * 0.95))]
            v0, v1 = row / 4 + 0.249, (row + 1 - LOOKS[look][0] * 0.8 / 3) / 4
            uv = [(0.3, v0), (0.3 + deep / LONG, v0), (0.3 + deep / LONG, v1), (0.3, v1)]
            out.append(shape(c, uv, (sign, 0, 0.3), np.array([0.4, 0.4, 0.6, 0.6])[:, None], np.array(colour) * 0.72, sheet, 1, [[0, 1, 2], [0, 2, 3]] if sign > 0 else [[0, 2, 1], [0, 3, 2]]))
        return out

    def ends(self, look, count, size, colour):
        """Leaves around its two ends, which would be cut straight."""
        k, out = self.k, []
        for c, t in self.sprays(look, count, size, colour):
            c = c.copy()
            middle = c[:, 0].mean()
            c[:, 0] += np.sign(middle) * LONG / 2 - middle + k.rng.uniform(-0.15, 0.2) * np.sign(middle)
            c[:, 1] *= 0.8
            out.append((c, t))
        return out

    def hedges(self):
        k, kinds = self.k, {}
        colour = self.paint("hedge", (0, 0, 1, 0.5), 1.15)
        dark = self.k.surface("bark")
        near, picture = {}, np.zeros((SIDE, SIDE, 4), np.float32)
        quarter = SIDE // 4
        for row, look in enumerate(LOOKS):
            # Behind the leaves it is dark, and one sees through nowhere.
            deep = LOOKS[look][1]
            core, x = [], np.linspace(-LONG / 2, LONG / 2, 13)
            high, y = self.outline(look, x)[0] * 0.80, deep * 0.28
            for a, b, za, zb in zip(x[:-1], x[1:], high[:-1], high[1:]):
                for c in ([(a, -y, -0.3), (b, -y, -0.3), (b, -y, zb), (a, -y, za)], [(b, y, -0.3), (a, y, -0.3), (a, y, za), (b, y, zb)], [(a, -y, za), (b, -y, zb), (b, y, zb), (a, y, za)]):
                    core.append(self.face(c, dark, k.colour("hedge", 0.55), sees=0.45))
            near[look] = (core, self.sprays(look, 480, 0.60, colour) + self.ends(look, 30, 0.5, colour))
            # For the picture, it goes on at its ends.
            thick = together(core + self.sprays(look, 7000, 0.36, colour) + self.sprays(look, 1200, 0.30, colour, 0.06))
            whole = together([thick] + [(np.concatenate([thick[0][:, :1] + by, thick[0][:, 1:]], 1), thick[1]) for by in (-LONG, LONG)])
            thing, camera = k.set_up(whole, "hedge" + look)
            picture[row * quarter : (row + 1) * quarter] = k.shot(camera, (0, -100, 1.5), (np.pi / 2, 0, 0), LONG, SIDE, quarter)
            if look == "b":
                picture[3 * quarter :] = k.shot(camera, (0, 0, 60), (0, 0, 0), LONG, SIDE, quarter)
            k.remove(thing)
        far = k.as_sheet(picture, 1.15)
        self.whole_far = k.sheets[-1]
        for look in LOOKS:
            core, leaves = near[look]
            middle = together(core + self.sprays(look, 190, 0.95, colour) + self.ends(look, 14, 0.7, colour))
            fine, plain = together(core + leaves), self.body(look, far, (1.08, 1.08, 1.08))
            distant = together(plain + self.sprays(look, 34, 0.85, colour * 0.95) + self.sprays(look, 26, 1.0, colour, 0.22) + self.ends(look, 8, 0.8, colour * 0.92))
            for slope in COARSE:
                kinds[f"hedge_{look}_{slope}"] = [leaning(one, slope) for one in (fine, middle, distant)]
            if look == "b":
                kinds["hedge_far_" + look] = [together(self.body(look, far, (1.08, 1.08, 1.08), 2, 2 * LONG, 2))] * 3
        return kinds

    # ---- Fence and gate

    def fence(self, fine, slope):
        k = self.k
        wood, grey = k.surface("planks_grey"), np.array(k.colour("planks_grey"))
        out = []
        for i in range(4):
            x = -5 + 2.5 * i
            z, lean = x * slope / 100, k.rng.normal(0, 0.02, 2) if fine else (0, 0)
            top = z + 1.22 + (k.rng.uniform(-0.04, 0.04) if fine else 0)
            out += self.log((x, 0.03, z - 0.6), (x + lean[0], 0.03 + lean[1], top), 0.06, 7 if fine else 4, wood, colour=grey * 0.85, sees=0.75)
            if fine:
                out.append(self.face([(x - 0.05, -0.02, top), (x + 0.05, -0.02, top), (x + 0.05, 0.08, top), (x - 0.05, 0.08, top)], wood, grey * 1.2, sees=0.95))
        n = 4 if fine else 1
        for h in (0.42, 0.78, 1.10):
            for i in range(n):
                a, b = -5 + 10 / n * i - 0.06, -5 + 10 / n * (i + 1) + 0.06
                j = k.rng.normal(0, 0.018, 2) if fine else (0, 0)
                za, zb = h + a * slope / 100 + j[0], h + b * slope / 100 + j[1]
                y0, y1 = -0.075, -0.03
                tint = grey * (k.rng.uniform(0.85, 1.15) if fine else 1)
                # A split rail, 11 cm high: its front, back, top and, from near, its underside.
                out.append(self.lying([(a, y0, za - 0.055), (b, y0, zb - 0.055), (b, y0, zb + 0.055), (a, y0, za + 0.055)], wood, tint, 0.85))
                out.append(self.lying([(b, y1, zb - 0.055), (a, y1, za - 0.055), (a, y1, za + 0.055), (b, y1, zb + 0.055)], wood, tint * 0.9, 0.8))
                if fine:
                    out.append(self.lying([(a, y0, za + 0.055), (b, y0, zb + 0.055), (b, y1, zb + 0.055), (a, y1, za + 0.055)], wood, tint * 1.1, 0.95))
        return together(out)

    def lying(self, c, sheet, colour, sees):
        """A long face whose grain goes along it, unlike `face`."""
        c, wide = np.asarray(c, float), self.k.wide(sheet)
        along = np.linalg.norm(c - c[0], axis=1)
        shift = self.k.rng.uniform(0, 1)
        uv = np.column_stack([np.array([0, 0, 1, 1]) * np.linalg.norm(c[3] - c[0]) / wide + shift, [0, along[1] / wide, along[1] / wide, 0]])
        return shape(c, uv, unit(np.cross(c[1] - c[0], c[3] - c[0])), sees, colour, sheet, 1, [[0, 1, 2], [0, 2, 3]])

    def gate(self, fine):
        k = self.k
        wood, grey = k.surface("planks_grey"), np.array(k.colour("planks_grey"))
        out = []
        for x in (-2.05, 2.05):
            out += self.log((x, 0, FOOT), (x, 0, 1.45), 0.11, 8 if fine else 5, wood, colour=grey * 0.8)
        for z in (0.32, 0.55, 0.80, 1.08, 1.32) if fine else (0.38, 0.75, 1.25):
            out += self.box((-1.9, 1.9), (-0.04, 0.0), (z - 0.05, z + 0.05), wood, grey * k.rng.uniform(0.95, 1.2), sees=0.85)
        for x in (-1.85, 0, 1.85) if fine else (-1.85, 1.85):
            out += self.box((x - 0.05, x + 0.05), (-0.08, -0.04), (0.2, 1.4), wood, grey, sees=0.85)
        out += self.beam((-1.85, -0.06, 0.28), (1.8, -0.06, 1.30), 0.08, wood, grey)
        return together(out)

    # ---- Bales and hay

    def bale(self, seed, straw, wrap=None, tall=1.32, wide=1.22):
        """A round bale on its side, its axis along x, near, middle and far. `wrap` is a sheet and a colour of plastic around it."""
        k, r = self.k, tall / 2
        thatch = k.surface("roof_thatch")
        out = []
        for sides, rings in ((24, 5), (14, 3), (9, 2)):
            k.dice(seed)
            q = np.arange(sides + 1) / sides * 2 * np.pi
            x = np.linspace(-wide / 2, wide / 2, rings)
            rough = 1 + (0.012 if rings > 2 else 0) * k.rng.standard_normal((rings, sides + 1))
            rough[:, -1] = rough[:, 0]
            rr = r * (1 - (0.05 if rings > 2 else 0) * (np.abs(x) / (wide / 2)) ** 4)[:, None] * rough
            y, z = np.cos(q) * rr, np.maximum(np.sin(q) * rr, -0.93 * r) + 0.91 * r
            p = np.stack([np.broadcast_to(x[:, None], y.shape), y, z], -1).reshape(-1, 3)
            n = np.stack([np.zeros_like(y), np.broadcast_to(np.cos(q), y.shape), np.broadcast_to(np.sin(q), y.shape)], -1).reshape(-1, 3)
            sheet, colour = wrap or (thatch, straw)
            size = k.wide(sheet)
            # The straws go round it.
            uv = np.stack([np.broadcast_to((x[:, None] + wide / 2) / size, y.shape), np.broadcast_to(np.round(2 * np.pi * r / size) * q / (2 * np.pi), y.shape)], -1).reshape(-1, 2)
            sees = np.clip(0.62 + 0.36 * n[:, 2:3], 0.25, 0.98)
            m, t = sides + 1, []
            for i in range(rings - 1):
                for j in range(sides):
                    a = i * m + j
                    t += [[a, a + m, a + m + 1], [a, a + m + 1, a + 1]]
            t = np.array(t)
            # Outwards, whichever way they turned out.
            if (np.cross(p[t[0, 1]] - p[t[0, 0]], p[t[0, 2]] - p[t[0, 0]]) @ n[t[0, 0]]) < 0:
                t = t[:, ::-1]
            out.append([shape(p, uv, n, sees, colour, sheet, 1, t)])
            for sign in (-1, 1):
                ring = p[(0 if sign < 0 else rings - 1) * m :][: sides]
                middle = np.array([sign * wide / 2, 0, 0.91 * r])
                c = np.concatenate([[middle + (sign * 0.03, 0, 0)], ring])
                if wrap:
                    flat, end, tint = np.column_stack([c[:, 1], c[:, 2]]) / size + 1, sheet, np.array(colour) * 0.95
                else:
                    flat = 0.75 + 0.245 * np.column_stack([c[:, 1], -(c[:, 2] - 0.91 * r)]) / r
                    end, tint = self.sheet, self.paint("hay_old", (0.55, 0.55, 0.95, 0.95), 1.1)
                fan = np.array([[0, 1 + i, 1 + (i + 1) % sides] for i in range(sides)])
                out[-1].append(shape(c, flat, (sign, 0, 0), np.clip(0.55 + 0.30 * c[:, 2:3], 0.4, 0.95), tint, end, 1, fan if sign > 0 else fan[:, ::-1]))
            out[-1] = together(out[-1])
        return out

    def wrapped_row(self, one, count=7):
        """Side by side, as they were set down, ends to the track."""
        out = []
        for three in one:
            parts = []
            for i in range(count):
                self.k.dice(400 + i)
                c = three[0].copy()
                turn = np.pi / 2 + self.k.rng.normal(0, 0.05)
                s, t = np.sin(turn), np.cos(turn)
                for at in (0, 5):
                    x, y = three[0][:, at], three[0][:, at + 1]
                    c[:, at], c[:, at + 1] = x * t - y * s, x * s + y * t
                c[:, 0] += (i - (count - 1) / 2) * 1.36
                c[:, 1] += self.k.rng.normal(0, 0.08)
                c[:, 9:12] *= self.k.rng.uniform(0.86, 1.1)
                parts.append((c, three[1]))
            out.append(together(parts))
        return out

    def swath(self, slope):
        """Raked hay, 8 m long and 30 cm high."""
        k, thatch, hay = self.k, self.k.surface("roof_thatch"), self.k.colour("straw", 0.85)
        out = []
        for parts in (16, 6, 2):
            k.dice(60)
            x = np.linspace(-4, 4, parts + 1)
            y = np.array([-0.75, -0.38, 0.0, 0.40, 0.75])
            z = np.array([-0.04, 0.20, 0.30, 0.19, -0.04])[None] * (1 + 0.25 * np.sin(x * 2.1)[:, None]) + 0.02 * k.rng.standard_normal((parts + 1, 5))
            yy = y[None] * (1 + 0.14 * np.sin(x * 1.57 + 1)[:, None])
            p = np.stack([np.broadcast_to(x[:, None], yy.shape), yy, z], -1)
            n = unit(np.stack([0 * yy, yy * 1.4, 0.6 + 0 * yy], -1))
            t = [[a, a + 5, a + 6] for i in range(parts) for a in range(i * 5, i * 5 + 4)] + [[a, a + 6, a + 1] for i in range(parts) for a in range(i * 5, i * 5 + 4)]
            uv = np.stack([p[..., 0] / 1.5 + 3, yy / 1.5 + 1], -1)
            out.append(leaning(shape(p.reshape(-1, 3), uv.reshape(-1, 2), n.reshape(-1, 3), 0.85, hay, thatch, 1, t), slope))
        return out

    def trough(self, fine):
        """Galvanised, 2.2 m long, on two blocks."""
        k = self.k
        steel, grey = k.surface("steel_painted"), k.colour("galvanised", 0.9)
        stone, pale = k.surface("concrete_stained"), k.colour("concrete_old")
        x, y, z = (-1.1, 1.1), (-0.33, 0.33), (0.18, 0.70)
        out = self.box(x, y, z, steel, grey, top=False)
        out.append(self.face([(x[0], y[0], 0.63), (x[1], y[0], 0.63), (x[1], y[1], 0.63), (x[0], y[1], 0.63)], k.surface("glass"), k.colour("glass"), sees=0.9))
        for at in (-0.75, 0.75):
            out += self.box((at - 0.14, at + 0.14), (-0.36, 0.36), (FOOT, 0.18), stone, pale)
        if fine:
            for a, b in ((x[0] - 0.02, x[0] + 0.03), (x[1] - 0.03, x[1] + 0.02)):
                out += self.box((a, b), (y[0] - 0.02, y[1] + 0.02), (z[1] - 0.03, z[1] + 0.02), steel, grey)
            for a, b in ((y[0] - 0.02, y[0] + 0.03), (y[1] - 0.03, y[1] + 0.02)):
                out += self.box(x, (a, b), (z[1] - 0.03, z[1] + 0.02), steel, grey)
            # The box of its float, and the pipe.
            out += self.box((0.72, 1.08), (-0.30, 0.30), (0.62, 0.78), steel, k.colour("galvanised", 0.75))
            out += self.log((1.2, 0.1, FOOT), (1.2, 0.1, 0.8), 0.025, 6, k.surface("rust"), colour=k.colour("rust_old"))
        return together(out)

    # ---- Wheat, 4 m square, for the first metres of a field that one sees from the road

    def wheat(self, seed):
        k = self.k
        out = []
        tint = self.paint("straw", (0, 0.5, 0.5, 1), 0.95)
        for rows, tall in ((11, 0.86), (6, 0.88), (3, 0.90)):
            k.dice(seed)
            parts = []
            for way in (0, 1):
                for i in range(rows):
                    at = -2 + 4 * (i + 0.5) / rows + k.rng.uniform(-0.08, 0.08)
                    for half in range(2 if rows > 3 else 1):
                        a, b = (-2.05 + 2.05 * half, 2.05 * half) if rows > 3 else (-2.05, 2.05)
                        high, lean = tall * k.rng.uniform(0.92, 1.06), k.rng.normal(0, 0.04)
                        p = np.array([(a, at, -0.05), (b, at, -0.05), (b, at + lean, high), (a, at + lean, high)])
                        if way:
                            p = p[:, [1, 0, 2]]
                        # Its picture is about 1.1 m wide, and goes there and back.
                        u = (0.004, 0.496) if k.rng.random() < 0.5 else (0.496, 0.004)
                        uv = [(u[0], 0.996), (u[1], 0.996), (u[1], 0.505), (u[0], 0.505)]
                        n = unit(np.array([[0, 0, 1.0], [0, 0, 1], [0, 0, 1], [0, 0, 1]]) + k.rng.normal(0, 0.03, 3))
                        parts.append(shape(p, uv, n, np.array([0.25, 0.25, 0.98, 0.98])[:, None], tint * k.rng.uniform(0.95, 1.05), self.sheet, 0, [[0, 1, 2], [0, 2, 3]]))
            out.append(together(parts))
        return out


def make(k):
    f = Fields(k)
    kinds = f.hedges()
    k.dice(31)
    for slope in SLOPES:
        kinds[f"fence_{slope}"] = [f.fence(True, slope), one := f.fence(False, slope), one]
    for slope in COARSE:
        kinds[f"swath_{slope}"] = f.swath(slope)
    kinds["gate"] = [f.gate(True), one := f.gate(False), one]
    for letter, seed, colour in (("a", 201, "straw"), ("b", 202, "hay_old")):
        kinds["bale_" + letter] = f.bale(seed, k.colour(colour, 0.95))
    wrapped = f.bale(204, None, (k.surface("plastic_worn"), k.colour("paint_sage", 0.55)))
    kinds["wrapped"], kinds["wrapped_row"] = wrapped, f.wrapped_row(wrapped)
    kinds["trough"] = [f.trough(True), one := f.trough(False), one]
    for number, slope in enumerate(COARSE):
        kinds[f"wheat_{slope}"] = [leaning(one, slope) for one in f.wheat(301 + number)]
    print("KIT fields", {name: [len(t[1]) for t in three] for name, three in kinds.items()}, flush=True)
    return kinds
