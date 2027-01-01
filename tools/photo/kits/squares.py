"""What stands on the town's squares and before its cafés: market stalls, parasols, tables and chairs, a fountain with a seal, the
statue of a pilot, bunting, and a column for posters.

Shared surfaces give wood, iron, stone and bronze. The kit's first sheet has striped cloth, goods, posters and a slate, and its
second one flowers, leaves and pennants, with holes round them. Nobody real is shown, and all names on the posters are made up.
`level` is 0 from near, 1 from further away and 2 from afar, which is what one mostly sees from a car.
"""
import bpy
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, moved, shape, together, unit
from lib.solids import Solids

# Stripes across the first sheet, each a band of the same height: a strong colour, and a pale one beside it.
BAND, PERIODS, STRIPE_M = 56, 8, 3.6  # pixels, pairs of stripes in a sheet, and m of cloth in it
CREAM = (0.420, 0.385, 0.320)
STRIPES = {"red": (0.300, 0.105, 0.085), "green": (0.108, 0.202, 0.157), "blue": (0.105, 0.150, 0.225), "ochre": (0.400, 0.290, 0.130), "grey": (0.150, 0.170, 0.180)}
# Goods, seen from above, in squares of 128 pixels: how large each piece is, how long, its colours, and how many lie there.
TILE, GOODS_AT = 128, 288
GOODS = {
    "apples": (9.5, 1.0, ((0.34, 0.055, 0.035), (0.36, 0.12, 0.05), (0.30, 0.20, 0.05))), "pears": (9.0, 1.35, ((0.27, 0.27, 0.055), (0.33, 0.27, 0.07))),
    "oranges": (10.5, 1.0, ((0.46, 0.17, 0.02), (0.44, 0.20, 0.03))), "lemons": (8.0, 1.3, ((0.47, 0.34, 0.05), (0.43, 0.33, 0.07))),
    "tomatoes": (8.0, 1.0, ((0.38, 0.045, 0.025), (0.34, 0.06, 0.03))), "plums": (6.0, 1.2, ((0.055, 0.035, 0.085), (0.09, 0.03, 0.06))),
    "potatoes": (8.5, 1.3, ((0.27, 0.19, 0.10), (0.22, 0.15, 0.08))), "carrots": (5.5, 4.6, ((0.42, 0.14, 0.02), (0.38, 0.12, 0.02))),
    "cucumbers": (7.0, 4.2, ((0.045, 0.10, 0.025), (0.06, 0.13, 0.03))), "cabbage": (23.0, 1.0, ((0.20, 0.30, 0.11), (0.24, 0.32, 0.15), (0.12, 0.055, 0.10))),
    "salad": (20.0, 1.0, ((0.13, 0.24, 0.04), (0.17, 0.28, 0.06), (0.10, 0.19, 0.04))), "berries": (3.6, 1.0, ((0.32, 0.03, 0.03), (0.28, 0.02, 0.03))),
    "bread": (15.0, 1.8, ((0.30, 0.16, 0.06), (0.25, 0.12, 0.045), (0.34, 0.20, 0.09))), "cheese": (24.0, 1.0, ((0.42, 0.30, 0.10), (0.44, 0.36, 0.18), (0.30, 0.13, 0.05))),
    "herring": (6.5, 5.0, ((0.20, 0.23, 0.25), (0.15, 0.18, 0.21), (0.26, 0.28, 0.28))), "plaice": (15.0, 1.7, ((0.17, 0.125, 0.08), (0.35, 0.17, 0.12), (0.21, 0.20, 0.17))),
}
POSTERS_AT, POSTER = 544, (146, 206)  # six of them in a row, and below them slate, wicker and ice
PRICE = (0, 962, 150, 1022)
SLATE, WICKER, ICE, WATER = (0, 756, 150, 956), (160, 760, 416, 1016), (426, 760, 682, 1016), (692, 760, 948, 1016)
# On the second sheet: bunches of flowers in squares of 256, and a strip of pennants that repeats.
FLOWERS = {"roses": (0.36, 0.10, 0.10), "asters": (0.21, 0.12, 0.30), "marigolds": (0.46, 0.25, 0.03), "daisies": (0.50, 0.49, 0.44), "pinks": (0.42, 0.20, 0.25), "greens": None}
PENNANTS_AT, PENNANTS_M = (896, 1016), 4.4
# Old cloth in many colours, and none so clean or so strong that it could be a flag of the race.
PENNANTS = ((0.330, 0.165, 0.135), (0.420, 0.385, 0.320), (0.145, 0.190, 0.215), (0.380, 0.290, 0.170), (0.205, 0.255, 0.205), (0.420, 0.385, 0.320), (0.300, 0.215, 0.250), (0.360, 0.330, 0.270))


# ---- The two sheets, in light from 0 to 1

def clouds(rng, size, side=SIDE):
    """From about -1 to 1, with bumps of `size` pixels, and without a seam."""
    n = max(2, round(side / size))
    raw, at = rng.standard_normal((n, n)), np.arange(side) / side * n
    i, t = at.astype(int), at % 1
    t = t * t * (3 - 2 * t)
    across = raw[:, i % n] * (1 - t) + raw[:, (i + 1) % n] * t
    return (across[i % n] * (1 - t)[:, None] + across[(i + 1) % n] * t[:, None]) * 0.7


def letters(words):
    """Triangles of a line of text in Blender's own font, with capitals 1 high."""
    curve = bpy.data.curves.new("words", "FONT")
    curve.body, curve.offset, curve.resolution_u, curve.fill_mode = words, 0.012, 4, "FRONT"
    thing = bpy.data.objects.new("words", curve)
    bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    mesh.calc_loop_triangles()
    v, t = np.empty(len(mesh.vertices) * 3, np.float32), np.empty(len(mesh.loop_triangles) * 3, np.int32)
    mesh.vertices.foreach_get("co", v)
    mesh.loop_triangles.foreach_get("vertices", t)
    bpy.data.objects.remove(thing)
    return (v.reshape(-1, 3)[t.reshape(-1, 3)][..., :2] / 0.70).astype(float)


class Paper:
    def __init__(self, rng, light=(0.2, 0.2, 0.2), alpha=1.0):
        self.rng, self.light, self.alpha = rng, np.empty((SIDE, SIDE, 3)), np.full((SIDE, SIDE), alpha)
        self.light[:] = light

    def lay(self, box, cover, colour):
        """`cover` takes x and y of the pixels in a box, and `colour` is one, or one for each of these pixels."""
        x0, y0, x1, y1 = (int(np.clip(v, 0, SIDE)) for v in (np.floor(box[0]), np.floor(box[1]), np.ceil(box[2]), np.ceil(box[3])))
        if x1 <= x0 or y1 <= y0:
            return
        y, x = np.mgrid[y0:y1, x0:x1] + 0.5
        c = np.clip(cover(x, y), 0, 1)
        colour = colour(x, y) if callable(colour) else np.asarray(colour, float)
        part, old = (slice(y0, y1), slice(x0, x1)), self.alpha[y0:y1, x0:x1]
        whole = np.maximum(c + old * (1 - c), 1e-6)
        self.light[part] = (self.light[part] * (old * (1 - c))[..., None] + colour * c[..., None]) / whole[..., None]
        self.alpha[part] = np.maximum(old, c)

    def rect(self, x0, y0, x1, y1, colour, cover=1.0):
        self.lay((x0 - 1, y0 - 1, x1 + 1, y1 + 1), lambda x, y: cover * np.clip(x - x0 + 0.5, 0, 1) * np.clip(x1 - x + 0.5, 0, 1) * np.clip(y - y0 + 0.5, 0, 1) * np.clip(y1 - y + 0.5, 0, 1), colour)

    def blob(self, x, y, r, long, turn, colour, box=None, shine=0.25, edge=0.55, cover=1.0):
        """Something round or long that light falls on from the top left. `box` is what it may not leave."""
        c, s, reach = np.cos(turn), np.sin(turn), r * max(long, 1) + 1.5
        parts = lambda a, b: (((a - x) * c + (b - y) * s) / (r * long), (-(a - x) * s + (b - y) * c) / r)

        def inside(a, b):
            u, v = parts(a, b)
            return cover * np.clip((1 - np.hypot(u, v)) * r + 0.5, 0, 1)

        def lit(a, b):
            u, v = parts(a, b)
            far, high = np.hypot(u, v), ((a - x) * -0.45 + (b - y) * -0.55) / r / max(1, long * 0.6)
            shade = (1.05 - edge * np.clip(far, 0, 1) ** 2.6) * (1 + 0.30 * np.clip(high, -1, 1))
            spot = shine * np.exp(-((u + 0.30) ** 2 + (v + 0.34) ** 2) * 22)
            return np.asarray(colour) * shade[..., None] + spot[..., None]
        limits = (x - reach, y - reach, x + reach, y + reach)
        if box:
            limits = (max(limits[0], box[0]), max(limits[1], box[1]), min(limits[2], box[2]), min(limits[3], box[3]))
        self.lay(limits, inside, lit)

    def write(self, words, x, y, high, colour, wide=None):
        """In the middle at `x`, with the foot of its letters at `y`, and at most `wide` pixels long."""
        t = letters(words)
        low, top = t[..., 0].min(), t[..., 0].max()
        size = min(high, wide / (top - low)) if wide else high
        p = np.stack([(t[..., 0] - (low + top) / 2) * size + x, y - t[..., 1] * high], -1)
        x0, y0 = np.floor(p.reshape(-1, 2).min(0)).astype(int) - 1
        x1, y1 = np.ceil(p.reshape(-1, 2).max(0)).astype(int) + 1
        hit = np.zeros(((y1 - y0) * 4, (x1 - x0) * 4), bool)
        for tri in (p - (x0, y0)) * 4:
            u0, v0 = np.maximum(np.floor(tri.min(0)).astype(int), 0)
            u1, v1 = np.ceil(tri.max(0)).astype(int) + 1
            gy, gx = np.mgrid[v0 : min(v1, len(hit)), u0 : min(u1, hit.shape[1])] + 0.5
            side = [(q[0] - o[0]) * (gy - o[1]) - (q[1] - o[1]) * (gx - o[0]) for o, q in zip(tri, np.roll(tri, -1, 0))]
            hit[v0:v1, u0:u1] |= np.all([s >= 0 for s in side], 0) | np.all([s <= 0 for s in side], 0)
        cover = hit.reshape(y1 - y0, 4, x1 - x0, 4).mean((1, 3))
        self.lay((x0, y0, x1, y1), lambda a, b: cover[: a.shape[0], : a.shape[1]], colour)


