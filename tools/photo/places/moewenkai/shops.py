"""Shops where the town has them: each front is put together from windows, a door, what fills the gaps, the board above and awnings."""
import numpy as np

KITS = ("shops",)
STANDS_IN = {"shops/*": "shops"}

# Which paint a shop's wood has, as in the kit, and which cloth goes with it.
SHOPS = {"bakery": ("oak", "red"), "books": ("green", "green"), "pub": ("red", "sand"), "chandlery": ("blue", "blue"),
         "cheese": ("red", "red"), "tea": ("green", "sand"), "clocks": ("oak", "green"), "flowers": ("blue", "blue")}
# From the first to the last braking board of a corner, in m along the track, and the side they stand on, 1 for the left. A driver sees
# the shops up to so many m further on behind them.
BOARDS, BEHIND = ((24, 126, 1), (528, 627, -1), (732, 831, 1), (1308, 1410, 1), (1558, 1659, -1), (2073, 2172, 1)), 60
# Half a window with its posts, half the name, and how much larger all is on the blocks of about 1900.
HALF, NAME, LARGER = 1.05, 1.3, 1.2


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

    def filled(self, paint, middle, wide, size=1.0):
        """A pier that covers so much, and reaches no more than a post behind the windows beside it."""
        if wide > 0.02:
            fits = [cm for cm in (30, 60, 90) if cm / 100 * size <= wide + 0.31 * size]
            self.put(f"pier_{paint}_{max(fits)}", middle, size=size)

    def awning(self, thing, cloth, top):
        """As many pieces as fit best, with their upper edge at `top`."""
        wide, cloth = thing["size"][0], "dark" if self.behind_board else cloth
        count = min(range(1, 7), key=lambda n: abs(np.log(wide / n / 2.4)))
        size = float(np.clip(wide / count / 2.4, 0.8, 1.35))
        for i in range(count):
            self.put(f"awning_{cloth}", self.across(thing) + (i - (count - 1) / 2) * 2.4 * size, top - 3.04 * size, size)


def town(house, parts, shop):
    """One shop along the whole front."""
    paint, cloth = SHOPS[shop]
    front = parts[parts.kind == "front"][0]
    half = front["size"][0] / 2
    panes = sorted(house.across(one) for one in parts[parts.kind == "pane"])
    slots = sorted([(x, f"bay_{shop}" + "_mirrored" * (i % 2)) for i, x in enumerate(panes)] + [(house.across(one), f"door_{paint}") for one in parts[parts.kind == "door"]])
    for x, name in slots:
        house.put(name, x)
    for (a, _), (b, _) in zip(slots, slots[1:]):
        house.filled(paint, (a + b) / 2, b - a - 2 * HALF)
    for side, x in ((-1, slots[0][0]), (1, slots[-1][0])):
        room = half - (side * x + HALF)
        if room > 0.02:
            house.put(f"pier_{paint}_30", side * (half - 0.15))
    # From both ends, and on the widest a third one behind the name.
    head, long = ("head", 3.0) if half < 2.95 else ("headlong", 5.4)
    house.put(f"{head}_{paint}", -half)
    house.put(f"{head}_{paint}", half - long)
    if half > long:
        house.put(f"head_{paint}", -1.5)
    awnings = parts[parts.kind == "awning"]
    if len(awnings):
        house.awning(awnings[0], cloth, 3.04)
    else:
        house.put(f"name_{shop}", 0)
        for x in (-0.75, 0.75):
            house.put("lamp", x, 3.14)
    door = next((x for x, name in slots if name.startswith("door")), 0)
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
        house.put(f"door_{paint}" if is_door else f"bay_{shop}" + "_mirrored" * (i // 2 % 2), x, size=LARGER)
        rest = wide / 2 - HALF * LARGER
        for side in (-1, 1):
            if rest > 0.02:
                fits = [cm for cm in (30, 60, 90) if cm / 100 * LARGER <= rest + 0.15 * LARGER]
                cm = max(fits, default=30)
                house.put(f"pier_{paint}_{cm}", x + side * (HALF * LARGER + rest - cm / 200 * LARGER), size=LARGER)
        house.put(f"head_{paint}", x - 1.5 * LARGER, size=LARGER)
        if not is_door:
            house.put(f"name_{shop}", x, size=LARGER)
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
