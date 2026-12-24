"""Checks that the model fits the simulation, and prints what it measured."""

import math

import numpy as np

from .dimensions import EYES, along, steered
from .surface import joined

# docs/M2-LOOKS.md, section 3: triangles at most, over both sides of what is on both.
LIMITS = {"body": 45000, "cabin": 16000, "driver": 5000, "steering_wheel": 3500, "glass": 500, "brake_lamps": 600,
          "wheel_front": 5000, "wheel_rear": 5000, "caliper_front": 400, "caliper_rear": 400}

# Where the driver sees past the car that game/view/src/all/{body,cabin}.rs made at dbe19d0: for every 2 degrees from 70
# to the right to 70 to the left, how far down from the horizon, in degrees, nothing solid is in the way. Measured on that
# car's triangles, with its steering wheel.
TODAY = [-20.75, -20.25, -20.0, -19.5, -9.75, -9.5, -10.5, -17.5, -17.0, -16.25, -15.5, -14.5, -13.5, -12.75, -12.0, -11.5, -11.0, -10.75,
         -10.5, -10.5, -11.0, -11.75, -12.0, -12.75, -13.75, -14.5, -15.25, -15.25, -15.25, -15.25, -15.5, -15.5, -15.5, -15.75, -16.0, -16.0,
         -15.5, -15.0, -14.0, -13.25, -13.0, -12.25, -12.25, -12.5, -13.25, -14.5, -16.25, -18.25, -20.75, -23.5, -26.0, -24.5, -16.0, -15.5,
         -15.25, -15.5, -16.0, -36.0, -37.0, -38.25, -39.0, -40.0, -40.75, -41.5, -42.0, -42.75, -43.25, -43.75, -44.25, -44.5, -44.75]
VIEW_SLACK = 0.5
# What the cockpit camera of game/view/src/all/camera.rs shows on a screen of 16 by 9: to either side at top speed, when
# its field is the widest, and downwards. What is lower than that is the ground within 1.7 m of the driver.
SEEN, LOWEST = 48, -33.0


def tree_of(mesh):
    from mathutils.bvhtree import BVHTree

    return BVHTree.FromPolygons(mesh.points.tolist(), mesh.triangles.tolist())


class Report:
    def __init__(self):
        self.faults = []

    def say(self, text, is_good=True):
        print(("  ok    " if is_good else "  FAULT ") + text)
        if not is_good:
            self.faults.append(text)

    def near(self, what, value, wanted, slack):
        self.say(f"{what}: {value:.4f}, wanted {wanted:.4f} within {1000 * slack:.0f} mm, off by {1000 * (value - wanted):+.1f} mm", abs(value - wanted) <= slack)


def check(parts, car):
    report = Report()
    print("Fit of the model to", "content/cars/roadster.car:")
    triangles(parts, report)
    wheels(parts, car, report)
    outline(parts, car, report)
    arches(parts, car, report)
    view(parts, car, report)
    backs(parts, report)
    screen(parts, report)
    return report.faults


def triangles(parts, report):
    whole = {part: len(parts.whole(part).triangles) for part in parts.meshes}
    for axle in ("front", "rear"):
        whole[f"wheel_{axle}"] = whole[f"tyre_{axle}"] + whole[f"rim_{axle}"]
    for part, most in LIMITS.items():
        report.say(f"{part}: {whole[part]} triangles, at most {most}", whole[part] <= most)
    for part in parts.meshes:
        mesh = parts.whole(part)
        report.say(f"{part}: all numbers are finite, all normals of length 1",
                   bool(np.isfinite(mesh.points).all() and np.allclose(np.linalg.norm(mesh.normals, axis=1), 1, atol=1e-3)))


