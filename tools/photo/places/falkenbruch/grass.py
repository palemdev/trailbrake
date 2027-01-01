"""Lawn on every verge, and long grass at the foot of the walls."""
from lib import planting

KITS = ("grass",)


def place(land):
    land.dice(3, 3514239)
    return [planting.lawn(land), planting.long_grass(land)]
