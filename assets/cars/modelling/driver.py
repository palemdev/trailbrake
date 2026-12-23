"""The driver: a soft body in a race suit, with hands that hold the wheel, feet at the pedals, and a helmet.

The cockpit camera hides all of it, so it is made for those who look at the car from outside.
"""

import numpy as np

from . import soft, surface
from .dimensions import HEAD, SEAT, STEERING_WHEEL, STEERING_WHEEL_RADIUS
from .steering import lean
from .surface import FROM_AHEAD, Mesh, Outline, clip, divided, joined, rounded, rounded_edge

MIDDLE = np.array([0.0, SEAT, 0.0])
# From the driver's middle: along the car, to the left side, and up from the ground.
SHOULDER, ELBOW = (-0.340, 0.160, 0.770), (-0.080, 0.200, 0.600)
HIP, KNEE, ANKLE = (-0.200, 0.085, 0.400), (0.185, 0.128, 0.488), (0.525, 0.105, 0.285)
HEEL, TOE = (0.545, 0.105, 0.222), (0.628, 0.105, 0.322)
# How far the hands are round the wheel from its top, in rad.
GRIP = 1.45


def build(add):
    body = suit()
    cloth = soft.skin(body, (-0.52, SEAT - 0.32, 0.22), (0.60, SEAT + 0.32, 1.01), 0.009, 1840)
    # What the helmet's lining leaves of the neck.
    neck, rest = divided(cloth, cloth.points[:, 2] - 0.868)
    add("driver", "suit", rest, False)
    add("driver", "cloth", neck, False)
    for side in (-1, 1):
        hand, low, high = glove(side)
        add("driver", "leather", soft.skin(hand, low, high, 0.0035, 470), False)
        shoe = soft.melted([soft.capsule(*(at(p, side) for p in (HEEL, TOE)), 0.038, 0.030), soft.capsule(at(ANKLE, side), at(HEEL, side), 0.043, 0.036)], 0.02)
        add("driver", "leather", soft.skin(shoe, at(HEEL, side) - (0.10, 0.07, 0.06), at(TOE, side) + (0.06, 0.07, 0.06), 0.006, 170), False)
    helmet(add)
    # The harness: over the shoulders to the buckle, and round the hips.
    buckle = np.array([-0.165, SEAT, 0.505])
    straps = []
    for side in (-1, 1):
        over = [(-0.42, 0.095, 0.80), (-0.36, 0.090, 0.86), (-0.27, 0.080, 0.80), (-0.18, 0.062, 0.66), (-0.16, 0.024, 0.52)]
        straps.append(soft.ribbon(body, [at(p, side) for p in over], (0, 1, 0), 0.046, 0.004, 14))
        straps.append(soft.ribbon(body, [at(p, side) for p in ((-0.26, 0.175, 0.44), (-0.18, 0.130, 0.49), (-0.15, 0.030, 0.500))], (0, 0.3 * side, 1), 0.044, 0.004, 8))
    add("driver", "belt", joined(straps), False)
    place = soft.onto(body, [buckle], 0.006)[0]
    turn = soft.leaning(0.9)
    add("driver", "steel", soft.skin(soft.block(place, (0.010, 0.030, 0.030), 0.008, turn), place - 0.05, place + 0.05, 0.004, 60), False)


def at(place, side):
    return MIDDLE + np.asarray(place) * (1, side, 1)


def wrist(side):
    palm = on_wheel(side, 0.034, -0.032, -0.012)
    return palm + 0.075 * surface.unit(at(ELBOW, side) - palm)


def on_wheel(side, out, ahead, along=0.0):
    """A place by the rim where a hand holds it: away from the wheel's middle, away from the driver, and up the rim."""
    turn = side * GRIP
    rim = np.array([0, np.sin(turn), np.cos(turn)])
    up = side * np.array([0, -np.cos(turn), np.sin(turn)])
    return np.array(STEERING_WHEEL) + lean() @ (rim * (STEERING_WHEEL_RADIUS + out) + up * along + np.array([ahead, 0, 0]))


