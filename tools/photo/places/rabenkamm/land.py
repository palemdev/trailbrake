"""The Rabenkamm: open land on a hill. Meadows, vines where rabenkamm.scene has them, and woods only where the track has its own trees.

`land.depth` is above 0 inside these woods, so that meadows and hedges can end there. On the ridge most trees go, so that one sees into
the valley: `land.ridge` marks it. Nothing of the woods stands where `land.taken` is, and only bushes where `land.low` is. `land.vine_rows()` has the feet of each row of vines, for the group that makes them.
"""
import numpy as np

SURFACES = True
# What the kits bring anew. Each goes from the track's own scene as soon as something of it is placed.
REPLACES = ("people", "rails", "tyres", "fences", "stands")

# In m of the lap: from Kamm to Absturz, where the owner wants the view.
RIDGE = (860, 1440)
# In m of the world, as in the list of who stands where: the village, its lake, and the waterfall's knoll with all before it.
BOXES = ((-280, 80, 960, 1140), (-200, -60, 890, 960), (-135, -38, 250, 368))
STREAM, BANK = ((-80, 340), (-40, 430), (-10, 520), (-10, 620), (-40, 740), (-55, 815), (-70, 890)), 11
# From, to, side: what stands here is low, since the village is to be seen behind it.
LOW = ((1590, 1700, -1), (2060, 2130, -1))


def plan(land):
    land.ridge = (land.at >= RIDGE[0]) & (land.at < RIDGE[1])
    x, y = land.grid[..., 0], land.grid[..., 1]
    land.taken = np.zeros(land.shape, bool)
    for x0, x1, y0, y1 in BOXES:
        land.taken |= (x > x0) & (x < x1) & (y > y0) & (y < y1)
    for a, b in zip(np.array(STREAM, float), np.array(STREAM[1:], float)):
        share = np.clip(((land.grid - a) @ (b - a)) / ((b - a) @ (b - a)), 0, 1)
        land.taken |= np.hypot(*np.moveaxis(land.grid - a - share[..., None] * (b - a), -1, 0)) < BANK
    land.low = np.zeros(land.shape, bool)
    for begin, end, side in LOW:
        land.low |= (land.at >= begin) & (land.at < end) & (land.side == side)
    here = land.cell_of(land.trees[:, 1:3])
    marks = np.zeros(land.shape, bool)
    stays = ~(land.ridge | land.taken)[here]
    marks[tuple(axis[stays] for axis in here)] = True
    is_wood = (land.away_from(marks) < 5) & (land.behind > 1)
    land.depth = np.where(is_wood, land.away_from(~is_wood), -land.away_from(is_wood))
