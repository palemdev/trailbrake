"""The wine grower's farm on the level land right after Rebstock, on the right: the first thing that one sees out of that corner."""
import numpy as np

KITS = ("winery", "grass")
# Along the track in m, on which side, and how far behind its wall the front of the courtyard is.
FARM = (952, -1, 16)
# A shape, m along the wall and away from it, and how it is turned in degrees. Along is against the way of the lap, so that who drives
# comes from there, and sees the house's long side first.
THINGS = [
    ("yard", 0, 0, 0), ("house", 10.5, 0, 0), ("vine", 10.5, 0, 0), ("gate", -2.8, 0, 0), ("wall_a", 1.5, 0, 0), ("wall_b", 4.5, 0, 0),
    *(("wall_" + "cabcab"[i], -7.1 - 3 * i, 0, 180 * (i % 2)) for i in range(6)), *(("wall_" + "bcab"[i], -23.6, 1.3 + 3 * i, 90 + 180 * (i % 2)) for i in range(4)),
    ("barn", -14.8, 12, 0), ("ladder", -20.6, 11.9, 0), ("well", -9.5, 6.5, 12), ("press", -12.5, -5.5, 14), ("barrels", 2.4, -1.4, 0), ("trailer", 21.5, -2.5, 12),
    ("bottles", 17.4, 11.0, 24), ("bench", 15.02, 3.9, 90), ("crates", -7.2, -1.2, -8), ("crates", 18.6, -4.6, 35),
]
# Along these lines long grass grows at the foot of walls: from, to, and how many tufts.
GRASS = [((-23.4, -0.5), (-6, -0.5), 26), ((-24.2, 0), (-24.2, 12), 18), ((-24.0, 13), (-22.8, 22.5), 10), ((15.4, 10.5), (15.4, 12.8), 4), ((6, 13.4), (15, 13.4), 12), ((-14.4, -7.2), (-10.6, -6.8), 5)]


def clear(land):
    centre, along, away = land.beside(*FARM)
    for x in np.arange(-24, 28, 5):
        for y in np.arange(-11, 25, 5):
            land.keep_free(centre + along * x + away * y, 5)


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
