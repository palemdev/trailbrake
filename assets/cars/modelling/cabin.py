"""What one sees inside: tub, door linings, dashboard, instruments, tunnel with the gear lever, and pedals.

The driver's eye looks over the steering wheel at the top of the dashboard and at the instruments, so most of the work is
there. The rest is seen from outside, over the doors. Lengths are in m, x from the centre of mass and z from the ground.
"""

import numpy as np

from . import seats
from .dimensions import EYES, SEAT, STEERING_WHEEL
from .shapes import aimed, bar, bezel, bolt, creased, dome, lathe, loft, ring, slab, thread
from .steering import lean
from .surface import Mesh, distance_to, divided, evenly, grid, joined, rounded, smooth, unit

FLOOR = 0.170
# The walls of the tub, as seen from above, are so far inside the edge of the skin.
WALL = 0.036


def build(car, add, panels, ground):
    edge = Edge(panels, ground)
    tub(add, edge)
    doors(add, edge)
    dashboard(add, edge)
    instruments(add)
    stack(add)
    tunnel(add)
    pedals(add)
    seats.build(add)


class Edge:
    """The edge of the cockpit's opening."""

    def __init__(self, panels, ground):
        self.whole, self.ground = panels.outlines["cockpit"].line, ground
        self.line = evenly(self.whole, 160)
        self.ahead = np.array(sorted((p[1], p[0]) for p in self.line if p[0] > 0.40))

    def front(self, y):
        """How far ahead the opening reaches."""
        return np.interp(y, *self.ahead.T)

    def height(self, x, y):
        return self.ground.height(x, y)


def facing(mesh, to):
    """With its outside towards a place."""
    return mesh if np.sum(mesh.normals * (np.asarray(to, float) - mesh.points)) > 0 else mesh.flipped()


# --- Tub and doors --------------------------------------------------------------------------------------------------


def tub(add, edge):
    """A padded rim below the edge of the skin, walls, and a floor that goes on below the dashboard to the pedals."""

    def rows(places, *profile):
        """Lines round the tub, each so far inside the edge and up from the ground, or below the skin if that is negative,
        and further ahead in front."""
        line = evenly(edge.whole, places)
        away = unit(np.array([0.05, 0.0]) - line)
        skin = np.array([edge.height(*p) for p in line])
        # Never above the skin between two places either.
        skin = np.minimum(skin, np.minimum(np.roll(skin, 1), np.roll(skin, -1)))
        forward = smooth((line[:, 0] - 0.38) / 0.22)
        found = []
        for inside, height, ahead in profile:
            at = line + away * inside
            at = np.stack([at[:, 0] + ahead * forward, at[:, 1] * (1 - 0.20 * (ahead > 0) * forward)], axis=1)
            found.append(np.column_stack([at, np.full(places, height) if height > 0 else skin + height]))
        return found

    rim = rows(92, (-0.006, -0.014, 0), (0.004, -0.0125, 0), (0.015, -0.017, 0), (0.023, -0.028, 0), (0.026, -0.044, 0), (0.022, -0.056, 0))
    walls = rows(58, (0.020, -0.050, 0), (WALL, -0.12, 0), (WALL, 0.50, 0.10), (WALL + 0.004, 0.33, 0.20), (WALL + 0.012, 0.21, 0.20), (WALL + 0.032, 0.178, 0.19), (WALL + 0.060, FLOOR, 0.18))
    floor = rows(58, (WALL + 0.060, FLOOR, 0.18), (WALL + 0.18, FLOOR, 0.13), (WALL + 0.34, FLOOR, 0.06))
    floor.append(np.repeat([(0.05, 0.0, FLOOR)], 58, axis=0))
    middle = np.array([0.05, 0, 0.62])
    for material, lines in (("leather", rim), ("lining", walls), ("lining", floor)):
        add("cabin", material, facing(grid(lines, closed=True), middle), False)


