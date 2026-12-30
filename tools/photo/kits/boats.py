"""Boats for the Möwenkai: fishing cutter, yacht, two-masted ship, tug, pilot boat, rowing boat, inflatable, and a floating jetty.

The bow looks to +x, port is +y, and z 0 is the water. All hulls are curved surfaces between a stern and a stem: see `Hull`.
Lines to the quay are shapes of their own, from 0 to 1 m along x, which the places stretch.
"""
import bpy
import numpy as np

from lib.files import SIDE
from lib.shapes import shape, together, unit

UP = np.array([0, 0, 1.0])

# ---- The one sheet of our own: names, rust that runs down, and weed's ragged edge

NAMES = ("WINDSBRAUT", "NEBELKRÄHE", "STURMMÖWE", "DÜNENKIND", "SANDDORN", "PLATTFISCH", "DICKSCHÄDEL", "LOTSE 2", "LEICHTSINN", "FLAUTE", "MÖWENKAI", "MK 14", "MK 27", "MK 31")
ROW = 56  # pixels of a name


def box_of(name):
    """Of a name on the sheet: left, top, right, bottom."""
    i = NAMES.index(name)
    return 512 * (i % 2), ROW * (i // 2), 512 * (i % 2) + 512, ROW * (i // 2) + ROW


def lettered(name, wide, high):
    """How much of each pixel a line of text covers, as large as it fits."""
    curve = bpy.data.curves.new("name", "FONT")
    curve.body, curve.resolution_u, curve.offset = name, 3, 0.008
    thing = bpy.data.objects.new("name", curve)
    bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    mesh.calc_loop_triangles()
    v = np.array([vertex.co[:2] for vertex in mesh.vertices])
    t = np.array([triangle.vertices[:] for triangle in mesh.loop_triangles])
    bpy.data.objects.remove(thing)
    low, high_ = v.min(0), v.max(0)
    fine = 4
    size = (np.array([wide, high]) - 8) * fine
    # Pressed into the whole box. What puts it on a hull knows how wide it is meant to be.
    v = (v - low) / (high_ - low) * size + 4 * fine
    v[:, 1] = high * fine - v[:, 1]
    hit = np.zeros((high * fine, wide * fine), bool)
    for tri in v[t]:
        (x0, y0), (x1, y1) = np.floor(tri.min(0)).astype(int), np.ceil(tri.max(0)).astype(int) + 1
        y, x = np.mgrid[y0:y1, x0:x1] + 0.5
        side = [(b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]) for a, b in zip(tri, np.roll(tri, -1, 0))]
        hit[y0:y1, x0:x1] |= (np.all([s >= 0 for s in side], 0) | np.all([s <= 0 for s in side], 0))[: hit.shape[0] - y0, : hit.shape[1] - x0]
    NAMES_WIDE[name] = (high_ - low)[0] / (high_ - low)[1]
    return hit.reshape(high, fine, wide, fine).mean((1, 3))


NAMES_WIDE = {}  # how many times as wide as high each one is
RUST = [(256 * i, 512, 256 * i + 256, 1024) for i in range(4)]


def smooth_noise(rng, high, wide, sy, sx):
    """From 0 to 1, in bumps of so many pixels."""
    rows, columns = int(high / sy) + 2, int(wide / sx) + 2
    raw = rng.uniform(0, 1, (rows, columns))
    y, x = np.arange(high) / sy, np.arange(wide) / sx
    iy, ix = y.astype(int), x.astype(int)
    ty, tx = (np.minimum(1, y - iy))[:, None], (x - ix)[None]
    ty, tx = ty * ty * (3 - 2 * ty), tx * tx * (3 - 2 * tx)
    return (raw[iy][:, ix] * (1 - tx) + raw[iy][:, ix + 1] * tx) * (1 - ty) + (raw[iy + 1][:, ix] * (1 - tx) + raw[iy + 1][:, ix + 1] * tx) * ty


def marks_sheet(rng):
    """A fifth as bright everywhere, so that a corner's colour is what one sees. Alpha is where paint or rust is."""
    light, alpha = np.full((SIDE, SIDE), 0.2), np.zeros((SIDE, SIDE))
    for name in NAMES:
        x0, y0, x1, y1 = box_of(name)
        worn = smooth_noise(rng, ROW, 512, 7, 9) * 0.6 + smooth_noise(rng, ROW, 512, 3, 3) * 0.4
        alpha[y0:y1, x0:x1] = lettered(name, 512, ROW) * (worn > 0.20)
    for x0, y0, x1, y1 in RUST:
        high, wide = y1 - y0, x1 - x0
        down, across = np.linspace(0, 1, high)[:, None], np.linspace(-1, 1, wide)[None]
        # Thin threads of different lengths, close together below where the rust comes from.
        long = smooth_noise(rng, high, wide, 330, 8) * 0.6 + smooth_noise(rng, high, wide, 45, 4) * 0.4
        much = long * 2.0 - 0.86 - down * 0.70 - 0.45 * np.abs(across) ** 2 + 0.40 * np.exp(-((down / 0.05) ** 2)) * (1 - across**2)
        alpha[y0:y1, x0:x1] = np.clip(0.5 + much * 4, 0, 1) * (np.abs(across) < 0.97) * (down < 0.985)
        light[y0:y1, x0:x1] = 0.2 * (0.6 + 0.8 * smooth_noise(rng, high, wide, 25, 6))
    code = lambda x: np.where(x <= 0.0031308, 12.92 * x, 1.055 * np.maximum(x, 1e-9) ** (1 / 2.4) - 0.055)
    return np.repeat(code(light)[..., None], 3, -1), alpha[..., None]


# ---- Shapes

def curve(points, at):
    """A smooth line through (at, value)."""
    x, y = np.asarray(points, float).T
    slope = np.gradient(y, x)
    flat = np.diff(y) / np.diff(x)
    for i in range(1, len(x) - 1):
        if flat[i - 1] * flat[i] <= 0:
            slope[i] = 0
    at = np.clip(at, x[0], x[-1])
    i = np.clip(np.searchsorted(x, at, "right") - 1, 0, len(x) - 2)
    h = x[i + 1] - x[i]
    t = (at - x[i]) / h
    return (1 + 2 * t) * (1 - t) ** 2 * y[i] + t * (1 - t) ** 2 * h * slope[i] + t * t * (3 - 2 * t) * y[i + 1] + t * t * (t - 1) * h * slope[i + 1]


class Hull:
    """Between a stern and a stem. `along` goes from 0 to 1, and `up` from -1, half a metre below the water, over 0 to 1 at the rail.

    `water` and `deck` are half the width there, `rail` the height of the rail, each by points (along, value). `stern` and `stem` are x at
    the water and at the rail. `flare` says how hollow the sides are: 1 is straight, less is full."""

    def __init__(self, stern, stem, water, deck, rail, flare=((0, 0.6), (0.6, 0.6), (1, 1.5)), is_round=False):
        self.stern, self.stem, self.water, self.deck, self.rail, self.flare, self.is_round = stern, stem, water, deck, rail, flare, is_round

    def high(self, along):
        return curve(self.rail, along)

    def at(self, along, up=None, z=None, out=0.0, side=1.0):
        along = np.asarray(along, float)
        high = self.high(along)
        z = np.where(np.asarray(up) < 0, 0.5 * np.asarray(up, float), up * high) if z is None else np.asarray(z, float)
        share = np.clip(z / high, 0, 1.2)
        below = np.clip(-z / 0.5, 0, 1.5)
        back = self.stern[0] + (self.stern[1] - self.stern[0]) * share + 0.8 * below
        ahead = self.stem[0] + (self.stem[1] - self.stem[0]) * share**1.25 - 0.7 * below**1.3
        wide, top = curve(self.water, along), curve(self.deck, along)
        y = wide + (top - wide) * np.maximum(share, 1e-6) ** curve(self.flare, along) - 0.28 * wide * below**1.6
        y = np.maximum(y, 0) + out
        x, y, z = np.broadcast_arrays(back + (ahead - back) * along, y * side, z)
        return np.stack([x, y, z], -1)


