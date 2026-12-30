"""Teams in the meadow beside the start straight, and the cars of those who watch.

Neither is in the track's own files. The race trucks of the group `service` stand further away from the track, 42 m and more
behind the wall.
"""
import numpy as np

KITS = ("paddock",)

# What a team brings: a shape, m along the wall and away from it, and how it is turned in degrees: at 0 its front looks to the
# track, and at 90 along it. A `*` is one of several paints.
TEAMS = {
    "a": [("ground", 0.5, 2.5, 4), ("van_*", -5.8, 3.2, 74), ("tent_*", 0.2, 2.6, -3), ("rack", 4.6, 2.9, 14), ("warmers", 4.4, -0.3, -8), ("chest_*", -1.5, 0.2, 9), ("generator", -2.9, 5.2, 170),
          ("cans", -1.2, 5.9, 40), ("estate_*", 9.2, 5.0, 24), ("cone", -7.4, -0.8, 0)],
    "b": [("ground", 1.0, 3.0, 175), ("van_*", 5.9, 4.6, 8), ("tent_*", 0.6, 3.4, 5), ("tent_*", -4.6, 4.0, 1), ("warmers", 3.4, 0.2, 30), ("rack", -5.2, 0.4, -10), ("chest_*", 1.6, 0.8, -14),
          ("chest_*", -3.2, 1.9, 6), ("scooter_*", -8.4, 1.6, 50), ("cans", 3.3, 5.5, 10), ("cones", 9.0, 0.6, 20)],
    "c": [("ground", 0.0, 2.0, 0), ("estate_*", -4.4, 3.2, -14), ("tent_*", 0.0, 3.2, -7), ("small_*", 4.6, 4.4, 163), ("rack", 3.9, -0.2, 82), ("chest_*", -1.8, 0.6, 20), ("cans", 1.9, 0.4, 70),
          ("generator", 2.9, 5.5, 200)],
    "d": [("ground", 1.0, 2.6, 8), ("van_*", -4.2, 4.4, 172), ("van_*", 6.6, 3.6, 98), ("tent_*", 0.0, 2.2, 6), ("rack", 0.4, 5.6, 184), ("warmers", 3.9, 0.1, 14), ("chest_*", 1.4, -0.2, -6),
          ("generator", -2.5, 5.7, 90), ("scooter_*", 3.2, 6.4, -70), ("barrier", -6.8, -0.6, 12), ("cones", 6.8, -0.6, 100)],
    "e": [("ground", 0.0, 3.0, 184), ("small_*", -5.2, 2.2, 52), ("tent_*", 0.0, 3.6, 2), ("van_*", 4.7, 5.6, -10), ("rack", -3.2, 0.2, 24), ("cans", 2.2, 1.1, 0), ("chest_*", 0.8, 1.4, -4), ("scooter_*", 7.6, 2.4, 28)],
}
# Along the track in m, on which side (1 is left), how far behind its wall, and which team, a little turned.
PLACES = [(4527, 14, "b", 2), (4556, 26, "e", -9), (4585, 15, "d", 4), (4613, 25, "a", -4), (4638, 13, "c", 7), (4664, 26, "b", -3), (4694, 15, "e", 9), (4722, 27, "d", -6),
          (4750, 14, "a", 3), (4781, 24, "c", -12), (21, 15, "b", 5), (55, 23, "e", 4)]
# Who only watches parks in the grass behind the stands, in rows that are none of a painter's: from, to, m behind the wall and which way.
PARKED = [(4583, 4640, 31.5, 4), (4716, 4764, 32.5, 184), (34, 84, 33.0, 2)]


def cast(land, name):
    """A shape for a name with a `*`."""
    return land.names[land.rng.choice(land.kinds("paddock/" + name[:-1]))].split("/")[1] if name.endswith("*") else name


def things(land):
    """Every thing: its shape, where it stands, how it is turned in rad."""
    out = []
    for d, back, team, turn in PLACES:
        centre, along, away = land.beside(d, 1, back)
        c, s = np.cos(np.radians(turn)), np.sin(np.radians(turn))
        for name, x, y, to in TEAMS[team]:
            x, y = x + land.rng.uniform(-0.2, 0.2), y + land.rng.uniform(-0.2, 0.2)
            to = to + turn + land.rng.uniform(-4, 4)
            out.append((cast(land, name), centre + along * (c * x - s * y) + away * (s * x + c * y), np.arctan2(along[1], along[0]) + np.radians(to)))
    for start, end, back, to in PARKED:
        at = start
        while at < end:
            foot, along, away = land.beside(at, -1, back + land.rng.uniform(-0.7, 0.7))
            name = cast(land, land.rng.choice(["small_*", "small_*", "estate_*", "estate_*", "van_*"], p=[0.3, 0.2, 0.25, 0.15, 0.1]))
            out.append((name, foot - along * (at % 1), np.arctan2(along[1], along[0]) + np.radians(to + land.rng.uniform(-7, 7))))
            # Here and there somebody has left already.
            at += land.rng.uniform(2.7, 3.9) + (land.rng.uniform() < 0.25) * land.rng.uniform(5, 12)
    return out


def clear(land):
    for d, back, *_ in PLACES:
        foot, along, away = land.beside(d, 1, back + 3)
        for x in (-6, 0, 6):
            land.keep_free(foot + along * x, 6)


def place(land):
    every = things(land)
    turn = np.array([one[2] for one in every])
    sunk = [0.0 if one[0] == "ground" else 0.015 for one in every]
    return land.rows([land.kind("paddock/" + one[0]) for one in every], [one[1] for one in every], 1.0, sunk, turn, (0.94, 1.04))
