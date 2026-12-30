"""Lawn on the verges, and long grass at the foot of the walls. `meadow.py` has what grows behind them."""
from lib import planting

KITS = ("grass",)
# Cheaper from 15 m on: this track has little to spare.
THIN_OUT = ("grass/thinning_*",)


def place(land):
    return [land.fitting(planting.lawn(land, even=0.06, most=0.25, word="thinning")), land.fitting(planting.long_grass(land))]
