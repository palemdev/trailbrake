"""Ways to plant that several tracks share: forest, undergrowth, lawn. Each returns rows of plants.places, by chance from `land.rng`."""
import numpy as np

from lib.land import CELL, DEEPEST, MARGIN

# In m. The first rows of the forest are trees up to this depth, flat ones from FLAT_FROM on, and then come the walls.
ROWS, FLAT_FROM, WALL = 19, 9, 15
# Beyond, up to so far from the track's walls, there is only what one sees from the air.
FURTHEST = 420


def tree_kinds(land):
    """Numbers of the conifers, pines and broadleaf trees, and what each is from afar."""
    firs, pines, broad = (land.kinds(f"trees/{word}_") for word in ("fir", "pine", "broad"))
    return firs, pines, broad, {i: land.kind(land.names[i].replace("/", "/flat_")) for i in firs + pines + broad}


def sort_of(land, xy, firs, pines, broad):
    """Stands of one kind, mixed where they meet."""
    here = land.noise(85, 21)[land.cell_of(xy)] + land.rng.normal(0, 0.05, len(xy))
    kinds = np.where(here < 0.44, land.rng.choice(firs, len(xy)), np.where(here < 0.60, land.rng.choice(pines, len(xy)), land.rng.choice(broad, len(xy))))
    return np.where(land.rng.random(len(xy)) < 0.12, land.rng.choice(firs + pines + broad, len(xy)), kinds)


def forest(land):
    """Its trees, the low ones at its edge, and behind them walls, pictures of dense forest that hide what isn't there."""
    rng, depth = land.rng, land.depth
    firs, pines, broad, flat = tree_kinds(land)
    spots = land.scattered(5.4)
    deep = depth[land.cell_of(spots)]
    spots = spots[(deep > 0) & (deep < ROWS) & (rng.random(len(spots)) < 0.93)]
    kind = sort_of(land, spots, firs, pines, broad)
    # Broad crowns need more room.
    stays = ~np.isin(kind, broad) | (rng.random(len(spots)) < 0.58)
    spots, kind = spots[stays], kind[stays]
    deep = depth[land.cell_of(spots)]
    size = np.where(np.isin(kind, broad), rng.uniform(0.9, 1.35, len(spots)), rng.uniform(0.75, 1.3, len(spots))) * np.where(deep < 5, 0.86, 1)
    kind = np.where(deep > FLAT_FROM + 4 * np.isin(kind, broad), [flat[k] for k in kind], kind)
    trees = land.rows(kind, spots, size)
    # Low ones at the edge, which hide the trunks behind.
    shrubs = land.kinds("undergrowth/shrub_")
    spots = land.scattered(3.1)
    deep = depth[land.cell_of(spots)]
    spots = spots[(deep > -3.5) & (deep < 6) & (rng.random(len(spots)) < 0.33)]
    kind = rng.choice(broad + firs * 2 + shrubs * 6, len(spots))
    edge = land.rows(kind, spots, np.select([np.isin(kind, broad), np.isin(kind, firs)], [rng.uniform(0.40, 0.65, len(spots)), rng.uniform(0.22, 0.5, len(spots))], rng.uniform(1.3, 2.3, len(spots))))

    on_line = np.argwhere(np.abs(depth - WALL) < CELL * 0.75)
    rng.shuffle(on_line)
    free, walls = np.ones(land.shape, bool), []
    for i, j in on_line:
        if not free[i, j]:
            continue
        free[max(0, i - 2) : i + 3, max(0, j - 2) : j + 3] = False
        into = land.way_in[i, j]
        if np.hypot(*into) > 0.05:
            walls.append((*land.grid[i, j], np.arctan2(into[1], into[0]) - np.pi / 2))
    walls = np.array(walls).reshape(-1, 3)
    walls = land.rows(rng.choice(land.kinds("trees/wall_"), len(walls)), walls[:, :2], rng.uniform(0.74, 0.92, len(walls)), 0.3, walls[:, 2], (0.9, 1.05))
    return [trees, edge, walls]


def canopy(land):
    """The forest behind the walls, for whoever looks from above."""
    rng = land.rng
    wide = FURTHEST - MARGIN
    n = np.ceil((land.high - land.low + 2 * wide) / 15).astype(int)
    spots = np.stack(np.meshgrid(*(np.arange(k) for k in n), indexing="ij"), -1).reshape(-1, 2) * 15.0 + land.low - wide + rng.uniform(-2.5, 2.5, (n.prod(), 2))
    back = land.past_walls(spots)[0]
    is_in = land.on_grid(spots)
    clear = land.away_from(land.depth <= WALL)[land.cell_of(spots)]
    spots = spots[(back < FURTHEST - 60 * rng.random(len(spots))) & np.where(is_in & (back < DEEPEST - 9), clear > 9, back > 60)]
    return land.rows(rng.choice(land.kinds("trees/canopy_"), len(spots)), spots, rng.uniform(0.85, 1.1, len(spots)), 0.3, bright=(0.8, 1.05))


def undergrowth(land):
    """Shrubs, ferns, nettles, young trees and stumps along the forest's edge, and old leaves, which hide the lawn that is painted there."""
    rng, depth = land.rng, land.depth
    low = lambda word: land.kinds("undergrowth/" + word)
    spots = land.scattered(2.3)
    deep = depth[land.cell_of(spots)]
    spots = spots[(deep > -5) & (deep < 9) & (rng.random(len(spots)) < 0.40)]
    kind = rng.choice(low("shrub_") * 6 + low("fern_") * 5 + low("nettle_") * 5 + low("young_") * 3 + low("stump_"), len(spots))
    under = land.rows(kind, spots, rng.uniform(0.7, 1.35, len(spots)), 0.03)
    spots = land.scattered(3.0)
    deep = depth[land.cell_of(spots)]
    spots = spots[(deep > -1.5 + rng.uniform(-1, 1, len(spots))) & (deep < 13)]
    return [under, land.rows(low("litter")[0], spots, rng.uniform(0.8, 1.2, len(spots)), 0.0, bright=(0.8, 1.1))]


