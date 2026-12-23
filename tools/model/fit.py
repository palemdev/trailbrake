"""Checks that a model fits its car file. docs/M2-LOOKS.md, section 3, says what has to fit.

It looks at whole triangles and not only at their corners. Like the rest, it only adds, multiplies, divides and roots.
"""
import math
from types import SimpleNamespace

from gltf import ModelError, cross, dot, minus, plus

GRAVITY = 9.81
# Triangles, at most. A wheel is its tyre and its rim.
MOST = {"body": 30000, "cabin": 12000, "driver": 4000, "steering_wheel": 2500, "glass": 500, "brake_lamps": 300,
        "front wheel": 3500, "rear wheel": 3500, "caliper_front": 300, "caliper_rear": 300}

# How far down from the driver's eyes something solid has to stay, as metres in height for each metre away. There is one
# number for every 2 degrees, from 48 degrees to the right to 48 to the left, which the cockpit camera shows. It is what
# the car that game/view generated at dbe19d0 hides, 2 degrees to either side of it included, and half a degree more.
# Nobody sees lower than 32.5 degrees. assets/cars/modelling/fit.py has the measured angles.
VIEW = (
    -0.2309, -0.2171, -0.2035, -0.1944, -0.1853, -0.1808, -0.1763, -0.1763, -0.1763, -0.1763, -0.1853, -0.1989, -0.2035,
    -0.2171, -0.2355, -0.2493, -0.2633, -0.2633, -0.2633, -0.2633, -0.2679, -0.2679, -0.2679, -0.2726, -0.2679, -0.2586,
    -0.2401, -0.2263, -0.2217, -0.2080, -0.2080, -0.2080, -0.2080, -0.2126, -0.2263, -0.2493, -0.2820, -0.3201, -0.3689,
    -0.4245, -0.2773, -0.2679, -0.2633, -0.2633, -0.2633, -0.2679, -0.2773, -0.6371, -0.6371,
)
VIEW_STEP = 2
WIDEST = 48


class Fit:
    def __init__(self):
        self.said, self.faults = [], []

    def say(self, is_good, text):
        self.said.append(("  ok    " if is_good else "  FAULT ") + text)
        if not is_good:
            self.faults.append(text)

    def near(self, what, value, wanted, slack):
        self.say(abs(value - wanted) <= slack, f"{what}: {value:.4f} m, wanted {wanted:.4f} within {1000 * slack:.0f} mm")


def read_car(text):
    """The numbers of a car file that the model has to fit, with heights from the ground, on which the car stands."""
    sections, own = {}, {}
    for line in text.splitlines():
        line = line.partition("#")[0].strip()
        if line.startswith("["):
            own = sections.setdefault(line.strip("[]"), {})
        elif line:
            name, _, value = line.partition("=")
            pairs = [[float(n) for n in part.split(":")] if part.strip()[:1] in "+-.0123456789" else [] for part in value.split(",")]
            own[name.strip()] = pairs
    one = lambda section, name: sections[section][name][0][0]
    chassis = lambda name: one("chassis", name)
    wheelbase = one("front_axle", "position") - one("rear_axle", "position")

    def axle(section, other):
        # As in sim/chassis/src/all/geometry.rs, static_squash(): the tyre sinks under what it carries.
        load = 0.5 * chassis("sprung_mass") * abs(one(other, "position")) / wheelbase * GRAVITY + one(section, "unsprung_mass") * GRAVITY
        radius = one(section, "tyre_radius")
        return SimpleNamespace(
            place=(one(section, "position"), 0.5 * one(section, "track"), radius - load / one(section, "tyre_stiffness")),
            radius=radius, width=one(section, "tyre_width"), bump=one(section, "bump_travel"), droop=one(section, "droop_travel"),
            camber=sections[section]["camber"], toe=sections[section]["toe"])

    return SimpleNamespace(
        front=axle("front_axle", "rear_axle"), rear=axle("rear_axle", "front_axle"), wheelbase=wheelbase,
        mass_height=chassis("mass_height"), lock=chassis("steering_lock"), ackermann=chassis("ackermann"),
        caster=chassis("steering_trail") / one("front_axle", "tyre_radius"),
        body=SimpleNamespace(**{name: value[0][0] for name, value in sections["body"].items()}))


