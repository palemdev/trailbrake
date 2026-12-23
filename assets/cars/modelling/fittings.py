"""What is fixed to the skin outside: glass, lamps, mirrors, hoops, wheel wells, the floor, diffuser and exhausts."""

import numpy as np

from . import surface
from .body import Arch, deeper
from .dimensions import SEAT
from .shapes import bar, creased, lathe, loft, ring, slab
from .surface import FROM_AHEAD, Mesh, Outline, clip, grid, joined, rounded, rounded_edge, unit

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
    # The lamps lie in the dark panel, and follow it.
    behind = lambda p: p[:, 0] < -1.5
    lamp = Outline(rounded([(0.34, 0.545), (0.575, 0.545), (0.590, 0.615), (0.34, 0.615)], [0.034, 0.030, 0.030, 0.034]), *FROM_AHEAD, behind)
    dense = panels.dense("tail panel")
    add("brake_lamps", "brake lamp", pill(dense, lamp, 18, 0.003, 0.012, 1))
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


def facing(mesh, way):
    return mesh if np.sum(mesh.normals @ np.asarray(way, float)) > 0 else mesh.flipped()


def pill(dense, outline, most, depth, high, steps=2):
    """A lamp with round ends that follows the skin at this depth, and stands out from its housing by `high`."""
    piece = deeper(surface.thin(clip(dense, -outline.at(dense) - 0.003), most, 0.0008 / steps), depth)
    parts = [piece]
    for chain in surface.chains(surface.borders(piece)):
        parts.append(surface.roll(piece, chain, rounded_edge(0.003, high, steps)))
    return joined(parts)


def headlamps(add, panels, frame):
    """A bright pill in a dark housing, as at the tail, under a cover that carries on the skin."""
    middle, right, up, out = frame
    add("glass", "glass", deeper(panels.pieces["lamp"], 0.001))
    line = rounded([(-0.112, -0.026), (0.090, -0.019), (0.090, 0.019), (-0.112, 0.030)], [0.0275, 0.0185, 0.0185, 0.0275])
    dense = panels.dense("lamp")
    add("body", "lamp", pill(dense, Outline(line, right, up, None, middle), 50, 0.020, 0.026))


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
    """A low screen without a frame, which the driver looks over."""
    rows = []
    shares = np.linspace(-1, 1, 23)
    for up in np.linspace(0, 1, 3):
        row = []
        for share in shares:
            x, y = screen_line(abs(share))
            high = SCREEN_HIGH * (0.06 + 0.94 * (1 - abs(share) ** 3) ** 0.9)
            x, y = x - 0.95 * high * up ** 1.08, y - 0.10 * high * up
            row.append((x, np.sign(share) * y, ground.height(*screen_line(abs(share))) - 0.006 + (high + 0.006) * up))
        rows.append(row)
    outer = facing(grid(rows), (1, 0, 0.6))
    inner = deeper(outer, 0.005).flipped()
    top = grid([np.array(rows[-1]), np.array(rows[-1]) - outer.normals[-len(shares):] * 0.005])
    add("glass", "glass", joined([outer, inner, facing(top, (0, 0, 1))]), False)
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
    add("body", "paint", loft(shell[::-1]))
    add("body", "dark plastic", facing(grid(glass, closed=True), (-1, 0, 0)))
    disc = grid([glass[-1], np.repeat([(x - 0.025, y, z)], 24, axis=0)], closed=True)
    add("body", "mirror", facing(disc, (-1, 0, 0)))
    foot = ground.height(x + 0.03, 0.735)
    arm = [ring(place, (long, 0, 0), (0, 0.007, -0.007), 2, 10) for place, long in (((x + 0.045, 0.735, foot - 0.01), 0.036), ((x + 0.035, 0.785, foot + 0.040), 0.027), ((x + 0.018, 0.826, z - 0.03), 0.025))]
    add("body", "dark plastic", loft(arm))
