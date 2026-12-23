"""The outside of the car: one smooth skin, cut into panels. Only the left half is made here.

Lengths are in m, x from the centre of mass and z from the ground.
"""

import numpy as np

from . import surface
from .surface import FROM_ABOVE, FROM_AHEAD, FROM_THE_SIDE, Mesh, Outline, clip, joined, rounded, rounded_edge, smooth, spline

# --- The skin -------------------------------------------------------------------------------------------------------
#
# The cage is a box with round corners. Lines run along the car, from its tail to its nose: over the top from the middle
# (0) to the shoulder (5), and down the side from the shoulder to the sill. Each is given by a few places (x, y, z) that a
# smooth curve joins. Nose and tail are the box's ends, whose columns continue the lines of the top.

STATIONS = [-1.738, -1.60, -1.36, -1.105, -0.85, -0.56, -0.22, 0.14, 0.48, 0.76, 1.00, 1.245, 1.49, 1.68, 1.800]

OVER = [
    [(-1.835, 0.00, 0.747), (-1.60, 0.00, 0.738), (-1.36, 0.00, 0.758), (-1.105, 0.00, 0.778), (-0.56, 0.00, 0.790), (0.14, 0.00, 0.775),
     (0.66, 0.00, 0.746), (1.00, 0.00, 0.698), (1.245, 0.00, 0.653), (1.49, 0.00, 0.602), (1.725, 0.00, 0.545), (1.92, 0.00, 0.485), (2.040, 0.00, 0.425)],
    [(-1.830, 0.20, 0.747), (-1.60, 0.21, 0.737), (-1.105, 0.22, 0.775), (-0.56, 0.22, 0.787), (0.14, 0.22, 0.772),
     (0.66, 0.22, 0.743), (1.245, 0.21, 0.650), (1.725, 0.185, 0.543), (2.030, 0.160, 0.425)],
    [(-1.816, 0.40, 0.745), (-1.60, 0.42, 0.736), (-1.105, 0.44, 0.770), (-0.56, 0.45, 0.772), (0.14, 0.46, 0.745),
     (0.66, 0.45, 0.733), (1.245, 0.415, 0.642), (1.725, 0.360, 0.540), (1.998, 0.31, 0.427)],
    [(-1.796, 0.54, 0.741), (-1.60, 0.57, 0.747), (-1.105, 0.60, 0.787), (-0.56, 0.62, 0.745), (0.10, 0.64, 0.693),
     (0.66, 0.62, 0.722), (1.245, 0.575, 0.702), (1.725, 0.500, 0.580), (1.952, 0.44, 0.446)],
    [(-1.770, 0.632, 0.732), (-1.60, 0.69, 0.752), (-1.105, 0.755, 0.805), (-0.56, 0.755, 0.747), (0.10, 0.745, 0.676),
     (0.66, 0.740, 0.708), (1.245, 0.740, 0.740), (1.725, 0.638, 0.606), (1.892, 0.562, 0.468)],
    [(-1.738, 0.695, 0.720), (-1.60, 0.770, 0.732), (-1.36, 0.830, 0.753), (-1.105, 0.853, 0.757), (-0.56, 0.830, 0.697), (0.00, 0.817, 0.638),
     (0.48, 0.817, 0.637), (0.76, 0.822, 0.655), (1.245, 0.845, 0.686), (1.49, 0.824, 0.650), (1.68, 0.758, 0.572), (1.800, 0.672, 0.478)],
]
DOWN = [
    [(-1.742, 0.720, 0.655), (-1.60, 0.796, 0.670), (-1.105, 0.866, 0.690), (-0.56, 0.820, 0.640), (0.00, 0.803, 0.582),
     (0.48, 0.805, 0.582), (1.245, 0.862, 0.627), (1.49, 0.843, 0.595), (1.68, 0.775, 0.515), (1.830, 0.690, 0.408)],
    [(-1.717, 0.733, 0.560), (-1.60, 0.806, 0.560), (-1.105, 0.870, 0.560), (-0.56, 0.814, 0.515), (0.00, 0.788, 0.470),
     (0.48, 0.794, 0.470), (1.245, 0.868, 0.530), (1.49, 0.851, 0.495), (1.68, 0.788, 0.425), (1.848, 0.700, 0.325)],
    [(-1.705, 0.733, 0.450), (-1.60, 0.806, 0.435), (-1.105, 0.870, 0.400), (-0.56, 0.814, 0.370), (0.00, 0.790, 0.350),
     (0.48, 0.797, 0.350), (1.245, 0.866, 0.385), (1.49, 0.849, 0.365), (1.68, 0.790, 0.320), (1.852, 0.703, 0.255)],
    [(-1.695, 0.722, 0.345), (-1.60, 0.796, 0.310), (-1.105, 0.862, 0.245), (-0.56, 0.838, 0.240), (0.00, 0.831, 0.240),
     (0.48, 0.834, 0.240), (1.245, 0.860, 0.225), (1.49, 0.841, 0.218), (1.68, 0.784, 0.207), (1.842, 0.698, 0.185)],
    [(-1.670, 0.695, 0.250), (-1.60, 0.762, 0.215), (-1.105, 0.830, 0.150), (-0.56, 0.800, 0.128), (0.00, 0.788, 0.128),
     (0.48, 0.792, 0.128), (1.245, 0.825, 0.130), (1.49, 0.808, 0.130), (1.68, 0.758, 0.130), (1.815, 0.680, 0.130)],
]
# The middle of the nose and of the tail, from the edge of the top down: x and z.
NOSE = [(2.040, 0.425), (2.088, 0.375), (2.112, 0.315), (2.113, 0.250), (2.098, 0.185), (2.065, 0.130)]
TAIL = [(-1.835, 0.747), (-1.838, 0.665), (-1.812, 0.560), (-1.800, 0.450), (-1.785, 0.345), (-1.750, 0.258)]