class Boat:
    """Parts of one boat. `level` is 0 from near, 1 from further away and 2 from afar."""

    def __init__(self, kit, level):
        self.kit, self.k, self.level, self.parts = kit, kit.k, level, []

    def pick(self, *of_each):
        return of_each[min(self.level, len(of_each) - 1)]

    def grid(self, p, paint, times=1.0, inner=None, both=False, across=False, sees=0.85, uv=None, leaf=False, tint=None, flip=False):
        """A curved face through (n, m, 3) places. `paint` is a surface and a colour. It looks away from `inner`, one place or one for each.
        `across` turns the sheet by a quarter, for planks that lie along the first way."""
        p = np.asarray(p, float)
        n, m = p.shape[:2]
        du, dv = np.gradient(p, axis=0), np.gradient(p, axis=1)
        normal = np.cross(du, dv)
        gone = np.linalg.norm(normal, axis=-1) < 1e-9
        normal = unit(normal)
        if gone.any() and not gone.all():
            normal[gone] = unit(normal[~gone].mean(0))
        turn = flip if inner is None else (normal * (p - np.asarray(inner, float))).sum() < 0
        if turn:
            normal = -normal
        sheet, colour = paint
        colour = np.array(self.k.colour(colour) if isinstance(colour, str) else colour) * times
        sheet = self.k.surface(sheet) if isinstance(sheet, str) else sheet
        if uv is None:
            wide = self.k.wide(sheet)
            a = np.concatenate([np.zeros((1, m)), np.cumsum(np.linalg.norm(np.diff(p, axis=0), axis=-1), 0)]).mean(1)[:, None] / wide
            b = np.concatenate([np.zeros((n, 1)), np.cumsum(np.linalg.norm(np.diff(p, axis=1), axis=-1), 1)], 1).mean(0)[None] / wide
            shift = self.k.rng.uniform(0, 1, 2)
            a, b = np.broadcast_arrays(a + shift[0], b + shift[1])
            uv = np.stack([b, a] if across else [a, b], -1)
        i, j = np.meshgrid(np.arange(n - 1), np.arange(m - 1), indexing="ij")
        a, b, c, d = (((i + x) * m + j + y).ravel() for x, y in ((0, 0), (1, 0), (1, 1), (0, 1)))
        t = np.concatenate([np.column_stack([a, b, c]), np.column_stack([a, c, d])])
        flat = p.reshape(-1, 3)
        size = np.linalg.norm(np.cross(flat[t[:, 1]] - flat[t[:, 0]], flat[t[:, 2]] - flat[t[:, 0]]), axis=1)
        t = t[size > 1e-7]
        if turn:
            t = t[:, ::-1]
        paint = np.broadcast_to(colour, (n * m, 3)) if tint is None else colour * np.asarray(tint).reshape(-1, 1)
        sees = np.broadcast_to(sees, (n, m)).reshape(-1, 1)
        self.parts.append(shape(flat, np.clip(np.asarray(uv).reshape(-1, 2), 0, 15.9), normal.reshape(-1, 3), sees, paint, sheet, 0 if leaf else 1, t))
        if both:
            c, t = self.parts[-1]
            c = c.copy()
            c[:, 5:8] *= -1
            c[:, 8] *= 0.85
            self.parts.append((c, t[:, ::-1]))

    def quad(self, corners, paint, times=1.0, n=1, m=1, **more):
        """Four corners, counterclockwise as seen from outside, in n by m parts."""
        a, b, c, d = (np.asarray(x, float) for x in corners)
        s, t = np.linspace(0, 1, n + 1)[:, None, None], np.linspace(0, 1, m + 1)[None, :, None]
        self.grid(a * (1 - s) * (1 - t) + b * s * (1 - t) + c * s * t + d * (1 - s) * t, paint, times, **more)

    def tube(self, points, radius, paint, times=1.0, sides=6, ends=True, sees=0.85, across=False):
        """Round, along points."""
        p = np.asarray(points, float)
        way = unit(np.gradient(p, axis=0))
        first = np.cross(way, UP if np.abs(way[:, 2]).max() < 0.93 else (0.31, 0.95, 0.0))
        side = unit(first)
        up = np.cross(side, way)
        q = np.linspace(0, 2 * np.pi, sides + 1)
        r = np.broadcast_to(radius, len(p))[:, None, None]
        ring = p[:, None] + r * (np.cos(q)[None, :, None] * side[:, None] + np.sin(q)[None, :, None] * up[:, None])
        self.grid(ring, paint, times, inner=p[:, None], sees=sees, across=across)
        if ends and self.level < 2:
            for one, at, sign in ((ring[0], p[0], -1), (ring[-1], p[-1], 1)):
                self.grid(np.stack([one, np.broadcast_to(at, one.shape)]), paint, times, inner=at - sign * way[0 if sign < 0 else -1] * 0.1, sees=sees)

    def rod(self, a, b, radius, paint, times=1.0, sides=None, **more):
        """Straight. Ropes and rails have three sides."""
        sides = sides or (3 if np.max(radius) < 0.03 else self.pick(7, 5, 4))
        self.tube([a, b], np.broadcast_to(radius, 2), paint, times, sides, **more)

    def rope(self, a, b, thick=0.012, colour="iron", sag=0.0):
        """A wire or a line. From afar it is thicker, or else it would flicker."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        s = np.linspace(0, 1, self.pick(9, 6, 4) if sag else 2)[:, None]
        p = a + (b - a) * s
        p[:, 2] -= sag * 4 * (s * (1 - s))[:, 0]
        self.tube(p, max(thick, self.pick(0.0, 0.011, 0.019)), ("cloth" if colour.startswith("rope") else "steel_painted", colour), 1.0, 3, ends=False)

    def block(self, x, y, z, paint, times=1.0, round_=0.0, sees=0.8, top=None, across=False):
        """A box. `top` pulls its upper face in at x and y."""
        tx, ty = top or (0, 0)
        low = [(x[0], y[0]), (x[1], y[0]), (x[1], y[1]), (x[0], y[1])]
        high = [(x[0] + tx, y[0] + ty), (x[1] - tx, y[0] + ty), (x[1] - tx, y[1] - ty), (x[0] + tx, y[1] - ty)]
        for i in range(4):
            j = (i + 1) % 4
            self.quad([(*low[i], z[0]), (*low[j], z[0]), (*high[j], z[1]), (*high[i], z[1])], paint, times, sees=np.array([[sees * 0.75, sees]] * 2), across=across)
        self.quad([(*c, z[1]) for c in high], paint, times, sees=min(1, sees + 0.12), across=across)
        if z[0] > 1.2 and self.level < 2:
            self.quad([(*c, z[0]) for c in low[::-1]], paint, times * 0.9, sees=0.35)

    # ---- What every boat has

    def grime(self, p, seed, strength=0.16):
        """Large stains that don't repeat, and dirt near the water, as a factor for the paint at each place."""
        p = np.asarray(p)
        q = lambda a, b, c: np.sin(a * p[..., 0] + b * p[..., 2] + c + seed) * np.sin(0.63 * a * p[..., 0] - 1.7 * b * p[..., 2] + 2.1 * c + 1.7 * seed)
        spots = 0.55 * q(1.3, 0.8, 0.3) + 0.45 * q(3.1, 0.35, 1.9) + 0.35 * q(7.3, 0.2, 0.7)
        return (1 + strength * spots) * (1 - 0.30 * np.exp(-np.maximum(p[..., 2], 0) / 0.30))

    def columns(self, hull):
        """Where a hull has corners along it, closer together near the bow, where it bends most. Its inside has the same."""
        s = np.linspace(0, 1, self.pick(30, 18, 11))
        s = s + 0.10 * np.sin(np.pi * s)
        return np.concatenate([[0, 0.012, 0.03, 0.055], s[s > 0.075]]) if hull.is_round else s

    def sides_of(self, hull, paint, seed=0, strakes=0, stripe=None, below="steel_oxide", planked=False, weed=0.12, boot=0.26, top=None):
        """The outside down to below the water. `strakes` overlap like planks of a rowing boat, `stripe` is the paint just above the
        water, and `top` the paint of the uppermost part and where it begins, as a share of the height."""
        s = self.columns(hull)
        columns, first = len(s), boot if stripe else 0.0
        for side in (1.0, -1.0):
            def strip(low, high, rows, what, times=1.0, out=(0, 0), across=False, sees=0.85, uneven=None):
                z = np.linspace(low, high, rows) if np.ndim(low) == 0 and np.ndim(high) == 0 else np.linspace(0, 1, rows)[:, None] * (np.asarray(high) - low) + low
                z = np.broadcast_to(z[:, None] if np.ndim(z) == 1 else z, (rows, columns)).T
                p = hull.at(s[:, None], z=z, out=np.linspace(*out, rows)[None], side=side)
                middle = p * (1, 0, 1) + (0, 0, 0)
                self.grid(p, what, times, inner=middle, across=across, sees=sees, tint=self.grime(p, seed + side))
            strip(-0.5, 0.0, 2, ("hull_paint", below), 0.55, sees=0.5)
            if stripe:
                strip(0.0, boot, 2, ("hull_paint", stripe), 0.9)
            high = hull.high(s)
            sheet = "planks_painted" if planked else "hull_paint"
            if strakes:
                edges = np.linspace(0, 1, strakes + 1)
                for a, b in zip(edges[:-1], edges[1:]):
                    low, up = first + (high - first) * a, first + (high - first) * b
                    # The lower edge of each plank lies over the one below it.
                    strip(low, up, 2, (sheet, paint), 0.93 + 0.14 * ((a * 7.3 + seed) % 1), out=(0.022, 0.002), across=True)
                    if self.level == 0:
                        p = np.stack([hull.at(s, z=low + 0.001, out=0.0, side=side), hull.at(s, z=low, out=0.022, side=side)], 1)
                        self.grid(p, (sheet, paint), 0.35, inner=p + UP, sees=0.25)
            elif top:
                strip(np.full(columns, first), high * top[1], self.pick(6, 4, 3), (sheet, paint), across=planked)
                strip(high * top[1], high, self.pick(3, 2, 2), (sheet, top[0]), across=planked)
            else:
                strip(np.full(columns, first), high, self.pick(8, 5, 4), (sheet, paint), across=planked)
            if weed:
                # Weed along the water, with an edge that nobody drew with a ruler.
                n = self.pick(120, 50, 16)
                along = np.linspace(0, 1, n)
                edge = weed * (0.35 + 0.35 * self.k.rng.uniform(0, 1, n) + 0.3 * (1 + np.sin(along * 23 + seed)) / 2 + 0.25 * np.sin(along * 61 + seed) ** 2)
                p = np.stack([hull.at(along, z=np.full(n, z) if np.ndim(z) == 0 else z, out=0.012, side=side) for z in (-0.12, edge)], 1)
                self.grid(p, ("weed", "algae"), inner=p * (1, 0, 1), sees=0.7, times=1.1)

    def transom(self, hull, paint, seed=0, bulge=0.12, stripe=None, boot=0.26, across=False):
        """The flat stern, a little rounded."""
        high = hull.high(0.0)
        for low, up, what, times in ([(-0.5, 0.0, ("hull_paint", "steel_oxide"), 0.55)] + ([(0, boot, ("hull_paint", stripe), 0.9)] if stripe else []) + [(boot if stripe else 0, high, paint, 1)]):
            z = np.linspace(low, up, self.pick(5, 3, 3))
            edge = hull.at(np.zeros(len(z)), z=z)
            y = np.linspace(-1, 1, self.pick(9, 5, 5))
            p = np.stack([np.broadcast_to(edge[:, :1], (len(z), len(y))) - bulge * (1 - y**2), edge[:, 1:2] * y, np.broadcast_to(z[:, None], (len(z), len(y)))], -1)
            self.grid(p, what, times, inner=p + (1, 0, 0), tint=self.grime(p, seed), across=across)

    def rail(self, hull, paint, wide=0.12, high=0.06, times=1.0, inset=0.04, lift=0.0, up=1.0):
        """A plank or a bar all round, on the top of the sides or at a share `up` of their height."""
        s = self.columns(hull)
        for side in (1.0, -1.0):
            p = hull.at(s, up=np.full(len(s), up)) + (0, 0, lift)
            y = np.maximum(p[:, 1] - inset, 0)
            section = [(-wide / 2, 0), (wide / 2, 0), (wide / 2, high), (-wide / 2, high), (-wide / 2, 0)]
            ring = np.stack([np.stack([p[:, 0], np.maximum(y + a, 0) * side, p[:, 2] + b], -1) for a, b in section], 1)
            middle = np.stack([p[:, 0], y * side, p[:, 2] + high / 2], -1)[:, None]
            for i in range(1 if self.level == 2 else 0, 4):
                face = ring[:, i : i + 2]
                self.grid(face, paint, times, inner=middle, across=True)

    def deck(self, hull, below, paint, times=1.0, inside=None, camber=0.05, thick=0.08, first=0.0):
        """The deck, so far below the rail, and the inside of the sides above it."""
        s = self.columns(hull)
        s = np.concatenate([[first], s[s > first + 0.01]]) if first else s
        edge = hull.at(s, up=np.ones(len(s)))
        level = edge[:, 2] - below
        inner = np.maximum(hull.at(s, z=level)[:, 1] - thick, 0.005)
        y = np.linspace(-1, 1, self.pick(5, 3, 3))
        p = np.stack([np.broadcast_to(hull.at(s, z=level)[:, :1], (len(s), len(y))), inner[:, None] * y, level[:, None] + camber * (1 - y**2)], -1)
        near = np.minimum(1, 0.62 + 0.3 * (1 - np.abs(y)))[None]
        self.grid(p, paint, times, inner=p - UP, across=True, sees=np.broadcast_to(near, p.shape[:2]), tint=self.grime(p + (0, 0, 9), 3.0, 0.10))
        if below > 0.1:
            share = np.linspace(0, 1, self.pick(4, 3, 2))
            for side in (1.0, -1.0):
                p = hull.at(s[:, None], z=level[:, None] + below * share, out=-thick, side=side)
                p[..., 1] = side * np.maximum(p[..., 1] * side, 0.004)
                self.grid(p, inside or paint, inner=p + (0, side, 0), sees=np.broadcast_to(0.45 + 0.35 * share, p.shape[:2]), across=True)
        return s, level

    def on_hull(self, hull, box, side, along, z, colour, times=1.0, n=9, m=3):
        """A picture of our own sheet on the outside, from `along` to `along` and from its foot `z[0]` to `z[1]`. Letters always run the right way."""
        a, b = sorted(along)
        s = np.linspace(b, a, n) if side > 0 else np.linspace(a, b, n)
        zz = np.linspace(z[0], z[1], m)
        p = hull.at(s[:, None], z=np.broadcast_to(zz, (n, m)), out=0.035, side=side)
        self.grid(p, (self.kit.marks, colour), times, inner=p * (1, 0, 1), uv=uv_in(box, n, m))

    def name(self, hull, name, along, z, high, colour="steel_white"):
        """On both bows: `along` is where it begins ahead."""
        length = abs(hull.stem[0] - hull.stern[0])
        wide = NAMES_WIDE[name] * high / length
        for side in (1.0, -1.0):
            self.on_hull(hull, box_of(name), side, (along - wide, along), (z, z + high), colour)

    def name_astern(self, hull, names, z, high, colour="steel_white", bulge=0.12):
        for i, name in enumerate(names):
            half = NAMES_WIDE[name] * high / 2
            y = np.linspace(half, -half, 5)
            foot = z - i * high * 1.5
            zz = np.array([foot, foot + high])
            edge = hull.at(np.zeros(2), z=zz)
            p = np.stack([edge[None, :, 0] - bulge * (1 - (y[:, None] / edge[None, :, 1]) ** 2) - 0.02, np.broadcast_to(y[:, None], (5, 2)), np.broadcast_to(zz, (5, 2))], -1)
            self.grid(p, (self.kit.marks, colour), inner=p + (1, 0, 0), uv=uv_in(box_of(name), 5, 2))

    def rust(self, hull, places, times=1.0):
        """Runs down from a place on the side: along, top, how wide, how long."""
        for i, (side, along, z, wide, long) in enumerate(places):
            length = abs(hull.stem[0] - hull.stern[0])
            self.on_hull(hull, RUST[i % 4], side, (along - wide / length / 2, along + wide / length / 2), (z - long, z), "rust_fresh", 0.62 * times, 3, 4)
            if self.level < 2:
                # What it runs from: a slot for water, or the seam of a pipe.
                s = np.array([along - 0.32 * wide / length, along + 0.32 * wide / length])
                p = hull.at(s[:, None], z=np.array([[z - 0.02, z + 0.05]] * 2), out=0.04, side=side)
                self.grid(p, ("steel_painted", "iron"), 0.5, inner=p * (1, 0, 1), sees=0.3)

    def panes(self, corners, places, frame=("steel_painted", "steel_white"), lift=0.012, edge=0.05, slope=0.0):
        """Windows in a flat wall: `corners` counterclockwise from outside, from its lower left one, and each window as shares from the
        left and from below."""
        a, b, c, d = (np.asarray(x, float) for x in corners)
        n = unit(np.cross(b - a, d - a))
        at = lambda u, v: a * (1 - u) * (1 - v) + b * u * (1 - v) + c * u * v + d * (1 - u) * v
        wide, high = np.linalg.norm(b - a), np.linalg.norm(d - a)
        for u0, v0, u1, v1 in places:
            if self.level < 2:
                eu, ev = edge / wide, edge / high
                self.quad([at(u0 - eu, v0 - ev) + n * lift, at(u1 + eu, v0 - ev) + n * lift, at(u1 + eu, v1 + ev) + n * lift, at(u0 - eu, v1 + ev) + n * lift], frame)
            self.quad([at(u0, v0) + n * lift * 2, at(u1, v0) + n * lift * 2, at(u1, v1) + n * lift * 2, at(u0, v1) + n * lift * 2], ("glass", "glass"), sees=0.95)

    def wall(self, corners, paint, times=1.0):
        """With large stains, darker at its foot, and dirt below the roof."""
        a, b, c, d = (np.asarray(x, float) for x in corners)
        n, m = self.pick((8, 5), (5, 4), (2, 3))
        u, v = np.linspace(0, 1, n)[:, None, None], np.linspace(0, 1, m)[None, :, None]
        p = a * (1 - u) * (1 - v) + b * u * (1 - v) + c * u * v + d * (1 - u) * v
        along = p @ (1.0, 1.7, 0.0)
        streaks = 1 + 0.10 * np.sin(along * 5.1 + 1) * np.sin(along * 2.3) - 0.10 * v[..., 0] ** 4 - 0.22 * (1 - v[..., 0]) ** 5
        self.grid(p, paint, times, flip=False, sees=np.broadcast_to(0.5 + 0.38 * np.sqrt(v[..., 0]), (n, m)), tint=streaks * self.grime(p + (0, 0, 5), 1.3, 0.05))

    def cabin(self, x, half, z, paint, lean=(0.0, 0.0), inward=0.08, windows=(), roof=None, over=0.12, thick=0.07, camber=0.06, times=1.0, frame=("steel_painted", "steel_white"), roof_times=1.0):
        """A house on deck: `lean` moves the top of the back and of the front, `windows` has rows of (wall, places), where a wall is
        "front", "back" or "side"."""
        (x0, x1), (z0, z1) = x, z
        t0, t1, top = x0 + lean[0], x1 + lean[1], half - inward
        walls = {"front": [(x1, -half, z0), (x1, half, z0), (t1, top, z1), (t1, -top, z1)], "back": [(x0, half, z0), (x0, -half, z0), (t0, -top, z1), (t0, top, z1)],
                 "port": [(x1, half, z0), (x0, half, z0), (t0, top, z1), (t1, top, z1)], "starboard": [(x0, -half, z0), (x1, -half, z0), (t1, -top, z1), (t0, -top, z1)]}
        for corners in walls.values():
            self.wall(corners, paint, times)
        for wall, places in windows:
            for name in ("port", "starboard") if wall == "side" else (wall,):
                self.panes(walls[name], [(1 - u1, v0, 1 - u0, v1) if name == "port" else (u0, v0, u1, v1) for u0, v0, u1, v1 in places], frame)
        roof = roof or paint
        y = np.linspace(-1, 1, self.pick(7, 5, 3))
        xs = np.array([t0 - over, t1 + over])
        up = z1 + camber * (1 - y**2)
        p = np.stack([np.broadcast_to(xs[:, None], (2, len(y))), np.broadcast_to((top + over) * y, (2, len(y))), np.broadcast_to(up + thick, (2, len(y)))], -1)
        self.grid(p, roof, roof_times, inner=p - UP, sees=0.97)
        for end, sign in ((0, -1), (1, 1)):
            self.grid(np.stack([p[end] - (0, 0, thick), p[end]]), roof, 0.9 * roof_times, inner=p[end] - (sign, 0, 0))
        for end, sign in ((0, -1), (-1, 1)):
            self.grid(np.stack([p[:, end] - (0, 0, thick), p[:, end]]), roof, 0.9 * roof_times, inner=p[:, end] - (0, sign, 0))
        if self.level < 2:
            self.grid(p - (0, 0, thick), roof, 0.6, inner=p, sees=0.3)

    def tyre(self, place, out, radius=0.36, thick=0.13):
        """Hung over the side: its middle, and the way it looks."""
        out = unit(np.array(out, float))
        side = unit(np.cross(out, UP))
        up = np.cross(side, out)
        q = np.linspace(0, 2 * np.pi, self.pick(15, 10, 7))
        r = np.linspace(0, 2 * np.pi, self.pick(8, 6, 4))
        round_ = np.cos(q)[:, None, None] * side + np.sin(q)[:, None, None] * up
        middle = np.asarray(place, float) + round_ * (radius - thick)
        p = middle + thick * (np.cos(r)[None, :, None] * round_ + 0.8 * np.sin(r)[None, :, None] * out)
        self.grid(p, ("rubber_old", "rubber"), 1.5, inner=middle, sees=0.7)

    def fender(self, place, long=0.7, radius=0.13, paint=("steel_painted", "steel_white"), line=None):
        """A cylinder of plastic that hangs from the rail at `line`."""
        x, y, z = place
        s = np.array([0, 0.06, 0.2, 0.8, 0.94, 1])
        self.tube(np.column_stack([np.full(6, x), np.full(6, y), z + long * (s - 0.5)]), radius * np.array([0.25, 0.75, 1, 1, 0.75, 0.25]), paint, 0.9, self.pick(8, 6, 5), ends=False)
        if line is not None and self.level < 2:
            self.rope((x, y, z + long / 2), line, 0.012, "rope_nylon")

    def lifebuoy(self, place, way, radius=0.36):
        """Its four bands are white."""
        way = unit(np.array(way, float))
        side = unit(np.cross(way, UP))
        up = np.cross(side, way)
        parts = 8 if self.level < 2 else 1
        for i in range(parts):
            q = np.linspace(i, i + 1, self.pick(4, 3, 9)) * 2 * np.pi / parts + 0.2
            r = np.linspace(0, 2 * np.pi, self.pick(7, 5, 4))
            round_ = np.cos(q)[:, None, None] * side + np.sin(q)[:, None, None] * up
            middle = np.asarray(place, float) + round_ * radius * 0.8
            self.grid(middle + 0.065 * (np.cos(r)[None, :, None] * round_ + np.sin(r)[None, :, None] * way), ("plastic_worn", "plastic_white" if i % 2 else "plastic_orange"), inner=middle)

    def coil(self, place, radius=0.25, colour="rope_hemp"):
        if self.level == 0:
            q = np.linspace(0, 6.5 * np.pi, 34)
            r = radius * (1 - 0.018 * q)
            self.tube(np.column_stack([np.cos(q) * r, np.sin(q) * r, 0.03 + 0.012 * q]) + place, 0.022, ("cloth", colour), sides=4)
        elif self.level == 1:
            self.tube(np.array([(0, 0, 0), (0, 0, 0.14)]) + place, radius, ("cloth", colour), 0.8, 7)

    def bollards(self, x, half, z, paint=("steel_painted", "iron")):
        for side in (1, -1):
            for shift in (-0.14, 0.14):
                self.rod((x + shift, side * half, z), (x + shift, side * half, z + 0.32), 0.05, paint, 1.4)

    def railing(self, points, high, posts=1, paint=("steel_painted", "galvanised"), wires=(0.55, 1.0), thick=0.016):
        """Posts at the points, and bars from one to the next, at shares of the height."""
        p = np.asarray(points, float)
        thick = max(thick, self.pick(0.0, 0.016, 0.022))
        for one in p[:: posts if self.level < 2 else 2 * posts]:
            self.rod(one, one + UP * high, thick, paint)
        for share in wires if self.level < 2 else (1.0,):
            self.tube(p + UP * high * share, thick * (1.0 if share == 1.0 else 0.7), paint, sides=3, ends=False)

    def cloth(self, a, b, c, belly, paint=("cloth", "canvas_white"), n=(11, 7), head=0.04, seams=True):
        """A sail with its foot from a (at the mast or stay) to b, and its head at c. It bulges to the side by `belly`."""
        n = self.pick(n, (7, 5), (5, 4))
        a, b, c = (np.asarray(x, float) for x in (a, b, c))
        v, u = np.linspace(0, 1, n[0])[:, None, None], np.linspace(0, 1, n[1])[None, :, None]
        luff = a + (c - a) * v
        # The free edge is a little round.
        leech = b + (c - b) * v + unit(b - a) * 0.05 * np.linalg.norm(b - a) * np.sin(np.pi * v)
        leech = leech * (1 - head * v) + luff * head * v
        side = unit(np.cross(b - a, c - a))
        p = luff + (leech - luff) * u + side * belly * np.sin(np.pi * u**0.75) * (0.35 + 0.65 * np.sin(np.pi * np.clip(v * 0.9 + 0.08, 0, 1)))
        shade = 1 - 0.07 * (np.arange(n[0]) % 2)[:, None] * np.ones(n[1])
        self.grid(p, paint, 1.0, both=True, sees=0.95, tint=shade if seams else None)

    def furled(self, a, b, thick, paint=("cloth", "canvas"), ties=6):
        """A sail rolled up on its boom, and what ties it."""
        n = self.pick(15, 8, 5)
        s = np.linspace(0, 1, n)
        p = np.asarray(a, float) + (np.asarray(b, float) - a) * s[:, None]
        r = thick * (1.0 - 0.45 * s) * (1 + 0.13 * np.sin(s * 41) + 0.08 * np.sin(s * 17 + 1))
        r[0] *= 0.6
        r[-1] *= 0.5
        self.tube(p, r, paint, 1.0, self.pick(9, 6, 5))
        if self.level == 0:
            for i in range(1, ties):
                at = np.asarray(a, float) + (np.asarray(b, float) - a) * i / ties
                q = np.linspace(0, 2 * np.pi, 9)
                r = thick * (1.03 - 0.45 * i / ties) * 1.05
                self.tube(np.column_stack([np.zeros(9), np.cos(q) * r, np.sin(q) * r]) + at, 0.014, ("cloth", "rope_hemp"), sides=3, ends=False)

    def done(self, heel=0.0):
        c, t = together(self.parts)
        if heel:
            # Leaning to a side, about the line of the water.
            cos, sin = np.cos(heel), np.sin(heel)
            c = c.copy()
            for at in (0, 5):
                y, z = c[:, at + 1].copy(), c[:, at + 2].copy()
                c[:, at + 1], c[:, at + 2] = cos * y - sin * z, sin * y + cos * z
        return c, t


