#!/usr/bin/env python3
"""Checks the simulation against a second model of the car that shares no code with it.

    simlab/check/handling.py SIMLAB [CAR_FILE]

SIMLAB is the program that `tools/rbuild build //simlab` makes. It drives a few manoeuvres (`simlab numbers`), and this
model drives them too, from the same car file. It exits with 1 if they differ by more than the tolerances below.

The model starts from the textbooks and from what the car file's numbers mean. It shares two conventions with the code,
which no textbook settles: a tyre rolls on its radius less a third of what it sinks, and its friction falls in a
straight line with load. So it can't tell whether those two are right. It has a car that slides and yaws on a plane, a
body that heaves, rolls and pitches by small angles on four sprung wheels, tyres by the Magic Formula, and a
differential with dry friction. What it leaves out: large angles, the lift that uneven side forces give through the
links, the weight that shifts as the body moves sideways over the wheels as it rolls (only its roll inertia counts it),
and the engine, whose torque is what holds the speed.
"""

import math
import subprocess
import sys

GRAVITY = 9.81
STEP = 0.00025
CAR_FILE = "content/cars/roadster.car"

# What may differ, in percent of the simulation's own number. The slip angle of the car is the small difference of two
# larger ones, so it has a band in rad.
STEADY, BRAKING, TRANSIENT, LOAD = 5.0, 2.0, 5.0, 3.0
SLIP = 0.003


def read_car(path):
    """Sections of keys, each a number, a list, or a table of (x, y)."""
    car, section = {}, None
    with open(path, encoding="utf-8") as file:
        lines = file.readlines()
    for line in lines:
        line = line.split("#")[0].strip()
        if not line:
            continue
        if line.startswith("["):
            section = car.setdefault(line.strip("[]"), {})
            continue
        key, value = (part.strip() for part in line.split("=", 1))
        if ":" in value:
            section[key] = [tuple(float(n) for n in pair.split(":")) for pair in value.split(",")]
        else:
            numbers = [float(n) for n in value.split(",")]
            section[key] = numbers[0] if len(numbers) == 1 else numbers
    return car


def lookup(table, x):
    if x <= table[0][0]:
        return table[0][1]
    for (x0, y0), (x1, y1) in zip(table, table[1:]):
        if x <= x1:
            return y0 + (y1 - y0) * (x - x0) / (x1 - x0)
    return table[-1][1]


class Tyre:
    """The Magic Formula in each direction. Both share one slip, as a part of the slip where each has its peak."""

    def __init__(self, data):
        self.data = data
        self.forward = self.curve("forward")
        self.left = self.curve("left")

    def curve(self, way):
        grip, stiffness = self.data["grip_" + way], self.data["stiffness_" + way]
        shape, curvature = self.data["shape_" + way], self.data["curvature_" + way]
        # The sine's argument is a quarter turn at the peak.
        wanted, low, high = math.tan(math.pi / 2 / shape), 0.0, 100.0
        for _ in range(80):
            middle = (low + high) / 2
            if middle - curvature * (middle - math.atan(middle)) < wanted:
                low = middle
            else:
                high = middle
        return grip, stiffness, shape, curvature, low

    def forces(self, load, ratio, tangent, camber):
        """Forward, left, and the moment about the vertical axis."""
        if load <= 0:
            return 0.0, 0.0, 0.0
        data = self.data
        loss = 1 - data["load_sensitivity"] * (load / data["nominal_load"] - 1)
        # The thrust of a leaning tyre is that of a little slip.
        tangent += data["camber_thrust"] / data["stiffness_left"] * camber
        shares, scales = [], []
        for (grip, stiffness, shape, curvature, peak), slip in ((self.forward, ratio), (self.left, tangent)):
            steepness = stiffness / (shape * grip * loss)
            shares.append(slip * steepness / peak)
            scales.append(grip * loss * load)
        total = math.hypot(*shares)
        if total < 1e-12:
            return 0.0, 0.0, 0.0
        out = []
        for (_, _, shape, curvature, peak), share, scale in zip((self.forward, self.left), shares, scales):
            x = total * peak
            force = scale * math.sin(shape * math.atan(x - curvature * (x - math.atan(x))))
            out.append(force * share / total)
        trail = data["trail"] * max(0.0, 1 - total)
        return out[0], out[1], -trail * out[1]


