"""The meadows of the hills: tufts in patches that fit the slope, single blades close to the walls, thistles and molehills."""
from pathlib import Path

import numpy as np

from lib.files import constants

KITS = ("meadow",)
KIT = constants(Path(__file__).resolve().parents[2] / "kits" / "meadow.py")
SLOPES = np.array(KIT["SLOPES"])

# In m. A patch reaches so far, as a share of its width.
REACH = 0.62
FURTHEST = 280  # behind the walls
NEAR = 15
VINES = 1.6


# Where other groups have something that no meadow grows on: their yards along the lap (from, to, side, near, far behind the wall in m),
# squares in the world (x and y from and to), and the stream with 5 m to both sides.
YARDS = ((910, 982, -1, 2, 50), (2676, 2706, -1, 8, 38))
SQUARES = ((-240, -35, 392, 565), (-75, 50, 265, 350), (-262, -230, 580, 612))
STREAM, BANK = ((-75, 310), (-66, 352), (-32, 388), (-12, 440), (-15, 480), (-30, 560), (-22.2, 602), (-24.5, 621.8), (-26.8, 642), (-62, 735)), 5


def others(land):
    """Their places on the grid."""
    out, (x, y) = np.zeros(land.shape, bool), np.moveaxis(land.grid, -1, 0)
    for begin, end, side, near, far in YARDS:
        out |= (land.at >= begin) & (land.at <= end) & (land.side == side) & (land.behind > near) & (land.behind < far)
    for left, right, low, high in SQUARES:
        out |= (x > left) & (x < right) & (y > low) & (y < high)
    for a, b in zip(np.array(STREAM[:-1], float), np.array(STREAM[1:], float)):
        share = np.clip(((land.grid - a) @ (b - a)) / ((b - a) @ (b - a)), 0, 1)
        out |= np.hypot(*np.moveaxis(land.grid - a - share[..., None] * (b - a), -1, 0)) < BANK
    return out


def level(land, xy, wide):
    """The plane that fits the land in a square best: its height in the middle, its slope, where it rises to, and how far the land is
    off it at most."""
    ring = [(0.0, 0.0)] + [(r * np.cos(q), r * np.sin(q)) for r in (0.32 * wide, REACH * wide) for q in np.arange(8) * np.pi / 4]
    ring = np.array(ring)
    z = np.stack([land.height(xy + by) for by in ring], 1)
    fit = np.linalg.pinv(np.column_stack([np.ones(len(ring)), ring]))
    middle, by_x, by_y = (z @ fit.T).T
    off = z - (middle[:, None] + by_x[:, None] * ring[:, 0] + by_y[:, None] * ring[:, 1])
    return middle, np.hypot(by_x, by_y), np.arctan2(by_y, by_x), np.abs(off).max(1)


def is_free(land, xy, wide, taken, room=0.5):
    """All of it lies on grass behind the wall, and nothing stands there."""
    reach, cell = REACH * wide, land.cell_of(xy)
    good = (land.away_from(taken)[cell] > reach + room) & (land.behind[cell] > reach - 1.5)
    # The grid of 2 m is enough but for the wall itself.
    beside = land.behind[cell] < reach + 3
    for q in np.arange(8) * np.pi / 4:
        at = xy + (reach * np.cos(q), reach * np.sin(q))
        good &= land.on_grid(at)
        near = np.flatnonzero(good & beside)
        good[near] = land.past_walls(at[near])[0] > 0.45
        if round(q / np.pi * 4) % 2 == 0:
            there = np.flatnonzero(good)
            good[there] = land.is_made_of(at[there], "grass")
    return good


def squares(land, wide):
    n = np.ceil((land.high - land.low) / wide).astype(int)
    return (np.stack(np.meshgrid(*(np.arange(k) for k in n), indexing="ij"), -1).reshape(-1, 2) + 0.5) * wide + land.low


def placed(land, names, xy, fit, wide, times, sizes, bright):
    """Rows for patches, each the kind for its slope: `names` has the numbers of the kinds, by place and by slope."""
    middle, slope, uphill, _ = fit
    step = np.abs(slope[:, None] - SLOPES).argmin(1)
    top = KIT["TOP"] + KIT["REST"] * SLOPES[step] * wide
    return np.column_stack([names[np.arange(len(xy)), step], xy, middle - sizes * (times - top), uphill, sizes * times, bright, np.zeros(len(xy))])


