"""All walls beside the track and the fences on them, exactly where the track has them. `lay` of the kit says how."""
from kits.barriers import lay

KITS = ("barriers",)
# Doors in the fences: m along the track, and which side.
GATES = ((127, -1),)


def place(land):
    return lay(land, GATES)