def triangles(node, up, materials=None):
    """Of a node in its place in the car, with heights from the ground, which is `up` below the centre of mass."""
    to = plus(node.place, (0.0, 0.0, up))
    found = []
    for piece in node.pieces:
        if materials is None or piece.material in materials:
            points = [plus(p, to) for p in piece.points]
            found += [(points[a], points[b], points[c]) for a, b, c in piece.triangles]
    return found


def clipped(polygon, axis, limit, way):
    """The part of a polygon whose coordinate is above the limit, or below it if `way` is -1."""
    found = []
    for a, b in zip(polygon, polygon[1:] + polygon[:1]):
        high, low = way * (a[axis] - limit), way * (b[axis] - limit)
        if high >= 0:
            found.append(a)
        if (high > 0 > low) or (high < 0 < low):
            share = high / (high - low)
            found.append(tuple(p + share * (q - p) for p, q in zip(a, b)))
    return found


def corners(polygons, *cuts):
    """All corners of what is left after cuts, each an axis, a limit and a way."""
    found = []
    for polygon in polygons:
        polygon = list(polygon)
        for axis, limit, way in cuts:
            polygon = clipped(polygon, axis, limit, way)
        found += polygon
    return found


def highest(points, axis, what):
    if not points:
        raise ModelError(f"the model has nothing to measure: {what}")
    return max(p[axis] for p in points)


def lowest(points, axis, what):
    return -highest([tuple(-v for v in p) for p in points], axis, what)


def check(nodes, car):
    """Everything, on the nodes that `gltf.read` gives."""
    fit = Fit()
    counts(nodes, fit)
    windings(nodes, fit)
    wheels(nodes, car, fit)
    outline(nodes, car, fit)
    for name, axle in (("front", car.front), ("rear", car.rear)):
        arches(nodes, car, name, axle, fit)
    driver(nodes, fit)
    view(nodes, car, fit)
    return fit


def counts(nodes, fit):
    count = {name: sum(len(piece.triangles) for piece in node.pieces) for name, node in nodes.items()}
    for end in ("front", "rear"):
        count[f"{end} wheel"] = count[f"tyre_{end}"] + count[f"rim_{end}"]
    for name, most in MOST.items():
        fit.say(count[name] <= most, f"{name}: {count[name]} triangles, at most {most}")


def windings(nodes, fit):
    """The game draws only the side from which a triangle winds counterclockwise, which has to be the normals' side."""
    for name, node in nodes.items():
        good, bad = 0.0, 0.0
        for piece in node.pieces:
            for a, b, c in piece.triangles:
                own = cross(minus(piece.points[b], piece.points[a]), minus(piece.points[c], piece.points[a]))
                area = 0.5 * math.sqrt(dot(own, own))
                if dot(own, plus(plus(piece.normals[a], piece.normals[b]), piece.normals[c])) >= 0:
                    good += area
                else:
                    bad += area
        if node.pieces:
            fit.say(bad <= 0.001 * (good + bad), f"{name}: {bad:.6f} of {good + bad:.3f} m2 wind against their normals")


def wheels(nodes, car, fit):
    for end, axle in (("front", car.front), ("rear", car.rear)):
        node = nodes[f"tyre_{end}"]
        radius, width = size(node)
        points = corners(triangles(node, car.mass_height))
        for axis, name in enumerate("xyz"):
            fit.near(f"{end} wheel's place, {name}", node.place[axis] + (car.mass_height if axis == 2 else 0), axle.place[axis], 0.005)
            middle = 0.5 * (highest(points, axis, "a tyre") + lowest(points, axis, "a tyre"))
            fit.near(f"{end} tyre's middle, {name}", middle, axle.place[axis], 0.005)
        fit.near(f"{end} tyre's radius", radius, axle.radius, 0.005)
        fit.near(f"{end} tyre's width", width, axle.width, 0.005)


