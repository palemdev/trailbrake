"""Stand-ins for the cabin, so that the proportions can be judged: a dark tub, two seats, a dashboard, a steering wheel and
a driver. The next round replaces them."""

import numpy as np

from .dimensions import HEAD, SEAT, STEERING_WHEEL, STEERING_WHEEL_LEAN, STEERING_WHEEL_RADIUS
from .shapes import bar, creased, lathe, loft, ring
from .surface import Mesh, evenly, grid, joined

FLOOR = 0.17


def build(car, add, panels, ground):
    line = evenly(panels.outlines["cockpit"].line, 110)
    middle = np.array([0.05, 0.0])
    rows = []
    for shrink, drop in ((-0.006, 0.014), (0.02, 0.10), (0.05, None), (0.10, None), (1.0, None)):
        away = middle - line
        far = np.linalg.norm(away, axis=1, keepdims=True)
        at = line + away * (1.0 if shrink == 1.0 else shrink / far)
        low = np.array([ground.height(*p) - drop for p in line]) if drop else np.full(len(line), FLOOR + (0.03 if shrink == 0.05 else 0.0))
        if drop:
            # Never above the skin between two places either.
            low = np.minimum(low, np.minimum(np.roll(low, 1), np.roll(low, -1)))
        rows.append(np.column_stack([at, low]))
    tub = grid(rows, closed=True)
    inside = np.sum(tub.normals * (np.array([0.05, 0, 0.6]) - tub.points)) > 0
    add("cabin", "dark plastic", tub if inside else tub.flipped(), False)
    # The dashboard, and the hood over the instruments.
    board = [ring((0.60 - 0.10 * abs(y / 0.6) ** 3, y, 0.640), (0.085, 0, 0), (0, 0, 0.055), 3, 16) for y in np.linspace(-0.60, 0.60, 13)]
    add("cabin", "dark plastic", loft(board), False)
    hood = [ring((x, SEAT, 0.650), (0, 0.145 * size, 0), (0, 0, 0.080 * size), 2.4, 20) for x, size in ((0.45, 0.93), (0.455, 1.0), (0.60, 0.98), (0.66, 0.6))]
    add("cabin", "dark plastic", loft(hood), False)
    tunnel = [ring((x, 0, 0.5 * (top + 0.14)), (0, 0.075, 0), (0, 0, 0.5 * (top - 0.14)), 4, 16) for x, top in ((-0.50, 0.37), (0.10, 0.40), (0.50, 0.49))]
    add("cabin", "dark plastic", loft(tunnel), False)
    add("cabin", "cloth", seat())
    add("steering_wheel", "leather", steering_wheel(), False)
    for material, mesh in driver():
        add("driver", material, mesh, False)


def seat():
    back = []
    for x, z, half, deep in ((-0.27, 0.26, 0.225, 0.05), (-0.38, 0.40, 0.235, 0.05), (-0.455, 0.60, 0.235, 0.045), (-0.505, 0.76, 0.205, 0.04), (-0.530, 0.86, 0.130, 0.035), (-0.535, 0.93, 0.115, 0.03), (-0.535, 0.955, 0.07, 0.015)):
        line = ring((x, SEAT, z), (deep, 0, 0.012), (0, half, 0), 3.2, 24)
        # The sides come forward to hold the driver.
        line[:, 0] += 0.075 * np.clip(np.abs(line[:, 1] - SEAT) / 0.22, 0, 1.1) ** 3 * (z < 0.85)
        back.append(line)
    cushion = [ring((x, SEAT, z), (0, half, 0), (0, 0, deep), 3.2, 20) for x, z, half, deep in ((-0.34, 0.25, 0.20, 0.06), (-0.10, 0.27, 0.225, 0.07), (0.12, 0.30, 0.215, 0.07), (0.17, 0.29, 0.20, 0.035))]
    return joined([loft(back), loft(cushion)])


