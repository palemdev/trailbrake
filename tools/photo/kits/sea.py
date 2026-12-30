"""The quay from the sea's side: its wall of old stone with the weed that the tide leaves, coping stones, stairs, ladders and fenders.

x goes along the quay and -y out to sea. `wall_*` and `weed_*` have their foot at the level of the sea, since the land's height differs along
the quay. All else has it at the top of the track's own edge, which is `EDGE` wide and stays below it.
"""
import numpy as np

from lib.shapes import shape, together, unit
from lib.solids import Solids

LONG = 12.0  # m of the quay in one piece
EDGE = 0.9
# Heights of walls above the sea in m, one for each 25 cm. The coping covers where one ends.
HEIGHTS = (1.45, 1.68, 1.91, 2.14)
DEEP = -0.9
RISE, TREAD, WIDE = 0.17, 0.30, 1.35  # of a stair
SURF = 10.0  # m of the beach in one piece of foam
SHALLOW, FALL = 7.1, 0.226  # so far out the sand of kits/beach.py meets the water, and so steep it is there


class Quay(Solids):
    def __init__(self, k):
        super().__init__(k)
        self.stone, self.granite, self.weed, self.tread = (k.surface(name) for name in ("stone_blocks", "stone_granite", "weed", "stone_steps"))
        self.wood, self.rust = k.surface("timber_beam"), k.surface("rust")

    def sheeted(self, x, rows, y, sheet, wide, colours, sees):
        """An upright face that looks out to sea: a grid of `x` by `rows`, whose heights, depths and colours differ from corner to corner."""
        n, m = len(x), len(rows)
        z = np.array([np.broadcast_to(row, n) for row in rows], float)
        out = np.array([np.broadcast_to(one, n) for one in y], float)
        at = np.stack([np.broadcast_to(x, (m, n)), out, z], -1)
        uv = np.stack([(at[..., 0] + LONG / 2) / wide, (4.0 - at[..., 2]) / wide], -1)
        # Leaning back where it gets thinner to the top.
        down, along = np.gradient(at, axis=0), np.gradient(at, axis=1)
        normal = unit(np.cross(along, down))
        triangles = [t for j in range(m - 1) for i in range(n - 1) for a in [j * n + i] for t in ([a, a + 1, a + n + 1], [a, a + n + 1, a + n])]
        grid = lambda one, w: np.broadcast_to(one, (m, n, w)).reshape(-1, w)
        return shape(at.reshape(-1, 3), uv.reshape(-1, 2), normal.reshape(-1, 3), np.repeat(sees, n)[:, None], grid(colours, 3), sheet, 1, triangles)

    def wall(self, high, seed, fine):
        rng = np.random.default_rng(seed)
        x = np.linspace(-LONG / 2, LONG / 2, 13)
        # Rain has washed some stones paler than others. Both ends are the same, so that pieces fit.
        dirt = rng.uniform(0.80, 1.18, (4, 13, 1))
        dirt[:, [0, -1]] = 1.0
        rows = [0.0, 0.5, 0.95, high]
        colours = np.array([self.k.colour("granite_wet", 0.75), self.k.colour("granite_wet", 1.1), self.k.colour("stone_dressed", 0.60), self.k.colour("stone_dressed", 0.78)])[:, None] * dirt
        at = slice(None) if fine else slice(None, None, 3)
        return [self.sheeted(x[at], rows, [-0.05] * 4, self.stone, 2.0, colours[:, at], [0.35, 0.55, 0.75, 0.70])]

    def fringe(self, seed, fine):
        """The weed up to where the tide gets to. What hangs over is thicker."""
        rng = np.random.default_rng(seed)
        n = 49
        x = np.linspace(-LONG / 2, LONG / 2, n)
        wave = np.convolve(np.pad(rng.standard_normal(n), 3, "wrap"), [0.2, 0.6, 1.0, 0.6, 0.2], "same")[3:-3]
        top = 0.42 + 0.055 * wave + 0.05 * rng.standard_normal(n)
        top[[0, -1]] = 0.42
        top = np.clip(top, 0.26, 0.62)
        thick = 0.10 + 0.03 * rng.standard_normal(n)
        thick[[0, -1]] = 0.10
        step = slice(None) if fine else slice(None, None, 6)
        dirt = rng.uniform(0.75, 1.25, (4, n, 1))
        dirt[:, [0, -1]] = 1.0
        colours = np.array([self.k.colour("wrack", 0.7), self.k.colour("wrack"), self.k.colour("algae", 1.1), self.k.colour("algae", 0.8)])[:, None] * dirt
        out = [self.sheeted(x[step], [DEEP, 0.10, 0.6 * top[step], top[step]], [-0.10, -0.06 - thick[step], -0.04 - thick[step], -0.045], self.weed, 1.2, colours[:, step], [0.3, 0.5, 0.7, 0.8])]
        if fine:
            # Tufts that hang to the water.
            for at in rng.uniform(-LONG / 2 + 0.2, LONG / 2 - 0.2, 34):
                high, wide, lean = rng.uniform(0.22, 0.42), rng.uniform(0.07, 0.16), rng.uniform(-0.05, 0.05)
                foot = -0.02
                out.append(self.face([(at + lean - 0.3 * wide, -0.24, foot), (at + lean + 0.3 * wide, -0.24, foot), (at + wide, -0.09, high), (at - wide, -0.09, high)],
                                     self.weed, np.array(self.k.colour("wrack")) * rng.uniform(0.8, 1.7), sees=0.7))
        return out

    def coping(self, long, seed, fine):
        """Stones of different lengths, each laid a little differently, with worn edges to the sea."""
        rng = np.random.default_rng(seed)
        cuts = np.cumsum(rng.uniform(1.15, 1.75, 20))
        cuts = np.concatenate([[0], cuts[cuts < long - 0.8], [long]]) - long / 2
        out, gap, worn = [], 0.012 if fine else 0.0, 0.05
        for a, b in zip(cuts, cuts[1:]):
            colour = np.array(self.k.colour("stone_granite")) * rng.uniform(0.95, 1.4)
            top, front = 0.045 + rng.uniform(-0.008, 0.012), -0.11 + rng.uniform(-0.012, 0.012)
            a, b = a + gap, b - gap
            y = front, EDGE + 0.06
            out.append(self.face([(a, y[0] + worn, top), (b, y[0] + worn, top), (b, y[1], top), (a, y[1], top)], self.granite, colour, sees=0.96))
            out.append(self.face([(a, y[0], top - worn), (b, y[0], top - worn), (b, y[0] + worn, top), (a, y[0] + worn, top)], self.granite, colour * 1.1, sees=0.92))
            out.append(self.face([(a, y[0], -0.33), (b, y[0], -0.33), (b, y[0], top - worn), (a, y[0], top - worn)], self.granite, colour * 0.85, sees=0.7))
            out.append(self.face([(b, y[1], top - 0.3), (a, y[1], top - 0.3), (a, y[1], top), (b, y[1], top)], self.granite, colour, sees=0.8))
            if fine:
                out.append(self.face([(a, -0.04, -0.33), (b, -0.04, -0.33), (b, y[0], -0.33), (a, y[0], -0.33)], self.granite, colour * 0.6, sees=0.3))
                for x, turn in ((a, -1), (b, 1)):
                    side = [(x, y[1], top - 0.3), (x, y[0], -0.3), (x, y[0], top - worn), (x, y[0] + worn, top), (x, y[1], top)]
                    out.append(self.face(side if turn < 0 else side[::-1], self.granite, colour * 0.6, sees=0.35))
        return out

    def stairs(self, fine):
        """Along the wall down into the water, from a landing at the left, for a quay about 1.55 m above the sea."""
        rng, out = np.random.default_rng(31), []
        low, count = -2.5, 13
        y = -WIDE, -0.02
        dry, wet = np.array(self.k.colour("stone_steps", 1.35)), np.array(self.k.colour("algae", 1.5))
        steps = [(-1.4, 0.0, 0.03)] + [(i * TREAD, (i + 1) * TREAD, -(i + 1) * RISE) for i in range(count)]
        for i, (a, b, z) in enumerate(steps):
            damp = np.clip((-z - 0.85) / 0.45, 0, 1)
            colour = (dry * (1 - damp) + wet * damp) * rng.uniform(0.88, 1.12)
            lip = 0.02 if fine and i else 0.0
            sheet = self.weed if damp >= 1 else self.tread
            out.append(self.face([(a, y[0] - lip, z), (b + lip, y[0] - lip, z), (b + lip, y[1], z), (a, y[1], z)], sheet, colour, sees=0.9))
            out.append(self.face([(b + lip, y[0], z - RISE), (b + lip, y[1], z - RISE), (b + lip, y[1], z), (b + lip, y[0], z)], sheet, colour * 0.8, sees=0.6))
            middle = max(low, -1.12)
            if z > middle:
                out.append(self.face([(a, y[0], middle), (b, y[0], middle), (b, y[0], z), (a, y[0], z)], self.stone, dry * 0.75, 2.0, sees=0.65))
            out.append(self.face([(a, y[0] - 0.01, low), (b, y[0] - 0.01, low), (b, y[0] - 0.01, min(z, middle)), (a, y[0] - 0.01, min(z, middle))], self.weed, wet * 0.8, sees=0.45))
        for z, top, sheet, colour in ((-1.12, 0.03, self.stone, dry * 0.75), (low, -1.12, self.weed, wet * 0.8)):
            out.append(self.face([(-1.4, y[1], z), (-1.4, y[0], z), (-1.4, y[0], top), (-1.4, y[1], top)], sheet, colour, sees=0.6))
        if fine:
            # A rope along the wall in iron eyes would be too fine to be seen; a rail of iron isn't.
            iron = self.k.colour("rust_old")
            for i in range(0, count, 3):
                x, z = (i + 0.5) * TREAD, -(i + 1) * RISE
                out += self.beam((x, y[0] + 0.08, z), (x, y[0] + 0.08, z + 0.92), 0.045, self.rust, iron)
        rail = self.k.colour("rust_old")
        out += self.beam((0.15, y[0] + 0.08, 0.75), (0.15 + 12 * TREAD, y[0] + 0.08, 0.75 - 12 * RISE), 0.05, self.rust, rail)
        return out

    def ladder(self, fine):
        iron, green = np.array(self.k.colour("rust_old", 1.1)), np.array(self.k.colour("algae", 1.3))
        out, y, half, thick = [], -0.24, 0.21, 0.05
        for x in (-half, half):
            out += self.beam((x, y, -1.15), (x, y, 0.42 if fine else 0.05), thick, self.rust, iron)
            out += self.beam((x, y, -2.4), (x, y, -1.15), thick, self.weed, green)
            if fine:
                # Its ends bend over the edge, where one holds on.
                for a, b in (((x, y, 0.40), (x, y + 0.16, 0.52)), ((x, y + 0.16, 0.52), (x, y + 0.42, 0.46)), ((x, y + 0.42, 0.46), (x, y + 0.46, 0.02))):
                    out += self.beam(a, b, thick, self.rust, iron)
                for z in (-0.5, -1.0):
                    out += self.beam((x, y, z), (x, -0.03, z), thick, self.rust, iron)
        for z in np.arange(-0.12, -2.1, -0.28 if fine else -0.56):
            out += self.beam((-half, y, z), (half, y, z), 0.035 if fine else 0.05, self.rust if z > -1.15 else self.weed, iron if z > -1.15 else green)
        return out

    def fender(self, seed, fine):
        """Two piles before the wall, against which boats lie, bolted to a beam."""
        rng, out = np.random.default_rng(seed), []
        dry, wet = np.array(self.k.colour("timber_beam", 0.75)), np.array(self.k.colour("wrack"))
        for x in (-0.95, 0.95):
            lean, top = rng.uniform(-0.04, 0.04), rng.uniform(-0.05, 0.16)
            colour, half = dry * rng.uniform(0.85, 1.15), 0.14
            out += self.box((x - half + lean, x + half + lean), (-0.44, -0.16), (-1.15, top), self.wood, colour, sees=0.75)
            out += self.box((x - half - 0.02, x + half + 0.02), (-0.47, -0.14), (-2.5, -1.12), self.weed, wet, sees=0.55)
        out += self.box((-1.3, 1.3), (-0.18, -0.05), (-0.75, -0.50), self.wood, dry * 0.8, sees=0.55)
        if fine:
            for x in (-0.95, 0.95):
                out += self.box((x - 0.045, x + 0.045), (-0.47, -0.44), (-0.67, -0.58), self.rust, self.k.colour("rust_dark"), sees=0.7)
        return out

    def ring(self, fine):
        """Of iron, on the wall's face."""
        out, iron = [], self.k.colour("rust_dark", 1.2)
        q = np.linspace(0, 2 * np.pi, 11)
        at = [(0.13 * np.sin(a), -0.115 - 0.02 * np.cos(a), -0.62 - 0.13 + 0.13 * np.cos(a)) for a in q]
        for a, b in zip(at, at[1:]):
            out += self.beam(a, b, 0.03, self.rust, iron)
        out += self.box((-0.05, 0.05), (-0.13, -0.04), (-0.68, -0.58), self.rust, iron, sees=0.6)
        # Rust has run down from it.
        out.append(self.face([(-0.05, -0.056, -1.05), (0.03, -0.056, -1.05), (0.09, -0.056, -0.68), (-0.09, -0.056, -0.68)], self.rust, self.k.colour("rust_fresh", 0.8), sees=0.7))
        return out


