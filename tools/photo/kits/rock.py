"""The cut at the Hohlweg: rock faces before the bank, with turf and roots at their top, a net of ropes, scree, ledges and boulders.

A face can't be bent when it is placed, and the bank behind it is ragged. So each of `BANKS` is a piece of the bank as the land has
it, 6 m long, and the rock lies up to 0.8 m before that. `tools/photo/places/rabenkamm/rock.py` finds the one that fits best and
refuses a gap. In a face y is m behind the wall, and z is above the ground at the wall.
"""
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, shape, together, unit
from lib.solids import Solids

ALONG, BEHIND = np.linspace(-3, 3, 5), np.arange(0.5, 8.01, 0.5)
# For each piece the height of the land in cm: a row for each place of ALONG, with a number for each of BEHIND.
BANKS = """
-20 -19 -18 -17 -16 -15 -14 -13 -12 -11 -10 -8 -7 -6 -5 -4 -9 -8 -7 -6 -5 -4 -3 -2 -1 0 1 2 3 4 5 6 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 11 12 13 14 15 16 17 18 19 20 21 22 23 24 26 27 21 22 23 24 26 27 28 29 30 31 32 33 34 35 36 37
"""

BED = 0.72  # m from one bed to the next, about
WIDE = 4.0  # m of rock in the sheet
# The parts of the second sheet, in shares of it: left, top, right, bottom.
NET, ROOTS, TURF = (0.0, 0.0, 0.5, 1.0), (0.5, 0.0, 1.0, 0.70), (0.5, 0.72, 1.0, 1.0)
STONES = ("vineyard_stone", "sandstone", "stone_rubble", "limestone", "vineyard_stone", "smithy_stone", "stone_dry")


def banks():
    """The pieces of the bank, each a grid by ALONG and BEHIND in m."""
    return [np.array(line.split(), float).reshape(len(ALONG), len(BEHIND)) / 100 for line in BANKS.strip().splitlines()]


