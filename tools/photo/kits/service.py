"""Vehicles that serve a race: race trucks with trailers, ambulance, recovery truck, fire engine and course car. All are our own designs.

The first half is for any vehicle, as plain functions: `from kits.service import tower, hull, ...`. All is in m, and a vehicle stands
with its nose to +x, its right side to -y and its wheels on z 0. How one is made:

1. A closed body: `tower` stacks outlines over each other (cabs, vans, boxes), and `hull` puts cross sections behind each other (cars).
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
from lib.shapes import shape, together, unit
from lib.solids import FOOT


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


def dusty(place, normal, much, high=1.1):
    """How much dust lies there, from 0 to 1: on what is low, behind wheels, and a little on what looks up."""
    x, y, z = np.moveaxis(place, -1, 0)
    cloud = 0.5 + 0.25 * np.sin(x * 2.3 + y * 1.7) + 0.25 * np.sin(x * 5.1 - z * 3.0 + 1.0)
    low = np.clip(1 - z / high, 0, 1) ** 1.3 * (0.62 + 0.5 * cloud)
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
        r = rows[first]
        parts.append(shape(r[:, :3], np.clip(r[:, 3:5], 0, 15.9), r[:, 5:8], r[:, 8:9], r[:, 9:12], one.sheet, 1, back.reshape(-1, 3)))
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


def hull(stations, count=30, bow=(0.10, 0.08), at=None):
    """A car from cross sections. A station is x, z of its floor, half its width at the sill, half its largest width, z of its
    shoulder, z of its top, and half the width of its top. `bow` rounds it seen from above, at the back and at the front."""
    s = np.asarray(sorted(stations), float)
    x = np.linspace(s[0, 0], s[-1, 0], count) if at is None else np.asarray(at, float)
    v = np.column_stack([x, even(s[:, 0], s[:, 1:], x)])
    rings = []
    for x0, floor, sill, wide, shoulder, top, roof in v:
        gone = max(top - shoulder, 0.0)
        side = [(sill - 0.12, floor), (sill, floor + 0.05), (sill + 0.6 * (wide - sill), floor + 0.35 * (shoulder - floor)), (wide, floor + 0.72 * (shoulder - floor)),
                (wide - 0.015, shoulder - 0.03), (wide - 0.05, shoulder + 0.02 * min(1, gone / 0.2)), (roof + 0.45 * (wide - 0.06 - roof), shoulder + 0.55 * gone),
                (roof + 0.05, top - 0.12 * gone - 0.01), (roof - 0.05, top - 0.03 * gone), (0.55 * roof, top + 0.012)]
        half = np.array(side)
        ring = np.concatenate([half * (-1, 1), [(0, top + 0.018)], half[::-1], [(0, floor)]])
        near = np.array([np.clip(1 - (x0 - s[0, 0]) / 0.9, 0, 1), np.clip(1 - (s[-1, 0] - x0) / 0.9, 0, 1)])
        bend = (ring[:, 0] / max(wide, 0.1)) ** 2
        rings.append(np.column_stack([x0 + bend * (near[0] * bow[0] - near[1] * bow[1]), ring]))
    points, faces = lofted(np.array(rings)[:, ::-1])
    return points, faces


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

    def seal(self, view, outline, radius, wide=0.02, lift=0.005, steps=3):
        """A band round an outline, such as the rubber of a window."""
        flat = rounded(self.order(view, outline), radius, steps)
        n = np.roll(flat, -1, 0) - np.roll(flat, 1, 0)
        way = 1 if view in ("right", "front", "top") else -1
        out = unit(np.column_stack([n[:, 1], -n[:, 0]])) * way
        a, b, m = self.on(view, flat - out * 0.002, lift), self.on(view, flat + out * wide, lift), len(flat)
        return np.concatenate([b, a]), [(i, (i + 1) % m, m + (i + 1) % m, m + i) for i in range(m)]

    def seam(self, view, points, wide=0.008, lift=0.002, step=0.35, closed=False):
        """A narrow band along some points: the gap round a door, a strip, a wiper."""
        points = np.asarray(points, float)
        points = np.concatenate([points, points[:1]]) if closed else points
        flat = np.concatenate([np.linspace(a, b, max(1, int(np.ceil(np.hypot(*(b - a)) / step))) + 1)[:-1] for a, b in zip(points[:-1], points[1:])] + [points[-1:]])
        n = unit(np.gradient(flat, axis=0))
        side = np.column_stack([-n[:, 1], n[:, 0]]) * wide / 2
        a, b, m = self.on(view, flat - side, lift), self.on(view, flat + side, lift), len(flat)
        faces = [(i, i + 1, m + i + 1, m + i) for i in range(m - 1)]
        return np.concatenate([a, b]), faces if view in ("right", "front", "top") else [f[::-1] for f in faces]

    def cutter(self, view, outline, radius=0.05, deep=0.025, rings=2, steps=3):
        """For `carved`: a window whose glass lies `deep` below the surface and has its curve."""
        inner, faces = self.patch(view, outline, radius, -deep, rings, steps)
        outer, _ = self.patch(view, outline, radius, 0.12, rings, steps)
        m, n = len(rounded(outline, radius, steps)) if radius else len(dense(np.asarray(outline, float), 0.5)), len(inner)
        walls = [(i, (i + 1) % m, n + (i + 1) % m, n + i) for i in range(m)]
        return np.concatenate([inner, outer]), [f[::-1] for f in faces] + walls + [tuple(n + i for i in f) for f in faces]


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


def wheel(x, y, radius, wide, rim, sides, paints, face=None, dish=0.05, out=None, spin=0.0):
    """A wheel whose outer side is at `y`, and right of the middle if that is negative. `paints` are the numbers for tyre, tread and rim.
    The rim's sheet should have the wheel's face, and `rim` is its radius. `dish` is how deep it lies, below 0 for one that stands out."""
    tyre, tread, metal = paints
    r, w = radius, wide
    parts = [turned([(rim * 1.02, 0.012), (rim * 1.06, 0.0), (rim + 0.55 * (r - rim), -0.012), (r - 0.018, 0.012), (r, 0.045)], sides, tyre),
             turned([(r, 0.045), (r, w - 0.04)], sides, tread), turned([(r, w - 0.04), (rim, w)], sides, tyre),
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

    def add(self, body, paint, both=False):
        """`both` adds it to the other side too."""
        for one in [body, moved_by(body, flip=True)] if both else [body]:
            t, p = split(one, self.number(paint))
            self.corners.append(t)
            self.which.append(p)

    def shell(self, body, paint, arches=(), windows=(), glass="glass", holes=()):
        """A body with its arches, each `(x, radius, z, half)` or with more numbers of `arch`, and its windows, each `(view, outline, radius)`.
        From near they are cut out of it, and `holes` are more cutters with their paints. What is laid on something then lies on this body."""
        self.skin = Skin(body)
        cutters = [(one, self.number("dark")) for a in arches for one in arch(*a, sides=20 if not self.far else 10)] if self.far < 2 else []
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
                self.add(self.skin.patch(view, outline, radius if self.far == 1 else 0, 0.006, 1, 1), glass)
            else:
                self.add(self.skin.seal(view, outline, radius), "rubber")

    def patch(self, view, outline, paint, radius=0.0, lift=0.006, rings=1, most=2):
        """Something on the last shell, up to the distance `most`."""
        if self.far <= most:
            self.add(self.skin.patch(view, outline, radius if not self.far else 0, lift * (1 + self.far), rings if not self.far else 1), paint)

    def seam(self, view, points, paint="dark", most=0, **how):
        if self.far <= most:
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
            q = np.arange(8) * np.pi / 4
            for view in ("right", "left"):
                for r, lift, paint in ((radius, 0.02, "tyre"), (rim, 0.03, face)):
                    self.add(self.skin.patch(view, np.column_stack([x + r * np.cos(q), radius + r * np.sin(q)]), 0, lift), paint if isinstance(paint, str) else self.paints[paint])
            return
        for y in (-half, half):
            t, p = wheel(x, y, radius, wide, rim, (30, 14)[self.far], (self.number("tyre"), self.number("tread"), face), dish=dish, spin=0.3 * x + y)
            self.corners.append(t)
            self.which.append(p)
            if twin and not self.far:
                t, p = turned([(rim, 0.0), (radius, 0.03), (radius, wide), (rim, wide)], 18, self.number("tyre"))
                self.corners.append((t if y < 0 else (t * (1, -1, 1))[:, ::-1]) + (x, y - np.sign(y) * (wide + 0.03), radius))
                self.which.append(p)

    def done(self, smooth=38):
        return finished(np.concatenate(self.corners), np.concatenate(self.which), self.paints, self.dust, smooth)
