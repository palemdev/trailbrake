"""The beach between the wall and the sea, on the left from 2740 to 2965 m. The land there is level, 1.4 m above the water, and ends
at the straight shore of the scene. From 2752 m on, a slope of sand goes down into the sea there."""
import numpy as np

KITS = ("beach",)
FROM, TO = 2740, 2965
SLOPE_FROM = 2752  # The game leaves out the edge of its quay from here on. Before that, the quay's corner ends the beach.
LONG = 10.0  # of a piece of the slope
PROMENADE = 3.8  # m behind the wall that are paved, with the benches and bins of places/moewenkai/street.py. The sand begins there.
CLOTHS = ("blue", "red", "green")
# Its huts have their platforms with them. The colours are those of `huts` in game/scenery/src/all/yards.rs.
STANDS_IN = {"beach/hut_*": "beach"}
PAINTS = {"blue": (0.16, 0.40, 0.56), "red": (0.70, 0.20, 0.15), "yellow": (0.76, 0.58, 0.16), "green": (0.20, 0.50, 0.38), "rose": (0.76, 0.42, 0.40), "white": (0.72, 0.72, 0.68)}


class Shore:
    """Along the edge of the land: `s` m from where the beach begins, `out` m towards the sea."""

    def __init__(self, land):
        row = land.scene["shores"][1]
        self.point, way = np.array([row["x"], row["y"]]), np.radians(row["out"])
        self.out = np.array([np.cos(way), np.sin(way)])
        # The shapes' x goes this way, since their front looks to the land.
        self.x = np.array([self.out[1], -self.out[0]])
        self.turn = np.arctan2(self.x[1], self.x[0])
        ends = [(land.middle[d % len(land.middle)] - self.point) @ self.x for d in (SLOPE_FROM, TO)]
        self.first, self.long = min(ends), abs(ends[1] - ends[0])

    def at(self, s, out):
        s, out = np.broadcast_arrays(np.asarray(s, float), np.asarray(out, float))
        return self.point + self.x * (self.first + s)[..., None] + self.out * out[..., None]


def huts_of(land):
    """The track's own huts along the shore: x, y and height of the foot of each front, its turn, and the paint nearest to its own."""
    old = land.old("beach")
    old = old[old.kind == "hut"]
    names = list(PAINTS)
    near = np.linalg.norm(old.colour[:, None] - np.array([PAINTS[name] for name in names]), axis=2).argmin(1)
    return [(*one.foot, one.turn, names[i]) for one, i in zip(old, near)]


def on_slope(land, shore, name, s, out, z, turn=0.0, size=1.0):
    """At a height above the sea, since the land has none there."""
    rows = land.rows(land.kind("beach/" + name), shore.at([s], [out]), size, 0.0, shore.turn + turn, (0.97, 1.03))
    rows[:, 3] = z
    return rows


