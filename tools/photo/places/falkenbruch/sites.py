"""Sawmill, pond, house and all else that the corners of the Falkenbruchring are named after, and its paddock."""
import numpy as np

KITS = ("sites", "posts", "grass")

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
    "quarry": (3165, 1, 24, 36, [("cliff", -20, 10, -8), ("cliff", -8, 13, 6, 1.15), ("cliff", 5, 13, -4, 1.05), ("cliff", 17, 10, 14, 1.1), ("gravel", -14, -4, 30), ("gravel", 8, -1, 100, 0.8),
                                 ("rock_a", 0, -5, 70, 1.4), ("rock_b", 18, -5, 20, 1.6), ("rock_c", -24, -8, 200, 1.5), ("rock_a", 24, -7, 260, 1.1), *(("dirt", x, y, 0) for x in range(-30, 31, 12) for y in (-9, 3))]),
    "paddock": (62, -1, 48, 78, [*(("yard", x, y, 0) for x in range(-72, 73, 12) for y in (-12, 0, 12)),
                                 *(("truck_" + "abcab"[i % 5], -66 + 13.5 * i, 6 + 0.6 * (i % 2), UP + i % 3 - 1) for i in range(11)),
                                 *(("tent" + ("_b" if i % 3 == 1 else ""), -59.5 + 13.5 * i, 1 + i % 2, i % 4 - 1) for i in range(10)),
                                 *(("car", -58 + 9.7 * i, -11.5 + 0.4 * (i % 3), UP + 5 * (i % 3) - 5) for i in range(12)),
                                 *(("table", -61 + 27 * i, -4, 20 * i) for i in range(5)), *(("posts/barrel", -54.5 + 27 * i + 0.7 * k, 5 + 0.2 * k, 50 * k) for i in range(4) for k in range(3)),
                                 *(("posts/tyres", -46 + 27 * i + 0.68 * k, 4.5, 40 * k) for i in range(4) for k in range(4))]),
}
# How far from their middles no plant stands.
REACH = {"sawmill": 14, "pond": 30, "yard": 8, "dirt": 6, "cliff": 7, "truck": 8, "house": 8, "gravel": 7}


def clear(land):
    for site in SITES.values():
        land.keep_site_free(site, REACH)


def place(land):
    # Where the first script for all places was with its dice then, so that nothing moves from what the owner approved.
    land.dice(3, 1124277, 3699205384)
    stands = np.concatenate([land.site("sites", site) for site in SITES.values()])
    # A floor lies on the land, and all else stands in it a little.
    sunk = np.select([stands[:, 0] == land.kind("sites/yard"), stands[:, 0] == land.kind("sites/dirt")], [-0.06, -0.02], 0.02)
    stands = land.rows(stands[:, 0], stands[:, 1:3], stands[:, 4], sunk, stands[:, 3], (0.97, 1.03))
    # Reeds round the pond, but not before its jetty.
    land.dice(3, 1124582, 3699205384)
    centre, along, away = land.beside(*SITES["pond"][:3])
    turn = land.rng.uniform(0, 2 * np.pi, 190)
    turn = turn[(np.sin(3 * turn + 0.5) > -0.35) & (np.abs(turn - 4.95) > 0.22)]
    r = (1 + 0.10 * np.sin(2 * turn + 1) + 0.07 * np.sin(3 * turn + 0.4) + 0.03 * np.sin(7 * turn)) * land.rng.uniform(0.88, 1.05, len(turn))
    reeds = centre + (24 * r * np.cos(turn))[:, None] * along + (11 * r * np.sin(turn))[:, None] * away
    return [stands, land.rows(land.kind("grass/reeds"), reeds, land.rng.uniform(0.8, 1.3, len(reeds)), -0.32)]
