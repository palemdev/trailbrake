"""A branch line over the valley of the Rabenkamm: a viaduct of old dressed stone, its ends, a railcar, and what stands beside a line.

The line goes along x, with its middle at y 0. The arches have their springing at 0, and all else on the line has the top of its rails
there, but for piers, whose foot is at 0 and whose top is at their height. `RAIL` of places/rabenkamm/viaduct.py is how far the
rails are above the springing. Piers and embankment go on far into the ground, so that one shape does for several heights.

One hardly ever sees the viaduct from nearer than 50 m, so what is far away has to look right, and is much the same as what is near.
"""
import bpy
import numpy as np

from lib.shapes import moved, shape, together, unit
from lib.solids import FOOT, Solids, whole

BAY = 13.0  # from pier to pier
R = 5.45  # of an arch
RING = 0.68  # how high its stones are
HALF = 2.55  # half as wide as the viaduct
STRING, TOP = 6.35, 7.36  # where the string course below the parapet begins, and where the coping does
RAIL = 6.95
PIERS = (3, 5, 7, 9, 11, 13, 15, 17, 19, 21, 23)
PLINTH = 2.6
DAM = 9.0  # how deep the embankment goes on below the rails


def noise(p, seed):
    """From 0 to 1 for each place, in patches of 1 to 5 m, and the same wherever two faces meet."""
    out = 0
    for i, size in enumerate((5.1, 2.7, 1.3)):
        way = np.random.default_rng(seed * 10 + i).uniform(-1, 1, (3, 3)) * 2 * np.pi / size
        out = out + np.sin(p @ way[0] + 1.3) * np.sin(p @ way[1] + 0.4) + 0.5 * np.sin(p @ way[2])
    return np.clip(0.5 + out / 6, 0, 1)


