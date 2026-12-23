"""Surfaces as plain arrays: subdivision, cuts along drawn lines, and rounded edges.

A mesh is `Mesh(points, triangles, normals)` in the axes of the game (x forward, y left, z up). The way to a panel is

    cage -> catmull_clark -> a dense skin with exact normals -> clip along lines -> thin out -> roll the edges

The normals of a panel are always those of the dense skin, so cutting and thinning leave no trace in the shading.
"""

import numpy as np


class Mesh:
    """Triangles wind counterclockwise as seen from outside, and each corner has one normal."""

    def __init__(self, points, triangles, normals=None):
        self.points = np.asarray(points, float).reshape(-1, 3)
        self.triangles = np.asarray(triangles, int).reshape(-1, 3)
        self.normals = normals_of(self.points, self.triangles) if normals is None else np.asarray(normals, float).reshape(-1, 3)

    def compacted(self):
        used, inverse = np.unique(self.triangles, return_inverse=True)
        return Mesh(self.points[used], inverse.reshape(-1, 3), self.normals[used])

    def moved(self, by):
        return Mesh(self.points + np.asarray(by, float), self.triangles, self.normals)

    def turned(self, matrix):
        matrix = np.asarray(matrix, float)
        return Mesh(self.points @ matrix.T, self.triangles, self.normals @ matrix.T)

    def mirrored(self):
        flip = np.array([1.0, -1.0, 1.0])
        return Mesh(self.points * flip, self.triangles[:, ::-1], self.normals * flip)

    def flipped(self):
        """With its other side out."""
        return Mesh(self.points, self.triangles[:, ::-1], -self.normals)

    def flipped_winding(self):
        """Repairs the winding after a reflection."""
        return Mesh(self.points, self.triangles[:, ::-1], self.normals)

    def both_sides(self):
        return joined([self, self.mirrored()])


def joined(meshes):
    points, triangles, normals, first = [], [], [], 0
    for mesh in meshes:
        points.append(mesh.points)
        normals.append(mesh.normals)
        triangles.append(mesh.triangles + first)
        first += len(mesh.points)
    return Mesh(np.concatenate(points), np.concatenate(triangles), np.concatenate(normals))


def unit(vectors):
    length = np.linalg.norm(vectors, axis=-1, keepdims=True)
    return vectors / np.maximum(length, 1e-12)


def normals_of(points, triangles):
    """Smooth normals, weighted by the angle at each corner."""
    a, b, c = (points[triangles[:, i]] for i in range(3))
    face = unit(np.cross(b - a, c - a))
    result = np.zeros_like(points)
    for here, left, right, corner in ((a, b, c, 0), (b, c, a, 1), (c, a, b, 2)):
        cosine = np.sum(unit(left - here) * unit(right - here), axis=1)
        np.add.at(result, triangles[:, corner], face * np.arccos(np.clip(cosine, -1, 1))[:, None])
    return unit(result)


# --- Curves ---------------------------------------------------------------------------------------------------------


def spline(knots, values):
    """A curve through the values, with a steady curvature (a natural cubic spline). Goes on straight beyond its ends."""
    x, y = np.asarray(knots, float), np.asarray(values, float)
    n = len(x)
    h = np.diff(x)
    matrix, right = np.eye(n), np.zeros(n)
    for i in range(1, n - 1):
        matrix[i, i - 1 : i + 2] = h[i - 1], 2 * (h[i - 1] + h[i]), h[i]
        right[i] = 6 * ((y[i + 1] - y[i]) / h[i] - (y[i] - y[i - 1]) / h[i - 1])
    bend = np.linalg.solve(matrix, right)

    def at(t):
        t = np.asarray(t, float)
        i = np.clip(np.searchsorted(x, t) - 1, 0, n - 2)
        inside = np.clip(t, x[0], x[-1])
        a, b = x[i + 1] - inside, inside - x[i]
        value = (bend[i] * a**3 + bend[i + 1] * b**3) / (6 * h[i])
        value += (y[i] / h[i] - bend[i] * h[i] / 6) * a + (y[i + 1] / h[i] - bend[i + 1] * h[i] / 6) * b
        slope = (y[i + 1] - y[i]) / h[i] + h[i] / 6 * (bend[i] - bend[i + 1])
        slope = slope + (bend[i + 1] * b**2 - bend[i] * a**2) / (2 * h[i])
        return value + slope * (t - inside)

    return at


