"""Soft solids: distance fields that melt into each other, and the skin over them.

A field is a function from places to how far each is outside the solid, in m and negative inside. `skin` turns one into a
mesh whose normals are exactly the field's, so that it can be thinned a lot before anyone sees it.
"""

import numpy as np

from . import surface
from .surface import Mesh, unit


def capsule(a, b, thick, thin=None):
    """A bar with round ends, whose radius goes from `thick` at `a` to `thin` at `b`."""
    a, b, thin = np.asarray(a, float), np.asarray(b, float), thick if thin is None else thin
    way = b - a
    size = max(way @ way, 1e-12)

    def far(p):
        share = np.clip((p - a) @ way / size, 0, 1)
        return np.linalg.norm(p - a - share[:, None] * way, axis=1) - (thick + share * (thin - thick))

    return far


def ball(middle, half, turn=None):
    """An ellipsoid with these half axes."""
    middle, half = np.asarray(middle, float), np.broadcast_to(np.asarray(half, float), 3)

    def far(p):
        q = (p - middle) if turn is None else (p - middle) @ turn
        size = np.linalg.norm(q / half, axis=1)
        steep = np.linalg.norm(q / half**2, axis=1)
        return size * (size - 1) / np.maximum(steep, 1e-9)

    return far


def block(middle, half, radius, turn=None):
    """A box with round edges. The columns of `turn` are its axes."""
    middle, inner = np.asarray(middle, float), np.asarray(half, float) - radius

    def far(p):
        q = np.abs((p - middle) if turn is None else (p - middle) @ turn) - inner
        return np.linalg.norm(np.maximum(q, 0), axis=1) + np.minimum(q.max(axis=1), 0) - radius

    return far


def leaning(angle):
    """Axes for `block`: x goes up by this angle, in rad, and y stays."""
    c, s = np.cos(angle), np.sin(angle)
    return np.array([[c, 0, -s], [0, 1, 0], [s, 0, c]])


def melted(fields, soft):
    """All of them, with round corners where they meet, about as wide as `soft`."""

    def far(p):
        result = fields[0](p)
        for field in fields[1:]:
            other = field(p)
            near = np.maximum(soft - np.abs(result - other), 0) / soft
            result = np.minimum(result, other) - 0.25 * soft * near**2
        return result

    return far


def without(field, hole, soft):
    """The first solid with the second one taken out."""

    def far(p):
        own, other = field(p), -hole(p)
        near = np.maximum(soft - np.abs(own - other), 0) / soft
        return np.maximum(own, other) + 0.25 * soft * near**2

    return far


def steepest(field, points, reach=2e-4):
    """The field's gradient."""
    parts = []
    for axis in np.eye(3) * reach:
        parts.append((field(points + axis) - field(points - axis)) / (2 * reach))
    return np.stack(parts, axis=1)


def onto(field, points, lift=0.0, rounds=6):
    """Moves places to where the field has this value."""
    points = np.array(points, float)
    for _ in range(rounds):
        way = steepest(field, points)
        points -= way * ((field(points) - lift) / np.maximum(np.sum(way**2, axis=1), 0.2))[:, None]
    return points


def skin(field, low, high, step, triangles=None):
    """The surface of the solid within a box, in squares of about `step`, and then thinned to so many triangles."""
    axes = [np.arange(a, b + step, step) for a, b in zip(low, high)]
    shape = tuple(len(axis) for axis in axes)
    places = np.stack(np.meshgrid(*axes, indexing="ij"), axis=-1).reshape(-1, 3)
    values = np.concatenate([field(part) for part in np.array_split(places, max(1, len(places) // 100000))]).reshape(shape)
    assert min(np.min(np.take(values, end, axis)) for axis in range(3) for end in (0, -1)) > 0, "the solid reaches out of its box"
    # One point for each cube that the surface goes through, at the middle of where it crosses the cube's edges.
    cells = tuple(n - 1 for n in shape)
    total, count = np.zeros((*cells, 3)), np.zeros(cells)
    corners = [(i, j, k) for i in (0, 1) for j in (0, 1) for k in (0, 1)]
    part = lambda corner: values[tuple(slice(c, c + n) for c, n in zip(corner, cells))]
    for a in corners:
        for axis in range(3):
            if a[axis]:
                continue
            b = tuple(c + (i == axis) for i, c in enumerate(a))
            here, there = part(a), part(b)
            crossed = (here < 0) != (there < 0)
            share = np.where(crossed, here / np.where(crossed, here - there, 1), 0)
            for i in range(3):
                total[..., i] += np.where(crossed, a[i] + (share if i == axis else 0), 0)
            count += crossed
    used = count > 0
    index = np.full(cells, -1)
    index[used] = np.arange(used.sum())
    points = np.asarray(low) + step * (np.argwhere(used) + total[used] / count[used][:, None])
    # Four of them around each edge of the grid that the surface crosses.
    quads = []
    for axis in range(3):
        u, v = (axis + 1) % 3, (axis + 2) % 3
        inner = [slice(1, -1)] * 3
        inner[axis] = slice(0, -1)
        other = list(inner)
        other[axis] = slice(1, None)
        inside, after = values[tuple(inner)] < 0, values[tuple(other)] < 0
        for leaves in (True, False):
            at = np.argwhere(inside & ~after if leaves else ~inside & after)
            at += [0 if i == axis else 1 for i in range(3)]
            ring = []
            for du, dv in ((-1, -1), (0, -1), (0, 0), (-1, 0)):
                cell = at.copy()
                cell[:, u] += du
                cell[:, v] += dv
                ring.append(index[tuple(cell.T)])
            quads.append(np.stack(ring if leaves else ring[::-1], axis=1))
    quads = np.concatenate(quads)
    points = onto(field, points, rounds=3)
    mesh = Mesh(points, surface.halves(quads), unit(steepest(field, points)))
    return surface.thin(mesh, triangles, is_skin=False) if triangles else mesh


def ribbon(field, path, across, wide, lift=0.004, pieces=16):
    """A strap that lies on the solid along a path. `across` says which way its width goes."""
    path = np.asarray(path, float)
    at = np.concatenate([[0], np.cumsum(np.linalg.norm(np.diff(path, axis=0), axis=1))])
    line = np.stack([np.interp(np.linspace(0, at[-1], pieces + 1), at, path[:, i]) for i in range(3)], axis=1)
    side = 0.5 * wide * unit(np.broadcast_to(np.asarray(across, float), line.shape))
    # Its ends and its edges go into the solid.
    lifts = np.full(len(line), lift)
    lifts[[0, -1]] = -0.002
    rows = [onto(field, line + share * side, -0.002 if abs(share) == 1 else lifts) for share in (-1, -0.96, 0, 0.96, 1)]
    mesh = surface.grid(np.stack(rows, axis=1))
    out = steepest(field, line)
    return mesh if np.sum(mesh.normals.reshape(len(line), 5, 3)[:, 2] * out) > 0 else mesh.flipped()
