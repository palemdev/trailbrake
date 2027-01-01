"""What must stay free, so that drivers see the braking boards as well as at the game's other qualities."""
import numpy as np
from scipy.ndimage import binary_dilation


def views(land):
    """The lines along which a driver sees the braking boards from 50 to 200 m before them, in the middle and at both sides of the
    road: from where and to where, without those that the track's own houses, walls and stands hide anyway."""
    walls, count = land.upright, len(land.middle)
    a, b, low, high = walls[:, :2], walls[:, 2:4], walls[:, 4], walls[:, 5]
    # White, 1.9 m wide and 1.3 m high: nothing else on a track is.
    is_board = (np.abs(np.hypot(*(b - a).T) - 1.9) < 0.02) & (np.abs(high - low - 1.3) < 0.01) & (land.upright_parts == 0)
    boards = []
    for one in np.flatnonzero(is_board):
        if not any(np.hypot(*(a[one] + b[one] - a[other] - b[other])) < 2 for other in boards):
            boards.append(one)
    eyes, spots = [np.zeros((0, 3))], [np.zeros((0, 3))]
    for one in boards:
        at = int(land.line.query((a[one] + b[one]) / 2)[1])
        eye = np.array([(*(land.middle[i] + land.left[i] * across), land.road[i, 3] + 1.05) for i in (at - np.arange(50, 201, 10)) % count for across in (-4, -2, 0, 2, 4)])
        spot = np.array([(*(a[one] + (b[one] - a[one]) * x), low[one] + 1.3 * y) for x in (0.1, 0.3, 0.5, 0.7, 0.9) for y in (0.15, 0.38, 0.62, 0.85)])
        e, t = np.repeat(eye, len(spot), 0), np.tile(spot, (len(eye), 1))
        least, most = np.minimum(eye.min(0), spot.min(0)), np.maximum(eye.max(0), spot.max(0))
        near = np.flatnonzero((np.maximum(a, b) >= least[:2]).all(1) & (np.minimum(a, b) <= most[:2]).all(1) & (high >= least[2]) & (low <= most[2]))
        way, free = t - e, np.ones(len(e), bool)
        for part in np.array_split(near, len(near) // 500 + 1):
            along, start = b[part] - a[part], a[part] - e[:, None, :2]
            cross = way[:, None, 0] * along[:, 1] - way[:, None, 1] * along[:, 0]
            cross = np.where(np.abs(cross) < 1e-9, np.nan, cross)
            share = (start[..., 0] * along[:, 1] - start[..., 1] * along[:, 0]) / cross
            on_wall = (start[..., 0] * way[:, None, 1] - start[..., 1] * way[:, None, 0]) / cross
            z = e[:, None, 2] + way[:, None, 2] * share
            free &= ~((share > 0) & (share < 0.995) & (on_wall >= 0) & (on_wall <= 1) & (z >= low[part]) & (z <= high[part])).any(1)
        eyes.append(e[free])
        spots.append(t[free])
    return np.concatenate(eyes), np.concatenate(spots)


def kept_low(land, tall):
    """The grid's cells where something `tall` m high would stand in one of `views`. Lines that the land hides anyway don't count."""
    out = np.zeros(land.shape, bool)
    eyes, spots = views(land)
    if not len(eyes):
        return out
    long = np.hypot(*(spots - eyes)[:, :2].T)
    for part in np.array_split(np.arange(len(eyes)), len(eyes) // 4000 + 1):
        share = np.arange(1, long[part].max(), 1.5) / long[part][:, None]
        at = eyes[part][:, None] + (spots - eyes)[part][:, None] * np.minimum(share, 1)[..., None]
        before, xy = share < 1, at[..., :2].reshape(-1, 2)
        # Many lines cross the same cell, and half a metre is near enough for the land's height.
        _, first, back = np.unique(np.round(xy * 2).astype(int), axis=0, return_index=True, return_inverse=True)
        above = at[..., 2] - land.height(xy[first])[back.reshape(-1)].reshape(share.shape)
        free = (above > 0) | ~before
        low = before & (above < tall) & free.all(1)[:, None]
        out[land.cell_of(at[low][:, :2])] = True
    # And the cells around them, as leaves reach further than the foot they grow from.
    return binary_dilation(out, np.ones((3, 3), bool))
