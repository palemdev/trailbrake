"""People at the Rabenkamm: the crowd in the game's three stands, marshals at its posts, photographers at the corners, and some who watch."""
import numpy as np

from kits.people import at_posts, in_stand, one_by_one, settled, watchers
from lib.boards import views

KITS = ("people",)
WATCHERS = ("stands_cap", "stands_cup", "stands_phone", "stands_old", "stands_shades", "stands_rail", "passer_pockets", "passer_pack", "passer_talks", "passer_lady", "passer_dress")
# Behind the walls where a car leaves a corner, never where a driver looks for the braking boards.
PHOTOGRAPHERS = [("photographer_lens", 300, -1, 1.1, 30), ("photographer_waits", 302, -1, 1.5, 10), ("photographer_lens", 1268, -1, 1.2, 25), ("photographer_lens", 1272, -1, 1.1, 35),
                 ("photographer_waits", 2215, 1, 1.2, -20), ("photographer_lens", 2660, -1, 1.1, 20), ("photographer_lens", 3610, 1, 1.2, -25), ("photographer_waits", 3613, 1, 1.3, -10),
                 ("photographer_lens", 4120, -1, 1.1, 25), ("photographer_lens", 1010, 1, 1.2, -20)]
# Teams at the wall of the start straight, across from the stand.
TEAMS = [("mechanic_hips", 4640, 1, 1.0, 12), ("mechanic_crossed", 4641, 1, 1.1, -8), ("mechanic_waits", 4652, 1, 1.0, -25), ("mechanic_crossed", 4666, 1, 1.0, 15), ("mechanic_hips", 4667, 1, 1.3, -15), ("mechanic_waits", 4684, 1, 1.0, 5)]


def place(land):
    # Two stands at the start line, 5.5 m apart, as the game has them.
    crowd = [in_stand(land, "start", 4464.7, 328, -1, 21), in_stand(land, "start", 0, 112, -1, 21), in_stand(land, "talsohle", 2124.5, 161.3, -1, 22), in_stand(land, "kessel", 3889.6, 101.4, 1, 38)]
    # From, to, side, m behind the wall, and how many.
    some = watchers(land, WATCHERS, [(126, 188, -1, 1.0, 5.0, 26), (1215, 1262, -1, 1.2, 5.0, 16), (1276, 1390, -1, 1.2, 6.0, 26), (930, 1080, 1, 1.2, 5.0, 14), (2622, 2720, -1, 1.2, 5.0, 16), (4060, 4115, -1, 1.2, 5.0, 12)])
    posts, lines = at_posts(land, ("marshal_bottle", "marshal_radio", "marshal_waits")), views(land)
    # Those at the posts stand where the track has its own marshals.
    fixed = settled(land, np.concatenate(one_by_one(land, PHOTOGRAPHERS + TEAMS)), lines, others=[*posts, some])
    return crowd + posts + [fixed, settled(land, land.fitting(some), lines, others=[*posts, fixed])]
