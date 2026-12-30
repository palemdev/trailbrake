"""The town's squares: a market below the lime trees at 1305 m, the fountain and the pilot before the town hall at Kornmarkt, and
tables before the harbour's pubs.

All of it is away from the braking boards. Those of Kornmarkt stand on the left from 1310 m on, so nothing is there. TABLES and
STALLS say where people may sit, sell and look, for the group that places them.
"""
import numpy as np

KITS = ("squares",)

# What, m along the track, side, m behind the wall, and turned by degrees. Those who sell are behind a stall, further from the track.
# Ways of 4 m and more stay free between the two rows, and in the middle from the track to the back of the square.
STALLS = [("stall_roots", 1288.2, -1, 3.3, 1), ("stall_fruit", 1292.9, -1, 3.4, -2), ("stall_flowers", 1303.2, -1, 3.5, 2), ("stall_fish", 1307.4, -1, 3.3, -1),
          ("stall_bread", 1290.6, -1, 10.4, -2), ("stall_mixed", 1294.6, -1, 10.6, 2), ("stall_fruit", 1303.4, -1, 10.5, 1), ("stall_roots", 1307.5, -1, 10.3, -1)]
# Tables with their chairs. The three with a colour have four chairs and a parasol, and `cafe_two` and `cafe_three` as many chairs.
TABLES = [("cafe_canvas", 1314.8, -1, 2.3, 20), ("cafe_canvas", 1318.4, -1, 2.9, 75), ("cafe_brick", 1321.6, -1, 2.4, 140), ("cafe_canvas", 1316.6, -1, 7.0, 250), ("cafe_three", 1319.4, -1, 5.9, 35),
          # Kornmarkt, before the town hall
          ("cafe_sage", 1446.6, 1, 12.5, 15), ("cafe_canvas", 1449.6, 1, 14.8, 80), ("cafe_sage", 1446.2, 1, 16.6, 200), ("cafe_two", 1450.0, 1, 11.2, 130),
          # The harbour's pubs
          ("cafe_brick", 246.4, 1, 1.9, 10), ("cafe_brick", 249.9, 1, 2.0, 100), ("cafe_two", 256.6, 1, 1.7, 40), ("cafe_canvas", 259.4, 1, 1.9, 190), ("cafe_canvas", 264.8, 1, 1.9, 60),
          ("cafe_sage", 271.8, 1, 1.9, 300), ("cafe_sage", 275.2, 1, 2.0, 25), ("cafe_three", 278.0, 1, 1.8, 170), ("cafe_brick", 297.2, 1, 1.9, 220), ("cafe_brick", 300.7, 1, 1.9, 80), ("cafe_two", 303.4, 1, 1.7, 10),
          ("cafe_canvas", 314.4, 1, 1.9, 45), ("cafe_canvas", 317.9, 1, 2.0, 150)]
OTHERS = [("column", 1298.4, -1, 2.1, 25), ("crates", 1299.0, -1, 11.0, 170), ("crates", 1290.5, -1, 5.4, 185), ("crates", 1305.3, -1, 12.4, 10), ("board", 1312.8, -1, 1.5, 15),
          ("fountain", 1461.0, 1, 12.0, 0), ("statue", 1486.0, 1, 11.0, 0), ("column", 1443.4, 1, 7.0, 60),
          ("board", 252.2, 1, 1.0, 60), ("board", 267.0, 1, 1.0, -65), ("board", 295.0, 1, 1.0, 70)]
# Bunting from post to post: m along the track, in whole m, and behind the wall of both, and which string is about as long.
BUNTING = [((1288.0, 1.0), (1304.0, 1.0), "bunting_16"), ((1304.0, 1.0), (1320.0, 1.0), "bunting_16"), ((1304.0, 1.0), (1301.0, 12.5), "bunting_12")]
STRING = 5.45  # m above the ground, where a string is tied to its post


def bunting(land, side=-1):
    posts, rows = {}, []
    for a, b, name in BUNTING:
        ends = []
        for d, back in (a, b):
            foot = land.beside(d, side, back)[0]
            posts[d, back] = foot
            ends.append((*foot, land.height(foot)[0] + STRING))
        (ax, ay, az), (bx, by, bz) = ends
        long, made = np.hypot(bx - ax, by - ay), float(name.split("_")[1])
        rows.append([[land.kind("squares/" + name), (ax + bx) / 2, (ay + by) / 2, (az + bz) / 2, np.arctan2(by - ay, bx - ax), long / made, 1.0, 0.0]])
    return rows + [land.rows(land.kind("squares/post"), np.array(list(posts.values())), 1.0, 0.02, 0.0, (0.95, 1.0))]


def put(land, name, d, side, back, turn):
    whole = int(d)
    return land.put("squares/" + name, whole, side, back, turn, along=(d - whole) * side, sunk=0.0)


def place(land):
    return bunting(land) + [put(land, *one) for one in STALLS + TABLES + OTHERS]


def seats(land):
    """For who sits people down: x, y, z of each chair's middle on the ground, and the turn in rad for `rows` of who looks to the
    table. The seat is 0.46 m above, and the back begins 0.2 m behind the middle."""
    out = []
    for row, (name, *_) in zip(np.concatenate([put(land, *one) for one in TABLES]), TABLES):
        many, (x, y, z, turn) = {"cafe_two": 2, "cafe_three": 3}.get(name, 4), row[1:5]
        # The same chance as in `cafe` of the kit.
        rng = np.random.default_rng(2310 + many)
        for i in range(many):
            q, far = 2 * np.pi * i / many + 0.5 + rng.normal(0, 0.12), rng.uniform(0.60, 0.74)
            out.append((x + far * np.cos(q + turn), y + far * np.sin(q + turn), z, turn + q - np.pi / 2 + rng.normal(0, 0.16)))
    return np.array(out)