def striped(p):
    """Awnings and roofs of stalls: faded, with dirt in the folds and at the lower edge."""
    x = (np.arange(SIDE) + 0.5) / SIDE * PERIODS
    share = np.clip((np.abs((x % 1) - 0.5) - 0.25) * SIDE / PERIODS + 0.5, 0, 1)
    fine, large, long = clouds(p.rng, 5), clouds(p.rng, 90), clouds(p.rng, 26)
    for i, colour in enumerate(STRIPES.values()):
        part = slice(i * BAND, (i + 1) * BAND)
        down = np.linspace(0, 1, BAND)[:, None]
        cloth = np.asarray(colour) * share[:, None] + np.asarray(CREAM) * (1 - share[:, None])
        dirt = 1 + 0.05 * fine[part] + 0.10 * large[part] + 0.07 * np.broadcast_to(long[i * 97 % SIDE][None], fine[part].shape) - 0.16 * down**3
        p.light[part] = cloth[None] * dirt[..., None] * (1 - 0.05 * down[..., None] * np.array([0, 0.3, 1.0]))


def goods(p):
    for i, (name, (r, long, colours)) in enumerate(GOODS.items()):
        x0, y0 = i % 8 * TILE, GOODS_AT + i // 8 * TILE
        box = (x0, y0, x0 + TILE, y0 + TILE)
        fish = name in ("herring", "plaice")
        p.rect(*box, (0.42, 0.45, 0.46) if fish else np.asarray(colours[0]) * 0.16)
        # Several layers: what lies deeper is darker.
        for layer in range(3):
            step = r * (1.75 if long < 2 else 2.0)
            across = step * (long * 0.92 if long > 1.2 else 1.0)
            dark = (0.45, 0.72, 1.0)[layer] if not fish else 1.0
            if fish and layer < 1:
                continue
            for row, y in enumerate(np.arange(y0 - step / 2, y0 + TILE + step, step)):
                for x in np.arange(x0 - across + (row % 2) * across / 2, x0 + TILE + across, across):
                    if p.rng.random() < (0.30 if fish else 0.18):
                        continue
                    a, b = x + p.rng.normal(0, step * 0.16), y + p.rng.normal(0, step * 0.16)
                    colour = np.asarray(colours[p.rng.integers(len(colours))]) * p.rng.uniform(0.80, 1.15) * dark
                    turn = p.rng.normal(0, 0.16) if long > 2 else p.rng.uniform(0, 6)
                    size = r * p.rng.uniform(0.86, 1.10)
                    p.blob(a, b, size, long, turn, colour, box, 0.02 if name in ("potatoes", "bread", "salad", "cabbage") else 0.16)
                    if name in ("cabbage", "salad"):
                        for q in np.arange(7) * 0.9 + p.rng.uniform(0, 6):
                            away = size * p.rng.uniform(0.35, 0.75)
                            p.blob(a + away * np.cos(q), b + away * np.sin(q), size * 0.36, 1.3, q + 1.57, colour * p.rng.uniform(0.85, 1.35), box, 0.0, 0.6)
                    if name == "herring":
                        p.blob(a, b + size * 0.35, size * 0.42, long * 1.9, turn, (0.42, 0.43, 0.42), box, 0.05)
                        p.blob(a - size * long * 0.78 * np.cos(turn), b - size * long * 0.78 * np.sin(turn), size * 0.20, 1, 0, (0.02, 0.02, 0.02), box, 0.0)


def poster(p, number, ground, ink, lines, picture):
    w, h = POSTER
    x0, y0 = 6 + number * (w + 22), POSTERS_AT + 2
    p.rect(x0, y0, x0 + w, y0 + h, ground)
    p.rect(x0 + 7, y0 + 7, x0 + w - 7, y0 + h - 7, ink)
    p.rect(x0 + 9, y0 + 9, x0 + w - 9, y0 + h - 9, ground)
    picture(x0 + w / 2, y0 + h * 0.54, w * 0.36)
    for words, at, high in lines:
        p.write(words, x0 + w / 2, y0 + h * at, high, ink, w - 28)
    # Rain and sun, a crease and a torn edge.
    part = (slice(y0, y0 + h), slice(x0, x0 + w))
    wear = 1 + 0.09 * clouds(p.rng, 40)[part] + 0.05 * clouds(p.rng, 5)[part]
    grey = p.light[part].mean(-1, keepdims=True)
    p.light[part] = (grey + 0.78 * (p.light[part] - grey)) * wear[..., None]
    p.rect(x0, y0 + h * 0.5, x0 + w, y0 + h * 0.5 + 1, (0.5, 0.47, 0.40), 0.35)


def posters(p):
    p.rect(0, POSTERS_AT - 1, SIDE, POSTERS_AT + POSTER[1] + 6, (0.27, 0.25, 0.21))
    paper, dark = (0.45, 0.415, 0.34), (0.055, 0.075, 0.095)

    def sail(x, y, r):
        p.lay((x - r, y - r, x + r, y + r), lambda a, b: (np.abs(a - x + r * 0.05) < (b - y + r) * 0.42) & (b < y + r * 0.45) & (a > x - r * 0.02) | (a < x - r * 0.10) & (a - x > -(b - y + r * 0.7) * 0.5) & (b < y + r * 0.45), (0.45, 0.43, 0.38))
        p.lay((x - r, y, x + r, y + r), lambda a, b: (b > y + r * 0.52) & (b < y + r * 0.78) & (np.abs(a - x) < r * (1.25 - (b - y) / r * 0.7)), (0.27, 0.09, 0.07))

    def gull(x, y, r):
        p.blob(x, y, r * 0.55, 1.0, 0, (0.40, 0.30, 0.14), None, 0, 0.1)
        for side in (-1, 1):
            p.lay((x - r, y - r, x + r, y + r), lambda a, b: np.clip((0.09 * r - np.abs(b - y + 0.32 * r * np.sin(np.clip((a - x) * side / r, 0, 1) * 3.0))) + 0.5, 0, 1) * ((a - x) * side > 0) * ((a - x) * side < r), dark)

    def fish(x, y, r):
        for i in range(3):
            p.blob(x - r * 0.08, y + (i - 1) * r * 0.52, r * 0.17, 3.6, 0.0, (0.19, 0.24, 0.26), None, 0.05)
            p.lay((x + r * 0.45, y - r, x + r, y + r), lambda a, b, i=i: np.abs(b - y - (i - 1) * r * 0.52) < (a - x - r * 0.45) * 0.55, (0.19, 0.24, 0.26))

    def tent(x, y, r):
        p.lay((x - r, y - r, x + r, y + r), lambda a, b: np.abs(a - x) < np.clip((b - y + r) * 0.75, 0, r), lambda a, b: np.where(((np.arctan2(a - x, b - y + r) * 9) % 2 < 1)[..., None], (0.27, 0.09, 0.07), (0.43, 0.39, 0.31)))

    def notes(x, y, r):
        for a, b in ((-0.5, 0.45), (0.35, 0.25)):
            p.blob(x + a * r, y + b * r, r * 0.17, 1.4, -0.4, dark, None, 0)
            p.rect(x + (a + 0.20) * r, y + (b - 0.95) * r, x + (a + 0.27) * r, y + b * r, dark)
        p.rect(x - 0.30 * r, y - 0.52 * r, x + 0.62 * r, y - 0.36 * r, dark)

    def tower(x, y, r):
        p.lay((x - r, y - r, x + r, y + r), lambda a, b: np.abs(a - x) < 0.16 * r + (b - y + r) * 0.07, lambda a, b: np.where((((b - y) / r * 3.5) % 2 < 1)[..., None], (0.40, 0.37, 0.30), (0.26, 0.10, 0.08)))
        p.rect(x - 0.24 * r, y - 1.0 * r, x + 0.24 * r, y - 0.72 * r, (0.42, 0.30, 0.10))
    for number, one in enumerate((
            ((0.135, 0.190, 0.215), paper, (("HAFENTAGE", 0.16, 17), ("AM KAI", 0.25, 11), ("12. BIS 14. JUNI", 0.94, 9)), sail),
            (paper, dark, (("FISCHMARKT", 0.17, 17), ("JEDEN SAMSTAG", 0.93, 11)), fish),
            ((0.400, 0.300, 0.150), dark, (("ZIRKUS", 0.15, 17), ("MIRABELLO", 0.25, 14), ("NUR DREI TAGE", 0.94, 10)), tent),
            ((0.300, 0.330, 0.300), dark, (("BLASKAPELLE", 0.15, 15), ("NORDWIND", 0.24, 13), ("RATHAUSPLATZ 19 UHR", 0.94, 9)), notes),
            ((0.420, 0.400, 0.350), (0.230, 0.090, 0.070), (("MÖWEN", 0.17, 19), ("THEATER AM KORNMARKT", 0.93, 9)), gull),
            ((0.180, 0.225, 0.200), paper, (("LEUCHTTURM", 0.15, 15), ("TAG DER OFFENEN TÜR", 0.94, 9)), tower))):
        poster(p, number, *one)