class Line(Solids):
    def __init__(self, k):
        super().__init__(k)
        s, c = k.surface, k.colour
        self.stone, self.blocks, self.steps = s("stone_dressed"), s("stone_blocks"), s("stone_steps")
        self.pale = np.array(c("sandstone", 0.92)) * (0.93, 1.0, 1.10)
        self.steel, self.glass, self.rusty = s("steel_painted"), s("glass"), s("rust")
        self.gravel, self.grass = k.painted_scan("gravel_floor_02", "Diffuse.jpg", pale=0.5), k.painted_scan("leafy_grass", "Diffuse.jpg")
        self.seed = 1

    # ---- Faces with stains

    def aged(self, p, top=None, foot=None):
        """How dark and how green old stone is: soot in patches, runs of water below `top`, and moss and splashes above `foot`."""
        n, fine = noise(p, self.seed), noise(p * (2.3, 2.3, 0.35), self.seed + 50)
        dark = 0.52 + 0.68 * n
        if top is not None:
            below = np.clip(top - p[:, 2], 0, 50)
            dark = dark * (1 - 0.62 * np.exp(-below / 2.4) * np.clip(2.0 * fine - 0.35, 0, 1))
        colour = self.pale * dark[:, None]
        if foot is not None:
            wet = np.exp(-np.clip(p[:, 2] - foot, 0, 50) / 1.6) * (0.45 + 0.5 * fine)
            colour = colour * (1 - wet[:, None] * (0.58, 0.42, 0.66))
        return colour

    def patch(self, p, ways, sheet, colour, sees, wide=None):
        """A bent grid of places, (rows, columns, 3), counterclockwise when columns go to the right and rows up. Its colour and
        how much it sees are for each place, or functions of the places."""
        p = np.asarray(p, float)
        rows, columns = p.shape[:2]
        flat, wide = p.reshape(-1, 3), wide or self.k.wide(sheet)
        du, dv = np.gradient(p, axis=1), np.gradient(p, axis=0)
        n = unit(np.cross(du, dv).reshape(-1, 3))
        uv = np.column_stack([flat @ np.asarray(ways[0], float), -(flat @ np.asarray(ways[1], float))]) / wide
        uv -= np.floor(uv.min(0))
        i = np.arange(rows * columns).reshape(rows, columns)
        a, b, c, d = i[:-1, :-1].ravel(), i[:-1, 1:].ravel(), i[1:, 1:].ravel(), i[1:, :-1].ravel()
        colour = colour(flat) if callable(colour) else colour
        sees = sees(flat)[:, None] if callable(sees) else sees
        return shape(flat, np.clip(uv, 0, 15.9), n, sees, colour, sheet, 1, np.concatenate([np.column_stack([a, b, c]), np.column_stack([a, c, d])]))

    def wall(self, x, z, y, side, sheet, colour, sees, lean=0.0):
        """Upright, along x, for `side` -1 seen from -y and for 1 from +y. `x` and `z` are the lines of its grid."""
        z = np.asarray(z, float)
        grid = np.array([[(at * -side, y - side * lean * (high - z[-1]), high) for at in x] for high in z])
        return self.patch(grid, ((-side, 0, 0), (0, 0, 1)), sheet, colour, sees)

    # ---- The viaduct

    def arch(self, fine, seed):
        self.seed = seed
        self.k.dice(seed)
        rng, out = self.k.rng, []
        stones = 23
        q = np.linspace(np.pi, 0, stones + 1)
        cos, sin = np.cos(q), np.sin(q)
        # The vault, lighter near both edges.
        across = np.linspace(-HALF, HALF, 5)
        steps = np.arange(0, stones + 1, 1 if fine else 2)
        steps = np.unique(np.append(steps, stones))
        vault = np.array([[(R * cos[i], y, R * sin[i]) for i in steps] for y in across])
        part = self.patch(vault, ((0, 1, 0), (1, 0, 0)), self.stone, lambda p: self.aged(p) * 0.88, lambda p: 0.36 + 0.24 * (np.abs(p[:, 1]) / HALF) ** 3)
        corners = part[0]
        corners[:, 3] = np.tile((np.pi - q[steps]) * R / 1.7, len(across))
        corners[:, 4] = np.repeat((across + HALF) / 1.7, len(steps))
        corners[:, 5:8] = -np.column_stack([corners[:, 0], np.zeros(len(corners)), corners[:, 2]]) / R
        out.append(self.facing(part))
        for side in (-1, 1):
            y = side * HALF
            ring = side * (HALF + 0.07)
            # The stones of the ring, each of a colour of its own, and the keystone larger.
            for i in range(stones):
                key = i == stones // 2
                far = R + RING + (0.22 if key else 0.0)
                push = side * (HALF + (0.16 if key else 0.07))
                c = [(R * cos[i], push, R * sin[i]), (R * cos[i + 1], push, R * sin[i + 1]), (far * cos[i + 1], push, far * sin[i + 1]), (far * cos[i], push, far * sin[i])]
                tone = self.pale * rng.uniform(0.72, 1.24) * (1 - 0.16 * noise(np.array([c[2]]), seed + 9)[0])
                out.append(self.face(c if side < 0 else c[::-1], self.steps, tone, sees=0.86))
                if fine or key:
                    a, b = c[3], c[2]
                    lip = [a, b, (b[0], y, b[2]), (a[0], y, a[2])]
                    out.append(self.face(lip if side < 0 else lip[::-1], self.steps, tone * 0.9, sees=0.8))
            # Between the ring and the string course, in columns that follow the ring.
            far = R + RING - 0.03
            x = far * cos
            low = far * sin
            outer = np.linspace(-BAY / 2, -far, 3)[:-1]
            x = np.concatenate([outer, x, -outer[::-1]])
            low = np.concatenate([[0, 0], low, [0, 0]])
            up = np.linspace(0, 1, 5)
            grid = np.array([[(a, y, b + (STRING - b) * share) for a, b in zip(x, low)] for share in up])
            grid = grid if side < 0 else grid[:, ::-1]
            out.append(self.patch(grid, ((-side, 0, 0), (0, 0, 1)), self.stone, lambda p: self.aged(p, STRING), lambda p: np.clip(0.92 - 0.25 * np.exp(-(STRING - p[:, 2]) / 0.4), 0, 1)))
        return together(out + self.deck(fine))

    @staticmethod
    def facing(part):
        """The same with its triangles turned to where its normals look."""
        c, t = part
        flat = np.cross(c[t[:, 1], :3] - c[t[:, 0], :3], c[t[:, 2], :3] - c[t[:, 0], :3])
        wrong = (flat * c[t[:, 0], 5:8]).sum(1) < 0
        t = t.copy()
        t[wrong] = t[wrong][:, ::-1]
        return c, t

    def deck(self, fine):
        """What is above the arch: string course, parapet with its coping, ballast and rails."""
        out, along = [], np.linspace(-BAY / 2, BAY / 2, 6)
        wide = HALF + 0.20
        for side in (-1, 1):
            grey = lambda p: self.aged(p, TOP + 0.2) * 0.96
            out.append(self.wall(along, (STRING, STRING + 0.30), side * wide, side, self.steps, lambda p: self.aged(p) * 0.92, 0.88))
            under = [(-BAY / 2, side * wide, STRING), (BAY / 2, side * wide, STRING), (BAY / 2, side * HALF, STRING - 0.10), (-BAY / 2, side * HALF, STRING - 0.10)]
            out.append(self.face(under if side > 0 else under[::-1], self.steps, self.pale * 0.7, sees=0.35))
            ledge = [(-BAY / 2, side * wide, STRING + 0.30), (BAY / 2, side * wide, STRING + 0.30), (BAY / 2, side * HALF, STRING + 0.36), (-BAY / 2, side * HALF, STRING + 0.36)]
            out.append(self.face(ledge if side < 0 else ledge[::-1], self.steps, self.pale * 0.62, sees=0.9))
            out.append(self.wall(along, (STRING + 0.3, TOP), side * HALF, side, self.stone, grey, 0.9))
            out.append(self.wall(along, (STRING + 0.3, TOP), side * (HALF - 0.42), -side, self.stone, grey, 0.75))
            # Coping, stone by stone: some lean or have moss.
            count = 10 if fine else 5
            edge = np.linspace(-BAY / 2, BAY / 2, count + 1)
            for a, b in zip(edge[:-1], edge[1:]):
                tone = self.pale * self.k.rng.uniform(0.75, 1.15) * ((1, 1, 1) if self.k.rng.uniform() < 0.7 else (0.72, 0.80, 0.55))
                y = sorted((side * (HALF + 0.09), side * (HALF - 0.51)))
                out += self.box((a + 0.012, b - 0.012), y, (TOP, TOP + 0.2), self.steps, tone, sees=0.95)[0:5:1 if fine else 2]
        return out + self.track(BAY, fine, HALF - 0.42, RAIL)

    def track(self, long, fine, half, top=0.0):
        """Ballast, sleepers and rails, of which the tops are at `top`."""
        out = []
        dirt = np.array((0.40, 0.36, 0.32))
        bed = [(-half, -0.42), (-1.55, -0.20), (1.55, -0.20), (half, -0.42)]
        x = np.linspace(-long / 2, long / 2, 7 if fine else 4)
        grid = np.array([[(a, y, top + z) for a in x] for y, z in bed])
        rusty = lambda p: dirt * (0.8 + 0.4 * noise(p + (0, 0, self.seed), 5))[:, None] * np.where(np.abs(p[:, 1:2]) < 1.6, 0.85, 1.0)
        out.append(self.patch(grid, ((1, 0, 0), (0, 1, 0)), self.gravel, rusty, 0.85, 1.6))
        if fine:
            count = round(long / 0.65)
            for i in range(count):
                a = -long / 2 + (i + 0.5) * long / count
                brown = np.array(self.k.colour("bark")) * self.k.rng.uniform(0.6, 1.1)
                out += self.box((a - 0.12, a + 0.12), (-1.25, 1.25), (top - 0.25, top - 0.135), self.k.surface("planks_grey"), brown, sees=0.85)
        for y in (-0.7525, 0.7525):
            for side in (-1, 1):
                out.append(self.face([(side * long / 2, y + side * 0.035, top - 0.16), (-side * long / 2, y + side * 0.035, top - 0.16), (-side * long / 2, y + side * 0.035, top), (side * long / 2, y + side * 0.035, top)], self.rusty, self.k.colour("rust_dark"), sees=0.7))
            out.append(self.face([(-long / 2, y - 0.036, top), (long / 2, y - 0.036, top), (long / 2, y + 0.036, top), (-long / 2, y + 0.036, top)], self.steel, self.k.colour("steel_grey", 1.1), sees=1.0))
        return out

    def shaft(self, x, y, z, lean, sheet, foot, top, tone=1.0, rows=None):
        """Four faces that lean inwards going up. `x` and `y` are half as wide as it is at the top."""
        rows = np.linspace(*z, rows or max(2, int(np.ceil((z[1] - z[0]) / 1.6)) + 1))
        out = []
        colour, sees = lambda p: self.aged(p, top, foot) * tone, lambda p: np.clip(0.62 + 0.10 * (p[:, 2] - foot), 0.4, 0.9)
        for turn in range(4):
            across, deep = (x, y) if turn % 2 == 0 else (y, x)
            c, s = np.cos(turn * np.pi / 2), np.sin(turn * np.pi / 2)
            columns = np.linspace(-1, 1, max(2, round(2 * across / 1.7) + 1))
            grid = np.array([[(u * (across + lean * (z[1] - high)), -(deep + lean * (z[1] - high)), high) for u in columns] for high in rows])
            grid = np.stack([c * grid[..., 0] - s * grid[..., 1], s * grid[..., 0] + c * grid[..., 1], grid[..., 2]], -1)
            out.append(self.patch(grid, ((c, s, 0), (0, 0, 1)), sheet, colour, sees))
        return out

    def ledge(self, x, y, z, tone=1.0):
        return self.box((-x, x), (-y, y), z, self.steps, self.pale * tone, sees=0.82)

    def pier(self, fine, high):
        """Its foot, some 2 m of which may be in the ground, its shaft, its impost, and the pilaster that goes on up to the parapet."""
        self.seed = 20 + high
        self.k.dice(high)
        x, lean = BAY / 2 - R + 0.06, 1 / 45
        up = min(PLINTH, high * 0.6)
        out = self.shaft(x + lean * (high - up) + 0.28, HALF + lean * (high - up) + 0.28, (-1.5, up), 0.0, self.blocks, up - 1.3, up, 1.05)
        out += self.ledge(x + lean * (high - up) + 0.34, HALF + lean * (high - up) + 0.34, (up, up + 0.16), 0.85)
        out += self.shaft(x, HALF + 0.02, (up + 0.1, high - 0.36), lean, self.stone, up - 1.3, high - 0.3)
        out += self.ledge(x + 0.10, HALF + 0.14, (high - 0.40, high - 0.22), 0.95) + self.ledge(x + 0.22, HALF + 0.26, (high - 0.22, high + 0.02), 1.05)
        for side in (-1, 1):
            # The pilaster, and a refuge for men on the line above it.
            y = sorted((side * HALF, side * (HALF + 0.30)))
            for a, b in ((0.0, 0.5), (0.5, 1.0)):
                z = (high + a * STRING, high + b * STRING)
                part = self.box((-0.85, 0.85), y, z, self.stone, sees=0.86, top=False)
                for corners, _ in part:
                    corners[:, 9:12] = self.aged(corners[:, :3], high + STRING) * 0.2
                out += part
            y = sorted((side * (HALF - 0.42), side * (HALF + 0.42)))
            out += self.box((-1.1, 1.1), y, (high + STRING - 0.12, high + STRING + 0.34), self.steps, self.pale * 0.9, sees=0.8)
            out += self.box((-1.0, 1.0), y, (high + STRING + 0.34, high + TOP + 0.12), self.stone, self.pale * 0.88, sees=0.9)
            y = sorted((side * (HALF - 0.52), side * (HALF + 0.52)))
            out += self.box((-1.12, 1.12), y, (high + TOP + 0.12, high + TOP + 0.36), self.steps, self.pale * 1.05, sees=0.95)
        return together(out)

    def abutment(self, fine):
        """The solid end of the viaduct, 9 m of it from 0 to +x, with wings that go down with the embankment. Its rails are at 0."""
        self.seed = 41
        self.k.dice(41)
        base, out = -RAIL, []
        parts = self.shaft(4.5, HALF + 0.06, (-DAM - 5, STRING - RAIL), 0.0, self.stone, -DAM - 5, STRING - RAIL)
        out += [moved(one, (4.5, 0, 0)) for one in parts]
        for x in (0.0, 9.0):
            block = self.box((x - 0.95, x + 0.95), (-HALF - 0.40, HALF + 0.40), (-DAM - 5, STRING - RAIL), self.stone, sees=0.85, top=False)
            for corners, _ in block:
                corners[:, 9:12] = self.aged(corners[:, :3], STRING - RAIL) * 0.2
            out += block
            for side in (-1, 1):
                y = sorted((side * (HALF - 0.42), side * (HALF + 0.55)))
                out += self.box((x - 1.1, x + 1.1), y, (base + STRING, base + TOP + 0.35), self.stone, self.pale * 0.92, sees=0.9)
                y = sorted((side * (HALF - 0.52), side * (HALF + 0.66)))
                out += self.box((x - 1.22, x + 1.22), y, (base + TOP + 0.35, base + TOP + 0.62), self.steps, self.pale * 1.05, sees=0.95)
        for side in (-1, 1):
            y = sorted((side * (HALF - 0.42), side * HALF))
            out += self.box((0, 9), y, (base + STRING, base + TOP), self.stone, self.pale * 0.85, sees=0.88)
            y = sorted((side * (HALF - 0.51), side * (HALF + 0.09)))
            out += self.box((0, 9), y, (base + TOP, base + TOP + 0.2), self.steps, self.pale, sees=0.95)
            y = sorted((side * HALF, side * (HALF + 0.22)))
            out += self.box((0, 9), y, (base + STRING, base + STRING + 0.3), self.steps, self.pale * 0.92, sees=0.85)
            # A wing wall, which steps down along the slope of the embankment.
            for i in range(4):
                a, b, z = 9.0 + 1.7 * i, 9.0 + 1.7 * (i + 1), -0.15 - 1.05 * i
                y = sorted((side * (HALF + 0.5 + 1.75 * i), side * (HALF + 0.5 + 1.75 * (i + 1))))
                out += self.box((8.6, 9.3), y, (-DAM - 3, z), self.stone, self.pale * (0.9 - 0.05 * i), sees=0.8)
                out += self.box((8.5, 9.4), y, (z, z + 0.16), self.steps, self.pale * 0.95, sees=0.9)
        out += [moved(one, (4.5, 0, 0)) for one in self.track(9.0, fine, HALF - 0.42)]
        return together(out)

    def dam(self, fine, seed):
        """10 m of embankment below grass, or of a line on level ground: its sides go on far below the rails."""
        self.seed = seed
        self.k.dice(seed)
        out = self.track(10.0, fine, 2.05)
        x = np.linspace(-5, 5, 6)
        for side in (-1, 1):
            rows = []
            for y, z in ((2.0, -0.40), (2.9, -0.55), (5.0, -1.9), (8.5, -4.1), (12.5, -6.6), (16.5, -DAM)):
                # The ends of all pieces are the same, so that they fit.
                bump = 0.22 * (noise(np.column_stack([x, np.full(6, y), np.full(6, z)]), seed) - 0.5) * np.sin(np.pi * np.linspace(0, 1, 6)) * (y > 3)
                rows.append([(a, side * y, z + b) for a, b in zip(x, bump)])
            grid = np.array(rows)
            grid = grid if side > 0 else grid[::-1]
            green = lambda p: np.array(self.green) * (0.86 + 0.28 * noise(p / 2.5, seed + 3))[:, None]
            out.append(self.facing_up(self.patch(grid, ((1, 0, 0), (0, 1, 0)), self.grass, green, 0.88, 3.0)))
        return together(out)

    # As dark as the land around it looks in the game, which has its own colour below the same scan.
    green = (0.165, 0.215, 0.150)

    def facing_up(self, part):
        c, t = part
        c[:, 5:8] *= np.sign(c[:, 7:8] + 1e-9)
        return self.facing(part)

    # ---- The tunnel

    def portal(self, fine):
        """A front of stone in the plane x = 0, which one sees from -x, with a dark hole. The line goes in along +x."""
        self.seed = 60
        self.k.dice(60)
        out, r, spring, n = [], 2.45, 2.9, 13
        q = np.linspace(np.pi, 0, n + 1)
        hole = [(-r, -1.0)] + [(r * np.cos(a), spring + r * np.sin(a)) for a in q] + [(r, -1.0)]
        # From -x, the right is at -y.
        at = lambda u, z, x=0.0: (x, -u, z)
        dark = np.array(self.k.colour("soot"))
        out.append(self.fan([at(u, z, 5.0) for u, z in hole], (-1, 0, 0), self.steel, dark * 0.4, 0.05))
        for (a, za), (b, zb) in zip(hole[:-1], hole[1:]):
            c = [at(a, za), at(a, za, 5.0), at(b, zb, 5.0), at(b, zb)]
            part = self.face(c, self.stone, self.pale * 0.35, sees=0.3)
            part[0][1:3, 8:12] *= 0.12
            middle = np.mean(c, 0) - (2.5, 0, spring)
            part[0][:, 5:8] = unit(np.array([[0, -middle[1], -middle[2]]]))
            out.append(self.facing(part))
        for i in range(n):
            far = r + 0.75 + 0.2 * (i == n // 2)
            c = [(rr * np.cos(q[j]), spring + rr * np.sin(q[j])) for rr, j in ((r, i), (r, i + 1), (far, i + 1), (far, i))]
            part = self.face([at(u, z, -0.12) for u, z in c][::-1], self.steps, self.pale * self.k.rng.uniform(0.7, 1.15), sees=0.85)
            part[0][:, 5:8] = (-1, 0, 0)
            out.append(self.facing(part))
        # The wall round it, in columns.
        top, wide = 7.4, 8.0
        arch = [(r * np.cos(a), spring + r * np.sin(a)) for a in q]
        u = np.array([-wide, -5.5, -r - 0.01] + [a for a, _ in arch] + [r + 0.01, 5.5, wide])
        low = np.array([-6.0, -6.0, -6.0] + [b for _, b in arch] + [-6.0, -6.0, -6.0])
        grid = np.array([[at(a, b + (top - b) * share) for a, b in zip(u, low)] for share in np.linspace(0, 1, 7)])
        out.append(self.facing(self.toward(self.patch(grid, ((0, -1, 0), (0, 0, 1)), self.stone, lambda p: self.aged(p, top, 0.0), 0.85), (-1, 0, 0))))
        out += self.box((-0.35, 0.6), (-wide - 0.2, wide + 0.2), (top, top + 0.3), self.steps, self.pale * 0.95, sees=0.9)
        out += self.box((-0.1, 0.5), (-wide, wide), (top + 0.3, top + 1.0), self.stone, self.pale * 0.85, sees=0.9)
        for y in (-wide + 0.6, wide - 0.6, -3.9, 3.9):
            out += self.box((-0.4, 0.1), (y - 0.6, y + 0.6), (-6.0, top), self.stone, self.pale * 0.85, sees=0.85)
        return together(out)

    @staticmethod
    def toward(part, n):
        part[0][:, 5:8] = n
        return part

    def fan(self, corners, n, sheet, colour, sees):
        c = np.asarray(corners, float)
        middle = c.mean(0)
        part = shape(np.vstack([middle, c]), np.full((len(c) + 1, 2), 0.5), n, sees, colour, sheet, 1, [[0, 1 + i, 1 + (i + 1) % len(c)] for i in range(len(c))])
        return self.facing(part)

    def hill(self, fine):
        """The ground above the tunnel, from the portal at 0 on to +x. Its top is level, so that a slope swallows it."""
        self.seed = 70
        rows = []
        # No corner may be 100 m or more from the origin, or the game refuses the whole file.
        x = np.linspace(0, 88, 23)
        for y in np.linspace(-34, 34, 25):
            line = []
            for a in x:
                # Steep at the front beside the portal, and round at the sides.
                side = np.clip((abs(y) - 7.5) / 26.5, 0, 1)
                z = 8.3 - 15.0 * (side * side * (3 - 2 * side)) + 1.4 * np.sin(np.pi * min(a / 60, 1)) * (1 - side)
                # Its far end goes down into the slope.
                z -= 9.0 * np.clip((a - 52) / 36, 0, 1) ** 1.5
                z += 1.1 * (noise(np.array([[a / 6, y / 6, 0.0]]), 71)[0] - 0.5) * min(a / 12, 1)
                line.append((a + 0.25 + (4.0 * side if a < 1 else 0), y, z))
            # The slope beside the portal, which goes down into the land.
            rows.append([(0.25 - 7.0 * side, y, -8.0), *line])
        green = lambda p: np.array(self.green) * (0.86 + 0.28 * noise(p / 3, 72))[:, None]
        return self.facing_up(self.patch(np.array(rows), ((1, 0, 0), (0, 1, 0)), self.grass, green, 0.9, 4.6))

    # ---- The railcar

    def ring(self, long, wide, corner, steps=4):
        """A rectangle with round corners, counterclockwise from above."""
        out = []
        for sx, sy, begin in ((1, -1, -np.pi / 2), (1, 1, 0), (-1, 1, np.pi / 2), (-1, -1, np.pi)):
            for a in begin + np.linspace(0, np.pi / 2, steps + 1):
                out.append((sx * (long / 2 - corner[0]) + corner[0] * np.cos(a), sy * (wide / 2 - corner[1]) + corner[1] * np.sin(a)))
        return np.array(out)

    def hull(self, rings, sheet, colours, sees):
        """A skin over outlines at several heights: `rings` is a list of an outline and its height."""
        out, n = [], len(rings[0][0])
        for (low, za), (high, zb), colour, s in zip(rings[:-1], rings[1:], colours, sees):
            place = np.concatenate([np.column_stack([low, np.full(n, za)]), np.column_stack([high, np.full(n, zb)])])
            i, j = np.arange(n), (np.arange(n) + 1) % n
            t = np.concatenate([np.column_stack([i, j, n + j]), np.column_stack([i, n + j, n + i])])
            edge = np.roll(low, -1, 0) - np.roll(low, 1, 0)
            out_ = unit(np.column_stack([edge[:, 1], -edge[:, 0]]))
            flat = np.hypot(*(low - high).T).mean()
            up = flat / max(np.hypot(flat, zb - za), 1e-6)
            normal = np.column_stack([out_ * np.sqrt(1 - up * up), np.full(n, up)])
            along = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(low, axis=0).T))]) / 2.0
            uv = np.column_stack([np.tile(along, 2) % 15, np.concatenate([np.full(n, za), np.full(n, zb)]) / 2.0])
            out.append(shape(place, np.clip(uv, 0, 15.9), np.vstack([normal, normal]), s, colour, sheet, 1, t))
        return out

    def railcar(self, fine):
        """A small diesel railcar on two axles, 13.4 m long, as country lines had them. It is nobody's: red, with a cream stripe."""
        c = self.k.colour
        self.k.dice(80)
        red, deep, cream, grey, black = (np.array(c(*one)) for one in (("steel_red", 1.0), ("steel_red", 0.72), ("paint_cream", 0.9), ("steel_graphite", 1.1), ("iron", 0.55)))
        long, wide = 13.4, 2.86
        body = self.ring(long, wide, (0.95, 0.42))
        inset = lambda by, end: self.ring(long - 2 * end, wide - 2 * by, (0.95, 0.42))
        rings = [(inset(0.10, 0.15), 0.52), (body, 0.92), (body, 1.86), (body, 1.99), (body, 2.86), (inset(0.02, 0.06), 3.02), (inset(0.02, 0.06), 3.08)]
        out = self.hull(rings, self.steel, [deep, red, cream, red, red, cream], [0.45, 0.72, 0.85, 0.88, 0.9, 0.9])
        # The roof, round.
        roof = [(inset(0.00, 0.03), 3.08)] + [(inset(0.08 + 0.62 * s, 0.10 + 1.0 * s), 3.08 + 0.46 * (1 - (1 - s) ** 2)) for s in (0.0, 0.25, 0.6, 1.0)]
        out += self.hull(roof, self.steel, [grey] * 4, [0.95] * 4)
        top = np.column_stack([roof[-1][0], np.full(len(body), roof[-1][1])])
        out.append(self.fan(top, (0, 0, 1), self.steel, grey, 1.0))
        out.append(self.fan(np.column_stack([rings[0][0], np.full(len(body), 0.52)]), (0, 0, -1), self.steel, black, 0.15))
        pane = np.array(c("glass"))
        rubber = np.array(c("rubber"))
        for side in (-1, 1):
            y = side * (wide / 2 + 0.012)
            def panel(a, b, low, high, colour, sheet=self.steel, off=0.0, sees=0.9):
                q = [(a, y + side * off, low), (b, y + side * off, low), (b, y + side * off, high), (a, y + side * off, high)]
                out.append(self.face(q if side < 0 else q[::-1], sheet, colour, sees=sees))
            for i in range(6):
                a = -3.95 + i * 1.34
                panel(a - 0.055, a + 1.255, 2.045, 2.825, rubber)
                panel(a, a + 1.2, 2.10, 2.77, pane, self.glass, 0.006)
                if fine:
                    panel(a, a + 1.2, 2.56, 2.585, cream * 0.8, off=0.012)
            for a in (-5.35, 4.50):
                # A door with two leaves, whose panes are high.
                panel(a - 0.03, a + 0.93, 0.80, 2.88, deep * 0.55)
                for b in (a, a + 0.46):
                    panel(b, b + 0.44, 0.84, 2.84, red * 0.93, off=0.008)
                    panel(b + 0.08, b + 0.36, 1.75, 2.70, pane, self.glass, 0.014)
                out += self.box((a - 0.02, a + 0.92), sorted((y, side * (wide / 2 - 0.05) + side * 0.18)), (0.42, 0.47), self.steel, black, sees=0.5)
            # The number, below the third window.
            if fine:
                out += self.text("VT 7", (-0.35 * -side * -1, y + side * 0.012, 1.28), 0.30, side, cream)
        for end in (-1, 1):
            x = end * (long / 2 + 0.012)
            def front(a, b, low, high, colour, sheet=self.steel, off=0.0, sees=0.9):
                q = [(x + end * off, a, low), (x + end * off, b, low), (x + end * off, b, high), (x + end * off, a, high)]
                out.append(self.face(q if end > 0 else q[::-1], sheet, colour, sees=sees))
            front(-0.98, 0.98, 2.02, 2.86, rubber)
            for a in (-0.95, 0.02):
                front(a, a + 0.93, 2.06, 2.82, pane, self.glass, 0.006)
            # Lamps, buffers, coupling.
            for y_, z, r in ((-0.86, 1.22, 0.13), (0.86, 1.22, 0.13), (0, 3.0, 0.10)):
                ring = [(x + end * 0.03, y_ + r * np.cos(q), z + r * np.sin(q)) for q in np.arange(10) * np.pi / 5]
                out.append(self.fan(ring, (end, 0, 0), self.steel, np.array(c("steel_white", 1.2)), 0.95))
            for y_ in (-0.88, 0.88):
                out += self.log((end * (long / 2 - 0.1), y_, 0.94), (end * (long / 2 + 0.38), y_, 0.94), 0.085, 8, self.steel, colour=black, sees=0.7)
                ring = [(end * (long / 2 + 0.40), y_ + 0.21 * np.cos(q), 0.94 + 0.21 * np.sin(q)) for q in np.arange(12) * np.pi / 6]
                out += [self.fan(ring, (end, 0, 0), self.steel, black * 1.8, 0.8), self.fan(ring, (-end, 0, 0), self.steel, black, 0.5)]
            out += self.box(sorted((end * (long / 2 - 0.1), end * (long / 2 + 0.22))), (-0.09, 0.09), (0.86, 1.02), self.steel, black, sees=0.6)
            out += self.box(sorted((end * (long / 2 - 0.35), end * (long / 2 - 0.05))), (-1.15, 1.15), (0.24, 0.60), self.steel, deep * 0.6, sees=0.5)
        # Below: a frame, tanks, wheels.
        out += self.box((-1.5, 1.7), (-1.15, 1.15), (0.32, 0.60), self.steel, black * 1.3, sees=0.3) + self.box((-4.9, 4.9), (-0.95, 0.95), (0.45, 0.62), self.steel, black, sees=0.2)
        for at in (-3.55, 3.55):
            for y_ in (-0.80, 0.68):
                out += self.log((at, y_, 0.44), (at, y_ + 0.12, 0.44), 0.44, 16 if fine else 10, self.rusty, colour=self.k.colour("rust_dark"), sees=0.35)
                side = np.sign(y_)
                ring = [(at + 0.43 * np.cos(q), side * 0.805, 0.44 + 0.43 * np.sin(q)) for q in np.arange(12) * np.pi / 6]
                out.append(self.fan(ring, (0, side, 0), self.rusty, self.k.colour("rust_dark", 1.2), 0.4))
                out += self.box((at - 0.55, at + 0.55), sorted((side * 0.95, side * 1.12)), (0.36, 0.60), self.steel, black * 1.4, sees=0.4)
        # On the roof: vents and the exhaust.
        for at in (-3.8, -1.2, 1.4, 4.0):
            out += self.box((at - 0.28, at + 0.28), (-0.2, 0.2), (3.50, 3.68), self.steel, grey * 1.15, sees=0.98)
        out += self.log((2.6, 0.55, 3.4), (2.6, 0.55, 3.86), 0.07, 8, self.rusty, colour=self.k.colour("rust_dark"))
        return together(out)

    # ---- What stands beside a line

    def text(self, words, at, size, side, colour):
        """Letters as shapes, on a wall that looks to `side` along y, with their middle at `at`."""
        curve = bpy.data.curves.new("words", "FONT")
        curve.body, curve.size, curve.resolution_u, curve.align_x, curve.align_y = words, size, 1, "CENTER", "CENTER"
        thing = bpy.data.objects.new("words", curve)
        bpy.context.scene.collection.objects.link(thing)
        bpy.context.view_layer.update()
        mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        mesh.calc_loop_triangles()
        v = np.array([p.co[:] for p in mesh.vertices])
        t = np.array([p.vertices[:] for p in mesh.loop_triangles])
        bpy.data.objects.remove(thing)
        place = np.column_stack([-side * v[:, 0], np.zeros(len(v)), v[:, 1]]) + at
        return [self.facing(shape(place, np.full((len(v), 2), 0.5), (0, side, 0), 0.9, colour, self.steel, 1, t))]

    def signal_box(self, fine):
        """Brick below, wood and glass above, under a roof of slate. The line is at -y."""
        k, c = self.k, self.k.colour
        k.dice(90)
        brick, wood, slate, plain = k.surface("brick_old"), k.surface("planks_painted"), k.surface("tiles_slate"), k.surface("planks_painted")
        x, y, floor, eaves = (-3.4, 3.4), (-1.9, 1.9), 2.9, 5.35
        cream, green = np.array(c("wood_white", 0.80)), np.array(c("wood_green", 0.75))
        out = self.box((x[0] - 0.08, x[1] + 0.08), (y[0] - 0.08, y[1] + 0.08), (-6.0, 0.35), self.stone, self.pale * 0.75)
        out += self.box(x, y, (0.35, floor), brick, c("brick_brown", 1.15), top=False)
        out += self.box((x[0] - 0.12, x[1] + 0.12), (y[0] - 0.12, y[1] + 0.12), (floor, floor + 0.18), wood, green, sees=0.8)
        out += self.box(x, y, (floor + 0.18, floor + 1.0), wood, cream, top=False, sees=0.85)
        out += self.box((x[0] + 0.02, x[1] - 0.02), (y[0] + 0.02, y[1] - 0.02), (floor + 1.0, eaves - 0.2), self.glass, c("glass"), top=False, sees=0.9)
        out += self.box(x, y, (eaves - 0.22, eaves), wood, cream, top=False, sees=0.7)
        posts = [(a, b) for b in y for a in np.linspace(*x, 8)] + [(a, b) for a in x for b in np.linspace(*y, 5)[1:-1]]
        for a, b in posts:
            out += self.box((a - 0.05, a + 0.05), (b - 0.05, b + 0.05), (floor + 1.0, eaves - 0.2), wood, cream, top=False, sees=0.85)
        for a, b in ((x[0] - 0.04, x[1] + 0.04),):
            for at in y:
                out += self.box((a, b), (at - 0.05, at + 0.05), (floor + 1.62, floor + 1.67), wood, cream, sees=0.85)
        # A hipped roof.
        o, ridge = 0.65, 6.9
        low = [(x[0] - o, y[0] - o, eaves - 0.1), (x[1] + o, y[0] - o, eaves - 0.1), (x[1] + o, y[1] + o, eaves - 0.1), (x[0] - o, y[1] + o, eaves - 0.1)]
        a, b = (-1.5, 0, ridge), (1.5, 0, ridge)
        tone = np.array(c("slate", 1.0))
        for q in ([low[0], low[1], b, a], [low[1], low[2], b], [low[2], low[3], a, b], [low[3], low[0], a]):
            out.append(self.face(q, slate, tone * k.rng.uniform(0.92, 1.08), sees=0.97))
        out.append(self.face(low[::-1], wood, cream * 0.6, sees=0.35))
        out += self.box((1.9, 2.45), (0.5, 1.05), (5.6, 7.7), brick, c("brick_brown"))
        out += self.box((x[1], x[1] + 1.1), (y[0] - 0.08, y[1] + 0.08), (-6.0, 0.02), self.stone, self.pale * 0.7)
        # Windows below, a stair and its door at the end.
        for at in (-1.9, 0.4):
            for z0, z1, paint, sheet, off in ((1.0, 2.25, cream, wood, 0.03), (1.08, 2.17, np.array(c("glass")), self.glass, 0.05)):
                w = 0.55 if off < 0.04 else 0.47
                out.append(self.face([(at - w, y[0] - off, z0), (at + w, y[0] - off, z0), (at + w, y[0] - off, z1), (at - w, y[0] - off, z1)], sheet, paint, sees=0.85))
        for i in range(12 if fine else 6):
            step = 12 if fine else 6
            s = (i + 1) / step
            out += self.box((x[1] + 0.05, x[1] + 0.95), (1.7 - 3.2 * s, 1.7 - 3.2 * s + 3.4 / step), (floor * s - 0.05, floor * s + 0.02), k.surface("planks_grey"), c("planks_grey"), sees=0.8)
        out += self.box((x[1], x[1] + 1.0), (-1.9, -1.0), (floor - 0.05, floor + 0.05), k.surface("planks_grey"), c("planks_grey"))
        for at in (0.95,):
            out += self.beam((x[1] + at, 1.8, 0.9), (x[1] + at, -1.4, floor + 0.95), 0.06, wood, green) + self.beam((x[1] + at, -1.9, floor + 0.95), (x[1] + at, -1.4, floor + 0.95), 0.06, wood, green)
            for b, z in ((1.8, 0.0), (0.2, 1.5), (-1.85, floor)):
                out += self.beam((x[1] + at, b, z - 0.3), (x[1] + at, b, z + 0.95), 0.07, wood, green)
        out += self.box((-1.55, 1.55), (y[0] - 0.17, y[0] - 0.12), (floor + 0.28, floor + 0.80), wood, np.array(c("wood_blue", 0.35)), sees=0.9)
        if fine:
            out += self.text("Rabenkamm", (0, y[0] - 0.185, floor + 0.53), 0.42, -1, np.array(c("wood_white")))
        return together(out)

    def halt(self, fine):
        """A platform of 24 m with a shelter, a bench, a lamp and its name. The line is at -y, 1.65 m before the platform's edge."""
        k, c = self.k, self.k.colour
        k.dice(95)
        near, far, up = 1.65, 4.6, 0.38
        out = self.box((-12, 12), (near + 0.18, far), (-6.0, up - 0.04), self.stone, self.pale * 0.72, top=False)
        x = np.linspace(-12, 12, 9)
        grid = np.array([[(a, b, up) for a in x] for b in (near + 0.3, 3.2, far)])
        out.append(self.patch(grid, ((1, 0, 0), (0, 1, 0)), self.gravel, lambda p: np.array((0.66, 0.60, 0.52)) * (0.75 + 0.5 * noise(p, 6))[:, None], 0.9, 2.2))
        for a in np.arange(-12, 12, 1.5):
            out += self.box((a + 0.01, a + 1.49), (near, near + 0.42), (up - 0.16, up + 0.01), self.steps, self.pale * k.rng.uniform(0.85, 1.2), sees=0.92)
        # The shelter, open to the line.
        wood, brown, post = k.surface("planks_painted"), np.array(c("door_brown", 1.1)), k.surface("timber_beam")
        a, b, y0, y1 = -8.2, -4.0, 2.75, 4.5
        out.append(self.face([(b, y1, -1), (a, y1, -1), (a, y1, 2.6), (b, y1, 2.6)], wood, brown))
        out.append(self.face([(a, y1 - 0.06, up), (b, y1 - 0.06, up), (b, y1 - 0.06, 2.6), (a, y1 - 0.06, 2.6)], wood, brown * 0.8, sees=0.4))
        for at, turn in ((a, 1), (b, -1)):
            q = [(at, y1, up - 0.4), (at, y0, up - 0.4), (at, y0, 2.8), (at, y1, 2.55)]
            out += [self.face(q[::turn], wood, brown), self.face([(u + 0.05 * turn, v, w) for u, v, w in q[::-turn]], wood, brown * 0.8, sees=0.4)]
            out += self.beam((at, y0, 0.2), (at, y0, 2.8), 0.12, post, c("timber_beam"))
        roof = [(a - 0.5, y0 - 0.7, 3.0), (b + 0.5, y0 - 0.7, 3.0), (b + 0.5, y1 + 0.4, 2.55), (a - 0.5, y1 + 0.4, 2.55)]
        out += [self.face(roof, k.surface("tiles_slate"), c("slate", 1.1), sees=0.97), self.face([(u, v, w - 0.12) for u, v, w in roof[::-1]], wood, brown * 0.7, sees=0.35)]
        out += self.box((a - 0.5, b + 0.5), (y0 - 0.72, y0 - 0.68), (2.84, 3.02), wood, c("wood_white", 0.7), sees=0.9)
        out += self.box((a + 0.3, b - 0.3), (y1 - 0.5, y1 - 0.1), (up + 0.40, up + 0.46), k.surface("planks_grey"), c("planks_grey"), sees=0.5)
        # Name, lamp, fence behind.
        for at in (1.2, 4.4):
            out += self.box((at - 0.05, at + 0.05), (3.95, 4.05), (up - 0.3, 2.7), self.steel, c("steel_graphite"), sees=0.85)
        out += self.box((1.0, 4.6), (3.90, 3.95), (1.9, 2.6), self.steel, c("wood_blue", 0.35), sees=0.9)
        if fine:
            out += self.text("Rabenkamm", (2.8, 3.885, 2.25), 0.62, -1, np.array(c("steel_white", 1.1)))
        out += self.log((-1.5, 4.0, 0), (-1.5, 4.0, 4.1), 0.05, 7, self.steel, colour=c("steel_graphite")) + self.beam((-1.5, 4.05, 4.05), (-1.5, 3.0, 4.2), 0.05, self.steel, c("steel_graphite"))
        out += self.box((-1.68, -1.32), (2.75, 3.1), (4.02, 4.2), self.steel, c("steel_white", 0.7))
        for at in np.arange(-11.6, 11.8, 2.32):
            out += self.box((at - 0.05, at + 0.05), (far - 0.08, far + 0.02), (-0.5, up + 1.05), k.surface("planks_grey"), c("planks_grey"))
        for z in (up + 0.5, up + 0.92):
            out += self.beam((-11.6, far - 0.03, z), (11.6, far - 0.03, z), 0.09, k.surface("planks_grey"), c("planks_grey"))
        return together(out)

    def signal(self, fine):
        """An old semaphore, whose arm looks along the line and not to the track."""
        c = self.k.colour
        self.k.dice(97)
        grey, out, high = np.array(c("galvanised", 0.8)), [], 7.6
        legs = [(sx * 0.24, sy * 0.24, sx * 0.09, sy * 0.09) for sx in (-1, 1) for sy in (-1, 1)]
        for a, b, a1, b1 in legs:
            out += self.beam((a, b, -0.8), (a1, b1, high), 0.055, self.steel, grey)
        if fine:
            for i, z in enumerate(np.arange(0.2, high - 0.5, 0.6)):
                s, e = 0.24 - 0.15 * z / high, 0.24 - 0.15 * (z + 0.6) / high
                for turn in range(4):
                    u = 1 if (i + turn) % 2 else -1
                    p, q = np.array((u * s, -s, z)), np.array((-u * e, -e, z + 0.6))
                    co, si = np.cos(turn * np.pi / 2), np.sin(turn * np.pi / 2)
                    r = lambda v: (co * v[0] - si * v[1], si * v[0] + co * v[1], v[2])
                    out += self.beam(r(p), r(q), 0.025, self.steel, grey * 0.9)
        out += self.box((-0.5, 0.5), (-0.5, 0.5), (-0.8, 0.12), self.k.surface("concrete_stained"), c("concrete_old"))
        # The arm lies level: stop.
        arm = np.array(c("steel_red", 0.95))
        out += self.box((-0.16, -0.13), (0.1, 1.55), (high - 0.35, high - 0.09), self.steel, np.array(c("steel_white", 0.95)), sees=0.95)
        out += self.box((-0.166, -0.125), (0.2, 1.45), (high - 0.30, high - 0.14), self.steel, arm, sees=0.95)
        out += self.box((-0.22, 0.06), (-0.34, -0.06), (high - 0.62, high - 0.30), self.steel, c("iron", 0.8))
        out += self.log((0, 0, high), (0, 0, high + 0.35), 0.05, 6, self.steel, colour=c("steel_graphite"))
        # The ladder.
        for x in (0.33, 0.61):
            out += self.beam((x, 0, -0.3), (x, 0, high - 0.6), 0.035, self.steel, grey)
        for z in np.arange(0.2, high - 0.7, 0.32 if fine else 0.64):
            out += self.beam((0.33, 0, z), (0.61, 0, z), 0.025, self.steel, grey)
        return together(out)

    def stop(self, fine):
        """The end of the line: a frame of old rails with a beam, before a heap of earth. The line comes from +x."""
        c, out = self.k.colour, []
        self.k.dice(98)
        for y in (-0.75, 0.75):
            out += self.beam((0, y, -0.5), (0, y, 1.25), 0.14, self.rusty, c("rust_old")) + self.beam((-1.7, y, -0.4), (0, y, 1.0), 0.12, self.rusty, c("rust_old"))
        out += self.box((0.05, 0.33), (-1.3, 1.3), (0.80, 1.18), self.k.surface("timber_beam"), c("timber_beam"), sees=0.9)
        for y in (-0.88, 0.88):
            out += self.box((0.33, 0.35), (y - 0.2, y + 0.2), (0.82, 1.16), self.steel, c("steel_white", 0.8), sees=0.9)
        heap = moved(together(self.mound(9, 9, 1.3, self.grass, self.green, 6, 18, 2.2, 0.05, 3.0)), (-4.6, 0, -0.5))
        return together(out + [heap])

    def pole(self, fine):
        """Of the telegraph, without wires, which would only flicker."""
        c, wood = self.k.colour, self.k.surface("planks_grey")
        out = self.log((0, 0, -1.2), (0.05, 0, 7.4), 0.11, 7, wood, colour=c("planks_grey", 0.8))
        for z in (6.4, 6.95):
            out += self.box((-0.05, 0.05), (-0.75, 0.75), (z, z + 0.1), wood, c("planks_grey", 0.75), sees=0.9)
            for y in (-0.65, -0.35, 0.35, 0.65) if fine else (-0.5, 0.5):
                out += self.box((-0.04, 0.04), (y - 0.04, y + 0.04), (z + 0.1, z + 0.26), self.steel, c("steel_white", 0.9), sees=0.95)
        return together(out)


def make(k):
    m = Line(k)
    kinds = {f"arch_{letter}": whole(m.arch, seed) for letter, seed in zip("abc", (1, 2, 3))}
    kinds |= {f"pier_{high:02}": whole(m.pier, high) for high in PIERS}
    kinds |= {f"dam_{letter}": whole(m.dam, seed) for letter, seed in zip("ab", (51, 52))}
    kinds |= {name: whole(getattr(m, name)) for name in ("abutment", "portal", "hill", "railcar", "signal_box", "halt", "signal", "stop", "pole")}
    return kinds