def foam(k):
    """A sheet of foam that repeats along the beach. Its upper half is where a wave runs out on the sand, and the lower one a wave that breaks."""
    side = 1024
    rng = np.random.default_rng(17)

    def soft(size, seed):
        """Smooth noise around 0 that repeats at the edges."""
        fy, fx = np.meshgrid(np.fft.fftfreq(side) * side, np.fft.fftfreq(side) * side, indexing="ij")
        raw = np.fft.fft2(np.random.default_rng(seed).standard_normal((side, side)))
        out = np.real(np.fft.ifft2(raw * np.exp(-((fx * size) ** 2 + (fy * size) ** 2) / (2 * side ** 2) * 6)))
        return out / out.std()

    # Bubbles leave a net: what is about as far from two of these points as from the nearest.
    y, x = np.meshgrid((np.arange(side) + 0.5) / side, (np.arange(side) + 0.5) / side, indexing="ij")
    x, y = (x + 0.006 * soft(40, 1)) % 1, (y + 0.012 * soft(40, 2)) % 1
    cells = 30
    points = (np.stack(np.meshgrid(np.arange(cells), np.arange(cells), indexing="ij"), -1) + rng.uniform(0.05, 0.95, (cells, cells, 2)))
    cx, cy = np.floor(x * cells).astype(int), np.floor(y * cells).astype(int)
    near = np.full((2, side, side), 9.0)
    for i in (-1, 0, 1):
        for j in (-1, 0, 1):
            at = points[(cx + i) % cells, (cy + j) % cells]
            away = np.hypot(at[..., 0] - (cx + i) % cells + cx + i - x * cells, at[..., 1] - (cy + j) % cells + cy + j - y * cells)
            near = np.sort(np.concatenate([near, away[None]]), 0)[:2]
    net = near[1] - near[0]
    v = (np.arange(side)[:, None] + 0.5) / side
    line = np.arange(side) / side * 2 * np.pi
    wander = 0.030 * np.sin(2 * line + 1) + 0.018 * np.sin(5 * line) + 0.010 * np.sin(11 * line + 2)
    broad = soft(170, 5)
    # The wash: an edge at the sand, and behind it a net that gets thinner out to sea.
    edge = v - 0.09 - wander
    wash = np.where(edge < 0, -1.0, np.where(edge < 0.018 + 0.006 * broad, 1.0, 0.34 - 1.05 * edge + 0.10 * broad - net))
    # A breaker: thick in the middle, torn at both sides, and with gaps.
    middle = np.abs(v - 0.75 - 0.8 * wander)
    wave = 0.55 - 7.5 * middle + 0.28 * broad - 0.6 * net
    thick = np.where(v < 0.5, wash, wave)
    alpha = np.clip(0.5 + 3.5 * thick, 0, 1)
    alpha[504:520] = 0
    alpha[:6] = alpha[-6:] = 0
    light = np.clip(0.80 + 0.05 * soft(12, 7) - 0.10 * net, 0.5, 0.95)
    return k.add_sheet(np.stack([light * 0.97, light, light * 0.985], -1), alpha[..., None])


