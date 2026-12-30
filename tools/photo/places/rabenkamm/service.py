"""The race's vehicles at the Rabenkamm: race trucks on the level ground left of the start straight, and helpers behind the walls."""
KITS = ("service",)

NOSE_TO_TRACK, TAIL_TO_TRACK = -90, 90
# In two groups, with lanes between them. An awning reaches 5.5 m towards smaller `d`, to those who come along the straight.
PADDOCK = [("transporter_red", 4648, NOSE_TO_TRACK), ("transporter_blue", 4656.5, NOSE_TO_TRACK), ("transporter_open", 4672, NOSE_TO_TRACK),
           ("transporter_red", 4688, TAIL_TO_TRACK), ("transporter_blue", 4696, NOSE_TO_TRACK), ("transporter_open", 4712, NOSE_TO_TRACK)]


def place(land):
    out = [land.put("service/" + name, d, 1, 56 + 0.7 * (i % 3), turn + 1.5 * (-1) ** i) for i, (name, d, turn) in enumerate(PADDOCK)]
    out.append(land.put("service/transporter_red", 4742, 1, 52, 3))
    # Each at a marshals' post, or where a way leads to the track, and on level ground.
    for name, d, side, back, turn in (("fire_engine", 4440, -1, 8.5, 0), ("fire_engine", 2900, 1, 7, 4), ("ambulance", 2098, -1, 7.5, 3), ("ambulance", 2880, -1, 7, -4),
                                      ("recovery", 1080, -1, 6.5, 180), ("recovery", 3380, 1, 6, 2), ("course_car", 120, 1, 4.5, 2)):
        out.append(land.put("service/" + name, d, side, back, turn))
    return out


def clear(land):
    for _, d, _ in PADDOCK:
        for back in (50, 60):
            land.keep_free(land.beside(d, 1, back)[0], 7)
