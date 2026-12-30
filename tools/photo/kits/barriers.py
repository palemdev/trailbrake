"""Barriers of all kinds: steel rails, tyre walls, concrete blocks and wire fences. Their faces are where a car touches them.

A place can only turn a shape, and not tilt it. So each piece is there for several slopes, and `lay` puts straight pieces of 8, 4,
2 or 1 m along the wall's face, each as long as the bend and the slope allow. What no track uses isn't in its files.

A shape as high as a rail changes to its last one about 5 m from the eye, so the last one is what one sees nearly always.
"""
import numpy as np

WALL = 1.0  # how high all walls are
DEEP = 0.45  # a block of concrete, from its face to its back
RADIUS, HIGH = 0.31, 5  # of a tyre, and how many are above each other
BEHIND = 2 * RADIUS + 0.02  # from the tyres' face to the concrete behind them
FENCE, KNEE, LEAN, FROM_FACE = 3.2, 2.6, 0.45, 0.22  # as `fence` in game/scenery/src/all/barriers.rs has them
LENGTHS = {8: 0.01, 4: 0.01, 2: 0.02, 1: 0.04}  # each with its steps of slope
BLOCKS = {**LENGTHS, 0.5: 0.04}  # of concrete there are shorter ones too, for the sharp corners of the Möwenkai
STACKS = {4: 0.02, 1: 0.04}  # for tyres: how many beside each other
STEEPEST = 0.14
SPREAD = np.radians(24)  # of the wedge that closes the top between two blocks, to each side


def slopes(step):
    most = round(STEEPEST / step)
    return [(f"{'m' if i < 0 else 'p'}{abs(i)}", i * step) for i in range(-most, most + 1)]


# ---- The shapes

# Bands of the sheet, from the top, as shares of its height. Each is 4 m long, over the sheet's whole width.
RAIL, BLOCK, TREAD, PAINTED, BELT, STEEL = (0, 256), (256, 512), (512, 608), (608, 704), (704, 960), (960, 1024)


