"""The vineyard's walls behind the rails from 452 to 905 m, with steps, a hut above Rebstock, and what the pickers left there."""
import numpy as np
from scipy.ndimage import gaussian_filter1d

KITS = ("vineyard",)
LONG, PATH = 5.0, 0.98  # as in kits/vineyard.py
OFTEN = {"a": 0.29, "b": 0.27, "c": 0.24, "d": 0.14, "e": 0.06}
BACK = 2.5  # m from the rail to a wall's face, which leaves 1.5 m of verge before it and the vines' first posts behind its path

# Walls: from and to in m along the track, and the side. Each ends in stones. Where there are steps, and where a name is let in.
WALLS = [(452, 874, 1, (520, 648, 765), ((556, 0), (730, 2))), (492, 594, -1, (548,), ((520, 3),)), (606, 898, -1, (712, 846), ((655, 1), (790, 2)))]
# Names on stones that stand above a wall: which one, where, side, how far behind the rail.
STONES = [(0, 484, 1, 3.75), (1, 622, -1, 3.75), (3, 836, 1, 3.75)]
HUT = (676, -1, 10.6)  # the edge of its terrace


def line(land, a, b, side, back):
    """The middle of a wall's foot each metre, with its height. Rails that jump to another distance do so in a bend here."""
    foot = np.array([land.beside(d, side, back)[0] for d in range(a, b + 1)])
    # What it is smoothed by mustn't bring it nearer to the rail.
    foot = gaussian_filter1d(foot, 2.5, axis=0)
    return np.column_stack([foot, gaussian_filter1d(land.height(foot), 2.5)])


def pieces(points):
    """Its corners, each LONG from the last one as seen from above."""
    out, at = [points[0]], 0
    while True:
        far = np.hypot(*(points[at:, :2] - out[-1][:2]).T)
        beyond = np.flatnonzero(far >= LONG)
        if not len(beyond):
            return np.array(out)
        i = at + beyond[0]
        a, b = points[i - 1], points[i]
        p, way = a[:2] - out[-1][:2], b[:2] - a[:2]
        q, r = way @ way, p @ way
        share = (-r + np.sqrt(max(r * r - q * (p @ p - LONG**2), 0))) / q
        out.append(a + (b - a) * np.clip(share, 0, 1))
        at = i - 1


def nearest(slopes, slope):
    return min(slopes, key=lambda one: abs(one - slope))


def walls(land):
    """The rows of all walls, and where steps come out on top: a place and the way into the slope."""
    made = {}
    for i in land.kinds("vineyard/wall_"):
        kind, slope = land.names[i].split("wall_")[1].rsplit("_", 1)
        made.setdefault(kind, {})[int(slope)] = i
    slabs = lambda number: {int(land.names[i].rsplit("_", 1)[1]): i for i in land.kinds(f"vineyard/slab_{number}_")}
    rows, tops = [], []
    row = lambda kind, xy, z, turn: rows.append((kind, *xy, z, turn, 1.0, land.rng.uniform(0.96, 1.04), 0))
    for a, b, side, steps, names in WALLS:
        points = line(land, a, b, side, BACK)
        # A piece's x goes along the track on the left, and against it on the right.
        corners = pieces(points if side > 0 else points[::-1])
        middles = (corners[1:] + corners[:-1]) / 2
        near = lambda d: int(np.hypot(*(middles[:, :2] - land.beside(d, side, BACK)[0]).T).argmin())
        special = {near(d): "steps" for d in steps} | {0: "end_down", len(middles) - 1: "end_up"}
        named = {near(d): number for d, number in names}
        before = []
        for i, (one, two, middle) in enumerate(zip(corners[:-1], corners[1:], middles)):
            way = two - one
            turn, slope = np.arctan2(way[1], way[0]), 100 * way[2] / LONG
            kind = special.get(i) or ("c" if i in named else None)
            if kind is None:
                # Not the same twice in a row, and of those that fit this slope rather one that wasn't there lately.
                fit = [one for one in "abcde" if one != before[-1] and abs(nearest(made[one], slope) - slope) <= 1.7] or ["a" if before[-1] != "a" else "b"]
                share = np.array([OFTEN[one] * (0.25 if one in before else 1) for one in fit])
                kind = str(land.rng.choice(fit, p=share / share.sum()))
            before = [*before[-1:], kind]
            row(made[kind][nearest(made[kind], slope)], middle[:2], middle[2], turn)
            back = np.array([-np.sin(turn), np.cos(turn)])
            if i in named:
                own = slabs(named[i])
                row(own[nearest(own, slope)], middle[:2] + 0.035 * back, middle[2] + 0.86, turn)
            if kind == "steps":
                tops.append((middle[:2] + 2.3 * back, back))
    return np.array(rows), tops


