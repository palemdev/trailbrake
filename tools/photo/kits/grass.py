"""Lawn in squares of 2 m, long grass along a wall, and reeds."""
import numpy as np

from lib.growing import Growing


def thinner(one, of=3, wide=1.4):
    """Every third card of a lawn's middle shape, wider, for where one sees them from afar. All cards have four corners."""
    corners, triangles = one
    cards = corners.reshape(-1, 4, corners.shape[1])[::of].copy()
    middle = cards[:, :, :2].mean(1, keepdims=True)
    cards[:, :, :2] = middle + (cards[:, :, :2] - middle) * wide
    own = triangles.reshape(-1, 2, 3)[::of]
    return cards.reshape(-1, corners.shape[1]), (own - own.min((1, 2), keepdims=True) + 4 * np.arange(len(own))[:, None, None]).reshape(-1, 3)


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
    # The same lawn with a third shape, for tracks that ask for it: see `planting.lawn`.
    for letter in "abcd":
        near, middle, _ = kinds["lawn_" + letter]
        kinds["thinning_" + letter] = [near, middle, thinner(middle)]
    return kinds
