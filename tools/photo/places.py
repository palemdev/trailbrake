"""Where the plants of the quality "photo" stand, all the way round a track: python -I tools/photo/places.py EXPORT OUT [MAP]

EXPORT is what tools/photo/export wrote. OUT has kinds.txt from tools/photo/plants.py, with the names of the kinds in
their order, and gets plants.places. MAP is a picture of all of it from above, to look at. It takes about 10 s.

Behind the walls there is forest everywhere, except in clearings, near buildings and where a camera beside the track looks along.
Only its first rows are trees. Behind them stand walls: pictures of dense forest, which hide what isn't there.
"""

import sys
from pathlib import Path

import numpy as np
from scipy.ndimage import distance_transform_edt, gaussian_filter
from scipy.spatial import cKDTree

EXPORT, OUT = Path(sys.argv[1]), Path(sys.argv[2])
names = (OUT / "kinds.txt").read_text().split()
FIRS, PINES, BROAD, WALLS, LAWNS, LONG, SHRUBS, FERNS, NETTLES, YOUNG, STUMPS, LITTER = (
    [i for i, name in enumerate(names) if name.startswith(word)]
    for word in ("fir_", "pine_", "broad_", "wall_", "lawn_", "long_", "shrub_", "fern_", "nettle_", "young_", "stump_", "litter"))
FLAT = {i: names.index("flat_" + name) for i, name in enumerate(names) if "flat_" + name in names}

# In m. The first rows of the forest are trees up to this depth, flat ones from FLAT_FROM on, and then come the walls.
ROWS, FLAT_FROM, WALL = 19, 9, 15
# Forest isn't planted further behind the track's walls than this. Nobody sees there.
DEEPEST = 130
# From buildings and all else that stands behind the track's walls.
CLEAR = 8
# Of the grid on which the land is judged.
CELL = 2.0

rng = np.random.default_rng(3)
length = float((EXPORT / "groove.txt").read_text().split()[0])
road = np.loadtxt(EXPORT / "road.txt")
ground = np.fromfile(EXPORT / "ground.bin", "<f4").reshape(len(road), 241, 4).astype(float)
land = np.fromfile(EXPORT / "land.bin", "<f4").reshape(-1, 3).astype(float)
things = np.fromfile(EXPORT / "things.bin", "<f4").reshape(-1, 3).astype(float)
middle, left = road[:, 1:3], road[:, 6:8]
line, below = cKDTree(middle), cKDTree(land[:, :2])


def noise(size, seed):
    """From 0 to 1, with bumps of about this size in m."""
    raw = gaussian_filter(np.random.default_rng(seed).standard_normal(shape), size / CELL / 2.5, mode="wrap")
    return np.clip(0.5 + raw / raw.std() * 0.22, 0, 1)


def height(xy):
    away, near = below.query(xy, k=3)
    weight = 1 / (away + 0.05)
    return (land[near, 2] * weight).sum(1) / weight.sum(1)


# ---- The land as a grid

low, high = middle.min(0) - 190, middle.max(0) + 190
shape = tuple(np.ceil((high - low) / CELL).astype(int))
grid = np.stack(np.meshgrid(*(np.arange(n) for n in shape), indexing="ij"), -1) * CELL + low + CELL / 2


def past_walls(xy):
    """How far behind the nearest stretch's wall, where that stretch is, and on which side."""
    away, at = line.query(xy)
    side = ((xy - middle[at]) * left[at]).sum(-1) > 0
    wall = np.where(side, road[at, 10], road[at, 11])
    beside = np.where(side, road[at, 8], road[at, 9]) + 14
    return away - np.where(wall > 90, beside, wall), at, side


def cell_of(xy):
    return tuple(np.clip(((xy - low) / CELL).astype(int), 0, np.array(shape) - 1).T)


behind, at, side = past_walls(grid.reshape(-1, 2))
behind, at = behind.reshape(shape), at.reshape(shape)
# The stands and the pits are in a clearing of their own.
is_stadium = (at > 3380) | (at < 215)
begin = np.where(is_stadium, 24 + 22 * noise(60, 11), 6 + 13 * noise(45, 12))
# Every now and then a clearing.
begin += 46 * np.clip((noise(110, 13) - 0.74) / 0.1, 0, 1)
stands_on = np.zeros(shape, bool)
inside = np.all((things[:, :2] > low) & (things[:, :2] < high), 1)
far_behind = past_walls(things[:, :2])[0] > 3.0
stands_on[cell_of(things[inside & far_behind][:, :2])] = True
depth = np.minimum(behind - begin, distance_transform_edt(~stands_on) * CELL - CLEAR)
depth[behind > DEEPEST] = -50
# Trees beside a camera, or between it and the cars, would hide them.
posts = np.loadtxt(EXPORT / "posts.txt")
sight = np.zeros(shape, bool)
for number, (start, *eye) in enumerate(posts):
    end = posts[number + 1, 0] if number + 1 < len(posts) else length
    for d in np.arange(start, end + 40, 4):
        to = middle[int(d) % len(road)]
        steps = np.linspace(0, 1, int(np.hypot(*(to - eye[:2]))) + 2)[:, None]
        sight[cell_of(np.array(eye[:2]) * (1 - steps) + to * steps)] = True