def uv_in(box, n, m):
    """Over a picture, whose foot is at the second way's 0."""
    x0, y0, x1, y1 = (np.array(box, float) + (2, 1, -2, -1)) / SIDE
    u, v = np.meshgrid(np.linspace(x0, x1, n), np.linspace(y1, y0, m), indexing="ij")
    return np.stack([u, v], -1)


WHITE, WOOD, SPAR, STEEL = ("steel_painted", "steel_white"), ("planks_grey", "planks_grey"), ("planks_raw", "varnish"), ("steel_painted", "steel_grey")


class Boats:
    def __init__(self, k):
        self.k = k
        k.dice(18)
        self.marks = k.add_sheet(*marks_sheet(k.rng))

    # ---- The two-masted ship

    def schooner(self, level, paint, name, seed, sails=False, trim="paint_ivory"):
        """26 m of hull and its bowsprit, as the track's own one. `sails` is for out at sea."""
        b = Boat(self, level)
        hull = Hull((-10.9, -12.4), (10.9, 13.0), [(0, 0.75), (0.08, 1.75), (0.25, 2.75), (0.5, 3.0), (0.72, 2.35), (0.88, 1.05), (1, 0.0)],
                    [(0, 1.85), (0.1, 2.45), (0.3, 3.05), (0.52, 3.2), (0.72, 2.95), (0.88, 1.85), (0.96, 0.75), (1, 0.06)], [(0, 2.75), (0.25, 2.2), (0.5, 2.0), (0.75, 2.3), (1, 3.2)])
        dark = ("planks_painted", paint)
        b.sides_of(hull, paint, seed, stripe=trim, planked=True, boot=0.14, top=(paint, 0.80))
        b.transom(hull, dark, seed, 0.25, stripe=trim, boot=0.14, across=True)
        # A line of the trim's colour below the rail, the rail itself, and a rubbing strake.
        b.rail(hull, ("hull_paint", trim), 0.05, 0.09, inset=-0.01, up=0.80)
        b.rail(hull, SPAR, 0.24, 0.07, 1.2, inset=0.06)
        s, deck = b.deck(hull, 0.62, ("planks_grey", "planks_raw"), 0.95, inside=("planks_painted", "wood_white"), camber=0.09)
        on = lambda x: float(np.interp(x, hull.at(s, up=np.ones(len(s)))[:, 0], deck)) + 0.06
        side = lambda x: float(np.interp(x, hull.at(s, up=np.ones(len(s)))[:, 0], hull.at(s, up=np.ones(len(s)))[:, 1]))
        top = lambda x: on(x) + 0.56
        # Houses, hatch, skylight and wheel
        house = [("side", [(0.08 + 0.23 * i, 0.42, 0.21 + 0.23 * i, 0.78) for i in range(4)]), ("back", [(0.15, 0.4, 0.38, 0.8)])]
        b.cabin((-9.0, -5.4), 1.25, (on(-7), on(-7) + 1.15), ("planks_painted", "wood_white"), windows=house, roof=("planks_grey", "planks_grey"), frame=SPAR, inward=0.04)
        b.cabin((5.2, 7.0), 0.95, (on(6), on(6) + 0.85), SPAR, windows=[("side", [(0.15, 0.4, 0.42, 0.78), (0.58, 0.4, 0.85, 0.78)])], roof=("planks_grey", "planks_grey"), frame=SPAR, inward=0.03, times=1.2)
        b.block((-1.4, 1.6), (-0.95, 0.95), (on(0), on(0) + 0.42), WOOD, 1.0)
        b.block((-1.5, 1.7), (-1.05, 1.05), (on(0) + 0.42, on(0) + 0.50), ("cloth", "tarpaulin"), 1.0, top=(0.05, 0.05))
        if level < 2:
            b.block((-10.3, -9.8), (-0.32, 0.32), (on(-10), on(-10) + 0.75), SPAR, 1.3)
            q = np.linspace(0, 2 * np.pi, 17)
            hub = np.array([-10.45, 0, on(-10) + 0.85])
            b.tube(hub + np.column_stack([0 * q, 0.42 * np.cos(q), 0.42 * np.sin(q)]), 0.03, SPAR, 1.4, 4, ends=False)
            for a in np.arange(8) * np.pi / 4 if level == 0 else ():
                b.rod(hub, hub + (0, 0.56 * np.cos(a), 0.56 * np.sin(a)), 0.016, SPAR, 1.4)
            # The windlass, with its chain, and coils on the deck
            b.rod((8.7, -0.7, on(8.7) + 0.35), (8.7, 0.7, on(8.7) + 0.35), 0.16, ("rust", "rust_old"), sides=8)
            for y in (-0.45, 0.45):
                b.block((8.55, 8.85), (y - 0.06, y + 0.06), (on(8.7) - 0.05, on(8.7) + 0.6), SPAR, 0.9)
            for x, y in ((2.6, 1.8), (-3.4, -1.9), (-3.6, 1.9), (4.2, -1.7), (7.8, 0.8)):
                b.coil((x, y, on(x)))
        # Masts: a lower one, a trestle, and a thinner topmast ahead of it. The gaff and the boom, each with what is rolled up on it.
        heads = []
        for x, low, high, boom in ((3.6, 13.2, 21.0, 6.5), (-4.2, 12.2, 18.5, 7.4)):
            rake = lambda z: x - 0.4 * z / 20
            b.rod((rake(1.0), 0, 1.0), (rake(low), 0, low), (0.19, 0.14), SPAR, 1.5, b.pick(10, 7, 5), across=True)
            b.rod((rake(low - 1.7) + 0.28, 0, low - 1.7), (rake(high) + 0.28, 0, high), (0.105, 0.05), SPAR, 1.6, b.pick(8, 6, 4), across=True)
            b.rod((rake(1) , 0, on(x)), (rake(1.3), 0, on(x) + 0.3), 0.30, ("planks_painted", "wood_white"), 0.9, b.pick(10, 7, 5))
            if level < 2:
                b.block((rake(low) - 0.25, rake(low) + 0.5), (-0.65, 0.65), (low - 1.7, low - 1.6), SPAR, 1.1)
                b.rod((rake(high) + 0.28, 0, high), (rake(high) + 0.28, 0, high + 0.12), 0.09, ("steel_painted", "paint_ochre"), sides=6)
            start, end = np.array([rake(3.6) - 0.25, 0, 3.75]), np.array([rake(3.6) - boom, 0.0, 4.15])
            b.rod(start, end, (0.12, 0.09), SPAR, 1.5, b.pick(8, 6, 4), across=True)
            peak = np.array([rake(9) - boom * 0.74, 0, 14.0 if x > 0 else 13.2])
            throat = np.array([rake(10.2) - 0.22, 0, 10.4 if x > 0 else 9.6])
            if sails:
                b.rod(throat, peak, (0.09, 0.06), SPAR, 1.5, b.pick(8, 6, 4), across=True)
                # Four corners, bulging to the side
                u, v = np.linspace(0, 1, b.pick(9, 7, 5))[None, :, None], np.linspace(0, 1, b.pick(11, 8, 5))[:, None, None]
                foot, up = np.array([0, 0, 0.12]), -np.array([0, 0, 0.08])
                p = (start + foot) * (1 - u) * (1 - v) + (end + foot) * u * (1 - v) + (peak + up) * u * v + (throat + up) * (1 - u) * v
                p = p + np.array([0, -1.0, 0]) * 0.75 * np.sin(np.pi * u**0.8) * (0.35 + 0.65 * np.sin(np.pi * v))
                b.grid(p, ("cloth", "canvas"), both=True, sees=0.95, tint=np.broadcast_to(1 - 0.08 * (np.arange(p.shape[1]) % 2), p.shape[:2]))
                b.cloth(throat + (0.1, 0, 0.6), peak + (0, 0, 0.3), (rake(high) + 0.1, 0, high - 0.6), -0.25, ("cloth", "canvas"), (6, 5))
            else:
                # The gaff lies on the rolled sail.
                b.furled(start + (-0.05, 0, 0.30), end + (0.5, 0, 0.27), 0.27)
                b.rod(start + (0, 0.05, 0.62), start + (end - start) * 0.78 + (0, 0.03, 0.55), (0.09, 0.06), SPAR, 1.5, b.pick(8, 6, 4), across=True)
                b.rope(start + (end - start) * 0.72 + (0, 0, 0.6), (rake(low), 0, low - 0.4), 0.012, "rope_hemp")
            b.rope(end, (rake(low) + 0.05, 0, low - 0.2), 0.012, "rope_hemp")
            b.rope(end + (0.8, 0, -0.05), (end[0] + 0.9, 0, on(max(end[0] + 0.9, -11.0)) + 0.3), 0.02, "rope_hemp")
            # Shrouds to the rail outside, with ratlines like a ladder, and one from the topmast.
            for sign in (1, -1):
                feet = [np.array([x + step, sign * (side(x + step) + 0.10), top(x + step) - 0.1]) for step in ((-1.35, -0.45, 0.45) if level < 2 else (-1.35, 0.4))]
                tie = np.array([rake(low - 1.7), sign * 0.12, low - 1.7])
                for foot in feet:
                    b.rope(foot, tie, 0.016)
                    if level == 0:
                        b.rod(foot - (0, 0, 0.35), foot + (tie - foot) * 0.07, 0.035, SPAR, 0.7, 5)
                step = b.pick(0.55, 0.84, 0)
                for z in np.arange(top(x) + 1.0, low - 3.0, step) if step else ():
                    share = [(z - foot[2]) / (tie[2] - foot[2]) for foot in (feet[0], feet[-1])]
                    b.rope(*(foot + (tie - foot) * one for foot, one in zip((feet[0], feet[-1]), share)), 0.011, "rope_hemp", 0.012)
                b.rope(feet[0] - (0.5, 0, 0), (rake(high) + 0.26, 0, high - 1.0), 0.012)
            heads.append((rake(low), rake(high) + 0.28, low, high))
        # The bowsprit, what holds it, and stays with a rolled jib
        tip = np.array([17.5, 0, 4.4])
        b.rod((10.8, 0, 2.75), tip, (0.17, 0.09), SPAR, 1.5, b.pick(9, 6, 5), across=True)
        b.rope(tip, (11.2, 0, 0.35), 0.022)
        for sign in (1, -1):
            b.rope(tip - (0.6, 0, 0.1), (11.0, sign * 1.0, 2.5), 0.016)
        fore, main = heads
        stays = [(tip - (0.1, 0, 0), (fore[1], 0, fore[3] - 0.7)), (tip - (2.6, 0, 0.68), (fore[0], 0, fore[2] - 0.2)), ((12.6, 0, 3.3), (fore[0], 0, fore[2] - 1.6))]
        for foot, head in stays:
            b.rope(foot, head, 0.016)
        b.rope((fore[1], 0, fore[3] - 0.3), (main[1], 0, main[3] - 0.3), 0.013)
        b.rope((fore[0], 0, fore[2] - 0.2), (main[0], 0, main[2] - 0.2), 0.013)
        if sails:
            for (foot, head), back, high in zip(stays, ((9.4, -1.1, 4.3), (7.2, -1.2, 3.6), (4.9, -1.0, 3.6)), (0.80, 0.86, 0.90)):
                foot, head = np.array(foot, float), np.array(head, float)
                b.cloth(foot + (head - foot) * 0.05, back, foot + (head - foot) * high, -0.55, ("cloth", "canvas"), (9, 6))
        else:
            b.furled((16.2, 0, 4.42), (12.0, 0, 3.42), 0.17, ties=5)
        # Anchors, the rust below them, dead lights, names, and what keeps it off the quay
        for sign in (1.0, -1.0):
            at = hull.at(0.93, z=2.25, side=sign)
            if level < 2:
                b.rod(at + (0.1, sign * 0.07, 0.1), at + (-0.75, sign * 0.16, -0.75), 0.05, ("rust", "rust_old"), sides=5)
                b.tube([at + (-1.05, sign * 0.2, -0.35), at + (-0.85, sign * 0.17, -0.78), at + (-0.35, sign * 0.14, -0.95)], (0.03, 0.07, 0.03), ("rust", "rust_old"), sides=5)
                b.rod(at + (0.05, 0, 0.12), at + (0.03, sign * 0.06, 0.12), 0.13, ("rust", "rust_dark"), sides=8)
        b.rust(hull, [(sign, along, z, wide, long) for sign in (1.0, -1.0) for along, z, wide, long in ((0.925, 2.0, 0.75, 1.5), (0.60, 1.62, 0.5, 1.1), (0.29, 1.75, 0.6, 1.2), (0.12, 2.0, 0.4, 0.9))])
        b.name(hull, name, 0.875, 1.93, 0.30, "paint_ochre")
        b.name_astern(hull, (name, "MÖWENKAI"), 1.75, 0.24, "paint_ochre", 0.25)
        for sign in (1.0, -1.0) if not sails else ():
            for along in (0.24, 0.42, 0.60, 0.76):
                at = hull.at(along, z=1.0, side=sign)
                b.fender(at + (0, sign * 0.17, 0), 0.9, 0.17, ("cloth", "rope_hemp"), hull.at(along, up=1.0, side=sign))
        if not sails:
            # A small boat upside down on the hatch, and a gangway's lifebuoy
            tender = Hull((-1.5, -1.6), (1.4, 1.6), [(0, 0.35), (0.5, 0.5), (1, 0)], [(0, 0.5), (0.5, 0.7), (1, 0.02)], [(0, 0.5), (0.5, 0.45), (1, 0.6)])
            for sign in (1.0, -1.0):
                a = np.linspace(0, 1, b.pick(12, 8, 6))[:, None]
                p = tender.at(a, up=np.linspace(-0.6, 1, b.pick(6, 4, 3))[None], side=sign) * (1, 1, -1) + (0.1, 0, on(0) + 1.05)
                b.grid(p, ("planks_painted", "wood_white"), inner=p * (1, 0, 1) - (0, 0, 0.3), across=True)
            b.lifebuoy((-9.06, -0.6, on(-7) + 0.7), (-1, 0, 0))
        b.bollards(10.0, 0.75, on(10.0))
        b.bollards(-11.2, 1.5, on(-11.0))
        return b.done(0.10 if sails else 0.0)

    # ---- Boats that work

    def cutter(self, level, paint, name, number, seed, net="net_green"):
        """For shrimps, 10 m long: the house behind the middle, and both arms up, with the nets hanging from them."""
        b = Boat(self, level)
        hull = Hull((-4.3, -4.7), (4.2, 5.0), [(0, 0.95), (0.1, 1.35), (0.35, 1.62), (0.6, 1.5), (0.82, 0.85), (1, 0.0)],
                    [(0, 1.35), (0.1, 1.6), (0.35, 1.78), (0.62, 1.76), (0.82, 1.35), (0.94, 0.65), (1, 0.05)], [(0, 1.25), (0.3, 1.12), (0.55, 1.2), (0.8, 1.55), (1, 2.05)])
        b.sides_of(hull, paint, seed, stripe="steel_white", boot=0.12, planked=True, top=("steel_white", 0.84))
        b.transom(hull, ("planks_painted", paint), seed, 0.16, stripe="steel_white", boot=0.12, across=True)
        b.rail(hull, ("planks_painted", "wood_white"), 0.17, 0.06, 0.8, inset=0.05)
        b.rail(hull, ("rubber_old", "rubber"), 0.10, 0.09, 1.5, inset=-0.02, up=0.62)
        s, deck = b.deck(hull, 0.42, ("planks_grey", "planks_grey"), inside=("planks_painted", "wood_white"), camber=0.05)
        xs = hull.at(s, up=np.ones(len(s)))
        on = lambda x: float(np.interp(x, xs[:, 0], deck)) + 0.03
        # The wheelhouse, with a dark band below its roof
        z = on(-1.7)
        views = [("front", [(0.05, 0.52, 0.32, 0.86), (0.37, 0.52, 0.63, 0.86), (0.68, 0.52, 0.95, 0.86)]), ("side", [(0.58, 0.5, 0.92, 0.86), (0.12, 0.06, 0.46, 0.88)]), ("back", [(0.12, 0.52, 0.42, 0.86), (0.56, 0.52, 0.88, 0.86)])]
        b.cabin((-2.9, -0.7), 1.02, (z, z + 2.05), ("planks_painted", "wood_white"), (0.05, -0.02), 0.07, views, ("planks_painted", paint), 0.16, frame=SPAR if seed % 2 else ("steel_painted", paint), roof_times=0.9)
        roof = z + 2.18
        if level < 2:
            b.lifebuoy((-1.95, 1.06, z + 0.75), (0, 1, 0), 0.32)
            b.rod((-1.8, 0, roof), (-1.8, 0, roof + 1.3), 0.035, WHITE)
            b.block((-1.95, -1.65), (-0.55, 0.55), (roof + 0.75, roof + 0.86), WHITE)
            for y in (0.8, -0.8):
                b.rope((-2.5, y, roof), (-2.55, y, roof + 2.4), 0.010, "steel_white")
            b.block((-1.0, -0.8), (-0.12, 0.12), (roof, roof + 0.22), STEEL, 0.6)
        b.rod((-2.6, 0.55, roof - 0.1), (-2.6, 0.55, roof + 0.85), 0.09, ("rust", "rust_dark"), sides=b.pick(8, 6, 4))
        # Mast, its two legs, and the arms
        m = np.array([0.35, 0, on(0.35)])
        high = 6.3
        b.rod(m, (0.25, 0, high), (0.085, 0.06), ("steel_painted", "paint_ochre"), 0.85, b.pick(8, 6, 4))
        for sign in (1, -1):
            b.rod((-0.55, sign * 0.95, z + 2.0), (0.27, 0, 4.9), 0.04, ("steel_painted", "paint_ochre"), 0.8)
            head = np.array([0.7, sign * 2.35, 6.9])
            foot = np.array([0.45, sign * 1.35, on(0.45) + 0.35])
            b.rod(foot, head, (0.06, 0.045), ("steel_painted", "paint_ochre"), 0.85, b.pick(7, 5, 4))
            b.rope(head, (0.25, 0, high - 0.05), 0.013)
            b.rope(foot + (head - foot) * 0.5, (0.25, 0, high - 0.5), 0.011)
            b.rope(head, (3.9, sign * 0.55, on(3.8) + 0.4), 0.011)
            b.rope(head - (0, 0, 0.1), (-3.9, sign * 1.2, on(-3.8) + 0.4), 0.011)
            # The net: a beam with two iron shoes, and the bag hauled up by its end
            beam = foot + (head - foot) * 0.40 + (0.15, sign * 0.28, 0)
            b.rod(beam - (1.15, 0, 0), beam + (1.15, 0, 0), 0.05, ("rust", "rust_old"), sides=b.pick(7, 5, 4))
            for end in (-1.15, 1.15):
                b.block((beam[0] + end - 0.04, beam[0] + end + 0.04), (beam[1] - 0.13, beam[1] + 0.13), (beam[2] - 0.17, beam[2] + 0.06), ("rust", "rust_dark"))
                b.rope(beam + (end, 0, 0), head - (0, 0, 0.7), 0.011)
            # Drawn up below the arm and tied to it, in bunches of which none is like the next.
            ties = np.array([0.30, 0.41, 0.56, 0.65, 0.80, 0.90])
            thick = np.array([0.15, 0.23, 0.13, 0.20, 0.11]) * (1 + 0.12 * np.sin(np.arange(5) * 2.4 + seed + sign))
            u = np.concatenate([np.linspace(a, c, b.pick(6, 3, 2), endpoint=False) for a, c in zip(ties, ties[1:])] + [ties[-1:]])
            which = np.clip(np.searchsorted(ties, u, "right") - 1, 0, 4)
            within = (u - ties[which]) / (ties[which + 1] - ties[which])
            fat = 0.055 + (thick[which] * np.sin(np.pi * within) ** 0.7 if level < 2 else 0.6 * thick[which])
            q = np.linspace(0, 2 * np.pi, b.pick(13, 8, 5))
            middle = foot + (head - foot) * u[:, None] - UP * (0.05 + 0.9 * fat[:, None])
            folds = 1 + 0.13 * np.sin(q * 5 + 9 * u[:, None]) * (level < 2)
            p = middle[:, None] + np.stack([0.85 * fat[:, None] * np.cos(q) * folds, 0 * folds, 1.25 * fat[:, None] * np.sin(q) * folds], -1)
            b.grid(p, ("rope_net", net), 0.9, inner=middle[:, None], sees=0.8)
            if level == 0:
                for one in ties[1:-1]:
                    at, ring = foot + (head - foot) * one, np.linspace(0, 2 * np.pi, 9)
                    b.tube(at - UP * 0.05 + np.column_stack([0.10 * np.cos(ring), 0 * ring, 0.13 * np.sin(ring)]), 0.012, ("cloth", "net_orange"), sides=4, ends=False)
        b.rope((0.25, 0, high), (4.75, 0, 2.05), 0.013)
        b.rope((0.25, 0, high - 0.1), (-1.8, 0, roof + 1.2), 0.011)
        # Winch, sorting table, crates, floats, spare net
        z = on(1.3)
        b.rod((1.0, -0.6, z + 0.35), (1.0, 0.6, z + 0.35), 0.19, ("rust", "rust_old"), sides=b.pick(9, 7, 5))
        for y in (-0.62, 0.0, 0.62) if level < 2 else (-0.62, 0.62):
            b.block((0.8, 1.2), (y - 0.04, y + 0.04), (z, z + 0.62), ("steel_chipped", "steel_green"))
        for x, y, tall, colour in ((2.1, 0.55, 3, "plastic_blue"), (2.1, -0.15, 2, "plastic_white"), (2.75, 0.3, 2, "plastic_blue"), (-3.6, 0.75, 3, "plastic_white"), (-3.6, 0.05, 1, "plastic_red")):
            for i in range(tall if level < 2 else 1):
                high_ = 0.2 if level < 2 else 0.2 * tall
                b.block((x - 0.28 + 0.02 * i, x + 0.28 + 0.02 * i), (y - 0.3, y + 0.3), (on(x) + high_ * i, on(x) + high_ * (i + 1) - 0.02), ("plastic_worn", colour), 0.85, top=(-0.02, -0.02))
        heap = self.heap(b, (-3.75, -0.75, on(-3.7)), 0.62, 0.5, ("rope_net", "net_orange"))
        heap = self.heap(b, (2.5, -0.85, on(2.5)), 0.55, 0.42, ("rope_net", net))
        for i in range(5 if level < 2 else 0):
            b.fender((3.0 + 0.27 * (i % 3), -0.45 + 0.28 * (i // 3), on(3.2) + 0.13), 0.24, 0.12, ("plastic_worn", "plastic_orange"))
        for along, sign in ((0.22, 1.0), (0.42, 1.0), (0.62, 1.0), (0.22, -1.0), (0.42, -1.0), (0.62, -1.0)):
            at = hull.at(along, z=0.62, side=sign)
            b.tyre(at + (0, sign * 0.10, 0), (0, sign, 0), 0.31, 0.10)
            if level < 2:
                b.rope(at + (0, sign * 0.1, 0.3), hull.at(along, up=1.0, side=sign), 0.012, "rope_hemp")
        b.rust(hull, [(sign, along, high, wide, long) for sign in (1.0, -1.0) for along, high, wide, long in ((0.90, 1.35, 0.42, 1.1), (0.53, 0.98, 0.40, 0.75), (0.33, 0.9, 0.3, 0.6), (0.12, 0.98, 0.35, 0.7))])
        if level < 2:
            for sign in (1.0, -1.0):
                at = hull.at(0.915, z=1.42, side=sign)
                b.rod(at, at + (0.02, sign * 0.04, 0), 0.09, ("rust", "rust_dark"), sides=8)
            b.coil((3.6, 0.3, on(3.6)))
        b.name(hull, name, 0.865, 1.02, 0.20)
        for sign in (1.0, -1.0):
            b.on_hull(hull, box_of(number), sign, (0.70 - 0.15, 0.70), (0.72, 0.95), "steel_white")
        b.name_astern(hull, (name, "MÖWENKAI"), 0.86, 0.15, bulge=0.16)
        b.bollards(4.0, 0.30, on(4.0) - 0.02)
        b.bollards(-4.3, 1.0, on(-4.3) - 0.02)
        return b.done()

    def heap(self, b, place, radius, high, paint):
        """Of nets."""
        n, m = b.pick((6, 15), (5, 10), (4, 7))
        r, q = np.linspace(0, 1, n)[:, None], np.linspace(0, 2 * np.pi, m)[None]
        lumps = 1 + 0.13 * np.sin(q * 3 + place[0]) + 0.08 * np.sin(q * 5 + 5 * r)
        p = np.stack([radius * r * np.cos(q) * lumps, radius * r * np.sin(q) * lumps, high * (1 - r**2.2) * (1 + 0.12 * np.sin(q * 4 + 6 * r)) + 0 * q], -1) + place
        b.grid(p, paint, inner=np.array(place), sees=0.7)

    def tug(self, level, paint="steel_blue", name="DICKSCHÄDEL"):
        """20 m, broad and low at its round stern."""
        b = Boat(self, level)
        hull = Hull((-9.0, -9.8), (8.9, 9.8), [(0, 0.05), (0.03, 1.4), (0.1, 2.45), (0.3, 3.1), (0.62, 3.0), (0.85, 1.75), (1, 0.0)],
                    [(0, 0.05), (0.025, 1.7), (0.09, 2.75), (0.3, 3.4), (0.62, 3.4), (0.85, 2.6), (0.95, 1.4), (1, 0.05)], [(0, 1.55), (0.35, 1.45), (0.6, 1.8), (0.8, 2.6), (1, 3.4)], is_round=True)
        b.sides_of(hull, paint, 2.0, stripe="steel_white", boot=0.22, top=("iron", 0.86))
        b.rail(hull, ("rubber_old", "rubber"), 0.34, 0.30, 1.5, inset=-0.05, up=0.80)
        b.rail(hull, ("steel_chipped", "steel_grey"), 0.16, 0.05, 0.8, inset=0.05)
        s, deck = b.deck(hull, 0.75, ("rust", "steel_oxide"), 1.0, inside=("steel_painted", "steel_oxide"), camber=0.06)
        xs = hull.at(s, up=np.ones(len(s)))
        on = lambda x: float(np.interp(x, xs[:, 0], deck)) + 0.03
        z = on(1.0)
        dots = lambda n, low, high, a=0.08, wide=0.09: [(a + (1 - 2 * a - wide) * i / (n - 1), low, a + (1 - 2 * a - wide) * i / (n - 1) + wide, high) for i in range(n)]
        b.cabin((-2.4, 5.4), 2.05, (z - 0.1, z + 2.35), ("steel_painted", "steel_white"), (0.0, -0.25), 0.04, [("side", dots(5, 0.52, 0.72, 0.1, 0.055)), ("front", dots(3, 0.5, 0.72, 0.15, 0.12)), ("back", [(0.12, 0.05, 0.32, 0.82)])], ("steel_painted", "steel_grey"), 0.15)
        up = z + 2.45
        b.cabin((1.0, 4.4), 1.55, (up, up + 2.25), ("steel_painted", "steel_white"), (0.1, 0.22), 0.05,
                [("side", [(0.04, 0.45, 0.32, 0.86), (0.37, 0.45, 0.65, 0.86), (0.70, 0.45, 0.97, 0.86)]), ("front", [(0.03, 0.45, 0.24, 0.88), (0.28, 0.45, 0.48, 0.88), (0.52, 0.45, 0.72, 0.88), (0.76, 0.45, 0.97, 0.88)]), ("back", [(0.1, 0.45, 0.45, 0.86), (0.55, 0.45, 0.9, 0.86)])],
                WHITE, 0.22, 0.10, frame=("steel_painted", "iron"), roof_times=0.85)
        roof = up + 2.4
        for x, y in ((-2.2, 1.95), (-2.2, -1.95)):
            b.railing([(x + 0.0, y, up), (x + 1.6, y, up), (0.9, y, up)], 0.95, paint=WHITE)
        b.railing([(-2.25, -1.95, up), (-2.25, 0, up), (-2.25, 1.95, up)], 0.95, paint=WHITE)
        # Two funnels with a band, the mast with radar and lights, a monitor for water
        for y in (1.15, -1.15):
            b.block((-1.6, -0.5), (y - 0.38, y + 0.38), (up, up + 1.9), ("steel_painted", paint), top=(0.12, 0.05))
            b.block((-1.55, -0.56), (y - 0.40, y + 0.40), (up + 1.05, up + 1.4), ("steel_painted", "steel_orange"), 0.85, top=(0.02, 0.01))
            b.rod((-1.05, y, up + 1.85), (-1.15, y, up + 2.3), 0.12, ("rust", "soot"), 1.4, b.pick(8, 6, 4))
        b.rod((1.6, 0, roof - 0.1), (1.35, 0, roof + 3.4), (0.10, 0.05), WHITE, 1.0, b.pick(8, 6, 4))
        b.rod((1.45, -0.9, roof + 2.0), (1.45, 0.9, roof + 2.0), 0.035, WHITE)
        b.block((1.55, 1.85), (-0.8, 0.8), (roof + 1.2, roof + 1.36), WHITE)
        for y in (-0.9, 0.9, 0.0) if level < 2 else ():
            b.block((1.35, 1.55), (y - 0.08, y + 0.08), (roof + 2.03, roof + 2.25), ("steel_painted", "iron"))
        for y in (-1.2, 1.2):
            b.rope((2.6, y, roof), (2.4, y, roof + 2.8), 0.012, "steel_white")
        b.rope((1.35, 0, roof + 3.3), (9.3, 0, 3.4), 0.012)
        if level < 2:
            b.rod((3.6, 0.6, roof), (4.1, 0.6, roof + 0.4), 0.11, STEEL, sides=8)
            b.rod((3.4, -0.7, roof), (3.4, -0.7, roof + 0.35), 0.05, STEEL)
            b.rod((3.3, -0.7, roof + 0.45), (3.6, -0.7, roof + 0.45), 0.16, WHITE, sides=9)
            for sign in (1, -1):
                b.lifebuoy((2.2, sign * 2.10, z + 1.0), (0, sign, 0))
        # The towing winch, its hook and arch, and coils of thick rope
        z = on(-4.2)
        b.rod((-3.9, -1.0, z + 0.65), (-3.9, 1.0, z + 0.65), 0.48, ("cloth", "rope_nylon"), 0.7, b.pick(12, 8, 6))
        for y in (-1.05, 1.05):
            b.rod((-3.9, y - 0.05, z + 0.65), (-3.9, y + 0.05, z + 0.65), 0.68, ("steel_chipped", "steel_green"), sides=b.pick(14, 9, 7))
            b.block((-4.4, -3.4), (y - 0.1, y + 0.1), (z - 0.05, z + 0.55), ("steel_chipped", "steel_green"))
        arch = np.array([(-6.2, y, z + 0.05 + 1.35 * (1 - (abs(y) / 2.3) ** 3)) for y in np.linspace(-2.3, 2.3, b.pick(11, 8, 6))])
        b.tube(arch, 0.09, ("steel_chipped", "steel_yellow"), 0.9, b.pick(8, 6, 4))
        b.rod((-5.2, 0, z), (-5.2, 0, z + 0.8), 0.13, ("rust", "rust_old"), sides=b.pick(8, 6, 4))
        b.coil((-7.4, 0.9, on(-7.4)), 0.6, "rope_nylon")
        b.coil((-7.2, -1.0, on(-7.2)), 0.5, "rope_hemp")
        b.block((6.3, 7.3), (-0.75, 0.75), (on(6.8) - 0.1, on(6.8) + 0.75), ("rust", "rust_old"), top=(0.1, 0.1))
        # Tyres all round, and a thick pad over the stem
        for sign in (1.0, -1.0):
            for along in np.linspace(0.07, 0.80, b.pick(10, 10, 10)):
                height = hull.high(along) * 0.52
                at, ahead = hull.at(along, z=height, side=sign), hull.at(along + 0.01, z=height, side=sign)
                way = np.cross(ahead - at, UP) * sign
                way = unit(way * np.sign(way @ (0, sign, 0) + 1e-9) * (1, 1, 0))
                b.tyre(at + way * 0.17, way, 0.50, 0.16)
        s = np.linspace(-1, 1, b.pick(15, 9, 7))
        pad = np.array([hull.at(1 - 0.16 * abs(t) ** 1.2, up=0.93, side=np.sign(t) or 1.0) for t in s]) + np.array([[0.22 * (1 - abs(t)), 0.16 * t, 0] for t in s])
        b.tube(pad, 0.36, ("rubber_old", "rubber"), 1.6, b.pick(9, 7, 5))
        if level < 2:
            for t in np.linspace(-0.85, 0.85, 7):
                at = np.array([np.interp(t, s, pad[:, i]) for i in range(3)])
                q = np.linspace(0, 2 * np.pi, 9)
                out = unit(np.array([1 - abs(t), t, 0]) + 1e-6)
                b.tube(at + np.column_stack([np.outer(np.cos(q) * 0.38, out[:2]), 0.38 * np.sin(q)]), 0.025, ("cloth", "rope_hemp"), sides=3, ends=False)
        b.rust(hull, [(sign, along, high, wide, long) for sign in (1.0, -1.0) for along, high, wide, long in ((0.905, 2.2, 0.9, 1.7), (0.70, 1.45, 0.6, 1.1), (0.46, 1.1, 0.7, 0.9), (0.22, 1.05, 0.5, 0.8), (0.985, 2.4, 0.5, 1.6))])
        if level < 2:
            for sign in (1.0, -1.0):
                at = hull.at(0.915, z=2.3, side=sign)
                b.rod(at - (0, sign * 0.05, 0), at + (0.03, sign * 0.10, 0), 0.20, ("rust", "rust_dark"), sides=10)
                b.rod(at + (0, sign * 0.1, 0), at + (-0.15, sign * 0.22, -0.8), 0.07, ("rust", "rust_old"), sides=5)
        b.name(hull, name, 0.895, 2.42 * 0.62, 0.30)
        b.on_wall((-2.4, 5.4), 2.09, (on(1.0) + 1.86, on(1.0) + 2.12), name, self)
        b.bollards(7.9, 0.9, on(7.9))
        b.bollards(-8.4, 1.0, on(-8.3))
        return b.done()

    def pilot(self, level):
        """13 m, fast, with a house in the middle and a rubber fender all round."""
        b = Boat(self, level)
        hull = Hull((-6.0, -6.2), (5.6, 6.8), [(0, 1.65), (0.3, 1.78), (0.6, 1.55), (0.82, 0.85), (1, 0.0)], [(0, 1.85), (0.3, 2.0), (0.6, 1.98), (0.82, 1.55), (0.94, 0.8), (1, 0.05)],
                    [(0, 1.15), (0.4, 1.2), (0.7, 1.45), (1, 1.95)], ((0, 0.8), (0.6, 0.9), (1, 1.7)))
        b.sides_of(hull, "steel_blue", 4.0, stripe="steel_white", boot=0.16)
        b.transom(hull, ("hull_paint", "steel_blue"), 4.0, 0.05, stripe="steel_white", boot=0.16)
        b.rail(hull, ("rubber_old", "rubber"), 0.26, 0.24, 1.5, inset=-0.05, up=0.82)
        s, deck = b.deck(hull, 0.05, ("steel_painted", "steel_grey"), 0.8, camber=0.05)
        xs = hull.at(s, up=np.ones(len(s)))
        on = lambda x: float(np.interp(x, xs[:, 0], deck)) + 0.02
        z = on(0.0)
        b.cabin((-2.6, 2.6), 1.42, (z - 0.05, z + 1.05), WHITE, (0.0, -0.7), 0.05, [("front", [(0.1, 0.25, 0.44, 0.75), (0.56, 0.25, 0.9, 0.75)])], over=0.0)
        b.cabin((-2.3, 1.7), 1.34, (z + 1.05, z + 2.25), WHITE, (0.15, -0.62), 0.14,
                [("side", [(0.04, 0.18, 0.25, 0.84), (0.29, 0.18, 0.50, 0.84), (0.54, 0.18, 0.75, 0.84), (0.79, 0.18, 0.96, 0.84)]), ("front", [(0.04, 0.15, 0.34, 0.86), (0.37, 0.15, 0.63, 0.86), (0.66, 0.15, 0.96, 0.86)]), ("back", [(0.12, 0.05, 0.4, 0.84), (0.55, 0.2, 0.88, 0.84)])],
                WHITE, 0.10, frame=("steel_painted", "iron"), roof_times=0.85)
        roof = z + 2.4
        b.on_wall((-1.9, 1.0), 1.47, (z + 0.42, z + 0.80), "LOTSE 2", self, "steel_blue")
        # An arch with radar, light and aerials
        arch = np.array([(-1.7, -1.05, roof - 0.05), (-1.9, -0.95, roof + 0.75), (-1.95, -0.6, roof + 0.95), (-1.95, 0.6, roof + 0.95), (-1.9, 0.95, roof + 0.75), (-1.7, 1.05, roof - 0.05)])
        b.tube(arch, 0.05, WHITE, 1.0, b.pick(7, 5, 4))
        b.block((-2.05, -1.8), (-0.65, 0.65), (roof + 1.15, roof + 1.27), WHITE)
        b.rod((-1.95, 0, roof + 0.95), (-1.95, 0, roof + 2.4), 0.035, WHITE)
        for y in (0.8, -0.8):
            b.rope((-1.95, y, roof + 0.95), (-2.2, y * 1.05, roof + 3.2), 0.012, "steel_white")
        if level < 2:
            b.rod((0.4, 0.5, roof), (0.4, 0.5, roof + 0.18), 0.04, STEEL)
            b.rod((0.32, 0.5, roof + 0.26), (0.55, 0.5, roof + 0.26), 0.11, STEEL, sides=8)
            for sign in (1, -1):
                b.lifebuoy((-2.75, sign * 0.95, z + 0.55), (-1, 0, 0), 0.32)
        # A rail that one can hold on to on the way forward, and round the stern
        for sign in (1.0, -1.0):
            along = np.linspace(0.36, 0.97, b.pick(9, 7, 5))
            b.railing(hull.at(along, up=np.ones(len(along)), side=sign) - np.array([0, sign * 0.16, 0]) * (along[:, None] < 0.95), 0.95, wires=(0.5, 1.0), paint=("steel_painted", "steel_yellow"), thick=0.018)
            along = np.linspace(0.02, 0.22, 4)
            b.railing(hull.at(along, up=np.ones(4), side=sign) - (0, sign * 0.16, 0), 0.85, thick=0.018)
            for one in (0.2, 0.36, 0.52):
                b.tyre(hull.at(one, z=0.62, side=sign) + (0, sign * 0.13, 0), (0, sign, 0), 0.33, 0.11)
        b.block((-4.9, -3.7), (-0.8, 0.8), (z - 0.02, z + 0.5), ("steel_painted", "steel_orange"), 0.75, top=(0.06, 0.06))
        b.rust(hull, [(sign, along, high, wide, long) for sign in (1.0, -1.0) for along, high, wide, long in ((0.88, 1.35, 0.4, 0.95), (0.47, 0.95, 0.45, 0.7), (0.14, 0.9, 0.4, 0.6))], 0.9)
        b.name_astern(hull, ("LOTSE 2", "MÖWENKAI"), 0.78, 0.17, bulge=0.05)
        b.bollards(5.3, 0.28, on(5.3))
        b.bollards(-5.7, 1.35, on(-5.7))
        return b.done()

    # ---- Boats for pleasure

    def yacht(self, level, stripe, cover, name=None, sails=False, heel=0.0, canvas="paint_white"):
        """10 m long, with a mast of 13 m. It lies at a jetty, with its sail under a cover, or it sails."""
        b = Boat(self, level)
        hull = Hull((-4.2, -4.9), (4.3, 5.1), [(0, 0.75), (0.2, 1.2), (0.45, 1.42), (0.7, 1.05), (0.88, 0.45), (1, 0.0)], [(0, 1.15), (0.2, 1.48), (0.45, 1.65), (0.7, 1.35), (0.88, 0.68), (1, 0.03)],
                    [(0, 0.95), (0.4, 0.93), (0.7, 1.05), (1, 1.32)], ((0, 0.6), (0.6, 0.55), (1, 1.1)))
        b.sides_of(hull, "paint_white", 6.0 + len(stripe), stripe=stripe, boot=0.13, below="steel_blue", weed=0.07, top=(stripe, 0.86))
        b.transom(hull, ("hull_paint", "paint_white"), 6.0, 0.10, stripe=stripe, boot=0.13)
        b.rail(hull, SPAR, 0.07, 0.05, 1.5, inset=0.05)
        s, deck = b.deck(hull, 0.02, ("planks_grey", "planks_raw"), 1.05, camber=0.06)
        xs = hull.at(s, up=np.ones(len(s)))
        on = lambda x: float(np.interp(x, xs[:, 0], deck)) + 0.04
        gel, alu = ("steel_painted", "paint_white"), ("steel_painted", "zinc")
        b.cabin((-1.1, 2.6), 0.95, (on(0.5) - 0.06, on(0.5) + 0.42), gel, (0.0, -0.75), 0.16, [("side", [(0.07, 0.3, 0.42, 0.74), (0.48, 0.3, 0.74, 0.74)])], over=0.0, thick=0.03, frame=alu)
        # The cockpit: a dark well with seats round it
        z = on(-2.6)
        b.quad([(-4.1, -0.62, z + 0.03), (-1.2, -0.62, z + 0.03), (-1.2, 0.62, z + 0.03), (-4.1, 0.62, z + 0.03)], ("planks_grey", "planks_raw"), 0.35, sees=0.35, across=True)
        for y in (0.78, -0.78):
            b.block((-4.2, -1.2), (y - 0.14, y + 0.14), (z, z + 0.26), gel, 0.95)
        if level < 2:
            q = np.linspace(0, 2 * np.pi, 15)
            b.tube(np.array([-3.4, 0, z + 0.62]) + np.column_stack([0 * q, 0.4 * np.cos(q), 0.4 * np.sin(q)]), 0.016, alu, sides=4, ends=False)
            b.rod((-3.35, 0, z), (-3.35, 0, z + 0.62), 0.07, gel)
            for y in (0.72, -0.72):
                b.rod((-1.9, y, z + 0.26), (-1.9, y, z + 0.42), 0.07, alu, sides=8)
        # A hood of cloth over the way down
        y = np.linspace(-1, 1, b.pick(9, 7, 5))
        arcs = [np.stack([np.full(len(y), x), 0.92 * y * wide, on(-0.9) + 0.38 + high * (1 - np.abs(y) ** 3)], -1) for x, wide, high in ((-0.1, 0.9, 0.08), (-0.6, 1.0, 0.62), (-1.35, 1.02, 0.66))]
        b.grid(np.array(arcs), ("cloth", cover), both=True, sees=0.85)
        # Rig: mast, spreaders, stays, boom
        mast, head = 0.75, 13.0
        b.rod((mast, 0, on(0.7) + 0.35), (mast - 0.1, 0, head), (0.075, 0.055), alu, 1.2, b.pick(8, 6, 4))
        tip = np.array([mast - 0.1, 0, head - 0.1])
        for sign in (1, -1):
            chain = np.array([0.55, sign * 1.52, on(0.5)])
            for high, wide in ((5.4, 0.85), (9.0, 0.6)):
                end = np.array([mast - 0.15, sign * wide, high])
                b.rod((mast - 0.04, 0, high - 0.05), end, 0.022, alu)
            b.rope(chain, (mast - 0.15, sign * 0.85, 5.4), 0.008)
            b.rope((mast - 0.15, sign * 0.85, 5.4), (mast - 0.15, sign * 0.6, 9.0), 0.008)
            b.rope((mast - 0.15, sign * 0.6, 9.0), tip, 0.008)
            b.rope(chain + (0.3, 0, 0), (mast - 0.05, 0, 5.3), 0.008)
        stay = np.array([4.9, 0, 1.4])
        b.rope(stay, tip, 0.010)
        b.rope((-4.8, 0, 1.0), tip, 0.008)
        boom = np.array([-3.4, (0.9 if sails else 0.0), 2.35])
        gooseneck = np.array([mast - 0.12, 0, 2.2])
        b.rod(gooseneck, boom, 0.055, alu, 1.2, b.pick(7, 5, 4))
        if sails:
            b.cloth(gooseneck + (0, 0, 0.12), boom + (0.05, 0, 0.1), tip - (0.02, 0, 0.15), 0.42, ("cloth", canvas), (13, 8))
            b.cloth(stay + (tip - stay) * 0.04, (0.15, 1.25, 1.55), stay + (tip - stay) * 0.90, 0.50, ("cloth", canvas), (12, 7))
        else:
            b.furled(gooseneck + (0, 0, 0.17), boom + (0.15, 0, 0.13), 0.19, ("cloth", cover), 7)
            b.rope(boom, tip, 0.007, "rope_nylon")
            # The jib rolled round its stay
            a = stay + (tip - stay) * np.linspace(0.05, 0.90, 7)[:, None]
            b.tube(a, 0.055 * np.array([0.7, 1.35, 1.3, 1.1, 0.95, 0.8, 0.4]), ("cloth", "canvas_white"), 1.0, b.pick(7, 5, 4))
            for sign in (1.0, -1.0):
                for along in (0.28, 0.47, 0.64):
                    b.fender(hull.at(along, z=0.48, side=sign) + (0, sign * 0.13, 0), 0.6, 0.11, ("plastic_worn", "plastic_white"), hull.at(along, up=1.0, side=sign) + (0, 0, 0.3))
        for sign in (1.0, -1.0):
            along = np.linspace(0.03, 0.93, b.pick(8, 7, 5))
            b.railing(hull.at(along, up=np.ones(len(along)), side=sign) - (0, sign * 0.06, 0), 0.58, thick=0.011, paint=alu)
        b.railing([hull.at(0.93, up=1.0, side=1.0) - (0, 0.06, 0), (5.0, 0, 1.38), hull.at(0.93, up=1.0, side=-1.0) + (0, 0.06, 0)], 0.62, thick=0.014, paint=alu)
        b.railing([hull.at(0.03, up=1.0, side=1.0) - (0, 0.06, 0), hull.at(0.03, up=1.0, side=-1.0) + (0, 0.06, 0)], 0.58, thick=0.014, paint=alu)
        if level < 2 and not sails:
            b.lifebuoy((-4.72, 0.55, 1.35), (-1, 0, 0), 0.27)
        if name:
            b.name(hull, name, 0.30, 0.50, 0.17, stripe)
            b.name_astern(hull, (name, "MÖWENKAI"), 0.62, 0.13, stripe, 0.10)
        return b.done(heel)

    def rowing(self, level, paint, inside, oars=True):
        """4.2 m, of planks that overlap, open, with three seats."""
        b = Boat(self, level)
        hull = Hull((-1.75, -2.0), (1.75, 2.15), [(0, 0.38), (0.3, 0.60), (0.6, 0.55), (0.85, 0.24), (1, 0.0)], [(0, 0.58), (0.3, 0.78), (0.6, 0.75), (0.85, 0.42), (1, 0.02)],
                    [(0, 0.50), (0.4, 0.42), (0.7, 0.48), (1, 0.72)], ((0, 0.6), (0.6, 0.6), (1, 1.0)))
        b.sides_of(hull, paint, 1.0, strakes=b.pick(6, 5, 3), planked=True, below="wood_grey", weed=0.05)
        b.transom(hull, ("planks_painted", paint), 1.0, 0.03, across=True)
        b.rail(hull, SPAR, 0.07, 0.05, 1.3, inset=0.03)
        s, deck = b.deck(hull, 0.31, WOOD, 0.75, inside=("planks_painted", inside), camber=-0.03, thick=0.025)
        # Its ribs, its seats, and the oars that lie on them
        for along in np.linspace(0.1, 0.88, b.pick(9, 0, 0)):
            for sign in (1.0, -1.0):
                high = hull.high(along)
                p = np.array([hull.at(along, z=high * v, out=-0.04, side=sign) for v in (0.12, 0.4, 0.7, 0.98)])
                b.tube(p, 0.016, SPAR, 1.2, 4, ends=False)
        for x, along in ((-1.55, 0.09), (-0.35, 0.40), (0.75, 0.70)):
            half = float(hull.at(along, z=0.27)[1]) - 0.02
            b.block((x - 0.13, x + 0.13), (-half, half), (0.27, 0.30), SPAR, 1.5, across=False)
        if oars:
            for y, turn in ((0.18, 0.03), (-0.12, -0.05)):
                a, c = np.array([-1.65, y, 0.35]), np.array([0.70, y + turn * 3, 0.37])
                b.rod(a, c, 0.022, SPAR, 1.8, b.pick(6, 5, 3))
                b.block((c[0], c[0] + 0.5), (c[1] - 0.07, c[1] + 0.07), (0.355, 0.38), SPAR, 1.8)
        b.coil((1.35, 0.0, 0.30), 0.14)
        if level < 2:
            for sign in (1.0, -1.0):
                b.rod(hull.at(0.55, up=1.0, side=sign) - (0, sign * 0.03, 0), hull.at(0.55, up=1.0, side=sign) + (0, -sign * 0.03, 0.14), 0.014, ("rust", "rust_old"), sides=5)
        return b.done()

    def inflatable(self, level, paint="steel_grey"):
        """4.6 m, with a hard floor, a console and an outboard motor."""
        b = Boat(self, level)
        half, n = 0.78, b.pick(21, 13, 9)
        t = np.linspace(0, 1, n)
        # The tube goes forward, round the bow, and back.
        side = np.array([(-2.35, half, 0.24), (-1.2, half, 0.23), (0.2, half, 0.24), (1.2, half * 0.92, 0.29), (1.85, half * 0.55, 0.38), (2.12, 0.0, 0.44)])
        path = np.concatenate([side, side[-2::-1] * (1, -1, 1)])
        far = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
        p = np.column_stack([curve(np.column_stack([far / far[-1], path[:, i]]), t) for i in range(3)])
        r = np.full(n, 0.235)
        ends = np.concatenate([[p[0] - (0.28, 0, 0)], p, [p[-1] - (0.28, 0, 0)]])
        b.tube(ends, np.concatenate([[0.05], r, [0.05]]), ("rubber_old", paint), 1.0, b.pick(12, 8, 6))
        # A strip that rubs, a rope to hold on to
        out = unit(np.column_stack([np.gradient(p[:, 1]), -np.gradient(p[:, 0]), np.zeros(n)]))
        out *= np.sign((out * (p - (0, 0, 0))).sum(1) + 1e-9)[:, None]
        b.tube(p + out * 0.225, 0.045, ("rubber_old", "rubber"), 1.5, b.pick(6, 5, 3), ends=False)
        if level < 2:
            wave = 0.05 * np.abs(np.sin(np.arange(n) * 1.3))
            b.tube(p + out * 0.16 + np.column_stack([0 * wave, 0 * wave, 0.20 - wave]), 0.012, ("cloth", "rope_nylon"), sides=3, ends=False)
        b.quad([(-2.2, -0.6, 0.17), (1.3, -0.6, 0.17), (1.3, 0.6, 0.17), (-2.2, 0.6, 0.17)], ("steel_painted", "steel_grey"), 0.7, sees=0.55)
        b.quad([(1.3, -0.6, 0.17), (2.0, -0.12, 0.30), (2.0, 0.12, 0.30), (1.3, 0.6, 0.17)], ("steel_painted", "steel_grey"), 0.7, sees=0.55)
        b.block((-2.12, -2.02), (-0.6, 0.6), (-0.1, 0.5), ("steel_painted", "steel_grey"))
        b.block((-0.25, 0.2), (-0.32, 0.32), (0.17, 0.85), WHITE, top=(0.07, 0.03))
        b.quad([(0.12, -0.27, 0.84), (0.12, 0.27, 0.84), (-0.02, 0.24, 1.15), (-0.02, -0.24, 1.15)], ("glass", "glass"), both=True)
        b.block((-1.15, -0.65), (-0.34, 0.34), (0.17, 0.56), ("cloth", "steel_graphite"), 1.0, top=(0.03, 0.03))
        # The motor: hood, leg, clamp, screw's plate
        b.block((-2.62, -2.12), (-0.17, 0.17), (0.62, 1.12), ("steel_painted", "iron"), 1.0, top=(0.08, 0.05))
        b.block((-2.64, -2.10), (-0.18, 0.18), (0.72, 0.78), WHITE, 0.9)
        b.block((-2.45, -2.25), (-0.07, 0.07), (-0.45, 0.65), ("steel_painted", "iron"), 0.9)
        b.coil((1.35, 0.1, 0.2), 0.17, "rope_nylon")
        return b.done()

    # ---- Where they lie

    def jetty(self, level):
        """12 m of planks along x on floats, between two piles. The planks are 0.55 m above the water."""
        b = Boat(self, level)
        width, long = 1.1, 6.0
        count = b.pick(60, 24, 1)
        step = 2 * long / count
        for i in range(count):
            x = -long + i * step
            b.quad([(x, -width, 0.55), (x + step - (0.02 if level < 2 else 0), -width, 0.55), (x + step - (0.02 if level < 2 else 0), width, 0.55), (x, width, 0.55)], WOOD, self.k.rng.uniform(0.85, 1.12) if level < 2 else 1.0, sees=0.92, across=level == 2)
        b.quad([(-long, -width + 0.05, 0.52), (long, -width + 0.05, 0.52), (long, width - 0.05, 0.52), (-long, width - 0.05, 0.52)], WOOD, 0.15, sees=0.2)
        for y in (width, -width):
            sign = np.sign(y)
            b.block((-long, long), sorted((y - sign * 0.10, y)), (0.36, 0.57), ("timber_beam", "timber_beam"), 0.9)
            for x in (-4.6, -1.55, 1.55, 4.6):
                b.block((x - 1.1, x + 1.1), sorted((y - sign * 0.75, y - sign * 0.06)), (-0.4, 0.36), ("plastic_worn", "concrete_old"), 0.7, sees=0.55)
                b.block((x - 1.12, x + 1.12), sorted((y - sign * 0.4, y - sign * 0.045)), (-0.4, 0.07), ("weed", "algae"), 1.1, sees=0.5)
            for x in (-3.8, 0.4, 4.4) if level < 2 else ():
                b.rod((x - 0.16, y - sign * 0.2, 0.68), (x + 0.16, y - sign * 0.2, 0.68), 0.03, ("steel_painted", "galvanised"))
                b.rod((x, y - sign * 0.2, 0.55), (x, y - sign * 0.2, 0.68), 0.03, ("steel_painted", "galvanised"))
        for x in (-5.0, 5.0):
            for sign in (1,):
                y = sign * (width + 0.2)
                b.rod((x, y, -0.8), (x, y, 2.6), 0.16, ("rust", "rust_old"), 1.0, b.pick(12, 8, 6))
                b.rod((x, y, -0.8), (x, y, 0.45), 0.18, ("weed", "algae"), 1.1, b.pick(12, 8, 6))
                b.rod((x, y, 2.6), (x, y, 2.72), (0.19, 0.05), WHITE, 1.0, b.pick(12, 8, 6))
                b.block((x - 0.28, x + 0.28), (y - 0.3, y + 0.26), (0.40, 0.50), ("steel_painted", "galvanised"))
        return b.done()

    def gangway(self, level):
        """From the edge of the quay at x 0, 1.70 m above the water, down to the planks of a jetty 6 m further."""
        b = Boat(self, level)
        a, c = np.array([0, 0, 1.70]), np.array([6.0, 0, 0.62])
        way = c - a
        for y in (0.45, -0.45):
            off = np.array([0, y, 0])
            b.rod(a + off, c + off, 0.045, ("steel_painted", "galvanised"))
            b.railing([a + off + way * s for s in np.linspace(0, 1, b.pick(7, 5, 3))], 0.95, paint=("steel_painted", "galvanised"), thick=0.02)
        b.quad([a + (0, -0.45, 0.03), c + (0, -0.45, 0.03), c + (0, 0.45, 0.03), a + (0, 0.45, 0.03)], WOOD, n=b.pick(8, 4, 1), sees=0.9)
        b.quad([a + (0, 0.45, -0.03), c + (0, 0.45, -0.03), c + (0, -0.45, -0.03), a + (0, -0.45, -0.03)], WOOD, 0.4, sees=0.3)
        return b.done()

    def line(self, level, long, rise, sag):
        """A mooring line, `long` m along x from a bollard, that rises by `rise` m to the boat."""
        b = Boat(self, level)
        # Taut from the bollard over the edge of the quay, and hanging only from there on.
        taut = 1.8 / long
        s = np.concatenate([[0], np.linspace(taut, 1, b.pick(12, 7, 5))])
        t = np.maximum(0, (s - taut) / (1 - taut))
        p = np.column_stack([long * s, 0 * s, rise * s - sag * 4 * t * (1 - t)])
        b.tube(p, b.pick(0.02, 0.02, 0.026), ("cloth", "rope_nylon"), 0.85, b.pick(6, 4, 3), ends=False)
        if level == 0:
            q = np.linspace(0, 2 * np.pi, 13)
            b.tube(np.column_stack([0.17 * np.cos(q), 0.17 * np.sin(q), -0.06 + 0 * q]), 0.026, ("cloth", "rope_nylon"), 0.85, 5, ends=False)
        return b.done()


def on_wall(self, x, half, z, name, kit, colour="steel_blue"):
    """A name on both long walls of a house."""
    high = z[1] - z[0]
    wide = min(NAMES_WIDE[name] * high, x[1] - x[0] - 0.3)
    middle = (x[0] + x[1]) / 2
    for sign in (1, -1):
        xs = np.linspace(middle + sign * wide / 2, middle - sign * wide / 2, 2)
        p = np.array([[(one, sign * half, zz) for zz in z] for one in xs])
        self.grid(p, (kit.marks, colour), inner=p * (1, 0, 1), uv=uv_in(box_of(name), 2, 2))


Boat.on_wall = on_wall


def make(k):
    m = Boats(k)
    # From the car, a small boat shows its last shape and a ship its middle one. So of several paints one has the finest shape, which
    # only a camera on the quay sees. Without a last shape, a ship keeps its first one up to 7 times its height, and goes at 37 times.
    three = lambda one, *rest, **more: [one(level, *rest, **more) for level in range(3)]
    two = lambda one, *rest, **more: [one(1, *rest, **more), one(2, *rest, **more), None]
    small = lambda one, *rest, **more: [one(1, *rest, **more)] + [one(2, *rest, **more)] * 2
    far = lambda one, *rest, **more: [one(2, *rest, **more)] * 3
    return {
        "schooner_a": three(m.schooner, "wood_blue", "WINDSBRAUT", 0.0), "schooner_b": two(m.schooner, "door_green", "NEBELKRÄHE", 2.0),
        "schooner_c": two(m.schooner, "wood_white", "STURMMÖWE", 4.0, trim="wood_red"),
        "schooner_sails": far(m.schooner, "timber_tarred", "NEBELKRÄHE", 1.0, True),
        "cutter_a": three(m.cutter, "steel_blue", "DÜNENKIND", "MK 14", 1, "rope_hemp"), "cutter_b": small(m.cutter, "steel_green", "SANDDORN", "MK 27", 2, "canvas"),
        "cutter_c": small(m.cutter, "steel_oxide", "PLATTFISCH", "MK 31", 3, "rope_hemp"),
        "tug": small(m.tug), "pilot": small(m.pilot),
        "yacht_a": three(m.yacht, "wood_blue", "cloth_blue", "LEICHTSINN"), "yacht_b": small(m.yacht, "wood_red", "canvas", "FLAUTE"),
        "yacht_sails_a": far(m.yacht, "wood_blue", "cloth_blue", None, True, -0.20), "yacht_sails_b": far(m.yacht, "door_green", "canvas", None, True, -0.12, "canvas"),
        "rowing_a": three(m.rowing, "wood_green", "paint_ivory"), "rowing_b": small(m.rowing, "varnish", "varnish", False),
        "inflatable": three(m.inflatable), "jetty": three(m.jetty), "gangway": small(m.gangway),
        "line_steep": small(m.line, 5, -0.9, 0.20), "line_down": small(m.line, 5, -0.35, 0.35), "line_up": small(m.line, 5, 0.55, 0.45), "long_up": small(m.line, 12, 0.65, 0.5),
    }