ACROSS, DEEP = len(OVER) - 1, len(DOWN)


def lattice():
    """The places that the skin should go through, for the left half: {(station, over, down): place}."""
    first, last = STATIONS[0], STATIONS[-1]
    anchor_front, anchor_rear = 0.76, -0.85
    places = {}
    lines = [(j, 0, line) for j, line in enumerate(OVER)] + [(ACROSS, k + 1, line) for k, line in enumerate(DOWN)]
    for j, k, line in lines:
        x, y, z = np.array(line).T
        curves = spline(x, y), spline(x, z)
        for i, station in enumerate(STATIONS):
            # Towards its ends, a line's own stations spread or draw together, so that all of them end at the lip.
            if station > anchor_front:
                own = anchor_front + (station - anchor_front) * (x[-1] - anchor_front) / (last - anchor_front)
            elif station < anchor_rear:
                own = anchor_rear + (station - anchor_rear) * (x[0] - anchor_rear) / (first - anchor_rear)
            else:
                own = station
            places[i, j, k] = np.array([own, curves[0](own), curves[1](own)])
    # The columns of nose and tail. How far they fall back towards the corner is as at the lip.
    for i, middle in ((len(STATIONS) - 1, NOSE), (0, TAIL)):
        lip = [places[i, j, 0] for j in range(ACROSS + 1)]
        for k in range(1, DEEP + 1):
            corner = places[i, ACROSS, k]
            for j in range(ACROSS):
                share = (lip[j][0] - lip[0][0]) / (lip[-1][0] - lip[0][0])
                y = corner[1] * lip[j][1] / lip[-1][1]
                x = middle[k][0] + share * (corner[0] - middle[k][0])
                z = middle[k][1] + share * (corner[2] - middle[k][1])
                places[i, j, k] = np.array([x, y, z])
    return places


