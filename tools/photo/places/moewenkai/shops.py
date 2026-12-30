"""Shops where the town has them: each front is put together from windows, a door, what fills the gaps, the board above and awnings."""
import numpy as np

KITS = ("shops",)
STANDS_IN = {"shops/*": "shops"}
FLAT_ON_WALLS = ("shops/bay_*", "shops/door_*", "shops/pier_*", "shops/name_*")

# Which paint a shop's wood has, as in the kit, and which cloth goes with it.
SHOPS = {"bakery": ("oak", "red"), "books": ("green", "green"), "pub": ("red", "sand"), "chandlery": ("blue", "blue"),
         "cheese": ("red", "red"), "tea": ("green", "sand"), "clocks": ("oak", "green"), "flowers": ("blue", "blue")}
# From the first to the last braking board of a corner, in m along the track, and the side they stand on, 1 for the left. A driver sees
# the shops up to so many m further on behind them.
BOARDS, BEHIND = ((24, 126, 1), (528, 627, -1), (732, 831, 1), (1308, 1410, 1), (1558, 1659, -1), (2073, 2172, 1)), 60
# As in the kit: how wide a window or a door is with its wings, how close the middles of two may come, and how wide a gap a pier fills.
WIDE, CLOSE, GAP = 2.6, 2.2, 0.55
# How much larger all is on the blocks of about 1900, at most.
LARGER = 1.2


class House:
    """`at` is in m to the right and up from the middle of its front, as one sees it from the street."""

    def __init__(self, land, front, foot):
        self.land, self.foot, self.turn, self.rows = land, foot, front.turn, []
        self.right = np.array([np.cos(front.turn), np.sin(front.turn)])
        self.out = np.array([np.sin(front.turn), -np.cos(front.turn)])
        self.bright = land.rng.uniform(0.92, 1.05)
        _, d, is_left = land.past_walls(foot[None, :2])
        self.behind_board = any(first - 10 < d[0] < last + BEHIND and side == (1 if is_left[0] else -1) for first, last, side in BOARDS)

    def across(self, thing):
        return float((thing.foot[:2] - self.foot[:2]) @ self.right)

    def put(self, name, x, up=0.0, size=1.0, out=0.0, turn=0.0):
        xy = self.foot[:2] + self.right * x + self.out * out
        self.rows.append([self.land.kind("shops/" + name), *xy, self.foot[2] + up, self.turn + np.radians(turn), size, self.bright, 0])

    def awning(self, thing, cloth, top):
        """As many pieces as fit best, with their upper edge at `top`."""
        wide, cloth = thing["size"][0], "dark" if self.behind_board else cloth
        count = min(range(1, 7), key=lambda n: abs(np.log(wide / n / 2.4)))
        size = float(np.clip(wide / count / 2.4, 0.8, 1.35))
        for i in range(count):
            self.put(f"awning_{cloth}", self.across(thing) + (i - (count - 1) / 2) * 2.4 * size, top - 3.04 * size, size)


def fitted(wide, count):
    """How many windows and doors fill a front, their size, and how wide the gap for a pier is: as near as possible to the old number
    and to the size 1."""
    found = []
    for n in {max(count - 1, 2), max(count, 2), count + 1}:
        for least, most, cost in ((WIDE + (n - 1) * CLOSE, n * WIDE, 0.0), (n * WIDE + 0.1, n * WIDE + GAP, 0.03)):
            size = float(np.clip(1, wide / most, wide / least))
            found.append((abs(np.log(size)) + cost + 0.04 * abs(n - count), n, size, max(wide / size - n * WIDE, 0)))
    return min(found)[1:]