def steering_wheel():
    """In its own axes: it turns about x, which goes away from the driver, and its top is at z."""
    turn = np.linspace(0, 2 * np.pi, 41)
    path = np.stack([np.zeros(41), STEERING_WHEEL_RADIUS * np.sin(turn), STEERING_WHEEL_RADIUS * np.cos(turn)], axis=1)
    path[:, 2] = np.maximum(path[:, 2], -0.80 * STEERING_WHEEL_RADIUS)
    rings = []
    for i in range(41):
        way = path[(i + 1) % 40] - path[(i - 1) % 40]
        out = np.cross(way / np.linalg.norm(way), [1.0, 0, 0])
        rings.append(ring(path[i % 40], (0.0165, 0, 0), out * 0.0145, 2, 10))
    parts = [loft(rings, False)]
    for y, z in ((-0.155, 0.0), (0.155, 0.0), (0.0, -0.125)):
        end = np.array([0.004, y, z])
        side = np.array([0, z, -y]) / np.hypot(y, z)
        parts.append(creased(loft([ring(end * share + np.array([0.01 * (1 - share), 0, 0]), side * half, (0.0045, 0, 0), 4, 8) for share, half in ((0.1, 0.026), (0.55, 0.016), (1.0, 0.014))]), 40))
    boss = lathe([(0.0, -0.012), (0.034, -0.010), (0.041, 0.002), (0.036, 0.020), (0.020, 0.030), (0.020, 0.17), (0.0, 0.17)], 20, 50)
    boss = Mesh(boss.points[:, [1, 0, 2]], boss.triangles[:, ::-1], boss.normals[:, [1, 0, 2]])
    return joined(parts + [boss])


def lean():
    c, s = np.cos(STEERING_WHEEL_LEAN), np.sin(STEERING_WHEEL_LEAN)
    return np.array([[c, 0, s], [0, 1, 0], [-s, 0, c]])


def driver():
    torso = [ring((x, SEAT, z), (deep, 0, 0), (0, half, 0), 2.5, 20) for x, z, half, deep in ((-0.24, 0.33, 0.165, 0.11), (-0.28, 0.48, 0.160, 0.105), (-0.33, 0.66, 0.190, 0.105), (-0.355, 0.77, 0.195, 0.090), (-0.35, 0.84, 0.150, 0.070), (-0.33, 0.89, 0.070, 0.060), (-0.31, 0.95, 0.060, 0.060))]
    suit, gloves = [loft(torso)], []
    for side in (-1, 1):
        hand = np.array(STEERING_WHEEL) + lean() @ np.array([-0.012, side * STEERING_WHEEL_RADIUS, 0.01])
        elbow = np.array([-0.06, SEAT + side * 0.235, 0.585])
        shoulder = np.array([-0.345, SEAT + side * 0.165, 0.785])
        wrist = hand + 0.18 * (elbow - hand)
        suit.append(bar([shoulder, 0.5 * (shoulder + elbow) + np.array([0, side * 0.012, -0.01]), elbow, 0.5 * (elbow + wrist), wrist], [0.062, 0.052, 0.045, 0.040, 0.031], 12, 0))
        gloves.append(bar([wrist, hand + np.array([-0.012, 0, 0]), hand + np.array([0.035, 0, 0.012])], [0.034, 0.040, 0.026], 10))
        suit.append(bar([(-0.24, SEAT + side * 0.085, 0.40), (0.05, SEAT + side * 0.10, 0.50), (0.24, SEAT + side * 0.10, 0.52), (0.50, SEAT + side * 0.10, 0.36)], [0.085, 0.078, 0.062, 0.050], 12))
    yield "suit", joined(suit)
    yield "leather", joined(gloves)
    egg = lambda size, up, half: [[np.array(HEAD) + size * np.array([(0.148 + 0.012 * max(0, -np.sin(u))) * np.cos(u) * np.cos(t), 0.122 * np.cos(u) * np.sin(t), 0.142 * np.sin(u)]) for t in half] for u in up]
    shell = grid(egg(1.0, np.linspace(-1.15, 0.5 * np.pi, 13), np.linspace(0, 2 * np.pi, 25)))
    outward = lambda mesh: mesh if np.sum(mesh.normals * (mesh.points - np.array(HEAD))) > 0 else mesh.flipped()
    yield "helmet", outward(shell)
    # The visor's edges dip into the helmet.
    skirt = lambda values: np.concatenate([[values[0] - 0.004], values, [values[-1] + 0.004]])
    glass = np.array(egg(1.016, *(skirt(values) for values in (np.linspace(-0.13, 0.40, 7), np.linspace(-1.2, 1.2, 17)))))
    for edge in (glass[0], glass[-1], glass[:, 0], glass[:, -1]):
        edge += 0.05 * (np.array(HEAD) - edge)
    yield "visor", outward(grid(glass))
