"""A wine grower's farm: house, barn, gate with its name, courtyard wall, old press, barrels, trailer with tubs, well, bottles.

Each shape has its front to -y and its foot at 0, and the yard's floor follows the land where places/rabenkamm/winery.py puts it.
"""
import bpy
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, moved, shape, together, unit
from lib.solids import Solids, same

FOOT = -0.9
# How much the land rises there for each m along x and y, and how it bends along x.
SLOPE, BEND = (-0.0295, -0.0051), -0.00006
# Faded green on planks, whose scan is a bluish green already: wood_green, but without that.
GREEN = (0.52, 0.71, 0.48)
NAME, YEAR = "WEINGUT DORNAMSEL", "1783"
# Pictures on the first sheet, in pixels: left, top, right and bottom.
SIGN, HEAD, ENDS, GRAPES = (0, 0, 1024, 200), (0, 208, 256, 464), (264, 208, 776, 720), (0, 472, 256, 728)
STONE, LABEL, CURTAIN = (784, 208, 1024, 336), (784, 344, 1024, 408), (784, 416, 912, 672)
# And on the second one, which has holes: two kinds of vine leaves, hanging shoots, and a window box.
LEAVES, SHOOTS, FLOWERS = ((0, 0, 512, 512), (512, 0, 1024, 512)), (0, 512, 512, 1024), (512, 640, 1024, 1024)


# ---- Pictures

def rows_and_columns():
    y, x = np.mgrid[0:SIDE, 0:SIDE].astype(np.float32) + 0.5
    return x, y


def bumps(rng, size, stretch=1.0):
    """From about -1 to 1, in bumps of this many pixels, `stretch` times as long along x."""
    x, y = rows_and_columns()
    x, y = x / size / stretch, y / size
    raw = rng.standard_normal((int(SIDE / size) + 3, int(SIDE / size / stretch) + 3))
    i, j = y.astype(int), x.astype(int)
    a, b = y - i, x - j
    a, b = a * a * (3 - 2 * a), b * b * (3 - 2 * b)
    return (raw[i, j] * (1 - b) + raw[i, j + 1] * b) * (1 - a) + (raw[i + 1, j] * (1 - b) + raw[i + 1, j + 1] * b) * a


def letters(words):
    """Triangles of a line of text in Blender's own font, with capitals 1 high."""
    curve = bpy.data.curves.new("words", "FONT")
    curve.body, curve.resolution_u, curve.fill_mode = words, 4, "FRONT"
    thing = bpy.data.objects.new("words", curve)
    bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    mesh.calc_loop_triangles()
    out = np.array([[mesh.vertices[i].co[:2] for i in t.vertices] for t in mesh.loop_triangles]) / 0.70
    bpy.data.objects.remove(thing)
    return out


def written(words, box, high):
    """How much of each pixel letters cover, in the middle of a box and `high` pixels tall, but no wider than it."""
    t = letters(words)
    low, top = t[..., 0].min(), t[..., 0].max()
    size = min(high, 0.92 * (box[2] - box[0]) / (top - low))
    p = np.stack([(t[..., 0] - (low + top) / 2) * size + (box[0] + box[2]) / 2, (box[1] + box[3]) / 2 + size / 2 - t[..., 1] * size], -1) * 3
    hit = np.zeros((SIDE * 3, SIDE * 3), bool)
    for tri in p:
        (u0, v0), (u1, v1) = np.floor(tri.min(0)).astype(int), np.ceil(tri.max(0)).astype(int) + 1
        y, x = np.mgrid[v0:v1, u0:u1] + 0.5
        side = [(b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) for a, b in zip(tri, np.roll(tri, -1, 0))]
        hit[v0:v1, u0:u1] |= np.all([s >= 0 for s in side], 0) | np.all([s <= 0 for s in side], 0)
    return hit.reshape(SIDE, 3, SIDE, 3).mean((1, 3))[..., None]


def solid_sheet(k):
    """In light: the sign over the gate, the head of a barrel, bottles from below, grapes, and small things."""
    rng = k.rng
    x, y = rows_and_columns()
    paint = lambda name, times=1.0: np.array(k.colour(name, times)) * 0.2
    out = np.ones((SIDE, SIDE, 3), np.float32) * 0.2
    grain, dirt, fine = bumps(rng, 3, 22.0)[..., None], bumps(rng, 46)[..., None], bumps(rng, 2.5)[..., None]

    def on(box, colour, cover=1.0):
        a = (slice(box[1], box[3]), slice(box[0], box[2]))
        c = cover[a] if np.ndim(cover) else cover
        out[a] = out[a] * (1 - c) + (colour[a] if np.ndim(colour) > 1 else np.asarray(colour)) * c

    # The sign: three boards, dark green, its letters worn off here and there.
    seams = np.minimum(np.abs(y - 66), np.abs(y - 134))[..., None]
    on(SIGN, paint("door_green") * (1 + 0.16 * grain + 0.16 * dirt) * np.clip(0.35 + seams / 3, 0, 1))
    worn = np.clip(0.93 - 0.55 * np.clip(dirt - 0.75, 0, 1) - 0.35 * np.clip(grain - 0.9, 0, 1), 0, 1)
    edge = np.minimum(np.minimum(x, SIDE - x), np.minimum(y, 200 - y))[..., None]
    on(SIGN, paint("paint_straw", 0.8), np.clip(2.5 - np.abs(edge - 14), 0, 1) * worn)
    on(SIGN, paint("paint_straw", 0.92), written(NAME, SIGN, 92) * worn)
    # The head of a barrel: staves, the edge of its hoop, and a burnt mark.
    middle = np.array([(HEAD[0] + HEAD[2]) / 2, (HEAD[1] + HEAD[3]) / 2])
    r = np.hypot(x - middle[0], y - middle[1])[..., None]
    board = np.floor((x - HEAD[0]) / 37).astype(int) % 8
    tone = np.array([1.0, 0.84, 1.1, 0.93, 1.05, 0.8, 0.97, 1.08])[board][..., None]
    gap = np.clip(np.abs((x - HEAD[0]) % 37 - 18.5) - 17.0, 0, 1.5)[..., None] / 1.5
    on(HEAD, paint("planks_raw", 0.95) * tone * (1 - 0.65 * gap) * (1 + 0.14 * dirt + 0.08 * fine) * np.clip(1.15 - (r / 128) ** 6 * 0.5, 0.3, 1.2))
    on(HEAD, paint("rust_dark"), np.clip(r - 117, 0, 1))
    on(HEAD, paint("rust_dark", 0.9), 0.7 * written("D", HEAD, 62))
    on(HEAD, paint("rust_dark", 0.9), 0.6 * np.clip(2.0 - np.abs(r - 58), 0, 1))
    # Bottles in a crate, seen from below, in rows that lie in each other's gaps.
    on(ENDS, np.array([0.006, 0.007, 0.006]))
    step, down = 512 / 14, 512 / 16
    for row in range(16):
        for column in range(15):
            cx = ENDS[0] + (column + 0.5 * (row % 2)) * step + rng.uniform(-1.2, 1.2)
            cy = ENDS[1] + (row + 0.5) * down + rng.uniform(-1.2, 1.2)
            box = (max(int(cx - 20), ENDS[0]), max(int(cy - 20), ENDS[1]), min(int(cx + 20), ENDS[2]), min(int(cy + 20), ENDS[3]))
            away = np.hypot(x - cx, y - cy)[..., None]
            glass = np.array([0.050, 0.092, 0.040]) if rng.random() < 0.8 else np.array([0.130, 0.078, 0.032])
            light = 0.55 + 0.75 * np.clip(1 - np.abs(away - 12.5) / 3.0, 0, 1) - 0.35 * np.clip(1 - away / 7, 0, 1) + 0.35 * np.clip((cy - y)[..., None] / 16, -0.5, 1)
            on(box, glass * light * rng.uniform(0.7, 1.35) + 0.012 * np.clip(0.4 + dirt, 0, 1), np.clip(16.4 - away, 0, 1))
            spark = np.hypot(x - cx + 4.5, y - cy + 7.5)[..., None]
            on(box, np.array([0.22, 0.25, 0.25]), 0.7 * np.clip(2.2 - spark, 0, 1))
    # Grapes, the last ones on top, with some leaves between them.
    on(GRAPES, np.array([0.012, 0.010, 0.014]))
    for i in range(1500):
        cx, cy, size = rng.uniform(GRAPES[0], GRAPES[2]), rng.uniform(GRAPES[1], GRAPES[3]), rng.uniform(5.5, 7.5)
        box = (max(int(cx - 9), GRAPES[0]), max(int(cy - 9), GRAPES[1]), min(int(cx + 9), GRAPES[2]), min(int(cy + 9), GRAPES[3]))
        if box[2] <= box[0] or box[3] <= box[1]:
            continue
        away = np.hypot(x - cx, y - cy)[..., None]
        light = np.clip(1.25 - 0.09 * (np.hypot(x - cx + 2.2, y - cy + 2.8)[..., None]), 0.25, 1.2) * rng.uniform(0.6, 1.2)
        colour = np.array([0.036, 0.024, 0.040]) if i % 23 else np.array([0.095, 0.110, 0.030])
        on(box, colour * light, np.clip(size - away, 0, 1))
    # The year on the stone above the cellar's door, cut into it.
    stone = paint("sandstone", 1.05) * (1 + 0.10 * dirt + 0.10 * fine)
    cut = written(YEAR, STONE, 70)
    on(STONE, stone)
    on(STONE, stone * 0.36, np.roll(cut, (-1, -1), (0, 1)))
    on(STONE, stone * 1.25, np.clip(np.roll(cut, (2, 2), (0, 1)) - cut, 0, 1))
    on(LABEL, paint("planks_raw", 0.95) * (1 + 0.18 * grain + 0.1 * dirt))
    on(LABEL, paint("rust_dark", 0.8), 0.75 * written("DORNAMSEL", LABEL, 34))
    folds = (np.sin((x - CURTAIN[0]) / 128 * 2 * np.pi * 6 + 1.2 * np.sin(y / 70)) * 0.5 + 0.5)[..., None]
    on(CURTAIN, paint("canvas_white", 0.62) * (0.45 + 0.6 * folds) * (0.8 + 0.2 * (CURTAIN[3] - y)[..., None] / 256))
    return coded(np.clip(out, 0, 1))


