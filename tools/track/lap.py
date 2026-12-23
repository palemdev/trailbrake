"""An estimate of the lap: a line that bends as little as the track's width allows, and the speed on it.

It shares no code with the simulation and is much simpler: the car is a point whose axles carry what a steady corner,
the brakes or the engine put on them. All numbers about the car come from its file.
"""
import math

GRAVITY = 9.81
KMH = 3.6
# A good driver on a good lap uses this much of what the tyres can do.
GRIP_USED = 0.96
# From the car's middle to the edge of the asphalt, for a car that is 1.74 m wide.
CLEARANCE = 1.05
# Upshifts at this share of the speed limit, as simlab does. In a corner, a driver takes the lowest gear that leaves
# some revs for the way out. First gear is only for starts.
SHIFT_UP = 0.97
SHIFT_DOWN = 0.93
# The slip angle at the limit in rad: that share of the lateral force slows the car.
SLIP_ANGLE = 0.08


def read_car(path):
    """Numbers, lists and tables by section and name, from the game's own format."""
    car, section = {}, None
    for line in path.read_text().splitlines():
        line = line.split("#")[0].strip()
        if line.startswith("["):
            section = car.setdefault(line.strip("[]"), {})
        elif line:
            name, value = (part.strip() for part in line.split("="))
            if ":" in value:
                section[name] = [tuple(float(n) for n in pair.split(":")) for pair in value.split(",")]
            else:
                numbers = [float(n) for n in value.split(",")]
                section[name] = numbers if len(numbers) > 1 else numbers[0]
    return car


def table(points, x):
    if x <= points[0][0]:
        return points[0][1]
    for (a, p), (b, q) in zip(points, points[1:]):
        if x <= b:
            return p + (q - p) * (x - a) / (b - a)
    return points[-1][1]


class Car:
    def __init__(self, data):
        chassis, front, rear = data["chassis"], data["front_axle"], data["rear_axle"]
        self.engine, self.front_tyre, self.rear_tyre = data["powertrain"], data["front_tyre"], data["rear_tyre"]
        unsprung = 2 * (front["unsprung_mass"] + rear["unsprung_mass"])
        self.mass = chassis["sprung_mass"] + unsprung
        self.wheelbase = front["position"] - rear["position"]
        wheel_height = front["tyre_radius"] - 0.012
        self.height = (chassis["sprung_mass"] * chassis["mass_height"] + unsprung * wheel_height) / self.mass
        self.front_share = (chassis["sprung_mass"] * -rear["position"] / self.wheelbase + 2 * front["unsprung_mass"]) / self.mass
        self.track = 0.5 * (front["track"] + rear["track"])
        # Each axle's share of the roll stiffness: springs and bar.
        roll = [0.5 * a["spring"] * a["track"] ** 2 + a["anti_roll"] * a["track"] ** 2 for a in (front, rear)]
        self.front_roll = roll[0] / sum(roll)
        self.drag = chassis["drag"]
        self.down = (chassis["downforce_front"], chassis["downforce_rear"])
        self.radius = rear["tyre_radius"] - 0.004
        # The wheels and tyres turn as well as move.
        self.moving_mass = self.mass + 4 * self.engine["wheel_inertia"] / self.radius ** 2
        self.rolling = self.front_tyre["rolling_resistance"]
        self.ratios = [ratio * self.engine["final_ratio"] for ratio in self.engine["gear_ratios"]]

    @staticmethod
    def friction(tyre, direction, load):
        return tyre[direction] * (1 - tyre["load_sensitivity"] * (load / tyre["nominal_load"] - 1))

    def lateral(self, down_acceleration, speed):
        """The most lateral acceleration, when the ground pushes with `down_acceleration` times the mass."""
        result = down_acceleration
        for _ in range(12):
            moved = self.mass * result * self.height / self.track
            limits = []
            for share, roll, down, tyre in (
                (self.front_share, self.front_roll, self.down[0], self.front_tyre),
                (1 - self.front_share, 1 - self.front_roll, self.down[1], self.rear_tyre),
            ):
                load = self.mass * share * down_acceleration + down * speed ** 2
                outer = min(load, 0.5 * load + moved * roll)
                force = sum(self.friction(tyre, "grip_left", n) * n for n in (outer, load - outer))
                limits.append(force / (self.mass * share))
            result = 0.5 * (result + min(limits))
        return result

    def braking(self, down_acceleration, speed):
        """The most deceleration by the tyres alone, before the first axle locks."""
        result, bias = down_acceleration, self.engine["brake_bias"]
        for _ in range(12):
            moved = self.mass * result * self.height / self.wheelbase
            front = self.mass * self.front_share * down_acceleration + moved + self.down[0] * speed ** 2
            rear = self.mass * (1 - self.front_share) * down_acceleration - moved + self.down[1] * speed ** 2
            force = min(self.friction(self.front_tyre, "grip_forward", 0.5 * front) * front / bias,
                        self.friction(self.rear_tyre, "grip_forward", 0.5 * rear) * rear / (1 - bias))
            result = 0.5 * (result + force / self.mass)
        return result

    def traction(self, down_acceleration, speed):
        """The most force in N that the rear tyres can push with."""
        force = 0.0
        for _ in range(12):
            load = self.mass * (1 - self.front_share) * down_acceleration + self.down[1] * speed ** 2
            load += force * self.height / self.wheelbase
            force = self.friction(self.rear_tyre, "grip_forward", 0.5 * load) * load
        return force

    def engine_speed(self, speed, gear):
        return speed / self.radius * self.ratios[gear - 1]

    def push(self, speed, gear):
        """The force in N at full throttle, less what the flywheel takes."""
        ratio = self.ratios[gear - 1]
        turning = self.engine_speed(speed, gear)
        if turning > self.engine["speed_limit"]:
            return 0.0, 0.0
        force = table(self.engine["torque"], turning) * ratio * self.engine["efficiency"] / self.radius
        return force, self.engine["engine_inertia"] * (ratio / self.radius) ** 2

    def gear_for(self, speed):
        for gear in range(2, len(self.ratios) + 1):
            if self.engine_speed(speed, gear) <= SHIFT_DOWN * self.engine["speed_limit"]:
                return gear
        return len(self.ratios)