def smooth(share):
    share = np.clip(share, 0.0, 1.0)
    return share**3 * (share * (6 * share - 15) + 10)


def rounded(corners, radii, step=0.004):
    """A closed line through the corners, each rounded by its radius, as dense points."""
    corners = np.asarray(corners, float)
    radii = np.broadcast_to(radii, len(corners))
    line = []
    for i, corner in enumerate(corners):
        before, after = corners[i - 1] - corner, corners[(i + 1) % len(corners)] - corner
        to, away = before / np.linalg.norm(before), after / np.linalg.norm(after)
        half = 0.5 * np.arccos(np.clip(to @ away, -1, 1))
        reach = min(radii[i] / np.tan(half), 0.49 * np.linalg.norm(before), 0.49 * np.linalg.norm(after))
        radius = reach * np.tan(half)
        if radius < 1e-6 or half > 1.57:
            line.append(corner)
            continue
        middle = corner + (to + away) / np.linalg.norm(to + away) * radius / np.sin(half)
        start, end = corner + to * reach - middle, corner + away * reach - middle
        turn = np.arctan2(start[0] * end[1] - start[1] * end[0], start @ end)
        count = max(4, int(abs(turn) * radius / step))
        for angle in np.linspace(0, turn, count + 1):
            c, s = np.cos(angle), np.sin(angle)
            line.append(middle + np.array([c * start[0] - s * start[1], s * start[0] + c * start[1]]))
    return np.array(line)


def evenly(line, count):
    """The same closed line through places that are equally far apart."""
    line = np.concatenate([line, line[:1]])
    at = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))])
    t = np.linspace(0, at[-1], count, endpoint=False)
    return np.stack([np.interp(t, at, line[:, i]) for i in range(line.shape[1])], axis=1)


def distance_to(line, places):
    """From a closed line in the plane, negative inside, and which way it grows."""
    line, places = np.asarray(line, float), np.asarray(places, float)
    ends = np.roll(line, -1, axis=0)
    along = ends - line
    size = np.maximum(np.sum(along**2, axis=1), 1e-18)
    distance, way = np.empty(len(places)), np.empty((len(places), 2))
    for first in range(0, len(places), 4096):
        part = places[first : first + 4096]
        offset = part[:, None] - line[None]
        share = np.clip(np.sum(offset * along, axis=2) / size, 0, 1)
        gap = offset - share[..., None] * along
        far = np.sum(gap**2, axis=2)
        near = np.argmin(far, axis=1)
        rows = np.arange(len(part))
        length = np.sqrt(far[rows, near])
        above = line[None, :, 1] > part[:, None, 1]
        below = ends[None, :, 1] > part[:, None, 1]
        height = np.where(along[:, 1] == 0, 1.0, along[:, 1])
        crossing = line[:, 0] + (part[:, None, 1] - line[:, 1]) * along[:, 0] / height
        inside = np.sum((above != below) & (part[:, None, 0] < crossing), axis=1) % 2 == 1
        sign = np.where(inside, -1.0, 1.0)
        distance[first : first + 4096] = sign * length
        way[first : first + 4096] = sign[:, None] * gap[rows, near] / np.maximum(length, 1e-12)[:, None]
    return distance, way