def size(tyre):
    """The radius and the width of a tyre round its axle."""
    points = corners(triangles(tyre, 0.0))
    points = [minus(p, tyre.place) for p in points]
    return math.sqrt(max(p[0] * p[0] + p[2] * p[2] for p in points)), highest(points, 1, "a tyre") - lowest(points, 1, "a tyre")


def outline(nodes, car, fit):
    """Against the box of [body], which hits walls: from the floor to the deck, with the hoops as its roof."""
    own, slack = car.body, 0.030
    body = triangles(nodes["body"], car.mass_height)
    points = corners(body)
    fit.near("nose", highest(points, 0, "a nose"), own.nose, slack)
    fit.near("tail", lowest(points, 0, "a tail"), own.tail, slack)
    # Above it are the mirrors, which stick out further.
    low = corners(body, (2, own.deck + 0.03, -1))
    fit.near("left side below the deck", highest(low, 1, "a left side"), 0.5 * own.width, 0.5 * slack)
    fit.near("right side below the deck", -lowest(low, 1, "a right side"), 0.5 * own.width, 0.5 * slack)
    under = points + corners(triangles(nodes["cabin"], car.mass_height)) + corners(triangles(nodes["driver"], car.mass_height))
    fit.near("floor", lowest(under, 2, "a floor"), own.floor, slack)
    # The file has one height for the deck, and a skin curves. So this measures where the car meets a wall: over the front
    # wheels, and at the tail.
    skin = triangles(nodes["body"], car.mass_height, ("paint", "stripe"))
    front = car.front.place[0]
    fit.near("deck over the front wheels", highest(corners(skin, (0, front - 0.05, 1), (0, front + 0.05, -1)), 2, "a deck"), own.deck, slack)
    fit.near("deck at the tail", highest(corners(skin, (0, own.tail + 0.08, -1)), 2, "a deck at the tail"), own.deck, slack)
    hoops = corners(body, (2, own.roof - 0.19, 1))
    fit.near("hoops, top", highest(hoops, 2, "hoops"), own.roof, slack)
    fit.near("hoops, place along the car", 0.5 * (highest(hoops, 0, "hoops") + lowest(hoops, 0, "hoops")), own.roof_position, slack)
    fit.near("hoops, left end", highest(hoops, 1, "hoops"), 0.5 * own.roof_width, 0.5 * slack)
    fit.near("hoops, right end", -lowest(hoops, 1, "hoops"), 0.5 * own.roof_width, 0.5 * slack)


def turn(angle):
    """The cosine and the sine, for at most 1 rad. The series is good to the last bits."""
    cos, sin, term = 1.0, 0.0, 1.0
    for n in range(1, 24):
        term = term * angle / n
        if n % 2 == 1:
            sin += term if n % 4 == 1 else -term
        else:
            cos += term if n % 4 == 0 else -term
    return cos, sin


def along(table, x):
    """Straight between the pairs of a table."""
    for (a, before), (b, after) in zip(table, table[1:]):
        if x <= b:
            return before + max(0.0, (x - a) / (b - a)) * (after - before)
    return table[-1][1]


def poses(car, name, axle):
    """The left wheel at each height and steering that the car allows: its place, and its x, y and z in the car's axes. As
    in sim/chassis/src/all/geometry.rs, angles_of() and steered()."""
    for i in range(8):
        travel = -axle.droop + (axle.droop + axle.bump) * i / 7
        for k in range(-8, 9) if name == "front" else (0,):
            cos, sin = turn(car.lock * k / 8)
            # The inner wheel turns further, by an angle of this tangent.
            share = car.ackermann * car.front.place[1] / car.wheelbase
            u, v = 1.0 - share * sin * cos, share * sin * sin
            far = math.sqrt(u * u + v * v)
            cos, sin = (cos * u - sin * v) / far, (sin * u + cos * v) / far
            lean = along(axle.camber, travel) + (car.caster * sin if name == "front" else 0.0)
            c, s = turn(along(axle.toe, travel))
            cos, sin = cos * c + sin * s, sin * c - cos * s
            # The top leans to the left, and then the wheel points to the left.
            c, s = turn(lean)
            place = plus(axle.place, (0.0, 0.0, travel))
            yield place, (cos, sin, 0.0), (-sin * c, cos * c, -s), (-sin * s, cos * s, c), travel, k / 8