def strip(sheet, rows, colour):
    """Lying flat, from the sand out to sea: rows of how far out, how high, and where on the sheet."""
    place, uv = [], []
    for out, z, v in rows:
        place += [(SURF / 2, -out, z), (-SURF / 2, -out, z)]
        uv += [(0, v), (1, v)]
    t = [t for i in range(0, 2 * len(rows) - 2, 2) for t in ([i, i + 1, i + 3], [i, i + 3, i + 2])]
    return shape(place, uv, (0, 0, 1), 0.95, colour, sheet, 1, t)


def make(k):
    q, kinds = Quay(k), {}
    both = lambda draw, *rest: [together(draw(*rest, fine)) for fine in (True, False, False)]
    for i, high in enumerate(HEIGHTS):
        for name in "ab":
            kinds[f"wall_{i}{name}"] = both(q.wall, high, 40 + 2 * i + (name == "b"))
    for i in range(4):
        kinds[f"weed_{i}"] = both(q.fringe, 60 + i)
        kinds[f"coping_{i}"] = both(q.coping, LONG, 70 + i)
    kinds["coping_short"] = both(q.coping, 4.0, 80)
    kinds["stairs"], kinds["ladder"] = both(q.stairs), both(q.ladder)
    kinds["fender_a"], kinds["fender_b"] = both(q.fender, 90), both(q.fender, 91)
    white = foam(k)
    shown = (0.95, 0.95, 0.95)
    lift = 0.03
    kinds["wash"] = [strip(white, [(SHALLOW - 0.9, 0.9 * FALL + lift, 0.01), (SHALLOW, lift, 0.18), (SHALLOW + 1.6, lift, 0.49)], shown)] * 3
    kinds["breaker"] = [strip(white, [(0.55, 0.03, 0.62), (0.0, 0.11, 0.74), (-0.6, 0.02, 0.88)], shown)] * 3
    kinds["ring"] = [together(q.ring(True)), None, None]
    return kinds
