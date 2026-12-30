"""The race's vehicles at the Möwenkai: race trucks on the quay before the first houses, and helpers behind the walls."""
KITS = ("service",)

# There the right side of a truck looks to smaller `d` if its tail is to the track, so that the awnings are open to those who come.
NOSE_TO_TRACK, TAIL_TO_TRACK = -90, 90
QUAY = [("transporter_blue", 3150, NOSE_TO_TRACK), ("transporter_red", 3158.5, NOSE_TO_TRACK), ("transporter_open", 3176, TAIL_TO_TRACK),
        ("transporter_red", 3192, TAIL_TO_TRACK), ("transporter_blue", 3200, NOSE_TO_TRACK),
        ("transporter_open", 3310, TAIL_TO_TRACK), ("transporter_blue", 3326, NOSE_TO_TRACK), ("transporter_red", 3334, NOSE_TO_TRACK)]


def place(land):
    out = [land.put("service/" + name, d, -1, 33.7, turn + 0.6 * (-1) ** i) for i, (name, d, turn) in enumerate(QUAY)]
    for name, d, side, back, turn in (("ambulance", 2380, 1, 4.0, 180), ("ambulance", 3118, -1, 6, 2), ("fire_engine", 2490, -1, 4.5, 180),
                                      ("recovery", 2345, -1, 4.0, 180), ("recovery", 3096, 1, 6, 0), ("course_car", 112, -1, 5, 180)):
        out.append(land.put("service/" + name, d, side, back, turn))
    return out
