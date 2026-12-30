"""The hammer smithy at the outside of Schmiede. Its wheel looks to where the cars come from, which is where the afternoon's light falls."""
import numpy as np

KITS = ("smithy", "grass")

AT, BACK, TURN = 2690, 16.0, -18.0  # m along the track, m behind its wall, and degrees


def clear(land):
    middle, along, away = land.beside(AT, -1, BACK)
    for x, y, reach in ((0, 4, 15), (-9, 0, 9), (9, 0, 9), (6, 16, 9), (8, 24, 9), (0, -9, 9), (-9, -9, 7), (9, -9, 7)):
        land.keep_free(middle + along * x + away * y, reach)


def in_world(land):
    """From the kit's x and y to the world's."""
    middle, along, away = land.beside(AT, -1, BACK)
    c, s = np.cos(np.radians(TURN)), np.sin(np.radians(TURN))
    return lambda x, y: middle + (c * along + s * away) * x + (c * away - s * along) * y


# Where grass grows long since nobody treads there, in the kit's x and y: at the foot of walls, along the race and round the bank.
LONG = [((6.4, -0.5), (6.4, 1.6)), ((9.0, -4.4), (9.0, 6.6)), ((6.0, -6.4), (9.2, -6.4)), ((-5.9, 9.4), (6.4, 9.4)), ((-11.1, 1.2), (-11.1, 8.0)), ((-10.8, 8.0), (-6.2, 8.0)), ((6.4, 7.0), (6.4, 9.3)),
        ((6.8, 9.2), (8.4, 9.2)), ((6.8, 12.5), (8.4, 12.5)), ((6.8, 15.6), (8.4, 15.6)), ((1.4, -2.6), (5.6, -2.0)), ((-10.6, -1.9), (-9.0, -2.1)), ((4.8, 18.0), (10.5, 18.0))]


def place(land):
    at = in_world(land)
    tufts, turns = [], []
    way = np.arctan2(*(at(1, 0) - at(0, 0))[::-1])
    for (x0, y0), (x1, y1) in LONG:
        count = max(2, int(np.hypot(x1 - x0, y1 - y0) / 0.85))
        for t in (np.arange(count) + 0.5) / count:
            tufts.append(at(x0 + (x1 - x0) * t + land.rng.uniform(-0.15, 0.15), y0 + (y1 - y0) * t + land.rng.uniform(-0.15, 0.15)))
            turns.append(way + np.arctan2(y1 - y0, x1 - x0) + land.rng.uniform(-0.3, 0.3))
    kinds = land.rng.choice(land.kinds("grass/long_"), len(tufts))
    return [land.put("smithy/smithy", AT, -1, BACK, TURN), land.rows(kinds, tufts, land.rng.uniform(0.8, 1.35, len(tufts)), 0.04, np.array(turns), (0.85, 1.1))]


def ground(paint):
    """The yard, trodden bare and black with coal dust, and a way along the wheel to the bank."""
    at = in_world(paint.land)
    q = np.arange(28) / 28 * 2 * np.pi
    edge = 1 + 0.08 * np.sin(3 * q + 1) + 0.06 * np.sin(7 * q)
    paint.area([at(-2.0 + 12.0 * r * np.cos(t), 0.6 + 7.6 * r * np.sin(t)) for t, r in zip(q, edge)], "ploughed", soft=2.0, colour=(0.105, 0.084, 0.062), much=0.85)
    paint.area([at(-1.5 + 8.0 * r * np.cos(t), -0.6 + 4.6 * r * np.sin(t)) for t, r in zip(q, edge)], "ploughed", soft=2.5, colour=(0.050, 0.044, 0.038), much=0.85)
    paint.line([at(9.6, -3), at(9.9, 6), at(10.2, 14), at(9.4, 17.5)], 1.6, "ploughed", soft=1.0, colour=(0.120, 0.094, 0.066), much=0.7)
