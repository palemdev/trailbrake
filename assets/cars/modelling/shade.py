"""Soft shade: how much of the sky each point sees past the rest of the car, 0 to 1, for the colours in the file.

Each point looks into a cone of fixed directions about its normal, more often straight ahead than to the side, as light
counts on a dull surface. What the ground hides is left to the game, which knows how far away it is, and so is the sun.

A wheel spins, so what it sees has to be the same all round, and the steering wheel turns, so it counts as many places of
the wheel as `TURNS` and takes their mean.
"""

import math

import numpy as np

from .surface import joined, unit

RAYS = 220
# A point starts to look so far out of its surface, in m, or it would see its own triangle.
LIFT = 0.0015
# Dark corners still get light that comes from their walls. This is how bright those are, 0 to 1.
WALLS = 0.30
TURNS = 8
# Places on a triangle, as shares of its corners.
PLACES = np.array([(1, 1, 1), (4, 1, 1), (1, 4, 1), (1, 1, 4), (1, 3, 3), (3, 1, 3), (3, 3, 1)], float)
PLACES /= PLACES.sum(axis=1, keepdims=True)
WHEELS = ("tyre", "rim", "caliper")


def directions(count):
    """Evenly spread over the half ball about z, by the cosine."""
    at = (np.arange(count) + 0.5) / count
    turn = np.pi * (1 + math.sqrt(5)) * np.arange(count)
    far = np.sqrt(at)
    return np.stack([far * np.cos(turn), far * np.sin(turn), np.sqrt(1 - at)], axis=1)


def seen(points, normals, tree):
    """The share of the directions that are free, and whether the point is inside of something."""
    rays = directions(RAYS)
    side = np.cross(normals, np.where(np.abs(normals[:, 2:]) < 0.9, [[0.0, 0, 1]], [[1.0, 0, 0]]))
    side = unit(side)
    other = np.cross(normals, side)
    free, inside = np.empty(len(points)), np.zeros(len(points), bool)
    for i, (place, n, u, v) in enumerate(zip(points + LIFT * normals, normals, side, other)):
        hits, backs = 0, 0
        for way in (rays @ np.stack([u, v, n])).tolist():
            _, normal, _, _ = tree.ray_cast(place.tolist(), way)
            if normal is not None:
                hits += 1
                backs += normal.x * way[0] + normal.y * way[1] + normal.z * way[2] > 0
        free[i], inside[i] = 1 - hits / RAYS, backs > 0.35 * RAYS
    return free, inside


def within(mesh, tree, values, inside):
    """Points that are inside of something, though a part of their triangles isn't, such as the corners of a plate whose
    edge is buried. Each takes the mean of the brighter half of the places on its triangles that are free."""
    if not inside.any():
        return values, inside
    _, same = np.unique(np.round(mesh.points, 5), axis=0, return_inverse=True)
    same = same.ravel()
    chosen = mesh.triangles[inside[mesh.triangles].any(axis=1)]
    corners, normals = mesh.points[chosen], mesh.normals[chosen]
    found = {}
    for share in PLACES:
        free, covered = seen(np.einsum("j,ijk->ik", share, corners), unit(np.einsum("j,ijk->ik", share, normals)), tree)
        for i in np.nonzero(~covered)[0]:
            for corner in chosen[i]:
                found.setdefault(same[corner], []).append(free[i])
    values, inside = values.copy(), inside.copy()
    for i in np.nonzero(inside)[0]:
        if same[i] in found:
            best = np.sort(found[same[i]])
            values[i], inside[i] = best[len(best) // 2 :].mean(), False
    return values, inside


def spread(mesh, values, inside):
    """Points that are wholly inside of something take the value of their nearest neighbours that aren't, a little darker."""
    _, same = np.unique(np.round(mesh.points, 5), axis=0, return_inverse=True)
    same = same.ravel()
    t = same[mesh.triangles]
    pairs = np.concatenate([t[:, [0, 1]], t[:, [1, 2]], t[:, [2, 0]]])
    pairs = np.concatenate([pairs, pairs[:, ::-1]])
    count = same.max() + 1
    total, number = np.zeros(count), np.zeros(count)
    np.add.at(total, same[~inside], values[~inside])
    np.add.at(number, same[~inside], 1)
    for _ in range(12):
        known = number > 0
        if known.all():
            break
        mean = np.where(known, total / np.maximum(number, 1), 0)
        use = known[pairs[:, 0]] & ~known[pairs[:, 1]]
        np.add.at(total, pairs[use, 1], 0.8 * mean[pairs[use, 0]])
        np.add.at(number, pairs[use, 1], 1)
    mean = np.where(number > 0, total / np.maximum(number, 1), 0.0)
    return np.where(inside, mean[same], values)


def shade(parts):
    """Fills in `parts.opens`: for each part, a list like that of its meshes, with a value for each point."""
    from .fit import tree_of

    place = lambda part, mesh: mesh.turned(parts.turns[part]).moved(parts.places[part])
    both = lambda mesh: joined([mesh, mesh.mirrored()])
    whole = {part: place(part, joined([mesh for _, mesh in parts.meshes[part]])) for part in parts.meshes}
    fixed = [whole[part] for part in ("body", "cabin", "driver")]
    tyres = [both(whole[f"tyre_{end}"]) for end in ("front", "rear")]
    # The brake lamps don't hide each other's housing from the sky, but the steering wheel hides the dials a little.
    trees = {"body": tree_of(joined([*fixed, whole["steering_wheel"], whole["brake_lamps"], *tyres]))}
    for part in ("cabin", "driver", "brake_lamps"):
        trees[part] = trees["body"]
    trees["glass"] = trees["body"]
    around = tree_of(joined([whole["body"], whole["cabin"]]))
    parts.opens = {}
    for part, meshes in parts.meshes.items():
        mesh = joined([mesh for _, mesh in meshes])
        if part == "glass":
            values = np.ones(len(mesh.points))
        elif part == "steering_wheel":
            values = turning(parts, mesh, around, tree_of(mesh))
        elif part.split("_")[0] in WHEELS:
            end = part.split("_")[1]
            own = tree_of(joined([whole[f"{name}_{end}"] for name in WHEELS[: 3 if part.startswith("caliper") else 2]]))
            at = place(part, mesh)
            values = spread(mesh, *within(at, own, *seen(at.points, at.normals, own)))
        else:
            values = spread(mesh, *within(mesh, trees[part], *seen(mesh.points, mesh.normals, trees[part])))
        values = lighter(values)
        cuts = np.cumsum([len(own.points) for _, own in meshes])[:-1]
        parts.opens[part] = np.split(values, cuts)
        print(f"        shade of {part}: {len(values)} points, {values.min():.2f} to {values.max():.2f}, {values.mean():.2f} on average")


def turning(parts, mesh, around, own):
    """The steering wheel: what it hides of itself, and the mean of what the cabin hides while it turns."""
    free, inside = seen(mesh.points, mesh.normals, own)
    turn, place = parts.turns["steering_wheel"], parts.places["steering_wheel"]
    total = np.zeros(len(mesh.points))
    for i in range(TURNS):
        c, s = math.cos(2 * math.pi * i / TURNS), math.sin(2 * math.pi * i / TURNS)
        matrix = turn @ np.array([[1, 0, 0], [0, c, -s], [0, s, c]])
        at = mesh.turned(matrix).moved(place)
        total += seen(at.points, at.normals, around)[0]
    free, inside = within(mesh, own, free, inside)
    return spread(mesh, free * total / TURNS, inside)


def lighter(values):
    return values / (1 - WALLS * (1 - values))