class Outline:
    """A closed line, drawn on a plane and projected onto the skin.

    `right` and `up` are the plane's axes. `where` limits it to a part of the skin, since a projection goes through
    the whole car. The distance is measured along the skin, so a gap is equally wide on a slope.
    """

    def __init__(self, line, right, up, where=None, origin=(0, 0, 0)):
        self.line, self.origin = np.asarray(line, float), np.asarray(origin, float)
        self.right, self.up, self.where = np.asarray(right, float), np.asarray(up, float), where

    def at(self, mesh):
        offset = mesh.points - self.origin
        places = np.stack([offset @ self.right, offset @ self.up], axis=1)
        distance, way = distance_to(self.line, places)
        steep = way[:, :1] * self.right + way[:, 1:] * self.up
        steep = steep - mesh.normals * np.sum(steep * mesh.normals, axis=1, keepdims=True)
        distance = distance / np.maximum(np.linalg.norm(steep, axis=1), 0.2)
        return distance if self.where is None else np.where(self.where(mesh.points), distance, 9.0)


FROM_THE_SIDE = ((1, 0, 0), (0, 0, 1))
FROM_ABOVE = ((1, 0, 0), (0, 1, 0))
FROM_AHEAD = ((0, 1, 0), (0, 0, 1))


# --- Subdivision ----------------------------------------------------------------------------------------------------


def catmull_clark(points, quads, sharpness, levels):
    """Subdivides quads. `sharpness` gives edges, as pairs of points, the number of levels for which they stay sharp.

    The first points of the result are those that came in, moved.
    """
    points, quads = np.asarray(points, float), np.asarray(quads, int)
    pairs = np.array(sorted((min(e), max(e)) for e in sharpness), int).reshape(-1, 2)
    sharp = np.array([sharpness[key] for key in sorted(sharpness, key=lambda e: (min(e), max(e)))], float)
    for _ in range(levels):
        n = len(points)
        sides = np.stack([quads, np.roll(quads, -1, axis=1)], axis=2).reshape(-1, 2)
        keys = np.sort(sides, axis=1) @ np.array([n, 1])
        edges, first, side_edge = np.unique(keys, return_index=True, return_inverse=True)
        ends = np.sort(sides[first], axis=1)
        middles = points[quads].mean(axis=1)
        faces = np.bincount(side_edge)
        hardness = np.where(faces < 2, 99.0, 0.0)
        if len(pairs):
            found = np.searchsorted(edges, pairs @ np.array([n, 1]))
            hardness[found] = np.maximum(hardness[found], sharp)
        half = points[ends].mean(axis=1)
        around = np.zeros_like(half)
        np.add.at(around, side_edge, np.repeat(middles, 4, axis=0))
        soft = 0.5 * half + 0.5 * around / faces[:, None]
        share = np.clip(hardness, 0, 1)[:, None]
        edge_points = share * half + (1 - share) * soft

        valence = np.zeros(n)
        np.add.at(valence, ends.ravel(), 1.0)
        face_count = np.zeros(n)
        np.add.at(face_count, quads.ravel(), 1.0)
        face_mean, edge_mean = np.zeros_like(points), np.zeros_like(points)
        np.add.at(face_mean, quads.ravel(), np.repeat(middles, 4, axis=0))
        np.add.at(edge_mean, ends[:, 0], half)
        np.add.at(edge_mean, ends[:, 1], half)
        face_mean /= face_count[:, None]
        edge_mean /= valence[:, None]
        smooth_points = (face_mean + 2 * edge_mean + (valence[:, None] - 3) * points) / valence[:, None]

        hard = hardness > 0
        count, others, total = np.zeros(n), np.zeros_like(points), np.zeros(n)
        for here, there in ((0, 1), (1, 0)):
            np.add.at(count, ends[hard, here], 1.0)
            np.add.at(total, ends[hard, here], hardness[hard])
            np.add.at(others, ends[hard, here], points[ends[hard, there]])
        crease = np.where((count == 2)[:, None], 0.75 * points + 0.125 * others, points)
        weight = np.where(count >= 2, np.clip(total / np.maximum(count, 1), 0, 1), 0.0)[:, None]
        new = weight * crease + (1 - weight) * smooth_points

        e = side_edge.reshape(-1, 4) + n
        f = np.arange(len(quads)) + n + len(edges)
        parts = [np.stack([quads[:, i], e[:, i], f, e[:, i - 1]], axis=1) for i in range(4)]
        if len(pairs):
            left = sharp - 1 > 0
            middle = found[left] + n
            pairs = np.concatenate([np.stack([pairs[left, i], middle], axis=1) for i in (0, 1)])
            sharp = np.tile(sharp[left] - 1, 2)
        quads = np.stack(parts, axis=1).reshape(-1, 4)
        points = np.concatenate([new, edge_points, middles])
    return points, quads