def cage():
    """Both halves as quads, and the edges that stay sharp for a while."""
    places = lattice()
    index, points = {}, []

    def point(i, j, k, side):
        key = (i, j, k, side if j else 1)
        if key not in index:
            index[key] = len(points)
            points.append(places[i, j, k] * np.array([1, side if j else 0, 1]))
        return index[key]

    last = len(STATIONS) - 1
    quads, sharp = [], {}
    for side in (1, -1):

        def quad(*corners):
            four = [point(*corner, side) for corner in corners]
            quads.append(four if side > 0 else four[::-1])

        for i in range(last):
            for j in range(ACROSS):
                quad((i, j, 0), (i + 1, j, 0), (i + 1, j + 1, 0), (i, j + 1, 0))
            for k in range(DEEP):
                quad((i, ACROSS, k), (i + 1, ACROSS, k), (i + 1, ACROSS, k + 1), (i, ACROSS, k + 1))
        for j in range(ACROSS):
            for k in range(DEEP):
                quad((last, j, k), (last, j, k + 1), (last, j + 1, k + 1), (last, j + 1, k))
                quad((0, j, k), (0, j + 1, k), (0, j + 1, k + 1), (0, j, k + 1))
        # The shoulder is crisp along the doors and fades towards the nose. The lip of the tail is sharper.
        for i in range(last):
            crisp = np.interp(STATIONS[i], [-1.75, -1.1, 0.9, 1.45, 1.62], [3.2, 3.5, 3.5, 2.2, 0.0])
            sharp[point(i, ACROSS, 0, side), point(i + 1, ACROSS, 0, side)] = crisp
            # So is the edge above the sill, between the wheels.
            if -0.6 < STATIONS[i] < 0.7:
                sharp[point(i, ACROSS, 4, side), point(i + 1, ACROSS, 4, side)] = 2.6
        for j in range(ACROSS):
            sharp[point(0, j, 0, side), point(0, j + 1, 0, side)] = 2.4
    return np.array(points), np.array(quads), {edge: s for edge, s in sharp.items() if s > 0}


def skin(car, level):
    """The left half, dense, with its swellings and exact normals."""
    wanted, quads, sharp = cage()
    points = wanted.copy()
    # The skin lies inside its cage, so push the cage out until the skin goes through the places.
    for _ in range(4):
        reached, _ = surface.catmull_clark(points, quads, sharp, 3)
        points += 0.9 * (wanted - reached[: len(wanted)])
    points, quads = surface.catmull_clark(points, quads, sharp, level)
    triangles = surface.halves(quads)
    normals = surface.normals_of(points, triangles)
    points = swell(car, points, normals)
    points[np.abs(points[:, 1]) < 1e-7, 1] = 0.0
    whole = Mesh(points, triangles)
    left = triangles[points[triangles][:, :, 1].min(axis=1) > -1e-9]
    return Mesh(points, left, whole.normals).compacted()


# --- Swellings ------------------------------------------------------------------------------------------------------

HUMP_FRONT, HUMP_LONG, HUMP_HIGH, HUMP_HALF = -0.57, 0.86, 0.195, 0.275


def hump(x, y, seat):
    """The height of the fairings behind the seats over the skin."""
    share = np.clip((HUMP_FRONT - x) / HUMP_LONG, 0, 1)
    size = (1 - share**1.7) ** 2
    half = HUMP_HALF * (1 - 0.35 * share)
    far = np.clip(np.abs(np.abs(y) - seat) / half, 0, 1)
    return HUMP_HIGH * size * (1 - far**2.5) ** 2


def swell(car, points, normals):
    points = points.copy()
    x, y, z = points.T
    points[:, 2] += np.where(normals[:, 2] > 0.3, hump(x, y, 0.33), 0) * smooth((0.2 - x) / 0.4)
    # The arches stand out a little, more so at their edge.
    for axle, out in ((car.front, 0.007), (car.rear, 0.006)):
        arch = Arch(axle)
        far = arch.far(x, z)
        share = smooth(1 - np.clip(far, 0, None) / 0.085)
        beside = np.where(np.abs(y) > 0.7, smooth((np.abs(normals[:, 1]) - 0.35) / 0.5), 0)
        points[:, 1] += np.sign(y) * out * share * beside
    return points


class Arch:
    """A half circle whose middle is above the wheel's centre at rest, halfway up its bump travel, and straight down from
    there, since a steered wheel at its droop stop needs the width."""


    def __init__(self, axle):
        clear = 0.015 if axle.x > 0 else 0.010
        self.x, self.z = axle.x, axle.z + 0.5 * axle.bump
        self.radius = axle.radius + 0.5 * axle.bump + clear

    def far(self, x, z):
        """From the edge, positive outside."""
        return np.hypot(x - self.x, np.maximum(z - self.z, 0)) - self.radius

    def line(self):
        turn = np.linspace(0, np.pi, 90)
        over = np.stack([self.x + self.radius * np.cos(turn), self.z + self.radius * np.sin(turn)], axis=1)
        return np.concatenate([over, [(self.x - self.radius, -0.5), (self.x + self.radius, -0.5)]])


