"""The forest, and the trees that were there before outside of it: by a chapel, or a farm."""
from lib import planting

KITS = ("trees", "undergrowth")


def place(land):
    # Here and in the other files, as in sites.py.
    land.dice(3)
    trees = planting.forest(land)
    land.dice(3, 1125184, 3699205384)
    canopy = planting.canopy(land)
    land.dice(3, 3591753)
    here = land.cell_of(land.trees[:, 1:3])
    outside = (land.depth[here] < -6) & (land.behind[here] > 4) & (land.away_from(land.sight)[here] > 5) & (land.from_built[here] > 3)
    return [*trees, canopy, planting.old_trees(land, outside)]
