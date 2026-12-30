"""The track's woods, in the places where the other qualities have them: oaks and birches, and conifers above the Hohlweg. Their edges
are low and thick. On the ridge only some single trees and small groups stay, so that one sees into the valley."""
import numpy as np
from scipy.spatial import cKDTree

KITS = ("trees", "slopes")

# In m of the lap: where firs and pines stand, on top of the banks.
CONIFERS = (3735, 4000)
# How much room a crown takes, in m from its stem.
ROOM = {"slopes/oak_a": 6.6, "slopes/oak_b": 5.4, "slopes/oak_c": 4.4, "slopes/oak_d": 5.0, "slopes/oak_e": 5.4, "slopes/birch_": 2.6, "slopes/young_": 1.7, "slopes/bramble_": 1.7, "trees/fir_": 2.5, "trees/pine_": 3.0}
# On the ridge: m of the lap, side, m behind the wall, and what stands there: a shape, m along the wall and away from it, its size.
# Never two of the same distance from the wall one after the other, or else they'd look like an avenue.
RIDGE = (
    (885, 1, 30, (("oak_b", 0, 0, 1.0),)),
    (888, -1, 50, (("birch_a", 0, 0, 0.95), ("birch_c", 5, 3, 0.8), ("young_a", -4, -2, 1.0))),
    # Behind the wine grower's farm, which has 912 to 980 m on the right, up to 48 m behind the wall.
    (948, -1, 64, (("oak_d", 0, 0, 0.9),)),
    (969, -1, 57, (("birch_b", 0, 0, 0.85), ("young_b", 5, 4, 1.0))),
    (990, 1, 47, (("oak_e", 0, 0, 0.9), ("oak_c", 9, 5, 0.75), ("young_b", -8, -1, 1.1))),
    (1040, -1, 58, (("oak_a", 0, 0, 1.0),)),
    (1078, 1, 26, (("young_a", 0, 0, 1.1), ("bramble_a", 3, 1, 1.0))),
    (1112, -1, 33, (("birch_d", 0, 0, 0.9),)),
    (1140, 1, 52, (("oak_a", 0, 0, 0.85),)),
    (1195, -1, 44, (("oak_e", 0, 0, 0.95), ("young_b", 8, -3, 1.2))),
    (1262, -1, 30, (("oak_b", 0, 0, 0.95),)),
    (1288, -1, 61, (("oak_a", 0, 0, 0.9), ("birch_b", 11, 4, 0.9))),
    (1318, -1, 40, (("birch_c", 0, 0, 0.75), ("young_a", 5, 2, 0.9), ("bramble_b", 3, -2, 1.1))),
    (1372, -1, 50, (("oak_d", 0, 0, 1.0),)),
    (1404, -1, 27, (("young_b", 0, 0, 1.2), ("young_a", 4, 5, 1.0))),
)
# On top of the waterfall's rock and behind it, in m of the world.
KNOLL = (("oak_c", -31, 285, 0.9), ("birch_a", -28, 299, 0.95), ("oak_e", -20, 313, 0.9), ("birch_d", -31, 331, 0.9), ("oak_b", -14, 341, 1.0), ("birch_c", -9, 293, 0.8), ("young_a", -34, 316, 1.1), ("oak_d", -4, 324, 0.9), ("bramble_a", -34, 307, 1.2))
# Things below the trees: a shape, m of the lap, side, how far into the wood from its first trees, turned by degrees.
LYING = (("trunk_a", 1512, 1, 1.0, 12), ("trunk_b", 1590, -1, 2.0, -25), ("trunk_b", 2650, -1, 1.5, 30), ("trunk_a", 2870, -1, 2.0, -8), ("trunk_a", 3310, -1, 1.5, 15),
         ("trunk_b", 3420, -1, 3.0, 50), ("trunk_a", 3700, 1, 2.0, -14))
PILES = (("pile_a", 1556, 1, -4.0, 4), ("pile_b", 1560.5, 1, -3.8, -3), ("pile_a", 2905, -1, -4.0, -5), ("pile_a", 2909.5, -1, -4.2, 3), ("pile_b", 3352, -1, -4.0, 6))