def leafy_sheet(k):
    """Vine leaves from a scan of leaves like them, laid over each other, and flowers of a window box."""
    rng = k.rng
    decode = lambda a: np.where(a <= 0.04045, a / 12.92, ((a + 0.055) / 1.055) ** 2.4)
    seen = decode(k.squared("LeafSet025", "LeafSet025_2K-JPG_Color.jpg")[..., :3])
    mask = k.squared("LeafSet025", "LeafSet025_2K-JPG_Opacity.jpg")[..., :1]
    seen = seen / ((seen * mask).sum((0, 1)) / mask.sum())
    green, young = np.array(k.colour("vine")) * 0.2, np.array(k.colour("vine_young")) * 0.2
    colour, alpha = np.ones((SIDE, SIDE, 3), np.float32) * green * 0.5, np.zeros((SIDE, SIDE, 1), np.float32)

    def leaf(cx, cy, size, light, box, tint):
        """One of nine, turned, its middle at a pixel, `size` pixels wide."""
        x0, y0 = max(int(cx - size * 0.72), box[0] + 2), max(int(cy - size * 0.72), box[1] + 2)
        x1, y1 = min(int(cx + size * 0.72), box[2] - 2), min(int(cy + size * 0.72), box[3] - 2)
        if x1 <= x0 or y1 <= y0:
            return
        y, x = np.mgrid[y0:y1, x0:x1] + 0.5
        turn, squeeze, which = rng.uniform(0, 2 * np.pi), rng.uniform(0.65, 1.0), rng.integers(9)
        c, s = np.cos(turn), np.sin(turn)
        u, v = ((x - cx) * c + (y - cy) * s) / size, (-(x - cx) * s + (y - cy) * c) / size / squeeze
        there = (np.abs(u) < 0.5) & (np.abs(v) < 0.5)
        i = np.clip(((which // 3 + 0.5 + v * 0.98) * SIDE / 3).astype(int), 0, SIDE - 1)
        j = np.clip(((which % 3 + 0.5 + u * 0.98) * SIDE / 3).astype(int), 0, SIDE - 1)
        cover = (mask[i, j, 0] * there)[..., None]
        slant = 1 + 0.35 * (u * rng.uniform(-1, 1) + v * rng.uniform(-1, 1))[..., None]
        a = (slice(y0, y1), slice(x0, x1))
        colour[a] = colour[a] * (1 - cover) + seen[i, j] * tint * light * slant * cover
        alpha[a] = np.maximum(alpha[a], cover)

    for box in LEAVES:
        mx, my = (box[0] + box[2]) / 2, (box[1] + box[3]) / 2
        for i in range(230):
            q, r = rng.uniform(0, 2 * np.pi), 232 * np.sqrt(rng.uniform(0, 1))
            r *= 0.82 + 0.18 * np.sin(3 * q + box[0])
            t = i / 230
            leaf(mx + r * np.cos(q), my + r * np.sin(q), rng.uniform(58, 92), 0.45 + 0.75 * t, box, young if rng.random() < 0.18 * t else green)
    for shoot in range(6):
        at, sway = SHOOTS[0] + 50 + shoot * 82, rng.uniform(-14, 14)
        long = rng.uniform(300, 490)
        for i in range(24):
            t = i / 24
            leaf(at + sway * np.sin(4 * t) + rng.uniform(-24, 24), SHOOTS[1] + 20 + t * long, rng.uniform(62, 84) * (1 - 0.45 * t), rng.uniform(0.6, 1.15), SHOOTS, young if t > 0.7 else green)
    x, y = rows_and_columns()
    for i in range(210):
        leaf(rng.uniform(FLOWERS[0] + 24, FLOWERS[2] - 24), rng.uniform(FLOWERS[1] + 130, FLOWERS[3] - 16), rng.uniform(46, 70), 0.4 + 0.6 * i / 210, FLOWERS, green)
    for i in range(46):
        cx, cy = rng.uniform(FLOWERS[0] + 36, FLOWERS[2] - 36), rng.uniform(FLOWERS[1] + 36, FLOWERS[3] - 130)
        petal = np.array(k.colour("flower_red" if rng.random() < 0.7 else "flower_pink", rng.uniform(0.65, 0.95))) * 0.2
        for _ in range(16):
            px, py = cx + rng.normal(0, 11), cy + rng.normal(0, 9)
            a = (slice(int(py - 9), int(py + 9)), slice(int(px - 9), int(px + 9)))
            cover = np.clip(7.5 - np.hypot(x[a] - px, y[a] - py), 0, 1)[..., None]
            colour[a] = colour[a] * (1 - cover) + petal * rng.uniform(0.6, 1.2) * cover
            alpha[a] = np.maximum(alpha[a], cover)
    # What is beside a leaf gets its colour, so that no dark seam shows from afar.
    full, weight = colour * alpha, alpha.copy()
    for _ in range(5):
        full = sum(np.roll(full, by, (0, 1)) for by in ((0, 0), (2, 0), (-2, 0), (0, 2), (0, -2)))
        weight = sum(np.roll(weight, by, (0, 1)) for by in ((0, 0), (2, 0), (-2, 0), (0, 2), (0, -2)))
    colour = np.where(alpha > 0.5, colour, np.where(weight > 1e-3, full / np.maximum(weight, 1e-3), green))
    return coded(np.clip(colour, 0, 1)), alpha


class Winery(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(808)
        for name in ("plaster_rough", "stone_rubble", "stone_dressed", "stone_steps", "tiles_clay", "tiles_flat", "planks_raw", "planks_grey", "planks_painted", "timber_beam",
                     "steel_painted", "rust", "galvanised", "plastic_worn", "rubber_old", "glass", "bark", "brick_old", "rope_net", "steel_corrugated"):
            setattr(self, name, k.surface("roof_metal" if name == "galvanised" else name))
        self.dark_planks = self.planks_grey
        self.pictures, self.leaves = k.add_sheet(solid_sheet(k)), k.add_sheet(*leafy_sheet(k))
        self.c = k.colour

    # ---- Parts

    def turned(self, parts, turn, by=(0, 0, 0)):
        return [moved(one, by, np.radians(turn)) for one in parts]

    def picture(self, corners, box, sees=0.8, colour=(1, 1, 1), sheet=None, solid=1):
        """One of the kit's own, on four corners from below on the left on, counterclockwise."""
        u0, v0, u1, v1 = (np.array(box) + (1, 1, -1, -1)) / SIDE
        c = np.array(corners, float)
        return shape(c, [[u0, v1], [u1, v1], [u1, v0], [u0, v0]], unit(np.cross(c[1] - c[0], c[3] - c[0])), sees, colour, self.pictures if sheet is None else sheet, solid, [[0, 1, 2], [0, 2, 3]])

    def lathe(self, profile, sides, sheet, colour, sees=0.75, wide=None):
        """Turns (radius, z), from below on, about the vertical."""
        p, wide = np.asarray(profile, float), wide or self.k.wide(sheet)
        q = np.linspace(0, 2 * np.pi, sides + 1)
        ring = np.column_stack([np.cos(q), np.sin(q)])
        way = np.gradient(p, axis=0)
        n = unit(np.column_stack([way[:, 1], -way[:, 0]]))
        along = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(p, axis=0).T))])
        times = max(1, round(2 * np.pi * p[:, 0].max() / wide))
        place = np.concatenate([np.column_stack([ring * r, np.full(sides + 1, z)]) for r, z in p])
        normal = np.concatenate([np.column_stack([ring * a, np.full(sides + 1, b)]) for a, b in n])
        uv = np.concatenate([np.column_stack([q / 2 / np.pi * times, np.full(sides + 1, (along[-1] - a) / wide)]) for a in along])
        m = sides + 1
        t = [w for i in range(len(p) - 1) for j in range(sides) for w in ([i * m + j, i * m + j + 1, (i + 1) * m + j + 1], [i * m + j, (i + 1) * m + j + 1, (i + 1) * m + j])]
        return shape(place, uv, normal, sees, colour, sheet, 1, t)

    def disc(self, radius, z, sides, sheet, colour, box=None, sees=0.85, high=0.0):
        """Looks up, with a picture in its middle, or a surface. `high` is how much its middle stands out."""
        q = np.arange(sides) / sides * 2 * np.pi
        ring = np.column_stack([np.cos(q), np.sin(q)])
        if box:
            mid, half = (np.array(box[:2]) + box[2:]) / 2 / SIDE, (np.array(box[2:]) - box[:2]) / 2 / SIDE * 0.985
            uv = np.concatenate([[mid], mid + ring * half * (1, -1)])
        else:
            uv = np.concatenate([[[0, 0]], ring * radius]) / self.k.wide(sheet) + 1
        place = np.concatenate([[[0, 0, z + high]], np.column_stack([ring * radius, np.full(sides, z)])])
        return shape(place, uv, (0, 0, 1), sees, colour, sheet, 1, [[0, 1 + i, 1 + (i + 1) % sides] for i in range(sides)])

    @staticmethod
    def lying(one, by=(0, 0, 0)):
        """What stood now lies, with its top to -y."""
        c = one[0].copy()
        for at in (0, 5):
            c[:, at + 1], c[:, at + 2] = -one[0][:, at + 2], one[0][:, at + 1]
        c[:, :3] += by
        return c, one[1]

    def wall(self, x, z, sheet, colour, holes=(), deep=0.2, below=0.62, foot=True, y=0.0):
        """It looks to -y. `holes` are left, right, bottom and top. Dark and damp at its foot, and dusty below each hole."""
        xs = np.unique(np.round([*x, *(v for h in holes for v in h[:2])], 4))
        bands = [z[0] + v for v in ((0.95, 1.5) if foot else ())] + [z[1] - 0.65]
        zs = np.unique(np.round([*z, *(v for h in holes for v in h[2:4]), *(b for b in bands if z[0] < b < z[1])], 4))
        gx, gz = np.meshgrid(xs, zs)
        px, pz = gx.ravel(), gz.ravel()
        wide = self.k.wide(sheet)
        uv = np.column_stack([px, -pz]) / wide
        uv -= np.floor(uv.min(0))
        sees = np.clip(0.62 + 0.12 * pz, 0.5, 0.92) * np.where(pz > z[1] - 0.05, below, 1.0)
        tone = np.where(pz < 0.3, 0.72, 1.0) if foot else np.ones(len(pz))
        for a, b, c, d in (h[:4] for h in holes):
            tone = np.where((np.abs(pz - c) < 0.01) & (px >= a - 0.01) & (px <= b + 0.01), 0.80, tone)
        n = len(xs)
        t = []
        for i in range(len(zs) - 1):
            for j in range(n - 1):
                mx, mz = (xs[j] + xs[j + 1]) / 2, (zs[i] + zs[i + 1]) / 2
                if any(h[0] < mx < h[1] and h[2] < mz < h[3] for h in holes):
                    continue
                at = i * n + j
                t += [[at, at + 1, at + n + 1], [at, at + n + 1, at + n]]
        out = [shape(np.column_stack([px, np.full(len(px), y), pz]), uv, (0, -1, 0), sees, np.array(colour) * tone[:, None], sheet, 1, t)]
        for a, b, c, d in (h[:4] for h in holes):
            back = y + deep
            for corners in ([(a, y, c), (a, back, c), (a, back, d), (a, y, d)][::-1], [(b, y, c), (b, back, c), (b, back, d), (b, y, d)],
                            [(a, y, c), (b, y, c), (b, back, c), (a, back, c)], [(a, y, d), (b, y, d), (b, back, d), (a, back, d)][::-1]):
                out.append(self.face(corners, sheet, colour, sees=0.45))
        return out

    def arch(self, middle, radius, spring, y, deep, sheet, colour, blocks, steps=10, thick=0.32):
        """What closes a hole of `wall` whose top is round, below it the way through, and round it blocks of stone."""
        q = np.linspace(np.pi, 0, steps + 1)
        p = np.column_stack([middle + radius * np.cos(q), spring + radius * np.sin(q)])
        top, out = spring + radius, []
        for a, b in zip(p[:-1], p[1:]):
            out.append(self.face([(a[0], y, a[1]), (b[0], y, b[1]), (b[0], y, top + 0.002), (a[0], y, top + 0.002)], sheet, colour))
            out.append(self.face([(a[0], y + deep, a[1]), (b[0], y + deep, b[1]), (b[0], y, b[1]), (a[0], y, a[1])], sheet, colour, sees=0.42))
        count = max(5, steps // 2 * 2 - 1)
        for i in range(count):
            a, b = np.pi * (1 - (i + 0.03) / count), np.pi * (1 - (i + 0.97) / count)
            more = 1.3 if i == count // 2 else 1.0
            at = lambda angle, r, out_: (middle + r * np.cos(angle), y - out_, spring + r * np.sin(angle))
            tone = np.array(blocks) * self.k.rng.uniform(0.82, 1.1)
            r0, r1, o = radius - 0.015, radius + thick * more, 0.05 * more
            out.append(self.face([at(a, r0, o), at(b, r0, o), at(b, r1, o), at(a, r1, o)], self.stone_steps, tone, sees=0.85))
            out.append(self.face([at(b, r1, 0), at(a, r1, 0), at(a, r1, o), at(b, r1, o)], self.stone_steps, tone, sees=0.9))
            out.append(self.face([at(a, r0, 0), at(b, r0, 0), at(b, r0, o), at(a, r0, o)], self.stone_steps, tone, sees=0.4))
        return out

    def pane(self, x, z, w, h, fine, shutters=None, flowers=False, curtain=True, stone="sandstone"):
        """A window in a hole of a wall at y = 0: `x` is its middle and `z` its sill."""
        a, b, top = x - w / 2, x + w / 2, z + h
        frame, white = self.c(stone, 1.05), self.c("wood_white", 0.82)
        out = [self.face([(a, 0.13, z), (b, 0.13, z), (b, 0.13, top), (a, 0.13, top)], self.glass, self.c("glass"), sees=0.9)]
        for lo, hi, zz in ((a - 0.14, a, (z, top)), (b, b + 0.14, (z, top)), (a - 0.14, b + 0.14, (top, top + 0.17))):
            out += self.box((lo, hi), (-0.03, 0.02), zz, self.stone_steps, frame, sees=0.85)
        out += self.box((a - 0.2, b + 0.2), (-0.10, 0.05), (z - 0.12, z), self.stone_steps, frame, sees=0.9)
        bars = [((a, a + 0.06), (z, top)), ((b - 0.06, b), (z, top)), ((x - 0.045, x + 0.045), (z, top)), ((a, b), (z, z + 0.06)), ((a, b), (top - 0.06, top)), ((a, b), (z + 0.64 * h, z + 0.64 * h + 0.045))]
        for bx, bz in bars if fine else bars[2:3] + bars[5:]:
            out.append(self.face([(bx[0], 0.09, bz[0]), (bx[1], 0.09, bz[0]), (bx[1], 0.09, bz[1]), (bx[0], 0.09, bz[1])], self.plaster_rough, white, sees=0.75))
        if curtain:
            for lo, hi in ((a + 0.05, a + 0.27 * w), (b - 0.27 * w, b - 0.05)):
                out.append(self.picture([(lo, 0.125, z + 0.04), (hi, 0.125, z + 0.04), (hi, 0.125, top - 0.05), (lo, 0.125, top - 0.05)], CURTAIN, 0.55))
        if shutters:
            for side in (-1, 1):
                near, far = x + side * (w / 2 + 0.17), x + side * (w / 2 + 0.17 + w * 0.5)
                lo, hi = min(near, far), max(near, far)
                tone = np.array(shutters) * self.k.rng.uniform(0.88, 1.1)
                out += self.box((lo, hi), (-0.065, -0.02), (z - 0.03, top + 0.03), self.planks_painted, tone, sees=0.85)
                if fine:
                    for at in (z + 0.18, top - 0.26):
                        out += self.box((lo + 0.02, hi - 0.02), (-0.09, -0.065), (at, at + 0.09), self.planks_painted, tone * 0.9, sees=0.8)
        if flowers:
            out += self.box((a - 0.05, b + 0.05), (-0.30, -0.10), (z - 0.05, z + 0.13), self.planks_grey, self.c("door_brown", 1.2), sees=0.8)
            out.append(self.picture([(a - 0.12, -0.33, z + 0.0), (b + 0.12, -0.33, z + 0.0), (b + 0.12, -0.24, z + 0.55), (a - 0.12, -0.24, z + 0.55)], FLOWERS, 0.9, sheet=self.leaves, solid=0))
        return out

    def roof(self, x, half, eaves, ridge, over, sheet, colour, fine, ends=0.35):
        """Its ridge goes along x, above y = 0, and its tiles are old: neither level nor all of one colour."""
        fall = (ridge - eaves) / half
        low, wide = half + over, self.k.wide(sheet)
        nx, ny = (12, 6) if fine else (6, 3)
        xs, s = np.linspace(x[0] - ends, x[1] + ends, nx + 1), np.linspace(0, 1, ny + 1)
        long = np.hypot(low, fall * low)
        out = []
        for sign in (-1, 1):
            gx, gs = np.meshgrid(xs, s)
            gx, gs = gx.ravel(), gs.ravel()
            sag = 0.035 * self.k.rng.standard_normal(len(gx)) * (gs > 0) - 0.05 * np.sin(np.pi * (gx - xs[0]) / (xs[-1] - xs[0]))
            place = np.column_stack([gx, sign * low * (1 - gs), ridge - fall * low * (1 - gs) + sag])
            tone = 0.93 + 0.13 * self.k.rng.standard_normal(len(gx)).clip(-1.6, 1.3) - 0.20 * (gs < 0.05) - 0.12 * (gs > 0.95)
            uv = np.column_stack([sign * -gx, (1 - gs) * long]) / wide
            uv -= np.floor(uv.min(0))
            m = nx + 1
            t = [w for i in range(ny) for j in range(nx) for w in ([i * m + j, i * m + j + 1, i * m + m + j + 1], [i * m + j, i * m + m + j + 1, i * m + m + j])]
            if sign > 0:
                t = [w[::-1] for w in t]
            out.append(shape(place, uv, unit(np.array([0, sign * fall, 1.0])), 0.95, np.array(colour) * tone[:, None], sheet, 1, t))
            # Below the tiles boards, and their edge at the eaves.
            y0, z0 = sign * low, ridge - fall * low
            edge = [(xs[0], y0, z0 - 0.14), (xs[-1], y0, z0 - 0.14), (xs[-1], y0, z0 + 0.02), (xs[0], y0, z0 + 0.02)]
            under = [(xs[0], 0, ridge - 0.14), (xs[-1], 0, ridge - 0.14), (xs[-1], y0, z0 - 0.14), (xs[0], y0, z0 - 0.14)]
            out += [self.face(edge if sign < 0 else [edge[i] for i in (1, 0, 3, 2)], self.planks_grey, self.c("planks_grey", 0.7), sees=0.6),
                    self.face(under if sign < 0 else [under[i] for i in (1, 0, 3, 2)], self.planks_grey, self.c("planks_grey", 0.6), sees=0.3)]
            for at, turn in ((xs[0], -1), (xs[-1], 1)):
                board = [(at, y0, z0 - 0.2), (at, 0, ridge - 0.2), (at, 0, ridge + 0.03), (at, y0, z0 + 0.03)]
                out.append(self.face(board if turn * sign < 0 else board[::-1], self.planks_grey, self.c("planks_grey", 0.75), sees=0.75))
            # The gutter.
            out += self.log((xs[0] + 0.1, y0 * 1.012 + sign * 0.05, z0 - 0.07), (xs[-1] - 0.1, y0 * 1.012 + sign * 0.05, z0 - 0.09), 0.075, 7 if fine else 5, self.galvanised, None, self.c("zinc", 0.8), sees=0.75)
        # Round tiles along the ridge.
        parts = 14 if fine else 1
        for i in range(parts):
            a, b = xs[0] + (xs[-1] - xs[0]) * i / parts, xs[0] + (xs[-1] - xs[0]) * (i + 1) / parts
            sink = lambda at: ridge - 0.03 - 0.05 * np.sin(np.pi * (at - xs[0]) / (xs[-1] - xs[0]))
            out += self.log((a, 0, sink(a)), (b + 0.02, 0, sink(b) + 0.015), 0.13, 7, self.plaster_rough, None, np.array(colour) * 0.95, sees=0.9)
        return out

    def quoins(self, x, z, colour, step=0.34):
        """Cut stones up a corner at x, y = 0, which looks to -y and +x if x is positive."""
        out, side = [], np.sign(x)
        for i in range(int((z[1] - z[0]) / step)):
            a, b = (0.52, 0.27) if i % 2 else (0.27, 0.52)
            lo = z[0] + i * step
            xs = sorted((x + side * 0.025, x - side * a))
            out += self.box(xs, (-0.025, b), (lo + 0.01, lo + step - 0.01), self.stone_steps, np.array(colour) * self.k.rng.uniform(0.82, 1.08), sees=0.85)
        return out

    # ---- What stands there. `fine` is false for how it looks from afar.

    def house(self, fine):
        """Its gable looks to the track, and its long side to those who come along it, which is +x."""
        w, long, floor, eaves, ridge = 4.5, 13.0, 2.9, 5.6, 10.3
        stone, plaster, green = self.c("vineyard_stone", 1.15), self.c("paint_cream", 0.84), GREEN
        out = []
        cut = lambda x, z, a, b: (x - a / 2, x + a / 2, z, z + b)
        front_up, side_up, small = [(-2.7, 3.55), (0, 3.55), (2.7, 3.55)], [(1.9, 3.55), (4.9, 3.55), (8.0, 3.55), (11.1, 3.55)], [(2.0, 1.25), (4.5, 1.25), (10.9, 1.25)]
        cellar = (-1.0, 1.2, 1.35)
        # The front: the cellar's round door below, three windows above it, and two in the gable.
        out += self.wall((-w, w), (FOOT, floor), self.stone_rubble, stone, [(cellar[0] - cellar[1], cellar[0] + cellar[1], FOOT, cellar[2] + cellar[1]), cut(2.75, 1.2, 0.75, 0.7)], 0.3)
        out += self.arch(cellar[0], cellar[1], cellar[2], 0, 0.3, self.stone_rubble, stone, self.c("sandstone"), 10 if fine else 6)
        out += self.pane(2.75, 1.2, 0.75, 0.7, fine, curtain=False)
        for lo in (0.0, 0.62, 1.24):
            for side in (-1, 1):
                out += self.box(sorted((cellar[0] + side * cellar[1], cellar[0] + side * (cellar[1] + (0.42 if lo == 0.62 else 0.28)))), (-0.05, 0), (lo - (0.9 if lo == 0 else 0), lo + 0.6), self.stone_steps, self.c("sandstone", self.k.rng.uniform(0.8, 1.05)))
        door = self.c("door_brown", 1.5)
        out.append(self.face([(cellar[0] - 1.2, 0.26, FOOT), (cellar[0] + 1.2, 0.26, FOOT), (cellar[0] + 1.2, 0.26, 2.55), (cellar[0] - 1.2, 0.26, 2.55)], self.planks_raw, door, sees=0.6))
        out += self.box((cellar[0] - 0.03, cellar[0] + 0.03), (0.2, 0.26), (0, 2.5), self.planks_raw, np.array(door) * 0.6)
        if fine:
            for z in (0.4, 1.5):
                for side in (-1, 1):
                    out += self.box(sorted((cellar[0] + side * 0.12, cellar[0] + side * 1.15)), (0.235, 0.26), (z, z + 0.07), self.steel_painted, self.c("iron"))
        out += self.wall((-w, w), (floor, eaves), self.plaster_rough, plaster, [cut(x, z, 1.0, 1.35) for x, z in front_up], 0.2, 0.9, False)
        for x, z in front_up:
            out += self.pane(x, z, 1.0, 1.35, fine, green, flowers=True)
        out.append(self.face([(-w, 0, eaves), (w, 0, eaves), (0, 0, ridge - 0.05)], self.plaster_rough, plaster, sees=0.82))
        for x in (-1.05, 1.05):
            out += self.turned(self.box((x - 0.4, x + 0.4), (-0.03, 0.0), (6.5, 7.6), self.stone_steps, self.c("sandstone")), 0)
            out.append(self.face([(x - 0.28, -0.035, 6.62), (x + 0.28, -0.035, 6.62), (x + 0.28, -0.035, 7.48), (x - 0.28, -0.035, 7.48)], self.glass, self.c("glass"), sees=0.9))
            out += self.box((x - 0.02, x + 0.02), (-0.055, -0.035), (6.62, 7.48), self.plaster_rough, self.c("wood_white", 0.8)) + self.box((x - 0.28, x + 0.28), (-0.055, -0.035), (7.05, 7.09), self.plaster_rough, self.c("wood_white", 0.8))
        out += self.box((-0.2, 0.2), (-0.03, 0), (8.55, 9.05), self.planks_grey, self.c("door_brown"))
        # The long side to those who come: the way in, up three steps, and small windows below.
        side = self.wall((0, long), (FOOT, floor), self.stone_rubble, stone, [cut(x, z, 0.8, 0.85) for x, z in small] + [(7.2, 8.4, FOOT, 2.55)], 0.3)
        for x, z in small:
            side += self.pane(x, z, 0.8, 0.85, fine, curtain=False)
        side.append(self.face([(7.2, 0.2, 0), (8.4, 0.2, 0), (8.4, 0.2, 2.55), (7.2, 0.2, 2.55)], self.planks_painted, np.array(GREEN) * 0.72, sees=0.65))
        side.append(self.face([(7.45, 0.19, 1.6), (8.15, 0.19, 1.6), (8.15, 0.19, 2.3), (7.45, 0.19, 2.3)], self.glass, self.c("glass"), sees=0.8))
        for lo, hi, zz in ((7.0, 7.2, (0, 2.55)), (8.4, 8.6, (0, 2.55)), (6.95, 8.65, (2.55, 2.8))):
            side += self.box((lo, hi), (-0.04, 0.02), zz, self.stone_steps, self.c("sandstone"))
        for i in range(3):
            side += self.box((6.7 - 0.25 * (2 - i), 8.9 + 0.25 * (2 - i)), (-0.55 - 0.3 * (2 - i), 0.0), (FOOT, 0.17 * (i + 1)), self.stone_steps, self.c("stone_steps", 1.15))
        # A small roof of tiles above that door.
        side += [self.face([(6.6, -1.15, 2.95), (9.0, -1.15, 2.95), (9.0, 0, 3.4), (6.6, 0, 3.4)], self.tiles_clay, self.c("tile_red_pale", 0.9), sees=0.95), self.face([(9.0, -1.15, 2.88), (6.6, -1.15, 2.88), (6.6, 0, 3.33), (9.0, 0, 3.33)], self.planks_grey, self.c("planks_grey", 0.7), sees=0.35)]
        side += self.box((6.6, 9.0), (-1.17, -1.09), (2.80, 2.95), self.timber_beam, self.c("timber_beam"))
        for x in (6.75, 8.85):
            side += self.beam((x, -1.08, 2.85), (x, -0.02, 2.0), 0.11, self.timber_beam, self.c("timber_beam"))
        side += self.wall((0, long), (floor, eaves), self.plaster_rough, plaster, [cut(x, z, 1.0, 1.35) for x, z in side_up], 0.2, 0.55, False)
        for i, (x, z) in enumerate(side_up):
            side += self.pane(x, z, 1.0, 1.35, fine, green, flowers=i != 1)
        out += self.turned(side, 90, (w, 0, 0))
        # The other two are seen less.
        away = self.wall((0, long), (FOOT, floor), self.stone_rubble, stone, [cut(6.5, 1.2, 0.8, 0.85)], 0.3) + self.pane(6.5, 1.2, 0.8, 0.85, False, curtain=False)
        away += self.wall((0, long), (floor, eaves), self.plaster_rough, plaster, [cut(x, 3.55, 1.0, 1.35) for x in (2.6, 6.5, 10.4)], 0.2, 0.55, False)
        for x in (2.6, 6.5, 10.4):
            away += self.pane(x, 3.55, 1.0, 1.35, False, green)
        out += self.turned(away, -90, (-w, long, 0))
        back = self.wall((-w, w), (FOOT, floor), self.stone_rubble, stone) + self.wall((-w, w), (floor, eaves), self.plaster_rough, plaster, foot=False, below=0.9)
        back.append(self.face([(-w, 0, eaves), (w, 0, eaves), (0, 0, ridge - 0.05)], self.plaster_rough, plaster, sees=0.82))
        out += self.turned(back, 180, (0, long, 0))
        # A band of stone between the two, and cut stones up the corners.
        for x, y in (((-w - 0.05, w + 0.05), (-0.05, 0.0)), ((w, w + 0.05), (0, long)), ((-w - 0.05, -w), (0, long))):
            out += self.box(x, y, (floor - 0.09, floor + 0.09), self.stone_steps, self.c("sandstone"))
        if fine:
            out += self.quoins(w, (floor + 0.1, eaves - 0.1), self.c("sandstone")) + self.quoins(-w, (floor + 0.1, eaves - 0.1), self.c("sandstone"))
        out += self.turned(self.roof((0, long), w, eaves + 0.17, ridge + 0.17, 0.5, self.tiles_clay, self.c("tile_red", 0.90), fine), 90)
        # A chimney of brick with a slab on it, and the pipes from the gutters.
        out += self.box((0.5, 1.2), (8.2, 8.95), (8.6, 11.35), self.brick_old, self.c("brick_brown", 1.1), sees=0.85) + self.box((0.42, 1.28), (8.12, 9.03), (11.35, 11.45), self.stone_steps, self.c("concrete_old"))
        for y in (0.22, long - 0.22):
            out += self.log((w + 0.09, y, FOOT), (w + 0.09, y, eaves - 0.62), 0.05, 6 if fine else 4, self.galvanised, None, self.c("zinc", 0.8))
        # The year on the stone above the cellar.
        x = cellar[0]
        out += [self.picture([(x - 0.42, -0.075, 2.62), (x + 0.42, -0.075, 2.62), (x + 0.42, -0.075, 3.06), (x - 0.42, -0.075, 3.06)], STONE, 0.85)]
        out += self.box((x - 0.44, x + 0.44), (-0.07, 0), (2.6, 3.08), self.stone_steps, self.c("sandstone"))
        return together(out)

    def climber(self, count, size):
        """An old vine up the house's corner, for the house's own place."""
        out, rng = [], self.k.rng
        for i in range(count):
            t = (i + 0.5) / count
            # Up the corner first, and then along the band below the upper windows, most of it on the long side.
            on_side = rng.random() < 0.72
            if t < 0.36:
                across, z = rng.uniform(0.0, 0.9), 0.5 + t / 0.36 * 2.6
            else:
                across, z = (rng.uniform(0, 7.0) if on_side else rng.uniform(0, 1.7)), rng.normal(3.05, 0.13 + 0.12 * (rng.random() < 0.3))
            s = size * rng.uniform(0.75, 1.25)
            lean, roll = rng.uniform(0.04, 0.22), rng.uniform(-0.5, 0.5)
            hangs = t > 0.36 and rng.random() < 0.30
            c, d = np.cos(roll * (0.2 if hangs else 1)) * s / 2, np.sin(roll * (0.2 if hangs else 1)) * s / 2
            y = -0.12 - rng.uniform(0, 0.16)
            if hangs:
                z -= 0.35 * s
            corners = [(across - c + d, y - lean * s * 0.4, z - d - c), (across + c + d, y - lean * s * 0.4, z + d - c), (across + c - d, y, z + d + c), (across - c - d, y, z - d + c)]
            card = self.picture(corners, SHOOTS if hangs else LEAVES[i % 2], 0.62 + 0.3 * rng.random(), np.ones(3) * rng.uniform(0.5, 0.98), self.leaves, 0)
            card[0][:, 5:8] = unit(np.array([rng.normal(0, 0.35), -1.0, 0.35 + rng.normal(0, 0.25)]))
            out.append(moved(card, (4.5, 0, 0), np.pi / 2) if on_side else moved((card[0] * np.r_[-1, np.ones(14 - 1)], card[1][:, ::-1]), (4.5, 0, 0)))
        return out

    def vine_on_house(self, count, size, trunk=True):
        out = self.climber(count, size)
        if trunk:
            for a, b, r in (((4.75, 0.35, -0.5), (4.68, 0.5, 1.3), 0.075), ((4.68, 0.5, 1.25), (4.62, 0.8, 2.9), 0.055), ((4.62, 0.8, 2.85), (4.62, 4.8, 3.05), 0.035)):
                out += self.log(a, b, r, 6, self.bark, None, self.c("bark", 0.9))
        return together(out)

    def barn(self, fine):
        """15 by 10 m, its large gate to the track, one half of it open."""
        w, half, eaves, ridge = 7.5, 5.0, 4.5, 9.2
        stone, wood, beam = self.c("vineyard_stone", 1.1), self.c("planks_grey", 0.95), self.c("timber_tarred", 1.25)
        gate = (-2.1, 2.1, FOOT, 3.7)
        out = self.wall((-w, w), (FOOT, 1.0), self.stone_rubble, stone, [gate[:3] + (1.0,)], 0.35)
        out += self.wall((-w, w), (1.0, eaves), self.planks_grey, wood, [gate[:2] + (1.0, 3.7), (4.0, 5.2, 1.9, 2.9)], 0.15, 0.55, False)
        out += self.pane(4.6, 1.9, 1.2, 1.0, fine, curtain=False, stone="timber_beam")
        # In its dark inside two large casks lie on beams, and half of the gate is shut.
        dark = self.c("planks_grey", 0.3)
        room = ((-2.2, 2.2), (0.15, 3.6), (-0.02, 3.7))
        for corners in ([(room[0][0], room[1][1], 0), (room[0][1], room[1][1], 0), (room[0][1], room[1][1], 3.7), (room[0][0], room[1][1], 3.7)],
                        [(room[0][0], 0.1, 0), (room[0][0], room[1][1], 0), (room[0][0], room[1][1], 3.7), (room[0][0], 0.1, 3.7)],
                        [(room[0][1], room[1][1], 0), (room[0][1], 0.1, 0), (room[0][1], 0.1, 3.7), (room[0][1], room[1][1], 3.7)],
                        [(room[0][0], 0.0, 0.06), (room[0][1], 0.0, 0.06), (room[0][1], room[1][1], 0.06), (room[0][0], room[1][1], 0.06)]):
            out.append(self.face(corners, self.planks_grey, dark, sees=0.18))
        out.append(self.face([(room[0][0], 3.6, 3.68), (room[0][1], 3.6, 3.68), (room[0][1], 0.1, 3.68), (room[0][0], 0.1, 3.68)], self.planks_grey, dark, sees=0.12))
        for one in self.cask(1.05, 1.5, 18 if fine else 10):
            c, t = moved(one, (1.0, 3.3, 1.45))
            c[:, 8] *= 0.55
            out.append((c, t))
        door = self.c("wood_red", 0.52)
        leaf = lambda: self.box((0, 2.1), (-0.07, 0), (0.08, 3.62), self.planks_painted, door, sees=0.8) + [p for z in (0.45, 2.95) for p in self.box((0.04, 2.06), (-0.11, -0.07), (z, z + 0.16), self.planks_painted, np.array(door) * 0.85)] + \
            self.beam((0.15, -0.09, 0.62), (1.95, -0.09, 2.95), 0.12, self.planks_painted, np.array(door) * 0.85)
        out += self.turned(leaf(), 0, (-2.1, 0.03, 0))
        # The other half stands open, nearly flat against the front.
        opened = leaf()
        out += self.turned(opened, -14, (2.15, -0.15, 0))
        # Posts, the beam above the gate, and the plate below the roof.
        for x in (-w + 0.12, -4.8, -2.25, 2.25, 6.0, w - 0.12):
            out += self.box((x - 0.11, x + 0.11), (-0.07, 0.03), (1.0, eaves), self.timber_beam, beam, sees=0.75)
        out += self.box((-w, w), (-0.08, 0.02), (0.95, 1.13), self.timber_beam, beam) + self.box((-w, w), (-0.09, 0.02), (eaves - 0.25, eaves), self.timber_beam, beam, sees=0.45)
        out += self.box((-2.4, 2.4), (-0.12, 0.02), (3.7, 3.95), self.timber_beam, beam)
        for a, b in (((-4.8, 1.1), (-7.2, 4.2)), ((-4.7, 4.2), (-2.4, 2.6)), ((6.1, 4.2), (7.2, 1.2))):
            out += self.beam((a[0], -0.02, a[1]), (b[0], -0.02, b[1]), 0.15, self.timber_beam, beam)
        # Both ends: stone, planks, and above them plaster between beams.
        end = self.wall((-half, half), (FOOT, 1.0), self.stone_rubble, stone) + self.wall((-half, half), (1.0, eaves), self.planks_grey, wood, foot=False, below=0.95)
        end.append(self.face([(-half, 0, eaves), (half, 0, eaves), (0, 0, ridge - 0.05)], self.plaster_rough, self.c("paint_chalk", 0.80), sees=0.8))
        rise = (ridge - eaves) / half
        for z in (eaves, 6.1, 7.6):
            reach = half - (z - eaves) / rise - 0.08
            end += self.box((-reach, reach), (-0.05, 0.0), (z - 0.1, z + 0.1), self.timber_beam, beam)
        for x in (-3.2, -1.05, 1.05, 3.2):
            end += self.box((x - 0.09, x + 0.09), (-0.05, 0), (eaves, min(ridge - abs(x) * rise - 0.15, 7.6)), self.timber_beam, beam)
        for a, b in (((-3.1, 4.6), (-1.1, 6.0)), ((3.1, 4.6), (1.1, 6.0)), ((-2.0, 6.2), (-1.1, 7.5)), ((2.0, 6.2), (1.1, 7.5))):
            end += self.beam((a[0], 0.02, a[1]), (b[0], 0.02, b[1]), 0.14, self.timber_beam, beam)
        end += self.box((-0.08, 0.08), (-0.05, 0), (7.6, ridge - 0.2), self.timber_beam, beam)
        # A hatch for hay, below a beam with a wheel.
        end += self.box((-0.9, 0.9), (-0.06, 0), (4.75, 5.95), self.planks_grey, self.c("planks_grey", 0.7)) + self.box((-0.08, 0.08), (-1.0, 0.1), (7.72, 7.9), self.timber_beam, beam)
        out += self.turned(end, 90, (w, half, 0)) + self.turned(end, -90, (-w, half, 0))
        out += self.turned(self.wall((-w, w), (FOOT, 1.0), self.stone_rubble, stone) + self.wall((-w, w), (1.0, eaves), self.planks_grey, wood, foot=False, below=0.55), 180, (0, 2 * half, 0))
        out += self.turned(self.roof((-w, w), half, eaves + 0.19, ridge + 0.19, 0.65, self.tiles_flat, self.c("tile_red_dark", 1.0), fine, 0.45), 0, (0, half, 0))
        return together(out)

    def gate(self, fine):
        """A round arch in a piece of wall, 5.6 m wide, with the farm's name above it."""
        stone, out = self.c("vineyard_stone", 1.2), []
        w, top, deep, r, spring = 2.8, 4.55, 0.6, 1.75, 2.0
        hole = (-r, r, FOOT, spring + r)
        for turn, y in ((0, -deep / 2), (180, deep / 2)):
            face = self.wall((-w, w), (FOOT, top), self.stone_rubble, stone, [hole], deep / 2 + 0.001)
            face += self.arch(0, r, spring, 0, deep / 2 + 0.001, self.stone_rubble, stone, self.c("sandstone"), 14 if fine else 8, 0.36)
            out += self.turned(face, turn, (0, y, 0))
        for turn in (90, -90):
            out += self.turned([self.face([(-deep / 2, 0, FOOT), (deep / 2, 0, FOOT), (deep / 2, 0, top), (-deep / 2, 0, top)], self.stone_rubble, stone)], turn, (np.sign(turn) * w, 0, 0))
        # Tiles on top, and a stone at each foot that keeps wheels away.
        out += self.turned(self.roof((-w, w), 0.42, top - 0.02, top + 0.34, 0.14, self.tiles_clay, self.c("tile_red_pale", 0.95), False, 0.1), 0)
        for x in (-r - 0.12, r + 0.12):
            out.append(moved(self.lathe([(0.24, FOOT), (0.23, 0.3), (0.13, 0.62), (0.02, 0.68)], 8, self.stone_steps, self.c("limestone", 0.75)), (x, -deep / 2 - 0.1, 0)))
        y = -deep / 2 - 0.13
        out += self.box((-1.85, 1.85), (y, y + 0.06), (3.87, 4.45), self.planks_grey, self.c("door_green"))
        out.append(self.picture([(-1.85, y - 0.004, 3.87), (1.85, y - 0.004, 3.87), (1.85, y - 0.004, 4.45), (-1.85, y - 0.004, 4.45)], SIGN, 0.85))
        # Two irons hold it from below, and a lamp hangs beside the arch.
        for x in (-1.5, 1.5):
            out += self.box((x - 0.03, x + 0.03), (y - 0.03, -deep / 2), (3.80, 3.88), self.steel_painted, self.c("iron"))
        out += self.beam((2.3, -0.3, 3.0), (2.3, -0.75, 3.1), 0.035, self.steel_painted, self.c("iron")) + self.box((2.2, 2.4), (-0.85, -0.65), (2.62, 2.95), self.rust, self.c("iron")) + self.box((2.16, 2.44), (-0.89, -0.61), (2.95, 3.0), self.steel_painted, self.c("iron"))
        # Both halves of the gate stand open towards the yard.
        for x in (-r + 0.02, r - 0.09):
            out += self.box((x, x + 0.07), (deep / 2, deep / 2 + 1.7), (0.08, 2.5), self.planks_painted, np.array(GREEN) * 0.72, sees=0.6)
        return together(out)

    def yard_wall(self, fine, seed):
        """A piece of 3 m, 1.7 m high, with rough stones on top."""
        rng = np.random.default_rng(seed)
        stone, out, high, deep = self.c("vineyard_stone", 1.15), [], 1.55, 0.45
        shift = rng.uniform(0, 1, 2)
        for turn, y in ((0, -deep / 2), (180, deep / 2)):
            c, t = self.wall((-1.52, 1.52), (FOOT, high), self.stone_rubble, stone, foot=True, below=0.9)[0]
            c[:, 3:5] += shift
            out.append(moved((c, t), (0, y, 0), np.radians(turn)))
        for x, turn in ((-1.5, -90), (1.5, 90)):
            out += self.turned([self.face([(-deep / 2, 0, FOOT), (deep / 2, 0, FOOT), (deep / 2, 0, high), (-deep / 2, 0, high)], self.stone_rubble, stone)], turn, (x, 0, 0))
        at = -1.52
        while at < 1.5:
            b = min(at + (rng.uniform(0.38, 0.62) if fine else 1.02), 1.52)
            b = 1.52 if 1.52 - b < 0.2 else b
            more, thick = rng.uniform(0.03, 0.09), rng.uniform(0.13, 0.19)
            out += self.box((at + 0.008, b - 0.008), (-deep / 2 - more, deep / 2 + more), (high - 0.01, high + thick), self.stone_steps, self.c("stone_steps", rng.uniform(1.0, 1.35)), sees=0.9)
            at = b
        return together(out)

    def cask(self, radius, long, sides, hoops=True, head=True):
        """A barrel that lies with its head to -y, its middle at 0 and its back end there too."""
        bulge = lambda t: radius * (0.84 + 0.16 * np.sin(np.pi * t) ** 0.8)
        ts = np.linspace(0, 1, 7 if sides > 10 else 4)
        out = [self.lathe([(bulge(t), t * long) for t in ts], sides, self.planks_raw, self.c("planks_raw", self.k.rng.uniform(0.72, 0.95)), 0.72)]
        if hoops:
            for t, wide in ((0.02, 0.05), (0.18, 0.045), (0.32, 0.04), (0.64, 0.04), (0.78, 0.045), (0.93, 0.05)):
                r = bulge(t + 0.01) + 0.008 * radius / 0.35
                out.append(self.lathe([(r, t * long), (r, (t + wide) * long)], sides, self.rust, self.c("rust_dark", 1.3), 0.75))
        if head:
            out.append(self.disc(bulge(1) * 0.99, long * 0.985, sides, self.pictures, (1, 1, 1), HEAD))
            out.append(moved(self.disc(bulge(0) * 0.99, 0, sides, self.pictures, (0.7, 0.7, 0.7), HEAD), (0, 0, 0)))
            c, t = out[-1]
            out[-1] = (np.concatenate([c[:, :5], c[:, 5:8] * (1, 1, -1), c[:, 8:]], 1), t[:, ::-1])
        return [self.lying(one) for one in out]

    def barrels(self, fine):
        """Nine on a rack of beams, and two that stand, with a board across them."""
        out, sides = [], 14 if fine else 9
        for y in (-0.72, -0.2):
            out += self.box((-1.75, 1.75), (y - 0.07, y + 0.07), (FOOT, 0.24), self.timber_beam, self.c("timber_beam"))
        for row in range(3):
            for i in range(4 - row):
                x, z = (i - (3 - row) / 2) * 0.78, 0.24 + 0.36 + row * 0.655
                out += [moved(one, (x, self.k.rng.uniform(-0.05, 0.03), z)) for one in self.cask(0.37, 0.95, sides, fine or row > 0)]
        for x in (2.55, 3.75):
            for one in self.cask(0.40, 1.0, sides):
                # Up again.
                c = one[0].copy()
                for at in (0, 5):
                    c[:, at + 1], c[:, at + 2] = one[0][:, at + 2], -one[0][:, at + 1]
                out.append(moved((c, one[1]), (x, -0.8, 0)))
        out += self.box((2.1, 4.2), (-1.12, -0.48), (1.0, 1.06), self.planks_raw, self.c("planks_raw", 1.05))
        if fine:
            for x in (2.75, 2.9, 3.4):
                out.append(moved(self.lathe([(0.04, 1.06), (0.04, 1.25), (0.015, 1.31), (0.015, 1.38)], 7, self.glass, self.c("steel_green", 0.5)), (x, -0.8 + 0.1 * (x - 3), 0)))
        return together(out)

    def press(self, fine):
        """An old basket press on a base of stone: two posts, a beam, the screw, and a basket of laths."""
        out, sides = [], 20 if fine else 12
        wood, iron = self.c("timber_beam", 1.1), self.c("rust_dark", 1.15)
        out += self.box((-1.6, 1.6), (-1.2, 1.2), (FOOT, 0.55), self.stone_rubble, self.c("vineyard_stone", 1.2), top=False) + self.box((-1.7, 1.7), (-1.3, 1.3), (0.55, 0.70), self.stone_steps, self.c("sandstone", 1.0))
        out.append(moved(self.lathe([(0.98, 0.70), (1.05, 0.72), (1.05, 0.90), (0.98, 0.90), (0.96, 0.80)], sides, self.stone_steps, self.c("limestone", 0.8)), (0, 0, 0)))
        out += self.box((-0.12, 0.12), (-1.42, -0.95), (0.74, 0.82), self.stone_steps, self.c("limestone", 0.7))
        # Laths with gaps, before a dark inside.
        out.append(self.lathe([(0.70, 0.82), (0.70, 1.78)], sides, self.planks_grey, self.c("planks_grey", 0.25), 0.3))
        count = 26 if fine else 15
        for i in range(count):
            q = i / count * 2 * np.pi
            out += self.turned(self.box((-0.068 * 26 / count, 0.068 * 26 / count), (-0.785, -0.735), (0.84, 1.86), self.planks_raw, self.c("planks_raw", self.k.rng.uniform(0.55, 0.85))), np.degrees(q))
        for z in (1.0, 1.36, 1.70):
            out.append(self.lathe([(0.80, z), (0.80, z + 0.055)], sides, self.rust, iron))
        out.append(self.disc(0.74, 1.76, sides, self.planks_grey, self.c("planks_grey", 0.7), sees=0.6))
        for x in (-1.22, 1.22):
            out += self.box((x - 0.15, x + 0.15), (-0.16, 0.16), (0.6, 3.35), self.timber_beam, wood)
            out += self.box((x - 0.17, x + 0.17), (-0.18, 0.18), (0.70, 0.86), self.rust, iron)
        out += self.box((-1.65, 1.65), (-0.20, 0.20), (2.88, 3.28), self.timber_beam, np.array(wood) * 0.95)
        for x in (-0.55, 0.55):
            out += self.box((x - 0.06, x + 0.06), (-0.62, 0.62), (1.80, 1.92), self.timber_beam, wood)
        out += self.box((-0.72, 0.72), (-0.16, 0.16), (1.92, 2.14), self.timber_beam, wood)
        out.append(self.lathe([(0.075, 2.1), (0.075, 3.62)], 9, self.rust, iron))
        out.append(self.lathe([(0.02, 2.22), (0.21, 2.24), (0.21, 2.36), (0.02, 2.38)], 12, self.rust, iron))
        out += self.log((0.0, 0.0, 2.3), (1.35, -1.15, 2.33), 0.035, 7, self.timber_beam, None, wood)
        if fine:
            for z in np.arange(2.42, 3.6, 0.075):
                out.append(self.lathe([(0.075, z), (0.093, z + 0.02), (0.075, z + 0.04)], 9, self.rust, np.array(iron) * 0.8))
        return together(out)

    def tub(self, x, y, z, paint, fine, full=True):
        sides = 14 if fine else 9
        out = [self.lathe([(0.35, 0.0), (0.41, 0.62), (0.45, 0.64), (0.45, 0.70), (0.41, 0.70), (0.39, 0.56)], sides, self.plastic_worn, paint, 0.8)]
        out.append(self.disc(0.40, 0.60, sides, self.pictures, (1, 1, 1), GRAPES, 0.8, 0.13) if full else self.disc(0.38, 0.12, sides, self.plastic_worn, np.array(paint) * 0.4, sees=0.3))
        return [moved(one, (x, y, z), self.k.rng.uniform(0, 6)) for one in out]

    def trailer(self, fine):
        """Of one axle, with its drawbar to -x, and tubs full of grapes on it."""
        steel, paint = self.c("iron", 1.2), np.array(GREEN) * 0.75
        out = self.box((-1.9, 1.9), (-0.92, 0.92), (0.72, 0.82), self.planks_grey, self.c("planks_grey", 0.9), sees=0.7)
        for x in (-0.6, 0.6):
            out += self.box((-1.9, 1.9), (x - 0.05, x + 0.05), (0.60, 0.72), self.steel_painted, steel)
        for y in (-0.94, 0.90):
            out += self.box((-1.9, 1.9), (y, y + 0.045), (0.80, 1.22), self.planks_painted, paint)
            for x in (-1.85, -0.62, 0.62, 1.85) if fine else ():
                out += self.box((x - 0.035, x + 0.035), (y - 0.02, y + 0.065), (0.66, 1.26), self.steel_painted, steel)
        for x in (-1.9, 1.86):
            out += self.box((x, x + 0.045), (-0.9, 0.9), (0.80, 1.22), self.planks_painted, paint)
        out += self.beam((-1.8, -0.5, 0.64), (-3.1, 0, 0.56), 0.08, self.steel_painted, steel) + self.beam((-1.8, 0.5, 0.64), (-3.1, 0, 0.56), 0.08, self.steel_painted, steel) + self.beam((-3.0, 0, 0.56), (-3.45, 0, 0.56), 0.08, self.steel_painted, steel)
        out += self.log((-2.9, 0, -0.1), (-2.9, 0, 0.75), 0.03, 6, self.steel_painted, None, steel)
        for side in (-1, 1):
            wheel = [self.lathe([(0.20, 0.0), (0.34, -0.01), (0.385, 0.03), (0.385, 0.17), (0.34, 0.21), (0.20, 0.20)], 16 if fine else 10, self.rubber_old, self.c("rubber", 1.3), 0.6),
                     self.disc(0.21, 0.17, 12, self.steel_painted, self.c("steel_red", 0.7), sees=0.7, high=-0.05), self.lathe([(0.05, 0.1), (0.05, 0.22), (0.01, 0.23)], 7, self.rust, self.c("rust_dark"))]
            out += [moved(self.lying(one), (0.15, -0.98, 0.38), 0 if side < 0 else np.pi) if side < 0 else moved(self.lying(one, (-0.15, -0.98, 0.38)), (0, 0, 0), np.pi) for one in wheel]
            out += self.box((-0.4, 0.7), (side * 1.07 - 0.12, side * 1.07 + 0.12), (0.80, 0.83), self.steel_painted, steel)
        colours = ("plastic_white", "plastic_white", "plastic_red", "plastic_white", "plastic_white", "plastic_white", "plastic_red", "plastic_white")
        for i, name in enumerate(colours):
            out += self.tub(-1.41 + 0.94 * (i % 4), -0.45 + 0.9 * (i // 4), 0.82, self.c(name, 0.9 * self.k.rng.uniform(0.85, 1.05)), fine, i != 7)
        return together(out)

    def well(self, fine):
        """A round one of stone, with a small roof on two posts, a roller, and a bucket."""
        sides, wood = 20 if fine else 12, self.c("timber_beam", 1.1)
        out = [self.lathe([(0.98, FOOT), (0.98, 0.82)], sides, self.stone_rubble, self.c("vineyard_stone", 1.2), 0.7),
               self.lathe([(1.0, 0.82), (1.06, 0.84), (1.06, 0.97), (0.72, 0.97), (0.70, 0.94), (0.70, 0.3)], sides, self.stone_steps, self.c("sandstone"), 0.85), self.disc(0.71, 0.35, sides, self.stone_steps, (0.02, 0.02, 0.02), sees=0.1)]
        for x in (-0.88, 0.88):
            out += self.box((x - 0.08, x + 0.08), (-0.08, 0.08), (0.9, 2.55), self.timber_beam, wood)
        out += self.log((-1.0, 0, 1.85), (1.15, 0, 1.85), 0.10, 9, self.timber_beam, None, wood) + self.beam((1.15, 0, 1.85), (1.15, -0.3, 1.68), 0.035, self.rust, self.c("rust_old")) + self.beam((1.13, -0.3, 1.68), (1.42, -0.3, 1.68), 0.035, self.rust, self.c("rust_old"))
        out += self.log((0.1, -0.09, 1.85), (0.1, -0.09, 1.28), 0.016, 5, self.rope_net, None, self.c("rope_hemp"))
        out.append(moved(self.lathe([(0.11, 1.0), (0.15, 1.26)], 10, self.galvanised, self.c("zinc", 0.8)), (0.1, -0.09, 0)))
        out += self.roof((-1.15, 1.15), 0.8, 2.5, 3.2, 0.22, self.tiles_clay, self.c("tile_red_pale", 0.95), False, 0.08)
        for x, order in ((-1.12, 1), (1.12, -1)):
            c = [(x, 0.8, 2.5), (x, -0.8, 2.5), (x, 0, 3.17)]
            out.append(self.face(c[::order], self.planks_grey, self.c("planks_grey"), sees=0.7))
        return together(out)

    def bottles(self, fine):
        """Six crates of wire on wooden pallets, each full of bottles that lie with their ends to the front."""
        out = []
        for column, x in enumerate((-0.64, 0.64)):
            for level in range(3):
                z, dx = level * 0.99, self.k.rng.uniform(-0.03, 0.03)
                x0, x1, y0, y1 = x - 0.6 + dx, x + 0.6 + dx, -0.42, 0.42
                for a in (-0.42, -0.04, 0.34):
                    out += self.box((x0, x1), (a, a + 0.09), (z - (0.2 if level == 0 else 0), z + 0.11), self.planks_raw, self.c("planks_raw", 0.8))
                full = 0.80 if (column, level) != (1, 2) else 0.47
                body = (x0 + 0.03, x1 - 0.03, y0 + 0.04, y1 - 0.04, z + 0.12, z + 0.12 + full)
                a, b, c, d, e, f = body
                tone = np.ones(3) * self.k.rng.uniform(0.85, 1.1)
                part = (ENDS[0], ENDS[3] - int(512 * full / 1.14), ENDS[2], ENDS[3])
                out.append(self.picture([(a, c, e), (b, c, e), (b, c, f), (a, c, f)], part, 0.7, tone))
                out.append(self.picture([(b, d, e), (a, d, e), (a, d, f), (b, d, f)], part, 0.6, tone))
                # From the side one sees whole bottles, whose rows are dark stripes.
                for at, order in ((a, -1), (b, 1)):
                    side = [(at, c, e), (at, d, e), (at, d, f), (at, c, f)]
                    out.append(self.face(side[::order], self.steel_corrugated, (0.045 / 0.2, 0.075 / 0.2, 0.038 / 0.2), sees=0.65))
                out.append(self.face([(a, c, f), (b, c, f), (b, d, f), (a, d, f)], self.plastic_worn, (0.09, 0.15, 0.09), sees=0.6))
                wire = self.c("galvanised", 0.42)
                for px in (x0, x1 - 0.045):
                    for py in (y0, y1 - 0.045):
                        out += self.box((px, px + 0.045), (py, py + 0.045), (z + 0.1, z + 0.97), self.galvanised, wire, sees=0.8)
                for pz in (z + 0.1, z + 0.93):
                    for py in (y0, y1 - 0.035):
                        out += self.box((x0, x1), (py, py + 0.035), (pz, pz + 0.04), self.galvanised, wire, sees=0.8)
                    for px in (x0, x1 - 0.035):
                        out += self.box((px, px + 0.035), (y0, y1), (pz, pz + 0.04), self.galvanised, wire, sees=0.8)
                if fine:
                    for pz in np.arange(z + 0.3, z + 0.9, 0.2):
                        out.append(self.face([(x0, y0, pz), (x1, y0, pz), (x1, y0, pz + 0.012), (x0, y0, pz + 0.012)], self.galvanised, wire))
                    for px in np.linspace(x0, x1, 7)[1:-1]:
                        out.append(self.face([(px, y0, z + 0.12), (px + 0.012, y0, z + 0.12), (px + 0.012, y0, z + 0.94), (px, y0, z + 0.94)], self.galvanised, wire))
        return together(out)

    def crates(self, fine):
        """For picking, of wood, some with the farm's name on them, and one full of grapes on top."""
        out = []
        for x, y, count, turn in ((0, 0, 5, 3), (0.62, 0.05, 3, -6), (-0.60, 0.1, 6, 8), (0.05, -0.55, 2, 14)):
            for i in range(count):
                tone, z = self.c("planks_raw", self.k.rng.uniform(0.75, 1.1)), i * 0.29
                one = self.box((-0.27, 0.27), (-0.2, 0.2), (z + 0.02, z + 0.27), self.planks_raw, tone, top=False)
                one.append(self.picture([(-0.26, -0.203, z + 0.07), (0.26, -0.203, z + 0.07), (0.26, -0.203, z + 0.21), (-0.26, -0.203, z + 0.21)], LABEL, 0.75))
                if i == count - 1:
                    one.append(self.picture([(-0.25, -0.18, z + 0.235), (0.25, -0.18, z + 0.235), (0.25, 0.18, z + 0.235), (-0.25, 0.18, z + 0.235)], GRAPES, 0.7))
                out += self.turned(one, turn + self.k.rng.uniform(-4, 4), (x, y, 0))
        return together(out)

    def ladder(self, fine):
        """Against a wall behind it, 4.4 m long."""
        out, wood = [], self.c("planks_grey", 1.15)
        for x in (-0.24, 0.24):
            out += self.beam((x, -1.1, -0.1), (x * 0.8, -0.05, 4.2), 0.07, self.planks_grey, wood)
        for t in np.arange(0.07, 0.98, 0.07):
            out += self.beam((-0.24, -1.1 + 1.05 * t, -0.1 + 4.3 * t), (0.24, -1.1 + 1.05 * t, -0.1 + 4.3 * t), 0.038, self.planks_grey, wood)
        return together(out)

    def bench(self, fine):
        """Beside the house's door, between two half barrels with flowers in them."""
        out, wood = [], self.c("planks_grey", 1.1)
        out += self.box((-0.85, 0.85), (-0.42, -0.04), (0.42, 0.48), self.planks_grey, wood) + self.box((-0.85, 0.85), (-0.05, 0.0), (0.62, 0.92), self.planks_grey, wood)
        for x in (-0.7, 0.7):
            out += self.box((x - 0.05, x + 0.05), (-0.38, -0.02), (-0.2, 0.42), self.timber_beam, wood)
        for x in (-1.45, 1.45):
            out += [moved(self.lathe([(0.27, -0.1), (0.33, 0.42)], 12, self.planks_raw, self.c("planks_raw", 0.8)), (x, -0.35, 0)), moved(self.lathe([(0.325, 0.28), (0.33, 0.34)], 12, self.rust, self.c("rust_dark")), (x, -0.35, 0))]
            for turn in (20, 110, 200, 290):
                out.append(moved(self.picture([(-0.45, -0.06, 0.32), (0.45, -0.06, 0.32), (0.45, 0.02, 0.98), (-0.45, 0.02, 0.98)], FLOWERS, 0.85, sheet=self.leaves, solid=0), (x, -0.35, 0), np.radians(turn)))
        return together(out)

    def yard(self):
        """Its floor: gravel and trodden earth with a ragged edge, on the land's own slope."""
        rng = self.k.rng
        count = 72
        q = np.arange(count) / count * 2 * np.pi
        r = (np.abs(np.cos(q)) ** 5 + np.abs(np.sin(q)) ** 5) ** (-1 / 5) * (1 + 0.025 * np.sin(5 * q + 1) + 0.02 * np.sin(11 * q) + 0.012 * rng.standard_normal(count))
        edge = np.column_stack([1.5 + 26.5 * r * np.cos(q), 5.0 + 18.0 * r * np.sin(q)])
        centre = np.array([1.5, 5.0])
        rings, places, tones, highs = (0.0, 0.25, 0.5, 0.72, 0.88, 0.96, 1.0), [], [], []
        dry, grass = np.array(self.c("path_gravel", 0.64)), np.array(self.c("farm_track", 0.58)) * (0.85, 1.0, 0.75)
        for k, s in enumerate(rings):
            places.append(centre + (edge - centre) * s)
            # Lighter and darker patches some metres wide, and the same all round in the middle.
            blotch = rng.standard_normal(count)
            for _ in range(int(10 * (1 - s)) + 1):
                blotch = (np.roll(blotch, 1) + blotch + np.roll(blotch, -1)) / 3
            blotch = 1 + 0.16 * min(s, 0.6) * blotch / max(np.abs(blotch).max(), 1e-6)
            share = np.clip((s - 0.80) / 0.2, 0, 1)
            tones.append((dry * (1 - share) + grass * share) * blotch[:, None])
            highs.append(np.full(count, 0.05 if s < 0.96 else 0.02 if s < 1 else -0.07))
        p, tone, high = np.concatenate(places), np.concatenate(tones), np.concatenate(highs)
        place = np.column_stack([p, p @ SLOPE + BEND * ((p[:, 0] + 14) ** 2 - 196) + high])
        t = [w for k in range(len(rings) - 1) for i in range(count) for a, b in [(k * count + i, k * count + (i + 1) % count)] for w in ([a, a + count, b + count], [a, b + count, b]) if k or w[1] != b + count or w[2] != b]
        uv = p / 3.1
        return shape(place, uv - np.floor(uv.min(0)), (0, 0, 1), 0.88, tone, self.plaster_rough, 1, t)


def make(k):
    w = Winery(k)
    # Mostly one passes them 25 m away and more, so what is seen from afar keeps all large parts.
    whole = lambda make_: [make_(True), make_(True), make_(False)]
    vine = w.vine_on_house(330, 0.62)
    kinds = {name: whole(getattr(w, name)) for name in ("house", "barn", "gate", "barrels", "press", "trailer", "well", "bottles", "crates")}
    kinds |= {"vine": [vine, vine, w.vine_on_house(120, 1.0)], "ladder": same(w.ladder(True)), "bench": same(w.bench(True)), "yard": same(w.yard())}
    for letter, seed in zip("abc", (1, 2, 3)):
        kinds["wall_" + letter] = [w.yard_wall(True, seed), w.yard_wall(True, seed), w.yard_wall(False, seed)]
    return kinds
