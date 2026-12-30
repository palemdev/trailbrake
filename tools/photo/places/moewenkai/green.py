"""Hedges, fences, beds and bushes of the gardens, window boxes and climbing roses, where the track has its own."""
from pathlib import Path

import numpy as np

KITS = ("green", "grass")
STANDS_IN = {f"green/{word}*": "gardens" for word in ("hedge", "railing", "picket", "pier", "bed", "bloom", "shrub")}
# The boxes come only together with the windows of another group, since the track's own windows go as soon as they are there.
HAS_WINDOWS = Path(__file__).with_name("windows.py").exists()
if HAS_WINDOWS:
    STANDS_IN["green/box_*"] = "windows"
# The three colours of flowers that the track has.
DYES = {"red": (0.55, 0.035, 0.040), "pink": (0.62, 0.20, 0.28), "yellow": (0.66, 0.42, 0.05)}


def dye(colour):
    """The nearest of them, or "" for what is green."""
    colour = np.nan_to_num(np.asarray(colour))
    if colour[1] > colour[0]:
        return ""
    share = colour / max(colour.sum(), 1e-6)
    return min(DYES, key=lambda name: np.abs(np.array(DYES[name]) / sum(DYES[name]) - share).sum())


class Rows:
    def __init__(self, land):
        self.land, self.found = land, []

    def add(self, name, foot, turn, size=1.0, bright=(0.92, 1.08)):
        self.found.append((self.land.kind(name), *foot, turn, size, self.land.rng.uniform(*bright), 0))

    def along(self, one, names, long, back, nearest=1):
        """Pieces beside each other over the whole width of an old thing, `long` m each, a little larger or smaller so that they fit."""
        out, wide = np.array([*one.out, 0]), one["size"][0]
        way = np.array([np.cos(one.turn), np.sin(one.turn), 0])
        count = max(nearest, round(wide / long))
        step = wide / count
        for i in range(count):
            foot = one.foot - out * back + way * (i + 0.5 - count / 2) * step
            self.add(names if isinstance(names, str) else self.land.rng.choice(names), foot, one.turn, step / long)


def gardens(land, rows):
    rng = land.rng
    for one in land.old("gardens"):
        wide, tall, deep = one["size"]
        out = np.array([*one.out, 0])
        if one.kind == "hedge":
            step = wide / max(1, round(wide))
            name = min(("green/hedge_low", "green/hedge_high"), key=lambda name: abs({"w": 1.10, "h": 1.35}[name[-1]] * step - tall))
            # Two of 1 m are one of 2 m, but for an odd one at the end.
            count, way = max(1, round(wide)), np.array([np.cos(one.turn), np.sin(one.turn), 0])
            at = 0
            while at < count:
                many = min(2, count - at)
                rows.add(name if many == 2 else name + "_1", one.foot - out * deep / 2 + way * (at + many / 2 - count / 2) * step, one.turn, step, (0.96, 1.04))
                at += many
        elif one.kind == "iron fence":
            rows.along(one, "green/railing", 2.2, deep / 2)
        elif one.kind == "wooden fence":
            rows.along(one, "green/picket", 2.4, deep / 2)
        elif one.kind == "stone post":
            rows.add("green/pier_stone", one.foot - out * deep / 2, one.turn, 1.0, (0.94, 1.04))
        elif one.kind == "white post":
            rows.add("green/pier_white", one.foot - out * deep / 2, one.turn, 1.0, (0.94, 1.04))
        elif one.kind == "flower bed":
            name = {"red": "bed_red", "pink": "bed_pink"}.get(dye(one.colour), "bed_mixed")
            for back in (0.38, 1.12):
                rows.along(one, "green/" + name, 1.66, back)
        elif one.kind == "bush":
            colour = dye(one.colour)
            name = rng.choice(land.kinds("green/shrub_")) if not colour else land.kind("green/bloom_" + {"yellow": "white"}.get(colour, colour))
            rows.add(land.names[name], one.foot - out * deep / 2 - (0, 0, 0.04), rng.uniform(0, 6.28), wide / 1.1)


def window_boxes(land, rows):
    for one in land.old("windows"):
        if one.kind == "window box" and one["size"][0] > 1.5:
            # On the rail of a balcony, whose foot is that of the box.
            hung = one.copy()
            hung.foot = one.foot + (0, 0, 0.075)
            rows.along(hung, f"green/box_200_{dye(one.colour) or 'red'}", 2.0, one["size"][2] - 0.25)
        elif one.kind == "window box":
            wide = min((84, 100), key=lambda cm: abs(cm / 100 - one["size"][0]))
            rows.add(f"green/box_{wide}_{dye(one.colour) or 'red'}", one.foot, one.turn, one["size"][0] * 100 / wide)


def roses(land, rows, share=0.45):
    """On walls beside gardens and small houses, where neither a window nor a door is behind them."""
    rng, windows, olds = land.rng, land.old("windows"), land.old("gardens")
    fences = olds.foot[olds.kind == "wooden fence"]
    for house in land.old("houses"):
        is_cottage = house.kind in ("town", "timbered") and len(fences) and np.hypot(*(fences[:, :2] - house.foot[:2]).T).min() < 9
        if not (house.kind == "villa" or is_cottage) or rng.random() > share:
            continue
        for side in rng.permutation([0, 0, 1, 3])[:2]:
            mine = windows[(windows.house == house.house) & (windows.side == side)]
            way, out, middle, half = side_of(house, side)
            # What is lower than 3.2 m, along the wall.
            low = mine[mine.foot[:, 2] < house.foot[2] + 3.0]
            at, wide = (low.foot[:, :2] - middle) @ way, low["size"][:, 0] / 2 + 0.25
            for place in rng.permutation(np.arange(-half + 0.8, half - 0.75, 0.3)):
                if (np.abs(at - place) > wide + 0.62).all():
                    foot = [*(middle + way * place + out * 0.01), house.foot[2]]
                    foot[2] = min(foot[2], land.height([foot[:2]])[0])
                    rows.add(f"green/rose_{rng.choice(['a', 'b'])}", foot, np.arctan2(out[0], -out[1]), rng.uniform(0.78, 0.98))
                    break


def side_of(house, side):
    """Along one of a house's walls, out of it, its middle, and half its length."""
    out, (wide, _, deep) = np.array(house.out), house["size"]
    right = np.array([-out[1], out[0]])
    centre = house.foot[:2] - out * deep / 2
    ways = {0: (out, wide, deep), 1: (right, deep, wide), 2: (-out, wide, deep), 3: (-right, deep, wide)}
    face, long, away = ways[side]
    return np.array([-face[1], face[0]]), face, centre + face * away / 2, long / 2


def place(land):
    rows, on_walls = Rows(land), Rows(land)
    gardens(land, rows)
    if HAS_WINDOWS:
        window_boxes(land, rows)
    roses(land, on_walls)
    # Some houses touch the next one, and no rose grows there.
    return [np.array(rows.found).reshape(-1, 8), land.fitting(np.array(on_walls.found).reshape(-1, 8))]