def racing_line(points, normals, low, high, power=2, rounds=4):
    """Offsets of the line that bends least, between the limits `low` and `high` at each point of a closed track.

    It minimises the sum of the curvature to some power. With 2, the line is sharp at the apex and straight before and
    after it, and with more, it is rounder. For 2 that sum is quadratic in the offsets once the distances between the
    points are known, so an interior-point method solves it. More than 2 is a weight at each point, from the line of
    the round before.
    """
    n, extra = len(points), 240
    # The lap is laid out with some of it repeated at both ends, so that the equations are a simple band.
    order = [i % n for i in range(-extra, n + extra)]
    p, q = [points[i] for i in order], [normals[i] for i in order]
    lower, upper = [low[i] for i in order], [high[i] for i in order]
    m = len(order)
    offsets = [0.5 * (a + b) for a, b in zip(lower, upper)]
    weights = [1.0] * m
    for _ in range(rounds):
        places = [(a[0] + o * b[0], a[1] + o * b[1]) for a, b, o in zip(p, q, offsets)]
        steps = [math.dist(a, b) for a, b in zip(places, places[1:])]
        if power > 2:
            # Half of the last weight stays, or it would swing to and fro.
            for i in range(1, m - 1):
                bend = abs(_bend(places[i - 1], places[i], places[i + 1])) / 0.02
                weights[i] = math.sqrt(weights[i] * (bend + 0.03) ** (power - 2))
        diagonal, one, two, slope = [1e-9] * m, [0.0] * m, [0.0] * m, [0.0] * m
        for i in range(1, m - 1):
            before, after = 1 / steps[i - 1], 1 / steps[i]
            shares = (before, -before - after, after)
            size = weights[i] * 2 / (steps[i - 1] + steps[i])
            for axis in (0, 1):
                fixed = sum(w * p[i + k - 1][axis] for k, w in enumerate(shares))
                a, b, c = (w * q[i + k - 1][axis] for k, w in enumerate(shares))
                for k, value in enumerate((a, b, c)):
                    diagonal[i + k - 1] += size * value * value
                    slope[i + k - 1] += size * value * fixed
                one[i - 1] += size * a * b
                one[i] += size * b * c
                two[i - 1] += size * a * c
        offsets = _bounded_minimum(diagonal, one, two, slope, lower, upper)
    return offsets[extra:extra + n]


