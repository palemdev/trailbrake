"""What is fixed to the skin outside: glass, lamps, mirrors, hoops, wheel wells, the floor, diffuser and exhausts."""

import numpy as np

from . import surface
from .body import Arch, deeper
from .dimensions import SEAT
from .shapes import aimed, bar, bezel, bolt, creased, dome, lathe, loft, ring, slab
from .surface import FROM_AHEAD, FROM_THE_SIDE, Mesh, Outline, clip, evenly, grid, joined, rounded, rounded_edge, unit

HOOP_BAR = 0.019


def build(car, add, panels, ground, lamp_frame):
    wells(car, add, panels)
    floor(car, add, panels)
    tail(car, add, panels, ground)
    headlamps(add, panels, lamp_frame)
    mouth(add)
    hoops(car, add)
    windscreen(add, ground)
    mirrors(add, ground)
    openings(add, panels, ground)
    fuel_cap(add, ground)


def wells(car, add, panels):
    """Dark tunnels behind the arches, which stay below the skin."""
    mesh = panels.pieces["body"]
    lines = {name: line for name, line in panels.borders("body") if "arch" in name}
    for name, axle, inner in (("front arch", car.front, 0.455), ("rear arch", car.rear, 0.53)):
        line = lines[name]
        edge = mesh.points[line] + surface.across(mesh.points, mesh.normals, line) * 0.006
        edge[:, 1] -= 0.026
        # Down to the floor, but not behind the rear wheel, where the skin ends higher.
        if edge[0][0] > edge[-1][0]:
            edge = edge[::-1]
        ends = [np.array([edge[i][0], edge[i][1] - 0.03, 0.135]) for i in (0, -1)]
        edge = np.concatenate([[ends[0]] if axle.x > 0 else edge[:0], edge, [ends[1]]])
        ground = surface.Ground(panels.whole)
        rows = []
        for share in np.linspace(0, 1, 3):
            row = edge.copy()
            row[:, 1] += share * (inner - row[:, 1])
            top = np.array([ground.height(x, y) for x, y in row[:, :2]]) - 0.012
            row[:, 2] = np.minimum(row[:, 2], top)
            rows.append(row)
        foot = np.repeat([(axle.x, inner, rows[-1][:, 2].min())], len(edge), axis=0)
        for part in (grid(rows), grid([rows[-1], foot])):
            hub = np.array([axle.x, axle.y, axle.z])
            inward = np.sum(part.normals * (hub - part.points)) > 0
            add("body", "dark plastic", part if inward else part.flipped())


def floor(car, add, panels):
    """A flat floor from the splitter to the diffuser, with room for the wheels."""
    line = [p for piece in ("body", "sill") for name, chain in panels.borders(piece) if name == "bottom" for p in panels.pieces[piece].points[chain]]
    line = np.array(sorted(line, key=lambda p: (np.arctan2(p[1], p[0]))))
    front, rear = Arch(car.front), Arch(car.rear)
    ahead = line[line[:, 0] > front.x + front.radius - 0.01]
    beside = line[(line[:, 0] < front.x - front.radius + 0.01) & (line[:, 0] > rear.x + rear.radius - 0.01)]
    pick = lambda points, step: points[np.unique(np.concatenate([np.arange(0, len(points), step), [len(points) - 1]]))]
    ahead, beside = pick(ahead, 2), pick(beside, 4)
    grown = lambda points, by: points[:, :2] + by * unit(np.stack([np.gradient(points[:, 1]), -np.gradient(points[:, 0])], axis=1))
    ahead, beside = grown(ahead, 0.022), grown(beside, -0.006)
    ahead[0, 1] = 0.0
    end = -1.42
    left = np.concatenate([ahead, [(ahead[-1][0] + 0.004, 0.45), (beside[0][0] - 0.004, 0.45)], beside, [(beside[-1][0], 0.52), (end, 0.52)]])
    right = left[1:][::-1] * np.array([1, -1])
    add("body", "dark plastic", creased(slab(np.concatenate([left, right]), 0.117, 0.133, 0.004), 30), False)


