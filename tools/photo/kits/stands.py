"""Grandstands, start gantry, footbridges, marshals' posts, advertising boards, camera towers and loudspeakers on masts.

Places and sizes are those of game/scenery/src/all/stands.rs, furniture.rs and signs.rs. `place_all` at the end is what the places of
each track call, so that both keep to the same numbers. Only `make` needs Blender.

Where people sit, for the group that makes them: in a unit of a stand, `u` m long, a stair of 1.3 m comes first along the track, and
then four blocks of eight seats. Seat i of block b is (b + (i + 0.5) / 8) * (u - 1.3) / 4 behind the stair. The feet of row r are at
front + r * rise above the ground at the stand's front, and the seat's middle is (r + 0.55) * tread behind that front. A seat is SEAT m
above the feet. These are the rows and places of `seats` in stands.rs.
"""
import sys
from pathlib import Path

import numpy as np

from lib.shapes import coded, shape, together

STAIR, BLOCKS, IN_BLOCK, SEAT = 1.3, 4, 8, 0.42
# The lap of the Rabenkamm is 4798.2 m long, so its stands before and after the start line are two, 5.5 m from each other.
# Name: distance where it begins, how long it is, side, how far its front is from the middle of the road, depth, height.
STANDS = {
    "rabenkamm": {"start": (4464.7, 328.0, -1, 21, 16, 11), "line": (0, 112, -1, 21, 16, 11), "talsohle": (2124.5, 161.3, -1, 22, 12, 8), "kessel": (3889.6, 101.4, 1, 38, 14, 9)},
    "moewenkai": {"promenade": (3123.9, 140.0, 1, 14, 12, 8)},
}
# How each unit lies: its length at the front, how its two ends are turned away from it in rad, and how much it rises, from its
# left end to its right one as seen from the track. `lies` finds them, and `place_all` refuses to build if they are others.
LIES = {
    "start": [(19.294, 0, 0, 0.0), (19.294, 0, 0, -0.06), (19.294, 0, 0, -0.12)],
    "line": [(18.667, 0, 0, -0.04), (18.667, 0, 0, -0.12)],
    "talsohle": [(17.922, 0, 0, 0.053), (17.798, -0.0044, 0.0013, -0.042), (17.293, -0.0164, 0.0122, -0.119), (16.759, -0.0285, 0.0242, -0.180),
                 (16.226, -0.0407, 0.0362, -0.225), (15.843, -0.0472, 0.0471, -0.268)],
    "kessel": [(21.552, 0.0115, -0.0222, -0.567), (24.077, 0.0462, -0.0542, -0.487), (24.735, 0.0594, -0.0584, -0.446), (22.945, 0.0403, -0.0301, -0.408), (20.632, 0.0077, -0.0017, -0.318)],
    "promenade": [(20.0, 0, 0, 0.005)],
}
# Between the middles of both feet, how far the lower one is below the higher one, and what is above the road.
GANTRY = {"rabenkamm": 17.6, "moewenkai": 18.664}
BRIDGE = {"rabenkamm": 43.164, "moewenkai": 19.14}
# How far the ground at its left leg and at its right one is below the higher of both.
GANTRY_LOW = {"rabenkamm": (0.295, 0.0), "moewenkai": (0.0, 0.295)}
GANTRY_CLEAR, BRIDGE_CLEAR = 5.6, 6.4
BRANDS, NAME = 8, 6
LEFT_NAME = {"rabenkamm": "RABENKAMM", "moewenkai": "MÖWENKAI"}


def sizes(stand):
    """How many units, how long one is, its rows, tread, front, rise and roof."""
    _, reach, _, _, depth, height = stand
    rows = min(18, max(2, round(depth / 1.05)))
    front = min(1.2, 0.4 * height)
    units = max(1, round(reach / (STAIR + BLOCKS * 4.4)))
    return units, reach / units, rows, depth / rows, front, (height - front) / rows, height + 3.4


# ---- Pictures

def worn(k, colour, seed, dirt=1.0):
    """A printed board after some summers: paler, with dust from below, streaks from its upper edge and small scratches."""
    rng = np.random.default_rng(seed)
    high, wide = colour.shape[:2]
    light = colour[..., :3] @ np.array([0.2126, 0.7152, 0.0722])
    c = 0.70 * (light[..., None] + 0.68 * (colour[..., :3] - light[..., None])) + 0.016

    def noise(across, down):
        raw = rng.standard_normal((down + 2, across + 2))
        y, x = np.linspace(0, down, high), np.linspace(0, across, wide)
        i, j = y.astype(int), x.astype(int)
        v, u = (y - i)[:, None], (x - j)[None]
        v, u = v * v * (3 - 2 * v), u * u * (3 - 2 * u)
        at = lambda a, b: raw[np.ix_(i + a, j + b)]
        return (at(0, 0) * (1 - u) + at(0, 1) * u) * (1 - v) + (at(1, 0) * (1 - u) + at(1, 1) * u) * v

    down = np.linspace(0, 1, high)[:, None]
    streaks = np.clip(noise(150, 2) - 0.7, 0, 1.5) * np.clip(1.1 - down, 0, 1) * 0.20
    dust = np.clip((down - 0.62) / 0.38, 0, 1) ** 1.6 * (0.24 + 0.10 * noise(40, 3))
    cloud = 1 + 0.045 * noise(14, 4) + 0.03 * noise(60, 16)
    grime = np.clip((streaks + dust) * dirt, 0, 0.6)[..., None]
    c = c * cloud[..., None] * (1 - grime) + np.array([0.115, 0.098, 0.074]) * grime
    # A dark edge, where the panel ends in its frame.
    y, x = np.mgrid[:high, :wide]
    edge = np.minimum(np.minimum(x, wide - 1 - x), np.minimum(y, high - 1 - y))
    c *= np.clip(0.55 + 0.45 * edge / 4, 0, 1)[..., None]
    return np.clip(c, 0.004, 0.55)


