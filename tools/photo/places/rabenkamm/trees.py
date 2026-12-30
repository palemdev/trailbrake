"""The track's woods, in the places where the other qualities have them: oaks and birches, and conifers above the Hohlweg. Their edges
are low and thick. From the ridge down to the meadows only some single trees and small groups stay, so that one sees into the valley."""
import numpy as np
from scipy.spatial import cKDTree

KITS = ("trees", "slopes")

# In m of the lap: where firs and pines stand, on top of the banks.
CONIFERS = (3735, 4000)
# And only from so far behind the wall on the right and on the left, and up to so far, in m: those at the right edge throw the most shadows on the road, and nobody sees those behind the bank's top.
ROWS = (12, 4, 25)
# How much room a crown takes, in m from its stem.
ROOM = {"slopes/oak_a": 6.6, "slopes/oak_b": 5.4, "slopes/oak_c": 4.4, "slopes/oak_d": 5.0, "slopes/oak_e": 5.4, "slopes/birch_": 2.6, "slopes/young_": 1.7, "slopes/bramble_": 1.7, "trees/fir_": 2.5, "trees/pine_": 3.0}
# By themselves, on the ridge and by the smithy: m of the lap, side, m behind the wall, and what stands there: a shape, m along the wall and away from it, its size.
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
    (1231, -1, 57, (("oak_c", 0, 0, 0.8), ("young_a", -6, -4, 1.0))),
    (1262, -1, 30, (("oak_b", 0, 0, 0.95),)),
    (1288, -1, 61, (("oak_a", 0, 0, 0.9), ("birch_b", 11, 4, 0.9))),
    (1318, -1, 40, (("birch_c", 0, 0, 0.75), ("young_a", 5, 2, 0.9), ("bramble_b", 3, -2, 1.1))),
    (1330, -1, 74, (("oak_d", 0, 0, 0.85),)),
    (1343, -1, 63, (("oak_e", 0, 0, 0.85), ("young_b", 9, -7, 1.1))),
    (1356, -1, 24, (("oak_b", 0, 0, 0.7), ("bramble_a", 4, 2, 1.0))),
    (1358, -1, 80, (("oak_a", 0, 0, 0.95), ("birch_c", -9, 4, 0.8))),
    (1385, -1, 27, (("oak_d", 0, 0, 0.9),)),
    (1400, -1, 63, (("oak_c", 0, 0, 0.9), ("young_a", 7, -2, 1.1))),
    (1404, -1, 27, (("young_b", 0, 0, 1.2), ("young_a", 4, 5, 1.0))),
    (1474, 1, 41, (("oak_a", 0, 0, 1.0), ("young_a", 9, -5, 0.9), ("trunk_a", -3, -8, 1.0))),
    (1535, 1, 19, (("birch_d", 0, 0, 0.9), ("bramble_a", -4, -2, 1.1), ("pile_a", 5, -7, 1.0), ("pile_a", 8.6, -6.8, 0.9))),
    (1604, 1, 52, (("oak_d", 0, 0, 0.95), ("bramble_a", 4, 1, 1.1))),
    # Behind the smithy and to both sides of it, and none before it.
    (2662, -1, 27, (("oak_d", 0, 0, 0.85), ("bramble_b", 4, -3, 1.3), ("young_b", -6, 3, 1.1))),
    (2675, -1, 52, (("birch_d", 0, 0, 0.9), ("oak_c", -8, 5, 0.85))),
    (2690, -1, 50, (("oak_a", 0, 0, 0.9), ("bramble_a", -4, -3, 1.4), ("young_a", 6, -2, 1.1), ("oak_b", 11, 6, 0.9))),
    (2716, -1, 33, (("oak_e", 0, 0, 0.8), ("young_b", -6, 4, 1.2), ("bramble_a", 5, -2, 1.2))),
)
# In m of the world, and the size: behind the waterfall's rock, by the chapel, and near the viaduct's halt and mound.
ALONE = (("oak_c", 58, 300, 0.9), ("birch_a", 66, 312, 0.95), ("oak_e", 74, 328, 0.9), ("birch_d", 56, 276, 0.9), ("oak_b", 24, 366, 1.0), ("birch_c", 38, 361, 0.8), ("young_a", 8, 362, 1.1),
         ("oak_d", 30, 249, 0.9), ("bramble_a", 57, 288, 1.2),
         ("oak_e", 385.0, -51.2, 1.0), ("oak_d", 392.2, -12.7, 0.74), ("oak_a", 417.3, -21.9, 1.0), ("oak_c", 412.7, -40.4, 0.72),
         ("birch_b", -262, 571, 0.9), ("birch_a", -256, 566, 0.8), ("oak_b", -274, 630, 0.9), ("oak_e", 352, 712, 0.85), ("birch_c", 366, 709, 0.8), ("young_b", 339, 708, 1.1))
