"""The branch line inside the lap: a small terminus below Buckel, 30 arches over the valley, and a tunnel into the ridge of Kamm.

It is straight and level, and nowhere nearer to a wall than about 60 m. A place on it is so many m from `BEGIN`.
"""
import numpy as np

KITS = ("viaduct",)

BEGIN, WAY = np.array((-300.0, 590.0)), np.array((780.0, 90.0)) / np.hypot(780, 90)
HIGH = 8.5  # of the rails
# As in kits/viaduct.py: how far the rails are above the springing of the arches, from pier to pier, a solid end, a piece of embankment.
RAIL, BAY, END, DAM = 6.95, 13.0, 9.0, 10.0
STOP, FIRST, ARCHES = 59.0, 128.0, 30  # group 11's stream goes through the middle of an arch
LAST = FIRST + BAY * ARCHES
PORTAL = LAST + END + 9 * DAM
CAR = 236.0  # where the railcar is
TURN = np.arctan2(WAY[1], WAY[0])


def at(s, left=0.0):
    return BEGIN + WAY * s + np.array((-WAY[1], WAY[0])) * left


def clear(land):
    for s in np.arange(STOP - 8, PORTAL + 90, 6):
        on_arches = FIRST < s < LAST
        land.keep_free(at(s), 7 if on_arches else 34 if s > PORTAL else 19)


def place(land):
    rows = []

    def put(name, s, left=0.0, z=HIGH, turn=0.0, bright=(0.97, 1.03)):
        rows.append((land.kind("viaduct/" + name), *at(s, left), z, TURN + np.radians(turn), 1.0, land.rng.uniform(*bright), 0.0))

    spring = HIGH - RAIL
    tall = sorted(int(name[-2:]) for name in land.names if name.startswith("viaduct/pier_"))
    for i in range(ARCHES):
        put("arch_" + "abc"[(i * 2 + i // 3) % 3], FIRST + BAY * (i + 0.5), z=spring, turn=180 * (i // 2 % 2), bright=(0.93, 1.07))
    for i in range(1, ARCHES):
        s = FIRST + BAY * i
        # The lowest land below its corners. The foot goes on 1.5 m below the shape's 0.
        low = land.height([at(s + a, b) for a in (-1.8, 1.8) for b in (-3.2, 3.2)]).min()
        high = next((one for one in tall if one >= spring - low - 1.0), tall[-1])
        put(f"pier_{high:02}", s, z=spring - high, turn=180 * (i % 2), bright=(0.93, 1.07))
    put("abutment", FIRST, turn=180)
    put("abutment", LAST)
    for i in range(6):
        put("dam_" + "ab"[i % 2], FIRST - END - DAM * (i + 0.5))
    for i in range(9):
        put("dam_" + "ab"[i % 2], LAST + END + DAM * (i + 0.5))
    put("portal", PORTAL)
    put("hill", PORTAL)
    put("railcar", CAR)
    put("stop", STOP + 1.5)
    # The platform is on the left, towards the valley's far side, and the signal box across from it.
    put("halt", STOP + 21, 0)
    put("signal_box", STOP + 42, -5.4, turn=180)
    put("signal", FIRST - END - 3, -2.75)
    put("signal", LAST + END + 6, 2.75, turn=180)
    for s in np.concatenate([np.arange(STOP + 4, FIRST - 12, 32), np.arange(LAST + 24, PORTAL - 4, 32)]):
        put("pole", s, 3.4 if s > LAST else -3.6, HIGH - 0.75)
    return np.array(rows)
