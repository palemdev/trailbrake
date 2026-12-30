"""Tyre walls exactly where the track has them, plates at the ends of its rails, and doors in its fences. `lay` of the kit says how."""
from kits.barriers import lay

KITS = ("barriers",)
# These take the place of the track's own tyre walls. Its rails, concrete and fences stay.
STANDS_IN = {"barriers/bare_*": "tyres", "barriers/painted_*": "tyres", "barriers/belt_*": "tyres"}
# Doors in the fences, on level land: m along the track, and which side.
DOORS = ((1038, 1), (2430, 1), (3274, 1), (1842, -1))


def place(land):
    return lay(land, DOORS)