SLICES = 16
CLEAR = 0.003
FAR = 9.0


def arches(nodes, car, name, axle, fit):
    """No triangle of body or cabin may come nearer than CLEAR to the left tyre. The tyre counts as a stack of round slices,
    each as large as the tyre is there, so this is on the safe side."""
    node = nodes[f"tyre_{name}"]
    own = [tuple(minus(p, node.place) for p in triangle) for triangle in triangles(node, 0.0)]
    width = highest([p for t in own for p in t], 1, "a tyre")
    slices = []
    for i in range(SLICES):
        low, high = -width + 2 * width * i / SLICES, -width + 2 * width * (i + 1) / SLICES
        inside = corners(own, (1, low, 1), (1, high, -1))
        far = math.sqrt(max((p[0] * p[0] + p[2] * p[2] for p in inside), default=0.0))
        slices.append((low, high, far))
    largest = max(far for _, _, far in slices)
    # What is so far away can't touch it in any pose.
    reach = math.sqrt(largest * largest + width * width) + 0.02
    solid = []
    for triangle in triangles(nodes["body"], car.mass_height) + triangles(nodes["cabin"], car.mass_height):
        low = [min(p[i] for p in triangle) - axle.place[i] for i in range(3)]
        high = [max(p[i] for p in triangle) - axle.place[i] for i in range(3)]
        if all(low[i] < reach + (axle.bump if i == 2 else 0) and high[i] > -reach - (axle.droop if i == 2 else 0) for i in range(3)):
            solid.append(triangle)
    # A point that is in several triangles is turned once.
    points = list(dict.fromkeys(p for triangle in solid for p in triangle))
    at = {p: i for i, p in enumerate(points)}
    solid = [tuple(at[p] for p in triangle) for triangle in solid]
    least, where = FAR, (0.0, 0.0)
    for place, x, y, z, travel, steering in poses(car, name, axle):
        moved = []
        for p in points:
            p = minus(p, place)
            moved.append((dot(p, x), dot(p, y), dot(p, z)))
        for a, b, c in solid:
            a, b, c = moved[a], moved[b], moved[c]
            if min(a[1], b[1], c[1]) > width + CLEAR or max(a[1], b[1], c[1]) < -width - CLEAR:
                continue
            if from_axle([a, b, c]) - largest >= least:
                continue
            for low, high, far in slices:
                part = clipped(clipped([a, b, c], 1, low - CLEAR, 1), 1, high + CLEAR, -1)
                if part:
                    gap = from_axle(part) - far
                    if gap < least:
                        least, where = gap, (travel, steering)
    if least == FAR:
        fit.say(True, f"{name} tyre is far from body and cabin")
        return
    fit.say(least >= CLEAR, f"{name} tyre clears body and cabin by {1000 * least:.1f} mm, at {1000 * where[0]:.0f} mm of travel and {where[1]:+.2f} of the lock")


def from_axle(polygon):
    """The least distance of a flat polygon from the axle, which is y. 0 if the axle goes through it."""
    least, sides = 1e9, set()
    for a, b in zip(polygon, polygon[1:] + polygon[:1]):
        x, z, dx, dz = a[0], a[2], b[0] - a[0], b[2] - a[2]
        long = dx * dx + dz * dz
        share = min(1.0, max(0.0, -(x * dx + z * dz) / long)) if long > 0 else 0.0
        x, z = x + share * dx, z + share * dz
        least = min(least, x * x + z * z)
        sides.add(a[0] * b[2] - a[2] * b[0] > 0)
    return 0.0 if len(sides) == 1 and len(polygon) > 2 else math.sqrt(least)


