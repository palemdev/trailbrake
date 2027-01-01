"""The meadows of the hills: tufts in patches that fit the slope, single blades close to the walls, thistles and molehills."""
from pathlib import Path

import numpy as np
from scipy.ndimage import minimum_filter

from lib.boards import kept_low
from lib.files import constants

KITS = ("meadow",)
KIT = constants(Path(__file__).resolve().parents[2] / "kits" / "meadow.py")
SLOPES = KIT["SLOPES"]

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


# Where cars and trucks drive, some 15 m beyond the last of them: along the lap from and to, side, and so far behind the wall in m.
CUT = ((4500, 82, 1, 46), (4622, 4766, 1, 82), (4562, 104, -1, 52))
# Lanes that their wheels have worn: along the lap, side, and m behind the wall at both ends.
LANES = ((4512, 72, 1, 37, 34), (4560, 100, -1, 27.5, 28))
# Higher than this, a place lies in a drift of tall grass, and around it the grass is short.
DRIFT = 0.48

SOFT = 70


def is_cut(land):
    """The grid's cells where only short grass grows, with an edge that isn't straight."""
    out, ragged = np.zeros(land.shape, bool), 10 * (land.noise(16, 314) - 0.5)
    for begin, end, side, far in CUT:
        out |= ((land.at - begin) % land.length <= (end - begin) % land.length) & (land.side == side) & (land.behind < far + ragged)
    return out


def ground(paint):
    land = paint.land
    for begin, end, side, first, last in LANES:
        long = (end - begin) % land.length
        steps = np.arange(0, long + 1, 6)
        # Nobody drives quite straight.
        points = [land.beside((begin + d) % land.length, side, first + (last - first) * d / long + 0.9 * np.sin(d / 17) + 0.6 * np.sin(d / 7.3))[0] for d in steps]
        paint.line(points, 2.6, "meadow", soft=1.6, colour=(0.190, 0.150, 0.080), much=0.55)
    # Between the two groups of race trucks.
    points = [land.beside(4680 + np.sin(back / 9), 1, back)[0] for back in range(37, 72, 4)]
    paint.line(points, 2.6, "meadow", soft=1.6, colour=(0.190, 0.150, 0.080), much=0.5)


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


def steepest(name):
    """What a kind of patch still fits: as far beyond its last step as that is from the one before, but half of it."""
    steps = SLOPES[name]
    return steps[-1] + (steps[-1] - steps[-2]) / 2


def fits(names, slope):
    return slope < np.array([steepest(name) for name in names.tolist()])


def placed(land, names, xy, fit, wide, times, sizes, bright):
    """Rows for patches, each the shape for its slope: `names` has the kind of each."""
    middle, slope, uphill, _ = fit
    kind, step = np.zeros(len(xy)), np.zeros(len(xy))
    for name in np.unique(names):
        here, steps = names == name, np.array(SLOPES[str(name)])
        nearest = np.abs(slope[here][:, None] - steps).argmin(1)
        kind[here], step[here] = np.array([land.kind(f"meadow/{name}_{i}") for i in range(len(steps))])[nearest], steps[nearest]
    # Rather a little too low at one end than in the air at the other.
    middle = middle - 0.3 * np.abs(slope - step) * REACH * wide
    top = KIT["TOP"] + KIT["REST"] * step * wide
    return np.column_stack([kind, xy, middle - sizes * (times - top), uphill, sizes * times, bright, np.zeros(len(xy))])