def make(k):
    from lib.shapes import shape, together, unit

    sheet, wire = painted(k), wired(k)
    rubber, concrete = k.surface("rubber_old"), k.surface("concrete_stained")
    of_rubber, of_concrete, orange = k.colour("rubber_old", 0.6), k.colour("concrete_old", 1.1), k.colour("steel_orange")
    steel = k.surface("steel_painted")

    def at(band, share):
        """The sheet's v at a share of a band's height, from below."""
        low, high = band[0] + 3, band[1] - 3
        return (high - (high - low) * np.clip(share, 0, 1)) / 1024

    def strip(x, points, v, tilt, shift=0.0, colour=(1, 1, 1), sees=0.9, flat=False, number=None, wide=4.0):
        """Along x, over points (y, z) that go up at a side that looks to the track. `flat` gives each face a normal of its own."""
        points, v, sees = np.asarray(points, float), np.asarray(v, float), np.broadcast_to(np.asarray(sees, float), len(points))
        ways = np.diff(points, axis=0)
        ways = unit(np.column_stack([-ways[:, 1], ways[:, 0]]))
        out = []
        u = (np.asarray(x) - min(x)) / wide + shift
        rows = [[i, i + 1] for i in range(len(points) - 1)] if flat else [list(range(len(points)))]
        for row in rows:
            n = np.repeat(ways[row[:1]], 2, 0) if flat else unit(np.vstack([ways[:1], ways[:-1] + ways[1:], ways[-1:]]))
            p, uv, normal, seen = [], [], [], []
            for i, j in enumerate(row):
                for end in (0, 1):
                    p.append([x[end], points[j, 0], points[j, 1] + tilt * x[end]])
                    uv.append([u[end], v[j]])
                    normal.append([0, n[i, 0], n[i, 1]])
                    seen.append([sees[j]])
            t = [w for i in range(len(row) - 1) for w in ([2 * i, 2 * i + 1, 2 * i + 3], [2 * i, 2 * i + 3, 2 * i + 2])]
            out.append(shape(p, uv, normal, seen, colour, sheet if number is None else number, 1, t))
        return out

    def side(x, points, way, tilt, colour, number, sees=0.7, v=None, wide=2.0):
        """A flat end at x, over corners (y, z), which looks to `way` along x."""
        points = np.asarray(points, float)
        if way < 0:
            points = points[::-1]
        uv = np.column_stack([points[:, 0] / wide + 0.5, 1 - points[:, 1] / wide]) if v is None else np.column_stack([points[:, 0] / wide + 0.5, np.broadcast_to(v, len(points))])
        p = np.column_stack([np.full(len(points), x), points[:, 0], points[:, 1] + tilt * x])
        return shape(p, np.clip(uv, 0, 15.9), (way, 0, 0), sees, colour, number, 1, [[0, i, i + 1] for i in range(1, len(points) - 1)])

    def upright(x, y, z, tilt, thick, deep, colour=(1, 1, 1), whole=True):
        """A post of steel. Its foot isn't tilted."""
        a, b, c, d = x - thick / 2, x + thick / 2, y, y + deep
        low, high = z[0] + tilt * x, z[1] + tilt * x
        out, v = [], at(STEEL, np.array([0.1, 0.9]))
        faces = [((a, c), (b, c), (0, -1)), ((b, c), (b, d), (1, 0)), ((b, d), (a, d), (0, 1)), ((a, d), (a, c), (-1, 0))]
        for p, q, way in faces if whole else faces[:2] + faces[3:]:
            uv = [[low + 1, v[0]], [low + 1, v[1]], [high + 1, v[1]], [high + 1, v[0]]]
            out.append(shape([(*p, low), (*q, low), (*q, high), (*p, high)], np.array(uv) * (0.25, 1), (*way, 0), [[0.5], [0.5], [0.85], [0.85]], colour, sheet, 1, [[0, 1, 2], [0, 2, 3]]))
        out.append(shape([(a, c, high), (b, c, high), (b, d, high), (a, d, high)], [[0.1, v[0]], [0.12, v[0]], [0.12, v[1]], [0.1, v[1]]], (0, 0, 1), 0.9, colour, sheet, 1, [[0, 1, 2], [0, 2, 3]]))
        return out

    # ---- Rails

    def beam(fine):
        """From its lower edge up: y behind the face, and z, for a third of the rail's height."""
        if fine:
            s = np.linspace(0, 1, 13)
            y = 0.036 + 0.036 * np.cos(4 * np.pi * s)
            # Flatter at its crests and valley, as a W beam is.
            return np.column_stack([np.clip(0.036 + (y - 0.036) * 1.35, 0, 0.072), s])
        return np.array([(0.075, 0.0), (0.0, 0.23), (0.065, 0.5), (0.0, 0.77), (0.075, 1.0)])

    def rail(long, tilt, shift, level):
        """Three beams above each other, up to 1 m. `level` is 0 from near and 2 from afar."""
        half, out, each = long / 2, [], 0.98 / 3
        # Each reaches a little over the next one, so that no bend opens a gap.
        x = (-half - 0.012, half + 0.012)
        for number in range(3):
            low = 0.02 + number * each
            cuts = [x] if level else [(a, min(a + 2.0, half) + 0.012 * (min(a + 2.0, half) >= half)) for a in [x[0], *np.arange(-half + 2.0, half - 0.1, 2.0)]]
            for a, b in cuts:
                points = beam(level < 2) * (1, each - 0.012) + (0, low)
                share = (points[:, 1] - 0.02) / 0.98
                # The sky reaches the crests, and little of it the folds.
                sees = 1.0 - 4.0 * points[:, 0]
                out += strip((a, b), points, at(RAIL, share), tilt, shift + (a + half) / 4, sees=sees)
                if level < 2:
                    back = points[::-1] + (0.004, 0)
                    out += strip((a, b), back, at(RAIL, share[::-1]), tilt, shift + 0.37, (0.75, 0.75, 0.75), 0.6)
        if level == 2:
            out += strip(x, [(0.08, 1.0), (0.08, 0.02)], at(RAIL, np.array([0.95, 0.05])), tilt, shift + 0.37, (0.6, 0.6, 0.6), 0.6)
        posts = {8: (-3, -1, 1, 3), 4: (-1, 1), 2: (0,), 1: (0,)}[long]
        for place in posts:
            out += upright(place, 0.10, (-0.4, 1.03), tilt, 0.09, 0.06, whole=level < 2)
            if level == 0:
                for number in range(3):
                    z = 0.02 + (number + 0.5) * each
                    # What holds the beam, and its bolt with a washer.
                    out += block((place - 0.05, place + 0.05), (0.068, 0.104), (z - 0.055, z + 0.055), tilt)
                    out += bolt(place, 0.066, z, tilt, 0.017)
                    for along in (-0.11, 0.11):
                        for up in (-0.077, 0.077):
                            # A beam ends beside each second post, below the next one.
                            if (place + half) % 4 < 2:
                                out += bolt(place + 0.3 + along, 0.004, z + up, tilt, 0.011)
        return together(out)

    def block(x, y, z, tilt, colour=(0.8, 0.8, 0.8)):
        middle = tilt * (x[0] + x[1]) / 2
        out = strip(x, [(y[0], z[0] + middle), (y[0], z[1] + middle), (y[1], z[1] + middle)], at(STEEL, np.array([0.1, 0.8, 0.9])), 0, colour=colour, flat=True)
        for at_x, way in ((x[0], -1), (x[1], 1)):
            out.append(side(at_x, [(y[0], z[0] + middle), (y[1], z[0] + middle), (y[1], z[1] + middle), (y[0], z[1] + middle)], way, 0, colour, sheet, v=at(STEEL, 0.5)))
        return out

    def bolt(x, y, z, tilt, radius):
        q = np.arange(6) * np.pi / 3
        z = z + tilt * x
        ring = np.column_stack([x + radius * np.cos(q), np.full(6, y + 0.001), z + radius * np.sin(q)])
        p = np.vstack([[x, y - 0.5 * radius, z], ring])
        n = np.vstack([[0, -1, 0], unit(np.column_stack([np.cos(q), np.full(6, -0.8), np.sin(q)]))])
        return [shape(p, np.full((7, 2), (0.3, at(STEEL, 0.5))), n, 0.8, (0.9, 0.75, 0.62), sheet, 1, [[0, 1 + i, 1 + (i + 1) % 6] for i in range(6)])]

    def rail_end(way, level):
        """The last 40 cm: the beams go over into a flat plate, bolted on, whose corners are cut. `way` is where along x it ends."""
        out, high = [], 0.98
        x = np.array([0.012, -0.10, -0.40]) * -way
        cut = 0.10
        profile = beam(False)
        for number in range(3):
            low, each = 0.02 + number * high / 3, high / 3
            z = low + profile[:, 1] * (each - 0.012)
            a = np.column_stack([np.full(5, -way * 0.212), profile[:, 0], z])
            b = np.column_stack([np.full(5, 0.0), np.full(5, 0.012), z])
            ends = (a, b) if way > 0 else (b, a)
            p = np.stack(ends, 1).reshape(-1, 3)
            v = np.repeat(at(RAIL, (z - 0.02) / 0.98), 2)
            t = [w for i in range(4) for w in ([2 * i, 2 * i + 1, 2 * i + 3], [2 * i, 2 * i + 3, 2 * i + 2])]
            out.append(shape(p, np.column_stack([p[:, 0] / 4 + 0.6, v]), (0, -1, 0.1), 0.85, (0.95, 0.95, 0.95), sheet, 1, t))
        plate = [(0, 0.02), (0.2 - cut * 0.4, 0.02), (0.2, 0.02 + cut), (0.2, 1.0 - cut), (0.2 - cut * 0.4, 1.0), (0, 1.0)]
        plate = [(a * way, b) for a, b in plate][:: way]
        p = np.array([(a, 0.012, b) for a, b in plate])
        out.append(shape(p, np.column_stack([p[:, 0] / 4 + 0.65, at(RAIL, (p[:, 2] - 0.02) / 0.98)]), (0, -1, 0), 0.85, (0.9, 0.9, 0.9), sheet, 1, [[0, i, i + 1] for i in range(1, 5)]))
        back = p[::-1] + (0, 0.07, 0)
        out.append(shape(back, np.column_stack([back[:, 0] / 4 + 0.65, at(RAIL, (back[:, 2] - 0.02) / 0.98)]), (0, 1, 0), 0.6, (0.6, 0.6, 0.6), sheet, 1, [[0, i, i + 1] for i in range(1, 5)]))
        out += upright(way * 0.05, 0.03, (-0.4, 1.02), 0, 0.09, 0.09)
        if level < 2:
            for z in (0.12, 0.34, 0.66, 0.88):
                out += bolt(way * 0.05, 0.010, z, 0, 0.018) + bolt(way * 0.15, 0.010, z, 0, 0.018)
        return together(out)

    # ---- Concrete

    def concrete_wall(long, tilt, shift, level, behind=0.0):
        """Blocks 4 m long, painted blue along their upper edge."""
        half, out, edge = long / 2, [], 0.02 if level < 2 else 0.0
        starts = np.arange(-half, half, 4.0)
        body = [(0, -0.4), (0, 0.0), (0, 0.12), (0, WALL - edge), (edge, WALL)] if edge else [(0, -0.4), (0, 0.0), (0, 0.12), (0, WALL)]
        sees = [0.5, 0.6, 0.93, 1.0, 1.0][: len(body)]
        for start in starts if level < 2 else starts[:1]:
            end = min(start + 4.0, half) if level < 2 else half
            seam = 0.006 if level == 0 else 0.0
            x = (start + seam, end - seam)
            move = lambda points: [(y + behind, z) for y, z in points]
            out += strip(x, move(body), at(BLOCK, np.array([z for _, z in body])), tilt, shift, sees=sees)
            top = [(edge, WALL), (DEEP - edge, WALL)]
            out += strip(x, move(top), at(BLOCK, np.array([0.62, 0.30])), tilt, shift + 0.3, (1, 1, 1), 1.0)
            back = [(DEEP - edge, WALL), (DEEP, WALL - edge), (DEEP, -0.4)] if edge else [(DEEP, WALL), (DEEP, -0.4)]
            out += strip(x, move(back), at(BLOCK, np.array([0.66, 0.64, 0.02][-len(back):])), tilt, shift + 0.6, (0.9, 0.9, 0.9), 0.75)
            for at_x, way in ((x[0], -1), (x[1], 1)):
                if level == 0 or at_x in (-half, half):
                    out.append(side(at_x, move([(0, -0.4), (DEEP, -0.4), (DEEP, WALL), (0, WALL)]), way, tilt, of_concrete, concrete, 0.55))
            if level == 0:
                # Hollows on top, by which a crane lifts it.
                for hook in (start + 0.9, end - 0.9):
                    if end - start > 3:
                        middle = behind + DEEP / 2
                        p = [(hook + a, middle + b, WALL + 0.002 + tilt * (hook + a)) for a, b in ((-0.09, -0.04), (0.09, -0.04), (0.09, 0.04), (-0.09, 0.04))]
                        out.append(shape(p, np.full((4, 2), 0.5), (0, 0, 1), 0.25, k.colour("soot"), concrete, 1, [[0, 1, 2], [0, 2, 3]]))
        return together(out)

    def wedge():
        """Between the tops of two blocks where the wall bends away. It hides 3 mm below them."""
        q = np.linspace(np.pi / 2 - SPREAD, np.pi / 2 + SPREAD, 5)
        rim = np.column_stack([np.cos(q), np.sin(q)]) * DEEP / np.cos(SPREAD) * 0.985
        p = np.vstack([[0, 0.004], rim])
        up = np.column_stack([p, np.full(6, WALL - 0.003)])
        out = [shape(up, np.column_stack([p[:, 0] + 0.5, p[:, 1]]), (0, 0, 1), 0.95, of_concrete, concrete, 1, [[0, i, i + 1] for i in range(1, 5)])]
        for i in range(4):
            a, b = rim[i], rim[i + 1]
            c = np.array([(*b, -0.4), (*a, -0.4), (*a, WALL - 0.003), (*b, WALL - 0.003)])
            out.append(shape(c, [[0, 1], [0.1, 1], [0.1, 0.3], [0, 0.3]], (*unit((a + b) / 2), 0), 0.7, of_concrete, concrete, 1, [[0, 1, 2], [0, 2, 3]]))
        return together(out)

    def end_of_wall():
        """What tells a driver where a wall begins: its end is painted orange."""
        out = []
        for x, way in ((-0.006, -1), (0.006, 1)):
            out.append(side(x, [(0, 0.0), (DEEP, 0.0), (DEEP, WALL), (0, WALL)], way, 0, orange, steel, 0.8))
        return together(out)

    # ---- Tyres

    def tyres(count, tilt, dressed, level):
        """Stacks of five beside each other, before a wall of concrete. `dressed` is "bare", "painted" or "belt"."""
        k.dice(count * 100 + round(tilt * 100) + 50)
        out, long, each = [], 2 * RADIUS * count, WALL / HIGH
        corners = {0: 10, 1: 7, 2: 5}[level]
        belted = dressed == "belt"
        for i in range(count):
            x = (2 * i + 1) * RADIUS - long / 2
            foot = tilt * x
            paint = {"painted": [(1, 1, 1), (1, 1, 1), (0.62, 0.16, 0.10), None], "bare": [None] * 4, "belt": [None] * 4}[dressed][i % 4]
            old = k.rng.uniform(0.8, 1.5, HIGH)
            turned = k.rng.uniform(0, 1, HIGH)
            for tyre in range(HIGH):
                if belted and level == 2 and tyre in (1, 2):
                    continue  # the belt is before them
                # Not each lies quite in the middle of the one below, but none before the wall's face.
                shift = np.array([k.rng.uniform(-0.012, 0.012), k.rng.uniform(0.0, 0.018)]) if level < 2 else np.zeros(2)
                middle = np.array([x, RADIUS + (0.024 if belted else 0.0)]) + shift
                band, colour = (PAINTED, np.array(paint)) if paint else (TREAD, np.full(3, old[tyre]))
                low = foot + tyre * each
                profile = {0: [(0.80, 0.03), (0.95, 0.12), (1.0, 0.30), (1.0, 0.70), (0.95, 0.88), (0.80, 0.97)], 1: [(0.88, 0.02), (1.0, 0.25), (1.0, 0.75), (0.88, 0.98)], 2: [(0.90, 0.0), (1.0, 0.5), (0.90, 1.0)]}[level]
                q = np.pi * (np.linspace(0, 1, corners + 1) * 1.08 - 0.54)
                way = np.column_stack([np.sin(q), -np.cos(q)])
                p, uv, n, seen = [], [], [], []
                for r, z in profile:
                    for j in range(corners + 1):
                        p.append([*(middle + way[j] * r * RADIUS), low + z * each])
                        uv.append([turned[tyre] + j / corners * 0.5, at(band, 0.03 + 0.94 * z)])
                        n.append([*way[j], (z - 0.5) * 1.6])
                        # Between two stacks it is dark.
                        seen.append([(0.35 + 0.65 * np.sqrt(np.cos(q[j])) if np.cos(q[j]) > 0 else 0.3) * (0.8 + 0.05 * tyre)])
                wide = corners + 1
                t = [w for a in range(len(profile) - 1) for j in range(corners) for w in ([a * wide + j, a * wide + j + 1, (a + 1) * wide + j + 1], [a * wide + j, (a + 1) * wide + j + 1, (a + 1) * wide + j])]
                out.append(shape(p, uv, unit(np.array(n)), np.clip(seen, 0.12, 1), colour, sheet, 1, t))
                if tyre == HIGH - 1:
                    out += lid(middle, foot + WALL - 0.006, colour, band, level)
        if belted:
            x = (-long / 2 - 0.01, long / 2 + 0.01)
            out += strip(x, [(0.004, 0.05), (0.002, 0.10), (0.002, 0.60), (0.006, 0.645), (0.018, 0.65)][: 5 if level < 2 else 4], at(BELT, np.array([0.02, 0.08, 0.92, 0.97, 0.99])[: 5 if level < 2 else 4]), tilt, 0.13 * count, sees=[0.8, 0.9, 1.0, 1.0, 1.0][: 5 if level < 2 else 4])
            if level == 0:
                for j in range(count):
                    for z in (0.16, 0.54):
                        out += bolt((2 * j + 1) * RADIUS - long / 2, 0.003, z, tilt, 0.020)
        wall = concrete_wall(long, tilt, 0.21, 2, BEHIND)
        return together(out + [wall])

    def lid(middle, z, colour, band, level):
        """The topmost tyre from above, and the dark inside it."""
        count = 14 if level < 2 else 8
        q = np.arange(count + 1) * 2 * np.pi / count
        ring = np.column_stack([np.cos(q), np.sin(q)])
        rings = [(0.90 if level == 2 else 0.80, 0.0), (0.58, 0.004)] if level else [(0.80, 0.0), (0.70, 0.008), (0.58, 0.0)]
        p = np.vstack([np.column_stack([middle + ring * r * RADIUS, np.full(count + 1, z + up)]) for r, up in rings])
        uv = np.vstack([np.column_stack([q / np.pi / 2, np.full(count + 1, at(band, share))]) for share in np.linspace(0.98, 0.90, len(rings))])
        wide = count + 1
        t = [w for a in range(len(rings) - 1) for j in range(count) for w in ([a * wide + j, a * wide + j + 1, (a + 1) * wide + j + 1], [a * wide + j, (a + 1) * wide + j + 1, (a + 1) * wide + j])]
        out = [shape(p, uv, (0, 0, 1), 0.9, colour, sheet, 1, t)]
        hole = np.column_stack([middle + ring[:-1] * 0.585 * RADIUS, np.full(count, z - (0.05 if level < 2 else 0.0))])
        out.append(shape(hole, np.full((count, 2), 0.5), (0, 0, 1), 0.2, of_rubber, rubber, 1, [[0, j, j + 1] for j in range(1, count - 1)]))
        return out

    # ---- The fence. Its foot is at the top of the wall, and it stands at y = 0.

    def fence(long, tilt, level, gate=False):
        half, out = long / 2, []
        net = [(0.0, 0.0), (0.0, KNEE), (-LEAN, FENCE)]
        far = [0, KNEE, KNEE + np.hypot(LEAN, FENCE - KNEE)]
        colour = (1, 1, 1)
        spans = [(-half, half)] if not gate else [(-half, -0.55), (0.55, half)]
        pieces = [(span, net, far) for span in spans]
        if gate:
            pieces += [((-0.52, 0.52), [(0.0, 0.08), (0.0, 2.02)], [0.08, 2.02]), ((-0.55, 0.55), [(0.0, 2.08), *net[1:]], [2.08, *far[1:]])]
        for x, points, up in pieces:
            up = np.array(up)
            for turned in (False, True):
                line, high = (points[::-1], up[::-1]) if turned else (points, up)
                # Its wires repeat after 1.1 m, and one of the thick ones is at the foot.
                v = 3.999 - 0.01 - high / 1.1
                out += strip(x, line, v - np.floor(v.min()), tilt, (x[0] + half) / 1.1, colour, 0.9, True, wire, 1.1)
        paint = (0.95, 0.95, 0.95)
        posts = {8: (-4 + 0.03, 0.0), 4: (-2 + 0.03,), 2: (-1 + 0.03,), 1: ()}[long] if not gate else (-half + 0.03, -0.60, 0.60)
        for x in posts:
            thick = 0.06
            out += pole((x, 0.04, -0.25), (x, 0.04, KNEE), tilt, thick, paint, 6 if level == 0 else 4 if level == 1 else 3)
            out += pole((x, 0.04, KNEE), (x, 0.04 - LEAN, FENCE), tilt, thick * 0.8, paint, 6 if level == 0 else 4 if level == 1 else 3)
            if level == 0:
                # A plate with two bolts holds it on the wall, and a cap keeps the rain out.
                out += block((x - 0.08, x + 0.08), (-0.03, 0.12), (0.0, 0.012), tilt)
                out += block((x - 0.04, x + 0.04), (-0.006, 0.0), (1.08, 1.13), tilt) + block((x - 0.04, x + 0.04), (-0.006, 0.0), (2.18, 2.23), tilt)
        if gate:
            # A door of steel tube, with hinges, a bolt and a plate for its number.
            dark = k.colour("steel_green", 1.0)
            tubes = [((-0.52, 0.06), (-0.52, 2.04)), ((0.52, 0.06), (0.52, 2.04)), ((-0.52, 0.06), (0.52, 0.06)), ((-0.52, 2.04), (0.52, 2.04)), ((-0.52, 1.0), (0.52, 1.0)), ((-0.6, 2.10), (0.6, 2.10))]
            for (a, b), (c, d) in tubes:
                out += pole((a, 0.0, b), (c, 0.0, d), tilt, 0.045, dark, 4, steel)
            if level < 2:
                for z in (0.35, 1.7):
                    out += block((-0.60, -0.50), (-0.03, 0.03), (z, z + 0.09), tilt)
                out += block((0.44, 0.64), (-0.045, -0.02), (1.02, 1.07), tilt) + block((0.50, 0.55), (-0.055, -0.045), (0.94, 1.03), tilt, (1.6, 1.2, 0.5))
            p = [(-0.2, -0.03, 1.30), (0.2, -0.03, 1.30), (0.2, -0.03, 1.55), (-0.2, -0.03, 1.55)]
            for order, way in ((p, -1), (p[::-1], 1)):
                out.append(shape([(a, b + 0.003 * way, c + tilt * a) for a, b, c in order], [[0, 0.2], [0.2, 0.2], [0.2, 0], [0, 0]], (0, way, 0), 0.85, k.colour("steel_white", 0.8), steel, 1, [[0, 1, 2], [0, 2, 3]]))
        return together(out)

    def pole(a, b, tilt, thick, colour, sides, number=None):
        """Round, from one place to another."""
        a, b = np.asarray(a, float) + (0, 0, tilt * a[0]), np.asarray(b, float) + (0, 0, tilt * b[0])
        along = unit(b - a)
        across = unit(np.cross(along, (0, 1.0, 0) if abs(along[1]) < 0.9 else (1.0, 0, 0)))
        up = np.cross(along, across)
        q = np.arange(sides + 1) * 2 * np.pi / sides + 0.4
        ring = np.cos(q)[:, None] * across + np.sin(q)[:, None] * up
        p = np.vstack([a + ring * thick / 2, b + ring * thick / 2])
        long, n = np.linalg.norm(b - a), sides + 1
        v = at(STEEL, 0.1 + 0.8 * np.abs(np.linspace(-1, 1, n)))
        uv = np.vstack([np.column_stack([np.zeros(n), v]), np.column_stack([np.full(n, long / 4), v])])
        t = [w for i in range(sides) for w in ([i, i + 1, n + i + 1], [i, n + i + 1, n + i])]
        return [shape(p, uv, np.vstack([ring, ring]), 0.8, colour, sheet if number is None else number, 1, t)]

    kinds = {}
    three = lambda one, *rest: [one(*rest, level) for level in range(3)]
    for long, step in LENGTHS.items():
        for number, (name, tilt) in enumerate(slopes(step)):
            # Each slope shows other rust, so that a straight hardly repeats itself.
            shift = (number * 0.382 + long * 0.17) % 1
            kinds[f"rail_{long}_{name}"] = three(rail, long, tilt, round(shift * 2) / 2 % 1)
            kinds[f"fence_{long}_{name}"] = three(fence, long, tilt)
    for long, step in BLOCKS.items():
        for number, (name, tilt) in enumerate(slopes(step)):
            kinds[f"wall_{long}_{name}"] = three(concrete_wall, long, tilt, round((number * 0.382 + long * 0.17) * 4) / 4 % 1)
    for count, step in STACKS.items():
        for name, tilt in slopes(step):
            for dressed in ("bare", "painted", "belt") if count == 4 else ("bare", "belt"):
                kinds[f"tyres_{dressed}_{count}_{name}"] = three(tyres, count, tilt, dressed)
    kinds["gate"] = [fence(4, 0.0, level, True) for level in range(3)]
    kinds["rail_end_a"], kinds["rail_end_b"] = three(rail_end, -1), three(rail_end, 1)
    kinds["wedge"], kinds["end"] = [wedge()] * 3, [end_of_wall()] * 3
    return kinds


