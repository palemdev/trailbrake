"""People at the Möwenkai: the crowd in the stand at the quay, marshals and photographers at the corners, and who lives there or visits."""
import numpy as np

from kits.people import at_tables, hides, in_stand, on_benches, one_by_one, settled, strollers, watchers
from kits.stands import Track, bridge_feet
from lib.boards import views
from places.moewenkai import squares, street

KITS = ("people", "squares")  # `squares` tells where chairs and stalls are
PASSERS = ("passer_dress", "passer_pockets", "passer_pack", "passer_lady", "passer_talks", "stands_cap", "stands_cup", "stands_old", "stands_shades", "stands_phone")
WATCHERS = PASSERS + ("stands_rail",)
# At the outside of each corner, two together. The town has no posts for them.
MARSHALS = [(190, 1), (735, -1), (905, 1), (1035, 1), (1215, -1), (1482, 1), (1732, -1), (1832, -1), (2240, 1), (2364, -1), (2437, 1), (2548, -1), (2682, 1), (3010, 1)]
PHOTOGRAPHERS = [("photographer_lens", 199, 1, 0.9, -25), ("photographer_waits", 201, 1, 1.0, -10), ("photographer_lens", 916, 1, 0.9, -25), ("photographer_lens", 1492, 1, 0.9, -25), ("photographer_waits", 1742, -1, 0.9, 15),
                 ("photographer_lens", 2250, 1, 0.9, -25), ("photographer_lens", 2374, -1, 0.9, 25), ("photographer_lens", 2696, 1, 1.0, -25), ("photographer_waits", 2698, 1, 1.0, 0), ("photographer_lens", 3030, 1, 0.9, -20)]
TEAMS = [("mechanic_hips", 3352, -1, 1.0, 12), ("mechanic_crossed", 3353, -1, 1.1, -8), ("mechanic_waits", 3364, -1, 1.0, -25), ("mechanic_crossed", 3378, -1, 1.0, 15), ("mechanic_hips", 3379, -1, 1.2, -15)]
# From, to, side, m behind the wall from and to, m from one group to the next. Who would hide a braking
# board moves on, see `settled`.
STROLLERS = [(225, 640, 1, 0.8, 3.4, 11), (225, 495, -1, 0.8, 3.4, 13), (690, 870, -1, 0.8, 3.2, 16), (935, 985, 1, 0.8, 3.6, 12), (940, 1010, -1, 0.8, 3.4, 11), (1090, 1170, 1, 0.8, 3.8, 9),
             (1180, 1290, 1, 0.8, 3.8, 9), (1265, 1445, -1, 0.8, 3.4, 9), (1296, 1318, -1, 5.0, 24.0, 2.5), (1515, 1690, -1, 0.7, 2.9, 14), (1515, 1540, 1, 0.8, 3.2, 12), (1765, 1850, 1, 0.8, 3.4, 13),
             (1870, 2205, -1, 0.8, 3.8, 14), (2742, 2792, 1, 0.8, 4.2, 9), (2742, 2945, -1, 0.7, 2.9, 10), (3275, 3445, 1, 2.0, 9.0, 9)]


# How far from the middle of these things one has to stand, in m, by how their names begin. For all others it is 0.95. The cloth
# of a parasol is 1.45 m wide to each side, and its edge as high as a head.
ROOM = {"stall": 2.05, "cafe_canvas": 1.85, "cafe_brick": 1.85, "cafe_sage": 1.85, "cafe": 1.35, "fountain": 3.7, "statue": 1.7, "column": 1.1, "crates": 1.2, "board": 0.6, "bench": 1.25, "rack": 2.0, "bridge": 2.7, "truck": 3.9}


def benches(land, every):
    """Those of the street's furniture, wherever it stands: by the sea, the quay and the market one likes to sit most, where they are
    turned away from the road, and at the front of a house least."""
    out = []
    for i, (d, side, back, turn, name) in enumerate(every):
        if name.startswith("bench"):
            at, along, _ = street.at(land, d, side, back)
            has_back = name != "bench_quay"
            likes = 0.35 if i >= len(street.FREE) else 2.0 if abs(turn) > 90 else 1.0
            out.append((at, np.arctan2(along[1], along[0]) + np.radians(turn), 0.9 if has_back else 1.2, 0.45 if has_back else 0.46, likes, has_back))
    return out


def place(land):
    crowd = in_stand(land, "promenade", 3123.9, 140, 1, 14)
    kinds = ("marshal_bottle", "marshal_radio", "marshal_waits")
    marshals = [(kinds[(i + one) % 3], d + 1.0 * one, side, 0.9 + 0.2 * one, (-18, 14)[one]) for i, (d, side) in enumerate(MARSHALS) for one in (0, 1)]
    some = watchers(land, WATCHERS, [(1062, 1090, 1, 0.9, 3.0, 9), (2405, 2430, 1, 0.9, 3.5, 8), (3084, 3118, 1, 1.0, 5.0, 18), (218, 238, 1, 0.8, 3.0, 8), (1512, 1528, 1, 0.8, 3.0, 6)])
    every = street.things(land)
    things = [(street.at(land, *one[:3])[0], one[4]) for one in every]
    on_squares = squares.STALLS + squares.TABLES + squares.OTHERS
    where = np.concatenate([squares.put(land, *one) for one in on_squares])
    things += [(row[1:3], one[0]) for row, one in zip(where, on_squares)]
    # The towers of the footbridge, and the truck that waits beside the promenade, as in service.py
    things += [(foot[:2], "bridge") for one in land.scene["bridges"] for foot in bridge_feet(Track(land), one["at"])] + [(land.beside(3096, 1, 6)[0], "truck")]
    room = [next((far for begin, far in ROOM.items() if name.startswith(begin)), 0.95) for _, name in things]
    places, lines = [xy for xy, _ in things], views(land)
    walkers = land.fitting(np.concatenate([some, strollers(land, PASSERS, STROLLERS)]))
    fixed = np.concatenate(one_by_one(land, marshals + PHOTOGRAPHERS + TEAMS))
    fixed = settled(land, fixed, lines, places, room)
    walkers = settled(land, walkers, lines, places, room, [fixed])
    tables = [xy for xy, name in things if name.startswith("cafe")]
    # Who sells stands behind the stall, and looks over it.
    stalls = where[: len(squares.STALLS)]
    sells = land.rng.permutation(len(stalls))[:6]
    sellers = np.concatenate([land.rows(land.kind(f"people/{name}"), [stalls[i, 1:3] + 1.5 * np.array((-np.sin(stalls[i, 4]), np.cos(stalls[i, 4])))], sunk=0.01, turn=stalls[i, 4] + land.rng.normal(0, 0.2), bright=(0.95, 1.05))
                              for i, name in zip(sells, ("stands_rail", "passer_talks", "stands_old", "passer_pockets", "stands_cup", "passer_lady"))])
    # Nobody sits before a board either.
    seen = lambda xy: not hides(lines, [(*xy, land.height(np.asarray(xy))[0])], 1.4, 0.8)[0]
    free, chairs = [one for one in benches(land, every) if seen(one[0])], squares.seats(land)
    chairs = chairs[[seen(one[:2]) for one in chairs]]
    return [crowd, fixed, walkers, sellers[~hides(lines, sellers[:, 1:4])], on_benches(land, free, 1 / 3), at_tables(land, tables, chairs, 1 / 3)]