def wheels(parts, car, report):
    for name, axle in (("front", car.front), ("rear", car.rear)):
        tyre = parts.whole(f"tyre_{name}")
        low, high = tyre.points.min(axis=0), tyre.points.max(axis=0)
        middle, size = 0.5 * (low + high), high - low
        for i, what in enumerate(("x", "y", "z")):
            report.near(f"{name} wheel's centre, {what}", middle[i], (axle.x, axle.y, axle.z)[i], 0.005)
        far = np.hypot(tyre.points[:, 0] - axle.x, tyre.points[:, 2] - axle.z).max()
        report.near(f"{name} tyre's radius", far, axle.radius, 0.005)
        report.near(f"{name} tyre's width", size[1], axle.width, 0.005)


def outline(parts, car, report):
    """Against the box of [body], which reaches from the floor to the deck, and its roof, which is the hoops."""
    own = car.body
    p = parts.whole("body").points
    report.near("nose", p[:, 0].max(), own.nose, 0.030)
    report.near("tail", p[:, 0].min(), own.tail, 0.030)
    box = p[p[:, 2] < own.deck + 0.03]
    report.near("width below the deck, so without the mirrors", 2 * np.abs(box[:, 1]).max(), own.width, 0.030)
    report.near("floor", min(parts.whole(part).points[:, 2].min() for part in ("body", "cabin", "driver")), own.floor, 0.030)
    paint = parts.by_material("body")["paint"].points
    # The deck is what a wall meets in front and behind: the fenders over the front wheels, and the boot's end.
    front = paint[np.abs(paint[:, 0] - car.front.x) < 0.05]
    report.near("deck over the front wheels", front[:, 2].max(), own.deck, 0.030)
    report.near("deck at the tail", paint[paint[:, 0] < own.tail + 0.08][:, 2].max(), own.deck, 0.030)
    hoops = p[p[:, 2] > 1.05]
    report.near("hoops, top", hoops[:, 2].max(), own.roof, 0.030)
    report.near("hoops, place along the car", 0.5 * (hoops[:, 0].min() + hoops[:, 0].max()), own.roof_position, 0.030)
    report.near("hoops, width", 2 * np.abs(hoops[:, 1]).max(), own.roof_width, 0.030)


def turned(points, steer, lean):
    """About the wheel's centre: the top leans to the left, and then the wheel points to the left."""
    c, s = math.cos(-lean), math.sin(-lean)
    about_x = np.array([[1, 0, 0], [0, c, -s], [0, s, c]])
    c, s = math.cos(steer), math.sin(steer)
    about_z = np.array([[c, -s, 0], [s, c, 0], [0, 0, 1]])
    return points @ (about_z @ about_x).T


def arches(parts, car, report):
    """The left tyres, in all places that the suspension and the steering allow, against all of the body."""
    from mathutils.bvhtree import BVHTree

    solid = joined([parts.whole("body"), parts.whole("cabin")])
    tree = tree_of(solid)
    for name, axle in (("front", car.front), ("rear", car.rear)):
        tyre = parts.meshes[f"tyre_{name}"][0][1]
        least, where, is_hit = 9.0, None, False
        droop = axle.camber[0][0]
        for travel in np.linspace(droop, axle.bump, 6):
            toe, camber = along(axle.toe, travel), along(axle.camber, travel)
            for steering in np.linspace(-1, 1, 13) if name == "front" else (0.0,):
                steer, lean = steered(car, steering * car.lock, 1.0) if name == "front" else (0.0, 0.0)
                points = turned(tyre.points, steer - toe, lean + camber) + np.array([axle.x, axle.y, axle.z + travel])
                own = BVHTree.FromPolygons(points.tolist(), tyre.triangles.tolist())
                is_hit = is_hit or bool(tree.overlap(own))
                for point in points[:: 1 if travel > 0.05 else 3]:
                    _, _, _, far = tree.find_nearest(point.tolist(), least)
                    if far is not None and far < least:
                        least, where = far, (travel, steering)
        report.say(f"{name} tyre clears the body by {1000 * least:.1f} mm, least at {1000 * where[0]:.0f} mm of travel and {where[1]:+.2f} of the lock", not is_hit and least > 0.003)


