"""The Rabenkamm: open land on a hill. Meadows, vines where rabenkamm.scene has them, and trees only where the track has its own.

A first simple plan. `land.vine_rows()` has the feet of each row of vines, for the group that makes them.
"""

SURFACES = True
# What the kits bring anew. Each goes from the track's own scene as soon as something of it is placed.
REPLACES = ("people", "rails", "tyres", "fences", "stands", "chapel", "vines")


def plan(land):
    # No forest, so `land.depth` stays below 0 everywhere. `trees.py` plants the track's own trees.
    pass