def slate_wicker_ice(p):
    x0, y0, x1, y1 = SLATE
    p.rect(x0, y0, x1, y1, (0.035, 0.037, 0.038))
    chalk = (0.36, 0.36, 0.34)
    for i, (words, high) in enumerate((("HEUTE", 17), ("FISCHSUPPE", 11), ("MATJES", 11), ("PFLAUMENKUCHEN", 9), ("KAFFEE", 11))):
        p.write(words, (x0 + x1) / 2, y0 + 38 + 34 * i, high, chalk, x1 - x0 - 24)
    p.rect(*PRICE, (0.035, 0.037, 0.038))
    p.write("2,50", 75, 1008, 30, chalk, 120)
    x0, y0, x1, y1 = WICKER
    y, x = np.mgrid[y0:y1, x0:x1].astype(float)
    over = np.sin(x * np.pi / 8) * np.where(((y - y0) // 8).astype(int) % 2 == 0, 1, -1)
    p.light[y0:y1, x0:x1] = np.array((0.27, 0.185, 0.105)) * (0.62 + 0.38 * over + 0.30 * np.sin((y - y0) * np.pi / 8) ** 2 + 0.08 * clouds(p.rng, 30)[y0:y1, x0:x1])[..., None].clip(0.15, 1.4)
    x0, y0, x1, y1 = ICE
    p.light[y0:y1, x0:x1] = np.array((0.43, 0.46, 0.48)) * (1 + 0.16 * clouds(p.rng, 6) + 0.12 * clouds(p.rng, 3))[y0:y1, x0:x1, None]
    x0, y0, x1, y1 = WATER
    p.light[y0:y1, x0:x1] = np.array((0.075, 0.105, 0.095)) * (1 + 0.45 * clouds(p.rng, 14) + 0.25 * clouds(p.rng, 6))[y0:y1, x0:x1, None].clip(0.4, 2.4)


def things_sheet(rng):
    p = Paper(rng)
    striped(p)
    goods(p)
    posters(p)
    slate_wicker_ice(p)
    return coded(np.clip(p.light, 0, 1))


def flowers_sheet(rng):
    p = Paper(rng, (0.10, 0.13, 0.05), 0.0)
    for i, (name, colour) in enumerate(FLOWERS.items()):
        x0, y0 = i % 4 * 256, i // 4 * 256
        box = (x0 + 4, y0 + 4, x0 + 252, y0 + 252)
        # Stems from the middle of the foot, leaves on them, and the blossoms above.
        for _ in range(260):
            q, far = rng.uniform(-1.05, 1.05), rng.uniform(0.25, 1.0) ** 0.6
            x, y = x0 + 128 + 108 * far * np.sin(q), y0 + 246 - 205 * far * (0.35 + 0.65 * np.cos(q))
            p.blob(x, y, rng.uniform(4, 7.5), rng.uniform(1.8, 3.2), q - 1.57 + rng.normal(0, 0.5), np.array((0.075, 0.125, 0.035)) * rng.uniform(0.5, 1.5), box, 0.0)
        for turn in range(0 if colour is None else 64):
            q, far = rng.uniform(-1.1, 1.1), rng.uniform(0.45, 1.0) ** 0.6
            x, y = x0 + 128 + 100 * far * np.sin(q), y0 + 238 - 200 * far * (0.35 + 0.65 * np.cos(q))
            size, tone = rng.uniform(9, 14), np.array(colour) * rng.uniform(0.70, 1.15)
            for petal in np.arange(8) * np.pi / 4 + rng.uniform(0, 1):
                p.blob(x + size * 0.55 * np.cos(petal), y + size * 0.55 * np.sin(petal), size * 0.34, 1.5, petal, tone * rng.uniform(0.85, 1.12), box, 0.0, 0.45)
            p.blob(x, y, size * 0.30, 1, 0, (0.35, 0.22, 0.04) if name in ("daisies", "asters") else tone * 0.6, box, 0.0)
    # The strip of pennants, with its string. They hang from it unevenly, and none is quite clean.
    low, high = PENNANTS_AT
    p.lay((0, low, SIDE, low + 6), lambda x, y: np.clip(3 - np.abs(y - low - 3), 0, 1), (0.30, 0.28, 0.23))
    wide = SIDE / len(PENNANTS)
    for i, colour in enumerate(PENNANTS):
        left, right, tip = (i + 0.09) * wide, (i + 0.91) * wide, (i + 0.5 + rng.normal(0, 0.05)) * wide

        def inside(x, y):
            t = np.clip((y - low - 3) / (high - low - 4), 0, 1.02)
            return np.minimum(np.clip(x - (left + (tip - left) * t) + 0.5, 0, 1), np.clip(right + (tip - right) * t - x + 0.5, 0, 1)) * (y > low + 2) * (t < 1)
        fold = 1 + 0.16 * np.sin(np.arange(SIDE) / 9 + i) + 0.08 * clouds(rng, 20)[i * 50]
        p.lay((left - 1, low, right + 1, high), inside, lambda x, y: np.asarray(colour) * (fold[x.astype(int)] * (1 - 0.12 * (y - low) / (high - low)))[..., None])
    # What is clear has the colour of what is near, or dark seams show from afar.
    holes = p.alpha[..., None] < 0.02
    p.light[PENNANTS_AT[0] - 40 :] = np.where(holes[PENNANTS_AT[0] - 40 :], np.mean(PENNANTS, 0), p.light[PENNANTS_AT[0] - 40 :])
    return coded(np.clip(p.light, 0, 1)), np.clip(p.alpha, 0, 1)[..., None]


# ---- The shapes

def part_of(box, inset=3):
    u0, v0, u1, v1 = box
    return (u0 + inset) / SIDE, (v0 + inset) / SIDE, (u1 - inset) / SIDE, (v1 - inset) / SIDE


class Squares(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(2301)
        self.things = k.add_sheet(things_sheet(k.rng))
        self.leaves = k.add_sheet(*flowers_sheet(k.rng))
        self.wood, self.old_wood, self.iron, self.steel, self.stone, self.metal = (k.surface(name) for name in ("planks_raw", "planks_grey", "steel_painted", "steel_chipped", "stone_dressed", "copper_green"))

    # ---- Small parts

    def picture(self, corners, box, colour=(1, 1, 1), sees=0.8, sheet=None, inset=3):
        """Four corners from the lower left on, as one sees them, with a part of a sheet on them."""
        c = np.asarray(corners, float)
        u0, v0, u1, v1 = part_of(box, inset)
        return shape(c, [[u0, v1], [u1, v1], [u1, v0], [u0, v0]], unit(np.cross(c[1] - c[0], c[3] - c[0])), sees, colour, self.things if sheet is None else sheet, 1, [[0, 1, 2], [0, 2, 3]])

    def cloth(self, corners, band, along, sees=0.95, colour=(1, 1, 1), top=0.0, foot=1.0):
        """Striped, from the lower left corner on. `along` is where in m its stripes begin and end there."""
        c, row = np.asarray(corners, float), list(STRIPES).index(band)
        v0, v1 = ((row * BAND + 4 + share * (BAND - 8)) / SIDE for share in (top, foot))
        a, b = (at / STRIPE_M + 1 for at in along)
        return shape(c, [[a, v1], [b, v1], [b, v0], [a, v0]], unit(np.cross(c[1] - c[0], c[3] - c[0])), sees, colour, self.things, 1, [[0, 1, 2], [0, 2, 3]])

    def tile(self, name):
        i = list(GOODS).index(name)
        return i % 8 * TILE, GOODS_AT + i // 8 * TILE, (i % 8 + 1) * TILE, GOODS_AT + (i // 8 + 1) * TILE

    def round(self, rings, sides, sheet, colour, wide=None, sees=0.75, turn=0.0, smooth=True, about=(0, 0)):
        """Turned about the vertical: `rings` has radius and height, from the foot up."""
        wide = wide or self.k.wide(sheet, 1.0)
        rings = np.asarray(rings, float)
        q = np.linspace(0, 2 * np.pi, sides + 1) + turn
        out_, n = np.column_stack([np.cos(q), np.sin(q)]), sides + 1
        long = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(rings, axis=0).T))])
        parts = []
        for i in range(len(rings) - 1):
            (r0, z0), (r1, z1) = rings[i], rings[i + 1]
            if np.hypot(r1 - r0, z1 - z0) < 1e-6:
                continue
            slope = unit(np.array([z1 - z0, r0 - r1]))
            around = max(1, round(2 * np.pi * max(r0, r1) / wide)) if sheet != self.things else 1
            place = np.concatenate([np.column_stack([r * out_ + about, np.full(n, z)]) for r, z in ((r0, z0), (r1, z1))])
            normal = np.tile(np.column_stack([out_ * slope[0], np.full(n, slope[1])]), (2, 1))
            uv = np.concatenate([np.column_stack([np.linspace(0, around, n), np.full(n, -at / wide)]) for at in long[i : i + 2]])
            uv[:, 1] -= np.floor(uv[:, 1].min())
            t = [[j, j + 1, n + j + 1] for j in range(sides) if r0 > 1e-6] + [[j, n + j + 1, n + j] for j in range(sides) if r1 > 1e-6]
            light = np.clip(sees + 0.22 * slope[1], 0.2, 1)
            parts.append(shape(place, np.clip(uv, 0, 15.9), normal, light, colour, sheet, 1, t))
        return parts

    def rod(self, a, b, thick, colour, sheet=None):
        """A thin one, with three sides."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        along = unit(b - a)
        side = unit(np.cross(along, (0, 0, 1.0) if abs(along[2]) < 0.9 else (1.0, 0, 0)))
        up = np.cross(side, along)
        ways = np.array([np.cos(q) * side + np.sin(q) * up for q in np.arange(3) * 2 * np.pi / 3 + 0.5])
        place = np.concatenate([a + ways * thick / 2, b + ways * thick / 2])
        uv = np.column_stack([np.tile([0, 0.03, 0.06], 2), np.repeat([0.0, min(15, np.linalg.norm(b - a))], 3)])
        return [shape(place, uv, np.tile(ways, (2, 1)), 0.7, colour, sheet or self.iron, 1, [w for i in range(3) for j in [(i + 1) % 3] for w in ([i, 3 + j, j], [i, 3 + i, 3 + j])])]

    def heap(self, x, y, z, name, high, level, tilt=0.0):
        """Goods in a crate or on a table: a bulge with their picture, and from near some whole ones on top. `tilt` is how much
        higher the far side is."""
        box = part_of(self.tile(name), 5)
        n = (5, 3, 2)[level] - 1
        g = np.linspace(0, 1, n + 1)
        u, v = np.meshgrid(g, g)
        bulge = (np.sin(np.pi * u) * np.sin(np.pi * v)) ** 0.5
        place = np.stack([x[0] + (x[1] - x[0]) * u, y[0] + (y[1] - y[0]) * v, z + tilt * v + high * (bulge if n > 1 else 0.6)], -1).reshape(-1, 3)
        rough = 0.010 * self.k.rng.standard_normal(len(place)) if level == 0 else 0
        place[:, 2] += rough
        lean = np.stack([-high * 1.6 * np.cos(np.pi * u) / (x[1] - x[0]), -high * 1.6 * np.cos(np.pi * v) / (y[1] - y[0]) - tilt / (y[1] - y[0]), np.ones_like(u)], -1).reshape(-1, 3)
        uv = np.stack([box[0] + (box[2] - box[0]) * u, box[3] + (box[1] - box[3]) * v], -1).reshape(-1, 2)
        t = [w for i in range(n) for j in range(n) for a in [i * (n + 1) + j] for w in ([a, a + 1, a + n + 2], [a, a + n + 2, a + n + 1])]
        parts = [shape(place, uv, unit(lean), 0.72, (1, 1, 1), self.things, 1, t)]
        r, long, colours = GOODS[name]
        if level == 0 and long < 1.4 and 6 < r < 12:
            for _ in range(9):
                s, w = self.k.rng.uniform(0.15, 0.85, 2)
                size = r * 0.0040
                top = z + tilt * w + high * (np.sin(np.pi * s) * np.sin(np.pi * w)) ** 0.5
                parts += self.ball((x[0] + (x[1] - x[0]) * s, y[0] + (y[1] - y[0]) * w, top + size * 0.55), size, np.array(colours[self.k.rng.integers(len(colours))]) / 0.2 * self.k.rng.uniform(0.8, 1.05))
        return parts

    def ball(self, at, r, colour):
        """Its upper part, with six sides, for an apple."""
        q = np.arange(6) * np.pi / 3
        way = np.concatenate([np.column_stack([c * np.cos(q + t), c * np.sin(q + t), np.full(6, h)]) for c, h, t in ((0.95, -0.30, 0.0), (0.75, 0.66, 0.5))] + [[[0, 0, 1.0]]])
        t = [w for i in range(6) for j in [(i + 1) % 6] for w in ([i, j, 6 + i], [j, 6 + j, 6 + i], [6 + i, 6 + j, 12])]
        return [shape(np.asarray(at) + way * r, np.full((13, 2), 0.5), unit(way), 0.65 + 0.25 * way[:, 2:3], np.minimum(colour, 5), self.k.surface("plastic_worn"), 1, t)]

    def crate(self, x, y, z, high, level, tilt=0.0):
        """Without its bottom, which nobody sees. From near it has gaps between its boards."""
        tone = np.array(self.k.colour("planks_raw")) * self.k.rng.uniform(0.85, 1.25)
        out, rows = [], 2 if level == 0 else 1
        for i in range(rows):
            a, b = z + high * (i + 0.06) / rows, z + high * (i + 0.90) / rows
            for p, q, far in (((x[0], y[0]), (x[1], y[0]), (0, 0)), ((x[1], y[0]), (x[1], y[1]), (0, 1)), ((x[1], y[1]), (x[0], y[1]), (1, 1)), ((x[0], y[1]), (x[0], y[0]), (1, 0)))[: 4 if level == 0 else 2]:
                ups = [tilt * f for f in far]
                out.append(self.face([(*p, a + ups[0]), (*q, a + ups[1]), (*q, b + ups[1]), (*p, b + ups[0])], self.wood, tone, 1.2, sees=0.7))
        return out

    def bunch(self, x, y, z, high, name, level, turn=0.0):
        """Two or three pictures of flowers that cross each other."""
        i = list(FLOWERS).index(name)
        box, out = (i % 4 * 256, i // 4 * 256, (i % 4 + 1) * 256, (i // 4 + 1) * 256), []
        for q in turn + np.arange(3 if level == 0 else 2) * np.pi / (3 if level == 0 else 2):
            way = np.array([np.cos(q), np.sin(q), 0]) * high * 0.5
            foot = np.array([x, y, z])
            c = [foot - way, foot + way, foot + way * 1.05 + (0, 0, high), foot - way * 1.05 + (0, 0, high)]
            # Once, since the game shows both sides: a second one in the same place would flicker.
            one, t = self.picture(c, box, sees=0.85, sheet=self.leaves)
            # Lit as a round bunch, and not as boards.
            one[:, 5:8] = unit(one[:, 5:8] * 0.35 + unit(one[:, :3] - foot - (0, 0, high * 0.35)))
            one[:, 13] = 0
            out.append((one, t))
        return out

    # ---- A market stall, 3.2 m wide and 2 m deep. Those who sell stand behind it.

    def stall(self, level, band, sells):
        """`sells` has the goods of its crates, from the left of the front row to the right of the back one."""
        w, d, eaves, ridge, over = 1.6, 1.0, 2.22, 2.84, 0.42
        pole, rng = self.k.colour("planks_grey", 1.05), self.k.rng
        out = []
        for x in (-w, w):
            for y in (-d, d):
                out += self.beam((x, y, -0.45), (x, y, eaves - 0.07), 0.065, self.old_wood, pole) if level < 2 else self.rod((x, y, -0.45), (x, y, eaves - 0.07), 0.085, pole, self.old_wood)
        # The roof: its cloth sags between the poles, and hangs down at the front and at the back.
        wide = w + 0.22
        steps = np.linspace(-wide, wide, (5, 3, 2)[level])
        low = eaves - (ridge - eaves) * over / d + 0.05
        for sign in (-1, 1):
            y0 = sign * (d + over)
            at = lambda x, t: (x, y0 * (1 - t), low + (ridge - low) * t - 0.05 * np.sin(np.pi * t) * (0.4 + 0.6 * abs(np.sin(x * np.pi / w))) * (level < 2))
            for a, b in zip(steps[:-1], steps[1:]):
                a, b = (a, b) if sign < 0 else (b, a)
                for t0, t1 in ((0, 0.5), (0.5, 1)) if level < 1 else ((0, 1),):
                    top = [at(a, t0), at(b, t0), at(b, t1), at(a, t1)]
                    out.append(self.cloth(top, band, (a, b), top=1 - t1, foot=1 - t0))
                    out.append(self.cloth([(x, y, z - 0.012) for x, y, z in (top[1], top[0], top[3], top[2])], band, (b, a), 0.60, (0.85, 0.82, 0.76), 1 - t1, 1 - t0))
            # What hangs down there ends in points, one for each stripe.
            half = STRIPE_M / PERIODS / 2
            if level == 0:
                edges = np.concatenate([[-wide], np.arange(np.ceil(-wide / half), np.floor(wide / half) + 1) * half, [wide]])
            else:
                edges = steps
            for a, b in zip(edges[:-1], edges[1:]):
                if b - a < 0.01:
                    continue
                a, b = (a, b) if sign < 0 else (b, a)
                z = low
                if level == 0:
                    c = np.array([(a, y0, z - 0.13), ((a + b) / 2, y0, z - 0.21), (b, y0, z - 0.13), (b, y0, z), (a, y0, z)], float)
                    row = list(STRIPES).index(band)
                    uv = np.column_stack([c[:, 0] / STRIPE_M + 1, (row * BAND + BAND - 6 + (c[:, 2] - z) * 60) / SIDE])
                    for back in (0, 1):
                        t = [[0, 1, 4], [1, 3, 4], [1, 2, 3]]
                        out.append(shape(c + (0, back * -sign * 0.004, 0), uv, (0, -sign if back else sign, 0), 0.7 if back else 0.85, (0.93, 0.93, 0.93), self.things, 1, [i[::-1] for i in t] if back else t))
                else:
                    out.append(self.cloth([(a, y0, z - 0.17), (b, y0, z - 0.17), (b, y0, z), (a, y0, z)], band, (a, b), 0.85, (0.93, 0.93, 0.93), 0.4, 0.9))
        # Both gables are closed by a piece of cloth.
        for sign in (-1, 1):
            x = sign * wide
            tri = [(x, -d - over, low), (x, d + over, low), (x, 0, ridge)]
            for inner in (False, True) if level < 2 else (False,):
                c = np.array(tri if (sign > 0) != inner else [tri[1], tri[0], tri[2]], float)
                row = list(STRIPES).index(band)
                uv = np.column_stack([c[:, 1] / STRIPE_M + 1, np.full(3, (row + 0.5) * BAND / SIDE)])
                out.append(shape(c, uv, (-sign if inner else sign, 0, 0), 0.60 if inner else 0.8, (0.80,) * 3 if inner else (0.92,) * 3, self.things, 1, [[0, 1, 2]]))
        if level == 0:
            for y in (-d, 0, d):
                z = (ridge if y == 0 else eaves) - 0.11
                out += self.beam((-w, y, z), (w, y, z), 0.05, self.old_wood, pole)
            for x in (-w, w):
                out += self.beam((x, -d, eaves - 0.11), (x, d, eaves - 0.11), 0.05, self.old_wood, pole)
        # The table: lower at the front, with cloth down to the ground, which is a little creased.
        front, back, z0, z1 = -d + 0.08, 0.32, 0.74, 0.92
        skirt = np.array(STRIPES[band]) * 0.55 + np.array(CREAM) * 0.12
        cloth, folds = self.k.surface("cloth"), np.linspace(-w + 0.05, w - 0.05, (13, 5, 2)[level])
        for i, (a, b) in enumerate(zip(folds[:-1], folds[1:])):
            crease = 0.03 * (level == 0)
            ya, yb = front - 0.02 - crease * (i % 2), front - 0.02 - crease * ((i + 1) % 2)
            out.append(self.face([(a, ya, -0.35), (b, yb, -0.35), (b, front - 0.02, z0 + 0.03), (a, front - 0.02, z0 + 0.03)], cloth, skirt / 0.2 * (1.0 - 0.10 * (i % 2)), 1.1, sees=np.array([[0.5], [0.5], [0.78], [0.78]])))
        for x, order in ((-w + 0.05, 1), (w - 0.05, 0)):
            side = [(x, front, -0.35), (x, back, -0.35), (x, back, z1), (x, front, z0)]
            out.append(self.face(side if order == 0 else [side[1], side[0], side[3], side[2]], cloth, skirt / 0.2 * 0.9, 1.1, sees=0.6))
        out.append(self.face([(-w + 0.05, front, z0), (w - 0.05, front, z0), (w - 0.05, back, z1), (-w + 0.05, back, z1)], self.wood, self.k.colour("planks_raw", 0.7), sees=0.55))
        if level < 2:
            out.append(self.face([(w - 0.05, back, 0.45), (-w + 0.05, back, 0.45), (-w + 0.05, back, z1), (w - 0.05, back, z1)], self.wood, self.k.colour("planks_raw", 0.6), sees=0.4))
        fall = (z1 - z0) / (back - front)
        if sells == "flowers":
            return together(out + self.flower_table(level, front, z0, w))
        if sells == "fish":
            box = self.picture([(-w + 0.08, front + 0.02, z0 + 0.05), (w - 0.08, front + 0.02, z0 + 0.05), (w - 0.08, back, z1 + 0.05), (-w + 0.08, back, z1 + 0.05)], ICE, sees=0.75)
            out.append(box)
            sells = ["herring", "plaice", "herring", "plaice", "herring", "herring", "plaice", "herring", "plaice", "plaice"]
        columns = len(sells) // 2
        step = (2 * w - 0.14) / columns
        fish = sells[0] in ("herring", "plaice")
        for i, name in enumerate(sells):
            x0 = -w + 0.07 + step * (i % columns) + 0.02
            y0 = front + 0.03 + 0.58 * (i // columns)
            z = z0 + (y0 - front) * fall
            x, y, tilt = (x0, x0 + step - 0.04), (y0, y0 + 0.54), 0.54 * fall + (0.05 if not fish else 0.0)
            deep = 0.0 if fish else 0.13
            if not fish and level < 2:
                out += self.crate(x, y, z, deep + 0.015, level, tilt)
            inner = 0.012 * (not fish)
            out += self.heap((x[0] + inner, x[1] - inner), (y[0] + inner, y[1] - inner), z + deep - (0.02 if not fish else -0.06), name, rng.uniform(0.05, 0.10) if not fish else 0.02, level, tilt)
            if level == 0 and i < columns:
                # The price, on a slate.
                m = (x[0] + x[1]) / 2
                out.append(self.picture([(m - 0.07, y[0] - 0.02, z + 0.04), (m + 0.07, y[0] - 0.02, z + 0.04), (m + 0.07, y[0] + 0.005, z + 0.10), (m - 0.07, y[0] + 0.005, z + 0.10)], PRICE, sees=0.8))
        if level < 2:
            # Behind the table more crates, and a scale and a roll of bags on it.
            out += self.box((-1.45, -0.55), (0.55, 0.92), (-0.3, 0.32), self.wood, self.k.colour("planks_raw", 0.9), 1.2)
            out += self.box((-1.30, -0.62), (0.58, 0.90), (0.32, 0.62), self.wood, self.k.colour("planks_raw", 1.05), 1.2)
            out += self.box((0.55, 0.85), (0.02, 0.30), (z1 - 0.02, z1 + 0.18), self.steel, self.k.colour("steel_grey"), 1.5)
        return together(out)

    def flower_table(self, level, front, z0, w):
        """Three steps with pails, and more of them on the ground before it."""
        out, names = [], [name for name in FLOWERS]
        grey, rng = self.k.colour("galvanised"), self.k.rng
        for row, (y, z) in enumerate(((front - 0.32, 0.0), (front + 0.24, z0 + 0.02), (front + 0.80, z0 + 0.22))):
            if row == 2 and level < 2:
                out += self.box((-w + 0.1, w - 0.1), (y - 0.2, y + 0.24), (z0 + 0.1, z), self.wood, self.k.colour("planks_raw", 0.8), 1.4)
            for i in range(count := (7, 7, 5)[level]):
                x = -w + 0.22 + (2 * w - 0.44) * i / (count - 1) + rng.uniform(-0.03, 0.03)
                if level < 2:
                    out += self.round([(0.10, z), (0.135, z + 0.27)], 8 if level == 0 else 5, self.steel, grey, sees=0.6, about=(x, y))
                out += self.bunch(x, y, z + (0.18 if level < 2 else 0.05), rng.uniform(0.46, 0.60) * (1 if level < 2 else 1.35), names[int(rng.integers(6))], level, rng.uniform(-0.3, 0.3))
        return out

    # ---- Cafés

    def parasol(self, level, colour, radius=1.45, high=2.55, base=True):
        """Eight pieces of cloth, whose edge hangs down a hand."""
        out, sides, drop = [], 8, 0.52 * radius / 1.45
        cloth, colour = self.k.surface("cloth"), np.asarray(colour, float) / 0.2
        q = np.arange(sides) * np.pi / 4 + np.pi / 8
        ring = np.column_stack([radius * np.cos(q), radius * np.sin(q), np.full(sides, high - drop)])
        tip = np.array([0, 0, high])
        for i in range(sides):
            a, b, tone = ring[i], ring[(i + 1) % sides], colour * (1.0 if i % 2 else 0.94)
            m = (a + b) / 2 + (0, 0, 0.045)
            for tri in ([a, m, tip], [m, b, tip]) if level == 0 else ([a, b, tip],):
                out.append(self.face(tri, cloth, tone, 1.1, sees=0.97))
                if level < 2:
                    out.append(self.face([p - (0, 0, 0.012) for p in tri[::-1]], cloth, tone * 0.85, 1.1, sees=0.62))
            c = [a - (0, 0, 0.17), b - (0, 0, 0.17), b, a]
            out.append(self.face(c, cloth, tone * 0.93, 1.1, sees=0.85))
            if level < 2:
                # 7 mm further in, or the two sides would flicker through each other.
                out.append(self.face([c[i] * (0.995, 0.995, 1) for i in (1, 0, 3, 2)], cloth, tone * 0.82, 1.1, sees=0.65))
            if level == 0:
                out += self.rod((0, 0, high - 0.62), (a + tip) / 2 - (0, 0, 0.03), 0.018, self.k.colour("planks_raw"), self.wood)
        if level == 2:
            c = ring[[7, 5, 3, 1]] - (0, 0, 0.02)
            out.append(self.face(c, cloth, colour * 0.75, 1.1, sees=0.6, normal=(0, 0, -1)))
        pole = self.k.colour("planks_raw", 1.1)
        out += self.round([(0.026, 0), (0.024, high + 0.07)], 6, self.wood, pole) if level < 2 else self.rod((0, 0, 0), (0, 0, high), 0.06, pole, self.wood)
        if base and level < 2:
            out += self.round([(0.29, -0.05), (0.29, 0.07), (0.05, 0.10)], 12 if level == 0 else 6, self.k.surface("concrete_clean"), self.k.colour("concrete_old"))
        return out

    def table(self, level, at=(0, 0)):
        iron, top = self.k.colour("steel_graphite"), self.k.colour("limestone")
        if level == 2:
            out = self.round([(0.36, 0.70), (0.36, 0.735), (0, 0.735)], 6, self.stone, top)[0:3] + self.rod((0, 0, 0), (0, 0, 0.7), 0.06, iron)
        else:
            sides = 16 if level == 0 else 8
            out = self.round([(0, 0.70), (0.36, 0.705), (0.365, 0.735), (0, 0.737)], sides, self.stone, top)
            out += self.round([(0.24, -0.06), (0.21, 0.03), (0.03, 0.06), (0.024, 0.70)], 10 if level == 0 else 5, self.iron, iron)
        if level == 0:
            # Cups on saucers, and a small vase.
            for q in (0.6, 2.9):
                x, y = 0.2 * np.cos(q), 0.2 * np.sin(q)
                out += [moved(one, (x, y, 0.737)) for one in self.round([(0.065, 0.004), (0.03, 0.008), (0.028, 0.012), (0.042, 0.065), (0.036, 0.055), (0, 0.05)], 8, self.k.surface("plastic_worn"), self.k.colour("plastic_white"))]
            out += self.bunch(0.02, -0.05, 0.75, 0.19, "daisies", 1)
        return [moved(one, (*at, 0)) for one in out]

    def chair(self, level, x, y, turn, colour):
        """Of iron, with laths. Who sits on it looks to -y before it is turned."""
        out, iron, lath = [], self.k.colour("steel_graphite"), np.asarray(self.k.colour(colour))
        s = 0.19
        if level == 0:
            for i in (-1, 1):
                out += self.rod((i * s, -s, -0.07), (i * s, -s + 0.03, 0.44), 0.022, iron) + self.rod((i * s, s + 0.05, -0.07), (i * s, s, 0.44), 0.022, iron) + self.rod((i * s, s, 0.44), (i * s, s + 0.08, 0.86), 0.022, iron)
                out += self.rod((i * s, -s, 0.43), (i * s, s, 0.43), 0.022, iron)
            for i in range(5):
                a = -s - 0.02 + 0.083 * i
                out += self.box((-0.21, 0.21), (a, a + 0.066), (0.445, 0.462), self.wood, lath, 1.2, sees=0.8)
            for z in (0.60, 0.70, 0.80):
                b = s + 0.08 * (z - 0.44) / 0.42 - 0.012
                out += self.box((-0.21, 0.21), (b - 0.008, b + 0.008), (z, z + 0.06), self.wood, lath, 1.2, sees=0.8)
        else:
            seat = [(-0.21, -0.21, 0.455), (0.21, -0.21, 0.455), (0.21, 0.21, 0.455), (-0.21, 0.21, 0.455)]
            out += [self.face(seat, self.wood, lath, 1.2, sees=0.75)]
            back = [(-0.21, 0.20, 0.56), (0.21, 0.20, 0.56), (0.21, 0.26, 0.86), (-0.21, 0.26, 0.86)]
            out += [self.face(back, self.wood, lath, 1.2, sees=0.8), self.face([back[1], back[0], back[3], back[2]], self.wood, lath, 1.2, sees=0.7)]
            for i, j in ((-1, -1), (1, -1), (1, 1), (-1, 1)) if level == 1 else ((-1, -1), (1, 1)):
                out += self.rod((i * s, j * s, -0.07), (i * s, j * s, 0.88 if j > 0 else 0.45), 0.03 if level == 1 else 0.045, iron)
        return [moved(one, (x, y, 0), turn) for one in out]

    def cafe(self, level, seats, wood, cloth=None):
        """A table with chairs, and a parasol through its middle if `cloth` is its colour. Chairs aren't quite in their places."""
        out = self.table(level)
        # `seats` in places/moewenkai/squares.py throws the same dice, to tell where people can sit.
        self.k.dice(2310 + seats)
        for i in range(seats):
            q, far = 2 * np.pi * i / seats + 0.5 + self.k.rng.normal(0, 0.12), self.k.rng.uniform(0.60, 0.74)
            # Its front, which is -y, looks to the table.
            out += self.chair(level, far * np.cos(q), far * np.sin(q), q - np.pi / 2 + self.k.rng.normal(0, 0.16), wood)
        if cloth is not None:
            out += self.parasol(level, cloth)
        return together(out)

    # ---- What was modelled, as from clay: parts that melt into each other

    def clay(self, parts, counts, sheet, colour, fine=0.03, smooth=6, size=1.0):
        """`parts` are balls along a line: from, to, and the radii there, with how flat they are across. For each of `counts` it gives
        the whole in so many triangles."""
        v, t, at = [], [], 0
        for a, b, r0, r1, *more in parts:
            a, b, flat = np.asarray(a, float), np.asarray(b, float), np.asarray(more[0] if more else (1, 1, 1), float)
            count = max(2, int(np.linalg.norm(b - a) / (min(r0, r1) * 0.35)) + 1)
            for s in np.linspace(0, 1, count):
                c, r = a + (b - a) * s, r0 + (r1 - r0) * s
                q, h = np.meshgrid(np.arange(12) * np.pi / 6, np.linspace(-1, 1, 7) * np.pi / 2)
                v.append(c + r * flat * np.stack([np.cos(q) * np.cos(h), np.sin(q) * np.cos(h), np.sin(h)], -1).reshape(-1, 3))
                for i in range(6):
                    for j in range(12):
                        p, o = at + i * 12 + j, at + i * 12 + (j + 1) % 12
                        t += [[p, o, o + 12], [p, o + 12, p + 12]]
                at += 84
        mesh = bpy.data.meshes.new("clay")
        mesh.from_pydata(np.concatenate(v).tolist(), [], t)
        thing = bpy.data.objects.new("clay", mesh)
        bpy.context.scene.collection.objects.link(thing)
        remesh = thing.modifiers.new("one", "REMESH")
        remesh.mode, remesh.voxel_size = "VOXEL", fine
        soft = thing.modifiers.new("soft", "SMOOTH")
        soft.factor, soft.iterations = 0.5, smooth
        fewer = thing.modifiers.new("fewer", "DECIMATE")
        out = []
        for count in counts:
            fewer.ratio = 1.0
            bpy.context.view_layer.update()
            get = lambda: bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
            whole = get()
            whole.calc_loop_triangles()
            fewer.ratio = min(1.0, count / len(whole.loop_triangles))
            bpy.context.view_layer.update()
            made = get()
            made.calc_loop_triangles()
            place = np.array([p.co[:] for p in made.vertices]) * size
            normal = np.array([p.normal[:] for p in made.vertices])
            tri = np.array([p.vertices[:] for p in made.loop_triangles])
            uv = np.column_stack([place[:, 0] + place[:, 1] * 0.7, -place[:, 2]]) / self.k.wide(sheet)
            # Rain has washed what looks up, and left what looks down dark.
            sees = np.clip(0.66 + 0.28 * normal[:, 2:3], 0.3, 0.98)
            out.append(shape(place, np.clip(uv - np.floor(uv.min(0)), 0, 15.9), normal, sees, colour, sheet, 1, tri))
        bpy.data.objects.remove(thing)
        return out

    def seal(self):
        """It sits up on a rock and looks to the side."""
        body = [((0.62, 0.10, 0.14), (0.25, 0.04, 0.25), 0.10, 0.27, (1, 1, 0.85)), ((0.25, 0.04, 0.27), (-0.12, 0, 0.40), 0.28, 0.32), ((-0.12, 0, 0.40), (-0.36, 0, 0.78), 0.32, 0.23),
                ((-0.36, 0, 0.78), (-0.42, 0, 1.06), 0.22, 0.155), ((-0.42, 0, 1.08), (-0.47, -0.02, 1.20), 0.16, 0.165), ((-0.50, -0.03, 1.21), (-0.66, -0.07, 1.23), 0.115, 0.075),
                # Its fore flippers prop it up, and the hind ones lie behind it.
                ((-0.26, -0.24, 0.42), (-0.44, -0.44, 0.10), 0.10, 0.055), ((-0.44, -0.44, 0.10), (-0.62, -0.52, 0.06), 0.075, 0.045, (1, 1, 0.5)), ((-0.26, 0.24, 0.42), (-0.40, 0.46, 0.10), 0.10, 0.055), ((-0.40, 0.46, 0.10), (-0.58, 0.54, 0.06), 0.075, 0.045, (1, 1, 0.5)),
                ((0.62, 0.10, 0.12), (0.90, 0.26, 0.16), 0.075, 0.10, (1, 1, 0.4)), ((0.62, 0.10, 0.12), (0.94, -0.02, 0.18), 0.075, 0.10, (1, 1, 0.4))]
        rock = [((-0.35, 0, -0.35), (0.40, 0.03, -0.35), 0.46, 0.40, (1, 1, 0.9)), ((0.1, -0.25, -0.5), (0.3, 0.3, -0.45), 0.42, 0.40), ((-0.5, 0.2, -0.55), (-0.45, -0.25, -0.5), 0.36, 0.34)]
        bronze = self.clay(body, (1500, 500, 130), self.metal, self.k.colour("copper", 0.75), 0.022, 5)
        stone = self.clay(rock, (420, 160, 50), self.stone, self.k.colour("granite", 0.85), 0.07, 2)
        return [together([a, b]) for a, b in zip(bronze, stone)]

    def pilot(self):
        """A man of the harbour in a long oilskin and a sou'wester, who holds a lantern and looks out to sea."""
        body = [((0.02, 0, 0.62), (0, 0, 1.15), 0.27, 0.20, (1, 0.82, 1)), ((0.04, 0.02, 0.22), (0.02, 0, 0.62), 0.30, 0.27, (1, 0.85, 1)), ((0, 0, 1.15), (0, 0.01, 1.42), 0.21, 0.19, (1.1, 0.78, 1)), ((-0.17, 0, 1.45), (0.17, 0, 1.45), 0.10, 0.10),
                # Boots
                ((-0.12, -0.02, 0.05), (-0.12, 0, 0.35), 0.095, 0.10), ((-0.12, -0.03, 0.05), (-0.13, -0.20, 0.045), 0.085, 0.065), ((0.13, 0, 0.05), (0.12, 0, 0.35), 0.095, 0.10), ((0.13, -0.01, 0.05), (0.16, -0.17, 0.045), 0.085, 0.065),
                # Head, beard and hat
                ((0, 0, 1.50), (0, -0.01, 1.60), 0.075, 0.075), ((0, -0.02, 1.68), (0, -0.02, 1.74), 0.105, 0.108), ((0, -0.09, 1.60), (0, -0.075, 1.65), 0.06, 0.075), ((0, -0.125, 1.70), (0, -0.13, 1.68), 0.022, 0.026),
                ((0, 0.00, 1.80), (0, 0.00, 1.86), 0.125, 0.09), ((0, 0.02, 1.785), (0, 0.05, 1.775), 0.20, 0.20, (0.95, 1.12, 0.13)), ((0, 0.12, 1.75), (0, 0.20, 1.68), 0.12, 0.09, (1.2, 0.7, 0.4)),
                # One arm hangs with the lantern, the other shades the eyes' way out: its hand is on the coat.
                ((0.22, 0, 1.42), (0.33, -0.04, 1.13), 0.085, 0.07), ((0.33, -0.04, 1.13), (0.36, -0.20, 0.92), 0.07, 0.052), ((0.36, -0.21, 0.90), (0.36, -0.23, 0.86), 0.05, 0.045),
                ((-0.22, 0, 1.42), (-0.33, -0.05, 1.15), 0.085, 0.072), ((-0.33, -0.05, 1.15), (-0.13, -0.24, 1.22), 0.07, 0.052), ((-0.11, -0.25, 1.23), (-0.05, -0.24, 1.25), 0.05, 0.04)]
        made = self.clay(body, (2600, 700, 170), self.metal, self.k.colour("copper", 0.75), 0.016, 3, 1.18)
        out = []
        for level, man in enumerate(made):
            green, lamp = self.k.colour("copper", 0.7), []
            for ring in ([[(0.06, 0.62), (0.07, 0.64), (0.06, 0.67), (0.052, 0.82), (0.065, 0.84), (0.02, 0.91), (0, 0.92)]] if level < 2 else [[(0.065, 0.62), (0.055, 0.85), (0, 0.92)]]):
                lamp += [moved(one, (0.425, -0.27, 0.05)) for one in self.round(ring, (10, 6, 4)[level], self.metal, green)]
            out.append(together([man, *lamp, *(self.rod((0.425, -0.27, 0.95), (0.425, -0.27, 1.04), 0.02, green, self.metal) if level < 2 else [])]))
        return out

    def statue(self):
        """The pilot on his plinth, about 4 m high."""
        out = []
        for level, man in enumerate(self.pilot()):
            stone, light, dark = self.stone, self.k.colour("limestone"), self.k.colour("granite", 0.9)
            granite = self.k.surface("stone_granite")
            parts = self.box((-1.25, 1.25), (-1.25, 1.25), (-0.4, 0.17), granite, dark) + self.box((-0.95, 0.95), (-0.95, 0.95), (0.17, 0.34), granite, dark)
            parts += self.box((-0.66, 0.66), (-0.66, 0.66), (0.34, 0.60), stone, np.array(light) * 0.92) + self.box((-0.54, 0.54), (-0.54, 0.54), (0.60, 1.62), stone, light)
            parts += self.box((-0.64, 0.64), (-0.64, 0.64), (1.62, 1.78), stone, light)
            if level == 0:
                parts += self.box((-0.60, 0.60), (-0.60, 0.60), (0.60, 0.68), stone, light) + self.box((-0.59, 0.59), (-0.59, 0.59), (1.54, 1.62), stone, light)
            if level < 2:
                parts += self.box((-0.33, 0.33), (-0.565, -0.54), (0.92, 1.34), self.metal, self.k.colour("copper_young", 0.8))
            out.append(together([*parts, moved(man, (0, 0, 1.76))]))
        return out

    def fountain(self):
        """A basin with eight sides, 5.6 m across, in its middle a bowl on a foot, and on that the seal. Water runs over the bowl's edge."""
        out, seals = [], self.seal()
        stone, granite = self.stone, self.k.surface("stone_granite")
        light, dark, eighth = self.k.colour("limestone"), self.k.colour("granite"), np.pi / 8
        for level in range(3):
            many = (24, 14, 8)[level]
            parts = self.round([(3.35, -0.4), (3.35, 0.15), (2.80, 0.15)], 8, granite, dark, turn=eighth)
            wall = [(2.80, 0.15), (2.80, 0.28), (2.68, 0.34), (2.68, 0.68), (2.84, 0.72), (2.84, 0.84), (2.42, 0.84), (2.42, 0.45)] if level < 2 else [(2.74, 0.15), (2.74, 0.70), (2.84, 0.74), (2.84, 0.84), (2.42, 0.84), (2.42, 0.45)]
            parts += self.round(wall, 8, stone, light, turn=eighth)
            # Wet stone inside, and the water.
            parts += self.water(2.45, 0.62, 8, eighth)
            parts += self.round([(0.62, 0.4), (0.62, 0.80), (0.40, 0.92), (0.30, 1.15), (0.34, 1.45), (0.60, 1.58)], many, stone, np.array(light) * 0.82)
            parts += self.round([(0.60, 1.58), (1.12, 1.74), (1.22, 1.90), (1.10, 1.90), (1.02, 1.80)] if level < 2 else [(0.60, 1.58), (1.22, 1.90), (1.02, 1.84)], many, stone, np.array(light) * 0.88)
            parts += self.water(1.06, 1.86, many)
            parts.append(moved(seals[level], (0, 0, 2.30), 0.0, 0.92))
            # Thin sheets of water, where the bowl has eight lips.
            for q in np.arange(8) * np.pi / 4:
                way, side = np.array([np.cos(q), np.sin(q)]), np.array([-np.sin(q), np.cos(q)])
                steps = [(1.22, 1.89, 0.034), (1.36, 1.72, 0.022), (1.46, 1.32, 0.014), (1.54, 0.62, 0.020)][:: 1 if level < 2 else 3]
                for (r0, z0, w0), (r1, z1, w1) in zip(steps[:-1], steps[1:]):
                    c = [(*(way * r1 - side * w1), z1), (*(way * r1 + side * w1), z1), (*(way * r0 + side * w0), z0), (*(way * r0 - side * w0), z0)]
                    for order in ((0, 1, 2, 3), (1, 0, 3, 2)):
                        parts.append(self.picture([c[i] for i in order], ICE, (0.72, 0.76, 0.78), 0.85))
            out.append(together(parts))
        return out

    def water(self, r, z, sides, turn=0.0):
        u0, v0, u1, v1 = part_of(WATER, 6)
        q = np.arange(sides) * 2 * np.pi / sides + turn
        ring = np.column_stack([np.cos(q), np.sin(q)])
        place = np.concatenate([[[0, 0, z]], np.column_stack([ring * r, np.full(sides, z)])])
        uv = np.concatenate([[[(u0 + u1) / 2, (v0 + v1) / 2]], np.column_stack([(u0 + u1) / 2 + ring[:, 0] * (u1 - u0) / 2, (v0 + v1) / 2 + ring[:, 1] * (v1 - v0) / 2])])
        return [shape(place, uv, (0, 0, 1), 0.9, (1, 1, 1), self.things, 1, [[0, 1 + i, 1 + (i + 1) % sides] for i in range(sides)])]

    # ---- The rest

    def column(self, level):
        """For posters, 3.7 m high, with a small green dome."""
        sides, wall, colour = (24, 14, 10)[level], self.k.surface("plaster_worn"), self.k.colour("paint_grey_green", 0.8)
        out = self.round([(0.78, -0.4), (0.78, 0.12), (0.72, 0.18), (0.70, 0.42), (0.62, 0.46)] if level < 2 else [(0.76, -0.2), (0.72, 0.44), (0.62, 0.46)], sides, self.k.surface("concrete_stained"), self.k.colour("concrete_old"))
        out += self.round([(0.62, 0.46), (0.62, 2.86)], sides, wall, colour, sees=0.72)
        roof = [(0.62, 2.86), (0.76, 2.92), (0.78, 3.02), (0.70, 3.06), (0.62, 3.22), (0.42, 3.40), (0.16, 3.50), (0.07, 3.56), (0.09, 3.66), (0, 3.74)] if level < 2 else [(0.62, 2.86), (0.78, 3.0), (0.60, 3.24), (0.12, 3.52), (0, 3.72)]
        out += self.round(roof, sides, self.metal, self.k.colour("copper", 0.95))
        # Two rows of posters, each round the column in a few steps. Some hang a little askew.
        self.k.dice(2320)
        w, h, r = POSTER[0], POSTER[1], 0.632
        for row, z in enumerate((0.56, 1.70)):
            for i in range(5):
                n, q0 = int((i + row * 3) % 6), i * 2 * np.pi / 5 + row * 0.55 + self.k.rng.normal(0, 0.04)
                span, tall, skew = 0.72 / r, 0.72 / w * h, self.k.rng.normal(0, 0.012)
                x0, y0 = 6 + n * (w + 22), POSTERS_AT + 2
                steps = np.linspace(0, 1, (6, 4, 3)[level])
                u0, v0, u1, v1 = part_of((x0, y0, x0 + w, y0 + h), 1)
                q = q0 + span * steps
                n_ = np.column_stack([np.cos(q), np.sin(q), np.zeros(len(q))])
                place = np.concatenate([n_ * r + np.column_stack([np.zeros((len(q), 2)), a + skew * steps]) for a in (z, z + tall)])
                uv = np.concatenate([np.column_stack([u0 + (u1 - u0) * steps, np.full(len(q), v)]) for v in (v1, v0)])
                m = len(q)
                out.append(shape(place, uv, np.tile(n_, (2, 1)), 0.8, (0.95, 0.95, 0.93), self.things, 1, [t for j in range(m - 1) for t in ([j, j + 1, m + j + 1], [j, m + j + 1, m + j])]))
        return together(out)

    def bunting(self, level, long, sag):
        """Pennants on a string between two posts, `long` m apart. The string's ends are at the height 0, so its place is up there."""
        out, count = [], max(2, round(long / (1.1, 2.2, 3.4)[level]))
        x = np.linspace(-long / 2, long / 2, count + 1)
        z = -sag * (1 - (2 * x / long) ** 2)
        low, high = ((at + s) / SIDE for at, s in zip(PENNANTS_AT, (0, -1)))
        tall = PENNANTS_M / SIDE * (PENNANTS_AT[1] - PENNANTS_AT[0]) * 0.8
        for i in range(count):
            # The wind lifts them a little, each stretch another way.
            lift = 0.10 * np.sin(i * 1.7)
            c = np.array([(x[i], lift, z[i] - tall), (x[i + 1], lift, z[i + 1] - tall), (x[i + 1], 0, z[i + 1]), (x[i], 0, z[i])])
            uv = np.array([[x[i], high], [x[i + 1], high], [x[i + 1], low], [x[i], low]])
            uv[:, 0] = (uv[:, 0] + long / 2) / PENNANTS_M
            for side in (0, 1):
                out.append(shape(c, uv, (0, 0.95 if side else -0.95, 0.3), 0.92, (1, 1, 1), self.leaves, 0, [[0, 2, 1], [0, 3, 2]] if side else [[0, 1, 2], [0, 2, 3]]))
        return together(out)

    def post(self, level):
        """For the bunting: a pole of 5.6 m in a foot of concrete."""
        pole = self.k.colour("wood_white", 0.62)
        if level == 2:
            return together(self.rod((0, 0, -0.2), (0, 0, 5.6), 0.10, pole, self.k.surface("planks_painted")))
        sides = 8 if level == 0 else 5
        out = self.round([(0.045, 0), (0.032, 5.55), (0.06, 5.58), (0.05, 5.66), (0, 5.70)], sides, self.k.surface("planks_painted"), pole)
        return together(out + self.round([(0.30, -0.2), (0.30, 0.16), (0.05, 0.20)], 8, self.k.surface("concrete_clean"), self.k.colour("concrete_old")))

    def crates(self, level):
        """Empty ones and full ones beside a stall."""
        self.k.dice(2330)
        out, names = [], ("potatoes", "cabbage", "carrots", "apples")
        for i, (x, y, high, turn) in enumerate(((-0.55, 0, 3, 0.05), (0.10, 0.06, 2, -0.12), (0.72, -0.02, 1, 0.2))):
            pile = []
            for j in range(high):
                tone = np.array(self.k.colour("planks_raw")) * self.k.rng.uniform(0.8, 1.2)
                pile += self.box((-0.28, 0.28), (-0.19, 0.19), (0.29 * j + 0.01, 0.29 * j + 0.27), self.wood, tone, 1.2, top=False) if level else [p for s in range(3) for p in self.box((-0.28, 0.28), (-0.19, 0.19), (0.29 * j + 0.01 + 0.09 * s, 0.29 * j + 0.085 + 0.09 * s), self.wood, tone, 1.2, top=False)]
            pile += self.heap((-0.27, 0.27), (-0.18, 0.18), 0.29 * high - 0.05, names[i], 0.06, level)
            out += [moved(one, (x, y, 0), turn) for one in pile]
        return together(out)

    def board(self, level):
        """A slate on two legs with what there is today."""
        out, frame = [], self.k.colour("varnish")
        for sign in (-1, 1):
            c = [(-0.30 * -sign, sign * 0.24, 0.06), (0.30 * -sign, sign * 0.24, 0.06), (0.30 * -sign, sign * 0.03, 1.02), (-0.30 * -sign, sign * 0.03, 1.02)]
            out.append(self.picture(c, SLATE, sees=0.8, inset=1))
            if level < 2:
                for x in (-0.31, 0.31):
                    out += self.beam((x, sign * 0.255, 0), (x, sign * 0.03, 1.06), 0.045, self.wood, frame)
                for z, y in ((0.07, 0.25), (1.04, 0.035)):
                    out += self.beam((-0.31, sign * y, z), (0.31, sign * y, z), 0.045, self.wood, frame)
        return together(out)