def halves(quads):
    return np.concatenate([quads[:, [0, 1, 2]], quads[:, [0, 2, 3]]])


# --- Cuts -----------------------------------------------------------------------------------------------------------


def clip(mesh, values):
    """The part of the mesh where the values are positive, cut exactly where they are 0."""
    points, normals, triangles = mesh.points.copy(), mesh.normals, mesh.triangles
    values = np.asarray(values, float).copy()
    # Points that are nearly on the line move onto it, so that no slivers arise.
    crossing = np.zeros(len(points), bool)
    size = np.full(len(points), np.inf)
    for i in range(3):
        a, b = triangles[:, i], triangles[:, (i + 1) % 3]
        apart = values[a] * values[b] < 0
        for here, there in ((a, b), (b, a)):
            share = np.abs(values[here]) / np.maximum(np.abs(values[here] - values[there]), 1e-15)
            close = apart & (share < 0.25)
            for v, w, s in zip(here[close], there[close], share[close]):
                if s < size[v]:
                    size[v] = s
                    crossing[v] = True
                    points[v] = mesh.points[v] + s * (mesh.points[w] - mesh.points[v])
    values[crossing] = 0.0
    sign = np.sign(values).astype(int)
    corner = sign[triangles]
    kept = triangles[(corner >= 0).all(axis=1) & (corner > 0).any(axis=1)]
    mixed = triangles[(corner > 0).any(axis=1) & (corner < 0).any(axis=1)]
    new_points, new_normals, cut, extra = [], [], {}, []
    for triangle in mixed:
        polygon = []
        for i in range(3):
            a, b = int(triangle[i]), int(triangle[(i + 1) % 3])
            if sign[a] >= 0:
                polygon.append(a)
            if sign[a] * sign[b] < 0:
                key = (min(a, b), max(a, b))
                if key not in cut:
                    share = values[key[0]] / (values[key[0]] - values[key[1]])
                    cut[key] = len(points) + len(new_points)
                    new_points.append(points[key[0]] + share * (points[key[1]] - points[key[0]]))
                    new_normals.append(normals[key[0]] + share * (normals[key[1]] - normals[key[0]]))
                polygon.append(cut[key])
        extra += [(polygon[0], polygon[i], polygon[i + 1]) for i in range(1, len(polygon) - 1)]
    if new_points:
        points = np.concatenate([points, new_points])
        normals = np.concatenate([normals, unit(np.array(new_normals))])
    if extra:
        kept = np.concatenate([kept, extra])
    return Mesh(points, kept, normals).compacted()