def place(land):
    rng = land.rng
    seen, built = land.away_from(land.sight), land.away_from(land.built)
    free = lambda xy, far=3: (seen[land.cell_of(xy)] > far) & (built[land.cell_of(xy)] > 3) & ~land.taken[land.cell_of(xy)]
    old = land.trees[:, 1:3]
    old = old[~land.ridge[land.cell_of(old)]]
    old = old[free(old, 4)] + rng.uniform(-1.2, 1.2, (int(free(old, 4).sum()), 2))
    at = land.at[land.cell_of(old)]
    conifers = (at >= CONIFERS[0]) & (at < CONIFERS[1])

    # Stands of one kind, mixed where they meet. Whoever has too little room goes, or is a slender one.
    oaks, birches = ([name for name in land.names if name.startswith(word)] for word in ("slopes/oak_", "slopes/birch_"))
    firs, pines = ([name for name in land.names if name.startswith(word)] for word in ("trees/fir_", "trees/pine_"))
    here = land.noise(70, 31)[land.cell_of(old)] + rng.normal(0, 0.10, len(old))
    room = lambda name: next(far for word, far in ROOM.items() if name.startswith(word))
    placed, rooms, names = np.zeros((0, 2)), [], []
    low = land.low[land.cell_of(old)]
    for i in rng.permutation(len(old)):
        if conifers[i]:
            choice = [rng.choice(pines if here[i] > 0.58 else firs), rng.choice(birches)][:: -1 if rng.random() < 0.06 else 1]
        else:
            choice = [rng.choice(oaks if here[i] < 0.62 else birches), rng.choice(birches), "slopes/young_a"]
        if low[i]:
            choice = ["slopes/young_b"] if rng.random() < 0.3 else ["slopes/bramble_a"]
        away = np.hypot(*(placed - old[i]).T) if len(placed) else np.zeros(0)
        for name in choice:
            # Crowns in a wood reach into each other.
            if (away > 0.74 * (np.array(rooms) + room(name))).all():
                placed, rooms, names = np.vstack([placed, old[i]]), rooms + [room(name)], names + [name]
                break
    size = rng.uniform(0.80, 1.18, len(placed))
    trees = land.rows([land.kind(name) for name in names], placed, size, 0.12)

    out = [land.fitting(trees)]
    out.append(land.fitting(edges(land, placed, free)))
    out.append(land.fitting(floor(land, placed, free)))
    first = {}
    for name, d, side, into, turn in (*LYING, *PILES):
        back = front_of(land, placed, d, side)
        if back is not None:
            first[name, d] = land.put("slopes/" + name, d, side, back + into, turn, reach=0.8)
    out += first.values()
    for d, side, back, parts in RIDGE:
        out += [land.put("slopes/" + name, d, side, back + away, rng.uniform(0, 360), size, along, 0.12, bright=(0.9, 1.1)) for name, along, away, size in parts]
    out += [land.rows(land.kind("slopes/" + name), [(x, y)], size, 0.12) for name, x, y, size in KNOLL]
    return out


def front_of(land, trees, d, side, near=7):
    """How far behind the wall the first tree stands there, or None."""
    behind, at, left = land.past_walls(trees)
    mine = (np.where(left, 1, -1) == side) & (np.abs((at - d + land.length / 2) % land.length - land.length / 2) < near) & (behind < 75)
    return behind[mine].min() if mine.any() else None


def edges(land, trees, free):
    """Brambles, ferns and young oaks before the first trees, with gaps."""
    rng, out = land.rng, []
    kinds = land.kinds("slopes/edge_")
    behind, at, left = land.past_walls(trees)
    for side in (1, -1):
        mine = (np.where(left, 1, -1) == side) & (behind < 75)
        b, a = behind[mine], at[mine]
        if not mine.any():
            continue
        d = 0.0
        while d < land.length:
            near = np.abs((a - d + land.length / 2) % land.length - land.length / 2) < 8
            step = rng.uniform(5.0, 8.0)
            if near.any() and rng.random() < 0.80:
                back = max(1.8, b[near].min() - rng.uniform(1.0, 4.5))
                xy, way, _ = land.beside(d, side, back)
                if free(xy[None], 4)[0]:
                    turn = np.arctan2(way[1], way[0]) + rng.normal(0, 0.25)
                    out.append(land.rows(rng.choice(kinds), [xy], rng.uniform(0.8, 1.25), 0.10, turn, reach=1.5))
            d += step
    return np.concatenate(out)


def floor(land, trees, free):
    """What grows inside, as far as one sees into the wood, and at its other edges."""
    rng = land.rng
    spots = land.scattered(5.0)
    deep = land.depth[land.cell_of(spots)]
    spots = spots[(deep > 0) & (deep < 16) & (land.behind[land.cell_of(spots)] < 80) & free(spots)]
    spots = spots[rng.random(len(spots)) < 0.42]
    away = cKDTree(trees).query(spots)[0]
    spots = spots[away > 1.2]
    kind = rng.choice(land.kinds("slopes/fern_") * 5 + land.kinds("slopes/bramble_") * 4 + land.kinds("slopes/young_"), len(spots))
    return land.rows(kind, spots, rng.uniform(0.7, 1.3, len(spots)), 0.05, reach=0.6)
