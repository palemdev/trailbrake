"""Stands, gantry, bridge and boards of the Rabenkamm, where the game has them, and camera towers and loudspeakers beside them."""
from kits.stands import place_all

KITS = ("stands",)
# Its legs stand before the wall, as those of the game's own.
STANDS_IN = {"stands/gantry_rabenkamm": "gantry"}
# Distance, side and m behind the wall.
TOWERS = [(4450, -1, 6.0), (2302, -1, 5.0), (4022, 1, 6.0)]
SPEAKERS = [(4456, -1, 2.6), (122, -1, 2.6), (2116, -1, 2.6), (2294, -1, 2.6), (4000, 1, 2.6), (931, -1, 2.6), (1446, -1, 2.6), (2806, -1, 2.6), (3486, -1, 2.6)]


def place(land):
    return [place_all(land, TOWERS, SPEAKERS)]
