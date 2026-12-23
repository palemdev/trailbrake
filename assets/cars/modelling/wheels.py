"""Tyre, rim with brake disc, and caliper. The axle is y, and the left wheel's outside is towards +y."""

import numpy as np

from .shapes import creased, lathe, loft
from .surface import joined

SEGMENTS = 46


def tyre(axle):
    r, w = axle.radius, 0.5 * axle.width
    side = [(0.206, 0.82 * w), (0.230, 0.975 * w), (0.256, w), (0.280, 0.985 * w), (0.295, 0.925 * w), (0.3035, 0.835 * w), (r, 0.72 * w)]
    groove = lambda y: [(r, y + 0.0055), (r - 0.007, y), (r, y - 0.0055)]
    line = side + groove(0.36 * w) + groove(-0.36 * w) + [(radius, -y) for radius, y in reversed(side)]
    return lathe(line[::-1], SEGMENTS, 38)


def rim(axle):
    """Five pairs of spokes that open towards the edge, and the disc behind them."""
    w = 0.5 * axle.width
    lip = 0.86 * w
    parts = [
        # The edge outside, down to the barrel, and the barrel to its inner end.
        lathe([(0.150, -0.80 * w), (0.190, -0.80 * w), (0.190, lip - 0.034), (0.197, lip - 0.010), (0.203, lip - 0.002), (0.208, lip), (0.2125, lip - 0.002), (0.2145, lip - 0.010)][::-1], SEGMENTS, 30),
        lathe([(0.0, lip - 0.018), (0.022, lip - 0.018), (0.027, lip - 0.022), (0.029, lip - 0.034)][::-1], 16, 50),
        lathe([(0.029, lip - 0.032), (0.050, lip - 0.034), (0.059, lip - 0.042), (0.062, lip - 0.085)][::-1], 24, 45),
    ]
    spokes = []
    for i in range(5):
        for side in (-1, 1):
            middle = 2 * np.pi * i / 5
            rings = []
            # From the hub to the edge: radius, angle from the pair's middle, half width, front and depth.
            for radius, angle, half, front, deep in ((0.040, 0.34, 0.0165, 0.036, 0.040), (0.090, 0.215, 0.0145, 0.036, 0.034), (0.145, 0.180, 0.0135, 0.027, 0.030), (0.2025, 0.168, 0.0165, 0.010, 0.026)):
                a = middle + side * angle
                out, along = np.array([np.sin(a), 0, np.cos(a)]), np.array([np.cos(a), 0, -np.sin(a)])
                y = lip - front
                corner = lambda across, down: out * radius + along * across + np.array([0, y - down, 0])
                rings.append([corner(-half, 0.006), corner(-0.55 * half, 0), corner(0.55 * half, 0), corner(half, 0.006), corner(0.75 * half, deep), corner(-0.75 * half, deep)])
            spokes.append(loft(rings))
    parts.append(creased(joined(spokes), 40))
    return joined(parts)


def disc(axle):
    return joined([
        lathe([(0.092, 0.010), (0.148, 0.010), (0.150, 0.008), (0.150, -0.016)][::-1], 36, 40),
        lathe([(0.055, 0.032), (0.074, 0.032), (0.080, 0.026), (0.080, 0.006), (0.092, 0.010)][::-1], 23, 40),
    ])


def caliper(is_front):
    """Over the disc's rear edge in front, and over its front edge at the rear."""
    rings = []
    for angle in np.linspace(-0.42, 0.42, 7):
        c, s = np.cos(angle), np.sin(angle)
        size = 1 - 0.16 * abs(angle / 0.42) ** 3
        line = [(0.098, 0.016), (0.104, 0.036 * size), (0.150, 0.038 * size), (0.166 * (0.5 + 0.5 * size), 0.026), (0.166 * (0.5 + 0.5 * size), -0.030), (0.150, -0.042 * size), (0.104, -0.040 * size), (0.098, -0.022)]
        rings.append([(-c * radius, y, s * radius) for radius, y in line])
    mesh = creased(loft(rings), 40)
    return mesh if is_front else mesh.turned([[-1, 0, 0], [0, 1, 0], [0, 0, 1]]).flipped_winding()