# ---- The two sheets

def noise(rng, high, wide, up, along):
    """From -1 to 1 or so, with bumps of about these sizes in pixels. It repeats without a seam."""
    raw = np.fft.rfft2(rng.standard_normal((high, wide)))
    y, x = np.fft.fftfreq(high)[:, None], np.fft.rfftfreq(wide)[None]
    out = np.fft.irfft2(raw * np.exp(-0.5 * ((y * up * 2.2) ** 2 + (x * along * 2.2) ** 2) * np.pi), (high, wide))
    return out / max(np.abs(out).std() * 2.2, 1e-9)


def linear(seen):
    return np.where(seen <= 0.04045, seen / 12.92, ((seen + 0.055) / 1.055) ** 2.4)


def painted(k):
    """All that is solid: rail, concrete, treads, belt and posts, each a band 4 m long. Colours are those of colours.txt."""
    from lib.shapes import coded

    k.dice(27)
    rng, wide = k.rng, 1024
    out = np.zeros((1024, wide, 3))
    smooth = lambda x, a, b: np.clip((x - a) / (b - a), 0, 1) ** 2 * (3 - 2 * np.clip((x - a) / (b - a), 0, 1))
    paint = lambda name, times=1.0: np.array(k.colour(name, times)) * 0.2

    def scan(name, high, step):
        """The structure of a shared surface, 1 on average, every so many pixels of it."""
        seen = linear(k.seen(k.surface(name))[..., :3])
        side = 1024 // step
        seen = seen[: side * step, : side * step].reshape(side, step, side, step, 3).mean((1, 3))
        seen = np.tile(seen, (high // side + 1, wide // side + 1, 1))[:high, :wide]
        return seen / seen.mean((0, 1))

    def mix(under, over, share):
        return under * (1 - share[..., None]) + over * share[..., None]

    def runs(high, starts, long):
        """What the rain has washed down from (row, column) places."""
        rows, columns = np.arange(high)[:, None], np.arange(wide)[None]
        got = np.zeros((high, wide))
        for row, column, much, broad in starts:
            away = np.abs((columns - column + wide / 2) % wide - wide / 2)
            down = rows - row
            got = np.maximum(got, much * np.exp(-(away / broad) ** 2) * np.where(down >= 0, np.exp(-np.maximum(down, 0) / long), np.exp(down / 1.5)))
        return got

    def scrapes(high, count, thick=(0.5, 1.6), least=0):
        """Long flat marks of cars that slid along."""
        got = np.zeros((high, wide))
        rows, columns = np.arange(high)[:, None], np.arange(wide)[None]
        for _ in range(count):
            row, column, long = rng.uniform(least, high), rng.uniform(0, wide), rng.uniform(40, 260)
            along = (columns - column + wide / 2) % wide - wide / 2
            line = row + along * rng.uniform(-0.03, 0.03)
            got = np.maximum(got, rng.uniform(0.3, 1.0) * np.exp(-((rows - line) / rng.uniform(*thick)) ** 2) * smooth(long / 2 - np.abs(along), 0, 25))
        return got * np.clip(0.7 + noise(rng, high, wide, 1, 5), 0, 1)

    # The rail: zinc gone dull, dirt in its folds, rust where it is bolted and lapped.
    high = 256
    rows = np.arange(high)[:, None]
    band = np.repeat(paint("galvanised", 1.45)[None, None], high, 0).repeat(wide, 1) * scan("steel_painted", high, 2) ** 0.7
    band = band * (1 + 0.13 * noise(rng, high, wide, 7, 9) + 0.10 * noise(rng, high, wide, 60, 14))[..., None]
    beam = (rows / high * 3) % 1
    fold = np.exp(-((beam - 0.5) / 0.09) ** 2) + smooth(np.abs(beam - 0.5), 0.40, 0.5)
    band = mix(band, paint("earth", 0.8), np.clip(fold * (0.26 + 0.22 * noise(rng, high, wide, 5, 60)), 0, 0.8))
    starts = []
    for row in range(3):
        for column in (256, 768):
            starts.append(((row + 0.5) * high / 3, column, rng.uniform(0.35, 0.8), rng.uniform(2.5, 5)))
        for column in (302, 306, 360, 364):
            starts.append(((row + rng.choice([0.27, 0.73])) * high / 3, column, rng.uniform(0.2, 0.75), rng.uniform(1.5, 3.5)))
    for _ in range(10):
        starts.append((rng.uniform(0, high), rng.uniform(0, wide), rng.uniform(0.3, 0.7), rng.uniform(2, 9)))
    stain = runs(high, starts, 16) * np.clip(0.85 + 0.5 * noise(rng, high, wide, 9, 3), 0, 1.2)
    # The lap of two beams, with rust along its edge.
    edge = np.exp(-np.abs(np.arange(wide)[None] - 396) / 3.0) * np.clip(0.5 + 0.6 * noise(rng, high, wide, 12, 3), 0, 1)
    patch = smooth(noise(rng, high, wide, 16, 34) + 0.45 * noise(rng, high, wide, 2, 4), 1.28, 1.75) * 0.8
    rust = paint("rust_fresh")[None, None] * scan("rust", high, 2) ** 0.8
    band = mix(band, rust, np.clip(np.maximum(np.maximum(stain, 0.7 * edge), patch), 0, 0.92))
    band[:, 395:398] *= 0.45
    band = mix(band, paint("galvanised", 1.5), 0.55 * scrapes(high, 26))
    band = mix(band, paint("rubber", 1.4), 0.6 * scrapes(high, 9, (1.5, 5), high * 0.35))
    band = mix(band, paint("steel_red"), 0.45 * scrapes(high, 3))
    for row in range(3):
        for column in (256, 768):
            away = np.hypot(np.arange(wide)[None] - column, rows - (row + 0.5) * high / 3)
            band = mix(band, paint("rust_dark", 0.7), 0.8 * smooth(5.5 - away, 0, 1.5))
            band = mix(band, paint("galvanised", 0.9), smooth(3.4 - away, 0, 1.2))
    band = mix(band, paint("earth", 1.1), np.broadcast_to(0.45 * smooth(rows, high * 0.80, high), (high, wide)) * np.clip(0.8 + 0.5 * noise(rng, high, wide, 10, 20), 0, 1))
    out[slice(*RAIL)] = band

    # Concrete, with a blue band along its top.
    # Between the table's concrete, which is that of a warm scan, and grey: so it goes with the game's own.
    concrete = (0.75 * paint("concrete") + 0.75 * paint("steel_grey")) * scan("concrete_stained", high, 2)
    concrete = concrete * (1 + 0.12 * noise(rng, high, wide, 40, 110))[..., None]
    streaks = np.clip(noise(rng, high, wide, 90, 5) - 0.35, 0, 1) * smooth(rows, high * 0.28, high * 0.42)
    concrete = concrete * (1 - 0.38 * streaks * (1 - 0.6 * rows / high))[..., None]
    blue = paint("steel_blue", 1.3) * (scan("concrete_stained", high, 2) ** 0.55) * (1 + 0.12 * noise(rng, high, wide, 20, 40))[..., None]
    whole = smooth(noise(rng, high, wide, 3, 5) + 0.7 * noise(rng, high, wide, 30, 70), 1.75, 1.45)
    # Its edges have lost more of it.
    rim = np.minimum(rows, high * 0.30 - rows)
    is_blue = smooth(rim + 5 * noise(rng, high, wide, 2, 9), 0.0, 2.5) * whole
    band = mix(concrete, blue, np.clip(is_blue * 0.95, 0, 1))
    band = mix(band, paint("rubber", 1.3), 0.62 * scrapes(high, 16, (1.5, 7), high * 0.35))
    band = mix(band, paint("concrete", 1.6), 0.35 * scrapes(high, 14))
    for name in ("steel_red", "steel_white"):
        band = mix(band, paint(name), 0.45 * scrapes(high, 2, (1, 3), high * 0.3))
    band = mix(band, paint("algae"), np.broadcast_to(0.5 * smooth(rows, high * 0.86, high), (high, wide)) * np.clip(0.75 + 0.6 * noise(rng, high, wide, 6, 14), 0, 1))
    # The seam between two blocks, at the band's ends.
    seam = np.minimum(np.arange(wide), wide - np.arange(wide))[None] + 0.8 * noise(rng, high, wide, 5, 2)
    out[slice(*BLOCK)] = band * (0.30 + 0.70 * smooth(seam, 1.0, 4.0))[..., None]

    # Treads: a band is a whole turn of 2 m, seen from its lower shoulder to the upper one.
    high = 96
    rows, columns = np.arange(high)[:, None], np.arange(wide)[None]
    share = rows / high
    grooves = sum(np.exp(-((share - middle) / 0.013) ** 2) for middle in (0.32, 0.44, 0.56, 0.68))
    tread = smooth(0.29 - np.abs(share - 0.5), 0, 0.03)
    slant = (columns + 26 * np.abs(share - 0.5) * 8) % 16
    sipes = np.exp(-((slant - 8) / 1.3) ** 2) * tread * (np.abs(share - 0.5) > 0.07)
    letters = np.exp(-((np.abs(share - 0.5) - 0.40) / 0.012) ** 2)
    relief = 1 - 0.62 * np.clip(grooves + 0.75 * sipes, 0, 1) + 0.25 * letters
    # The one above and the one below keep the light away.
    gap = 0.12 + 0.88 * smooth(0.5 - np.abs(share - 0.5), 0.0, 0.15)
    dust = np.clip(0.35 + 0.35 * noise(rng, high, wide, 14, 40) + 0.5 * (np.abs(share - 0.5) > 0.3), 0, 0.8)
    rubber = mix(paint("rubber", 1.15) * scan("rubber_old", high, 2), paint("earth", 0.9), 0.30 * dust)
    out[slice(*TREAD)] = rubber * (relief * gap)[..., None]
    white = paint("steel_white", 0.85) * (1 + 0.10 * noise(rng, high, wide, 8, 20))[..., None]
    worn = smooth(noise(rng, high, wide, 2, 3) + 0.8 * noise(rng, high, wide, 20, 60) - 0.4 * grooves, 1.7, 1.2)
    dirty = mix(white, paint("earth"), np.clip(0.32 + 0.22 * noise(rng, high, wide, 12, 30), 0, 0.7))
    out[slice(*PAINTED)] = mix(rubber * relief[..., None], dirty * (0.5 + 0.5 * relief)[..., None], worn * 0.94) * gap[..., None]

    # The belt: black rubber gone grey, with scuffs and bolts.
    high = 256
    rows = np.arange(high)[:, None]
    belt = paint("rubber", 1.45) * scan("rubber_old", high, 1) ** 0.8 * (1 + 0.15 * noise(rng, high, wide, 25, 60))[..., None]
    belt = mix(belt, paint("earth", 1.0), np.clip(0.22 + 0.10 * noise(rng, high, wide, 40, 25) + 0.35 * smooth(rows, high * 0.6, high), 0, 0.6))
    belt = mix(belt, paint("rubber", 3.6), 0.6 * scrapes(high, 34, (0.6, 3)))
    belt = mix(belt, paint("steel_orange", 0.7), 0.35 * scrapes(high, 3, (1, 4)))
    for column in np.arange(80, 1024, 159):
        for row in (0.17, 0.82):
            away = np.hypot(np.arange(wide)[None] - column, (rows - row * high) * 0.62)
            belt = mix(belt, paint("rust_old"), 0.8 * smooth(6.5 - away, 0, 2))
            belt = mix(belt, paint("galvanised", 0.8), smooth(4.0 - away, 0, 1.5))
    out[slice(*BELT)] = belt

    # Posts of zinc.
    high = 64
    post = paint("galvanised", 1.2) * scan("steel_painted", high, 2) ** 0.8 * (1 + 0.14 * noise(rng, high, wide, 12, 12))[..., None]
    post = mix(post, paint("rust_fresh"), 0.8 * smooth(noise(rng, high, wide, 8, 14), 1.1, 1.7))
    out[slice(*STEEL)] = post
    return k.add_sheet(coded(np.clip(out, 0.004, 0.75)).astype(np.float32))


def wired(k):
    """Woven wire with a mesh of 55 mm, 1.1 m each way, and a thick wire below that holds it."""
    from lib.shapes import coded

    k.dice(28)
    side, count = 1024, 20
    # Four times as fine, and then the mean.
    n = side * 2
    y, x = np.mgrid[0:n, 0:n] / n * count
    # The wires bend round each other where they meet.
    bend = 0.05 * np.sin(2 * np.pi * y)
    one = np.abs((x + y + bend + 0.5) % 1 - 0.5) / np.sqrt(2)
    two = np.abs((x - y + bend + 0.5) % 1 - 0.5) / np.sqrt(2)
    thick = 0.040
    alpha = np.maximum(one < thick, two < thick).astype(np.float32)
    low = np.abs((y - (count - 0.25) + count / 2) % count - count / 2)
    alpha = np.maximum(alpha, low < 0.07)
    # And the ties that hold it.
    ties = (np.abs((x / 5 + 0.5) % 1 - 0.5) * 5 < 0.09) & (low < 0.22)
    alpha = np.maximum(alpha, ties)
    alpha = alpha.reshape(side, 2, side, 2).mean((1, 3))[..., None]
    zinc = np.array(k.colour("galvanised", 0.9)) * 0.2
    rust = np.array(k.colour("rust_fresh", 0.9)) * 0.2
    old = np.clip(noise(k.rng, side, side, 60, 90) - 0.55, 0, 0.7)[..., None]
    colour = (zinc * (1 - old) + rust * old) * (1 + 0.15 * noise(k.rng, side, side, 12, 12))[..., None]
    return k.add_sheet(coded(np.clip(colour, 0.004, 0.7)).astype(np.float32), alpha)


# ---- Where they stand, for places/TRACK/barriers.py. It runs without Blender.

def lay(land, gates=()):
    """All barriers of a track, where its own scene has them. `gates` has places (d, side) of doors in the fences."""
    out = []
    for side in (1, -1):
        d, xy, whole = face(land, side)
        kinds = np.array([kind_at(land, one, side) for one in (d[:-1] + d[1:]) / 2])
        if whole:
            # Begin where one wall goes over into another, and not within one.
            change = np.flatnonzero(kinds != np.roll(kinds, 1))
            first = change[0] if len(change) else 0
            kinds, d, xy = np.roll(kinds, -first), np.roll(d[:-1], -first), np.roll(xy[:-1], -first, 0)
            d, xy = np.append(d, d[0]), np.vstack([xy, xy[:1]])
        cuts = np.flatnonzero(kinds[1:] != kinds[:-1]) + 1
        ends = [0, *cuts, len(kinds)]
        for a, b in zip(ends[:-1], ends[1:]):
            out += run_of(land, kinds[a], xy[a : b + 1])
            for free, at, to in ((a == 0 and not whole, a, a + 1), (b == len(kinds) and not whole, b, b - 1)):
                if free:
                    out.append(piece(land, "end", xy[at], (xy[to] - xy[at]) * (1 if at == a else -1), side))
        out += fences(land, side, d, xy, [one for one, there in gates if there == side])
    return [one for one in out if len(one)]


def kind_at(land, d, side):
    """1 is for rails, 2 for tyres and 0 for concrete, as `Scene::barrier` has it."""
    return int(value(land, "barriers", "kind", d, side) or 0)


def value(land, section, column, d, side):
    found = None
    for row in land.scene.get(section, []):
        if row["side"] == side and (d - row["from"]) % land.length < (row["to"] - row["from"]) % land.length:
            found = row[column]
    return found


def face(land, side):
    """The wall's face from above, in the way of x: along the lap on the left and against it on the right. Also how far along the lap each
    place is, and whether it goes all the way round. Between the metres of road.txt it has the corners of the track's own scene."""
    from scipy.spatial import cKDTree

    count = len(land.road)
    wall = land.road[:, 10 if side > 0 else 11]
    there = wall < 90
    base = land.middle + side * land.left * np.where(there, wall, 0)[:, None]
    d, points = [np.arange(count)[there].astype(float)], [base[there]]
    # The curve in steps of 5 cm, to see which of the scene's upright faces are this wall, and where along it.
    share = np.arange(20) / 20
    after = np.append(base[1:], base[:1], 0)
    good = there & np.append(there[1:], there[0])
    fine = (base[:, None] + (after - base)[:, None] * share[None, :, None])[good].reshape(-1, 2)
    at = (np.arange(count)[:, None] + share)[good].ravel()
    line = cKDTree(fine)
    faces = land.upright
    high = faces[:, 5] - faces[:, 4]
    # A town has hundreds of thousands of them, and few are as high as a wall and near the road.
    faces = faces[(high > 0.95) & (high < 1.7)]
    faces = faces[np.isfinite(line.query(faces[:, :2], distance_upper_bound=2.0)[0])]
    high = faces[:, 5] - faces[:, 4]
    for behind, way, least, most in ((0.0, -1, 1.09, 1.7), (0.08, 1, 0.95, 1.4)):
        for end in (0, 2):
            xy = faces[:, end : end + 2]
            _, near = line.query(xy)
            away = side * land.left[np.clip(np.round(at[near]).astype(int), 0, count - 1)]
            xy = xy - away * behind
            off, near = line.query(xy)
            mine = (off < 0.035) & ((faces[:, 6:] * away).sum(1) * way > 0.5) & (high > least) & (high < most)
            d.append(at[near[mine]])
            points.append(xy[mine])
    d, points = np.concatenate(d), np.concatenate(points)
    order = np.argsort(d, kind="stable")
    d, points = d[order], points[order]
    keep = [0]
    for i in range(1, len(d)):
        if np.hypot(*(points[i] - points[keep[-1]])) > 0.12:
            keep.append(i)
    d, points = d[keep], points[keep]
    whole = bool(there.all())
    if whole:
        if np.hypot(*(points[-1] - points[0])) < 0.12:
            d, points = d[:-1], points[:-1]
        d, points = np.append(d, land.length), np.vstack([points, points[:1]])
    if side < 0:
        d, points = d[::-1], points[::-1]
    return d, points, whole


def spread(land, xy, lengths, flat, level):
    """Straight pieces along a line: for each its length, slope as a number of steps, middle, way and size. Each is the longest one that
    stays within `flat` m of the line and `level` m of the land."""
    long = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(xy, axis=0).T))])
    line, whole = np.column_stack([xy, land.height(xy)]), long[-1]

    def on(s):
        """Where the line is after s m, as x, y, z, and the number of its next corner."""
        i = min(max(int(np.searchsorted(long, s, "right")), 1), len(long) - 1)
        share = (s - long[i - 1]) / max(long[i] - long[i - 1], 1e-9)
        return line[i - 1] + (line[i] - line[i - 1]) * share, i

    def tried(stretch):
        s, got = 0.0, []
        a, first = on(0.0)
        while whole - s > 0.02:
            for size, step in lengths.items():
                last = size == min(lengths)
                if size * stretch > whole - s + 0.02 and not last:
                    continue
                e = min(s + size * stretch, whole)
                b, after = on(e)
                chord = float(np.hypot(b[0] - a[0], b[1] - a[1]))
                if chord < 0.985 * size and not last:
                    continue
                way = (b[:2] - a[:2]) / max(chord, 1e-9)
                between = np.vstack([a, line[first:after], b])
                x, y = (between[:, :2] - a[:2]) @ way - chord / 2, (between[:, :2] - a[:2]) @ np.array([-way[1], way[0]])
                most = round(STEEPEST / step)
                number = min(max(round((b[2] - a[2]) / max(chord, 1e-9) / step), -most), most)
                rest = between[:, 2] - number * step * x
                off, uneven = np.abs(y).max(), (rest.max() - rest.min()) / 2
                if last or (off < flat and uneven < level):
                    got.append((size, number, *((a + b) / 2)[:2], (rest.max() + rest.min()) / 2, *way, chord / size))
                    break
            s, a, first = e, b, after
        return got

    # A little longer or shorter, all of them, so that the last one ends where the line does.
    best = None
    for stretch in (1.0, *(1 + sign * 0.0015 * i for i in range(1, 9) for sign in (1, -1))):
        got = tried(stretch)
        spoilt = abs(got[-1][7] - 1) if got else 0.0
        if best is None or spoilt < best[0] - 1e-6:
            best = spoilt, got
        if spoilt < 0.02:
            break
    return best[1]