def divided(mesh, values):
    """Both parts of the mesh, where the values are positive and where they aren't. No point moves, and both have the same
    points along the line between them, so that it is fit for a mesh that is thinned already."""
    values = np.asarray(values, float).copy()
    values[np.abs(values) < 1e-6] = 0.0
    points, normals = list(mesh.points), list(mesh.normals)
    cut, sides = {}, ([], [])
    for triangle in mesh.triangles:
        own = values[triangle]
        if (own >= 0).all() or (own <= 0).all():
            sides[0 if own.max() > 0 else 1].append(triangle)
            continue
        polygons = [], []
        for i in range(3):
            a, b = int(triangle[i]), int(triangle[(i + 1) % 3])
            if values[a] >= 0:
                polygons[0].append(a)
            if values[a] <= 0:
                polygons[1].append(a)
            if values[a] * values[b] < 0:
                key = min(a, b), max(a, b)
                if key not in cut:
                    share = values[key[0]] / (values[key[0]] - values[key[1]])
                    cut[key] = len(points)
                    points.append(mesh.points[key[0]] + share * (mesh.points[key[1]] - mesh.points[key[0]]))
                    normals.append(unit(mesh.normals[key[0]] + share * (mesh.normals[key[1]] - mesh.normals[key[0]])))
                for polygon in polygons:
                    polygon.append(cut[key])
        for side, polygon in zip(sides, polygons):
            side += [(polygon[0], polygon[i], polygon[i + 1]) for i in range(1, len(polygon) - 1)]
    return [Mesh(points, side, normals).compacted() for side in sides]


# --- Edges ----------------------------------------------------------------------------------------------------------


def borders(mesh):
    """The directed edges with a triangle on only one side, which is on their left."""
    t = mesh.triangles
    sides = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    n = len(mesh.points)
    keys = np.sort(sides, axis=1) @ np.array([n, 1])
    _, inverse, count = np.unique(keys, return_inverse=True, return_counts=True)
    return sides[count[inverse] == 1]


def chains(edges):
    """The edges as lists of points. A closed one ends with the point that it begins with."""
    following = {int(a): int(b) for a, b in edges}
    starts = [a for a in following if a not in set(following.values())]
    result = []
    while following:
        start = next((s for s in starts if s in following), None)
        start = min(following) if start is None else start
        line = [start]
        while line[-1] in following:
            line.append(following.pop(line[-1]))
        result.append(line)
    return result


def across(points, normals, line):
    """At each point of a border: along the skin, away from the mesh."""
    closed = line[0] == line[-1]
    p = points[line]
    step = unit(np.diff(p, axis=0))
    if closed:
        ahead, behind = np.concatenate([step, step[:1]]), np.concatenate([step[-1:], step])
    else:
        ahead, behind = np.concatenate([step, step[-1:]]), np.concatenate([step[:1], step])
    n = normals[line]
    outward = [unit(np.cross(way, n)) for way in (ahead, behind)]
    result = outward[0] + outward[1]
    # In a corner the edge has to go further, so that its sides keep their distance.
    return result / np.maximum(np.sum(result * outward[0], axis=1, keepdims=True), 0.5)


def roll(mesh, line, profile, down=None):
    """A strip that carries the skin on beyond its border. `profile` lists how far out and how far down it goes, and the
    angle in degrees between its normal and the skin's. `down` replaces the direction into the skin."""
    points, normals = mesh.points, mesh.normals
    line = np.asarray(line)
    p, n = points[line].copy(), normals[line].copy()
    out = across(points, normals, line)
    into = -n if down is None else np.broadcast_to(np.asarray(down, float), n.shape)
    # What meets the car's middle has to stay in it.
    middle = np.abs(p[:, 1]) < 1e-6
    for vectors in (out, n):
        vectors[middle, 1] = 0.0
    n = unit(n)
    rows, shades = [], []
    for far, deep, angle in profile:
        a = np.radians(angle)
        rows.append(p + out * far + into * deep)
        shades.append(unit(np.cos(a) * n + np.sin(a) * unit(out)))
    return grid(np.array(rows)[:, ::-1], np.array(shades)[:, ::-1])


