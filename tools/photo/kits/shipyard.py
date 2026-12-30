"""What a shipyard has in its yard: scaffold for the hull, plates, sections, propeller, anchors, chain, and the places where people weld.

Fronts look to -y. `level` is 0 from near, 1 from further away and 2 from afar. The last one is what one sees from the car, so
it is a real shape too. The first sheet has stripes, signs, chalk and panels, and the second one the stains on the ground.
"""
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, moved, shape, together, unit
from lib.solids import FOOT, Solids

# ---- Sheets

GLYPHS = {
    "A": "0E11111F111111", "B": "1E11111E11111E", "C": "0E11101010110E", "D": "1E11111111111E", "E": "1F10101E10101F", "F": "1F10101E101010",
    "G": "0E11101711110F", "H": "1111111F111111", "I": "0E04040404040E", "K": "11121418141211", "L": "1010101010101F", "M": "111B1515111111",
    "N": "11191513111111", "O": "0E11111111110E", "P": "1E11111E101010", "R": "1E11111E141211", "S": "0F10100E01011E", "T": "1F040404040404",
    "U": "1111111111110E", "W": "11111115151B11", "X": "11110A040A1111", "Z": "1F01020408101F", " ": "00000000000000", "0": "0E11131519110E",
    "1": "040C040404040E", "2": "0E11010204081F", "3": "1F02040201110E", "4": "02060A121F0202", "5": "1F101E0101110E", "7": "1F010204080808",
}
# Parts of the first sheet, by their pixels: left, top, right, bottom.
AREAS = {
    "yellow": (0, 0, 1024, 64), "red": (0, 72, 1024, 136), "name": (0, 144, 768, 272), "helmet": (776, 144, 1016, 272), "keep": (0, 280, 384, 408), "load": (392, 280, 648, 344),
    "machine": (656, 280, 848, 472), "gauges": (856, 280, 1016, 344), "door": (0, 416, 160, 736), "window": (168, 480, 552, 672), "hole": (560, 480, 752, 608), "drum": (760, 480, 952, 672),
    "chalk_a": (0, 744, 512, 872), "chalk_b": (512, 744, 1024, 872), "chalk_c": (0, 880, 512, 1008), "grate": (560, 680, 800, 740), "plain": (900, 900, 1000, 1000),
}
STAINS = {"rust": (0, 0), "plates": (1, 0), "work": (0, 1), "oil": (1, 1)}  # each a quarter of the second sheet


class Paper:
    """A sheet to draw on, in light from 0 to 1, and which parts of it are there."""

    def __init__(self, solid=1.0):
        self.light, self.alpha = np.full((SIDE, SIDE, 3), 0.2), np.full((SIDE, SIDE), solid)
        self.y, self.x = np.mgrid[0:SIDE, 0:SIDE] + 0.5

    def lay(self, cover, colour):
        cover = np.clip(cover, 0, 1)[..., None]
        self.light = self.light * (1 - cover) + np.asarray(colour, float) * cover

    def box(self, x0, y0, x1, y1, soft=0.7):
        return np.clip(np.minimum(np.minimum(self.x - x0, x1 - self.x), np.minimum(self.y - y0, y1 - self.y)) / soft + 0.5, 0, 1)

    def disc(self, x, y, r, soft=0.7, flat=1.0):
        return np.clip((r - np.hypot(self.x - x, (self.y - y) / flat)) / soft + 0.5, 0, 1)

    def line(self, a, b, wide=1.5):
        (ax, ay), (bx, by) = a, b
        t = np.clip(((self.x - ax) * (bx - ax) + (self.y - ay) * (by - ay)) / max((bx - ax) ** 2 + (by - ay) ** 2, 1e-6), 0, 1)
        return np.clip(wide / 2 - np.hypot(self.x - ax - t * (bx - ax), self.y - ay - t * (by - ay)) + 0.5, 0, 1)

    def words(self, text, x0, y0, x1, y1):
        """As large as fits into a box, in its middle, with strokes that are a little round."""
        cell = min((x1 - x0) / (6 * len(text) - 1), (y1 - y0) / 7)
        left, top = (x0 + x1 - cell * (6 * len(text) - 1)) / 2, (y0 + y1 - cell * 7) / 2
        dots = np.zeros((9, 6 * len(text) + 1))
        for i, letter in enumerate(text):
            for r, row in enumerate(bytes.fromhex(GLYPHS[letter])):
                dots[r + 1, 6 * i + 1 : 6 * i + 6] = [row >> (4 - c) & 1 for c in range(5)]
        u, v = (self.x - left) / cell + 0.5, (self.y - top) / cell + 0.5
        i, j = np.clip(u.astype(int), 0, dots.shape[1] - 2), np.clip(v.astype(int), 0, 7)
        fu, fv = np.clip(u - i, 0, 1), np.clip(v - j, 0, 1)
        much = (dots[j, i] * (1 - fu) + dots[j, i + 1] * fu) * (1 - fv) + (dots[j + 1, i] * (1 - fu) + dots[j + 1, i + 1] * fu) * fv
        return np.clip((much - 0.45) * cell / 1.5 + 0.5, 0, 1) * self.box(x0, y0, x1, y1)

    def noise(self, rng, size):
        """From about -1 to 1, in bumps of this size in pixels."""
        n = int(SIDE / size) + 3
        raw = rng.standard_normal((n, n))
        fy, fx = self.y / size, self.x / size
        iy, ix = fy.astype(int), fx.astype(int)
        ease = lambda t: t * t * (3 - 2 * t)
        ty, tx = ease(fy - iy), ease(fx - ix)
        return (raw[iy, ix] * (1 - tx) + raw[iy, ix + 1] * tx) * (1 - ty) + (raw[iy + 1, ix] * (1 - tx) + raw[iy + 1, ix + 1] * tx) * ty


def painted(k):
    """Stripes, signs, chalk and panels, all worn."""
    p, rng, light = Paper(), k.rng, lambda name, times=1.0: np.array(k.colour(name, times)) * 0.2
    area = lambda name: AREAS[name]
    slant = lambda y0, step: ((p.x + (p.y - y0)) / step) % 1 < 0.5
    for name, one, other in (("yellow", light("steel_yellow", 0.9), light("iron", 0.8)), ("red", light("steel_red"), light("steel_white", 0.85))):
        x0, y0, x1, y1 = area(name)
        p.lay(p.box(x0, y0, x1, y1), np.where(slant(y0, 128)[..., None], one, other))
    x0, y0, x1, y1 = area("name")
    p.lay(p.box(x0, y0, x1, y1), light("steel_blue_pale", 0.8))
    p.lay(p.words("NORDSLIP WERFT", x0 + 40, y0 + 34, x1 - 40, y1 - 34), light("steel_white", 0.95))
    x0, y0, x1, y1 = area("helmet")
    p.lay(p.box(x0, y0, x1, y1), light("steel_white", 0.9))
    p.lay(p.disc(x0 + 62, y0 + 64, 50), light("plastic_blue"))
    p.lay(p.disc(x0 + 62, y0 + 60, 25) * (p.y < y0 + 66) + p.box(x0 + 30, y0 + 66, x0 + 94, y0 + 73) + p.disc(x0 + 62, y0 + 82, 16) * (p.y > y0 + 77), light("steel_white"))
    p.lay(p.words("HELM", x0 + 124, y0 + 24, x1 - 10, y0 + 60) + p.words("TRAGEN", x0 + 124, y0 + 72, x1 - 10, y0 + 104), light("iron"))
    x0, y0, x1, y1 = area("keep")
    p.lay(p.box(x0, y0, x1, y1), light("steel_yellow", 0.9))
    p.lay(p.words("SCHWEISSEN", x0 + 20, y0 + 20, x1 - 20, y0 + 62) + p.words("AUGEN SCHUTZ", x0 + 30, y0 + 76, x1 - 30, y0 + 108), light("iron"))
    x0, y0, x1, y1 = area("load")
    p.lay(p.box(x0, y0, x1, y1), light("steel_white", 0.9))
    p.lay(p.words("5000 KG", x0 + 14, y0 + 14, x1 - 14, y1 - 14), light("iron"))
    # The front of a welding machine: a grey panel with two dials, a slot for its fan and two sockets.
    x0, y0, x1, y1 = area("machine")
    p.lay(p.box(x0, y0, x1, y1), light("steel_graphite"))
    p.lay(p.box(x0 + 14, y0 + 12, x1 - 14, y0 + 92), light("steel_grey"))
    for at in (50, 118):
        p.lay(p.disc(x0 + at, y0 + 50, 24), light("iron"))
        p.lay(p.disc(x0 + at, y0 + 50, 17), light("steel_white", 0.8))
        p.lay(p.line((x0 + at, y0 + 56), (x0 + at + 8, y0 + 37), 2.5), light("iron"))
    for i in range(6):
        p.lay(p.box(x0 + 20, y0 + 104 + 9 * i, x1 - 20, y0 + 108 + 9 * i), light("soot"))
    for at in (45, 145):
        p.lay(p.disc(x0 + at, y1 - 17, 11), light("soot"))
    x0, y0, x1, y1 = area("gauges")
    p.lay(p.box(x0, y0, x1, y1), light("copper_young"))
    for at in (36, 118):
        p.lay(p.disc(x0 + at, y0 + 32, 26), light("iron"))
        p.lay(p.disc(x0 + at, y0 + 32, 21), light("steel_white"))
    # Of the yard's workshop containers: a steel door, and a window with a blind.
    x0, y0, x1, y1 = area("door")
    p.lay(p.box(x0, y0, x1, y1), light("steel_graphite"))
    p.lay(p.box(x0 + 8, y0 + 8, x1 - 8, y1 - 4), light("steel_grey", 0.8))
    p.lay(p.box(x0 + 45, y0 + 40, x1 - 45, y0 + 120), light("glass_dark"))
    p.lay(p.box(x0 + 128, y0 + 165, x0 + 146, y0 + 173), light("iron"))
    p.lay(p.box(x0 + 20, y0 + 250, x1 - 20, y1 - 16) * 0.35, light("mud"))
    x0, y0, x1, y1 = area("window")
    p.lay(p.box(x0, y0, x1, y1), light("steel_white", 0.75))
    p.lay(p.box(x0 + 12, y0 + 12, x1 - 12, y1 - 12), light("glass_dark"))
    p.lay(p.box(x0 + 12, y0 + 12, x0 + 185, y0 + 80) * (0.55 + 0.45 * ((p.y - y0) % 9 < 6)), light("canvas", 0.55))
    p.lay(p.box(x0 + 186, y0, x0 + 198, y1), light("steel_white", 0.75))
    # A hole in a ship's frame, with light on its lower edge.
    x0, y0, x1, y1 = area("hole")
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    p.lay(p.box(x0, y0, x1, y1), light("steel_oxide"))
    oval = lambda more: np.clip((1 - np.hypot(np.maximum(np.abs(p.x - cx) - 34, 0) / (48 + more), (p.y - cy) / (48 + more))) * 40, 0, 1)
    p.lay(oval(5), light("steel_oxide", 1.5))
    p.lay(oval(0), light("soot", 0.8))
    # The end of a drum with cable.
    x0, y0, x1, y1 = area("drum")
    cx, cy = (x0 + x1) / 2, (y0 + y1) / 2
    p.lay(p.box(x0, y0, x1, y1), light("planks_grey"))
    for i in range(1, 7):
        p.lay(p.box(x0, y0 + 32 * i - 1.2, x1, y0 + 32 * i + 1.2), light("soot"))
    for i in range(8):
        p.lay(p.disc(cx + 62 * np.cos(i * np.pi / 4), cy + 62 * np.sin(i * np.pi / 4), 5), light("rust_dark"))
    p.lay(p.disc(cx, cy, 14), light("soot"))
    # Chalk on steel. Only the strokes are there, and they aren't whole.
    broken = np.clip(0.75 + 0.9 * p.noise(rng, 5), 0, 1)
    for name, text in (("chalk_a", "S 12 B"), ("chalk_b", "NR 2417"), ("chalk_c", "BB 3 OK")):
        x0, y0, x1, y1 = area(name)
        near = p.box(x0, y0, x1, y1, 0.1)
        strokes = p.words(text, x0 + 20, y0 + 20, x1 - 60, y1 - 30) + p.line((x0 + 14, y1 - 14), (x1 - 40, y1 - 22), 4)
        p.lay(near, light("steel_white"))
        p.alpha = np.where(near > 0.5, strokes * broken, p.alpha)
    x0, y0, x1, y1 = area("grate")
    p.lay(p.box(x0, y0, x1, y1), light("galvanised", 0.8))
    p.lay(p.box(x0, y0, x1, y1) * ((p.x - x0) % 12 < 7) * ((p.y - y0) % 20 < 14), light("soot", 1.4))
    # Rust at the edges of paint, dust everywhere.
    solid = p.box(0, 0, SIDE, 742)
    solid = solid * (1 - 0.9 * p.box(180, 492, 540, 660))
    p.lay(solid * np.clip(p.noise(rng, 14) * 0.8 + p.noise(rng, 4) * 0.6 - 1.25, 0, 0.85), light("rust_old"))
    p.lay(solid * np.clip(0.16 + 0.10 * p.noise(rng, 60) + 0.05 * p.noise(rng, 9), 0, 0.4), light("cobble"))
    return k.add_sheet(coded(np.clip(p.light, 0, 1)), np.clip(p.alpha, 0, 1)[..., None])


