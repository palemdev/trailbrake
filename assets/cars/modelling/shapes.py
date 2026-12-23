"""Simple solids: bars, bodies of revolution, and lofts through rounded rings."""

import numpy as np

from .surface import Mesh, grid, joined, spline, unit


def ring(middle, first, second, power=2.0, count=24):
    """A closed line round `middle`: an ellipse with the half axes `first` and `second`, squarer for a higher power."""
    turn = np.linspace(0, 2 * np.pi, count, endpoint=False)
    cosine, sine = np.cos(turn), np.sin(turn)
    a = np.sign(cosine) * np.abs(cosine) ** (2 / power)
    b = np.sign(sine) * np.abs(sine) ** (2 / power)
    return np.asarray(middle, float) + a[:, None] * np.asarray(first, float) + b[:, None] * np.asarray(second, float)


def loft(rings, is_closed=True):
    """A skin over the rings, closed at both ends, with its outside away from their middles."""
    rings = np.asarray(rings, float)
    if is_closed:
        ends = [np.repeat(rings[i].mean(axis=0, keepdims=True), rings.shape[1], axis=0) for i in (0, -1)]
        rings = np.concatenate([ends[0][None], rings, ends[1][None]])
    mesh = grid(rings, closed=True)
    p = mesh.points[mesh.triangles]
    inside = rings.reshape(-1, 3).mean(axis=0)
    volume = np.sum(np.cross(p[:, 0] - inside, p[:, 1] - inside) * (p[:, 2] - inside))
    return mesh if volume > 0 else mesh.flipped()


def bar(path, radius, sides=10, smooth_by=0):
    """A round bar along the path, which a smooth curve can join by `smooth_by` pieces."""
    path = np.asarray(path, float)
    if smooth_by:
        at = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
        t = np.linspace(0, at[-1], smooth_by + 1)
        path = np.stack([spline(at, path[:, i])(t) for i in range(3)], axis=1)
    radii = np.broadcast_to(radius, len(path))
    way = unit(np.gradient(path, axis=0))
    side = np.cross(way[0], [0, 0, 1.0])
    side = unit(side if np.linalg.norm(side) > 0.1 else np.cross(way[0], [0, 1.0, 0]))
    rings = []
    for i, place in enumerate(path):
        side = unit(side - way[i] * (side @ way[i]))
        rings.append(ring(place, side * radii[i], np.cross(way[i], side) * radii[i], 2, sides))
    return loft(rings)


