"""The race's vehicles at the Rabenkamm: race trucks on the level ground left of the start straight, and helpers behind the walls."""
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

NOSE_TO_TRACK, TAIL_TO_TRACK = -90, 90
ALONG = 0
# In two groups, with lanes between them. An awning reaches 5.5 m from a truck's right side: towards smaller `d`, to those who come
# along the straight, or to the track.
PADDOCK = [("transporter_red", 4648, 54, NOSE_TO_TRACK), ("transporter_blue", 4656, 56, NOSE_TO_TRACK), ("transporter_open", 4670, 56, NOSE_TO_TRACK),
           ("transporter_red", 4684, 52, TAIL_TO_TRACK), ("transporter_blue", 4692, 48, NOSE_TO_TRACK), ("transporter_open", 4720, 56, ALONG), ("transporter_red", 4742, 52, ALONG)]
# Along the wall, where the land is level and no driver sees them near a braking board: beside the post at 2800 m, and at the start straight.
HELPERS = [("ambulance", 2816, -1, 9, 0), ("fire_engine", 2832, -1, 9, 0), ("recovery", 2904, -1, 7.5, 180), ("ambulance", 2912, 1, 4.5, 0),
           ("fire_engine", 4456, -1, 9, 0), ("recovery", 4456, 1, 9, 0), ("course_car", 4496, 1, 4.5, 0)]


def place(land):
    # None stands quite straight.
    return [stand(land, name, d, 1, back, turn + (-1) ** i) for i, (name, d, back, turn) in enumerate(PADDOCK)] + [stand(land, *one) for one in HELPERS]


def clear(land):
    for _, d, *_ in PADDOCK:
        for back in (50, 60):
            land.keep_free(land.beside(d, 1, back)[0], 7)
