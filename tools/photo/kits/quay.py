"""What lies about on the Möwenkai's quay: bollards, ropes, nets, lobster pots, fish crates, buoys, lifebuoys, a handcart, and gulls.

Small things come in heaps, each heap one shape, since many places cost more than many triangles. `level` is 0 from near, 1 from
further away and 2 from afar, from about 23 m on, which is what one mostly sees. All names on the crates are made up.
"""
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, moved, shape, together, unit
from lib.solids import Solids

# ---- Sheets

GLYPHS = {
    "A": "0E11111F111111", "B": "1E11111E11111E", "C": "0E11101010110E", "D": "1E11111111111E", "E": "1F10101E10101F", "F": "1F10101E101010", "G": "0E11101711110F",
    "H": "1111111F111111", "I": "0E04040404040E", "K": "11121418141211", "L": "1010101010101F", "N": "11191513111111", "O": "0E11111111110E", "P": "1E11111E101010",
    "R": "1E11111E141211", "S": "0F10100E01011E", "T": "1F040404040404", "U": "1111111111110E", "W": "11111115151B11", " ": "00000000000000",
    "1": "040C040404040E", "4": "02060A121F0202", "7": "1F010204080808",
}
# Parts of the first sheet in pixels: left, top, right, bottom. The rope's strip repeats downwards without a seam.
ROPE = (0, 0, 64, 1024)
SIDES = [(80, 8 + 128 * i, 480, 128 + 128 * i) for i in range(3)]  # A crate's long side, with a name
END, FLOOR, FISH = (496, 8, 720, 128), (496, 144, 896, 368), (496, 384, 896, 608)
PLAIN, BOARD = (736, 8, 880, 128), (80, 640, 420, 740)
NAMES = ("KNURRHAN 14", "SEELOFF", "KUTTERBUND 7")
NET = (0, 0, 512, 1024)  # of the second sheet, which repeats downwards too


class Paper:
    """In light from 0 to 1. 0.2 leaves the colour of a shape's corners as it is."""

    def __init__(self, rng):
        self.light, self.rng = np.full((SIDE, SIDE, 3), 0.2), rng
        self.y, self.x = np.mgrid[0:SIDE, 0:SIDE] + 0.5

    def box(self, x0, y0, x1, y1, soft=1.0):
        far = np.maximum(np.abs(self.x - (x0 + x1) / 2) - (x1 - x0) / 2, np.abs(self.y - (y0 + y1) / 2) - (y1 - y0) / 2)
        return np.clip(0.5 - far / soft, 0, 1)

    def lay(self, cover, colour):
        self.light += (np.asarray(colour, float) - self.light) * np.clip(cover, 0, 1)[..., None]

    def times(self, cover, much):
        self.light *= (1 + (much - 1) * np.clip(cover, 0, 1))[..., None]

    def noise(self, size):
        """About -1 to 1, in bumps of this size. It repeats at the sheet's ends."""
        n = max(2, round(SIDE / size))
        raw = self.rng.standard_normal((n, n))
        fy, fx = self.y * n / SIDE, self.x * n / SIDE
        iy, ix = fy.astype(int), fx.astype(int)
        ty, tx = ((t := f - i) * t * (3 - 2 * t) for f, i in ((fy, iy), (fx, ix)))
        at = lambda a, b: raw[(iy + a) % n, (ix + b) % n]
        return (at(0, 0) * (1 - tx) + at(0, 1) * tx) * (1 - ty) + (at(1, 0) * (1 - tx) + at(1, 1) * tx) * ty

    def words(self, text, x0, y0, x1, y1):
        cell = min((x1 - x0) / (6 * len(text) - 1), (y1 - y0) / 7)
        left, top = (x0 + x1 - cell * (6 * len(text) - 1)) / 2, (y0 + y1 - cell * 7) / 2
        dots = np.zeros((9, 6 * len(text) + 1))
        for i, letter in enumerate(text):
            for r, row in enumerate(bytes.fromhex(GLYPHS[letter])):
                dots[r + 1, 6 * i + 1 : 6 * i + 6] = [row >> (4 - c) & 1 for c in range(5)]
        # Each dot spreads over its neighbours, so that strokes are even, as painted through a stencil.
        fine = np.kron(dots, np.ones((8, 8)))
        spread = np.exp(-0.5 * (np.arange(-10, 11) / 4.0) ** 2)
        spread /= spread.sum()
        for axis in (0, 1):
            fine = np.apply_along_axis(np.convolve, axis, fine, spread, "same")
        i, j = ((at - low) / cell * 8 for at, low in ((self.x, left - cell), (self.y, top - cell)))
        inside = (i > 0) & (j > 0) & (i < fine.shape[1] - 1) & (j < fine.shape[0] - 1)
        return np.clip((fine[np.clip(j.astype(int), 0, fine.shape[0] - 1), np.clip(i.astype(int), 0, fine.shape[1] - 1)] - 0.40) * 5 + 0.5, 0, 1) * inside


def paint(k):
    """The sheet of ropes, crates and the board: in greys, which the shapes' corners colour."""
    p = Paper(k.rng)
    dirt, fine = p.noise(46), p.noise(5)
    # Three strands of a rope, wound: the lines go round it once in 1/8 of the sheet.
    strand = (p.x / 64 * 3 + p.y / 1024 * 24) % 1
    fibre = 0.5 + 0.5 * np.sin(2 * np.pi * (p.x / 64 * 3 - p.y / 1024 * 160))
    p.times(p.box(-9, -9, 72, 1040), 1)
    p.light[:, :72] *= (0.45 + 0.80 * np.sin(np.pi * strand) ** 0.7 + 0.12 * (fibre - 0.5) + 0.07 * fine)[:, :72, None]
    for (x0, y0, x1, y1), name in zip(SIDES, NAMES):
        whole = p.box(x0 - 5, y0 - 5, x1 + 5, y1 + 5)
        # Ribs and the rim that crates hang by, with shade below it.
        p.times(p.box(x0, y0 + 20, x1, y0 + 34, 14), 0.62)
        for x in np.linspace(x0 + 18, x1 - 18, 9):
            p.times(p.box(x - 3, y0 + 24, x + 3, y1, 2), 1.13)
            p.times(p.box(x + 3, y0 + 24, x + 7, y1, 2), 0.80)
        p.times(p.box(x0 + 62, y0 + 44, x1 - 62, y1 - 26, 3), 1.06)
        ink = p.words(name, x0 + 74, y0 + 50, x1 - 74, y1 - 32) * np.clip(0.95 - 0.5 * np.maximum(fine, 0), 0, 1)
        p.lay(ink, (0.030, 0.032, 0.036))
        p.times(p.box(x0, y1 - 8, x1, y1 + 5, 12), 0.55)
        p.times(whole * np.clip(0.35 + 0.5 * dirt, 0, 1), 0.72)
        p.times(whole * np.clip(fine - 1.0, 0, 1), 1.35)
    x0, y0, x1, y1 = END
    p.times(p.box(x0, y0 + 20, x1, y0 + 34, 14), 0.62)
    p.lay(p.box(x0 + 66, y0 + 42, x1 - 66, y0 + 64, 3), (0.010, 0.010, 0.011))
    for x in (x0 + 20, x0 + 48, x1 - 48, x1 - 20):
        p.times(p.box(x - 3, y0 + 24, x + 3, y1, 2), 1.13)
        p.times(p.box(x + 3, y0 + 24, x + 7, y1, 2), 0.80)
    p.times(p.box(x0, y1 - 8, x1, y1 + 5, 12), 0.55)
    p.times(p.box(x0 - 5, y0 - 5, x1 + 5, y1 + 5) * np.clip(0.35 + 0.5 * dirt, 0, 1), 0.72)
    # An empty crate's floor: holes, scales and old water.
    x0, y0, x1, y1 = FLOOR
    p.times(p.box(x0 - 5, y0 - 5, x1 + 5, y1 + 5), 0.62)
    holes = np.hypot((p.x - x0) % 40 - 20, (p.y - y0) % 37.3 - 18.6)
    p.lay(p.box(x0, y0, x1, y1) * np.clip(5.5 - holes, 0, 1), (0.014, 0.014, 0.014))
    p.times(p.box(x0 - 5, y0 - 5, x1 + 5, y1 + 5) * np.clip(dirt, 0, 1), 0.6)
    # Fish on ice: each a long drop, with a dark back and a pale belly.
    x0, y0, x1, y1 = FISH
    whole = p.box(x0 - 5, y0 - 5, x1 + 5, y1 + 5)
    p.lay(whole, (0.30, 0.32, 0.33))
    p.times(whole * np.clip(0.5 + 0.6 * p.noise(9), 0, 1), 0.62)
    for _ in range(46):
        x, y, turn, long = k.rng.uniform(x0 + 30, x1 - 30), k.rng.uniform(y0 + 14, y1 - 14), k.rng.normal(0, 0.30) + np.pi * k.rng.integers(2), k.rng.uniform(66, 104)
        a, b = (p.x - x) * np.cos(turn) + (p.y - y) * np.sin(turn), -(p.x - x) * np.sin(turn) + (p.y - y) * np.cos(turn)
        t = np.clip(a / long + 0.5, 0, 1)
        half = long * 0.13 * np.sin(np.pi * t**0.75) ** 0.8 + long * 0.10 * np.clip((t - 0.88) / 0.12, 0, 1)
        inside = np.clip(half - np.abs(b), 0, 1) * (np.abs(a) < long / 2) * whole
        across = np.clip(b / np.maximum(half, 1), -1, 1)
        p.lay(np.clip(half + 3 - np.abs(b), 0, 1) * (np.abs(a) < long / 2) * whole * 0.6, (0.05, 0.055, 0.06))
        back = np.array((0.055, 0.068, 0.075)) * k.rng.uniform(0.8, 1.3)
        p.lay(inside, back + (np.array((0.36, 0.36, 0.34)) - back) * np.clip(across * 0.9 + 0.45, 0, 1)[..., None])
        p.lay(np.clip(3.2 - np.hypot(a + long * 0.40, b + 1), 0, 1) * whole, (0.012, 0.012, 0.012))
    # The board above the lifebuoy.
    x0, y0, x1, y1 = BOARD
    p.lay(p.box(x0 - 5, y0 - 5, x1 + 5, y1 + 5), (0.44, 0.435, 0.40))
    p.lay(p.words("RETTUNGSRING", x0 + 20, y0 + 26, x1 - 20, y1 - 26), (0.10, 0.028, 0.020))
    p.times(p.box(x0 - 5, y0 - 5, x1 + 5, y1 + 5) * np.clip(0.3 + 0.5 * dirt, 0, 1), 0.70)
    x0, y0, x1, y1 = PLAIN
    p.times(p.box(x0 - 5, y0 - 5, x1 + 5, y1 + 5) * np.clip(0.3 + 0.4 * dirt, 0, 1), 0.86)
    return k.add_sheet(coded(np.clip(p.light, 0, 1)))


