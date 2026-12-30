"""Lamps where the game has them, and what people need beside a street: benches, bins, bicycles, flowers and signs.

What is higher than the track's walls stands neither on the outside before a corner, where braking boards are, nor just behind them.
"""
import numpy as np

KITS = ("street",)
BEHIND = 2.7  # m from the wall's face to a lamp, as in game/scenery/src/all/harbour.rs
# The port and the quay have plain lamps, and the town and the promenade old ones: from, to.
PLAIN = [(1765, 2195), (3290, 3493), (0, 115)]

# Along the track, side, m behind the wall, how it is turned in degrees, and what. At 0 the front looks to the track.
SEA, ROAD = 180, 0
FREE = [
    # The quay: planks to look at the ships from, with a rack for who comes by bicycle
    *((d, 1, 19.0, SEA + 3 * (-1) ** i, "bench_quay") for i, d in enumerate((30, 44, 58, 72, 86))),
    (37, 1, 19.2, 0, "bin_round"), (65, 1, 19.1, 0, "bin_round"), (51, 1, 19.0, 0, "tub_yellow"), (79, 1, 19.0, 40, "tub_pink"), (98, 1, 17.0, SEA, "rack_a"),
    # Along the beach, between the lamps: one looks over the sand to the water
    *((d, 1, 2.3, SEA, "bench_green") for d in (2755, 2758.6, 2787, 2823, 2826.6, 2859, 2893, 2896.6, 2927, 2963, 2995, 2998.6, 3029)),
    *((d, 1, 2.2, 0, "bin_round") for d in (2763.4, 2829.8, 2899.8, 3002)),
    (2792.4, 1, 2.3, 10, "tub_red"), (2862.6, 1, 2.3, 60, "tub_pink"), (2930.4, 1, 2.3, 20, "tub_yellow"), (2966.6, 1, 2.3, 0, "tub_red"), (3033, 1, 2.3, 0, "tub_pink"),
    (2812, 1, 2.6, SEA, "rack_a"), (2938, 1, 2.6, SEA, "rack_b"), (2747, 1, 2.6, 0, "signpost_a"),
    # Opposite, before the gardens: over the road, one sees the sea
    *((d, -1, 2.75, ROAD, "bench_green") for d in (2757, 2791, 2825, 2859, 2893, 2927)),
    (2794, -1, 2.8, 0, "bin_round"), (2896, -1, 2.8, 0, "bin_round"), (2754, -1, 2.8, 0, "tub_red"), (2862, -1, 2.8, 0, "tub_yellow"), (2930, -1, 2.8, 0, "tub_pink"),
    # Round the green beside the cathedral
    *((d, -1, 6.5, ROAD, "bench_brown") for d in (1012, 1030, 1048, 1066)),
    (1021, -1, 6.6, 0, "bin_wood"), (1057, -1, 6.6, 0, "bin_wood"), (1039, -1, 6.6, 0, "tub_pink"), (1075, -1, 6.6, 0, "tub_red"), (1083, -1, 6.0, 0, "signpost_b"), (1088, -1, 6.2, ROAD, "rack_b"),
    # At the edge of the market square, looking at its stalls
    (1295.6, -1, 4.4, SEA, "bench_brown"), (1315.6, -1, 4.4, SEA, "bench_brown"), (1298, -1, 4.4, 0, "bin_wood"), (1290.5, -1, 2.4, 0, "signpost_c"),
    # Two lanes of the city, and one of the old town
    (302.8, -1, 5.0, 90, "bicycle_cream"), (537.0, 1, 5.5, -90, "bicycle_green"), (1337.6, 1, 5.0, 80, "bicycle_cream"),
    # At the kerb between houses and wall
    (262, 1, 2.6, SEA, "hydrant"), (556, -1, 2.5, 0, "hydrant"), (1168, 1, 2.6, 0, "hydrant"), (1392, -1, 2.5, 0, "hydrant"), (1584, 1, 2.6, 0, "hydrant"), (1987, -1, 2.6, 0, "hydrant"), (2118, 1, 2.6, 0, "hydrant"), (2908, -1, 2.7, 0, "hydrant"),
]
# At the fronts of houses: along the track, side, and what. The build finds the wall.
AT_HOUSES = [
    # Sailors' pubs
    (246, 1, "tub_red"), (251.5, 1, "bicycle_wall_plum"), (259, 1, "bench_brown"), (272, 1, "bicycle_wall_grey"), (278, 1, "trough_yellow"), (290, 1, "bench_green"), (292.6, 1, "bin_wood"), (304, 1, "trough_pink"), (316, 1, "bicycle_wall_plum"),
    # The city
    (243.5, -1, "trough_pink"), (263, -1, "bicycle_wall_grey"), (284, -1, "letter_box"), (287, -1, "bin_round"), (330, -1, "bench_green"), (333, -1, "tub_yellow"), (360, -1, "bicycle_wall_plum"), (362.4, -1, "bicycle_wall_grey"), (386, -1, "trough_yellow"), (411, -1, "bench_green"),
    (428, -1, "bin_round"), (451, -1, "bicycle_wall_grey"), (467.5, -1, "tub_pink"), (497, -1, "bicycle_wall_plum"), (514, -1, "trough_pink"), (565, -1, "bicycle_wall_grey"), (592, -1, "bench_green"), (595, -1, "bin_round"), (621, -1, "trough_yellow"),
    (486, 1, "letter_box"), (493, 1, "bicycle_wall_plum"), (516, 1, "trough_pink"), (556, 1, "bicycle_wall_grey"), (577.5, 1, "bench_green"), (573, 1, "bin_round"), (598, 1, "tub_red"), (628.5, 1, "bicycle_wall_plum"),
    # The old town
    (708, 1, "trough_pink"), (760, 1, "bench_brown"), (812, 1, "bicycle_wall_plum"), (846, 1, "tub_yellow"), (936, 1, "bicycle_wall_grey"), (944, 1, "trough_pink"), (952, -1, "bench_brown"), (1000, 1, "tub_red"), (1026, 1, "bicycle_wall_plum"), (1050, 1, "bench_brown"),
    (1121, 1, "bench_brown"), (1137, 1, "bicycle_wall_plum"), (1139.4, 1, "bicycle_wall_grey"), (1149, 1, "trough_pink"), (1163, 1, "bin_wood"), (1190, 1, "tub_red"), (1203, 1, "bicycle_wall_grey"), (1222, 1, "bench_brown"), (1247, 1, "trough_yellow"), (1274, 1, "bicycle_wall_plum"),
    (1288, 1, "bench_brown"), (1312, 1, "tub_pink"), (1326, 1, "bicycle_wall_grey"), (1364, 1, "trough_pink"), (1387, 1, "bench_brown"), (1398, 1, "bicycle_wall_plum"), (1424, 1, "tub_yellow"),
    (1144, -1, "letter_box"), (1150, -1, "bicycle_wall_plum"), (1172, -1, "trough_yellow"), (1195, -1, "bench_brown"), (1198, -1, "bin_wood"), (1220, -1, "bicycle_wall_grey"), (1234, -1, "tub_pink"), (1256, -1, "trough_pink"), (1278, -1, "bicycle_wall_plum"),
    (1345, -1, "tub_red"), (1360, -1, "bench_brown"), (1374, -1, "bicycle_wall_grey"), (1402, -1, "trough_yellow"), (1422, -1, "bicycle_wall_plum"),
    # Cottages
    (1516, 1, "tub_pink"), (1690, 1, "bench_brown"), (1698, -1, "trough_pink"), (1774, -1, "bench_brown"), (1783, -1, "bicycle_wall_plum"), (1792, 1, "trough_yellow"), (1808, -1, "tub_red"), (1829, -1, "bench_brown"),
    # Modern houses and old warehouses opposite the port
    (1880, -1, "rack_a"), (1886, -1, "bin_round"), (1912, -1, "bench_quay"), (1915.5, -1, "tub_yellow"), (1946, -1, "rack_b"), (1968, -1, "bench_quay"), (1971.5, -1, "bin_round"), (2004, -1, "trough_yellow"), (2016, -1, "rack_a"), (2044, -1, "bench_quay"),
    (2061, -1, "bicycle_wall_grey"), (2104, -1, "bench_brown"), (2107, -1, "bin_wood"), (2134, -1, "bicycle_wall_plum"), (2136.4, -1, "bicycle_wall_grey"), (2158, -1, "tub_pink"), (2184, -1, "bicycle_wall_grey"),
]
# How far the middle of a thing is from the wall that it stands at. A bicycle that leans touches it with its handlebar.
FROM_WALL = {"bicycle_wall": 0.50, "bench_quay": 0.75, "bench": 0.55, "rack": 1.25, "tub": 0.68, "trough": 0.42, "bin": 0.40, "letter_box": 0.24}


