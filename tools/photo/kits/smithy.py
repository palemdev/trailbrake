"""The old hammer smithy at Schmiede: sooty brick on stone, slate, a water wheel that stands still, its race, and a yard with coal and iron.

x goes along the track's wall. The wheel is at the right end, where the cars come from, and the lean-to at the left one, where they
leave. The track is some 70 m away, so what one sees from the car is always the last shape: it is a real one.
"""
import numpy as np

from lib.shapes import moved, shape, together
from lib.solids import FOOT, Solids

HALF, DEEP, EAVES, RIDGE = 6.0, 9.0, 4.3, 8.6  # the house: x from -HALF to HALF, y from 0 to DEEP
STONE = 1.25  # so high its foot is of stone
WHEEL = (7.55, 4.2, 1.95)  # the middle of the wheel
ROUND = 1.95  # its radius
SOURCE = 18.5  # where the race comes out of its bank


class Smithy(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(909)
        s = k.surface
        self.brick, self.rubble, self.trim, self.slate = s("brick_sooty"), s("stone_rubble"), s("stone_dressed"), s("tiles_slate")
        self.boards, self.beams, self.iron, self.rust = s("planks_grey"), s("timber_beam"), s("steel_painted"), s("rust")
        self.weed, self.glass, self.zinc, self.black = s("weed"), s("glass"), s("roof_metal"), s("boards_tarred")
        self.painted, self.granite, self.stack = s("planks_painted"), s("stone_granite"), s("brick_dark")
        # Two sheets of its own: lumps, which are coal here, and the turf of the bank, as the ground around it has.
        self.lumps, self.turf = k.painted_scan("gravel_floor", "Diffuse.jpg", grey=0.6), k.painted_scan("leafy_grass", "Diffuse.jpg")
        c = k.colour
        self.c_brick, self.c_stone, self.c_trim, self.c_slate = c("brick_sooty", 1.0), c("smithy_stone", 1.2), c("sandstone", 0.72), c("slate", 0.95)
        self.c_wood, self.c_beam, self.c_iron, self.c_rust = c("planks_grey"), c("timber_beam"), c("iron"), c("rust_old")
        self.c_wet, self.c_soot, self.c_moss, self.c_door = c("rust_dark", 1.3), c("soot"), c("moss"), tuple(np.add(c("door_green", 0.6), c("planks_grey", 0.25)))

    def grey(self, light):
        """How bright, by chance around 1."""
        return self.k.rng.uniform(1 - light, 1 + light)

    # ---- Walls

    def wall(self, long, high, openings, soot, fine):
        """From x 0 to `long` on y 0, looking to -y. `high` is its top at each x. Of openings: from, to, sill, spring of the arch
        and its rise. `soot` is what blackens: x, z and how far it reaches."""
        cuts = {0.0, long}
        for a, b, *_ in openings:
            cuts |= set(np.linspace(a, b, (8 if fine else 4) + 1))
        ordered = sorted(cuts)
        xs = [ordered[0]]
        for x in ordered[1:]:
            xs += list(np.linspace(xs[-1], x, max(1, int(np.ceil((x - xs[-1]) / 1.5))) + 1))[1:]
        out = []

        def colours(points, base):
            shade = np.ones(len(points))
            for x, z, far in soot:
                away = np.hypot((points[:, 0] - x) / 0.8, np.minimum(points[:, 2] - z, 0) * 3 + np.maximum(points[:, 2] - z, 0) * 0.6) / far
                shade *= 1 - 0.68 * np.clip(1 - away, 0, 1)
            # Rain has washed the upper part, and the ground splashes the lowest one.
            shade *= 0.80 + 0.20 * np.clip(points[:, 2] / 0.9, 0, 1)
            return np.array(base) * shade[:, None]

        def piece(x0, x1, low0, low1, top0, top1):
            if max(top0 - low0, top1 - low1) < 0.02:
                return
            for lo, hi, sheet, base in ((FOOT, STONE, self.rubble, self.c_stone), (STONE, 99, self.brick, self.c_brick)):
                a0, a1, b0, b1 = max(low0, lo), max(low1, lo), min(top0, hi), min(top1, hi)
                if b0 - a0 < 0.01 and b1 - a1 < 0.01:
                    continue
                levels = max(1, int(np.ceil(max(b0 - a0, b1 - a1) / 1.5)))
                for i in range(levels):
                    p, q = i / levels, (i + 1) / levels
                    corners = np.array([(x0, 0, a0 + (b0 - a0) * p), (x1, 0, a1 + (b1 - a1) * p), (x1, 0, a1 + (b1 - a1) * q), (x0, 0, a0 + (b0 - a0) * q)])
                    out.append(self.face(corners, sheet, colours(corners, base), normal=(0, -1, 0)))

        for x0, x1 in zip(xs, xs[1:]):
            middle = (x0 + x1) / 2
            hole = next((one for one in openings if one[0] < middle < one[1]), None)
            if hole is None:
                piece(x0, x1, FOOT, FOOT, high(x0), high(x1))
                continue
            a, b, sill, spring, rise = hole
            arch = lambda x: spring + rise * np.sqrt(max(0.0, 1 - ((x - (a + b) / 2) / ((b - a) / 2)) ** 2))
            if sill > FOOT:
                piece(x0, x1, FOOT, FOOT, sill, sill)
            piece(x0, x1, arch(x0), arch(x1), high(x0), high(x1))
        return out

    def ring_of_stones(self, a, b, spring, rise, fine, deep=0.28):
        """The arch over an opening, of wedges that stand out by 4 cm, and what is below them in the wall."""
        out, count = [], 9 if fine else 5
        middle, half = (a + b) / 2, (b - a) / 2
        at = lambda q, more: (middle - (half + more) * np.cos(q), spring + (rise + more) * np.sin(q))
        angles = np.linspace(0, np.pi, count + 1)
        for q0, q1 in zip(angles, angles[1:]):
            (x0, z0), (x1, z1), (x2, z2), (x3, z3) = at(q0, 0), at(q1, 0), at(q1, deep), at(q0, deep)
            colour = np.array(self.c_trim) * self.grey(0.14)
            out.append(self.face([(x0, -0.04, z0), (x1, -0.04, z1), (x2, -0.04, z2), (x3, -0.04, z3)], self.trim, colour, sees=0.85))
            out.append(self.face([(x0, -0.04, z0), (x0, 0.35, z0), (x1, 0.35, z1), (x1, -0.04, z1)], self.trim, colour, sees=0.5))
        return out

    def window(self, a, b, sill, spring, rise, fine):
        """An iron one with small panes under an arch, set back into the wall. Some panes are gone or black."""
        out = self.ring_of_stones(a, b, spring, rise, fine)
        out += self.box((a - 0.12, b + 0.12), (-0.10, 0.25), (sill - 0.16, sill), self.trim, self.c_trim)
        for x, way in ((a, 1), (b, -1)):
            c = [(x, 0, sill), (x, 0.3, sill), (x, 0.3, spring), (x, 0, spring)]
            out.append(self.face(c if way > 0 else c[::-1], self.brick, self.c_brick, sees=0.45))
        q = np.linspace(0, np.pi, 9)
        middle, half = (a + b) / 2, (b - a) / 2
        rim = [(middle + (half + 0.06) * np.cos(t), 0.2, spring + (rise + 0.06) * np.sin(t)) for t in q]
        glass = self.k.colour("glass", 1.2)
        out.append(self.face([(a, 0.2, sill), (b, 0.2, sill), *rim], self.glass, glass, sees=0.8))
        top = lambda x: spring + rise * np.sqrt(max(0, 1 - ((x - middle) / half) ** 2))
        columns, rows = (4, 5) if fine else (2, 3)
        thick = 0.045 if fine else 0.07
        for x in np.linspace(a, b, columns + 1)[1:-1]:
            out += self.beam((x, 0.17, sill), (x, 0.17, top(x)), thick, self.iron, self.c_iron)
        for z in np.linspace(sill, spring, rows):
            out += self.beam((a, 0.17, z), (b, 0.17, z), thick, self.iron, self.c_iron)
        if fine:
            for _ in range(4):
                i, j = self.k.rng.integers(0, columns), self.k.rng.integers(0, rows - 1)
                x, z, w, h = a + (b - a) * i / columns, sill + (spring - sill) * j / (rows - 1), (b - a) / columns, (spring - sill) / (rows - 1)
                out.append(self.face([(x, 0.185, z), (x + w, 0.185, z), (x + w, 0.185, z + h), (x, 0.185, z + h)], self.black, self.k.colour("soot", 1.6), sees=0.7))
        return out

    def quoins(self, x, y, top, fine):
        """Dressed stones up a corner of the house, long and short in turns."""
        out, z, turn = [], FOOT, 0
        while z < top - 0.05:
            high = min(0.36 if fine else 0.72, top - z)
            long, short = (0.55, 0.30) if turn % 2 else (0.30, 0.55)
            sx, sy = np.sign(x), -1 if y < 1 else 1
            xs, ys = sorted((x + sx * 0.035, x - sx * long)), sorted((y + sy * 0.035, y - sy * short))
            out += self.box(xs, ys, (z, z + high - 0.015), self.trim, np.array(self.c_trim) * self.grey(0.13), top=False)
            z, turn = z + high, turn + 1
        return out

    # ---- What is round

    def ring(self, middle, r0, r1, wide, count, sheet, colour, start=0.0):
        """A flat ring about the axis x: both sides, outside and inside. A wheel's rim."""
        out, (cx, cy, cz) = [], middle
        q = np.linspace(0, 2 * np.pi, count + 1) + start
        at = lambda r, t, x: (cx + x, cy + r * np.cos(t), cz + r * np.sin(t))
        w = wide / 2
        for a, b in zip(q, q[1:]):
            paint = np.array(colour) * self.grey(0.10)
            out.append(self.face([at(r0, a, w), at(r1, a, w), at(r1, b, w), at(r0, b, w)], sheet, paint, sees=0.8))
            out.append(self.face([at(r0, b, -w), at(r1, b, -w), at(r1, a, -w), at(r0, a, -w)], sheet, paint, sees=0.7))
            out.append(self.face([at(r1, a, -w), at(r1, b, -w), at(r1, b, w), at(r1, a, w)], sheet, paint, sees=0.8))
            out.append(self.face([at(r0, a, w), at(r0, b, w), at(r0, b, -w), at(r0, a, -w)], sheet, paint, sees=0.5))
        return out

    def cart_wheel(self, fine, radius=0.62):
        """Standing on z 0 in the plane x 0, with an iron tyre."""
        wood = np.array(self.c_wood) * self.grey(0.15)
        count = 20 if fine else 10
        out = self.ring((0, 0, radius), radius * 0.82, radius * 0.97, 0.07, count, self.boards, wood)
        if fine:
            out += self.ring((0, 0, radius), radius * 0.97, radius, 0.075, count, self.rust, self.c_rust)
        for t in np.arange(12 if fine else 6) / (12 if fine else 6) * 2 * np.pi:
            out += self.beam((0, 0, radius), (0, radius * 0.84 * np.cos(t), radius + radius * 0.84 * np.sin(t)), 0.045, self.boards, wood)
        return out + self.log((-0.11, 0, radius), (0.11, 0, radius), 0.09, 8 if fine else 5, self.beams, None, self.c_beam)

    # ---- The house

    def roof(self, fine):
        """Slate that sags a little, with moss at the eaves and soot by the chimney."""
        out, over, side = [], 0.45, 0.35
        middle, columns, rows = DEEP / 2, 12 if fine else 6, 5 if fine else 3
        fall = (RIDGE - EAVES) / middle
        xs = np.linspace(-HALF - side, HALF + side, columns + 1)

        def at(x, share, way, lower=0.0):
            """`share` is 0 at the eaves and 1 at the ridge."""
            out_ = (middle + over) * (1 - share)
            sag = 0.13 * np.sin(np.pi * (x + HALF + side) / (2 * HALF + 2 * side)) * (0.4 + 0.6 * share) + 0.05 * np.sin(np.pi * share)
            return np.array([x, middle + way * out_, RIDGE + 0.12 - fall * out_ - sag - lower])

        noise = self.k.rng.uniform(0.86, 1.12, (2, columns + 1, rows + 1))
        green = self.k.rng.uniform(0, 1, (2, columns + 1, rows + 1))
        for number, way in enumerate((-1, 1)):
            for i in range(columns):
                for j in range(rows):
                    four = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)]
                    four = four if way < 0 else four[::-1]
                    corners = np.array([at(xs[a], b / rows, way) for a, b in four])
                    paint = []
                    for (a, b), corner in zip(four, corners):
                        moss = np.clip(0.42 * green[number, a, b] * (1.25 - b / rows), 0, 0.5)
                        dark = 1 - 0.55 * np.clip(1 - np.hypot(corner[0] + 2.6, (corner[1] - 5.6) * 0.8) / 2.6, 0, 1)
                        paint.append((np.array(self.c_slate) * (1 - moss) + np.array(self.c_moss) * 0.9 * moss) * noise[number, a, b] * dark)
                    out.append(self.face(corners, self.slate, np.array(paint), sees=0.96))
                # Below, and the edge with its gutter.
                a, b = (xs[i], xs[i + 1]) if way < 0 else (xs[i + 1], xs[i])
                if j == rows - 1:
                    low, high = 0.0, 1.0
                    out.append(self.face([at(a, high, way, 0.14), at(b, high, way, 0.14), at(b, low, way, 0.14), at(a, low, way, 0.14)], self.black, self.k.colour("timber_tarred"), sees=0.35))
                    out.append(self.face([at(a, low, way, 0.14), at(b, low, way, 0.14), at(b, low, way), at(a, low, way)], self.boards, self.c_beam, sees=0.8))
            eaves = at(0, 0, way)
            out += self.log((-HALF - side, eaves[1] + way * 0.07, eaves[2] - 0.12), (HALF + side, eaves[1] + way * 0.07, eaves[2] - 0.17), 0.075, 7 if fine else 4, self.zinc, None, self.k.colour("zinc", 0.7))
            # Verge boards and the ends of the purlins.
            for x in (-HALF - side, HALF + side):
                parts = 4 if fine else 2
                for j in range(parts):
                    out += self.beam(at(x, j / parts, way, 0.12), at(x, (j + 1) / parts, way, 0.12), 0.17, self.beams, self.c_beam)
        for i in range(columns):
            out += self.beam(at(xs[i], 1, 1, -0.04), at(xs[i + 1], 1, 1, -0.04), 0.24, self.zinc, self.k.colour("slate", 1.1))
        return out

    def chimney(self, x, y, foot, top, wide, fine):
        """Tapered, of dark brick, with bands, iron straps and a black mouth."""
        out, half = [], wide / 2
        levels = np.linspace(foot, top, (5 if fine else 3) + 1)
        size = lambda z: half * (1 - 0.18 * (z - foot) / (top - foot))
        black = lambda z: np.array(self.k.colour("brick_dark", 1.7)) * (1 - 0.72 * np.clip((z - foot) / (top - foot), 0, 1) ** 2.2)
        for z0, z1 in zip(levels, levels[1:]):
            a, b = size(z0), size(z1)
            for (i, j), (m, n) in (((-1, -1), (1, -1)), ((1, -1), (1, 1)), ((1, 1), (-1, 1)), ((-1, 1), (-1, -1))):
                corners = [(x + i * a, y + j * a, z0), (x + m * a, y + n * a, z0), (x + m * b, y + n * b, z1), (x + i * b, y + j * b, z1)]
                out.append(self.face(corners, self.stack, np.array([black(z0), black(z0), black(z1), black(z1)]), sees=0.92))
        h = size(top)
        for z, more, high in ((top - 0.62, 0.07, 0.14), (top - 0.10, 0.12, 0.22)):
            out += self.box((x - h - more, x + h + more), (y - h - more, y + h + more), (z, z + high), self.trim, np.array(self.c_trim) * (0.55 if z < top - 0.2 else 0.32), sees=0.9)
        out.append(self.face([(x - h * 0.6, y - h * 0.6, top + 0.125), (x + h * 0.6, y - h * 0.6, top + 0.125), (x + h * 0.6, y + h * 0.6, top + 0.125), (x - h * 0.6, y + h * 0.6, top + 0.125)], self.black, self.c_soot, sees=0.3))
        for z in (foot + (top - foot) * 0.45, foot + (top - foot) * 0.68) if fine else ():
            s = size(z) + 0.012
            out += self.box((x - s, x + s), (y - s, y + s), (z, z + 0.07), self.rust, self.c_rust, top=False)
        return out

    def house(self, fine):
        out = []
        gable = lambda u: EAVES + (RIDGE - EAVES) * (1 - abs(u - DEEP / 2) / (DEEP / 2))
        door = (4.55, 7.15, FOOT, 2.35, 0.75)  # on the front, from its left end
        front = [(1.2, 2.7, 1.45, 2.75, 0.55), door, (8.9, 10.5, 1.45, 2.75, 0.55)]
        end = [(1.3, 2.5, 1.55, 2.7, 0.5), (3.85, 5.15, 4.9, 5.7, 0.55)]
        soot = [(1.95, 3.2, 2.0), (5.85, 3.0, 3.0), (9.7, 3.2, 2.0)]
        sides = [(0, (-HALF, 0, 0), 2 * HALF, lambda u: EAVES, front, soot), (np.pi / 2, (HALF, 0, 0), DEEP, gable, end, [(1.9, 3.0, 1.6), (4.5, 6.0, 1.8)]),
                 (np.pi, (HALF, DEEP, 0), 2 * HALF, lambda u: EAVES, [], []), (-np.pi / 2, (-HALF, DEEP, 0), DEEP, gable, [(3.85, 5.15, 4.9, 5.7, 0.55)], [(4.5, 6.0, 1.8)])]
        for turn, by, long, high, openings, black in sides:
            parts = self.wall(long, high, openings, black, fine)
            for one in openings:
                if one is door:
                    parts += self.ring_of_stones(*one[:2], *one[3:], fine, 0.36)
                else:
                    parts += self.window(*one, fine)
            out += [moved(part, by, turn) for part in parts]
        for x in (-HALF, HALF):
            for y in (0, DEEP):
                out += self.quoins(x, y, EAVES - 0.1, fine)
        # A step in the stone where the brick begins.
        out += self.box((-HALF - 0.05, -1.45), (-0.05, 0), (STONE - 0.07, STONE + 0.05), self.trim, self.c_trim)
        out += self.box((1.15, HALF + 0.05), (-0.05, 0), (STONE - 0.07, STONE + 0.05), self.trim, self.c_trim)
        out += self.box((HALF, HALF + 0.05), (0, DEEP), (STONE - 0.07, STONE + 0.05), self.trim, self.c_trim)
        # Iron anchors that hold the beams, as an S or a bar.
        for x in (-3.0, 2.4) if fine else ():
            out += self.beam((x, -0.03, 3.62), (x, -0.03, 4.12), 0.06, self.iron, self.c_iron) + self.beam((x - 0.13, -0.03, 3.87), (x + 0.13, -0.03, 3.87), 0.06, self.iron, self.c_iron)
        return out + self.inside(fine) + self.doors(fine) + self.roof(fine) + self.chimney(-2.6, 5.6, 6.2, 12.2, 1.35, fine) + self.chimney(3.4, 6.6, 5.4, 10.1, 0.8, fine)

    def inside(self, fine):
        """What one sees through the open gate: soot, a hearth with its hood, and the hammer's block."""
        x0, x1, back, top = -2.6, 2.4, 4.0, 3.6
        out = [self.face([(x0, back, 0), (x1, back, 0), (x1, back, top), (x0, back, top)], self.brick, self.k.colour("soot", 1.8), sees=0.25),
               self.face([(x0, 0.35, 0), (x0, back, 0), (x0, back, top), (x0, 0.35, top)], self.brick, self.k.colour("soot", 1.8), sees=0.25),
               self.face([(x1, back, 0), (x1, 0.35, 0), (x1, 0.35, top), (x1, back, top)], self.brick, self.k.colour("soot", 1.8), sees=0.25),
               self.face([(x0, 0.0, 0.04), (x1, 0.0, 0.04), (x1, back, 0.04), (x0, back, 0.04)], self.granite, self.k.colour("cobble_dark", 0.6), sees=0.35)]
        for x, way in ((-1.45, 1), (1.15, -1)):
            c = [(x, 0, FOOT), (x, 0.35, FOOT), (x, 0.35, 2.35), (x, 0, 2.35)]
            out.append(self.face(c if way > 0 else c[::-1], self.trim, self.c_trim, sees=0.5))
        out += self.box((-1.5, 0.1), (2.7, back), (0, 0.85), self.brick, self.k.colour("brick_sooty", 0.6), sees=0.35)
        out.append(self.face([(-1.6, 2.6, 1.8), (0.2, 2.6, 1.8), (-0.3, 3.4, 3.2), (-1.1, 3.4, 3.2)], self.iron, self.k.colour("soot", 2.2), sees=0.35))
        if fine:
            out += self.log((0.9, 2.0, 0), (0.9, 2.0, 0.55), 0.32, 9, self.bark_, None, self.k.colour("bark", 0.5), sees=0.3)
        return out

    @property
    def bark_(self):
        return self.k.surface("bark")

    def doors(self, fine):
        """Two leaves of green planks. One stands open against the wall, and the other one half."""
        out = []
        for hinge, turn in ((1.15, -0.12), (-1.45, np.pi + 0.95)):
            leaf = self.box((0, 1.28), (-0.035, 0.035), (0.10, 2.95), self.painted, self.c_door)
            for z in (0.55, 1.5, 2.45) if fine else ():
                leaf += self.box((0.02, 1.15), (-0.055, 0.055), (z, z + 0.09), self.rust, self.c_rust)
            out += [moved(part, (hinge, -0.10, 0), turn) for part in leaf]
        return out

    # ---- The wheel and its water

    def wheel(self, fine):
        x, y, z = WHEEL
        out, wood = [], np.array(self.c_beam) * 0.85
        half, count = 0.55, 24 if fine else 14
        for side in (-half, half):
            out += self.ring((x + side, y, z), ROUND - 0.36, ROUND, 0.07, count, self.beams, wood)
            for t in np.arange(8) / 8 * 2 * np.pi + 0.2:
                out += self.beam((x + side, y, z), (x + side, y + (ROUND - 0.3) * np.cos(t), z + (ROUND - 0.3) * np.sin(t)), 0.11, self.beams, wood)
        # The boards that make its buckets, green where the water has been.
        number = 28 if fine else 16
        for i, t in enumerate(np.arange(number) / number * 2 * np.pi):
            a, b = ROUND - 0.34, ROUND + 0.02
            p, q = (y + a * np.cos(t), z + a * np.sin(t)), (y + b * np.cos(t + 0.13), z + b * np.sin(t + 0.13))
            sheet, colour = (self.weed, self.k.colour("weed", 1.1)) if i % 5 in (0, 3) else (self.boards, np.array(self.c_wood) * 0.62 * self.grey(0.15))
            corners = [(x - half, *p), (x + half, *p), (x + half, *q), (x - half, *q)]
            out += [self.face(corners, sheet, colour, sees=0.6), self.face(corners[::-1], sheet, colour, sees=0.6)]
        # The drum behind them.
        q = np.linspace(0, 2 * np.pi, 17)
        for a, b in zip(q, q[1:]):
            r = ROUND - 0.35
            c = [(x - half, y + r * np.cos(a), z + r * np.sin(a)), (x - half, y + r * np.cos(b), z + r * np.sin(b)), (x + half, y + r * np.cos(b), z + r * np.sin(b)), (x + half, y + r * np.cos(a), z + r * np.sin(a))]
            out += [self.face(c, self.boards, np.array(self.c_wood) * 0.5, sees=0.5), self.face(c[::-1], self.boards, np.array(self.c_wood) * 0.4, sees=0.35)]
        out += self.log((HALF - 0.1, y, z), (x + 1.25, y, z), 0.19, 9 if fine else 6, self.beams, None, self.c_beam)
        for side in (-0.36, 0.36) if fine else ():
            out += self.ring((x + side, y, z), 0.19, 0.215, 0.08, 10, self.rust, self.c_rust)
        # What carries its outer end.
        out += self.box((x + 0.95, x + 1.35), (y - 0.32, y + 0.32), (FOOT, z - 0.2), self.rubble, self.c_stone)
        out += self.box((x + 0.92, x + 1.38), (y - 0.3, y + 0.3), (z - 0.2, z - 0.02), self.beams, self.c_beam)
        return out

    def race(self, fine):
        """The trough from the bank to the wheel's top, the pit below it, and the channel to the front. The land has no hollows, so
        its water stands between low walls."""
        out = []
        x, y, z = WHEEL
        level, w = z + ROUND + 0.22, 0.42
        start, stop = y - 0.15, SOURCE
        lift = lambda at: level + 0.012 * (at - start)
        steps = np.linspace(start, stop, 8 if fine else 4)
        wood = np.array(self.c_wood) * 0.85
        for a, b in zip(steps, steps[1:]):
            paint = wood * self.grey(0.12)
            for side in (-w, w):
                out += self.beam((x + side, a, lift(a) + 0.20), (x + side, b, lift(b) + 0.20), 0.07, self.boards, paint)
                for outward in (-1, 1):
                    c = [(x + side + outward * 0.03, a, lift(a) - 0.05), (x + side + outward * 0.03, b, lift(b) - 0.05), (x + side + outward * 0.03, b, lift(b) + 0.34), (x + side + outward * 0.03, a, lift(a) + 0.34)]
                    out.append(self.face(c if outward > 0 else c[::-1], self.boards, paint, sees=0.8 if outward * side > 0 else 0.55))
                out.append(self.face([(x + side - 0.03, a, lift(a) + 0.34), (x + side + 0.03, a, lift(a) + 0.34), (x + side + 0.03, b, lift(b) + 0.34), (x + side - 0.03, b, lift(b) + 0.34)], self.boards, paint, sees=0.95))
            out.append(self.face([(x - w, b, lift(b) - 0.05), (x + w, b, lift(b) - 0.05), (x + w, a, lift(a) - 0.05), (x - w, a, lift(a) - 0.05)], self.boards, paint * 0.8, sees=0.4))
            out.append(self.face([(x - w, a, lift(a) + 0.17), (x + w, a, lift(a) + 0.17), (x + w, b, lift(b) + 0.17), (x - w, b, lift(b) + 0.17)], self.glass, self.k.colour("glass", 1.3), sees=0.95))
        # A board shuts it: the wheel stands.
        out += self.box((x - w - 0.05, x + w + 0.05), (start - 0.06, start), (level - 0.08, level + 0.62), self.boards, wood * 0.8)
        # Trestles.
        for at in np.linspace(y + 2.6, stop - 1.6, 4):
            top = lift(at) - 0.08
            for side in (-1, 1):
                out += self.beam((x + side * 1.0, at, FOOT), (x + side * 0.5, at, top), 0.17, self.beams, np.array(self.c_beam) * self.grey(0.1))
            out += self.beam((x - 0.75, at, top - 0.05), (x + 0.75, at, top - 0.05), 0.17, self.beams, self.c_beam)
            if fine:
                out += self.beam((x - 0.92, at - 0.06, 0.55), (x + 0.62, at - 0.06, top - 0.5), 0.10, self.beams, self.c_beam) + self.beam((x + 0.92, at + 0.06, 0.55), (x - 0.62, at + 0.06, top - 0.5), 0.10, self.beams, self.c_beam)
        # Wet streaks hang where it drips.
        for at in (y + 1.9, y + 6.3, y + 10.2) if fine else ():
            out += self.box((x + w + 0.025, x + w + 0.045), (at, at + 0.35), (level - 0.35, level + 0.25), self.weed, self.k.colour("weed"))
        # The pit and the channel: walls of granite, with the water between.
        inner, thick, front, back = 0.78, 0.32, -4.6, y + ROUND + 0.6
        top, water = 0.55, 0.30
        for side in (-1, 1):
            a, b = sorted((x + side * inner, x + side * (inner + thick)))
            for y0, y1 in zip((ys := np.linspace(front, back, 6 if fine else 3)), ys[1:]):
                out += self.box((a, b), (y0, y1 - 0.01), (FOOT, top + self.k.rng.uniform(-0.03, 0.03)), self.granite, np.array(self.k.colour("granite", 0.7)) * self.grey(0.12))
        out += self.box((x - inner - thick, x + inner + thick), (back, back + 0.35), (FOOT, top + 0.1), self.granite, self.k.colour("granite", 0.65))
        out.append(self.face([(x - inner, front, water), (x + inner, front, water), (x + inner, back, water), (x - inner, back, water)], self.glass, self.k.colour("glass", 1.1), sees=0.9))
        # It goes below a slab, and on under the ground.
        out += self.box((x - 1.5, x + 1.5), (front - 1.5, front + 0.15), (0.42, 0.68), self.granite, self.k.colour("granite", 0.85))
        out += self.box((x - 1.35, x + 1.35), (front - 1.35, front - 1.0), (FOOT, 0.42), self.rubble, self.c_stone)
        for side in (-1, 1):
            a, b = sorted((x + side * inner, x + side * 1.35))
            out += self.box((a, b), (front - 1.35, front), (FOOT, 0.42), self.rubble, self.c_stone)
        # The bank that the water comes from, with a face of stone and a sluice.
        out += self.bank(x + 2.5, stop + 6.0, level + 0.3, fine)
        out += self.box((x - 1.5, x + 1.5), (stop - 0.2, stop + 1.6), (FOOT, level + 0.75), self.rubble, self.c_stone)
        out += self.box((x - 1.62, x + 1.62), (stop - 0.32, stop + 1.72), (level + 0.75, level + 0.90), self.trim, self.c_trim)
        out.append(self.face([(x - w, stop - 0.205, level + 0.1), (x + w, stop - 0.205, level + 0.1), (x + w, stop - 0.205, level + 0.62), (x - w, stop - 0.205, level + 0.62)], self.black, self.c_soot, sees=0.3))
        for side in (-0.6, 0.6):
            out += self.beam((x + side, stop + 0.1, level + 0.85), (x + side, stop + 0.1, level + 2.1), 0.13, self.beams, self.c_beam)
        out += self.beam((x - 0.8, stop + 0.1, level + 2.05), (x + 0.8, stop + 0.1, level + 2.05), 0.15, self.beams, self.c_beam)
        out += self.beam((x, stop + 0.1, level + 0.85), (x, stop + 0.1, level + 2.45), 0.06, self.rust, self.c_rust)
        return out

    def bank(self, x, y, high, fine):
        """A long dam of turf with a level top and feet that run out into the land."""
        wide, deep, rows, sides = 34.0, 15.0, 10 if fine else 7, 36 if fine else 24
        r, q = np.linspace(0, 1, rows + 1), np.arange(sides) / sides * 2 * np.pi
        edge = 1 + 0.05 * np.sin(3 * q + 0.6) + 0.035 * np.sin(5 * q + 2) + 0.02 * np.sin(11 * q)
        def at(i, j):
            along, across = np.cos(q[j % sides]) * edge[j % sides] * r[i], np.sin(q[j % sides]) * edge[j % sides] * r[i]
            # Lower towards both ends, and higher where the sluice stands.
            fall = 1 - np.clip((r[i] - 0.22) / 0.78, 0, 1)
            top = high * (1 - 0.35 * np.clip(abs(along + 0.07) * 1.3, 0, 1) ** 2) * fall * fall * (3 - 2 * fall)
            return np.array([x + along * wide / 2, y + across * deep / 2, top + 0.10 * np.sin(4 * q[j % sides] + 9 * r[i]) * fall * r[i] - 0.25 * (i == rows)])
        points = np.array([[at(i, j) for j in range(sides)] for i in range(rows + 1)])
        ahead, round_ = np.gradient(points, axis=0), (np.roll(points, -1, 1) - np.roll(points, 1, 1)) / 2
        normals = np.cross(ahead, round_)
        normals[0] = (0, 0, 1)
        normals = normals / np.maximum(np.linalg.norm(normals, axis=-1, keepdims=True), 1e-9)
        dry = 0.5 + 0.5 * np.sin(points[..., 0] * 0.9 + 1.7 * np.sin(points[..., 1] * 0.7))
        colour = np.array((0.36, 0.45, 0.33)) * (1 - 0.35 * dry[..., None]) + np.array((0.47, 0.50, 0.42)) * 0.35 * dry[..., None]
        flat = points.reshape(-1, 3)
        t = [w for i in range(rows) for j in range(sides) for a, b in [(i * sides + j, i * sides + (j + 1) % sides)] for w in ([a, a + sides, b + sides], [a, b + sides, b])]
        return [shape(flat, (flat[:, :2] - flat[:, :2].min(0)) / 3.5, normals.reshape(-1, 3), 0.9, colour.reshape(-1, 3), self.turf, 1, t)]

    # ---- The lean-to and the yard

    def lean_to(self, fine):
        """A roof on posts, with the anvil, the old hammer and the tools below it."""
        x0, x1, y0, y1 = -10.8, -HALF, 0.8, 7.6
        low, high = 2.45, 3.55
        out = []
        at = lambda x: low + (high - low) * (x - x0) / (x1 - x0)
        # Its roof, of rusty sheet iron in strips.
        iron = self.k.surface("steel_corrugated")
        ys = np.linspace(y0 - 0.35, y1 + 0.35, 8 if fine else 4)
        for a, b in zip(ys, ys[1:]):
            shift = self.k.rng.uniform(-0.05, 0.05)
            sheet, paint = (iron, np.array(self.k.colour("rust_dark", 1.15))) if self.k.rng.uniform() < 0.45 else (iron, np.array(self.k.colour("steel_corrugated", 0.55)))
            paint = paint * self.grey(0.12)
            left = x0 - 0.45 + shift
            out.append(self.face([(left, b, at(left) + 0.06), (left, a, at(left) + 0.06), (x1, a, high + 0.06), (x1, b, high + 0.06)], sheet, paint, sees=0.95))
            out.append(self.face([(left, a, at(left)), (left, b, at(left)), (x1, b, high), (x1, a, high)], self.boards, np.array(self.c_wood) * 0.55, sees=0.3))
            out.append(self.face([(left, b, at(left)), (left, a, at(left)), (left, a, at(left) + 0.06), (left, b, at(left) + 0.06)], sheet, paint, sees=0.9))
        for y in (y0, (y0 + y1) / 2, y1):
            out += self.box((x0 - 0.09, x0 + 0.09), (y - 0.09, y + 0.09), (0.18, low - 0.14), self.beams, self.c_beam)
            out += self.box((x0 - 0.2, x0 + 0.2), (y - 0.2, y + 0.2), (FOOT, 0.18), self.granite, self.k.colour("granite", 0.8))
            out += self.beam((x0, y, at(x0) - 0.09), (x1, y, high - 0.09), 0.15, self.beams, self.c_beam)
            if fine:
                out += self.beam((x0, y, low - 0.75), (x0 + 0.65, y, at(x0 + 0.65) - 0.12), 0.09, self.beams, self.c_beam)
        out += self.beam((x0, y0 - 0.3, low - 0.10), (x0, y1 + 0.3, low - 0.10), 0.17, self.beams, self.c_beam)
        # Its back is of boards, on which the tools hang.
        c = [(x0, y1, FOOT), (x1, y1, FOOT), (x1, y1, high - 0.1), (x0, y1, low - 0.1)]
        out += [self.face(c, self.boards, np.array(self.c_wood) * 0.8, sees=0.55), self.face([(p[0], y1 + 0.05, p[2]) for p in c][::-1], self.boards, self.c_wood)]
        for i, x in enumerate(np.linspace(x0 + 0.5, x1 - 0.5, 11 if fine else 5)):
            long = self.k.rng.uniform(0.55, 1.05)
            out += self.beam((x, y1 - 0.05, 2.05 - long), (x, y1 - 0.05, 2.05), 0.035, self.rust, self.c_rust)
            if i % 3 != 1:
                out += self.box((x - 0.09, x + 0.09), (y1 - 0.11, y1 - 0.02), (2.05 - long, 2.05 - long + 0.10), self.iron, self.c_iron)
        out += self.box((x0 + 0.3, x1 - 0.3), (y1 - 0.09, y1 - 0.02), (2.03, 2.10), self.boards, self.c_wood)
        # A bench with a vice.
        out += self.box((x0 + 0.5, x0 + 3.0), (y1 - 0.85, y1 - 0.2), (0.78, 0.88), self.boards, np.array(self.c_wood) * 0.75)
        for x in (x0 + 0.6, x0 + 2.9):
            out += self.box((x - 0.05, x + 0.05), (y1 - 0.8, y1 - 0.25), (FOOT, 0.78), self.boards, np.array(self.c_wood) * 0.6)
        out += self.box((x0 + 1.1, x0 + 1.35), (y1 - 0.98, y1 - 0.65), (0.88, 1.12), self.iron, self.c_iron)
        return out + [moved(part, (-9.0, 4.2, 0), 0.0) for part in self.hammer(fine)]

    def anvil(self, fine):
        """With its horn along x, on a block of oak with an iron band."""
        out = self.log((0, 0, FOOT), (0, 0, 0.52), 0.33, 11 if fine else 6, self.bark_, None, self.k.colour("bark", 0.75))
        q = np.arange(11 if fine else 6)
        angles = q / len(q) * 2 * np.pi
        out.append(self.face([(0.33 * np.cos(t), 0.33 * np.sin(t), 0.521) for t in angles], self.beams, np.array(self.c_beam) * 0.8, sees=0.7))
        steel, worn = self.c_iron, self.k.colour("steel_graphite", 1.6)
        out += self.box((-0.22, 0.20), (-0.14, 0.14), (0.52, 0.60), self.iron, steel) + self.box((-0.12, 0.10), (-0.07, 0.07), (0.60, 0.72), self.iron, steel)
        out += self.box((-0.30, 0.22), (-0.075, 0.075), (0.72, 0.86), self.iron, worn)
        tip = (0.56, 0, 0.835)
        root = [(0.22, -0.07, 0.75), (0.22, 0.07, 0.75), (0.22, 0.07, 0.86), (0.22, -0.07, 0.86)]
        out += [self.face([root[i], tip, root[(i + 1) % 4]][::-1], self.iron, steel, sees=0.7) for i in range(4)]
        if fine:
            out += self.beam((-0.25, -0.02, 0.885), (0.10, 0.05, 0.885), 0.03, self.boards, self.c_wood) + self.box((0.06, 0.16), (-0.02, 0.12), (0.862, 0.925), self.iron, steel)
        return out

    def hammer(self, fine):
        """The hammer that the wheel once drove: a beam on a pivot, with its iron head on a block."""
        out = self.beam((0, -1.6, 0.98), (0, 1.9, 1.18), 0.27, self.beams, np.array(self.c_beam) * 0.9)
        for side in (-0.36, 0.36):
            out += self.box((side - 0.11, side + 0.11), (0.5, 0.8), (FOOT, 1.75), self.beams, self.c_beam)
        out += self.box((-0.55, 0.55), (0.45, 0.85), (1.75, 1.95), self.beams, self.c_beam)
        out += self.box((-0.17, 0.17), (-1.85, -1.4), (0.68, 1.35), self.iron, self.c_iron) + self.box((-0.24, 0.24), (-1.9, -1.35), (FOOT, 0.66), self.rust, self.c_rust)
        for y in (-0.9, 0.2, 1.4) if fine else ():
            out += self.box((-0.15, 0.15), (y, y + 0.08), (0.86 + 0.057 * (y + 1.6), 1.15 + 0.057 * (y + 1.6)), self.rust, self.c_rust)
        return out

    def bars(self, fine):
        """Iron on a rack, some of it bright and most rusty."""
        out = []
        for x in (-1.4, 0, 1.4):
            for y in (-0.42, 0.42):
                out += self.beam((x, y, FOOT), (x, y, 1.15), 0.09, self.beams, self.c_beam)
            for z in (0.25, 0.70):
                out += self.beam((x, -0.45, z), (x, 0.45, z), 0.08, self.beams, self.c_beam)
        for z in (0.31, 0.76):
            for y in np.linspace(-0.33, 0.33, 7 if fine else 3):
                a, b = self.k.rng.uniform(-2.4, -1.8), self.k.rng.uniform(1.8, 2.5)
                out += self.beam((a, y, z + self.k.rng.uniform(0, 0.05)), (b, y + self.k.rng.uniform(-0.03, 0.03), z + 0.02), 0.045 if fine else 0.12, self.rust, np.array(self.k.colour("rust_dark", 1.25)) * self.grey(0.3))
        return out

    def coal(self, fine):
        """A heap in a bay of sleepers, with the shovel in it."""
        out = [moved(part, (0, 0.1, 0)) for part in self.mound(4.4, 3.4, 1.35, self.lumps, np.array((1, 1, 1.05)) * 0.07, 10 if fine else 5, 30 if fine else 16, 1.35, 0.065, 1.1)]
        for level in range(4):
            z = level * 0.24
            paint = lambda: np.array(self.c_beam) * 0.7 * self.grey(0.15)
            out += self.box((-2.2, 2.2), (1.45, 1.65), (z - 0.1 if level else FOOT, z + 0.225), self.beams, paint())
            if level < 3:
                out += self.box((-2.3, -2.1), (-0.9, 1.45), (z - 0.1 if level else FOOT, z + 0.225), self.beams, paint()) + self.box((2.1, 2.3), (-0.9, 1.45), (z - 0.1 if level else FOOT, z + 0.225), self.beams, paint())
        if fine:
            out += self.beam((0.7, -0.75, 0.7), (1.05, -1.35, 1.75), 0.04, self.boards, self.c_wood) + self.box((0.55, 0.80), (-0.78, -0.73), (0.38, 0.72), self.iron, self.c_iron)
        return out

    def barrel(self, fine):
        """For quenching, full of water."""
        out, count = [], 12 if fine else 7
        rings = [(FOOT, 0.27), (0.0, 0.27), (0.42, 0.325), (0.85, 0.275)]
        q = np.linspace(0, 2 * np.pi, count + 1)
        for (z0, r0), (z1, r1) in zip(rings, rings[1:]):
            for a, b in zip(q, q[1:]):
                out.append(self.face([(r0 * np.cos(a), r0 * np.sin(a), z0), (r0 * np.cos(b), r0 * np.sin(b), z0), (r1 * np.cos(b), r1 * np.sin(b), z1), (r1 * np.cos(a), r1 * np.sin(a), z1)], self.boards, np.array(self.c_wood) * 0.8))
        out.append(self.face([(0.27 * np.cos(a), 0.27 * np.sin(a), 0.78) for a in q[:-1]], self.glass, self.k.colour("glass"), sees=0.9))
        for z, r in ((0.16, 0.297), (0.68, 0.305)) if fine else ():
            out += [self.face([(r * np.cos(a), r * np.sin(a), z), (r * np.cos(b), r * np.sin(b), z), (r * np.cos(b), r * np.sin(b), z + 0.05), (r * np.cos(a), r * np.sin(a), z + 0.05)], self.rust, self.c_rust) for a, b in zip(q, q[1:])]
        return out

    def cart(self, fine):
        """A hand cart with its shafts on the ground."""
        out = []
        for side in (-0.72, 0.72):
            out += [moved(part, (side, 0, 0)) for part in self.cart_wheel(fine, 0.55)]
        out += self.beam((-0.75, 0, 0.55), (0.75, 0, 0.55), 0.08, self.beams, self.c_beam)
        tilt = lambda y, z: (y, z + 0.16 * y)
        paint = np.array(self.c_wood) * 0.9
        for x0, x1, y0, y1, z0, z1 in ((-0.55, 0.55, -0.9, 0.9, 0.62, 0.67), (-0.58, -0.53, -0.9, 0.9, 0.62, 0.98), (0.53, 0.58, -0.9, 0.9, 0.62, 0.98), (-0.55, 0.55, 0.86, 0.9, 0.62, 0.98)):
            for c, t in self.box((x0, x1), (y0, y1), (z0, z1), self.boards, paint):
                c = c.copy()
                c[:, 2] += 0.16 * c[:, 1]
                out.append((c, t))
        for x in (-0.45, 0.45):
            out += self.beam((x, 0.8, tilt(0.8, 0.60)[1]), (x * 0.9, -2.3, 0.08), 0.06, self.beams, self.c_beam)
        return out

    def all(self, detail):
        """2 from near, 1 from the middle, 0 from afar."""
        self.k.dice(910)
        fine = detail == 2
        out = self.house(fine) + self.wheel(fine) + self.race(fine) + self.lean_to(fine)
        put = lambda parts, x, y, turn=0.0, z=0.05: [moved(part, (x, y, z), np.radians(turn)) for part in parts]
        out += put(self.coal(fine), 3.6, -4.4, 8) + put(self.bars(fine), -4.4, -1.1, 2) + put(self.barrel(fine), -5.5, 0.1) + put(self.barrel(fine), 1.9, -0.55)
        out += put(self.cart(fine), -7.6, -2.9, 38) + put(self.anvil(fine), -0.75, -2.0, 14)
        for x, turn, lean, radius in ((2.6, 90, 0.2, 0.66), (3.25, 84, 0.26, 0.58), (4.9, 95, 0.17, 0.5)):
            leaning = []
            for c, t in self.cart_wheel(fine, radius):
                # Its top against the wall.
                c = c.copy()
                for at in (0, 5):
                    a, b = c[:, at].copy(), c[:, at + 2].copy()
                    c[:, at], c[:, at + 2] = np.cos(lean) * a + np.sin(lean) * b, np.cos(lean) * b - np.sin(lean) * a
                leaning.append((c, t))
            out += put(leaning, x, -0.42, turn)
        # Scrap, and a grindstone.
        for _ in range(16 if fine else 6):
            a = np.array([self.k.rng.uniform(-10.4, -9.0), self.k.rng.uniform(-1.6, -0.3), self.k.rng.uniform(0.03, 0.22)])
            out += self.beam(a, a + self.k.rng.uniform(-0.7, 0.7, 3) * (1, 1, 0.12), self.k.rng.uniform(0.05, 0.12), self.rust, np.array(self.c_rust) * self.grey(0.3))
        stone = self.ring((0, 0, 0.75), 0.03, 0.36, 0.13, 16 if fine else 9, self.trim, self.c_trim)
        stone += [part for y in (-0.42, 0.42) for part in self.beam((0, y, FOOT), (0, y, 0.78), 0.09, self.beams, self.c_beam)] + self.beam((0, -0.5, 0.75), (0, 0.5, 0.75), 0.06, self.beams, self.c_beam)
        return together(out + put(stone, -2.35, -2.3, 65))


def make(k):
    s = Smithy(k)
    return {"smithy": [s.all(2), s.all(1), s.all(0)]}