# Things below the trees: a shape, m of the lap, side, how far into the wood from its first trees, turned by degrees.
LYING = (("trunk_a", 1590, -1, 2.0, -25), ("trunk_a", 2650, -1, 1.5, 30), ("trunk_a", 2870, -1, 2.0, -8), ("trunk_a", 3310, -1, 1.5, 15),
         ("trunk_a", 3420, -1, 3.0, 50), ("trunk_a", 3700, 1, 2.0, -14))
PILES = (("pile_a", 2905, -1, -4.0, -5), ("pile_a", 2909.5, -1, -4.2, 3), ("pile_a", 3352, -1, -4.0, 6))

# Shrubs along the feet of the viaduct's embankments and of the mound over its tunnel. As in places/viaduct.py and kits/viaduct.py: where
# its line begins and leads to, how high it is, where the embankments begin and end, and how far below the rails their sides are.
LINE, WAY, RAILS = np.array((-300.0, 590.0)), np.array((780.0, 90.0)) / np.hypot(780, 90), 8.5
DAMS, MOUND = ((59, 117), (529, 612)), (622, 690)
SIDE = np.array(((2.9, -0.55), (5.0, -1.9), (8.5, -4.1), (12.5, -6.6), (16.5, -9.0)))
# Where the lane from the village comes to the halt: m along the line, all on its right.
LANE = (64, 92)

def place(land):
    rng = land.rng
    seen, built = land.away_from(land.sight), land.away_from(land.built)
    free = lambda xy, far=3: (seen[land.cell_of(xy)] > far) & (built[land.cell_of(xy)] > 3) & ~land.taken[land.cell_of(xy)]
    old = land.trees[:, 1:3]
    old = old[~land.ridge[land.cell_of(old)]]
    old = old[free(old, 4)] + rng.normal(0, 2.4, (int(free(old, 4).sum()), 2))
    at = land.at[land.cell_of(old)]
    old, at = old[free(old, 4)], at[free(old, 4)]
    conifers = (at >= CONIFERS[0]) & (at < CONIFERS[1])
    behind, _, is_left = land.past_walls(old)
    stays = ~conifers | (behind > np.where(is_left, ROWS[1], ROWS[0])) & (behind < ROWS[2])
    old, at, conifers = old[stays], at[stays], conifers[stays]

    # Stands of one kind, mixed where they meet. Whoever has too little room goes, or is a slender one.
    oaks, birches = ([name for name in land.names if name.startswith(word)] for word in ("slopes/oak_", "slopes/birch_"))
    # Few kinds, since the game takes 512 for the whole track.
    firs, pines = (["trees/fir_b", "trees/fir_c"], ["trees/pine_c"])
    here = land.noise(70, 31)[land.cell_of(old)] + rng.normal(0, 0.10, len(old))
    room = lambda name: next(far for word, far in ROOM.items() if name.startswith(word))
    placed, rooms, names = np.zeros((0, 2)), [], []
    for i in rng.permutation(len(old)):
        if conifers[i]:
            choice = [rng.choice(pines if here[i] > 0.58 else firs), rng.choice(birches)][:: -1 if rng.random() < 0.06 else 1]
        else:
            choice = [rng.choice(oaks if here[i] < 0.62 else birches), rng.choice(birches), "slopes/young_a"]
        away = np.hypot(*(placed - old[i]).T) if len(placed) else np.zeros(0)
        for name in choice:
            # Crowns in a wood reach into each other.
            if (away > (1.0 if conifers[i] else 0.88) * (np.array(rooms) + room(name))).all():
                placed, rooms, names = np.vstack([placed, old[i]]), rooms + [room(name)], names + [name]
                break
    # Conifers behind the first rows are flat, as in the first track's forest.
    deep = land.past_walls(placed)[0]
    names = [name.replace("/", "/flat_") if name.startswith("trees/") and far > 19 else name for name, far in zip(names, deep)]
    size = rng.uniform(0.80, 1.18, len(placed))
    trees = land.rows([land.kind(name) for name in names], placed, size, 0.12)

    out = [land.fitting(trees)]
    out.append(land.fitting(edges(land, placed, free)))
    out.append(land.fitting(floor(land, placed, free)))
    first = {}
    for name, d, side, into, turn in (*LYING, *PILES):
        back = front_of(land, placed, d, side)
        if back is not None:
            first[name, d] = land.fitting(land.put("slopes/" + name, d, side, max(back + into, 3.0), turn, reach=0.8))
    out += first.values()
    # How they are turned is chance, so fitting drops one that would stand badly.
    for d, side, back, parts in RIDGE:
        out += [land.fitting(land.put("slopes/" + name, d, side, back + away, rng.uniform(-6, 6) if name.startswith("pile") else rng.uniform(0, 360), size, along, 0.12, bright=(0.9, 1.1))) for name, along, away, size in parts]
    out += [land.fitting(land.rows(land.kind("slopes/" + name), [(x, y)], size, 0.12)) for name, x, y, size in ALONE]
    out.append(land.fitting(feet(land)))
    return out


