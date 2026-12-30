"""The Möwenkai: a town at the sea, without forest. Trees only in its parks and gardens, and grass only where the track has some.

A first simple plan.
"""

SURFACES = True
# What the kits bring anew. Each goes from the track's own scene as soon as something of it is placed.
REPLACES = ("people", "rails", "tyres", "fences", "stands", "windows", "shops", "street", "boats", "yards", "beach", "gardens")


def plan(land):
    # No forest, so `land.depth` stays below 0 everywhere.
    pass
