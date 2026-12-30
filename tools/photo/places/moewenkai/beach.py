"""The beach between the wall and the sea, on the left from 2740 to 2965 m. The land there is level, 1.4 m above the water, and ends
at the straight shore of the scene. From there a slope of sand goes down into the sea."""
import numpy as np

KITS = ("beach",)
FROM, TO = 2740, 2965
LONG = 10.0  # of a piece of the slope
CLOTHS = ("blue", "red", "green")


class Shore:
    """Along the edge of the land: `s` m from where the beach begins, `out` m towards the sea."""

    def __init__(self, land):
        row = land.scene["shores"][1]
        self.point, way = np.array([row["x"], row["y"]]), np.radians(row["out"])
        self.out = np.array([np.cos(way), np.sin(way)])
        # The shapes' x goes this way, since their front looks to the land.
        self.x = np.array([self.out[1], -self.out[0]])
        self.turn = np.arctan2(self.x[1], self.x[0])
        ends = [(land.middle[d % len(land.middle)] - self.point) @ self.x for d in (FROM, TO)]
        self.first, self.long = min(ends), abs(ends[1] - ends[0])
        # The end of the lap's stretch that is nearer to `first`.
        self.is_turned = ends[1] < ends[0]

    def at(self, s, out):
        s, out = np.broadcast_arrays(np.asarray(s, float), np.asarray(out, float))
        return self.point + self.x * (self.first + s)[..., None] + self.out * out[..., None]


def huts_of(land):
    """Where the track's own huts stand: the middle of the platform's front, how it is turned, and how many are on it."""
    return land.old("beach") if hasattr(land, "old") else []


def on_slope(land, shore, name, s, out, z, turn=0.0, size=1.0):
    """At a height above the sea, since the land has none there."""
    rows = land.rows(land.kind("beach/" + name), shore.at([s], [out]), size, 0.0, shore.turn + turn, (0.97, 1.03))
    rows[:, 3] = z
    return rows


