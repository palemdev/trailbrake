"""The race's vehicles at the Möwenkai: race trucks on the quay before the first houses, and helpers behind the walls."""
import numpy as np

from lib.files import Wrong

KITS = ("service",)

# Where a vehicle's wheels stand: m before its middle for each axle, and m to each side.
AXLES = {"transporter": ((6.78, 3.05, -3.48, -4.79, -6.1), 1.1), "ambulance": ((1.75, -1.71), 0.87), "course_car": ((1.44, -1.28), 0.77), "fire_engine": ((2.42, -2.1), 1.1), "recovery": ((2.6, -1.85), 1.05)}
LEVEL = 0.05


def stand(land, name, d, side, back, turn):
    """With all wheels on the ground, which has to be level there: a vehicle is never tilted."""
    foot, way, _ = land.beside(d, side, back)
    turn = np.arctan2(way[1], way[0]) + np.radians(turn)
    along = np.array([np.cos(turn), np.sin(turn)])
    axles, half = AXLES[name.split("_")[0] if name.startswith("transporter") else name]
    ground = land.height([foot + along * x + np.array([-along[1], along[0]]) * y for x in axles for y in (-half, half)])
    if np.ptp(ground) > LEVEL:
        raise Wrong(f"service/{name} at {d} m: the ground under its wheels varies by {100 * np.ptp(ground):.0f} cm")
    return land.rows(land.kind("service/" + name), [foot], 1.0, land.height(foot)[0] - (ground.min() + ground.max()) / 2 + 0.005, turn, (0.97, 1.03))

# There the right side of a truck looks to smaller `d` if its tail is to the track, so that the awnings are open to those who come.
NOSE_TO_TRACK, TAIL_TO_TRACK = -90, 90
QUAY = [("transporter_blue", 3150, NOSE_TO_TRACK), ("transporter_red", 3158.5, NOSE_TO_TRACK), ("transporter_open", 3176, TAIL_TO_TRACK),
        ("transporter_red", 3192, TAIL_TO_TRACK), ("transporter_blue", 3200, NOSE_TO_TRACK),
        ("transporter_open", 3310, TAIL_TO_TRACK), ("transporter_blue", 3326, NOSE_TO_TRACK), ("transporter_red", 3334, NOSE_TO_TRACK)]


def place(land):
    out = [stand(land, name, d, -1, 33.7, turn + 0.6 * (-1) ** i) for i, (name, d, turn) in enumerate(QUAY)]
    for name, d, side, back, turn in (("ambulance", 2380, 1, 4.0, 180), ("ambulance", 3118, -1, 6, 2), ("fire_engine", 2490, -1, 4.5, 180),
                                      ("recovery", 2345, -1, 4.0, 180), ("recovery", 3096, 1, 6, 0), ("course_car", 2720, -1, 4, 180)):
        out.append(stand(land, name, d, side, back, turn))
    return out
