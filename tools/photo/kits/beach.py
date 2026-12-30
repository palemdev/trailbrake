"""The beach of the Möwenkai: huts, hooded chairs, boardwalk, groynes, a railing, low dunes with grass, and what lies about.

Huts have the sizes of `huts` in game/scenery/src/all/yards.rs: 2.2 m wide, 2.3 m to the eaves, 3.2 m to the ridge, each on its
2.7 m of a platform 30 cm high, whose front edge is at y = 0.
"""
import numpy as np

from lib.files import AS_IT_IS
from lib.growing import BLADES, Growing
from lib.shapes import coded, moved, shape, together, unit
from lib.solids import FOOT, Solids, whole

DECK, HALF, EAVES, RIDGE, FRONT, BACK = 0.3, 1.1, 2.6, 3.5, 1.4, 4.2  # heights of a hut from the ground, not from its platform
SAND_WIDE = 2.0  # m of a sheet of sand, as on the ground beside it
PAINTS = {"blue": "paint_blue", "red": "paint_oxblood", "yellow": "paint_yellow", "green": "paint_green", "rose": "paint_rose", "white": "paint_chalk"}


class Beach(Solids):
    def __init__(self, k):
        super().__init__(k)
        s, c = k.surface, k.colour
        self.boards, self.grey, self.cane, self.cloth, self.iron, self.rust = s("planks_painted"), s("planks_grey"), s("boards_level"), s("cloth"), s("steel_painted"), s("rust")
        self.beam_wood, self.plastic, self.weed, self.bark = s("timber_beam"), s("plastic_worn"), s("weed"), s("bark")
        # As ground.py makes the ground's own sand from the same scan, or else one would see where a slope begins.
        seen = k.squared("damp_beach_sand", "Diffuse.jpg")[..., :3]
        light = np.where(seen <= 0.04045, seen / 12.92, ((seen + 0.055) / 1.055) ** 2.4)
        self.sand_sheet = k.add_sheet(np.clip(coded(light / light.mean((0, 1)) * AS_IT_IS), 0, 1))
        self.white, self.wood, self.sand = c("wood_white", 0.92), c("planks_grey", 1.15), c("sand")

    def wall(self, corners, sheet, colour, dirty=0.0):
        """Upright, with what rain and wind throw at its foot: its low corners are the colour of wet sand."""
        colour, dirt = np.array(colour), np.array(self.k.colour("sand_wet", 0.8))
        z = np.array(corners, float)[:, 2]
        share = (dirty * np.clip(1 - (z - DECK) / 0.45, 0, 1))[:, None]
        return self.face(corners, sheet, colour * (1 - share) + dirt * share)

    def plank(self, a, b, wide, thick, sheet, colour):
        """A flat board from a to b, `wide` upright and `thick` from front to back."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        up, deep = np.array([0, 0, wide]), np.array([0, thick, 0])
        if b[0] < a[0]:
            a, b = b, a
        return [self.face([a, b, b + up, a + up], sheet, colour, sees=0.9), self.face([b + deep, a + deep, a + deep + up, b + deep + up], sheet, colour, sees=0.7),
                self.face([a + deep, b + deep, b, a], sheet, colour, sees=0.4), self.face([a + up, b + up, b + up + deep, a + up + deep], sheet, colour, sees=0.9)]

    # ---- Huts

    def hut(self, fine, paint, is_striped, is_open):
        coat, out = self.k.colour(PAINTS[paint]), []
        top = lambda x: RIDGE - (RIDGE - EAVES) * abs(x) / HALF
        # The platform, and its boards at the front.
        out += self.box((-1.35, 1.35), (0, 4.75), (FOOT, DECK), self.grey, self.wood)
        # Front and back in strips up to the gable, some of them white.
        edges = [-HALF, -0.96, -0.72, -0.40, -0.16, 0, 0.16, 0.40, 0.72, 0.96, HALF] if is_striped else [-HALF, -0.98, 0, 0.98, HALF]
        whites = (1, 3, 6, 8) if is_striped else (0, 3)
        for y, way in ((FRONT, 1), (BACK, -1)):
            for number, (x0, x1) in enumerate(zip(edges, edges[1:])):
                colour = self.white if number in whites else coat
                rows = [DECK, DECK + 0.45] if fine else [DECK]
                a, b = (x0, x1) if way > 0 else (x1, x0)
                if fine:
                    out.append(self.wall([(a, y, rows[0]), (b, y, rows[0]), (b, y, rows[1]), (a, y, rows[1])], self.boards, colour, 0.5))
                out.append(self.wall([(a, y, rows[-1]), (b, y, rows[-1]), (b, y, top(b)), (a, y, top(a))], self.boards, colour, 0.35))
        for x, (y0, y1) in ((-HALF, (BACK, FRONT)), (HALF, (FRONT, BACK))):
            if fine:
                out.append(self.wall([(x, y0, DECK), (x, y1, DECK), (x, y1, DECK + 0.45), (x, y0, DECK + 0.45)], self.boards, coat, 0.5))
            low = DECK + 0.45 if fine else DECK
            out.append(self.wall([(x, y0, low), (x, y1, low), (x, y1, EAVES), (x, y0, EAVES)], self.boards, coat, 0.35))
        # The roof: boards that run down it.
        y0, y1, over, thick = FRONT - 0.45, BACK + 0.15, HALF + 0.2, 0.05
        low, ridge = RIDGE - (RIDGE - EAVES) * over / HALF + 0.03, RIDGE + 0.03
        roof = tuple(np.array(self.white) * 0.9)
        for side in (-1, 1):
            corners = [(side * over, y0, low), (side * over, y1, low), (0, y1, ridge), (0, y0, ridge)]
            corners = corners if side > 0 else corners[::-1]
            out.append(self.face(corners, self.boards, roof, sees=0.95))
            below = [(x, y, z - thick) for x, y, z in corners[::-1]]
            out.append(self.face(below, self.grey, self.wood, sees=0.3))
            eave = [(side * over, y1, low - thick), (side * over, y0, low - thick), (side * over, y0, low), (side * over, y1, low)]
            out.append(self.face(eave if side < 0 else [eave[1], eave[0], eave[3], eave[2]], self.boards, roof, sees=0.8))
            # Bargeboards below its edge, at the front and behind.
            if fine:
                for y in (y0 - 0.025, y1):
                    out += self.plank((side * over, y, low - 0.14), (0, y, ridge - 0.14), 0.14, 0.025, self.boards, self.white)
            else:
                a, b = (-over, 0) if side < 0 else (0, over)
                za, zb = (low, ridge) if side < 0 else (ridge, low)
                out.append(self.face([(a, y0, za - 0.14), (b, y0, zb - 0.14), (b, y0, zb), (a, y0, za)], self.boards, self.white, sees=0.9))
        door, dark = tuple(np.array(coat) * 0.72), self.k.colour("steel_painted", 0.12)
        y, z0, z1 = FRONT, DECK + 0.05, DECK + 1.88
        leaf = lambda x0, x1, y, colour: self.box((x0, x1), (y - 0.04, y), (z0, z1), self.boards, colour)
        if not fine:
            for size, away, colour, high in ((0.42, 0.02, self.white, 0.07), (0.34, 0.03, dark if is_open else door, 0)):
                out.append(self.face([(-size, y - away, DECK), (size, y - away, DECK), (size, y - away, z1 + high), (-size, y - away, z1 + high)], self.boards, colour, sees=0.75))
            if is_open:
                out += [self.face([(-0.36, y - 0.68, z0), (-0.36, y, z0), (-0.36, y, z1), (-0.36, y - 0.68, z1)], self.boards, door), self.face([(-0.36, y, z0), (-0.36, y - 0.68, z0), (-0.36, y - 0.68, z1), (-0.36, y, z1)], self.boards, door)]
            return together(out)
        for x0, x1 in ((-0.44, -0.34), (0.34, 0.44)):
            out += self.box((x0, x1), (y - 0.045, y), (DECK, z1), self.boards, self.white)
        out += self.box((-0.47, 0.47), (y - 0.055, y), (z1, z1 + 0.1), self.boards, self.white, sees=0.85)
        if is_open:
            # Dark inside, with a shelf that catches some light.
            out.append(self.face([(-0.34, y - 0.012, z0), (0.34, y - 0.012, z0), (0.34, y - 0.012, z1), (-0.34, y - 0.012, z1)], self.iron, dark, sees=0.3))
            leaf_wide = 0.68
            out += self.box((-0.40, -0.36), (y - leaf_wide, y - 0.02), (z0, z1), self.boards, door)
            for z in (z0 + 0.2, z1 - 0.25):
                out += self.box((-0.415, -0.40), (y - leaf_wide + 0.05, y - 0.04), (z, z + 0.08), self.boards, self.white, sees=0.8)
        else:
            out += leaf(-0.33, 0.33, y - 0.005, door)
            for z in (z0 + 0.22, z1 - 0.3):
                out += self.box((-0.33, 0.12), (y - 0.054, y - 0.045), (z, z + 0.05), self.rust, self.k.colour("rust_dark", 1.4), sees=0.8)
            out += self.box((0.22, 0.29), (y - 0.075, y - 0.045), (z0 + 0.86, z0 + 0.97), self.iron, self.k.colour("galvanised", 0.8), sees=0.8)
        # A board with nothing on it for its number, a vent in the gable, and a step.
        out += self.box((-0.12, 0.12), (y - 0.03, y), (z1 + 0.17, z1 + 0.33), self.boards, self.k.colour("paint_cream"), sees=0.85)
        for i in range(4):
            out += self.plank((-0.15, y - 0.03, 2.82 + 0.07 * i), (0.15, y - 0.03, 2.82 + 0.07 * i), 0.045, 0.03, self.boards, self.white)
        out += self.box((-0.5, 0.5), (-0.32, 0), (FOOT, 0.15), self.grey, self.wood)
        return together(out)

    # ---- What one sits in

    def chair(self, fine, cloth, is_shut):
        """A hooded one of cane for two, as on the northern coasts, with striped cloth inside."""
        wide, out = 1.24, []
        cane, wood = self.k.colour("paint_sand", 0.82), self.k.colour("varnish", 1.2)
        colour, pale = np.array(self.k.colour(cloth)), np.array(self.k.colour("canvas", 0.95))
        # From below behind over the hood to its front edge: y and z.
        back = [(0.42, 0.06), (0.50, 0.80), (0.42, 1.50), (0.18, 1.62), (-0.14, 1.60), (-0.22, 1.40)] if fine else [(0.42, 0.06), (0.50, 0.80), (0.40, 1.54), (-0.14, 1.60), (-0.22, 1.40)]
        out += self.box((-wide / 2, wide / 2), (-0.42, 0.42), (-0.15, 0.42), self.cane, cane)
        stripes = 8 if fine else 4
        x = np.linspace(-wide / 2, wide / 2, stripes + 1)
        covered = len(back) - 3
        for i, ((ya, za), (yb, zb)) in enumerate(zip(back, back[1:])):
            if i < 2:
                out.append(self.face([(wide / 2, ya, za), (-wide / 2, ya, za), (-wide / 2, yb, zb), (wide / 2, yb, zb)], self.cane, cane, sees=0.75))
            for n in range(stripes):
                c = colour if n % 2 else pale
                a, b = x[n], x[n + 1]
                if i >= 2:
                    out.append(self.face([(b, ya, za), (a, ya, za), (a, yb, zb), (b, yb, zb)], self.cloth, c, sees=0.95))
                if i >= 1 and not is_shut:
                    out.append(self.face([(a, ya - 0.03, za - 0.02), (b, ya - 0.03, za - 0.02), (b, yb - 0.03, zb - 0.02), (a, yb - 0.03, zb - 0.02)], self.cloth, c, sees=0.5 if i < covered else 0.35))
        for side in (-1, 1):
            # Its cheeks, seen from outside and from inside.
            cheek = [(side * wide / 2, y, z) for y, z in [(-0.42, 0.42), (-0.10, 0.74), *reversed(back[1:]), (0.46, 0.42)]]
            outside, inside = (cheek[::-1], cheek) if side > 0 else (cheek, cheek[::-1])
            # Fans from the lower corner behind, from which all of it is in sight.
            turn = lambda c: c[c.index((side * wide / 2, 0.46, 0.42)):] + c[:c.index((side * wide / 2, 0.46, 0.42))]
            out.append(self.face(turn(outside), self.cane, cane, sees=0.7))
            if not is_shut:
                out.append(self.face(turn(inside), self.cloth, tuple(colour * 0.6 + pale * 0.2), sees=0.4))
            if fine:
                out += self.box((side * wide / 2 - 0.05, side * wide / 2 + 0.05), (-0.44, 0.05), (0.70, 0.74), self.beam_wood, wood, sees=0.85)
                out += self.box((side * wide / 2 - 0.03, side * wide / 2 + 0.03), (-0.42, -0.36), (0.42, 0.70), self.beam_wood, wood)
        if is_shut:
            # A grille of slats is locked before it.
            front = [(-0.44, 0.30), (-0.24, 1.42)]
            slats = 9 if fine else 1
            for n in range(slats):
                a, b = (-0.57 + 1.14 * n / slats, -0.57 + 1.14 * (n + 0.72) / slats) if fine else (-0.57, 0.57)
                out.append(self.face([(a, front[0][0], front[0][1]), (b, front[0][0], front[0][1]), (b, front[1][0], front[1][1]), (a, front[1][0], front[1][1])], self.grey, self.wood, sees=0.85))
            out.append(self.face([(-0.57, -0.40, 0.30), (0.57, -0.40, 0.30), (0.57, -0.20, 1.42), (-0.57, -0.20, 1.42)], self.cloth, tuple(colour * 0.35), sees=0.3))
        else:
            for n in range(stripes):
                c = colour if n % 2 else pale
                a, b = x[n] * 0.96, x[n + 1] * 0.96
                out.append(self.face([(a, -0.40, 0.52), (b, -0.40, 0.52), (b, 0.44, 0.50), (a, 0.44, 0.50)], self.cloth, c, sees=0.65))
                out.append(self.face([(a, -0.41, 0.40), (b, -0.41, 0.40), (b, -0.40, 0.52), (a, -0.40, 0.52)], self.cloth, c, sees=0.7))
            if fine:
                # Two foot rests, pulled out.
                for side in (-1, 1):
                    out += self.box((side * 0.3 - 0.24, side * 0.3 + 0.24), (-0.86, -0.43), (-0.1, 0.26), self.cane, cane)
        return together(out)

    # ---- Of wood

    def walk(self, fine):
        """2.4 m of boardwalk that leads away from the track, 1.6 m wide."""
        if not fine:
            return together(self.box((-0.8, 0.8), (0, 2.4), (-0.25, 0.07), self.cane, self.k.colour("planks_grey", 1.2)))
        out = []
        for i in range(15):
            y, lift, end = 0.16 * i + 0.01, self.k.rng.uniform(0, 0.012), self.k.rng.uniform(-0.03, 0.03, 2)
            tone = tuple(np.array(self.k.colour("planks_grey", 1.2)) * self.k.rng.uniform(0.75, 1.2))
            out += self.box((-0.8 + end[0], 0.8 + end[1]), (y, y + 0.14), (0.02 + lift, 0.07 + lift), self.grey, tone, sees=0.9)
        for x in (-0.6, 0.6):
            out += self.box((x - 0.05, x + 0.05), (0, 2.4), (-0.25, 0.03), self.grey, self.wood)
        return together(out)

    def groyne(self, fine, is_wet):
        """Posts side by side, 5 m down the beach. Where the tide reaches, weed grows on them."""
        out, posts = [], 13
        self.k.dice(41 + is_wet)
        for i in range(posts):
            x, y, high, r = self.k.rng.normal(0, 0.03), (i + 0.5) * 5.0 / posts, self.k.rng.uniform(0.6, 0.95) - 0.09 * (i + 0.5) * 5.0 / posts, self.k.rng.uniform(0.13, 0.17)
            tone = self.k.rng.uniform(0.75, 1.2)
            sides = 7 if fine else 4
            low = -1.2
            wood = tuple(np.array(self.k.colour("timber_beam", 1.25)) * tone)
            if is_wet:
                out += self.log((x, y, low), (x, y, 0.35), r * 1.05, sides, self.weed, colour=tuple(np.array(self.k.colour("wrack", 1.1)) * tone))
                low = 0.35
            out += self.log((x, y, low), (x, y, high), r, sides, self.beam_wood, colour=wood)
            q = np.arange(sides) * 2 * np.pi / sides
            out.append(self.face(np.column_stack([x + r * np.cos(q), y + r * np.sin(q), np.full(sides, high)]), self.beam_wood, tuple(np.array(wood) * 1.25), sees=0.95))
        return together(out)

    def railing(self, fine):
        """3 m of a white one, as on the pier: along x."""
        out, paint = [], self.k.colour("steel_white", 0.95)
        for x in (-1.5, 0.0):
            out += self.box((x - 0.035, x + 0.035), (-0.035, 0.035), (FOOT, 1.05), self.iron, paint)
            if fine:
                out += self.box((x - 0.055, x + 0.055), (-0.055, 0.055), (1.05, 1.10), self.iron, paint)
                out += self.box((x - 0.05, x + 0.05), (-0.05, 0.05), (FOOT, 0.12), self.rust, self.k.colour("rust_old", 1.4))
        for z, thick in ((1.0, 0.06), (0.68, 0.035), (0.36, 0.035)):
            out += self.box((-1.5, 1.5), (-thick / 2, thick / 2), (z - thick / 2, z + thick / 2), self.iron, paint, sees=0.85)
        return together(out)

    def driftwood(self, fine, number):
        self.k.dice(60 + number)
        rng, out = self.k.rng, []
        grey = np.array(self.k.colour("timber_beam", 1.9)) * (1.02, 1.0, 0.95)
        long = (2.6, 1.7)[number]
        at, way, r = np.array([-long / 2, 0, 0.10]), np.array([1.0, 0.1, 0.02]), (0.15, 0.10)[number]
        steps = 5 if fine else 2
        for i in range(steps):
            to = at + unit(way) * long / steps
            to[2] = 0.10 + 0.05 * i / steps
            out += self.log(at, to, r, 7 if fine else 4, self.beam_wood, self.beam_wood if fine and i in (0, steps - 1) else None, tuple(grey))
            if i and i % 2 or not fine:
                reach = rng.uniform(0.4, 0.75)
                out += self.log(at, at + np.array([reach * 0.6, reach * rng.choice([-0.7, 0.7]), reach * 0.55]), r * 0.35, 4 if fine else 3, self.beam_wood, colour=tuple(grey * 0.95))
            at, r, way = to, r * 0.88, way + np.array([0, rng.normal(0, 0.18), 0])
        return together(out)

    def wrack(self, number):
        """Seaweed that the tide left, 3 m of a ragged line."""
        self.k.dice(70 + number)
        out = []
        for i in range(9):
            x, y = -1.5 + 3.0 * (i + 0.5) / 9, 0.12 * np.sin(i * 1.3 + number) + self.k.rng.normal(0, 0.10)
            one, = self.mound(self.k.rng.uniform(0.35, 0.8), self.k.rng.uniform(0.18, 0.42), self.k.rng.uniform(0.03, 0.09), self.weed, self.k.colour("wrack", self.k.rng.uniform(0.7, 1.3)), 2, 9, 1.4, 0.3, 1.2)
            out.append(moved(one, (x, y, 0.0), self.k.rng.uniform(-0.4, 0.4)))
        return together(out)

    # ---- Dunes

    def dune(self, wide, deep, high, number):
        self.k.dice(80 + number)
        return self.mound(wide, deep, high, self.sand_sheet, self.sand, 5, 18, 1.5, 0.07, SAND_WIDE)

    def slope(self, fine, number, end=0):
        """10 m of the shore: over the edge of the level land, at y = 0, down below the water 1.4 m lower. A low
        berm hides the stone edge of the track's quay there, 0.9 m wide and 16 cm high. The ends of all are alike, so that they meet.
        With `end`, 1 or -1, the beach ends on that side: it falls away there, below rocks."""
        self.k.dice(100 + number)
        nx, long = 10, 10.0
        out = np.array([-3.0, -1.9, -1.0, 0.05, 1.2, 2.4, 3.6, 4.8, 6.0, 7.2, 9.0])
        rise = np.interp(out, [-3.0, -1.9, -1.0, 0.05, 1.2, 7.2, 9.0], [-0.03, 0.08, 0.23, 0.24, 0.05, -1.42, -1.75])
        ny = len(out) - 1
        x, y = np.meshgrid(np.linspace(-long / 2, long / 2, nx + 1), out, indexing="ij")
        inside = np.sin(np.linspace(0, np.pi, nx + 1))[:, None] * (out > 0.1)[None] * np.sin(np.linspace(0, np.pi, ny + 1))[None]
        z = rise[None] + inside * self.k.rng.normal(0, 0.05, x.shape)
        if end:
            gone = np.clip((x * end - 0.5) / 4.5, 0, 1)
            z += gone ** 1.5 * (-1.85 - z) * (y > 0.1)
            y = np.where(y > 0, y * (1 - 0.35 * gone), y)
        # How damp it is, with an edge that wanders.
        wander = inside * self.k.rng.normal(0, 0.14, x.shape)
        damp = np.clip((-0.55 - z + wander) / 0.45, 0, 1)[..., None]
        colour = np.array(self.sand) * (1 - damp) + np.array(self.k.colour("sand_wet")) * damp
        if not fine:
            x, y, z, colour = (a[::2][:, [0, 2, 3, 4, 7, 9, 10]] for a in (x, y, z, colour))
        n = x.shape[1]
        place = np.stack([x, y, z], -1)
        normal = unit(np.cross(np.gradient(place, axis=0), np.gradient(place, axis=1)))
        i, j = (a.ravel() for a in np.meshgrid(np.arange(x.shape[0] - 1), np.arange(n - 1), indexing="ij"))
        a, b, c, d = i * n + j, (i + 1) * n + j, (i + 1) * n + j + 1, i * n + j + 1
        uv = np.stack([x + long / 2, y + 3.0], -1) / SAND_WIDE
        return [shape(place.reshape(-1, 3), uv.reshape(-1, 2), normal.reshape(-1, 3), 0.95, colour.reshape(-1, 3), self.sand_sheet, 1, np.concatenate([np.column_stack([a, b, c]), np.column_stack([a, c, d])]))]

    def rocks(self, fine, number):
        """Stones that were tipped at the shore, about 4 m around and up to 1.1 m high."""
        self.k.dice(120 + number)
        rng, out, sheet = self.k.rng, [], self.k.surface("stone_steps")
        cube = np.array([[x, y, z] for x in (-1, 0, 1) for y in (-1, 0, 1) for z in (-1, 0, 1) if (x, y, z) != (0, 0, 0)], float)
        for i in range(15):
            q, away = rng.uniform(0, 2 * np.pi), 2.0 * np.sqrt(rng.uniform(0, 1))
            size = rng.uniform(0.35, 0.75) * np.array([1.0, rng.uniform(0.6, 0.95), rng.uniform(0.5, 0.8)])
            corners = unit(cube) * rng.uniform(0.8, 1.12, (len(cube), 1))
            turn = rng.uniform(0, 2 * np.pi)
            tilt = np.array([[np.cos(turn), -np.sin(turn), 0], [np.sin(turn), np.cos(turn), 0], [0.2 * np.cos(turn * 3), 0.2 * np.sin(turn * 5), 1]])
            corners = (corners * size) @ tilt.T + [away * np.cos(q), away * np.sin(q), 0.55 * (1 - away / 2.0) + rng.uniform(-0.1, 0.15)]
            tone = np.array(self.k.colour("granite")) * rng.uniform(0.7, 1.15)
            at = lambda *p: corners[[tuple(c) for c in cube.astype(int).tolist()].index(p)]
            for axis in range(3):
                for side in (-1, 1):
                    b, c = (axis + 1) % 3, (axis + 2) % 3
                    ring = []
                    for u, v in ((-1, -1), (0, -1), (1, -1), (1, 0), (1, 1), (0, 1), (-1, 1), (-1, 0)) if fine else ((-1, -1), (1, -1), (1, 1), (-1, 1)):
                        p = [0, 0, 0]
                        p[axis], p[b], p[c] = side, u, v
                        ring.append(at(*p))
                    if axis == 2 and side < 0:
                        continue
                    ring = ring if side > 0 else ring[::-1]
                    if not fine:
                        out.append(self.face(ring, sheet, tuple(tone), sees=0.8))
                        continue
                    p = [0, 0, 0]
                    p[axis] = side
                    middle = at(*p)
                    for one, two, three in zip(ring[::2], ring[1::2], ring[2::2] + ring[:1]):
                        out += [self.face([middle, one, two], sheet, tuple(tone), sees=0.8), self.face([middle, two, three], sheet, tuple(tone), sees=0.8)]
        return together(out)

    # ---- What people brought

    def towel(self, at, turn, one, two, fine):
        out, strips, wide, long = [], (6 if fine else 3), 0.8, 1.7
        c, s = np.cos(turn), np.sin(turn)
        place = lambda x, y, z: (at[0] + c * x - s * y, at[1] + s * x + c * y, z)
        for i in range(strips):
            a, b = (i / strips - 0.5) * long, ((i + 1) / strips - 0.5) * long
            za, zb = (0.03 + 0.012 * np.sin(i * 2.1 + q) * fine for q in (0, 2.1))
            out.append(self.face([place(-wide / 2, a, za), place(wide / 2, a, za), place(wide / 2, b, zb), place(-wide / 2, b, zb)], self.cloth, one if i % 2 else two, sees=0.95))
        return out

    def pail(self, at, colour, fine):
        x, y = at
        n = 8 if fine else 4
        q = np.arange(n + 1) * 2 * np.pi / n
        ring = lambda r, z: np.column_stack([x + r * np.cos(q), y + r * np.sin(q), np.full(n + 1, z)])
        low, top = ring(0.075, 0.0), ring(0.11, 0.2)
        out = [self.face([low[i], low[i + 1], top[i + 1], top[i]], self.plastic, colour, sees=0.8) for i in range(n)]
        out += [self.face(ring(0.10, 0.15)[:-1], self.sand_sheet, self.k.colour("sand_wet"), sees=0.6)]
        if fine:
            out += [self.face([top[i], top[i + 1], low[i + 1], low[i]], self.plastic, tuple(np.array(colour) * 0.7), sees=0.4) for i in range(n)]
        return out

    def spot(self, fine, number):
        """Where a family has settled: towels, pails, a bag, and before the wind a striped cloth on poles."""
        self.k.dice(90 + number)
        c = self.k.colour
        canvas = c("canvas", 0.95)
        one, two = (c("cloth_blue", 1.3), c("cloth_red", 0.8), c("cloth_green", 1.2))[number], canvas
        out = self.towel((-0.6, 0.1), 0.15, one, two, fine) + self.towel((0.55, -0.1), -0.22, c("paint_salmon", 0.8), canvas, fine)
        out += self.pail((1.35, -0.7), (c("plastic_red", 0.8), c("plastic_blue", 1.2), c("plastic_orange", 0.8))[number], fine)
        if fine:
            out += self.beam((1.55, -0.55, 0.02), (1.75, -0.15, 0.05), 0.03, self.plastic, c("plastic_yellow", 0.8))
            out += self.box((-1.45, -1.05), (0.35, 0.6), (0.0, 0.30), self.cloth, c("denim", 1.6))
        if number < 2:
            poles = [(-1.9, 0.9), (-0.9, 1.35), (0.3, 1.45), (1.4, 1.1)]
            for (ax, ay), (bx, by) in zip(poles, poles[1:]):
                strips = 4 if fine else 2
                for i in range(strips):
                    u, v = i / strips, (i + 1) / strips
                    p = [(ax + (bx - ax) * u, ay + (by - ay) * u, 0.05), (ax + (bx - ax) * v, ay + (by - ay) * v, 0.05)]
                    corners = [p[0], p[1], (*p[1][:2], 0.95), (*p[0][:2], 0.95)]
                    out += [self.face(corners, self.cloth, one if i % 2 else two, sees=0.85), self.face(corners[::-1], self.cloth, tuple(np.array(one if i % 2 else two) * 0.85), sees=0.85)]
            for x, y in poles:
                out += self.beam((x, y, -0.2), (x, y, 1.1), 0.035, self.beam_wood, self.wood)
        return together(out)


def grass_on(g, blade, count, wide, rows, height, half, dune=None):
    """Marram grass: long, stiff, greyish green, much of it dry. On a dune its feet are as high as that."""
    out = []
    for c, t in g.cards(count, BLADES[-4:], blade, (1.30, 1.10, 0.95), height, wide, rows, 0.35, half):
        if dune is not None:
            reach = np.hypot(*(c[:, :2].mean(0) / (dune[0] / 2, dune[1] / 2)))
            c[:, 2] += max(0.0, dune[2] * (1 - reach ** 1.5)) - 0.03
        out.append((c, t))
    return out


def make(k):
    s, g = Beach(k), Growing(k)
    kinds = {}
    for number, paint in enumerate(PAINTS):
        for word, is_striped, is_open in (("striped", True, False), ("plain", False, False), ("open", number % 2 == 0, True)):
            if word == "open" and number > 2:
                continue
            k.dice(10 + number)
            kinds[f"hut_{paint}_{word}"] = whole(s.hut, paint, is_striped, is_open)
    for cloth in ("blue", "red", "green"):
        for word, is_shut in (("open", False), ("shut", True)):
            kinds[f"chair_{cloth}_{word}"] = whole(s.chair, f"cloth_{cloth}", is_shut)
    k.dice(40)
    kinds["walk"] = whole(s.walk)
    kinds["groyne"], kinds["groyne_wet"] = whole(s.groyne, False), whole(s.groyne, True)
    kinds["railing"] = whole(s.railing)
    for number, letter in enumerate("ab"):
        kinds["driftwood_" + letter] = whole(s.driftwood, number)
        kinds["wrack_" + letter] = [s.wrack(number)] * 2 + [None]
    for number, letter in enumerate("abc"):
        kinds["spot_" + letter] = whole(s.spot, number)
    blade = k.scan("grass_bermuda_01", "grass_bermuda_01", "jpg")
    for number, (letter, size) in enumerate({"a": (5.0, 3.0, 0.45), "b": (3.4, 2.4, 0.30)}.items()):
        sand, half = s.dune(*size, number), (size[0] * 0.36, size[1] * 0.36)
        grown = [grass_on(g, blade, n, wide, rows, 0.62, half, size) for n, wide, rows in ((130, 0.34, 3), (46, 0.62, 2), (20, 1.1, 1))]
        kinds["dune_" + letter] = [together(sand + one) for one in grown]
    for number, letter in enumerate("abc"):
        kinds["slope_" + letter] = whole(lambda fine: together(s.slope(fine, number)))
    kinds["slope_left"], kinds["slope_right"] = (whole(lambda fine: together(s.slope(fine, 5, end))) for end in (-1, 1))
    for number, letter in enumerate("ab"):
        kinds["rocks_" + letter] = whole(s.rocks, number)
    k.dice(85)
    kinds["marram"] = [together(grass_on(g, blade, n, wide, rows, 0.60, (0.55, 0.40))) for n, wide, rows in ((44, 0.34, 3), (16, 0.62, 2), (8, 1.0, 1))]
    return kinds
