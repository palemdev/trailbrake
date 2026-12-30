"""The Rabenkamm: open land on a hill. Meadows, vines where rabenkamm.scene has them, and woods only where the track has its own trees.

`land.depth` is above 0 inside these woods, so that meadows and hedges can end there. On the ridge most trees go, so that one sees into
the valley: `land.ridge` marks it. Nothing of the woods stands where `land.taken` is.
`land.vine_rows()` has the feet of each row of vines, for the group that makes them.
"""
import numpy as np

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

# In m of the lap: from before Kamm to Absturz, where the owner wants the view.
# From Absturz on only the side of the infield is open, where its slope and the village are.
RIDGE, INFIELD = (850, 1440), (1440, 1690)
# What others hold, as in the list of who stands where. In m of the world: the village, and the waterfall's rock with all before it.
BOXES = ((-240, -35, 392, 565), (-135, 50, 262, 352))
# Along a line, and so far to both sides: the stream, the viaduct's arches, its embankments with the halt, and the mound at its end.
LINES = ((((-75, 310), (-66, 352), (-32, 388), (-12, 440), (-15, 480), (-30, 560), (-22.2, 602), (-24.5, 621.8), (-26.8, 642), (-62, 735)), 11),
         (((-173, 605), (215, 650)), 13), (((-242, 597), (-173, 605)), 24), (((215, 650), (313, 661)), 24), (((313, 661), (408, 672)), 38))
# x, y and how far around: the smithy, and the chapel with its churchyard, whose oaks `trees.py` has one by one.
ROUND = ((-610, 1015, 22), (392, -32, 46))
# Along the track: from, to, side, and up to how far behind the wall. The wine grower's farm, and what lies before the smithy.
STRETCHES = ((906, 986, -1, 52), (2673, 2709, -1, 45))


def plan(land):
    land.ridge = (land.at >= RIDGE[0]) & (land.at < RIDGE[1]) | (land.at >= INFIELD[0]) & (land.at < INFIELD[1]) & (land.side == 1)
    x, y = land.grid[..., 0], land.grid[..., 1]
    land.taken = np.zeros(land.shape, bool)
    for x0, x1, y0, y1 in BOXES:
        land.taken |= (x > x0) & (x < x1) & (y > y0) & (y < y1)
    for cx, cy, reach in ROUND:
        land.taken |= np.hypot(x - cx, y - cy) < reach
    for begin, end, side, reach in STRETCHES:
        land.taken |= (land.at >= begin) & (land.at < end) & (land.side == side) & (land.behind < reach)
    for line, reach in LINES:
        for a, b in zip(np.array(line, float), np.array(line[1:], float)):
            share = np.clip(((land.grid - a) @ (b - a)) / ((b - a) @ (b - a)), 0, 1)
            land.taken |= np.hypot(*np.moveaxis(land.grid - a - share[..., None] * (b - a), -1, 0)) < reach
    here = land.cell_of(land.trees[:, 1:3])
    marks = np.zeros(land.shape, bool)
    stays = ~(land.ridge | land.taken)[here]
    marks[tuple(axis[stays] for axis in here)] = True
    is_wood = (land.away_from(marks) < 5) & (land.behind > 1)
    land.depth = np.where(is_wood, land.away_from(~is_wood), -land.away_from(is_wood))
