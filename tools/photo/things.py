"""What stands beside the track in the quality "photo", but for plants: for tools/photo/plants.py, which calls `make`.

All is in m. A thing's front looks to -y, where the track is, and x goes along it. Its foot is at 0, and walls go on below that.
"""

import numpy as np

FOOT = -0.6


class Things:
    """`p` has the functions of plants.py."""

    def __init__(self, p):
        self.p, self.rng = p, np.random.default_rng(11)
        ground = lambda name, grey=0.0, pale=1.0: self.sheet(p.SCANS / name / "Diffuse.jpg", grey, pale=pale)
        self.planks, self.dark_planks, self.rust = ground("old_planks_02"), ground("weathered_planks", pale=0.8), ground("rusty_corrugated_iron", pale=0.45)
        self.profile, self.plain = ground("box_profile_metal_sheet", 0.62), ground("beige_wall_001", 0.70)
        self.tiles, self.stone, self.quarry = ground("clay_roof_tiles_02", pale=0.55), ground("stone_wall_04"), ground("quarry_wall")
        self.concrete, self.chips, self.bark = ground("concrete_wall_008"), ground("wood_chips", pale=0.6), ground("pine_bark", pale=0.75)
        self.end = self.sheet(p.SCANS / "TreeEnd003" / "TreeEnd003_1K-JPG_Color.jpg", mask=p.SCANS / "TreeEnd003" / "TreeEnd003_1K-JPG_Opacity.jpg")

    def pixels(self, path):
        seen = self.p.pixels(path)
        step = len(seen) // self.p.SIDE
        return seen.reshape(self.p.SIDE, step, self.p.SIDE, step, 4).mean((1, 3)) if step > 1 else seen

    def sheet(self, path, grey=0.0, mask=None, pale=1.0):
        """With `grey`, all its colours get that brightness, so that it can be painted. `pale` is how much of its colour stays."""
        seen = self.pixels(path)
        light = seen[..., :3].mean(-1, keepdims=True)
        seen = np.concatenate([light + (seen[..., :3] - light) * pale, seen[..., 3:]], -1)
        if grey:
            light = seen[..., :3].mean(-1, keepdims=True)
            seen = np.repeat(np.clip(light / light.mean() * grey, 0, 1), 4, -1)
        return self.p.add_sheet(seen, None if mask is None else self.pixels(mask)[..., :1])

    # ---- Faces

    def face(self, corners, sheet, colour=(1, 1, 1), wide=2.0, sees=None, normal=None):
        """Flat, counterclockwise from outside. The sheet's vertical goes with the steepest way in it, and it is `wide` m."""
        c = np.asarray(corners, float)
        n = self.p.unit(np.cross(c[1] - c[0], c[-1] - c[0]))
        up = np.array([0, 0, 1.0]) - n * n[2]
        up = self.p.unit(up) if np.linalg.norm(up) > 0.05 else np.array([0, 1.0, 0])
        uv = np.column_stack([c @ np.cross(up, n), -c @ up]) / wide
        uv -= np.floor(uv.min(0))
        if sees is None:
            # Darker near the ground, and below what hangs over.
            sees = np.clip(0.60 + 0.16 * c[:, 2:3], 0.5, 0.95) * (0.62 if n[2] < -0.3 else 1.0)
        count = len(c)
        return self.p.shape(c, np.clip(uv, 0, 15.9), n if normal is None else normal, sees, colour, sheet, 1, [[0, i, i + 1] for i in range(1, count - 1)])

    def box(self, x, y, z, sheet, colour=(1, 1, 1), wide=2.0, turn=0.0, about=(0, 0), top=True, sees=None):
        """From x[0] to x[1] and so on."""
        c, s = np.cos(turn), np.sin(turn)
        at = lambda i, j, k: (about[0] + c * (x[i] - about[0]) - s * (y[j] - about[1]), about[1] + s * (x[i] - about[0]) + c * (y[j] - about[1]), z[k])
        sides = [((0, 0), (1, 0)), ((1, 0), (1, 1)), ((1, 1), (0, 1)), ((0, 1), (0, 0))]
        out = [self.face([at(*a, 0), at(*b, 0), at(*b, 1), at(*a, 1)], sheet, colour, wide, sees) for a, b in sides]
        if top:
            out.append(self.face([at(0, 0, 1), at(1, 0, 1), at(1, 1, 1), at(0, 1, 1)], sheet, colour, wide, sees))
        if z[0] > 0.3:
            out.append(self.face([at(0, 1, 0), at(1, 1, 0), at(1, 0, 0), at(0, 0, 0)], sheet, colour, wide, sees))
        return out

    def beam(self, a, b, thick, sheet, colour=(1, 1, 1), wide=1.0):
        a, b = np.asarray(a, float), np.asarray(b, float)
        along = self.p.unit(b - a)
        side = self.p.unit(np.cross(along, (0, 0, 1.0) if abs(along[2]) < 0.9 else (1.0, 0, 0)))
        up = np.cross(side, along)
        ring = [thick / 2 * (side * i + up * j) for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        return [self.face([a + ring[i], a + ring[(i + 1) % 4], b + ring[(i + 1) % 4], b + ring[i]][::-1], sheet, colour, wide) for i in range(4)]

    def log(self, a, b, radius, sides, sheet, ends=None, colour=(1, 1, 1), wide=1.0, sees=0.7):
        """Round, with the picture of a cut end if there is one."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        along = self.p.unit(b - a)
        side = self.p.unit(np.cross(along, (0, 0, 1.0) if abs(along[2]) < 0.9 else (1.0, 0, 0)))
        up, length = np.cross(side, along), np.linalg.norm(b - a)
        angles = np.linspace(0, 2 * np.pi, sides + 1) + self.rng.uniform(0, 6)
        out_ = np.cos(angles)[:, None] * side + np.sin(angles)[:, None] * up
        shift = self.rng.uniform(0, 1, 2)
        across = max(1, round(2 * np.pi * radius / wide)) * np.linspace(0, 1, sides + 1)
        place = np.concatenate([a + radius * out_, b + radius * out_])
        uv = np.concatenate([np.column_stack([across, np.zeros(sides + 1)]), np.column_stack([across, np.full(sides + 1, length / wide)])]) + shift
        n = sides + 1
        t = [[i, i + 1, n + i + 1] for i in range(sides)] + [[i, n + i + 1, n + i] for i in range(sides)]
        shade = np.clip(sees + 0.2 * np.concatenate([out_, out_])[:, 2:3], 0, 1)
        parts = [self.p.shape(place, np.clip(uv, 0, 15.9), np.concatenate([out_, out_]), shade, np.array(colour) * self.rng.uniform(0.8, 1.15), sheet, 1, t)]
        if ends is not None:
            spin = self.rng.uniform(0, 6)
            for centre, way in ((a, -along), (b, along)):
                corners = [centre + way * 0.004 + 1.06 * radius * np.sqrt(2) * (np.cos(q + spin) * side + np.sin(q + spin) * up) for q in np.arange(4) * np.pi / 2]
                parts.append(self.p.shape(corners, [[0, 0], [1, 0], [1, 1], [0, 1]], way, sees + 0.15, np.array((1, 0.95, 0.9)) * self.rng.uniform(0.75, 1.1), ends, 1, [[0, 1, 2], [0, 2, 3]]))
        return parts

    def mound(self, wide, deep, high, sheet, colour=(1, 1, 1), rings=7, sides=22, steep=1.6, rough=0.10, size=2.0):
        """A heap that ends in the ground."""
        r = np.linspace(0, 1, rings + 1)[1:]
        q = np.arange(sides) / sides * 2 * np.pi
        jag = 1 + rough * self.rng.standard_normal((rings, sides)) * r[:, None]
        x, y = wide / 2 * r[:, None] * np.cos(q) * jag, deep / 2 * r[:, None] * np.sin(q) * jag
        z = high * (1 - r[:, None] ** steep) * (1 + 0.6 * rough * self.rng.standard_normal((rings, sides))) - 0.12 * (r[:, None] >= 1)
        place = np.concatenate([[[0, 0, high]], np.column_stack([x.ravel(), y.ravel(), z.ravel()])])
        t = [[0, 1 + i, 1 + (i + 1) % sides] for i in range(sides)]
        for k in range(rings - 1):
            for i in range(sides):
                a, b, c, d = 1 + k * sides + i, 1 + k * sides + (i + 1) % sides, 1 + (k + 1) * sides + (i + 1) % sides, 1 + (k + 1) * sides + i
                t += [[a, d, c], [a, c, b]]
        t = np.array(t)
        flat = np.cross(place[t[:, 1]] - place[t[:, 0]], place[t[:, 2]] - place[t[:, 0]])
        n = np.zeros_like(place)
        for k in range(3):
            np.add.at(n, t[:, k], flat)
        uv = (place[:, :2] + [wide, deep]) / size + 0.35 * place[:, 2:3] / size
        return [self.p.shape(place, np.clip(uv, 0, 15.9), self.p.unit(n), np.clip(0.62 + 0.25 * place[:, 2:3] / high, 0, 0.95), colour, sheet, 1, t)]

    def gable(self, x, y, eaves, ridge, over, sheet, colour=(1, 1, 1), wide=2.0, thick=0.12, fronts=None):
        """A roof whose ridge goes along x, and what closes its ends: `fronts` is a sheet and its colour."""
        middle = (y[0] + y[1]) / 2
        fall = (ridge - eaves) / (middle - y[0])
        out = []
        for sign, edge in ((-1, y[0]), (1, y[1])):
            low = (edge + sign * over, eaves - fall * over)
            x0, x1 = (x[0] - over, x[1] + over) if sign < 0 else (x[1] + over, x[0] - over)
            out.append(self.face([(x0, low[0], low[1]), (x1, low[0], low[1]), (x1, middle, ridge), (x0, middle, ridge)], sheet, colour, wide, 0.95))
            out.append(self.face([(x0, middle, ridge - thick), (x1, middle, ridge - thick), (x1, low[0], low[1] - thick), (x0, low[0], low[1] - thick)], self.dark_planks, (0.7, 0.7, 0.7), 2.0, 0.35))
            out.append(self.face([(x0, low[0], low[1] - thick), (x1, low[0], low[1] - thick), (x1, low[0], low[1]), (x0, low[0], low[1])], self.dark_planks, (0.8, 0.8, 0.8), 1.0, 0.8))
        for at, turn in ((x[0] - over, 1), (x[1] + over, -1)):
            for sign, edge in ((-1, y[0]), (1, y[1])):
                low = (edge + sign * over, eaves - fall * over)
                out += self.beam((at, low[0], low[1] - 0.05), (at, middle, ridge - 0.05), 0.16, self.dark_planks)
        if fronts:
            for at, order in ((x[0], (1, 0)), (x[1], (0, 1))):
                out.append(self.face([(at, y[order[0]], eaves), (at, y[order[1]], eaves), (at, middle, ridge - 0.02)], fronts[0], fronts[1], 2.0, 0.8))
        return out

    def window(self, x, z, y, size, shutters=None):
        """In a wall that looks to -y."""
        w, h = size
        out = self.box((x - w / 2 - 0.08, x + w / 2 + 0.08), (y - 0.05, y), (z - 0.08, z + h + 0.08), self.plain, (1.15, 1.13, 1.05), sees=0.85)
        out.append(self.face([(x - w / 2, y - 0.055, z), (x + w / 2, y - 0.055, z), (x + w / 2, y - 0.055, z + h), (x - w / 2, y - 0.055, z + h)], self.plain, (0.055, 0.07, 0.085), sees=0.9))
        out += self.box((x - 0.025, x + 0.025), (y - 0.075, y - 0.05), (z, z + h), self.plain, (1.15, 1.13, 1.05), sees=0.85)
        out += self.box((x - w / 2, x + w / 2), (y - 0.075, y - 0.05), (z + h * 0.62, z + h * 0.62 + 0.04), self.plain, (1.15, 1.13, 1.05), sees=0.85)
        if shutters:
            for side in (-1, 1):
                near, far = x + side * (w / 2 + 0.10), x + side * (w / 2 + 0.10 + w * 0.55)
                out += self.box((min(near, far), max(near, far)), (y - 0.06, y), (z - 0.05, z + h + 0.05), self.planks, shutters, 1.0)
        return out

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
        return self.p.together(out)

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
        return self.p.together(out)

    def logs(self, fine, length=5.0, rows=6, first=10, radius=0.21):
        """A stack along x with its ends to the track, between posts."""
        sides, out = 9 if fine else 6, []
        for row in range(rows):
            for i in range(first - row // 2):
                r = radius * self.rng.uniform(0.80, 1.08)
                x = (i - (first - row // 2 - 1) / 2 + 0.5 * (row % 2)) * 2 * radius
                z = radius + row * radius * 1.76
                shift = self.rng.uniform(-0.18, 0.18)
                if not fine and 0 < row < rows - 1 and 0 < i < first - row // 2 - 1:
                    # Of what is inside, only the ends are to be seen.
                    end = np.array([[-1, 0, -1], [1, 0, -1], [1, 0, 1], [-1, 0, 1]]) * r * 1.05 + [x, -length / 2 + shift, z]
                    out.append(self.p.shape(end, [[0, 0], [1, 0], [1, 1], [0, 1]], (0, -1, 0), 0.8, np.array((1, 0.95, 0.9)) * self.rng.uniform(0.75, 1.1), self.end, 1, [[0, 1, 2], [0, 2, 3]]))
                    continue
                out += self.log((x, -length / 2 + shift, z), (x, length / 2 + shift, z), r, sides, self.bark, self.end, (1.0, 0.95, 0.9), sees=0.42 + 0.35 * row / rows)
        half = first * radius + 0.12
        for x in (-half, half):
            for y in (-length / 2 + 0.8, length / 2 - 0.8):
                out += self.beam((x, y, FOOT), (x * 1.04, y, rows * radius * 1.4), 0.12, self.planks)
        return self.p.together(out)

    def cordwood(self, fine):
        """Split wood for the stove, 5 m of it, under a strip of iron."""
        out = self.box((-2.5, 2.5), (-0.5, 0.5), (FOOT, 1.45), self.bark, (0.35, 0.3, 0.28))
        step = 0.17 if fine else 0.30
        for z in np.arange(0.08, 1.45, step):
            for x in np.arange(-2.42, 2.45, step):
                r = step * self.rng.uniform(0.44, 0.60)
                x_, q = x + self.rng.uniform(-0.02, 0.02), self.rng.uniform(0, 6)
                corners = [(x_ + r * np.cos(q + k), -0.52 - self.rng.uniform(0, 0.05), z + r * np.sin(q + k)) for k in np.arange(4) * np.pi / 2]
                out.append(self.p.shape(corners, [[0.2, 0.2], [0.8, 0.2], [0.8, 0.8], [0.2, 0.8]], (0, -1, 0), 0.75, np.array((1, 0.92, 0.82)) * self.rng.uniform(0.55, 1.15), self.end, 1, [[0, 1, 2], [0, 2, 3]]))
        out.append(self.face([(-2.7, -0.75, 1.50), (2.7, -0.75, 1.50), (2.7, 0.7, 1.72), (-2.7, 0.7, 1.72)], self.rust, (1.4, 1.35, 1.3), 2.0, 0.95))
        return self.p.together(out)

    def boards(self, fine):
        """Sawn wood that dries, with laths between its layers."""
        out = []
        for level in range(11 if fine else 4):
            high = 0.115 if fine else 0.32
            z = 0.2 + level * high
            out += self.box((-2.4, 2.4), (-0.65, 0.65), (z, z + (0.085 if fine else 0.27)), self.planks, np.array((2.3, 1.95, 1.35)) * self.rng.uniform(0.85, 1.05), 1.4)
        for x in (-1.8, 0, 1.8):
            out += self.box((x - 0.06, x + 0.06), (-0.62, 0.62), (FOOT, 1.45), self.planks, (0.8, 0.75, 0.7))
        return self.p.together(out)

    def kiln(self, fine):
        """A charcoal burner's stack below its earth, with a ring of wood round its foot."""
        out = self.mound(7.6, 7.6, 2.9, self.p.EARTH, (0.42, 0.36, 0.30), 8 if fine else 5, 26 if fine else 14, 2.0, 0.035, 3.0)
        for q in np.arange(26 if fine else 0) / 26 * 2 * np.pi:
            way = np.array([np.cos(q), np.sin(q)])
            side = np.array([-way[1], way[0]]) * 0.48
            a, b = way * 3.75 - side, way * 3.75 + side
            for z in (0.12, 0.34):
                out += self.log((*a, z), (*b, z), 0.11, 6, self.bark, None, (0.7, 0.65, 0.6))
        out += self.log((0, 0, 2.7), (0, 0, 3.2), 0.24, 8, self.bark, None, (0.3, 0.28, 0.27))
        return self.p.together(out)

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
        return self.p.together(out)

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
        return self.p.together(out)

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
                    out.append(self.p.shape(ring, np.full((12, 2), 0.5), (0, side, 0), 0.6, paint_, self.plain, 1, [[0, i, i + 1] for i in range(1, 11)]))
        return self.p.together(out)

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
        return self.p.together(out)

    def yard(self, sheet, colour, wide):
        """A floor of 12 m, on which other things stand."""
        steps = np.linspace(-6, 6, 5)
        out = [self.face([(a, b, 0.05), (c, b, 0.05), (c, d, 0.05), (a, d, 0.05)], sheet, np.array(colour), wide, 0.85) for a, c in zip(steps[:-1], steps[1:]) for b, d in zip(steps[:-1], steps[1:])]
        return self.p.together(out)

    def dirt(self):
        """Bare ground where people work, with a ragged edge that goes into the land. Two of them beside each other overlap."""
        q = np.arange(48) / 48 * 2 * np.pi
        rings = [(0.0, 0.06), (0.5, 0.06), (0.85, 0.05), (1.0, -0.03)]
        edge = 9.0 * (1 + 0.07 * np.sin(3 * q + 1) + 0.05 * np.sin(7 * q) + 0.04 * np.sin(13 * q + 2))
        place = np.concatenate([np.column_stack([r * edge * np.cos(q), r * edge * np.sin(q), np.full(48, z)]) for r, z in rings])
        t = [w for k in range(3) for i in range(48) for a, b in [(k * 48 + i, k * 48 + (i + 1) % 48)] for w in ([a, a + 48, b + 48], [a, b + 48, b])]
        return self.p.shape(place, (place[:, :2] + 12) / 4.0, (0, 0, 1), 0.85, (0.40, 0.33, 0.25), self.p.GRAVEL, 1, t)

    def outline(self, scale=1.0, count=56):
        q = np.arange(count) / count * 2 * np.pi
        r = 1 + 0.10 * np.sin(2 * q + 1) + 0.07 * np.sin(3 * q + 0.4) + 0.03 * np.sin(7 * q)
        return np.column_stack([24 * r * np.cos(q), 11 * r * np.sin(q)]) * scale

    def pond(self):
        """Its water is above the land by two hands' width, since that has no hollow, and its bank hides that."""
        edge, count = self.outline(), 56
        water = self.p.shape(np.column_stack([np.vstack([[0, 0], edge]), np.full(count + 1, 0.42)]), np.full((count + 1, 2), 0.5), (0, 0, 1), 1.0, (0.10, 0.13, 0.07), self.p.WATER, 1, [[0, 1 + i, 1 + (i + 1) % count] for i in range(count)])
        rings = [(0.96, 0.25), (1.01, 0.56), (1.09, 0.50), (1.30, -0.15)]
        places = np.concatenate([np.column_stack([self.outline(s), np.full(count, z)]) for s, z in rings])
        t = []
        for k in range(len(rings) - 1):
            for i in range(count):
                a, b, c, d = k * count + i, k * count + (i + 1) % count, (k + 1) * count + (i + 1) % count, (k + 1) * count + i
                t += [[a, d, c], [a, c, b]]
        bank = self.p.shape(places, (places[:, :2] + 32) / 4.5, (0, 0, 1), 0.72, (0.36, 0.34, 0.17), self.p.EARTH, 1, t)
        return self.p.together([water, bank])

    def jetty(self, fine):
        out = []
        for i in range(24 if fine else 6):
            step = 0.25 if fine else 1.0
            out += self.box((-0.8, 0.8), (i * step, i * step + step * 0.9), (0.62, 0.67), self.planks, np.array((1.5, 1.4, 1.2)) * self.rng.uniform(0.8, 1.1), 1.0)
        for y in (0.3, 2.3, 4.3, 5.8):
            for x in (-0.75, 0.75):
                out += self.log((x, y, -0.4), (x, y, 0.95), 0.08, 7, self.bark, None)
        return self.p.together(out)

    def scan(self, folder, names, sheets, counts, size=1.0, paint=(1, 1, 1), turn=0.0, afar=True):
        """Some objects of a scan as one, in fewer triangles, from near to far. `sheets` has a sheet for a word in a material's name."""
        sheets = sheets if isinstance(sheets, dict) else {"": sheets}
        shapes = []
        things = self.p.load(folder, names)
        meshes = [self.p.Mesh(thing.data) for thing in things]
        for thing, mesh in zip(things, meshes):
            world = np.array(thing.matrix_world)
            mesh.v = (mesh.v @ world[:3, :3].T + world[:3, 3])
        low = min(mesh.v[:, 2].min() for mesh in meshes)
        middle = (np.min([m.v[:, :2].min(0) for m in meshes], 0) + np.max([m.v[:, :2].max(0) for m in meshes], 0)) / 2
        c, s = np.cos(turn), np.sin(turn)
        total = sum(len(mesh.t) for mesh in meshes)
        for count in counts:
            parts = []
            for mesh, word, sheet in ((mesh, word, sheet) for mesh in meshes for word, sheet in sheets.items() if mesh.of(word).any()):
                fewer = mesh.thinned(word, max(12, int(count * mesh.of(word).sum() / total)))
                v = (fewer.v - [*middle, low]) * size
                v = np.column_stack([v[:, 0] * c - v[:, 1] * s, v[:, 0] * s + v[:, 1] * c, v[:, 2]])
                t = fewer.t
                flat = np.cross(v[t[:, 1]] - v[t[:, 0]], v[t[:, 2]] - v[t[:, 0]])
                n = np.zeros_like(v)
                for k in range(3):
                    np.add.at(n, t[:, k], flat)
                rows = np.column_stack([t.ravel(), np.round(fewer.uv.reshape(-1, 2), 5)])
                joined, back = np.unique(rows, axis=0, return_inverse=True)
                at = joined[:, 0].astype(int)
                sees = np.clip(0.55 + 0.35 * v[at, 2:3] / max(v[:, 2].max(), 0.1) + 0.1 * self.p.unit(n[at])[:, 2:3], 0.3, 0.98)
                parts.append(self.p.shape(v[at], np.clip(joined[:, 1:] - np.floor(joined[:, 1:].min(0)), 0, 15.9), self.p.unit(n[at]), sees, paint, sheet, 1, back.reshape(-1, 3)))
            shapes.append(self.p.together(parts))
        for thing in things:
            self.p.bpy.data.objects.remove(thing)
        return [*shapes, None] if not afar else shapes


def make(p):
    """All kinds by name, each from near to far."""
    m = Things(p)
    whole = lambda make_, *rest: [make_(True, *rest), make_(False, *rest), make_(False, *rest)]
    low = lambda make_, *rest: [make_(True, *rest), make_(False, *rest), None]
    same = lambda shape: [shape] * 3
    kinds = {
        "thing_sawmill": whole(m.sawmill), "thing_house": whole(m.house), "thing_logs_a": whole(m.logs), "thing_logs_b": whole(m.logs, 3.2, 8, 13, 0.16),
        "thing_cordwood": whole(m.cordwood), "thing_boards": whole(m.boards), "thing_kiln": whole(m.kiln), "thing_hut": whole(m.hut), "thing_hide": whole(m.hide),
        "thing_truck_a": whole(m.truck, (1.4, 1.4, 1.38)), "thing_truck_b": whole(m.truck, (0.05, 0.08, 0.17)), "thing_truck_c": whole(m.truck, (0.62, 0.64, 0.66)),
        "thing_tent": whole(m.tent), "thing_tent_b": whole(m.tent, (0.10, 0.16, 0.30)),
        "thing_sawdust": same(p.together(m.mound(9, 7, 3.1, m.chips, (2.2, 1.75, 1.15), 8, 24, 1.25, 0.05, 2.5))),
        "thing_gravel": same(p.together(m.mound(12, 9, 4.0, p.GRAVEL, (0.62, 0.60, 0.56), 8, 24, 1.2, 0.05, 3.0))),
        "thing_pond": same(m.pond()), "thing_jetty": whole(m.jetty),
        "thing_yard": same(m.yard(p.TAR, (0.40, 0.40, 0.42), 4.0)), "thing_dirt": same(m.dirt()),
    }
    picture = lambda folder, file: p.add_sheet(m.pixels(p.SCANS / folder / "textures" / file))
    rock, moss = (m.sheet(p.SCANS / name / "textures" / (name + "_diff_1k.jpg"), pale=0.6) for name in ("rock_face_01", "rock_moss_set_01"))
    kinds["thing_cliff"] = m.scan("rock_face_01", ["rock_face_01"], rock, (6000, 1800, 1800), 1.75, (1.0, 0.97, 0.92))
    for letter, number in zip("abc", (1, 4, 5)):
        kinds["thing_rock_" + letter] = m.scan("rock_moss_set_01", [f"rock_moss_set_01_rock0{number}"], moss, (1300, 420, 420), paint=(1.1, 1.1, 1.1))
    kinds["thing_car"] = m.scan("covered_car", ["covered_car"] + [f"covered_car_wheel_0{i}" for i in range(1, 5)], picture("covered_car", "covered_car_diff_1k.jpg"), (3200, 1400, 1400), 1.05, (2.2, 2.3, 2.5), np.pi / 2)
    kinds["thing_table"] = m.scan("wooden_picnic_table", ["wooden_picnic_table"], {"_table_table": picture("wooden_picnic_table", "wooden_picnic_table_top_diff_1k.png"), "bottom": picture("wooden_picnic_table", "wooden_picnic_table_bottom_diff_1k.png")}, (1500, 400), afar=False)
    kinds["thing_cabinet"] = m.scan("utility_box_01", ["utility_box_01_box_low"], picture("utility_box_01", "utility_box_01_diff_1k.jpg"), (900, 200), 1.15, afar=False)
    kinds["thing_barrel"] = m.scan("Barrel_01", ["Barrel_01"], picture("Barrel_01", "Barrel_01_explosive_diff_1k.png"), (700, 160), afar=False)
    kinds["thing_block"] = m.scan("concrete_road_barrier", ["concrete_road_barrier_LOD3"], picture("concrete_road_barrier", "concrete_road_barrier_diff_1k.jpg"), (1100, 220), 1.1, (1.5, 1.5, 1.5), afar=False)
    # Five old tyres on each other.
    tyre = m.scan("old_tyre", ["old_tyre"], picture("old_tyre", "old_tyre_diff_1k.jpg"), (900, 160), 1.0, (2.0, 2.0, 2.0), afar=False)
    kinds["thing_tyres"] = [None if one is None else stacked(p, one) for one in tyre]
    return kinds


def stacked(p, one):
    """A tyre that stands, laid down four times."""
    corners, triangles = one
    out = []
    thick = np.ptp(corners[:, 1])
    middle = (corners[:, 2].min() + corners[:, 2].max()) / 2
    for i in range(4):
        c = corners.copy()
        q = 1.7 * i
        x, z, up = corners[:, 0], corners[:, 2] - middle, corners[:, 1] - corners[:, 1].min()
        c[:, 0], c[:, 1], c[:, 2] = np.cos(q) * x - np.sin(q) * z + 0.03 * np.sin(5 * i), np.sin(q) * x + np.cos(q) * z, up + i * thick
        nx, nz, nup = corners[:, 5], corners[:, 7], corners[:, 6]
        c[:, 5], c[:, 6], c[:, 7] = np.cos(q) * nx - np.sin(q) * nz, np.sin(q) * nx + np.cos(q) * nz, nup
        c[:, 8] = 0.55 + 0.1 * i
        out.append((c, triangles))
    return p.together(out)