def grid(rows, normals=None, closed=False):
    """A surface through rows of points. Its outside is where the rows go left to right and then up."""
    rows = np.asarray(rows, float)
    count, width = rows.shape[:2]
    index = np.arange(count * width).reshape(count, width)
    if closed:
        index = np.concatenate([index, index[:, :1]], axis=1)
    a, b, c, d = index[:-1, :-1], index[:-1, 1:], index[1:, 1:], index[1:, :-1]
    triangles = np.concatenate([np.stack([a, b, c], axis=-1).reshape(-1, 3), np.stack([a, c, d], axis=-1).reshape(-1, 3)])
    points = rows.reshape(-1, 3)
    p = points[triangles]
    area = np.linalg.norm(np.cross(p[:, 1] - p[:, 0], p[:, 2] - p[:, 0]), axis=1)
    triangles = triangles[area > 1e-10]
    if normals is None:
        # Points that coincide share a normal.
        _, inverse = np.unique(np.round(points, 6), axis=0, return_inverse=True)
        inverse = inverse.ravel()
        shared = np.zeros((inverse.max() + 1, 3))
        shared[inverse] = points
        normals = normals_of(shared, inverse[triangles])[inverse]
    return Mesh(points, triangles, np.asarray(normals, float).reshape(-1, 3))


def rounded_edge(radius, depth=0.0, parts=2):
    """A profile for `roll`: a quarter of a circle, and a wall down to `depth`."""
    angles = np.linspace(0, 90, parts + 1)
    profile = [(radius * np.sin(np.radians(a)), radius * (1 - np.cos(np.radians(a))), a) for a in angles]
    return profile + ([(radius, depth, 90)] if depth > radius else [])


def turning(mesh):
    """How quickly the normal turns at each point, in rad for each m."""
    t = mesh.triangles
    sides = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    a, b = sides.T
    length = np.maximum(np.linalg.norm(mesh.points[a] - mesh.points[b], axis=1), 2e-3)
    angle = np.linalg.norm(mesh.normals[a] - mesh.normals[b], axis=1) / length
    result = np.zeros(len(mesh.points))
    np.maximum.at(result, a, angle)
    np.maximum.at(result, b, angle)
    return result


def simpler(points, tolerance, longest):
    """Which points of an open line keep it within the tolerance (Douglas and Peucker)."""
    kept, open_parts = {0, len(points) - 1}, [(0, len(points) - 1)]
    while open_parts:
        a, b = open_parts.pop()
        if b - a < 2:
            continue
        way = points[b] - points[a]
        size = max(np.linalg.norm(way), 1e-9)
        offset = points[a + 1 : b] - points[a]
        share = np.clip(offset @ way / size**2, 0, 1)
        far = np.linalg.norm(offset - share[:, None] * way, axis=1)
        middle = a + 1 + int(np.argmax(far))
        if far.max() <= tolerance:
            if size <= longest:
                continue
            middle = (a + b) // 2
        kept.add(middle)
        open_parts += [(a, middle), (middle, b)]
    return sorted(kept)


def sparse_borders(mesh, tolerance, longest=0.09):
    """Takes points out of the borders where they are nearly straight."""
    goal = np.arange(len(mesh.points))
    for line in chains(borders(mesh)):
        p = mesh.points[line]
        if line[0] == line[-1]:
            half = int(np.argmax(np.linalg.norm(p - p[0], axis=1)))
            kept = simpler(p[: half + 1], tolerance, longest) + [half + i for i in simpler(p[half:], tolerance, longest)[1:]]
        else:
            kept = simpler(p, tolerance, longest)
        for a, b in zip(kept, kept[1:]):
            for i in range(a + 1, b):
                goal[line[i]] = line[a] if i - a <= b - i else line[b]
    t = goal[mesh.triangles]
    t = t[(t[:, 0] != t[:, 1]) & (t[:, 1] != t[:, 2]) & (t[:, 2] != t[:, 0])]
    # Two triangles with the same corners are a fold with nothing in it.
    _, inverse, count = np.unique(np.sort(t, axis=1), axis=0, return_inverse=True, return_counts=True)
    t = t[count[inverse.ravel()] == 1]
    return Mesh(mesh.points, t, mesh.normals).compacted()


