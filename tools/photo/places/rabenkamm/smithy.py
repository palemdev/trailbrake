"""The hammer smithy at the outside of Schmiede. Its wheel looks to where the cars come from, which is where the afternoon's light falls."""
KITS = ("smithy",)

AT, BACK, TURN = 2690, 16.0, -18.0  # m along the track, m behind its wall, and degrees


def clear(land):
    middle, along, away = land.beside(AT, -1, BACK)
    for x, y, reach in ((0, 4, 15), (-9, 0, 9), (9, 0, 9), (6, 16, 9), (8, 24, 9), (0, -9, 9), (-9, -9, 7), (9, -9, 7)):
        land.keep_free(middle + along * x + away * y, reach)


def place(land):
    return [land.put("smithy/smithy", AT, -1, BACK, TURN)]
