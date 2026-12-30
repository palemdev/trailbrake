"""What lies beside marshals' posts, and in paddocks: cabinet, barrel, concrete block and old tyres."""
import numpy as np

from lib.shapes import together
from lib.solids import Solids


def make(k):
    m, kinds = Solids(k), {}
    picture = lambda folder, file: k.add_sheet(k.squared(folder, "textures", file))
    kinds["cabinet"] = m.model("utility_box_01", ["utility_box_01_box_low"], picture("utility_box_01", "utility_box_01_diff_1k.jpg"), (900, 200), 1.15, afar=False)
    kinds["barrel"] = m.model("Barrel_01", ["Barrel_01"], picture("Barrel_01", "Barrel_01_explosive_diff_1k.png"), (700, 160), afar=False)
    kinds["block"] = m.model("concrete_road_barrier", ["concrete_road_barrier_LOD3"], picture("concrete_road_barrier", "concrete_road_barrier_diff_1k.jpg"), (1100, 220), 1.1, (1.5, 1.5, 1.5), afar=False)
    # Five old tyres on each other.
    tyre = m.model("old_tyre", ["old_tyre"], picture("old_tyre", "old_tyre_diff_1k.jpg"), (900, 160), 1.0, (2.0, 2.0, 2.0), afar=False)
    kinds["tyres"] = [None if one is None else stacked(one) for one in tyre]
    return kinds


def stacked(one):
    """A tyre that stands, laid down four times."""
    corners, triangles = one
    out = []
    thick = np.ptp(corners[:, 1])
    middle = (corners[:, 2].min() + corners[:, 2].max()) / 2
    for i in range(4):
        c = corners.copy()
        q = 1.7 * i
        x, z, up = corners[:, 0], corners[:, 2] - middle, corners[:, 1] - corners[:, 1].min()
        c[:, 0], c[:, 1], c[:, 2] = np.cos(q) * x - np.sin(q) * z + 0.03 * np.sin(5 * i), np.sin(q) * x + np.cos(q) * z, up + i * thick
        nx, nz, nup = corners[:, 5], corners[:, 7], corners[:, 6]
        c[:, 5], c[:, 6], c[:, 7] = np.cos(q) * nx - np.sin(q) * nz, np.sin(q) * nx + np.cos(q) * nz, nup
        c[:, 8] = 0.55 + 0.1 * i
        out.append((c, triangles))
    return together(out)
