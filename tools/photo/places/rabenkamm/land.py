"""The Rabenkamm: open land on a hill. Meadows, vines where rabenkamm.scene has them, and trees only where the track has its own.

A first simple plan. `land.vine_rows()` has the feet of each row of vines, for the group that makes them.
"""

SURFACES = True
# What the kits bring anew. Each goes from the track's own scene as soon as something of it is placed.
REPLACES = ("people", "rails", "tyres", "fences", "stands", "chapel", "vines")
# The ground's scans for the sheets 8 to 11, and the map of the land that `ground` of the groups' files paints.
GROUND = ("farm_soil", "forest_floor", "withered_grass", "sparse_grass")
MAP = {"middle": (100, 520), "wide": 4096, "tiles": 2, "kinds": {
    "ploughed": (8, 2.0, 0.05, 0.95, (0.135, 0.098, 0.062)),
    "straw": (10, 2.0, 0.03, 0.95, (0.300, 0.230, 0.118)),
    "crop": (11, 2.0, 0.04, 0.90, (0.078, 0.110, 0.032)),
    "meadow": (None, 0, 0, 0.95, (0.123, 0.119, 0.040)),
}}


def plan(land):
    # No forest, so `land.depth` stays below 0 everywhere. `trees.py` plants the track's own trees.
    pass
