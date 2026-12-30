"""The Rabenkamm's valley: waterfall, stream and footbridge beside the corner named after the first, and the village inside the lap.

All shapes are made for their one place by tools/photo/kits/valley.py, which has the heights of the land there. If the land has
changed, the build says so here, and `heights(land)` gives the new numbers.
"""
import numpy as np

from kits import valley
from lib.files import Wrong

KITS = ("valley", "slopes")
# Trees of the village and the stream: x, y, and how high they are as a share of a grown one.
GARDENS = ((-232, 432, 0.62), (-212, 428, 0.5), (-190, 424, 0.72), (-170, 431, 0.45), (-150, 436, 0.6), (-131, 436, 0.42), (-112, 432, 0.55), (-84, 430, 0.66), (-64, 432, 0.45), (-45, 430, 0.6),
           (-174, 474, 0.42), (-140, 484, 0.55), (-128, 498, 0.62), (-88, 492, 0.5), (-60, 494, 0.4), (-86, 526, 0.75), (-122, 526, 0.7), (-162, 516, 0.4), (-204, 494, 0.6), (-203, 514, 0.75), (-198, 536, 0.8),
           (-178, 545, 0.5), (-137, 555, 0.7), (-118, 562, 0.62), (-80, 566, 0.7), (-56, 562, 0.6), (-54, 530, 0.45), (-6, 484, 0.5), (-215, 556, 0.55), (-186, 578, 0.6),
           (-240, 456, 0.7), (-236, 492, 0.6))
# The wood on the spur and around it, from kits/slopes.py: how much room a crown of full size takes, in m from its stem.
WOOD = {"oak_a": 6.6, "oak_b": 5.4, "oak_c": 4.4, "oak_d": 5.0, "oak_e": 5.4, "birch_a": 2.6, "birch_b": 2.6, "birch_d": 3.0}
# In y: no shrub stands before the rock there, where the fall and its pool are.
OPEN = (289, 325)


def heights(land):
    """What belongs into HEIGHTS of the kit."""
    x, y = np.arange(valley.X0, 81, valley.EACH), np.arange(valley.Y0, 781, valley.EACH)
    z = land.height(np.stack(np.meshgrid(x, y), -1).reshape(-1, 2)).reshape(len(y), len(x))
    return "\n".join(" ".join(str(int(round(one * 100))) for one in row) for row in z)


def is_as_made(land):
    """Refuses places where the kit's land isn't the track's any more."""
    spots = np.array([place for place in valley.PLACES.values()] + [house[:2] for house in valley.HOUSES], float)
    off = np.abs(valley.land(spots[:, 0], spots[:, 1]) - land.height(spots))
    if off.max() > 0.25:
        x, y = spots[off.argmax()]
        raise Wrong(f"the land at x {x:.0f}, y {y:.0f} is {off.max():.2f} m off HEIGHTS of kits/valley.py. Put there:\n{heights(land)}")


def along_stream(land):
    """Bushes and willows on its banks, on one side or the other, and none at its bridges or below the viaduct."""
    line, out = valley.stream(6.0), []
    way = np.gradient(line[:, :2], axis=0)
    way /= np.hypot(*way.T)[:, None]
    for i in range(3, len(line) - 3):
        spot = line[i, :2] + np.array([way[i, 1], -way[i, 0]]) * land.rng.choice((-1, 1)) * (line[i, 2] / 2 + land.rng.uniform(2.6, 5.0))
        near = min(np.hypot(*(spot - at)) for at in (valley.BRIDGE, valley.ROAD_BRIDGE, (-24.5, 621.8)))
        if land.rng.random() < 0.55 and near > 11:
            out.append((*spot, land.rng.uniform(0.22, 0.60)))
    return out


def clear(land):
    for x, y, *_ in valley.stream(6.0):
        land.keep_free(np.array([x, y]), 7)
    for x, y, *_ in valley.HOUSES:
        land.keep_free(np.array([x, y], float), 13)
    land.keep_free(np.array(valley.CHURCH[:2], float), 28)
    for points, _ in valley.LANES.values():
        for spot in valley.curve(points, 6.0):
            land.keep_free(spot, 5)
    # The rock, and what is between it and the driver.
    for y in range(268, 350, 6):
        for x in range(-92, -52, 6):
            land.keep_free(np.array([x, y], float), 5)


def ground(paint):
    # Bare earth around the houses, then the lanes, and what is mown between them.
    for points, wide in valley.LANES.values():
        paint.line(valley.curve(points, 6.0), wide + 1.6, "meadow", 1.2, (0.150, 0.158, 0.058))
    for x, y, _, kind in valley.HOUSES:
        q = np.arange(10) / 10 * 2 * np.pi
        reach = 10.5 if kind in ("farm", "barn", "wing") else 8.0
        paint.area(np.column_stack([x + reach * np.cos(q), y + reach * np.sin(q)]), "ploughed", 3.0, (0.205, 0.165, 0.110), None, 0.75)
    for points, wide in valley.LANES.values():
        paint.line(valley.curve(points, 6.0), wide, "ploughed", 0.8, (0.165, 0.138, 0.096))
    line = valley.stream(6.0)
    paint.line(line[:, :2], 11.0, "meadow", 2.5, (0.098, 0.122, 0.036))