def stairs(land, tops, count=6):
    """From each of the steps on up, in the middle of the lane between the two nearest rows of vines."""
    out, vines = [], [feet for feet in land.vine_rows() if len(feet) > 14]
    for top, back in tops:
        near = sorted(vines, key=lambda feet: np.hypot(*(feet[:3, :2].mean(0) - top)))[:2]
        way = near[0][-1, :2] - near[0][0, :2]
        way /= np.hypot(*way)
        across = np.array([way[1], -way[0]])
        # Only where there is a lane, and not where a field ends.
        middle = np.mean([(feet[0, :2] - top) @ across for feet in near])
        if abs(abs((near[0][0, :2] - near[1][0, :2]) @ across) - 2.4) > 0.2 or abs(middle) > 2.5:
            continue
        start = top + across * middle
        turn = np.arctan2(way[1], way[0]) - np.pi / 2
        for i in range(count):
            foot = start + way * 3.0 * i
            z = (land.height([foot + way * 0.2])[0] + land.height([foot + way * 2.8])[0]) / 2 - 0.60
            out.append((land.kind("vineyard/stairs"), *foot, z, turn, 1.0, land.rng.uniform(0.95, 1.05), 0))
    return np.array(out).reshape(-1, 8)


def hut(land):
    """The hut on its terrace, with crates and the cart: all stand on its level ground."""
    foot, way, away = land.beside(*HUT)
    turn = np.arctan2(way[1], way[0])
    level = land.height([foot])[0] + 1.35
    return np.array([(land.kind("vineyard/" + name), *(foot + way * x + away * y), level + up, turn + np.radians(more), 1.0, 1.0, 0)
                     for name, x, y, up, more in (("hut", 0, 0, 0, 0), ("crates_a", -3.4, 2.35, 0, 4), ("crates_b", 3.6, 1.5, 0, -12), ("cart", -3.6, 0.95, 0.0, 172))])


def clear(land):
    foot, way, away = land.beside(*HUT)
    for x in (-4, 0, 4):
        for y in (0.5, 4, 7):
            land.keep_free(foot + way * x + away * y, 3.0)
    # The tractor and its crates.
    for d in (887.5, 893):
        land.keep_free(land.beside(d, 1, 5.5)[0], 2.5)


def place(land):
    rows, tops = walls(land)
    out = [rows, stairs(land, tops), hut(land)]
    for number, d, side, back in STONES:
        foot, way, _ = land.beside(d, side, back)
        out.append(np.array([(land.kind(f"vineyard/name_{number}"), *foot, land.height([land.beside(d, side, BACK)[0]])[0] + PATH, np.arctan2(way[1], way[0]), 1.0, 1.0, 0)]))
    # The tractor where the slope is over, and what it has brought.
    out += [land.put("vineyard/tractor", 893, 1, 5.2, 14, reach=0.5), land.put("vineyard/crates_b", 888.5, 1, 5.0, 8, reach=0.4), land.put("vineyard/crates_a", 887, 1, 6.6, -5, reach=0.4)]
    return out