def town(house, parts, shop):
    """One shop along the whole front."""
    paint, cloth = SHOPS[shop]
    front = parts[parts.kind == "front"][0]
    wide = front["size"][0]
    old = sorted((house.across(one), one.kind) for one in parts if one.kind in ("pane", "door"))
    count, size, gap = fitted(wide, len(old))
    # The door stays as far along as it was.
    door = next((round(i / max(len(old) - 1, 1) * (count - 1)) for i, (_, kind) in enumerate(old) if kind == "door"), None)
    step, half = WIDE * size if gap else (wide - WIDE * size) / (count - 1), wide / 2
    split, windows, at = count // 2, 0, []
    for i in range(count):
        at.append(-half + WIDE * size / 2 + i * step + (gap * size if gap and i >= split else 0))
        house.put(f"door_{paint}" if i == door else f"bay_{shop}" + "_mirrored" * (windows % 2), at[-1], size=size)
        windows += i != door
    if gap:
        house.put(f"pier_{paint}", (at[split - 1] + at[split]) / 2, size=size)
    awnings = parts[parts.kind == "awning"]
    if len(awnings):
        house.awning(awnings[0], cloth, 3.04 * size)
    else:
        house.put(f"name_{shop}", 0, size=size)
    door = 0 if door is None else at[door]
    beside = -1.35 if door > 0 else 1.35
    if shop in ("pub", "bakery"):
        house.put("menu", door + beside, out=1.15, turn=house.land.rng.uniform(-25, 25))
    if shop == "pub":
        for more in (0, 0.95):
            house.put("cask", door + beside + np.sign(beside) * (1.0 + more), out=0.95 + 0.1 * more, turn=140 * more)


def block(house, parts, shops):
    """A shop for each two of the fronts between a block's piers: a window and a door."""
    fronts = sorted(parts[parts.kind == "front"], key=house.across)
    for i, front in enumerate(fronts):
        shop, x, wide = shops[i // 2 % len(shops)], house.across(front), front["size"][0]
        paint, cloth = SHOPS[shop]
        is_door = i % 2 == 1
        size = float(np.clip((wide + 0.1) / WIDE, 1.05, LARGER))
        house.put(f"door_{paint}" if is_door else f"bay_{shop}" + "_mirrored" * (i // 2 % 2), x, size=size)
        if not is_door:
            house.put(f"name_{shop}", x, size=size)
        for one in parts[parts.kind == "awning"]:
            if abs(house.across(one) - x) < 0.5:
                house.awning(one, cloth, 3.10)


def place(land):
    old, rows, last = land.old("shops"), [], []
    for number in np.unique(old.house):
        parts = old[old.house == number]
        fronts, signs = parts[parts.kind == "front"], parts[parts.kind == "sign"]
        one = (fronts if len(fronts) else signs)[0]
        # Fronts begin 0.55 m above the pavement in the old town and 0.45 m on blocks, and signs hang at 3.32 m.
        is_block = len(fronts) and one["size"][1] > 2.3
        foot = fronts.foot.mean(0) if len(fronts) else one.foot.copy()
        foot[2] = one.foot[2] - (3.32 if not len(fronts) else 0.45 if is_block else 0.55)
        house = House(land, one, foot)
        # None that one of the last three houses had.
        choice = [shop for shop in SHOPS if shop not in last[-3:]]
        shops = [choice[i] for i in land.rng.permutation(len(choice))[:2]]
        if is_block:
            block(house, parts, shops)
        elif len(fronts):
            town(house, parts, shops[0])
        last += shops if is_block else shops[:1]
        for sign in signs:
            house.put(f"sign_{shops[0]}", house.across(sign), 3.32)
        rows += house.rows
    rows = np.array(rows)
    # Some houses at the ends of lanes stand partly inside others, where nobody sees their shops, and there isn't room for every menu.
    loose = [land.kind("shops/menu"), land.kind("shops/cask")]
    far = land.past_walls(rows[:, 1:3])[0] > 25
    hidden = [number for number, _, why in land.check.wrong(rows) if "inside a building" in why and (far[number] or rows[number, 0] in loose)]
    return np.delete(rows, hidden, 0)
