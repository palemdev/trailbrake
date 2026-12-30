"""What stands and lies below trees: shrubs, ferns, nettles, young firs, stumps, and old leaves."""
from lib.growing import TINTS, Growing


def make(k):
    g, kinds = Growing(k), {}
    # As in kits/trees.py.
    k.dice(7, 352305)
    shrub, fern, nettle = (k.scan(name, name, "jpg") for name in ("shrub_01", "fern_02", "nettle_plant"))
    young, young_bark = k.scan("fir_sapling", "fir_sapling_twigs"), k.scan("fir_sapling", "fir_sapling_branches", alpha=False)
    for letter, tall in (("a", 1.5), ("b", 1.1)):
        kinds["shrub_" + letter] = g.low("shrub_01", f"shrub_01_{letter}_LOD3", shrub, TINTS["shrub"], tall)
    for letter, one, tall in (("a", "a", 0.55), ("b", "d", 0.45)):
        kinds["fern_" + letter] = g.low("fern_02", f"fern_02_{one}", fern, TINTS["fern"], tall, larger=(1.0, 1.3))
    for letter, tall in (("a", 0.95), ("b", 0.8)):
        kinds["nettle_" + letter] = g.low("nettle_plant", f"nettle_plant_tall_{letter}_LOD3", nettle, TINTS["nettle"], tall)
    for letter, tall in (("a", 1.7), ("b", 1.3)):
        kinds["young_" + letter] = g.low("fir_sapling", f"fir_sapling_{letter}", young, TINTS["fir"], tall, "twigs", (0.5, 0.14), (1.4, 2.4), (True, True), young_bark)
    kinds["stump_a"] = g.stump("tree_stump_01", "tree_stump_01", k.scan("tree_stump_01", "tree_stump_01", "jpg", alpha=False), 500, 0.7)
    kinds["stump_b"] = g.stump("dead_tree_trunk", "dead_tree_trunk", k.scan("dead_tree_trunk", "dead_tree_trunk", "jpg", alpha=False), 400, 1.2)
    kinds["litter"] = g.litter("forest_floor")
    return kinds
