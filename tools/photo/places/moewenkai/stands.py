"""Stands, gantry, bridge and boards of the Möwenkai, where the game has them, and camera towers and loudspeakers beside them."""
from kits.stands import place_all

KITS = ("stands",)
# Distance, side and m behind the wall.
TOWERS = [(3112, 1, 4.0), (3277, 1, 4.0)]
SPEAKERS = [(3118, 1, 2.0), (3269, 1, 2.0)]


def place(land):
    return [place_all(land, TOWERS, SPEAKERS)]
