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

# Beyond, up to so far from the track's walls, there is only what one sees from the air.
FURTHEST = 420

# What stands behind the walls: where along the track in m, on which side (1 is left), how far behind its wall, how far to both
# sides no tree stands, and the things: a kind, m along the track and away from it, how it is turned in degrees, and its size.
UP = 90
SITES = {
    "sawmill": (350, 1, 24, 33, [("sawmill", 0, 9, 4), ("logs_a", -21, -4, 6), ("logs_a", -27, -3, 4), ("logs_a", -23, 7, 10, 0.9), ("logs_b", 21, -5, -4), ("boards", 17, 3, 3), ("boards", 23, 4, -2),
                                 ("boards", 18, 7, 1, 1.1), ("sawdust", -18, 17, 20), ("truck_b", 4, -7, 183), *(("dirt", x, y, 0) for x in range(-30, 31, 12) for y in (-9, 3))]),
    "pond": (625, -1, 19, 36, [("pond", 0, 0, 0), ("jetty", 5, -13, 6), ("table", 12, -15, 30), ("rock_a", -15, -11.5, 40, 0.6), ("rock_c", -19, -9.5, 100, 0.5), ("rock_b", 20, 9.5, 10, 0.7)]),
    "house": (880, 1, 21, 20, [("house", 0, 0, -6), ("cordwood", 10.5, 1, 4), ("cordwood", 10.5, 3.2, 4), ("table", -10, -4, 25), ("car", 8.5, -6.5, 80), ("dirt", 6, -9, 0), ("dirt", -6, -9, 0)]),
    "hide": (1690, 1, 9, 5, [("hide", 0, 0, 12)]),
    "kilns": (2105, 1, 12, 27, [("kiln", -10, 5, 0), ("kiln", 3, 11, 70, 0.9), ("hut", 14, 5, 25), ("cordwood", -20, 2, 12), ("logs_b", -21, 9, 5), ("cordwood", 7, -2, -4), ("table", 17, -3, 50),
                                *(("dirt", x, y, 0) for x in (-18, -6, 6, 18) for y in (-2, 10))]),
    "badgers": (2778, -1, 7, 13, [("rock_a", -4, 2, 20, 1.5), ("rock_b", 1, 4, 80, 1.8), ("rock_c", 5, 1, 140, 1.3), ("rock_a", 8, 5, 200, 1.1), ("rock_c", -8, 5, 300, 1.6), ("rock_b", -2, 7, 10, 1.3)]),
    "logs": (3000, 1, 11, 34, [*(("logs_a", x, 0, a, s) for x, a, s in ((-28, 3, 1), (-22, -2, 1.1), (-16, 2, 0.95), (-3, -3, 1.05), (3.2, 1, 1), (22, 2, 1.1))),
                               *(("logs_b", x, 8, a, 1.1) for x, a in ((-25, 4), (-18, -3), (-10, 1), (4, 0), (12, 3))), ("truck_c", 13, -2, 172), ("boards", 29, 2, 8),
                               *(("dirt", x, y, 0) for x in range(-30, 31, 12) for y in (-2, 10))]),
    "quarry": (3165, 1, 24, 36, [("cliff", -20, 10, -8), ("cliff", -8, 13, 6, 1.15), ("cliff", 5, 13, -4, 1.05), ("cliff", 17, 10, 14, 1.1), ("cliff", 27, 6, 40), ("gravel", -14, -4, 30), ("gravel", 8, -1, 100, 0.8),
                                 ("rock_a", 0, -5, 70, 1.4), ("rock_b", 18, -5, 20, 1.6), ("rock_c", -24, -8, 200, 1.5), ("rock_a", 24, -7, 260, 1.1), *(("dirt", x, y, 0) for x in range(-30, 31, 12) for y in (-9, 3))]),
    "paddock": (62, -1, 48, 78, [*(("yard", x, y, 0) for x in range(-72, 73, 12) for y in (-12, 0, 12)),
                                 *(("truck_" + "abcab"[i % 5], -66 + 13.5 * i, 6 + 0.6 * (i % 2), UP + i % 3 - 1) for i in range(11)),
                                 *(("tent" + ("_b" if i % 3 == 1 else ""), -59.5 + 13.5 * i, 1 + i % 2, i % 4 - 1) for i in range(10)),
                                 *(("car", -58 + 9.7 * i, -11.5 + 0.4 * (i % 3), UP + 5 * (i % 3) - 5) for i in range(12)),
                                 *(("table", -61 + 27 * i, -4, 20 * i) for i in range(5)), *(("barrel", -54.5 + 27 * i + 0.7 * k, 5 + 0.2 * k, 50 * k) for i in range(4) for k in range(3)),
                                 *(("tyres", -46 + 27 * i + 0.68 * k, 4.5, 40 * k) for i in range(4) for k in range(4))]),
}
# Beside each marshals' post, behind the wall.
POST = [("cabinet", 5.0, 1.0, 180), ("tyres", 6.2, 1.0, 10), ("tyres", 6.9, 1.15, 80), ("block", 9.0, 1.1, 3), ("block", 10.9, 1.2, -4), ("barrel", 4.1, 1.3, 0)]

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


