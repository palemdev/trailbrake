"""Tyre walls exactly where the track has them, and plates at the ends of its rails. `lay` of the kit says how. No door: its
only fences on level land are behind a braking board or a rail."""
from kits.barriers import lay

KITS = ("barriers",)
# These take the place of the track's own tyre walls. Its rails, concrete and fences stay.
STANDS_IN = {"barriers/bare_*": "tyres", "barriers/painted_*": "tyres", "barriers/belt_*": "tyres"}
# The braking boards of each corner that has some, in m along the track.
BOARDS = ((117, 216), (1074, 1175), (2022, 2121), (2478, 2577), (3405, 3504), (3920, 4020))


def place(land):
    return lay(land, boards=BOARDS)