def doors(add, edge):
    """Linings with an arm rest, a softer middle, a pull and a handle to open them."""
    along, up = np.linspace(-0.405, 0.47, 21), np.linspace(0, 1, 15)
    inner = np.array([np.interp(x, *np.array(sorted((p[0], abs(p[1])) for p in edge.line if p[1] > 0.5)).T) for x in along]) - WALL

    def wall(x, z, top):
        """How far to the side the lining is."""
        share = np.clip((top - z) / (top - 0.235), 0, 1)
        inside = smooth((x + 0.405) / 0.05) * smooth((0.47 - x) / 0.05)
        rest = 0.048 * np.exp(-(np.abs((z - 0.462) / 0.034) ** 3)) * smooth((x + 0.33) / 0.10) * smooth((0.30 - x) / 0.16)
        # A pocket below it, with a lip.
        pocket = 0.014 * np.exp(-(((z - 0.345) / 0.022) ** 4)) * smooth((x + 0.24) / 0.05) * smooth((0.36 - x) / 0.05)
        ends = smooth(share / 0.09) * smooth((1 - share) / 0.09)
        return np.interp(x, along, inner) - (0.004 + 0.017 * ends) * inside - rest + 0.010 * (1 - inside) - pocket + 0.018 * (1 - smooth(share / 0.05))

    # Its upper edge is hidden behind the rim.
    tops = np.array([edge.height(x, y + WALL) - 0.040 for x, y in zip(along, inner)])
    rows = [[(x, wall(x, z, top), z) for z in top + up * (0.235 - top)] for x, top in zip(along, tops)]
    lining = facing(grid(rows), (0, 0, 0.5))
    p = lining.points
    line = rounded([(-0.33, 0.515), (0.36, 0.515), (0.40, 0.585), (-0.34, 0.600)], [0.02, 0.02, 0.03, 0.03])
    insert, rest = divided(lining, -distance_to(line, p[:, [0, 2]])[0])
    add("cabin", "leather", rest)
    add("cabin", "cloth", insert)
    # A thread round the insert, then the pull and the handle.
    at = lambda x, z=0.556: wall(x, z, np.interp(x, along, tops))
    add("cabin", "thread", thread([(x, at(x, z) - 0.0016, z) for x, z in evenly(line, 40)], (0, -1, 0), 0.0024, True))
    pull = [(0.10, at(0.10) + 0.004, 0.548), (0.112, at(0.11) - 0.026, 0.552), (0.150, at(0.15) - 0.034, 0.556), (0.215, at(0.21) - 0.034, 0.560), (0.255, at(0.25) - 0.026, 0.562), (0.268, at(0.26) + 0.004, 0.562)]
    add("cabin", "alloy", bar(pull, 0.0065, 7, 9))
    place = np.array([0.335, at(0.335), 0.556])
    add("cabin", "dark plastic", aimed(bezel(0.019, 0.004, 0.004, 16), place, (0, -1, 0)))
    add("cabin", "alloy", bar([place, place + (-0.010, -0.010, 0.0), place + (-0.055, -0.013, -0.002)], [0.008, 0.007, 0.005], 8))


# --- Dashboard ------------------------------------------------------------------------------------------------------

# From the back edge of its pad: ahead and up from the ground. The pad, a face for the switches, and the pad for the knees.
PAD = [(0.100, 0.7265), (0.055, 0.7250), (0.030, 0.7205), (0.012, 0.7120), (0.0025, 0.7000), (0.000, 0.6875), (0.003, 0.6760), (0.0110, 0.6680), (0.0200, 0.6660)]
FACE = [(0.0200, 0.6660), (0.0225, 0.6500), (0.0310, 0.6020), (0.0325, 0.5930)]
KNEES = [(0.0325, 0.5930), (0.0200, 0.5915), (0.0085, 0.5850), (0.0030, 0.5730), (0.0060, 0.5580), (0.0200, 0.5440), (0.0500, 0.5360), (0.2700, 0.5400)]


