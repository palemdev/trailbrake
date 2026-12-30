"""Tyre walls exactly where the track has them, plates at the ends of its rails, and doors in its fences. `lay` of the kit says how."""
from kits.barriers import lay, remember

KITS = ("barriers",)
# Doors in the fences, on level land: m along the track, and which side.
DOORS = ((1038, 1), (2430, 1), (3274, 1), (1842, -1))


def clear(land):
    remember(land)


def place(land):
    return lay(land, DOORS)