# --- Lines on the skin ----------------------------------------------------------------------------------------------


def lines(car):
    """What the skin is cut along, as {name: Outline}."""
    front, rear = Arch(car.front), Arch(car.rear)
    beside = lambda p: p[:, 1] > 0.68
    ahead = lambda p: p[:, 0] > 1.72
    behind = lambda p: p[:, 0] < -1.62
    above = lambda p: p[:, 2] > 0.42
    result = {
        "front arch": Outline(front.line(), *FROM_THE_SIDE, beside),
        "rear arch": Outline(rear.line(), *FROM_THE_SIDE, beside),
        "cockpit": Outline(rounded([(0.66, -0.55), (0.71, 0.0), (0.66, 0.55), (0.46, 0.63), (-0.40, 0.635), (HUMP_FRONT, 0.56), (HUMP_FRONT, -0.56), (-0.40, -0.635), (0.46, -0.63)],
                                   [0.12, 1.5, 0.12, 0.5, 0.2, 0.10, 0.10, 0.2, 0.5]), *FROM_ABOVE, above),
        "bonnet": Outline(rounded([(0.80, -0.53), (0.86, 0.0), (0.80, 0.53), (1.30, 0.475), (1.83, 0.40), (1.90, 0.0), (1.83, -0.40), (1.30, -0.475)],
                                  [0.05, 2.0, 0.05, 1.5, 0.10, 1.0, 0.10, 1.5]), *FROM_ABOVE, above),
        "boot": Outline(rounded([(-1.37, -0.56), (-1.37, 0.56), (-1.70, 0.50), (-1.72, 0.0), (-1.70, -0.50)], [0.08, 0.08, 0.08, 1.5, 0.08]), *FROM_ABOVE, above),
        "door": Outline(rounded([(0.52, 1.2), (0.555, 0.60), (0.49, 0.225), (-0.35, 0.225), (-0.425, 0.60), (-0.40, 1.2)], [0.01, 0.5, 0.075, 0.085, 0.5, 0.01]), *FROM_THE_SIDE,
                        lambda p: p[:, 1] > 0.5),
        "mouth": Outline(rounded([(-0.40, 0.180), (0.40, 0.180), (0.47, 0.305), (-0.47, 0.305)], [0.045, 0.045, 0.030, 0.030]), *FROM_AHEAD, ahead),
        "tail panel": Outline(rounded([(-0.60, 0.50), (0.60, 0.50), (0.625, 0.655), (-0.625, 0.655)], 0.055), *FROM_AHEAD, behind),
        "diffuser": Outline(rounded([(-0.62, 0.10), (0.62, 0.10), (0.50, 0.385), (-0.50, 0.385)], [0.01, 0.01, 0.06, 0.06]), *FROM_AHEAD, behind),
        "slot": Outline(rounded([(0.565, 0.190), (0.605, 0.190), (0.640, 0.345), (0.600, 0.345)], [0.012, 0.018, 0.018, 0.012]), *FROM_AHEAD, ahead),
        "rear slot": Outline(rounded([(0.615, 0.300), (0.650, 0.300), (0.680, 0.435), (0.645, 0.435)], [0.012, 0.016, 0.016, 0.012]), *FROM_AHEAD, behind),
        "handle": Outline(rounded([(-0.352, 0.556), (-0.205, 0.556), (-0.205, 0.590), (-0.352, 0.590)], 0.0165, 0.003), *FROM_THE_SIDE, lambda p: p[:, 1] > 0.5),
        "gill": Outline(rounded([(0.705, 0.578), (0.768, 0.600), (0.742, 0.375), (0.708, 0.335), (0.672, 0.385)], [0.022, 0.022, 0.08, 0.026, 0.08]), *FROM_THE_SIDE, beside),
        "bonnet vent": Outline(rounded([(1.030, 0.232), (1.030, 0.372), (1.300, 0.335), (1.300, 0.232)], [0.022, 0.030, 0.022, 0.018]), *FROM_ABOVE, above),
        "sill": Outline(np.array([(-1.0, 0.02), (1.2, 0.02), (1.2, 0.172), (-1.0, 0.172)]), *FROM_THE_SIDE, beside),
        "intake": Outline(rounded([(-0.620, 0.600), (-0.555, 0.575), (-0.590, 0.335), (-0.625, 0.300), (-0.660, 0.360)], [0.024, 0.024, 0.08, 0.030, 0.08]), *FROM_THE_SIDE, beside),
    }
    return result