def back_edge(y):
    """The dashboard bends round the driver and the passenger towards the doors."""
    return 0.497 - 0.050 * smooth((np.abs(y) - 0.40) / 0.20) - 0.012 * np.cos(np.pi * np.asarray(y) / 0.40) * (np.abs(y) < 0.40)


def dashboard(add, edge):
    ys = 0.609 * np.sin(np.linspace(-0.5 * np.pi, 0.5 * np.pi, 33))

    def sheet(profile, is_top=False):
        rows = []
        for y in ys:
            back = back_edge(y)
            row = [(back + ahead, y, z) for ahead, z in profile]
            if is_top:
                # Down to the skin, and under its edge.
                front = max(edge.front(y) + 0.004, back + 0.055)
                height = edge.height(front, y) - 0.016
                row = [(front, y, height), (0.5 * (front + back + 0.100), y, 0.5 * height + 0.5 * 0.7275)] + [(min(x, front - 0.003 * (i + 1)), y, min(z, height + 0.6 * abs(front - x) + 0.02)) for i, (x, _, z) in enumerate(row)]
            rows.append(row)
        return facing(grid(rows), (-0.2, 0, 1.2 if is_top else 0.55))

    add("cabin", "leather", sheet(PAD, True), False)
    # Before the passenger, the face has the paint of the body.
    face = sheet(FACE)
    y = face.points[:, 1]
    dark, painted = divided(face, y + 0.085)
    add("cabin", "paint", painted, False)
    add("cabin", "dark plastic", dark, False)
    add("cabin", "leather", sheet(KNEES), False)
    # Its two ends, which show between it and the doors.
    for y in ys[[0, -1]]:
        line = np.array([(back_edge(y) + ahead, y, z) for ahead, z in [*PAD[1::3], *KNEES[::2], KNEES[-1]]])
        add("cabin", "leather", facing(grid([line, np.maximum(line, (back_edge(y) + 0.055, -9, 0))]), (0.5, 9 * y, 0.6)), False)
    # A thread along the pad's edge.
    line = [(back_edge(y) + 0.0040, y, 0.7050) for y in np.linspace(-0.585, 0.585, 41)]
    add("cabin", "thread", thread(line, (-0.62, 0, 0.78), 0.0024), False)
    # Round vents: one for the passenger's side, one at each end.
    for y, size in ((-0.475, 0.026), (-0.185, 0.026)):
        vent(add, y, size)


def on_face(y, share):
    """A place on the dashboard's face, `share` of the way down, and the way that it looks."""
    top, low = FACE[0], FACE[-1]
    ahead, z = (a + share * (b - a) for a, b in zip(top, low))
    slope = (back_edge(y + 0.001) - back_edge(y - 0.001)) / 0.002
    out = unit(np.cross([slope, 1, 0], [low[0] - top[0], 0, low[1] - top[1]]))
    return np.array([back_edge(y) + ahead, y, z]), out if out[0] < 0 else -out


def vent(add, y, size):
    """A nozzle for air, with a frame of metal and three blades."""
    place, way = on_face(y, 0.5)
    add("cabin", "alloy", aimed(bezel(size, 0.0045, 0.0060, 26), place, way), False)
    add("cabin", "instrument", aimed(lathe([(size, 0.0035), (size, 0.0008), (0.0, 0.0008)], 26, 40), place, way), False)
    side = unit(np.cross(way, (0, 0, 1)))
    for up in (-0.42, 0.0, 0.42):
        half = 0.97 * size * np.sqrt(1 - up * up)
        middle = place + way * 0.0030 + np.cross(side, way) * up * size
        add("cabin", "dark plastic", loft([ring(middle + side * s * half, way * 0.0016 + np.array([0, 0, 0.0016]), (0, 0, 0.0028), 2.5, 5) for s in (-1, 1)]), False)


# --- Instruments ----------------------------------------------------------------------------------------------------

POD = np.array([0.505, SEAT, 0.806])
TILT = 0.30
AROUND = 36  # Places round the hood's edge.