def driver(nodes, fit):
    """On the left, looking forward past a wheel that is before them."""
    eye, wheel, axis = nodes["driver_eye"].place, nodes["steering_axis"].place, nodes["steering_axis"].axes[0]
    points = corners(triangles(nodes["driver"], 0.0))
    fit.say(eye[1] > 0.1 and wheel[1] > 0.1, f"the driver sits on the left: the eye is at {eye[1]:.2f} m, and the steering wheel at {wheel[1]:.2f} m")
    middle = 0.5 * (highest(points, 1, "a driver") + lowest(points, 1, "a driver"))
    fit.say(abs(middle - eye[1]) <= 0.1, f"the driver is where the eye is: at {middle:.2f} m to the left")
    fit.say(wheel[0] > eye[0] and axis[0] > 0.5 and axis[2] <= 0, "the steering wheel is before the driver, and its axis points forwards and down")


def view(nodes, car, fit):
    eye = plus(nodes["driver_eye"].place, (0.0, 0.0, car.mass_height))
    solid = [t for name in ("body", "cabin", "steering_wheel", "brake_lamps") for t in triangles(nodes[name], car.mass_height)]
    solid = [tuple(minus(p, eye) for p in t) for t in solid]
    near = math.sqrt(min(from_origin(t) for t in solid))
    fit.say(near >= 0.15, f"nothing solid within 15 cm of the driver's eye: {100 * near:.1f} cm")
    worst, at = -9.0, 0
    for i, limit in enumerate(VIEW):
        degrees = VIEW_STEP * i - WIDEST
        cos, sin = turn(degrees * math.pi / 180)
        top = max((hidden(t, cos, sin) for t in solid), default=-9.0)
        if top - limit > worst:
            worst, at = top - limit, degrees
    fit.say(worst <= 0, f"the road is as free as from the car before: at worst {-worst:.3f} m lower for each metre away, {at:+d} degrees to the left")


def hidden(triangle, cos, sin):
    """How high a triangle reaches in this direction from the eye, as height by distance. What is all above the horizon hides
    no road and counts as nothing, as does what isn't in this direction."""
    away = [p[0] * cos + p[1] * sin for p in triangle]
    if max(away) <= 0:
        return -9.0
    beside = [p[1] * cos - p[0] * sin for p in triangle]
    if min(beside) > 0 or max(beside) < 0:
        return -9.0
    slopes = []
    for i in range(3):
        k = (i + 1) % 3
        if beside[i] == 0:
            slopes.append((away[i], triangle[i][2]))
        if (beside[i] < 0) != (beside[k] < 0) and beside[i] != beside[k]:
            share = beside[i] / (beside[i] - beside[k])
            slopes.append((away[i] + share * (away[k] - away[i]), triangle[i][2] + share * (triangle[k][2] - triangle[i][2])))
    slopes = [z / far for far, z in slopes if far > 0.01]
    # 2 degrees above the horizon are enough to know.
    return min(max(slopes), 0.035) if slopes and min(slopes) <= 0.035 else -9.0


def from_origin(triangle):
    """The square of the least distance."""
    a, b, c = triangle
    ab, ac = minus(b, a), minus(c, a)
    normal = cross(ab, ac)
    square = dot(normal, normal)
    if square > 1e-24:
        # Inside all three edges, the plane is nearest.
        foot = tuple(n * dot(a, normal) / square for n in normal)
        if all(dot(cross(minus(q, p), minus(foot, p)), normal) >= 0 for p, q in ((a, b), (b, c), (c, a))):
            return dot(foot, foot)
    least = 1e9
    for p, q in ((a, b), (b, c), (c, a)):
        way = minus(q, p)
        long = dot(way, way)
        share = min(1.0, max(0.0, -dot(p, way) / long)) if long > 0 else 0.0
        point = tuple(u + share * v for u, v in zip(p, way))
        least = min(least, dot(point, point))
    return least
