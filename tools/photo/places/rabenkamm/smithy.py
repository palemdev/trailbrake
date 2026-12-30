"""The hammer smithy at the outside of Schmiede. Its wheel looks to where the cars come from, which is where the afternoon's light falls."""
import numpy as np

KITS = ("smithy",)

AT, BACK, TURN = 2690, 16.0, -18.0  # m along the track, m behind its wall, and degrees


def clear(land):
    middle, along, away = land.beside(AT, -1, BACK)
    for x, y, reach in ((0, 4, 15), (-9, 0, 9), (9, 0, 9), (6, 16, 9), (8, 24, 9), (0, -9, 9), (-9, -9, 7), (9, -9, 7)):
        land.keep_free(middle + along * x + away * y, reach)


def place(land):
    return [land.put("smithy/smithy", AT, -1, BACK, TURN)]


def ground(paint):
    """The yard, trodden bare and black with coal dust, and a way along the wheel to the bank."""
    middle, along, away = paint.land.beside(AT, -1, BACK)
    c, s = np.cos(np.radians(TURN)), np.sin(np.radians(TURN))
    # The kit's x and y in the world.
    x_, y_ = c * along + s * away, c * away - s * along
    at = lambda x, y: middle + x_ * x + y_ * y
    q = np.arange(28) / 28 * 2 * np.pi
    edge = 1 + 0.08 * np.sin(3 * q + 1) + 0.06 * np.sin(7 * q)
    paint.area([at(-2.0 + 12.0 * r * np.cos(t), 0.6 + 7.6 * r * np.sin(t)) for t, r in zip(q, edge)], "ploughed", soft=2.0, colour=(0.105, 0.084, 0.062), much=0.85)
    paint.area([at(-1.5 + 8.0 * r * np.cos(t), -0.6 + 4.6 * r * np.sin(t)) for t, r in zip(q, edge)], "ploughed", soft=2.5, colour=(0.050, 0.044, 0.038), much=0.85)
    paint.line([at(9.6, -3), at(9.9, 6), at(10.2, 14), at(9.4, 17.5)], 1.6, "ploughed", soft=1.0, colour=(0.120, 0.094, 0.066), much=0.7)