def row(land, name, xy, z, way, size=1.0, bright=1.0):
    return np.array([[land.kind("barriers/" + name), *xy, z, np.arctan2(way[1], way[0]), size, bright, 0.0]])


def piece(land, name, xy, way, side, size=1.0):
    return row(land, name, xy, land.height(xy)[0], way, size)


def called(number):
    return f"{'m' if number < 0 else 'p'}{abs(number)}"


def set_down(land, name, parts):
    """The last piece of a line may be cut short, and then it is put down whole over the one before it."""
    out = []
    for size, number, x, y, z, a, b, scale in parts:
        way = np.array([a, b])
        middle = np.array([x, y])
        if scale < 0.95:
            middle, z, scale = middle - way * size * (1 - scale) / 2, z - number * step_of(name, size) * size * (1 - scale) / 2, 1.0
        # What is as high as a wall may be 1.5 % higher.
        out.append(row(land, f"{name}_{size}_{called(number)}", middle, z, way, scale, land.rng.uniform(0.92, 1.08)))
    return out


def step_of(name, size):
    return STACKS[size] if name.startswith("tyres") else BLOCKS[size]


def run_of(land, kind, xy):
    """One kind of barrier, from where it begins to where it ends."""
    out = []
    long = np.hypot(*np.diff(xy, axis=0).T).sum()
    if kind == 2:
        parts = tyres_of(land, xy)
        for number, part in enumerate(parts):
            # Belts where cars hit it hardest, in its middle, and paint every now and then on both sides of that.
            share = (number + 0.5) / len(parts)
            dressed = "belt" if 0.3 < share < 0.72 else "painted" if part[0] == 4 and number % 4 == 1 else "bare"
            out += set_down(land, f"tyres_{dressed}", [part])
        return out
    if kind == 1 and long > 3:
        # Plates at both ends.
        total = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(xy, axis=0).T))])
        on = lambda s: np.array([np.interp(s, total, xy[:, i]) for i in (0, 1)])
        a, b = on(0.2), on(long - 0.2)
        out += [piece(land, "rail_end_a", a, on(0.4) - xy[0], 1), piece(land, "rail_end_b", b, xy[-1] - on(long - 0.4), 1)]
        inside = (total > 0.42) & (total < long - 0.42)
        xy = np.vstack([on(0.4), xy[inside], on(long - 0.4)])
    parts = spread(land, xy, LENGTHS if kind == 1 else BLOCKS, 0.015, 0.013)
    out += set_down(land, "rail" if kind == 1 else "wall", parts)
    if kind == 0:
        for one, two in zip(parts[:-1], parts[1:]):
            bend = one[5] * two[6] - one[6] * two[5]
            # x goes with the wall and y away from the track, so a bend to the right opens the back.
            if bend < -0.05:
                way = np.array(one[5:7]) + np.array(two[5:7])
                corner = np.array(two[2:4]) - np.array(two[5:7]) * two[0] * two[7] / 2
                out.append(piece(land, "wedge", corner, way, 1))
    return out


