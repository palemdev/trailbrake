"""Lawn on the verges, and long grass at the foot of the walls. `meadow.py` has what grows behind them."""
from lib import planting
from lib.boards import kept_low

KITS = ("grass",)
# Cheaper from 15 m on: this track has little to spare.
THIN_OUT = ("grass/thinning_*",)


def place(land):
    long = land.fitting(planting.long_grass(land))
    # None before the braking boards.
    long = long[~kept_low(land, 0.6)[land.cell_of(long[:, 1:3])]]
    return [land.fitting(planting.lawn(land, even=0.06, most=0.25, word="thinning")), long]
