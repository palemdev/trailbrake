"""The track's own trees, where they are at the other qualities too, with the photographed shapes."""
from lib import planting

KITS = ("trees",)


def place(land):
    here = land.cell_of(land.trees[:, 1:3])
    return land.fitting(planting.old_trees(land, (land.away_from(land.sight)[here] > 3) & (land.away_from(land.built)[here] > 3)))
