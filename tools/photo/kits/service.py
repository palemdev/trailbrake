"""Vehicles that serve a race: race trucks with trailers, ambulance, recovery truck, fire engine and course car. All are our own designs.

The first half is for any vehicle, as plain functions: `from kits.service import tower, wheel, ...`. All is in m, and a vehicle stands
with its nose to +x, its right side to -y and its wheels on z 0. How one is made:

1. A closed body: `tower` stacks outlines over each other (cabs, boxes). The estate car and the van are those of the kit `paddock`.
2. `carved` cuts arches and windows out of it with Blender. What a cutter leaves behind has the cutter's paint, such as the glass.
3. `Skin` knows the finished surface. It lays windows' seals, lamps, seams and writing on it, however it is curved.
4. `wheel` turns a wheel, and `pillow`, `tube` and `ribbon` make the small things.
5. `Paint` says which sheet and colour a part has, and `dusty` puts dust on what is low.

Windows are the shared surface `glass`, and paint is `steel_painted`: the game gives them their gloss, so no sheet has a reflection in it.
"""
import bpy
import numpy as np
from mathutils import Vector
from mathutils.bvhtree import BVHTree

from lib.files import SIDE
from lib.shapes import moved, shape, together, unit
from lib.solids import FOOT, Solids

from kits.paddock import CARS, LAMPS, RIMS, Area, Body, Things, mirrored, paint_vehicles, sheet_of


# ---- For any vehicle: colours

class Paint:
    """What a part is covered with. `uv` is None for a sheet that repeats, `wide` m of it at a time, or it takes places and normals
    and gives uv. `dust` is how much of the vehicle's dust it gets, and `sees` how much of the sky, if that isn't clear from its height. `pale` is how
    bright the sheet is there: 0.2 for a shared surface, and 1 for white."""

    def __init__(self, sheet, colour, wide=2.0, uv=None, dust=1.0, sees=None, pale=0.2):
        self.sheet, self.colour, self.wide, self.uv, self.dust, self.sees, self.pale = sheet, np.asarray(colour, float), wide, uv, dust, sees, pale

    def but(self, **more):
        new = Paint(self.sheet, self.colour, self.wide, self.uv, self.dust, self.sees, self.pale)
        for name, value in more.items():
            setattr(new, name, np.asarray(value, float) if name == "colour" else value)
        return new


def dusty(place, normal, much, high=1.35):
    """How much dust lies there, from 0 to 1: on what is low, behind wheels, and a little on what looks up."""
    x, y, z = np.moveaxis(place, -1, 0)
    cloud = 0.5 + 0.25 * np.sin(x * 2.3 + y * 1.7) + 0.25 * np.sin(x * 5.1 - z * 3.0 + 1.0)
    low = np.clip(1 - z / high, 0, 1) ** 1.15 * (0.62 + 0.5 * cloud)
    return np.clip(much * (low + 0.10 * np.clip(normal[..., 2], 0, 1)), 0, 0.9)


def finished(corners, triangles_paint, paints, dust, smooth=38):
    """From triangles (n, 3, 3) and the number of each one's paint to a shape. Edges sharper than `smooth` degrees stay edges."""
    p = np.asarray(corners, float)
    flat = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    good = np.linalg.norm(flat, axis=1) > 1e-9
    p, flat, paint = p[good], flat[good], np.asarray(triangles_paint)[good]
    n = smoothed(p, flat, smooth)
    return painted(p, n, paint, paints, dust)


def smoothed(p, flat, smooth):
    """A normal for each corner of each triangle, over all triangles there that look nearly the same way."""
    way = unit(flat)
    _, place = np.unique(np.round(p.reshape(-1, 3), 4), axis=0, return_inverse=True)
    place = place.reshape(-1)
    order = np.argsort(place, kind="stable")
    begin = np.flatnonzero(np.diff(place[order], prepend=-1))
    count = np.diff(np.append(begin, len(order)))
    out, least = np.zeros((len(place), 3)), np.cos(np.radians(smooth))
    for size in np.unique(count):
        group = order[begin[count == size][:, None] + np.arange(size)]
        f = group // 3
        alike = np.einsum("gik,gjk->gij", way[f], way[f]) > least
        out[group] = np.einsum("gij,gjk->gik", alike.astype(float), flat[f])
    return unit(out).reshape(-1, 3, 3)


def painted(p, n, paint, paints, dust):
    parts = []
    for number in np.unique(paint):
        one, mine = paints[number], paint == number
        c, m = p[mine], n[mine]
        if one.uv is None:
            # Each triangle from the side that it looks to most.
            most = np.abs(np.cross(c[:, 1] - c[:, 0], c[:, 2] - c[:, 0])).argmax(1)[:, None, None]
            across = np.where(most == 0, c[..., 1:2], c[..., 0:1])[..., 0]
            up = np.where(most == 2, c[..., 1:2], c[..., 2:3])[..., 0]
            uv = np.stack([across, -up], -1) / one.wide
            uv -= np.floor(uv.reshape(-1, 2).min(0))
        else:
            uv = one.uv(c, m)
        c, m, uv = c.reshape(-1, 3), m.reshape(-1, 3), uv.reshape(-1, 2)
        much = dusty(c, m, one.dust)[:, None]
        colour = one.colour * (1 - much) + np.asarray(dust) * 0.2 / one.pale * much
        sees = np.clip(0.62 + 0.30 * c[:, 2:3], 0.45, 0.97) * (1 - 0.45 * np.clip(-m[:, 2:3], 0, 1)) if one.sees is None else one.sees
        rows = np.concatenate([c, uv, m, np.broadcast_to(sees, (len(c), 1)), colour], 1)
        _, first, back = np.unique(np.round(rows, 3), axis=0, return_index=True, return_inverse=True)
        r, t = rows[first], back.reshape(-1, 3)
        t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 0] != t[:, 2])]
        if len(t):
            parts.append(shape(r[:, :3], np.clip(r[:, 3:5], 0, 15.9), r[:, 5:8], r[:, 8:9], r[:, 9:12], one.sheet, 1, t))
    return together(parts)


# ---- For any vehicle: bodies

def even(x, y, at):
    """A curve through points that never swings beyond them (Fritsch and Carlson). `y` may have several columns."""
    x, y, at = np.asarray(x, float), np.asarray(y, float), np.asarray(at, float)
    y = y[:, None] if y.ndim == 1 else y
    h, d = np.diff(x)[:, None], np.diff(y, axis=0) / np.diff(x)[:, None]
    m = np.zeros_like(y)
    m[0], m[-1] = d[0], d[-1]
    if len(x) > 2:
        w1, w2 = 2 * h[1:] + h[:-1], h[1:] + 2 * h[:-1]
        with np.errstate(divide="ignore", invalid="ignore"):
            mean = (w1 + w2) / (w1 / d[:-1] + w2 / d[1:])
        m[1:-1] = np.where(d[:-1] * d[1:] > 0, mean, 0)
    i = np.clip(np.searchsorted(x, at, "right") - 1, 0, len(x) - 2)
    t = np.clip((at - x[i]) / h[i, 0], 0, 1)[:, None]
    got = (1 + 2 * t) * (1 - t) ** 2 * y[i] + t * (1 - t) ** 2 * h[i] * m[i] + t * t * (3 - 2 * t) * y[i + 1] + t * t * (t - 1) * h[i] * m[i + 1]
    return got[:, 0] if got.shape[1] == 1 else got


def rounded(corners, radii, steps=4):
    """A flat outline, counterclockwise, with a radius for each corner, and the same count of points for each."""
    c = np.asarray(corners, float)
    radii = np.broadcast_to(radii, len(c))
    out = []
    for i, r in enumerate(radii):
        a, b = unit(c[i - 1] - c[i]), unit(c[(i + 1) % len(c)] - c[i])
        half = np.arccos(np.clip(a @ b, -1, 1)) / 2
        far = r / np.tan(half)
        middle = c[i] + unit(a + b) * r / np.sin(half)
        begin, end = c[i] + a * far - middle, c[i] + b * far - middle
        for t in np.linspace(0, 1, steps + 1) if steps else [0.5]:
            way = begin * (1 - t) + end * t
            out.append(middle + unit(way) * r if steps else c[i])
    return np.array(out)


def finer(levels, at):
    """The levels of a `tower` at other heights, on a smooth curve through the given ones."""
    levels = np.asarray(levels, float)
    return np.column_stack([at, even(levels[:, 0], levels[:, 1:], at)])


def lofted(rings):
    """A closed body through rings (k, m, 3) with the same count of points, each counterclockwise as seen from where they go to."""
    rings = np.asarray(rings, float)
    k, m = rings.shape[:2]
    at = np.arange(k * m).reshape(k, m)
    faces = [(at[i, j], at[i, (j + 1) % m], at[i + 1, (j + 1) % m], at[i + 1, j]) for i in range(k - 1) for j in range(m)]
    return rings.reshape(-1, 3), [tuple(map(int, f)) for f in faces] + [tuple(map(int, at[0, ::-1])), tuple(map(int, at[-1]))]


def tower(levels, steps=4, bow=0.0):
    """Outlines over each other. A level is z, x at the back, x at the front, half its width, and the radius of the corners at the back
    and at the front. `bow` is how far the middle of the front stands out."""
    rings = []
    for z, back, front, half, r_back, r_front in levels:
        ring = rounded([(back, -half), (front, -half), (front, half), (back, half)], [r_back, r_front, r_front, r_back], steps)
        if bow:
            # More points across the front, for a curve that light runs along.
            a, b = 2 * (steps + 1), 2 * (steps + 1)
            y = np.linspace(ring[a - 1, 1], ring[b, 1], 5)[1:-1]
            ring = np.concatenate([ring[:a], np.column_stack([np.full(3, front), y]), ring[b:]])
            share = np.clip((ring[:, 0] - front + 0.6) / 0.6, 0, 1)
            ring[:, 0] -= share * bow * (ring[:, 1] / half) ** 2
        rings.append(np.column_stack([ring, np.full(len(ring), z)]))
    return lofted(rings)


def pillow(x, y, z, r=0.03, steps=2):
    """A box with rounded edges."""
    x, y, z = sorted(x), sorted(y), sorted(z)
    r = min(r, (x[1] - x[0]) / 2.01, (y[1] - y[0]) / 2.01, (z[1] - z[0]) / 2.01)
    levels = []
    turns = np.linspace(0, np.pi / 2, max(steps, 1) + 1)
    for up in (0, 1):
        for q in turns if up == 0 else turns[::-1]:
            inset = r * (1 - np.sin(q))
            levels.append((z[0] + r * (1 - np.cos(q)) if up == 0 else z[1] - r * (1 - np.cos(q)), inset))
    rings = []
    for height, inset in levels:
        own = max(r - inset, 1e-3)
        ring = rounded([(x[0] + inset, y[0] + inset), (x[1] - inset, y[0] + inset), (x[1] - inset, y[1] - inset), (x[0] + inset, y[1] - inset)], own, max(steps, 1))
        rings.append(np.column_stack([ring, np.full(len(ring), height)]))
    return lofted(rings)


def tube(points, radius, sides=8):
    """Round, along some points. Its ends are closed."""
    p = np.asarray(points, float)
    way = unit(np.gradient(p, axis=0))
    side = unit(np.cross(way, (0, 0, 1.0) if np.abs(way[:, 2]).max() < 0.95 else (0.31, 0.95, 0.0)))
    up = np.cross(side, way)
    q = np.arange(sides) / sides * 2 * np.pi
    radius = np.broadcast_to(radius, len(p))
    return lofted([a + r * (np.cos(q)[:, None] * s + np.sin(q)[:, None] * u) for a, s, u, r in zip(p, side, up, radius)][::-1])


def moved_by(body, by=(0, 0, 0), flip=False, turn=None):
    """A body elsewhere. `flip` mirrors it to the other side, and `turn` turns it about y, in rad."""
    p, faces = np.array(body[0], float), body[1]
    if turn:
        c, s = np.cos(turn), np.sin(turn)
        p = np.column_stack([c * p[:, 0] + s * p[:, 2], p[:, 1], -s * p[:, 0] + c * p[:, 2]])
    p = p + by
    if flip:
        p, faces = p * (1, -1, 1), [f[::-1] for f in faces]
    return p, faces


def split(body, paint=0):
    """Its triangles, and each one's paint, for `finished`."""
    p, faces = body
    t = np.array([(f[0], f[i], f[i + 1]) for f in faces for i in range(1, len(f) - 1)])
    return p[t], np.full(len(t), paint)


def thing_of(body, paint=0, paints=1):
    mesh = bpy.data.meshes.new("body")
    mesh.from_pydata([tuple(v) for v in body[0]], [], body[1])
    mesh.validate()
    for number in range(paints):
        mesh.materials.append(bpy.data.materials.get(f"paint {number}") or bpy.data.materials.new(f"paint {number}"))
    mesh.polygons.foreach_set("material_index", np.full(len(mesh.polygons), paint, np.int32))
    thing = bpy.data.objects.new("body", mesh)
    bpy.context.scene.collection.objects.link(thing)
    return thing


def carved(body, cutters, paints, paint=0):
    """The body without what is in the cutters, a list of closed bodies, each with the number of the paint that it leaves."""
    thing = thing_of(body, paint, paints)
    knives = [thing_of(cutter, number, paints) for cutter, number in cutters]
    for knife in knives:
        cut = thing.modifiers.new("cut", "BOOLEAN")
        cut.operation, cut.solver, cut.object = "DIFFERENCE", "EXACT", knife
    bpy.context.view_layer.update()
    mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    mesh.calc_loop_triangles()
    v = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", v)
    t, m = np.empty(len(mesh.loop_triangles) * 3, np.int32), np.empty(len(mesh.loop_triangles), np.int32)
    mesh.loop_triangles.foreach_get("vertices", t)
    mesh.loop_triangles.foreach_get("material_index", m)
    for one in [thing, *knives]:
        bpy.data.objects.remove(one)
    return v.reshape(-1, 3).astype(float)[t.reshape(-1, 3)], m


# ---- For any vehicle: what lies on a body

VIEWS = {"right": ((0, -1, 0), (1, 0, 0), (0, 0, 1)), "left": ((0, 1, 0), (-1, 0, 0), (0, 0, 1)),
         "front": ((1, 0, 0), (0, 1, 0), (0, 0, 1)), "back": ((-1, 0, 0), (0, -1, 0), (0, 0, 1)), "top": ((0, 0, 1), (1, 0, 0), (0, 1, 0))}