def place(land):
    rng, out = land.rng, []
    taken = land.stands_on | land.built | others(land)
    vines = land.vine_rows()
    if vines:
        # No tufts in the rows, which are another group's.
        feet = np.concatenate(vines)[:, :2]
        taken = taken.copy()
        for by in ((0, 0), (VINES, 0), (-VINES, 0), (0, VINES), (0, -VINES)):
            taken[land.cell_of(feet + by)] = True

    # What grows where. Mown pieces are large, with an edge as a mower leaves it.
    wild, wet, mown = land.noise(46, 311), land.noise(26, 312), land.noise(150, 313)

    def sorts(xy, may_be_mown=True):
        cell = land.cell_of(xy)
        chance = rng.normal(0, 0.06, len(xy))
        sort = np.where(wild[cell] + chance > 0.61, "dry", np.where(wet[cell] + chance > 0.63, "flowers", "tall"))
        return np.where((mown[cell] > 0.66) & may_be_mown, "mown", sort)

    def bright(xy):
        return (0.90 + 0.22 * wet[land.cell_of(xy)]) * rng.uniform(0.95, 1.05, len(xy))

    left, covered = None, np.zeros(land.shape, bool)
    for wide, off in ((12, 0.24), (6, 0.24)):
        xy = squares(land, wide)
        behind = land.behind[land.cell_of(xy)]
        ragged = FURTHEST - 90 * wild[land.cell_of(xy)]
        xy = xy[(behind > 0) & (behind < ragged)]
        if left is not None:
            # Only where no larger one lies.
            xy = xy[~np.isin(np.floor((xy - land.low) / 12) @ [100_000, 1], left)]
        xy = xy[is_free(land, xy, wide, taken)]
        fit = level(land, xy, wide)
        good = (fit[3] < off) & (fit[1] < SLOPES[-1] + 0.08)
        xy, fit = xy[good], [one[good] for one in fit]
        if left is None:
            left = np.floor((xy - land.low) / 12) @ [100_000, 1]
        for by in np.stack(np.meshgrid(*[np.arange(-wide / 2 + 1, wide / 2, 2)] * 2), -1).reshape(-1, 2):
            covered[land.cell_of(xy + by)] = True
        names = {sort: [land.kind(f"meadow/{sort}_{wide}_{i}") for i in range(len(SLOPES))] for sort in ("tall", "dry", "flowers", "mown")}
        names = np.array([names[sort] for sort in sorts(xy)]).reshape(-1, len(SLOPES))
        out.append(placed(land, names, xy, fit, wide, KIT["TUFTS"], rng.uniform(0.96, 1.08, len(xy)), bright(xy)))

    # What is left beside the walls, such as the strip before the vines.
    xy = squares(land, 2.5)
    cell = land.cell_of(xy)
    xy = xy[(land.behind[cell] > 0) & (land.behind[cell] < 26) & ~covered[cell] & (mown[cell] <= 0.66) & (rng.random(len(xy)) < 0.35 + wild[cell])]
    # Not in rows of squares, which one would see.
    xy = xy + rng.uniform(-0.6, 0.6, xy.shape)
    xy = xy[is_free(land, xy, 2.5, taken, 0.0)]
    fit = level(land, xy, 2.5)
    good = (fit[3] < 0.25) & (fit[1] < SLOPES[-1] + 0.15)
    xy, fit = xy[good], [one[good] for one in fit]
    names = np.tile([land.kind(f"meadow/edge_{i}") for i in range(len(SLOPES))], (len(xy), 1))
    out.append(placed(land, names, xy, fit, 2.5, KIT["TUFTS"], rng.uniform(0.9, 1.08, len(xy)), bright(xy)))

    xy = squares(land, 4)
    behind = land.behind[land.cell_of(xy)]
    xy = xy[(behind > 0) & (behind < NEAR * (0.6 + 0.8 * wet[land.cell_of(xy)]))]
    xy = xy[is_free(land, xy, 4, taken)]
    sort = sorts(xy)
    xy, sort = xy[sort != "mown"], sort[sort != "mown"]
    fit = level(land, xy, 4)
    good = (fit[3] < 0.2) & (fit[1] < SLOPES[-1] + 0.08)
    xy, sort, fit = xy[good], sort[good], [one[good] for one in fit]
    names = {one: [land.kind(f"meadow/near_{one}_{i}") for i in range(len(SLOPES))] for one in ("tall", "dry", "flowers")}
    out.append(placed(land, np.array([names[one] for one in sort]).reshape(-1, len(SLOPES)), xy, fit, 4, KIT["BLADES_TIMES"], rng.uniform(0.95, 1.12, len(xy)), bright(xy)))

    # Thistles in groups, where it is dry, and moles where it isn't.
    for word, step, share, times, most in (("thistles_", 15, 0.32, KIT["WEEDS"], 0.25), ("molehills_", 24, 0.22, 0, 0.16)):
        xy = land.scattered(step)
        cell = land.cell_of(xy)
        here = (wild[cell] > 0.50) if times else (wild[cell] < 0.50) | (mown[cell] > 0.66)
        xy = xy[(land.behind[cell] > 1) & (land.behind[cell] < 60) & here & (rng.random(len(xy)) < share)]
        xy = xy[is_free(land, xy, 4 if times else 6, taken)]
        fit = level(land, xy, 3 if times else 5)
        good = (fit[1] < most) & (fit[3] < 0.2)
        xy, middle = xy[good], fit[0][good]
        size = rng.uniform(0.85, 1.15, len(xy))
        # They stand upright, so on a slope their feet are a little too low.
        z = middle - 0.06 - (size * (times - KIT["TOP"]) if times else 0)
        out.append(np.column_stack([rng.choice(land.kinds("meadow/" + word), len(xy)), xy, z, rng.uniform(0, 2 * np.pi, len(xy)), size * (times or 1), bright(xy), np.zeros(len(xy))]))
    return [land.fitting(rows) for rows in out]