def lawn(land, furthest=34, even=None, most=None, word="lawn"):
    """Squares of 2 m, and of 1 m where those don't fit, on all grass that a car can get to, up to `furthest` m from the middle and
    behind no wall. A square is level, so on a slope one edge of it floats. Where the land rises more than `even` m for each m there
    are only small ones, and none where it is more than `most`. With `word` "thinning" they have a cheaper shape from 15 m on, and the
    places file says THIN_OUT = ("grass/thinning_*",)."""
    rng, road, ground = land.rng, land.road, land.ground
    kinds = land.kinds(f"grass/{word}_")
    is_grass = ground[..., 3] == 2
    steep = np.hypot(np.gradient(ground[..., 2], 0.5, axis=1), np.gradient(ground[..., 2], axis=0)) if even or most else np.zeros(is_grass.shape)
    # Every half metre across. Around it too, since a square has a size.
    fits = {}
    for size, across, limit in ((2, 2, even), (1, 1, most)):
        good = is_grass & (steep < limit) if limit else is_grass
        fits[size] = good.copy()
        for step in range(-across, across + 1):
            fits[size] &= np.roll(good, step, 1)
        for along in (-1, 1):
            fits[size] &= np.roll(fits[size], along, 0)
    out = []
    bend = np.gradient(np.unwrap(np.arctan2(road[:, 5], road[:, 4])))
    covered = np.zeros(is_grass.shape, bool)
    for size in (2, 1):
        # The squares of a row lie beside each other, however much the road bends, so only the larger ones can be in the way.
        before = covered.copy()
        for column in range(120 - 2 * furthest + size, 120 + 2 * furthest + 1, 2 * size):
            offset = (column - 120) / 2
            share = np.clip(1 - bend * offset, 0.05, 3)
            for exact in np.interp(np.arange(size / 2, share.sum(), size), np.cumsum(share), np.arange(len(share)) + 0.5):
                d = min(int(exact), len(road) - 2)
                wall = road[d, 10] if offset > 0 else road[d, 11]
                if not fits[size][d, column] or before[d, column] or abs(offset) > min(wall, furthest) + 1:
                    continue
                foot = ground[d, column, :3] + (exact - d) * (ground[d + 1, column, :3] - ground[d, column, :3])
                nearest = land.line.query(foot[:2])[1]
                if min(abs(nearest - d), len(road) - abs(nearest - d)) < 25:
                    ahead = ground[d + 1, column] - ground[d, column]
                    turn = np.arctan2(ahead[1], ahead[0]) + rng.integers(4) * np.pi / 2
                    out.append((rng.choice(kinds), *foot, turn, size / 2 * 1.03, rng.uniform(0.94, 1.06), 0))
                    covered[max(0, d - size // 2) : d + size // 2 + 1, column - size : column + size + 1] = True
    return np.array(out).reshape(-1, 8)


def lawn_behind(land, furthest, most=0.2):
    """Squares of 2 m on the grass behind the walls, up to `furthest` m from them: gardens and parks."""
    near = (land.behind > 1) & (land.behind < furthest) & (land.away_from(land.sight) > 1)
    spots = land.grid[near]
    good = np.ones(len(spots), bool)
    for by in ((0, 0), (-1, -1), (1, -1), (1, 1), (-1, 1)):
        good[good] = land.is_made_of(spots[good] + by, "grass")
    spots = spots[good]
    spots = spots[np.hypot(*land.slope(spots).T) < most]
    turn = land.rng.integers(4, size=len(spots)) * np.pi / 2
    return land.rows(land.rng.choice(land.kinds("grass/lawn_"), len(spots)), spots, 1.03, 0.0, turn, (0.94, 1.06))


def long_grass(land):
    """Where no mower comes: at the foot of the walls."""
    out, rng, road, ground = [], land.rng, land.road, land.ground
    kinds = land.kinds("grass/long_")
    for d in range(len(road)):
        for sign, wall in ((1, road[d, 10]), (-1, road[d, 11])):
            offset = sign * (wall - 0.35)
            column = int(round(offset * 2)) + 120
            if wall < 60 and ground[d, column, 3] == 2 and rng.random() < 0.9:
                foot = land.middle[d] + land.left[d] * offset
                z = np.interp(offset, np.arange(-120, 121) / 2, ground[d, :, 2])
                turn = np.arctan2(road[d, 5], road[d, 4]) + rng.integers(2) * np.pi
                out.append((rng.choice(kinds), *foot, z, turn, rng.uniform(0.75, 1.25), rng.uniform(0.85, 1.1), 0))
    return np.array(out).reshape(-1, 8)


def old_trees(land, where):
    """Those that the track has at other qualities too, in the same places and sizes, with the new shapes. `where` picks them by their rows."""
    rng = land.rng
    firs, pines, broad, _ = tree_kinds(land)
    old = land.trees[where & (land.trees[:, 0] < 8)]
    kind = np.where(old[:, 0] < 2, rng.choice(firs, len(old)), np.where(old[:, 0] < 4, rng.choice(pines, len(old)), rng.choice(broad, len(old))))
    return np.column_stack([kind, old[:, 1:6], rng.uniform(0.85, 1.12, len(old)), np.zeros(len(old))])