def at(land, d, side, back):
    """A place to some cm: `land.beside` takes whole m of the track. Also the ways along the wall and away from it."""
    row = land.fine[int(round(d % land.length * 10)) % len(land.fine)]
    away = side * row[2:4]
    return row[:2] + away * (row[4 if side > 0 else 5] + back), np.array([away[1], -away[0]]), away


def front_of_house(land, d, side):
    """How far behind the track's wall the nearest house has its front there, on the way that goes away from the track."""
    foot, along, away = at(land, d, side, 0.0)
    walls = land.buildings
    walls = walls[np.hypot(*(walls[:, :2] - foot).T) < 60]
    ground = land.height(foot + away * 3)[0]
    walls = walls[(walls[:, 4] < ground + 0.8) & (walls[:, 5] > ground + 1.6)]
    far = lambda p: ((p - foot) @ along, (p - foot) @ away)
    (a, b), (c, e) = far(walls[:, :2]), far(walls[:, 2:4])
    # Over half a metre to both sides, since a house may have a step in its front.
    found = []
    for x in (-0.5, 0.0, 0.5):
        across = np.where(np.abs(c - a) < 1e-6, 1e-6, c - a)
        share = (x - a) / across
        back = (b + share * (e - b))[(share >= 0) & (share <= 1)]
        back = back[back > 1.5]
        found.append(back.min() if len(back) else 99.0)
    return min(found)


