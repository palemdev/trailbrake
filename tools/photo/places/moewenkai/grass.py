"""Lawn in the gardens and parks behind the walls. Beside the road itself the Möwenkai has none."""
from lib import planting

KITS = ("grass",)


def place(land):
    return land.fitting(planting.lawn_behind(land, 25))