def pictures(k):
    """Three sheets: boards 0 to 3, boards 4, 5 and 7 with a flag's fields, and names, seats, mesh and small things."""
    root = Path(__file__).resolve().parents[3]
    sys.path.insert(0, str(root / "assets/beside"))
    # The game's own drawings of the made-up brands.
    import beside

    brands = [beside.board(number) for number in (0, 1, 2, 3, 4, 5, 7)]
    y, x = np.mgrid[:256, :1024]
    field = ((x // 128 + y // 128) % 2)[..., None] * np.array([0.62, 0.62, 0.60]) + 0.02
    one = k.add_sheet(coded(np.concatenate([worn(k, brands[i], 40 + i) for i in range(4)])))
    two = k.add_sheet(coded(np.concatenate([worn(k, brands[i], 40 + i) for i in (4, 5, 6)] + [worn(k, field, 50, 0.7)])))

    names = []
    for number, name in enumerate(LEFT_NAME.values()):
        on = beside.Picture(1024, 256, 256)
        on.lay(on.box(-3, -1, 3, 2), beside.BLUE)
        beside.write(on, name, 0, 0.30, 0.50, beside.WHITE, 0.19)
        on.lay(on.box(-3, -1, 3, 0.08), beside.WHITE)
        names.append(worn(k, on.finished(), 60 + number))
    # Eight shells of plastic beside each other, seen from in front, in a grey that corners colour.
    y, x = np.mgrid[:128, :1024]
    across, down = np.abs((x % 128) - 63.5) / 64, y / 128
    solid = np.minimum((0.84 - across) * 30, np.minimum((down - 0.03) * 30, (0.86 + 0.18 * (1 - down) - across) * 40)) > 0
    solid &= (np.maximum(across - 0.62, 0) / 0.22) ** 2 + (np.maximum(0.2 - down, 0) / 0.17) ** 2 < 1
    grip = (np.abs(down - 0.28) < 0.045) & (across < 0.22)
    grey = 0.20 * (1.12 - 0.45 * across**2 + 0.14 * (1 - down)) * np.random.default_rng(3).uniform(0.86, 1.12, 8)[x // 128]
    seats = np.dstack([np.where(grip, 0.03, grey)] * 3)
    # 4 by 1 m of wire mesh, with 6 cm from wire to wire, a little stronger than real, or it is gone from afar.
    y, x = np.mgrid[:256, :1024]
    wire = (np.minimum((x + y) % 16, (x - y) % 16) < 2)
    mesh = np.full((256, 1024, 3), 0.20) * np.where(wire, 1.0, 0.8)[..., None]
    # A horn, a lamp that is off, a grating, and a sign.
    y, x = np.mgrid[:128, :128]
    r = np.hypot(x - 63.5, y - 63.5) / 64
    horn = np.dstack([np.where(r > 0.86, 0.23, np.where(r < 0.26, 0.10, 0.045 + 0.13 * r**2))] * 3)
    horn_solid = r < 0.97
    ring = np.where(r > 0.86, 0.05, 0.020 + 0.035 * np.clip(1 - np.hypot(x - 50, y - 46) / 40, 0, 1))
    lamp = np.dstack([ring * np.where(r > 0.86, 1, tint) for tint in (0.36, 0.07, 0.07)])
    grate = (x % 16 < 5) | (y % 43 < 6)
    grating = np.full((128, 128, 3), 0.16)
    on = beside.Picture(640, 128, 128)
    on.lay(on.box(-9, -1, 9, 2), (0.05, 0.10, 0.18))
    beside.write(on, "TRIBÜNE", 0, 0.24, 0.52, beside.WHITE, 0.19, 0)
    sign = worn(k, on.finished(), 70, 0.6)
    colour = np.concatenate([*names, seats, mesh, np.concatenate([horn, lamp, grating, sign], 1)])
    colour = np.concatenate([colour, np.full((1024 - len(colour), 1024, 3), 0.2)])
    alpha = np.ones((1024, 1024, 1), np.float32)
    alpha[512:640, :, 0], alpha[640:896, :, 0] = solid, wire
    alpha[896:, :128, 0], alpha[896:, 128:256, 0], alpha[896:, 256:384, 0] = horn_solid, horn_solid, grate
    three = k.add_sheet(coded(colour), alpha)
    row = lambda sheet, top, high=0.25: (sheet, 0.0, top, 1.0, top + high)
    places = {0: row(one, 0), 1: row(one, 0.25), 2: row(one, 0.5), 3: row(one, 0.75), 4: row(two, 0), 5: row(two, 0.25), 7: row(two, 0.5)}
    places |= {"flag": row(two, 0.75), "rabenkamm": row(three, 0), "moewenkai": row(three, 0.25), "seats": row(three, 0.5, 0.125), "mesh": row(three, 0.625)}
    cell = lambda x0, x1: (three, x0 / 1024, 0.875, x1 / 1024, 1.0)
    return places | {"horn": cell(0, 128), "lamp": cell(128, 256), "grating": cell(256, 384), "tribune": cell(384, 1024)}


# ---- Shapes

class Works:
    """Steel, sheets and pictures. `s` is a `Solids`. In m, x to the right as seen from the track, y away from it, z up."""

    def __init__(self, s):
        self.s, self.k, self.pictures = s, s.k, pictures(s.k)
        k = s.k
        self.steel, self.sheet, self.rust = k.surface("steel_painted"), k.surface("steel_corrugated"), k.surface("rust")
        self.concrete, self.stained, self.plastic = k.surface("concrete_clean"), k.surface("concrete_stained"), k.surface("plastic_worn")
        self.zinc = k.colour("galvanised")
        # Bars thinner than this have three sides instead of four.
        self.slim = 0.045

    def show(self, name, corners, sees=0.9, paint=(1, 1, 1), part=(0, 1), normal=None):
        """A picture on a face: lower left, lower right, upper right, upper left. `part` is from where to where of its width."""
        sheet, left, top, right, bottom = self.pictures[name]
        e = 1.5 / 1024
        left, right = left + e + (right - left - 2 * e) * part[0], left + e + (right - left - 2 * e) * part[1]
        uv = [[left, bottom - e], [right, bottom - e], [right, top + e], [left, top + e]]
        c = np.asarray(corners, float)
        n = np.cross(c[1] - c[0], c[3] - c[0]) if normal is None else np.asarray(normal, float)
        n = n / np.linalg.norm(n)
        return [shape(c, uv, n, sees, paint, sheet, 1, [[0, 1, 2], [0, 2, 3]])]

    def disc(self, name, centre, right, up, radius, sees=0.9, sides=8):
        """A round picture, with its front to right x up."""
        sheet, left, top, r, bottom = self.pictures[name]
        q = (np.arange(sides) + 0.5) / sides * 2 * np.pi
        right, up = np.asarray(right, float), np.asarray(up, float)
        c = np.asarray(centre, float) + radius * (np.cos(q)[:, None] * right + np.sin(q)[:, None] * up)
        uv = np.column_stack([(left + r) / 2 + (r - left) / 2 * 0.95 * np.cos(q), (top + bottom) / 2 - (bottom - top) / 2 * 0.95 * np.sin(q)])
        return shape(c, uv, np.cross(right, up), sees, (1, 1, 1), sheet, 1, [[0, i, i + 1] for i in range(1, sides - 1)])

    def bar(self, a, b, thick, colour=None, sheet=None, sees=0.75):
        """Four sides, or three for thin ones, without its ends."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        along = (b - a) / max(np.linalg.norm(b - a), 1e-9)
        side = np.cross(along, (0, 0, 1.0) if abs(along[2]) < 0.9 else (1.0, 0, 0))
        side /= np.linalg.norm(side)
        up, sheet, n = np.cross(side, along), sheet or self.steel, 3 if thick < self.slim else 4
        q = (np.arange(n + 1) + 0.5) / n * 2 * np.pi
        out = np.cos(q)[:, None] * side + np.sin(q)[:, None] * up
        half = thick / 2 / np.cos(np.pi / n)
        place = np.concatenate([a + half * out, b + half * out])
        wide = self.k.wide(sheet)
        uv = np.concatenate([np.column_stack([np.arange(n + 1) * thick / wide, np.full(n + 1, v)]) for v in (0, min(np.linalg.norm(b - a) / wide, 15.8))])
        # Seen from outside counterclockwise.
        t = [w for i in range(n) for w in ([i, n + 1 + i + 1, i + 1], [i, n + 1 + i, n + 1 + i + 1])]
        shade = np.clip(sees + 0.22 * np.concatenate([out, out])[:, 2:3], 0.2, 1)
        return [shape(place, uv, np.concatenate([out, out]), shade, self.zinc if colour is None else colour, sheet, 1, t)]

    def panel(self, a, b, c, d, sheet, colour, sees=0.85, back=None):
        """A face, and what one sees of it from behind. The game draws both sides of all faces, so two in one plane would flicker:
        the one behind is 3 cm off."""
        out = [self.s.face([a, b, c, d], sheet, colour, None, sees)]
        if back is not None:
            a, b, c, d = (np.asarray(one, float) for one in (a, b, c, d))
            n = np.cross(b - a, d - a)
            off = 0.03 * n / np.linalg.norm(n)
            out.append(self.s.face([d - off, c - off, b - off, a - off], sheet, tuple(np.array(colour) * 0.9), None, back))
        return out

    def rail(self, a, b, posts, high=1.05, colour=None, middle=True, thick=0.045):
        """A railing between two places of a floor."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        up, out = np.array([0, 0, 1.0]), []
        for level in (high, 0.55 * high) if middle else (high,):
            out += self.bar(a + up * level, b + up * level, thick, colour)
        for i in range(posts + 1):
            foot = a + (b - a) * i / max(posts, 1)
            out += self.bar(foot, foot + up * high, thick, colour)
        return out

    def horn(self, at, way, size=0.32):
        """A loudspeaker that looks along `way`."""
        at, way = np.asarray(at, float), np.asarray(way, float) / np.linalg.norm(way)
        right = np.cross((0, 0, 1.0), way)
        right /= np.linalg.norm(right)
        up = np.cross(way, right)
        q = np.arange(9) / 8 * 2 * np.pi
        ring = np.cos(q)[:, None] * right + np.sin(q)[:, None] * up
        c = np.concatenate([at + size * ring, at - way * 0.42 + 0.07 * ring])
        t = [w for i in range(8) for w in ([i, 9 + i + 1, 9 + i], [i, i + 1, 9 + i + 1])]
        t = [[a, c_, b] for a, b, c_ in t]
        out = [shape(c, np.column_stack([np.tile(q, 2) * 0.1, np.repeat([0, 0.3], 9)]), np.concatenate([ring, ring]), 0.8, self.k.colour("plastic_white", 0.8), self.plastic, 1, t)]
        return out + [self.disc("horn", at + way * 0.002, right, up, size)]

    # ---- The grandstand

    def unit(self, stand, number, level):
        """One unit. `level` is 2 for near, 1 for the middle and 0 for afar."""
        _, u, rows, tread, front, rise, top = sizes(stand)
        side, depth, height = stand[2], stand[4], stand[5]
        s, k, half = self.s, self.k, u / 2
        rng = np.random.default_rng([28, number])
        out = []
        # From the stair, which comes first along the track, so on the right for whoever looks at a stand on the right.
        span = lambda a, b: (a - half, b - half) if side > 0 else (half - b, half - a)
        stair, seats = span(0, STAIR), span(STAIR, u)
        open_ = lambda row: 0.75 - 0.40 * row / rows
        old, plain = k.colour("concrete_old", 1.05), k.colour("concrete", 1.05)
        blue, white, grey = k.colour("steel_blue"), k.colour("steel_white", 0.9), k.colour("steel_grey", 0.9)
        level_face = lambda x, y0, y1, z, sheet, colour, sees: s.face([(x[0], y0, z), (x[1], y0, z), (x[1], y1, z), (x[0], y1, z)], sheet, colour, None, sees)
        upright = lambda x, y, z0, z1, sheet, colour, sees: s.face([(x[0], y, z0), (x[1], y, z0), (x[1], y, z1), (x[0], y, z1)], sheet, colour, None, sees)

        # What is below the first row: sheets of steel with a rail on top.
        out.append(upright((-half, half), 0, -0.6, front, self.sheet, blue, 0.75))
        out.append(level_face((-half, half), 0, 0.10, front + 0.012, self.steel, grey, 0.8))
        for row in range(rows):
            y, z, light = row * tread, front + row * rise, open_(row)
            parts = [(seats, 1, old)] + [(stair, 2 if level else 1, plain)]
            for x, steps, colour in parts:
                for step in range(steps):
                    a, b, up = y + step * tread / steps, y + (step + 1) * tread / steps, z + step * rise / steps
                    out.append(level_face(x, a, b, up, self.concrete, colour, 0.8 * light))
                    out.append(upright(x, b, up, up + rise / steps, self.stained if steps == 1 else self.concrete, colour, 0.6 * light))
                    if level == 2 and steps == 2:
                        # A yellow edge that many feet have been on.
                        out.append(level_face((x[0] + 0.05, x[1] - 0.05), a + 0.005, a + 0.055, up + 0.004, self.steel, k.colour("steel_yellow", 0.75), 0.8 * light))
        # Seats: blue, with one block of each stand's unit paler, as if it had been changed once.
        block = (u - STAIR) / BLOCKS
        paler = rng.integers(BLOCKS)
        blues, pales = k.colour("plastic_blue", 1.35), tuple(np.array(k.colour("plastic_white", 0.62)))
        for b in range(BLOCKS):
            x0, x1 = span(STAIR + b * block, STAIR + (b + 1) * block)
            for row in range(rows):
                y, z, light = (row + 0.55) * tread, front + row * rise, open_(row)
                fade = rng.uniform(0.85, 1.15)
                paint = np.array(pales if b == paler else blues) * fade
                paint = paint + (paint.mean() - paint) * rng.uniform(0.05, 0.3)
                if level == 2:
                    wide = (x1 - x0) / IN_BLOCK
                    for i in range(IN_BLOCK):
                        if rng.random() < 0.012:
                            continue
                        x, own = x0 + (i + 0.5) * wide, tuple(paint * rng.uniform(0.84, 1.12))
                        w = 0.215
                        out.append(s.face([(x - w, y - 0.20, z + SEAT), (x + w, y - 0.20, z + SEAT), (x + w, y + 0.20, z + SEAT - 0.03), (x - w, y + 0.20, z + SEAT - 0.03)], self.plastic, own, None, light))
                        out.append(s.face([(x - w, y - 0.20, z + SEAT - 0.07), (x + w, y - 0.20, z + SEAT - 0.07), (x + w, y - 0.20, z + SEAT), (x - w, y - 0.20, z + SEAT)], self.plastic, own, None, 0.8 * light))
                        back = [(x - w, y + 0.19, z + SEAT - 0.03), (x + w, y + 0.19, z + SEAT - 0.03), (x + 0.86 * w, y + 0.27, z + SEAT + 0.37), (x - 0.86 * w, y + 0.27, z + SEAT + 0.37)]
                        out.append(s.face(back, self.plastic, own, None, light))
                        out.append(s.face([(a, b + 0.025, c) for a, b, c in back[::-1]], self.plastic, own, None, 0.6 * light))
                    out += self.bar((x0, y + 0.05, z + SEAT - 0.10), (x1, y + 0.05, z + SEAT - 0.10), 0.05, grey, sees=0.4 * light)
                else:
                    # The same shells as a picture: seats, and backs. A picture's grey of 0.2 takes the paint as it is.
                    paint = tuple(paint)
                    low = [(x0, y - 0.20, z + SEAT - 0.02), (x1, y - 0.20, z + SEAT - 0.02), (x1, y + 0.20, z + SEAT), (x0, y + 0.20, z + SEAT)]
                    high = [(x0, y + 0.18, z + SEAT - 0.06), (x1, y + 0.18, z + SEAT - 0.06), (x1, y + 0.27, z + SEAT + 0.37), (x0, y + 0.27, z + SEAT + 0.37)]
                    out += self.show("seats", high, light, paint)
                    if level:
                        out.append(s.face(low, self.plastic, paint, None, light))
        # Below the rows: one sees it from behind, between the frames.
        below = rise + 0.10
        out.append(s.face([(half, 0.1, front - below), (-half, 0.1, front - below), (-half, depth, height - below), (half, depth, height - below)], self.stained, k.colour("concrete_stained", 0.8), None, 0.28))
        # The back: sheets above, open below, with a band of dirt where they end. They stand off the last step, which ends at `depth`.
        low, wall = 2.7, depth + 0.05
        out += self.panel((half, wall, low), (-half, wall, low), (-half, wall, top), (half, wall, top), self.sheet, k.colour("steel_blue_pale"), 0.85, 0.35)
        out.append(s.face([(half, depth + 0.08, low - 0.12), (-half, depth + 0.08, low - 0.12), (-half, depth + 0.08, low + 0.10), (half, depth + 0.08, low + 0.10)], self.steel, blue, None, 0.7))
        # The roof falls to the back: sheets, what one sees from below, and its edge.
        y0, y1, z0, z1 = 0.12 * depth, depth + 0.4, top + 0.9, top
        out.append(s.face([(-half, y0, z0), (half, y0, z0), (half, y1, z1), (-half, y1, z1)], self.sheet, k.colour("steel_grey", 1.05), None, 1.0))
        out.append(s.face([(half, y0, z0 - 0.06), (-half, y0, z0 - 0.06), (-half, y1, z1 - 0.06), (half, y1, z1 - 0.06)], self.sheet, k.colour("steel_white", 0.85), None, 0.55))
        out += self.panel((-half, y0, z0 - 0.38), (half, y0, z0 - 0.38), (half, y0, z0 + 0.02), (-half, y0, z0 + 0.02), self.steel, blue, 0.95, 0.4)
        out += self.bar((-half, y1 + 0.07, z1 - 0.06), (half, y1 + 0.07, z1 - 0.06), 0.14, k.colour("zinc", 0.8), sees=0.8)
        roof = lambda y: z0 + (z1 - z0) * (y - y0) / (y1 - y0)
        if level:
            for share in (0.10, 0.36, 0.62, 0.86) if level == 2 else (0.10, 0.5):
                y = y0 + share * (y1 - y0)
                out += self.bar((-half, y, roof(y) - 0.14), (half, y, roof(y) - 0.14), 0.14, white, sees=0.42)
        # Frames of steel: two for each unit.
        for n in range(2):
            x = span(0, u)[0] + u * (n + 0.25) / 2 * 1.0 if side > 0 else half - u * (n + 0.25) / 2
            back = depth - 0.35
            out += self.bar((x, back, height - 0.2), (x, back, top - 0.2), 0.20, white, self.steel, 0.55)
            out += self.bar((x, back, roof(back) - 0.32), (x, 0.13 * depth, roof(0.13 * depth) - 0.30), 0.20, white, self.steel, 0.45)
            out += self.bar((x, back, height + 0.6), (x, 0.55 * depth, roof(0.55 * depth) - 0.36), 0.11, white, self.steel, 0.45)
            # Below: columns, the beam that carries the rows, and braces.
            column = lambda y: front - below - 0.12 + (height - front) * y / depth
            for y in (0.5 * depth, depth - 0.25) if level else (depth - 0.25,):
                out += self.bar((x, y, -0.6), (x, y, column(y) - 0.1), 0.24, grey, self.steel, 0.45)
                out += self.bar((x, y, -0.6), (x, y, 0.3), 0.25, k.colour("rust"), self.rust, 0.4)
            if level:
                out += self.bar((x, 0.2, column(0.2)), (x, depth - 0.1, column(depth - 0.1)), 0.22, grey, self.steel, 0.3)
                out += self.bar((x, depth - 0.25, 0.3), (x, 0.5 * depth, column(0.5 * depth) - 0.3), 0.09, grey, sees=0.4)
                next_ = x + side * u / 2
                if n == 0:
                    out += self.bar((x, depth - 0.25, 0.3), (next_, depth - 0.25, low + 0.4), 0.07, grey, sees=0.5)
                    out += self.bar((next_, depth - 0.25, 0.3), (x, depth - 0.25, low + 0.4), 0.07, grey, sees=0.5)
        # The rail before the first row, and one in the middle of the stair.
        if level == 2:
            for b in range(BLOCKS):
                x0, x1 = span(b * u / BLOCKS, (b + 1) * u / BLOCKS)
                out += self.rail((x0, 0.08, front), (x1, 0.08, front), 3)
            middle = sum(stair) / 2
            for row in range(0, rows - 1, 2):
                a, b = (middle, (row + 0.3) * tread, front + row * rise), (middle, (row + 1.7) * tread, front + (row + 1.4) * rise)
                for foot in (a, b):
                    out += self.bar(foot, (foot[0], foot[1], foot[2] + 0.95), 0.045, sees=0.6)
                out += self.bar((a[0], a[1], a[2] + 0.95), (b[0], b[1], b[2] + 0.95), 0.045, sees=0.6)
        else:
            out += self.rail((-half, 0.08, front), (half, 0.08, front), 6 if level else 0, thick=0.05)
        # A pair of loudspeakers and a lamp below the roof's edge, a drain behind, and a sign on every second one.
        if level:
            x = span(0, u)[0] + u / 2
            for turn in (-0.6, 0.6):
                out += self.horn((x + turn * 0.6, y0 + 0.35, z0 - 0.62), (np.sin(turn), -0.45, -0.75), 0.24)
            out += self.bar((x, y0 + 0.4, z0 - 0.1), (x, y0 + 0.4, z0 - 0.6), 0.05, grey)
            out += self.bar((half - 0.3, depth + 0.16, -0.6), (half - 0.3, depth + 0.16, z1 - 0.1), 0.11, k.colour("zinc", 0.75), sees=0.7)
        if number % 2 == 0:
            out += self.show("tribune", [(2.0, depth + 0.10, 4.2), (-2.0, depth + 0.10, 4.2), (-2.0, depth + 0.10, 5.0), (2.0, depth + 0.10, 5.0)])
        return together(out)

    def end(self, stand, way):
        """Closes a stand's left end, with `way` -1, or its right one: sheets below the rows, and a mesh beside the people."""
        _, _, rows, tread, front, rise, top = sizes(stand)
        depth, height, s, k = stand[4], stand[5], self.s, self.k
        out, pale, blue = [], k.colour("steel_blue_pale", 0.95), k.colour("steel_blue")
        slope = lambda y: front + (height - rise + 0.02 - front) * min(y / (depth - tread), 1)
        for x, order, sees in ((-0.03 * way, -way, 0.4),):
            for line in ([(0, -0.6), (depth, -0.6), (depth, height), (depth - tread, height - rise + 0.02), (0, front)], [(depth - 2 * tread, height), (depth, height), (depth, top), (depth - 2 * tread, top)]):
                face = [(x, y, z) for y, z in line]
                out.append(s.face(face if order > 0 else face[::-1], self.sheet, pale, None, sees))
        out += self.weathered(way, depth, slope, height, top, depth - 2 * tread)
        # The rail up the side.
        a, b = np.array((0, 0.05, front)), np.array((0, depth - tread, height - rise))
        out += self.rail(a, b, 7, 1.1, k.colour("steel_white", 0.9))
        # The roof's edge.
        y0, y1 = 0.12 * depth, depth + 0.4
        for x, order in ((0.03 * way, way), (-0.03 * way, -way)):
            face = [(x, y0, top + 0.52), (x, y1, top - 0.38), (x, y1, top + 0.02), (x, y0, top + 0.92)]
            out.append(s.face(face if order > 0 else face[::-1], self.steel, blue, None, 0.9))
        return together(out)

    def weathered(self, way, depth, slope, height, top, screen):
        """The outside of a stand's end: sheets of about 1.1 m beside each other, no two as faded, with streaks from the rain below
        each edge, dirt from the ground, strips over the seams, and bolts that have rusted."""
        k, out, rng = self.k, [], np.random.default_rng([28, 7, way + 1, int(10 * depth)])
        pale, dirt, rust = np.array(k.colour("steel_blue_pale", 0.95)), np.array(k.colour("concrete_stained", 0.42)), np.array(k.colour("rust", 0.8))
        wide, count, x = self.k.wide(self.sheet), round(depth / 1.1), 0.03 * way
        edges = np.linspace(0, depth, count + 1)

        def strip(y0, y1, levels, sheet, off=0.0):
            """From below: how high at both sides, the colour, and how much sky it sees."""
            c = np.array([(x + off * way, y, z) for low, high, *_ in levels for y, z in ((y0, low), (y1, high))])
            paint = np.repeat([one[2] for one in levels], 2, 0)
            sees = np.repeat([one[3] for one in levels], 2)[:, None]
            t = [w for i in range(0, 2 * len(levels) - 2, 2) for w in ([i, i + 1, i + 3], [i, i + 3, i + 2])]
            uv = np.column_stack([way * c[:, 1], -c[:, 2]]) / wide
            out.append(shape(c, uv, (way, 0, 0), sees, paint, sheet, 1, t if way > 0 else [w[::-1] for w in t]))

        for i, (y0, y1) in enumerate(zip(edges[:-1], edges[1:])):
            own = pale * rng.uniform(0.76, 1.08)
            own = own + (own.mean() - own) * rng.uniform(0, 0.25)
            soiled = lambda share: own * (1 - share) + dirt * share
            # Below the steps, and beside the last rows up to the roof.
            for low, high in (((-0.6, -0.6), (slope(y0), slope(y1))),) + ((((height, height), (top, top)),) if y0 > screen - 0.6 else ()):
                rise = max(high[0] - low[0], 0.1), max(high[1] - low[1], 0.1)
                at = lambda share: (low[0] + rise[0] * share, low[1] + rise[1] * share)
                foot = 0.75 if low[0] < 0 else 0.30
                ran = rng.uniform(0.18, 0.45)
                strip(y0, y1, [(*at(0), soiled(foot), 0.62), (*at(0.22), soiled(0.20), 0.75), (*at(0.62), own, 0.8), (*at(1), soiled(ran), 0.8)], self.sheet)
                # A streak or two, darkest where the water comes over the edge.
                for _ in range(rng.integers(1, 4)):
                    y, w, end = rng.uniform(y0 + 0.1, y1 - 0.25), rng.uniform(0.07, 0.22), rng.uniform(0.15, 0.65)
                    part = lambda share: tuple(low[n] + rise[n] * share for n in (0, 1))
                    strip(y, y + w, [(*(min(part(end)),) * 2, soiled(0.1), 0.78), (*(min(part(0.98)),) * 2, soiled(0.88), 0.72)], self.sheet, 0.006)
            if i:
                # The strip over the seam, and its bolts.
                end = slope(y0) - 0.02
                strip(y0 - 0.045, y0 + 0.045, [(-0.6, -0.6, soiled(0.8), 0.6), (end * 0.4, end * 0.4, own * 0.72, 0.75), (end, end, own * 0.80, 0.8)], self.steel, 0.022)
                for z in np.arange(0.45, end - 0.1, 1.5):
                    strip(y0 - 0.022, y0 + 0.022, [(z, z, rust, 0.75), (z + 0.045, z + 0.045, rust, 0.75)], self.steel, 0.030)
                    strip(y0 - 0.016, y0 + 0.016, [(z - 0.32, z - 0.32, soiled(0.3), 0.75), (z, z, rust * 0.8 + own * 0.2, 0.75)], self.steel, 0.027)
        return out

    # ---- Over the road. x goes to the right for whoever comes, and y ahead.

    def gantry(self, track, level):
        """A beam of lattice on two legs, with the track's name and the lamps of the start. 0 is where the higher leg stands."""
        k, half, high = self.k, GANTRY[track] / 2, 1.6
        base, deep, grey = GANTRY_CLEAR, 0.45, k.colour("galvanised", 0.9)
        out = []
        for x, low in zip((-half, half), GANTRY_LOW[track]):
            for y in (-deep, deep):
                out += self.bar((x, y, -0.6 - low), (x, y, base + high), 0.12, grey, sees=0.75)
            count = 7 if level else 4
            for i in range(count):
                z0, z1 = base * i / count, base * (i + 1) / count
                y = deep if i % 2 else -deep
                out += self.bar((x, -y, z0), (x, y, z1), 0.05, grey) + self.bar((x, -deep, z1), (x, deep, z1), 0.05, grey)
            out += self.s.box((x - 0.3, x + 0.3), (-0.75, 0.75), (-0.6 - low, 0.10 - low), self.concrete, k.colour("concrete_old"))
        for y in (-deep, deep):
            for z in (base + 0.05, base + high - 0.05):
                out += self.bar((-half - 0.06, y, z), (half + 0.06, y, z), 0.11, grey)
        bays = 12 if level else 6
        for i in range(bays):
            x0, x1 = -half + 2 * half * i / bays, -half + 2 * half * (i + 1) / bays
            for z in (base + 0.05, base + high - 0.05):
                out += self.bar((x0, -deep, z), (x1, deep, z), 0.045, grey, sees=0.5)
            if level:
                for y in (-deep, deep):
                    out += self.bar((x0, y, base + (0.05 if i % 2 else high - 0.05)), (x1, y, base + (high - 0.05 if i % 2 else 0.05)), 0.05, grey, sees=0.5)
        # Panels before the lattice: the name in the middle, and a flag's fields beside it. Both sides have them.
        sign, field = 4 * high, 0.8
        fields = int((half - sign / 2 - 0.15) / field)
        for way in (-1, 1):
            y = way * (deep + 0.08)
            at = lambda x, z: (-way * x, y, base + z)
            quad = lambda x0, x1: [at(x0, 0), at(x1, 0), at(x1, high), at(x0, high)]
            out += self.show(track, quad(-sign / 2, sign / 2), 0.9)
            for x0 in (sign / 2, -sign / 2 - fields * field):
                if fields:
                    out += self.show("flag", quad(x0, x0 + fields * field), 0.9, part=(0, fields / 8))
            # Their back, through the lattice.
            wide = sign / 2 + fields * field
            back = [(-way * x, y - way * 0.03, base + z) for x, z in ((wide, 0), (-wide, 0), (-wide, high), (wide, high))]
            out.append(self.s.face(back, self.steel, k.colour("steel_grey", 0.8), None, 0.35))
        # The lamps, exactly where the game has them: they are off, since the display shows the start.
        dark = k.colour("steel_graphite", 0.45)
        out += self.s.box((-1.6, 1.6), (-deep - 0.12, -deep + 0.12), (base - 0.62, base - 0.07), self.steel, dark, sees=0.8)
        for number in range(5):
            x, y, z = 0.6 * number - 1.2, -deep - 0.13, base - 0.35
            out.append(self.disc("lamp", (x, y, z), (1, 0, 0), (0, 0, 1), 0.21, 0.9, 12 if level else 8))
            if level:
                # A small roof over each one.
                out += self.panel((x - 0.19, y, z + 0.12), (x - 0.19, y - 0.18, z + 0.12), (x, y - 0.20, z + 0.24), (x, y, z + 0.24), self.steel, dark, 0.8, 0.4)
                out += self.panel((x, y, z + 0.24), (x, y - 0.20, z + 0.24), (x + 0.19, y - 0.18, z + 0.12), (x + 0.19, y, z + 0.12), self.steel, dark, 0.8, 0.4)
        for x in (-1.45, 1.45):
            out += self.bar((x, -deep, base - 0.1), (x, -deep, base + 0.05), 0.08, grey)
        return together(out)

    def bridge(self, track, number, level):
        """A footbridge between two lattice girders, with a tower of stairs at each end."""
        k, s, half, up, high, deep = self.k, self.s, BRIDGE[track] / 2, BRIDGE_CLEAR, 1.7, 1.4
        white, grey, blue = k.colour("steel_white", 0.85), k.colour("steel_grey", 0.9), k.colour("steel_blue")
        out, end = [], half + 0.95
        # From afar without what nobody on the road sees: it costs 0.1 ms else. They all come from where y is negative.
        self.slim = 0.045 if level == 2 else 0.17
        # The floor, and what one sees of it from the road.
        if level == 2:
            out.append(s.face([(-end, -deep, up + 0.28), (end, -deep, up + 0.28), (end, deep, up + 0.28), (-end, deep, up + 0.28)], self.stained, k.colour("concrete_old"), None, 0.7))
        out.append(s.face([(-end, deep, up + 0.14), (end, deep, up + 0.14), (end, -deep, up + 0.14), (-end, -deep, up + 0.14)], self.sheet, k.colour("steel_grey", 0.8), None, 0.4))
        bays = max(4, round(2 * half / 2.6))
        bays += bays % 2
        for y in (-deep, deep):
            out += self.bar((-end, y, up + 0.12), (end, y, up + 0.12), 0.24, blue, self.steel, 0.65)
            out += self.bar((-end, y, up + high), (end, y, up + high), 0.16, blue, sees=0.75)
            for i in range(bays + 1):
                x = -half + 2 * half * i / bays
                out += self.bar((x, y, up + 0.2), (x, y, up + high), 0.10, blue, sees=0.7)
                if i < bays:
                    z = (up + 0.2, up + high) if (i < bays / 2) else (up + high, up + 0.2)
                    out += self.bar((x, y, z[1]), (x + 2 * half / bays, y, z[0]), 0.08, blue, sees=0.7)
            # Mesh above the girder, so that nobody drops anything on the road.
            for i in range(round(2 * half / 4) if level == 2 or y < 0 else 0):
                wide = 2 * half / round(2 * half / 4)
                x0 = -half + i * wide
                out += self.show("mesh", [(x0, y, up + high), (x0 + wide, y, up + high), (x0 + wide, y, up + high + 1.0), (x0, y, up + high + 1.0)], 0.85)
            out += self.bar((-end, y, up + high + 1.0), (end, y, up + high + 1.0), 0.06, grey)
        for i in range(0, bays + 1 if level else 0, 3 - level):
            x = -half + 2 * half * i / bays
            out += self.bar((x, -deep, up + 0.06), (x, deep, up + 0.06), 0.12, grey, sees=0.35)
        # The same boards as before, before the girders.
        long = 4 * high
        for way, brand in ((-1, number), (1, number + 3)):
            for right in (-0.5, 0.5):
                middle, y = right * (long + 0.4), way * (deep + 0.14)
                x = lambda a: middle - way * a
                corners = [(x(-long / 2), y, up), (x(long / 2), y, up), (x(long / 2), y, up + high), (x(-long / 2), y, up + high)]
                shown = brand + (1 if right > 0 else 0)
                out += self.show(track if shown % BRANDS == NAME else shown % BRANDS, corners, 0.9)
                # From behind, for whoever stands on it.
                if level == 2:
                    out.append(s.face([(a, b - way * 0.03, c) for a, b, c in corners[::-1]], self.steel, k.colour("steel_grey", 0.7), None, 0.5))
        for way in (-1, 1):
            out += self.stairs(way * half, way, up + 0.28, level)
        self.slim = 0.045
        return together(out)

    def stairs(self, x, way, top, level):
        """A tower 3.8 m along the road and 2 m across, whose stairs go up between four posts."""
        k, s, out = self.k, self.s, []
        white, grey = k.colour("steel_white", 0.8), k.colour("galvanised", 0.85)
        x0, x1, y0, y1 = x - 0.95, x + 0.95, -1.85, 1.85
        for a in (x0, x1):
            for b in (y0, y1):
                out += self.bar((a, b, -0.6), (a, b, top + 2.45), 0.16, white, self.steel, 0.75)
                out += self.bar((a, b, -0.6), (a, b, 0.35), 0.17, k.colour("rust"), self.rust, 0.6)
        flights = 4
        rise = top / flights
        for n in range(flights):
            z, sign = n * rise, 1 if n % 2 else -1
            lane = x + 0.46 * sign
            a, b = (lane, -sign * 1.05, z), (lane, sign * 1.05, z + rise)
            for side in (-0.42, 0.42):
                out += self.bar((a[0] + side, a[1], a[2]), (b[0] + side, b[1], b[2]), 0.12, grey, sees=0.55)
                if level:
                    out += self.bar((a[0] + side, a[1], a[2] + 1.0), (b[0] + side, b[1], b[2] + 1.0), 0.045, grey, sees=0.6)
            for i in range(9 if level else 0):
                share = (i + 0.5) / 9
                y, up = a[1] + (b[1] - a[1]) * share, z + rise * (i + 1) / 10
                step = [(lane - 0.4, y - 0.14, up), (lane + 0.4, y - 0.14, up), (lane + 0.4, y + 0.14, up), (lane - 0.4, y + 0.14, up)]
                out.append(s.face(step, self.steel, grey, None, 0.5))
            if not level:
                slope = [(lane - 0.4, a[1], a[2]), (lane + 0.4, a[1], a[2]), (lane + 0.4, b[1], b[2]), (lane - 0.4, b[1], b[2])]
                out.append(s.face(slope, self.steel, grey, None, 0.42))
            # Where one turns.
            y = (sign * 1.05, sign * 1.85)
            out += s.box((x0, x1), (min(y), max(y)), (z + rise - 0.08, z + rise), self.steel, grey, sees=0.5)
        # Mesh on the long sides, in pieces of 4 by 1 m, and a roof.
        sheets = int((top + 1.2) // 1.0)
        for a in (x0 - 0.06, x1 + 0.06):
            if level < 2:
                # From further away a mesh would close up.
                for n in range(2, sheets + 2, 2):
                    out += self.bar((a, y0, n), (a, y1, n), 0.045, grey, sees=0.7)
                continue
            for n in range(2, sheets + 1):
                out += self.show("mesh", [(a, y0, n - 0.02), (a, y1, n - 0.02), (a, y1, n + 0.98), (a, y0, n + 0.98)], 0.8, part=(0, 0.93))
        roof = [(x0 - 0.25, y0 - 0.25, top + 2.5), (x1 + 0.25, y0 - 0.25, top + 2.5), (x1 + 0.25, y1 + 0.25, top + 2.62), (x0 - 0.25, y1 + 0.25, top + 2.62)]
        return out + self.panel(*roof, self.sheet, k.colour("steel_blue_pale"), 1.0, 0.45)

    # ---- Small ones

    def post(self, side, level):
        """A marshals' post: 0 is at the wall's face, and its floor 0.75 m up. `side` is 1 on the left of the track."""
        k, s, out = self.k, self.s, []
        half, near, far, floor, pole = 1.6, 1.3, 3.3, 0.75, 2.3
        white, orange, grey = k.colour("steel_white", 0.9), k.colour("steel_orange", 0.95), k.colour("galvanised", 0.9)
        out += s.box((-half, half), (near, far), (floor - 0.12, floor), self.stained, k.colour("planks_grey"), sees=0.7)
        for x in (-half + 0.05, half - 0.05):
            for y in (near + 0.05, far - 0.05):
                out += self.bar((x, y, -0.6), (x, y, floor + 2.5), 0.08, white, self.steel, 0.7)
            out += self.bar((x, near + 0.05, floor + 1.0), (x, far, floor + 1.0), 0.05, orange) + self.bar((x, near + 0.05, floor + 0.5), (x, far, floor + 0.5), 0.05, orange)
        out += self.bar((-half, near + 0.05, floor + 1.0), (half, near + 0.05, floor + 1.0), 0.06, orange)
        # Its front is a sheet of wood up to the knees, and its roof one of steel that leans back.
        out += self.panel((-half, near + 0.02, floor), (half, near + 0.02, floor), (half, near + 0.02, floor + 0.62), (-half, near + 0.02, floor + 0.62), k.surface("planks_painted"), orange, 0.85, 0.5)
        z0, z1, a, b = floor + 2.66, floor + 2.50, near - 0.25, far + 0.25
        roof = [(-half - 0.2, a, z0), (half + 0.2, a, z0), (half + 0.2, b, z1), (-half - 0.2, b, z1)]
        out += self.panel(*roof, self.sheet, orange, 1.0, 0.45)
        out += self.panel((-half - 0.2, a, z0 - 0.13), (half + 0.2, a, z0 - 0.13), (half + 0.2, a, z0), (-half - 0.2, a, z0), self.steel, orange, 0.9, 0.4)
        out += self.panel((half, far - 0.05, floor), (-half, far - 0.05, floor), (-half, far - 0.05, floor + 2.5), (half, far - 0.05, floor + 2.5), self.sheet, white, 0.8, 0.5)
        # The panel of lights for whoever comes, all of them off.
        x, dark = -side * pole, k.colour("steel_graphite", 0.45)
        out += self.bar((x, near, -0.6), (x, near, floor + 2.6), 0.10, grey)
        out += s.box((x - 0.08, x + 0.08), (near - 0.55, near + 0.35), (floor + 1.7, floor + 2.6), self.steel, dark, sees=0.85)
        for row in range(3):
            for column in range(3):
                at = (x - side * 0.085, near - 0.38 + 0.28 * column, floor + 1.91 + 0.28 * row)
                out.append(self.disc("lamp", at, (0, -side, 0), (0, 0, 1), 0.11, 0.9, 6))
        # Steps behind, extinguishers in a row, and a broom.
        if level:
            for step in range(3):
                out += s.box((half - 0.95, half - 0.15), (far + 0.02 + 0.25 * step, far + 0.27 + 0.25 * step), (-0.6, floor - 0.2 * (step + 1)), self.steel, grey, sees=0.6)
            for i in range(3):
                at = (-half + 0.35 + 0.28 * i, far - 0.28, floor)
                out += s.log(at, (at[0], at[1], floor + 0.5), 0.09, 8, self.plastic, None, k.colour("plastic_red"), sees=0.6)
                out += self.bar((at[0], at[1], floor + 0.5), (at[0], at[1], floor + 0.62), 0.05, dark)
            out += self.bar((half - 0.3, far - 0.2, floor), (half - 0.45, far - 0.09, floor + 1.5), 0.035, k.colour("planks_raw"))
            out += s.box((half - 0.5, half - 0.1), (far - 0.24, far - 0.16), (floor, floor + 0.1), self.plastic, dark, sees=0.5)
            # A box for the radio on the back.
            out += s.box((-0.25, 0.25), (far - 0.25, far - 0.06), (floor + 1.2, floor + 1.75), self.steel, k.colour("steel_grey"), sees=0.6)
        return together(out)

    def board(self, name, stands):
        """4 by 1 m. One that `stands` has a frame and two posts, and 0 is below its lower edge. Others lie on a wall."""
        k, s, out = self.k, self.s, []
        if not stands:
            out += self.show(name, [(-2, 0, 0.02), (2, 0, 0.02), (2, 0, 0.99), (-2, 0, 0.99)], 0.85)
            for z, light in ((0.99, 1.0),):
                out.append(s.face([(-2, 0, z), (2, 0, z), (2, 0.05, z), (-2, 0.05, z)], self.steel, k.colour("steel_grey"), None, light))
            return together(out)
        out += self.show(name, [(-2, -0.05, 0), (2, -0.05, 0), (2, -0.05, 1), (-2, -0.05, 1)], 0.95)
        grey = k.colour("galvanised", 0.8)
        out += s.box((-2.02, 2.02), (-0.045, 0.02), (-0.02, 1.02), self.steel, k.colour("steel_grey", 0.8), sees=0.8)
        for x in (-1.4, 1.4):
            out += self.bar((x, 0.07, -1.75), (x, 0.07, 1.0), 0.08, grey)
            out += self.bar((x, 0.07, 0.4), (x, 0.95, -1.6), 0.05, grey)
        for z in (0.25, 0.75):
            out += self.bar((-1.95, 0.045, z), (1.95, 0.045, z), 0.05, grey, sees=0.6)
        return together(out)

    def tower(self, level):
        """Of scaffold tubes, 6 m to its floor, for a camera with nobody at it now."""
        k, s, out, high, half = self.k, self.s, [], 6.0, 1.05
        grey, dark = k.colour("galvanised", 0.9), k.colour("steel_graphite", 0.5)
        for x in (-half, half):
            for y in (-half, half):
                out += self.bar((x, y, -0.6), (x, y, high + 1.1), 0.06, grey)
        for n in range(4):
            z = high * n / 4 + 0.25
            for sign in (-1, 1):
                out += self.bar((-half, sign * half, z), (half, sign * half, z), 0.055, grey) + self.bar((sign * half, -half, z), (sign * half, half, z), 0.055, grey)
                if level or n % 2 == 0:
                    out += self.bar((-half * sign, sign * half, z), (half * sign, sign * half, z + 1.5), 0.05, grey)
                    out += self.bar((sign * half, half * sign, z), (sign * half, -half * sign, z + 1.5), 0.05, grey)
        out += s.box((-half - 0.1, half + 0.1), (-half - 0.1, half + 0.1), (high, high + 0.07), k.surface("planks_grey"), k.colour("planks_grey"), sees=0.75)
        for sign in (-1, 1):
            out += self.bar((-half, sign * half, high + 1.1), (half, sign * half, high + 1.1), 0.05, grey) + self.bar((sign * half, -half, high + 1.1), (sign * half, half, high + 1.1), 0.05, grey)
            out += self.bar((-half, sign * half, high + 0.6), (half, sign * half, high + 0.6), 0.05, grey) + self.bar((sign * half, -half, high + 0.6), (sign * half, half, high + 0.6), 0.05, grey)
        # A cloth round its floor, faded.
        cloth = k.colour("cloth_blue", 0.9)
        for a, b in (((-half, -half), (half, -half)), ((half, -half), (half, half)), ((-half, half), (-half, -half))):
            grow = lambda p: (p[0] * 1.04, p[1] * 1.04)
            (ax, ay), (bx, by) = grow(a), grow(b)
            out += self.panel((ax, ay, high + 0.02), (bx, by, high + 0.02), (bx, by, high + 0.98), (ax, ay, high + 0.98), k.surface("cloth"), cloth, 0.9, 0.55)
        # The ladder behind.
        for x in (-0.25, 0.25):
            out += self.bar((x, half + 0.35, -0.6), (x, half + 0.08, high + 1.0), 0.05, grey)
        for z in np.arange(0.2, high, 0.3) if level else ():
            y = half + 0.35 - 0.27 * (z + 0.6) / (high + 1.6)
            out += self.bar((-0.25, y, z), (0.25, y, z), 0.035, grey)
        # The camera, on its head and with a cover against the rain.
        z = high + 1.35
        for q in (0.5, 2.6, 4.7):
            out += self.bar((0.42 * np.cos(q), -0.3 + 0.42 * np.sin(q), high + 0.07), (0, -0.3, z - 0.1), 0.05, dark)
        out += s.box((-0.14, 0.14), (-0.62, 0.12), (z - 0.1, z + 0.22), k.surface("cloth"), k.colour("steel_graphite", 0.8), sees=0.8)
        out += s.log((0, -1.0, z + 0.06), (0, -0.6, z + 0.06), 0.10, 8, self.plastic, None, dark, sees=0.7)
        return together(out)

    def speakers(self, level):
        """Two horns on a mast of 7 m, with a cabinet at its foot."""
        k, s, out = self.k, self.s, []
        grey = k.colour("galvanised", 0.9)
        out += self.bar((0, 0, -0.6), (0, 0, 3.6), 0.16, grey) + self.bar((0, 0, 3.6), (0, 0, 7.0), 0.11, grey)
        for sign in (-1, 1):
            out += self.bar((0, 0, 6.6 + 0.12 * sign), (sign * 0.52, -0.09, 6.6 + 0.12 * sign), 0.06, grey)
            out += self.horn((sign * 0.85, -0.32, 6.52 + 0.12 * sign), (sign * 0.8, -0.55, -0.18), 0.30)
        out += s.box((-0.2, 0.2), (0.08, 0.3), (0.9, 1.6), self.steel, k.colour("steel_grey"), sees=0.75)
        if level:
            out += s.box((-0.25, 0.25), (-0.25, 0.25), (-0.6, 0.12), self.concrete, k.colour("concrete_old"))
            out += self.bar((0.1, 0.1, 1.6), (0.07, 0.07, 6.4), 0.03, k.colour("rubber"))
            for z in (2.4, 4.0, 5.5):
                out += self.bar((-0.09, 0, z), (0.09, 0, z), 0.05, k.colour("steel_grey", 0.7))
        return together(out)


def lying(one, u, lie):
    """A straight unit, bent and tilted as its ground is."""
    chord, left, right, rise = lie
    c = one[0].copy()
    t = c[:, 0] / u + 0.5
    turn = left + (right - left) * t
    y, cos, sin = c[:, 1].copy(), np.cos(turn), np.sin(turn)
    c[:, 0] = (t - 0.5) * chord - y * sin
    c[:, 1] = y * cos + chord * (right - left) / 8 * -4 * t * (1 - t)
    c[:, 2] += rise * (t - 0.5)
    nx, ny = c[:, 5].copy(), c[:, 6].copy()
    c[:, 5], c[:, 6] = cos * nx - sin * ny, sin * nx + cos * ny
    return c, one[1]


def make(k):
    from lib.solids import Solids

    w = Works(Solids(k))
    three = lambda make_it, *rest: [make_it(*rest, level) for level in (2, 1, 0)]
    kinds = {}
    for track, stands in STANDS.items():
        for name, stand in stands.items():
            # Two straight ones, which are bent for each place.
            straight = [three(w.unit, stand, number) for number in range(min(2, len(LIES[name])))]
            for number, lie in enumerate(LIES[name]):
                kinds[f"{name}_{number}"] = [lying(one, sizes(stand)[1], lie) for one in straight[number % 2]]
            for word, way in (("left", -1), ("right", 1)):
                kinds[f"{name}_{word}"] = [w.end(stand, way)] * 3
        kinds[f"gantry_{track}"] = three(w.gantry, track)
        kinds[f"bridge_{track}"] = three(w.bridge, track, 0)
    for word, side in (("left", 1), ("right", -1)):
        kinds[f"post_{word}"] = three(w.post, side)
    for brand in [number for number in range(BRANDS) if number != NAME] + list(STANDS):
        kinds[f"board_{brand}"] = [w.board(brand, True)] * 3
        kinds[f"wall_{brand}"] = [w.board(brand, False)] * 3
    kinds["tower"], kinds["speakers"] = three(w.tower), three(w.speakers)
    return kinds


# ---- Places, as the game has them

def chance(a, b, use_of):
    """As in game/scenery/src/all/build.rs."""
    whole = 2**64 - 1
    x = (a * 0x9E3779B97F4A7C15 & whole) ^ (b * 0xC2B2AE3D27D4EB4F & whole)
    x ^= use_of * 0x165667B19E3779F9 & whole
    x = (x ^ (x >> 31)) * 0xBF58476D1CE4E5B9 & whole
    x = (x ^ (x >> 27)) * 0x94D049BB133111EB & whole
    return ((x ^ (x >> 31)) >> 12) / 2**52


class Track:
    """Places between the whole metres of `land.road`."""

    def __init__(self, land):
        self.land, self.road, self.ground = land, land.road, land.ground

    def at(self, d, side, offset):
        """A place so far from the middle, with its height, and the way out from the road there."""
        d %= self.land.length
        i = int(d) % len(self.road)
        j, t = (i + 1) % len(self.road), min(d - int(d), 1.0)
        mix = lambda a: a[i] * (1 - t) + a[j] * t
        way = side * mix(self.road[:, 6:8])
        way = way / np.hypot(*way)
        along = np.clip(side * offset * 2 + 120, 0, 239.999)
        k, u = int(along), along - int(along)
        z = mix(self.ground[:, k, 2]) * (1 - u) + mix(self.ground[:, k + 1, 2]) * u
        return np.array([*(mix(self.road[:, 1:3]) + way * offset), z]), way

    def wall(self, d, side):
        d %= self.land.length
        i = int(d) % len(self.road)
        j, t = (i + 1) % len(self.road), min(d - int(d), 1.0)
        both = self.road[[i, j], 10 if side > 0 else 11]
        return None if both.max() > 90 else both[0] * (1 - t) + both[1] * t

    def face(self, d, side):
        wall = self.wall(d, side)
        return None if wall is None else self.at(d, side, wall)[0]

    def post(self, d, side, back, ahead):
        """As `post` in signs.rs: the foot at the wall, the ways along the track and out, and how much the wall bends."""
        feet = [self.face(d - back + (back + ahead) * step / 8, side) for step in range(9)]
        foot = self.face(d, side)
        if foot is None or any(one is None for one in feet):
            return None
        along = (feet[-1] - feet[0])[:2]
        along = along / np.hypot(*along)
        out = side * np.array([-along[1], along[0]])
        further = [(one - foot)[:2] @ out for one in feet]
        return foot, along, out, max(0, -min(further)), max(0, max(further))

    def row(self, name, xy, z, out, size=1.0):
        """One thing whose back looks along `out`."""
        return [self.land.kind("stands/" + name), xy[0], xy[1], z, np.arctan2(-out[0], out[1]), size, 1.0, 0.0]


def lies(track, stand):
    """How the units of a stand lie: see LIES. And their middles and the ways out from them."""
    begin, _, side, offset, _, _ = stand
    units, u, *_ = sizes(stand)
    out = []
    for i in range(units):
        # Its left end first, as seen from the track.
        ends = [track.at(begin + (i + (one if side > 0 else 1 - one)) * u, side, offset) for one in (0, 1)]
        (a, first), (b, second) = ends
        x = (b - a)[:2] / np.hypot(*(b - a)[:2])
        y = np.array([-x[1], x[0]])
        turn = lambda way: np.arctan2(-(way @ x), way @ y)
        out.append(((float(np.hypot(*(b - a)[:2])), float(turn(first)), float(turn(second)), float(b[2] - a[2])), (a + b) / 2, y, a, b, first, second))
    return out


def middles(track, along, behind):
    """As in signs.rs: where boards of 4 m stand 4.25 m apart along the wall."""
    begin, reach, side = along["from"], (along["to"] - along["from"]) % track.land.length, along["side"]
    out, left, last, past = [], 2.0, None, 0.0
    while past <= reach - 2.0 + 1e-3:
        d = begin + past
        wall = track.wall(d, side)
        here = None if wall is None else track.at(d, side, wall + behind)[0]
        if last is not None and here is not None:
            step = np.linalg.norm(here - last)
            left -= step
            while left <= 1e-3:
                out.append(d + 0.25 * min(left / step, 0.0))
                left += 4.25
        last, past = here, past + 0.25
    return out


def place_all(land, towers, speakers, with_gantry=True):
    """All that the game has on this track, and towers and loudspeakers at (d, side, m behind the wall)."""
    track, name, rows = Track(land), land.track, []
    for word, stand in STANDS[name].items():
        found = lies(track, stand)
        for number, (lie, middle, out, *_) in enumerate(found):
            known = np.array(LIES[word])
            # The straight one has a few shapes for all of its units.
            off = np.abs(known - lie).max(1)
            which = int(off.argmin())
            if off.min() > 0.06:
                from lib.files import Wrong
                raise Wrong(f"unit {number} of {word} lies otherwise than in LIES of kits/stands.py: {lie}")
            rows.append(track.row(f"{word}_{which}", middle, middle[2], out))
        ends = found if stand[2] > 0 else found[::-1]
        for one, foot, way in (("left", ends[0][3], ends[0][5]), ("right", ends[-1][4], ends[-1][6])):
            rows.append(track.row(f"{word}_{one}", foot, foot[2], way))
    if with_gantry:
        feet = gantry_feet(track)
        middle, ahead = (feet[0] + feet[1]) / 2, land.road[0, 4:6]
        rows.append(track.row(f"gantry_{name}", middle, max(feet[0][2], feet[1][2]), ahead))
    for one in land.scene.get("bridges", []):
        feet = bridge_feet(track, one["at"])
        across = (feet[1] - feet[0])[:2]
        rows.append(track.row(f"bridge_{name}", (feet[0] + feet[1]) / 2, max(feet[0][2], feet[1][2]), np.array([-across[1], across[0]])))
    for one in land.scene.get("marshals", []):
        found = track.post(one["at"], one["side"], 2.5, 1.8)
        if found:
            foot, _, out, _, hollow = found
            rows.append(track.row("post_left" if one["side"] > 0 else "post_right", foot[:2] + out * hollow, foot[2], out))
    for number, along in enumerate(land.scene.get("boards", [])):
        up = along["up"]
        for i, d in enumerate(middles(track, along, 1.5 if up else 0.0)):
            found = track.post(d, along["side"], 1.99, 1.99)
            brand = int(chance(i // 3, number, 70) * BRANDS)
            if not found or (not up and found[3] >= 0.12):
                continue
            foot, _, out, bulge, hollow = found
            word = name if brand == NAME else brand
            back = 1.5 + hollow if up else -0.03 - bulge
            rows.append(track.row(f"board_{word}" if up else f"wall_{word}", foot[:2] + out * back, foot[2] + up, out))
    for word, places in (("tower", towers), ("speakers", speakers)):
        for d, side, back in places:
            foot, way = track.at(d, side, track.wall(d, side) + back)
            rows.append(track.row(word, foot, float(land.lowest(foot[:2], 1.2)[0]), way))
    return np.array(rows, float)


def gantry_feet(track):
    """As `post_offset` in furniture.rs says, without a kerb there."""
    out = []
    for side in (1, -1):
        edge, wall = track.road[0, 8 if side > 0 else 9], track.wall(0.3, side)
        offset = wall + 1.1 + 0.1 if wall - 0.9 < edge + 1.0 + 0.1 else min(edge + 1.8, wall - 0.9)
        out.append(track.at(0.3, side, offset)[0])
    return out


def bridge_feet(track, d):
    out = []
    for side in (1, -1):
        foot, _, way, _, hollow = track.post(d, side, 1.9, 1.9)
        out.append(foot + np.array([*(way * (2.1 + hollow)), 0]))
    return out