LAMP = (1.70, 0.630)


def lamp_line(whole):
    """The headlamp lies on the slope of the fender, so it is drawn on the plane that touches the skin there."""
    top = whole.normals[:, 2] > 0.2
    near = np.where(top, np.hypot(whole.points[:, 0] - LAMP[0], whole.points[:, 1] - LAMP[1]), 9)
    at = np.argmin(near)
    middle, out = whole.points[at], whole.normals[at]
    right = np.array([-0.93, 0.36, 0.0])
    right = surface.unit(right - out * (right @ out))
    up = np.cross(out, right)
    line = rounded([(-0.150, -0.060), (0.02, -0.056), (0.215, -0.020), (0.212, 0.022), (0.03, 0.064), (-0.150, 0.062)], [0.055, 0.9, 0.018, 0.018, 0.9, 0.055])
    outline = Outline(line, right, up, lambda p: (p[:, 0] > 1.4) & (p[:, 2] > 0.30), middle)
    return outline, (middle, right, up, out)


# --- Panels ---------------------------------------------------------------------------------------------------------

STRIPE = (0.050, 0.170)  # From the car's middle to both edges of the left stripe.
SEAM, ROUND = 0.0045, 0.0035  # The width of a shut line, and the radius of the edges beside it.


class Panels:
    """Cuts the skin into named panels, and remembers along which line and how far from it each border is."""

    def __init__(self, whole):
        self.whole, self.pieces, self.outlines, self.thick, self.beyond = whole, {"body": whole}, {}, {}, {}

    def take(self, source, name, outline, gap=SEAM, radius=ROUND):
        """Cuts what is within the outline out of a panel, as a panel of its own."""
        far = outline.at(self.pieces[source])
        away = 0.5 * gap + radius
        self.pieces[name] = clip(self.pieces[source], -far - away)
        self.beyond[name] = clip(self.pieces[source], 0.006 - far)
        self.pieces[source] = clip(self.pieces[source], far - away)
        self.outlines[name] = outline

    def thin(self, budget):
        for name, most in budget.items():
            self.thick[name] = self.pieces[name]
            self.pieces[name] = surface.thin(self.pieces[name], int(most))

    def dense(self, name):
        """A piece as it was before it was thinned."""
        return self.thick[name]

    def borders(self, name):
        """The borders of a panel, as (name of the line, points along it)."""
        mesh = self.pieces[name]
        edges = surface.borders(mesh)
        p = mesh.points
        edges = edges[~((np.abs(p[edges, 1]) < 1e-6).all(axis=1))]
        middles = Mesh(p[edges].mean(axis=1), np.zeros((0, 3), int), mesh.normals[edges].mean(axis=1))
        names = list(self.outlines)
        far = np.stack([np.abs(self.outlines[n].at(middles)) for n in names], axis=1)
        nearest = np.argmin(far, axis=1)
        nearest[far.min(axis=1) > 0.03] = -1
        for i in range(-1, len(names)):
            for line in surface.chains(edges[nearest == i]):
                yield (names[i] if i >= 0 else "bottom"), line


def deeper(mesh, depth):
    """The same piece of skin, further in."""
    return Mesh(mesh.points - mesh.normals * depth, mesh.triangles, mesh.normals)


