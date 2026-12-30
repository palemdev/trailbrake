"""New windows, shutters, doors and gates where the track's own were, those above each other as one shape.

`land.old("windows")` has the old ones. Their window boxes are for the group that plants them.
"""
import numpy as np

KITS = ("windows",)
STANDS_IN = {"windows/*": "windows"}

# How wide and high the kit's windows are, and from one row to the next.
SIZES = {"town": (1.00, 1.45, 3.0, 4), "side": (0.84, 1.25, 3.0, 4), "back": (0.92, 1.30, 3.0, 4), "city": (1.12, 2.15, 3.5, 4), "cityside": (1.00, 1.80, 3.5, 4), "slim": (0.66, 1.90, 3.5, 4),
         "store": (0.84, 1.05, 2.9, 4), "villa": (1.04, 2.20, 3.3, 3), "villaside": (1.00, 1.60, 3.3, 3), "loft": (2.30, 2.35, 3.3, 1)}
# The colours that game/scenery gives doors, and shutters 1.5 times as bright, and what the kit has for them.
PAINTS = {"green": (0.045, 0.110, 0.075), "red": (0.125, 0.040, 0.030), "blue": (0.030, 0.065, 0.125), "brown": (0.110, 0.066, 0.036)}
DOORS = {"green": ("door_green", "door_old"), "red": ("door_red",), "blue": ("door_blue",), "brown": ("door_oak", "door_brown")}
STRIP = 1.60  # m of a strip of glass in one shape
BEYOND = 0.25  # rows may differ by so many m from the kit's


def paint_of(colour):
    """The nearest paint, whatever its brightness, or None."""
    if not np.isfinite(colour).all():
        return None
    ways = {name: np.array(one) / np.linalg.norm(one) for name, one in PAINTS.items()}
    return max(ways, key=lambda name: ways[name] @ colour / np.linalg.norm(colour))


def size_of(wide, high):
    """Which of the kit's windows is most like it, and how much larger it has to be."""
    off = {name: abs(np.log(wide / w)) + abs(np.log(high / h)) for name, (w, h, *_) in SIZES.items()}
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


def each_once(old):
    """The game has a detailed front and a plain one of many houses, so their windows are in the list twice. The one whose shutters' colour is known stays."""
    known = np.isfinite(old["colour"]).all(1)
    order = np.lexsort((-old["size"][:, 2], ~known))
    where = np.column_stack([np.round(old["foot"], 2), np.round(old["out"][:, :2], 1), np.unique(old["kind"], return_inverse=True)[1]])
    _, first = np.unique(where[order], axis=0, return_index=True)
    return old[np.sort(order[first])]


def place(land):
    old, houses = each_once(land.old("windows")), land.old("houses")
    style = dict(zip(houses["house"].tolist(), houses["kind"].tolist()))
    rows = []

    def put(name, foot, turn, size=1.0, bright=(0.95, 1.05)):
        rows.append((land.kind("windows/" + name), *foot, turn, size, land.rng.uniform(*bright), 0))

    columns, unknown = {}, 0
    for kind, at, look, turn, size, colour, house, side in zip(*(old[name] for name in ("kind", "foot", "out", "turn", "size", "colour", "house", "side"))):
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
                        put(f"{name}_iron_1_a", piece, turn, much)
        elif kind == "window":
            name, much = size_of(wide, high)
            dressed = look_of(name, paint, style.get(int(house)), chance)
            across = float(foot[:2] @ (-out[1], out[0]))
            columns.setdefault((int(house), int(side), name, dressed, round(across / 0.2), round(float(foot[:2] @ out[:2]) / 0.03), round(much, 2)), []).append((foot, float(turn)))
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
    for (_, _, name, look, *_, size), those in columns.items():
        those.sort(key=lambda one: one[0][2])
        storey, most = SIZES[name][2] , SIZES[name][3]
        while those:
            count = 1
            while count < min(most, len(those)) and abs(those[count][0][2] - those[0][0][2] - count * storey * size) < BEYOND:
                count += 1
            has = land.kinds(f"windows/{name}_{look}_{count}_")
            foot, turn = those[0]
            put(land.names[has[land.rng.integers(len(has))]].split("/")[1], foot, turn, size)
            those = those[count:]
    return np.array(rows)