def place(land):
    rng, out = land.rng, []
    # Nor before the braking boards.
    taken = land.stands_on | land.built | others(land) | kept_low(land, 1.1)
    vines = land.vine_rows()
    if vines:
        # No tufts in the rows, which are another group's.
        feet = np.concatenate(vines)[:, :2]
        taken = taken.copy()
        for by in ((0, 0), (VINES, 0), (-VINES, 0), (0, VINES), (0, -VINES)):
            taken[land.cell_of(feet + by)] = True

    # What grows where. Mown pieces are large, with an edge as a mower leaves it.
    wild, wet, mown = land.noise(46, 311), land.noise(26, 312), land.noise(150, 313)
    cut = is_cut(land)
    # Drifts of 5 to 40 m. Right behind the rails, where one looks along the meadow, there are a few more.
    drift = 0.5 * land.noise(15, 315) + 0.5 * land.noise(42, 316) + 0.05 * np.clip(1 - land.behind / 30, 0, 1)
    within = minimum_filter(drift, 7)

    def sorts(xy):
        cell = land.cell_of(xy)
        chance = rng.normal(0, 0.06, len(xy))
        sort = np.where(wild[cell] + chance > 0.61, "dry", np.where(wet[cell] + chance > 0.63, "flowers", "tall"))
        return np.where((mown[cell] > 0.66) | cut[cell], "mown", sort)

    def bright(xy):
        return (0.90 + 0.22 * wet[land.cell_of(xy)]) * rng.uniform(0.95, 1.05, len(xy))

    def named(xy, slope, front="", back=""):
        """The kinds for these places. Where flowers or dry grass have no shape so steep, tall grass has."""
        names = np.array([f"{front}{sort}{back}" for sort in sorts(xy)], object)
        return np.where((mown[land.cell_of(xy)] > 0.66) | cut[land.cell_of(xy)] | fits(names, slope), names, f"{front}tall{back}")

    left, covered = None, np.zeros(land.shape, bool)
    for wide, off in ((12, 0.24), (6, 0.24)):
        xy = squares(land, wide)
        behind = land.behind[land.cell_of(xy)]
        ragged = FURTHEST - 90 * wild[land.cell_of(xy)]
        xy = xy[(behind > 0) & (behind < ragged)]
        # Large ones only inside of a drift, and small ones up to its edge, which is a matter of chance. Further away than SOFT the
        # large ones do for all of it, since nobody sees the edge so well.
        cell = land.cell_of(xy)
        is_short = (mown[cell] > 0.66) | cut[cell]
        by_chance = drift[cell] + rng.normal(0, 0.035, len(xy)) > DRIFT
        in_drift = np.where(land.behind[cell] > SOFT, by_chance, within[cell] > DRIFT + 0.01) if wide == 12 else by_chance & (land.behind[cell] < SOFT + 8)
        # Short grass is a shape only close to the road. Further away the ground looks the same.
        xy = xy[np.where(is_short, land.behind[cell] < 60, in_drift)]
        if left is not None:
            # Only where no larger one lies.
            xy = xy[~np.isin(np.floor((xy - land.low) / 12) @ [100_000, 1], left)]
        xy = xy[is_free(land, xy, wide, taken)]
        fit = level(land, xy, wide)
        names = named(xy, fit[1], back=f"_{wide}")
        good = (fit[3] < off) & fits(names, fit[1])
        xy, names, fit = xy[good], names[good], [one[good] for one in fit]
        if left is None:
            left = np.floor((xy - land.low) / 12) @ [100_000, 1]
        for by in np.stack(np.meshgrid(*[np.arange(-wide / 2 + 1, wide / 2, 2)] * 2), -1).reshape(-1, 2):
            covered[land.cell_of(xy + by)] = True
        # Cut grass has the colour of the lawn, which knows nothing of what is wet.
        is_mown = names == f"mown_{wide}"
        out.append(placed(land, names, xy, fit, wide, KIT["TUFTS"], rng.uniform(0.85, 1.2, len(xy)), np.where(is_mown, rng.uniform(0.95, 1.05, len(xy)), bright(xy))))

    # What is left beside the walls, such as the strip before the vines.
    xy = squares(land, 2.5)
    cell = land.cell_of(xy)
    beside = (land.behind[cell] < 26) & (rng.random(len(xy)) < 0.35 + wild[cell]) & (drift[cell] > DRIFT - 0.04)
    # And single ones around the drifts.
    around = (land.behind[cell] < 80) & (np.abs(drift[cell] - DRIFT + 0.02) < 0.04) & (wild[cell] > 0.45) & (rng.random(len(xy)) < 0.14)
    xy = xy[(land.behind[cell] > 0) & ~covered[cell] & (mown[cell] <= 0.66) & ~cut[cell] & (beside | around)]
    # Not in rows of squares, which one would see.
    xy = xy + rng.uniform(-0.6, 0.6, xy.shape)
    xy = xy[is_free(land, xy, 2.5, taken, 0.0)]
    fit = level(land, xy, 2.5)
    good = (fit[3] < 0.25) & (fit[1] < steepest("edge"))
    xy, fit = xy[good], [one[good] for one in fit]
    names = np.full(len(xy), "edge", object)
    out.append(placed(land, names, xy, fit, 2.5, KIT["TUFTS"], rng.uniform(0.9, 1.08, len(xy)), bright(xy)))

    xy = squares(land, 4)
    behind = land.behind[land.cell_of(xy)]
    xy = xy[(drift[land.cell_of(xy)] > DRIFT - 0.03) & (behind > 0) & (behind < NEAR * (0.6 + 0.8 * wet[land.cell_of(xy)]))]
    xy = xy[is_free(land, xy, 4, taken)]
    xy = xy[(mown[land.cell_of(xy)] <= 0.66) & ~cut[land.cell_of(xy)]]
    fit = level(land, xy, 4)
    names = named(xy, fit[1], "near_")
    good = (fit[3] < 0.2) & fits(names, fit[1])
    xy, names, fit = xy[good], names[good], [one[good] for one in fit]
    out.append(placed(land, names, xy, fit, 4, KIT["BLADES_TIMES"], rng.uniform(0.95, 1.12, len(xy)), bright(xy)))

    # Thistles in groups, where it is dry, and moles where it isn't.
    for word, step, share, times, most in (("thistles_", 15, 0.32, KIT["WEEDS"], 0.25), ("molehills_", 24, 0.30, 0, 0.10)):
        xy = land.scattered(step)
        cell = land.cell_of(xy)
        here = (wild[cell] > 0.50) if times else (wild[cell] < 0.50) | (mown[cell] > 0.66)
        xy = xy[(land.behind[cell] > 1) & (land.behind[cell] < 60) & here & ~cut[cell] & (rng.random(len(xy)) < share)]
        xy = xy[is_free(land, xy, 4 if times else 6, taken)]
        fit = level(land, xy, 3 if times else 5)
        good = (fit[1] < most) & (fit[3] < 0.2)
        xy, middle, uphill = xy[good], fit[0][good], fit[2][good]
        size = rng.uniform(0.85, 1.15, len(xy))
        # A mole's way is long, so it goes along the slope and not up it.
        turn = rng.uniform(0, 2 * np.pi, len(xy)) if times else uphill + np.pi / 2 + rng.normal(0, 0.15, len(xy))
        # They stand upright, so on a slope their feet are a little too low.
        z = middle - 0.06 - (size * (times - KIT["TOP"]) if times else 0)
        out.append(np.column_stack([rng.choice(land.kinds("meadow/" + word), len(xy)), xy, z, turn, size * (times or 1), bright(xy), np.zeros(len(xy))]))
    return [land.fitting(rows) for rows in out]
