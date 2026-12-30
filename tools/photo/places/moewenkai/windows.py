"""New windows, shutters, doors and gates where the track's own were, those above each other as one shape.

`land.old("windows")` has the old ones. Their window boxes are for the group that plants them.
"""
import numpy as np

KITS = ("windows",)
STANDS_IN = {"windows/*": "windows"}
FLAT_ON_WALLS = ("windows/*",)  # nobody sees them from behind, and they throw no shadow

# How wide and high the kit's windows are, and from one row to the next.
SIZES = {"town": (1.00, 1.45, 3.0, 4), "side": (0.84, 1.25, 3.0, 4), "back": (0.92, 1.30, 3.0, 4), "city": (1.12, 2.15, 3.5, 4), "cityside": (1.00, 1.80, 3.5, 4), "slim": (0.66, 1.90, 3.5, 4),
         "store": (0.84, 1.05, 2.9, 4), "villa": (1.04, 2.20, 3.3, 3), "villaside": (1.00, 1.60, 3.3, 3), "bay": (1.60, 1.50, 3.0, 1), "loft": (2.30, 2.35, 3.3, 1)}
# The colours that game/scenery gives doors, and shutters 1.5 times as bright, and what the kit has for them.
PAINTS = {"green": (0.045, 0.110, 0.075), "red": (0.125, 0.040, 0.030), "blue": (0.030, 0.065, 0.125), "brown": (0.110, 0.066, 0.036)}
DOORS = {"green": ("door_green", "door_old"), "red": ("door_red",), "blue": ("door_blue",), "brown": ("door_oak", "door_brown")}
# Large buildings have their own, whose storeys are as high as theirs: how high an old window is at least, what it gets, and its size.
# On the hotel's balconies are doors, and its round towers and the castle's slits only have room for slim ones.
# A band of stone lies close above the windows of the town hall's tower, so those are lower than the old ones.
LARGE = {
    "hotel": ((2.3, "villa", "wood", 3.6 / 3.3), (1.95, "slim", "stone", 3.6 / 3.5), (1.8, "cityside", "stone", 3.6 / 3.5), (0, "side", "plaster", 1.10)),
    "town hall": ((2.3, "city", "cornice", 3.9 / 3.5), (0, "slim", "stone", 1.0)),
    "customs house": ((2.6, "slim", "stone", 2.9 / 1.9), (2.3, "city", "cornice", 4.0 / 3.5), (0, "city", "cornice", 1.03)),
    "castle": ((1.9, "cityside", "stone", 4.0 / 3.5), (0, "slim", "stone", 0.90)),
    "silos": ((0, "bay", "iron", 0.90),),
    "pier": ((0, "slim", "stone", 3.2 / 1.9),),
    "tower": ((1.8, "slim", "stone", 1.05), (0, "bay", "iron", 1.0)),
    "lighthouse": ((0, "side", "plaster", 1.08),),
}
STRIP = 1.60  # m of a strip of glass in one shape
NEAR = 3.4  # m from a window to its neighbour
BEYOND = 0.25  # rows may differ by so many m from the kit's


def paint_of(colour):
    """The nearest paint, whatever its brightness, or None."""
    if not np.isfinite(colour).all():
        return None
    ways = {name: np.array(one) / np.linalg.norm(one) for name, one in PAINTS.items()}
    return max(ways, key=lambda name: ways[name] @ colour / np.linalg.norm(colour))


def size_of(wide, high):
    """Which of the kit's windows is most like it, and how much larger it has to be."""
    off = {name: abs(np.log(wide / w)) + abs(np.log(high / h)) for name, (w, h, *_) in SIZES.items() if name != "bay"}
    name = min(off, key=off.get)
    return name, float(np.sqrt(wide / SIZES[name][0] * high / SIZES[name][1]))


def look_of(name, paint, style, chance):
    """What is round it. `chance` is the same for a whole house."""
    if name == "town":
        return paint or ("timber" if style == "timbered" else "stone" if chance < 0.5 else "plaster")
    if name == "side":
        return "timber" if style == "timbered" else "plaster"
    if name == "villa":
        return {None: "wood", "blue": "sea", "brown": "red"}.get(paint, paint)
    return {"back": "bare", "city": "cornice", "cityside": "stone", "slim": "stone", "store": "brick", "villaside": "wood", "loft": "iron"}[name]


def is_covered(houses, at, out, own):
    """Whether another house stands right against a wall there."""
    away = at[:2] + 0.5 * out[:2] - houses["foot"][:, :2]
    ahead, (wide, high, deep) = houses["out"][:, :2], houses["size"].T
    behind, aside = -(away * ahead).sum(1), np.abs(away[:, 0] * ahead[:, 1] - away[:, 1] * ahead[:, 0])
    return bool(((houses["house"] != own) & (behind > 0) & (behind < deep) & (aside < wide / 2) & (at[2] < houses["foot"][:, 2] + high)).any())


def ways(has, count):
    """All ways to make a column of so many windows of the shapes that there are."""
    return [()] if count == 0 else [(one, *rest) for one in has if one <= count for rest in ways(has, count - one)]


