"""Lawn in squares of 2 m, long grass along a wall, and reeds."""
from lib.growing import Growing


def make(k):
    g, kinds = Growing(k), {}
    tuft, blade = k.scan("grass_medium_01", "grass_medium_01", "jpg"), k.scan("grass_bermuda_01", "grass_bermuda_01", "jpg")
    # As in kits/trees.py.
    k.dice(7, 321893)
    for letter in "abcd":
        kinds["lawn_" + letter] = g.square(tuft, blade)
    for letter in "ab":
        kinds["long_" + letter] = g.long_grass(tuft, blade)
    k.dice(7, 402839, 3191133877)
    kinds["reeds"] = g.reeds(blade)
    return kinds