def backs(parts, report):
    """The game doesn't draw the back of a triangle, so where one is in front, there is a hole. Looks at the car from its
    left side, from ahead to behind and from low to high, with parallel rays 2 cm apart."""
    solid = []
    for part in parts.meshes:
        if part == "glass":
            continue
        whole = parts.whole(part)
        solid += [whole, whole.mirrored()] if part.split("_")[0] in ("tyre", "rim", "caliper") else [whole]
    solid = joined(solid)
    tree = tree_of(solid)
    seen, wrong, places = 0, 0, []
    for up in (2, 10, 25, 50, 80):
        for turn in range(0, 181, 20):
            a, e = math.radians(turn), math.radians(up)
            towards = np.array([math.cos(e) * math.cos(a), math.cos(e) * math.sin(a), math.sin(e)])
            right = np.array([-math.sin(a), math.cos(a), 0.0])
            above = np.cross(towards, right)
            way = (-towards).tolist()
            for i in np.arange(-2.3, 2.3, 0.02):
                for k in np.arange(-1.4, 1.4, 0.02):
                    start = 4 * towards + i * right + k * above + (0.13, 0, 0.55)
                    place, normal, _, _ = tree.ray_cast(start.tolist(), way)
                    if place is None:
                        continue
                    seen += 1
                    if normal.dot(way) > 0.02:
                        wrong += 1
                        places.append(tuple(round(v, 2) for v in place))
    most = 1e-4
    report.say(f"holes: {wrong} of {seen} rays from outside meet the back of a triangle" + (f", as at {places[0]}" if places else ""), wrong <= most * seen)


def view(parts, car, report):
    """What is solid between the driver's eyes and the road, against today's car."""
    solid = [parts.whole("body"), parts.whole("cabin"), parts.whole("steering_wheel"), parts.whole("brake_lamps")]
    tree = tree_of(joined(solid))
    free, hits = [], []
    for degrees in range(-70, 71, 2):
        a, reached = math.radians(degrees), 2.0
        for down in np.arange(2, -45, -0.25):
            e = math.radians(down)
            hit = tree.ray_cast(EYES, (math.cos(e) * math.cos(a), math.cos(e) * math.sin(a), math.sin(e)), 6.0)[0]
            if hit is not None:
                hits.append(hit)
                break
            reached = float(down)
        free.append(reached)
    worst, at = -99.0, 0
    for i, own in enumerate(free):
        more = max(own, LOWEST) - max(LOWEST, *TODAY[max(0, i - 1) : i + 2])
        if abs(2 * i - 70) <= SEEN and more > worst:
            worst, at = more, 2 * i - 70
    report.say(f"view of the road: at worst {worst:+.2f} degrees higher than today's car hides, {at:+d} degrees to the left, by the point ({hits[(at + 70) // 2][0]:.2f}, {hits[(at + 70) // 2][1]:.2f}, {hits[(at + 70) // 2][2]:.2f})", worst <= VIEW_SLACK)
    ahead = free[34:37]
    print(f"        straight ahead the road is free from {EYES[2] / math.tan(math.radians(-max(ahead))):.1f} m, and with today's car from {EYES[2] / math.tan(math.radians(15.5)):.1f} m")
    _, _, _, far = tree.find_nearest(EYES)
    report.say(f"nothing solid within 15 cm of the driver's eyes: {100 * far:.0f} cm", far > 0.15)


def screen(parts, report):
    """What is inside stays below the windscreen."""
    glass = tree_of(parts.whole("glass"))
    nearest = 1.0
    for part in ("cabin", "driver", "steering_wheel"):
        whole = parts.whole(part)
        if glass.overlap(tree_of(whole)):
            report.say(f"{part} goes through the glass", False)
        near = whole.points[(whole.points[:, 0] > 0.3) & (whole.points[:, 2] > 0.7)]
        nearest = min([nearest, *(glass.find_nearest(place)[3] for place in near.tolist())])
    report.say(f"the inside stays {1000 * nearest:.1f} mm away from the glass", nearest > 0.002)