def best_parts(has, feet, look, seen):
    """The shapes for a column, from below: few, and no picture that a window beside it or below it has. `seen` has all pictures so far."""
    cell = lambda foot: tuple(np.floor(foot / NEAR).astype(int))
    near = [[one for x in (-1, 0, 1) for y in (-1, 0, 1) for z in (-1, 0, 1) for one in seen.get((cell(foot)[0] + x, cell(foot)[1] + y, cell(foot)[2] + z), ())
             if np.hypot(*(one[0] - foot)[:2]) < NEAR and abs(one[0][2] - foot[2]) < 1.5] for foot in feet]

    def pictures(parts):
        return [(*look, rows, i) for rows in parts for i in range(rows)]

    def much(parts):
        mine = pictures(parts)
        return sum(one[1] == picture for picture, some in zip(mine, near) for one in some) + sum(a == b for a, b in zip(mine, mine[1:])) + len(parts)

    # Villas do without single ones where they can: each shape is one of the few kinds that the game takes.
    some = look[0].startswith("villa") and ways([one for one in has if one > 1], len(feet)) or ways(has, len(feet))
    best = min(some, key=much)
    for foot, picture in zip(feet, pictures(best)):
        seen.setdefault(cell(foot), []).append((foot, picture))
    return best


def place(land):
    old, houses = land.old("windows"), land.old("houses")
    style = dict(zip(houses["house"].tolist(), houses["kind"].tolist()))
    rows = []

    def put(name, foot, turn, size=1.0, bright=(0.90, 1.08)):
        rows.append((land.kind("windows/" + name), *foot, turn, size, land.rng.uniform(*bright), 0))

    columns, unknown = {}, 0
    for kind, at, look, turn, size, colour, house, side, building in zip(*(old[name] for name in ("kind", "foot", "out", "turn", "size", "colour", "house", "side", "building"))):
        out = np.array([*look, 0.0])
        (wide, high, _), foot = size, at
        chance = np.modf(abs(np.sin(house * 12.9898 + 4.1)) * 43758.5453)[0]
        paint = paint_of(colour)
        if kind == "window" and (wide > 2.6 or high < 0.85):
            # A strip of glass, or a wall of it between two piers.
            name, tall = ("band", 0.70) if high < 1.1 else ("bay", 1.50)
            up = max(1, round(high / tall)) if high > 2 else 1
            much = high / up / tall
            count = max(1, round(wide / (STRIP * much)))
            along = np.array([-out[1], out[0], 0.0])
            for i in range(count):
                for j in range(up):
                    piece = foot + along * ((i + 0.5) / count - 0.5) * wide + (0, 0, j * high / up)
                    if not is_covered(houses, piece, out, house):
                        put(f"{name}_iron_1", piece, turn, much)
        elif kind == "window":
            if building in LARGE:
                name, dressed, much = next(one[1:] for one in LARGE[building] if high >= one[0])
            else:
                name, much = size_of(wide, high)
                dressed = look_of(name, paint, style.get(int(house)), chance)
            across = float(foot[:2] @ (-out[1], out[0]))
            columns.setdefault((int(house), int(side), name, dressed, round(across / 0.2), round(float(foot[:2] @ out[:2]) / 0.03), round(much, 2)), []).append((foot, float(turn)))
        elif kind == "arch":
            put("church", foot, turn, high / 5.40)
        elif kind == "entrance":
            put("entrance", foot, turn, wide / 4.80)
        elif kind == "door":
            if wide > 1.3:
                put("portal_green" if paint in ("green", "blue") else "portal_brown", foot, turn, wide / 1.60)
            else:
                some = DOORS[paint or "brown"]
                put(some[int(chance * len(some))], foot, turn, high / 2.07)
        elif kind == "gate" and wide > 2.4:
            put("hall_blue" if chance < 0.5 else "hall_grey", foot, turn, wide / 4.60)
        elif kind in ("gate", "goods door"):
            put(f"gate_{paint or 'brown'}", foot, turn, high / 2.00)
        elif kind not in ("window box", "light above a door"):  # our doors have their light
            unknown += 1
    if unknown:
        print(f"windows: {unknown} old ones of a kind that isn't known here")
    seen = {}
    for (_, _, name, look, *_, size), those in sorted(columns.items(), key=lambda one: one[0][:2] + one[0][4:5]):
        those.sort(key=lambda one: one[0][2])
        storey = SIZES[name][2]
        has = sorted(int(land.names[kind].rsplit("_", 1)[1]) for kind in land.kinds(f"windows/{name}_{look}_"))
        while those:
            count = 1
            while count < len(those) and abs(those[count][0][2] - those[0][0][2] - count * storey * size) < BEYOND:
                count += 1
            parts = best_parts(has, [foot for foot, _ in those[:count]], (name, look), seen)
            for rows_in in parts:
                foot, turn = those[0]
                put(f"{name}_{look}_{rows_in}", foot, turn, size)
                those = those[rows_in:]
    return np.array(rows)