def pod(across, up, ahead):
    """From the hood's own axes, which look at the driver, to the car's."""
    c, s = np.cos(TILT), np.sin(TILT)
    return POD + np.array([ahead * c + up * s, across, up * c - ahead * s])


def instruments(add):
    """Three round dials below a hood. The game's display has the numbers, so they have marks and no needles."""
    half, high = 0.166, 0.071

    def lip(size, ahead, lean=0.0):
        """A ring round the dials. The upper edge comes further towards the driver by `lean`."""
        line = ring((0, 0, 0), (half * size, 0, 0), (0, high * size**1.7, 0), 2.7, AROUND)
        return [pod(u, v if v > 0 else 1.25 * v, ahead - lean * (v / high + 1)) for u, v, _ in line]

    shell = [lip(0.965, 0.004), lip(0.965, -0.034, 0.013), lip(0.985, -0.040, 0.014), lip(1.010, -0.040, 0.014), lip(1.030, -0.034, 0.013), lip(1.035, -0.020, 0.008), lip(1.02, 0.030), lip(0.96, 0.066), lip(0.86, 0.094), lip(0.70, 0.112), lip(0.45, 0.123), [pod(0, 0, 0.127)] * AROUND]
    skin = grid(shell, closed=True)
    add("cabin", "leather", skin if np.sum(skin.normals[5 * AROUND : 8 * AROUND] * (skin.points[5 * AROUND : 8 * AROUND] - POD)) > 0 else skin.flipped(), False)
    face = grid([lip(0.97, 0.003), [pod(0, 0, 0.003)] * AROUND], closed=True)
    add("cabin", "instrument", facing(face, EYES), False)
    add("cabin", "thread", thread([p + np.array([-0.0012, 0, 0]) for p in lip(0.9850, -0.0405, 0.0140)], pod(0, 0, -1) - pod(0, 0, 0), 0.0024, True), False)
    out = unit(pod(0, 0, -1) - pod(0, 0, 0))
    # Middle across, radius, marks, and how many of them at the end are red.
    for across, radius, marks, red in ((0.0, 0.0500, 25, 5), (0.1010, 0.0345, 13, 0), (-0.1010, 0.0345, 13, 3)):
        middle = pod(across, 0.002, 0.0028)
        add("cabin", "alloy", aimed(bezel(radius, 0.0032, 0.0085, 34 if across == 0 else 26, True), middle, out), False)
        plate = lathe([(radius, 0.0032), (0.60 * radius, 0.0022), (0.0, 0.0022)], 26, 10)
        add("cabin", "instrument", aimed(plate, middle, out), False)
        if across == 0:
            add("cabin", "steel", aimed(bezel(0.52 * radius, 0.0010, 0.0032, 26), middle, out), False)
        add("cabin", "dark plastic", aimed(dome(0.15 * radius, 0.0050, 14, 3), middle, out), False)
        shapes = {"marking": [], "belt": []}
        for i in range(marks):
            # From the lower left over the top to the lower right.
            turn = np.radians(-130 + 260 * i / (marks - 1))
            is_long = i % 4 == 0
            shapes["belt" if i >= marks - red else "marking"].append(mark(across, radius, turn, 0.66 if is_long else 0.78, 0.93, 0.0017 if is_long else 0.0010))
        for material, meshes in shapes.items():
            if meshes:
                add("cabin", material, joined(meshes), False)
    # Small lamps between them, all dark but one.
    for across, up, material in ((-0.0585, 0.040, "mark"), (0.0585, 0.040, "belt"), (-0.0585, -0.040, "marking"), (0.0585, -0.040, "steel")):
        add("cabin", material, aimed(dome(0.0036, 0.0022, 10, 2), pod(across, up, 0.003), out), False)


