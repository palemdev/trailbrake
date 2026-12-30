"""Tyre walls exactly where the track has them, and plates at the ends of its rails. `lay` of the kit says how. No door: its
only fences on level land are behind a braking board or a rail."""
from kits.barriers import lay

KITS = ("barriers",)
# These take the place of the track's own tyre walls. Its rails, concrete and fences stay.
STANDS_IN = {"barriers/bare_*": "tyres", "barriers/painted_*": "tyres", "barriers/belt_*": "tyres"}


def place(land):
    return lay(land)