def build(car, add, level=4, share=1.0):
    """Adds all of the outside. `add(part, material, mesh, is_mirrored)` takes the left half of what is on both sides.
    `share` scales the numbers of triangles."""
    whole = skin(car, level)
    ground = surface.Ground(whole)
    outlines = lines(car)
    outlines["lamp"], lamp_frame = lamp_line(whole)
    panels = Panels(whole)
    wide = {"front arch": 0.0, "rear arch": 0.0}
    for name in ("front arch", "rear arch", "cockpit", "mouth", "slot", "rear slot", "sill", "lamp", "tail panel", "diffuser", "intake", "gill", "door", "bonnet", "boot"):
        panels.take("body", name, outlines[name], wide.get(name, SEAM), 0.006 if "arch" in name else 0.010 if name == "cockpit" else ROUND)
    panels.take("door", "handle", outlines["handle"], 0.0, 0.0025)
    panels.take("bonnet", "bonnet vent", outlines["bonnet vent"], 0.0, 0.0035)
    budget = {"body": 4700, "bonnet": 760, "boot": 330, "door": 700, "lamp": 70, "tail panel": 90, "sill": 40}
    panels.thin({name: most * share for name, most in budget.items()})

    # How deep the walls of each hole go, and what they are made of below the rounded edge.
    walls = {"mouth": 0.09, "slot": 0.05, "rear slot": 0.05, "sill": 0.012, "tail panel": 0.014, "diffuser": 0.05, "intake": 0.045, "lamp": 0.045, "cockpit": 0.05,
             "handle": 0.017, "gill": 0.045, "bonnet vent": 0.036}

    def paint(mesh):
        """With two stripes from the mouth over bonnet and boot down to the tail's panel."""
        x, y, z = mesh.points[mesh.triangles].mean(axis=1).T
        # The skin below the mouth and below the panel stays plain.
        is_top = z > np.where(x > 0, 0.30, 0.60)
        top, below = (Mesh(mesh.points, mesh.triangles[which], mesh.normals) for which in (is_top, ~is_top))
        beside, middle = surface.divided(top, top.points[:, 1] - STRIPE[0])
        outside, stripe = surface.divided(beside, beside.points[:, 1] - STRIPE[1])
        for material, part in (("stripe", stripe), ("paint", joined([below, middle, outside]))):
            if len(part.triangles):
                add("body", material, part)

    for name in ("body", "bonnet", "boot", "door"):
        paint(panels.pieces[name])
        mesh = panels.pieces[name]
        for line_name, line in panels.borders(name):
            if line_name == "bottom":
                paint(surface.roll(mesh, line, rounded_edge(0.008, 0.03)))
            elif "arch" in line_name:
                paint(surface.roll(mesh, line, rounded_edge(0.006, 0.028), down=(0, -1, 0)))
            elif line_name in walls:
                radius = {"cockpit": 0.010, "handle": 0.0025}.get(line_name, ROUND)
                paint(surface.roll(mesh, line, rounded_edge(radius)))
                add("body", "dark plastic", surface.roll(mesh, line, [(radius, radius, 90), (radius, walls[line_name], 90)]))
            else:
                paint(surface.roll(mesh, line, rounded_edge(ROUND)))
                add("body", "dark plastic", surface.roll(mesh, line, [(ROUND, ROUND, 60), (ROUND + 0.6 * SEAM, 0.010, 30)]))
    # The bottom of each hole is the skin that was there, moved in, and a little wider so that it meets the walls.
    for name, most in (("mouth", 60), ("slot", 24), ("rear slot", 24), ("sill", 40), ("tail panel", 90), ("diffuser", 80), ("intake", 30), ("lamp", 50), ("handle", 24), ("gill", 30), ("bonnet vent", 60)):
        add("body", "dark plastic", deeper(surface.thin(panels.beyond[name], int(most * share)), walls[name] - 0.002))
    # The sill's own edges, at the wheels and below.
    sill = deeper(panels.pieces["sill"], walls["sill"] - 0.002)
    for line in surface.chains(surface.borders(sill)):
        add("body", "dark plastic", surface.roll(sill, line, [(0, 0, 0), (0.005, 0.004, 90), (0.005, 0.06, 90)], down=(0, -1, 0)))
    # Behind the ends of the door's shut line, which would let one look under the skin at the cockpit's edge.
    behind = panels.beyond["door"]
    behind = clip(behind, 0.05 - outlines["cockpit"].at(behind))
    add("body", "dark plastic", deeper(surface.thin(behind, int(60 * share)), 0.012))
    return panels, ground, lamp_frame
