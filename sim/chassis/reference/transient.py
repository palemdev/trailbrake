#!/usr/bin/python3 -I
"""A second model of the chassis, to compare `sim/chassis` with.

    transient.py            prints the table in sim/chassis/src/all/tests/transient.rs
    transient.py check      says how far that table is from a run with half the step

It shares no code with the simulation and gets to the equations another way. The simulation eliminates the wheels'
accelerations by hand and steps with semi-implicit Euler. This one writes down the velocity of each mass and of each
point where a force acts, by the car's ten speeds, and lets linear algebra do the rest (Kane's method):

    sum of m J'J  times  du/dt  =  sum of J'(F - m dJ/dt u)  +  the same for turning

It integrates that with the classical Runge-Kutta method of fourth order. docs/physics/chassis.md has the frames.

The manoeuvre has everything in it at once: a car at 25 m/s that is steered to the left, brakes in front with its
outboard brakes, drives at the rear through shafts, and rolls over a bump on a road that leans.
"""
import sys

import numpy as np

G = 9.81
X, Y, Z = np.eye(3)


class Axle:
    def __init__(self, end, position, track, spring, bump, rebound, bar, roll_centre, brake_slope, drive_slope, mass,
                 stiffness, camber, toe):
        self.end, self.position, self.track, self.spring = end, position, track, spring
        self.bump, self.rebound, self.bar, self.mass, self.stiffness = bump, rebound, bar, mass, stiffness
        self.camber, self.toe = camber, toe
        self.scrub = 2 * roll_centre / track
        self.centre_slope, self.contact_slope = end * drive_slope, end * brake_slope


BODY, INERTIA, HEIGHT = 864.0, np.diag([290.0, 1050.0, 1150.0]), 0.46
RADIUS, TYRE_DAMPING, STOP, STOP_AT = 0.31, 500.0, 150e3, 0.07
FRONT = Axle(1, 1.25, 1.46, 26e3, 1600, 2800, 9000, 0.05, 0.09, -0.06, 32.0, 200e3,
             [(-0.07, 0.002), (0.0, -0.0175), (0.07, -0.042)], 0.002)
REAR = Axle(-1, -1.15, 1.47, 30e3, 1700, 3000, 3000, 0.09, 0.2, 0.05, 36.0, 210e3,
            [(-0.07, 0.0), (0.0, -0.022), (0.07, -0.048)], 0.003)
ACKERMANN, TRAIL = 0.5, 0.02
DRAG, SIDE_DRAG, DRAG_HEIGHT, DOWN_FRONT, DOWN_REAR = 0.38, 1.8, 0.5, 0.08, 0.15
WHEELS = [(FRONT, 1), (FRONT, -1), (REAR, 1), (REAR, -1)]
BASE = FRONT.position - REAR.position
SPIN_INERTIA = 1.0

FRONT.carried = 0.5 * BODY * G * -REAR.position / BASE
REAR.carried = 0.5 * BODY * G * FRONT.position / BASE
for one in (FRONT, REAR):
    one.hub_height = RADIUS - (one.carried + one.mass * G) / one.stiffness


def ground(x, y):
    """Height and normal: 3% higher per metre to the left, and a bump 4 cm high from 10 to 14 m."""
    z, slope = 0.03 * y, 0.0
    if 10 < x < 14:
        z += 0.02 * (1 - np.cos(np.pi / 2 * (x - 10)))
        slope = 0.02 * np.pi / 2 * np.sin(np.pi / 2 * (x - 10))
    normal = np.array([-slope, -0.03, 1.0])
    return z, normal / np.linalg.norm(normal)


def blend(t, start, end):
    s = min(max((t - start) / (end - start), 0), 1)
    return s * s * (3 - 2 * s)


def about(axis, angle):
    """The matrix of a rotation, by Rodrigues."""
    k = np.cross(np.eye(3), axis)
    return np.eye(3) + np.sin(angle) * k + (1 - np.cos(angle)) * k @ k