class Model:
    """Wheels are front left, front right, rear left, rear right. x is forward, y left and z up."""

    def __init__(self, car, speed):
        chassis, self.power = car["chassis"], car["powertrain"]
        self.chassis = chassis
        self.axles = [car["front_axle"], car["rear_axle"]]
        self.tyres = [Tyre(car["front_tyre"]), Tyre(car["rear_tyre"])]
        front, rear = self.axles
        base = front["position"] - rear["position"]
        body = chassis["sprung_mass"]
        self.mass = body + 2 * front["unsprung_mass"] + 2 * rear["unsprung_mass"]
        # Of the body on each wheel at rest, and how far the tyre then sinks.
        self.static = [body * GRAVITY * -rear["position"] / base / 2, body * GRAVITY * front["position"] / base / 2]
        self.sink = [(s + a["unsprung_mass"] * GRAVITY) / a["tyre_stiffness"] for s, a in zip(self.static, self.axles)]
        self.hub = [a["tyre_radius"] - s for a, s in zip(self.axles, self.sink)]
        roll_axis = front["roll_centre"] + (rear["roll_centre"] - front["roll_centre"]) * front["position"] / base
        self.arm = chassis["mass_height"] - roll_axis
        self.x = [self.axles[i // 2]["position"] for i in range(4)]
        self.y = [(0.5 - i % 2) * self.axles[i // 2]["track"] for i in range(4)]
        self.yaw_inertia = chassis["inertia"][2]
        for i in range(4):
            self.yaw_inertia += self.axles[i // 2]["unsprung_mass"] * (self.x[i] ** 2 + self.y[i] ** 2)

        self.vx, self.vy, self.yaw_rate, self.way = speed, 0.0, 0.0, 0.0
        self.heave = [0.0, 0.0]
        self.roll = [0.0, 0.0]
        # Positive if the nose is down.
        self.pitch = [0.0, 0.0]
        self.wheel = [[0.0, 0.0] for _ in range(4)]
        self.ratio, self.tangent = [0.0] * 4, [0.0] * 4
        self.spin = [speed / self.radius(i, self.sink[i // 2]) for i in range(4)]
        self.loads = [0.0] * 4
        self.gathered = 0.0

    def radius(self, i, sink):
        return self.axles[i // 2]["tyre_radius"] - sink / 3

    def advance(self, steering, drive, brake):
        """One step. `drive` is on the rear axle and `brake` on all wheels, in N m."""
        dt, vx, turning = STEP, self.vx, self.yaw_rate
        travel, rate = [], []
        for i in range(4):
            travel.append(self.wheel[i][0] - (self.heave[0] + self.y[i] * self.roll[0] - self.x[i] * self.pitch[0]))
            rate.append(self.wheel[i][1] - (self.heave[1] + self.y[i] * self.roll[1] - self.x[i] * self.pitch[1]))
        forward, left, moment = [0.0] * 4, [0.0] * 4, 0.0
        loads, springs, along = [], [], []
        for i in range(4):
            axle, tyre, side = self.axles[i // 2], self.tyres[i // 2], 1 - 2 * (i % 2)
            sink = self.sink[i // 2] - self.wheel[i][0]
            load = max(0.0, axle["tyre_stiffness"] * sink - axle["tyre_damping"] * self.wheel[i][1])
            loads.append(load)
            damping = axle["bump_damping"] if rate[i] > 0 else axle["rebound_damping"]
            force = self.static[i // 2] + axle["spring"] * travel[i] + damping * rate[i]
            force += axle["anti_roll"] * (travel[i] - travel[i ^ 1])
            force += axle["stop_stiffness"] * max(0.0, travel[i] - axle["bump_travel"])
            force += axle["stop_stiffness"] * min(0.0, travel[i] + axle["droop_travel"])
            springs.append(force)

            # Toe points the fronts inwards, and a negative camber leans the tops inwards.
            angle = (steering if i < 2 else 0.0) - side * lookup(axle["toe"], travel[i])
            camber = side * lookup(axle["camber"], travel[i]) - self.roll[0]
            sine, cosine = math.sin(angle), math.cos(angle)
            u, v = vx - turning * self.y[i], self.vy + turning * self.x[i]
            rolling, sliding = u * cosine + v * sine, v * cosine - u * sine
            radius = self.radius(i, sink)
            speed = max(abs(rolling), 1.0)
            data = tyre.data
            self.ratio[i] += ((self.spin[i] * radius - rolling) / speed - self.ratio[i]) * min(
                1.0, speed * dt / data["relaxation_forward"])
            self.tangent[i] += (-sliding / speed - self.tangent[i]) * min(1.0, speed * dt / data["relaxation_left"])
            push, pull, aligning = tyre.forces(load, self.ratio[i], self.tangent[i], camber)
            along.append(push)
            forward[i] = push * cosine - pull * sine
            left[i] = push * sine + pull * cosine
            moment += self.x[i] * left[i] - self.y[i] * forward[i] + aligning

        # The wheels' spin. Brakes, rolling resistance and the differential are friction, so they stop at rest.
        inertia = self.power["wheel_inertia"]
        for i in range(4):
            radius = self.radius(i, self.sink[i // 2] - self.wheel[i][0])
            self.spin[i] += ((drive / 2 if i > 1 else 0.0) - along[i] * radius) * dt / inertia
            bias = self.power["brake_bias"] if i < 2 else 1 - self.power["brake_bias"]
            friction = brake * bias / 2 + self.tyres[i // 2].data["rolling_resistance"] * loads[i] * radius
            most = friction * dt / inertia
            self.spin[i] -= max(-most, min(most, self.spin[i]))
        ramp = self.power["differential_ramp" if drive > 0 else "differential_coast_ramp"]
        most = (self.power["differential_preload"] + ramp * abs(drive)) / 2 * dt / inertia
        given = max(-most, min(most, (self.spin[2] - self.spin[3]) / 2))
        self.spin[2] -= given
        self.spin[3] += given

        # The plane.
        pressure = vx * vx
        ax = (sum(forward) - self.chassis["drag"] * pressure) / self.mass
        ay = sum(left) / self.mass
        self.vx += (ax + turning * self.vy) * dt
        self.vy += (ay - turning * vx) * dt
        self.yaw_rate += moment / self.yaw_inertia * dt
        self.way += self.vx * dt

        # Up and down. The links take the side forces to the roll centre, which moves load without any roll.
        body = self.chassis["sprung_mass"]
        height = self.chassis["mass_height"]
        air = [self.chassis["downforce_front"] * pressure, self.chassis["downforce_rear"] * pressure]
        for i in range(4):
            axle = self.axles[i // 2]
            pair = i // 2 * 2
            own = 2 * axle["unsprung_mass"] * ay
            through_links = (left[pair] + left[pair + 1] - own) * axle["roll_centre"] + own * self.hub[i // 2]
            down = -through_links / axle["track"] if i % 2 == 0 else through_links / axle["track"]
            acceleration = (loads[i] - springs[i] - down) / axle["unsprung_mass"] - GRAVITY
            self.wheel[i][1] += acceleration * dt
            self.wheel[i][0] += self.wheel[i][1] * dt
        rolling = body * self.arm * (ay + GRAVITY * self.roll[0]) + sum(y * s for y, s in zip(self.y, springs))
        self.roll[1] += rolling / (self.chassis["inertia"][0] + body * self.arm ** 2) * dt
        self.roll[0] += self.roll[1] * dt
        pitching = -height * sum(forward) - sum(x * s for x, s in zip(self.x, springs))
        for i in range(2):
            pitching += 2 * self.axles[i]["unsprung_mass"] * ax * (height - self.hub[i])
            pitching += self.axles[i]["position"] * air[i]
        self.pitch[1] += pitching / self.chassis["inertia"][1] * dt
        self.pitch[0] += self.pitch[1] * dt
        self.heave[1] += ((sum(springs) - sum(air)) / body - GRAVITY) * dt
        self.heave[0] += self.heave[1] * dt
        self.loads = loads

    def hold(self, target):
        """The torque on the rear axle that holds a speed."""
        off = target - self.vx
        self.gathered += off * STEP
        return 3000 * off + 3000 * self.gathered


def steps(seconds):
    return range(round(seconds / STEP))


def corner(car, angle, speed):
    model, seen = Model(car, speed), [0.0] * 6
    for i in steps(8):
        model.advance(angle * min(1.0, i * STEP), model.hold(speed), 0.0)
        if i * STEP >= 7:
            now = [model.yaw_rate, math.atan2(model.vy, model.vx)] + model.loads
            seen = [a + b * STEP for a, b in zip(seen, now)]
    return seen


def brake(car, pedal):
    model, start, front = Model(car, 30.0), None, None
    torque = pedal * car["powertrain"]["brake_torque"]
    while model.vx > 10:
        model.advance(0.0, 0.0, torque)
        if start is None and model.vx <= 25:
            start = model.way
        if front is None and model.vx <= 15:
            front = model.loads[0] + model.loads[1]
    return model.way - start, front


def step(car, angle, speed, times):
    model, rates = Model(car, speed), {}
    for _ in steps(2):
        model.advance(0.0, model.hold(speed), 0.0)
    for i in steps(max(times) / 1000):
        model.advance(angle, model.hold(speed), 0.0)
        for time in times:
            if i + 1 == round(time / 1000 / STEP):
                rates[time] = model.yaw_rate
    return rates


class Comparison:
    def __init__(self):
        self.failures = 0
        print(f"        {'what':<44} {'simulation':>12} {'this model':>12} {'off by':>9}  allowed")

    def line(self, what, seen, expected, is_met, off, allowed):
        self.failures += not is_met
        print(f"  {'ok  ' if is_met else 'FAIL'}  {what:<44} {seen:>12.5g} {expected:>12.5g} {off:>9}  {allowed}")

    def percent(self, what, seen, expected, allowed):
        off = (expected / seen - 1) * 100
        self.line(what, seen, expected, abs(off) <= allowed, f"{off:+.2f}%", f"{allowed:g}%")

    def band(self, what, seen, expected, allowed, unit):
        off = expected - seen
        self.line(what, seen, expected, abs(off) <= allowed, f"{off:+.5f}", f"{allowed:g} {unit}")


def main():
    if len(sys.argv) not in (2, 3):
        sys.exit(__doc__)
    path = sys.argv[2] if len(sys.argv) == 3 else CAR_FILE
    car = read_car(path)
    said = subprocess.run([sys.argv[1], "numbers", path], capture_output=True, text=True, check=True).stdout
    table = Comparison()
    count = 0
    for line in said.splitlines():
        words = line.split()
        if not words or words[0] not in ("corner", "brake", "step"):
            continue
        count += 1
        seen = {name: float(number) for name, number in zip(words[1::2], words[2::2])}
        if words[0] == "corner":
            rate, slip, *loads = corner(car, seen["angle"], seen["speed"])
            name = f"{seen['angle']:g} rad at {seen['speed']:.1f} m/s"
            table.percent(f"{name}: yaw rate, rad/s", seen["yaw_rate"], rate, STEADY)
            table.band(f"{name}: slip angle, rad", seen["slip"], slip, SLIP, "rad")
            for key, load in zip(("load_fl", "load_fr", "load_rl", "load_rr"), loads):
                # Of what the four wheels carry on average, since one of them may carry next to nothing.
                mean = sum(seen[k] for k in seen if k.startswith("load")) / 4
                table.band(f"{name}: {key}, N", seen[key], load, round(LOAD / 100 * mean, 1), "N")
        elif words[0] == "brake":
            way, front = brake(car, seen["pedal"])
            table.percent(f"pedal {seen['pedal']:g}: 25 to 10 m/s, m", seen["way"], way, BRAKING)
            table.percent(f"pedal {seen['pedal']:g}: front axle's load, N", seen["front_load"], front, LOAD)
        else:
            times = [int(key[1:]) for key in seen if key[0] == "t"]
            rates = step(car, seen["angle"], seen["speed"], times)
            steady = seen[f"t{max(times)}"]
            for time in times:
                name = f"step to {seen['angle']:g} rad: yaw rate at {time} ms"
                allowed = round(TRANSIENT / 100 * steady, 5)
                table.band(name, seen[f"t{time}"], rates[time], allowed, "rad/s")
    print(f"{count} manoeuvres, {table.failures} differences beyond what is allowed")
    sys.exit(1 if table.failures or count == 0 else 0)


main()