def stained(k):
    """What work leaves on the ground. The edges fray, since a sheet can only be there or not."""
    p, rng, light, half = Paper(0.0), k.rng, lambda name, times=1.0: np.array(k.colour(name, times)) * 0.2, SIDE // 2
    big, mid, small, dots = p.noise(rng, 90), p.noise(rng, 26), p.noise(rng, 7), p.noise(rng, 2.2)
    rough = 0.5 * big + 0.35 * mid + 0.2 * small
    x, y = (p.x % half) / half * 2 - 1, (p.y % half) / half * 2 - 1
    place = lambda name: (np.floor(p.x / half) == STAINS[name][0]) & (np.floor(p.y / half) == STAINS[name][1])
    ground = light("cobble", 0.9)

    def lay(mine, much, colour, edge=0.0):
        """`much` is about 1 in the middle and 0 at the edge. `edge` makes the rim darker, as where water has dried."""
        there = np.clip((much + 0.16 * dots + 0.05) * 4, 0, 1) * mine
        rim = np.exp(-((much - 0.18) / 0.10) ** 2) * edge
        tone = ground + (np.asarray(colour) - ground) * np.clip(0.35 + 0.55 * much + rim, 0, 1)[..., None]
        p.lay(there, tone * (1 + 0.10 * small + 0.08 * dots)[..., None])
        p.alpha = np.maximum(p.alpha, there)

    r = np.hypot(x, y)
    # Rusty water that ran together and dried, in several rounds.
    for cx, cy, size in ((-0.15, 0.1, 0.72), (0.42, -0.35, 0.42), (-0.45, -0.5, 0.30)):
        lay(place("rust"), 1 - np.hypot(x - cx, y - cy) / size + 0.42 * rough, light("rust_old", 1.25), 0.7)
    # Where stacks of plates have lain: their outline, and drips from the corners.
    for cx, cy, w, h in ((-0.1, -0.35, 0.66, 0.27), (0.05, 0.38, 0.74, 0.25)):
        away = np.maximum(np.abs(x - cx) - w, np.abs(y - cy) - h)
        lay(place("plates"), 0.62 - np.abs(away) / 0.10 + 0.75 * rough, light("rust_fresh", 0.9), 0.5)
        lay(place("plates") & (mid > 0.5), 0.45 - np.maximum(away, 0) / 0.05 + 0.3 * rough, light("rust_old", 1.4))
    # Below where people cut and weld: soot, grey dust from grinding, and drops.
    lay(place("work") & (r < 0.95), 0.85 - r / 0.62 + 0.40 * rough, light("iron", 1.5))
    lay(place("work"), 0.45 - np.hypot(x - 0.3, y + 0.2) / 0.5 + 0.35 * rough, light("rust_dark", 1.2))
    lay(place("work"), 0.62 * (p.noise(rng, 5) - 1.25) * (r < 0.9), light("soot"))
    # Oil below vehicles, and the ways of their wheels.
    for at in (-0.52, 0.52):
        lay(place("oil"), 0.55 - np.abs(x - at - 0.05 * np.sin(2.2 * y)) / 0.13 + 0.45 * rough - 0.55 * np.clip(np.abs(y) - 0.75, 0, 1) * 6, light("iron", 1.5))
    lay(place("oil"), 0.8 - np.hypot(x, (y - 0.1) * 0.8) / 0.32 + 0.35 * rough, light("soot", 1.6))
    edge = np.clip((1 - np.maximum(np.abs(x), np.abs(y))) * 40 - 1, 0, 1)
    return k.add_sheet(coded(np.clip(p.light, 0, 1)), (p.alpha * edge)[..., None])


# ---- Shapes