def tail(car, add, panels, ground):
    tail_lamps(add, panels)
    # The ramp of the diffuser, its fins, and two pipes between them.
    ramp = [[(-1.41, y, 0.118), (-1.55, y, 0.150), (-1.67, y, 0.215), (-1.712, y, 0.262), (-1.715, y, 0.335)] for y in (0.0, 0.25, 0.56)]
    add("body", "dark plastic", facing(grid(ramp), (0, 0, -1)))
    # From the edge of the skin to the ramp, seen from below.
    mesh = panels.pieces["body"]
    edge = np.concatenate([mesh.points[chain] for name, chain in panels.borders("body") if name == "bottom" and mesh.points[chain][:, 0].max() < -1.2])
    edge = edge[np.argsort(np.arctan2(edge[:, 1] - 0.5, -edge[:, 0] - 1.5))][::2] + np.array([0, 0, 0.006])
    near = np.array([(max(x, -1.712), 0.56, np.interp(-max(x, -1.712), [1.42, 1.55, 1.67, 1.712], [0.120, 0.150, 0.215, 0.262])) for x, _, _ in edge])
    edge, near = np.concatenate([edge[:1], edge]), np.concatenate([[(-1.42, 0.56, 0.120)], near])
    add("body", "dark plastic", facing(grid([edge, near]), (0, 0, -1)))
    for y in (0.17, 0.33, 0.49):
        line = [(-1.50, 0.130), (-1.50, 0.155), (-1.725, 0.290), (-1.750, 0.290), (-1.742, 0.205), (-1.70, 0.168)]
        fin = slab(line, -0.004, 0.004, 0.0015)
        fin = Mesh(fin.points[:, [0, 2, 1]] + np.array([0, y, 0]), fin.triangles[:, ::-1], fin.normals[:, [0, 2, 1]])
        add("body", "dark plastic", creased(fin, 30))
    pipe = lathe([(0.036, 0.05), (0.0375, 0.0), (0.0395, -0.003), (0.042, 0.0), (0.043, 0.012), (0.043, 0.12)], 24, 40)
    pipe = pipe.turned([[0, 1, 0], [1, 0, 0], [0, 0, 1]]).flipped_winding()
    add("body", "alloy", pipe.moved((-1.805, 0.062, 0.318)))
    add("body", "dark plastic", facing(grid([ring((-1.755, 0.062, 0.318), (0, size, 0), (0, 0, size), 2, 16) for size in (0.0, 0.037)], closed=True), (-1, 0, 0)))


def tail_lamps(add, panels):
    """In the dark panel, which they follow: a band of light round three cells, in a thin frame of metal."""
    skin = Skin(panels.dense("tail panel"), (1, 0, 0))

    def drawn(corners, radii, by):
        """The line, moved inwards by so much. Each round corner has five places."""
        middle = np.mean(corners, axis=0)
        moved = [np.asarray(c, float) + by * np.sign(middle - c) for c in corners]
        return [(0, y, z) for y, z in rounded(moved, [max(radius - by, 0) for radius in radii], 1.0)]

    frame = lambda by: drawn([(0.34, 0.545), (0.575, 0.545), (0.590, 0.615), (0.34, 0.615)], [0.034, 0.030, 0.030, 0.034], by)
    add("body", "alloy", skin.raised([(frame(-0.0050), -0.014), (frame(-0.0050), -0.0065), (frame(-0.0010), -0.0050), (frame(-0.0008), -0.014)]))
    add("brake_lamps", "brake lamp", skin.raised([(frame(0.0), -0.014), (frame(0.0004), -0.0045), (frame(0.0025), -0.0025), (frame(0.0090), -0.0035), (frame(0.0100), -0.014)]))
    for corners, radii in (
        ([(0.3555, 0.5590), (0.4240, 0.5590), (0.4240, 0.6010), (0.3555, 0.6010)], [0.0175, 0, 0, 0.0175]),
        ([(0.4280, 0.5590), (0.4960, 0.5590), (0.4960, 0.6010), (0.4280, 0.6010)], [0, 0, 0, 0]),
        ([(0.5000, 0.5590), (0.5670, 0.5590), (0.5765, 0.6010), (0.5000, 0.6010)], [0, 0.0165, 0.0165, 0]),
    ):
        add("brake_lamps", "brake lamp", skin.raised([(drawn(corners, radii, 0.0), -0.014), (drawn(corners, radii, 0.0), -0.0080), (drawn(corners, radii, 0.0030), -0.0055)], True))


