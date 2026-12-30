"""The wine grower's farm on the level land right after Rebstock, on the right: the first thing that one sees out of that corner."""
import numpy as np

KITS = ("winery", "grass")
# Along the track in m, on which side, and how far behind its wall the front of the courtyard is.
FARM = (952, -1, 16)
# A shape, m along the wall and away from it, and how it is turned in degrees. Along is against the way of the lap, so who drives comes
# from there. The barn is the nearer one but stands further back, so that one sees the house and the gate past it.
THINGS = [
    ("yard", 0, 0, 0), ("house", -17.5, 0, 0), ("vine", -17.5, 0, 0), ("wall_a", -11.5, 0, 0), ("wall_b", -8.5, 0, 0), ("gate", -4.2, 0, 0),
    *(("wall_" + "cabcab"[i], 0.1 + 3 * i, 0, 180 * (i % 2)) for i in range(6)), *(("wall_" + "bcab"[i], 16.9, 1.3 + 3 * i, 90 + 180 * (i % 2)) for i in range(4)),
    ("barn", 9.1, 12, 0), ("ladder", 3.3, 11.9, 0), ("well", -0.4, 6.0, 12), ("press", 4.5, -6.5, 14), ("barrels", -10.9, -1.4, 0), ("trailer", 14.5, -5.5, 10),
    ("bottles", 17.25, 18.4, 88), ("bottles", 17.3, 15.6, 93), ("bench", -12.98, 3.9, 90), ("crates", 1.0, -1.2, -8), ("crates", 18.6, -1.6, 48),
]
# Along these lines long grass grows at the foot of walls: from, to, and how many tufts.
GRASS = [((-1.2, -0.5), (16.4, -0.5), 34), ((17.5, 0.2), (17.5, 11.8), 20), ((17.3, 20.2), (17.0, 22.3), 5), ((-22.0, 13.4), (-13, 13.4), 12), ((-22.4, 0.3), (-22.4, 13), 18), ((2.6, -8.1), (6.2, -7.9), 5)]


def clear(land):
    centre, along, away = land.beside(*FARM)
    for x in np.arange(-24, 28, 5):
        for y in np.arange(-11, 25, 5):
            land.keep_free(centre + along * x + away * y, 5)


def ground(paint):
    """Trodden earth around the yard's own floor, and the way to the vines behind the farm."""
    centre, along, away = paint.land.beside(*FARM)
    at = lambda points: [centre + along * x + away * y for x, y in points]
    paint.area(at([(-28, -10), (-24, -14), (27, -14), (31, -10), (31, 21), (27, 25), (-25, 25), (-28, 21)]), "ploughed", soft=3.0, colour=(0.200, 0.158, 0.108), much=0.85)
    paint.line(at([(24, 18), (27, 32), (36, 44), (52, 50)]), 3.2, "ploughed", soft=1.2, colour=(0.200, 0.158, 0.108), much=0.8)


def place(land):
    centre, along, away = land.beside(*FARM)
    turned = np.arctan2(along[1], along[0])
    at = lambda x, y: centre + along * x + away * y
    out = [land.rows(land.kind("winery/" + name), [at(x, y)], 1.0, 0.0 if name == "yard" else -0.03, turned + np.radians(turn), (0.98, 1.02)) for name, x, y, turn in THINGS]
    grass = land.kinds("grass/long_")
    for a, b, count in GRASS:
        spots = np.array(a) + np.linspace(0, 1, count)[:, None] * np.subtract(b, a) + land.rng.normal(0, 0.12, (count, 2))
        out.append(land.fitting(land.rows(land.rng.choice(grass, count), [at(*one) for one in spots], land.rng.uniform(0.6, 1.1, count))))
    return out