def place(land):
    shore, rows, rng = Shore(land), [], land.rng
    # The land falls by some cm along the shore, and the slope with it.
    top_at = lambda s: float(land.height(shore.at([np.clip(s, 1, shore.long - 1)], [-3.2]))[0])
    # The slope, its two ends, and rocks over these.
    count = int(shore.long // LONG)
    begin = (shore.long - count * LONG) / 2
    for i in range(count):
        name = "slope_left" if i == 0 else "slope_right" if i == count - 1 else "slope_" + "abc"[(i * 2 + i // 3) % 3]
        rows.append(on_slope(land, shore, name, begin + (i + 0.5) * LONG, 0.0, top_at(begin + (i + 0.5) * LONG)))
    for s, way in ((begin + 1.0, 1), (shore.long - begin - 1.0, -1)):
        for i, (along, out, z) in enumerate(((0.0, -0.8, 1.05), (0.6, 2.4, 0.75), (0.0, 5.2, 0.2), (-3.0, 0.6, 0.85), (-2.6, 3.6, 0.2))):
            rows.append(on_slope(land, shore, "rocks_" + "ab"[i % 2], s + way * along, out, z, rng.uniform(0, 6.28), rng.uniform(0.85, 1.15)))
    # Groynes go down it.
    groynes = np.linspace(0.18, 0.82, 4) * shore.long
    for s in groynes:
        rows += [on_slope(land, shore, "groyne", s, -2.0, top_at(s) - 0.15), on_slope(land, shore, "groyne_wet", s, 3.0, 0.35), on_slope(land, shore, "groyne_wet", s, 8.0, -0.35)]

    # Huts where the track has its own.
    taken = []
    for x, y, floor, turn, paint in huts_of(land):
        away = np.array([-np.sin(turn), np.cos(turn)])
        word = "open" if paint in ("blue", "red", "yellow") and rng.random() < 0.25 else "plain" if rng.random() < 0.35 else "striped"
        # The shape begins at the front of its platform, 1.4 m before the hut and 30 cm lower.
        foot = np.array([x, y]) - away * 1.4
        row = land.rows(land.kind(f"beach/hut_{paint}_{word}"), foot[None], 1.0, 0.0, turn, (0.92, 1.05))
        row[:, 3] = floor - 0.3
        rows.append(row)
        taken.append(foot + away * 2.4)

    # Boardwalks from the promenade to the sea, each through the gap between the huts that is nearest to where one is wanted.
    built = np.array(taken).reshape(-1, 2)
    along = lambda xy: (xy - shore.point) @ shore.x - shore.first
    beside_huts = lambda s: np.min(np.abs(along(built) - s)) if len(built) else 99.0
    gaps = [s for s in np.arange(12.0, shore.long - 12.0, 0.25) if beside_huts(s) > 2.3 and np.min(np.abs(groynes - s)) > 2.5]
    walks = np.array(sorted({min(gaps, key=lambda s: abs(s - share * shore.long)) for share in (0.25, 0.55, 0.85)}))
    for s in walks:
        feet = shore.at(np.full(9, s), -24.6 + 2.4 * np.arange(9))
        rows.append(land.rows(land.kind("beach/walk"), feet, 1.0, 0.0, shore.turn, (0.95, 1.05)))
    # A railing between promenade and sand where no hut stands behind it.
    for d in np.arange(FROM + 6, TO - 6, 3.0):
        foot = land.beside(d, 1, PROMENADE)[0]
        s = along(foot)
        if beside_huts(s) > 3.6 and np.min(np.abs(walks - s)) > 2.6:
            rows.append(land.rows(land.kind("beach/railing"), foot[None], 1.0, 0.0, shore.turn, (0.95, 1.03)))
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
            rows.append(on_slope(land, shore, "wrack_" + "ab"[rng.integers(2)], s, 4.1 + rng.normal(0, 0.12), top_at(s) - 0.67, rng.normal(0, 0.12)))
    for i, s in enumerate(np.array([0.10, 0.31, 0.47, 0.66, 0.90]) * shore.long):
        rows.append(land.rows(land.kind("beach/driftwood_" + "ab"[i % 2]), shore.at([s], [-3.6]), 1.0, 0.02, shore.turn + rng.uniform(-0.5, 0.5)))

    # Low dunes in the gaps between the huts, and grass there, before their platforms and behind them.
    clear = lambda xy, away: not len(built) or np.hypot(*(built - xy).T).min() > away
    for d in np.arange(FROM + 6, TO - 6, 3.5):
        foot = land.beside(d + rng.normal(0, 0.8), 1, rng.uniform(6.2, 9.5))[0]
        if rng.random() < 0.7 and clear(foot, 4.3) and free(along(foot), 3.2):
            rows.append(land.rows(land.kind("beach/dune_" + "ab"[rng.integers(2)]), foot[None], rng.uniform(0.75, 1.0), 0.03, shore.turn, (0.95, 1.03)))
    for _ in range(420):
        d = rng.uniform(FROM + 2, TO - 2)
        back = rng.uniform(PROMENADE + 0.7, 5.7) if rng.random() < 0.5 else rng.uniform(5.7, 14.0)
        foot = land.beside(d, 1, back)[0]
        if (back < 5.7 or clear(foot, 3.3)) and free(along(foot), 1.6):
            rows.append(land.rows(land.kind("beach/marram"), foot[None], rng.uniform(0.6, 1.15), 0.03))
    return np.concatenate(rows)


def ground(paint):
    """Sand from the promenade to the land's edge, where the slope goes on with it: dry, since the slope is only damp further down."""
    paint.beside(FROM, TO, 1, PROMENADE, 30, "sand", soft=0.5)
    # Where many feet go, beside the promenade and between the rows of chairs, it is darker.
    for near, far in ((PROMENADE + 0.2, 5.6), (17.0, 17.9)):
        paint.beside(FROM + 4, TO - 4, 1, near, far, "sand", soft=1.5, colour=(0.345, 0.272, 0.182), much=0.6)