def jacobian(turn, arm):
    """Of the velocity of a point that is fixed to the body, by the ten speeds: the body's velocity in the world, its
    turning in its own axes, and the four travel speeds."""
    j = np.zeros((3, 10))
    j[:, :3] = np.eye(3)
    for i in range(3):
        j[:, 3 + i] = turn @ np.cross(np.eye(3)[i], arm)
    return j


def rates(t, place, turn, travel, speeds):
    omega, travel_speed = speeds[3:6], speeds[6:]
    mass = np.zeros((10, 10))
    push = np.zeros(10)
    body = jacobian(turn, np.zeros(3))
    mass += BODY * body.T @ body
    mass[3:6, 3:6] += INERTIA
    push += body.T @ (-BODY * G * Z)
    push[3:6] -= np.cross(omega, INERTIA @ omega)

    # The air, in the body's axes.
    wind = turn.T @ speeds[:3]
    fast = np.linalg.norm(wind)
    at = jacobian(turn, np.array([0, 0, DRAG_HEIGHT - HEIGHT]))
    push += at.T @ turn @ (-fast * np.array([DRAG, SIDE_DRAG, DRAG]) * wind)
    for axle, down in ((FRONT, DOWN_FRONT), (REAR, DOWN_REAR)):
        push += jacobian(turn, axle.position * X).T @ turn @ (-down * max(wind[0], 0) ** 2 * Z)

    steering = 0.05 * blend(t, 0.1, 0.25)
    for i, (axle, side) in enumerate(WHEELS):
        slide = np.zeros(10)
        slide[6 + i] = 1
        arm = np.array([axle.position, side * axle.track / 2, axle.hub_height - HEIGHT + travel[i]])
        hub = jacobian(turn, arm) + np.outer(turn @ Z, slide)
        hub_velocity = hub @ speeds
        own = turn @ (np.cross(omega, np.cross(omega, arm)) + 2 * np.cross(omega, Z * travel_speed[i]))
        mass += axle.mass * hub.T @ hub
        push += hub.T @ (-axle.mass * (G * Z + own))

        # Spring, damper, bar and stop.
        other = travel[i ^ 1]
        strut = axle.carried + axle.spring * travel[i] + axle.bar * (travel[i] - other)
        strut += (axle.bump if travel_speed[i] > 0 else axle.rebound) * travel_speed[i]
        strut += STOP * (max(travel[i] - STOP_AT, 0) + min(travel[i] + STOP_AT, 0))
        push -= strut * slide

        # Where the axle points. The steered wheel turns about an axis that leans back by the caster.
        camber = np.interp(travel[i], *zip(*axle.camber))
        slope = (np.interp(travel[i] + 1e-3, *zip(*axle.camber)) - np.interp(travel[i] - 1e-3, *zip(*axle.camber))) / 2e-3
        steer = 0.0
        if axle is FRONT and steering:
            steer = np.arctan(1 / (1 / np.tan(steering) - side * ACKERMANN * axle.track / 2 / BASE))
        lean = side * camber + (TRAIL / RADIUS * np.sin(steer) if axle is FRONT else 0)
        axis = turn @ about(Z, steer - side * axle.toe) @ about(X, -lean) @ Y

        height, normal = ground(*(place + turn @ arm)[:2])
        above = (place + turn @ arm - np.array([*(place + turn @ arm)[:2], height])) @ normal
        squash = RADIUS - above
        load = axle.stiffness * squash - TYRE_DAMPING * min(max(squash / 0.005, 0), 1) * (hub_velocity @ normal)
        load = max(load, 0) if squash > 0 else 0
        push += hub.T @ (load * normal)

        # How the frame that holds the axle turns: with the body, and as the camber changes. The upright also turns
        # about the axle itself, which moves the contact point by `contact_slope` in place of `centre_slope`.
        frame = np.zeros((3, 10))
        frame[:, 3:6] = turn
        frame += np.outer(-side * slope * np.cross(axis, turn @ Z), slide)
        forward = np.cross(axis, normal)
        forward /= np.linalg.norm(forward)
        left = np.cross(normal, forward)
        links = np.outer(turn @ np.array([axle.centre_slope, side * axle.scrub, 0]), slide)

        # The tyre: a side force by the slip angle, and a push that grows from 0. It acts at the ground on a wheel
        # that turns freely about its axle, so its moment about that is the wheel's own.
        radius = min(above, RADIUS)
        carried = turn @ omega - axis * (axis @ turn @ omega)
        sliding = hub_velocity + np.cross(carried, -radius * normal) + links @ speeds
        side_force = -14 * load * (sliding @ left) / (sliding @ forward)
        along = (-900 if axle is FRONT else 400) * blend(t, 0.4, 0.6)
        force = along * forward + side_force * left
        push += (hub + links).T @ force
        moment = np.cross(-radius * normal, force)
        push[3:6] += turn.T @ (moment - axis * (axis @ moment))
        # The aligning moment is about the road's normal, so with camber a little of it is about the axle too. No one
        # tells the powertrain of that, so the body gets it all.
        push[3:6] += turn.T @ normal * (-0.02 * side_force)
        # What brakes and shafts do to the wheel comes back to the body, and through the upright if that holds it.
        # They keep the wheel's spin.
        torque = along * 0.3
        push[3:6] -= turn.T @ axis * torque
        if axle is FRONT:
            push -= torque * (axle.centre_slope - axle.contact_slope) / axle.hub_height * slide
        # The change of the wheel's angular momentum, as its axle turns.
        push -= frame.T @ np.cross(frame @ speeds, axis * SPIN_INERTIA * 25 / 0.3)
    return np.linalg.solve(mass, push)


