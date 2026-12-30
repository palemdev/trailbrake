"""What stands at the Falkenbruchring's own places: sawmill, pond, house, hide, kilns, quarry, stacks of logs, and its paddock."""
import numpy as np

from lib.files import EARTH, GRAVEL, TAR, WATER
from lib.shapes import shape, together, unit
from lib.solids import FOOT, Solids, same, whole


class Sites(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(11)
        ground = lambda name, grey=0.0, pale=1.0: k.painted_scan(name, "Diffuse.jpg", grey=grey, pale=pale)
        self.planks, self.dark_planks, self.rust = ground("old_planks_02"), ground("weathered_planks", pale=0.8), ground("rusty_corrugated_iron", pale=0.45)
        self.profile, self.plain = ground("box_profile_metal_sheet", 0.62), ground("beige_wall_001", 0.70)
        self.tiles, self.stone, self.quarry = ground("clay_roof_tiles_02", pale=0.55), ground("stone_wall_04"), ground("quarry_wall")
        self.concrete, self.chips, self.bark = ground("concrete_wall_008"), ground("wood_chips", pale=0.6), ground("pine_bark", pale=0.75)
        self.end = k.painted_scan("TreeEnd003", "TreeEnd003_1K-JPG_Color.jpg", mask=("TreeEnd003", "TreeEnd003_1K-JPG_Opacity.jpg"))

    # ---- What stands there. `fine` is false for how it looks from afar.

    def sawmill(self, fine):
        x, y, eaves, ridge = (-13, 13), (-5.5, 5.5), 4.6, 7.6
        out = [self.face([(x[1], y[1], FOOT), (x[0], y[1], FOOT), (x[0], y[1], eaves), (x[1], y[1], eaves)], self.dark_planks, (1.6, 1.5, 1.35))]
        out.append(self.face([(x[0] + 0.1, y[1] - 0.1, FOOT), (x[1] - 0.1, y[1] - 0.1, FOOT), (x[1] - 0.1, y[1] - 0.1, eaves), (x[0] + 0.1, y[1] - 0.1, eaves)], self.dark_planks, (0.9, 0.85, 0.8), sees=0.25))
        for at, order in ((x[0], (1, 0)), (x[1], (0, 1))):
            out.append(self.face([(at, y[order[0]], FOOT), (at, y[order[1]], FOOT), (at, y[order[1]], eaves), (at, y[order[0]], eaves)], self.dark_planks, (1.6, 1.5, 1.35)))
        # A third of the front is closed, and the rest is open between posts.
        out.append(self.face([(x[0], y[0], FOOT), (-4, y[0], FOOT), (-4, y[0], eaves), (x[0], y[0], eaves)], self.dark_planks, (1.6, 1.5, 1.35)))
        out += self.box((-10.4, -7.6), (y[0] - 0.08, y[0]), (0, 3.1), self.planks, (0.75, 1.0, 0.75))
        out.append(self.face([(-4, y[0], eaves - 0.9), (x[1], y[0], eaves - 0.9), (x[1], y[0], eaves), (-4, y[0], eaves)], self.dark_planks, (1.6, 1.5, 1.35)))
        out.append(self.face([(-4, y[0], 0.05), (x[1], y[0], 0.05), (x[1], y[1], 0.05), (-4, y[1], 0.05)], self.chips, (1.3, 1.2, 1.0), 3.0, 0.4))
        out += self.gable(x, y, eaves, ridge, 0.8, self.rust, (1.5, 1.45, 1.4), 3.0, fronts=(self.dark_planks, (1.6, 1.5, 1.35)))
        for at in (-4, 0.2, 4.4, 8.7, 12.9):
            out += self.box((at - 0.13, at + 0.13), (y[0] - 0.02, y[0] + 0.24), (FOOT, eaves), self.planks, (1.2, 1.1, 0.95), 1.0)
            if fine:
                out += self.beam((at, y[0] + 0.1, eaves - 1.6), (at + 0.9, y[0] + 0.1, eaves - 0.5), 0.14, self.planks)
        if fine:
            # The saw, on its rails, with a log before it.
            out += self.box((-1, 11), (-1.3, -1.15), (0.3, 0.5), self.rust) + self.box((-1, 11), (0.15, 0.3), (0.3, 0.5), self.rust)
            out += self.box((3.6, 5.2), (-1.8, 0.9), (0.5, 2.4), self.profile, (0.25, 0.75, 0.35), 1.0)
            out += self.log((5.6, -0.5, 0.85), (10.4, -0.5, 0.85), 0.33, 10, self.bark, self.end)
            for level in range(9):
                out += self.box((-2.8, -0.8 + 0.4 * (level % 2)), (2.6, 4.1), (0.15 + 0.13 * level, 0.25 + 0.13 * level), self.planks, (2.2, 1.9, 1.3), 1.0)
            out += self.window(-6.0, 1.7, y[0], (1.0, 0.9))
        return together(out)

    def house(self, fine):
        x, y, eaves, ridge = (-6, 6), (-4.2, 4.2), 3.6, 7.8
        wall, wood = (1.45, 1.38, 1.22), (1.25, 1.0, 0.78)
        out = self.box((x[0] - 0.08, x[1] + 0.08), (y[0] - 0.08, y[1] + 0.08), (FOOT, 0.7), self.stone, (0.9, 0.87, 0.8), 1.8)
        out += self.box(x, y, (0.7, eaves), self.plain, wall, 3.0, top=False)
        out += self.gable(x, y, eaves, ridge, 0.75, self.tiles, (0.85, 0.72, 0.65), 3.2, fronts=(self.dark_planks, wood))
        out += self.box((2.6, 3.4), (0.6, 1.3), (6.0, 8.7), self.stone, (0.8, 0.6, 0.5), 1.2)
        green = (0.35, 0.72, 0.42)
        for at in (-4.4, -1.9, 3.6):
            out += self.window(at, 1.45, y[0], (1.0, 1.25), green)
        out += self.box((0.55, 1.75), (y[0] - 0.05, y[0]), (0.25, 2.55), self.planks, (0.55, 0.85, 0.55), 1.0)
        out += self.box((0.25, 2.05), (y[0] - 1.1, y[0]), (FOOT, 0.25), self.stone, (0.9, 0.9, 0.85), 1.2)
        if fine:
            # A roof over the door, on two posts, and the antlers of a forester.
            for at in (0.3, 2.0):
                out += self.beam((at, y[0] - 1.0, 0.2), (at, y[0] - 1.0, 2.75), 0.12, self.planks)
            out += [self.face([(0.05, y[0] - 1.25, 2.7), (2.25, y[0] - 1.25, 2.7), (2.25, y[0], 3.25), (0.05, y[0], 3.25)], self.tiles, (0.85, 0.72, 0.65), 3.2, 0.9)]
            out += self.beam((-0.15, y[0] - 0.12, 3.05), (-0.45, y[0] - 0.2, 3.45), 0.04, self.plain) + self.beam((-0.25, y[0] - 0.12, 3.05), (0.05, y[0] - 0.2, 3.45), 0.04, self.plain)
            # The end that looks along the track.
            for at in (-1.8, 1.8):
                turned = self.window(at, 1.45, 0, (0.95, 1.2), green)
                for c, t in turned:
                    c = c.copy()
                    c[:, 0], c[:, 1] = x[0] + c[:, 1].copy(), -c[:, 0].copy()
                    c[:, 5], c[:, 6] = c[:, 6].copy(), -c[:, 5].copy()
                    out.append((c, t))
        return together(out)

    def logs(self, fine, length=5.0, rows=6, first=10, radius=0.21):
        """A stack along x with its ends to the track, between posts."""
        sides, out = 9 if fine else 6, []
        for row in range(rows):
            for i in range(first - row // 2):
                r = radius * self.k.rng.uniform(0.80, 1.08)
                x = (i - (first - row // 2 - 1) / 2 + 0.5 * (row % 2)) * 2 * radius
                z = radius + row * radius * 1.76
                shift = self.k.rng.uniform(-0.18, 0.18)
                if not fine and 0 < row < rows - 1 and 0 < i < first - row // 2 - 1:
                    # Of what is inside, only the ends are to be seen.
                    end = np.array([[-1, 0, -1], [1, 0, -1], [1, 0, 1], [-1, 0, 1]]) * r * 1.05 + [x, -length / 2 + shift, z]
                    out.append(shape(end, [[0, 0], [1, 0], [1, 1], [0, 1]], (0, -1, 0), 0.8, np.array((1, 0.95, 0.9)) * self.k.rng.uniform(0.75, 1.1), self.end, 1, [[0, 1, 2], [0, 2, 3]]))
                    continue
                out += self.log((x, -length / 2 + shift, z), (x, length / 2 + shift, z), r, sides, self.bark, self.end, (1.0, 0.95, 0.9), sees=0.42 + 0.35 * row / rows)
        half = first * radius + 0.12
        for x in (-half, half):
            for y in (-length / 2 + 0.8, length / 2 - 0.8):
                out += self.beam((x, y, FOOT), (x * 1.04, y, rows * radius * 1.4), 0.12, self.planks)
        return together(out)

    def cordwood(self, fine):
        """Split wood for the stove, 5 m of it, under a strip of iron."""
        out = self.box((-2.5, 2.5), (-0.5, 0.5), (FOOT, 1.45), self.bark, (0.35, 0.3, 0.28))
        step = 0.17 if fine else 0.30
        for z in np.arange(0.08, 1.45, step):
            for x in np.arange(-2.42, 2.45, step):
                r = step * self.k.rng.uniform(0.44, 0.60)
                x_, q = x + self.k.rng.uniform(-0.02, 0.02), self.k.rng.uniform(0, 6)
                corners = [(x_ + r * np.cos(q + k), -0.52 - self.k.rng.uniform(0, 0.05), z + r * np.sin(q + k)) for k in np.arange(4) * np.pi / 2]
                out.append(shape(corners, [[0.2, 0.2], [0.8, 0.2], [0.8, 0.8], [0.2, 0.8]], (0, -1, 0), 0.75, np.array((1, 0.92, 0.82)) * self.k.rng.uniform(0.55, 1.15), self.end, 1, [[0, 1, 2], [0, 2, 3]]))
        out.append(self.face([(-2.7, -0.75, 1.50), (2.7, -0.75, 1.50), (2.7, 0.7, 1.72), (-2.7, 0.7, 1.72)], self.rust, (1.4, 1.35, 1.3), 2.0, 0.95))
        return together(out)

    def boards(self, fine):
        """Sawn wood that dries, with laths between its layers."""
        out = []
        for level in range(11 if fine else 4):
            high = 0.115 if fine else 0.32
            z = 0.2 + level * high
            out += self.box((-2.4, 2.4), (-0.65, 0.65), (z, z + (0.085 if fine else 0.27)), self.planks, np.array((2.3, 1.95, 1.35)) * self.k.rng.uniform(0.85, 1.05), 1.4)
        for x in (-1.8, 0, 1.8):
            out += self.box((x - 0.06, x + 0.06), (-0.62, 0.62), (FOOT, 1.45), self.planks, (0.8, 0.75, 0.7))
        return together(out)

    def kiln(self, fine):
        """A charcoal burner's stack below its earth, with a ring of wood round its foot."""
        out = self.mound(7.6, 7.6, 2.9, EARTH, (0.42, 0.36, 0.30), 8 if fine else 5, 26 if fine else 14, 2.0, 0.035, 3.0)
        for q in np.arange(26 if fine else 0) / 26 * 2 * np.pi:
            way = np.array([np.cos(q), np.sin(q)])
            side = np.array([-way[1], way[0]]) * 0.48
            a, b = way * 3.75 - side, way * 3.75 + side
            for z in (0.12, 0.34):
                out += self.log((*a, z), (*b, z), 0.11, 6, self.bark, None, (0.7, 0.65, 0.6))
        out += self.log((0, 0, 2.7), (0, 0, 3.2), 0.24, 8, self.bark, None, (0.3, 0.28, 0.27))
        return together(out)

    def hut(self, fine):
        """Of the charcoal burners: poles and bark down to the ground."""
        out = []
        for sign in (-1, 1):
            c = [(-2.2, sign * 2.0, -0.1), (2.2, sign * 2.0, -0.1), (2.2, 0, 3.1), (-2.2, 0, 3.1)]
            out.append(self.face(c if sign < 0 else [c[1], c[0], c[3], c[2]], self.bark, (0.85, 0.8, 0.72), 2.0, 0.85))
        for x, order in ((-2.0, (1, 0)), (2.0, (0, 1))):
            y = (-1.85, 1.85)
            out.append(self.face([(x, y[order[0]], -0.1), (x, y[order[1]], -0.1), (x, 0, 2.9)], self.dark_planks, (1.0, 0.95, 0.85), 2.0, 0.6))
        out.append(self.face([(-2.03, 0.5, 0), (-2.03, -0.5, 0), (-2.03, -0.35, 1.7), (-2.03, 0.35, 1.7)], self.plain, (0.03, 0.03, 0.03)))
        if fine:
            for x in np.linspace(-2.2, 2.2, 6):
                for sign in (-1, 1):
                    out += self.beam((x, sign * 2.1, -0.1), (x, -sign * 0.18, 3.38), 0.09, self.bark)
        return together(out)

    def hide(self, fine):
        """A hunter's seat on stilts."""
        out = []
        floor = 3.6
        for x in (-1, 1):
            for y in (-1, 1):
                out += self.beam((x * 1.25, y * 1.25, FOOT), (x * 0.82, y * 0.82, floor), 0.15, self.bark, (1.0, 0.95, 0.9))
        for x in (-1, 1):
            out += self.beam((x * 1.15, -1.15, 0.6), (x * 0.90, 0.90, floor - 0.5), 0.09, self.bark) + self.beam((-1.15, x * 1.15, 0.6), (0.90, x * 0.90, floor - 0.5), 0.09, self.bark)
        out += self.box((-0.95, 0.95), (-0.95, 0.95), (floor, floor + 0.12), self.planks)
        out += self.box((-0.9, 0.9), (-0.9, 0.9), (floor + 0.12, floor + 1.05), self.dark_planks, (1.5, 1.4, 1.25), 1.6, top=False)
        dark = (0.03, 0.03, 0.03)
        out += self.box((-0.86, 0.86), (-0.86, 0.86), (floor + 1.05, floor + 1.55), self.plain, dark, top=False, sees=0.2)
        out += self.box((-0.9, 0.9), (-0.9, 0.9), (floor + 1.55, floor + 1.95), self.dark_planks, (1.5, 1.4, 1.25), 1.6, top=False)
        for x in (-0.86, 0.86):
            for y in (-0.86, 0.86):
                out += self.beam((x, y, floor + 1.0), (x, y, floor + 1.6), 0.09, self.planks)
        roof = [(-1.2, -1.25, floor + 1.85), (1.2, -1.25, floor + 1.85), (1.2, 1.2, floor + 2.25), (-1.2, 1.2, floor + 2.25)]
        out += [self.face(roof, self.rust, (0.9, 0.95, 0.9), 1.6, 0.95), self.face([(a, b, c - 0.05) for a, b, c in roof[::-1]], self.dark_planks, (0.7, 0.7, 0.7), 1.6, 0.3)]
        if fine:
            for x in (0.98, 1.45):
                out += self.beam((x, 1.9, FOOT), (x, 0.7, floor + 0.7), 0.08, self.planks)
            for z in np.arange(0.35, floor + 0.3, 0.33):
                y = 1.9 - 1.2 * (z - FOOT) / (floor + 0.7 - FOOT)
                out += self.beam((0.95, y, z), (1.48, y, z), 0.05, self.planks)
        return together(out)

    def truck(self, fine, paint):
        """Of a team, seen from its side: the cab is at -x."""
        paint = np.array(paint)
        out = self.box((-4.6, 8.4), (-1.27, 1.27), (1.05, 3.95), self.plain, paint, 3.0, sees=0.9)
        # A stripe, doors and lockers.
        for y in (-1.285, 1.285):
            c = [(-4.6, y, 1.55), (8.4, y, 1.55), (8.4, y, 1.95), (-4.6, y, 2.35)]
            out.append(self.face(c if y < 0 else c[::-1], self.plain, (1.4, 0.45, 0.06), sees=0.9))
        out += self.box((-4.2, 3.6), (-1.18, 1.18), (0.42, 1.05), self.profile, (0.5, 0.5, 0.52), 1.5, sees=0.5)
        out += self.box((-7.5, -5.15), (-1.24, 1.24), (0.45, 3.35), self.plain, paint * 0.95, sees=0.85)
        glass = (0.05, 0.06, 0.075)
        out.append(self.face([(-7.53, 1.1, 1.85), (-7.53, -1.1, 1.85), (-7.45, -1.05, 2.85), (-7.45, 1.05, 2.85)], self.plain, glass, sees=0.95))
        for y in (-1.255, 1.255):
            c = [(-7.3, y, 1.85), (-6.1, y, 1.85), (-6.1, y, 2.75), (-7.2, y, 2.75)]
            out.append(self.face(c if y < 0 else c[::-1], self.plain, glass, sees=0.95))
        for x in (-6.8, -3.6, 4.6, 5.9, 7.2):
            for y in (-1.25, 0.95):
                out += self.log((x, y, 0.5), (x, y + 0.30, 0.5), 0.5, 14 if fine else 8, self.plain, None, (0.07, 0.07, 0.075), sees=0.55)
                side = -1 if y < 0 else 1
                for r, off, paint_ in ((0.5, 0.0, (0.07, 0.07, 0.075)), (0.29, 0.006, (0.65, 0.65, 0.68))):
                    ring = [(x + r * np.cos(q), side * (1.252 + off), 0.5 + r * np.sin(q)) for q in np.arange(12) * np.pi / 6]
                    out.append(shape(ring, np.full((12, 2), 0.5), (0, side, 0), 0.6, paint_, self.plain, 1, [[0, i, i + 1] for i in range(1, 11)]))
        return together(out)

    def tent(self, fine, paint=(1.45, 1.45, 1.42)):
        """5 m square, with a pointed roof."""
        out = []
        for x in (-2.45, 2.45):
            for y in (-2.45, 2.45):
                out += self.beam((x, y, -0.1), (x, y, 2.45), 0.08, self.plain, (1.1, 1.1, 1.1))
        ring, tip = [(-2.55, -2.55), (2.55, -2.55), (2.55, 2.55), (-2.55, 2.55)], (0, 0, 4.7)
        for i in range(4):
            (ax, ay), (bx, by) = ring[i], ring[(i + 1) % 4]
            half = lambda x, y: (x * 0.42, y * 0.42, 3.15)
            out.append(self.face([(ax, ay, 2.45), (bx, by, 2.45), half(bx, by), half(ax, ay)], self.plain, paint, 3.0, 0.92))
            out.append(self.face([half(ax, ay), half(bx, by), tip], self.plain, paint, 3.0, 0.97))
            out.append(self.face([(ax, ay, 2.18), (bx, by, 2.18), (bx, by, 2.45), (ax, ay, 2.45)], self.plain, paint, 3.0, 0.85))
        for i in (1, 2, 3):
            (ax, ay), (bx, by) = ring[i], ring[(i + 1) % 4]
            out.append(self.face([(ax * 0.96, ay * 0.96, 0), (bx * 0.96, by * 0.96, 0), (bx * 0.96, by * 0.96, 2.3), (ax * 0.96, ay * 0.96, 2.3)], self.plain, np.array(paint) * 0.9, 3.0, 0.6))
        return together(out)

    def yard(self, sheet, colour, wide):
        """A floor of 12 m, on which other things stand."""
        steps = np.linspace(-6, 6, 5)
        out = [self.face([(a, b, 0.05), (c, b, 0.05), (c, d, 0.05), (a, d, 0.05)], sheet, np.array(colour), wide, 0.85) for a, c in zip(steps[:-1], steps[1:]) for b, d in zip(steps[:-1], steps[1:])]
        return together(out)

    def dirt(self):
        """Bare ground where people work, with a ragged edge that goes into the land. Two of them beside each other overlap."""
        q = np.arange(48) / 48 * 2 * np.pi
        rings = [(0.0, 0.06), (0.5, 0.06), (0.85, 0.05), (1.0, -0.03)]
        edge = 9.0 * (1 + 0.07 * np.sin(3 * q + 1) + 0.05 * np.sin(7 * q) + 0.04 * np.sin(13 * q + 2))
        place = np.concatenate([np.column_stack([r * edge * np.cos(q), r * edge * np.sin(q), np.full(48, z)]) for r, z in rings])
        t = [w for k in range(3) for i in range(48) for a, b in [(k * 48 + i, k * 48 + (i + 1) % 48)] for w in ([a, a + 48, b + 48], [a, b + 48, b])]
        return shape(place, (place[:, :2] + 12) / 4.0, (0, 0, 1), 0.85, (0.40, 0.33, 0.25), GRAVEL, 1, t)

    def outline(self, scale=1.0, count=56):
        q = np.arange(count) / count * 2 * np.pi
        r = 1 + 0.10 * np.sin(2 * q + 1) + 0.07 * np.sin(3 * q + 0.4) + 0.03 * np.sin(7 * q)
        return np.column_stack([24 * r * np.cos(q), 11 * r * np.sin(q)]) * scale

    def pond(self):
        """Its water is above the land by two hands' width, since that has no hollow, and its bank hides that."""
        edge, count = self.outline(), 56
        water = shape(np.column_stack([np.vstack([[0, 0], edge]), np.full(count + 1, 0.42)]), np.full((count + 1, 2), 0.5), (0, 0, 1), 1.0, (0.10, 0.13, 0.07), WATER, 1, [[0, 1 + i, 1 + (i + 1) % count] for i in range(count)])
        rings = [(0.96, 0.25), (1.01, 0.56), (1.09, 0.50), (1.30, -0.15)]
        places = np.concatenate([np.column_stack([self.outline(s), np.full(count, z)]) for s, z in rings])
        t = []
        for k in range(len(rings) - 1):
            for i in range(count):
                a, b, c, d = k * count + i, k * count + (i + 1) % count, (k + 1) * count + (i + 1) % count, (k + 1) * count + i
                t += [[a, d, c], [a, c, b]]
        bank = shape(places, (places[:, :2] + 32) / 4.5, (0, 0, 1), 0.72, (0.36, 0.34, 0.17), EARTH, 1, t)
        return together([water, bank])

    def jetty(self, fine):
        out = []
        for i in range(24 if fine else 6):
            step = 0.25 if fine else 1.0
            out += self.box((-0.8, 0.8), (i * step, i * step + step * 0.9), (0.62, 0.67), self.planks, np.array((1.5, 1.4, 1.2)) * self.k.rng.uniform(0.8, 1.1), 1.0)
        for y in (0.3, 2.3, 4.3, 5.8):
            for x in (-0.75, 0.75):
                out += self.log((x, y, -0.4), (x, y, 0.95), 0.08, 7, self.bark, None)
        return together(out)


def make(k):
    m = Sites(k)
    kinds = {
        "sawmill": whole(m.sawmill), "house": whole(m.house), "logs_a": whole(m.logs), "logs_b": whole(m.logs, 3.2, 8, 13, 0.16),
        "cordwood": whole(m.cordwood), "boards": whole(m.boards), "kiln": whole(m.kiln), "hut": whole(m.hut), "hide": whole(m.hide),
        "truck_a": whole(m.truck, (1.4, 1.4, 1.38)), "truck_b": whole(m.truck, (0.05, 0.08, 0.17)), "truck_c": whole(m.truck, (0.62, 0.64, 0.66)),
        "tent": whole(m.tent), "tent_b": whole(m.tent, (0.10, 0.16, 0.30)),
        "sawdust": same(together(m.mound(9, 7, 3.1, m.chips, (2.2, 1.75, 1.15), 8, 24, 1.25, 0.05, 2.5))),
        "gravel": same(together(m.mound(12, 9, 4.0, GRAVEL, (0.62, 0.60, 0.56), 8, 24, 1.2, 0.05, 3.0))),
        "pond": same(m.pond()), "jetty": whole(m.jetty),
        "yard": same(m.yard(TAR, (0.40, 0.40, 0.42), 4.0)), "dirt": same(m.dirt()),
    }
    picture = lambda folder, file: k.add_sheet(k.squared(folder, "textures", file))
    rock, moss = (k.painted_scan(name, "textures", name + "_diff_1k.jpg", pale=0.6) for name in ("rock_face_01", "rock_moss_set_01"))
    kinds["cliff"] = m.model("rock_face_01", ["rock_face_01"], rock, (6000, 1800, 1800), 1.75, (1.0, 0.97, 0.92))
    for letter, number in zip("abc", (1, 4, 5)):
        kinds["rock_" + letter] = m.model("rock_moss_set_01", [f"rock_moss_set_01_rock0{number}"], moss, (1300, 420, 420), paint=(1.1, 1.1, 1.1))
    kinds["car"] = m.model("covered_car", ["covered_car"] + [f"covered_car_wheel_0{i}" for i in range(1, 5)], picture("covered_car", "covered_car_diff_1k.jpg"), (3200, 1400, 1400), 1.05, (2.2, 2.3, 2.5), np.pi / 2)
    kinds["table"] = m.model("wooden_picnic_table", ["wooden_picnic_table"], {"_table_table": picture("wooden_picnic_table", "wooden_picnic_table_top_diff_1k.png"), "bottom": picture("wooden_picnic_table", "wooden_picnic_table_bottom_diff_1k.png")}, (1500, 400), afar=False)
    return kinds