def tyres_of(land, xy):
    """As `spread`, in stacks of 62 cm."""
    small = 2 * RADIUS
    parts = spread(Scaled(land, small), xy / small, STACKS, 0.02 / small, 0.018 / small)
    return [(size, number, x * small, y * small, z * small, a, b, scale) for size, number, x, y, z, a, b, scale in parts]


class Scaled:
    """A land whose metres are of another length."""

    def __init__(self, land, unit_of):
        self.land, self.by = land, unit_of

    def height(self, xy):
        return self.land.height(np.asarray(xy) * self.by) / self.by


def fences(land, side, d, xy, gates):
    """On the walls, 22 cm behind their face, or behind that of the concrete where there are tyres before it."""
    middle = (d[:-1] + d[1:]) / 2
    has = np.array([value(land, "fences", "height", one, side) is not None for one in middle])
    behind = np.array([FROM_FACE + (BEHIND if kind_at(land, one, side) == 2 else 0.0) for one in middle])
    edges = np.flatnonzero(np.diff(np.concatenate([[False], has, [False]]).astype(int)))
    out = []
    for a, b in zip(edges[::2], edges[1::2]):
        line, back = xy[a : b + 1], np.append(behind[a:b], behind[b - 1])
        way = np.gradient(line, axis=0)
        way /= np.maximum(np.hypot(*way.T), 1e-9)[:, None]
        line = line + np.column_stack([-way[:, 1], way[:, 0]]) * back[:, None]
        # Away from bends it may be a little off, since no car touches it.
        parts = spread(land, line, LENGTHS, 0.06, 0.02)
        for part in parts:
            size, number, x, y = part[:4]
            is_gate = size == 4 and number == 0 and any(np.hypot(*(land.beside(one, side, 0)[0] - (x, y))) < 14 for one in gates)
            if is_gate:
                gates = [one for one in gates if np.hypot(*(land.beside(one, side, 0)[0] - (x, y))) >= 14]
            made = set_down(land, "fence", [part])[0]
            if is_gate:
                made[0, 0] = land.kind("barriers/gate")
            # Its foot is on the wall.
            made[0, 3] += WALL
            out.append(made)
    return out
