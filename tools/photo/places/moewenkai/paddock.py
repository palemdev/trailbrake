"""Teams on the paving beside the quay, and cars in side streets, before villas and on a car park.

None of it is in the track's own files. The race trucks of the group `service` stand further away from the track, 25 m and more
behind the wall.
"""
import numpy as np

KITS = ("paddock",)

# What a team brings: a shape, m along the wall and away from it, and how it is turned in degrees: at 0 its front looks to the
# track, and at 90 along it. A `*` is one of several paints.
TEAMS = {
    "a": [("van_*", -5.4, 3.0, 97), ("tent_*", 0.4, 2.4, 2), ("rack", 4.6, 1.6, 88), ("warmers", 2.6, -0.9, 12), ("chest_*", -1.3, 0.1, -7), ("generator", 3.0, 5.0, 184), ("cans", 4.6, 5.0, 30),
          ("scooter_*", -1.0, 5.2, 80)],
    "b": [("tent_*", -2.4, 3.0, -3), ("tent_*", 2.5, 2.7, 1), ("van_*", 7.4, 4.4, 171), ("rack", -6.4, 2.2, -8), ("chest_*", 0.2, 0.6, 4), ("warmers", 4.6, -0.2, -20), ("cones", 7.4, -0.4, 10),
          ("estate_*", -9.4, 4.2, 8)],
    "c": [("estate_*", 5.4, 2.6, 80), ("tent_*", 0.0, 3.0, 5), ("rack", -3.5, 4.6, 170), ("chest_*", 1.5, 0.9, 12), ("chest_*", -3.2, 1.4, -15), ("cans", -1.7, 0.7, 60), ("barrier", 6.4, -0.6, -6)],
    "d": [("van_*", -3.4, 4.7, 88), ("van_*", 4.6, 5.0, 93), ("tent_*", 0.6, 1.4, -2), ("rack", 4.8, 1.4, 6), ("warmers", -3.5, 0.6, -14), ("generator", -5.6, 1.6, 100), ("scooter_*", 7.9, 1.9, -35)],
}
# Along the track in m, how far behind the right wall, which team, and how it is turned.
PLACES = [(3137, 9.0, "c", 4), (3178, 10.5, "a", -3), (3222, 8.5, "b", 2), (3263, 11.0, "d", -4), (3301, 8.0, "c", -7), (3342, 10.0, "b", -2), (3383, 9.0, "a", 5), (3424, 10.5, "c", 3),
          (3463, 8.0, "d", 2), (16, 10.0, "a", -4), (60, 9.0, "b", 4)]
# Cars that stand in side streets, before villas and on a car park: along the track, side, m behind the wall, which way, and what.
# Streets climb with the hill, so a car there stands across it, where its wheels all touch the ground.
PARKED = [
    # The mouth of the first lane, and the lane itself
    (295.8, -1, 10.0, 183, "small"), (306.4, -1, 11.0, 2, "estate"), (297.7, -1, 30.0, 180, "small"), (297.8, -1, 36.5, 182, "estate"),
    (475.6, -1, 8.5, 1, "estate"), (477.0, -1, 25.0, 181, "small"), (477.1, -1, 30.6, 179, "van"),
    (534.6, 1, 9.0, 178, "small"), (549.0, 1, 9.5, 3, "van"), (538.0, 1, 26.0, 181, "estate"), (537.9, 1, 32.5, 180, "small"),
    # Before the cathedral
    (1118.0, -1, 22.0, 184, "estate"), (1121.0, -1, 22.6, 178, "small"), (1124.1, -1, 21.8, 181, "small"), (1130.0, -1, 22.3, 2, "van"),
    # Between the cottages, and beside the old warehouses
    (1859.0, -1, 25.0, 88, "small"), (1866.0, -1, 25.3, 92, "estate"),
    (2066.8, -1, 11.0, 181, "estate"), (2069.8, -1, 11.6, 177, "van"), (2075.4, -1, 11.2, 4, "small"),
    # Guests of the villas
    (2968.5, -1, 15.0, 182, "estate"), (2971.8, -1, 15.6, 5, "small"), (3002.4, -1, 14.6, 178, "small"), (3006.0, -1, 15.0, 183, "estate"), (3037.4, -1, 14.0, 2, "estate"), (3040.4, -1, 14.8, 176, "small"),
    # Where one parks for the promenade
    (3070.6, -1, 13.2, 183, "small"), (3073.6, -1, 13.8, 180, "estate"), (3076.4, -1, 13.0, 3, "small"), (3082.4, -1, 13.6, 178, "van"), (3085.5, -1, 13.1, 185, "estate"), (3088.4, -1, 13.9, 181, "small"),
    (3096.8, -1, 13.0, 1, "estate"), (3099.6, -1, 13.5, 179, "small"),
    (2077.6, -1, 8.0, 60, "scooter"), (3092.0, -1, 12.2, 170, "scooter"), (3093.0, -1, 12.3, 176, "scooter"),
]


def cast(land, name):
    """A shape for a name with a `*`."""
    return land.names[land.rng.choice(land.kinds("paddock/" + name[:-1]))].split("/")[1] if name.endswith("*") else name


def things(land):
    """Every thing: its shape, where it stands, how it is turned in rad."""
    out = []
    for d, back, team, turn in PLACES:
        centre, along, away = land.beside(d, -1, back)
        c, s = np.cos(np.radians(turn)), np.sin(np.radians(turn))
        for name, x, y, to in TEAMS[team]:
            x, y = x + land.rng.uniform(-0.2, 0.2), y + land.rng.uniform(-0.2, 0.2)
            to = to + turn + land.rng.uniform(-4, 4)
            out.append((cast(land, name), centre + along * (c * x - s * y) + away * (s * x + c * y), np.arctan2(along[1], along[0]) + np.radians(to)))
    for d, side, back, to, name in PARKED:
        foot, along, away = land.beside(d, side, back)
        # Between two whole m of the track, too, or cars would stand in steps.
        out.append((cast(land, name + "_*"), foot + along * side * (d % 1), np.arctan2(along[1], along[0]) + np.radians(to)))
    return out


def clear(land):
    for d, side, back, *_ in PARKED:
        land.keep_free(land.beside(d, side, back)[0], 4)


def place(land):
    every = things(land)
    turn = np.array([one[2] for one in every])
    return land.rows([land.kind("paddock/" + one[0]) for one in every], [one[1] for one in every], 1.0, 0.02, turn, (0.94, 1.04))
