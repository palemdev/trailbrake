"""The numbers that bind the shape, read from the car file, and the few that come from the game's code."""

import math
import os
from types import SimpleNamespace

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", "..", ".."))
CAR_FILE = os.path.join(ROOT, "content", "cars", "roadster.car")
GRAVITY = 9.81

# game/view/src/all/cabin.rs, from the car's centre of mass and the ground.
EYES = (-0.17, 0.33, 1.09)
HEAD = (-0.27, 0.33, 1.03)
SEAT = 0.33
# cabin.rs: the front of the cockpit is 0.60 m behind the front axle, and the wheel 0.33 m behind that.
STEERING_WHEEL = (1.245 - 0.60 - 0.33, 0.33, 0.695)
STEERING_WHEEL_RADIUS = 0.165
STEERING_WHEEL_LEAN = 0.38
# game/view/src/all/camera.rs, onboard(): the camera above the bonnet, whose x is from the front axle.
BONNET_CAMERA = (1.245 - 0.42, 0.0, 1.00)


def read(path=CAR_FILE):
    """The sections of a car file. A value is a number, a list of numbers, or a list of pairs."""
    sections, own = {}, None
    with open(path, encoding="utf-8") as file:
        for line in file:
            line = line.strip()
            if not line or line.startswith("#"):
                continue
            if line.startswith("["):
                own = sections.setdefault(line.strip("[]"), {})
                continue
            name, value = (part.strip() for part in line.split("=", 1))
            parts = [[float(n) for n in part.split(":")] for part in value.split(",")]
            parts = [part[0] if len(part) == 1 else tuple(part) for part in parts]
            own[name] = parts[0] if len(parts) == 1 else parts
    return sections


def along(table, x):
    """Straight between the pairs of a table."""
    for (a, before), (b, after) in zip(table, table[1:]):
        if x <= b:
            share = max(0.0, (x - a) / (b - a))
            return before + share * (after - before)
    return table[-1][1]


def car():
    """What the shape needs. Heights are above the ground when the car stands on it, and x is from the centre of mass."""
    file = read()
    chassis, body, front, rear = file["chassis"], file["body"], file["front_axle"], file["rear_axle"]
    wheelbase = front["position"] - rear["position"]

    def axle(own, other):
        # sim/chassis/src/all/geometry.rs, hub(): the tyre sinks under what it carries.
        load = 0.5 * chassis["sprung_mass"] * abs(other["position"]) / wheelbase * GRAVITY + own["unsprung_mass"] * GRAVITY
        sink = load / own["tyre_stiffness"]
        return SimpleNamespace(
            x=own["position"],
            y=0.5 * own["track"],
            z=own["tyre_radius"] - sink,
            radius=own["tyre_radius"],
            width=own["tyre_width"],
            bump=own["bump_travel"],
            camber=own["camber"],
            toe=own["toe"],
        )

    return SimpleNamespace(
        front=axle(front, rear),
        rear=axle(rear, front),
        wheelbase=wheelbase,
        mass_height=chassis["mass_height"],
        lock=chassis["steering_lock"],
        ackermann=chassis["ackermann"],
        caster=chassis["steering_trail"] / front["tyre_radius"],
        body=SimpleNamespace(**body),
    )


def steered(car, mean, side):
    """How far a front wheel points to the left and leans to the left, in rad, as in geometry.rs, steered()."""
    share = side * car.ackermann * car.front.y / car.wheelbase
    sin, cos = math.sin(mean), math.cos(mean)
    steer = mean + math.atan2(share * sin * sin, 1 - share * sin * cos)
    return steer, car.caster * math.sin(steer)
