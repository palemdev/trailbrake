"""The steering wheel. It is what the driver sees best, and only its upper half.

It is made in its own axes: it turns about x, which goes away from the driver, and its top is at z.
"""

import numpy as np

from .dimensions import STEERING_WHEEL_LEAN, STEERING_WHEEL_RADIUS
from .shapes import aimed, bezel, bolt, creased, dome, lathe, loft, ring, slab, thread
from .surface import Mesh, unit

AROUND, SIDES = 72, 12
# So many pieces of the rim are the mark at its top. The thicker grips are between these angles from the top, in rad.
MARK = 3
GRIPS = (0.95, 2.05)


def lean():
    c, s = np.cos(STEERING_WHEEL_LEAN), np.sin(STEERING_WHEEL_LEAN)
    return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])


def build(add):
    rim(add)
    spokes(add)
    # The boss with its screws, a plain cap, and the column behind it.
    add("steering_wheel", "dark plastic", aimed(lathe([(0.0, -0.17), (0.023, -0.17), (0.023, -0.034), (0.044, -0.026), (0.047, -0.010), (0.047, -0.002), (0.043, 0.002), (0.030, 0.003)], 28, 40), (0, 0, 0), (-1, 0, 0)), False)
    add("steering_wheel", "leather", aimed(lathe([(0.030, 0.001), (0.030, 0.006), (0.027, 0.010), (0.015, 0.0125), (0.0, 0.013)], 24, 50), (0, 0, 0), (-1, 0, 0)), False)
    add("steering_wheel", "alloy", aimed(bezel(0.0295, 0.0022, 0.0045, 24), (-0.0015, 0, 0), (-1, 0, 0)), False)
    for i in range(6):
        a = np.pi * (i + 0.5) / 3
        add("steering_wheel", "alloy", aimed(bolt(0.0032, 0.002), (-0.0025, 0.0375 * np.sin(a), 0.0375 * np.cos(a)), (-1, 0, 0)), False)
    # A button for each thumb.
    for side, material in ((-1, "belt"), (1, "marking")):
        place = np.array([-0.0055, side * 0.092, 0.008])
        add("steering_wheel", "dark plastic", aimed(bezel(0.0085, 0.003, 0.004, 16), place, (-1, 0, 0)), False)
        add("steering_wheel", material, aimed(dome(0.0085, 0.0035, 14, 2), place, (-1, 0, 0)), False)


def rim(add):
    """Flat at the bottom, with thicker grips, and a mark at the top."""
    turn = np.linspace(0, 2 * np.pi, AROUND, endpoint=False)
    # The first pieces are the mark, which lies evenly about the top.
    turn = turn - 0.5 * MARK * turn[1]
    path = STEERING_WHEEL_RADIUS * np.stack([np.zeros(AROUND), np.sin(turn), np.cos(turn)], axis=1)
    flat = -0.80 * STEERING_WHEEL_RADIUS
    # Softly into the flat part.
    path[:, 2] = flat + 0.5 * (path[:, 2] - flat + np.sqrt((path[:, 2] - flat) ** 2 + 0.010**2))
    way = unit(np.roll(path, -1, axis=0) - np.roll(path, 1, axis=0))
    out = np.cross(way, [1.0, 0, 0])
    from_top = np.abs((turn + np.pi) % (2 * np.pi) - np.pi)
    grip = np.clip(np.minimum(from_top - GRIPS[0], GRIPS[1] - from_top) / 0.10, 0, 1)
    size = 1 + 0.10 * grip * grip * (3 - 2 * grip)
    rows, normals = [], []
    for place, away, own in zip(path, out, size):
        rows.append(ring(place, (0.0160 * own, 0, 0), away * 0.0140 * own, 2.3, SIDES))
        normals.append(unit(ring((0, 0, 0), (1 / 0.0160, 0, 0), away / 0.0140, 2, SIDES)))
    index = np.arange(AROUND * SIDES).reshape(AROUND, SIDES)
    points, shades = np.array(rows).reshape(-1, 3), np.array(normals).reshape(-1, 3)
    after = np.roll(index, -1, axis=0)
    quads = np.stack([index, np.roll(index, -1, axis=1), np.roll(after, -1, axis=1), after], axis=2)
    is_mark = np.arange(AROUND) < MARK
    for material, which in (("mark", is_mark), ("leather", ~is_mark)):
        own = quads[which].reshape(-1, 4)
        mesh = Mesh(points, np.concatenate([own[:, [0, 1, 2]], own[:, [0, 2, 3]]]), shades).compacted()
        p = mesh.points[mesh.triangles[0]]
        inward = np.cross(p[1] - p[0], p[2] - p[0]) @ mesh.normals[mesh.triangles[0][0]] < 0
        add("steering_wheel", material, mesh.flipped_winding() if inward else mesh, False)
    # A seam round the rim, on the driver's side of its inner edge.
    seam = path - out * (0.0128 * size)[:, None] - np.array([1.0, 0, 0]) * (0.0072 * size)[:, None]
    add("steering_wheel", "thread", thread(seam, -0.85 * out - np.array([0.5, 0, 0]), 0.0016, True), False)


def spokes(add):
    """Three flat arms that widen towards the rim and the boss, each with a slot."""
    for angle, far in ((0.5 * np.pi + 0.10, STEERING_WHEEL_RADIUS - 0.008), (-0.5 * np.pi - 0.10, STEERING_WHEEL_RADIUS - 0.008), (np.pi, 0.80 * STEERING_WHEEL_RADIUS - 0.007)):
        half = lambda u: 0.0135 + 0.011 * (1 - u) ** 2.2 + 0.008 * u**5
        at = np.linspace(0, 1, 9)
        reach = 0.034 + at * (far - 0.034)
        edge = np.concatenate([np.stack([reach, half(at)], axis=1), np.stack([reach, -half(at)], axis=1)[::-1]])
        plate = creased(slab(edge, -0.0025, 0.0025, 0.0012), 30)
        # From (along, across, thick) to the wheel: it lies a little deeper at the boss than at the rim.
        out, side = np.array([0, np.sin(angle), np.cos(angle)]), np.array([0, np.cos(angle), -np.sin(angle)])
        turn = np.stack([out, side, np.cross(out, side)], axis=1)
        mesh = plate.turned(turn)
        share = (mesh.points @ out - 0.034) / (far - 0.034)
        mesh.points[:, 0] += 0.004 * (1 - share)
        add("steering_wheel", "steel", mesh, False)
