"""What grows and lies below the trees."""
from lib import planting

KITS = ("undergrowth",)


def place(land):
    land.dice(3, 1213508)
    return planting.undergrowth(land)