def feet(land):
    """Loose shrubs up to 2 m high where the viaduct's earth meets the land, in groups with gaps."""
    rng, left = land.rng, np.array((-WAY[1], WAY[0]))
    out = np.arange(3.0, 34.0, 0.25)
    # What a shape may be at most, so that nothing is over 2 m.
    sizes = {"bramble_a": (0.8, 1.4), "bramble_b": (0.9, 1.8), "young_b": (0.32, 0.46), "fern_a": (0.9, 1.5)}
    spots, names, tops = [], [], []
    for begin, end in (*DAMS, MOUND):
        is_mound = (begin, end) == MOUND
        for side in (1, -1):
            s = begin + rng.uniform(0, 5)
            while s < end:
                over = np.clip((s - 617 - 52) / 36, 0, 1) ** 1.5 * 9
                share = np.clip((out - 7.5) / 26.5, 0, 1)
                earth = RAILS + (8.3 - 15 * share ** 2 * (3 - 2 * share) - over if is_mound else np.where(out <= 16.5, np.interp(out, *SIDE.T), -99))
                below = np.flatnonzero(earth < land.height(LINE + WAY * s + left * side * out[:, None]))
                foot = out[below[0]] if len(below) else 0
                if foot > 4.3 and not (side < 0 and LANE[0] < s < LANE[1]):
                    for _ in range(rng.choice((1, 2, 3, 4), p=(0.35, 0.3, 0.2, 0.15))):
                        away = foot + rng.normal(0.5, 1.1)
                        spots.append(LINE + WAY * (s + rng.normal(0, 1.4)) + left * side * away)
                        tops.append(np.interp(away, out, earth))
                        names.append(rng.choice(list(sizes), p=(0.36, 0.34, 0.14, 0.16)))
                s += rng.uniform(2.5, 5.5) + (rng.uniform(2, 5) if rng.random() < 0.2 else 0)
    size = [rng.uniform(*sizes[name]) for name in names]
    rows = land.rows([land.kind("slopes/" + name) for name in names], spots, size, 0.12)
    # Those a little up the side stand on the embankment, which isn't part of the land.
    rows[:, 3] = np.maximum(rows[:, 3], np.array(tops) - 0.25)
    return rows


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
    spots = spots[(deep > 0) & (deep < 8) & (land.behind[land.cell_of(spots)] < 80) & free(spots)]
    spots = spots[rng.random(len(spots)) < 0.36]
    away = cKDTree(trees).query(spots)[0]
    spots = spots[away > 1.2]
    kind = rng.choice(land.kinds("slopes/fern_") * 5 + land.kinds("slopes/bramble_") * 4 + land.kinds("slopes/young_"), len(spots))
    return land.rows(kind, spots, rng.uniform(0.7, 1.3, len(spots)), 0.05, reach=0.6)
