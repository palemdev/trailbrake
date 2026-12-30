"""The chapel at the end of the Rabenkamm's start straight, with its churchyard, a wayside cross and a bench.

The chapel has the outline of the game's own one: `chapel` in game/scenery/src/all/country.rs, 1.7 times as large. In its shapes the
door looks to -y, so x is to its left, and 0 is where the tower meets the nave, on the land there. The yard's wall, path and gate are
one shape with the hill's own heights, so it fits only there: places/rabenkamm/chapel.py checks that.
"""
import numpy as np
from mathutils import Vector
from mathutils.geometry import delaunay_2d_cdt

from lib.files import AS_IT_IS, GRAVEL
from lib.shapes import shape, together, unit
from lib.solids import FOOT, Solids

# How high the land is above the chapel's foot, in cm. Each row is 1.5 m further back, from 24 m before the foot on, and in it
# each number 1.5 m further to the left, from -21 m on.
FRONT, SIDE, STEP = 24.0, -21.0, 1.5
HEIGHTS = """
-602 -605 -608 -612 -615 -618 -621 -623 -626 -629 -631 -634 -636 -639 -641 -608 -566 -526 -487 -447 -407 -369 -333 -298 -263 -231 -200 -173 -148
-597 -601 -604 -607 -610 -613 -616 -619 -622 -624 -627 -629 -632 -634 -601 -559 -519 -480 -442 -404 -366 -329 -294 -260 -229 -199 -171 -146 -123
-593 -596 -600 -603 -606 -609 -612 -615 -617 -620 -623 -625 -627 -589 -550 -513 -473 -435 -397 -361 -325 -290 -257 -225 -196 -168 -143 -121 -102
-588 -592 -595 -598 -601 -604 -607 -610 -613 -615 -618 -621 -578 -540 -502 -465 -428 -391 -354 -319 -285 -253 -221 -192 -164 -140 -118 -98 -82
-584 -587 -591 -594 -597 -600 -603 -606 -608 -611 -614 -566 -530 -492 -455 -418 -382 -348 -312 -278 -246 -216 -187 -160 -135 -113 -94 -78 -65
-579 -583 -586 -589 -592 -595 -598 -601 -604 -605 -553 -516 -481 -445 -408 -373 -338 -304 -272 -240 -209 -181 -155 -131 -109 -90 -73 -61 -51
-575 -578 -582 -585 -588 -591 -594 -597 -583 -539 -503 -467 -432 -397 -363 -328 -295 -263 -232 -203 -175 -148 -125 -103 -85 -69 -56 -46 -41
-570 -574 -577 -580 -583 -586 -589 -560 -522 -488 -454 -419 -384 -350 -317 -285 -253 -223 -194 -167 -142 -118 -97 -79 -63 -51 -41 -35 -33
-566 -569 -572 -576 -579 -582 -538 -505 -471 -437 -404 -371 -337 -305 -273 -243 -214 -185 -158 -134 -111 -91 -72 -57 -44 -35 -30 -27 -29
-561 -565 -568 -571 -563 -518 -486 -454 -420 -387 -355 -323 -292 -261 -231 -202 -175 -149 -125 -103 -83 -65 -50 -38 -29 -23 -22 -23 -27
-557 -560 -563 -531 -498 -465 -433 -402 -371 -339 -307 -277 -247 -219 -190 -164 -139 -116 -94 -74 -57 -43 -31 -23 -17 -15 -17 -21 -23
-552 -550 -505 -475 -445 -413 -382 -351 -321 -291 -261 -232 -204 -178 -152 -127 -105 -84 -66 -49 -35 -24 -16 -11 -9 -11 -15 -17 -19
-513 -481 -451 -421 -391 -362 -332 -302 -273 -245 -217 -190 -163 -139 -116 -94 -74 -56 -40 -27 -17 -9 -4 -3 -5 -9 -11 -13 -14
-455 -427 -398 -368 -339 -311 -283 -254 -226 -200 -174 -149 -125 -103 -82 -63 -46 -31 -18 -8 -2 3 4 1 -3 -5 -7 -8 -10
-400 -372 -345 -317 -289 -261 -235 -208 -182 -157 -133 -111 -89 -69 -51 -35 -22 -9 0 6 10 10 7 3 1 0 -2 -4 -7
-346 -319 -293 -266 -239 -213 -188 -164 -140 -117 -95 -75 -57 -39 -24 -11 0 8 14 17 17 13 10 8 6 4 2 -1 -10
-293 -267 -242 -217 -192 -168 -144 -122 -101 -80 -60 -42 -27 -12 0 10 18 22 25 24 19 16 14 12 11 9 5 -4 -19
-242 -217 -193 -169 -147 -124 -103 -82 -63 -45 -28 -13 0 11 20 27 31 32 30 26 23 21 19 17 15 11 2 -14 -34
-191 -169 -146 -124 -103 -84 -64 -46 -29 -14 0 12 23 30 36 39 39 37 32 30 28 26 24 22 17 7 -9 -29 -54
-143 -123 -102 -82 -63 -45 -28 -12 2 14 25 34 41 45 47 47 43 39 37 35 32 30 28 23 12 -4 -25 -50 -79
-97 -79 -60 -42 -26 -10 3 17 28 38 46 51 55 56 54 50 46 44 42 39 37 35 28 16 0 -21 -46 -75 -107
-55 -38 -22 -6 8 21 32 42 51 57 62 64 64 61 56 53 51 49 46 44 41 33 21 4 -18 -44 -72 -104 -139
-15 0 13 26 38 48 57 63 69 72 73 72 68 63 61 58 56 53 51 47 38 25 7 -15 -41 -70 -103 -137 -173
21 33 45 54 63 71 76 80 82 82 79 74 71 68 66 63 61 58 53 43 28 9 -13 -39 -69 -101 -136 -172 -210
53 63 72 79 84 89 91 92 90 86 81 78 76 73 71 68 65 58 46 31 11 -12 -39 -68 -100 -135 -171 -209 -247
81 88 94 98 101 102 101 98 92 89 86 84 81 78 76 71 63 50 33 13 -11 -39 -69 -101 -135 -171 -209 -247 -285
104 108 111 112 112 109 105 100 97 94 91 89 86 83 77 67 52 34 13 -12 -39 -69 -102 -137 -172 -209 -246 -285 -323
122 123 123 121 117 111 108 105 102 99 97 94 89 81 69 54 35 13 -13 -41 -71 -103 -138 -174 -211 -248 -285 -322 -359
135 133 129 124 120 117 113 110 108 105 101 95 85 72 55 34 11 -15 -44 -74 -107 -141 -176 -213 -250 -287 -323 -358 -393
141 136 132 128 125 122 119 116 113 108 100 88 73 54 33 9 -18 -46 -78 -111 -145 -180 -216 -252 -289 -325 -360 -393 -424
144 140 137 134 130 127 124 120 113 103 89 72 53 31 5 -22 -52 -82 -115 -150 -185 -220 -256 -291 -327 -361 -394 -424 -452
149 146 143 139 136 132 126 117 105 90 71 50 27 1 -27 -57 -89 -121 -155 -189 -225 -261 -295 -329 -362 -394 -424 -451 -475
155 151 148 144 139 131 119 105 88 69 46 22 -5 -33 -63 -95 -128 -162 -196 -230 -265 -299 -333 -365 -396 -424 -450 -474 -500
160 157 152 144 133 120 104 85 64 41 16 -12 -41 -71 -102 -135 -169 -203 -237 -271 -304 -337 -368 -398 -425 -450 -472 -500 -515
164 157 146 134 118 101 81 59 34 8 -19 -49 -80 -111 -144 -176 -210 -244 -277 -309 -341 -371 -400 -426 -449 -473 -500 -508 -510
160 147 132 115 96 75 52 26 -1 -29 -58 -89 -121 -153 -186 -218 -251 -284 -315 -346 -374 -401 -426 -449 -474 -498 -501 -503 -505
145 129 110 89 67 42 17 -10 -39 -69 -100 -131 -163 -195 -228 -259 -290 -321 -350 -378 -404 -428 -449 -475 -491 -493 -495 -497 -499
123 103 81 57 32 6 -22 -50 -81 -111 -142 -174 -205 -237 -268 -298 -327 -355 -382 -406 -428 -452 -478 -483 -485 -488 -490 -492 -494
93 70 46 21 -7 -35 -64 -93 -123 -154 -185 -216 -246 -276 -306 -334 -361 -386 -408 -429 -455 -473 -475 -478 -480 -483 -485 -487 -489
"""
LAND = np.array([[float(one) / 100 for one in row.split()] for row in HEIGHTS.strip().splitlines()])

