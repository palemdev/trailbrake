"""The Möwenkai's port: stacks of containers, reach stacker, fork lift, pallets, drums, pipes, stairs at the tanks, floodlight.

A stack has the sizes of game/scenery/src/all/yards.rs: containers of 12.15 by 2.44 by 2.56 m, each 2.6 m above the one below. Its
long side is its front, and its foot is where the lowest container stands. The vehicles are put together with the bodies and wheels of
service.py, and look to +x. All names are made up, and so are the numbers, which don't have the four letters that real ones begin with.
"""
import numpy as np

from kits.service import Canvas, Paint, Vehicle, box_of, lofted, rim_picture, spread, tower, tube
from lib.files import SIDE
from lib.shapes import shape, together, unit
from lib.solids import FOOT, Solids

LONG, DEEP, HIGH, PITCH = 12.15, 2.44, 2.56, 2.6
# One fold of a wall, seven in a sheet of "container": out, slope in, in, slope out.
FOLD, DIP, BENDS = 1.94 / 7, 0.036, (0.0, 0.38, 0.5, 0.88)
LINES = ("HANSAROLL", "NEBELKAI", "WELLENBOCK", "SKAGMAR", "TAULANKE", "TIDEWULF")
CODES = ("HRL 417302 5", "NBK 208816 1", "WBO 660437 8", "SKM 135920 4", "TLK 902274 7", "TDW 581109 3")