def paint_net(k):
    """Threads with holes between them, 26 px from one to the next, so that they don't vanish a few m away."""
    p = Paper(k.rng)
    wave = 3 * np.sin(2 * np.pi * p.y / 256) + 2 * np.sin(2 * np.pi * p.x / 170.67)
    a, b = ((p.x + p.y + wave) % 32 - 16) / 1.414, ((p.x - p.y + wave) % 32 - 16) / 1.414
    thread = np.maximum(np.clip(3.1 - np.abs(a), 0, 1), np.clip(3.1 - np.abs(b), 0, 1))
    knot = np.clip(5.4 - np.hypot(a, b), 0, 1)
    p.light *= (0.85 + 0.22 * p.noise(24) + 0.30 * knot)[..., None]
    return k.add_sheet(coded(np.clip(p.light, 0, 1)), np.maximum(thread, knot)[..., None])


# ---- Shapes

def at(area, u, v, edge=2.0):
    """A place in a part of a sheet, `u` across and `v` down from 0 to 1."""
    x0, y0, x1, y1 = area
    return np.stack(np.broadcast_arrays((x0 + edge + np.asarray(u) * (x1 - x0 - 2 * edge)) / SIDE, (y0 + edge + np.asarray(v) * (y1 - y0 - 2 * edge)) / SIDE), -1)


def facing(place, normal, triangles):
    """The triangles turned so that each is seen from where its normals point, without those that are only a line."""
    t = np.asarray(triangles, int).reshape(-1, 3)
    flat = np.cross(place[t[:, 1]] - place[t[:, 0]], place[t[:, 2]] - place[t[:, 0]])
    size = np.linalg.norm(flat, axis=1)
    back = (flat * normal[t].sum(1)).sum(1) < 0
    t[back] = t[back][:, ::-1]
    return t[size > 1e-9]


def shade(place, normal, low=0.52):
    """Less light near the ground and from below."""
    return np.clip(low + 0.22 * place[:, 2:3] + 0.14 * normal[:, 2:3], 0.22, 0.96)