# What each stall sells, in two rows of crates.
STALLS = {
    "stall_fruit": ("red", ["apples", "oranges", "pears", "tomatoes", "berries", "lemons", "plums", "apples", "oranges", "pears"]),
    "stall_roots": ("green", ["potatoes", "carrots", "cucumbers", "tomatoes", "cabbage", "salad", "cabbage", "carrots", "salad", "potatoes"]),
    "stall_mixed": ("ochre", ["salad", "tomatoes", "apples", "cucumbers", "lemons", "carrots", "oranges", "plums", "cabbage", "potatoes"]),
    "stall_bread": ("grey", ["bread", "bread", "cheese", "bread", "cheese", "bread", "cheese", "bread"]),
    "stall_fish": ("blue", "fish"),
    "stall_flowers": ("green", "flowers"),
}
# Cloth of parasols: undyed, brick and sage, all faded.
CLOTHS = {"canvas": CREAM, "brick": (0.300, 0.150, 0.115), "sage": (0.215, 0.265, 0.215)}
STRINGS = {"bunting_9": (9.0, 0.55), "bunting_12": (12.0, 0.80), "bunting_16": (16.0, 1.15)}


def make(k):
    s = Squares(k)
    every = lambda what, *rest: [what(level, *rest) for level in range(3)]
    kinds = {}
    for number, (name, rest) in enumerate(STALLS.items()):
        three = []
        for level in range(3):
            k.dice(2340 + number)
            three.append(s.stall(level, *rest))
        kinds[name] = three
    for name, cloth in CLOTHS.items():
        kinds["cafe_" + name] = every(s.cafe, 4, {"canvas": "wood_green", "brick": "varnish", "sage": "planks_raw"}[name], cloth)
    kinds["cafe_two"], kinds["cafe_three"] = every(s.cafe, 2, "wood_green"), every(s.cafe, 3, "varnish")
    kinds["fountain"], kinds["statue"] = s.fountain(), s.statue()
    kinds["column"], kinds["post"], kinds["crates"], kinds["board"] = every(s.column), every(s.post), every(s.crates), every(s.board)
    for name, rest in STRINGS.items():
        kinds[name] = every(s.bunting, *rest)
    return kinds