def thin(mesh, triangles, tolerance=0.0004, is_skin=True):
    """Fewer triangles where the surface is flat, by Blender's own decimation. The normals still come from the mesh."""
    import bpy
    from mathutils.bvhtree import BVHTree

    if len(mesh.triangles) <= triangles:
        return mesh
    whole, mesh = mesh, sparse_borders(mesh, tolerance)
    data = bpy.data.meshes.new("thin")
    data.from_pydata(mesh.points.tolist(), [], mesh.triangles.tolist())
    thing = bpy.data.objects.new("thin", data)
    bpy.context.scene.collection.objects.link(thing)
    # Where the skin turns quickly, as along the shoulder, the shading needs more points than the shape does.
    # Small round things turn quickly everywhere, so there it would keep all of them.
    group = thing.vertex_groups.new(name="turn")
    turn = np.clip(turning(mesh) / 20.0, 0, 1) if is_skin else np.zeros(len(mesh.points))
    turn[np.unique(borders(mesh))] = 1.0
    for step in range(1, 11):
        group.add(np.flatnonzero(np.round(10 * turn) == step).tolist(), step / 10, "REPLACE")
    modifier = thing.modifiers.new("thin", "DECIMATE")
    if turn.any():
        modifier.vertex_group, modifier.vertex_group_factor, modifier.invert_vertex_group = "turn", 10, True
    modifier.ratio = triangles / len(mesh.triangles)
    modifier.use_collapse_triangulate = True
    result = thing.evaluated_get(bpy.context.evaluated_depsgraph_get()).to_mesh()
    points = np.empty(3 * len(result.vertices))
    result.vertices.foreach_get("co", points)
    points = points.reshape(-1, 3)
    result.calc_loop_triangles()
    corners = np.empty(3 * len(result.loop_triangles), int)
    result.loop_triangles.foreach_get("vertices", corners)
    bpy.data.objects.remove(thing)
    bpy.data.meshes.remove(data)
    points[np.abs(points[:, 1]) < 2e-4, 1] = 0.0
    mesh = whole
    tree = BVHTree.FromPolygons(mesh.points.tolist(), mesh.triangles.tolist())
    normals = np.empty_like(points)
    for i, point in enumerate(points):
        place, _, face, _ = tree.find_nearest(point.tolist())
        corner = mesh.triangles[face]
        a, b, c = mesh.points[corner]
        matrix = np.stack([b - a, c - a], axis=1)
        share = np.linalg.lstsq(matrix, np.array(place) - a, rcond=None)[0]
        weights = np.clip([1 - share.sum(), *share], 0, 1)
        normals[i] = weights @ mesh.normals[corner]
    return Mesh(points, corners.reshape(-1, 3), unit(normals)).compacted()


class Ground:
    """Looks up the skin from above."""

    def __init__(self, mesh):
        from mathutils.bvhtree import BVHTree

        self.mesh, self.tree = mesh, BVHTree.FromPolygons(mesh.points.tolist(), mesh.triangles.tolist())

    def height(self, x, y):
        place, _, _, _ = self.tree.ray_cast((float(x), abs(float(y)), 5.0), (0, 0, -1))
        return place[2] if place is not None else None

    def facing(self, x, y):
        """The place on the skin, and its normal."""
        place, _, face, _ = self.tree.ray_cast((float(x), abs(float(y)), 5.0), (0, 0, -1))
        corners = self.mesh.triangles[face]
        near = 1 / np.maximum(np.linalg.norm(self.mesh.points[corners] - np.array(place), axis=1), 1e-6)
        return np.array(place), unit(near @ self.mesh.normals[corners])

    def side(self, x, z):
        """How far out the skin is at this place."""
        place, _, _, _ = self.tree.ray_cast((float(x), 5.0, float(z)), (0, -1, 0))
        return place[1] if place is not None else None
