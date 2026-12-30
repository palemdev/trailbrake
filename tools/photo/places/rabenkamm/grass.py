"""Lawn on the verges, and long grass at the foot of the walls. `meadow.py` has what grows behind them."""
from lib import planting

KITS = ("grass",)


def place(land):
    return [land.fitting(planting.lawn(land, even=0.06, most=0.25)), land.fitting(planting.long_grass(land))]