class Yard(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(21)
        self.steel, self.chipped, self.rust, self.box_steel = (k.surface(name) for name in ("steel_painted", "steel_chipped", "rust", "container"))
        self.wood, self.old_wood, self.beams = k.surface("planks_raw"), k.surface("planks_grey"), k.surface("timber_beam")
        self.cement, self.cloth, self.rubber, self.plastic, self.smooth = (k.surface(name) for name in ("concrete_stained", "cloth", "rubber_old", "plastic_worn", "steel_painted"))
        self.signs, self.stains = painted(k), stained(k)
        self.c = k.colour

    def some(self, name, low=0.85, high=1.12):
        """A colour that is a little different each time."""
        return self.c(name, self.k.rng.uniform(low, high))

    def bar(self, a, b, r, sides, sheet, colour, caps=False):
        """Round and smooth, with few sides."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        along = unit(b - a)
        side = unit(np.cross(along, (0, 0, 1.0) if abs(along[2]) < 0.9 else (1.0, 0, 0)))
        up = np.cross(side, along)
        q = np.arange(sides) / sides * 2 * np.pi + np.pi / 4
        out = np.cos(q)[:, None] * side + np.sin(q)[:, None] * up
        # Seen from outside, a side goes from i to the next, then along.
        t = [w for i in range(sides) for j in [(i + 1) % sides] for w in ([i, j, sides + j], [i, sides + j, sides + i])]
        c = np.concatenate([a + r * out, b + r * out])
        parts = [shape(c, np.zeros((2 * sides, 2)), np.concatenate([out, out]), np.clip(0.75 + 0.2 * np.concatenate([out, out])[:, 2:3], 0.3, 1), colour, sheet, 1, self.outward(c, t, np.concatenate([out, out])))]
        if caps:
            for centre, way in ((a, -along), (b, along)):
                ring = centre + r * out
                parts.append(shape(ring, np.zeros((sides, 2)), way, 0.8, colour, sheet, 1, self.outward(ring, [[0, i, i + 1] for i in range(1, sides - 1)], np.tile(way, (sides, 1)))))
        return parts

    @staticmethod
    def outward(c, t, n):
        """Turns each triangle so that it looks to where its normals point."""
        c, t = np.asarray(c, float), np.array(t, int)
        flat = np.cross(c[t[:, 1]] - c[t[:, 0]], c[t[:, 2]] - c[t[:, 0]])
        wrong = (flat * np.asarray(n)[t].sum(1)).sum(-1) < 0
        t[wrong] = t[wrong][:, [0, 2, 1]]
        return t

    def net(self, grid, sheet, colour, sees=0.8, closed=False, two=False):
        """A curved face through a grid of places, with smooth normals. Its order says which side is the outer one."""
        g = np.asarray(grid, float)
        rows, columns = g.shape[:2]
        c = g.reshape(-1, 3)
        last = columns if closed else columns - 1
        t = np.array([w for i in range(rows - 1) for j in range(last) for a, b in [(i * columns + j, i * columns + (j + 1) % columns)] for w in ([a, b, b + columns], [a, b + columns, a + columns])])
        flat = np.cross(c[t[:, 1]] - c[t[:, 0]], c[t[:, 2]] - c[t[:, 0]])
        n = np.zeros_like(c)
        for i in range(3):
            np.add.at(n, t[:, i], flat)
        out = [shape(c, np.zeros((len(c), 2)), unit(n), sees, colour, sheet, 1, t)]
        if two:
            # A little behind it, since the game draws both sides of a face.
            out.append(shape(c - 0.015 * unit(n), np.zeros((len(c), 2)), -unit(n), sees * 0.8, colour, sheet, 1, t[:, ::-1]))
        return out

    def lathe(self, centre, way, keys, sides, sheet, colour):
        """Round about `way`: keys are m along it and radius, from its foot to its tip."""
        way = unit(np.asarray(way, float))
        side = unit(np.cross(way, (0, 0, 1.0) if abs(way[2]) < 0.9 else (1.0, 0, 0)))
        up = np.cross(way, side)
        q = np.arange(sides) / sides * 2 * np.pi
        ring = np.cos(q)[:, None] * side + np.sin(q)[:, None] * up
        return self.net([np.asarray(centre) + way * at + max(r, 0.001) * ring for at, r in keys], sheet, colour, closed=True)

    def prism(self, a, b, profile, sheet, colour, up=(0, 0, 1.0), ends=True):
        """A profile, given counterclockwise as (across, up), drawn from a to b."""
        a, b, up = np.asarray(a, float), np.asarray(b, float), np.asarray(up, float)
        along = unit(b - a)
        # One that stands has its upper side to +y.
        up = np.array([0, 1.0, 0]) if abs(along @ up) > 0.95 else up
        side = unit(np.cross(up, along))
        up = np.cross(along, side)
        p = np.array([side * x + up * z for x, z in profile])
        n, out = len(p), []
        for i in range(n):
            j = (i + 1) % n
            out.append(self.face([a + p[j], b + p[j], b + p[i], a + p[i]], sheet, colour, sees=0.8))
        if ends:
            out += [self.face((a + p)[::-1], sheet, colour, sees=0.75), self.face(b + p, sheet, colour, sees=0.75)]
        return out

    def label(self, name, corner, right, up, out=0.006, light=1.0):
        """A part of the first sheet on a flat wall: its lower left corner, and its two sides."""
        x0, y0, x1, y1 = AREAS[name]
        corner, right, up = (np.asarray(v, float) for v in (corner, right, up))
        n = unit(np.cross(right, up))
        c = [corner + n * out, corner + right + n * out, corner + right + up + n * out, corner + up + n * out]
        uv = np.array([[x0 + 1, y1 - 1], [x1 - 1, y1 - 1], [x1 - 1, y0 + 1], [x0 + 1, y0 + 1]]) / SIDE
        return [shape(c, uv, n, 0.85, (light,) * 3, self.signs, 1, [[0, 1, 2], [0, 2, 3]])]

    def beam_i(self, a, b, high, wide, level, colour, sheet=None):
        """An I-beam that lies or stands: three plates from near, and a box from afar."""
        sheet, a, b = self.rust if sheet is None else sheet, np.asarray(a, float), np.asarray(b, float)
        if level == 2:
            return self.beam(a, b, (high + wide) / 2, sheet, colour)
        box = lambda x0, x1, z0, z1: self.prism(a, b, [(x0, z0), (x1, z0), (x1, z1), (x0, z1)], sheet, colour)
        t = 0.08 * high
        return box(-wide / 2, wide / 2, -high / 2, -high / 2 + t) + box(-t / 2, t / 2, -high / 2 + t, high / 2 - t) + box(-wide / 2, wide / 2, high / 2 - t, high / 2)

    # ---- At the hull

    def scaffold(self, level, kind="open"):
        """10.8 m of it, 14.6 m high and 1.5 m deep. Its front is what looks away from the ship."""
        out, zinc, sides = [], "galvanised", (6, 4, 3)[level]
        x, y, tall = np.linspace(-5.4, 5.4, 5), (-0.75, 0.75), 15.0
        thick = (0.026, 0.03, 0.042)[level]
        decks = np.arange(1, 8) * 2.0 + 0.1
        for i, at in enumerate(x):
            for side in y:
                top = tall + self.k.rng.uniform(-0.6, 0.3) if side < 0 else tall - 1.0
                out += self.bar((at, side, -0.4), (at, side, top), thick, sides, self.steel, self.some(zinc, 0.75, 1.1))
                if level == 0:
                    out += self.box((at - 0.3, at + 0.3), (side - 0.12, side + 0.12), (-0.3, 0.05), self.old_wood, self.some("planks_grey"))
            if level == 0:
                for z in decks:
                    out += self.bar((at, y[0] - 0.1, z - 0.12), (at, y[1] + 0.1, z - 0.12), thick, 4, self.steel, self.some(zinc))
        for number, z in enumerate(decks):
            # What people walk on, plank by plank from near. One field is open for the ladder.
            for bay in range(4):
                x0, x1 = x[bay] + 0.03, x[bay + 1] - 0.03
                boards = 5 if level == 0 else 1
                gap = 0.55 if level < 2 and bay == number % 2 * 3 else 0.0
                for i in range(boards):
                    wide = (1.42 - gap) / boards
                    c = -0.71 + gap + wide * i
                    lift = 0.0 if level else self.k.rng.uniform(0, 0.012)
                    out += self.box((x0, x1), (c, c + wide - (0.02 if boards > 1 else 0)), (z - 0.05, z + lift), self.old_wood, self.some("planks_grey", 0.7, 1.1), sees=0.7 if number < 6 else 0.9)
            if level < 2:
                out += self.box((x[0], x[-1]), (y[0] - 0.03, y[0]), (z, z + 0.16), self.wood, self.some("planks_raw"))
                out += self.bar((x[0], y[1], z - 0.12), (x[-1], y[1], z - 0.12), thick, sides, self.steel, self.some(zinc))
            for rail in ((-0.12, 0.5, 1.0) if level < 2 else (1.0,)):
                out += self.bar((x[0] - 0.15, y[0], z + rail), (x[-1] + 0.15, y[0], z + rail), thick, sides, self.steel, self.some(zinc))
            for end in (x[0], x[-1]) if level == 0 else ():
                out += self.bar((end, y[0], z + 1.0), (end, y[1], z + 1.0), thick, 4, self.steel, self.some(zinc))
            if level < 2:
                # Up from the deck below, to the other side each time.
                bay = number % 2 * 3
                a, b = np.array((x[bay] + 0.5, -0.45, z - 2.0)), np.array((x[bay + 1] - 0.5, -0.45, z + 0.8))
                for side in (-0.2, 0.2):
                    out += self.bar(a + (0, side, 0), b + (0, side, 0), 0.025, 4 - level, self.steel, self.some(zinc))
                for s in np.linspace(0.05, 0.95, 9) if level == 0 else ():
                    out += self.bar(a + (b - a) * s - (0, 0.2, 0), a + (b - a) * s + (0, 0.2, 0), 0.014, 3, self.steel, self.some(zinc))
        for number, z in enumerate(np.arange(0.1, 10, 4)):
            for bay in (0, 3) if level < 2 else (0,):
                a, b = (x[bay], x[bay + 1]) if (number + bay) % 2 else (x[bay + 1], x[bay])
                out += self.bar((a, y[0] - 0.05, z), (b, y[0] - 0.05, z + 4), thick, sides, self.steel, self.some(zinc))
        if kind == "sheeted":
            # Old tarpaulins keep the wind from who paints. They hang, so they aren't flat.
            for bay, z0, z1, paint in ((1, 8.1, 13.9, "tarpaulin"), (2, 6.1, 11.9, "canvas"), (3, 10.1, 13.9, "canvas")):
                n = (9, 5, 3)[level]
                s, v = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, (6, 4, 2)[level]))
                sag = 0.05 * np.sin(s * 19 + bay) * (1 - 0.5 * v) + 0.12 * np.sin(np.pi * s) * np.sin(np.pi * v)
                low = 0.10 * np.sin(s * 11 + 2 * bay) * (1 - v)
                out += self.net(np.stack([x[bay] + s * 2.7, y[0] - 0.09 - sag, z0 + low + (z1 - z0) * v], -1), self.cloth, self.some(paint, 0.8, 0.95), 0.85, two=True)
        if kind == "signs":
            out += self.label("name", (-3.6, y[0] - 0.1, 5.1), (7.2, 0, 0), (0, 0, 1.2)) + self.box((-3.65, 3.65), (y[0] - 0.09, y[0] - 0.05), (5.05, 6.35), self.steel, self.c("steel_blue_pale", 0.6))
            if level < 2:
                out += self.label("helmet", (-2.5, y[0] - 0.08, 1.3), (1.5, 0, 0), (0, 0, 0.8))
        return together(out)

    def keel(self, level):
        """Four blocks in a row, 6 m, that a ship's part lies on: concrete, then oak, then softer wood."""
        out = []
        for x in (-2.4, -0.8, 0.8, 2.4):
            q = self.k.rng.uniform(-0.05, 0.05)
            out += self.box((x - 0.42, x + 0.42), (-0.6, 0.6), (FOOT, 0.55), self.cement, self.some("concrete_old"), turn=q, about=(x, 0))
            if level == 2:
                out += self.box((x - 0.36, x + 0.36), (-0.58, 0.58), (0.55, 1.12), self.beams, self.some("timber_beam"), turn=q, about=(x, 0))
                continue
            for i in range(2):
                out += self.box((x - 0.37 + 0.38 * i, x - 0.02 + 0.38 * i), (-0.62, 0.62), (0.55, 0.84), self.beams, self.some("timber_beam"), turn=q, about=(x, 0))
            out += self.box((x - 0.34, x + 0.34), (-0.5, 0.5), (0.84, 1.12), self.beams, self.some("planks_raw", 0.6, 0.8), turn=-q, about=(x, 0))
        return together(out)

    def baulks(self, level):
        """Oak for the next ship, crosswise in a stack 1.7 m high."""
        out = []
        for row in range(6):
            count = 5 if level < 2 else 1
            z = 0.02 + 0.28 * row
            for i in range(count):
                a = -1.1 + 2.2 * (i + 0.5) / count
                half = 0.14 if count > 1 else 1.05
                end = 1.15 + (self.k.rng.uniform(-0.12, 0.12) if level < 2 else 0)
                span, across = (-end, end), (a - half, a + half)
                out += self.box(*((span, across) if row % 2 else (across, span)), (z, z + 0.27), self.beams, self.some("timber_beam", 0.75, 1.3), sees=0.45 + 0.09 * row)
        return together(out)

    # ---- Steel

    def plates(self, level, rows=9, long=6.0, wide=2.2):
        """Plates that lie on timbers, each a little otherwise than the one below."""
        out = []
        for x in (-2.2, 0.0, 2.2):
            out += self.box((x - 0.1, x + 0.1), (-wide / 2 - 0.1, wide / 2 + 0.1), (-0.3, 0.17), self.beams, self.some("timber_beam"))
        z, some = 0.17, (rows, 3, 1)[level]
        for i in range(some):
            thick = 0.075 * rows / some
            a, b, q = self.k.rng.uniform(-0.12, 0.12), self.k.rng.uniform(-0.05, 0.05), self.k.rng.uniform(-0.012, 0.012)
            shorter = self.k.rng.choice([0, 0, 0.35]) if level == 0 else 0
            paint = "steel_oxide" if self.k.rng.random() < 0.2 else "rust_old"
            out += self.box((-long / 2 + a + shorter, long / 2 + a), (-wide / 2 + b, wide / 2 + b), (z, z + thick - (0.018 if level == 0 else 0)), self.rust, self.some(paint, 0.8, 1.35), turn=q)
            z += thick
        if level < 2:
            out += self.label("chalk_a", (-2.4, -0.5, z - 0.01), (2.0, 0, 0), (0, 0.5, 0), 0.02)
            out += self.label("chalk_b", (0.6, -0.2, z - 0.01), (1.8, 0.1, 0), (0, 0.45, 0), 0.02)
        return together(out)

    def rack(self, level):
        """Plates that stand on edge between posts, like records, 3 m high and 6.6 m long. The front one looks to the track."""
        out, yellow = [], self.c("steel_yellow", 0.62)
        for x in (-2.7, 0.0, 2.7):
            for z in (0.1,):
                out += self.box((x - 0.12, x + 0.12), (-1.35, 1.35), (-0.3, 0.24), self.chipped, yellow)
            for y in (-1.25, 0.0, 1.25):
                tall = self.k.rng.uniform(2.9, 2.95)
                out += self.beam_i((x, y, 0.2), (x, y, tall), 0.16, 0.14, level, yellow, self.chipped) if level == 0 else self.beam((x, y, 0.2), (x, y, tall), 0.14, self.chipped, yellow)
        ys = {0: [-1.08, -0.92, -0.78, -0.55, -0.4, -0.2, 0.2, 0.34, 0.6, 0.85, 1.05], 1: [-1.05, -0.6, -0.25, 0.3, 0.7, 1.02], 2: [-1.05, -0.4, 0.4, 1.02]}[level]
        for i, y in enumerate(ys):
            rng = self.k.rng
            long, high, lean, at = (rng.uniform(5.2, 6.6), rng.uniform(1.9, 2.75), rng.uniform(-0.07, 0.07), rng.uniform(-0.3, 0.3)) if 0 < i < len(ys) - 1 else (6.3, 2.35, 0.03, 0.1)
            paint = self.some(("rust_old", "steel_oxide", "rust_old", "steel_grey")[i % 4], 0.8, 1.2)
            sheet = self.rust if i % 4 != 3 else self.chipped
            x0, x1, z0, z1, t = at - long / 2, at + long / 2, 0.24, 0.24 + high, 0.02
            a, b, c, d = (x0, y - t, z0), (x1, y - t, z0), (x1, y - t + lean, z1), (x0, y - t + lean, z1)
            back = [(p[0], p[1] + 2 * t, p[2]) for p in (a, b, c, d)]
            out += [self.face([a, b, c, d], sheet, paint, sees=[[0.45], [0.45], [0.85], [0.85]]), self.face([back[1], back[0], back[3], back[2]], sheet, paint, sees=[[0.45], [0.45], [0.85], [0.85]])]
            out += [self.face([d, c, back[2], back[3]], sheet, paint, sees=0.95), self.face([b, back[1], back[2], c], sheet, paint, sees=0.7), self.face([back[0], a, d, back[3]], sheet, paint, sees=0.7)]
            if i == 0 and level < 2:
                out += self.label("chalk_c", (-2.3, y - t, 1.3), (1.9, 0, 0), (0, 0.012, 0.5), 0.012)
        out += self.label("load", (-0.4, -1.36, 2.55), (0.8, 0, 0), (0, 0, 0.2)) if level < 2 else []
        return together(out)

    def sections(self, level):
        """Beams, angles and pipes on the arms of a rack, 3.3 m high and 6 m long, with their long side to the track."""
        out, blue = [], self.c("steel_blue_pale", 0.7)
        for x in (-2.0, 0.0, 2.0):
            out += self.beam_i((x, 0, -0.2), (x, 0, 3.3), 0.26, 0.2, level, blue, self.chipped)
            out += self.box((x - 0.1, x + 0.1), (-1.15, 1.15), (0.0, 0.2), self.chipped, blue)
            for z in (0.95, 1.8, 2.6):
                for side in (-1, 1):
                    out.extend(self.beam((x, side * 0.1, z), (x, side * 1.1, z + 0.03), 0.11, self.chipped, blue))
        for z, kind in ((0.2, "i"), (1.02, "pipe"), (1.87, "i"), (2.67, "bar")):
            for side in (-1, 1):
                if kind == "i":
                    for i in range(3):
                        y = side * (0.3 + 0.3 * i)
                        s = self.k.rng.uniform(-0.35, 0.35)
                        out += self.beam_i((-3 + s, y, z + 0.13), (3 + s, y, z + 0.13), 0.25, 0.2, level, self.some("rust_old", 0.8, 1.4))
                elif level == 2:
                    out += self.box((-3, 3), (min(side * 0.18, side * 0.98), max(side * 0.18, side * 0.98)), (z, z + 0.26), self.rust, self.c("rust_old"))
                elif kind == "pipe":
                    for i, (y, up) in enumerate(((0.28, 0), (0.52, 0), (0.76, 0), (0.40, 0.2), (0.64, 0.2))):
                        s = self.k.rng.uniform(-0.3, 0.3)
                        out += self.bar((-3 + s, side * y, z + 0.115 + up), (3 + s, side * y, z + 0.115 + up), 0.113, (10, 6)[level], self.rust, self.some("steel_oxide" if i % 2 else "steel_grey", 0.8, 1.2))
                        if level == 0:
                            for end, way in ((-3 + s, -1), (3 + s, 1)):
                                ring = [(end + way * 0.004, side * y + 0.095 * np.cos(q), z + 0.115 + up + 0.095 * np.sin(q)) for q in np.arange(8) * np.pi / 4 * way]
                                out.append(shape(ring, np.zeros((8, 2)), (way, 0, 0), 0.3, self.c("soot"), self.rust, 1, [[0, i_, i_ + 1] for i_ in range(1, 7)]))
                else:
                    for i in range(7 if level == 0 else 2):
                        y = side * (0.2 + 0.11 * i if level == 0 else 0.35 + 0.35 * i)
                        w = 0.05 if level == 0 else 0.15
                        s = self.k.rng.uniform(-0.5, 0.5)
                        out += self.box((-2.8 + s, 2.8 + s), (y - w, y + w), (z, z + self.k.rng.uniform(0.07, 0.12)), self.rust, self.some("rust_old", 0.7, 1.5))
        return together(out)

    def block(self, level):
        """A part of a ship's double bottom, 7 m wide and 5 m long, on blocks. Its open cells look to the track."""
        red, out = "steel_oxide", []
        z0, z1, y0, y1 = 0.95, 2.55, -2.5, 2.5
        for y in (-1.7, 1.7):
            for x in (-2.6, 0.0, 2.6):
                out += self.box((x - 0.4, x + 0.4), (y - 0.35, y + 0.35), (FOOT, 0.55), self.cement, self.some("concrete_old"))
                out += self.box((x - 0.35, x + 0.35), (y - 0.4, y + 0.4), (0.55, z0), self.beams, self.some("timber_beam"))
        t = 0.05
        for z in (z0, z1):
            out += self.box((-3.5, 3.5), (y0, y1), (z - t, z + t), self.steel, self.some(red), sees=0.9 if z == z1 else 0.4)
            if z == z0:
                continue
        cells = np.linspace(-3.45, 3.45, 8)
        for i, x in enumerate(cells):
            out += self.box((x - 0.02, x + 0.02), (y0 + 0.05, y1 - 0.05), (z0, z1), self.steel, self.some(red, 0.75, 1.0), sees=0.55)
        # The floors across, one hand's width and more behind the edge, with holes to crawl through.
        for y, way in ((y0 + 1.0, -1), (y1 - 0.7, 1)):
            c = [(-3.45, y, z0), (3.45, y, z0), (3.45, y, z1), (-3.45, y, z1)]
            out.append(self.face(c if way < 0 else [c[1], c[0], c[3], c[2]], self.steel, self.c(red, 0.55), sees=0.4))
            for a, b in zip(cells[:-1], cells[1:]):
                m = (a + b) / 2 - way * -0.32
                out += self.label("hole", (m, y, 1.42), (-way * 0.64, 0, 0), (0, 0, 0.62), 0.01, 0.6)
        # Ribs on top, and the edge that was welded and ground: bright.
        for i in range((9, 9, 4)[level]):
            y = y0 + 0.35 + i * 4.3 / ((9, 9, 4)[level] - 1)
            out += self.box((-3.4, 3.4), (y - 0.015, y + 0.015), (z1 + t, z1 + 0.33), self.steel, self.some(red, 0.9, 1.15), sees=0.85)
        if level < 2:
            for x in (-1.5, 1.6):
                out += self.box((x - 0.02, x + 0.02), (y0 + 0.2, y1 - 0.2), (z1 + t, z1 + 0.6), self.steel, self.some(red))
            out += self.label("chalk_b", (-3.3, y0, z0 - 0.05), (1.3, 0, 0), (0, 0, 0.1), 0.004)
            for x in (-3.0, 3.0):
                for y in (y0 + 0.4, y1 - 0.4):
                    out += self.box((x - 0.12, x + 0.12), (y - 0.02, y + 0.02), (z1 + 0.05, z1 + 0.42), self.chipped, self.c("steel_yellow", 0.8))
        return together(out)

    def panel(self, level):
        """A piece of a ship's side that stands upright, 6.4 m by 3.6 m, with its ribs to the track, held by props."""
        out, x0, x1, z0, z1 = [], -3.2, 3.2, 0.35, 3.95
        lean = lambda z: 0.12 * (z - z0) / (z1 - z0)
        grey, oxide = self.c("steel_grey", 0.95), self.c("steel_oxide")
        corners = [(x0, lean(z0), z0), (x1, lean(z0), z0), (x1, lean(z1), z1), (x0, lean(z1), z1)]
        out.append(self.face(corners, self.chipped, grey, sees=[[0.55], [0.55], [0.9], [0.9]]))
        out.append(self.face([(x, y + 0.03, z) for x, y, z in (corners[1], corners[0], corners[3], corners[2])], self.rust, oxide))
        out.append(self.face([corners[3], corners[2], (x1, lean(z1) + 0.03, z1), (x0, lean(z1) + 0.03, z1)], self.rust, self.c("rust_old"), sees=0.95))
        ribs = np.linspace(x0 + 0.35, x1 - 0.35, 9 if level < 2 else 7)
        for x in ribs:
            a, b = np.array((x, -0.12, z0 + 0.04)), np.array((x, lean(z1) - 0.12, z1 - 0.04))
            out += self.prism(a, b, [(-0.02, -0.12), (0.02, -0.12), (0.02, 0.12), (-0.02, 0.12)], self.chipped, self.some("steel_grey", 0.8, 1.05), up=(0, 1.0, 0.0), ends=False)
        for z in (1.45, 2.75):
            out += self.box((x0 + 0.05, x1 - 0.05), (lean(z) - 0.34, lean(z)), (z - 0.02, z + 0.02), self.chipped, self.c("steel_oxide", 1.1), sees=0.7)
            out += self.box((x0 + 0.05, x1 - 0.05), (lean(z) - 0.37, lean(z) - 0.34), (z - 0.08, z + 0.08), self.chipped, self.c("steel_oxide", 1.25), sees=0.8)
        for x in (-2.4, 0.0, 2.4):
            out += self.box((x - 0.2, x + 0.2), (-0.7, 0.7), (-0.3, z0), self.beams, self.some("timber_beam"))
            out += self.bar((x, 0.15, 2.9), (x, 2.0, 0.0), 0.05, (6, 4, 3)[level], self.steel, self.c("steel_yellow", 0.7))
        if level < 2:
            out += self.label("chalk_a", (0.55, lean(3.2), 3.05), (0.62, 0, 0), (0, 0.01, 0.3), 0.012)
        return together(out)

    # ---- Heavy things

    def propeller(self, level):
        """Of bronze, 4.4 m across, on a shaft between two trestles of steel. Its back looks to the track."""
        radius, hub, middle = 2.2, 0.42, 2.45
        bronze = np.array(self.c("copper_young")) * 1.45
        out = self.lathe((0, 0.55, middle), (0, -1, 0), [(0, 0.20), (0.0, 0.36), (0.25, 0.42), (0.75, 0.40), (0.98, 0.33), (1.0, 0.16)], (20, 12, 8)[level], self.smooth, bronze)
        rows, columns = ((12, 9), (6, 5), (4, 3))[level]
        r = hub * 0.86 + (radius - hub * 0.86) * np.linspace(0, 1, rows) ** 0.85
        share = (r - hub * 0.8) / (radius - hub * 0.8)
        chord = 1.42 * np.sin(np.pi * np.clip(0.17 + 0.80 * share, 0, 1)) ** 0.75
        chord[-1] = 0.10
        thick = 0.13 * (1 - share) ** 1.2 + 0.018
        slope = np.arctan2(0.95 * 2 * radius, 2 * np.pi * r)
        s = np.linspace(-1, 1, columns)
        for blade in range(4):
            begin = blade * np.pi / 2 + 0.42
            for side in (1, -1):
                grid = np.empty((rows, columns, 3))
                for i in range(rows):
                    along = s * chord[i] / 2
                    round_it = along * np.cos(slope[i]) + 0.30 * share[i] ** 2 * chord[i]
                    deep = along * np.sin(slope[i]) + side * thick[i] / 2 * (1 - s**2) + 0.18 * share[i]
                    q = begin + round_it / r[i]
                    grid[i] = np.column_stack([r[i] * np.cos(q), deep - 0.05, middle + r[i] * np.sin(q)])
                c, t = self.net(grid, self.smooth, bronze * self.k.rng.uniform(0.95, 1.05), 0.8)[0]
                # The side with the higher y looks there. Both have the same diagonals, or they would cut each other.
                if c[:, 6].mean() * side < 0:
                    c[:, 5:8] *= -1
                    t = t[:, ::-1]
                out.append((c, t))
        steel = self.c("steel_blue_pale", 0.7)
        out += self.bar((0, -1.35, middle), (0, 1.35, middle), 0.15, (12, 8, 5)[level], self.rust, self.c("rust_dark"), True)
        for y in (-1.15, 1.15):
            for x in (-1, 1):
                out += self.beam((x * 1.05, y, -0.1), (x * 0.14, y, middle - 0.2), 0.17, self.chipped, steel)
            out += self.box((-1.3, 1.3), (y - 0.13, y + 0.13), (-0.3, 0.14), self.beams, self.some("timber_beam"))
            out += self.box((-0.26, 0.26), (y - 0.12, y + 0.12), (middle - 0.3, middle - 0.12), self.chipped, steel)
            out += self.beam((-0.62, y, 1.15), (0.62, y, 1.15), 0.12, self.chipped, steel)
        for x in (-1.2, 1.2):
            out += self.box((x - 0.08, x + 0.08), (-1.2, 1.2), (0.14, 0.28), self.beams, self.some("timber_beam"))
        return together(out)

    def anchor(self, level):
        """Without a stock, 2.6 m long. It lies on two timbers with its shank to +x and its flukes up."""
        out, iron = [], self.c("iron", 1.15)
        for x in (-0.55, 1.3):
            out += self.box((x - 0.12, x + 0.12), (-0.95, 0.95), (-0.3, 0.2), self.beams, self.some("timber_beam"))
        ring = lambda x, y, z, w, h: np.array([(x, y - w, z - h), (x, y + w, z - h), (x, y + w, z + h), (x, y - w, z + h)])
        out += self.loft([ring(-0.6, 0, 0.46, 0.17, 0.16), ring(0.8, 0, 0.40, 0.13, 0.13), ring(1.75, 0, 0.36, 0.09, 0.12), ring(1.95, 0, 0.36, 0.06, 0.09)], self.rust, iron)
        out += self.loft([ring(-0.98, 0, 0.42, 0.50, 0.12), ring(-0.86, 0, 0.45, 0.62, 0.22), ring(-0.58, 0, 0.45, 0.62, 0.22), ring(-0.45, 0, 0.44, 0.52, 0.12)], self.rust, iron)
        way = np.array((np.cos(0.72), 0, np.sin(0.72)))
        for side in (-1, 1):
            foot = np.array((-0.72, side * 0.42, 0.50))
            flat = np.array((-way[2], 0, way[0]))
            slab = lambda at, w, t, y: np.array([foot + way * at + (0, y - w, 0) - flat * t, foot + way * at + (0, y + w, 0) - flat * t, foot + way * at + (0, y + w, 0) + flat * t, foot + way * at + (0, y - w, 0) + flat * t])
            out += self.loft([slab(0, 0.20, 0.16, 0), slab(0.55, 0.25, 0.09, side * 0.03), slab(1.0, 0.17, 0.06, side * 0.02), slab(1.42, 0.02, 0.02, -side * 0.05)], self.rust, iron)
        out += self.link((2.12, 0, 0.34), (1, 0, 0), (0, 0, 1), 0.42, 0.30, 0.045, level, iron)
        return together(out)

    def loft(self, rings, sheet, colour):
        """Flat faces between rings of four corners, and the two ends."""
        out, middle = [], np.mean(np.concatenate(rings), 0)
        faces = [rings[0], rings[-1]] + [np.array([a[i], a[(i + 1) % 4], b[(i + 1) % 4], b[i]]) for a, b in zip(rings[:-1], rings[1:]) for i in range(4)]
        centres = [middle, middle] + [np.concatenate([a, b]).mean(0) for a, b in zip(rings[:-1], rings[1:]) for _ in range(4)]
        for c, centre in zip(faces, centres):
            n = np.cross(c[1] - c[0], c[2] - c[0])
            c = c if (n @ (c.mean(0) - centre)) > 0 else c[::-1]
            out.append(self.face(c, sheet, colour))
        return out

    def link(self, centre, along, flat, long, wide, thick, level, colour):
        """Of a chain: a ring that is longer than wide. `flat` is the way that it is thin in."""
        steps, sides = ((10, 5), (6, 3), (5, 3))[level]
        along, flat = unit(np.asarray(along, float)), unit(np.asarray(flat, float))
        across = np.cross(flat, along)
        q = np.arange(steps) / steps * 2 * np.pi + np.pi / steps
        x, y = np.cos(q), np.sin(q)
        path = np.outer(np.sign(x) * np.abs(x) ** 0.8 * (long / 2 - thick), along) + np.outer(np.sign(y) * np.abs(y) ** 0.65 * (wide / 2 - thick), across)
        out = unit(path)
        v = np.arange(sides) / sides * 2 * np.pi
        grid = np.asarray(centre) + path[:, None] + thick * (np.cos(v)[None, :, None] * out[:, None] + np.sin(v)[None, :, None] * flat)
        grid = np.concatenate([grid, grid[:1]])
        made = self.net(grid, self.rust, colour, 0.7, closed=True)
        # Whether its order was the outer one: compare with the way out from the wire's middle.
        c, t = made[0]
        way = c[:, :3] - np.repeat(np.concatenate([path, path[:1]]) + np.asarray(centre), sides, 0)
        if (c[:, 5:8] * way).sum() < 0:
            c[:, 5:8] *= -1
            made = [(c, t[:, ::-1])]
        return made

    def chain(self, level):
        """Laid out in four bays to be looked at, 5 m long: 52 links as thick as an arm."""
        out, long, wide, thick = [], 0.52, 0.32, 0.045
        step = long - 4 * thick + 0.02
        for lane in range(4):
            y, paint = -0.75 + 0.5 * lane, self.c("rust_old" if lane % 3 else "iron", 1.0)
            if level == 2:
                out += self.box((-2.3, 2.3), (y - 0.13, y + 0.13), (-0.1, 0.17), self.rust, paint, sees=0.6)
                continue
            for i in range(13):
                x = (i - 6) * step
                tilt = 0.32 if i % 2 else -1.05
                flat = (0, np.sin(tilt), np.cos(tilt))
                wave = 0.05 * np.sin(1.1 * i + 2 * lane)
                up = 0.06 if i % 2 else 0.14
                out += self.link((x, y + wave, up), (1, 0.05 * np.cos(1.1 * i + 2 * lane), 0), flat, long, wide, thick, level, np.array(paint) * self.k.rng.uniform(0.8, 1.3))
        return together(out)

    # ---- Where people work

    def bottle(self, x, y, z, high, r, body, neck, level):
        sides = (10, 6, 4)[level]
        keys = [(0, r), (high * 0.80, r)] if level < 2 else [(0, r), (high * 0.88, r)]
        out = self.lathe((x, y, z), (0, 0, 1), keys, sides, self.chipped, self.c(body))
        top = [(high * 0.80, r), (high * 0.88, r * 0.75), (high * 0.93, r * 0.38), (high, r * 0.36), (high, 0)] if level == 0 else [(high * 0.80, r), (high * 0.93, r * 0.4), (high, 0)]
        return out + self.lathe((x, y, z), (0, 0, 1), top, sides, self.chipped, self.c(neck))

    def wheel(self, x, y, r, wide, level, way=(1, 0, 0)):
        way = np.array(way, float)
        a, b = np.array((x, y, r)) - way * wide / 2, np.array((x, y, r)) + way * wide / 2
        return self.bar(a, b, r, (12, 8, 5)[level], self.rubber, self.c("rubber"), True) + (self.bar(a - way * 0.01, b + way * 0.01, r * 0.5, 8, self.chipped, self.c("steel_grey", 0.7), True) if level == 0 else [])

    def cable(self, points, r, sheet, colour, level):
        """A cable or hose through some places, bent softly."""
        p = np.asarray(points, float)
        s = np.linspace(0, len(p) - 1, (len(p) - 1) * (5 if level == 0 else 2) + 1)
        i = np.clip(s.astype(int), 0, len(p) - 2)
        t = (s - i)[:, None]
        at = lambda j: p[np.clip(j, 0, len(p) - 1)]
        a, b, c, d = at(i - 1), at(i), at(i + 1), at(i + 2)
        way = 0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t**2 + (3 * b - a - 3 * c + d) * t**3)
        return [part for u, v in zip(way[:-1], way[1:]) for part in self.bar(u, v, r, 4 if level == 0 else 3, sheet, colour)]

    def welding(self, level):
        """A machine on wheels, two bottles on their cart, a beam on trestles that is worked on, and a screen behind it."""
        out = []
        # The machine
        out += self.box((-2.3, -1.65), (-0.45, 0.45), (0.22, 0.95), self.steel, self.c("steel_blue", 1.1))
        out += self.label("machine", (-2.3, -0.45, 0.24), (0.65, 0, 0), (0, 0, 0.68))
        for x in (-2.32, -1.63):
            for y in (-0.3, 0.3):
                out += self.wheel(x, y, 0.13, 0.06, level) if level < 2 else []
        if level < 2:
            out += self.bar((-2.25, 0.5, 0.9), (-2.25, 0.62, 1.15), 0.02, 4, self.steel, self.c("iron")) + self.bar((-1.7, 0.5, 0.9), (-1.7, 0.62, 1.15), 0.02, 4, self.steel, self.c("iron")) + self.bar((-2.25, 0.62, 1.15), (-1.7, 0.62, 1.15), 0.02, 4, self.steel, self.c("iron"))
        # Oxygen and gas, chained to the cart
        out += self.bottle(-1.05, 0.3, 0.12, 1.55, 0.115, "steel_grey", "steel_white", level) + self.bottle(-0.78, 0.3, 0.12, 1.35, 0.13, "steel_oxide", "steel_oxide", level)
        out += self.box((-1.22, -0.6), (0.16, 0.48), (0.05, 0.12), self.steel, self.c("iron"))
        if level < 2:
            for x in (-1.22, -0.62):
                out += self.bar((x, 0.46, 0.1), (x, 0.5, 1.25), 0.018, 4, self.steel, self.c("iron")) + self.wheel(x, 0.52, 0.16, 0.05, level)
            out += self.box((-1.22, -0.62), (0.16, 0.175), (0.78, 0.83), self.rust, self.c("iron"))
            out += self.label("gauges", (-1.12, 0.17, 1.42), (0.30, 0, 0), (0, 0, 0.12))
            out += self.cable([(-1.0, 0.2, 1.45), (-0.7, -0.35, 0.5), (-0.4, -0.75, 0.02), (0.35, -0.95, 0.02), (0.8, -0.5, 0.3), (0.95, -0.15, 1.0)], 0.012, self.rubber, self.c("steel_red", 0.7), level)
            out += self.cable([(-2.0, -0.47, 0.35), (-1.9, -0.95, 0.02), (-1.2, -1.15, 0.02), (-0.2, -0.85, 0.02), (0.9, -1.05, 0.02), (1.5, -0.6, 0.4), (1.7, -0.12, 1.05)], 0.018, self.rubber, self.c("rubber"), level)
        # The beam, with a plate that is tacked on, and a helmet left on it
        for x in (0.3, 2.6):
            if level < 2:
                for a in (-0.35, 0.35):
                    out += self.beam((x - 0.18, a * 1.25, -0.05), (x, a, 0.76), 0.06, self.steel, self.c("steel_yellow", 0.6)) + self.beam((x + 0.18, a * 1.25, -0.05), (x, a, 0.76), 0.06, self.steel, self.c("steel_yellow", 0.6))
                out += self.box((x - 0.05, x + 0.05), (-0.5, 0.5), (0.74, 0.84), self.steel, self.c("steel_yellow", 0.6))
            else:
                out += self.box((x - 0.12, x + 0.12), (-0.4, 0.4), (-0.1, 0.84), self.steel, self.c("steel_yellow", 0.4))
        out += self.beam_i((-0.1, 0, 1.0), (3.1, 0, 1.0), 0.32, 0.26, level, self.c("rust_old", 1.1))
        for x in (0.7, 1.5, 2.3):
            out += self.box((x - 0.012, x + 0.012), (-0.32, 0.32), (1.16, 1.42), self.chipped, self.c("steel_grey", 0.8))
        if level < 2:
            out += self.lathe((2.85, 0, 1.16), (0, 0, 1), [(0, 0.15), (0.12, 0.17), (0.22, 0.12), (0.27, 0)], (8, 5)[level], self.plastic, self.c("rubber", 1.4))
        # The screen: a dull orange curtain in a frame of pipes
        n = (13, 7, 4)[level]
        s = np.linspace(0, 1, n)
        fold = 0.07 * np.sin(s * 27) if level < 2 else 0.0 * s
        for x0, x1, paint in ((-0.3, 1.5, "cloth_red"), (1.6, 3.4, "tarpaulin")):
            grid = np.stack([np.stack([x0 + (x1 - x0) * s, 1.15 + fold, np.full(n, z)], -1) for z in (0.25, 1.95)])
            out += self.net(grid, self.cloth, self.c(paint, 0.62 if paint == "cloth_red" else 0.95), 0.75, two=True)
            out += self.bar((x0, 1.15, 2.0), (x1, 1.15, 2.0), 0.02, (5, 3, 3)[level], self.steel, self.c("galvanised", 0.8))
            for x in (x0, x1):
                out += self.bar((x, 1.15, 0), (x, 1.15, 2.0), 0.02, (5, 3, 3)[level], self.steel, self.c("galvanised", 0.8))
                if level == 0:
                    out += self.bar((x, 0.8, 0.03), (x, 1.5, 0.03), 0.02, 4, self.steel, self.c("galvanised", 0.8))
        return together(out)

    def bottles(self, level):
        """Two dozen of them in a cage with a roof, 2.6 m wide."""
        out, frame = [], self.c("steel_grey", 0.7)
        kinds = (("steel_grey", "galvanised"), ("steel_oxide", "steel_oxide"), ("steel_green", "steel_grey"), ("steel_grey", "steel_green"))
        for i in range((10, 10, 5)[level]):
            for j in range((2, 1, 1)[level]):
                wide = 0.24 if level < 2 else 0.48
                body, neck = kinds[(i if level < 2 else 2 * i) // 3 % 4]
                if self.k.rng.random() < 0.12 and level < 2:
                    continue
                out += self.bottle(-1.08 + wide * i + (0.1 if level == 2 else 0), -0.25 + 0.27 * j, 0.1, 1.55, 0.112 if level < 2 else 0.2, body, neck, min(level + j, 2))
        out += self.box((-1.3, 1.3), (-0.5, 0.5), (-0.2, 0.1), self.cement, self.c("concrete_old"))
        for x in (-1.27, 0.0, 1.27):
            for y in (-0.47, 0.47):
                out += self.beam((x, y, 0.1), (x, y, 2.15 if y > 0 else 2.3), 0.05, self.steel, frame)
        for z in (0.7, 1.2):
            out += self.bar((-1.27, -0.47, z), (1.27, -0.47, z), 0.018, (5, 3, 3)[level], self.steel, frame)
        out += self.box((-1.27, 1.27), (0.45, 0.48), (0.1, 2.1), self.box_steel, self.c("steel_grey", 0.75))
        out += [self.face([(-1.4, -0.65, 2.33), (1.4, -0.65, 2.33), (1.4, 0.6, 2.15), (-1.4, 0.6, 2.15)], self.box_steel, self.c("steel_grey", 0.85), sees=0.95),
                self.face([(1.4, -0.65, 2.29), (-1.4, -0.65, 2.29), (-1.4, 0.6, 2.11), (1.4, 0.6, 2.11)], self.box_steel, self.c("steel_grey", 0.5), sees=0.4)]
        out += self.box((-1.4, 1.4), (-0.67, -0.63), (2.25, 2.35), self.steel, frame)
        if level < 2:
            out += self.label("keep", (-0.55, -0.50, 0.78), (1.1, 0, 0), (0, 0, 0.37))
        return together(out)

    def trolley(self, level):
        """Flat, with a tool chest, a vice, some pipes and a drum of wire on it. Its handle is at +x."""
        out, green = [], self.c("steel_green", 0.85)
        out += self.box((-0.95, 0.95), (-0.45, 0.45), (0.42, 0.5), self.old_wood, self.c("planks_grey", 0.8))
        out += self.box((-0.98, 0.98), (-0.48, 0.48), (0.35, 0.42), self.chipped, green)
        for x in (-0.65, 0.65):
            for y in (-0.42, 0.42):
                out += self.wheel(x, y, 0.17, 0.09, level, (0, 1, 0))
        for y in (-0.4, 0.4):
            out += self.bar((0.95, y, 0.45), (1.12, y, 1.1), 0.02, (6, 4, 3)[level], self.steel, green)
        out += self.bar((1.12, -0.4, 1.1), (1.12, 0.4, 1.1), 0.02, (6, 4, 3)[level], self.steel, green)
        out += self.box((-0.85, -0.05), (-0.3, 0.3), (0.5, 0.98), self.steel, self.c("steel_red", 0.8))
        if level == 0:
            for z in (0.60, 0.72, 0.84):
                out += self.box((-0.8, -0.1), (-0.315, -0.30), (z, z + 0.1), self.steel, self.c("steel_red", 0.95)) + self.box((-0.6, -0.3), (-0.335, -0.315), (z + 0.06, z + 0.08), self.steel, self.c("steel_grey"))
        if level < 2:
            out += self.box((-0.5, -0.32), (-0.14, 0.14), (0.98, 1.16), self.rust, self.c("iron", 1.2)) + self.box((-0.62, -0.2), (-0.06, 0.06), (1.10, 1.2), self.rust, self.c("iron", 1.4))
            for i in range(4):
                out += self.bar((0.05, -0.3 + 0.08 * i, 0.54), (1.35, -0.28 + 0.08 * i, 0.55), 0.03, 5 - level, self.rust, self.some("rust_old", 0.8, 1.4))
            out += self.bar((0.4, 0.05, 0.66), (0.4, 0.33, 0.66), 0.16, (10, 6)[level], self.old_wood, self.c("planks_raw"), True)
        return together(out)

    def bench(self, level):
        """A workbench with a vice, a grinder on it and cut pieces below, 2.4 m."""
        out = self.box((-1.2, 1.2), (-0.4, 0.4), (0.82, 0.9), self.wood, self.c("planks_raw", 0.7))
        for x in (-1.1, 1.1):
            for y in (-0.33, 0.33):
                out += self.beam((x, y, -0.1), (x, y, 0.82), 0.08, self.steel, self.c("steel_green", 0.7))
        out += self.box((-1.1, 1.1), (-0.33, 0.33), (0.25, 0.29), self.steel, self.c("steel_green", 0.6))
        out += self.box((-0.95, -0.72), (-0.42, -0.12), (0.9, 1.12), self.rust, self.c("steel_blue", 0.8)) + self.box((-0.88, -0.79), (-0.6, -0.42), (0.98, 1.05), self.rust, self.c("iron", 1.4))
        out += self.box((0.35, 1.0), (-0.1, 0.3), (0.9, 1.18), self.steel, self.c("steel_grey", 0.8))
        if level < 2:
            for i in range(5):
                x = -0.9 + 0.42 * i
                out += self.box((x, x + self.k.rng.uniform(0.2, 0.38)), (-0.28, 0.22), (0.29, 0.29 + self.k.rng.uniform(0.05, 0.28)), self.rust, self.some("rust_old", 0.8, 1.5))
        return together(out)

    def drums(self, level):
        """Cable on two wooden drums, and wire for welding on a pallet."""
        out = []
        for x, r, wide, paint in ((-1.2, 0.75, 0.8, "rubber"), (0.35, 0.55, 0.6, "steel_oxide")):
            sides = (18, 12, 8)[level]
            for side in (-1, 1):
                a, b = np.array((x, side * wide / 2 - 0.03, r)), np.array((x, side * wide / 2 + 0.03, r))
                out += self.bar(a, b, r, sides, self.old_wood, self.c("planks_grey"), False)
                q = np.arange(sides) / sides * 2 * np.pi
                x0, y0, x1, y1 = AREAS["drum"]
                for way, y in ((-1, side * wide / 2 - 0.031), (1, side * wide / 2 + 0.031)):
                    if way != side and level == 2:
                        continue
                    ring = np.column_stack([x + r * np.cos(q), np.full(sides, y), r + r * np.sin(q)])
                    uv = np.column_stack([(x0 + x1) / 2 + 92 * np.cos(q), (y0 + y1) / 2 - 92 * np.sin(q)]) / SIDE
                    n = np.tile((0, way, 0), (sides, 1))
                    out.append(shape(ring, uv, n, 0.7, (1, 1, 1), self.signs, 1, self.outward(ring, [[0, i, i + 1] for i in range(1, sides - 1)], n)))
            out += self.bar((x, -wide / 2, r), (x, wide / 2, r), r * 0.72, sides, self.rubber, self.c(paint, 1.5 if paint == "rubber" else 0.9))
        for y in (-0.45, 0.0, 0.45):
            out += self.box((1.2, 2.4), (y - 0.06, y + 0.06), (0, 0.1), self.old_wood, self.c("planks_grey", 0.7))
        out += self.box((1.2, 2.4), (-0.5, 0.5), (0.1, 0.14), self.old_wood, self.c("planks_grey"))
        for x in (1.47, 2.08):
            for y in (-0.25, 0.27):
                out += self.bar((x, y, 0.14), (x, y, 0.94), 0.24, (12, 8, 5)[level], self.chipped, self.some("steel_blue_pale" if x < 2 else "steel_grey", 0.7, 0.95), True)
        return together(out)

    def skip(self, level):
        """An open box for scrap, 3.4 m long, with what was cut off in it."""
        out, coat = [], self.c("steel_green", 0.75)
        a, b = (-1.25, 1.25), (-1.7, 1.7)
        for y in (-0.85, 0.85):
            c = [(a[0], y, 0.12), (a[1], y, 0.12), (b[1], y, 1.35), (b[0], y, 1.35)]
            out.append(self.face(c if y < 0 else [c[1], c[0], c[3], c[2]], self.chipped, coat))
            c = [(px, y * 0.96, pz) for px, _, pz in c]
            out.append(self.face([c[1], c[0], c[3], c[2]] if y < 0 else c, self.rust, self.c("rust_dark"), sees=0.4))
        for s, order in ((0, (1, -1)), (1, (-1, 1))):
            c = [(a[s], order[0] * 0.85, 0.12), (a[s], order[1] * 0.85, 0.12), (b[s], order[1] * 0.85, 1.35), (b[s], order[0] * 0.85, 1.35)]
            out += [self.face(c, self.chipped, coat), self.face([(px * 0.98, py, pz) for px, py, pz in (c[1], c[0], c[3], c[2])], self.rust, self.c("rust_dark"), sees=0.4)]
        for y in (-0.88, 0.88):
            out += self.box((-1.74, 1.74), (y - 0.04, y + 0.04), (1.29, 1.39), self.chipped, coat, sees=0.9)
            for x in (-0.6, 0.6) if level < 2 else ():
                out += self.box((x - 0.05, x + 0.05), (y - 0.03, y + 0.03), (0.12, 1.3), self.chipped, coat)
        for x in (-1.0, 1.0):
            out += self.box((x - 0.12, x + 0.12), (-0.8, 0.8), (-0.05, 0.12), self.chipped, self.c("steel_green", 0.5))
        out.append(moved(together(self.mound(3.0, 1.62, 0.45, self.rust, self.c("rust_old"), 3, 10, 2.0, 0.12)), (0, 0, 0.95)))
        for i in range((16, 7, 4)[level]):
            rng = self.k.rng
            m, q, tip = np.array((rng.uniform(-1.1, 1.1), rng.uniform(-0.55, 0.55), rng.uniform(1.25, 1.42))), rng.uniform(0, 3.1), rng.uniform(-0.5, 0.5)
            way = np.array((np.cos(q) * np.cos(tip), np.sin(q) * np.cos(tip), np.sin(tip))) * rng.uniform(0.2, 0.55)
            out += self.beam(m - way, m + way, rng.uniform(0.04, 0.15), self.rust, self.some("rust_old" if i % 3 else "steel_grey", 0.7, 1.5))
        return together(out)

    def barriers(self, level, kind="yellow"):
        """Three in a row, 6.4 m: a striped board on two feet each, and one isn't quite in line."""
        out = []
        for x, y, q in ((-2.15, 0.0, 0.03), (0.0, 0.08, -0.05), (2.15, -0.1, 0.12)):
            parts = self.box((-0.98, 0.98), (-0.015, 0.015), (0.72, 0.98), self.steel, self.c("steel_white", 0.7)) + self.label(kind, (-0.98, -0.015, 0.73), (1.96, 0, 0), (0, 0, 0.24)) + self.label(kind, (0.98, 0.015, 0.73), (-1.96, 0, 0), (0, 0, 0.24))
            parts += self.box((-0.98, 0.98), (-0.012, 0.012), (0.36, 0.46), self.steel, self.c("steel_white", 0.7)) if level < 2 else []
            for at in (-0.8, 0.8):
                parts += self.beam((at, 0.03, 0.0), (at, 0.03, 1.05), 0.045, self.steel, self.c("galvanised", 0.8))
                parts += self.box((at - 0.12, at + 0.12), (-0.38, 0.38), (-0.05, 0.1), self.rubber, self.c("rubber", 1.4)) if level < 2 else []
            out.append(moved(together(parts), (x, y, 0), q))
        return together(out)

    def crane(self, level):
        """Turns about its own post, 7 m high with an arm of 6 m to +x, for 5 t."""
        out, coat, high = [], self.c("steel_yellow", 0.72), 6.6
        out += self.box((-0.8, 0.8), (-0.8, 0.8), (FOOT, 0.35), self.cement, self.c("concrete_old"))
        out += self.lathe((0, 0, 0.35), (0, 0, 1), [(0, 0.48), (0.06, 0.48), (0.07, 0.27), (high - 0.3, 0.25), (high - 0.3, 0.33), (high + 0.5, 0.33), (high + 0.55, 0)], (16, 10, 6)[level], self.chipped, coat)
        out += self.beam_i((-0.7, 0, high), (6.2, 0, high), 0.42, 0.24, level, coat, self.chipped)
        out += self.beam((0.2, 0, high + 0.95), (4.4, 0, high + 0.2), 0.10, self.chipped, coat) + self.beam((0, 0, high + 0.2), (0.2, 0, high + 1.0), 0.16, self.chipped, coat)
        out += self.box((3.9, 4.6), (-0.24, 0.24), (high - 0.68, high - 0.22), self.steel, self.c("steel_graphite"))
        out += self.bar((4.25, 0, high - 0.6), (4.25, 0, 2.6), 0.025, (5, 3, 3)[level], self.rust, self.c("iron"))
        out += self.box((4.12, 4.38), (-0.09, 0.09), (2.25, 2.65), self.chipped, self.c("steel_yellow", 0.8))
        if level < 2:
            out += self.link((4.25, 0, 2.12), (0, 0, 1), (0, 1, 0), 0.34, 0.24, 0.035, level, self.c("iron"))
            for y in (-0.125, 0.125):
                out += self.label("load", (1.3, y, high - 0.13), (1.0, 0, 0), (0, 0, 0.26)) if y < 0 else self.label("load", (2.3, y, high - 0.13), (-1.0, 0, 0), (0, 0, 0.26))
            for z in np.arange(0.8, high - 0.4, 0.32) if level == 0 else ():
                out += self.bar((-0.42, -0.17, z), (-0.42, 0.17, z), 0.014, 4, self.steel, coat)
            for y in (-0.17, 0.17):
                out += self.bar((-0.42, y, 0.5), (-0.42, y, high), 0.02, 4 - level, self.steel, coat)
        return together(out)

    def cabin(self, level, coat="steel_blue_pale", long=6.06, office=True):
        """A container: the yard's workshop with a door and a window, or closed. Its long side looks to the track."""
        out, x, y, paint, dark = [], long / 2, 1.22, self.c(coat, 0.95), self.c(coat, 0.7)
        out += self.box((-x + 0.06, x - 0.06), (-y + 0.04, y - 0.04), (0.16, 2.52), self.box_steel, paint)
        for a in (-x, x - 0.12):
            for b in (-y, y - 0.12):
                out += self.box((a, a + 0.12), (b, b + 0.12), (-0.1, 2.59), self.chipped, dark)
        for b in (-y, y - 0.1):
            for z in (0.06, 2.47):
                out += self.box((-x + 0.12, x - 0.12), (b, b + 0.1), (z, z + 0.12), self.chipped, dark)
        for a in (-x, x - 0.1):
            for z in (0.06, 2.47):
                out += self.box((a, a + 0.1), (-y + 0.12, y - 0.12), (z, z + 0.12), self.chipped, dark)
        if office:
            out += self.label("door", (-x + 0.55, -y + 0.03, 0.2), (0.95, 0, 0), (0, 0, 2.05), 0.02) + self.label("window", (0.3, -y + 0.03, 1.05), (1.9, 0, 0), (0, 0, 0.95), 0.02)
            out += self.box((-x + 0.5, -x + 1.55), (-y - 0.75, -y), (-0.2, 0.18), self.steel, self.c("galvanised", 0.8))
            if level < 2:
                out += self.label("helmet", (-x + 1.65, -y + 0.03, 1.35), (0.75, 0, 0), (0, 0, 0.4), 0.02)
                out += self.box((x - 1.6, x - 0.9), (y - 0.04, y + 0.32), (1.5, 2.1), self.plastic, self.c("plastic_white", 0.8))
        elif level < 2:
            for a in (-0.55, -0.2, 0.2, 0.55):
                out += self.bar((x + 0.01, a, 0.2), (x + 0.01, a, 2.45), 0.02, 4, self.steel, self.c("galvanised", 0.8))
        return together(out)

    # ---- On the ground

    def stain(self, name, wide, deep, high=0.012):
        """Flat on the ground, in squares of 2 m so that it follows the land."""
        i, j = STAINS[name]
        n = max(int(round(max(wide, deep) / 3)), 1)
        u, v = np.meshgrid(np.linspace(0, 1, n + 1), np.linspace(0, 1, n + 1))
        c = np.column_stack([(u.ravel() - 0.5) * wide, (v.ravel() - 0.5) * deep, np.full(u.size, high)])
        uv = np.column_stack([(i + 0.004 + 0.992 * u.ravel()) / 2, (j + 0.996 - 0.992 * v.ravel()) / 2])
        t = [w for r in range(n) for s in range(n) for a in [r * (n + 1) + s] for w in ([a, a + 1, a + n + 2], [a, a + n + 2, a + n + 1])]
        return shape(c, uv, (0, 0, 1), 0.9, (1, 1, 1), self.stains, 1, t)


    def floor(self):
        """A slab of concrete of 11 m, a hand above the land, with a joint around it."""
        steps, out = np.linspace(-5.48, 5.48, 5), []
        for a, b in zip(steps[:-1], steps[1:]):
            for c, d in zip(steps[:-1], steps[1:]):
                out.append(self.face([(a, c, 0.06), (b, c, 0.06), (b, d, 0.06), (a, d, 0.06)], self.cement, self.c("concrete", 0.95), sees=0.92))
        return together(out + self.box((-5.48, 5.48), (-5.48, 5.48), (-0.5, 0.06), self.cement, self.c("concrete_old", 0.8), top=False))


def make(k):
    m = Yard(k)
    # Chance begins anew for each level, or the middle shape would have other lengths than the near one.
    def three(what, *rest):
        out = []
        for level in range(3):
            k.dice(len(kinds) + 100)
            out.append(what(level, *rest))
        return out

    kinds = {}
    for name, what, *rest in (
        ("scaffold_a", m.scaffold), ("scaffold_b", m.scaffold, "sheeted"), ("scaffold_c", m.scaffold, "signs"), ("keel", m.keel), ("baulks", m.baulks),
        ("plates_a", m.plates), ("plates_b", m.plates, 14, 5.2, 1.8), ("rack", m.rack), ("sections", m.sections), ("block", m.block), ("panel", m.panel),
        ("propeller", m.propeller), ("anchor", m.anchor), ("chain", m.chain), ("welding", m.welding), ("bottles", m.bottles), ("trolley", m.trolley), ("bench", m.bench),
        ("drums", m.drums), ("skip", m.skip), ("barriers", m.barriers), ("barriers_red", m.barriers, "red"), ("crane", m.crane), ("cabin", m.cabin), ("cabin_green", m.cabin, "steel_green"),
    ):
        kinds[name] = three(what, *rest)
    for name, wide, deep in (("rust", 8, 8), ("plates", 8, 7), ("work", 7, 7), ("oil", 4.6, 8)):
        kinds["stain_" + name] = [m.stain(name, wide, deep)] * 3
    kinds["floor"] = [m.floor()] * 3
    return kinds