class Skin:
    """A body's surface, to lay things on. Places on it are flat ones as seen from a side: `right` and `left` have x and z, `front` and
    `back` y and z, and `top` x and y, always those of the vehicle, so that a mirrored thing needs only the other side's name."""

    def __init__(self, body):
        self.tree = BVHTree.FromPolygons([Vector(v) for v in body[0]], body[1])

    def on(self, view, flat, lift=0.004):
        """The places on the surface, `lift` m above it."""
        out_of = np.array(VIEWS[view][0], float)
        flat = np.asarray(flat, float).reshape(-1, 2)
        place = np.zeros((len(flat), 3))
        axes = {"right": (0, 2), "left": (0, 2), "front": (1, 2), "back": (1, 2), "top": (0, 1)}[view]
        place[:, axes[0]], place[:, axes[1]] = flat[:, 0], flat[:, 1]
        got = []
        for one in place:
            hit, normal, _, _ = self.tree.ray_cast(Vector(one + out_of * 30), Vector(-out_of))
            if hit is None:
                near = self.tree.find_nearest(Vector(one + out_of * 1.5))
                hit, normal = near[0], near[1]
            normal = np.array(normal)
            normal = normal if normal @ out_of > 0 else -normal
            got.append(np.array(hit) + unit(normal + 0.5 * out_of) * lift)
        return np.array(got)

    @staticmethod
    def order(view, flat):
        """Counterclockwise as one sees them from that side."""
        flat = np.asarray(flat, float)
        area = (flat[:, 0] * np.roll(flat[:, 1], -1) - flat[:, 1] * np.roll(flat[:, 0], -1)).sum()
        return flat if (area > 0) == (view in ("right", "front", "top")) else flat[::-1]

    def patch(self, view, outline, radius=0.0, lift=0.004, rings=1, steps=3):
        """Something flat with this outline, which follows the surface. More `rings` for more curve."""
        flat = rounded(self.order(view, outline), radius, steps) if radius else dense(self.order(view, outline), 0.5)
        middle = flat.mean(0)
        shares = np.linspace(1, 0, rings + 1)[:-1]
        places = np.concatenate([self.on(view, middle + (flat - middle) * share, lift) for share in shares] + [self.on(view, [middle], lift)])
        m = len(flat)
        faces = [(r * m + i, r * m + (i + 1) % m, (r + 1) * m + (i + 1) % m, (r + 1) * m + i) for r in range(rings - 1) for i in range(m)]
        return places, faces + [((rings - 1) * m + i, (rings - 1) * m + (i + 1) % m, rings * m) for i in range(m)]

    def sheet(self, view, corners, lift=0.004, most=32):
        """The same with four corners and as few parts as its curve needs, so that it lies on the surface everywhere."""
        c = self.order(view, corners)
        flat = lambda a, b: ((1 - a) * (1 - b))[..., None] * c[0] + (a * (1 - b))[..., None] * c[1] + (a * b)[..., None] * c[2] + ((1 - a) * b)[..., None] * c[3]

        def laid(n, m):
            a, b = np.meshgrid(np.linspace(0, 1, n + 1), np.linspace(0, 1, m + 1), indexing="ij")
            return self.on(view, flat(a, b), lift).reshape(n + 1, m + 1, 3)
        fine = laid(most, most)

        # The points that any of a few lines along and across it needs.
        some = np.linspace(0, most, 5).astype(int)
        i, j = (np.array(sorted({one for at in some for one in needed(line[:, at], 0.6 * lift)})) for line in (fine, fine.transpose(1, 0, 2)))
        places, n, m = fine[np.ix_(i, j)], len(i) - 1, len(j) - 1
        at = np.arange((n + 1) * (m + 1)).reshape(n + 1, m + 1)
        return places.reshape(-1, 3), [(int(at[i, j]), int(at[i + 1, j]), int(at[i + 1, j + 1]), int(at[i, j + 1])) for i in range(n) for j in range(m)]

    def seal(self, view, outline, radius, wide=0.02, lift=0.005, steps=3):
        """A band round an outline, such as the rubber of a window."""
        flat = dense(rounded(self.order(view, outline), radius, steps), 0.03)
        n = np.roll(flat, -1, 0) - np.roll(flat, 1, 0)
        way = 1 if view in ("right", "front", "top") else -1
        out = unit(np.column_stack([n[:, 1], -n[:, 0]])) * way
        a, b = self.on(view, flat - out * 0.002, lift), self.on(view, flat + out * wide, lift)
        both, half = np.concatenate([a, b], 1), len(flat) // 2
        keep = needed(both[: half + 1]) + [half + i for i in needed(np.concatenate([both[half:], both[:1]]))][1:-1]
        a, b, m = a[keep], b[keep], len(keep)
        return np.concatenate([b, a]), [(i, (i + 1) % m, m + (i + 1) % m, m + i) for i in range(m)]

    def seam(self, view, points, wide=0.008, lift=0.003, step=0.03, closed=False):
        """A narrow band along some points: the gap round a door, a strip, a wiper."""
        points = np.asarray(points, float)
        points = np.concatenate([points, points[:1]]) if closed else points
        flat = np.concatenate([np.linspace(a, b, max(1, int(np.ceil(np.hypot(*(b - a)) / step))) + 1)[:-1] for a, b in zip(points[:-1], points[1:])] + [points[-1:]])
        n = unit(np.gradient(flat, axis=0))
        side = np.column_stack([-n[:, 1], n[:, 0]]) * wide / 2
        a, b = self.on(view, flat - side, lift), self.on(view, flat + side, lift)
        keep = needed(np.concatenate([a, b], 1), 0.4 * lift)
        a, b, m = a[keep], b[keep], len(keep)
        faces = [(i, i + 1, m + i + 1, m + i) for i in range(m - 1)]
        return np.concatenate([a, b]), faces if view in ("right", "front", "top") else [f[::-1] for f in faces]

    def cutter(self, view, outline, radius=0.05, deep=0.025, rings=2, steps=3):
        """For `carved`: a window whose glass lies `deep` below the surface and has its curve."""
        inner, faces = self.patch(view, outline, radius, -deep, rings, steps)
        outer, _ = self.patch(view, outline, radius, 0.12, rings, steps)
        m, n = len(rounded(outline, radius, steps)) if radius else len(dense(np.asarray(outline, float), 0.5)), len(inner)
        walls = [(i, (i + 1) % m, n + (i + 1) % m, n + i) for i in range(m)]
        return np.concatenate([inner, outer]), [f[::-1] for f in faces] + walls + [tuple(n + i for i in f) for f in faces]


def needed(line, off=0.0012):
    """Which points of a line (n, any) have to stay, so that straight pieces between them are nowhere further from it than `off`."""
    keep, open_ = {0, len(line) - 1}, [(0, len(line) - 1)]
    while open_:
        a, b = open_.pop()
        if b - a < 2:
            continue
        way = line[b] - line[a]
        t = np.clip((line[a : b + 1] - line[a]) @ way / max(way @ way, 1e-12), 0, 1)
        away = np.linalg.norm(line[a : b + 1] - line[a] - t[:, None] * way, axis=1)
        worst = int(away.argmax())
        if away[worst] > off:
            keep.add(a + worst)
            open_ += [(a, a + worst), (a + worst, b)]
    return sorted(keep)


def dense(flat, step):
    """An outline with more points on its long sides."""
    ends = np.roll(flat, -1, 0)
    return np.concatenate([np.linspace(a, b, max(1, int(np.ceil(np.hypot(*(b - a)) / step))) + 1)[:-1] for a, b in zip(flat, ends)])


def arch(x, radius, z, half, deep=0.36, sides=22, flat=0.0):
    """The cutters of both wheel arches of an axle: how deep they go in from `half` the body's width. `flat` widens it for two axles."""
    q = np.linspace(-0.25, np.pi + 0.25, sides)
    ring = np.column_stack([x + radius * np.cos(q) + np.where(np.cos(q) > 0, flat / 2, -flat / 2), z + radius * np.sin(q)])
    ring = np.concatenate([ring, [(ring[-1, 0], z - radius - 0.6), (ring[0, 0], z - radius - 0.6)]])
    place = lambda y: np.column_stack([ring[:, 0], np.full(len(ring), y), ring[:, 1]])
    return [lofted([place(-half + deep), place(-half - 0.4)]), lofted([place(half + 0.4), place(half - deep)])]


# ---- For any vehicle: wheels

def turned(profile, sides, paint):
    """Turns a profile of (radius, y) about the axle, from the outer side to the inner one. Triangles and paints."""
    p = np.asarray(profile, float)
    q = np.arange(sides) / sides * 2 * np.pi
    ring = np.stack([np.stack([r * np.cos(q), np.full(sides, y), r * np.sin(q)], -1) for r, y in p])
    out = []
    for i in range(len(p) - 1):
        a, b, c, d = ring[i], np.roll(ring[i], -1, 0), np.roll(ring[i + 1], -1, 0), ring[i + 1]
        out += [np.stack([a, c, b], 1), np.stack([a, d, c], 1)]
    t = np.concatenate(out)
    return t, np.full(len(t), paint)


def wheel(x, y, radius, wide, rim, sides, paints, face=None, dish=0.05, out=None, spin=0.0, is_plain=False):
    """A wheel whose outer side is at `y`, and right of the middle if that is negative. `paints` are the numbers for tyre, tread and rim.
    The rim's sheet should have the wheel's face, and `rim` is its radius. `is_plain` leaves out what one sees only from near. `dish` is how deep it lies, below 0 for one that stands out."""
    tyre, tread, metal = paints
    r, w = radius, wide
    if is_plain:
        # Round all the same, with an edge between side and tread for the light.
        parts = [turned([(rim * 1.02, 0.0), (r - 0.022, 0.0), (r, 0.045)], sides, tyre), turned([(r, 0.045), (r, w)], sides, tread), turned([(0, dish), (rim * 1.02, 0.0)], sides, metal)]
    else:
        parts = [turned([(rim * 1.02, 0.012), (rim * 1.06, 0.0), (rim + 0.55 * (r - rim), -0.012), (r - 0.018, 0.012), (r, 0.045)], sides, tyre),
                 turned([(r, 0.045), (r, w)], sides, tread),
                 turned([(0, dish * 0.35), (rim * 0.30, dish * 0.35), (rim * 0.42, dish), (rim * 0.86, dish * 0.8), (rim * 0.93, 0.004), (rim * 1.02, 0.004), (rim * 1.02, 0.012)], sides, metal)]
    t, p = np.concatenate([one[0] for one in parts]), np.concatenate([one[1] for one in parts])
    c, s = np.cos(spin), np.sin(spin)
    t = np.stack([c * t[..., 0] - s * t[..., 2], t[..., 1], s * t[..., 0] + c * t[..., 2]], -1)
    if y > 0:
        t = (t * (1, -1, 1))[:, ::-1]
    return t + (x, y, radius), p


# ---- For any vehicle: pictures for its sheets