def mark(across, radius, turn, near, far, half):
    """A thin plate on a dial's face, which is a little hollow."""
    # The driver has the car's left side on the left.
    way, side = np.array([-np.sin(turn), np.cos(turn)]), np.array([np.cos(turn), np.sin(turn)])
    corners = []
    for r, s in ((near, -1), (far, -1), (far, 1), (near, 1)):
        u, v = way * r * radius + side * s * half
        high = 0.0022 + 0.0010 * max(0.0, (r - 0.60) / 0.40)
        corners.append(pod(across + u, 0.002 + v, 0.0028 - high - 0.0007))
    return facing(Mesh(corners, [(0, 1, 2), (0, 2, 3)]), EYES)


# --- Between the seats ----------------------------------------------------------------------------------------------


def stack(add):
    """Switches below the middle of the dashboard, and the start button beside the wheel."""
    for i, y in enumerate((-0.055, -0.0185, 0.0185, 0.055)):
        place, way = on_face(y, 0.50)
        add("cabin", "alloy", aimed(bolt(0.0075, 0.0035), place, way), False)
        # Two up and two down.
        tip = place + way * 0.021 + np.array([0, 0, 0.007 if i % 3 else -0.007])
        add("cabin", "alloy", bar([place + way * 0.002, tip], [0.0022, 0.0036], 7), False)
    place, way = on_face(0.145, 0.5)
    add("cabin", "alloy", aimed(bezel(0.0125, 0.003, 0.0045, 22), place, way), False)
    add("cabin", "belt", aimed(dome(0.0125, 0.0045, 20, 3), place, way), False)
    # The shroud of the steering column, with a lever on either side.
    axis = lean() @ np.array([1.0, 0, 0])
    middle = np.array(STEERING_WHEEL)
    shroud = [ring(middle + axis * far, (0, half, 0), lean() @ np.array([0, 0, high]), 2.8, 16) for far, half, high in ((0.052, 0.030, 0.028), (0.058, 0.037, 0.034), (0.110, 0.041, 0.038), (0.235, 0.046, 0.043))]
    add("cabin", "dark plastic", creased(loft(shroud), 50), False)
    for side in (-1, 1):
        root = middle + axis * 0.075
        line = [root + (0, side * 0.030, 0.010), root + (-0.004, side * 0.075, 0.020), root + (-0.012, side * 0.118, 0.026)]
        add("cabin", "dark plastic", bar(line, [0.0052, 0.0058, 0.0078], 8), False)


