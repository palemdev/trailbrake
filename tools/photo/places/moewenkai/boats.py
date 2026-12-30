"""Boats at the quay, at a jetty and out at sea. All float: z 0 is the water.

Two-masted ships and cutters take the places of all of the track's own ones. The freighters stay its own.
"""
import numpy as np

KITS = ("boats",)
STANDS_IN = {"boats/schooner*": "boats", "boats/cutter*": "boats"}

SHIPS, CUTTERS = "acba", "abcb"  # one after the other, as the scene has them
# More at the quay: a shape, x, y, which way its bow looks in degrees, and its size. The quay's edge is at y -38.
MORE = [("tug", 84.0, -42.4, 180, 1.0), ("pilot", 14.0, -41.0, 0, 1.0), ("rowing_a", -158.2, -40.4, 176, 1.0), ("rowing_b", -167.0, -44.5, 97, 1.0), ("rowing_b", 69.0, -39.5, 5, 1.0),
        ("inflatable", 26.0, -39.9, 183, 1.0)]
# The jetty goes out from the quay at this x, and yachts lie on both sides of it with their bows to it: y, side, shape, size.
JETTY = 44.0
YACHTS = [(-47.6, 1, "b", 0.92), (-47.4, -1, "a", 0.96), (-52.0, 1, "a", 1.0), (-51.9, -1, "b", 1.04), (-56.9, -1, "a", 0.88), (-61.3, 1, "b", 1.0), (-61.6, -1, "a", 1.06), (-66.0, 1, "a", 0.94)]
AT_JETTY = [("inflatable", JETTY + 1.95, -57.0, -88, 1.0), ("rowing_a", JETTY + 2.1, -43.9, 93, 0.95), ("rowing_b", JETTY - 2.0, -66.4, 88, 1.0)]
# Out at sea: x, y, which way, the sail, and size. The wind is the same for all. From the promenade most are seen from their sides,
# to the left of the pier and behind the huts.
SAILS = [(627, 6, 158, "a", 1.15), (595, -127, 150, "b", 1.2), (520, -199, 140, "a", 1.2), (663, -105, 165, "b", 1.0), (582, -318, 145, "a", 1.2), (480, -350, 135, "b", 1.2), (780, -60, 140, "a", 1.1),
         (850, -230, 122, "b", 1.2), (905, 70, 108, "a", 1.15), (980, 190, 124, "b", 1.1), (330, -260, 130, "a", 1.2), (120, -300, 115, "a", 1.1), (-60, -240, 142, "b", 1.0), (-250, -330, 126, "a", 1.15)]
# The quay's own bollards, which lines go to: one each 24 m of x, half a stone behind the edge
BOLLARD, EACH, EDGE = 12.0, 24.0, -37.55
# Where a line ends: along the ship, across it, how high. A little inside the hull, so that it goes through the side.
CLEATS = {"schooner": [(10.4, 0.8, 2.85), (-11.2, 1.6, 2.65)], "tug": [(8.0, 1.3, 2.9), (-8.0, 1.8, 1.6)], "pilot": [(5.2, 0.6, 1.7), (-5.6, 1.4, 1.2)]}

# How long the shapes of lines are, and how much they rise on the way from the bollard.
LINES = {"line_down": (5, -0.7), "line_level": (5, 0.0), "line_up": (5, 0.7), "long_level": (12, 0.0), "long_up": (12, 0.9)}


def row(land, name, x, y, z=0.0, turn=0.0, size=1.0):
    return [land.kind("boats/" + name), x, y, z, np.radians(turn), size, land.rng.uniform(0.96, 1.04), 0]


def line(land, a, b):
    """From a bollard to a ship, with the shape that needs the least stretching."""
    way = np.subtract(b, a)
    long = np.hypot(*way[:2])
    name, (own, rise) = min(LINES.items(), key=lambda one: abs(np.log(long / one[1][0])) + 0.5 * abs(one[1][1] * long / one[1][0] - way[2]))
    # What the shape doesn't rise is shared between both ends.
    off = (way[2] - rise * long / own) / 2
    return row(land, name, a[0], a[1], a[2] + off, np.degrees(np.arctan2(way[1], way[0])), long / own)


def moored(land, name, x, y, turn, size):
    """The lines of a ship that lies along the quay, from its bow and its stern to the bollards that suit best."""
    out = []
    cos, sin = np.cos(np.radians(turn)), np.sin(np.radians(turn))
    for i, (ahead, across, high) in enumerate(CLEATS[name.split("_")[0]]):
        # The side that looks to the quay, which is where y grows.
        across *= np.sign(cos)
        at = np.array([x + size * (ahead * cos - across * sin), y + size * (ahead * sin + across * cos), size * high])
        way = np.sign(at[0] - x)
        posts = BOLLARD + EACH * np.arange(-20, 20)
        # The nearest, and rather ahead of the bow or behind the stern than beside the ship.
        there = posts[np.abs(posts - at[0] - way * 2).argmin()]
        top = land.height([[there, EDGE - 0.6]])[0] + 0.16 + 0.20
        out.append(line(land, (there, EDGE, top), at))
    return out


def place(land):
    out = []
    near = small = 0
    for one in land.old("boats"):
        x, y, z = one.foot
        turn, long = np.degrees(one.turn), max(one["size"])
        # Its size is how long the old one is: the hulls of the ships 25 m, and the boats 9.2 m.
        if long < 15:
            if x > 300:
                # Where the track's own one lies, the sand of the beach comes out of the water now. This is 16 m further out.
                x, y = x + 16 * np.cos(np.radians(-42)), y + 16 * np.sin(np.radians(-42))
            out.append(row(land, "cutter_" + CUTTERS[small % 4], x, y, z, turn, long / 9.2))
            small += 1
        elif np.hypot(x, y) > 300:
            out.append(row(land, "schooner_sails", x, y, z, turn, long / 25.0))
        else:
            out.append(row(land, "schooner_" + SHIPS[near % 4], x, y, z, turn, long / 25.0))
            out += moored(land, "schooner", x, y, turn, long / 25.0)
            near += 1
    for name, x, y, turn, size in MORE + AT_JETTY:
        out.append(row(land, name, x, y, 0, turn, size))
        if name in CLEATS:
            out += moored(land, name, x, y, turn, size)
    out.append(row(land, "gangway", JETTY, -38.0, land.height([[JETTY, -37.0]])[0] + 0.16 - 1.70, -90))
    for y in (-49.6, -61.6):
        out.append(row(land, "jetty", JETTY, y, 0, -90))
    for y, side, name, size in YACHTS:
        out.append(row(land, "yacht_" + name, JETTY + side * (1.45 + 5.15 * size), y, 0, (180 if side > 0 else 0) + land.rng.uniform(-2, 2), size))
    for x, y, turn, name, size in SAILS:
        out.append(row(land, "yacht_sails_" + name, x, y, 0, turn, size))
    return [np.array(out)]
