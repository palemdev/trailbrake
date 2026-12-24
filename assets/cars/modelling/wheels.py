"""Tyre, rim with brake disc, and caliper. The axle is y, and the left wheel's outside is towards +y."""

import numpy as np

from .shapes import bezel, creased, lathe, loft
from .surface import joined

SEGMENTS = 52


def tyre(axle):
    r, w = axle.radius, 0.5 * axle.width
    side = [(0.206, 0.82 * w), (0.230, 0.975 * w), (0.256, w), (0.280, 0.985 * w), (0.295, 0.925 * w), (0.3035, 0.835 * w), (r, 0.72 * w)]
    groove = lambda y: [(r, y + 0.0055), (r - 0.007, y), (r, y - 0.0055)]
    line = side + groove(0.36 * w) + groove(-0.36 * w) + [(radius, -y) for radius, y in reversed(side)]
    return lathe(line[::-1], SEGMENTS, 38)


def rim(axle):
    """Five pairs of slim spokes that open towards the edge, with a nut before the root of each pair."""
    w = 0.5 * axle.width
    lip = 0.86 * w
    parts = [
        # The edge outside, down to the barrel, and the barrel to its inner end.
        lathe([(0.150, -0.80 * w), (0.190, -0.80 * w), (0.190, lip - 0.034), (0.1945, lip - 0.014), (0.2010, lip - 0.0105), (0.2035, lip - 0.002), (0.208, lip), (0.2125, lip - 0.002), (0.2145, lip - 0.010)][::-1], SEGMENTS, 30),
        # The cap, and the hub round it.
        lathe([(0.0, lip - 0.0170), (0.018, lip - 0.0175), (0.0235, lip - 0.0200), (0.0250, lip - 0.034)][::-1], 20, 50),
        lathe([(0.0265, lip - 0.034), (0.0275, lip - 0.0280), (0.0360, lip - 0.0290), (0.0375, lip - 0.0335)][::-1], 20, 45),
        lathe([(0.036, lip - 0.0335), (0.0660, lip - 0.0400), (0.0700, lip - 0.0460), (0.0715, lip - 0.085)][::-1], 30, 45),
    ]
    spokes = []
    for i in range(5):
        middle = 2 * np.pi * i / 5
        for side in (-1, 1):
            rings = []
            # From the hub to the edge: radius, angle from the pair's middle, half width, front and depth.
            for radius, angle, half, front, deep in (
                (0.052, 0.300, 0.0120, 0.0385, 0.030), (0.072, 0.245, 0.0112, 0.0350, 0.030), (0.100, 0.205, 0.0098, 0.0300, 0.028),
                (0.135, 0.182, 0.0090, 0.0235, 0.026), (0.168, 0.172, 0.0092, 0.0170, 0.024), (0.188, 0.168, 0.0108, 0.0125, 0.022), (0.2025, 0.166, 0.0140, 0.0090, 0.020),
            ):
                a = middle + side * angle
                out, along = np.array([np.sin(a), 0, np.cos(a)]), np.array([np.cos(a), 0, -np.sin(a)])
                corner = lambda across, down: out * radius + along * across + np.array([0, lip - front - down, 0])
                # A ridge along the outer edge of each, which catches the light.
                high, low = (0.0, 0.0035) if side > 0 else (0.0035, 0.0)
                rings.append([corner(-half, 0.0060), corner(-0.72 * half, high), corner(0.72 * half, low), corner(half, 0.0060), corner(0.62 * half, deep), corner(-0.62 * half, deep)])
            spokes.append(loft(rings))
        # The nut sits in a dish between the two.
        place = 0.0505 * np.array([np.sin(middle), 0, np.cos(middle)]) + np.array([0, lip - 0.0372, 0])
        nut = lathe([(0.0, 0.0165), (0.0045, 0.0165), (0.0078, 0.0140), (0.0082, 0.0)][::-1], 6, 10, turn=middle)
        parts += [creased(nut, 30).moved(place), bezel(0.0092, 0.0030, 0.0040, 12).moved(place)]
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
    for angle in np.linspace(-0.42, 0.42, 11):
        c, s = np.cos(angle), np.sin(angle)
        # Thin at the ends, with a waist between two pairs of pistons.
        size = (1 - 0.16 * abs(angle / 0.42) ** 3) * (1 - 0.10 * np.exp(-((angle / 0.07) ** 2)))
        over = 0.166 * (0.5 + 0.5 * size)
        line = [(0.098, 0.016), (0.104, 0.036 * size), (0.150, 0.038 * size), (over, 0.026), (over, -0.030), (0.150, -0.042 * size), (0.104, -0.040 * size), (0.098, -0.022)]
        rings.append([(-c * radius, y, s * radius) for radius, y in line])
    parts = [creased(loft(rings), 40)]
    for angle in (-0.21, 0.21):
        parts.append(lathe([(0.0125, 0.0), (0.0125, 0.0395), (0.0105, 0.0410), (0.0, 0.0410)], 14, 40).moved((-0.127 * np.cos(angle), 0, 0.127 * np.sin(angle))))
    mesh = joined(parts)
    return mesh if is_front else mesh.turned([[-1, 0, 0], [0, 1, 0], [0, 0, 1]]).flipped_winding()
