"""The town's trees, where the track has its own at the other qualities too: limes in streets and gardens, planes on the squares and
by the sea, some pines further out, and shrubs for its bushes. Where one stands in paving, there is a grate round its foot."""
import numpy as np

KITS = ("green", "trees")
# In m, the old ones at size 1, and the new ones.
OLD, LIME, PLANE = 15.0, 13.0, 14.0
# From here to there on the lap is the sea front, whose trees are planes.
SEA = (2560, 3100)


def place(land):
    rng, trees = land.rng, land.trees
    here = land.cell_of(trees[:, 1:3])
    trees = trees[(land.away_from(land.sight)[here] > 3) & (land.away_from(land.built)[here] > 3)]
    here = land.cell_of(trees[:, 1:3])
    kind, xy, at, behind = trees[:, 0].astype(int), trees[:, 1:3], land.at[here], land.behind[here]
    paved = land.is_made_of(xy, "paving", "asphalt")
    limes, planes, pines = land.kinds("green/lime_"), land.kinds("green/plane_"), [land.kind("trees/pine_a"), land.kind("trees/pine_b")]
    # Conifers only where no street is near. All others are of the town.
    is_pine = (kind < 4) & (behind > 45) & ~paved
    is_plane = ((at > SEA[0]) & (at < SEA[1])) | (paved & (land.noise(60, 24)[here] > 0.5))
    is_plane ^= rng.random(len(trees)) < 0.12
    broad = kind < 8
    new = np.where(is_plane, rng.choice(planes, len(trees)), rng.choice(limes, len(trees)))
    new = np.where(is_pine, rng.choice(pines, len(trees)), new)
    size = trees[:, 5] * np.where(is_pine, 1.0, OLD / np.where(is_plane, PLANE, LIME)) * np.where((kind < 4) & ~is_pine, 0.8, 1.0)
    tall = np.column_stack([new, trees[:, 1:5], np.clip(size, 0.5, 1.45), rng.uniform(0.88, 1.10, len(trees)), np.zeros(len(trees))])[broad]
    bushes = (kind == 8) | (kind == 9)
    low = land.rows(rng.choice(land.kinds("green/shrub_") * 3 + land.kinds("green/bloom_"), bushes.sum()), xy[bushes], np.clip(trees[bushes, 5] * 1.1, 0.7, 2.0), 0.03)
    # Only where one can see them.
    feet = broad & paved & ~is_pine & (behind < 45)
    grates = land.rows(land.kind("green/grate"), xy[feet], 1.0, 0.0, land.rng.integers(4, size=feet.sum()) * np.pi / 2)
    return [tall, low, grates]