# In pixels of the sheet with letters and rust, which is white with holes.
MARKS = {**{f"line{i}": (512 * (i % 2), 128 * (i // 2), 512 * (i % 2) + 512, 128 * (i // 2) + 128) for i in range(6)},
         **{f"code{i}": (341 * (i % 3), 384 + 48 * (i // 3), 341 * (i % 3) + 340, 432 + 48 * (i // 3)) for i in range(6)},
         "weights": (0, 480, 170, 608), **{f"rust{i}": (256 * i, 608, 256 * i + 256, 864) for i in range(4)},
         "edge0": (0, 864, 1024, 944), "edge1": (0, 944, 1024, 1024), "scratch": (170, 480, 1024, 608)}
PARTS = {"stacker_rim": (0, 0, 256, 256), "lift_rim": (256, 0, 512, 256), "grille": (512, 0, 768, 256), "chevron": (768, 0, 1024, 256), "lamp": (0, 256, 256, 512),
         "lid": (256, 256, 512, 512), "plates": (512, 256, 768, 512), "tail": (768, 256, 1024, 384), "tread": (768, 384, 1024, 512), "plain": (0, 512, 1024, 1024)}

# The colours that yards.rs has, calmed: a paint of colours.txt, how bright, and how grey it became in the sun.
COATS = {"r": ("steel_red", 0.85, 0.22), "b": ("steel_blue", 1.15, 0.20), "g": ("steel_green", 1.0, 0.22), "y": ("steel_yellow", 0.72, 0.28), "w": ("steel_grey", 1.15, 0.0), "o": ("steel_oxide", 0.95, 0.15)}


# ---- Sheets

def marks_sheet(rng):
    c = Canvas((1, 1, 1), 0.0)
    one = (1, 1, 1)
    for i, (name, code) in enumerate(zip(LINES, CODES)):
        x0, y0, x1, y1 = MARKS[f"line{i}"]
        c.write(name, (x0 + x1) / 2, y1 - 26, 76, one, wide=min(476, 56 * len(name)), bold=0.035 if i % 2 else 0.02, lean=(0.0, 0.0, 0.14, 0.0, 0.0, 0.10)[i], alpha=1.0)
        x0, y0, x1, y1 = MARKS[f"code{i}"]
        c.write(code, (x0 + x1) / 2, y1 - 8, 31, one, wide=316, bold=0.03, alpha=1.0)
    x0, y0, x1, y1 = MARKS["weights"]
    for i, words in enumerate(("MAX GROSS  30 480 KG", "TARE        3 750 KG", "NET        26 730 KG", "CU. CAP.     67.6 M3")):
        c.write(words, (x0 + x1) / 2, y0 + 29 + 29 * i, 17, one, wide=156, bold=0.03, alpha=1.0)
    seen = c.done()
    y, x = np.mgrid[0:SIDE, 0:SIDE] + 0.5

    def cloud(wide, tall, box):
        """Noise from about -1 to 1 in bumps of so many pixels."""
        x0, y0, x1, y1 = box
        a, b = (x[y0:y1, x0:x1] - x0) / wide, (y[y0:y1, x0:x1] - y0) / tall
        raw = rng.standard_normal((int(b.max()) + 3, int(a.max()) + 3))
        i, j, u, v = b.astype(int), a.astype(int), a % 1, b % 1
        u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
        return (raw[i, j] * (1 - u) + raw[i, j + 1] * u) * (1 - v) + (raw[i + 1, j] * (1 - u) + raw[i + 1, j + 1] * u) * v

    def wide_noise(box, sizes):
        return sum(cloud(a, b, box) * weight for a, b, weight in sizes)
    # Paint of names wears off a little, along the folds first. Small writing has to stay whole: from afar worn letters are only blobs.
    whole = (0, 0, SIDE, 384)
    worn = wide_noise(whole, ((5, 22, 0.6), (3, 5, 0.45), (60, 40, 0.5)))
    seen[:384, :, 3] *= np.clip(1.6 - 1.5 * np.clip(worn - 1.0, 0, 1), 0, 1)
    # Rust. The game draws each edge sharp, so what is soft has to be flecks that get fewer. It is darkest where it is thick.
    tone = np.ones((SIDE, SIDE), np.float32)

    def rusted(box, much):
        """`much` is 1 where it is thick and 0 where there are no more flecks."""
        x0, y0, x1, y1 = box
        flecks = wide_noise(box, ((2.2, 2.6, 0.55), (5, 7, 0.40), (12, 16, 0.25)))
        edge = np.minimum.reduce([x[y0:y1, x0:x1] - x0, x1 - x[y0:y1, x0:x1], y[y0:y1, x0:x1] - y0, y1 - y[y0:y1, x0:x1]])
        seen[y0:y1, x0:x1, 3] = np.clip(0.5 + 1.6 * (much - 0.5 + 0.55 * flecks), 0, 1) * (much > 0.02) * (edge > 2)
        tone[y0:y1, x0:x1] = np.clip(0.80 - 0.22 * np.clip(much, 0, 1) + 0.16 * wide_noise(box, ((9, 14, 0.6), (3, 3, 0.4))), 0.4, 1)
    for i in range(4):
        x0, y0, x1, y1 = box = MARKS[f"rust{i}"]
        a, b = (x[y0:y1, x0:x1] - x0) / (x1 - x0), (y[y0:y1, x0:x1] - y0) / (y1 - y0)
        rough = wide_noise(box, ((40, 26, 0.5), (15, 9, 0.35)))
        much = 1.15 - 0.75 * np.hypot((a - 0.5) / (0.20 + 0.03 * i), (b - 0.15) / 0.075) + 0.45 * rough
        # Water carries it down from there, in thin runs of any length.
        for at, wide, far in zip(rng.uniform(0.30, 0.70, 7), rng.uniform(0.007, 0.020, 7), rng.uniform(0.25, 0.80, 7)):
            down = np.clip((b - 0.13) / far, 0, 1)
            sway = 0.006 * np.sin(9 * b + 40 * at)
            much = np.maximum(much, np.where((b > 0.13) & (down < 1), (0.95 - 0.75 * down) * np.exp(-(((a - at - sway) / wide) ** 2)), 0))
        rusted(box, much)
    for name, thick in (("edge0", 0.20), ("edge1", 0.10)):
        x0, y0, x1, y1 = box = MARKS[name]
        b = (y1 - y[y0:y1, x0:x1]) / (y1 - y0)
        rough = wide_noise(box, ((90, 80, 0.26), (14, 40, 0.20)))
        rusted(box, 0.5 + 2.6 * (thick + rough * 0.8 - b))
    x0, y0, x1, y1 = box = MARKS["scratch"]
    b = (y[y0:y1, x0:x1] - y0) / (y1 - y0)
    line = np.abs(b - 0.5 - 0.10 * wide_noise(box, ((260, 128, 1.0),)))
    seen[y0:y1, x0:x1, 3] = np.clip(0.5 + 3 * (0.20 * wide_noise(box, ((60, 30, 0.8), (9, 14, 0.6))) - line * 1.6 - 0.02), 0, 1)
    return np.where(tone <= 0.0031308, tone * 12.92, 1.055 * tone ** (1 / 2.4) - 0.055)[..., None].repeat(3, 2), seen[..., 3:]


def parts_sheet(k, rng):
    tone = lambda name, times=1.0: np.asarray(k.colour(name, times)) * 0.2
    # As the screen's numbers, as sheets are.
    def code(light):
        light = np.asarray(light, float)
        return np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055)
    c = Canvas(tuple(code((0.2, 0.2, 0.2))))
    dark = tuple(code(tone("iron", 0.5)))
    rim_picture(c, PARTS["stacker_rim"], code(tone("steel_white", 0.55)), 0, 0.1, 0.5, 14, 0.42)
    rim_picture(c, PARTS["lift_rim"], code(tone("steel_white", 0.45)), 6, 0.11, 0.62, 6, 0.30)
    x0, y0, x1, y1 = PARTS["grille"]
    c.rect(x0, y0, x1, y1, tuple(code(tone("steel_graphite", 0.55))))
    for i in range(13):
        c.rect(x0 + 12, y0 + 12 + 18.4 * i, x1 - 12, y0 + 22 + 18.4 * i, dark, 3)
    x0, y0, x1, y1 = PARTS["chevron"]
    pale, red = code(tone("steel_white", 0.8)), code(tone("steel_red", 0.75))
    c.rect(x0, y0, x1, y1, lambda a, b: np.where((((a - x0) + (b - y0)) % 128 < 64)[..., None], red, pale))
    x0, y0, x1, y1 = PARTS["lamp"]
    c.rect(x0, y0, x1, y1, tuple(code(tone("steel_graphite", 0.8))))
    glass = code((0.30, 0.31, 0.31))
    c.rect(x0 + 14, y0 + 14, x1 - 14, y1 - 14, lambda a, b: glass * (0.70 + 0.30 * np.abs(np.sin((a - x0) * 0.09)))[..., None], 16)
    c.rect(x0 + 100, y0 + 112, x0 + 156, y0 + 144, tuple(code((0.45, 0.44, 0.38))), 12)
    x0, y0, x1, y1 = PARTS["lid"]
    mid = (x0 + 128, y0 + 128)
    c.rect(x0, y0, x1, y1, tuple(code((0.20, 0.20, 0.20))))
    c.disc(*mid, 118, tuple(code((0.13, 0.13, 0.13))), inner=106, soft=3)
    c.disc(*mid, 74, tuple(code((0.24, 0.24, 0.24))), inner=68, soft=3)
    for a, b, r in ((mid[0] + 70, mid[1] - 34, 17), (mid[0] - 80, mid[1] + 38, 10)):
        c.disc(a, b, r, dark, soft=1.5)
        c.disc(a, b, r * 0.72, tuple(code((0.30, 0.30, 0.29))), soft=1.5)
    # What is riveted to a container's door, one below the other.
    x0, y0, x1, y1 = PARTS["plates"]
    c.rect(x0, y0, x1, y1, tuple(code(tone("galvanised", 0.8))))
    for i in range(9):
        c.rect(x0 + 24, y0 + 22 + 25 * i, x1 - 24 - 40 * (i % 3), y0 + 31 + 25 * i, dark, cover=0.8)
    x0, y0, x1, y1 = PARTS["tail"]
    c.rect(x0, y0, x1, y1, dark)
    c.rect(x0 + 10, y0 + 12, x0 + 160, y1 - 12, tuple(code((0.16, 0.012, 0.010))), 12)
    c.rect(x0 + 168, y0 + 12, x1 - 10, y1 - 12, tuple(code((0.36, 0.13, 0.02))), 12)
    return c.done()


# ---- Faces by the hundred

class Faces:
    """Collects flat faces with four corners and makes one shape for each sheet of them."""

    def __init__(self, k):
        self.k, self.parts = k, []

    def add(self, corners, sheet, colour, sees=0.8, uv=None, normal=None):
        """`corners` is (n, 4, 3), counterclockwise from outside. A colour and `sees` are one, or one for each face or corner."""
        p = np.asarray(corners, float).reshape(-1, 4, 3)
        n = unit(np.cross(p[:, 1] - p[:, 0], p[:, 3] - p[:, 0])) if normal is None else np.broadcast_to(np.asarray(normal, float), (len(p), 3))
        if uv is None:
            wide = self.k.wide(sheet)
            most = np.abs(n).argmax(1)[:, None]
            uv = np.stack([np.where(most == 0, p[..., 1], p[..., 0]), -np.where(most == 2, p[..., 1], p[..., 2])], -1) / wide
            uv -= np.floor(uv.reshape(-1, 2).min(0))
        full = lambda a, w: np.broadcast_to(np.asarray(a, float).reshape((1, 1, w) if np.ndim(a) <= (w > 1) else np.shape(a) if np.ndim(a) == 3 else (len(p), -1, w)), (len(p), 4, w)).reshape(-1, w)
        at = np.arange(len(p))[:, None] * 4
        t = np.concatenate([at + (0, 1, 2), at + (0, 2, 3)])
        self.parts.append(shape(p.reshape(-1, 3), np.clip(np.asarray(uv, float).reshape(-1, 2), 0, 15.9), np.repeat(n, 4, 0), full(sees, 1), full(colour, 3), sheet, 1, t))

    def box(self, x, y, z, sheet, colour, sees=0.8, sides="fblrt"):
        """Its sides are front, back, left, right, top and under. The front looks to -y."""
        (x0, x1), (y0, y1), (z0, z1) = x, y, z
        every = {"f": [(x0, y0, z0), (x1, y0, z0), (x1, y0, z1), (x0, y0, z1)], "b": [(x1, y1, z0), (x0, y1, z0), (x0, y1, z1), (x1, y1, z1)],
                 "l": [(x0, y1, z0), (x0, y0, z0), (x0, y0, z1), (x0, y1, z1)], "r": [(x1, y0, z0), (x1, y1, z0), (x1, y1, z1), (x1, y0, z1)],
                 "t": [(x0, y0, z1), (x1, y0, z1), (x1, y1, z1), (x0, y1, z1)], "u": [(x0, y1, z0), (x1, y1, z0), (x1, y0, z0), (x0, y0, z0)]}
        if sides:
            self.add([every[side] for side in sides], sheet, colour, sees)

    def done(self):
        return together(self.parts)


def folds(width):
    """Where a folded wall of this width bends, and how deep it lies there."""
    count = int(width / FOLD)
    begin = (width - count * FOLD - 0.0) / 2
    at = (begin + (np.arange(count)[:, None] + np.array(BENDS)) * FOLD).ravel()
    deep = np.tile([0.0, 0.0, DIP, DIP], count)
    return np.concatenate([[0], at, [begin + count * FOLD, width]]), np.concatenate([[0], deep, [0, 0]])


class Port(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(200)
        self.marks, self.parts = k.add_sheet(*marks_sheet(k.rng)), k.add_sheet(parts_sheet(k, k.rng))
        self.steel, self.folded, self.rust, self.wood = (k.surface(name) for name in ("steel_painted", "container", "rust", "planks_grey"))
        self.rubber, self.plastic, self.glass, self.concrete = (k.surface(name) for name in ("rubber_old", "plastic_worn", "glass", "concrete_clean"))
        self.brown = 0.35 * np.array(k.colour("rust_old", 1.0)) + 0.30 * np.array(k.colour("iron", 1.0)) + 0.35 * np.array(k.colour("door_brown", 1.0))
        self.dust = np.array(k.colour("concrete_old", 0.95))

    # ---- Containers

    def coat(self, letter, times=1.0):
        name, bright, grey = COATS[letter]
        c = np.array(self.k.colour(name, bright * times))
        return c + (c @ (0.2126, 0.7152, 0.0722) - c) * grey + np.array((0.03, 0.03, 0.028)) * grey

    def container(self, f, look, up, letter, seed, below, level, is_top, is_hidden=False):
        """One of a stack. `look` is 0 from very near, 1 from near, 1.5 from further away, where little pictures don't follow the folds, 2 for one of the rows behind, and 3 from afar.
        What `is_hidden` has another one 16 cm before it, and no front: the game would paint it below that one."""
        rng = np.random.default_rng(seed)
        x0, y0 = -LONG / 2 + 0.35 * (rng.random() - 0.5) * (level > 0), -DEEP / 2
        x1, y1, z1 = x0 + LONG, y0 + DEEP, up + HIGH
        base = self.coat(letter, rng.uniform(0.88, 1.12))
        phase = rng.uniform(0, 6, 6)
        dirt = np.array(self.k.colour("concrete_old", 0.55))
        foot = 1.0 if level == 0 else 0.45

        def tint(p):
            """Its paint, faded above, with dirt that rose from the ground and clouds of rust that no sheet repeats."""
            x, z = p[..., 0] + 0.7 * p[..., 1], p[..., 2] - up
            cloud = np.sin(0.9 * x + phase[0]) * np.sin(0.53 * x - 1.1 * z + phase[1]) + 0.6 * np.sin(2.3 * x + phase[2]) * np.sin(1.7 * z + phase[3])
            c = base * (1.0 + 0.09 * cloud + 0.05 * (z / HIGH - 0.5))[..., None]
            low = np.clip(1 - z / 0.75, 0, 1) * (0.22 + 0.12 * np.sin(1.4 * x + phase[4])) * foot
            red = np.clip(cloud - 0.75, 0, 1) * 0.35
            c = c * (1 - low[..., None]) + dirt * low[..., None]
            return c * (1 - red[..., None]) + self.brown * red[..., None]
        shade = lambda z: np.clip(0.62 + 0.10 * z, 0.6, 0.94)
        b, t = 0.16, 0.115

        def wall(at, way, inward, width, is_deep, rows):
            """From `at`, its lower left corner, `width` m along `way`."""
            at, way, inward = (np.asarray(v, float) for v in (at, way, inward))
            xs, ds = folds(width) if is_deep else (np.linspace(0, width, max(2, int(width / 2.0) + 1)), None)
            ds = np.zeros(len(xs)) if ds is None else ds
            line = at + xs[:, None] * way + ds[:, None] * inward
            zs = np.linspace(0, HIGH - b - t, rows + 1)
            grid = line[:, None] + zs[None, :, None] * np.array((0, 0, 1.0))
            quads = np.stack([grid[:-1, :-1], grid[1:, :-1], grid[1:, 1:], grid[:-1, 1:]], 2).reshape(-1, 4, 3)
            wide = 1.94 if not is_deep else 2.0
            u = np.stack([xs[:-1], xs[1:], xs[1:], xs[:-1]], -1)[:, None].repeat(rows, 1).reshape(-1, 4) / wide
            # Folds lie deeper in the shade.
            sees = shade(quads[..., 2]) * (1 - 5 * np.repeat(np.stack([ds[:-1], ds[1:], ds[1:], ds[:-1]], -1)[:, None], rows, 1).reshape(-1, 4) * 0.6)
            sheet = self.steel if is_deep else self.folded
            f.add(quads, sheet, tint(quads), sees[..., None], np.stack([u, 3 - (quads[..., 2] - up) / wide], -1))

        def laid(name, a0, a1, z0, z1_, colour, is_deep, off=0.004):
            """A picture on the front, painted over the folds."""
            u0, v0, u1, v1 = np.array(MARKS[name], float) / SIDE
            xs, ds = folds(LONG - 0.30)
            xs = xs + x0 + 0.15
            if is_deep:
                inner = xs[(xs > a0) & (xs < a1)]
                cut = np.concatenate([[a0], inner, [a1]])
                deep = np.interp(cut, xs, ds)
            else:
                cut, deep = np.array([a0, a1]), np.zeros(2)
            y = y0 + 0.03 + deep - off
            p = np.stack([np.stack([cut[:-1], y[:-1], np.full(len(cut) - 1, z0)], -1), np.stack([cut[1:], y[1:], np.full(len(cut) - 1, z0)], -1),
                          np.stack([cut[1:], y[1:], np.full(len(cut) - 1, z1_)], -1), np.stack([cut[:-1], y[:-1], np.full(len(cut) - 1, z1_)], -1)], 1)
            share = (cut - a0) / (a1 - a0)
            u = u0 + (u1 - u0) * share
            uv = np.stack([np.stack([u[:-1], np.full(len(u) - 1, v1)], -1), np.stack([u[1:], np.full(len(u) - 1, v1)], -1), np.stack([u[1:], np.full(len(u) - 1, v0)], -1), np.stack([u[:-1], np.full(len(u) - 1, v0)], -1)], 1)
            f.add(p, self.marks, np.asarray(colour) * 0.2, shade(p[..., 2])[..., None], uv)

        is_deep = look < 2
        inset = 0.03
        if not is_hidden:
            wall((x0 + 0.15, y0 + inset, up + b), (1, 0, 0), (0, 1, 0), LONG - 0.30, is_deep, 2 if look == 0 else 1)
        wall((x1 - 0.15, y1 - inset, up + b), (-1, 0, 0), (0, -1, 0), LONG - 0.30, False, 1)
        # Doors at the end that most cars come from, or at the other one.
        doors = -1 if rng.random() < 0.6 else 1
        end = lambda s: ((x0 + inset, y1 - 0.15, up + b), (0, -1, 0), (1, 0, 0)) if s < 0 else ((x1 - inset, y0 + 0.15, up + b), (0, 1, 0), (-1, 0, 0))
        wall(*end(-doors), DEEP - 0.30, is_deep, 1)
        self.doors(f, look, doors, x0 if doors < 0 else x1, up, tint, shade, base, rng)
        front = "" if is_hidden else "f"
        # The frame: rails, posts, and a roof with dents where water stood.
        rail, post = tint(np.array([[0.0, 0, up + 1.3]]))[0] * 0.88, base * 0.94
        for low, high, tone in ((up, up + b, rail * 0.85), (z1 - t, z1, rail)):
            f.box((x0 + 0.1, x1 - 0.1), (y0, y1), (low, high), self.steel, tone, float(shade(low + 0.3)), front + ("blr" if look < 2 else "lr"))
        for x in ((x0, x0 + 0.155), (x1 - 0.155, x1)):
            f.box(x, (y0 - 0.001, y0 + 0.13), (up, z1), self.steel, post, float(shade(up + 1)), front + ("lr" if look < 3 else ""))
            if look < 3:
                f.box(x, (y1 - 0.13, y1 + 0.001), (up, z1), self.steel, post, float(shade(up + 1)), "blr")
        if is_top or look < 2:
            roof = np.array([[(x0, y0, z1 - 0.012), (x1, y0, z1 - 0.012), (x1, y1, z1 - 0.012), (x0, y1, z1 - 0.012)]])
            f.add(roof, self.folded, base * 0.72 + dirt * 0.35, 0.96)
        if not is_top and look < 3:
            # What is dark between two of them.
            f.box((x0 + 0.2, x1 - 0.2), (y0 + 0.12, y1 - 0.12), (z1 - 0.03, up + PITCH + 0.03), self.steel, (0.10, 0.10, 0.10), 0.15, front + "lr")
        if level < 0:
            # One alone brings the dark between it and the one below.
            f.box((x0 + 0.2, x1 - 0.2), (y0 + 0.12, y1 - 0.12), (up - (PITCH - HIGH) - 0.03, up + 0.03), self.steel, (0.10, 0.10, 0.10), 0.15, front + "lr")
        if look < 2:
            iron = np.array(self.k.colour("iron", 1.5)) * 0.7 + self.brown * 0.2
            for x in ((x0 - 0.004, x0 + 0.174), (x1 - 0.174, x1 + 0.004)):
                for z in ((up - 0.004, up + 0.114), (z1 - 0.114, z1 + (0.036 if not is_top else 0.008))):
                    f.box(x, (y0 - 0.008, y0 + 0.155), z, self.steel, iron, float(shade(z[0])), "flrt")
                    f.box(x, (y1 - 0.155, y1 + 0.008), z, self.steel, iron, float(shade(z[0])), "blr")
                    if look == 0:
                        a, c = (x[0] + x[1]) / 2, (z[0] + z[1]) / 2
                        f.box((a - 0.04, a + 0.04), (y0 - 0.010, y0), (c - 0.028, c + 0.028), self.steel, (0.03, 0.03, 0.03), 0.2, "f")
            for x in (-1.03, 1.03):
                f.box((x - 0.18, x + 0.18), (y0 - 0.003, y0), (up + 0.02, up + 0.135), self.steel, (0.06, 0.06, 0.06), 0.25, "f")
        if is_hidden:
            return
        # Its line, its number, and rust. The dice are its own, so that no picture moves when the game goes from one shape to the next.
        rng = np.random.default_rng((seed, 1))
        pale = np.array(self.k.colour("steel_white", 0.86 if letter != "w" else 0.95))
        ink = pale if letter != "w" else np.array(self.k.colour("steel_blue", 0.8)) if rng.random() < 0.5 else np.array(self.k.colour("steel_graphite", 0.9))
        # Neighbours belong to others: `seed` has the stack in its thousands, and how high it is.
        line = (seed // 1000 + 2 * (seed % 1000)) % 6
        if rng.random() < 0.6 or below is None or is_top:
            a = x0 + LONG / 2 + rng.uniform(-2.6, 1.6)
            laid(f"line{line}", a - 2.3, a + 2.3, up + 0.86, up + 2.01, ink * 0.92, is_deep)
        if look < 3:
            laid(f"code{line}", x1 - 2.45, x1 - 0.55, up + 2.02, up + 2.29, ink, look < 1.5)
        if look < 2:
            laid("weights", x1 - 1.35, x1 - 0.55, up + 1.32, up + 1.92, ink, look < 1.5)
        edge, tall = rng.random(), rng.uniform(0.2, 0.42)
        if look < 3:
            # Along the lower rail it is worst. Each half has another part of the picture.
            laid("edge0" if edge < 0.5 else "edge1", x0 + 0.2, x1 - 0.2, up + b, up + b + tall, self.brown * 0.85, look < 1.5, 0.006)
        # The ones behind stand there many times, and on pale paint one would know a spot again.
        many = int(rng.integers(0, 3)) * (not (letter == "w" and level < 0))
        for i in range(many if look < 2 else min(many, 1)):
            a, wide = x0 + rng.uniform(1.2, LONG - 1.2), rng.uniform(0.25, 0.6) * (0.7 if letter == "w" else 1.0)
            z = up + b + rng.uniform(0.35, 1.2)
            tall = min(wide * rng.uniform(1.8, 2.8), z1 - t - z)
            laid(f"rust{int(rng.integers(4))}", a - wide / 2, a + wide / 2, z, z + tall, self.brown * rng.uniform(0.75, 1.15), is_deep, 0.007 + 0.002 * i)
        if look == 0 and rng.random() < 0.6:
            a = x0 + rng.uniform(2.0, 6.0)
            laid("scratch", a, a + rng.uniform(2.5, 4), up + 0.4, up + 0.8, np.array(self.k.colour("steel_grey", 0.75)), is_deep, 0.005)

    def doors(self, f, look, way, x, up, tint, shade, base, rng):
        """Two of them, with four bars that lock, at the end that looks along x by `way`."""
        out = lambda d: x + way * d
        side = "l" if way < 0 else "r"

        def slab(y, z, d0, d1, sheet, colour, sees, sides):
            a, b = sorted((out(d0), out(d1)))
            f.box((a, b), y, z, sheet, colour, sees, sides)
        light = float(shade(up + 1.2))
        low, high = up + 0.17, up + HIGH - 0.12
        for s in (-1, 1):
            y = sorted((s * 0.012, s * 1.075))
            slab(y, (low, high), -0.09, -0.045, self.steel, base * rng.uniform(0.92, 1.02), light, side)
            if look < 3:
                # Three wide folds that lie.
                step = (high - low - 0.2) / 3
                for i in range(3):
                    slab((y[0] + 0.09, y[1] - 0.09), (low + 0.12 + step * i, low + 0.02 + step * (i + 1)), -0.045, -0.02, self.steel, base * 0.97, light, side + ("tufb" if look == 0 else ""))
        slab((-0.014, 0.014), (low, high), -0.05, -0.03, self.steel, (0.10, 0.10, 0.10), light, side)
        if look >= 2:
            for y in (-0.83, -0.30, 0.30, 0.83):
                slab((y - 0.022, y + 0.022), (low, high), -0.03, 0.0, self.steel, np.array(self.k.colour("galvanised", 0.8)), light, side)
            return
        zinc = np.array(self.k.colour("galvanised", 0.85))
        for i, y in enumerate((-0.83, -0.30, 0.30, 0.83)):
            slab((y - 0.017, y + 0.017), (up + 0.06, up + HIGH - 0.04), -0.017, 0.017, self.steel, zinc * rng.uniform(0.8, 1.05), light, side + "fb")
            for z in (up + 0.05, up + HIGH - 0.13):
                slab((y - 0.05, y + 0.05), (z, z + 0.09), -0.02, 0.026, self.steel, zinc * 0.75, light, side + "fbt")
            # The handles lie level at the height of one's hip.
            to = y + (0.40 if i % 2 == 0 else -0.40)
            z = up + 1.02 + 0.10 * (i % 2)
            slab(sorted((y, to)), (z, z + 0.035), 0.018, 0.034, self.steel, zinc * 0.95, light, side + "tu")
            if look == 0:
                for z in (up + 0.62, up + 1.42, up + 1.95):
                    slab((y - 0.04, y + 0.04), (z, z + 0.05), -0.02, 0.024, self.steel, zinc * 0.8, light, side + "t")
        if look == 0:
            for s in (-1, 1):
                for z in np.linspace(low + 0.15, high - 0.25, 4):
                    slab(sorted((s * 1.03, s * 1.16)), (z, z + 0.10), -0.04, 0.004, self.steel, base * 0.8, light, side + "t")
        # A plate, the number and the weights.
        d = out(-0.014)
        u0, v0, u1, v1 = np.array(PARTS["plates"], float) / SIDE
        def card(y, z, box, sheet, colour):
            u0, v0, u1, v1 = np.array(box, float) / SIDE
            a, b = (y[1], y[0]) if way < 0 else y
            f.add([[(d, a, z[0]), (d, b, z[0]), (d, b, z[1]), (d, a, z[1])]], sheet, colour, light, [[(u0, v1), (u1, v1), (u1, v0), (u0, v0)]])
        ink = np.array(self.k.colour("steel_white", 0.85)) * 0.2
        left, right = ((0.36, 0.78), (-0.78, -0.36)) if way < 0 else ((-0.78, -0.36), (0.36, 0.78))
        card(left, (up + 0.62, up + 0.98), PARTS["plates"], self.parts, (1, 1, 1))
        card(sorted((right[0] - 0.1, right[1] + 0.1)), (up + 2.12, up + 2.23), MARKS[f"code{int(rng.integers(6))}"], self.marks, ink)
        card(right, (up + 1.52, up + 1.86), MARKS["weights"], self.marks, ink)
        for i in range(2):
            y, z, wide = rng.uniform(-0.75, 0.75), up + rng.uniform(0.2, 1.2), rng.uniform(0.2, 0.38)
            card((y - wide / 2, y + wide / 2), (z, z + wide * 2.0), MARKS[f"rust{int(rng.integers(4))}"], self.marks, self.brown * 0.2)

    def stack(self, letters, seed, is_front, hidden=0):
        """From below to above, as three shapes. Nobody comes so near to the rows behind that their first shape shows.
        The front of so many, from below, is `hidden`. One alone may stand on others, and has little dirt from the ground."""
        out, alone = [], not is_front and len(letters) == 1
        for look in ((1.5, 1.5, 3) if is_front else (3, 2, 3)):
            f = Faces(self.k)
            for level, letter in enumerate(letters):
                self.container(f, look, PITCH * level, letter, 1000 * seed + level, letters[level - 1] if level else None, -1 if alone else level, level == len(letters) - 1, level < hidden)
            out.append(f.done())
        return out

    # ---- What stands before them

    def pallet(self, f, x, y, z, turn, level, tone):
        """Of 1.2 by 0.8 m, 14.4 cm high."""
        c, s = np.cos(turn), np.sin(turn)
        at = Faces(self.k)
        colour = np.array(self.k.colour("planks_grey", tone))
        if level == 2:
            at.box((-0.6, 0.6), (-0.4, 0.4), (0, 0.144), self.wood, colour * 0.75, 0.6)
        else:
            for i, (y0, wide) in enumerate(((-0.4, 0.145), (-0.21, 0.10), (-0.0725, 0.145), (0.11, 0.10), (0.255, 0.145))):
                at.box((-0.6, 0.6), (y0, y0 + wide), (0.122, 0.144), self.wood, colour * (0.85 + 0.09 * ((i * 7) % 4)), 0.85, "fblrt" if level == 0 else "ft")
            for y0 in (-0.4, -0.0725, 0.255):
                if level == 0 or y0 < -0.1:
                    at.box((-0.6, 0.6), (y0, y0 + 0.12), (0.0, 0.022), self.wood, colour * 0.8, 0.45, "fblr")
                for x0 in (-0.6, -0.0725, 0.455):
                    at.box((x0, x0 + 0.145), (y0, y0 + 0.12), (0.022, 0.122), self.wood, colour * 0.72, 0.5, "fblr" if level == 0 else "fl")
            if level == 1:
                at.box((-0.59, 0.59), (-0.2, 0.39), (0.01, 0.121), self.wood, (0.12, 0.11, 0.10), 0.2, "fblr")
        for one, t in at.parts:
            one = one.copy()
            for a, b in ((0, 1), (5, 6)):
                one[:, a], one[:, b] = c * one[:, a] - s * one[:, b], s * one[:, a] + c * one[:, b]
            one[:, :3] += (x, y, z)
            f.parts.append((one, t))

    def pallets(self, level):
        """Three piles, and one that leans on them."""
        rng, f = np.random.default_rng(5), Faces(self.k)
        for x, y, count, turn in ((-1.35, 0.0, 9, 0.03), (0.0, 0.12, 12, -0.02), (1.42, -0.05, 5, 0.05)):
            for i in range(count):
                self.pallet(f, x + rng.normal(0, 0.018), y + rng.normal(0, 0.018), 0.146 * i, turn + rng.normal(0, 0.02), level, rng.uniform(0.75, 1.15))
        if level < 2:
            leaning = Faces(self.k)
            self.pallet(leaning, 0, 0, 0, 0, level, 1.1)
            q = 1.28
            for one, t in leaning.parts:
                one = one.copy()
                for a, b in ((1, 2), (6, 7)):
                    one[:, a], one[:, b] = np.cos(q) * one[:, a] - np.sin(q) * one[:, b], np.sin(q) * one[:, a] + np.cos(q) * one[:, b]
                one[:, :3] += (1.45, -0.62, 0.39)
                f.parts.append((one, t))
        return f.done()

    def round(self, f, middle, profile, sides, sheet, colour, lid=None, sees=0.75):
        """Turned about the vertical: (z, radius) from below to above. `lid` puts a picture on its top."""
        q = np.linspace(0, 2 * np.pi, sides + 1)
        ring = np.array([np.column_stack([middle[0] + r * np.cos(q), middle[1] + r * np.sin(q), np.full(sides + 1, middle[2] + z)]) for z, r in profile])
        wide = self.k.wide(sheet)
        for i in range(len(profile) - 1):
            if profile[i][1] == profile[i + 1][1] == 0:
                continue
            p = np.stack([ring[i, :-1], ring[i, 1:], ring[i + 1, 1:], ring[i + 1, :-1]], 1)
            slope = (profile[i][1] - profile[i + 1][1]) / max(abs(profile[i + 1][0] - profile[i][0]), 1e-3)
            n = unit(np.stack([np.cos(q), np.sin(q), np.full(sides + 1, np.clip(slope, -9, 9))], -1))
            normals = np.stack([n[:-1], n[1:], n[1:], n[:-1]], 1).reshape(-1, 3)
            u = q * profile[0][1] / wide
            uv = np.stack([np.stack([u[:-1], u[1:], u[1:], u[:-1]], 1), 2 - p[..., 2] / wide], -1)
            f.add(p, sheet, colour, np.clip(sees * (0.72 + 0.3 * (p[..., 2:3] - middle[2]) / 0.9), 0.3, 0.95), np.clip(uv, 0, 15.9))
            f.parts[-1][0][:, 5:8] = normals
        if lid:
            z, r = profile[-1]
            u0, v0, u1, v1 = np.array(PARTS[lid], float) / SIDE
            place = ring[-1, :-1]
            uv = np.column_stack([(u0 + u1) / 2 + np.cos(q[:-1]) * (u1 - u0) / 2.1, (v0 + v1) / 2 - np.sin(q[:-1]) * (v1 - v0) / 2.1])
            f.parts.append(shape(place, uv, (0, 0, 1), 0.93, colour, self.parts, 1, [[0, i, i + 1] for i in range(1, sides - 1)]))

    def drum(self, f, x, y, z, paint, times, level):
        colour = np.array(self.k.colour(paint, times))
        r = 0.29
        if level == 0:
            profile = [(0, r), (0.03, r + 0.006), (0.04, r - 0.004), (0.28, r - 0.004), (0.29, r + 0.010), (0.32, r + 0.010), (0.33, r - 0.004), (0.56, r - 0.004), (0.57, r + 0.010), (0.60, r + 0.010), (0.61, r - 0.004), (0.85, r - 0.004), (0.86, r + 0.006), (0.88, r)]
        else:
            profile = [(0, r), (0.88, r)] if level == 2 else [(0, r), (0.29, r), (0.305, r + 0.01), (0.32, r), (0.57, r), (0.585, r + 0.01), (0.60, r), (0.88, r)]
        self.round(f, (x, y, z), profile, (13, 9, 6)[level], self.steel, colour, "lid")
        if level < 2:
            # Rust that ran down from its lid.
            q, reach, low, i, is_bare = self.k.rng.uniform((3.4, 0.2, 0.2, 0, 0), (6.0, 0.6, 0.62, 4, 1))
            if is_bare > 0.65:
                return
            u0, v0, u1, v1 = np.array(MARKS[f"rust{int(i)}"], float) / SIDE
            u0, u1 = (u0, u1) if is_bare > 0.3 else (u1, u0)
            a = np.linspace(q - reach, q + reach, 5)
            p = np.array([[(x + (r + 0.014) * np.cos(b), y + (r + 0.014) * np.sin(b), z + h) for b in a] for h in (low, 0.86)])
            u = np.linspace(u0, u1, 5)
            f.add(np.stack([p[0, :-1], p[0, 1:], p[1, 1:], p[1, :-1]], 1), self.marks, self.brown * 0.2, 0.75,
                  np.stack([np.stack([u[:-1], np.full(4, v1)], -1), np.stack([u[1:], np.full(4, v1)], -1), np.stack([u[1:], np.full(4, v0)], -1), np.stack([u[:-1], np.full(4, v0)], -1)], 1))

    def drums(self, level):
        """Eight on two pallets, and some beside them."""
        self.k.dice(210)
        f = Faces(self.k)
        for x in (-0.75, 0.62):
            self.pallet(f, x, 0, 0, 0.02 * x, level, 0.95)
            for i, (a, b) in enumerate(((-0.3, -0.3), (0.3, -0.3), (-0.3, 0.3), (0.3, 0.3))):
                self.drum(f, x + a, b * 1.02, 0.145, *((("plastic_blue", 0.95), ("plastic_blue", 0.8), ("steel_graphite", 1.1)) if x < 0 else (("steel_oxide", 1.0), ("steel_green", 1.0), ("steel_oxide", 0.85)))[i % 3], level)
        for x, y, paint, times in ((1.75, -0.15, "steel_green", 0.9), (2.35, 0.1, "rust_old", 1.0), (1.98, 0.48, "plastic_blue", 0.85)):
            self.drum(f, x, y, 0, paint, times, level)
        return f.done()

    def pipes(self, level):
        """For a line below the ground, 8 m long, held by posts."""
        self.k.dice(211)
        f, r = Faces(self.k), 0.24
        sides = (14, 9, 6)[level]
        q = np.linspace(0, 2 * np.pi, sides + 1)
        colours = [np.array(self.k.colour("steel_graphite", 1.0)), np.array(self.k.colour("steel_graphite", 1.35)), np.array(self.k.colour("rust_old", 0.85))]
        for row in range(4):
            for i in range(6 - row):
                y, z = (i - (5 - row) / 2) * 2.02 * r, 0.12 + r + row * r * 1.75
                shift, colour = self.k.rng.uniform(-0.12, 0.12), colours[int(self.k.rng.choice(3, p=(0.5, 0.35, 0.15)))] * self.k.rng.uniform(0.85, 1.15)
                a, b = -4 + shift, 4 + shift
                n = np.stack([np.zeros(sides + 1), np.cos(q), np.sin(q)], -1)
                ring = lambda x, s: np.column_stack([np.full(sides + 1, x), y + s * n[:, 1], z + s * n[:, 2]])

                def tubes(p, o, sign, tone, sees):
                    quads = np.stack([p[:-1], o[:-1], o[1:], p[1:]], 1)
                    f.add(quads if sign > 0 else quads[:, ::-1], self.steel, tone, sees)
                    way = np.stack([n[:-1], n[:-1], n[1:], n[1:]], 1) * sign
                    f.parts[-1][0][:, 5:8] = (way if sign > 0 else way[:, ::-1]).reshape(-1, 3)
                tubes(ring(b, r), ring(a, r), 1, colour, 0.5 + 0.12 * row)
                for x, way in ((a, -1), (b, 1)):
                    # Its thick edge, and a dark way into it.
                    wall = np.stack([ring(x, r)[:-1], ring(x, r)[1:], ring(x, r * 0.88)[1:], ring(x, r * 0.88)[:-1]], 1)
                    f.add(wall if way > 0 else wall[:, ::-1], self.steel, colour * 1.3, 0.8, normal=(way, 0, 0))
                    if level < 2:
                        tubes(ring(x, r * 0.88), ring(x - way * 0.9, r * 0.88), -way if way > 0 else 1, (0.16, 0.12, 0.10), 0.30)
                    disc = ring(x - way * (0.9 if level < 2 else 0.02), r * 0.88)[:-1]
                    f.parts.append(shape(disc if way > 0 else disc[::-1], [[0.3, 0.3]] * sides, (way, 0, 0), 0.05, (0.05, 0.05, 0.05), self.steel, 1, [[0, j, j + 1] for j in range(1, sides - 1)]))
        wood = np.array(self.k.colour("planks_grey", 0.75))
        for x in (-2.6, 2.6):
            f.box((x - 0.07, x + 0.07), (-1.75, 1.75), (0, 0.12), self.wood, wood, 0.55)
            for y in (-1.62, 1.62):
                f.box((x - 0.06, x + 0.06), (y - 0.06, y + 0.06), (0.1, 1.25), self.steel, np.array(self.k.colour("steel_yellow", 0.6)), 0.75)
        return f.done()

    def mast(self, level, high=21.0):
        """Of zinc, with seven lamps that are off in the daytime. They look to the track and a little down."""
        f = Faces(self.k)
        zinc, dark = np.array(self.k.colour("galvanised", 0.9)), np.array(self.k.colour("steel_graphite", 0.8))
        self.round(f, (0, 0, FOOT), [(0, 0.55), (0.6 + 0.30, 0.55), (0.6 + 0.34, 0.45), (0.6 + 0.35, 0.0)], (14, 8, 6)[level], self.concrete, np.array(self.k.colour("concrete_old")), sees=0.8)
        self.round(f, (0, 0, 0.3), [(0, 0.20), (7, 0.17), (14, 0.13), (high - 0.3, 0.09)] if level < 2 else [(0, 0.20), (high - 0.3, 0.09)], (12, 7, 4)[level], self.steel, zinc, sees=0.72)
        if level < 2:
            self.round(f, (0, 0, 0.34), [(0, 0.34), (0.04, 0.34), (0.05, 0.2)], 10, self.steel, zinc * 0.8)
            f.box((-0.17, 0.17), (-0.36, -0.18), (0.85, 1.55), self.steel, zinc * 0.8, 0.75, "fblrt")
            for i in range(28 if level == 0 else 0):
                z = 3.0 + 0.62 * i
                f.box((0.10, 0.36), (-0.012, 0.012), (z, z + 0.025), self.steel, zinc * 0.7, 0.8, "fbt")
        for z, half in ((high, 1.5), (high - 0.85, 1.1)):
            f.box((-half, half), (-0.06, 0.06), (z - 0.06, z + 0.06), self.steel, dark, 0.85, "fblrtu")
        u0, v0, u1, v1 = np.array(PARTS["lamp"], float) / SIDE
        for z, count in ((high + 0.32, 4), (high - 0.52, 3)):
            for i in range(count):
                x, lean = (i + 0.5 - count / 2) * 0.76, 0.42
                c, s = np.cos(lean), np.sin(lean)
                at = lambda a, b, h: (x + a, b * c - h * s - 0.18, z + b * s + h * c)
                w, h, d = 0.30, 0.22, 0.13
                f.add([[at(-w, -d, -h), at(w, -d, -h), at(w, -d, h), at(-w, -d, h)]], self.parts, (1, 1, 1), 0.85, [[(u0, v1), (u1, v1), (u1, v0), (u0, v0)]])
                back = [[at(w, d, -h), at(-w, d, -h), at(-w, d, h), at(w, d, h)], [at(-w, d, -h), at(-w, -d, -h), at(-w, -d, h), at(-w, d, h)],
                        [at(w, -d, -h), at(w, d, -h), at(w, d, h), at(w, -d, h)], [at(-w, -d, h), at(w, -d, h), at(w, d, h), at(-w, d, h)], [at(-w, d, -h), at(w, d, -h), at(w, -d, -h), at(-w, -d, -h)]]
                f.add(back, self.steel, dark, 0.8)
        return f.done()

    def stairs(self, level, radius, high):
        """Round a tank of this radius, whose middle is at 0. They begin at the right and go up to its edge."""
        f = Faces(self.k)
        zinc = np.array(self.k.colour("galvanised", 0.8))
        count = int(round(high / 0.21))
        inner, outer = radius + 0.06, radius + 0.86
        # Each step goes 0.25 m along the middle of the way, from the right side of the front to the left.
        turn = 0.255 / (radius + 0.45)
        begin = -np.pi / 2 + 0.5 * count * turn
        q = begin - np.arange(count + 1) * turn
        z = np.linspace(0, high, count + 1)
        at = lambda a, r, h: np.stack(np.broadcast_arrays(r * np.cos(a), r * np.sin(a), h), -1)
        step = 1 if level < 2 else 4
        a, b, h = q[:-1:step], q[1::step] if step == 1 else np.minimum.reduce([q[:-1:step]]) - step * turn, z[1::step] if step == 1 else z[:-1:step] + step * high / count / 2
        n = min(len(a), len(b), len(h))
        a, b, h = a[:n], b[:n], h[:n]
        if level == 2:
            # A band that rises, as one sees it from afar.
            h0, h1 = z[:-1:step][:n], z[:-1:step][:n] + step * high / count
        else:
            h0 = h1 = h
        f.add(np.stack([at(a, outer, h0), at(a, inner, h0), at(b, inner, h1), at(b, outer, h1)], 1), self.steel, zinc * 0.9, 0.85, normal=(0, 0, 1))
        f.add(np.stack([at(a, outer, h0), at(a, inner, h0), at(b, inner, h1), at(b, outer, h1)], 1)[:, ::-1] - (0, 0, 0.03), self.steel, zinc * 0.5, 0.35, normal=(0, -1, 0))
        a, b, low, top = q[:-1:step][:n], b, z[:-1:step][:n], z[:-1:step][:n] + step * high / count
        band = lambda r, d0, d1: np.stack([at(b, r, top + d0), at(a, r, low + d0), at(a, r, low + d1), at(b, r, top + d1)], 1)
        for r in ((outer, inner) if level == 0 else (outer,)):
            f.add(band(r, -0.10, 0.12), self.steel, zinc, 0.8)
            f.add(band(r, -0.10, 0.12)[:, ::-1], self.steel, zinc * 0.7, 0.5)
        for d in ((1.05, 0.58) if level < 2 else (1.03,)):
            wide = 0.04 if level < 2 else 0.055
            f.add(band(outer, d, d + wide), self.steel, zinc, 0.85)
            f.add(band(outer, d, d + wide)[:, ::-1], self.steel, zinc * 0.9, 0.8)
        every = (4, 4, 8)[level]
        a, h = q[::every], z[::every]
        w = 0.022 / outer
        posts = np.stack([at(a - w, outer, h), at(a + w, outer, h), at(a + w, outer, h + 1.07), at(a - w, outer, h + 1.07)], 1)
        f.add(posts, self.steel, zinc, 0.85)
        f.add(posts[:, ::-1], self.steel, zinc * 0.8, 0.8)
        # What holds them to the tank, and a landing at the top.
        a, h = q[2::8], z[2::8] - 0.12
        if level < 2:
            f.add(np.stack([at(a, outer, h - 0.05), at(a, inner - 0.05, h - 0.55), at(a, inner - 0.05, h - 0.47), at(a, outer, h + 0.03)], 1), self.steel, zinc * 0.7, 0.6)
            f.add(np.stack([at(a, outer, h - 0.05), at(a, inner - 0.05, h - 0.55), at(a, inner - 0.05, h - 0.47), at(a, outer, h + 0.03)], 1)[:, ::-1], self.steel, zinc * 0.7, 0.6)
        end = q[-1] - np.linspace(0, 1.3 / outer, 3)
        for i in range(2):
            top = [at(end[i + 1], outer, high), at(end[i], outer, high), at(end[i], inner, high), at(end[i + 1], inner, high)]
            f.add([top], self.steel, zinc * 0.9, 0.9, normal=(0, 0, 1))
            f.add([np.array(top[::-1]) - (0, 0, 0.06)], self.steel, zinc * 0.5, 0.3, normal=(0, -1, 0))
            for d0, d1 in ((-0.10, 0.12), (1.03, 1.08)):
                rail = [at(end[i + 1], outer, high + d0), at(end[i], outer, high + d0), at(end[i], outer, high + d1), at(end[i + 1], outer, high + d1)]
                f.add([rail, rail[::-1]], self.steel, zinc, 0.85)
        return f.done()

    # ---- Vehicles

    def vehicle(self, level, body, times):
        k = self.k
        paint = lambda name, bright=1.0, **how: Paint(self.steel, k.colour(name, bright), **{"dust": 1.0, **how})
        paints = {"body": paint(body, times), "pale": paint("steel_white", 0.6), "frame": paint("steel_graphite", 0.75), "dark": Paint(self.plastic, k.colour("iron", 0.5), 1.5, dust=0.5, sees=0.35),
                  "glass": Paint(self.glass, k.colour("glass"), 3.0, dust=0.12), "seat": Paint(self.plastic, k.colour("rubber", 1.3), 1.5, dust=0.2), "rubber": Paint(self.rubber, k.colour("rubber"), 1.5, dust=0.3),
                  "tyre": Paint(self.rubber, k.colour("rubber", 1.15), 1.5, dust=0.35, sees=0.7), "tread": Paint(self.rubber, k.colour("rubber", 1.35), 1.5, dust=0.45, sees=0.55),
                  "steel": paint("galvanised", 0.8, dust=0.4), "chrome": paint("galvanised", 1.4, dust=0.0), "parts": Paint(self.parts, (1, 1, 1), dust=0.4, pale=0.45)}
        return Vehicle(paints, self.dust, level)

    @staticmethod
    def limb(a, b, wide, high, more=None):
        """A square beam from a to b in the plane of x and z. `more` is its width and height at b."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        way = unit(b - a)
        up = np.array([-way[2], 0, way[0]])
        ring = lambda p, w, h: [p + np.array([0, s * w / 2, 0]) + up * t * h / 2 for s, t in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        return lofted([ring(a, wide, high), ring(b, *(more or (wide, high)))])

    def stacker(self, level):
        """Four wheels before, two behind, and a boom over the cabin that lifts containers by their corners. It is parked, with the boom low."""
        v = self.vehicle(level, "steel_orange", 0.72)
        v.wheels(2.55, 1.98, 0.86, 0.55, 0.50, PARTS["stacker_rim"], v.paints[v.number("parts")], 0.16, True)
        v.wheels(-3.05, 1.55, 0.86, 0.55, 0.50, PARTS["stacker_rim"], v.paints[v.number("parts")], 0.12)
        near = level < 2
        # Frame, axle, counterweight, and the engine's cover.
        v.add(v.box((-3.7, 3.3), (-0.70, 0.70), (0.72, 1.45), 0.04), "body")
        v.add(v.box((2.2, 2.9), (-1.4, 1.4), (0.60, 1.15), 0.06), "frame")
        v.add(tower([(0.95, -4.75, -3.95, 1.30, 0.25, 0.05), (1.15, -4.95, -3.9, 1.42, 0.35, 0.05), (2.15, -4.95, -3.9, 1.42, 0.35, 0.05), (2.35, -4.8, -3.95, 1.32, 0.35, 0.05)], (4, 2, 1)[level]), "body")
        v.add(v.box((-3.9, -1.25), (-0.72, 0.72), (1.42, 2.12), 0.06, 2), "body")
        for y in (-1, 1):
            v.add(v.box((-1.95, 0.9), sorted((y * 0.74, y * 1.62)), (0.78, 1.52), 0.05), "frame")
            v.add(v.box((1.55, 3.55), sorted((y * 0.72, y * 2.02)), (1.80, 1.87), 0.02), "body")
            v.add(v.box((3.5, 3.56), sorted((y * 0.72, y * 2.02)), (1.35, 1.86), 0.02), "body")
            v.add(v.box((-3.95, -2.15), sorted((y * 0.72, y * 1.58)), (1.78, 1.84), 0.02), "body")
            if near:
                # Steps, a deck to walk on, and its rail.
                for i in range(3):
                    v.add(v.box((-0.1 + 0.02 * i, 0.5), sorted((y * 1.60, y * 1.86)), (0.50 + 0.36 * i, 0.54 + 0.36 * i), 0.01), "steel")
                rail = [(-3.8, y * 1.52, 1.84), (-3.8, y * 1.52, 2.85), (-2.2, y * 1.52, 2.85), (-2.2, y * 1.52, 1.84)]
                v.add(tube(rail, 0.022, (6, 4)[level]), "pale")
                v.add(tube([(-3.8, y * 1.52, 2.35), (-2.2, y * 1.52, 2.35)], 0.018, (6, 4)[level]), "pale")
        u = lambda box, y, z, axis: v.paints[v.number("parts")].but(uv=spread(box, y, z, axis))
        v.add((np.array([(-4.962, 1.05, 1.25), (-4.962, -1.05, 1.25), (-4.962, -1.05, 1.62), (-4.962, 1.05, 1.62)]), [(0, 1, 2, 3)]), u(PARTS["chevron"][:2] + (1024, 64), (1.05, -1.05), (1.25, 1.62), 1))
        if near:
            v.add((np.array([(-4.964, 0.62, 1.70), (-4.964, -0.62, 1.70), (-4.964, -0.62, 2.08), (-4.964, 0.62, 2.08)]), [(0, 1, 2, 3)]), u(PARTS["grille"], (0.62, -0.62), (1.70, 2.08), 1))
            for y in (-1, 1):
                a, b = (0.62, 1.12) if y > 0 else (-1.12, -0.62)
                v.add((np.array([(-4.966, b, 1.74), (-4.966, a, 1.74), (-4.966, a, 1.94), (-4.966, b, 1.94)]), [(0, 1, 2, 3)]), u(PARTS["tail"], (b, a) if y > 0 else (a, b), (1.74, 1.94), 1))
                c = (-3.7, -1.5)
                p = np.array([(c[0], y * 0.725, 1.55), (c[1], y * 0.725, 1.55), (c[1], y * 0.725, 2.02), (c[0], y * 0.725, 2.02)])
                v.add((p if y < 0 else p[::-1], [(0, 1, 2, 3)]), u(PARTS["grille"], c, (1.55, 2.02), 0))
        # The cabin has glass on all sides.
        side = [(-0.86, 2.28), (0.42, 2.28), (0.30, 3.28), (-0.86, 3.28)]
        cab = tower([(1.48, -1.05, 0.62, 0.68, 0.06, 0.10), (2.2, -1.05, 0.66, 0.70, 0.06, 0.10), (3.36, -1.02, 0.48, 0.66, 0.06, 0.10), (3.46, -0.98, 0.42, 0.62, 0.08, 0.12)], (3, 1, 1)[level])
        v.shell(cab, "body", (), [("front", [(-0.56, 2.1), (0.56, 2.1), (0.54, 3.28), (-0.54, 3.28)], 0.06), ("right", side, 0.05), ("left", side, 0.05), ("back", [(-0.52, 2.4), (0.52, 2.4), (0.50, 3.22), (-0.50, 3.22)], 0.05)])
        if near:
            v.add(tube([(-0.6, 0.45, 3.46), (-0.6, 0.45, 3.66)], 0.06, 8), Paint(self.plastic, self.k.colour("plastic_orange", 0.8), dust=0.1))
        # The boom: its foot stands on two plates behind, and two cylinders hold it.
        foot, lean, long = np.array([-4.25, 0, 3.35]), 0.40, 9.6
        way = np.array([np.cos(lean), 0, np.sin(lean)])
        tip = foot + way * long
        for y in (-0.62, 0.62):
            v.add(lofted([[(-4.75, y - 0.06, 2.2), (-3.4, y - 0.06, 2.2), (-3.4, y + 0.06, 2.2), (-4.75, y + 0.06, 2.2)], [(-4.55, y - 0.06, 3.65), (-3.95, y - 0.06, 3.65), (-3.95, y + 0.06, 3.65), (-4.55, y + 0.06, 3.65)]]), "body")
        v.add(self.limb(foot - way * 0.35, foot + way * 6.7, 0.78, 0.92, (0.78, 0.80)), "body")
        v.add(self.limb(foot + way * 6.6, tip, 0.62, 0.62), "pale")
        if near:
            v.add(self.limb(foot + way * 6.35, foot + way * 6.75, 0.86, 0.90), "body")
        for y in (-0.98, 0.98):
            a, b = np.array([1.15, y, 1.35]), foot + way * 4.9 + np.array([0, y, -0.25])
            v.add(tube([a, a + (b - a) * 0.62], 0.15, (10, 6, 4)[level]), "frame")
            v.add(tube([a + (b - a) * 0.6, b], 0.085, (8, 5, 4)[level]), "chrome")
        if near:
            v.add(tube([foot + way * 4.9 + (0, -1.05, -0.25), foot + way * 4.9 + (0, 1.05, -0.25)], 0.09, (8, 5)[level]), "frame")
            v.add(tube([foot + way * 0.5 + (0, 0.2, 0.52), foot + way * 6.0 + (0, 0.2, 0.50)], 0.035, 5), "rubber")
        # What grips a container, across.
        x, z = tip[0] - 0.05, tip[2]
        v.add(v.box((x - 0.32, x + 0.32), (-0.40, 0.40), (z - 1.35, z + 0.42), 0.06), "frame")
        v.add(tube([(x, 0, z - 1.6), (x, 0, z - 1.3)], 0.52, (14, 8, 6)[level]), "frame")
        v.add(v.box((x - 0.42, x + 0.42), (-2.0, 2.0), (z - 2.0, z - 1.58), 0.03), "body")
        for y in (-1, 1):
            v.add(v.box((x - 0.24, x + 0.24), sorted((y * 1.9, y * 2.88)), (z - 1.95, z - 1.65), 0.02), "pale")
            v.add(v.box((x - 1.2, x + 1.2), sorted((y * 2.80, y * 3.04)), (z - 2.02, z - 1.70), 0.03), "body")
            if near:
                for a in (-1.12, 1.12):
                    v.add(v.box((x + a - 0.09, x + a + 0.09), sorted((y * 2.82, y * 3.03)), (z - 2.20, z - 2.0), 0.02), "steel")
        return v.done()

    def lift(self, level):
        """A fork lift for 2.5 t, with its forks on the ground."""
        v = self.vehicle(level, "steel_yellow", 0.80)
        rims = v.paints[v.number("parts")]
        v.wheels(0.62, 0.57, 0.335, 0.22, 0.20, PARTS["lift_rim"], rims, 0.05)
        v.wheels(-0.88, 0.54, 0.27, 0.18, 0.16, PARTS["lift_rim"], rims, 0.04)
        near = level < 2
        body = tower([(0.22, -0.75, 0.86, 0.40, 0.05, 0.05), (0.32, -0.78, 0.90, 0.52, 0.05, 0.05), (0.72, -0.80, 0.92, 0.55, 0.06, 0.06), (0.80, -0.78, 0.86, 0.52, 0.06, 0.06)], (3, 1, 1)[level])
        v.shell(body, "body", [(0.62, 0.40, 0.335, 0.62)])
        # Behind is the weight that keeps it on its wheels.
        v.add(tower([(0.24, -1.30, -0.72, 0.44, 0.22, 0.03), (0.40, -1.42, -0.72, 0.55, 0.28, 0.03), (0.98, -1.42, -0.72, 0.56, 0.28, 0.03), (1.08, -1.32, -0.74, 0.50, 0.26, 0.03)], (4, 2, 1)[level]), "frame")
        v.add(v.box((-0.78, 0.0), (-0.47, 0.47), (0.78, 1.02), 0.05, 2), "body")
        v.add(v.box((-0.55, -0.05), (-0.25, 0.25), (1.0, 1.14), 0.05, 2), "seat")
        v.add(v.box((-0.66, -0.52), (-0.24, 0.24), (1.06, 1.58), 0.06, 2), "seat")
        v.add(v.box((0.62, 0.86), (-0.42, 0.42), (0.78, 1.18), 0.05), "body")
        if near:
            sides = (7, 4)[level]
            v.add(tube([(0.66, 0, 1.12), (0.42, 0, 1.36)], 0.025, sides), "dark")
            ring = [(0.41 + 0.09 * np.sin(q), 0.17 * np.cos(q), 1.38 + 0.11 * np.sin(q)) for q in np.linspace(0, 2 * np.pi, 13)]
            v.add(tube(ring, 0.014, 5 if level == 0 else 3), "rubber")
            for y in (-1, 1):
                p = np.array([(-1.426, y * 0.12, 0.62), (-1.426, y * 0.36, 0.62), (-1.426, y * 0.36, 0.74), (-1.426, y * 0.12, 0.74)])
                v.add((p if y < 0 else p[::-1], [(0, 1, 2, 3)]), rims.but(uv=spread(PARTS["tail"], (y * 0.12, y * 0.36), (0.62, 0.74), 1)))
        # A roof of bars.
        for y in (-0.48, 0.48):
            v.add(tube([(0.72, y, 0.95), (0.44, y, 2.08), (-0.72, y, 2.12), (-0.98, y, 1.02)], 0.032, (8, 5, 4)[level]), "frame")
        if near:
            for x in np.linspace(-0.68, 0.40, (8, 5)[level]):
                v.add(v.box((x - 0.018, x + 0.018), (-0.48, 0.48), (2.08, 2.13), 0.0), "frame")
            v.add(tube([(-0.72, 0.32, 2.12), (-0.72, 0.32, 2.27)], 0.055, 8), Paint(self.plastic, self.k.colour("plastic_orange", 0.8), dust=0.1))
        else:
            v.add(box_of((-0.72, 0.42), (-0.48, 0.48), (2.07, 2.12)), "frame")
        # The mast, its carriage and the forks.
        for y in (-0.36, 0.36):
            v.add(v.box((1.02, 1.15), (y - 0.045, y + 0.045), (0.06, 2.12), 0.008), "frame")
            if near:
                v.add(v.box((1.04, 1.13), (y * 0.76 - 0.03, y * 0.76 + 0.03), (0.10, 2.16), 0.006), "frame")
            v.add(tube([(1.0, y * 0.5, 0.2), (1.0, y * 0.5, 1.7)], 0.03, (7, 4, 3)[level]), "chrome")
            v.add(v.box((1.20, 1.245), (y * 0.72 - 0.05, y * 0.72 + 0.05), (0.035, 0.62), 0.004), "steel")
            v.add(lofted([[(1.20, y * 0.72 - 0.05, 0.03), (1.20, y * 0.72 + 0.05, 0.03), (1.20, y * 0.72 + 0.05, 0.075), (1.20, y * 0.72 - 0.05, 0.075)][::-1], [(2.30, y * 0.72 - 0.04, 0.03), (2.30, y * 0.72 + 0.04, 0.03), (2.30, y * 0.72 + 0.04, 0.042), (2.30, y * 0.72 - 0.04, 0.042)][::-1]][::-1]), "steel")
        for z in (0.12, 0.50, 1.10):
            v.add(v.box((1.14, 1.20), (-0.50, 0.50), (z, z + 0.09), 0.006), "frame")
        if near:
            for y in np.linspace(-0.46, 0.46, 6):
                v.add(v.box((1.15, 1.18), (y - 0.014, y + 0.014), (0.58, 1.12), 0.0), "frame")
        return v.done()


# From below to above: r red, b blue, g green, y yellow, w grey, o oxide. The first ones are those of the front row, one for each
# place, with the colours that the game has there. The others stand behind, and places/moewenkai/port.py takes the most like one.
FRONT = ("wy", "oo", "w", "byw", "r", "gy", "ob")
# One container for each colour in the rows behind, and a second one for the colours that stand there most.
BEHIND = ("r", "b", "g", "y", "w", "o", "r2", "g2", "w2", "y2")
# Those that have others 16 cm before them, without fronts.
HIDDEN = ("gb", "ow", "ryb")
# The tanks' radius in m, and how high their edge is above the basin.
# The fourth is like the second, only 2% smaller.
TANKS = ((5.98, 11.64), (8.31, 11.64), (7.46, 11.40))
# For drafts: only names that begin like one of these.
ONLY = None


def make(k):
    s = Port(k)
    kinds = {f"front{i}_{letters}": lambda i=i, letters=letters: s.stack(letters, i + 1, True) for i, letters in enumerate(FRONT)}
    kinds |= {f"behind_{name}": lambda i=i, name=name: s.stack(name[0], i + 101, False) for i, name in enumerate(BEHIND)}
    kinds |= {f"hidden_{letters}": lambda i=i, letters=letters: s.stack(letters, i + 121, False, len(letters)) for i, letters in enumerate(HIDDEN)}
    three = lambda one, *rest: [one(level, *rest) for level in range(3)]
    # What nobody comes near to begins with its second shape.
    two = lambda one, *rest: [one(level, *rest) for level in (1, 1, 2)]
    kinds |= {name: lambda one=one: two(one) for name, one in (("pallets", s.pallets), ("drums", s.drums), ("pipes", s.pipes), ("mast", s.mast))}
    kinds |= {name: lambda one=one: three(one) for name, one in (("stacker", s.stacker), ("lift", s.lift))}
    kinds |= {f"stairs{i}": lambda tank=tank: two(s.stairs, *tank) for i, tank in enumerate(TANKS)}
    return {name: one() for name, one in kinds.items() if ONLY is None or name.startswith(ONLY)}
