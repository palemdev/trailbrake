"""The Falkenbruchring: forest everywhere behind the walls, except in clearings, near buildings and where a camera looks along."""
import numpy as np

# Its kits have no shared surfaces, so their sheets begin right after the ground's. See FORMATS.md.
SURFACES = False
# As the owner approved it. The exact ones would move some plants.
EXACT_WALLS = False


def plan(land):
    # As the owner approved it. The exact heights would move some plants by a few cm.
    land.height = land.rough_height
    # The stands and the pits are in a clearing of their own.
    is_stadium = (land.at > 3380) | (land.at < 215)
    begin = np.where(is_stadium, 24 + 22 * land.noise(60, 11), 6 + 13 * land.noise(45, 12))
    # Every now and then a clearing.
    begin += 46 * np.clip((land.noise(110, 13) - 0.74) / 0.1, 0, 1)
    land.forest_from(begin)
