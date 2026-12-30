"""The Rabenkamm's valley: waterfall, stream and footbridge beside the corner named after the first, and the village inside the lap.

All shapes are made for their one place by tools/photo/kits/valley.py, which has the heights of the land there. If the land has
changed, the build says so here, and `heights(land)` gives the new numbers.
"""
import numpy as np

from kits import valley
from lib.files import Wrong

KITS = ("valley", "trees")
# Trees of the village and the stream: x, y, and how high they are as a share of a grown one.
GARDENS = ((-232, 432, 0.62), (-212, 428, 0.5), (-190, 424, 0.72), (-170, 431, 0.45), (-150, 436, 0.6), (-131, 436, 0.42), (-112, 432, 0.55), (-84, 430, 0.66), (-64, 432, 0.45), (-45, 430, 0.6),
           (-174, 474, 0.42), (-140, 484, 0.55), (-128, 498, 0.62), (-88, 492, 0.5), (-60, 494, 0.4), (-86, 526, 0.75), (-122, 526, 0.7), (-162, 516, 0.4), (-204, 494, 0.6), (-203, 514, 0.75), (-198, 536, 0.8),
           (-178, 545, 0.5), (-137, 555, 0.7), (-118, 562, 0.62), (-80, 566, 0.7), (-56, 562, 0.6), (-54, 530, 0.45), (-6, 484, 0.5), (-215, 556, 0.55), (-186, 578, 0.6),
           (-240, 456, 0.7), (-236, 492, 0.6))
# On the spur, from its edge back to where it ends.
WOOD = ((-46, 318, 0.75), (-42, 296, 0.62), (-34, 325, 0.9), (-30, 288, 0.8), (-26, 311, 0.7), (-18, 330, 0.65), (-14, 299, 0.95), (-8, 317, 0.85), (2, 289, 0.7), (6, 306, 0.8), (16, 320, 0.7), (22, 296, 0.75), (-52, 332, 0.45), (-50, 284, 0.4))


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
        paint.line(valley.curve(points, 6.0), wide, "ploughed", 0.8, (0.245, 0.205, 0.145))
    line = valley.stream(6.0)
    paint.line(line[:, :2], 11.0, "meadow", 2.5, (0.098, 0.122, 0.036))


def place(land):
    is_as_made(land)
    out = [land.rows(land.kind("valley/" + name), [place], 1.0, 0.0, 0.0, (0.99, 1.01)) for name, place in valley.PLACES.items()]
    broad = land.kinds("trees/broad_")
    spots = np.array([*GARDENS, *along_stream(land)])
    out.append(land.rows(land.rng.choice(broad, len(spots)), spots[:, :2], spots[:, 2] * land.rng.uniform(0.9, 1.1, len(spots)), 0.1))
    # On the spur they stand on its own ground.
    wood = np.array(WOOD)
    rows = land.rows(land.rng.choice(broad, len(wood)), wood[:, :2], wood[:, 2] * land.rng.uniform(0.9, 1.1, len(wood)))
    rows[:, 3] = valley.top_of(wood[:, 0], wood[:, 1]) - 0.15
    return [*out, rows]
