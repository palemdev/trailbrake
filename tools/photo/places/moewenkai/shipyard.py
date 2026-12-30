"""The shipyard: at the ship in its dock, in the open yard before its bow, along the straight behind it, and between the halls.

Places are those of the map in m. From the road one sees over the walls only what is higher than a man, so racks, panels and
parts of ships stand near the road, and what is low lies further back or between them. A way for vehicles stays free from the
gate at the halls to the bow, and along the straight.
"""
import numpy as np

KITS = ("shipyard",)

# The ship lies with its bow to the north, from y 306 to 371, and is 17 m wide. Its crane has legs at 470 and 504.
DOCK, NORTH, EAST, SOUTH, WEST = 487.0, 90, 0, -90, 180
# What it is, where, and to which way of the map its front looks, in degrees from x to y.
THINGS = [
    # Before the bow, west of the way, which goes from the gate at (482, 452) to (487, 374)
    ("cabin", 472.6, 450.5, 5), ("bottles", 472.8, 443.6, 3), ("rack", 474.6, 433.0, 62), ("crane", 471.0, 427.4, SOUTH + 4), ("plates_a", 475.6, 422.6, 86), ("plates_b", 475.9, 418.6, 93),
    ("sections", 475.0, 411.4, 66), ("welding", 474.5, 402.4, 62), ("trolley", 479.6, 406.2, 20), ("baulks", 471.0, 395.6, 12), ("baulks", 474.3, 395.2, 7), ("skip", 471.6, 388.6, 84),
    # East of it, up to the wall
    ("propeller", 496.0, 408.4, 62), ("anchor", 494.4, 399.6, 118), ("anchor", 497.8, 398.0, 124), ("chain", 503.0, 396.8, 100), ("block", 508.6, 391.2, 66), ("panel", 496.6, 388.4, 74),
    ("keel", 495.8, 381.6, 88), ("drums", 503.6, 383.6, 70), ("barriers", 493.6, 415.8, 64), ("trolley", 512.6, 385.0, 160), ("welding", 509.4, 382.0, 250),
    # Beside the ship
    ("keel", 474.4, 366.0, 90), ("bench", 499.0, 365.2, 80), ("bottles", 501.8, 372.0, 95), ("trolley", 473.6, 358.0, 200), ("skip", 502.0, 361.0, 4), ("barriers_red", 487.0, 376.4, 88),
    ("plates_b", 512.4, 344.0, 6), ("plates_a", 512.2, 334.0, 2), ("cabin_green", 513.0, 322.0, 12),
    # Along the straight, with a way behind them
    ("rack", 536.4, 355.0, 22), ("plates_a", 537.4, 346.4, 6), ("block", 536.8, 337.0, 18), ("welding", 538.2, 329.4, 8), ("sections", 537.6, 320.4, 24), ("keel", 538.4, 313.4, 10),
    ("panel", 537.6, 305.6, 40), ("baulks", 541.4, 298.4, 5), ("bench", 541.2, 325.4, 184), ("trolley", 541.0, 341.8, 100), ("barriers", 543.2, 362.8, 14),
    # On the left between the halls, with a way through at 519
    ("cabin_green", 510.6, 446.0, 232), ("bottles", 505.6, 450.4, 232), ("chain", 511.4, 437.6, 228), ("anchor", 507.4, 441.8, 200), ("drums", 526.4, 434.6, 214), ("baulks", 529.2, 438.4, 20),
    ("skip", 524.0, 443.6, 226), ("barriers_red", 516.6, 431.6, 224),
]
# What lies on the ground, with its way in degrees, and its size.
STAINS = [
    ("rust", 477.8, 429.6, 20, 1.0), ("plates", 479.8, 420.4, 90, 0.9), ("rust", 478.8, 411.6, 130, 0.8), ("work", 475.6, 401.0, 60, 0.9), ("oil", 485.2, 436.0, 5, 1.0), ("oil", 486.6, 398.0, 2, 1.1), ("oil", 484.6, 416.6, 178, 1.2),
    ("rust", 496.4, 398.4, 70, 1.1), ("rust", 502.6, 396.6, 200, 0.9), ("work", 508.4, 387.0, 10, 1.1), ("work", 496.8, 391.4, 100, 0.9), ("rust", 500.0, 404.0, 310, 0.7), ("plates", 503.0, 389.8, 70, 0.8), ("rust", 489.4, 385.6, 250, 0.9),
    ("rust", 487.0, 373.0, 40, 1.0), ("rust", 500.6, 352.0, 0, 0.8), ("work", 500.2, 338.0, 30, 0.8), ("rust", 473.0, 344.0, 80, 0.8), ("work", 473.6, 326.0, 200, 0.9), ("oil", 508.0, 350.0, 90, 1.0),
    ("rust", 540.4, 354.0, 20, 0.9), ("plates", 541.0, 346.4, 92, 0.7), ("work", 541.0, 334.6, 50, 1.0), ("rust", 541.4, 320.0, 160, 0.9), ("work", 540.8, 307.6, 0, 0.8), ("oil", 534.0, 296.0, 10, 1.0),
    ("rust", 511.0, 437.0, 220, 0.9), ("oil", 518.4, 441.0, 40, 1.0), ("rust", 524.8, 441.0, 100, 0.8),
]
# Concrete where the map has grass: from x, from y, and how many slabs of 11 m to the east and to the north.
FLOORS = [(465.5, 303.5, 4, 7), (509.5, 303.5, 2, 6)]


def rows_of(land, name, x, y, front, size=1.0, sunk=0.02):
    """Its front looks to -y, so `front` is a quarter ahead of its turn. What is on a slab stands higher than the land."""
    if any(fx < x < fx + 11 * nx and fy < y < fy + 11 * ny for fx, fy, nx, ny in FLOORS):
        sunk -= 0.06
    return land.rows(land.kind("shipyard/" + name), [(x, y)], size, sunk, np.radians(front + 90), (0.96, 1.04))


def floors():
    return [(x + 11 * i + 5.5, y + 11 * j + 5.5) for x, y, nx, ny in FLOORS for i in range(nx) for j in range(ny)]


def clear(land):
    for x, y in floors():
        land.keep_free((x, y), 9)
    for _, x, y, *_ in THINGS:
        land.keep_free((x, y), 5)


def place(land):
    out = [rows_of(land, *one) for one in THINGS]
    # Both sides of the ship, four pieces each, whose fronts look away from it.
    for side, front in ((1, EAST), (-1, WEST)):
        for i, kind in enumerate("abca" if side > 0 else "caba"):
            out.append(rows_of(land, "scaffold_" + kind, DOCK + side * 10.75, 317.6 + 10.8 * i, front))
    slabs = np.array(floors())
    out.append(land.rows(land.kind("shipyard/floor"), slabs, 1.0, 0.0, np.zeros(len(slabs)), (0.93, 1.05)))
    out += [rows_of(land, "stain_" + name, x, y, turn, size, -0.012) for name, x, y, turn, size in STAINS]
    return np.concatenate(out)
