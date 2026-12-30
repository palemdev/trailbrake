"""The green of a town: limes and planes, clipped hedges, shrubs, beds, climbing roses, window boxes, railings, fences, tree grates.

lime_a to _c, plane_a to _c     street trees, some 13 and 14 m high, with a clear trunk
hedge_low, hedge_high           2 m of it along x, 1.10 and 1.35 m high, 0.8 m deep, its middle at y = 0. hedge_low_1, hedge_high_1: 1 m
shrub_a to _c, bloom_*          round ones, about 1 m high, and in flower        bed_*   2 m of flowers along x, 0.9 m deep
rose_a, rose_b                  on a wall that is at y = 0, which looks to -y; 2 m wide, up to 3.2 m high
box_84_*, box_100_*, box_200_*  window boxes so many cm wide, on a wall at y = 0.25. The window's sill is at z = 0.16, and the box hangs below
railing, picket                 2.2 m of iron on a low wall, and 2.4 m of white wood, along x        pier_stone, pier_white  posts
grate                           1.7 m wide, of iron, round a trunk

Two sheets: what has holes, and what one sees from afar beside the bark of the plane.
"""
import numpy as np

from lib.files import SIDE
from lib.growing import say
from lib.kit import OWN
from lib.shapes import moved, shape, together, unit
from lib.solids import FOOT, Solids, low

THREADS = 4

# Where each picture is on the first sheet: left, top, right, bottom.
CELLS = {"lime_1": (0, 0, 256, 512), "lime_2": (256, 0, 512, 512), "plane_1": (512, 0, 768, 512), "plane_2": (768, 0, 1024, 512), "hedge": (0, 512, 512, 1024),
         "umbel": (512, 512, 768, 768), "rose": (768, 512, 1024, 768), "foliage": (512, 768, 768, 1024), "sprig": (768, 768, 1024, 1024)}
BARK = 256  # so wide is the plane's bark on the second sheet
FAR = (384, 341)  # and each tree beside it
HEDGE_TILE = 1.0  # m


def rect(name, spare=3):
    left, top, right, bottom = CELLS[name]
    return np.array([left + spare, top + spare, right - spare, bottom - spare]) / SIDE