class Skin:
    """Puts lines that are drawn on a plane onto a piece of the skin. `way` is where one looks to while drawing."""

    def __init__(self, mesh, way):
        from mathutils.bvhtree import BVHTree

        self.mesh, self.way, self.tree = mesh, np.asarray(way, float), BVHTree.FromPolygons(mesh.points.tolist(), mesh.triangles.tolist())

    def at(self, place, high=0.0):
        """What is so high above the skin at this place of the plane."""
        start = np.asarray(place, float) - self.way * (3.0 + np.asarray(place) @ self.way)
        found, _, face, _ = self.tree.ray_cast(start.tolist(), self.way.tolist())
        if found is None:
            found, _, face, _ = self.tree.find_nearest((np.asarray(place) + self.way * ((self.mesh.points[0] - place) @ self.way)).tolist())
        return np.array(found) + high * unit(self.mesh.normals[self.mesh.triangles[face]].sum(axis=0))

    def raised(self, lines, is_filled=False):
        """A solid through closed lines with as many places each, and each so high. The last one can be filled."""
        rows = [[self.at(p, high) for p in line] for line, high in lines]
        if is_filled:
            rows.append([np.mean(rows[-1], axis=0)] * len(rows[-1]))
        mesh = creased(grid(rows, closed=True), 40)
        # The highest line looks out of the skin.
        top = int(np.argmax([high for _, high in lines]))
        own = np.isin(np.round(mesh.points, 6).view([("", float)] * 3).ravel(), np.round(np.array(rows[top]), 6).view([("", float)] * 3).ravel())
        return mesh if np.sum(mesh.normals[own] @ -self.way) > 0 else mesh.flipped()


def facing(mesh, way):
    return mesh if np.sum(mesh.normals @ np.asarray(way, float)) > 0 else mesh.flipped()


def pill(dense, outline, most, depth, high, steps=2):
    """A lamp with round ends that follows the skin at this depth, and stands out from its housing by `high`."""
    return lens(dense, -outline.at(dense) - 0.003, most, depth, high, 0.003, steps)


def lens(dense, inside, most, depth, high, radius=0.0015, steps=1):
    """What `inside` says is positive, as a plate that follows the skin at this depth and is so high."""
    piece = deeper(surface.thin(clip(dense, inside), most, 0.0008 / steps), depth)
    parts = [piece]
    for chain in surface.chains(surface.borders(piece)):
        parts.append(surface.roll(piece, chain, rounded_edge(radius, high, steps)))
    return joined(parts)


def headlamps(add, panels, frame):
    """Two round projectors in frames of metal and a thin line of light, under a cover that carries on the skin."""
    from mathutils.bvhtree import BVHTree

    middle, right, up, out = frame
    add("glass", "glass", deeper(panels.pieces["lamp"], 0.001))
    dense = panels.beyond["lamp"]
    tree = BVHTree.FromPolygons(dense.points.tolist(), dense.triangles.tolist())

    def below(a, b, depth):
        """A place in the plane that touches the skin, moved this deep below the skin."""
        start = middle + a * right + b * up + 0.1 * out
        found = tree.ray_cast(start.tolist(), (-out).tolist())[0]
        return (start - 0.1 * out if found is None else np.array(found)) - depth * out

    # They look ahead more than the skin does.
    ahead = unit(out + 0.55 * np.array([1.0, 0, 0]))
    for a, b, radius in ((-0.092, 0.001, 0.0350), (0.000, 0.002, 0.0290)):
        place = below(a, b, 0.036)
        add("body", "alloy", aimed(bezel(radius, 0.0045, 0.017, 30, True), place, ahead))
        # A bowl of metal round the lens.
        add("body", "alloy", aimed(lathe([(radius, 0.014), (0.66 * radius, 0.004)], 30, 60), place, ahead))
        add("body", "lamp", aimed(lathe([(0.68 * radius, 0.002), (0.68 * radius, 0.007), (0.60 * radius, 0.0115), (0.34 * radius, 0.0155), (0.0, 0.017)], 24, 50), place, ahead))
    # The line runs along the inner edge, from the front to the tip behind.
    line = [(-0.118, 0.046), (-0.060, 0.0505), (0.000, 0.0500), (0.060, 0.0430), (0.120, 0.0320), (0.180, 0.0175)]
    add("body", "lamp", bar([below(a, b, 0.017) for a, b in line], 0.0042, 8, 14))
    # A blade carries it, and covers the end of the housing behind the projectors.
    rows = [[below(a, b - inside, depth) for a, b in line] for inside, depth in ((-0.004, 0.0230), (0.004, 0.0215), (0.012, 0.0300), (0.012, 0.0440))]
    add("body", "dark plastic", facing(grid(rows), out))
    for a in (0.070, 0.098, 0.126):
        half = 0.017 - 0.10 * (a - 0.07)
        add("body", "alloy", bar([below(a + 0.004, -half - 0.004, 0.030), below(a, half - 0.004, 0.030)], 0.0030, 6))


