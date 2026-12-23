"""Two bucket seats with padded inserts, and the straps that lie on the empty one."""

import numpy as np

from . import soft, surface
from .dimensions import SEAT
from .surface import FROM_ABOVE, FROM_AHEAD, Mesh, Outline, clip, joined, rounded, rounded_edge


def build(add):
    shell = solid()
    dense = soft.skin(shell, (-0.68, -0.29, 0.14), (0.27, 0.29, 1.02), 0.009)
    pads, seat = [], surface.thin(dense, 940, is_skin=False)
    # From below upwards: across the back, and then along the cushion.
    for low, high, half, near in ((0.375, 0.447, 0.130, 0.132), (0.455, 0.527, 0.132, 0.135), (0.535, 0.607, 0.135, 0.136), (0.615, 0.687, 0.136, 0.130)):
        line = rounded([(-half, low), (half, low), (near, high), (-near, high)], 0.018, 0.006)
        pads.append(pad(dense, Outline(line, *FROM_AHEAD, lambda p: (p[:, 0] > -0.50) & (p[:, 2] > 0.34))))
    for back, ahead in ((-0.200, -0.115), (-0.107, -0.022), (-0.014, 0.071)):
        line = rounded([(back, -0.128), (ahead, -0.128), (ahead, 0.128), (back, 0.128)], 0.018, 0.006)
        pads.append(pad(dense, Outline(line, *FROM_ABOVE, lambda p: p[:, 2] > 0.26)))
    head = Outline(rounded([(-0.075, 0.835), (0.075, 0.835), (0.066, 0.905), (-0.066, 0.905)], 0.02, 0.006), *FROM_AHEAD, lambda p: p[:, 0] > -0.525)
    pads.append(pad(dense, head))
    for y in (-SEAT, SEAT):
        add("cabin", "leather", seat.moved((0, y, 0)), False)
        add("cabin", "cloth", joined(pads).moved((0, y, 0)), False)
    straps(add, shell)


def pad(dense, outline):
    """A soft piece of cloth that stands out of the seat a little."""
    facing = np.where(dense.normals @ np.array([0.7, 0, 0.7]) > 0.15, -outline.at(dense), -9.0)
    piece = surface.thin(clip(dense, facing), 22, 0.0025)
    lifted = Mesh(piece.points + 0.0055 * piece.normals, piece.triangles, piece.normals)
    edges = [surface.roll(lifted, line, rounded_edge(0.005, 0.009, 1)) for line in surface.chains(surface.borders(lifted))]
    return joined([lifted, *edges])


def solid():
    """Around y = 0. The driver sits in it, so the back has to stay behind the driver's."""
    back = soft.leaning(0.5 * np.pi + 0.29)
    parts = [
        soft.block((-0.085, 0, 0.268), (0.225, 0.190, 0.055), 0.045, soft.leaning(0.10)),
        soft.block((-0.425, 0, 0.560), (0.290, 0.190, 0.045), 0.040, back),
        soft.block((-0.535, 0, 0.862), (0.090, 0.105, 0.040), 0.036, back),
    ]
    for side in (-1, 1):
        parts.append(soft.capsule((-0.26, 0.190 * side, 0.310), (0.095, 0.196 * side, 0.338), 0.044, 0.040))
        parts.append(soft.capsule((-0.285, 0.200 * side, 0.345), (-0.330, 0.216 * side, 0.560), 0.040, 0.043))
        parts.append(soft.capsule((-0.330, 0.216 * side, 0.560), (-0.440, 0.198 * side, 0.745), 0.043, 0.038))
    shell = soft.melted(parts, 0.050)
    # Two slots for the straps.
    for side in (-1, 1):
        shell = soft.without(shell, soft.block((-0.500, 0.072 * side, 0.782), (0.070, 0.031, 0.013), 0.010, soft.leaning(0.1)), 0.012)
    return shell


def straps(add, shell):
    """Of the passenger, who isn't there. They lie on the seat, with the buckle on the cushion."""
    found = []
    for side in (-1, 1):
        over = [(-0.475, 0.072, 0.775), (-0.440, 0.072, 0.68), (-0.385, 0.075, 0.52), (-0.325, 0.080, 0.36), (-0.245, 0.080, 0.335), (-0.150, 0.045, 0.335), (-0.095, 0.022, 0.335)]
        found.append(soft.ribbon(shell, [np.array(p) * (1, side, 1) for p in over], (0, 1, 0), 0.046, 0.0085, 18))
        lap = [(-0.245, 0.140, 0.350), (-0.180, 0.095, 0.335), (-0.095, 0.024, 0.335)]
        found.append(soft.ribbon(shell, [np.array(p) * (1, side, 1) for p in lap], (1, 0.35 * side, 0), 0.044, 0.0085, 8))
    add("cabin", "belt", joined(found).moved((0, -SEAT, 0)), False)
    place = soft.onto(shell, [(-0.095, 0, 0.335)], 0.012)[0] + (0, -SEAT, 0)
    add("cabin", "steel", soft.skin(soft.block(place, (0.030, 0.030, 0.009), 0.007), place - 0.045, place + 0.045, 0.004, 60), False)