depth = np.minimum(depth, distance_transform_edt(~sight) * CELL - 5)
# From the edge that this gives, inwards, and outwards below 0.
is_forest = depth > 0
depth = np.where(is_forest, distance_transform_edt(is_forest), -distance_transform_edt(~is_forest)) * CELL
way_in = np.stack(np.gradient(gaussian_filter(depth, 2)), -1)


# ---- Trees

def scattered(step):
    """A place in each square of this size."""
    n = np.ceil((high - low) / step).astype(int)
    all_of = np.stack(np.meshgrid(*(np.arange(k) for k in n), indexing="ij"), -1).reshape(-1, 2) + 0.5
    return low + (all_of + rng.uniform(-0.44, 0.44, all_of.shape)) * step


def rows(kind, xy, size, sunk=0.08, turn=None, bright=(0.85, 1.12)):
    n = len(xy)
    turn = rng.uniform(0, 2 * np.pi, n) if turn is None else turn
    return np.column_stack([np.broadcast_to(kind, n), xy, height(xy) - sunk, turn, np.broadcast_to(size, n), rng.uniform(*bright, n), np.zeros(n)])


def sort_of(xy):
    """Stands of one kind, mixed where they meet."""
    here = noise(85, 21)[cell_of(xy)] + rng.normal(0, 0.05, len(xy))
    kinds = np.where(here < 0.44, rng.choice(FIRS, len(xy)), np.where(here < 0.60, rng.choice(PINES, len(xy)), rng.choice(BROAD, len(xy))))
    return np.where(rng.random(len(xy)) < 0.12, rng.choice(FIRS + PINES + BROAD, len(xy)), kinds)


spots = scattered(5.4)
deep = depth[cell_of(spots)]
spots = spots[(deep > 0) & (deep < ROWS) & (rng.random(len(spots)) < 0.93)]
kind = sort_of(spots)
# Broad crowns need more room.
stays = ~np.isin(kind, BROAD) | (rng.random(len(spots)) < 0.58)
spots, kind = spots[stays], kind[stays]
deep = depth[cell_of(spots)]
size = np.where(np.isin(kind, BROAD), rng.uniform(0.9, 1.35, len(spots)), rng.uniform(0.75, 1.3, len(spots))) * np.where(deep < 5, 0.86, 1)
kind = np.where(deep > FLAT_FROM + 4 * np.isin(kind, BROAD), [FLAT[k] for k in kind], kind)
trees = rows(kind, spots, size)
# Low ones at the edge, which hide the trunks behind.
spots = scattered(3.1)
deep = depth[cell_of(spots)]
spots = spots[(deep > -3.5) & (deep < 6) & (rng.random(len(spots)) < 0.33)]
kind = rng.choice(BROAD + FIRS * 2 + SHRUBS * 6, len(spots))
edge = rows(kind, spots, np.select([np.isin(kind, BROAD), np.isin(kind, FIRS)], [rng.uniform(0.40, 0.65, len(spots)), rng.uniform(0.22, 0.5, len(spots))], rng.uniform(1.3, 2.3, len(spots))))

# ---- Walls, along the line where the forest is so deep

on_line = np.argwhere(np.abs(depth - WALL) < CELL * 0.75)
rng.shuffle(on_line)
free, walls = np.ones(shape, bool), []
for i, j in on_line:
    if not free[i, j]:
        continue
    free[max(0, i - 2) : i + 3, max(0, j - 2) : j + 3] = False
    into = way_in[i, j]
    if np.hypot(*into) > 0.05:
        walls.append((*grid[i, j], np.arctan2(into[1], into[0]) - np.pi / 2))
walls = np.array(walls)
walls = rows(rng.choice(WALLS, len(walls)), walls[:, :2], rng.uniform(0.74, 0.92, len(walls)), 0.3, walls[:, 2], (0.9, 1.05))

# ---- Undergrowth

spots = scattered(2.3)
deep = depth[cell_of(spots)]
spots = spots[(deep > -5) & (deep < 9) & (rng.random(len(spots)) < 0.40)]
kind = rng.choice(SHRUBS * 6 + FERNS * 5 + NETTLES * 5 + YOUNG * 3 + STUMPS, len(spots))
under = rows(kind, spots, rng.uniform(0.7, 1.35, len(spots)), 0.03)