class Canvas:
    """A sheet to paint on, twice as fine as it becomes. Places are in its pixels, 0 to 1024, from the top left corner."""

    def __init__(self, colour=(0.5, 0.5, 0.5), alpha=1.0):
        self.p = np.empty((2 * SIDE, 2 * SIDE, 4), np.float32)
        self.p[:] = (*colour, alpha)

    def lay(self, box, cover, colour, alpha=None):
        """`cover` and `colour` take x and y of the pixels in `box`, or are plain numbers."""
        x0, y0, x1, y1 = (int(np.clip(round(v * 2), 0, 2 * SIDE)) for v in box)
        if x1 <= x0 or y1 <= y0:
            return
        y, x = np.mgrid[y0:y1, x0:x1].astype(np.float32) / 2 + 0.25
        c = np.clip(cover(x, y) if callable(cover) else np.full(x.shape, cover, np.float32), 0, 1)[..., None]
        new = np.asarray(colour(x, y) if callable(colour) else colour, np.float32)
        there = self.p[y0:y1, x0:x1]
        there[..., :3] = there[..., :3] * (1 - c) + new * c
        if alpha is not None:
            there[..., 3:] = there[..., 3:] * (1 - c) + alpha * c

    def rect(self, x0, y0, x1, y1, colour, radius=0.0, alpha=None, soft=0.5, cover=1.0):
        """With rounded corners, and `soft` pixels from full to nothing."""
        mx, my, w, h = (x0 + x1) / 2, (y0 + y1) / 2, (x1 - x0) / 2 - radius, (y1 - y0) / 2 - radius

        def inside(x, y):
            a, b = np.abs(x - mx) - w, np.abs(y - my) - h
            away = np.hypot(np.maximum(a, 0), np.maximum(b, 0)) + np.minimum(np.maximum(a, b), 0) - radius
            return cover * np.clip(0.5 - away / (2 * soft), 0, 1)
        self.lay((x0 - soft - 1, y0 - soft - 1, x1 + soft + 1, y1 + soft + 1), inside, colour, alpha)

    def disc(self, x, y, r, colour, inner=0.0, alpha=None, soft=0.5, cover=1.0):
        def inside(a, b):
            away = np.hypot(a - x, b - y)
            return cover * np.clip(0.5 - (away - r) / (2 * soft), 0, 1) * (np.clip(0.5 + (away - inner) / (2 * soft), 0, 1) if inner else 1)
        self.lay((x - r - soft - 1, y - r - soft - 1, x + r + soft + 1, y + r + soft + 1), inside, colour, alpha)

    def poly(self, points, colour, alpha=None, cover=1.0):
        """Any outline that doesn't cut itself."""
        p = np.asarray(points, float)

        def inside(x, y):
            odd = np.zeros(x.shape, bool)
            for (ax, ay), (bx, by) in zip(p, np.roll(p, -1, 0)):
                if ay != by:
                    odd ^= ((ay > y) != (by > y)) & (x < (bx - ax) * (y - ay) / (by - ay) + ax)
            return odd * cover
        self.lay((*p.min(0) - 1, *p.max(0) + 1), inside, colour, alpha)

    def write(self, words, x, y, high, colour, wide=None, bold=0.0, lean=0.0, alpha=None, middle=True):
        """In capitals `high` pixels tall. `x` is the middle or the left end, `y` the foot of the letters, and `wide` presses it into that width."""
        t = letters(words, bold, lean)
        low, top = t[..., 0].min(), t[..., 0].max()
        size = (high, wide / (top - low) if wide else high)
        p = np.stack([(t[..., 0] - low) * size[1] + x - ((top - low) * size[1] / 2 if middle else 0), y - t[..., 1] * size[0]], -1)
        x0, y0 = np.floor(p.reshape(-1, 2).min(0)) - 1
        x1, y1 = np.ceil(p.reshape(-1, 2).max(0)) + 1
        # Each pixel of the finer picture four times.
        a, b = (np.clip(np.array([y0, y1]) * 4, 0, 4 * SIDE).astype(int)), (np.clip(np.array([x0, x1]) * 4, 0, 4 * SIDE).astype(int))
        a, b = a // 2 * 2, b // 2 * 2
        hit = np.zeros((a[1] - a[0], b[1] - b[0]), bool)
        for tri in p * 4 - (b[0], a[0]):
            u0, v0 = np.maximum(np.floor(tri.min(0)).astype(int), 0)
            u1, v1 = np.minimum(np.ceil(tri.max(0)).astype(int) + 1, (hit.shape[1], hit.shape[0]))
            if u1 <= u0 or v1 <= v0:
                continue
            gy, gx = np.mgrid[v0:v1, u0:u1] + 0.5
            side = [(q[0] - o[0]) * (gy - o[1]) - (q[1] - o[1]) * (gx - o[0]) for o, q in zip(tri, np.roll(tri, -1, 0))]
            hit[v0:v1, u0:u1] |= np.all([s >= 0 for s in side], 0) | np.all([s <= 0 for s in side], 0)
        cover = hit.reshape(hit.shape[0] // 2, 2, hit.shape[1] // 2, 2).mean((1, 3))
        self.lay((b[0] / 4, a[0] / 4, b[1] / 4, a[1] / 4), lambda gx, gy: cover[: gx.shape[0], : gx.shape[1]], colour, alpha)

    def done(self):
        return self.p.reshape(SIDE, 2, SIDE, 2, 4).mean((1, 3))


def letters(words, bold=0.0, lean=0.0):
    """Triangles of a line of text in Blender's own font, with capitals 1 high."""
    curve = bpy.data.curves.new("words", "FONT")
    curve.body, curve.offset, curve.shear, curve.resolution_u, curve.fill_mode = words, bold, lean, 4, "FRONT"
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


def spread(box, x=None, z=None, axis=0):
    """uv for a `Paint`: the picture in `box` of a sheet, in pixels, over the places from x[0] to x[1] and from z[0] at its foot to z[1].
    x[0] is at the picture's left edge, so x[0] > x[1] for what one sees from the other side. `axis` is 1 for what looks along x."""
    u0, v0, u1, v1 = (np.array(box, float) + (1, 1, -1, -1)) / SIDE

    def uv(place, normal):
        a = np.clip((place[..., axis] - x[0]) / (x[1] - x[0]), 0, 1)
        b = np.clip((place[..., 2] - z[0]) / (z[1] - z[0]), 0, 1)
        return np.stack([u0 + (u1 - u0) * a, v1 + (v0 - v1) * b], -1)
    return uv


def wheel_uv(box, centre, radius):
    """uv for a wheel's face: a square picture round its middle, which is (x, z)."""
    u0, v0, u1, v1 = np.array(box, float) / SIDE
    return lambda place, normal: np.stack([(u0 + u1) / 2 + (place[..., 0] - centre[0]) / radius * (u1 - u0) / 2.04, (v0 + v1) / 2 - (place[..., 2] - centre[1]) / radius * (v1 - v0) / 2.04], -1)


class Vehicle:
    """Collects parts, for one of three distances: `far` is 0 for near, 1 for the middle and 2 for a few hundred triangles."""

    def __init__(self, paints, dust, far):
        self.names, self.paints, self.dust, self.far = list(paints), list(paints.values()), dust, far
        self.corners, self.which, self.skin = [], [], None

    def number(self, paint):
        """Of a paint by name, or of a new one."""
        if isinstance(paint, str):
            return self.names.index(paint)
        self.names.append(None)
        self.paints.append(paint)
        return len(self.paints) - 1

    def box(self, x, y, z, r=0.03, steps=1):
        """A `pillow` from near, and with sharper edges from further away."""
        return pillow(x, y, z, r, steps) if not self.far or (self.far == 1 and r > 0.04 and steps > 1) else box_of(sorted(x), sorted(y), sorted(z))

    def add(self, body, paint, both=False):
        """`both` adds it to the other side too."""
        for one in [body, moved_by(body, flip=True)] if both else [body]:
            t, p = split(one, self.number(paint))
            self.corners.append(t)
            self.which.append(p)

    def shell(self, body, paint, arches=(), windows=(), glass="glass", holes=()):
        """A body with its arches, each `(x, radius, z, half)` or with more numbers of `arch`, and its windows, each `(view, outline, radius)`.
        From near they are cut out of it, and `holes` are more cutters with their paints. What is laid on something then lies on this body."""
        # In triangles, so that the carved body is bent in the same places as the skin.
        body = body[0], [(f[0], f[i], f[i + 1]) for f in body[1] for i in range(1, len(f) - 1)]
        self.skin = Skin(body)
        cutters = [(one, self.number("dark")) for a in arches for one in arch(*a, sides=20 if not self.far else 15)] if self.far < 2 else []
        cutters += [(body, self.number(name)) for body, name in holes] if self.far < 2 else []
        if not self.far:
            cutters += [(self.skin.cutter(*window), self.number(glass)) for window in windows]
        if cutters:
            t, p = carved(body, cutters, len(self.paints), self.number(paint))
            self.corners.append(t)
            self.which.append(p)
        else:
            self.add(body, paint)
        for view, outline, radius in windows:
            if self.far:
                self.add(self.skin.sheet(view, outline, 0.004 + 0.008 * self.far), glass)
            else:
                self.add(self.skin.seal(view, outline, radius), "rubber")

    def patch(self, view, outline, paint, radius=0.0, lift=0.006, rings=1, most=2):
        """Something on the last shell, up to the distance `most`."""
        if self.far <= most:
            lift = lift + 0.010 * self.far
            round_ = radius and not self.far
            self.add(self.skin.patch(view, outline, radius, lift, rings) if round_ else self.skin.sheet(view, outline, lift), paint)

    def seal_of(self, view, across, z, wide=0.03):
        """A dark frame round a flat picture."""
        if self.far < 2:
            (a, b), w = across, wide
            # Four strips that reach 1 cm below the picture. A whole plate would show as dark dots through the picture's diagonal.
            for x0, x1, z0, z1 in ((a - w, b + w, z[0] - w, z[0] + 0.01), (a - w, b + w, z[1] - 0.01, z[1] + w),
                                   (a - w, a + 0.01, z[0] + 0.01, z[1] - 0.01), (b - 0.01, b + w, z[0] + 0.01, z[1] - 0.01)):
                self.patch(view, [(x0, z0), (x1, z0), (x1, z1), (x0, z1)], "dark", 0, 0.004)

    def seam(self, view, points, paint="dark", most=1, **how):
        if self.far <= most:
            # From further away a little wider, or it would only flicker.
            how = {**how, "wide": how.get("wide", 0.008) * 1.5, "lift": 0.010} if self.far else how
            self.add(self.skin.seam(view, points, **how), paint)

    def picture(self, view, a, b, z, name_box, paint, lift=0.008, most=2, rings=1):
        """What is in a box of a sheet, on a rectangle from a to b, which are x or, at the front and the back, y."""
        a, b = min(a, b), max(a, b)
        axis = 1 if view in ("front", "back") else 0
        across = (a, b) if view in ("right", "front") else (b, a)
        self.patch(view, [(a, z[0]), (b, z[0]), (b, z[1]), (a, z[1])], self.paints[self.number(paint)].but(uv=spread(name_box, across, z, axis)) if isinstance(paint, str)
                   else paint.but(uv=spread(name_box, across, z, axis)), 0, lift, rings, most)

    def wheels(self, x, half, radius, wide, rim, box, sheet, dish=0.05, twin=False):
        """Both wheels of an axle, whose outer sides are at `half`. `box` has the picture of their face on the sheet of `sheet`, a Paint."""
        face = self.number(sheet.but(uv=wheel_uv(box, (x, radius), rim * 1.02)))
        if self.far == 2:
            # Before the body, since no arch is cut into it.
            for y in (-1, 1):
                r, parts = radius, [turned([(rim, 0.0), (radius, 0.0)], 12, self.number("tyre")), turned([(radius, 0.0), (radius, wide)], 12, self.number("tread")), turned([(0, 0.0), (rim, 0.0)], 12, face)]
                t, p = np.concatenate([one[0] for one in parts]), np.concatenate([one[1] for one in parts])
                self.corners.append((t if y < 0 else (t * (1, -1, 1))[:, ::-1]) + (x, y * (half + 0.045), radius))
                self.which.append(p)
            return
        for y in (-half, half):
            t, p = wheel(x, y, radius, wide, rim, (24, 16)[self.far], (self.number("tyre"), self.number("tread"), face), dish=dish, spin=0.3 * x + y, is_plain=self.far == 1)
            self.corners.append(t)
            self.which.append(p)
            if twin and not self.far:
                t, p = turned([(rim, 0.0), (radius, 0.03), (radius, wide), (rim, wide)], 18, self.number("tyre"))
                self.corners.append((t if y < 0 else (t * (1, -1, 1))[:, ::-1]) + (x, y - np.sign(y) * (wide + 0.03), radius))
                self.which.append(p)

    def done(self):
        # Fewer faces, with larger angles between them.
        smooth = 52 if self.far == 2 else 38
        return finished(np.concatenate(self.corners), np.concatenate(self.which), self.paints, self.dust, smooth)


# ---- Our vehicles: their two sheets. Boxes are in pixels of a sheet.

# As they are drawn.
DRAWN = {
    "truck_front": (0, 0, 256, 256), "truck_rear": (256, 0, 512, 256), 
    "truck_lamp": (0, 256, 192, 384), "truck_tail": (640, 256, 896, 320),
    "shutter": (0, 384, 256, 640), "chevron": (256, 384, 512, 640), "blue_bar": (512, 384, 768, 448), "amber_bar": (512, 448, 768, 512),
    "grille": (768, 384, 1024, 512), "deck": (512, 512, 768, 768), "drawers": (0, 640, 256, 896), "shelves": (256, 640, 512, 896),
    "doors": (768, 512, 1024, 768), "tyres": (512, 768, 768, 1024), "locker": (768, 768, 1024, 896), "vent": (0, 896, 256, 1024), "checks": (256, 896, 512, 1024),
}
# A number for each vehicle and each trailer, in no country's form.
PLATES = {"red": "29 417 D", "red trailer": "29 562 D", "blue": "46 083 K", "blue trailer": "46 118 K", "open": "77 340 S", "open trailer": "77 351 S",
          "ambulance": "11 206 A", "fire_engine": "11 802 F", "recovery": "35 694 B", "course_car": "52 071 R"}
DRAWN |= {"plate " + name: (512 + 256 * (i % 2), 50 * (i // 2), 768 + 256 * (i % 2), 50 * (i // 2) + 50) for i, name in enumerate(PLATES)}
# Where they are on the finished sheet. What one sees only from afar is smaller there, and what are only stripes is squeezed along them.
PARTS = DRAWN | {
    "drawers": (768, 896, 896, 1024), "shelves": (896, 896, 1024, 1024), "tyres": (512, 768, 592, 1024),
    "grille": (768, 384, 896, 512), "vent": (0, 896, 256, 960), "truck_tail": (0, 960, 256, 1024),
}
# In the room that this leaves is what the course car and the ambulance need of the sheet for the cars of the kit `paddock`: from where, and to where.
TAKEN = [
    (RIMS["alloy"].at, (0, 640, 256, 896)), (RIMS["steel"].at, (256, 640, 512, 896)),
    (LAMPS["head"].at, (194, 258, 434, 378)), (LAMPS["mesh"].at, (436, 258, 776, 346)), (LAMPS["grille"].at, (778, 258, 948, 338)),
    (LAMPS["fog"].at, (900, 386, 1020, 446)), (LAMPS["tail_high"].at, (594, 770, 664, 990)), (LAMPS["tail"].at, (666, 770, 766, 930)),
    ((976, 976, 1010, 1010), (900, 460, 934, 494)),  # The plain spot, round their `PLAIN`.
]
MARKS = {
    "distelwerk": (0, 0, 1024, 168), "siebenpunkt": (0, 168, 1024, 336), "kraehenfels": (0, 336, 1024, 504),
    "ambulanz": (0, 504, 512, 632), "rettung": (512, 504, 1024, 632), "rennleitung": (0, 632, 512, 760), "bergung": (512, 632, 1024, 760),
    "feuerwehr": (0, 760, 512, 888), "pulse": (512, 760, 768, 888), "thistle": (768, 760, 896, 888), "beetle": (896, 760, 1024, 888),
    "crow": (0, 888, 128, 1016), "seven": (128, 888, 256, 1016), "twelve": (256, 888, 384, 1016), "motorsport": (384, 888, 896, 952), "notruf": (384, 952, 896, 1016),
}


def rim_picture(c, box, paint, holes, hole, ring, nuts, hub, spokes=0):
    """A wheel's face: steel with round holes, or cast with spokes."""
    x0, y0, x1, _ = box
    x, y, r = (x0 + x1) / 2, y0 + (x1 - x0) / 2, (x1 - x0) / 2
    dark = np.array((0.035, 0.034, 0.033))
    c.rect(*box, tuple(dark))
    paint = np.asarray(paint)
    c.rect(x0, y0, x1, y0 + 2 * r, lambda a, b: paint * (0.92 + 0.10 * np.sin(np.hypot(a - x, b - y) * 0.35))[..., None])
    if spokes:
        c.disc(x, y, r * 0.86, tuple(dark * 1.3))
        for i in range(spokes):
            for lean in (-0.13, 0.13):
                q, wide = 2 * np.pi * i / spokes + 0.3, 0.05
                way, side = np.array((np.cos(q + lean), np.sin(q + lean))), np.array((-np.sin(q), np.cos(q)))
                a, b = np.array((x, y)) + way * r * 0.12, np.array((x, y)) + way * r * 0.90
                c.poly([a - side * r * wide * 1.4, b - side * r * wide, b + side * r * wide, a + side * r * wide * 1.4], tuple(paint * (0.95 - 0.12 * (lean > 0))))
        c.disc(x, y, r * 0.24, tuple(paint * 0.9))
    for i in range(holes):
        q = 2 * np.pi * i / holes
        a, b = x + r * ring * np.cos(q), y + r * ring * np.sin(q)
        c.disc(a, b, r * hole * 1.18, tuple(paint * 0.62), soft=1.5)
        c.disc(a, b, r * hole, tuple(dark))
    # Dust from the brakes, more towards the middle.
    c.disc(x, y, r * 0.75, (0.16, 0.13, 0.10), soft=r * 0.35, cover=0.40)
    c.disc(x, y, r * hub, tuple(paint * 0.55), soft=1.5)
    c.disc(x, y, r * hub * 0.8, tuple(paint * 0.75), soft=2)
    for i in range(nuts):
        q = 2 * np.pi * i / nuts + 0.2
        a, b = x + r * hub * 1.28 * np.cos(q), y + r * hub * 1.28 * np.sin(q)
        c.disc(a, b, r * 0.034, tuple(paint * 0.35))
        c.disc(a - 0.6, b - 0.6, r * 0.022, tuple(paint * 0.95))


def lamp(c, box, bowls, frame=(0.05, 0.052, 0.055)):
    """A headlamp that is off: grey bowls behind clear plastic. A bowl is x, y and its radius as shares of the box' height."""
    x0, y0, x1, y1 = box
    h = y1 - y0
    c.rect(*box, frame)
    c.rect(x0 + 3, y0 + 3, x1 - 3, y1 - 3, lambda x, y: np.array((0.30, 0.31, 0.32)) * (0.75 + 0.5 * (y1 - y) / h)[..., None], 10)
    for bx, by, r in bowls:
        x, y, r = x0 + bx * h, y0 + by * h, r * h
        c.disc(x, y, r, (0.40, 0.41, 0.42), soft=2)
        c.disc(x, y, r * 0.90, lambda a, b: np.array((0.30, 0.31, 0.32)) * (0.55 + 0.65 * np.clip((y - b) / r * 0.5 + 0.5, 0, 1))[..., None], soft=2)
        c.disc(x, y, r * 0.62, lambda a, b: np.array((0.22, 0.225, 0.235)) * (0.7 + 0.5 * np.clip((b - y) / r + 0.5, 0, 1))[..., None], soft=6)


def parts_sheet(cars):
    """`cars` is the sheet of the kit `paddock`."""
    c = Canvas((0.45, 0.45, 0.45))
    white = (0.60, 0.60, 0.58)
    rim_picture(c, DRAWN["truck_front"], white, 10, 0.105, 0.70, 10, 0.30)
    rim_picture(c, DRAWN["truck_rear"], (0.52, 0.52, 0.50), 10, 0.10, 0.74, 10, 0.36)
    lamp(c, DRAWN["truck_lamp"], [(0.42, 0.40, 0.29), (1.06, 0.40, 0.27)])
    x0, y0, x1, y1 = DRAWN["truck_lamp"]
    c.rect(x0 + 10, y1 - 30, x1 - 10, y1 - 10, (0.70, 0.36, 0.12), 6)

    def ribs(colour, step=6.0):
        return lambda x, y: np.asarray(colour) * (0.86 + 0.14 * np.sin(x * 2 * np.pi / step))[..., None] * (0.92 + 0.08 * np.sin(y * 2 * np.pi / step))[..., None]
    for name, areas in (("truck_tail", [(0, 0.36, (0.50, 0.075, 0.065)), (0.36, 0.60, (0.62, 0.30, 0.08)), (0.60, 0.78, (0.62, 0.61, 0.58)), (0.78, 1, (0.45, 0.06, 0.055))]),):
        x0, y0, x1, y1 = DRAWN[name]
        c.rect(*DRAWN[name], (0.07, 0.07, 0.07))
        for a, b, colour in areas:
            c.rect(x0 + 3 + a * (x1 - x0 - 6), y0 + 5, x0 + 1 + b * (x1 - x0 - 6), y1 - 5, ribs(colour), 3)
    for name, words in PLATES.items():
        x0, y0, x1, y1 = DRAWN["plate " + name]
        c.rect(x0, y0, x1, y1, (0.10, 0.10, 0.10))
        c.rect(x0 + 3, y0 + 3, x1 - 3, y1 - 3, (0.72, 0.72, 0.68), 4)
        c.write(words, (x0 + x1) / 2, y1 - 11, 28, (0.09, 0.09, 0.10), wide=200)

    # Slats of a roller shutter, with its bar at the foot.
    x0, y0, x1, y1 = DRAWN["shutter"]
    c.rect(*DRAWN["shutter"], lambda x, y: np.array((0.66, 0.67, 0.67)) * (0.72 + 0.28 * np.abs(np.sin((y - y0) * np.pi / 10.67)) ** 0.5 + 0.03 * np.sin(x * 0.11 + y * 0.013))[..., None])
    c.rect(x0, y1 - 14, x1, y1, (0.36, 0.36, 0.36))
    c.rect(x0 + 92, y1 - 24, x1 - 92, y1 - 17, (0.12, 0.12, 0.12), 3)
    # Stripes of warning, which meet in the middle.
    x0, y0, x1, y1 = DRAWN["chevron"]
    c.rect(*DRAWN["chevron"], lambda x, y: np.where(((np.abs(x - (x0 + x1) / 2) + (y - y0)) / 42 % 2 < 1)[..., None], (0.62, 0.14, 0.10), (0.68, 0.60, 0.22)))
    for name, colour in (("blue_bar", (0.12, 0.26, 0.52)), ("amber_bar", (0.70, 0.40, 0.10))):
        x0, y0, x1, y1 = DRAWN[name]
        c.rect(x0, y0, x1, y1, lambda x, y: np.asarray(colour) * (0.80 + 0.20 * np.sin(x * 2 * np.pi / 5))[..., None] * (1.12 - 0.45 * (y - y0) / 64)[..., None])
        for at in (0.17, 0.5, 0.83):
            c.rect(x0 + at * 256 - 24, y0 + 14, x0 + at * 256 + 24, y1 - 16, (0.55, 0.57, 0.60), 8, soft=4, cover=0.35)
    x0, y0, x1, y1 = DRAWN["grille"]
    c.rect(*DRAWN["grille"], lambda x, y: np.array((0.17, 0.175, 0.18)) * (0.35 + 0.65 * (((y - y0) % 16) < 7))[..., None])
    # Sheet metal with raised bars that cross.
    x0, y0, x1, y1 = DRAWN["deck"]

    def plate(x, y):
        a, b = (x - x0) % 32, (y - y0) % 32
        way = ((a // 16 + b // 16) % 2) == 0
        u, v = a % 16 - 8, b % 16 - 8
        along, across = np.where(way, u + v, u - v) / 1.41, np.where(way, u - v, u + v) / 1.41
        up = np.clip(1.6 - np.hypot(along / 6.5, across / 2.0), 0, 1)
        return np.array((0.46, 0.46, 0.45)) * (0.80 + 0.35 * up + 0.06 * np.sin(x * 0.05) * np.sin(y * 0.043))[..., None]
    c.rect(*DRAWN["deck"], plate)
    x0, y0, x1, y1 = DRAWN["drawers"]
    c.rect(*DRAWN["drawers"], (0.16, 0.16, 0.17))
    at = y0 + 8
    for high in (26, 26, 26, 36, 36, 48, 42):
        for side in (0, 1):
            left = x0 + 8 + 122 * side
            c.rect(left, at, left + 118, at + high - 3, (0.55, 0.12, 0.09), 2)
            c.rect(left + 4, at + 3, left + 114, at + 8, (0.58, 0.58, 0.57), 2)
        at += high
    x0, y0, x1, y1 = DRAWN["shelves"]
    c.rect(*DRAWN["shelves"], (0.13, 0.135, 0.14))
    rng = np.random.default_rng(29)
    tones = np.array([(0.45, 0.10, 0.08), (0.14, 0.24, 0.42), (0.55, 0.54, 0.50), (0.10, 0.10, 0.11), (0.30, 0.31, 0.32), (0.55, 0.38, 0.12)])
    for row in range(4):
        foot = y0 + 62 + row * 63
        at = x0 + 8
        while at < x1 - 22:
            wide, high = rng.uniform(14, 44), rng.uniform(18, 46)
            wide = min(wide, x1 - 8 - at)
            c.rect(at, foot - high, at + wide - 2, foot, tuple(tones[rng.integers(6)] * rng.uniform(0.6, 1.0)), 2)
            at += wide + rng.uniform(0, 8)
        c.rect(x0, foot, x1, foot + 5, (0.50, 0.50, 0.49))
    # The two doors at the back of a trailer, with bars and hinges.
    x0, y0, x1, y1 = DRAWN["doors"]
    c.rect(*DRAWN["doors"], (0.72, 0.72, 0.70))
    c.rect(x0 + 126, y0, x0 + 130, y1, (0.10, 0.10, 0.10))
    for at in (30, 100, 156, 226):
        c.rect(x0 + at + 4, y0 + 4, x0 + at + 7, y1 - 4, (0.45, 0.45, 0.44), soft=2)
        c.rect(x0 + at, y0 + 4, x0 + at + 4, y1 - 4, (0.52, 0.53, 0.53), 2)
        for high in (12, 90, 168, 240):
            c.rect(x0 + at - 5, y0 + high, x0 + at + 9, y0 + high + 6, (0.32, 0.32, 0.32), 2)
        c.rect(x0 + at - 2, y0 + 186, x0 + at + 20 * (1 if at in (100, 226) else -1), y0 + 191, (0.40, 0.40, 0.40), 2)
    for at in (3, 246):
        for high in (20, 90, 160, 228):
            c.rect(x0 + at, y0 + high, x0 + at + 7, y0 + high + 12, (0.30, 0.30, 0.30), 1)
    # Tyres that lie on each other, from the side.
    x0, y0, x1, y1 = DRAWN["tyres"]
    c.rect(*DRAWN["tyres"], lambda x, y: np.array((0.155, 0.152, 0.150)) * (0.40 + 0.75 * np.sin(np.pi * ((y - y0) % 64) / 64) ** 0.6 - 0.10 * (np.abs((y - y0) % 64 - 32) % 9 < 2))[..., None])
    x0, y0, x1, y1 = DRAWN["locker"]
    c.rect(*DRAWN["locker"], (0.66, 0.66, 0.64))
    c.rect(x0 + 3, y0 + 3, x1 - 3, y1 - 3, (0.24, 0.24, 0.24), 5)
    c.rect(x0 + 6, y0 + 6, x1 - 6, y1 - 6, lambda x, y: np.array((0.68, 0.68, 0.66)) * (1.03 - 0.10 * (y - y0) / 128)[..., None], 4)
    c.rect(x0 + 112, y0 + 18, x0 + 144, y0 + 32, (0.10, 0.10, 0.10), 4)
    x0, y0, x1, y1 = DRAWN["vent"]
    c.rect(*DRAWN["vent"], lambda x, y: np.array((0.30, 0.30, 0.31)) * (0.35 + 0.65 * (((x - x0) % 12) < 7))[..., None])
    x0, y0, x1, y1 = DRAWN["checks"]
    c.rect(*DRAWN["checks"], lambda x, y: np.where((((x - x0) // 32 + (y - y0) // 32) % 2 < 1)[..., None], (0.62, 0.14, 0.10), (0.72, 0.71, 0.66)))
    # Streaks and spots all over, so that nothing is quite clean.
    rng = np.random.default_rng(30)
    low = rng.random((33, 65))
    y, x = np.mgrid[0:2 * SIDE, 0:2 * SIDE].astype(np.float32)
    grid = lambda rows, columns: (lambda a, b: (lambda i, j, s, t: low[i, j] * (1 - s) * (1 - t) + low[i + 1, j] * s * (1 - t) + low[i, j + 1] * (1 - s) * t + low[i + 1, j + 1] * s * t)(
        a.astype(int), b.astype(int), a % 1, b % 1))(y / (2 * SIDE) * rows, x / (2 * SIDE) * columns)
    c.p[..., :3] *= (0.90 + 0.10 * grid(31.9, 63.9) + 0.06 * grid(5.9, 63.9))[..., None]
    drawn = c.done()
    out = drawn.copy()
    for name, box in PARTS.items():
        if box != DRAWN[name]:
            put(out, box, drawn, DRAWN[name])
    for old, new in TAKEN:
        put(out, new, cars, old)
    return out


def put(out, box, seen, old):
    """What is in the box `old` of `seen`, into `box` of `out`, where it may be smaller."""
    def shares(a, b):
        # For each new pixel, how much of each old one is below it.
        edge = np.linspace(0, a, b + 1)
        return np.clip(np.minimum(edge[1:, None], np.arange(1, a + 1)) - np.maximum(edge[:-1, None], np.arange(a)), 0, 1) * b / a
    (x0, y0, x1, y1), (a0, b0, a1, b1) = box, old
    out[y0:y1, x0:x1, :3] = np.einsum("ij,jkc,lk->ilc", shares(b1 - b0, y1 - y0), seen[b0:b1, a0:a1, :3], shares(a1 - a0, x1 - x0), optimize=True)


class Aside:
    """In place of a kit's tools, for a function that adds one sheet: it gets back the picture itself."""

    def __init__(self, k):
        self.rng = k.rng

    @staticmethod
    def add_sheet(colour):
        return colour


THEIRS = -1  # In place of a number, for the sheet of the cars of the kit `paddock`, until `ours` moves what is on it.


def ours(one, parts):
    """A shape on our own sheet `parts` instead of on theirs."""
    corners, triangles = one[0].copy(), one[1]
    left = corners[:, 12] == THEIRS
    at = corners[:, 3:5] * SIDE
    for old, new in TAKEN:
        (x0, y0, x1, y1), (a0, b0, a1, b1) = old, new
        here = left & (at >= (x0, y0)).all(1) & (at <= (x1, y1)).all(1)
        corners[here, 3:5] = ((at[here] - (x0, y0)) / (x1 - x0, y1 - y0) * (a1 - a0, b1 - b0) + (a0, b0)) / SIDE
        corners[here, 12] = parts
        left &= ~here
    if left.any():
        raise ValueError(f"TAKEN lacks something of the paddock's sheet, at {at[left][0].round()}")
    return corners, triangles


def marks_sheet():
    """White letters and signs with holes between them, which a paint gives their colour."""
    c = Canvas((1, 1, 1), 0.0)
    one = (1, 1, 1)
    say = lambda name, words, share=0.62, wide=0.94, **how: c.write(words, (MARKS[name][0] + MARKS[name][2]) / 2, MARKS[name][3] - (1 - share) / 2 * (MARKS[name][3] - MARKS[name][1]),
                                                                 share * (MARKS[name][3] - MARKS[name][1]), one, wide=wide * (MARKS[name][2] - MARKS[name][0]), alpha=1.0, **how)
    say("distelwerk", "DISTELWERK", bold=0.030, lean=0.18)
    say("siebenpunkt", "TEAM SIEBENPUNKT", 0.56, bold=0.022)
    say("kraehenfels", "KRÄHENFELS", 0.60, bold=0.026, lean=0.10)
    say("ambulanz", "AMBULANZ", 0.66, bold=0.028)
    say("rettung", "RETTUNG", 0.66, bold=0.028)
    say("rennleitung", "RENNLEITUNG", 0.56, bold=0.026)
    say("bergung", "BERGUNG", 0.62, bold=0.028)
    say("feuerwehr", "FEUERWEHR", 0.60, bold=0.028)
    say("seven", "7", 0.80, 0.5, bold=0.04, lean=0.15)
    say("twelve", "12", 0.80, 0.8, bold=0.04, lean=0.15)
    say("motorsport", "MOTORSPORT", 0.56, 0.90, bold=0.012)
    say("notruf", "NOTRUF 112", 0.62, 0.80, bold=0.020)
    x0, y0, x1, y1 = MARKS["pulse"]
    line = [(4, 70), (74, 70), (88, 46), (102, 92), (120, 14), (140, 116), (156, 58), (168, 70), (252, 70)]
    for a, b in zip(line[:-1], line[1:]):
        a, b = np.array(a, float) + (x0, y0), np.array(b, float) + (x0, y0)
        side = unit(np.array([-(b - a)[1], (b - a)[0]])) * 4.5
        c.poly([a - side, b - side, b + side, a + side], one, 1.0)
        c.disc(*b, 4.5, one, alpha=1.0)
    # A thistle.
    x, y = MARKS["thistle"][0] + 64, MARKS["thistle"][1]
    c.disc(x, y + 76, 25, one, alpha=1.0)
    for i in range(-3, 4):
        q = i * 0.24
        c.poly([(x + 20 * np.sin(q) - 5, y + 62), (x + 62 * np.sin(q), y + 70 - 62 * np.cos(q)), (x + 20 * np.sin(q) + 5, y + 62)], one, 1.0)
    c.rect(x - 3, y + 98, x + 3, y + 124, one, alpha=1.0)
    c.rect(x - 28, y + 58, x + 28, y + 61, one, alpha=0.0)
    # A beetle with seven points.
    x, y = MARKS["beetle"][0] + 64, MARKS["beetle"][1] + 70
    c.disc(x, y - 36, 18, one, alpha=1.0)
    c.disc(x, y, 46, one, alpha=1.0)
    c.rect(x - 2, y - 46, x + 2, y + 46, one, alpha=0.0)
    for a, b in ((0, -26), (-24, -12), (24, -12), (-26, 14), (26, 14), (-12, 32), (12, 32)):
        c.disc(x + a, y + b, 7.5, one, alpha=0.0)
    # A crow's head before a rock.
    x, y = MARKS["crow"][0], MARKS["crow"][1]
    c.poly([(x + 8, y + 122), (x + 34, y + 60), (x + 50, y + 34), (x + 74, y + 24), (x + 94, y + 36), (x + 124, y + 56), (x + 92, y + 58), (x + 84, y + 80), (x + 104, y + 122)], one, 1.0)
    c.disc(x + 78, y + 42, 4.5, one, alpha=0.0)
    seen = c.done()
    return np.ones_like(seen[..., :3]), seen[..., 3:]


# ---- Our vehicles themselves. Each is a function of how far one is: 0, 1 or 2.

class Fleet:
    def __init__(self, k):
        self.k = k
        self.parts, self.marks = k.add_sheet(parts_sheet(paint_vehicles(Aside(k)))), k.add_sheet(*marks_sheet())
        self.cars = Cars(k, self.parts, self.marks)
        self.dust = np.array(k.colour("farm_track", 0.9))

    def vehicle(self, far, body, trim=None, dust=1.0, **more):
        """With the paints that all have. `body` and `trim` are names of colours.txt, with how bright they are if that isn't 1."""
        k = self.k
        paint = lambda colour, **how: Paint(k.surface("steel_painted"), k.colour(*(colour if isinstance(colour, tuple) else (colour,))), **{"dust": 1.4 * dust, **how})
        rubber, plastic = k.surface("rubber_old"), k.surface("plastic_worn")
        paints = {"body": paint(body), "trim": paint(trim or body), "white": paint("steel_white"), "grey": paint("steel_grey"),
                  "glass": Paint(k.surface("glass"), k.colour("glass"), 3.0, dust=0.10), "seat": Paint(k.surface("glass"), k.colour("glass", 2.4), 3.0, dust=0.10),
                  "dark": Paint(plastic, k.colour("iron", 0.45), 1.5, dust=0.5, sees=0.30), "rubber": Paint(rubber, k.colour("rubber"), 1.5, dust=0.35),
                  "plastic": Paint(plastic, k.colour("steel_graphite", 0.75), 1.5, dust=0.8), "frame": Paint(k.surface("steel_painted"), k.colour("iron", 0.8), dust=0.9),
                  "tyre": Paint(rubber, k.colour("rubber", 1.1), 1.5, dust=0.22, sees=0.7), "tread": Paint(rubber, k.colour("rubber", 1.2), 1.5, dust=0.32, sees=0.55),
                  "steel": Paint(k.surface("steel_painted"), k.colour("galvanised"), dust=0.6), "parts": Paint(self.parts, (1, 1, 1), dust=0.35, pale=0.45),
                  "cloth": Paint(k.surface("cloth"), k.colour("canvas_white"), 1.1, dust=0.0), "inside": Paint(k.surface("steel_painted"), k.colour("steel_white", 0.8), dust=0.0, sees=0.42)}
        paints.update({name: paint(colour) for name, colour in more.items()})
        return Vehicle(paints, self.dust, far)

    def mark(self, colour, times=1.0):
        """Letters in a colour of the table."""
        return Paint(self.marks, np.array(self.k.colour(colour, times)) * 0.2, dust=0.3, pale=1.0)

    def write(self, v, view, name, a, b, foot, colour, times=1.0, most=2, high=None):
        """One of MARKS from a to b, with its own proportions."""
        x0, y0, x1, y1 = MARKS[name]
        high = high or abs(b - a) * (y1 - y0) / (x1 - x0)
        v.picture(view, a, b, (foot, foot + high), MARKS[name], self.mark(colour, times), 0.010, most)

    @staticmethod
    def sides(do):
        for view, sign in (("right", -1), ("left", 1)):
            do(view, sign)

    @staticmethod
    def mirror(v, x, y, z, high=0.42, deep=0.12, wide=0.24, arm=0.2):
        """At both sides: a housing, its glass to the back, and an arm."""
        if v.far == 2:
            return
        v.add(v.box((x - deep / 2, x + deep / 2), (y, y + wide), (z, z + high), 0.045, 2), "plastic", True)
        if not v.far:
            glass = np.array([(x - deep / 2 - 0.003, y + 0.03, z + 0.04), (x - deep / 2 - 0.003, y + 0.03, z + high - 0.04), (x - deep / 2 - 0.003, y + wide - 0.03, z + high - 0.04), (x - deep / 2 - 0.003, y + wide - 0.03, z + 0.04)])
            v.add((glass, [(0, 1, 2, 3)]), "glass", True)
            v.add(tube([(x, y - arm, z + 0.06), (x, y + 0.06, z + 0.10)], 0.022, 6), "plastic", True)
            if high > 0.4:
                v.add(tube([(x, y - arm, z + high - 0.06), (x, y + 0.06, z + high - 0.10)], 0.022, 6), "plastic", True)

    def bar(self, v, x, half, z, name, deep=0.26, high=0.13):
        """A light bar across the roof, off."""
        if v.far < 2:
            v.add(v.box((x - deep * 0.3, x + deep * 0.3), (-half * 0.7, half * 0.7), (z - 0.05, z + 0.02), 0.01, 1), "plastic")
        box = PARTS[name]

        def uv(place, normal):
            u0, v0, u1, v1 = np.array(box, float) / SIDE
            return np.stack([u0 + (u1 - u0) * np.clip((place[..., 1] + half) / (2 * half), 0.01, 0.99), v1 + (v0 - v1) * np.clip((place[..., 2] - z) / high, 0.03, 0.97)], -1)
        body = v.box((x - deep / 2, x + deep / 2), (-half, half), (z + (0.01 if v.far < 2 else -0.06), z + high), 0.045, 3 if not v.far else 1)
        v.add(body, self.paint_of(v, "parts", uv=uv, dust=0.1))

    @staticmethod
    def paint_of(v, name, **more):
        return v.paints[v.number(name)].but(**more)

    # ---- A race truck. Its nose is at x `nose`.

    def cab(self, v, nose, half=1.25, tall=3.78, deep=2.25, arches=True):
        """The driver's cab of a truck, above its front axle."""
        s, back = tall - 3.78, nose - deep
        levels = [(0.42, back + 0.5, nose - 0.10, half - 0.05, 0.05, 0.20), (0.55, back + 0.1, nose - 0.02, half - 0.01, 0.06, 0.24), (0.95, back, nose, half, 0.07, 0.26), (1.60, back, nose - 0.03, half, 0.07, 0.26),
                  (2.20 + 0.3 * s, back, nose - 0.13, half - 0.01, 0.07, 0.25), (2.95 + 0.7 * s, back, nose - 0.32, half - 0.03, 0.07, 0.24), (3.35 + s, back + 0.02, nose - 0.62, half - 0.07, 0.08, 0.24),
                  (3.62 + s, back + 0.06, nose - 1.00, half - 0.14, 0.10, 0.22), (3.75 + s, back + 0.14, nose - 1.30, half - 0.24, 0.12, 0.20), (3.78 + s, back + 0.30, nose - 1.50, half - 0.40, 0.12, 0.16)]
        z = {0: np.concatenate([[0.42, 0.47, 0.55, 0.75, 0.95, 1.2, 1.6, 2.0], np.linspace(2.4, 3.3 + s, 5), [3.45 + s, 3.56 + s, 3.65 + s, 3.72 + s, 3.76 + s, 3.78 + s]]),
             1: [0.42, 0.55, 0.95, 1.6, 2.4, 2.95 + 0.7 * s, 3.35 + s, 3.62 + s, 3.75 + s, 3.78 + s], 2: [0.42, 0.95, 1.7, 2.95 + 0.7 * s, 3.45 + s, 3.76 + s]}[v.far]
        x, top = nose - 1.42, 2.72 + 0.5 * s
        side = [(x + 1.02, 1.72), (x + 0.86, top), (x + 0.02, top), (x + 0.02, 1.72)]
        windows = [("front", [(-half + 0.17, 1.76), (half - 0.17, 1.76), (half - 0.22, 2.92 + 0.7 * s), (-half + 0.22, 2.92 + 0.7 * s)], 0.10), ("right", side, 0.07), ("left", side, 0.07)]
        v.shell(tower(finer(levels, z), (4, 2, 2)[v.far], 0.09), "body", [(x, 0.62, 0.52, half)], windows)
        # The passengers' seats, dimly seen, and the wheel.
        for y in (-0.62, 0.62):
            v.patch("front", [(y - 0.24, 1.80), (y + 0.24, 1.80), (y + 0.20, 2.42), (y - 0.20, 2.42)], "seat", 0.10, -0.018, most=0)
            v.patch("front", [(y - 0.13, 2.47), (y + 0.13, 2.47), (y + 0.11, 2.66), (y - 0.11, 2.66)], "seat", 0.05, -0.018, most=0)
        v.patch("front", [(-0.88, 1.00), (0.88, 1.00), (0.94, 1.60), (-0.94, 1.60)], "plastic", 0, 0.005)
        v.picture("front", -0.74, 0.74, (1.04, 1.40), PARTS["grille"], "parts", 0.012)
        v.picture("front", -0.55, 0.55, (0.52, 0.72), PARTS["grille"], "parts", rings=2, most=1)
        v.picture("front", -0.28, 0.28, (0.79, 0.90), PARTS["plate " + v.plate], "parts", 0.012, 1)
        for y0, y1 in ((-1.10, -0.70), (0.70, 1.10)):
            v.picture("front", y0, y1, (0.60, 0.86), PARTS["truck_lamp"], "parts", rings=2)
        v.seam("front", [(-half + 0.20, 0.96), (half - 0.20, 0.96)], wide=0.014)
        for y in (-0.42, 0.42):
            v.seam("front", [(y - 0.40, 1.79), (y + 0.34, 1.90)], "rubber", 0, wide=0.024, lift=0.012)
        door = [(x + 1.10, 0.95), (x + 1.08, 1.66), (x + 0.92, top + 0.09), (x - 0.06, top + 0.09), (x - 0.06, 1.22)]

        def one_side(view, sign):
            v.seam(view, door)
            v.patch(view, [(x + 0.06, 1.46), (x + 0.24, 1.46), (x + 0.24, 1.51), (x + 0.06, 1.51)], "plastic", 0.012, 0.014, most=0)
            for z0 in (0.52, 0.78):
                v.patch(view, [(x + 0.72, z0), (x + 1.10, z0), (x + 1.10, z0 + 0.13), (x + 0.72, z0 + 0.13)], "dark", 0.02, most=0)
            v.patch(view, [(x + 1.16, 1.12), (x + 1.24, 1.12), (x + 1.24, 1.20), (x + 1.16, 1.20)], "seat", most=0)
        self.sides(one_side)
        # The rounded edge of the wheel arch, and a visor.
        if v.far < 2:
            q = np.linspace(0.05, np.pi - 0.05, (14, 7)[v.far])
            v.add(ribbon(np.column_stack([x + 0.635 * np.cos(q), 0.52 + 0.635 * np.sin(q)]), 0.05, half + 0.012, 0.10), "plastic", True)
            v.add(moved_by(v.box((-0.03, 0.30), (-half + 0.14, half - 0.14), (-0.02, 0.02), 0.015, 1), (nose - 0.30, 0, 2.98 + 0.7 * s), turn=0.35), "plastic")
        self.mirror(v, nose - 0.36, half + 0.08, 1.98, 0.62, 0.13, 0.24, 0.16)

    def truck(self, v, nose, colours):
        """The tractor, whose trailer hangs over its rear axle."""
        self.cab(v, nose)
        v.wheels(nose - 1.42, 1.22, 0.50, 0.30, 0.30, PARTS["truck_front"], self.paint_of(v, "parts"), -0.02)
        rear = nose - 5.15
        v.wheels(rear, 1.22, 0.50, 0.28, 0.30, PARTS["truck_rear"], self.paint_of(v, "parts"), 0.13, True)
        v.add(v.box((nose - 6.1, nose - 2.0), (-0.42, 0.42), (0.55, 0.92), 0.02, 1), "frame")
        v.add(v.box((nose - 6.05, nose - 2.1), (-1.05, 1.05), (0.98, 1.06), 0.02, 1), "dark")
        if v.far < 2:
            v.add(v.box((nose - 4.05, nose - 2.45), (-1.17, -0.62), (0.42, 0.98), 0.13, 3), "steel")
            v.add(v.box((nose - 4.05, nose - 2.45), (0.62, 1.17), (0.42, 0.98), 0.03, 1), "plastic")
            q = np.linspace(0.25, np.pi - 0.15, (12, 6)[v.far])
            v.add(fender(rear, 0.57, 0.50, q, 0.62, 1.22), "plastic", True)
            # Panels that lead the air past the gap to the trailer.
            v.add(v.box((nose - 2.80, nose - 2.22), (1.17, 1.21), (0.95, 3.62), 0.015, 1), "body", True)
        if not v.far:
            for z0 in (1.4, 1.55, 1.7):
                q = np.linspace(0, 1, 9)
                v.add(tube(np.column_stack([nose - 2.3 - 0.55 * q, 0.3 * np.sin(q * 5) + 0.1, z0 - 0.35 * np.sin(q * np.pi)]), 0.016, 5), "rubber")
            v.add(tube([(nose - 2.42, -0.95, 0.9), (nose - 2.42, -0.95, 3.3), (nose - 2.52, -0.95, 3.45)], 0.065, 10), "steel")

    def trailer(self, v, front, colours, team, sign_, opened=False):
        """13.6 m long. On its sides a team's colours and name, and below them lockers."""
        back, half, low, high = front - 13.6, 1.265, 1.10, 3.98
        holes = []
        if opened:
            # What is behind the open side: x from, x to.
            a, b = back + 3.2, back + 8.6
            holes = [(box_of((a, b), (-half - 0.3, 0.75), (low + 0.10, high - 0.28)), "inside")]
        body = v.box((back, front), (-half, half), (low, high), 0.05, 3)
        v.shell(body, "white", holes=holes)

        def livery(view, sign):
            # Two bands that rise to the front, cut where the side is open.
            for x0, x1, slope, name in ((front - 4.6, front - 0.06, 1.1, "body"), (front - 5.3, front - 4.75, 1.1, "trim")):
                v.patch(view, [(x0, low + 0.06), (x1, low + 0.06), (x1 if name == "body" else x1 + slope, high - 0.06), (x0 + slope, high - 0.06)], name, 0, 0.004)
            v.patch(view, [(back + 0.06, low + 0.06), (front - 4.72, low + 0.06), (front - 4.64, low + 0.28), (back + 0.06, low + 0.28)], "trim", 0, 0.005)
            if not (opened and sign < 0):
                self.write(v, view, team, back + 0.5, front - 5.2, 2.05, *colours["letters"])
                self.write(v, view, "motorsport", back + 0.6, back + 4.2, 1.52, *colours["letters"], most=1)
            else:
                self.write(v, view, sign_, back + 1.0, back + 2.5, 2.1, *colours["letters"])
            self.write(v, view, sign_, front - 2.7, front - 0.9, 1.75, *colours["sign"])
            for x0 in (front - 1.3, back + 2.65):
                # Rows of rivets are too fine, but joints of the panels aren't.
                v.seam(view, [(x0, low + 0.05), (x0, high - 0.05)], wide=0.006, step=3.0)
            door = front - 6.6
            if not opened or sign > 0:
                v.seam(view, [(door, low + 0.07), (door, 3.25), (door + 0.85, 3.25), (door + 0.85, low + 0.07)], wide=0.012, step=1.5)
                v.patch(view, [(door + 0.68, 2.0), (door + 0.76, 2.0), (door + 0.76, 2.2), (door + 0.68, 2.2)], "plastic", 0.02, most=0)
        self.sides(livery)
        v.seam("back", [(-half + 0.05, low + 0.06), (-half + 0.05, high - 0.06), (half - 0.05, high - 0.06), (half - 0.05, low + 0.06)], wide=0.02)
        v.picture("back", -half + 0.07, half - 0.07, (low + 0.08, high - 0.08), PARTS["doors"], "parts")
        self.write(v, "back", sign_, -0.98, -0.28, 2.9, *colours["back"], most=1)
        # Below: a frame, lockers, legs, three axles, lamps.
        v.add(v.box((back + 0.05, front - 0.6), (-0.45, 0.45), (0.80, low + 0.02), 0.01, 1), "frame")
        for x0, x1 in ((front - 7.9, front - 4.9), (back + 0.55, back + 1.0)):
            v.add(v.box((x0, x1), (-half + 0.02, half - 0.02), (0.42, low + 0.02), 0.03, 1), "white")
        lockers = Skin(v.box((back, front), (-half + 0.02, half - 0.02), (0.42, low + 0.02), 0.03, 1))
        keep, v.skin = v.skin, lockers
        for view in ("right", "left"):
            for i in range(2):
                v.picture(view, front - 7.85 + 1.48 * i, front - 6.43 + 1.48 * i, (0.46, low - 0.02), PARTS["locker"], "parts")
        v.picture("back", -half + 0.10, -0.55, (0.62, 0.80), PARTS["truck_tail"], "parts")
        v.picture("back", 0.55, half - 0.10, (0.62, 0.80), tuple(np.array(PARTS["truck_tail"])[[2, 1, 0, 3]]), "parts")
        v.picture("back", -0.28, 0.28, (0.64, 0.76), PARTS[f"plate {v.plate} trailer"], "parts", most=1)
        for i in range(3):
            v.wheels(back + 2.05 + 1.31 * i, half - 0.06, 0.50, 0.38, 0.30, PARTS["truck_front"], self.paint_of(v, "parts"), 0.02)
            if v.far < 2:
                v.add(fender(back + 2.05 + 1.31 * i, 0.55, 0.50, np.linspace(0.35, np.pi - 0.35, (9, 5)[v.far]), 0.84, half - 0.04), "plastic", True)
        v.skin = keep
        v.add(v.box((back, back + 0.10), (-half + 0.02, half - 0.02), (0.56, 0.86), 0.02, 1), "plastic")
        if v.far < 2:
            v.add(v.box((front - 4.75, front - 4.60), (0.80, 0.95), (0.10, 1.12), 0.01, 1), "steel", True)
            v.add(v.box((front - 4.82, front - 4.53), (0.75, 1.0), (0.0, 0.10), 0.01, 1), "steel", True)
        if not v.far:
            v.add(v.box((front - 3.4, front - 2.0), (-0.75, 0.75), (high - 0.02, high + 0.24), 0.08, 2), "white")
            v.add(v.box((back + 1.5, back + 2.4), (-0.4, 0.4), (high - 0.02, high + 0.12), 0.05, 2), "white")
        if opened:
            self.inside(v, back + 3.2, back + 8.6, low, high, half)

    def inside(self, v, a, b, low, high, half):
        """What one sees through the open side, and the awning before it."""
        dark = self.paint_of(v, "parts", sees=0.38, dust=0.0)

        def standing(x0, x1, y, z0, z1, name, deep=0.4):
            """A cupboard with its face to the open side."""
            v.add(box_of((x0, x1), (y, y + deep), (z0, z1)), self.paint_of(v, "inside", colour=self.k.colour("steel_graphite")))
            face = np.array([(x0, y - 0.004, z0), (x1, y - 0.004, z0), (x1, y - 0.004, z1), (x0, y - 0.004, z1)])
            v.add((face, [(0, 1, 2, 3)]), dark.but(uv=spread(PARTS[name], (x0, x1), (z0, z1))))
        floor = low + 0.10
        if v.far < 2:
            standing(a + 0.05, a + 1.65, 0.33, floor, floor + 1.0, "drawers")
            standing(a + 0.05, a + 1.65, 0.40, floor + 1.15, floor + 2.3, "shelves", 0.33)
            standing(b - 2.2, b - 0.1, 0.30, floor, floor + 2.2, "shelves")
            standing(a + 1.9, b - 2.4, 0.25, floor, floor + 0.95, "drawers", 0.48)
            v.add(box_of((a + 1.85, b - 2.35), (0.18, 0.74), (floor + 0.95, floor + 1.0)), self.paint_of(v, "inside", colour=self.k.colour("galvanised")))
        # The side that is folded up, and cloth from it to two posts, which sags a little.
        out, edge = 4.2, high - 0.62
        n = (10, 5, 2)[v.far]
        m = (6, 4, 2)[v.far]
        x, t = np.linspace(a - 2.4, b + 1.4, n), np.linspace(0, 1, m)
        gx, gt = np.meshgrid(x, t, indexing="ij")
        ribs = 0.09 * np.abs(np.sin((gx - x[0]) / (x[-1] - x[0]) * 3 * np.pi)) - 0.09
        z = high - 0.12 - (high - 0.12 - edge) * gt + ribs * np.sin(np.pi * np.clip(gt, 0, 1)) * 1.0
        grid = np.stack([gx, -half - out * gt, z], -1).reshape(-1, 3)
        at = np.arange(n * m).reshape(n, m)
        up = [(at[i, j], at[i, j + 1], at[i + 1, j + 1], at[i + 1, j]) for i in range(n - 1) for j in range(m - 1)]
        cloth = self.paint_of(v, "cloth", sees=0.95)
        v.add((grid, up), cloth)
        v.add((grid - (0, 0, 0.012), [f[::-1] for f in up]), cloth.but(sees=0.45))
        valance = np.concatenate([np.stack([x, np.full(n, -half - out - 0.005), z.reshape(n, m)[:, -1] - d], -1) for d in (0.30, -0.005)])
        front = [(i, i + 1, n + i + 1, n + i) for i in range(n - 1)]
        for y, faces in ((0, front), (0.012, [f[::-1] for f in front])):
            v.add((valance + (0, y, 0), faces), "body")
        if v.far == 2:
            # The open side as a picture, and the posts.
            v.patch("right", [(a, low + 0.1), (b, low + 0.1), (b, high - 0.28), (a, high - 0.28)], self.paint_of(v, "inside", colour=self.k.colour("steel_graphite", 0.8)), 0, 0.002)
            for x0, x1, z0, z1, name in ((a + 0.4, a + 1.9, floor, floor + 0.9, "drawers"), (a + 2.1, b - 2.4, floor, floor + 0.85, "drawers"), (a + 0.4, a + 1.9, floor + 1.1, floor + 2.0, "shelves"), (b - 2.1, b - 0.4, floor, floor + 2.0, "shelves")):
                v.picture("right", x0, x1, (z0, z1), PARTS[name], dark, 0.016)
            for px in np.linspace(x[0] + 0.05, x[-1] - 0.05, 4):
                v.add(tube([(px, -half - out + 0.05, FOOT), (px, -half - out + 0.05, edge)], 0.04, 3), "steel")
            return
        for px in np.linspace(x[0] + 0.05, x[-1] - 0.05, 4):
            v.add(tube([(px, -half - out + 0.05, FOOT), (px, -half - out + 0.05, edge - 0.02)], 0.032, 8 if not v.far else 4), "steel")
            v.add(tube([(px, -half + 0.0, high - 0.14), (px, -half - out + 0.05, edge - 0.03)], 0.026, 6 if not v.far else 4), "steel")
        # On the ground: mats, a cupboard on wheels, tyres, a table, and steps up to the floor.
        mats = self.paint_of(v, "parts", dust=0.5, colour=(0.42, 0.42, 0.42))
        for i in range(4):
            for j in range(2):
                x0, y0 = a - 0.9 + 1.9 * i, -half - 0.5 - 1.7 * (j + 1)
                u = np.array(PARTS["deck"], float) / SIDE
                uv = lambda p, n, x0=x0, y0=y0, u=u: np.stack([u[0] + (u[2] - u[0]) * np.clip((p[..., 0] - x0) / 1.88, 0.01, 0.99), u[1] + (u[3] - u[1]) * np.clip((p[..., 1] - y0) / 1.68, 0.01, 0.99)], -1)
                v.add(box_of((x0, x0 + 1.88), (y0, y0 + 1.68), (-0.10, 0.045)), mats.but(uv=uv, sees=0.6))
        for x0, name in ((a - 0.6, "drawers"), (a + 0.55, "drawers")):
            y0 = -half - 1.35
            v.add(v.box((x0, x0 + 1.0), (y0, y0 + 0.5), (0.18, 1.02), 0.02, 1), self.paint_of(v, "body", sees=0.6))
            face = np.array([(x0 + 0.03, y0 - 0.004, 0.22), (x0 + 0.97, y0 - 0.004, 0.22), (x0 + 0.97, y0 - 0.004, 0.96), (x0 + 0.03, y0 - 0.004, 0.96)])
            v.add((face, [(0, 1, 2, 3)]), self.paint_of(v, "parts", sees=0.6, dust=0.1).but(uv=spread(PARTS[name], (x0, x0 + 1.0), (0.2, 1.0))))
        for x0, count in ((b - 0.1, 4), (b + 0.65, 3)):
            r, y0 = 0.33, -half - 1.2
            u = np.array(PARTS["tyres"], float) / SIDE
            uv = lambda p, n, y0=y0, x0=x0: np.stack([u[0] + (u[2] - u[0]) * (0.5 + 0.49 * n[..., 0]), u[3] - (u[3] - u[1]) * np.clip((p[..., 2] - 0.045) / (0.27 * 4), 0.0, 1)], -1)
            sides = (18, 9)[v.far]
            q = np.arange(sides) / sides * 2 * np.pi
            ring = lambda r_, z_: np.column_stack([x0 + r_ * np.cos(q), y0 + r_ * np.sin(q), np.full(sides, z_)])
            top = 0.045 + 0.27 * count
            v.add(lofted([ring(r, 0.045), ring(r, top), ring(r * 0.62, top - 0.005), ring(r * 0.60, top - 0.25)]), self.paint_of(v, "parts", uv=uv, sees=0.6, dust=0.2))
        if not v.far:
            for i in range(3):
                v.add(v.box((b - 1.5, b - 0.7), (-half - 0.30 - 0.27 * i, -half - 0.06 - 0.27 * i), (0.90 - 0.29 * i, 0.94 - 0.29 * i), 0.01, 1), "steel")
            for x0 in (b - 1.5, b - 0.7):
                v.add(tube([(x0, -half - 0.95, 0.05), (x0, -half - 0.02, 1.14)], 0.03, 5), "steel")
                v.add(tube([(x0, -half - 0.90, 0.10), (x0, -half - 0.90, 1.10), (x0, -half - 0.05, 2.10)], 0.018, 5), "steel")
            table = self.paint_of(v, "white", sees=0.6)
            v.add(v.box((a + 2.3, a + 4.1), (-half - 3.3, -half - 2.6), (0.72, 0.755), 0.01, 1), table)
            for x0 in (a + 2.4, a + 4.0):
                for y0 in (-half - 3.2, -half - 2.7):
                    v.add(tube([(x0, y0, 0.0), (x0, y0, 0.73)], 0.016, 5), "steel")

    def transporter(self, far, plate, body, trim, team, sign_, opened=False, letters_="steel_graphite"):
        """Tractor and trailer, 16.4 m long."""
        v = self.vehicle(far, body, trim, 0.9)
        v.plate = plate
        colours = {"letters": (letters_, 0.9), "sign": ("steel_white", 1.05), "back": (body if isinstance(body, str) else body[0], 1.0)}
        self.truck(v, 8.2, colours)
        self.sides(lambda view, sign: self.write(v, view, sign_, 7.05, 7.55, 1.02, "steel_white", most=1))
        self.trailer(v, 5.45, colours, team, sign_, opened)
        return v.done()

    # ---- The others

    def ambulance(self, far):
        """The van of the kit `paddock`, with a high roof of its own."""
        car = self.cars.marked(far, "van", ("steel_white", 1.05), "ambulance")
        for left in (True, False):
            car.band(left, (0.80, 5.26), (0.86, 1.02), "steel_red")
            car.band(left, (0.80, 5.26), (0.765, 0.835), "steel_yellow")
            car.write(left, "ambulanz", (2.72, 5.02), 1.30, "steel_red", on_house=True)
            car.write(left, "pulse", (1.62, 2.18), 1.08 - 0.42, "steel_red", most=0)
        v = self.vehicle(far, ("steel_white", 1.05), dust=0.85)
        # The roof: from the windscreen's edge up, and round at all its edges.
        levels = [(1.93, -2.58, 1.02, 0.795, 0.16, 0.30), (2.05, -2.57, 0.92, 0.80, 0.16, 0.30), (2.30, -2.55, 0.62, 0.775, 0.16, 0.30), (2.44, -2.51, 0.36, 0.72, 0.16, 0.30), (2.52, -2.42, 0.10, 0.62, 0.16, 0.28), (2.55, -2.25, -0.20, 0.45, 0.14, 0.22)]
        z = ([1.93, 2.0, 2.08, 2.2, 2.3, 2.38, 2.44, 2.49, 2.52, 2.54, 2.55], [1.93, 2.06, 2.30, 2.44, 2.52, 2.55], [1.93, 2.30, 2.50, 2.55])[far]
        v.shell(tower(finer(levels, z), (5, 3, 1)[far], 0.10), "body")
        self.sides(lambda view, sign: self.write(v, view, "notruf", -1.75, -0.45, 2.10, "steel_red", most=1))
        self.write(v, "back", "rettung", -0.42, 0.42, 2.16, "steel_red", most=1)
        self.bar(v, 0.16, 0.56, 2.47, "blue_bar", 0.24, 0.13)
        self.bar(v, -2.36, 0.34, 2.50, "blue_bar", 0.16, 0.11)
        if not far:
            v.add(v.box((-1.7, -0.8), (-0.36, 0.36), (2.52, 2.64), 0.05, 2), "body")
        return together([car.done(), v.done()])

    def fire_engine(self, far):
        v = self.vehicle(far, "steel_red", ("steel_yellow", 1.05), 0.85)
        back = -3.95
        half = 1.24
        # The body with lockers behind shutters.
        box = v.box((back, 0.72), (-half, half), (0.98, 3.06), 0.05, 3)
        shutters = [(-3.72, -2.92), (-2.82, -1.32), (-1.22, 0.52)]
        v.shell(box, "body")
        body = v.skin

        def lockers(view, sign):
            for x0, x1 in shutters:
                v.seal_of(view, (x0, x1), (1.30, 2.68))
                v.picture(view, x0, x1, (1.30, 2.68), PARTS["shutter"], "parts", 0.016)
            v.patch(view, [(back + 0.04, 1.08), (0.68, 1.08), (0.68, 1.22), (back + 0.04, 1.22)], "trim", 0, 0.005)
            self.write(v, view, "feuerwehr", -2.55, -0.65, 2.75, "steel_white", high=0.25)
        self.sides(lockers)
        v.seal_of("back", (-0.62, 0.62), (1.30, 2.68))
        v.picture("back", -0.62, 0.62, (1.30, 2.68), PARTS["shutter"], "parts", 0.016)
        for a, b in ((-1.18, -0.68), (0.68, 1.18)):
            v.picture("back", a, b, (1.10, 2.90), PARTS["chevron"], "parts")
        # Below, before and behind the rear wheels.
        rear, front = -2.10, 2.42
        for x0, x1 in ((back + 0.02, rear - 0.68), (rear + 0.68, 0.70)):
            v.add(v.box((x0, x1), (-half + 0.02, half - 0.02), (0.48, 1.0), 0.03, 1), "body")
            v.skin = Skin(v.box((x0, x1), (-half + 0.02, half - 0.02), (0.48, 1.0), 0.03, 1))
            for view in ("right", "left"):
                middle = [x0 + 0.05, x1 - 0.05] if x0 < rear else [x0 + 0.05, (x0 + x1) / 2, x1 - 0.05]
                for a, b in zip(middle[:-1], middle[1:]):
                    v.picture(view, a, b, (0.53, 0.95), PARTS["locker"], self.paint_of(v, "parts", colour=(0.95, 0.24, 0.17)))
            if x0 < rear:
                v.picture("back", -half + 0.12, -0.60, (0.62, 0.78), PARTS["truck_tail"], "parts")
                v.picture("back", 0.60, half - 0.12, (0.62, 0.78), tuple(np.array(PARTS["truck_tail"])[[2, 1, 0, 3]]), "parts")
                v.picture("back", -0.28, 0.28, (0.62, 0.74), PARTS["plate fire_engine"], "parts", most=1)
        v.skin = body
        v.wheels(rear, half - 0.02, 0.50, 0.28, 0.30, PARTS["truck_rear"], self.paint_of(v, "parts"), 0.13, True)
        v.add(v.box((back + 0.1, 3.0), (-0.45, 0.45), (0.55, 1.0), 0.02, 1), "frame")
        if far < 2:
            v.add(fender(rear, 0.58, 0.50, np.linspace(0.1, np.pi - 0.1, (12, 6)[far]), 0.62, half + 0.01), "plastic", True)
        # A long cab for the crew, 3.1 m high.
        nose = 3.95
        levels = [(0.42, 1.0, nose - 0.10, 1.20, 0.05, 0.20), (0.55, 0.78, nose - 0.02, 1.24, 0.05, 0.24), (0.95, 0.76, nose, 1.25, 0.05, 0.26), (1.45, 0.76, nose - 0.03, 1.25, 0.05, 0.26), (2.0, 0.76, nose - 0.10, 1.24, 0.05, 0.25),
                  (2.62, 0.76, nose - 0.24, 1.22, 0.05, 0.24), (2.86, 0.77, nose - 0.36, 1.18, 0.07, 0.24), (2.98, 0.80, nose - 0.52, 1.10, 0.09, 0.24), (3.03, 0.92, nose - 0.75, 0.95, 0.10, 0.22)]
        z = {0: [0.42, 0.47, 0.55, 0.75, 0.95, 1.2, 1.45, 1.75, 2.05, 2.35, 2.62, 2.75, 2.86, 2.93, 2.98, 3.01, 3.03], 1: [0.42, 0.55, 0.95, 1.45, 2.05, 2.62, 2.86, 2.98, 3.03], 2: [0.42, 0.95, 1.45, 2.62, 2.95, 3.03]}[far]
        first = [(front + 1.08, 1.50), (front + 0.98, 2.50), (front + 0.10, 2.50), (front + 0.10, 1.50)]
        second = [(1.92, 1.50), (1.92, 2.50), (1.04, 2.50), (1.04, 1.50)]
        windows = [("front", [(-1.08, 1.50), (1.08, 1.50), (1.04, 2.62), (-1.04, 2.62)], 0.10)] + [(view, one, 0.07) for view in ("right", "left") for one in (first, second)]
        v.shell(tower(finer(levels, z), (4, 2, 2)[far], 0.09), "body", [(front, 0.62, 0.52, 1.25)], windows)
        v.wheels(front, 1.22, 0.50, 0.30, 0.30, PARTS["truck_front"], self.paint_of(v, "parts"), -0.02)
        for y in (-0.60, 0.60):
            v.patch("front", [(y - 0.24, 1.54), (y + 0.24, 1.54), (y + 0.20, 2.10), (y - 0.20, 2.10)], "seat", 0.10, -0.018, most=0)
            v.patch("front", [(y - 0.12, 2.15), (y + 0.12, 2.15), (y + 0.10, 2.33), (y - 0.10, 2.33)], "seat", 0.05, -0.018, most=0)
            v.seam("front", [(y - 0.44, 1.53), (y + 0.32, 1.64)], "rubber", 0, wide=0.024, lift=0.012)

        def cab(view, sign):
            v.patch(view, [(0.82, 1.10), (front - 0.66, 1.10), (front - 0.66, 1.24), (0.82, 1.24)], "trim", 0, 0.005)
            v.patch(view, [(front + 0.64, 1.10), (front + 1.24, 1.10), (front + 1.22, 1.24), (front + 0.60, 1.24)], "trim", 0, 0.005, most=1)
            v.seam(view, [(front + 1.14, 0.95), (front + 1.13, 1.45), (front + 1.02, 2.60), (front + 0.02, 2.60), (front + 0.02, 1.20)])
            v.seam(view, [(front - 0.42, 1.16), (front - 0.42, 2.60), (0.94, 2.60), (0.94, 0.60), (front - 0.68, 0.60)])
            for x0 in (front + 0.14, 1.72):
                v.patch(view, [(x0, 1.34), (x0 + 0.18, 1.34), (x0 + 0.18, 1.39), (x0, 1.39)], "plastic", 0.012, 0.014, most=0)
            for x0, x1 in ((front + 0.72, front + 1.10), (1.0, 1.66)):
                v.patch(view, [(x0, 0.56), (x1, 0.56), (x1, 0.72), (x0, 0.72)], "dark", 0.02, most=1)
        self.sides(cab)
        v.picture("front", -0.70, 0.70, (1.00, 1.30), PARTS["grille"], "parts", rings=2)
        v.patch("front", [(-1.08, 0.50), (1.08, 0.50), (1.08, 0.92), (-1.08, 0.92)], "white", 0, 0.008, 2)
        for box_, a, b in ((PARTS["truck_lamp"], 0.68, 1.05), (tuple(np.array(PARTS["truck_lamp"])[[2, 1, 0, 3]]), -1.05, -0.68)):
            v.picture("front", a, b, (0.60, 0.84), box_, "parts", 0.014, rings=2)
        v.picture("front", -0.28, 0.28, (0.62, 0.74), PARTS["plate fire_engine"], "parts", 0.016, 1)
        self.write(v, "front", "feuerwehr", -0.62, 0.62, 1.30, "steel_white", most=1, high=0.20)
        self.mirror(v, nose - 0.32, 1.32, 1.72, 0.58, 0.13, 0.23, 0.14)
        self.bar(v, 2.75, 0.95, 3.02, "blue_bar", 0.30, 0.16)
        self.bar(v, back + 0.35, 0.30, 3.05, "blue_bar", 0.18, 0.14)
        # A ladder on its rack, a chest, and a pump's outlets at the back.
        if far < 2:
            for y in (0.28, 0.66):
                v.add(v.box((back + 0.2, 0.55), (y - 0.025, y + 0.025), (3.24, 3.33), 0.01, 1), "steel")
            for x in np.linspace(back + 0.35, 0.4, 15 if not far else 6):
                v.add(tube([(x, 0.28, 3.285), (x, 0.66, 3.285)], 0.014, 5 if not far else 3), "steel")
            for x in (back + 0.7, -0.3):
                v.add(v.box((x, x + 0.06), (0.15, 0.80), (3.03, 3.24), 0.01, 1), "steel")
        v.add(v.box((-2.9, -0.3), (-0.95, -0.25), (3.02, 3.36), 0.03, 1), "steel")
        return v.done()

    def recovery(self, far):
        """A truck with a flat bed, on which it pulls what broke down."""
        v = self.vehicle(far, "steel_yellow", "steel_graphite", 1.1)
        nose, half = 3.95, 1.16
        x = nose - 1.35
        levels = [(0.42, nose - 1.7, nose - 0.10, half - 0.05, 0.05, 0.20), (0.55, nose - 1.98, nose - 0.02, half - 0.01, 0.06, 0.24), (0.95, nose - 2.0, nose, half, 0.07, 0.26), (1.42, nose - 2.0, nose - 0.04, half, 0.07, 0.26), (1.9, nose - 2.0, nose - 0.16, half - 0.02, 0.07, 0.25),
                  (2.36, nose - 1.99, nose - 0.32, half - 0.05, 0.08, 0.24), (2.56, nose - 1.96, nose - 0.48, half - 0.10, 0.10, 0.24), (2.66, nose - 1.88, nose - 0.72, half - 0.20, 0.12, 0.22), (2.69, nose - 1.70, nose - 0.95, half - 0.38, 0.12, 0.18)]
        z = {0: [0.42, 0.47, 0.55, 0.75, 0.95, 1.18, 1.42, 1.65, 1.9, 2.14, 2.36, 2.47, 2.56, 2.62, 2.66, 2.68, 2.69], 1: [0.42, 0.55, 0.95, 1.42, 1.9, 2.36, 2.56, 2.66, 2.69], 2: [0.42, 0.95, 1.42, 2.36, 2.60, 2.69]}[far]
        side = [(x + 0.95, 1.46), (x + 0.78, 2.28), (x - 0.10, 2.28), (x - 0.10, 1.46)]
        windows = [("front", [(-0.98, 1.48), (0.98, 1.48), (0.93, 2.38), (-0.93, 2.38)], 0.10), ("right", side, 0.07), ("left", side, 0.07)]
        v.shell(tower(finer(levels, z), (4, 2, 2)[far], 0.09), "body", [(x, 0.54, 0.45, half)], windows)
        for y in (-0.55, 0.55):
            v.patch("front", [(y - 0.22, 1.52), (y + 0.22, 1.52), (y + 0.19, 2.0), (y - 0.19, 2.0)], "seat", 0.08, -0.018, most=0)
            v.seam("front", [(y - 0.40, 1.50), (y + 0.30, 1.60)], "rubber", 0, wide=0.022, lift=0.012)

        def cab(view, sign):
            v.seam(view, [(x + 1.03, 0.90), (x + 1.02, 1.42), (x + 0.84, 2.37), (x - 0.18, 2.37), (x - 0.18, 1.05)])
            v.patch(view, [(x - 0.04, 1.30), (x + 0.14, 1.30), (x + 0.14, 1.35), (x - 0.04, 1.35)], "plastic", 0.012, 0.014, most=0)
            v.patch(view, [(x + 0.64, 0.55), (x + 1.02, 0.55), (x + 1.02, 0.70), (x + 0.64, 0.70)], "dark", 0.02, most=0)
            self.write(v, view, "bergung", x - 0.12, x + 0.95, 1.02, "steel_graphite", high=0.22, most=1)
        self.sides(cab)
        v.picture("front", -0.64, 0.64, (0.98, 1.26), PARTS["grille"], "parts", rings=2)
        v.patch("front", [(-1.02, 0.48), (1.02, 0.48), (1.0, 0.88), (-1.0, 0.88)], "plastic", 0, 0.008, 2)
        for box_, a, b in ((PARTS["truck_lamp"], 0.66, 1.0), (tuple(np.array(PARTS["truck_lamp"])[[2, 1, 0, 3]]), -1.0, -0.66)):
            v.picture("front", a, b, (0.58, 0.80), box_, "parts", 0.014, rings=2)
        v.picture("front", -0.28, 0.28, (0.60, 0.72), PARTS["plate recovery"], "parts", 0.016, 1)
        self.write(v, "front", "bergung", -0.50, 0.50, 1.28, "steel_graphite", most=1, high=0.18)
        v.wheels(x, half - 0.03, 0.43, 0.26, 0.26, PARTS["truck_front"], self.paint_of(v, "parts"), -0.02)
        rear, back = -1.85, -4.35
        v.wheels(rear, half + 0.02, 0.43, 0.26, 0.26, PARTS["truck_rear"], self.paint_of(v, "parts"), 0.12, True)
        v.add(v.box((back + 0.4, nose - 1.6), (-0.42, 0.42), (0.55, 0.88), 0.02, 1), "frame")
        # The bed, with the plate's pattern on it, a rim along both sides, and a slope at its end.
        front, top = nose - 2.12, 1.04
        u = np.array(PARTS["deck"], float) / SIDE
        for i in range((5, 5, 1)[far]):
            for j in range(2 if far < 2 else 1):
                long, wide = (front - back - 0.9) / (5, 5, 1)[far], 2.36 / (2 if far < 2 else 1)
                x0, y0 = back + 0.9 + long * i, -1.18 + wide * j
                uv = lambda p, n, x0=x0, y0=y0: np.stack([u[0] + (u[2] - u[0]) * np.clip((p[..., 0] - x0) / long, 0.01, 0.99), u[1] + (u[3] - u[1]) * np.clip((p[..., 1] - y0) / wide, 0.01, 0.99)], -1)
                v.add((np.array([(x0, y0, top), (x0 + long, y0, top), (x0 + long, y0 + wide, top), (x0, y0 + wide, top)]), [(0, 1, 2, 3)]), self.paint_of(v, "parts", uv=uv, dust=0.6, sees=0.95, colour=(0.8, 0.8, 0.8)))
        slope = np.array([(back, -1.2, 0.80), (back + 0.9, -1.2, top), (back + 0.9, 1.2, top), (back, 1.2, 0.80)])
        v.add((slope, [(0, 1, 2, 3)]), self.paint_of(v, "steel", sees=0.9))
        v.add(box_of((back + 0.9, front), (-1.2, 1.2), (top - 0.14, top - 0.004)), "trim")
        for y0, y1 in ((-1.27, -1.18), (1.18, 1.27)):
            v.add(v.box((back + 0.05, front), (y0, y1), (top - 0.20, top + 0.09), 0.012, 1), "body")
        keep = v.skin
        # Below it lockers, the tail lamps on a bar, and mudguards.
        for x0, x1 in ((rear + 0.62, front - 0.30), (back + 0.55, rear - 0.60)):
            shape_ = v.box((x0, x1), (-1.16, 1.16), (0.44, 0.88), 0.03, 1)
            v.add(shape_, "trim")
            v.skin = Skin(shape_)
            for view in ("right", "left"):
                v.picture(view, x0 + 0.05, x1 - 0.05, (0.48, 0.84), PARTS["locker"], "parts", most=1)
        bumper = v.box((back + 0.10, back + 0.26), (-1.2, 1.2), (0.50, 0.70), 0.02, 1)
        v.add(bumper, "plastic")
        v.skin = Skin(bumper)
        v.picture("back", -1.14, -0.62, (0.52, 0.68), PARTS["truck_tail"], "parts")
        v.picture("back", 0.62, 1.14, (0.52, 0.68), tuple(np.array(PARTS["truck_tail"])[[2, 1, 0, 3]]), "parts")
        v.picture("back", -0.55, 0.55, (0.52, 0.68), PARTS["checks"], "parts", most=1)
        v.skin = keep
        if far < 2:
            v.add(fender(rear, 0.50, 0.43, np.linspace(0.35, np.pi - 0.35, (10, 5)[far]), 0.62, 1.18), "plastic", True)
        # A wall behind the cab with a winch, a rope and lamps on a frame.
        v.add(v.box((front - 0.06, front), (-1.2, 1.2), (top, top + 0.85), 0.015, 1), "body")
        if far < 2:
            sides = (10, 5)[far]
            for y in (-1.12, 1.12):
                v.add(tube([(front - 0.03, y, top + 0.8), (front - 0.03, y, 2.62)], 0.035, sides), "trim")
            v.add(tube([(front - 0.03, -1.12, 2.62), (front - 0.03, 1.12, 2.62)], 0.035, sides), "trim")
            v.add(tube([(front - 0.38, -0.30, top + 0.20), (front - 0.38, 0.30, top + 0.20)], 0.13, (12, 6)[far]), "steel")
            v.add(v.box((front - 0.55, front - 0.10), (0.30, 0.52), (top, top + 0.38), 0.03, 1), "trim")
            v.add(v.box((front - 0.55, front - 0.10), (-0.52, -0.30), (top, top + 0.38), 0.03, 1), "trim")
        if not far:
            v.add(tube([(front - 0.45, 0, top + 0.10), (back + 1.4, 0.05, top + 0.02)], 0.009, 5), "steel")
            for y in (-0.75, 0.75):
                # Ramps for low cars, strapped to the bed.
                v.add(v.box((back + 1.6, back + 3.2), (y - 0.16, y + 0.16), (top + 0.005, top + 0.09), 0.02, 1), "steel")
        self.mirror(v, nose - 0.32, half + 0.06, 1.62, 0.52, 0.12, 0.22, 0.12)
        self.bar(v, nose - 1.35, 0.80, 2.70, "amber_bar", 0.28, 0.14)
        self.bar(v, front - 0.03, 0.55, 2.66, "amber_bar", 0.16, 0.10)
        return v.done()

    def course_car(self, far):
        """The estate car of the kit `paddock`, for the race's control."""
        car = self.cars.marked(far, "estate", ("steel_white", 1.05), "course_car")
        for left in (True, False):
            car.band(left, (0.64, 3.96), (0.655, 0.765), "steel_orange")
            car.write(left, "rennleitung", (1.46, 3.16), 0.455, "steel_graphite", high=0.19)
        v = self.vehicle(far, ("steel_white", 1.05), dust=0.7)
        self.bar(v, -0.42, 0.52, 1.50, "amber_bar", 0.24, 0.10)
        if far < 2:
            for y in (-0.30, 0.30):
                v.add(v.box((-0.48, -0.36), (y - 0.03, y + 0.03), (1.43, 1.51), 0.01, 1), "plastic")
        return together([car.done(), v.done()])


class Cars(Things):
    """The cars of the kit `paddock` with our own plates, and with round wheels from further away too."""

    def __init__(self, k, parts, marks):
        Solids.__init__(self, k)
        self.car, self.kit, self.parts, self.marks, self.number = THEIRS, None, parts, marks, None
        self.metal, self.glass, self.rubber, self.plastic, self.cloth = (k.surface(name) for name in ("steel_painted", "glass", "rubber_old", "plastic_worn", "cloth"))
        self.dark = k.colour("rubber", 0.75)

    def marked(self, far, name, paint, number):
        self.number = Area(*PARTS["plate " + number])
        return Marked(self, CARS[name], far, np.array(self.k.colour(*paint)) * 0.92, 0)

    def plate(self, corners, area, sheet, colour=(1, 1, 1), sees=0.8):
        return super().plate(corners, self.number, self.parts, colour, sees)

    def block(self, x, y, z, round_, sheet, colour, level=0, sees=0.8):
        # Mirrors keep their round edges a little longer.
        return super().block(x, y, z, round_, sheet, colour, 0 if level == 1 and round_ >= 0.04 else level, sees)

    def wheel(self, centre, radius, wide, side, rim, level, sheet=None, colour=None):
        """With 24, 20 and 12 sides, and a round edge between side and tread."""
        (x, y, z), sides = centre, (24, 20, 12)[level]
        q = np.linspace(0, 2 * np.pi, sides + 1)
        rows = ([(-0.5, 0.82), (-0.42, 0.95), (-0.28, 1.0), (0.28, 1.0), (0.41, 0.965), (0.48, 0.88), (0.5, 0.78), (0.47, 0.665), (0.36, 0.63)], [(-0.5, 0.95), (0.30, 1.0), (0.46, 0.92), (0.42, 0.64)], [(-0.5, 0.95), (0.35, 1.0), (0.5, 0.88)])[level]
        ring = lambda pairs: np.array([[(x + side * w * wide, y + r * radius * np.cos(a), z + r * radius * np.sin(a)) for a in q] for w, r in pairs])
        way = np.array([[(side * w * (1.4 if abs(w) > 0.4 else 0.5), np.cos(a), np.sin(a)) for a in q] for w, _ in rows])
        colours = np.array(self.k.colour("rubber")) * np.array([1.0 if abs(w) > 0.35 else 1.35 for w, _ in rows])[:, None, None]
        uv = np.stack(np.broadcast_arrays(q[None] * radius / 1.5, np.arange(len(rows))[:, None] * 0.04), -1)
        out = [sheet_of(ring(rows), uv, np.broadcast_to(colours, (len(rows), len(q), 3)), self.rubber, way, np.clip(0.55 + 0.25 * np.sin(q)[None] * np.ones((len(rows), 1)), 0.2, 0.9))]
        w, r = rows[-1]
        deep = 0.13 if rim != "steel" else 0.02
        dish = [(w, r, 0.93), (w - 0.06, r * 0.86, 0.80), (w - deep, r * 0.2, 0.17), (w - deep, 0.0, 0.0)] if level == 0 else [(w, r, 0.93), (w - 0.06, r * 0.86, 0.80), (w - deep, 0.0, 0.0)] if level == 1 else [(w + 0.01, r, 0.99), (w, 0.0, 0.0)]
        middle = np.array([[(0.5 + 0.5 * on * np.cos(a) * side, 0.5 - 0.5 * on * np.sin(a)) for a in q] for _, _, on in dish])
        face = ring([(w, r) for w, r, _ in dish])
        out.append(sheet_of(face, RIMS[rim].uv(middle[..., 0], middle[..., 1]), (1, 1, 1), self.car, np.broadcast_to((side, 0, 0.0), face.shape), 0.72))
        return out


class Marked(Body):
    """One of those cars with stripes and words on it. Its parts are in the other kit's way round, until `done` turns its nose to +x."""

    def __init__(self, *car):
        super().__init__(*car)
        self.more = []
        self.all = self.parts()
        if self.level < 2:
            self.all += mirrored([part for wheel in self.c["wheels"] for part in self.lip(wheel)])

    def metal(self, place, colour=None, dirt=1.0):
        # More dust than on a visitor's car.
        return super().metal(place, colour, 2.4 * dirt)

    def lip(self, wheel):
        """The edge of an arch: it stands out and turns inwards, and is round where the skirt itself has corners. Two parts."""
        r, z, foot = self.c["arch"], self.c["radius"], self.c["sill"] + 0.085
        q = np.linspace(0, np.pi, (19, 14)[self.level])
        out, near = (0.009, 0.014)[self.level], r * (0.985, 0.965)[self.level]

        def row(far, by):
            a, up = np.concatenate([[wheel - far], wheel - far * np.cos(q), [wheel + far]]), np.concatenate([[foot], z + far * np.sin(q), [foot]])
            return self.skin(self.u_of(a), up) + (by, 0, 0)
        edge = row(near, out)
        rows = [edge, row(r + 0.030, out), row(r + 0.048, 0.0)] if self.level == 0 else [edge, row(r + 0.045, 0.002)]
        away = unit((edge - (0, wheel - self.long / 2, z)) * (0, 1, 1))
        flat = np.tile((1.0, 0, 0), (len(edge), 1))
        ways = [unit(flat - 0.4 * away), unit(flat + 0.3 * away), unit(flat + 0.8 * away)] if self.level == 0 else [flat, unit(flat + 0.6 * away)]
        inside = np.stack([edge - (0.09, 0, 0), edge])
        return [self.sheet(np.stack(rows), np.stack(ways), normal=np.stack(ways)),
                sheet_of(inside, np.full((*inside.shape[:2], 2), 0.3), self.s.dark, self.s.rubber, np.stack([-away, -away]), 0.2)]

    def side_of(self, left, surface):
        """A surface as a function, on one side of the car. The other kit makes only its left one, which is the right one seen from before it."""
        return surface if left else lambda u, v: surface(u, v) * np.array([-1.0, 1, 1])

    def band(self, left, a, z, colour):
        """A stripe from a[0] to a[1], in m from the nose, with the car's dust on it."""
        c, t = self.patch(self.side_of(left, self.panel), (self.u_of(a[0]), self.u_of(a[1])), z, colour=self.s.k.colour(colour), lift=0.003, steps=(22, 1) if not self.level else (12, 1), sheet=self.s.metal)
        c = c.copy()
        c[:, 9:12] = self.metal(c[:, :3], c[:, 9:12])[0]
        self.more.append((c, t))

    def write(self, left, name, a, z, colour, high=None, on_house=False, most=2):
        """One of MARKS from a[0] to a[1], and from z up."""
        if self.level > most:
            return
        x0, y0, x1, y1 = MARKS[name]
        high = high or (a[1] - a[0]) * (y1 - y0) / (x1 - x0)
        on = self.panel
        if on_house:
            # Above the belt line, where the wall is as good as flat.
            def on(a_, z_):
                a_, z_ = np.broadcast_arrays(np.asarray(a_, float), np.asarray(z_, float))
                g = np.interp(a_, self.base(np.arange(3.0, 9.0))[:, 0], np.arange(3.0, 9.0))
                low, top = self.house(g, 0.0)[..., 2], self.house(g, 1.0)[..., 2]
                return self.house(g, (z_ - low) / (top - low))
        ends = a if on_house else tuple(self.u_of(np.array(a)))
        self.more.append(self.patch(self.side_of(left, on), ends if left else ends[::-1], (z, z + high), Area(*MARKS[name]), np.array(self.s.k.colour(colour)) * 0.2, lift=0.006, steps=(10, 2), sheet=self.s.marks))

    def done(self):
        return ours(moved(together(self.all + self.more), turn=np.pi / 2), self.s.parts)


def box_of(x, y, z):
    """A plain box."""
    return lofted([[(x[0], y[0], h), (x[1], y[0], h), (x[1], y[1], h), (x[0], y[1], h)] for h in z])


def ribbon(curve, wide, y, deep):
    """The lip of an arch: along points (x, z), `wide` in that plane and `deep` in y, with its outer side at `y`, on the left."""
    p = np.asarray(curve, float)
    n = unit(np.gradient(p, axis=0))[:, ::-1] * (1, -1)
    rings = [np.array([(a[0] - w[0] * s, h, a[1] - w[1] * s) for s, h in ((0, y), (0, y - deep), (wide, y - deep), (wide, y))]) for a, w in zip(p, n)]
    return outward(lofted(rings))


def fender(x, radius, z, q, inner, outer):
    """A mudguard over a wheel, over the angles `q`, on the left."""
    rings = [np.array([(x + r * np.cos(a), y, z + r * np.sin(a)) for r, y in ((radius, inner), (radius, outer), (radius + 0.03, outer), (radius + 0.03, inner))]) for a in q]
    return outward(lofted(rings))


def outward(body):
    """Turned inside out if its faces look inwards."""
    t, _ = split(body)
    inside = np.einsum("ij,ij->i", t[:, 0], np.cross(t[:, 1], t[:, 2])).sum() < 0
    return (body[0], [f[::-1] for f in body[1]]) if inside else body


def make(k, only=None):
    """`only` is for drafts: the names of those that are to be made."""
    f = Fleet(k)
    every = {
        "transporter_red": (f.transporter, "red", "steel_red", "steel_graphite", "distelwerk", "thistle"),
        "transporter_blue": (f.transporter, "blue", "steel_blue", "steel_yellow", "kraehenfels", "crow"),
        "transporter_open": (f.transporter, "open", "steel_green", "steel_white", "siebenpunkt", "beetle", True),
        "ambulance": (f.ambulance,), "fire_engine": (f.fire_engine,), "recovery": (f.recovery,), "course_car": (f.course_car,),
    }
    return {name: [do(far, *rest) for far in range(3)] for name, (do, *rest) in every.items() if only is None or name in only}
