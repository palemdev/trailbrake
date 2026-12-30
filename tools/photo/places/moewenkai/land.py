"""The Möwenkai: a town at the sea, without forest. Trees only in its parks and gardens, and grass only where the track has some.

A first simple plan.
"""

SURFACES = True
# The ground's sheets 8 to 11: large cobbles, the floor below trees, small cobbles, and sand.
GROUND = ("cobblestone_05", "forest_floor", "cobblestone_square", "damp_beach_sand")
# The map of what lies where, which `ground` of the places files paints. Its middle and width in m hold all paved land and the beach. For each
# kind: its sheet, m of ground in a sheet, relief in m, roughness and colour. "slabs" at the end asks the shader for their joints.
MAP = {"middle": (191, 386), "wide": 1400, "tiles": 2, "kinds": {
    "large": (8, 2.0, 0.020, 0.80, (0.165, 0.152, 0.132)),
    "small": (10, 1.5, 0.012, 0.80, (0.165, 0.152, 0.132)),
    "sand": (11, 2.0, 0.012, 0.95, (0.400, 0.315, 0.210)),
    "slabs": (22, 1.8, 0.005, 0.85, (0.230, 0.212, 0.180), "slabs"),
}}
# What the kits bring anew. Each goes from the track's own scene as soon as something of it is placed.
REPLACES = ("people", "rails", "tyres", "fences", "stands", "windows", "shops", "street", "boats", "yards", "beach", "gardens")


def plan(land):
    # No forest, so `land.depth` stays below 0 everywhere.
    pass