def lamps(land):
    """Each row of the scene has them so many m apart, from its beginning on."""
    out = []
    for row in land.scene["lamps"]:
        for i in range(int((row["to"] - row["from"]) % land.length // row["step"]) + 1):
            d = (row["from"] + row["step"] * i) % land.length
            name = "lamp_new" if any(a <= d <= b for a, b in PLAIN) else "lamp_old"
            out.append((d, int(row["side"]), BEHIND, 0, name))
    return out


def things(land):
    """All of them as in FREE."""
    out = lamps(land) + FREE
    for d, side, name in AT_HOUSES:
        front = front_of_house(land, d, side)
        if front > 9:
            continue  # There is a gap between two houses.
        gap = next(far for begin, far in FROM_WALL.items() if name.startswith(begin))
        out.append((d, side, front - gap, 0, name))
    return out


def place(land):
    every, xy, turns = things(land), [], []
    for d, side, back, turn, name in every:
        foot, along, _ = at(land, d, side, back)
        xy.append(foot)
        # By hand nothing stands quite straight, but lamps do.
        turns.append(np.arctan2(along[1], along[0]) + np.radians(turn + (0 if name.startswith("lamp") else land.rng.uniform(-2.5, 2.5))))
    return land.rows([land.kind("street/" + one[4]) for one in every], xy, 1.0, 0.0, np.array(turns), (0.93, 1.05))