# The yard's wall, m before the foot and to the left. It goes round counterclockwise as seen from above, from the gate to the gate.
GATE = ((13.0, 7.2), (13.0, 10.0))
YARD = [GATE[1], (12.4, 14.5), (8.0, 16.0), (-8.0, 15.6), (-17.0, 13.0), (-24.0, 7.0), (-28.5, -3.0), (-29.0, -17.5), (-10.0, -15.6), (3.0, -15.0), (9.0, -9.0), (12.6, 0.0), GATE[0]]
PATH = [(6.85, 5.6), (8.2, 7.0), (10.2, 8.3), (13.0, 8.6), (15.6, 9.2), (17.2, 11.2), (17.6, 13.6)]
S = 1.7  # as in rabenkamm.scene


def land(front, left):
    """In m, at places of the yard."""
    a, b = (np.clip(v, 0, n - 1.001) for v, n in zip(((FRONT - np.asarray(front, float)) / STEP, (np.asarray(left, float) - SIDE) / STEP), LAND.shape))
    i, j = a.astype(int), b.astype(int)
    a, b = a - i, b - j
    return (LAND[i, j] * (1 - b) + LAND[i, j + 1] * b) * (1 - a) + (LAND[i + 1, j] * (1 - b) + LAND[i + 1, j + 1] * b) * a


def along(points, step):
    """Places on a line of straight pieces, about `step` apart, with its corners."""
    points, out = np.array(points, float), []
    for a, b in zip(points[:-1], points[1:]):
        count = max(1, round(np.hypot(*(b - a)) / step))
        out += [a + (b - a) * i / count for i in range(count)]
    return np.array(out + [points[-1]])


def arch(low, half, high, parts):
    """A window or door with a round head, `high` up to where that begins, counterclockwise from its lower left."""
    q = np.linspace(0, np.pi, parts + 1)
    return np.vstack([[(-half, low), (half, low)], np.column_stack([half * np.cos(q), low + high + half * np.sin(q)])])


def circle(middle, r, parts):
    q = np.arange(parts) / parts * 2 * np.pi
    return np.column_stack([r * np.cos(q), middle + r * np.sin(q)])


def inside(points, ring):
    """Which points are in a ring."""
    a, b, p = ring, np.roll(ring, -1, 0), points[:, None]
    crosses = (a[:, 1] > p[..., 1]) != (b[:, 1] > p[..., 1])
    rise = np.where(b[:, 1] == a[:, 1], 1e-9, b[:, 1] - a[:, 1])
    return ((crosses & (p[..., 0] < a[:, 0] + (p[..., 1] - a[:, 1]) * (b[:, 0] - a[:, 0]) / rise)).sum(1) % 2).astype(bool)


class Wall:
    """A flat side of a building: u along it and v up it, both in m, and `out` from it."""

    def __init__(self, origin, across, up=(0, 0, 1)):
        self.o, self.u, self.v = np.array(origin, float), unit(np.array(across, float)), unit(np.array(up, float))
        self.n = np.cross(self.u, self.v)

    def at(self, uv, out=0.0):
        uv = np.asarray(uv, float).reshape(-1, 2)
        return self.o + uv[:, :1] * self.u + uv[:, 1:] * self.v + self.n * out