def beside(d, side, back):
    """A place so far behind the wall, and the ways along the wall and away from it."""
    d = int(d) % len(road)
    wall = road[d, 10 if side > 0 else 11]
    away = side * left[d]
    return middle[d] + away * ((wall if wall < 90 else road[d, 8 if side > 0 else 9] + 14) + back), np.array([away[1], -away[0]]), away


built = np.zeros(shape, bool)
reach = {"thing_sawmill": 14, "thing_pond": 30, "thing_yard": 8, "thing_dirt": 6, "thing_cliff": 7, "thing_truck": 8, "thing_house": 8, "thing_gravel": 7}
stands = []
for d, side, back, wide, parts in SITES.values():
    centre, along, away = beside(d, side, back)
    for name, x, y, turn, *size in parts:
        stands.append((names.index("thing_" + name), *(centre + along * x + away * y), np.arctan2(along[1], along[0]) + np.radians(turn), size[0] if size else 1.0))
        far = next((far for word, far in reach.items() if ("thing_" + name).startswith(word)), 3)
        built |= np.hypot(*np.moveaxis(grid - stands[-1][1:3], -1, 0)) < far
    # From the track one looks at all of it.
    x, y = (grid - centre) @ along, (grid - centre) @ away
    built |= (np.abs(x) < wide * np.clip(1 + 0.012 * y, 0.8, 1.1)) & (y > -back - 4) & (y < 0)
from_built = distance_transform_edt(~built) * CELL
depth = np.minimum(depth, from_built - 3)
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

# ---- What isn't a plant

for d, side in np.loadtxt(EXPORT / "marshals.txt", ndmin=2):
    for name, x, back, turn in POST:
        foot, along, _ = beside(d + x * side, side, back)
        stands.append((names.index("thing_" + name), *foot, np.arctan2(along[1], along[0]) + np.radians(turn), 1.0))
stands = np.array(stands)
is_floor = np.isin(stands[:, 0], [names.index("thing_yard"), names.index("thing_dirt")])
stands = rows(stands[:, 0], stands[:, 1:3], stands[:, 4], np.where(is_floor, np.where(stands[:, 0] == names.index("thing_yard"), -0.06, -0.02), 0.02), stands[:, 3], (0.97, 1.03))
# Reeds round the pond, but not before its jetty.
centre, along, away = beside(*SITES["pond"][:3])
turn = rng.uniform(0, 2 * np.pi, 190)
turn = turn[(np.sin(3 * turn + 0.5) > -0.35) & (np.abs(turn - 4.95) > 0.22)]
r = (1 + 0.10 * np.sin(2 * turn + 1) + 0.07 * np.sin(3 * turn + 0.4) + 0.03 * np.sin(7 * turn)) * rng.uniform(0.88, 1.05, len(turn))
reeds = centre + (24 * r * np.cos(turn))[:, None] * along + (11 * r * np.sin(turn))[:, None] * away
reeds = rows(names.index("reeds"), reeds, rng.uniform(0.8, 1.3, len(reeds)), -0.32)

# ---- The forest behind the walls, for whoever looks from above

wide = FURTHEST - 190
n = np.ceil((high - low + 2 * wide) / 15).astype(int)
spots = np.stack(np.meshgrid(*(np.arange(k) for k in n), indexing="ij"), -1).reshape(-1, 2) * 15.0 + low - wide + rng.uniform(-2.5, 2.5, (n.prod(), 2))
back = past_walls(spots)[0]
is_in = np.all((spots > low) & (spots < high), 1)
clear = distance_transform_edt(depth > WALL)[cell_of(spots)] * CELL
spots = spots[(back < FURTHEST - 60 * rng.random(len(spots))) & np.where(is_in & (back < DEEPEST - 9), clear > 9, back > 60)]
canopy = rows(rng.choice([i for i, name in enumerate(names) if name.startswith("canopy_")], len(spots)), spots, rng.uniform(0.85, 1.1, len(spots)), 0.3, bright=(0.8, 1.05))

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
old = old[(distance_transform_edt(~sight)[cell_of(old[:, 1:3])] * CELL > 5) & (from_built[cell_of(old[:, 1:3])] > 3)]
kind = np.where(old[:, 0] < 2, rng.choice(FIRS, len(old)), np.where(old[:, 0] < 4, rng.choice(PINES, len(old)), rng.choice(BROAD, len(old))))
kept = np.column_stack([kind, old[:, 1:6], rng.uniform(0.85, 1.12, len(old)), np.zeros(len(old))])

# The third number says that no tree of the other qualities stays.
parts = {"trees": trees, "edge": edge, "walls": walls, "under": under, "litter": litter, "lawn": np.array(lawn), "long": np.array(long), "kept": kept, "things": stands, "reeds": reeds, "canopy": canopy}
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