def openings(add, panels, ground):
    """What is in the holes of doors, fenders and bonnet."""
    # The door's handle: a flap of metal, and room for the fingers before it.
    skin = Skin(panels.whole, (0, -1, 0))
    flap = lambda by: [(x, 0, z) for x, z in evenly(rounded([(-0.348 + by, 0.5598 + by), (-0.262 - by, 0.5598 + by), (-0.250 - by, 0.5862 - by), (-0.348 + by, 0.5862 - by)], [0.0125, 0.004, 0.004, 0.0125], 0.002), 26)]
    add("body", "alloy", skin.raised([(flap(0.0), -0.012), (flap(0.0), -0.0020), (flap(0.0015), -0.0005), (flap(0.0060), 0.0)], True))
    # Blades across the gill behind the front wheel.
    for low, high in ((0.440, 0.425), (0.495, 0.480), (0.550, 0.535)):
        blade = []
        for x, z in ((0.655, low), (0.785, high + 0.020)):
            y = ground.side(x, z)
            blade.append(ring((x, y - 0.018, z), (0, 0.013, -0.006), (0, 0.0015, 0.0028), 2.6, 10))
        add("body", "dark plastic", loft(blade))
    # And in the bonnet's outlets. They lean back, as the air does.
    for x in np.linspace(1.062, 1.268, 6):
        outer = np.interp(x, [1.030, 1.300], [0.372, 0.335])
        blade = []
        for y in np.linspace(0.226, outer + 0.006, 4):
            blade.append(ring((x, y, ground.height(x, y) - 0.0135), (0.0135, 0, -0.0080), (0.0014, 0, 0.0024), 2.6, 10))
        add("body", "dark plastic", loft(blade))


def fuel_cap(add, ground):
    """A racing cap on the left rear fender: a ring with six screws, a lid and a lever."""
    place, out = ground.facing(-0.900, 0.700)
    base = place - 0.0045 * out
    add("body", "alloy", aimed(lathe([(0.0560, 0.0), (0.0560, 0.0070), (0.0545, 0.0085), (0.0440, 0.0090), (0.0425, 0.0075)], 40, 40), base, out), False)
    add("body", "dark plastic", aimed(lathe([(0.0430, 0.0080), (0.0400, 0.0060), (0.0385, 0.0060)], 40, 60), base, out), False)
    add("body", "alloy", aimed(lathe([(0.0390, 0.0050), (0.0390, 0.0125), (0.0370, 0.0145), (0.0180, 0.0160), (0.0, 0.0160)], 36, 30), base, out), False)
    along = unit(np.cross((0, 1, 0), out))
    side = np.cross(out, along)
    for i in range(6):
        a = np.pi * (i + 0.5) / 3
        add("body", "steel", aimed(bolt(0.0035, 0.0022), base + 0.0090 * out + 0.0495 * (np.cos(a) * along + np.sin(a) * side), out), False)
    lever = [ring(base + (0.0160 + high) * out + far * along, wide * side, 0.0035 * out, 3, 10) for far, wide, high in ((-0.034, 0.0060, 0.0), (-0.020, 0.0075, 0.002), (0.020, 0.0075, 0.002), (0.030, 0.0060, 0.0))]
    add("body", "steel", creased(loft(lever), 50), False)