class Quay(Solids):
    def __init__(self, k):
        super().__init__(k)
        self.paint, self.net = paint(k), paint_net(k)

    # ---- What the rest is made of

    def skin(self, place, normal, sheet, colour, wide=None, sees=None, uv=None):
        """A sheet of points in rows: `place` is rows, columns, 3. Seen from where `normal` points. `colour` may be one for each row."""
        rows, columns = place.shape[:2]
        flat, n = place.reshape(-1, 3), unit(normal.reshape(-1, 3))
        if uv is None:
            wide = wide or self.k.wide(sheet, 1.0)
            down = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(place, axis=0), axis=2).max(1))])
            across = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(place, axis=1), axis=2).max(0))])
            uv = np.stack(np.meshgrid(down, across, indexing="ij")[::-1], -1) / wide
        i = np.arange(rows * columns).reshape(rows, columns)
        a, b, c, d = (part.ravel() for part in (i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]))
        t = facing(flat, n, np.concatenate([np.stack([a, b, c], 1), np.stack([a, c, d], 1)]))
        colour = np.asarray(colour, float)
        if colour.ndim > 1:
            colour = np.broadcast_to(colour.reshape(rows, -1, 3), place.shape).reshape(-1, 3)
        return shape(flat, np.clip(uv.reshape(-1, 2), 0, 15.9), n, shade(flat, n) if sees is None else sees, colour, sheet, 1, t)

    def turned(self, profile, sides, sheet, colour, centre=(0, 0, 0), wide=None):
        """Round about the vertical: `profile` has radius and height from the foot up, each edge twice if it is sharp."""
        profile, q = np.asarray(profile, float), np.linspace(0, 2 * np.pi, sides + 1)
        way = np.gradient(profile, axis=0)
        out, up = way[:, 1], -way[:, 0]
        ring = np.stack([np.cos(q), np.sin(q)], -1)
        place = np.concatenate([profile[:, None, :1] * ring, np.broadcast_to(profile[:, None, 1:], (len(profile), sides + 1, 1))], -1)
        normal = np.concatenate([out[:, None, None] * ring, np.broadcast_to(up[:, None, None], (len(profile), sides + 1, 1))], -1)
        return self.skin(place + np.asarray(centre, float), normal, sheet, colour, wide)

    def ball(self, centre, r, sides, rows, sheet, colour, high=1.0):
        q = np.linspace(-np.pi / 2, np.pi / 2, rows + 1)
        return self.turned(np.column_stack([r * np.cos(q), r * high * np.sin(q)]), sides, sheet, colour, centre)

    def tube(self, points, r, sides, sheet, colour, closed=False, wide=None, rope=False):
        """Round along a line of points. With `rope` it has the wound strands of the first sheet."""
        points = np.asarray(points, float)
        way = unit(np.roll(points, -1, 0) - np.roll(points, 1, 0)) if closed else unit(np.gradient(points, axis=0))
        if closed:
            points, way = np.concatenate([points, points[:1]]), np.concatenate([way, way[:1]])
        up = np.where(np.abs(way[:, 2:3]) < 0.9, [[0, 0, 1.0]], [[1.0, 0, 0]])
        if np.abs(way[:, 2]).max() > 0.6 and np.abs(way[:, 2]).min() < 0.95:
            # A line that goes both up and across: its own flat plane gives a side that doesn't jump.
            plane = np.linalg.svd(points - points.mean(0))[2][2]
            up = np.broadcast_to(plane, way.shape)
        side = unit(np.cross(way, up))
        up = np.cross(side, way)
        q = np.linspace(0, 2 * np.pi, sides + 1)
        normal = np.cos(q)[None, :, None] * side[:, None] + np.sin(q)[None, :, None] * up[:, None]
        r = np.broadcast_to(np.asarray(r, float), len(points))[:, None, None]
        uv = None
        if rope:
            long = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(points, axis=0), axis=1))]) / (18 * r.max() * 2)
            uv = np.stack([np.broadcast_to(at(ROPE, np.linspace(0, 1, sides + 1), 0)[:, 0], (len(points), sides + 1)), np.broadcast_to(long[:, None] % 15.9 if long[-1] > 15.9 else long[:, None], (len(points), sides + 1))], -1)
        return self.skin(points[:, None] + r * normal, normal, sheet, colour, wide, uv=uv)

    def rope(self, points, r, sides, colour, closed=False):
        return self.tube(points, r, sides, self.paint, colour, closed, rope=True)

    def plate(self, corners, area, colour, sees=None):
        """Four corners from the lower left on, counterclockwise, with a part of the first sheet."""
        c = np.asarray(corners, float)
        n = unit(np.cross(c[1] - c[0], c[3] - c[0]))
        return shape(c, at(area, [0, 1, 1, 0], [1, 1, 0, 0]), n, shade(c, np.broadcast_to(n, c.shape)) if sees is None else sees, colour, self.paint, 1, [[0, 1, 2], [0, 2, 3]])

    def on_net(self, place, normal, colour, metres=1.1, both=True):
        """A sheet of points with the net that one can look through, `metres` for its 512 pixels."""
        rows, columns = place.shape[:2]
        down = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(place, axis=0), axis=2).mean(1))]) / metres * 0.5
        across = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(place, axis=1), axis=2).mean(0))]) / metres * 0.5
        across = across * min(1, 0.497 / max(across[-1], 1e-6)) + 0.001
        uv = np.stack(np.meshgrid(down, across, indexing="ij")[::-1], -1)
        out = [self.skin(place, normal, self.net, colour, uv=uv)]
        return out + [self.skin(place, -normal, self.net, colour, uv=uv)] if both else out

    def faded(self, name, much=1.0):
        """Plastic and nets that lie in sun and salt all year: a third of their colour has gone."""
        one = np.asarray(self.k.colour(name, much))
        return one + (one @ np.array([0.2126, 0.7152, 0.0722]) + 0.18 - one) * 0.36

    # ---- Bollards and ropes

    def bollard(self, level, ropes=0):
        """It hides the track's own one, a block of 48 by 34 cm and 46 cm high, whose place it takes."""
        iron, sides = self.k.surface("rust"), (18, 14, 8)[level]
        dark, worn = self.k.colour("iron", 0.75), self.k.colour("rust_dark", 1.0)
        foot = [(0.34, -0.3), (0.34, 0.035), (0.32, 0.05), (0.22, 0.06)]
        stem = [(0.20, 0.09), (0.19, 0.20), (0.20, 0.27)]
        head = [(0.30, 0.31), (0.335, 0.36), (0.34, 0.42), (0.31, 0.475), (0.20, 0.515), (0, 0.53)]
        profile = [foot + stem + head, [(0.34, -0.3), (0.33, 0.05), (0.20, 0.08), (0.20, 0.27), (0.33, 0.35), (0.32, 0.47), (0, 0.53)], [(0.24, -0.3), (0.20, 0.27), (0.34, 0.37), (0.31, 0.48), (0, 0.53)]][level]
        # The ropes keep the head shiny and the rest rusts.
        colours = np.array([worn if z < 0.3 else dark for _, z in profile])
        out = [self.turned(profile, sides, iron, colours, wide=0.8)]
        if level == 0:
            for q in np.arange(6) * np.pi / 3:
                out.append(self.turned([(0.028, 0.05), (0.028, 0.075), (0, 0.085)], 6, iron, worn, (0.28 * np.cos(q), 0.28 * np.sin(q), 0), 0.5))
        hemp = self.k.colour("rope_nylon", 0.72)
        for i in range(ropes):
            q = np.linspace(0, 2 * np.pi, (22, 10, 6)[level])[:-1]
            z = 0.115 + 0.052 * i
            out.append(self.rope(np.column_stack([0.232 * np.cos(q), 0.232 * np.sin(q), z + 0.012 * np.sin(q + i)]), 0.027, (6, 4, 3)[level], hemp, closed=True))
        return out

    def moored(self, level):
        """A bollard whose rope hangs over the edge, 45 cm behind it, and whose other end lies coiled on this side. The sea is at y > 0."""
        hemp = self.k.colour("rope_nylon", 0.72)
        t = np.linspace(0, 1, (18, 8, 4)[level])
        line = np.column_stack([0.21 + 0.10 * t, 0.10 + 0.46 * t, 0.17 - 0.12 * t**1.5])
        hang = [(0.325, 0.60, 0.02), (0.33, 0.625, -0.10), (0.33, 0.63, -0.75)]
        out = self.bollard(level, 3) + [self.rope(np.concatenate([line, hang]), 0.027, (6, 4, 3)[level], hemp)]
        # Down from the stone of the edge, which is 16 cm higher than the ground, to the coil.
        tail = [(-0.20, -0.10, 0.17), (-0.34, -0.28, 0.035), (-0.42, -0.44, 0.030), (-0.47, -0.52, -0.09), (-0.53, -0.62, -0.132), (-0.60, -0.90, -0.132)]
        out.append(self.rope(tail if level < 2 else tail[::2] + tail[-1:], 0.027, (6, 4, 3)[level], hemp))
        return out + [moved(one, (-1.0, -1.15, -0.16)) for one in self.coil(level, 0.42, 4, 0.027, "rope_nylon")]

    def coil(self, level, radius=0.36, turns=5, r=0.02, colour="rope_hemp", high=2):
        """A rope laid in rings on each other, each ring a little beside the last."""
        hemp = self.k.colour(colour, 0.80)
        if level == 2:
            top = 2 * r * high
            return [self.turned([(radius + r, 0), (radius * 0.9, top), (radius * 0.45, top), (radius * 0.35, 0)], 9, self.paint, hemp, wide=0.8)]
        rounds, steps = turns * high, (20, 9)[level]
        q = np.linspace(0, 2 * np.pi * rounds, rounds * steps + 1)
        where = q / (2 * np.pi)
        inwards = np.abs((where / turns) % 2 - 1)
        out = radius - (1 - inwards) * turns * 2.05 * r * 0.9
        wobble = 1 + 0.035 * np.sin(q * 0.37 + 1) + 0.02 * np.sin(1.7 * q)
        z = r + np.floor(where / turns).clip(0, high - 1) * 1.8 * r + 0.004 * np.sin(q * 2.3)
        points = np.column_stack([out * wobble * np.cos(q), out * wobble * np.sin(q), z])
        end = points[-1] + np.array([[0.10, 0.12, -r], [0.24, 0.16, -2 * r], [0.42, 0.10, -2 * r]])
        end[:, 2] = np.maximum(end[:, 2], r)
        return [self.rope(np.concatenate([points, end]), r, (5, 3)[level], hemp)]

    # ---- Nets

    def heap(self, level, wide=1.6, deep=1.2, high=0.55, seed=1, colour="net_green", floats=16):
        """Folds of net, thrown down in loops, with its rope and floats over it, and thin net round its foot."""
        rng = np.random.default_rng(seed)
        waves = [(rng.uniform(4, 9), rng.uniform(0, 6.3), rng.uniform(-3, 3), rng.uniform(0.5, 1)) for _ in range(5)]
        bumps = [(rng.uniform(-0.55, 0.55), rng.uniform(-0.55, 0.55), rng.uniform(0.25, 0.45), rng.uniform(0.15, 0.45)) for _ in range(6)]

        def height(x, y):
            """At places from -1 to 1."""
            r = np.hypot(x, y)
            base = np.clip(1 - r**2.2, 0, 1) ** 0.75
            # Loops of net laid over each other: round ridges with sharp creases between them.
            fold = sum(much * np.sqrt(np.abs(np.sin(f * (x * np.cos(a) + y * np.sin(a)) + s * r + 0.9 * np.sin(3 * x + a)))) for f, a, s, much in waves) / sum(wave[3] for wave in waves)
            return high * (base * (0.15 + 0.85 * fold) + sum(much * np.exp(-((x - bx) ** 2 + (y - by) ** 2) / size**2) for bx, by, size, much in bumps) * base * 0.6)

        rings, sides = ((18, 52), (7, 20), (4, 10))[level]
        r, q = np.linspace(0, 1, rings + 1)[:, None], np.linspace(0, 2 * np.pi, sides + 1)[None]
        jag = 1 + 0.10 * np.sin(3 * q + waves[0][1]) + 0.06 * np.sin(5 * q + waves[1][1])
        x, y = r * np.cos(q), r * np.sin(q)
        put = lambda x, y, more=0.0: np.stack(np.broadcast_arrays(wide / 2 * x * jag_at(x, y), deep / 2 * y * jag_at(x, y), height(x, y) + more), -1)
        jag_at = lambda x, y: 1 + 0.10 * np.sin(3 * np.arctan2(y, x) + waves[0][1]) + 0.06 * np.sin(5 * np.arctan2(y, x) + waves[1][1])
        place = put(x, y)
        place[-1, :, 2] = -0.06
        e = 0.03
        dx, dy = (height(x + e, y) - height(x - e, y)) / (e * wide), (height(x, y + e) - height(x, y - e)) / (e * deep)
        normal = np.stack([-dx, -dy, np.ones_like(dx)], -1)
        tone = self.faded(colour, 0.72 if colour == "net_orange" else 0.95)
        smooth = np.clip(1 - np.hypot(x, y) ** 2.2, 0, 1) ** 0.75 * high
        # Dark in the creases and at the foot.
        hollow = np.clip(0.30 + 0.55 * height(x, y) / np.maximum(smooth, 0.15 * high) + 0.25 * height(x, y) / high, 0.30, 1.2)
        uv = place[..., :2] / 0.5 + 6 + place[..., 2:] * 1.3
        out = [self.skin(place, normal, self.k.surface("rope_net"), tone * hollow[..., None], uv=uv)]
        if level < 2:
            # The thin net at the foot, flat on the stone.
            n = (18, 8)[level]
            q = np.linspace(0, 2 * np.pi, n + 1)
            edge = 1 + 0.28 * np.abs(np.sin(1.5 * q + 1)) + 0.08 * np.sin(6 * q)
            inner, outer = put(0.86 * np.cos(q), 0.86 * np.sin(q), 0.02), put(np.cos(q), np.sin(q)) * [[1, 1, 0]] * edge[:, None] + [0, 0, 0.012]
            out += self.on_net(np.stack([inner, outer]), np.broadcast_to([0, 0, 1.0], (2, n + 1, 3)), tone * 0.8, both=False)
            t = np.linspace(0, 1, (60, 22)[level])
            a, reach = 2 * np.pi * 1.6 * t + rng.uniform(0, 6), 0.80 - 0.42 * np.sin(3.1 * np.pi * t) ** 2
            line = put(reach * np.cos(a), reach * np.sin(a), 0.02)
            out.append(self.rope(line, 0.013, (4, 3)[level], self.k.colour("rope_hemp", 0.9)))
            for i in np.linspace(1, len(line) - 2, floats if level == 0 else floats // 2).astype(int):
                out.append(self.ball(line[i] + [0, 0, 0.022], 0.052, (7, 4)[level], (4, 2)[level], self.k.surface("plastic_worn"), self.k.colour("steel_orange" if colour != "net_orange" else "plastic_white", rng.uniform(0.6, 0.9)), 0.8))
        return out

    def drying(self, level, long=4.4, high=2.0, colour="net_green"):
        """Nets hung over a rail to dry."""
        wood, tone = self.k.surface("planks_grey"), self.k.colour("planks_grey", 0.8)
        out = []
        for x in (-long / 2, 0, long / 2):
            out += self.beam((x, -0.42, -0.1), (x, 0.03, high + 0.05), 0.09, wood, tone)
            out += self.beam((x, 0.42, -0.1), (x, -0.03, high + 0.05), 0.09, wood, tone)
        out += self.beam((-long / 2 - 0.25, 0, high), (long / 2 + 0.25, 0, high), 0.09, wood, tone)
        columns, rows = ((40, 6), (16, 3), (8, 2))[level]
        rng = np.random.default_rng(4)
        x = np.linspace(-long / 2 + 0.1, long / 2 - 0.1, columns)
        for part, (a, b) in enumerate(((0, 0.46), (0.52, 1))):
            mine = x[0] + (x[-1] - x[0]) * (a + (b - a) * np.linspace(0, 1, columns // 2 + 1))
            dye = self.faded((colour, "net_orange" if colour == "net_green" else "net_green")[part], 0.68 if part else 0.95)
            for side in (-1, 1):
                deep = 1.05 + 0.35 * np.sin(1.9 * mine + side + part) + 0.10 * np.sin(5.3 * mine)
                v = np.linspace(0, 1, rows + 1)[:, None]
                fold = 0.055 * np.sin(13 * mine + 2 * side) * v**0.6 + 0.03 * np.sin(29 * mine) * v
                place = np.stack(np.broadcast_arrays(mine[None], side * (0.055 + 0.10 * v) + fold, high + 0.055 - deep[None] * v), -1)
                slope = 0.7 * np.cos(13 * mine + 2 * side)
                normal = np.stack(np.broadcast_arrays(-slope[None] * v * side, np.full_like(mine, side)[None], 0.15), -1)
                # Two layers: a close one above, where the folds lie on each other, and the thin one below.
                close = rows // 2 + 1 if level < 2 else rows + 1
                out.append(self.skin(place[:close], normal[:close], self.k.surface("rope_net"), dye, 0.5))
                if level < 2:
                    out += self.on_net(place[close - 1 :], normal[close - 1 :], dye, 1.3)
        return out

    # ---- Lobster pots

    def pot(self, level, dye="net_green", size=(0.72, 0.46, 0.40)):
        """A half round cage of hoops and slats with a net over it."""
        long, wide, high = size
        wood, tone = self.k.surface("planks_grey"), self.k.colour("planks_grey", 0.95)
        dye = self.k.colour(dye, 0.75)
        arch = lambda n, more=0.0: np.array([((wide / 2 + more) * np.cos(q), 0.05 + (high - 0.05 + more) * np.sin(q) ** 0.8) for q in np.linspace(0, np.pi, n)])
        n = (9, 5, 4)[level]
        ring = arch(n)
        out = self.box((-long / 2, long / 2), (-wide / 2, wide / 2), (0, 0.05), wood, tone)
        x = np.array([-long / 2 + 0.02, long / 2 - 0.02])
        place = np.stack([np.column_stack([np.full(n, one), ring]) for one in x])
        normal = np.broadcast_to(np.column_stack([np.zeros(n), ring[:, 0] / wide, ring[:, 1] / high * 0.6]), place.shape)
        if level == 2:
            out.append(self.skin(place, normal, self.k.surface("rope_net"), np.asarray(dye) * 0.65, 0.5))
        else:
            out += self.on_net(place.transpose(1, 0, 2), normal.transpose(1, 0, 2), dye, 0.9, level == 0)
        for end, one in zip((-1, 1), x):
            # Its ends, as a fan.
            middle = np.array([[one, 0, 0.05]])
            fan = np.stack([np.broadcast_to(middle, (n, 3)), np.column_stack([np.full(n, one), ring])])
            way = np.broadcast_to([end, 0, 0.0], fan.shape)
            if level == 2:
                out.append(self.skin(fan, way, self.k.surface("rope_net"), np.asarray(dye) * 0.65, 0.5))
            else:
                out += self.on_net(fan, way, dye, 0.9, level == 0)
        if level < 2:
            for one in (-long / 2 + 0.015, 0, long / 2 - 0.015) if level == 0 else x:
                bent = arch(n, 0.006)
                out.append(self.tube(np.column_stack([np.full(n, one), bent]), 0.013, (5, 3)[level], wood, tone, wide=0.6))
            for q in np.linspace(0.18, 0.82, (6, 3)[level]) * np.pi:
                y, z = (wide / 2 + 0.016) * np.cos(q), 0.05 + (high - 0.034) * np.sin(q) ** 0.8
                out += self.beam((-long / 2, y, z), (long / 2, y, z), 0.022, wood, tone)
        return out

    def pots(self, level, layout, dyes=("net_green", "net_orange", "rope_net")):
        """`layout` has for each pot its place, its layer, and how it is turned in degrees."""
        out = []
        for i, (x, y, layer, turn) in enumerate(layout):
            out += [moved(one, (x, y, layer * 0.40), np.radians(turn), 1) for one in self.pot(level, dyes[i % len(dyes)])]
        return out

    # ---- Crates

    CRATE = (0.80, 0.45, 0.25)

    def crate(self, level, colour, name=0, inside=None):
        """Of plastic. `inside` is None below another crate, or a part of the sheet that one sees in it."""
        (long, wide, high), slope = self.CRATE, 0.018
        x, y, bx, by = long / 2, wide / 2, long / 2 - slope, wide / 2 - slope
        side = SIDES[name]
        low, top = [(-bx, -by), (bx, -by), (bx, by), (-bx, by)], [(-x, -y), (x, -y), (x, y), (-x, y)]
        out = []
        for i in range(4):
            j = (i + 1) % 4
            out.append(self.plate([(*low[i], 0), (*low[j], 0), (*top[j], high), (*top[i], high)], side if i % 2 == 0 else END, colour))
        if inside is None:
            return out
        # Its rim, and what is in it.
        rim, deep = 0.028, 0.055 if inside == FISH else high - 0.025
        inner = [(-x + rim, -y + rim), (x - rim, -y + rim), (x - rim, y - rim), (-x + rim, y - rim)]
        if level < 2:
            for i in range(4):
                j = (i + 1) % 4
                out.append(self.plate([(*top[i], high), (*top[j], high), (*inner[j], high), (*inner[i], high)], PLAIN, np.asarray(colour) * 1.06))
                out.append(self.plate([(*inner[j], high - deep), (*inner[i], high - deep), (*inner[i], high), (*inner[j], high)], PLAIN, np.asarray(colour) * 0.62, 0.45))
            corners = inner
        else:
            corners, deep = top, 0.0
        tint = (1, 1, 1) if inside == FISH else np.asarray(colour) * (1 if level < 2 else 0.75)
        out.append(self.plate([(*one, high - deep) for one in corners], inside, tint, 0.85 if inside == FISH else 0.5))
        return out

    def crates(self, level, stacks, seed=1):
        """`stacks` has for each its place, how it is turned in degrees, its colours from below up, and what is in the top one."""
        rng, out = np.random.default_rng(seed), []
        for x, y, turn, paints, inside in stacks:
            for i, paint_ in enumerate(paints):
                is_top = i == len(paints) - 1
                colour = self.faded(paint_, rng.uniform(0.75, 1.0))
                # Each a little beside the one below. They sit 1 cm in it.
                by, more = rng.normal(0, 0.009, 2) * min(i, 2), rng.normal(0, 1.3) * (i > 0)
                out += [moved(one, (x + by[0], y + by[1], i * 0.24), np.radians(turn + more + 180 * rng.integers(2))) for one in self.crate(level, colour, int(rng.integers(3)), inside if is_top else None)]
        return out

    # ---- Buoys

    def float_(self, level, centre, r, colour, lean=0.0):
        """A net float or fender: a ball of plastic with an eye."""
        out = [self.ball(centre, r, (14, 11, 7)[level], (8, 6, 4)[level], self.k.surface("plastic_worn"), colour)]
        if level == 0:
            q = np.linspace(0, 2 * np.pi, 9)[:-1]
            c = np.asarray(centre) + [r * np.sin(lean), 0, r * np.cos(lean)]
            out.append(self.tube(c + np.column_stack([0.045 * np.cos(q), 0 * q, 0.045 * np.sin(q) + 0.02]), 0.014, 5, self.k.surface("plastic_worn"), np.asarray(colour) * 0.5, closed=True))
        return out

    def floats(self, level, seed=2, count=8):
        """A heap of them, tied together."""
        rng, out = np.random.default_rng(seed), []
        paints = ("steel_orange", "plastic_white", "steel_orange", "plastic_yellow", "steel_oxide")
        spots = []
        for i in range(count):
            r = rng.uniform(0.17, 0.27)
            for _ in range(200):
                spot = np.array([*rng.uniform(-0.85, 0.85, 2) * (1, 0.6), r])
                if all(np.linalg.norm(spot - other) > 0.98 * (r + far) for other, far in spots):
                    break
            else:
                continue
            spots.append((spot, r))
            out += self.float_(level, spot, r, np.asarray(self.k.colour(paints[i % 5], rng.uniform(0.55, 0.85))), rng.uniform(-1, 1))
        # One on top of the two that are nearest to each other.
        a, b = min(((a, b) for i, a in enumerate(spots) for b in spots[:i]), key=lambda two: np.linalg.norm(two[0][0] - two[1][0]))
        middle, r = (a[0] + b[0]) / 2, 0.20
        away = np.linalg.norm(a[0] - b[0]) / 2
        out += self.float_(level, middle + [0, 0, np.sqrt(max((min(a[1], b[1]) + r) ** 2 - away**2, 0.01))], r, self.k.colour("steel_orange", 0.7), 0.4)
        if level < 2:
            line = np.array([[*spot[:2], 0.02] for spot, _ in spots]) + [0.16, -0.18, 0]
            t = np.linspace(0, len(line) - 1, (40, 14)[level])
            i = np.minimum(t.astype(int), len(line) - 2)
            line = line[i] + (line[i + 1] - line[i]) * (t - i)[:, None] + np.column_stack([0.06 * np.sin(5 * t), 0.06 * np.cos(4 * t), 0 * t])
            out.append(self.rope(line, 0.014, (4, 3)[level], self.k.colour("rope_nylon", 0.6)))
        return out

    def mark(self, level, colour="steel_yellow", topmark="cross"):
        """A buoy that marks the way into the harbour, brought ashore for new paint: 3.1 m high, on beams."""
        steel, rust = self.k.surface("steel_chipped"), self.k.surface("rust")
        tone, old = np.asarray(self.k.colour(colour, 0.62)), np.asarray(self.k.colour("steel_oxide", 0.9))
        weed = np.asarray(self.k.colour("weed"))
        sides = (24, 12, 8)[level]
        # Its body: weed and red lead below where the water was, paint above.
        out = [self.turned([(0.30, 0.18), (0.62, 0.38), (0.80, 0.56), (0.80, 0.80)], sides, rust, np.array([weed, weed, 0.5 * (weed + old), old])),
               self.turned([(0.80, 0.80), (0.80, 1.12), (0.74, 1.20), (0.30, 1.26), (0, 1.27)], sides, steel, tone)]
        if level < 2:
            out.append(self.turned([(0.80, 0.83), (0.87, 0.84), (0.87, 0.90), (0.80, 0.91)], sides, self.k.surface("rubber_old"), self.k.colour("rubber")))
        feet, tops = [(0.50 * np.cos(q), 0.50 * np.sin(q)) for q in np.arange(4) * np.pi / 2 + 0.6], [(0.17 * np.cos(q), 0.17 * np.sin(q)) for q in np.arange(4) * np.pi / 2 + 0.6]
        for i in range(4):
            out += self.beam((*feet[i], 1.18), (*tops[i], 2.45), 0.05, steel, tone)
            j = (i + 1) % 4
            for share in (0.35, 0.72) if level < 2 else (0.5,):
                a, b = (np.array([*feet[n], 1.18]) * (1 - share) + np.array([*tops[n], 2.45]) * share for n in (i, j))
                out += self.beam(a, b, 0.035, steel, tone)
        out += [self.turned([(0.20, 2.44), (0.20, 2.50), (0, 2.51)], (14, 8, 5)[level], steel, tone), self.turned([(0.075, 2.5), (0.085, 2.66), (0, 2.72)], (10, 6, 4)[level], self.k.surface("glass"), self.k.colour("glass"))]
        if topmark == "cross":
            for way in (-1, 1):
                out += self.beam((-0.20, 0, 2.90 - 0.20 * way), (0.20, 0, 2.90 + 0.20 * way), 0.06, steel, tone)
        else:
            out.append(self.turned([(0.17, 2.74), (0.17, 3.06), (0.0, 3.07)], (14, 8, 5)[level], steel, tone))
        out += self.beam((0, 0, 2.66), (0, 0, 2.92), 0.04, steel, tone)
        wood = self.k.surface("timber_beam")
        for y in (-0.36, 0.36):
            out += self.box((-0.85, 0.85), (y - 0.10, y + 0.10), (-0.1, 0.24), wood, self.k.colour("timber_beam", 0.9))
            for x in (-0.62, 0.62) if level < 2 else ():
                out += self.box((x - 0.07, x + 0.07), (y - 0.09, y + 0.09), (0.24, 0.38), wood, self.k.colour("timber_beam", 0.75))
        if level < 2:
            q = np.linspace(0, 2 * np.pi, (9, 6)[level])[:-1]
            for i in range((9, 5)[level]):
                # The chain that held it, on the ground beside it.
                x, y = 0.95 + 0.115 * i * (1, 1.8)[level], -0.55 - 0.22 * np.sin(0.8 * i * (1, 1.8)[level])
                flat = np.column_stack([0.085 * np.cos(q), 0.045 * np.sin(q), 0 * q]) if i % 2 else np.column_stack([0.085 * np.cos(q), 0 * q, 0.045 * np.sin(q) + 0.02])
                out.append(self.tube(flat + [x, y, 0.03], 0.017, (5, 3)[level], rust, self.k.colour("rust_dark"), closed=True))
        return out

    def poles(self, level):
        """Buoys on poles that mark where nets lie, leant together against a rail."""
        wood, tone = self.k.surface("timber_beam"), self.k.colour("timber_beam", 1.2)
        out = []
        for x in (-0.9, 0.9):
            out += self.beam((x, 0.25, -0.1), (x, 0.25, 1.15), 0.09, wood, tone)
        out += self.beam((-1.1, 0.25, 1.1), (1.1, 0.25, 1.1), 0.08, wood, tone)
        for i, (x, lean, paint_) in enumerate(((-0.72, 0.10, "steel_orange"), (-0.40, -0.05, "plastic_white"), (-0.05, 0.12, "steel_orange"), (0.34, 0.02, "plastic_yellow"), (0.66, -0.10, "steel_orange"))):
            foot, top = np.array([x, -0.38, 0]), np.array([x + lean, 0.52 - 0.02 * i, 2.35 - 0.13 * (i % 3)])
            out.append(self.tube([foot, top], 0.017, (6, 4, 3)[level], wood, self.k.colour("planks_raw", 0.7), wide=0.5))
            middle = foot + (top - foot) * (0.30 + 0.05 * (i % 2))
            out.append(self.ball(middle, 0.125, (10, 7, 5)[level], (6, 4, 3)[level], self.k.surface("plastic_worn"), self.k.colour(paint_, 0.70), 1.25))
            out.append(self.ball(foot + [0, 0, 0.07], 0.06, (6, 5, 4)[level], (4, 3, 2)[level], self.k.surface("rust"), self.k.colour("rust_dark")))
        return out

    # ---- The lifebuoy on its post, and the handcart

    def lifebuoy(self, level):
        """Its board looks to -y, 2.1 m high."""
        steel, wood = self.k.surface("steel_painted"), self.k.surface("planks_painted")
        out = [self.tube([(0, 0.06, -0.3), (0, 0.06, 2.02)], 0.035, (8, 6, 4)[level], steel, self.k.colour("galvanised", 0.8))]
        white = self.k.colour("wood_white", 0.62)
        out += self.box((-0.40, 0.40), (-0.005, 0.02), (0.92, 1.80), wood, white)
        out += self.box((-0.44, 0.44), (-0.16, 0.05), (1.80, 1.83), wood, white)
        out.append(self.plate([(-0.36, -0.012, 1.655), (0.36, -0.012, 1.655), (0.36, -0.012, 1.785), (-0.36, -0.012, 1.785)], BOARD, (1, 1, 1), 0.8))
        # Orange with four pale bands.
        steps, sides = (32, 16, 12)[level], (10, 6, 4)[level]
        orange, pale = np.asarray(self.k.colour("plastic_orange", 0.72)), np.asarray(self.k.colour("plastic_white", 0.85))
        for i in range(8):
            q = np.linspace(i, i + (1.36 if i % 2 == 0 else 0.64), steps // 8 + 1) + (0 if i % 2 == 0 else 0.36)
            q = q * np.pi / 4 - 0.18 * np.pi / 4 + np.pi / 4
            out.append(self.tube(np.column_stack([0.275 * np.cos(q), np.full_like(q, -0.075), 1.30 + 0.275 * np.sin(q)]), 0.062, sides, self.k.surface("plastic_worn"), orange if i % 2 == 0 else pale))
        if level < 2:
            # The line round it, tied at each band, and the long one below.
            q = np.linspace(0, 2 * np.pi, (41, 17)[level])[:-1]
            r = 0.345 + 0.030 * np.abs(np.sin(2 * q))
            out.append(self.rope(np.column_stack([r * np.cos(q), np.full_like(q, -0.09), 1.30 + r * np.sin(q)]), 0.008, (4, 3)[level], self.k.colour("rope_nylon", 0.8), closed=True))
            coil = [self.coil(level, 0.13, 3, 0.010, "rope_nylon")[0]]
            c, t = coil[0]
            c = c.copy()
            for first in (0, 5):
                c[:, first + 1], c[:, first + 2] = -c[:, first + 2].copy(), c[:, first + 1].copy()
            c[:, :3] += (0, -0.03, 1.02 - 0.05)
            out.append((c, t))
        return out

    def wheel(self, level, x, y, z, r):
        """It turns about x."""
        q = np.linspace(0, 2 * np.pi, (25, 13, 9)[level])[:-1]
        ring = lambda far: np.column_stack([np.full_like(q, x), y + far * np.cos(q), z + far * np.sin(q)])
        out = [self.tube(ring(r - 0.03), 0.032, (7, 4, 3)[level], self.k.surface("rubber_old"), self.k.colour("rubber"), closed=True)]
        steel, tone = self.k.surface("steel_painted"), self.k.colour("steel_grey", 0.7)
        if level < 2:
            out.append(self.tube(ring(r - 0.065), 0.016, (5, 3)[level], steel, tone, closed=True))
        for a in np.arange((8, 6, 4)[level]) * np.pi / (4, 3, 2)[level]:
            out += self.beam((x, y, z), (x, y + (r - 0.06) * np.cos(a), z + (r - 0.06) * np.sin(a)), 0.016, steel, tone)
        out.append(self.tube([(x - 0.05, y, z), (x + 0.05, y, z)], 0.035, (8, 5, 4)[level], steel, tone))
        return out

    def handcart(self, level, load=True):
        """A flat bed on two wheels, resting on its legs, with its handle to -x and two rows of crates."""
        wood, tone = self.k.surface("planks_grey"), self.k.colour("planks_grey", 0.95)
        steel, paint_ = self.k.surface("steel_chipped"), self.k.colour("wood_green", 0.7)
        out = self.box((-0.85, 0.85), (-0.42, 0.42), (0.50, 0.54), wood, tone)
        for y in (-0.43, 0.43):
            out += self.beam((-1.50, y * 0.80, 0.86), (-0.80, y, 0.49), 0.045, steel, paint_)
            out += self.beam((-0.80, y, 0.49), (0.86, y, 0.49), 0.055, steel, paint_)
            out += self.beam((-0.70, y * 0.9, 0.48), (-0.74, y * 0.9, 0), 0.04, steel, paint_)
            out += [self.across(one, 0.18, 0.33) for one in self.wheel(level, y * 1.24, 0, 0, 0.33)]
        out += self.beam((-1.50, -0.36, 0.86), (-1.50, 0.36, 0.86), 0.035, steel, paint_)
        out += self.beam((0.18, -0.52, 0.33), (0.18, 0.52, 0.33), 0.035, steel, paint_)
        for y in (-0.36, 0.36):
            out += self.beam((0.18, y, 0.33), (0.18, y, 0.49), 0.05, steel, paint_)
        out += self.beam((0.84, -0.42, 0.52), (0.84, -0.42, 0.92), 0.035, steel, paint_) + self.beam((0.84, 0.42, 0.52), (0.84, 0.42, 0.92), 0.035, steel, paint_)
        out += self.beam((0.84, -0.42, 0.90), (0.84, 0.42, 0.90), 0.035, steel, paint_)
        if load:
            stacks = [(0.56, 0, 90, ("plastic_blue", "plastic_white", "plastic_blue"), FLOOR), (0.08, 0, 91, ("plastic_white", "plastic_blue"), FISH), (-0.40, 0.02, 88, ("plastic_blue",), FISH)]
            out += [moved(one, (0, 0, 0.545)) for one in self.crates(level, stacks, 5)]
        return out

    @staticmethod
    def across(one, x, z):
        """What turns about x, turned to turn about y, with its middle at `x` and `z`."""
        c = one[0].copy()
        for first in (0, 5):
            c[:, first], c[:, first + 1] = one[0][:, first + 1], -one[0][:, first]
        c[:, 0] += x
        c[:, 2] += z
        return c, one[1]

    # ---- Gulls

    def body(self, level, rows, back, sides=None):
        """`rows` go from the bill to the tail: y, z, half its width, half its height, colour above, colour below."""
        rows = [row for i, row in enumerate(rows) if level < 2 or row[-1]]
        sides = sides or (12, 8, 6)[level]
        q = np.linspace(0, 2 * np.pi, sides + 1)
        y, z, w, h = (np.array([row[i] for row in rows], float)[:, None] for i in range(4))
        place = np.stack(np.broadcast_arrays(w * np.cos(q), y, z + h * np.sin(q)), -1)
        normal = np.stack(np.broadcast_arrays(np.cos(q) / np.maximum(w, 1e-3), -np.gradient(np.maximum(w, h), axis=0) / np.gradient(y, axis=0) / np.maximum(w, h) * 0.8, np.sin(q) / np.maximum(h, 1e-3)), -1)
        above = np.sin(q) > back
        colour = np.where(above[None, :, None], np.array([row[4] for row in rows])[:, None], np.array([row[5] for row in rows])[:, None])
        uv = np.broadcast_to(at(PLAIN, 0.5 + 0.4 * np.cos(q)[None], np.linspace(0, 1, len(rows))[:, None]), (*place.shape[:2], 2))
        return self.skin(place, normal, self.paint, colour, uv=uv, sees=np.clip(0.72 + 0.22 * unit(normal.reshape(-1, 3))[:, 2:3], 0.4, 0.95))

    def gull(self, level, sits=False, looks=0.0):
        """A herring gull, 56 cm long. `looks` turns its head, in degrees."""
        white, grey, black = (np.asarray(self.k.colour(name, much)) for name, much in (("paint_white", 0.95), ("paint_grey_blue", 0.58), ("iron", 0.45)))
        bill, pink = np.asarray(self.k.colour("steel_yellow", 0.95)), np.asarray(self.k.colour("paint_rose", 0.75))
        # The last number says whether it is there from afar, too.
        head = [(-0.300, 0.372, 0.002, 0.003, bill, bill, 1), (-0.285, 0.380, 0.007, 0.012, bill, bill, 0), (-0.243, 0.387, 0.010, 0.015, bill, bill, 0), (-0.242, 0.390, 0.018, 0.021, white, white, 1),
                (-0.222, 0.398, 0.034, 0.036, white, white, 0), (-0.190, 0.402, 0.042, 0.046, white, white, 1), (-0.158, 0.384, 0.041, 0.047, white, white, 0), (-0.128, 0.345, 0.046, 0.055, white, white, 0)]
        trunk = [(-0.128, 0.345, 0.046, 0.055, white, white, 1), (-0.085, 0.302, 0.068, 0.078, white, white, 0), (-0.045, 0.280, 0.080, 0.086, white, white, 1), (-0.040, 0.280, 0.081, 0.086, grey, white, 1), (0.03, 0.262, 0.086, 0.084, grey, white, 0),
                 (0.11, 0.252, 0.070, 0.068, grey, white, 1), (0.18, 0.250, 0.046, 0.042, grey, white, 0), (0.22, 0.250, 0.036, 0.022, white, white, 1), (0.30, 0.246, 0.042, 0.007, white, white, 0), (0.325, 0.245, 0.040, 0.003, white, white, 1)]
        neck = np.array([0, -0.150, 0])
        turn = lambda one: moved((one[0] - np.pad(neck, (0, one[0].shape[1] - 3)), one[1]), neck, np.radians(looks))
        out = [self.body(level, trunk, 0.10), turn(self.body(level, head, 0.0))]
        for side in (-1, 1):
            # The folded wing along its flank: grey, with black tips that cross above the tail.
            y, x, z, half = (np.array(row)[:, None] for row in ((-0.085, -0.03, 0.06, 0.16, 0.24, 0.30, 0.385), (0.058, 0.082, 0.088, 0.072, 0.046, 0.026, 0.004), (0.300, 0.292, 0.276, 0.268, 0.264, 0.264, 0.262), (0.012, 0.062, 0.070, 0.054, 0.032, 0.020, 0.004)))
            if level == 2:
                y, x, z, half = (row[[0, 2, 4, 6]] for row in (y, x, z, half))
            v = np.linspace(-1, 1, (6, 4, 3)[level])[None]
            place = np.stack(np.broadcast_arrays(side * (x + 0.010 - 0.022 * v**2 - 0.022 * np.maximum(v, 0)), y, z + half * v), -1)
            normal = np.stack(np.broadcast_arrays(side * (1.0 - 0.3 * np.abs(v)), 0 * y, 0.75 * v + 0.15), -1)
            tone = np.where(y[..., None] > 0.23, black, grey)
            out.append(self.skin(place, normal, self.paint, np.broadcast_to(tone, place.shape), uv=np.broadcast_to(at(PLAIN, 0.5, 0.5), (*place.shape[:2], 2)), sees=0.86))
            if level == 0:
                out.append(turn(self.ball((side * 0.0375, -0.214, 0.408), 0.0062, 5, 4, self.paint, black, 1.0)))
            if not sits:
                out.append(self.tube([(side * 0.030, 0.035, 0.20), (side * 0.032, 0.05, 0.105), (side * 0.034, 0.02, 0.008)], (0.0065, 0.0065, 0.009)[level], (5, 3, 3)[level], self.k.surface("plastic_worn"), pink))
                foot = np.array([(side * 0.034, 0.03, 0.012), (side * 0.034 - 0.024, -0.035, 0.004), (side * 0.034 + 0.024, -0.035, 0.004)])
                out.append(shape(foot, at(PLAIN, [0.4, 0.5, 0.6], 0.5), (0, 0, 1.0), 0.6, pink, self.paint, 1, facing(foot, np.broadcast_to([0, 0, 1.0], (3, 3)), [[0, 1, 2]])))
        if sits:
            out = [moved(one, (0, 0, -0.168)) for one in out]
        return out

    def glider(self, level, bend=1.0, bank=0.0):
        """On stiff wings, 1.4 m from tip to tip. Its middle is at 0, and it flies to -y."""
        white, grey, black = (np.asarray(self.k.colour(name, much)) for name, much in (("paint_white", 0.95), ("paint_grey_blue", 0.58), ("iron", 0.45)))
        bill = np.asarray(self.k.colour("steel_yellow", 0.95))
        rows = [(-0.300, -0.012, 0.002, 0.003, bill, bill, 1), (-0.245, 0.000, 0.010, 0.014, bill, bill, 0), (-0.244, 0.002, 0.017, 0.020, white, white, 1), (-0.205, 0.008, 0.040, 0.042, white, white, 1), (-0.150, 0.004, 0.044, 0.048, white, white, 0),
                (-0.080, 0, 0.066, 0.064, white, white, 1), (-0.075, 0, 0.066, 0.064, grey, white, 1), (0.02, 0, 0.066, 0.062, grey, white, 0), (0.12, 0, 0.044, 0.040, grey, white, 1), (0.17, 0, 0.034, 0.020, white, white, 0), (0.29, 0, 0.082, 0.005, white, white, 1), (0.31, 0, 0.076, 0.002, white, white, 1)]
        out = [self.body(level, rows, 0.25)]
        # Along a wing: how far out, its front edge, its depth, its height.
        keys = np.array([(0.03, -0.095, 0.185, 0.030), (0.14, -0.120, 0.185, 0.075), (0.28, -0.150, 0.165, 0.110), (0.36, -0.150, 0.155, 0.112), (0.47, -0.105, 0.135, 0.095), (0.575, -0.045, 0.105, 0.070), (0.58, -0.042, 0.103, 0.069), (0.65, 0.010, 0.066, 0.048), (0.70, 0.062, 0.018, 0.030)])
        if level == 2:
            keys = keys[[0, 2, 4, 6, 8]]
        v = np.linspace(0, 1, (6, 4, 3)[level])[None]
        far, front, deep, high = (keys[:, i : i + 1] for i in range(4))
        for side in (-1, 1):
            for up in (1, -1):
                thick = 0.011 * np.sin(np.pi * v**0.6) * deep / 0.185
                place = np.stack(np.broadcast_arrays(side * far, front + deep * v, high * bend + up * thick + 0.012 * np.sin(np.pi * v)), -1)
                normal = np.stack(np.broadcast_arrays(-side * 0.22 * np.gradient(high[:, 0])[:, None] / 0.05 * up, 0.25 * (v - 0.35) * up, float(up)), -1)
                tone = np.broadcast_to(np.where(keys[:, None, :1] > 0.578, black, grey if up > 0 else white * 0.9), place.shape).copy()
                if up > 0:
                    # A white edge behind.
                    tone[:, -1] = np.where(keys[:, :1] > 0.578, black, white)
                out.append(self.skin(place, normal, self.paint, tone, uv=np.broadcast_to(at(PLAIN, 0.5, 0.5), (*place.shape[:2], 2)), sees=0.95 if up > 0 else 0.62))
        c, s = np.cos(np.radians(bank)), np.sin(np.radians(bank))
        for i, (corners, t) in enumerate(out):
            corners = corners.copy()
            for first in (0, 5):
                x, z = corners[:, first].copy(), corners[:, first + 2].copy()
                corners[:, first], corners[:, first + 2] = c * x - s * z, s * x + c * z
            out[i] = corners, t
        return out


# ---- Heaps: what lies together where a cutter unloads, about 4 m along the edge. The sea is at y > 0.

BLUE, WHITE, YELLOW, GREEN = "plastic_blue", "plastic_white", "steel_yellow", "steel_green"


def landing_a(q, level):
    """Crates just brought ashore, a net and ropes."""
    stacks = [(-1.7, 0.35, 3, (BLUE, BLUE, WHITE, BLUE, BLUE, BLUE), FLOOR), (-0.82, 0.30, -2, (BLUE, BLUE, BLUE, BLUE), FLOOR), (-1.62, -0.24, 5, (WHITE, BLUE, WHITE), FISH),
              (-0.75, -0.28, -4, (WHITE, WHITE), FISH), (0.10, 0.22, 24, (BLUE,), FISH), (-2.62, 0.18, 86, (YELLOW, BLUE, BLUE, YELLOW, BLUE), FLOOR)]
    out = q.crates(level, stacks, 11)
    out += [moved(one, (1.45, 0.25, 0), 0.4) for one in q.heap(level, 1.9, 1.4, 0.62, 3)]
    return out + [moved(one, (0.45, -0.75, 0), 1.0) for one in q.coil(level)]


def landing_b(q, level):
    """Lobster pots, with floats and a coil."""
    row = [(-1.6 + 0.80 * i, 0.32, 0, 2 * (-1) ** i) for i in range(4)] + [(-1.55 + 0.80 * i, -0.18, 0, 3 * (-1) ** i) for i in range(3)]
    row += [(-1.2 + 0.80 * i, 0.30, 1, 3 * (-1) ** i) for i in range(3)] + [(-1.18, -0.14, 1, 5), (-0.78, 0.25, 2, -6), (0.30, 0.30, 2, 7), (1.55, -0.42, 0, 64)]
    out = q.pots(level, row)
    out += [moved(one, (2.75, 0.1, 0)) for one in q.floats(level, 2, 7)]
    return out + [moved(one, (0.85, -0.85, 0), 2.0) for one in q.coil(level, 0.34, 4, 0.018, "rope_nylon")]


def landing_c(q, level):
    """Nets, and what is left of the crates."""
    out = [moved(one, (-1.2, 0.2, 0), 0.2) for one in q.heap(level, 2.3, 1.5, 0.75, 7, "net_green", 20)]
    out += [moved(one, (0.75, 0.0, 0), -0.5) for one in q.heap(level, 1.5, 1.15, 0.46, 8, "net_orange", 12)]
    stacks = [(2.0, 0.35, 88, (WHITE, WHITE, BLUE, WHITE), FLOOR), (2.52, 0.30, 93, (BLUE, WHITE, BLUE, BLUE, WHITE, BLUE, BLUE), FLOOR), (2.1, -0.62, 20, (YELLOW, YELLOW), FLOOR)]
    return out + q.crates(level, stacks, 13)


def stacked(q, level):
    """Empty crates that wait for the next cutter, up to 2.2 m high."""
    rng = np.random.default_rng(6)
    stacks = []
    for i in range(5):
        for j in range(2):
            many = int(rng.integers(5, 10)) if j else int(rng.integers(2, 8))
            paints = tuple(rng.choice((BLUE, BLUE, BLUE, WHITE, YELLOW, GREEN), many))
            stacks.append((-1.8 + 0.88 * i + rng.uniform(-0.03, 0.03), -0.25 + 0.52 * j, rng.uniform(-3, 3), paints, FLOOR))
    return q.crates(level, stacks, 17)


def make(k):
    k.dice(19)
    q = Quay(k)
    every = lambda draw, *rest: [together(draw(level, *rest)) for level in range(3)]
    heap = lambda draw: [together(draw(q, level)) for level in range(3)]
    return {
        "bollard": every(q.bollard), "bollard_moored": every(q.moored), "net_green": every(q.heap, 2.0, 1.5, 0.66, 1), "net_orange": heap(lambda q, level: q.heap(level, 1.6, 1.2, 0.50, 2, "net_orange", 12) + [moved(one, (1.35, -0.3, 0), 2.0) for one in q.coil(level)]), "net_drying": every(q.drying),
        "landing_a": heap(landing_a), "landing_b": heap(landing_b), "landing_c": heap(landing_c), "crates": heap(stacked),
        "floats": heap(lambda q, level: q.floats(level, 5, 9) + [moved(one, (-1.35, -0.45, 0)) for one in q.coil(level, 0.46, 4, 0.03, "rope_nylon", 3)]), "mark_yellow": every(q.mark), "mark_green": every(q.mark, "steel_green", "can"), "poles": heap(lambda q, level: q.poles(level) + [moved(one, (1.65, 0.0, 0), 0.7) for one in q.coil(level)]),
        "lifebuoy": every(q.lifebuoy), "handcart": every(q.handcart),
        "gull_stands": every(q.gull), "gull_looks": every(q.gull, False, 70.0), "gull_sits": every(q.gull, True, -35.0),
        "gull_glides": every(q.glider), "gull_banks": every(q.glider, 0.7, 24.0),
    }