def lathe(profile, segments, smooth_angle=35.0, turn=0.0):
    """Turns a profile of (radius, y) about the y axis. Its outside is to the left of the way that the profile goes, seen
    with y to the right and the radius up. Corners sharper than `smooth_angle` in degrees stay sharp."""
    profile = np.asarray(profile, float)
    angles = np.linspace(0, 2 * np.pi, segments + 1) + turn
    step = np.diff(profile, axis=0)
    out = unit(np.stack([step[:, 1], -step[:, 0]], axis=1))
    strips = []
    runs, start = [], 0
    for i in range(1, len(step)):
        if out[i] @ out[i - 1] < np.cos(np.radians(smooth_angle)):
            runs.append((start, i))
            start = i
    runs.append((start, len(step)))
    for first, last in runs:
        shade = np.zeros((last - first + 1, 2))
        shade[:-1] += out[first:last]
        shade[1:] += out[first:last]
        shade = unit(shade)
        rows, normals = [], []
        for (radius, y), (across, along) in zip(profile[first : last + 1], shade):
            rows.append(np.stack([radius * np.sin(angles), np.full_like(angles, y), radius * np.cos(angles)], axis=1))
            normals.append(np.stack([across * np.sin(angles), np.full_like(angles, along), across * np.cos(angles)], axis=1))
        mesh = grid(rows, normals)
        p = mesh.points[mesh.triangles[len(mesh.triangles) // 3]]
        n = mesh.normals[mesh.triangles[len(mesh.triangles) // 3]].mean(axis=0)
        strips.append(mesh if np.cross(p[1] - p[0], p[2] - p[0]) @ n > 0 else Mesh(mesh.points, mesh.triangles[:, ::-1], mesh.normals))
    return joined(strips)


def slab(outline, low, high, bevel=0.003):
    """A plate over a closed line in the plane, from `low` to `high`, with bevelled edges."""
    from mathutils import Vector
    from mathutils.geometry import tessellate_polygon

    outline = np.asarray(outline, float)
    area = np.sum(outline[:, 0] * np.roll(outline[:, 1], -1) - outline[:, 1] * np.roll(outline[:, 0], -1))
    if area < 0:
        outline = outline[::-1]
    ahead = unit(np.roll(outline, -1, axis=0) - outline)
    out = np.stack([ahead[:, 1], -ahead[:, 0]], axis=1)
    inner = outline - bevel * unit(out + np.roll(out, 1, axis=0))
    level = lambda line, z: np.concatenate([line, np.full((len(line), 1), z)], axis=1)
    rows = [level(inner, low), level(outline, low + bevel), level(outline, high - bevel), level(inner, high)]
    side = grid(rows, closed=True)
    caps = np.array(tessellate_polygon([[Vector((x, y, 0)) for x, y in inner]]))
    a, b, c = (inner[caps[:, i]] for i in range(3))
    turned = (b[:, 0] - a[:, 0]) * (c[:, 1] - a[:, 1]) - (b[:, 1] - a[:, 1]) * (c[:, 0] - a[:, 0]) < 0
    caps[turned] = caps[turned][:, ::-1]
    return joined([side, Mesh(rows[3], caps), Mesh(rows[0], caps[:, ::-1])])


def creased(mesh, angle=35.0):
    """With smooth normals, but sharp where faces meet at more than `angle` degrees."""
    _, same = np.unique(np.round(mesh.points, 6), axis=0, return_inverse=True)
    same = same.ravel()
    t = mesh.triangles
    p = mesh.points[t]
    cross = np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0])
    size = np.linalg.norm(cross, axis=1)
    t, p, cross, size = (a[size > 1e-12] for a in (t, p, cross, size))
    face = cross / size[:, None]
    around = {}
    for i, triangle in enumerate(same[t]):
        for v in triangle:
            around.setdefault(int(v), []).append(i)
    limit = np.cos(np.radians(angle))
    normals = np.empty((len(t), 3, 3))
    for i, triangle in enumerate(same[t]):
        for k, v in enumerate(triangle):
            near = np.array(around[int(v)])
            near = near[face[near] @ face[i] > limit]
            normals[i, k] = cross[near].sum(axis=0)
    points, normals = p.reshape(-1, 3), unit(normals.reshape(-1, 3))
    keys, first, inverse = np.unique(np.round(np.concatenate([points, normals], axis=1), 5), axis=0, return_index=True, return_inverse=True)
    return Mesh(points[first], inverse.reshape(-1, 3), normals[first])


def aimed(mesh, place, way, up=(0, 0, 1)):
    """What was turned about y, such as by `lathe`, put to this place with its y in this direction."""
    way = unit(np.asarray(way, float))
    side = np.cross(way, up)
    side = unit(side if np.linalg.norm(side) > 0.05 else np.cross(way, [1.0, 0, 0]))
    return mesh.turned(np.stack([side, way, np.cross(side, way)], axis=1)).moved(place)


def bezel(radius, thick, high, segments=28, is_round=False):
    """A round frame about y, whose inner edge has this radius. It stands on y = 0."""
    outer = radius + thick
    top = [(outer, 0.6 * high), (radius + 0.75 * thick, high), (radius + 0.25 * thick, high), (radius, 0.6 * high)] if is_round else [(outer - 0.2 * thick, high), (radius, high)]
    return lathe([(outer, 0), *top, (radius, 0)], segments, 60)


def thread(line, out, wide=0.0022, is_closed=False):
    """A flat seam along a line, seen from where `out` points at each of its places."""
    line = np.asarray(line, float)
    out = unit(np.broadcast_to(np.asarray(out, float), line.shape))
    way = np.roll(line, -1, axis=0) - np.roll(line, 1, axis=0) if is_closed else np.gradient(line, axis=0)
    side = 0.5 * wide * unit(np.cross(out, way))
    rows = np.stack([line - side, line + side], axis=1)
    shades = np.repeat(out[:, None], 2, axis=1)
    if is_closed:
        rows, shades = np.concatenate([rows, rows[:1]]), np.concatenate([shades, shades[:1]])
    mesh = grid(rows, shades)
    a, b, c = mesh.points[mesh.triangles[0]]
    return mesh if np.cross(b - a, c - a) @ mesh.normals[mesh.triangles[0][0]] > 0 else mesh.flipped_winding()


def dome(radius, high, segments=20, rows=4):
    """A flat ball on y = 0, up to `high`."""
    turn = np.linspace(0, 0.5 * np.pi, rows + 1)
    return lathe([(radius * np.cos(a), high * np.sin(a)) for a in turn], segments, 80)


def bolt(radius, high, sides=6):
    """The head of a screw, or a nut."""
    return creased(lathe([(radius, -high), (radius, 0.8 * high), (0.8 * radius, high), (0, high)], sides, 10), 30)