def mouth(add):
    """One bar across the opening, like a wing."""
    rings = []
    for y in np.linspace(-0.50, 0.50, 13):
        x = 2.050 - 0.075 * abs(y / 0.47) ** 2.2
        rings.append(ring((x, y, 0.262), (0.022, 0, 0.003), (0, 0, 0.0065), 2.4, 10))
    add("body", "dark plastic", loft(rings), False)


def hoops(car, add):
    """One behind each seat. Together they are as wide and as high as the car file's."""
    half = 0.5 * car.body.roof_width - SEAT - HOOP_BAR
    turn = np.linspace(0, np.pi, 17)
    top = car.body.roof - HOOP_BAR
    arc = [(car.body.roof_position, SEAT + half * np.cos(a), top - half + half * np.sin(a)) for a in turn]
    leg = lambda y: [(car.body.roof_position + 0.004, y, z) for z in (0.74, 0.88)]
    add("body", "alloy", bar(leg(arc[0][1]) + arc + leg(arc[-1][1])[::-1], HOOP_BAR, 10))


SCREEN_HIGH = 0.165


def screen_line(share):
    """The foot of the windscreen, from the middle to the door."""
    a = 0.5 * np.pi * share
    return 0.47 + 0.275 * np.cos(a) ** 0.75, 0.695 * np.sin(a) ** 0.9


def windscreen(add, ground):
    """A low screen without a frame, which the driver looks over. It is a single sheet: the game draws it from both sides,
    and counts what a pane mirrors on its front and on its back."""
    rows = []
    shares = np.linspace(-1, 1, 33)
    for up in np.linspace(0, 1, 5):
        row = []
        for share in shares:
            x, y = screen_line(abs(share))
            high = SCREEN_HIGH * (0.06 + 0.94 * (1 - abs(share) ** 3) ** 0.9)
            x, y = x - 0.95 * high * up ** 1.08, y - 0.10 * high * up
            row.append((x, np.sign(share) * y, ground.height(*screen_line(abs(share))) - 0.006 + (high + 0.006) * up))
        rows.append(row)
    add("glass", "glass", facing(grid(rows), (1, 0, 0.6)), False)
    # A thin strip that holds it.
    foot = np.array(rows[0]) + np.array([0, 0, 0.004])
    add("body", "dark plastic", bar(foot, 0.0075, 6), False)


def mirrors(add, ground):
    x, y, z = 0.485, 0.845, 0.803
    shell, sizes = [], [(-0.030, 0.97), (-0.024, 1.0), (0.004, 0.97), (0.030, 0.82), (0.048, 0.55), (0.056, 0.22)]
    for along, size in sizes:
        shell.append(ring((x + along, y, z), (0, 0.084 * size, 0), (0, 0.006 * size, 0.047 * size), 2.7, 24))
    glass = [ring((x - 0.030, y, z), (0, 0.084 * s, 0), (0, 0.006 * s, 0.047 * s), 2.7, 24) for s in (0.97, 0.90)]
    glass.append(ring((x - 0.025, y, z), (0, 0.074, 0), (0, 0.005, 0.041), 2.7, 24))
    # Open where the glass is.
    shell.append(np.repeat([(x + 0.0575, y, z)], 24, axis=0))
    skin = grid(shell, closed=True)
    outward = np.sum(skin.normals * (skin.points - np.array([x, y, z]))) > 0
    add("body", "paint", skin if outward else skin.flipped())
    add("body", "dark plastic", facing(grid(glass, closed=True), (-1, 0, 0)))
    disc = grid([glass[-1], np.repeat([(x - 0.025, y, z)], 24, axis=0)], closed=True)
    add("body", "mirror", facing(disc, (-1, 0, 0)))
    foot = ground.height(x + 0.03, 0.735)
    arm = [ring(place, (long, 0, 0), (0, 0.007, -0.007), 2, 10) for place, long in (((x + 0.045, 0.735, foot - 0.01), 0.036), ((x + 0.035, 0.785, foot + 0.040), 0.027), ((x + 0.018, 0.826, z - 0.03), 0.025))]
    add("body", "dark plastic", loft(arm))