# Old leaves lie under the trees, and hide the lawn that is painted there.
spots = scattered(3.0)
deep = depth[cell_of(spots)]
spots = spots[(deep > -1.5 + rng.uniform(-1, 1, len(spots))) & (deep < 13)]
litter = rows(LITTER[0], spots, rng.uniform(0.8, 1.2, len(spots)), 0.0, bright=(0.8, 1.1))

# ---- Grass

# Every half metre across. Around it too, since a square has a size.
is_grass = ground[..., 3] == 2
fits = {}
for size, across in ((2, 2), (1, 1)):
    fits[size] = is_grass.copy()
    for step in range(-across, across + 1):
        fits[size] &= np.roll(is_grass, step, 1)
    for along in (-1, 1):
        fits[size] &= np.roll(fits[size], along, 0)
lawn, long = [], []
bend = np.gradient(np.unwrap(np.arctan2(road[:, 5], road[:, 4])))
covered = np.zeros(is_grass.shape, bool)
for size in (2, 1):
    # The squares of a row lie beside each other, however much the road bends, so only the larger ones can be in the way.
    before = covered.copy()
    for column in range(120 - 68 + size, 120 + 69, 2 * size):
        offset = (column - 120) / 2
        share = np.clip(1 - bend * offset, 0.05, 3)
        for exact in np.interp(np.arange(size / 2, share.sum(), size), np.cumsum(share), np.arange(len(share)) + 0.5):
            d = min(int(exact), len(road) - 2)
            wall = road[d, 10] if offset > 0 else road[d, 11]
            if not fits[size][d, column] or before[d, column] or abs(offset) > min(wall, 34) + 1:
                continue
            foot = ground[d, column, :3] + (exact - d) * (ground[d + 1, column, :3] - ground[d, column, :3])
            nearest = line.query(foot[:2])[1]
            if min(abs(nearest - d), len(road) - abs(nearest - d)) < 25:
                ahead = ground[d + 1, column] - ground[d, column]
                turn = np.arctan2(ahead[1], ahead[0]) + rng.integers(4) * np.pi / 2
                lawn.append((rng.choice(LAWNS), *foot, turn, size / 2 * 1.03, rng.uniform(0.94, 1.06), 0))
                covered[max(0, d - size // 2) : d + size // 2 + 1, column - size : column + size + 1] = True
# Where no mower comes: at the foot of the walls.
for d in range(len(road)):
    for sign, wall in ((1, road[d, 10]), (-1, road[d, 11])):
        offset = sign * (wall - 0.35)
        column = int(round(offset * 2)) + 120
        if wall < 60 and ground[d, column, 3] == 2 and rng.random() < 0.9:
            foot = middle[d] + left[d] * offset
            z = np.interp(offset, np.arange(-120, 121) / 2, ground[d, :, 2])
            turn = np.arctan2(road[d, 5], road[d, 4]) + rng.integers(2) * np.pi
            long.append((rng.choice(LONG), *foot, z, turn, rng.uniform(0.75, 1.25), rng.uniform(0.85, 1.1), 0))

# ---- What was there before, outside of the new forest: by a chapel, or a farm
old = np.loadtxt(EXPORT / "trees.txt")
old = old[(depth[cell_of(old[:, 1:3])] < -6) & (behind[cell_of(old[:, 1:3])] > 4) & (old[:, 0] < 8)]
old = old[distance_transform_edt(~sight)[cell_of(old[:, 1:3])] * CELL > 5]
kind = np.where(old[:, 0] < 2, rng.choice(FIRS, len(old)), np.where(old[:, 0] < 4, rng.choice(PINES, len(old)), rng.choice(BROAD, len(old))))
kept = np.column_stack([kind, old[:, 1:6], rng.uniform(0.85, 1.12, len(old)), np.zeros(len(old))])

# The third number says that no tree of the other qualities stays.
parts = {"trees": trees, "edge": edge, "walls": walls, "under": under, "litter": litter, "lawn": np.array(lawn), "long": np.array(long), "kept": kept}
np.concatenate([[(-1, length, 1, 0, 0, 0, 0, 0)], *parts.values()]).astype("<f4").tofile(OUT / "plants.places")
print(", ".join(f"{len(part)} {name}" for name, part in parts.items()))

if len(sys.argv) > 3:
    from PIL import Image

    seen = np.full((*shape, 3), 235, np.uint8)
    seen[depth > 0] = (150, 190, 140)
    seen[stands_on] = (200, 60, 40)
    seen[sight] = (250, 240, 170)
    seen[cell_of(middle)] = (40, 40, 40)
    for part, colour in ((lawn, (120, 220, 80)), (edge, (60, 150, 60)), (trees, (20, 90, 30)), (walls, (30, 30, 200))):
        seen[cell_of(np.array(part)[:, 1:3])] = colour
    Image.fromarray(seen.transpose(1, 0, 2)[::-1]).save(sys.argv[3])