def tunnel(add):
    """The hump over the shaft, a console on it, the gear lever in its boot, and the hand brake."""
    top = lambda x: np.interp(x, [-0.54, -0.30, 0.10, 0.35, 0.62], [0.355, 0.365, 0.405, 0.470, 0.545])
    hump = []
    for x in (-0.56, -0.40, -0.20, 0.0, 0.15, 0.27, 0.36, 0.45, 0.56, 0.70):
        high = top(x)
        hump.append(ring((x, 0, 0.5 * (high + 0.10)), (0, 0.078, 0), (0, 0, 0.5 * (high - 0.10)), 5, 20))
    add("cabin", "leather", creased(loft(hump), 50), False)
    # A plate of metal with the lever in its middle.
    slope = np.arctan2(top(0.26) - top(0.10), 0.16)
    turn = np.array([[np.cos(slope), 0, -np.sin(slope)], [0, 1, 0], [np.sin(slope), 0, np.cos(slope)]])
    base = np.array([0.18, 0, top(0.18) + 0.001])
    plate = creased(slab(rounded([(-0.085, -0.056), (0.075, -0.056), (0.075, 0.056), (-0.085, 0.056)], 0.022, 0.006), -0.004, 0.0040, 0.0012), 30)
    add("cabin", "steel", plate.turned(turn).moved(base), False)
    up = turn @ np.array([0, 0, 1.0])
    boot = [(0.043, 0.003), (0.044, 0.008), (0.035, 0.014), (0.037, 0.020), (0.028, 0.026), (0.030, 0.032), (0.021, 0.038), (0.022, 0.044), (0.013, 0.052), (0.0105, 0.060), (0.0, 0.060)]
    knob = base + np.array([-0.030, 0, 0.135])
    add("cabin", "leather", aimed(lathe(boot, 16, 100), base, unit(0.7 * up + 0.3 * unit(knob - base))), False)
    add("cabin", "alloy", aimed(bezel(0.043, 0.0045, 0.0065, 26), base + 0.003 * up, up), False)
    add("cabin", "alloy", bar([base + 0.045 * up, base + 0.55 * (knob - base), knob], [0.0062, 0.0060, 0.0055], 10), False)
    way = unit(knob - base)
    add("cabin", "alloy", aimed(lathe([(0.0, -0.030), (0.0095, -0.030), (0.0125, -0.022), (0.0195, -0.012), (0.0235, 0.000), (0.0230, 0.010), (0.0175, 0.019), (0.009, 0.0235), (0.0, 0.0240)], 20, 60), knob, way), False)
    # The hand brake lies beside it.
    root, grip = np.array([-0.19, -0.040, top(-0.19) + 0.004]), np.array([-0.012, -0.040, top(-0.02) + 0.062])
    add("cabin", "alloy", bar([root - (0.02, 0, 0.02), root + 0.45 * (grip - root)], 0.0075, 8), False)
    add("cabin", "leather", bar([root + share * (grip - root) for share in (0.42, 0.46, 0.7, 0.94, 0.98)], [0.0095, 0.0125, 0.0135, 0.0125, 0.009], 10), False)
    add("cabin", "alloy", aimed(dome(0.0062, 0.006, 10, 2), grip, unit(grip - root)), False)
    # A tray for small things behind the lever.
    tray = np.array([0.015, 0.030, top(0.015) + 0.0005])
    add("cabin", "alloy", aimed(bezel(0.028, 0.003, 0.005, 20), tray, (0, 0, 1)), False)
    add("cabin", "instrument", aimed(lathe([(0.028, 0.002), (0.0, 0.002)], 20, 40), tray, (0, 0, 1)), False)


def pedals(add):
    """Three plates with holes for the grip's sake, on arms that hang from above, a rest for the left foot, and mats."""
    for y, wide, high, low in ((SEAT + 0.075, 0.030, 0.034, 0.300), (SEAT - 0.010, 0.036, 0.034, 0.300), (SEAT - 0.100, 0.024, 0.062, 0.275)):
        middle = np.array([0.678, y, low])
        way = unit(np.array([-0.93, 0, 0.36]))
        up = unit(np.array([0.36, 0, 0.93]))
        plate = creased(slab(rounded([(-wide, -high), (wide, -high), (wide, high), (-wide, high)], 0.009, 0.006), 0.0, 0.007, 0.0015), 30)
        add("cabin", "steel", plate.turned(np.stack([np.cross(up, way), up, way], axis=1)).moved(middle), False)
        for step in np.arange(-high + 0.012, high - 0.006, 0.0165):
            line = [middle + up * step + way * 0.0072 + np.array([0, side * (wide - 0.007), 0]) for side in (-1, 1)]
            add("cabin", "dark plastic", bar(line, 0.0026, 4), False)
        add("cabin", "steel", bar([middle, middle + (0.030, 0, 0.060), middle + (0.050, 0, 0.26)], 0.008, 6), False)
    for y in (SEAT + 0.165, -SEAT):
        half = 0.030 if y > 0 else 0.15
        corners = [(0.640, y - half, 0.176), (0.640, y + half, 0.176), (0.745, y + half, 0.300), (0.745, y - half, 0.300)]
        add("cabin", "steel", facing(Mesh(corners, [(0, 1, 2), (0, 2, 3)]), (0, y, 0.9)), False)
    for y in (-SEAT, SEAT):
        mat = creased(slab(rounded([(0.14, -0.19), (0.60, -0.19), (0.60, 0.19), (0.14, 0.19)], 0.03, 0.03), 0.0, 0.008, 0.003), 30)
        add("cabin", "cloth", mat.moved((0, y, FLOOR)), False)