class Chapel(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(7)
        # Stains and shades that never repeat: waves of all directions, laid over each other.
        self.waves = [(k.rng.normal(size=(9, 3)), k.rng.uniform(0, 6.28, 9)) for _ in range(3)]
        s, c = k.surface, k.colour
        self.plaster, self.stone, self.rubble, self.slate = s("plaster_worn"), s("stone_blocks"), s("stone_rubble"), s("tiles_slate")
        self.tiles, self.wood, self.iron, self.glass, self.granite = s("tiles_flat"), s("planks_grey"), s("steel_painted"), s("glass"), s("stone_granite")
        # Stones of one piece need a surface without joints, and wood that lies one whose grain lies.
        self.zinc, self.whole_stone, self.lying, self.soil = s("roof_metal"), s("concrete_stained"), s("boards_level"), s("plaster_rough")
        self.white, self.sandstone = np.array(c("paint_chalk", 0.80)), np.array(c("sandstone", 0.95))
        self.lime, self.grey, self.dry = np.array(c("limestone", 0.82)), np.array(c("granite", 0.85)), np.array(c("vineyard_stone"))
        self.black, self.oak, self.old = np.array(c("iron")), np.array(c("door_brown")), np.array(c("planks_grey"))
        self.algae, self.moss, self.lead = np.array(c("algae")), np.array(c("moss")), np.array(c("zinc", 0.7))
        self.roof, self.spire = np.array(c("tile_red_dark", 1.12)), np.array(c("slate", 1.05))
        self.pane, self.dark = np.array(c("glass")), np.array(c("soot"))

    # ---- Surfaces with dirt

    def noise(self, place, size, which=0):
        """From -1 to 1, with spots of about `size` m."""
        way, begin = self.waves[which]
        return np.tanh(np.sin(np.asarray(place) @ way.T * 2.6 / size + begin).sum(-1) / 2.4)

    def mixed(self, colour, other, share):
        share = np.clip(share, 0, 1)[:, None]
        return np.asarray(colour) * (1 - share) + np.asarray(other) * share

    def plastered(self, drops=(), top=99.0, foot=1.2):
        """White and weathered: grey from the rain below the roof and each sill, with green and brown above the plinth. `drops` has the
        sills on this wall: where, how high, and half their width."""
        def paint(place, uv):
            fine, broad = self.noise(place, 0.9), self.noise(place, 3.5, 1)
            colour = self.white * (1 + 0.045 * fine + 0.075 * broad)[:, None]
            streak = self.noise(np.column_stack([uv[:, 0], 0.07 * uv[:, 1], 0 * uv[:, 0]]), 0.7, 2)
            colour = self.mixed(colour, self.white * (0.55, 0.54, 0.50), np.clip(1 - (top - uv[:, 1]) / 2.2, 0, 1) * (0.42 + 0.4 * streak))
            for at, sill, half in drops:
                below = sill - uv[:, 1]
                share = np.where(below >= -0.05, np.exp(-np.maximum(below, 0) / 1.5), 0) * np.clip(1.25 - np.abs(uv[:, 0] - at) / (half + 0.15), 0, 1)
                colour = self.mixed(colour, self.white * (0.50, 0.48, 0.42), share * 0.62)
            damp = np.clip(1 - (uv[:, 1] - foot) / (0.95 + 0.55 * fine), 0, 1)
            colour = self.mixed(colour, np.array((0.23, 0.215, 0.155)) / AS_IT_IS, 0.62 * damp)
            # Where a patch has come off, the older and browner coat shows.
            return self.mixed(colour, np.array((0.36, 0.31, 0.235)) / AS_IT_IS, 0.75 * (self.noise(place, 1.7, 2) - 0.86) / 0.1)
        return paint

    def spotted(self, colour, other, much=0.3, size=1.2, shade=0.12):
        def paint(place, uv):
            seen = np.asarray(colour) * (1 + shade * self.noise(place, 0.5 * size))[:, None]
            return self.mixed(seen, other, much * (0.35 + self.noise(place, size, 1)))
        return paint

    def flat(self, wall, ring, sheet, paint, step, holes=(), sees=0.9, more=(), out=0.0):
        """Any flat shape with holes, cut so finely that its colours can change on it. `sees` can be a function of uv."""
        ring = np.asarray(ring, float)
        points, edges = [], []
        for one in (ring, *holes):
            first, count = len(points), len(one)
            points += list(map(tuple, one))
            edges += [(first + i, first + (i + 1) % count) for i in range(count)]
        low, high = ring.min(0), ring.max(0)
        count = np.maximum(np.round((high - low) / step).astype(int), 1)
        u, v = (np.linspace(a, b, n + 1) for a, b, n in zip(low, high, count))
        grid = np.stack(np.meshgrid(u, v, indexing="ij"), -1).reshape(-1, 2)
        grid = np.vstack([grid, *(np.asarray(one, float).reshape(-1, 2) for one in more)]) + 1e-7
        good = inside(grid, ring)
        for one in holes:
            good &= ~inside(grid, np.asarray(one))
        for one in (ring, *holes):
            a, b = np.asarray(one), np.roll(one, -1, 0)
            way, p = b - a, grid[:, None] - a
            t = np.clip((p * way).sum(-1) / np.maximum((way**2).sum(-1), 1e-12), 0, 1)
            good &= np.linalg.norm(p - t[..., None] * way, axis=-1).min(1) > min(0.3 * step, 0.25)
        points += list(map(tuple, grid[good]))
        v2, _, faces, *_ = delaunay_2d_cdt([Vector(p) for p in points], edges, [], 0, 1e-5)
        uv, t = np.array([tuple(p) for p in v2]), np.array([f for f in faces if len(f) == 3], int)
        middle = uv[t].mean(1)
        keep = inside(middle, ring)
        for one in holes:
            keep &= ~inside(middle, np.asarray(one))
        t = t[keep]
        a, b, c = uv[t].transpose(1, 0, 2)
        area = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0])
        t[area < 0] = t[area < 0][:, ::-1]
        t = t[np.abs(area) > 1e-7]
        place = wall.at(uv, out)
        return [self.on(place, uv, wall.n, sees(uv) if callable(sees) else sees, paint(place, uv) if callable(paint) else paint, sheet, t)]

    def on(self, place, uv, normal, sees, colour, sheet, t):
        uv = np.asarray(uv, float) * (1, -1) / self.k.wide(sheet)
        uv = uv - np.floor(uv.min(0))
        return shape(place, np.clip(uv, 0, 15.9), normal, np.asarray(sees, float).reshape(-1, 1) if np.ndim(sees) else sees, np.maximum(colour, 0), sheet, 1, t)

    def quads(self, a, b, sheet, colour, sees=0.85, closed=True, vary=0.0):
        """Between two lines of as many points: `b` is on the left of the way along `a` as seen from outside."""
        a, b, out = np.asarray(a), np.asarray(b), []
        for i in range(len(a) - (0 if closed else 1)):
            j = (i + 1) % len(a)
            corners = np.array([a[i], a[j], b[j], b[i]])
            if np.linalg.norm(np.cross(corners[2] - corners[0], corners[3] - corners[1])) > 1e-6:
                c = corners
                n = unit(np.cross(c[2] - c[0], c[3] - c[1]))
                side = unit(c[1] - c[0]) if np.linalg.norm(c[1] - c[0]) > 1e-6 else unit(c[2] - c[3])
                uv = np.column_stack([c @ side, c @ np.cross(n, side)])
                out.append(self.on(c, uv, n, sees, np.asarray(colour) * (1 + vary * self.k.rng.uniform(-1, 1)), sheet, [[0, 1, 2], [0, 2, 3]]))
        return out

    def opening(self, wall, inner, outer, deep, detail, colour=None):
        """A frame of stone round a hole, a hand's width before the wall, and the hole's sides `deep` into it."""
        colour = self.sandstone if colour is None else colour
        proud = 0.045
        out = self.quads(wall.at(outer, proud), wall.at(inner, proud), self.stone, colour, 0.9, vary=0.13 if detail < 2 else 0.0)
        if detail < 2:
            out += self.quads(wall.at(outer, 0), wall.at(outer, proud), self.stone, colour * 0.9, 0.7)
        return out + self.quads(wall.at(inner, proud), wall.at(inner, -deep), self.stone, colour * 0.85, 0.5)

    def corner(self, x, y, sx, sy, low, high, detail):
        """Blocks on the corner of a wall, long and short in turn."""
        out, count, proud = [], round((high - low) / 0.55), 0.035
        z = np.linspace(low, high, count + 1)
        for i in range(count):
            a, b = (0.82, 0.48) if i % 2 else (0.48, 0.82)
            colour = self.sandstone * self.k.rng.uniform(0.82, 1.12)
            colour = colour + (self.algae - colour) * 0.35 * max(0, 1 - i / 4)
            gap = 0.012 if detail == 0 else 0
            x_, y_ = sorted((x + sx * proud, x - sx * a)), sorted((y + sy * proud, y - sy * b))
            sides = self.box(x_, y_, (z[i] + gap, z[i + 1] - gap), self.stone, colour, top=detail == 0, sees=0.88)
            # In the order of `box`: to -y, x, y and -x. Of the two hidden ones nothing is to be seen.
            out += [sides[0 if sy < 0 else 2], sides[1 if sx > 0 else 3]] + ([sides[2 if sy < 0 else 0], sides[3 if sx > 0 else 1]] + sides[4:5] if detail == 0 else [])
        return out

    def around(self, x, y, z, proud, sheet, colour, detail):
        """A band of stone round a tower, with a slope on top that sheds the rain."""
        out = self.box((x[0] - proud, x[1] + proud), (y[0] - proud, y[1] + proud), z, sheet, colour, top=False, sees=0.85)
        if detail < 2:
            high = z[1] + proud * 0.7
            ring = lambda e, h: np.array([(x[0] - e, y[0] - e, h), (x[1] + e, y[0] - e, h), (x[1] + e, y[1] + e, h), (x[0] - e, y[1] + e, h)])
            out += self.quads(ring(proud, z[1]), ring(0, high), sheet, colour * 0.92, 0.95)
        return out

    # ---- The chapel

    def chapel(self, detail):
        cut = (0.62, 1.15, 2.6)[detail]
        parts = (12, 8, 6)[detail]
        shade = lambda top: lambda uv: np.clip(0.92 - 0.30 * np.exp(-(top - uv[:, 1]) / 0.8) - 0.14 * np.exp(-(uv[:, 1] - 1.2) / 0.7), 0.3, 1)
        out = []
        # The nave: 18.7 m long, with three windows on each side.
        half, back, eaves, ridge, foot = 5.61, 18.7, 7.82, 13.94, 1.19
        plinth = self.spotted(self.dry * 1.05, self.algae, 0.5)
        for sign in (-1, 1):
            wall = Wall((sign * half, 0 if sign > 0 else back, 0), (0, sign, 0))
            along_it = [(y if sign > 0 else back - y) for y in (4.08, 9.35, 14.62)]
            low, wide, high = 2.89, 0.714, 2.86
            holes = [arch(low, wide, high, parts) + (u, 0) for u in along_it]
            drops = [(u, low - 0.2, wide + 0.25) for u in along_it]
            more = [np.array([(u + du, v) for du in (-0.95, -0.5, 0, 0.5, 0.95) for v in np.arange(1.4, 2.6, cut)]) for u in along_it] if detail < 2 else []
            out += self.flat(wall, [(0, foot), (back, foot), (back, eaves), (0, eaves)], self.plaster, self.plastered(drops, eaves), cut, holes, shade(eaves), more)
            for u in along_it:
                out += self.window_of_glass(wall, u, low, wide, high, detail, parts)
            out += self.flat(Wall((sign * (half + 0.26), -0.26 if sign > 0 else back + 0.26, 0), (0, sign, 0)), [(0, -4.6), (back + 0.52, -4.6), (back + 0.52, foot), (0, foot)], self.rubble, plinth, 1.3 * cut, sees=0.72)
            ledge = np.array([(sign * (half + 0.26), -0.26 if sign > 0 else back + 0.26, foot), (sign * (half + 0.26), back + 0.26 if sign > 0 else -0.26, foot)])
            out += self.quads(ledge, ledge - (sign * 0.3, 0, -0.12), self.stone, self.sandstone * 0.75, 0.9, closed=False)
        # Its two ends. The tower hides most of the front one.
        for y, sign in ((0.0, 1), (back, -1)):
            wall = Wall((0, y, 0), (sign, 0, 0))
            hole = [circle(9.7, 0.72, 2 * parts)] if sign < 0 else []
            ring = [(-half, foot), (half, foot), (half, eaves), (0, ridge - 0.2), (-half, eaves)]
            out += self.flat(wall, ring, self.plaster, self.plastered([(0, 8.9, 0.6)] if hole else (), 99), cut, hole, lambda uv: np.clip(0.9 - 0.15 * np.exp(-(uv[:, 1] - 1.2) / 0.7), 0.3, 1))
            if hole:
                out += self.opening(wall, hole[0], circle(9.7, 0.98, 2 * parts), 0.32, detail)
                out += self.flat(wall, circle(9.7, 0.74, 2 * parts), self.glass, self.pane, 9, out=-0.3)
            y_ = y - sign * 0.26
            out += self.flat(Wall((0, y_, 0), (sign, 0, 0)), [(-half - 0.26, -4.6), (half + 0.26, -4.6), (half + 0.26, foot), (-half - 0.26, foot)], self.rubble, plinth, 1.3 * cut, sees=0.72)
            for sx in (-1, 1):
                out += self.corner(sx * half, y, sx, -sign, foot, eaves - 0.25, detail)
        out += self.roof_of_nave(half, back, eaves, ridge, cut, detail)
        out += self.tower(cut, parts, detail, plinth)
        return together(out)

    def window_of_glass(self, wall, u, low, wide, high, detail, parts):
        """Panes in lead, deep in a frame of stone, with a sill that hangs over."""
        out = self.opening(wall, arch(low, wide, high, parts) + (u, 0), arch(low - 0.2, wide + 0.24, high + 0.2, parts) + (u, 0), 0.34, detail)
        out += self.flat(wall, arch(low, wide, high, parts) + (u, 0), self.glass, self.pane, 9, sees=0.8, out=-0.3)
        if detail < 2:
            sill = [wall.at([(u - wide - 0.34, low - v), (u + wide + 0.34, low - v)], e) for v, e in ((0.30, 0.0), (0.24, 0.17), (0.12, 0.17), (0.04, 0.0))]
            for a, b, sees in ((0, 1, 0.3), (1, 2, 0.85), (2, 3, 0.95)):
                out += self.quads(sill[a], sill[b], self.stone, self.sandstone * 0.95, sees, closed=False)
            thick = 0.05 if detail == 0 else 0.07
            for v in np.linspace(low, low + high, 5 if detail == 0 else 3)[1:]:
                a, b = wall.at([(u - wide, v), (u + wide, v)], -0.26)
                out += self.beam(a, b, thick, self.iron, self.black * 1.2)
            a, b = wall.at([(u, low), (u, low + high + wide)], -0.26)
            out += self.beam(a, b, thick, self.iron, self.black * 1.2)
        return out

    def roof_of_nave(self, half, back, eaves, ridge, cut, detail):
        out, side, low, ends, thick = [], 6.375, eaves - 0.765, (-0.51, back + 0.85), 0.2
        long = np.hypot(side, ridge - low)
        old = np.array(self.k.colour("tile_brown", 0.95))

        def paint(place, uv):
            tiles = self.roof * (1 + 0.10 * self.noise(place, 0.8) + 0.13 * self.noise(place, 4.0, 1))[:, None]
            tiles = self.mixed(tiles, old, 0.45 + 0.5 * self.noise(place, 2.6, 2))
            # Moss begins at the eaves.
            return self.mixed(tiles, self.moss, (0.75 - uv[:, 1] / long) * (0.35 + 0.65 * self.noise(place, 1.4)))

        for sign in (-1, 1):
            begin, up = (sign * side, ends[0] if sign > 0 else ends[1], low), unit(np.array([-sign * side, 0, ridge - low]))
            wall, wide = Wall(begin, (0, sign, 0), up), ends[1] - ends[0]
            out += self.flat(wall, [(0, 0), (wide, 0), (wide, long), (0, long)], self.tiles, paint, 1.3 * cut, sees=0.97)
            # Below it, and its edges.
            under = wall.at([(0, 0), (wide, 0), (wide, long), (0, long)], 0) - (0, 0, thick)
            out.append(self.face(under[::-1], self.wood, self.old * 0.5, sees=0.3))
            for a, b in ((0, 1), (1, 2), (3, 0)):
                top = wall.at([(0, 0), (wide, 0), (wide, long), (0, long)])
                out.append(self.face([under[a], under[b], top[b], top[a]], self.wood, self.old * 0.62, sees=0.7))
            if detail < 2:
                # Gutter, and a pipe down each corner at the back.
                y0, y1, x, z = ends[0] + 0.1, ends[1] - 0.1, sign * (side + 0.07), low - 0.06
                q = np.linspace(-np.pi, 0, 5 if detail == 0 else 3)
                rim = [np.array([(x + 0.09 * np.cos(a), y, z + 0.1 * np.sin(a)) for a in q]) for y in (y0, y1)]
                out += self.quads(rim[1], rim[0], self.zinc, self.lead, 0.75, closed=False)
                x_ = sign * (half + 0.12)
                out += self.beam((x, back + 0.3, z - 0.08), (x_, back - 0.35, z - 0.9), 0.1, self.zinc, self.lead) + self.beam((x_, back - 0.35, z - 0.9), (x_, back - 0.35, 0.9), 0.1, self.zinc, self.lead)
        # The ridge's own tiles.
        count = (40, 1, 1)[detail]
        y = np.linspace(ends[0], ends[1], count + 1)
        for i in range(count):
            r = 0.17 if i % 2 else 0.19
            bow = lambda y: np.array([(r * np.cos(a) * 1.25, y, ridge - 0.10 + r * np.sin(a) * 1.3) for a in np.linspace(0, np.pi, 5 if detail == 0 else 4)])
            out += self.quads(bow(y[i + 1]), bow(y[i]), self.tiles, self.roof * self.k.rng.uniform(0.8, 1.1), 0.98, closed=False)
        return out

    def tower(self, cut, parts, detail, plinth):
        out, half, middle, foot, top = [], 3.06, -2.55, 1.19, 17.68
        x, y = (-half, half), (middle - half, middle + half)
        walls = [Wall((0, y[0], 0), (1, 0, 0)), Wall((x[1], middle, 0), (0, 1, 0)), Wall((0, y[1], 0), (-1, 0, 0)), Wall((x[0], middle, 0), (0, -1, 0))]
        low, wide, high = 12.92, 0.765, 1.79
        sound, inner = arch(low, wide, high, parts), 0.55
        for i, wall in enumerate(walls):
            holes, drops = [sound], [(0, low - 0.2, wide + 0.2), (0, 11.2, half)]
            if i == 0:
                holes += [arch(1.275, 1.054, 1.86, parts), circle(8.1, 0.78, 2 * parts)]
                drops.append((0, 7.2, 0.7))
            if i % 2:
                holes.append(arch(6.1, 0.28, 1.15, parts))
                drops.append((0, 5.9, 0.3))
            shade = lambda uv: np.clip(0.93 - 0.32 * np.exp(-np.abs(top - uv[:, 1]) / 0.7) - 0.15 * np.exp(-(uv[:, 1] - 1.2) / 0.7) - 0.14 * np.exp(-np.abs(11.1 - uv[:, 1]) / 0.35), 0.3, 1)
            out += self.flat(wall, [(-half, foot), (half, foot), (half, top), (-half, top)], self.plaster, self.plastered(drops, top), cut, holes, shade)
            out += self.opening(wall, sound, arch(low - 0.2, wide + 0.26, high + 0.2, parts), inner, detail)
            # The belfry's walls from inside, on which little light falls.
            within = Wall(wall.o - wall.n * inner, -wall.u)
            out += self.flat(within, [(-half + inner, 12.0), (half - inner, 12.0), (half - inner, top), (-half + inner, top)], self.plaster, self.white * 0.5, 9, [sound * (-1, 1)], 0.4)
            if i == 0:
                eye = holes[2]
                out += self.opening(wall, eye, circle(8.1, 1.06, 2 * parts), 0.34, detail)
                out += self.flat(wall, circle(8.1, 0.8, 2 * parts), self.glass, self.pane, 9, out=-0.3)
                if detail < 2:
                    # A cross of stone in the round window.
                    for q in np.arange(4) * np.pi / 4:
                        a, b = wall.at([(0.78 * np.cos(q), 8.1 + 0.78 * np.sin(q)), (-0.78 * np.cos(q), 8.1 - 0.78 * np.sin(q))], -0.2)
                        out += self.beam(a, b, 0.09, self.stone, self.sandstone * 0.8)
            if i % 2:
                out += self.opening(wall, holes[1], arch(5.95, 0.45, 1.3, parts), 0.4, detail)
                out += self.flat(wall, arch(6.1, 0.3, 1.15, parts), self.glass, self.pane, 9, out=-0.36)
            out += self.flat(Wall(wall.o + wall.n * 0.26, wall.u), [(-half - 0.26, -4.8), (half + 0.26, -4.8), (half + 0.26, foot), (-half - 0.26, foot)], self.rubble, plinth, 1.3 * cut, sees=0.72)
        out += self.around(x, y, (foot - 0.02, foot + 0.12), 0.2, self.stone, self.sandstone * 0.8, detail)
        for sx in (-1, 1):
            for sy in (-1, 1):
                for a, b in ((foot + 0.1, 11.2), (11.6, 17.4)):
                    out += self.corner(sx * half, middle + sy * half, sx, sy, a, b, detail)
        out += self.around(x, y, (11.22, 11.5), 0.2, self.stone, self.sandstone, detail)
        out += self.around(x, y, (17.3, 17.5), 0.2, self.stone, self.sandstone, detail) + self.around(x, y, (17.5, 17.7), 0.36, self.stone, self.sandstone * 0.95, detail)
        # The floor below the bell, the bell in its frame of oak, and what is above it.
        i = half - inner
        out.append(self.face([(-i, middle - i, 12.0), (i, middle - i, 12.0), (i, middle + i, 12.0), (-i, middle + i, 12.0)], self.wood, self.old * 0.5, sees=0.4))
        out.append(self.face([(-i, middle + i, 17.4), (i, middle + i, 17.4), (i, middle - i, 17.4), (-i, middle - i, 17.4)], self.wood, self.old * 0.3, sees=0.25))
        out += self.bell(middle, detail)
        out += self.pointed(middle, detail, cut)
        out += self.entrance(walls[0], y[0], detail, parts)
        return out

    def bell(self, middle, detail):
        bronze = np.array(self.k.colour("copper_young", 0.6))
        curve = [(0.62, 13.15), (0.55, 13.3), (0.42, 13.65), (0.35, 14.05), (0.26, 14.25), (0.0, 14.32)]
        if detail:
            curve = [curve[0], curve[2], curve[4], curve[5]]
        count, out = (14, 8, 6)[detail], []
        q = np.arange(count) / count * 2 * np.pi
        rings = [np.column_stack([r * np.cos(q), middle + r * np.sin(q), np.full(count, z)]) for r, z in curve]
        for a, b in zip(rings[:-1], rings[1:]):
            out += self.quads(a, b, self.iron, bronze, 0.6)
        out += self.box((-2.5, 2.5), (middle - 0.13, middle + 0.13), (14.4, 14.75), self.lying, self.old * 0.6, sees=0.5)
        if detail == 0:
            out += self.beam((0, middle, 14.3), (0, middle, 14.45), 0.2, self.iron, self.black)
            out += self.beam((0, middle, 12.95), (0, middle, 13.5), 0.1, self.iron, self.black)
        return out

    def pointed(self, middle, detail, cut):
        """The spire: first flat and then steep, with lead on its edges, and an iron cross."""
        out, rings = [], [(3.825, 17.68), (2.295, 19.89), (0.0, 28.9)]
        ring = lambda r, z: np.array([(-r, middle - r, z), (r, middle - r, z), (r, middle + r, z), (-r, middle + r, z)])
        out.append(self.face(ring(3.825, 17.62)[::-1], self.wood, self.old * 0.55, sees=0.35))
        out += self.quads(ring(3.825, 17.62), ring(3.825, 17.72), self.zinc, self.lead, 0.8)

        def paint(place, uv):
            slates = self.spire * (1 + 0.13 * self.noise(place, 0.7) + 0.12 * self.noise(place, 3.0, 1))[:, None]
            slates = self.mixed(slates, np.array(self.k.colour("slate_pale", 1.25)), 0.5 * self.noise(place, 1.1, 2))
            return self.mixed(slates, self.moss, 0.45 * (19.9 - place[:, 2]) / 2 * (0.3 + self.noise(place, 1.3)))

        ways = [((1, 0, 0), (0, -1)), ((0, 1, 0), (1, 0)), ((-1, 0, 0), (0, 1)), ((0, -1, 0), (-1, 0))]
        for (a, z), (b, high) in zip(rings[:-1], rings[1:]):
            up = np.hypot(a - b, high - z)
            for across, (ox, oy) in ways:
                wall = Wall((ox * a, middle + oy * a, z), across, (-ox * (a - b), -oy * (a - b), high - z))
                shape_of = [(-a, 0), (a, 0), (b, up), (-b, up)] if b else [(-a, 0), (a, 0), (0, up)]
                out += self.flat(wall, shape_of, self.slate, paint, 1.2 * cut, sees=0.97)
            if detail < 2:
                for (p, r) in zip(ring(a, z), ring(max(b, 0.02), high)):
                    out += self.beam(p, r, 0.11, self.zinc, self.lead)
        iron = self.black * 1.3
        out += self.beam((0, middle, 28.6), (0, middle, 31.1), 0.1, self.iron, iron) + self.beam((-0.62, middle, 30.2), (0.62, middle, 30.2), 0.1, self.iron, iron)
        out += self.ball((0, middle, 28.95), 0.2, (10, 6, 4)[detail], self.zinc, np.array(self.k.colour("copper", 0.9)))
        return out

    def ball(self, middle, r, count, sheet, colour):
        q, out = np.arange(count) / count * 2 * np.pi, []
        rows = np.linspace(-1.5, 1.5, max(4, count // 2 + 1))
        rings = [np.column_stack([r * np.cos(e) * np.cos(q), r * np.cos(e) * np.sin(q), np.full(count, r * np.sin(e))]) + middle for e in rows]
        for a, b in zip(rings[:-1], rings[1:]):
            out += self.quads(a, b, sheet, colour, 0.9)
        return out

    def entrance(self, wall, front, detail, parts):
        """Two leaves of oak in a portal of stone, a landing, and steps down to the left, where the hill is higher."""
        low, wide, high = 1.275, 1.054, 1.86
        out = self.opening(wall, arch(low, wide, high, parts), arch(low, wide + 0.34, high + 0.0, parts), 0.4, detail)
        board = lambda place, uv: self.oak[None] * (1 + 0.22 * np.sin(np.floor(uv[:, :1] / 0.19) * 12.9)) * (0.85 + 0.15 * np.clip((uv[:, 1:] - low) / 1.2, 0, 1))
        out += self.flat(wall, arch(low, wide, high, parts), self.wood, board, 0.19 if detail == 0 else 0.8, sees=0.6, out=-0.34)
        if detail < 2:
            for v in (1.75, 2.75):
                for s in (-1, 1):
                    a, b = wall.at([(s * 1.02, v), (s * 0.25, v)], -0.32)
                    out += self.beam(a, b, 0.07, self.iron, self.black)
            a, b = wall.at([(0, low), (0, low + high + wide)], -0.32)
            out += self.beam(a, b, 0.06, self.wood, self.oak * 0.6)
        worn = self.lime * 0.85
        out += self.box((-2.04, 2.04), (front - 2.35, front), (-4.6, 1.10), self.rubble, self.dry, top=False, sees=0.72)
        out += self.box((-2.1, 2.1), (front - 2.42, front), (1.10, 1.22), self.granite, worn, sees=0.9)
        for i in range(11):
            x0, z = 2.04 + 0.32 * i, 1.22 - 0.175 * (i + 1)
            tint = worn * self.k.rng.uniform(0.86, 1.05)
            out += self.box((x0, x0 + 0.32), (front - 2.3, front - 0.32), (z - 0.175 if detail == 0 else z - 3.0, z), self.granite, tint, sees=0.88)
            if detail == 0:
                out += self.box((x0, x0 + 0.32), (front - 2.24, front - 0.36), (z - 3.0, z - 0.17), self.rubble, self.dry, top=False, sees=0.65)
        # A rail of iron at its open edges.
        if detail < 2:
            y, rail = front - 2.22, [(-1.95, 2.16), (2.0, 2.16), (5.5, 0.25)]
            for (xa, za), (xb, zb) in zip(rail[:-1], rail[1:]):
                out += self.beam((xa, y, za), (xb, y, zb), 0.055, self.iron, self.black)
                count = max(1, round((xb - xa) / (0.16 if detail == 0 else 0.6)))
                for t in np.linspace(0, 1, count + 1):
                    x, z = xa + (xb - xa) * t, za + (zb - za) * t
                    out += self.beam((x, y, z - 0.98), (x, y, z), 0.025 if detail == 0 else 0.035, self.iron, self.black)
            out += self.beam((-1.95, y, 2.16), (-1.95, front - 0.1, 2.16), 0.055, self.iron, self.black)
        return out

    # ---- The yard

    def yard(self, detail):
        """Its wall of dry stones with slabs on top, the gate, and the path up to the steps."""
        out, step = [], (0.75, 1.3, 2.6)[detail]
        line = along(YARD, step)
        way = unit(np.gradient(line, axis=0))
        # Outwards: to the right of the way, since it goes round counterclockwise as seen from above.
        side = np.column_stack([-way[:, 1], way[:, 0]])
        centre = line.mean(0)
        side *= np.where(((line - centre) * side).sum(1) < 0, -1, 1)[:, None]
        thick, high = 0.26, 1.18
        foot = land(*line.T)
        # Its top goes with the hill, but more evenly, and in places it has sunk.
        top = np.convolve(np.pad(foot, 2, "edge"), np.ones(5) / 5, "valid") if detail < 2 else foot
        length = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(line, axis=0).T))])
        top = np.maximum(top, foot - 0.1) + high + 0.05 * np.sin(length * 0.7) + 0.03 * np.sin(length * 2.3 + 1)
        place = lambda off, z: np.column_stack([(line + side * off)[:, 1], -(line + side * off)[:, 0], z])
        moss = self.spotted(self.dry, self.moss, 0.55, 1.0)
        for sign in (1, -1):
            face_out = place(sign * (thick + 0.05), foot - 0.7), place(sign * (thick + 0.02), foot + 0.55 * high), place(sign * thick, top)
            n = unit(np.column_stack([sign * side[:, 1], -sign * side[:, 0], np.full(len(line), 0.04)]))
            for a, b, sees in ((face_out[0], face_out[1], (0.55, 0.8)), (face_out[1], face_out[2], (0.8, 0.88))):
                out.append(self.strip(a, b, n, self.rubble, moss, length, sees))
        # The slabs on top, each a little different.
        joints = np.arange(0, length[-1], (0.8, 1.6, 2.6)[detail])
        at = lambda s, off, z: np.array([np.interp(s, length, (line + side * off)[:, 1]), -np.interp(s, length, (line + side * off)[:, 0]), np.interp(s, length, top) + z])
        rng = self.k.rng
        for a in joints:
            b = min(a + joints[1] - (0.02 if detail == 0 else 0), length[-1])
            lift, colour = rng.uniform(-0.015, 0.02), self.mixed(self.lime[None] * 0.72 * rng.uniform(0.85, 1.12), self.moss, np.array([rng.uniform(-0.2, 0.55)]))[0]
            wide = thick + 0.07
            profile = [(wide, -0.02), (wide, 0.09), (0.0, 0.17), (-wide, 0.09), (-wide, -0.02)]
            ends = [np.array([at(s, off, z + lift) for off, z in profile]) for s in (a, b)]
            # Which way round depends on the way along.
            quads = self.quads(ends[0], ends[1], self.stone, colour, 0.92, closed=False)
            for c, t in quads:
                flipped = c[0, 5:8] @ (c[0, :3] - np.append(at((a + b) / 2, 0, 0)[:2], top.min() - 9)) < 0
                if flipped:
                    c[:, 5:8] *= -1
                    t = t[:, ::-1]
                out.append((c, t))
        out += self.gate(detail) + self.path(detail)
        return together(out)

    def strip(self, a, b, n, sheet, paint, length, sees):
        """Each piece looks one way, since the game lays the sheet on a wall by that."""
        i = np.arange(len(a) - 1)
        p = np.stack([a[i], a[i + 1], b[i + 1], b[i]], 1)
        flat = unit(np.cross(p[:, 2] - p[:, 0], p[:, 3] - p[:, 1]))
        turned = (flat * n[i]).sum(1) < 0
        flat[turned] *= -1
        t = i[:, None, None] * 4 + np.where(turned[:, None, None], [[0, 2, 1], [0, 3, 2]], [[0, 1, 2], [0, 2, 3]])
        p = p.reshape(-1, 3)
        uv = np.column_stack([np.stack([length[i], length[i + 1], length[i + 1], length[i]], 1).ravel() % 24, p[:, 2]])
        return self.on(p, uv, np.repeat(flat, 4, 0), np.tile([sees[0], sees[0], sees[1], sees[1]], len(i)), paint(p, uv), sheet, t.reshape(-1, 3))

    def gate(self, detail):
        out, (a, b) = [], np.array(GATE)
        for front, left in GATE:
            z = float(land(front, left))
            x, y, colour = (left - 0.33, left + 0.33), (-front - 0.33, -front + 0.33), self.sandstone * self.k.rng.uniform(0.85, 1.0)
            out += self.box(x, y, (z - 0.8, z + 1.85), self.stone, colour, top=False, sees=0.8)
            out += self.box((x[0] - 0.08, x[1] + 0.08), (y[0] - 0.08, y[1] + 0.08), (z + 1.85, z + 2.0), self.stone, colour * 0.9, sees=0.9)
            out += self.ball((left, -front, z + 2.22), 0.24, (12, 10, 6)[detail], self.stone, colour * 0.92)
        # Two leaves of iron. The left one stands open.
        z = float(land(*((a + b) / 2))) + 0.12
        for hinge, turn, sign in ((GATE[0], 0.0, 1), (GATE[1], -1.15, -1)):
            x0, y0 = hinge[1] + sign * 0.36, -hinge[0]
            run = np.array([sign * np.cos(turn), -sign * np.sin(turn)]) * 1.02
            at = lambda t, h: (x0 + run[0] * t, y0 + run[1] * t, z + h)
            count = (9, 6, 4)[detail]
            thick = (0.022, 0.03, 0.045)[detail]
            for t in np.linspace(0, 1, count):
                tall = 1.25 + 0.28 * np.sin(t * np.pi / 2)
                out += self.beam(at(t, 0), at(t, tall + 0.1), thick, self.iron, self.black)
            for h in (0.12, 1.1):
                out += self.beam(at(0, h), at(1, h), 1.5 * thick, self.iron, self.black)
        return out

    def path(self, detail):
        line = along(PATH, (0.6, 1.0, 1.7)[detail])
        way = unit(np.gradient(line, axis=0))
        side, wide = np.column_stack([-way[:, 1], way[:, 0]]), 0.72
        # Its edges are ragged and go into the land.
        rows = []
        for off, lift in ((-1.25, -0.06), (-0.8, 0.05), (0, 0.07), (0.8, 0.05), (1.25, -0.06)):
            p = line + side * (off * wide * (1 + 0.12 * np.sin(np.arange(len(line)) * 1.9 + off)))[:, None]
            rows.append(np.column_stack([p[:, 1], -p[:, 0], land(*p.T) + lift]))
        n, place = len(line), np.concatenate(rows)
        t = np.array([w for r in range(4) for i in range(n - 1) for q in [r * n + i] for w in ([q, q + 1, q + n + 1], [q, q + n + 1, q + n])])
        up = np.cross(place[t[:, 1]] - place[t[:, 0]], place[t[:, 2]] - place[t[:, 0]])[:, 2]
        t[up < 0] = t[up < 0][:, ::-1]
        colour = np.array((0.46, 0.39, 0.30)) * (1 + 0.12 * self.noise(place, 1.0))[:, None]
        return [shape(place, (place[:, :2] + 40) / 4.0, unit(np.array([0, -0.3, 1.0])), 0.85, colour, GRAVEL, 1, t)]

    # ---- Graves. None has a name that one could read.

    def slab(self, outline, deep, sheet, colour, detail, y=0.0):
        """An upright stone with this outline, from the front counterclockwise."""
        front, back = Wall((0, y - deep / 2, 0), (1, 0, 0)), Wall((0, y + deep / 2, 0), (-1, 0, 0))
        ring = np.asarray(outline, float)
        cut = 0.3 if detail == 0 else 9
        out = self.flat(front, ring, sheet, colour, cut, sees=0.85) + self.flat(back, ring[::-1] * (-1, 1), sheet, colour, cut, sees=0.8)
        plain = colour(np.zeros((1, 3)), np.zeros((1, 2)))[0]
        a, b = front.at(ring), back.at(ring * (-1, 1))
        return out + self.quads(a, b, sheet, plain, 0.85)[::1] if self.turns_out(a, b) else out + self.quads(b, a, sheet, plain, 0.85)

    @staticmethod
    def turns_out(a, b):
        """Whether the sides from `a` to `b` look away from the middle."""
        n = np.cross(a[1] - a[0], b[1] - a[0])
        return n @ (a[0] + a[1] - 2 * a.mean(0)) > 0

    def letters(self, y, z, wide, rows, colour):
        """What the rain has left of an inscription: shallow lines."""
        out = []
        for i in range(rows):
            x = -wide / 2 * self.k.rng.uniform(0.7, 1)
            while x < wide / 2 - 0.05:
                w = self.k.rng.uniform(0.04, 0.12)
                out += self.box((x, x + w), (y - 0.004, y), (z - 0.075 * i, z - 0.075 * i + 0.03), self.whole_stone, colour, top=False, sees=0.6)[:1]
                x += w + 0.035
        return out

    def plot(self, detail, colour):
        """What lies before a stone: a kerb round a bed of earth."""
        out = []
        for x, y in (((-0.45, -0.37), (-1.9, 0)), ((0.37, 0.45), (-1.9, 0)), ((-0.37, 0.37), (-1.9, -1.8))):
            out += self.box(x, y, (FOOT, 0.13), self.whole_stone, colour, sees=0.8)
        return out + [self.face([(-0.37, -1.8, 0.08), (0.37, -1.8, 0.08), (0.37, 0, 0.08), (-0.37, 0, 0.08)], self.soil, self.k.colour("earth", 0.8), sees=0.75)]

    def grave_round(self, detail):
        paint, ring = self.spotted(self.grey, self.moss, 0.6, 0.6), arch(-0.6, 0.34, 1.35, (10, 5, 3)[detail])
        return together(self.slab(ring, 0.16, self.whole_stone, paint, detail) + self.plot(detail, self.grey * 0.8) + (self.letters(-0.081, 0.72, 0.46, 4, self.grey * 0.72) if detail == 0 else []))

    def grave_cross(self, detail):
        """A cross of sandstone on a block."""
        paint = self.spotted(self.sandstone * 0.85, self.algae, 0.7, 0.5)
        ring = [(-0.09, 0.45), (0.09, 0.45), (0.09, 0.95), (0.32, 0.95), (0.32, 1.13), (0.09, 1.13), (0.09, 1.45), (-0.09, 1.45), (-0.09, 1.13), (-0.32, 1.13), (-0.32, 0.95), (-0.09, 0.95)]
        out = self.slab(ring, 0.14, self.whole_stone, paint, detail) + self.box((-0.3, 0.3), (-0.2, 0.2), (FOOT, 0.46), self.whole_stone, self.sandstone * 0.75, sees=0.8)
        return together(out + self.plot(detail, self.sandstone * 0.7) + (self.letters(-0.201, 0.33, 0.4, 3, self.sandstone * 0.75 * 0.72) if detail == 0 else []))

    def grave_gable(self, detail):
        paint = self.spotted(self.lime * 0.85, self.moss, 0.6, 0.6)
        ring = [(-0.38, -0.6), (0.38, -0.6), (0.38, 0.92), (0.44, 0.92), (0.44, 1.0), (0, 1.26), (-0.44, 1.0), (-0.44, 0.92), (-0.38, 0.92)]
        return together(self.slab(ring, 0.18, self.whole_stone, paint, detail) + (self.letters(-0.091, 0.78, 0.5, 5, self.lime * 0.85 * 0.72) if detail == 0 else []))

    def grave_iron(self, detail):
        """A cross of wrought iron in a rough stone, as smiths made them."""
        rust = np.array(self.k.colour("rust_dark"))
        out = self.box((-0.24, 0.24), (-0.18, 0.18), (FOOT, 0.3), self.whole_stone, self.grey * 0.85, sees=0.8)
        thick = 0.05 if detail == 0 else 0.07
        out += self.beam((0, 0, 0.28), (0, 0, 1.55), thick, self.iron, rust) + self.beam((-0.36, 0, 1.15), (0.36, 0, 1.15), thick, self.iron, rust)
        if detail == 0:
            q = np.arange(13) / 12 * 2 * np.pi
            for a, b in zip(q[:-1], q[1:]):
                out += self.beam((0.2 * np.cos(a), 0, 1.15 + 0.2 * np.sin(a)), (0.2 * np.cos(b), 0, 1.15 + 0.2 * np.sin(b)), 0.025, self.iron, rust)
            for x, z in ((0, 1.57), (-0.38, 1.15), (0.38, 1.15)):
                out += self.ball((x, 0, z), 0.045, 6, self.iron, rust)
        return together(out)

    # ---- By the way

    def cross(self, detail):
        """A wayside cross of sandstone, 3.1 m high, on three steps."""
        paint, out = self.spotted(self.sandstone * 0.92, self.algae, 0.65, 0.8), []
        for half, z in ((0.75, (FOOT, 0.18)), (0.55, (0.18, 0.38)), (0.32, (0.38, 1.15)), (0.39, (1.15, 1.27))):
            out += self.box((-half, half), (-half, half), z, self.whole_stone, self.sandstone * self.k.rng.uniform(0.76, 0.92), sees=0.82)
        w, arm = 0.12, 0.55
        ring = [(-w, 1.25), (w, 1.25), (w, 2.35), (arm, 2.35), (arm, 2.59), (w, 2.59), (w, 3.1), (-w, 3.1), (-w, 2.59), (-arm, 2.59), (-arm, 2.35), (-w, 2.35)]
        out += self.slab(ring, 0.22, self.whole_stone, paint, detail)
        if detail == 0:
            niche = Wall((0, -0.325, 0), (1, 0, 0))
            out += self.flat(niche, arch(0.55, 0.15, 0.25, 8), self.whole_stone, self.sandstone * 0.4, 9, sees=0.4)
        return together(out)

    def bench(self, detail):
        """Of thick old oak on two stones, with a back."""
        out, wood = [], self.old * 0.95
        for x in (-0.75, 0.75):
            out += self.box((x - 0.14, x + 0.14), (-0.2, 0.22), (FOOT, 0.40), self.whole_stone, self.grey * 0.85, sees=0.7)
            out += self.beam((x, 0.24, 0.1), (x, 0.36, 0.92), 0.07, self.iron, self.black)
        for y in (-0.15, 0.02, 0.19) if detail == 0 else (0.02,):
            half = 0.075 if detail == 0 else 0.245
            out += self.box((-1.05, 1.05), (y - half, y + half), (0.40, 0.46), self.lying, wood * self.k.rng.uniform(0.88, 1.08), sees=0.9)
        for z in (0.62, 0.8) if detail == 0 else (0.71,):
            half, y = (0.07 if detail == 0 else 0.16), 0.24 + 0.146 * (z - 0.1)
            out += self.box((-1.05, 1.05), (y - 0.055, y - 0.02), (z - half, z + half), self.lying, wood, sees=0.85)
        return together(out)


def make(k):
    m = Chapel(k)
    three = lambda one: [one(0), one(1), one(2)]
    return {"chapel": three(m.chapel), "yard": three(m.yard), "grave_round": three(m.grave_round), "grave_cross": three(m.grave_cross),
            "grave_gable": three(m.grave_gable), "grave_iron": three(m.grave_iron), "cross": three(m.cross), "bench": three(m.bench)}