def _bounded_minimum(diagonal, one, two, slope, lower, upper):
    """The x between the limits with the least x H x / 2 + slope x, for a band matrix H."""
    n = len(slope)
    x = [0.5 * (a + b) for a, b in zip(lower, upper)]
    push = 1e-2
    down, up = [push] * n, [push] * n
    for _ in range(60):
        pull = [diagonal[i] * x[i] + slope[i] for i in range(n)]
        for i in range(n - 1):
            pull[i] += one[i] * x[i + 1]
            pull[i + 1] += one[i] * x[i]
        for i in range(n - 2):
            pull[i] += two[i] * x[i + 2]
            pull[i + 2] += two[i] * x[i]
        rise = [a - b for a, b in zip(x, lower)]
        fall = [b - a for a, b in zip(x, upper)]
        gap = sum(a * b + c * d for a, b, c, d in zip(down, rise, up, fall)) / (2 * n)
        if gap < 1e-11:
            break
        push = 0.15 * gap
        matrix = [diagonal[i] + down[i] / rise[i] + up[i] / fall[i] for i in range(n)]
        right = [-pull[i] + push / rise[i] - push / fall[i] for i in range(n)]
        change = _solve_band(matrix, one, two, right)
        d_down = [push / rise[i] - down[i] - down[i] / rise[i] * change[i] for i in range(n)]
        d_up = [push / fall[i] - up[i] + up[i] / fall[i] * change[i] for i in range(n)]
        part = 1.0
        for i in range(n):
            for value, step in ((rise[i], change[i]), (fall[i], -change[i]), (down[i], d_down[i]), (up[i], d_up[i])):
                if step < 0:
                    part = min(part, -0.98 * value / step)
        x = [a + part * b for a, b in zip(x, change)]
        down = [a + part * b for a, b in zip(down, d_down)]
        up = [a + part * b for a, b in zip(up, d_up)]
    return x


def _solve_band(diagonal, one, two, right):
    """A symmetric matrix with two bands beside its diagonal, as L D L'."""
    n = len(right)
    d, l1, l2, z = [0.0] * n, [0.0] * n, [0.0] * n, [0.0] * n
    for i in range(n):
        d[i] = diagonal[i]
        z[i] = right[i]
        if i >= 1:
            d[i] -= l1[i - 1] ** 2 * d[i - 1]
            z[i] -= l1[i - 1] * z[i - 1]
        if i >= 2:
            d[i] -= l2[i - 2] ** 2 * d[i - 2]
            z[i] -= l2[i - 2] * z[i - 2]
        l1[i] = (one[i] - (l1[i - 1] * d[i - 1] * l2[i - 1] if i >= 1 else 0.0)) / d[i]
        l2[i] = two[i] / d[i]
    x = [0.0] * n
    for i in reversed(range(n)):
        x[i] = z[i] / d[i]
        if i + 1 < n:
            x[i] -= l1[i] * x[i + 1]
        if i + 2 < n:
            x[i] -= l2[i] * x[i + 2]
    return x