def smooth(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def wave(x, seed, size):
    """Smooth chance along a line, about from -1 to 1."""
    rng = np.random.default_rng(seed)
    return sum(a * np.sin(np.asarray(x) / size * f + p) for a, f, p in zip((0.6, 0.4, 0.25), (1.0, 2.3, 4.9), rng.uniform(0, 6.28, 3)))


def linear(seen):
    return np.where(seen <= 0.04045, seen / 12.92, ((seen + 0.055) / 1.055) ** 2.4)


def soft(a, r):
    """Blurred, over the edges of the sheet."""
    f = np.fft.fft2(a, axes=(0, 1))
    y, x = np.fft.fftfreq(a.shape[0])[:, None], np.fft.fftfreq(a.shape[1])[None]
    g = np.exp(-2 * (np.pi * r) ** 2 * (x * x + y * y))
    return np.fft.ifft2(f * (g[..., None] if a.ndim == 3 else g), axes=(0, 1)).real


def rock_sheet(k):
    """Two scans in one, without their orange, with the shade of their relief, and on average as bright as paint needs it."""
    beds, grain = (linear(k.squared(name, "Diffuse.jpg")[..., :3].astype(float)) for name in ("cliff_side", "worn_rock_natural_01"))
    relief = k.squared("cliff_side", "Displacement.jpg")[..., 0].astype(float)
    fine = k.squared("worn_rock_natural_01", "Displacement.jpg")[..., 0].astype(float)
    out = []
    for seen, pale in ((beds, 0.42), (grain, 0.6)):
        # Large bright and dark places would show how the sheet repeats.
        seen = seen / soft(seen, 150) * seen.mean((0, 1))
        seen = seen / seen.mean((0, 1))
        grey = seen.mean(-1, keepdims=True)
        out.append(grey + (seen - grey) * pale)
    hollow = np.clip(1 + 2.6 * (relief - soft(relief, 14)) / (relief.std() * 3) + 0.5 * (fine - soft(fine, 5)) / (fine.std() * 3), 0.35, 1.5)
    both = out[0] ** 0.62 * out[1] ** 0.6 * hollow[..., None]
    return k.add_sheet(coded(np.clip(both / both.mean((0, 1)) * 0.2, 0.004, 0.9)))


class Drawn:
    """A picture made of lines, each darker at its edges."""

    def __init__(self, high, wide):
        self.colour, self.alpha = np.zeros((high, wide, 3)), np.zeros((high, wide))

    def line(self, places, thick, colour, over=False):
        high, wide = self.alpha.shape
        for (x0, y0), (x1, y1), r0, r1 in zip(places[:-1], places[1:], thick[:-1], thick[1:]):
            r = max(r0, r1) + 1.5
            left, right, top, bottom = int(max(min(x0, x1) - r, 0)), int(min(max(x0, x1) + r + 1, wide)), int(max(min(y0, y1) - r, 0)), int(min(max(y0, y1) + r + 1, high))
            if left >= right or top >= bottom:
                continue
            y, x = np.mgrid[top:bottom, left:right]
            dx, dy = x1 - x0, y1 - y0
            t = np.clip(((x - x0) * dx + (y - y0) * dy) / max(dx * dx + dy * dy, 1e-6), 0, 1)
            aside = x - x0 - t * dx if abs(dx) < abs(dy) else y - y0 - t * dy
            radius = r0 + (r1 - r0) * t
            away = np.hypot(x - x0 - t * dx, y - y0 - t * dy)
            alpha = np.clip(radius - away + 0.5, 0, 1)
            # Light comes from above and from the left.
            shade = np.clip(1.0 - 0.55 * aside / np.maximum(radius, 1), 0.35, 1.5)
            old, seen = self.alpha[top:bottom, left:right], self.colour[top:bottom, left:right]
            seen[:] = np.where((alpha >= 0.5)[..., None] | (old < alpha)[..., None], np.array(colour) * shade[..., None], seen)
            np.maximum(old, alpha, out=old)


def second_sheet(k):
    """A net of steel ropes, roots, and the edge of the turf. What is cut away has the colour of what is beside it."""
    rng, side = k.rng, SIDE
    whole = Drawn(side, side)
    half = side // 2
    # Ropes, 2 m wide and 4 m high: meshes of 33 cm that stand on a corner. They go on over all four edges.
    net = Drawn(side, half)
    cell = half / 6
    for i in range(-14, 22):
        for sign in (1, -1):
            y = np.linspace(-20, side + 20, 60)
            x = i * cell + sign * y / 2 * 1.0
            net.line(np.column_stack([x, y]), np.full(60, 2.1), np.array((0.20, 0.195, 0.18)) * rng.uniform(0.85, 1.1))
    whole.colour[:, :half], whole.alpha[:, :half] = net.colour, net.alpha
    # Roots, 1.6 m wide and 2.3 m long, from the top down, thinner on the way.
    low = int(ROOTS[3] * side)
    roots = Drawn(low, half)

    def root(x, y, radius, way, forks):
        places, thick = [(x, y)], [radius]
        while y < low - 8 and radius > 0.7 and len(places) < 80:
            way = 0.90 * way + rng.normal(0, 0.16)
            x, y, radius = x + 11 * way, y + 11, radius * 0.972 - 0.028
            if not 6 < x < half - 6:
                break
            places.append((x, y)), thick.append(radius)
            if forks and rng.random() < 0.085:
                root(x, y, radius * 0.7, way + rng.choice((-1, 1)) * rng.uniform(0.4, 0.9), forks - 1)
        brown = np.array((0.105, 0.080, 0.058)) * rng.uniform(0.65, 1.25)
        roots.line(np.array(places), np.array(thick), brown)

    for _ in range(34):
        root(rng.uniform(30, half - 30), rng.uniform(-10, 24), rng.uniform(1.5, 3.2), rng.normal(0, 0.3), 1)
    for _ in range(9):
        root(rng.uniform(60, half - 60), -4, rng.uniform(5.0, 8.5), rng.normal(0, 0.25), 2)
    whole.colour[:low, half:], whole.alpha[:low, half:] = roots.colour, roots.alpha
    # Turf seen from its side, 1.8 m wide and 1 m high: blades that stand, and dry ones that hang over the edge.
    top = int(TURF[1] * side)
    turf = Drawn(side - top, half)
    ground = 0.60 * (side - top)
    dry, green = np.array((0.23, 0.185, 0.095)), np.array((0.125, 0.130, 0.040))
    for i in range(1500):
        hangs = rng.random() < 0.42
        x, y = rng.uniform(0, half), ground + rng.uniform(-6, 14)
        long, lean = (rng.uniform(25, 100) if hangs else rng.uniform(35, 160)) * (0.75 + 0.25 * np.sin(x / half * 12.566 + 1)), rng.normal(0, 0.35)
        t = np.linspace(0, 1, 6)
        up = -np.sin(t * 1.35) * 0.98 if not hangs else t**1.4 - 0.25 * np.sin(t * 3.1)
        share = rng.beta(1.3, 1.5) if not hangs else rng.beta(2.5, 1.1)
        for by in (-half, 0, half):
            turf.line(np.column_stack([x + by + long * lean * t**1.6, y + long * up]), 1.9 * (1 - 0.75 * t) + 0.2, (green + (dry - green) * share) * rng.uniform(0.6, 1.15))
    whole.colour[top:, half:], whole.alpha[top:, half:] = turf.colour, turf.alpha
    colour, alpha = whole.colour, whole.alpha
    # The colour goes on beyond the edges, or they would be black from afar.
    for part in (np.s_[:, :half], np.s_[:low, half:], np.s_[top:, half:]):
        c, a = colour[part], alpha[part]
        near = np.stack([soft(c[..., i] * a, 3) for i in range(3)], -1) / np.maximum(soft(a, 3), 1e-3)[..., None]
        mean = (c * a[..., None]).sum((0, 1)) / a.sum()
        share = np.clip(soft(a, 3) * 20, 0, 1)[..., None]
        colour[part] = np.where(a[..., None] > 0.5, c, near * share + mean * (1 - share))
    return k.add_sheet(coded(np.clip(colour, 0.002, 0.9)), alpha[..., None])


class Rock(Solids):
    def __init__(self, k):
        super().__init__(k)
        self.rock, self.thin = rock_sheet(k), second_sheet(k)
        self.stones = [np.array(k.colour(name)) for name in STONES]
        self.moss, self.earth, self.grass = (np.array(k.colour(name)) for name in ("moss", "earth", "blades_dry"))

    # ---- A face

    def plan(self, bank, seed):
        """What is the same from near and from afar: its beds, its joints and how far each part stands out."""
        rng = np.random.default_rng(1000 + seed)
        plan = {"bank": bank, "seed": seed, "beds": [], "shift": rng.uniform(0, 1, 2)}
        z = -1.1
        while z < 13:
            thick = BED * rng.choice((0.45, 0.7, 1.0, 1.3, 1.7), p=(0.15, 0.25, 0.3, 0.2, 0.1))
            joints = np.sort(rng.uniform(-3.4, 3.4, rng.integers(2, 6)))
            plan["beds"].append((z, thick, rng.uniform(-0.17, 0.27), joints, rng.normal(0, 0.075, len(joints) + 1), self.stones[rng.integers(len(self.stones))] * rng.uniform(0.82, 1.12)))
            z += thick
        return plan

    def warp(self, plan, x):
        """Beds dip a little, all the same way."""
        return 0.055 * x + 0.10 * wave(x, plan["seed"], 1.7)

    def column(self, plan, x):
        """The land at x: how far behind the wall it reaches each height, up to where it gets level, which is the edge."""
        bank = np.array([np.interp(x, ALONG, plan["bank"][:, j]) for j in range(len(BEHIND))])
        b = np.linspace(BEHIND[0], BEHIND[-1], 200)
        z = np.maximum.accumulate(np.interp(b, BEHIND, bank))
        # The edge is where less than 0.75 m rise in the next metre.
        rise = np.interp(b + 0.7, b, z) - z
        steep = np.flatnonzero((rise > 0.52) & (b < 7))
        edge = steep[-1] if len(steep) else np.argmin(np.abs(b - 1.6))
        rim = max(z[edge] - 0.05, 0.30) + 0.16 * wave(x, plan["seed"] + 50, 0.9)
        return b, z + np.arange(200) * 1e-6, min(rim, z[-1] + 0.05)

    def pushed(self, plan, x, z, bed, u, rim):
        """How far the rock stands before the land, in m along its slope's normal."""
        _, _, own, joints, blocks, _ = plan["beds"][bed]
        block = blocks[np.searchsorted(joints, x)]
        crack = np.abs(joints - x).min()
        seed = plan["seed"]
        large = 0.17 * wave(x + 0.3 * z, seed + 7, 1.5) + 0.10 * wave(z - 0.4 * x, seed + 8, 1.1)
        out = 0.40 + own + block + large - 0.07 * smooth(0.5, 1, u) - 0.12 * (1 - smooth(0.0, 0.16, crack))
        out = np.clip(out, 0.13, 0.80)
        # Lower at the edge, and at both ends it goes into the bank, behind its neighbour.
        out *= 1 - 0.55 * smooth(rim - 0.8, rim, z)
        end = smooth(2.35 + 0.18 * wave(z, seed + (9 if x > 0 else 10), 0.6), 3.0, abs(x))
        return out * (1 - end) - 0.6 * end

    def face_of(self, plan, columns, rows, fringe, roots):
        """`rows` are the places inside a bed, from 0 to 1: 0 is the hollow below it."""
        x_all = np.linspace(-3, 3, columns)
        if columns > 8:
            x_all[1:-1] += np.random.default_rng(plan["seed"]).uniform(-0.09, 0.09, columns - 2)
        beds = plan["beds"]
        grid, sees, colour, uv, edge = [], [], [], [], []
        for x in x_all:
            b, z_land, rim = self.column(plan, x)
            place, light, paint, flat = [], [], [], []
            for number, (z0, thick, _, _, _, stone) in enumerate(beds):
                for u in rows:
                    z = z0 + thick * u + self.warp(plan, x)
                    # Above the edge all is in one place, and those triangles are left out.
                    z = min(z, rim)
                    out = self.pushed(plan, x, z, number, u, rim)
                    if u == 0 and number:
                        out = min(out, self.pushed(plan, x, z, number - 1, 1.0, rim)) - 0.10 * (out > 0)
                    y = np.interp(z, z_land, b) if z > z_land[0] else b[0] + 0.45
                    y = max(y - 0.80 * out, 0.38)
                    place.append((x, y, z + 0.45 * out * (z > 0.5)))
                    # Dark in the hollows and at the foot, and brighter towards the sky.
                    light.append(np.clip((0.40 if u == 0 else 0.80 if u < 0.5 else 0.90) * (0.72 + 0.28 * smooth(0, 3, z)) * (1 - 0.25 * smooth(2.2, 2.7, abs(x))), 0.2, 0.95))
                    paint.append(self.painted(plan, x, z, u, stone, rim))
                    flat.append((x / WIDE, -(y - 0) * 0.45 / WIDE - z * 0.95 / WIDE))
            # Turf from the edge back to the land, and down into it.
            x1, y1, z1 = place[-1]
            back = np.interp(np.array([0.5, 1.5, 2.0]) + y1, b, z_land)
            for by, up, colour_, seen in ((0.10, z1 + 0.10, self.earth * 0.8, 0.7), (0.55, max(back[0], z1 - 0.1) + 0.12, self.grass * 0.62, 0.9), (1.5, back[1] - 0.05, self.grass * 0.62, 0.9), (2.0, back[2] - 1.1, self.grass * 0.62, 0.9)):
                place.append((x, y1 + by, up)), light.append(seen), paint.append(colour_), flat.append((x / WIDE, -(y1 + by + z1) / WIDE))
            grid.append(place), sees.append(light), colour.append(paint), uv.append(flat), edge.append((x1, y1, z1))
        p, sees, colour, uv, edge = map(np.array, (grid, sees, colour, uv, edge))
        parts = [self.skin(p, uv + plan["shift"], sees, colour, len(rows))]
        if fringe:
            parts += self.turf(edge, plan["seed"], fringe)
        for i in range(roots):
            parts += self.hanging(p, plan["seed"] * 10 + i)
        return together(parts)

    def painted(self, plan, x, z, u, stone, rim):
        seed = plan["seed"]
        c = stone * (1 + 0.16 * wave(x * 1.3 + z, seed + 21, 0.7))
        # Warmer and cooler parts, water that runs down from the edge, moss where it stays, and earth just below the turf.
        c = c * (1 + 0.07 * wave(x - z, seed + 22, 1.6) * np.array((1, 0.2, -1.2)))
        wet = smooth(0.25, 0.75, wave(x + 0.12 * wave(z, seed + 24, 0.8), seed + 23, 0.55)) * (0.35 + 0.65 * smooth(rim - 5, rim, z))
        c = c * (1 - 0.52 * wet)
        green = smooth(0.15, 0.7, 0.8 * wave(x + 0.8 * z, seed + 25, 0.8) + 0.45 * wet + 0.25 * (u > 0.5) - 0.12) * 0.72
        c = c + (self.moss * 0.85 - c) * green
        soil = smooth(rim - 0.65 - 0.25 * wave(x, seed + 26, 0.6), rim - 0.15, z) * 0.85
        return c + (self.earth * 0.9 - c) * soil

    def skin(self, p, uv, sees, colour, steps):
        """The grid as a shape. Below each bed is a sharp edge, elsewhere it is round."""
        n, rows = p.shape[:2]
        flat = np.cross(np.roll(p, -1, 0)[:-1, :-1] - p[:-1, :-1], p[:-1, 1:] - p[:-1, :-1]) + np.cross(p[1:, 1:] - p[:-1, 1:], p[1:, 1:] - p[1:, :-1])
        around = np.zeros((n, rows, 3))
        for i in (0, 1):
            for j in (0, 1):
                around[i : n - 1 + i, j : rows - 1 + j] += flat
        corner, t, at = [], [], 0
        for r in range(rows - 1):
            low, high = p[:, r], p[:, r + 1]
            here = np.linalg.norm(high - low, axis=1)
            if here.max() < 0.02:
                continue
            strip = np.zeros((n, 3))
            strip[:-1] += flat[:, r]
            strip[1:] += flat[:, r]
            for row in (r, r + 1):
                sharp = 0.75 if r % steps == 0 or row % steps in (0, 1) else 0.35
                normal = unit(unit(around[:, row]) * (1 - sharp) + unit(strip) * sharp)
                corner.append(shape(p[:, row], uv[:, row], normal, sees[:, row, None], colour[:, row], self.rock, 1, np.zeros((0, 3)))[0])
            for i in range(n - 1):
                a, b, c, d = at + i, at + i + 1, at + n + i + 1, at + n + i
                if here[i] + here[i + 1] > 0.02:
                    t += [[a, b, c]] if here[i] < 0.01 else [[a, b, c], [a, c, d]] if here[i + 1] > 0.01 else [[a, b, d]]
            at += 2 * n
        c = np.concatenate(corner)
        c[:, 3:5] -= np.floor(c[:, 3:5].min(0))
        return c, np.array(t)

    def turf(self, edge, seed, count):
        """The edge of the turf along the top, which also hides the rock's edge against the sky."""
        rng, out = np.random.default_rng(seed + 500), []
        left, top, right, bottom = TURF
        for row in range(count):
            x = np.linspace(-2.95, 2.95, 5)
            y, z = np.interp(x, edge[:, 0], edge[:, 1]), np.interp(x, edge[:, 0], edge[:, 2])
            high, shift, back = rng.uniform(0.85, 1.15), rng.integers(0, 2) * 0.5, 0.42 * row
            for i in range(4):
                # Half of the picture is on each part, and the next part goes on with it.
                begin = ((i * 0.5 + shift) % 1) * (right - left) + left
                end = begin + 0.5 * (right - left)
                p, uv, n = [], [], []
                for share, up, off in ((0.0, -0.34, -0.17), (0.40, 0.03, -0.09), (1.0, 0.60, 0.07)):
                    for j, u in ((i, begin), (i + 1, end)):
                        p.append((x[j], y[j] + off + back, z[j] + 0.10 + up * high + 0.05 * row))
                        uv.append((np.clip(u, left + 0.002, right - 0.002), bottom - 0.004 + (top - bottom + 0.008) * share))
                        n.append((0, -0.5, 0.75))
                out.append(shape(p, uv, unit(np.array(n)), [[0.6], [0.6], [0.75], [0.75], [0.95], [0.95]], np.ones(3) * rng.uniform(4.2, 5.2), self.thin, 0, [[0, 1, 3], [0, 3, 2], [2, 3, 5], [2, 5, 4]]))
        return out

    def hanging(self, p, seed):
        """Roots that come out below the turf and lie on the rock, as a strip with their picture."""
        rng = np.random.default_rng(seed)
        middle, wide = rng.uniform(-1.6, 1.6), rng.uniform(1.0, 1.7)
        x_of = p[:, 0, 0]
        columns = [middle + wide * q for q in (-0.5, 0, 0.5)]
        lines = []
        for x in columns:
            i = np.clip(np.searchsorted(x_of, x) - 1, 0, len(x_of) - 2)
            s = np.clip((x - x_of[i]) / (x_of[i + 1] - x_of[i]), 0, 1)
            line = (p[i] * (1 - s) + p[i + 1] * s)[:-4][::-1]
            far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))]
            lines.append((line, far + np.arange(len(far)) * 1e-7))
        long = min(rng.uniform(1.2, 3.0), min(far[-1] for _, far in lines) * 0.75)
        if long < 0.7:
            return []
        out, uv, left, right = [], [], ROOTS[0], ROOTS[2]
        steps = np.linspace(-0.05, long, 7)
        for step in steps:
            for q, (line, far) in zip((0, 0.5, 1), lines):
                # Over the ledges, and not into each hollow below them.
                spots = np.array([[np.interp(max(step + by, 0), far, line[:, j]) for j in range(3)] for by in (-0.25, 0, 0.25)])
                spot = spots.mean(0)
                out.append((spot[0], min(spot[1], spots[:, 1].mean()) - 0.10 - 0.05 * np.sin(q * 3.14), spot[2] + 0.05))
                uv.append((left + 0.004 + (right - left - 0.008) * q, 0.004 + (ROOTS[3] - 0.01) * max(step, 0) / long))
        t = [f for r in range(6) for c in range(2) for f in ((3 * r + c, 3 * r + 3 + c, 3 * r + 4 + c), (3 * r + c, 3 * r + 4 + c, 3 * r + 1 + c))]
        return [shape(out, uv, unit(np.array((0, -0.8, 0.5))), 0.7, np.ones(3) * 5 * rng.uniform(0.8, 1.1), self.thin, 1, t)]

    def rock_face(self, number, bank):
        plan = self.plan(bank, number)
        return [self.face_of(plan, 17, (0, 0.12, 0.85), 2, 3), self.face_of(plan, 9, (0, 0.12, 0.85), 2, 3), self.face_of(plan, 5, (0, 0.2), 1, 2)]

    # ---- The net, which lies over the same piece

    def net(self, number, bank):
        plan, out = self.plan(bank, number), []
        for columns, steps in ((7, 12), (5, 7), (3, 4)):
            x_all, lines = np.linspace(-2.2, 2.2, columns), []
            for x in x_all:
                b, z_land, rim = self.column(plan, x)
                z = np.linspace(rim - 0.05, 0.25, steps)
                # It is tight, so it touches only what stands out the most.
                y = np.array([np.interp(one, z_land, b) for one in z]) - 0.72
                lines.append(np.column_stack([np.full(steps, x), np.maximum(y, 0.30), z + 0.36]))
            p = np.array(lines)
            parts = []
            for i in range(columns - 1):
                q = p[i : i + 2].transpose(1, 0, 2).reshape(-1, 3)
                far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(p[i], axis=0), axis=1))]
                # 2 m of net are half of the sheet, and only there it repeats.
                u = np.array([0.001, 0.499]) if columns == 3 else (np.array([i, i + 1]) * 4.4 / (columns - 1) / 4.4) % 1.0001 * 0.5
                if columns > 3 and u[1] < u[0]:
                    u[1] = 0.5
                uv = np.column_stack([np.tile(np.clip(u, 0.001, 0.499), steps), np.repeat(far / 4.4, 2)])
                t = [f for r in range(steps - 1) for f in ((2 * r, 2 * r + 2, 2 * r + 3), (2 * r, 2 * r + 3, 2 * r + 1))]
                parts.append(shape(q, uv, unit(np.array((0, -0.8, 0.6))), 0.85, np.ones(3) * 5, self.thin, 1, t))
            steel = self.k.colour("galvanised", 0.75)
            sides = 5 if columns == 7 else 3
            sheet = self.k.surface("steel_painted")
            for row in ((0, steps - 1) if columns > 3 else (0,)):
                for i in range(columns - 1):
                    parts += self.log(p[i, row], p[i + 1, row], 0.014, sides, sheet, None, steel)
            if columns > 3:
                # Plates that hold it to the rock.
                for i in range(1, columns, 2):
                    for r in (steps // 4, 2 * steps // 3):
                        x, y, z = p[i, r]
                        parts += self.box((x - 0.10, x + 0.10), (y - 0.03, y + 0.02), (z - 0.10, z + 0.10), sheet, self.k.colour("rust_old"), sees=0.8)
                        parts += self.box((x - 0.02, x + 0.02), (y - 0.10, y), (z - 0.02, z + 0.02), sheet, steel, sees=0.8)
            out.append(together(parts))
        return out

    # ---- Loose stone

    def stone(self, size, rough, seed, sides, rings, foot=0.0, moss=0.35, flat=0.0):
        """A block with worn edges: a ball that some planes cut."""
        rng = np.random.default_rng(seed)
        size = np.asarray(size, float)
        planes = unit(rng.normal(0, 1, (11, 3)) * (1, 1, 0.8 + flat))
        far = rng.uniform(0.62, 0.92, 11)
        v = [(0, 0, 1.0)]
        for r in range(1, rings):
            q = np.pi * r / rings
            v += [(np.sin(q) * np.cos(a), np.sin(q) * np.sin(a), np.cos(q)) for a in (np.arange(sides) + 0.5 * (r % 2)) / sides * 2 * np.pi]
        v = np.array([*v, (0, 0, -1.0)])
        reach = np.min(np.where(v @ planes.T > 0.05, far / np.maximum(v @ planes.T, 0.05), 9), 1)
        # From afar the same corners are where they are from near.
        ripple = 1 + rough * (np.sin(v @ planes[0] * 9) + np.sin(v @ planes[1] * 13 + 1)) / 2
        p = v * np.minimum(reach, 1.15)[:, None] * ripple[:, None] * size / 2
        t = [[0, 1 + i, 1 + (i + 1) % sides] for i in range(sides)]
        for r in range(rings - 2):
            for i in range(sides):
                a, b = 1 + r * sides + i, 1 + r * sides + (i + 1) % sides
                t += [[a, a + sides, b + sides], [a, b + sides, b]]
        last, a = len(v) - 1, 1 + (rings - 2) * sides
        t += [[last, a + (i + 1) % sides, a + i] for i in range(sides)]
        t = np.array(t)
        normal = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
        around = np.zeros_like(p)
        for i in range(3):
            np.add.at(around, t[:, i], normal)
        n = unit(around)
        p[:, 2] += size[2] * 0.38 + foot
        colour = self.stones[rng.integers(len(self.stones))] * rng.uniform(0.85, 1.1) * (1 + 0.12 * np.sin(v @ planes[2] * 5))[:, None]
        green = np.clip(n[:, 2:3] * 1.4 - 0.35, 0, 1) * moss * (0.5 + 0.5 * np.sin(v @ planes[3] * 4))[:, None]
        colour = colour + (self.moss - colour) * green
        uv = np.column_stack([np.arctan2(v[:, 1], v[:, 0]) / 6.283 * 2.6 * max(size[:2]) / WIDE, -p[:, 2] / WIDE - 0.2 * np.hypot(p[:, 0], p[:, 1]) / WIDE]) + rng.uniform(1, 2, 2)
        return shape(p, uv, n, np.clip(0.45 + 0.45 * p[:, 2:3] / max(p[:, 2].max(), 0.1) + 0.1 * n[:, 2:3], 0.3, 0.95), colour, self.rock, 1, t)

    def boulder(self, size, seed):
        return [self.stone(size, 0.05, seed, 13, 9), self.stone(size, 0.05, seed, 8, 5), self.stone(size, 0.0, seed, 6, 4)]

    def scree(self, seed, wide, deep, high, count):
        """What has fallen from the face, as a heap against it: it rises away from the track, and its large stones lie at the foot."""
        out = []
        for share, sides, rings in ((1.0, 6, 4), (0.45, 5, 3), (0.2, 4, 3)):
            rng = np.random.default_rng(seed)
            parts = [self.fan(seed, wide, deep, high)]
            for i in range(count):
                x, y = rng.uniform(-0.47, 0.47) * wide, deep * rng.beta(1.1, 1.3)
                size = rng.uniform(0.10, 0.24) + 0.34 * rng.random() ** 3 * (1 - y / deep)
                size = size * np.array((rng.uniform(0.9, 1.5), rng.uniform(0.8, 1.2), rng.uniform(0.5, 0.85)))
                up = high * (y / deep) * (1 - (2 * x / wide) ** 2) - 0.05
                if i >= count * share and max(size) < 0.42:
                    continue
                c, t = self.stone(size * (1.2 if share < 1 else 1), 0.03, seed * 100 + i, sides, rings, moss=0.12)
                c[:, :3] += (x, y, up)
                parts.append((c, t))
            out.append(together(parts))
        return out

    def fan(self, seed, wide, deep, high):
        p, uv, sees = [], [], []
        for y in np.linspace(-0.12, 1.15, 5):
            for x in np.linspace(-0.55, 0.55, 7):
                z = high * y * (1 - (1.95 * x) ** 2) + 0.05 * np.sin(9 * x + 7 * y + seed) - 0.10 * (abs(x) > 0.5 or y < 0)
                p.append((x * wide, y * deep, z)), uv.append((x * wide / WIDE * 1.7 + 1, y * deep / WIDE * 2.2 + 1)), sees.append([0.6 + 0.2 * max(y, 0)])
        t = [f for r in range(4) for i in range(6) for f in ((7 * r + i, 7 * r + i + 1, 7 * r + i + 8), (7 * r + i, 7 * r + i + 8, 7 * r + i + 7))]
        return shape(p, uv, unit(np.array((0, -high, deep))), sees, (self.earth + self.stones[2]) / 2, self.rock, 1, t)

    def ledge(self, seed, wide, high):
        """Beds that come out of a meadow: flat blocks beside and above each other, each a little further back."""
        out = []
        for sides, rings in ((11, 6), (7, 4), (6, 3)):
            rng, parts = np.random.default_rng(seed), []
            for level in range(2):
                x = -wide / 2 * (1 - 0.18 * level)
                while x < wide / 2 * (1 - 0.18 * level) - 0.4:
                    long = rng.uniform(0.9, 1.9)
                    thick = high * rng.uniform(0.62, 0.85)
                    c, t = self.stone((long * 1.45, rng.uniform(1.3, 1.9), thick * 1.5), 0.04, seed * 50 + len(parts), sides, rings, moss=0.6, flat=1.6)
                    c[:, :3] += (x + long / 2, 0.45 * level + rng.uniform(-0.15, 0.15), high * 0.42 * level - 0.30 - 0.25 * abs(2 * x / wide))
                    parts.append((c, t))
                    x += long * 0.9
            out.append(together(parts))
        return out


def make(k):
    k.dice(61)
    r, kinds = Rock(k), {}
    for number, bank in enumerate(banks()):
        kinds[f"face_{number:02}"] = r.rock_face(number, bank)
        kinds[f"net_{number:02}"] = r.net(number, bank)
    for letter, size, seed in (("a", (1.5, 1.2, 1.1), 1), ("b", (1.0, 0.9, 0.65), 2), ("c", (2.3, 1.7, 1.5), 3), ("d", (0.6, 0.5, 0.42), 4)):
        kinds["boulder_" + letter] = r.boulder(size, seed)
    for letter, wide, deep, high in (("a", 3.6, 1.5, 1.35), ("b", 2.6, 1.2, 1.0), ("c", 4.4, 1.7, 1.6)):
        kinds["scree_" + letter] = r.scree(ord(letter), wide, deep, high, int(wide * 9))
    for letter, wide, high in (("a", 5.0, 0.95), ("b", 3.4, 0.7), ("c", 6.2, 1.15)):
        kinds["ledge_" + letter] = r.ledge(ord(letter), wide, high)
    return kinds