def run(dt, times):
    place, turn, travel = np.array([0, 0, HEIGHT]), np.eye(3), np.zeros(4)
    # On the leaning road, square to it.
    turn = about(X, np.arctan(0.03))
    place = turn @ place
    speeds = np.zeros(10)
    speeds[0] = 25.0

    def slope(t, y):
        place, turn, travel, speeds = y
        spin = speeds[3:6]
        skew = np.array([[0, -spin[2], spin[1]], [spin[2], 0, -spin[0]], [-spin[1], spin[0], 0]])
        return speeds[:3], turn @ skew, speeds[6:], rates(t, place, turn, travel, speeds)

    def moved(y, k, h):
        return tuple(a + h * b for a, b in zip(y, k))

    y, rows = (place, turn, travel, speeds), []
    for step in range(round(times[-1] / dt)):
        t = step * dt
        a = slope(t, y)
        b = slope(t + dt / 2, moved(y, a, dt / 2))
        c = slope(t + dt / 2, moved(y, b, dt / 2))
        d = slope(t + dt, moved(y, c, dt))
        y = tuple(v + dt / 6 * (p + 2 * q + 2 * r + s) for v, p, q, r, s in zip(y, a, b, c, d))
        if any(abs((step + 1) * dt - at) < dt / 2 for at in times):
            place, turn, travel, speeds = y
            rows.append(np.concatenate([place, speeds[:3], turn @ speeds[3:6], travel]))
    return rows


TIMES = [0.25, 0.5, 0.75, 1.0, 1.5]

if __name__ == "__main__":
    coarse = run(1 / 2000, TIMES)
    if sys.argv[1:] == ["check"]:
        fine = run(1 / 4000, TIMES)
        print("greatest change of any number:", max(np.max(np.abs(a - b)) for a, b in zip(coarse, fine)))
    else:
        for at, row in zip(TIMES, coarse):
            print(f"    ({at}, [" + ", ".join(f"{v:.7f}" for v in row) + "]),")