def place(land):
    shore, rows, rng = Shore(land), [], land.rng
    top = float(np.median(land.height(shore.at(np.linspace(20, shore.long - 20, 40), -1.0))))
    # The slope, its two ends, and rocks over these.
    count = int(shore.long // LONG)
    begin = (shore.long - count * LONG) / 2
    for i in range(count):
        name = "slope_left" if i == 0 else "slope_right" if i == count - 1 else "slope_" + "abc"[(i * 2 + i // 3) % 3]
        rows.append(on_slope(land, shore, name, begin + (i + 0.5) * LONG, 0.0, top))
    for s, way in ((begin + 1.0, 1), (shore.long - begin - 1.0, -1)):
        for i, (along, out, z) in enumerate(((0.0, -0.8, top - 0.35), (0.6, 2.4, 0.75), (0.0, 5.2, 0.2), (-3.0, 0.6, 0.85), (-2.6, 3.6, 0.2))):
            rows.append(on_slope(land, shore, "rocks_" + "ab"[i % 2], s + way * along, out, z, rng.uniform(0, 6.28), rng.uniform(0.85, 1.15)))
    # Groynes go down it.
    groynes = np.linspace(0.18, 0.82, 4) * shore.long
    for s in groynes:
        rows += [on_slope(land, shore, "groyne", s, -2.0, top - 0.25), on_slope(land, shore, "groyne_wet", s, 3.0, 0.35), on_slope(land, shore, "groyne_wet", s, 8.0, -0.35)]

    # Huts where the track has its own.
    paints = ("blue", "yellow", "red", "green", "white", "rose")
    taken = []
    for number, (x, y, turn, many) in enumerate(huts_of(land)):
        along, away = np.array([np.cos(turn), np.sin(turn)]), np.array([-np.sin(turn), np.cos(turn)])
        for i in range(int(many)):
            foot = np.array([x, y]) + along * (i + 0.5 - 0.5 * many) * 2.7
            paint = paints[(number * 5 + i * 2 + number // 3) % 6]
            is_open = paint in ("blue", "yellow", "red") and rng.random() < 0.3
            word = "open" if is_open and f"beach/hut_{paint}_open" in land.names else ("striped", "plain")[int(rng.random() < 0.35)]
            rows.append(land.rows(land.kind(f"beach/hut_{paint}_{word}"), foot[None], 1.0, 0.0, turn, (0.92, 1.05), 2.2))
            taken.append(foot + away * 2.4)

    # Boardwalks between the huts to the sea, beside a groyne each.
    walks = groynes[[0, 2]] + 9.0
    for s in walks:
        feet = shore.at(np.full(6, s), -15.0 + 2.4 * np.arange(6))
        rows.append(land.rows(land.kind("beach/walk"), feet, 1.0, 0.0, shore.turn, (0.95, 1.05)))
    # Hooded chairs in loose rows, turned to the sun and out of the wind, and families between them.
    free = lambda s, away: np.min(np.abs(np.concatenate([walks, groynes]) - s)) > away
    for line, out in enumerate((-13.0, -9.4, -5.6)):
        for s in np.arange(9.0, shore.long - 9.0, 4.4):
            s, across = s + rng.normal(0, 0.7), out + rng.normal(0, 0.5)
            if not free(s, 1.9) or rng.random() < 0.30:
                continue
            if rng.random() < 0.16:
                rows.append(land.rows(land.kind("beach/spot_" + "abc"[rng.integers(3)]), shore.at([s], [across]), 1.0, 0.0, shore.turn + rng.normal(0, 0.5)))
                continue
            name = f"beach/chair_{CLOTHS[rng.integers(3)]}_{'shut' if rng.random() < 0.4 else 'open'}"
            rows.append(land.rows(land.kind(name), shore.at([s], [across]), 1.0, 0.02, shore.turn + rng.normal(0.2, 0.45)))
    # What the sea has left near the edge, on the slope.
    for s in np.arange(4.0, shore.long - 4.0, 3.4):
        if free(s, 1.2) and rng.random() < 0.75:
            rows.append(on_slope(land, shore, "wrack_" + "ab"[rng.integers(2)], s, 4.1 + rng.normal(0, 0.25), top - 0.66, rng.normal(0, 0.12)))
    for i, s in enumerate(np.array([0.10, 0.31, 0.47, 0.66, 0.90]) * shore.long):
        rows.append(land.rows(land.kind("beach/driftwood_" + "ab"[i % 2]), shore.at([s], [-1.6]), 1.0, 0.02, shore.turn + rng.uniform(-0.5, 0.5)))

    # Low dunes and grass between the wall and the huts, and behind them.
    built = np.array(taken).reshape(-1, 2)
    clear = lambda xy, away: not len(built) or np.hypot(*(built - xy).T).min() > away
    for d in np.arange(FROM + 6, TO - 6, 5.5):
        foot = land.beside(d + rng.normal(0, 1.0), 1, rng.uniform(2.6, 3.2))[0]
        if rng.random() < 0.6 and clear(foot, 4.6):
            rows.append(land.rows(land.kind("beach/dune_" + "ab"[rng.integers(2)]), foot[None], rng.uniform(0.7, 0.9), 0.03, shore.turn, (0.95, 1.03)))
    for _ in range(420):
        d = rng.uniform(FROM + 2, TO - 2)
        back = 0.7 + abs(rng.normal(0, 1.8)) if rng.random() < 0.7 else rng.uniform(10.8, 14.0)
        foot = land.beside(d, 1, back)[0]
        if clear(foot, 3.1) and free((foot - shore.point) @ shore.x - shore.first, 1.6):
            rows.append(land.rows(land.kind("beach/marram"), foot[None], rng.uniform(0.6, 1.15), 0.03))
    return np.concatenate(rows)
