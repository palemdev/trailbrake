"""Fishermen's things along the harbour's quay, on the left of the track: thick where boats lie, and little between.

All places are those of the map in m, as in the [landmarks] of moewenkai.scene. There the quay's edge goes straight along x at
y = -38, with the sea below it, and the track along y = 0. A driver sees over the wall only what is higher than about 1 m.
"""
import numpy as np

KITS = ("quay",)
EDGE = -38.0
COPING = 0.16  # The edge's stone is so much higher than the ground, and 90 cm wide.
HEAD, LAMP, BOARD = 0.525, 4.88, 1.83  # How high a gull stands on a bollard, a lamp and the lifebuoy's roof

# The track's own bollards stand at 12 m and each 24 m from there. Those with a rope have a boat beside them.
BOLLARDS = range(-252, 444, 24)
MOORED = (-204, -180, -156, -132, -108, -84, -60, -36, -12, 84, 228)
# A shape, x, m from the edge, and how it is turned in degrees: at 0 its front looks to the track.
THINGS = [
    # Where the small boats lie
    ("landing_b", -166.0, 3.6, 4), ("poles", -173.5, 3.0, 8), ("handcart", -159.2, 5.6, 28), ("net_green", -180.4, 3.4, 65), ("coil", -177.2, 2.0, 0),
    ("net_drying", -186.0, 6.0, -5), ("floats", -191.5, 2.8, 20),
    # Between the sailing ships
    ("landing_c", -119.5, 3.4, -3), ("crates", -114.0, 6.6, 6), ("coil_thick", -124.8, 2.2, 0),
    ("landing_a", -77.0, 3.5, 5), ("net_drying", -83.6, 7.2, 7), ("handcart", -71.6, 5.4, -152), ("net_orange", -88.0, 3.0, 40), ("coil", -73.0, 1.9, 90),
    ("landing_b", -33.0, 3.5, 182), ("crates", -27.4, 5.4, 94), ("floats", -40.5, 2.8, -30), ("coil_thick", -30.0, 2.0, 50),
    # Buoys ashore, before the containers
    ("mark_yellow", 14.5, 6.2, 20), ("mark_green", 18.2, 5.4, -40), ("mark_yellow", 21.0, 7.8, 75), ("coil_thick", 16.4, 3.4, 20), ("floats", 23.4, 4.4, 0),
    # Beyond the freighter, and where the promenade ends
    ("landing_a", 221.0, 3.6, -4), ("net_green", 214.6, 3.6, 10), ("poles", 226.6, 3.2, -6), ("coil", 217.2, 2.0, 0),
    ("landing_c", 384.0, 3.6, 4), ("handcart", 390.4, 5.2, 160), ("mark_green", 378.0, 5.6, 10),
]
LIFEBUOYS = (396, 306, 208, 98, 4, -94, -152)
# Gulls: which one, x, m from the edge, how high it stands above the ground, how it is turned
GULLS = [
    ("gull_stands", -168.4, 6.4, 0, 30), ("gull_looks", -169.3, 7.1, 0, 200), ("gull_stands", -164.0, 6.9, 0, 110), ("gull_looks", -122.0, 6.0, 0, 60), ("gull_stands", -121.0, 6.6, 0, 250),
    ("gull_stands", -78.6, 6.3, 0, 330), ("gull_looks", -75.2, 6.6, 0, 140), ("gull_sits", -80.6, 8.6, 0, 80), ("gull_stands", 222.6, 6.4, 0, 20), ("gull_looks", 219.0, 6.9, 0, 260),
    ("gull_stands", -156, 0.45, COPING + HEAD, 100), ("gull_sits", -108, 0.45, COPING + HEAD, 15), ("gull_looks", -60, 0.45, COPING + HEAD, 170), ("gull_stands", 12, 0.45, COPING + HEAD, 60),
    ("gull_sits", 36, 0.45, COPING + HEAD, 200), ("gull_stands", 252, 0.45, COPING + HEAD, 120), ("gull_sits", 348, 0.45, COPING + HEAD, 340),
]
# The lamps along the wall, 2.7 m behind it, by the m of the track: they are at 3300 m and each 40 m from there.
ON_LAMPS = [("gull_stands", 3340, 60), ("gull_looks", 3500, 200), ("gull_sits", 3580, 300)]
# On the wind over the harbour, still, so only a few, and far from the track: x, y, height, heading, size
IN_THE_AIR = [("gull_glides", -118, -74, 17, 60, 1.0), ("gull_banks", -131, -88, 21, 95, 1.0), ("gull_glides", -205, -96, 26, 140, 1.05), ("gull_banks", -238, -70, 19, 210, 1.0), ("gull_glides", 52, -82, 23, 300, 1.0), ("gull_banks", 240, -90, 24, 30, 1.0)]


def rows(land, name, x, y, turn, up=0.0, sunk=0.02, reach=0.0):
    row = land.rows(land.kind("quay/" + name), [(x, y)], 1.0, sunk, np.pi + np.radians(turn), (0.95, 1.05), reach)
    row[:, 3] += up
    return row


def place(land):
    out = [rows(land, "bollard_moored" if x in MOORED else "bollard", x, EDGE + 0.45, 0, COPING, 0.0) for x in BOLLARDS]
    out += [rows(land, name, x, EDGE + back, turn, reach=0.5) for name, x, back, turn in THINGS]
    out += [rows(land, "lifebuoy", x, EDGE + 2.0, 0) for x in LIFEBUOYS]
    out += [rows(land, name, x, EDGE + back, turn, up, 0.0) for name, x, back, up, turn in GULLS]
    for name, d, turn in ON_LAMPS:
        foot = land.beside(d % land.length, 1, 2.7)[0]
        out.append(rows(land, name, *foot, turn, LAMP, 0.0))
    for name, x, y, up, turn, size in IN_THE_AIR:
        row = rows(land, name, x, y, turn)
        row[:, 3], row[:, 5] = up, size
        out.append(row)
    return out
