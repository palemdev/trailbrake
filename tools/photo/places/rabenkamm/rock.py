"""The cut at the Hohlweg gets a face of rock, and a few ledges and boulders come out of the meadows.

Each piece of rock was made for one part of the bank. `fitted` looks for the one that fits best at each place, and how far to lift
it so that none of the old bank shows.
"""
import numpy as np
from scipy.ndimage import map_coordinates

from lib import files
from lib.files import Wrong

KITS = ("rock", "grass", "undergrowth")

# From, to and side of the two banks in rabenkamm.scene, a little less where they begin and end.
CUTS = ((3754, 3896, 1), (3734, 3994, -1))
STEP = 4.4  # m from one piece to the next, which are 6 m long
ALONG, BEHIND = np.linspace(-3, 3, 5), np.arange(0.5, 8.01, 0.5)
SPARE = 0.15  # m of land above that for which a piece was made: rock is at least so much higher
MOST = 1.15  # between the highest and the lowest place of the land in a piece. More would show the bank, or a hollow at an end.
# The net hangs where the bank on the right is high and people stand on the other side.
NET = (3896, 3921, -1)
SCREE = ((3771, 1, "a"), (3806, 1, "c"), (3843, 1, "b"), (3752, -1, "b"), (3786, -1, "a"), (3829, -1, "c"), (3872, -1, "a"), (3934, -1, "c"), (3966, -1, "b"))
# Shape, m along the track, side, m behind the wall, turned by degrees, size.
LOOSE = (("boulder_a", 3749, 1, 3.4, 20, 1.0), ("boulder_d", 3750.5, 1, 2.3, 80, 1.0), ("boulder_b", 3899, 1, 3.0, 200, 1.0), ("boulder_c", 3902, 1, 5.5, 130, 0.8),
         ("boulder_b", 3731, -1, 4.0, 60, 1.1), ("boulder_c", 3996.5, -1, 3.6, 10, 0.75), ("boulder_d", 3998.5, -1, 2.6, 240, 1.2), ("boulder_a", 4000, -1, 5.2, 170, 0.9))


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def stretches(land):
    """Each piece's place at the wall, the ways along the wall and behind it, its height, and its metre of the lap. The wall isn't
    beside the road everywhere, so its own line counts."""
    for start, end, side in CUTS:
        metres = np.arange(start - 6, end + 7)
        line = np.array([land.beside(d, side, 0)[0] for d in metres])
        far = np.r_[0, np.cumsum(np.hypot(*np.diff(line, axis=0).T))]
        at = lambda s: np.array([np.interp(s, far, line[:, i]) for i in (0, 1)])
        for s in np.arange(far[6], far[-7], STEP):
            way = (at(s + 2.5) - at(s - 2.5)) * side
            way /= np.hypot(*way)
            away = np.array([-way[1], way[0]])
            foot = at(s)
            yield foot, way, away, land.height(foot)[0], np.interp(s, far, metres), side


def bank_at(land, piece, along=ALONG, behind=BEHIND):
    foot, way, away, low, *_ = piece
    xy = foot + np.asarray(along)[:, None, None] * way + np.asarray(behind)[None, :, None] * away
    return land.height(xy.reshape(-1, 2)).reshape(len(along), len(behind)) - low


def fitted(bank, there, sizes=np.linspace(0.8, 1.25, 7), shifts=(-0.15, 0.1, 0.3)):
    """The best of the kit's pieces for this one of the land: how uneven it is on it, its number, size, m further back and m higher."""
    x, y = np.arange(-2.2, 2.21, 0.55), np.arange(1.0, 6.01, 0.5)
    get = lambda grid, x, y: map_coordinates(grid, [(x + 3) / 1.5, (y - 0.5) / 0.5], order=1, mode="nearest")
    xs, ys = np.meshgrid(x, y, indexing="ij")
    land = get(bank, xs, ys)
    # Only the face counts, and not the land behind its edge.
    face = (land > 0.25) & (get(bank, xs, ys + 0.7) - land > 0.25)
    if not face.any():
        face = land >= np.median(land)
    best = None
    for number, piece in enumerate(there):
        for size in sizes:
            for shift in shifts:
                off = (land - size * get(piece, xs / size, (ys - shift) / size))[face]
                # A piece may be somewhat larger or smaller, and rather not.
                much = np.ptp(off) + 0.15 * abs(size - 1)
                if best is None or much < best[0]:
                    best = (much, number, size, shift, off.max() - SPARE)
    return best


def pieces(land):
    text = files.constants(files.HERE / "kits/rock.py")["BANKS"]
    return [np.array(line.split(), float).reshape(len(ALONG), len(BEHIND)) / 100 for line in text.strip().splitlines()]


def place(land):
    out, there, tops = [], pieces(land), []
    turned = lambda way: np.arctan2(way[1], way[0])
    for piece in stretches(land):
        foot, way, away, low, metre, side = piece
        bank = bank_at(land, piece)
        much, number, size, shift, up = fitted(bank, there)
        if much > MOST:
            raise Wrong(f"no piece of kits/rock.py fits the bank at {metre:.0f} m, side {side}: it is off by {much:.2f} m")
        row = lambda name: np.array([[land.kind(name), *(foot + away * shift), low + up, turned(way), size, land.rng.uniform(0.94, 1.06), 0]])
        out.append(row(f"rock/face_{number:02}"))
        if side == NET[2] and NET[0] <= metre <= NET[1]:
            out.append(row(f"rock/net_{number:02}"))
        # Where the bank gets level, to plant what grows there.
        fine = np.arange(1, 8, 0.25)
        for x in np.arange(-2, 2.1, 0.8):
            z = bank_at(land, piece, (x,), fine)[0]
            steep = np.flatnonzero(np.gradient(z, 0.25) > 0.75)
            tops.append((foot + way * x, way, away, fine[steep[-1]] if len(steep) else 1.5))
    for low, high, size, share in ((0.9, 1.7, 1.35, 0.9), (1.7, 2.8, 1.5, 0.8)):
        chosen = [one for one in tops if land.rng.random() < share]
        xy = np.array([foot + away * (edge + land.rng.uniform(low, high)) for foot, _, away, edge in chosen])
        out.append(land.rows(land.rng.choice(land.kinds("grass/long_"), len(xy)), xy, land.rng.uniform(0.8, 1.2, len(xy)) * size, 0.03))
    # Ferns on ledges, mostly low and where it is damp, and a few shrubs at the edge.
    chosen = [one for one in tops if land.rng.random() < 0.13]
    for foot, _, away, edge in chosen:
        at = 1.0 + land.rng.beta(1.2, 1.4) * max(edge - 1.2, 0.2)
        fern = land.rows(land.rng.choice(land.kinds("undergrowth/fern_")), [foot + away * at], land.rng.uniform(0.7, 1.25), 0.0)
        # On the rock, which lies before the land.
        fern[:, 1:3] -= away * 0.30
        fern[:, 3] += 0.22
        out.append(fern)
    for d, side, letter in SCREE:
        out.append(land.put("rock/scree_" + letter, d, side, 0.42, land.rng.uniform(-4, 4), sunk=0.05))
    for name, d, side, back, turn, size in LOOSE:
        out.append(land.put("rock/" + name, d, side, back, turn, size, sunk=0.12, reach=0.4 * size))
    return out
