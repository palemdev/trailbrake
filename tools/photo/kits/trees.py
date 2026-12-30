"""Conifers, broadleaf trees, and forest that is only a picture. It is slow, so everybody plants these and nobody makes them again.

fir_, pine_, broad_    trees from near to far        wall_      16 m of dense forest, to stand behind the first trees
flat_                  the same, always as from afar  canopy_    16 m of the forest's inside, only seen from the air
"""
from lib.growing import Growing
from lib.kit import Mesh

THREADS = 4


def make(k):
    g = Growing(k)
    # Where the first script for all plants was with its dice then, so that these trees stay those that the owner approved.
    k.dice(7)
    fir, pine = k.scan("fir_tree_01", "fir_tree_01_twig"), k.scan("pine_tree_01", "pine_tree_01_twig")
    fir_bark, pine_bark = k.scan("fir_tree_01", "fir_tree_01_bark", alpha=False), k.scan("pine_tree_01", "pine_tree_01_bark", alpha=False)
    kinds = {}
    for letter, share, larger in (("a", 0.5, 1.2), ("b", 0.8, 1.1), ("c", 1.0, 1.1)):
        kinds["fir_" + letter] = g.conifer("fir_tree_01", letter, fir, fir_bark, "fir", share, larger)
    for letter in "abc":
        kinds["pine_" + letter] = g.conifer("pine_tree_01", letter, pine, pine_bark, "pine", 0.55, 1.5)
    single = k.scan("tree_small_02", "tree_small_02_leaves")
    spray, spray_wide = g.sprays_of("tree_small_02", [f"tree_small_02_leaves_{c}_LOD1" for c in "abcd"], single)
    broad_bark = k.scan("tree_small_02", "tree_small_02", "jpg", alpha=False)
    thing, = k.load("tree_small_02", ["tree_small_02_LOD1"])
    g.broad_scan = Mesh(thing.data)
    k.remove(thing)
    for number, letter in enumerate("ab"):
        kinds["broad_" + letter] = g.broad(number, broad_bark, spray, spray_wide * 3.3)
    # Those deep in the forest, of which one sees next to nothing, are flat from everywhere.
    kinds.update({"flat_" + name: [one[2]] * 3 for name, one in list(kinds.items())})
    for letter in "ab":
        kinds["wall_" + letter] = g.wall("wall_" + letter)
    k.dice(7, 403455, 2798030268)
    for letter in "abc":
        kinds["canopy_" + letter] = g.canopy([one[2] for name, one in kinds.items() if name[:4] in ("fir_", "pine", "broa")])
    return kinds