def suit():
    trunk = [
        soft.ball(MIDDLE + (-0.235, 0, 0.395), (0.130, 0.170, 0.105)),
        soft.ball(MIDDLE + (-0.275, 0, 0.530), (0.105, 0.148, 0.140)),
        soft.ball(MIDDLE + (-0.320, 0, 0.680), (0.112, 0.172, 0.150), soft.leaning(0.25)),
        soft.capsule(at(SHOULDER, -1), at(SHOULDER, 1), 0.063),
        soft.capsule(MIDDLE + (-0.325, 0, 0.82), MIDDLE + (-0.300, 0, 0.92), 0.066, 0.058),
    ]
    limbs = []
    for side in (-1, 1):
        end = wrist(side)
        elbow = at(ELBOW, side)
        limbs.append(soft.melted([
            soft.capsule(at(SHOULDER, side), elbow, 0.060, 0.046),
            soft.capsule(elbow, end, 0.047, 0.034),
        ], 0.03))
        limbs.append(soft.melted([
            soft.capsule(at(HIP, side), at(KNEE, side), 0.086, 0.060),
            soft.capsule(at(KNEE, side), 0.5 * (at(KNEE, side) + at(ANKLE, side)), 0.060, 0.054),
            soft.capsule(0.5 * (at(KNEE, side) + at(ANKLE, side)), at(ANKLE, side), 0.054, 0.040),
        ], 0.03))
    return soft.melted([soft.melted(trunk, 0.07), *limbs], 0.045)


def glove(side):
    """A closed hand round the rim: four fingers over its far side, and the thumb along it."""
    on = lambda out, ahead, along=0.0: on_wheel(side, out, ahead, along)
    fingers = []
    for along, size in ((0.034, 0.95), (0.0115, 1.0), (-0.0115, 0.98), (-0.0335, 0.88)):
        line = [on(out, ahead, along) for out, ahead in ((0.037, -0.006), (0.024, 0.027), (-0.010, 0.031), (-0.029, 0.010))]
        fingers.append(soft.melted([soft.capsule(a, b, 0.0118 * size, 0.0108 * size) for a, b in zip(line, line[1:])], 0.006))
    palm = soft.capsule(on(0.036, -0.018, 0.026), on(0.036, -0.018, -0.024), 0.026, 0.024)
    heel = soft.capsule(on(0.030, -0.030, 0.0), wrist(side), 0.029, 0.031)
    thumb = soft.melted([soft.capsule(on(0.020, -0.034, 0.012), on(-0.004, -0.030, 0.034), 0.0145, 0.0125), soft.capsule(on(-0.004, -0.030, 0.034), on(-0.012, -0.026, 0.058), 0.0125, 0.011)], 0.008)
    # A cuff over the sleeve.
    way = surface.unit(at(ELBOW, side) - wrist(side))
    cuff = soft.capsule(wrist(side), wrist(side) + 0.045 * way, 0.037, 0.043)
    hand = soft.melted([soft.melted(fingers, 0.004), palm, heel, thumb, cuff], 0.012)
    middle = on(0.02, -0.03)
    return hand, middle - 0.18, middle + 0.12


def helmet(add):
    head = np.array(HEAD)
    shell = soft.melted([
        soft.ball(head + (-0.004, 0, 0.012), (0.146, 0.121, 0.134)),
        soft.ball(head + (0.040, 0, -0.058), (0.108, 0.092, 0.064)),
    ], 0.07)
    shell = soft.without(shell, soft.block(head + (0.0, 0, -0.232), (0.3, 0.3, 0.115), 0.01), 0.02)
    dense = soft.skin(shell, head - 0.19, head + 0.19, 0.006)
    whole = surface.thin(dense, 720, is_skin=False)
    # From the visor over the top and down behind.
    p = whole.points - head
    band = np.where((p[:, 0] < 0) | (p[:, 2] > 0.02), 0.021 - np.abs(p[:, 1]), -1.0)
    stripe, rest = divided(whole, band)
    add("driver", "helmet", rest, False)
    add("driver", "paint", stripe, False)
    # The visor lies on the shell. Its line is drawn on a cylinder round the head.
    p = dense.points - head
    turn = np.arctan2(p[:, 1], p[:, 0] + 0.02)
    flat = Mesh(np.stack([np.zeros(len(p)), 0.13 * turn, p[:, 2]], axis=1), dense.triangles)
    line = rounded([(-0.165, -0.014), (0.0, -0.030), (0.165, -0.014), (0.150, 0.046), (0.0, 0.058), (-0.150, 0.046)], [0.028, 0.4, 0.028, 0.030, 0.5, 0.030])
    for material, grown, most, high in (("dark plastic", 0.006, 90, 0.0012), ("visor", 0.0, 150, 0.0040)):
        far = surface.distance_to(line, flat.points[:, 1:])[0]
        piece = surface.thin(clip(dense, np.where(p[:, 0] > -0.06, grown - far, -9.0)), most, 0.0012)
        lifted = Mesh(piece.points + piece.normals * high, piece.triangles, piece.normals)
        add("driver", material, joined([lifted] + [surface.roll(lifted, chain, [(0, 0, 0), (0.0015, 0.0015, 90), (0.0015, 0.005, 90)] if material == "visor" else [(0, 0, 30), (0.001, 0.003, 60)]) for chain in surface.chains(surface.borders(lifted))]), False)