def place(land):
    is_as_made(land)
    out = [land.rows(land.kind("valley/" + name), [place], 1.0, 0.0, 0.0, (0.99, 1.01)) for name, place in valley.PLACES.items()]
    spots = np.array([*GARDENS, *along_stream(land)])
    # Whatever is less than half grown is a young one. By the water more are birches.
    is_low, by_water = spots[:, 2] < 0.45, np.arange(len(spots)) >= len(GARDENS)
    grown = np.where(land.rng.random(len(spots)) < np.where(by_water, 0.6, 0.25), land.rng.choice(land.kinds("slopes/birch_"), len(spots)), land.rng.choice(land.kinds("slopes/oak_"), len(spots)))
    kinds = np.where(is_low, land.rng.choice(land.kinds("slopes/young_"), len(spots)), grown)
    out.append(land.rows(kinds, spots[:, :2], spots[:, 2] * np.where(is_low, 2.5, 1.0) * land.rng.uniform(0.9, 1.1, len(spots)), 0.1))
    return [*out, land.fitting(wood(land))]


def wood(land):
    """Binds the rock into the land: a close wood on its top, a loose fringe down its flanks and behind it that ends in the meadow, and
    shrubs along its foot."""
    rng, rows = land.rng, []

    def put(name, xy, size, sunk=0.15):
        # On the spur they stand on its own ground, on the lowest near their stem.
        xy = np.asarray(xy, float).reshape(-1, 2)
        z = np.min([np.maximum(valley.top_of(xy[:, 0] + a, xy[:, 1] + b), land.height(xy + (a, b)) - 0.3) for a, b in ((0, 0), (0.8, 0), (-0.8, 0), (0, 0.8), (0, -0.8))], 0)
        row = land.rows(land.kind("slopes/" + name), xy, size)
        row[:, 3] = z - sunk
        rows.append(row)

    spots = np.column_stack([rng.uniform(-70, 85, 6000), rng.uniform(245, 372, 6000)])
    back = spots[:, 0] - valley.foot(spots[:, 1]) - 3.5
    high = valley.top_of(*spots.T) - valley.land(*spots.T)
    is_brook = (np.abs(spots[:, 1] - valley.FALL) < 3.0) & (back < 45)
    # 1 on the top, and down to 0 some 25 m out in the meadow.
    away = np.hypot(np.maximum(spots[:, 0] - 40, 0), np.maximum(np.abs(spots[:, 1] - 305) - 38, 0))
    thick = np.where(high > 4.0, 1.0, np.clip(0.10 + 0.17 * high, 0, 1) * np.clip(1 - away / 28, 0, 1))
    free = (back > 2.5) & ~is_brook & (valley.from_stream(spots) > 5) & (np.hypot(*(spots - valley.BRIDGE).T) > 12)
    stems, rooms = np.zeros((0, 2)), np.zeros(0)
    for i in np.flatnonzero(free & (back > 5.5)):
        if rng.random() > thick[i] ** 1.5:
            continue
        name = rng.choice(list(WOOD), p=(0.13, 0.17, 0.14, 0.15, 0.17, 0.09, 0.08, 0.07))
        # Lower at the rock's edge, where the wind is, and at the wood's.
        size = rng.uniform(0.62, 0.88) * (0.82 if back[i] < 10 or thick[i] < 0.6 else 1.0)
        room = WOOD[name] * size
        if len(stems) and (np.hypot(*(stems - spots[i]).T) < (0.72 if thick[i] > 0.9 else 1.15) * (rooms + room)).any():
            continue
        stems, rooms = np.vstack([stems, spots[i]]), np.append(rooms, room)
        put(name, spots[i], size)
    # What grows below them and fills the gaps under their crowns, above all at the edge that one sees from the track.
    low = np.zeros((0, 2))
    for i in np.flatnonzero(free):
        chance = 0.85 * thick[i] if back[i] < 14 else 0.45 * thick[i]
        apart = 2.4 if back[i] < 14 and high[i] > 3 else 3.6
        if rng.random() > chance or (len(low) and np.hypot(*(low - spots[i]).T).min() < apart) or (len(stems) and np.hypot(*(stems - spots[i]).T).min() < 1.0):
            continue
        low = np.vstack([low, spots[i]])
        name = rng.choice(("bramble_a", "bramble_b", "young_a", "young_b", "fern_a"), p=(0.30, 0.24, 0.16, 0.24, 0.06) if back[i] > 4 else (0.4, 0.4, 0, 0.1, 0.1))
        put(name, spots[i], rng.uniform(0.55, 0.95) if name.startswith("young") else rng.uniform(0.9, 1.6), 0.12)
    # Along the foot, in groups.
    y = valley.FACE[0] - 6
    while y < valley.FACE[1] + 4:
        for _ in range(rng.integers(1, 4)):
            at = y + rng.normal(0, 1.2)
            spot = np.array([float(valley.foot(at)) - rng.uniform(0.9, 3.0), at])
            if not OPEN[0] < at < OPEN[1] and np.hypot(*(spot - valley.BRIDGE)) > 9 and valley.from_stream(spot[None])[0] > 2.4:
                name = rng.choice(("bramble_a", "bramble_b", "fern_a", "fern_b", "young_b"), p=(0.3, 0.35, 0.12, 0.11, 0.12))
                put(name, spot, rng.uniform(0.35, 0.6) if name == "young_b" else rng.uniform(0.7, 1.4), 0.1)
        y += rng.uniform(2.5, 6.0)
    return np.concatenate(rows)