class Green(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(24)
        self.sheet, self.far, self.average = None, None, {}
        self.pictures()

    # ---- The first sheet, made of single leaves

    def pictures(self):
        k = self.k
        leaf = lambda name: k.add_sheet(k.squared(name, f"{name}_2K-JPG_Color.jpg"), k.squared(name, f"{name}_2K-JPG_Opacity.jpg")[..., :1])
        self.ovate, self.round, self.lobed = leaf("LeafSet024"), leaf("LeafSet025"), leaf("LeafSet029")
        self.petals = self.painted_petals()
        whole = np.zeros((SIDE, SIDE, 4), np.float32)
        parts = {
            "lime_1": self.spray(self.ovate, 1.2, 0.115, 128), "lime_2": self.spray(self.ovate, 1.2, 0.115, 128),
            "plane_1": self.spray(self.lobed, 1.2, 0.190, 62), "plane_2": self.spray(self.lobed, 1.2, 0.190, 62),
            "hedge": self.mat(), "umbel": self.umbel(), "rose": self.roses(), "foliage": self.foliage(), "sprig": self.spray(self.ovate, 0.42, 0.066, 52, 0.42)}
        # The size of each in m, along its longer side.
        sizes = {"lime": 1.2, "plan": 1.2, "hedg": HEDGE_TILE, "umbe": 0.13, "rose": 0.34, "foli": 0.34, "spri": 0.42}
        for name, parts_of in parts.items():
            left, top, right, bottom = CELLS[name]
            size = sizes[name[:4]]
            thing, camera = k.set_up(together(parts_of), "cell")
            seen = k.shot(camera, (0, 0, 50), (0, 0, 0), size, right - left, bottom - top)
            k.remove(thing)
            if name == "hedge":
                # No light comes through it.
                seen[..., :3] += (1 - seen[..., 3:]) * np.array([0.010, 0.016, 0.005])
                seen[..., 3] = 1
            alpha = seen[..., 3]
            self.average[name] = np.maximum(seen[..., :3].sum((0, 1)) / alpha.sum(), 1e-4)
            # What is clear gets the average colour, or else the edges would turn dark from afar.
            colour = np.where(alpha[..., None] > 0.02, seen[..., :3] / np.maximum(alpha[..., None], 0.02), self.average[name])
            whole[top:bottom, left:right, :3], whole[top:bottom, left:right, 3] = colour * 0.98, alpha
        self.cells = whole
        self.sheet = k.as_sheet(np.concatenate([whole[..., :3] * whole[..., 3:], whole[..., 3:]], -1), 1.15)
        # `as_sheet` gives all that is clear one colour. Each cell needs its own.
        light = whole[..., :3]
        k.sheets[self.sheet - OWN][..., :3] = np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055)
        self.keep(self.sheet)

    def keep(self, number):
        """Writes a sheet again after a change."""
        (np.clip(self.k.sheets[number - OWN], 0, 1) * 255 + 0.5).astype(np.uint8).tofile(self.k.work / f"{number - OWN:02}.raw")

    def tint(self, cell, colour, times=1.0):
        """What makes the average of a cell this colour of colours.txt."""
        return np.clip(np.array(self.k.colour(colour, times)) * 0.2 / self.average[cell], 0, 4.5)

    def painted_petals(self):
        """White flowers to be tinted: one of a geranium, one of a rose, a daisy, and the bark of a twig."""
        half = SIDE // 2
        x, y = np.meshgrid(*[(np.arange(half) + 0.5) / half * 2 - 1] * 2)
        r, q = np.hypot(x, y), np.arctan2(y, x)
        colour, alpha = np.ones((SIDE, SIDE, 3), np.float32), np.zeros((SIDE, SIDE, 1), np.float32)
        five = np.abs(np.cos(2.5 * q)) ** 0.55
        edge = 0.30 + 0.62 * five
        light = 0.72 + 0.28 * np.clip(r / 0.5, 0, 1) - 0.10 * np.abs(np.sin(17 * q)) * (r < 0.7) - 0.25 * (five < 0.35)
        geranium = (np.repeat(light[..., None], 3, -1), r < edge)
        # A rose: petals in a spiral, each darker at its foot.
        turn = (np.log(np.maximum(r, 0.03)) * 2.1 + q / (2 * np.pi) * 1.0) % 1
        petal = (q * 5 / (2 * np.pi) + 1.7 * r) % 1
        light = 0.42 + 0.58 * turn**0.7 - 0.18 * (np.abs(petal - 0.5) > 0.44)
        rose = (np.repeat(light[..., None], 3, -1), r < 0.86 + 0.07 * np.cos(5 * q + 1) + 0.03 * np.cos(9 * q))
        many = np.abs(np.cos(8 * q)) ** 0.4
        light = np.repeat((0.80 + 0.20 * np.clip(r, 0, 1))[..., None], 3, -1)
        light = np.where((r < 0.26)[..., None], np.array([0.85, 0.55, 0.06]), light)
        daisy = (light, r < 0.25 + 0.68 * many)
        twig = (np.broadcast_to(np.array([0.26, 0.20, 0.14]), (half, half, 3)), np.ones((half, half), bool))
        for number, (c, a) in enumerate((geranium, rose, daisy, twig)):
            i, j = number // 2 * half, number % 2 * half
            colour[i : i + half, j : j + half], alpha[i : i + half, j : j + half, 0] = np.clip(c, 0, 1), a
        return self.k.add_sheet(colour, alpha)

    def leaf(self, at, way, normal, size, sheet, sees, colour=(1, 1, 1)):
        """One leaf, from its stalk at `at` to where `way` shows."""
        rng = self.k.rng
        # The last row of the lobed ones is yellow.
        row, column = (rng.integers(2) if sheet == self.lobed else rng.integers(3)), rng.integers(3)
        across = unit(np.cross(way, normal))
        half = size / 2
        middle = np.asarray(at) + way * half * (0.0 if sheet == self.round else 0.92)
        corners = np.array([middle - across * half - way * half, middle + across * half - way * half, middle + across * half + way * half, middle - across * half + way * half])
        if sheet == self.lobed:
            uv = np.array([[0, 0], [0, 1], [1, 1], [1, 0]])  # its tip is on the right
        else:
            uv = np.array([[0, 1], [1, 1], [1, 0], [0, 0]])
        uv = (np.array([column, row]) + 0.01 + 0.98 * uv) / 3
        return shape(corners, uv, normal, sees, np.array(colour) * rng.uniform(0.75, 1.2) * (rng.uniform(0.92, 1.10), 1, rng.uniform(0.85, 1.05)), sheet, 0, [[0, 1, 2], [0, 2, 3]])

    def stalk(self, a, b, wide, colour=(0.8, 0.8, 0.6)):
        a, b = np.asarray(a, float), np.asarray(b, float)
        side = unit(np.cross(b - a, (0, 0, 1.0))) * wide / 2
        return shape([a - side, a + side, b + side * 0.6, b - side * 0.6], [[0.6, 0.6], [0.9, 0.6], [0.9, 0.9], [0.6, 0.9]], (0, 0, 1), 0.6, colour, self.petals, 1, [[0, 1, 2], [0, 2, 3]])

    def spray(self, sheet, tall, size, count, wide=None):
        """A twig seen from above, that grows from the lower edge of its picture upwards."""
        rng, wide = self.k.rng, wide or tall / 2
        lean = rng.uniform(-0.06, 0.06)
        stem = lambda v: np.array([lean * np.sin(3 * v) * tall, (v - 0.5) * tall, 0.0])
        out = [self.stalk(stem(v), stem(v + 0.1), 0.012 * (1.1 - v)) for v in np.arange(0, 0.85, 0.1)]
        ends = [(stem(0.92), unit(np.array([lean, 1.0, 0])), 1.0)]
        for i, v in enumerate(np.linspace(0.10, 0.80, 9)):
            sign = 1 if i % 2 else -1
            way = unit(np.array([sign * rng.uniform(0.75, 1.0), rng.uniform(0.45, 0.8), 0]))
            long = wide * (0.42 - 0.10 * abs(v - 0.4)) * rng.uniform(0.8, 1.05)
            tip = stem(v) + way * long
            out.append(self.stalk(stem(v), tip, 0.007))
            ends += [(stem(v) + way * long * share, way, share) for share in (0.08, 0.40, 0.70, 0.95)]
        for i in range(count):
            at, way, _ = ends[i % len(ends)]
            turn = rng.normal(0, 0.75)
            c, s = np.cos(turn), np.sin(turn)
            way = unit(np.array([c * way[0] - s * way[1], s * way[0] + c * way[1], 0]))
            normal = unit(np.array([*rng.normal(0, 0.28, 2), 1.0]))
            way = unit(way - normal * (way @ normal))
            z = rng.uniform(0, 0.08)
            own = size * rng.uniform(0.7, 1.12)
            at = np.array([*(at[:2] + rng.normal(0, 0.018, 2) * tall / 1.2), z])
            # None may be cut at the edge of the picture.
            tip = at + way * own
            pull = np.clip(tip[:2], [-0.46 * wide, -0.5 * tall], [0.46 * wide, 0.485 * tall]) - tip[:2]
            at[:2] += pull
            if abs(at[0]) + 0.3 * own > 0.5 * wide:
                at[0] = np.sign(at[0]) * (0.5 * wide - 0.3 * own)
            out.append(self.leaf(at, way, normal, own, sheet, 0.45 + 5.0 * z))
        return out

    def mat(self):
        """The face of a clipped hedge, which goes on at its edges."""
        rng, out = self.k.rng, []
        for i in range(2600):
            z = 0.14 * (i / 2600)
            at, turn = rng.uniform(-0.5, 0.5, 2) * HEDGE_TILE, rng.uniform(0, 2 * np.pi)
            normal = unit(np.array([*rng.normal(0, 0.42, 2), 1.0]))
            way = np.array([np.cos(turn), np.sin(turn), 0])
            way = unit(way - normal * (way @ normal))
            # Shoots of this year are brighter, and a few leaves dry.
            fresh = rng.random()
            colour = (1.25, 1.2, 0.9) if fresh > 0.86 else (1.5, 0.95, 0.6) if fresh < 0.02 else (1, 1, 1)
            one = self.leaf((*at, z), way, normal, rng.uniform(0.034, 0.058), self.ovate, 0.12 + 5.6 * z, colour)
            near = [d for d in (-1, 0, 1)]
            for x in near:
                for y in near:
                    if (x == 0 or x * at[0] < -0.43) and (y == 0 or y * at[1] < -0.43):
                        out.append(moved(one, (x * HEDGE_TILE, y * HEDGE_TILE, 0)))
        return out

    def flower(self, at, size, which, normal=(0, 0, 1), sees=0.9):
        rng, turn = self.k.rng, self.k.rng.uniform(0, 6.28)
        normal = unit(np.asarray(normal, float))
        across = unit(np.cross(normal, (np.cos(turn), np.sin(turn), 0.1)))
        ahead = np.cross(normal, across)
        c = np.asarray(at) + size / 2 * np.array([-across - ahead, across - ahead, across + ahead, -across + ahead])
        uv = np.array([which % 2, which // 2]) * 0.5 + 0.5 * np.array([[0, 0], [1, 0], [1, 1], [0, 1]])
        return shape(c, uv, normal, sees, np.full(3, rng.uniform(0.82, 1.1)), self.petals, 0, [[0, 1, 2], [0, 2, 3]])

    def umbel(self):
        out, rng = [], self.k.rng
        for i in range(30):
            r, q = 0.045 * np.sqrt((i + 0.5) / 30), i * 2.4 + rng.uniform(-0.2, 0.2)
            x, y = r * np.cos(q), r * np.sin(q)
            out.append(self.flower((x, y, 0.03 - 10 * r * r + rng.uniform(0, 0.006)), 0.032, 0, (9 * x, 9 * y, 1), 0.95 - 7 * r))
        return out

    def roses(self):
        """Five blooms of one cluster, with a few leaves behind."""
        out, rng = [], self.k.rng
        for i in range(9):
            q = i * 0.7 + rng.uniform(-0.2, 0.2)
            way = np.array([np.cos(q), np.sin(q), 0])
            out.append(self.leaf(way * 0.045, way, unit(np.array([*rng.normal(0, 0.2, 2), 1])), 0.075, self.ovate, 0.5))
        for x, y, size in ((0, 0.01, 0.12), (-0.09, 0.07, 0.10), (0.095, 0.06, 0.11), (-0.07, -0.085, 0.10), (0.07, -0.085, 0.105), (0.0, 0.115, 0.085), (-0.12, -0.01, 0.075)):
            # `tint` makes the average of the whole cell pink, and would the leaves too, so the shapes mix this cell with leaves of their own.
            out.append(self.flower((x, y, 0.05), size, 1, (2 * x, 2 * y, 1), 0.95))
        return out[9:]

    def foliage(self):
        """Leaves of a geranium."""
        out, rng = [], self.k.rng
        for i in range(34):
            r, q, z = 0.115 * np.sqrt(rng.random()), rng.uniform(0, 6.28), 0.05 * i / 34
            way = np.array([np.cos(q), np.sin(q), 0])
            normal = unit(np.array([*(way[:2] * 0.4 + rng.normal(0, 0.25, 2)), 1]))
            out.append(self.leaf(way * r + (0, 0, z), unit(way - normal * (way @ normal)), normal, rng.uniform(0.065, 0.10), self.round, 0.35 + 11 * z))
        return out

    # ---- Cards with a cell of the sheet on them

    def card(self, foot, ahead, normal, size, cell, colour, sees, flat=True, curl=0.0):
        """From its foot to where `ahead` shows, `size` m long. `normal` is how it is lit."""
        r = rect(cell)
        wide = size * (r[2] - r[0]) / (r[3] - r[1])
        across = unit(np.cross(ahead, normal))
        foot = np.asarray(foot, float)
        side = across * wide / 2
        uv = np.array([[r[0], r[3]], [r[2], r[3]], [r[2], r[1]], [r[0], r[1]]])
        if self.k.rng.random() < 0.5:
            uv = uv[[1, 0, 3, 2]]
        tip = foot + ahead * size + np.array([0, 0, -curl * size])
        return shape([foot - side, foot + side, tip + side, tip - side], uv, normal, sees, colour, self.sheet, 0, [[0, 1, 2], [0, 2, 3]])

    def leaves_on(self, spots, ways, count, size, cell, colour, middle, sees_of, droop=0.2, spread=0.55):
        """Cards that stand out of a surface, whose places and ways out are given."""
        rng, out = self.k.rng, []
        for i in rng.choice(len(spots), count, replace=count > len(spots)):
            p, way = spots[i], ways[i]
            ahead = unit(way + rng.normal(0, spread, 3) - (0, 0, droop))
            length = size * rng.uniform(0.8, 1.2)
            out.append(self.card(p - ahead * length * 0.45, ahead, unit(0.75 * way + 0.45 * unit(p - middle) + (0, 0, 0.25)), length, cell, np.array(colour) * rng.uniform(0.80, 1.18) * (rng.uniform(0.93, 1.08), 1, 1), sees_of(p, way)))
        return out

    # ---- Trees

    def tube(self, line, radii, sides, sheet, colour, is_plane, sees=0.75, flare=0.0):
        """A trunk or branch along some places."""
        line, radii = np.asarray(line, float), np.asarray(radii, float)
        along = unit(np.gradient(line, axis=0))
        side = unit(np.cross(along, (0.31, 0.95, 0.05)))
        up = np.cross(along, side)
        q = np.linspace(0, 2 * np.pi, sides + 1)
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
        p, uv, n, light = [], [], [], []
        for i in range(len(line)):
            ribs = 1 + flare * np.exp(-far[i] / 0.28) * (1 + 0.5 * np.cos(5 * q + 1))
            out = np.cos(q)[:, None] * side[i] + np.sin(q)[:, None] * up[i]
            p.append(line[i] + out * (radii[i] * ribs)[:, None])
            n.append(out)
            if is_plane:
                # Its bark is a strip of the sheet, there and back again round the trunk.
                there = 1 - np.abs(np.linspace(-1, 1, sides + 1))
                uv.append(np.column_stack([(4 + there * (BARK - 8)) / SIDE, np.full(sides + 1, far[i] / 2.0)]))
            else:
                uv.append(np.column_stack([np.linspace(0, max(1, round(2 * np.pi * radii[0] / 1.0)), sides + 1), np.full(sides + 1, far[i] / 1.3)]))
            light.append(np.full(sides + 1, sees if np.isscalar(sees) else sees[i]))
        n_ = sides + 1
        t = [q_ for i in range(len(line) - 1) for j in range(sides) for q_ in ([i * n_ + j, i * n_ + j + 1, (i + 1) * n_ + j + 1], [i * n_ + j, (i + 1) * n_ + j + 1, (i + 1) * n_ + j])]
        t = np.array(t)
        p, n = np.concatenate(p), np.concatenate(n)
        # Counterclockwise from outside.
        a, b, c = p[t[0]]
        if np.cross(b - a, c - a) @ n[t[0][0]] < 0:
            t = t[:, ::-1]
        return shape(p, np.clip(np.concatenate(uv), 0, 15.9), n, np.concatenate(light)[:, None], colour, sheet, 1, t)

    def tree(self, name, tall, wide, clear, boughs, lumps, open_, seed):
        """Boughs are balls of leaves inside an outline, each on a branch of its own. So its edge is uneven, and one sees into it."""
        self.k.dice(2400 + seed)
        rng, is_plane = self.k.rng, name.startswith("plane")
        heights = np.array([0, 0.08, 0.28, 0.55, 0.80, 0.93, 1.0])
        outline = np.array([0.42, 0.72, 1.0, 0.97, 0.70, 0.40, 0.12]) if is_plane else np.array([0.55, 0.88, 1.0, 0.95, 0.72, 0.46, 0.15])
        round_ = rng.uniform(0, 6.28, 3)
        lean = rng.normal(0, 0.25, 2)
        centre = lambda t: np.array([lean[0] * t, lean[1] * t, clear + (tall - clear) * t])
        balls = []
        for i in range(boughs):
            t = (i + 0.5) / boughs * 0.90 + 0.05
            t = np.clip(t + rng.normal(0, 0.05), 0.05, 0.94)
            q = i * 2.399 + rng.normal(0, 0.35)
            out = np.interp(t, heights, outline) * wide * (1 + lumps * (0.6 * np.sin(2 * q + round_[0]) + 0.5 * np.sin(3 * q + 5 * t + round_[1])))
            r = (0.31 + 0.13 * rng.random()) * wide * (1.0 - 0.35 * t)
            balls.append((*(centre(t) + max(out - r, 0.1) * np.array([np.cos(q), np.sin(q), 0]) * rng.uniform(0.82, 1.03)), r))
        # What fills the inside, and the top.
        balls += [(*centre(t), wide * f) for t, f in ((0.25, 0.42), (0.5, 0.46), (0.72, 0.36), (0.9, 0.20))]
        balls = np.array(balls)
        middles, radii = balls[:, :3], balls[:, 3]
        scale = np.array([1, 1, 0.82])  # they are flatter than round

        spots, ways, whose = [], [], []
        for i, (c, r) in enumerate(zip(middles, radii)):
            count = int(420 * r * r)
            way = unit(rng.normal(0, 1, (count, 3)) + (0, 0, 0.35))
            p = c + way * r * scale * rng.uniform(0.62, 1.02, (count, 1))
            spots.append(p)
            ways.append(way)
            whose.append(np.full(count, i))
        spots, ways, whose = np.concatenate(spots), np.concatenate(ways), np.concatenate(whose)
        deep = np.min(np.linalg.norm((spots[:, None] - middles[None]) / scale, axis=2) / radii + 9.0 * (np.arange(len(middles)) == whose[:, None]), 1)
        keep = (deep > 0.80) | (rng.random(len(spots)) < 0.14)
        keep &= spots[:, 2] > clear - 0.1
        spots, ways, deep = spots[keep], ways[keep], deep[keep]
        middle = np.array([lean[0] / 2, lean[1] / 2, clear + 0.45 * (tall - clear)])

        def sees(p, way):
            near = np.min(np.linalg.norm((p + 0.5 * way - middles) / scale, axis=1) / radii)
            out = np.hypot(*(p - middle)[:2]) / wide
            up = (p[2] - clear) / (tall - clear)
            return float(np.clip(0.14 + 0.30 * np.clip(near - 0.55, 0, 1) + 0.28 * out + 0.24 * up + 0.16 * way[2], 0.08, 1))

        green = "plane_tree" if is_plane else "lime_tree"
        tints = [self.tint(f"{name[:-2]}_{i}", green, 0.98 if is_plane else 1.10) * ((0.92, 1, 1) if is_plane else (1, 1, 1)) for i in (1, 2)]

        def crown(count, size):
            half = count // 2
            return [part for i in (0, 1) for part in self.leaves_on(spots, ways, half, size, f"{name[:-2]}_{i + 1}", tints[i], middle, sees, 0.15 if is_plane else 0.30)]

        # The trunk, and limbs from it to the boughs.
        bark = self.far if is_plane else self.k.surface("bark")
        paint = (1.0, 1.0, 1.0) if is_plane else self.k.colour("bark", 0.9)
        thick = 0.35 if is_plane else 0.26
        bend = rng.normal(0, 0.10, 2)
        top = 0.62 if is_plane else 0.72
        trunk = lambda z: np.array([bend[0] * np.sin(0.5 * z) + lean[0] * max(0, z - clear) / (tall - clear), bend[1] * np.sin(0.4 * z) + lean[1] * max(0, z - clear) / (tall - clear), z])
        reach = clear + top * (tall - clear)
        fat = lambda z: thick * (1 - 0.86 * (np.clip(z, 0, reach) / reach) ** 1.25)

        def wood(steps, sides, limbs, limb_sides):
            z = np.concatenate([[-0.5, 0.0, 0.18, 0.5], np.linspace(1.2, reach, steps)]) if steps > 4 else np.concatenate([[-0.5, 0.0, 0.4], np.linspace(clear, reach, 2)])
            out = [self.tube([trunk(h) for h in z], [fat(h) for h in z], sides, bark, paint, is_plane, np.interp(z, [0, 0.5, clear, clear + 2, reach], [0.45, 0.72, 0.55, 0.30, 0.2]), 0.42)]
            for i in np.argsort(-radii[:boughs])[:limbs]:
                c = middles[i]
                away = np.hypot(*(c - trunk(c[2]))[:2])
                start = np.clip(c[2] - away * (0.75 if is_plane else 0.95), clear * 0.86, reach - 0.4)
                a, b = trunk(start), c + (0, 0, 0.1 * radii[i])
                mid = (a + b) / 2 + (0, 0, 0.12 * away)
                r = max(0.035, 0.52 * fat(start))
                out.append(self.tube([a, (a + mid) / 2 + (0, 0, 0.03 * away), mid, b], [r, r * 0.8, r * 0.6, r * 0.25], limb_sides, bark, paint, is_plane, 0.34))
            return out

        size = 1.18 if is_plane else 1.02
        near = together(wood(7, 10, boughs, 5) + crown(int(1750 * open_), size))
        middle_ = together(wood(3, 6, 9, 3) + crown(int(760 * open_), size * 1.32))
        self.k.dice(2500 + seed)
        full = together(wood(7, 10, boughs, 5) + crown(int(3000 * open_), size))
        return near, middle_, full, float(full[0][:, 2].max())

    def trees(self):
        k = self.k
        # Bark is on the second sheet, whose number is needed before the pictures of the trees are there.
        bark = self.plates(k.squared("bark_platanus", "Diffuse.jpg")[..., :3])
        second = np.zeros((SIDE, SIDE, 4), np.float32)
        second[:, :BARK, :3], second[:, :BARK, 3] = bark[:, 300 : 300 + BARK], 1
        self.far = k.add_sheet(second[..., :3], second[..., 3:])
        kinds = {"lime_a": (13.0, 4.1, 3.1, 27, 0.10, 1.0, 1), "lime_b": (12.2, 4.3, 2.8, 24, 0.17, 0.95, 2), "lime_c": (13.8, 3.8, 3.3, 28, 0.14, 0.95, 3),
                 "plane_a": (14.0, 5.0, 3.7, 26, 0.14, 1.1, 4), "plane_b": (13.0, 5.3, 3.4, 23, 0.20, 1.0, 5), "plane_c": (14.8, 4.6, 4.1, 26, 0.17, 1.05, 6)}
        made = {}
        for number, (name, numbers) in enumerate(kinds.items()):
            near, middle, full, tall = self.tree(name, *numbers)
            across, down = FAR
            high = tall * 1.02
            thing, camera = k.set_up(full, name)
            seen = k.shot(camera, (0, -100, high / 2), (np.pi / 2, 0, 0), high * across / down, across, down)
            k.remove(thing)
            left, top = BARK + number % 2 * across, number // 2 * down
            alpha = np.minimum(seen[..., 3:] * 1.15, 1)
            average = seen[..., :3].sum((0, 1)) / seen[..., 3].sum()
            colour = np.where(seen[..., 3:] > 0.02, seen[..., :3] / np.maximum(seen[..., 3:], 0.02), average)
            second[top : top + down, left : left + across, :3] = np.where(colour <= 0.0031308, colour * 12.92, 1.055 * np.maximum(colour, 1e-9) ** (1 / 2.4) - 0.055)
            second[top : top + down, left : left + across, 3:] = alpha
            made[name] = [near, middle, self.crossed((left, top, left + across, top + down), high * across / down / 2, high)]
            say(name, "triangles", [len(t) for _, t in made[name]])
        k.sheets[self.far - OWN][:] = second
        self.keep(self.far)
        return made

    def plates(self, scan):
        """The scan is of an old foot. Higher up, a plane sheds its bark in plates: cream where one has just fallen, then olive, then grey."""
        rng = np.random.default_rng(241)
        across, up = np.meshgrid(np.fft.fftfreq(SIDE) * SIDE, np.fft.fftfreq(SIDE) * SIDE)

        def noise(wide, tall):
            # Goes on at all edges. The sheet is 2 m wide and high.
            soft = np.exp(-((across * wide / 2.0) ** 2 + (up * tall / 2.0) ** 2) * 2)
            one = np.fft.ifft2(np.fft.fft2(rng.standard_normal((SIDE, SIDE))) * soft).real
            return one / one.std()

        ragged = 0.30 * noise(0.02, 0.03)
        light = scan.mean(-1, keepdims=True)
        light = np.clip(0.45 + 0.55 * light / light.mean(), 0.35, 1.5)
        colour = np.broadcast_to(np.array([0.47, 0.43, 0.36]), scan.shape).copy()
        for size, above, paint in ((0.22, 0.35, (0.55, 0.53, 0.38)), (0.17, 0.75, (0.72, 0.68, 0.52)), (0.13, 0.95, (0.38, 0.33, 0.27)), (0.09, 1.35, (0.78, 0.74, 0.60))):
            plate = noise(size, size * 1.6) + ragged
            inside = np.clip((plate - above) * 14, 0, 1)[..., None]
            # A thin shade where the next plate begins.
            rim = np.clip(1 - np.abs(plate - above) * 9, 0, 1)[..., None]
            colour = (colour * (1 - inside) + np.array(paint) * inside) * (1 - 0.28 * rim)
        return np.clip(colour * light, 0, 1).astype(np.float32)

    def crossed(self, place, half, tall):
        """Two upright pictures of a tree through each other, the second one the other way round."""
        left, top, right, bottom = np.array([place[0] + 2, place[1] + 2, place[2] - 2, place[3] - 1]) / SIDE
        out = []
        for view in range(2):
            across = np.array([[1.0, 0, 0], [0, 1.0, 0]][view])
            p, uv, n, sees = [], [], [], []
            for v in np.linspace(0, 1, 4):
                for u in (0, 0.5, 1):
                    p.append(across * half * (2 * u - 1) + np.array([0, 0, tall * v]))
                    uv.append([left + (right - left) * (1 - u if view else u), bottom + (top - bottom) * v])
                    n.append(across * (2 * u - 1) * 0.8 + np.array([0, 0, 0.3 + 0.5 * v]))
                    sees.append(0.9)
            t = [[r * 3 + c, r * 3 + c + 1, r * 3 + c + 4] for r in range(3) for c in range(2)] + [[r * 3 + c, r * 3 + c + 4, r * 3 + c + 3] for r in range(3) for c in range(2)]
            out.append(shape(p, uv, unit(np.array(n)), np.array(sees)[:, None], (0.85, 0.85, 0.85), self.far, 0, t))
        return together(out)

    # ---- Hedges, shrubs and beds

    def leafy(self, corners, normal, sees, colour, uv):
        """A face with the hedge's mat on it. `uv` is in m, within one tile."""
        r = rect("hedge", 2)
        uv = np.asarray(uv, float) / HEDGE_TILE
        return shape(corners, r[:2] + uv * (r[2:] - r[:2]), normal, sees, colour, self.sheet, 1, [[0, 1, 2], [0, 2, 3]])

    def hedge(self, level, long, tall, deep=0.8):
        """Level 0 is from near by. It isn't quite even, and gets wider to the foot."""
        rng, colour = self.k.rng, self.tint("hedge", "hedge", 1.15)
        n = int(long / (0.5 if level == 0 else 1.0))
        wave = lambda x, a: 0.018 * np.sin(5.1 * x + a) + 0.014 * np.sin(np.pi * x + 2 * a)
        xs = np.linspace(-long / 2, long / 2, n + 1)
        half = deep / 2
        # Its outline across, from the front's foot over the top to the back's.
        ring = [(-half - 0.03, FOOT, 0.25), (-half - 0.02, 0.05, 0.42), (-half, tall * 0.6, 0.70), (-half + 0.02, tall - 0.07, 0.88), (-half + 0.09, tall, 0.97),
                (half - 0.09, tall, 0.97), (half - 0.02, tall - 0.07, 0.88), (half, tall * 0.6, 0.70), (half + 0.02, 0.05, 0.42), (half + 0.03, FOOT, 0.25)]
        if level:
            ring = [ring[i] for i in (0, 3, 6, 9)]
        out = []
        for a, b in zip(ring, ring[1:]):
            flat = np.array([0, -(b[1] - a[1]), b[0] - a[0]])
            normal = unit(np.array([0.0, -(b[1] - a[1]), b[0] - a[0]])) if np.linalg.norm(flat) else np.array([0, 0, 1.0])
            size = min(0.98, np.hypot(b[0] - a[0], b[1] - a[1]))
            start = 0.0 if size > 0.9 else (a[1] * 0.7) % (0.98 - size)
            for x0, x1 in zip(xs, xs[1:]):
                at = lambda x, one: (x, one[0] + wave(x, one[0]) * (one[1] > 0.2), one[1] + (wave(x, 1.0) if one[1] > tall / 2 else 0))
                u0 = (x0 + long / 2) % 1.0
                u1 = u0 + (x1 - x0)
                out.append(self.leafy([at(x0, a), at(x1, a), at(x1, b), at(x0, b)], normal, np.array([a[2], a[2], b[2], b[2]])[:, None], colour, [(u0, start + size), (u1, start + size), (u1, start), (u0, start)]))
        for x, sign in ((-long / 2, -1), (long / 2, 1)):
            c = [(x, half * -sign, FOOT), (x, half * sign, FOOT), (x, (half - 0.07) * sign, tall - 0.045), (x, (half - 0.07) * -sign, tall - 0.045)]
            # -x looks from +y to -y, so counterclockwise from outside.
            c = c if sign > 0 else c
            out.append(self.leafy(c, (sign, 0, 0.1), np.array([0.3, 0.3, 0.85, 0.85])[:, None], colour, [(0, 0.98), (deep, 0.98), (deep, 0), (0, 0)]))
        # Shoots that stand out, which break its edge against what is behind.
        count, size = ((int(85 * long), 0.15), (int(16 * long), 0.24), (0, 0))[level]
        paint = self.tint("sprig", "hedge", 1.35)
        for _ in range(count):
            x = rng.uniform(-long / 2, long / 2)
            on_top = rng.random() < 0.5
            if on_top:
                edge = rng.choice([-1, 1]) * (half - 0.04) if rng.random() < 0.45 else rng.uniform(-half, half)
                p, way, light = np.array([x, edge, tall]), np.array([0, 0.5 * np.sign(edge), 1.0]), 0.95
            else:
                z, sign = rng.uniform(0.08, tall), rng.choice([-1, 1])
                p, way, light = np.array([x, sign * half, z]), np.array([0, sign, 0.45]), 0.40 + 0.5 * z / tall
            way = unit(unit(way) + rng.normal(0, 0.45, 3))
            normal = unit(way * 0.5 + (0, 0, 0.9))
            out.append(self.card(p - way * size * 0.62, way, normal, size * rng.uniform(0.8, 1.15), "sprig", paint * rng.uniform(0.8, 1.2), light))
        return together(out)

    def ball(self, middle, radii, rings, sides, colour, cell="hedge", sees=(0.3, 0.9), jag=0.10):
        """The solid inside of a shrub."""
        rng = self.k.rng
        z = np.linspace(-0.75, 1, rings + 1)
        p, uv, n, light = [], [], [], []
        r = rect(cell, 6)
        for i, h in enumerate(z):
            ring = np.sqrt(max(0, 1 - h * h))
            for j in range(sides + 1):
                q = 2 * np.pi * (j % sides) / sides
                own = 1 + jag * np.sin(3 * q + 4 * h) + jag * 0.6 * np.sin(5 * q - 7 * h)
                way = np.array([ring * np.cos(q), ring * np.sin(q), h])
                at = middle + way * radii * own
                p.append(at if i else np.array([*(middle[:2] + (at[:2] - middle[:2]) * 0.9), -0.06]))
                n.append(way + (0, 0, 0.15))
                there = 1 - abs(2 * j / sides - 1)
                uv.append(r[:2] + np.array([there, 1 - i / rings]) * (r[2:] - r[:2]))
                light.append(sees[0] + (sees[1] - sees[0]) * (h + 0.75) / 1.75)
        m = sides + 1
        t = [q for i in range(rings) for j in range(sides) for q in ([i * m + j, i * m + j + 1, (i + 1) * m + j + 1], [i * m + j, (i + 1) * m + j + 1, (i + 1) * m + j])]
        return shape(p, uv, unit(np.array(n)), np.array(light)[:, None], colour, self.sheet, 1, t)

    def shrub(self, level, wide, tall, colour, bloom=None, seed=0):
        """Several balls of leaves, with flowers of a cell and a colour, and how many."""
        self.k.dice(2600 + seed)
        rng = self.k.rng
        balls = [(np.array([0.0, 0, tall * 0.50]), np.array([0.36 * wide, 0.36 * wide, tall * 0.44]))]
        for i in range(4):
            q = i * 1.57 + rng.uniform(-0.4, 0.4)
            balls.append((np.array([0.24 * wide * np.cos(q), 0.24 * wide * np.sin(q), tall * rng.uniform(0.34, 0.52)]), np.array([0.26, 0.26, 0.0]) * wide + (0, 0, tall * rng.uniform(0.32, 0.42))))
        core = self.tint("hedge", colour, 0.75)
        rings, sides = ((4, 8), (3, 6), (3, 6))[level]
        # Its core is darker, so that the leaves on it stand out. From afar there is only the core.
        out = [self.ball(c, r * (0.86 if level < 2 else 1.0), rings, sides, core * (1.0 if level < 2 else 1.15)) for c, r in balls]
        count, size = ((210, 0.24), (80, 0.33), (46, 0.38))[level]
        paint = self.tint("sprig", colour, 1.15)

        def on_it(i):
            c, r = balls[i % len(balls)]
            way = unit(rng.normal(0, 1, 3) + (0, 0, 0.5))
            way[2] = max(way[2], -0.25)
            return c + way * r, way

        for i in range(count):
            p, way = on_it(i)
            ahead = unit(way + rng.normal(0, 0.5, 3) + (0, 0, 0.35))
            out.append(self.card(p - ahead * size * 0.6, ahead, unit(way + (0, 0, 0.3)), size * wide * rng.uniform(0.8, 1.2), "sprig", paint * rng.uniform(0.78, 1.2), np.clip(0.35 + 0.6 * p[2] / tall, 0.3, 1)))
        if bloom:
            cell, dye, many, big = bloom
            for i in range((many, many // 2, many // 3)[level]):
                p, way = on_it(i)
                out.append(self.bloom(p + way * 0.03 * wide, way, big * (1, 1.35, 1.75)[level], cell, dye))
        return together(out)

    def bloom(self, at, way, size, cell, dye, sees=0.95):
        """One head of flowers, that looks where `way` shows."""
        rng = self.k.rng
        ahead = unit(np.cross(unit(way + rng.normal(0, 0.25, 3)), unit(rng.normal(0, 1, 3))))
        size *= rng.uniform(0.8, 1.2)
        colour = self.tint(cell, dye) * rng.uniform(0.85, 1.12)
        return self.card(np.asarray(at) - ahead * size / 2, ahead, unit(np.asarray(way) + (0, 0, 0.3)), size, cell, colour, sees)

    def bed(self, level, dyes, seed, long=2.0, deep=0.9):
        """Flowers in rows, in earth between stones."""
        self.k.dice(2700 + seed)
        rng, stone = self.k.rng, self.k.surface("stone_granite")
        out = [self.face([(-long / 2, -deep / 2, 0.10), (long / 2, -deep / 2, 0.10), (long / 2, deep / 2, 0.10), (-long / 2, deep / 2, 0.10)], self.k.surface("plaster_rough"), self.k.colour("earth"), sees=0.4)]
        edge = self.k.colour("granite")
        if level < 2:
            for y in (-deep / 2, deep / 2 - 0.08):
                out += self.box((-long / 2, long / 2), (y, y + 0.08), (FOOT, 0.14), stone, edge)
        else:
            out.append(self.face([(-long / 2, -deep / 2, FOOT), (long / 2, -deep / 2, FOOT), (long / 2, -deep / 2, 0.14), (-long / 2, -deep / 2, 0.14)], stone, edge))
        leaves, heads, big = ((90, 120, 1.0), (30, 44, 1.6), (13, 20, 2.4))[level]
        paint = self.tint("foliage", "broadleaf", 0.95)
        where = lambda: (rng.uniform(-0.48, 0.48) * long, rng.uniform(-0.42, 0.42) * deep)
        for _ in range(leaves):
            x, y = where()
            way = unit(np.array([*rng.normal(0, 0.6, 2), 0.8]))
            out.append(self.card(np.array([x, y, rng.uniform(0.08, 0.16)]), way, unit(np.array([*rng.normal(0, 0.3, 2), 1])), 0.24 * big**0.7, "foliage", paint * rng.uniform(0.75, 1.2), 0.65))
        for i in range(heads):
            x, y = where()
            # Drifts of one colour each, not a mixture.
            dye = dyes[int((x / long + 0.5) * len(dyes) + rng.normal(0, 0.22)) % len(dyes)]
            z = 0.27 + 0.10 * rng.random() + 0.08 * (y > 0)
            out.append(self.bloom((x, y, z), np.array([*rng.normal(0, 0.35, 2) - (0, 0.35), 0.9]), 0.115 * big, "umbel", dye))
        return together(out)

    def rose(self, level, seed, dye):
        """On a wall: stems, leaves in uneven patches, and flowers."""
        self.k.dice(2800 + seed)
        rng, out = self.k.rng, []
        bark, brown = self.k.surface("bark"), self.k.colour("bark", 0.7)
        tips = []
        for i in range(6):
            x, line = 0.10 * (i - 2.5), []
            goal, high = (i - 2.5) * 0.36 + rng.normal(0, 0.1), rng.uniform(1.9, 3.1) * (1 - 0.05 * abs(i - 2.5))
            for v in np.linspace(0, 1, 6):
                line.append((x + (goal - x) * v**0.8 + 0.07 * np.sin(6 * v + i), -0.06 - 0.03 * np.sin(5 * v + i), -0.1 + (high + 0.1) * v))
            line = np.array(line)
            tips.append(line)
            if level < 2 and (level == 0 or i % 2 == 0):
                out.append(self.tube(line[:: 1 if level == 0 else 2], np.linspace(0.022, 0.006, 6)[:: 1 if level == 0 else 2], 4 if level == 0 else 3, bark, brown, False, 0.6))
        counts = ((400, 0.30, 70, 0.21), (120, 0.48, 32, 0.30), (52, 0.66, 20, 0.38))[level]
        paint = self.tint("sprig", "ivy", 1.9)

        def spot():
            line = tips[rng.integers(6)]
            v = 0.12 + 0.88 * rng.random() ** 0.75
            p = np.array([np.interp(v * 5, np.arange(6), line[:, j]) for j in range(3)])
            return p + (rng.normal(0, 0.13), -rng.uniform(0.02, 0.10), rng.normal(0, 0.10)), v

        for _ in range(counts[0]):
            p, v = spot()
            way = unit(np.array([rng.normal(0, 0.8), -0.35 - 0.3 * rng.random(), rng.uniform(-0.5, 0.9)]))
            size = counts[1] * rng.uniform(0.75, 1.2)
            out.append(self.card(p - way * size * 0.4, way, unit(np.array([0.2 * way[0], -1, 0.45])), size, "sprig", paint * rng.uniform(0.75, 1.2), 0.45 + 0.4 * v))
        for _ in range(counts[2]):
            p, v = spot()
            out.append(self.bloom(p - (0, 0.05, 0), np.array([rng.normal(0, 0.3), -1, 0.25]), counts[3], "rose", dye, 0.9))
        # Nothing behind the wall.
        c, t = together(out)
        c[:, 1] = np.minimum(c[:, 1], -0.012)
        return c, t

    def window_box(self, level, wide, dyes, seed):
        """Its top is 4 cm below the sill's, so that it goes with any window. The flowers reach some 20 cm above that."""
        self.k.dice(2900 + seed)
        rng, half = self.k.rng, wide / 2
        wood, paint = self.k.surface("planks_painted"), self.k.colour("door_brown" if seed % 2 else "timber_beam", 1.0 if seed % 2 else 0.8)
        x, y, z = (-half, half), (-0.29, -0.085), (-0.235, -0.045)
        out = self.box(x, y, z, wood, paint, 1.0, top=False, sees=0.75) if level < 2 else [self.face([(x[0], y[0], z[0]), (x[1], y[0], z[0]), (x[1], y[0], z[1]), (x[0], y[0], z[1])], wood, paint, 1.0, sees=0.75)]
        if level < 2:
            out.append(self.face([(x[0], y[1], z[0]), (x[1], y[1], z[0]), (x[1], y[0], z[0]), (x[0], y[0], z[0])], wood, paint, 1.0, sees=0.35))
            out.append(self.face([(x[0], y[0], z[1] - 0.03), (x[1], y[0], z[1] - 0.03), (x[1], y[1], z[1] - 0.03), (x[0], y[1], z[1] - 0.03)], self.k.surface("plaster_rough"), self.k.colour("earth_wet"), sees=0.4))
        if level == 0:
            iron, dark = self.k.surface("steel_painted"), self.k.colour("iron")
            for at in (-half * 0.7, half * 0.7):
                out += self.beam((at, 0, z[0] - 0.02), (at, y[0], z[0] - 0.02), 0.018, iron, dark)
                out += self.beam((at, 0, z[0] - 0.18), (at, y[0] + 0.04, z[0] - 0.02), 0.014, iron, dark)
                out += self.beam((at, y[0] - 0.01, z[0] - 0.02), (at, y[0] - 0.01, z[1] - 0.05), 0.014, iron, dark)
        leaves, size, heads, big = ((44, 0.20, 40, 0.12), (20, 0.27, 24, 0.165), (13, 0.31, 15, 0.20))[level]
        green = self.tint("foliage", "broadleaf", 0.95)
        for i in range(int(leaves * wide)):
            at = np.array([(i + rng.random()) / int(leaves * wide) * wide * 0.96 - half * 0.96, rng.uniform(-0.25, -0.13), z[1] - 0.02])
            hangs = i % 3 == 0
            way = unit(np.array([rng.normal(0, 0.4), -0.9 if hangs else rng.uniform(-0.8, 0.0), -0.15 if hangs else 1.0]))
            out.append(self.card(at - way * size * 0.1, way, unit(np.array([0.3 * way[0], -0.8, 0.8])), size * rng.uniform(0.8, 1.15), "foliage", green * rng.uniform(0.75, 1.2), 0.62 if hangs else 0.8, curl=0.35 if hangs else 0.0))
        for i in range(int(heads * wide)):
            v = (i + rng.random()) / int(heads * wide)
            dye = dyes[int(v * 2 * len(dyes)) % len(dyes)]
            hangs = rng.random() < 0.28
            at = (v * wide - half, rng.uniform(-0.36, -0.30) if hangs else rng.uniform(-0.30, -0.14), z[1] + (rng.uniform(-0.12, 0.04) if hangs else rng.uniform(0.07, 0.27)))
            out.append(self.bloom(at, np.array([rng.normal(0, 0.3), -1, 0.4]), big, "umbel", dye))
        c, t = together(out)
        c[:, 1] = np.minimum(c[:, 1], 0.0)
        c[:, 0] = np.clip(c[:, 0], -half - 0.08, half + 0.08)
        # Its place is the foot of the track's own box: 25 cm before the wall, and 16 cm below the sill.
        c[:, 1:3] += (0.25, 0.16)
        return c, t

    # ---- Iron, wood and stone

    def railing(self, level, long=2.2, tall=2.0):
        """On a wall of 0.55 m, with points. Bars every 14 cm, of which one sees every third from afar."""
        iron, dark = self.k.surface("steel_painted"), self.k.colour("iron", 1.15)
        stone, pale = self.k.surface("stone_dressed"), self.k.colour("limestone", 0.75)
        h = long / 2
        out = self.box((-h, h), (-0.17, 0.17), (FOOT, 0.47), stone, pale)
        out += self.box((-h, h), (-0.21, 0.21), (0.47, 0.55), stone, self.k.colour("limestone", 0.9)) if level < 2 else []
        step = (0.1375, 0.1375, 0.275)[level]
        count = round(long / step)
        thick = (0.020, 0.020, 0.030)[level]
        for i in range(count):
            x = -h + (i + 0.5) * step
            if level == 0:
                out += self.beam((x, 0, 0.55), (x, 0, tall - 0.10), thick, iron, dark)
                # A point like a spear's.
                out += [self.face([(x - 0.024, -0.004, tall - 0.10), (x + 0.024, -0.004, tall - 0.10), (x, -0.004, tall + 0.02)], iron, dark), self.face([(x + 0.024, 0.004, tall - 0.10), (x - 0.024, 0.004, tall - 0.10), (x, 0.004, tall + 0.02)], iron, dark)]
            else:
                # The game draws both sides of a face.
                a, b = x - thick / 2, x + thick / 2
                out.append(self.face([(a, 0, 0.55), (b, 0, 0.55), (b, 0, tall), (a, 0, tall)], iron, dark))
        for z in (0.68, tall - 0.22):
            out += self.box((-h, h), (-0.018, 0.018), (z, z + 0.035), iron, dark)
        if level == 0:
            for i in range(count):
                x = -h + (i + 0.5) * step
                # A row of rings between two rails.
                q = np.linspace(0, 2 * np.pi, 9)
                for a, b in zip(q, q[1:]):
                    out += self.beam((x + 0.045 * np.cos(a), 0, tall - 0.32 + 0.045 * np.sin(a)), (x + 0.045 * np.cos(b), 0, tall - 0.32 + 0.045 * np.sin(b)), 0.010, iron, dark)[::2]
            out += self.box((-h, h), (-0.014, 0.014), (tall - 0.42, tall - 0.39), iron, dark)
        return together(out)

    def picket(self, level, long=2.4):
        wood, white = self.k.surface("planks_painted"), self.k.colour("wood_white", 0.78)
        h, out = long / 2, []
        for z in (0.30, 0.74):
            out += self.box((-h, h), (0.012, 0.05), (z, z + 0.08), wood, self.k.colour("wood_white", 0.66), 1.0)
        count = 16 if level < 2 else 8
        half = 0.045 if level < 2 else 0.075
        for i in range(count):
            x = -h + (i + 0.5) * long / count
            own = np.array(white) * self.k.rng.uniform(0.85, 1.06)
            top = 0.98 + self.k.rng.normal(0, 0.008)
            front = [(x - half, -0.012, 0.06), (x + half, -0.012, 0.06), (x + half, -0.012, top - 0.06), (x, -0.012, top), (x - half, -0.012, top - 0.06)]
            back = [(a, 0.010, c) for a, _, c in front][::-1]
            out += [self.face(front, wood, own, 1.0), self.face(back, wood, own * 0.95, 1.0)]
            if level == 0:
                out.append(self.face([(x + half, -0.012, 0.06), (x + half, 0.010, 0.06), (x + half, 0.010, top - 0.06), (x + half, -0.012, top - 0.06)], wood, own * 0.9, 1.0))
                out.append(self.face([(x - half, 0.010, 0.06), (x - half, -0.012, 0.06), (x - half, -0.012, top - 0.06), (x - half, 0.010, top - 0.06)], wood, own * 0.9, 1.0))
        out += self.box((-h - 0.045, -h + 0.045), (0.0, 0.09), (FOOT, 1.06), wood, white, 1.0)
        return together(out)

    def pier(self, level, tall, wide, sheet, colour, cap):
        s, h = self.k.surface(sheet), wide / 2
        out = self.box((-h, h), (-h, h), (FOOT, tall), s, colour, top=level > 1)
        if level < 2:
            out += self.box((-h - 0.04, h + 0.04), (-h - 0.04, h + 0.04), (FOOT, 0.22), s, np.array(colour) * 0.75)
            out += self.box((-h - 0.07, h + 0.07), (-h - 0.07, h + 0.07), (tall, tall + 0.09), s, cap)
            top = (0, 0, tall + 0.24)
            c = [(-h - 0.02, -h - 0.02, tall + 0.09), (h + 0.02, -h - 0.02, tall + 0.09), (h + 0.02, h + 0.02, tall + 0.09), (-h - 0.02, h + 0.02, tall + 0.09)]
            out += [self.face([c[i], c[(i + 1) % 4], top], s, cap) for i in range(4)]
        return together(out)

    def grate(self, fine):
        """Of cast iron, level with the paving, round 0.6 m of earth."""
        iron, dark = self.k.surface("rust"), self.k.colour("steel_graphite", 1.2)
        rust = self.k.colour("rust_dark", 1.3)
        h, z, out = 0.85, 0.035, []
        out.append(self.face([(-h, -h, 0.012), (h, -h, 0.012), (h, h, 0.012), (-h, h, 0.012)], self.k.surface("plaster_rough"), self.k.colour("earth_wet"), sees=0.45))
        for a, b in (((-h, h), (-h, -h + 0.06)), ((-h, h), (h - 0.06, h)), ((-h, -h + 0.06), (-h, h)), ((h - 0.06, h), (-h, h))):
            out += self.box(a, b, (-0.1, z + 0.006), iron, dark, sees=0.85)
        sides, rings = (40, (0.36, 0.52, 0.68)) if fine else (20, (0.36, 0.60))
        for i in range(sides):
            q = 2 * np.pi * i / sides
            way, side = np.array([np.cos(q), np.sin(q)]), np.array([-np.sin(q), np.cos(q)]) * (0.022 if fine else 0.045)
            far = min((h - 0.05) / max(abs(way[0]), abs(way[1])), 1.2)
            a, b = way * 0.34, way * far
            c = [(*(a - side * 0.7), z), (*(b - side), z), (*(b + side), z), (*(a + side * 0.7), z)]
            out.append(self.face(c, iron, dark if i % 3 else rust, sees=0.85))
        for r in rings:
            q = np.linspace(0, 2 * np.pi, 25 if fine else 13)
            for a, b in zip(q, q[1:]):
                at = lambda s, w: (w * np.cos(s), w * np.sin(s), z + 0.003)
                out.append(self.face([at(a, r - 0.02), at(a, r + 0.02), at(b, r + 0.02), at(b, r - 0.02)], iron, dark, sees=0.85))
        return together(out)


def make(k):
    g = Green(k)
    kinds = g.trees()
    three = lambda one, *rest: [one(level, *rest) for level in range(3)]
    k.dice(77)
    for name, tall in (("hedge_low", 1.10), ("hedge_high", 1.35)):
        kinds[name] = three(g.hedge, 2.0, tall)
        kinds[name + "_1"] = three(g.hedge, 1.0, tall)
    for number, (name, wide, tall, colour, bloom) in enumerate((
            ("shrub_a", 1.1, 1.0, "lime_tree", None), ("shrub_b", 1.4, 1.35, "hedge", None), ("shrub_c", 0.95, 0.8, "broadleaf", None),
            ("bloom_white", 1.15, 1.05, "broadleaf", ("umbel", "flower_white", 60, 0.17)), ("bloom_pink", 1.1, 1.0, "hedge", ("rose", "flower_pink", 40, 0.20)),
            ("bloom_red", 0.95, 0.95, "hedge", ("rose", "flower_red", 30, 0.17)))):
        kinds[name] = [g.shrub(level, wide, tall, colour, bloom, number) for level in range(3)]
    for number, (name, dyes) in enumerate((("bed_red", ("flower_red", "flower_white")), ("bed_mixed", ("flower_yellow", "flower_pink", "flower_white")), ("bed_pink", ("flower_pink", "flower_red")))):
        kinds[name] = three(g.bed, dyes, number)
    kinds["rose_a"], kinds["rose_b"] = three(g.rose, 1, "flower_pink"), three(g.rose, 2, "flower_red")
    number = 0
    for wide in (0.84, 1.0, 2.0):
        for word, dyes in (("red", ("flower_red",)), ("pink", ("flower_pink", "flower_white")), ("yellow", ("flower_yellow", "flower_red"))):
            kinds[f"box_{round(wide * 100)}_{word}"] = three(g.window_box, wide, dyes, number)
            number += 1
    kinds["railing"], kinds["picket"] = three(g.railing), three(g.picket)
    kinds["pier_stone"] = three(g.pier, 2.25, 0.5, "stone_dressed", k.colour("limestone", 0.78), k.colour("limestone", 0.92))
    kinds["pier_white"] = three(g.pier, 1.55, 0.5, "plaster_smooth", k.colour("paint_white", 0.88), k.colour("limestone", 0.95))
    kinds["grate"] = low(g.grate)
    say("triangles", {name: [len(one[1]) if one else 0 for one in three_] for name, three_ in kinds.items()})
    return kinds