class Lap:
    """Lists by station, with `speed` in m/s and `time` in s since the line."""

    def __init__(self, car, stations, places, leans, slopes, dips):
        """`leans` is the surface's lean to the left in rad, `dips` the vertical curvature."""
        n = len(places)
        self.car, self.stations, self.places = car, stations, places
        steps = [math.dist(places[i], places[(i + 1) % n]) for i in range(n)]
        self.curvature = [_bend(places[i - 1], places[i], places[(i + 1) % n]) for i in range(n)]
        # Three points round a place see the ends of a corner a little early or late, which this evens out.
        self.curvature = [(self.curvature[i - 1] + 2 * k + self.curvature[(i + 1) % n]) / 4 for i, k in enumerate(self.curvature)]
        # Positive if the surface leans into the turn.
        help_ = [(-lean if k > 0 else lean) for k, lean in zip(self.curvature, leans)]

        def weight(i, v):
            return max(1.0, GRAVITY + v * v * dips[i])

        def sideways(i, v):
            """What the tyres have to give across the car, and the most that they can."""
            bend = v * v * abs(self.curvature[i])
            need = abs(bend * math.cos(help_[i]) - GRAVITY * math.sin(help_[i]))
            press = weight(i, v) * math.cos(help_[i]) + bend * math.sin(help_[i])
            return need, GRIP_USED * car.lateral(press, v)

        def left_over(i, v):
            need, most = sideways(i, v)
            return math.sqrt(max(0.0, 1 - (need / most) ** 2))

        limit = []
        for i in range(n):
            slow, fast = 3.0, 90.0
            for _ in range(30):
                v = 0.5 * (slow + fast)
                need, most = sideways(i, v)
                slow, fast = (v, fast) if need < most else (slow, v)
            limit.append(slow)
        self.limit = limit[:]

        start = min(range(n), key=lambda i: limit[i])
        order = [(start + k) % n for k in range(n + 1)]
        ceiling = limit[:]
        for i in reversed(order[:-1]):
            j = (i + 1) % n
            v = ceiling[j]
            slowing = GRIP_USED * car.braking(weight(j, v), v) * left_over(j, v) * car.mass
            slowing += car.drag * v * v + car.rolling * car.mass * GRAVITY + slopes[j] * car.mass * GRAVITY
            ceiling[i] = min(limit[i], math.sqrt(v * v + 2 * slowing / car.moving_mass * steps[i]))

        self.speed, self.gear, self.throttle = [0.0] * n, [0] * n, [0.0] * n
        v, gear, cut = limit[start], car.gear_for(limit[start]), 0.0
        for i in order[:-1]:
            j = (i + 1) % n
            self.speed[i], self.gear[i] = v, gear
            need, most = sideways(i, v)
            force, flywheel = car.push(v, gear)
            if cut > 0:
                force = 0.0
            grip = GRIP_USED * car.traction(weight(i, v), v) * left_over(i, v)
            resistance = car.drag * v * v + car.rolling * car.mass * GRAVITY + slopes[i] * car.mass * GRAVITY
            resistance += car.mass * need * min(1.0, need / most) * SLIP_ANGLE
            gain = (min(force, grip) - resistance) / (car.moving_mass + (flywheel if force <= grip else 0.0))
            faster = math.sqrt(max(1.0, v * v + 2 * gain * steps[i]))
            cut -= steps[i] / v
            if faster < ceiling[j]:
                self.throttle[i] = min(1.0, grip / force) if force > 0 else 0.0
                v = faster
                if gear < len(car.ratios) and car.engine_speed(v, gear) > SHIFT_UP * car.engine["speed_limit"]:
                    gear, cut = gear + 1, car.engine["shift_time"]
            else:
                # Held by the grip of a corner, or braking.
                slowing = v - ceiling[j] > 1e-3
                self.throttle[i] = -1.0 if slowing and (ceiling[j] ** 2 - v * v) / (2 * steps[i]) < -1.5 else 0.3
                v = ceiling[j]
                gear = min(gear, car.gear_for(v)) if slowing else gear
        self.steps = steps
        self.time = [0.0]
        for i in range(n):
            self.time.append(self.time[-1] + 2 * steps[i] / (self.speed[i] + self.speed[(i + 1) % n]))
        self.total = self.time.pop()
        self.across = [v * v * k / GRAVITY for v, k in zip(self.speed, self.curvature)]

    def braking_zones(self):
        """Pairs of indices where a braking of at least 15 km/h begins and ends."""
        n, zones, i = len(self.speed), [], 0
        first = max(range(n), key=lambda k: self.speed[k])
        while i < n:
            a = (first + i) % n
            if self.throttle[a] < 0:
                k = i
                while self.throttle[(first + k) % n] < 0 or self.throttle[(first + k + 1) % n] < 0:
                    k += 1
                b = (first + k) % n
                if self.speed[a] - self.speed[b] > 15 / KMH:
                    zones.append((a, b))
                i = k
            i += 1
        return sorted(zones)


def _bend(a, b, c):
    """The curvature of the circle through three points, positive to the left."""
    ux, uy, vx, vy = b[0] - a[0], b[1] - a[1], c[0] - b[0], c[1] - b[1]
    return 2 * (ux * vy - uy * vx) / (math.hypot(ux, uy) * math.hypot(vx, vy) * math.dist(a, c))
