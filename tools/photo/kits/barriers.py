"""Tyre walls with their belts, plates at the ends of the rails, and doors in the wire fences.

The tyres stand in for the track's own ones, exactly where those are, since a car hits an invisible wall there. Rails, concrete
and fences of the track's own scene look right in Photo and stay: the plates and doors are set onto them. The concrete behind
the tyres is the track's own too.

A place can only turn a shape, and not tilt it. So each piece of a tyre wall is there for several slopes, and `lay` puts straight
pieces of 4, 2 or 1 stacks along the wall's face, each as long as the bend and the slope allow. What no track uses isn't in its
files. A shape as high as a wall changes to its last one some 5 m from the eye, so the last one is what one sees nearly always.
"""
import numpy as np

WALL = 1.0  # how high all walls are
RADIUS, HIGH = 0.31, 5  # of a tyre, and how many are above each other
BEHIND = 2 * RADIUS + 0.02  # from the tyres' face to the concrete behind them
STACKS = {4: 0.02, 2: 0.03, 1: 0.04}  # how many stacks beside each other, with their steps of slope
STEEPEST = 0.14
FROM_FACE = 0.22  # from a wall's face to the fence on it, as `fence` in game/scenery/src/all/barriers.rs has it


def slopes(step):
    most = round(STEEPEST / step)
    return [(f"{'m' if i < 0 else 'p'}{abs(i)}", i * step) for i in range(-most, most + 1)]


# ---- The shapes

# Bands of the sheet, from the top. Each is 4 m long, over the sheet's whole width.
TREAD, PAINTED, BELT, RAIL, STEEL = (0, 192), (192, 384), (384, 640), (640, 896), (896, 1024)


def make(k):
    from lib.shapes import shape, together, unit

    sheet = painted(k)
    rubber, steel = k.surface("rubber_old"), k.surface("steel_painted")
    of_rubber = k.colour("rubber_old", 0.6)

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

    def plate():
        """Of steel, 30 cm wide, over the end of a rail's three beams. It is 8 mm thick, and its corners are cut."""
        half, low, high, near, far, cut = 0.15, 0.04, 0.985, -0.008, 0.0, 0.05
        edge = [(-half, low + cut), (-half + cut, low), (half - cut, low), (half, low + cut), (half, high - cut), (half - cut, high), (-half + cut, high), (-half, high - cut)]
        p = np.array([(x, near, z) for x, z in edge])
        out = [shape(p, np.column_stack([p[:, 0] / 4 + 0.6, at(RAIL, p[:, 2])]), (0, -1, 0.1), 0.97, (1, 1, 1), sheet, 1, [[0, i, i + 1] for i in range(1, 7)])]
        for i in range(8):
            (a, b), (c, d) = edge[i], edge[(i + 1) % 8]
            out.append(shape([(a, far, b), (c, far, d), (c, near, d), (a, near, b)], np.full((4, 2), (0.3, at(STEEL, 0.5))), unit(np.array([d - b, 0, a - c])), 0.75, (0.8, 0.8, 0.8), sheet, 1, [[0, 1, 2], [0, 2, 3]]))
        for x in (-0.085, 0.085):
            for z in (0.12, 0.25, 0.45, 0.58, 0.78, 0.91):
                out += bolt(x, near - 0.001, z, 0, 0.016)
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
        return together(out)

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

    def door(level):
        """Of steel tube, with hinges, a bolt and a plate for its number. It is set before the wire of a fence, whose foot is at 0."""
        out, green, grey = [], k.colour("steel_green"), k.colour("galvanised", 1.2)
        sides = [6, 4, 4][level]
        # Two posts and what goes over them, then the door's own frame.
        for (a, b), (c, d) in [((-0.58, -0.05), (-0.58, 2.16)), ((0.58, -0.05), (0.58, 2.16)), ((-0.58, 2.13), (0.58, 2.13))]:
            out += pole((a, 0.0, b), (c, 0.0, d), 0.06, grey, sides)
        for (a, b), (c, d) in [((-0.50, 0.06), (-0.50, 2.04)), ((0.50, 0.06), (0.50, 2.04)), ((-0.50, 0.06), (0.50, 0.06)), ((-0.50, 2.04), (0.50, 2.04)), ((-0.50, 1.0), (0.50, 1.0))]:
            out += pole((a, -0.01, b), (c, -0.01, d), 0.042, green, sides)
        if level < 2:
            for z in (0.35, 1.7):
                out += block((-0.60, -0.48), (-0.045, 0.0), (z, z + 0.09), 0)
            out += block((0.42, 0.62), (-0.06, -0.03), (1.05, 1.10), 0) + block((0.48, 0.53), (-0.07, -0.05), (0.96, 1.06), 0, (1.5, 1.15, 0.5))
        for y, order in ((-0.042, 1), (-0.036, -1)):
            p = [(-0.17, y, 1.32), (0.17, y, 1.32), (0.17, y, 1.54), (-0.17, y, 1.54)][::order]
            out.append(shape(p, [[0, 0.2], [0.2, 0.2], [0.2, 0], [0, 0]], (0, -order, 0), 0.9, k.colour("steel_white", 0.8), steel, 1, [[0, 1, 2], [0, 2, 3]]))
        return together(out)

    def pole(a, b, thick, colour, sides):
        """Round, from one place to another."""
        a, b = np.asarray(a, float), np.asarray(b, float)
        along = unit(b - a)
        across = unit(np.cross(along, (0, 1.0, 0)))
        up = np.cross(along, across)
        q = np.arange(sides + 1) * 2 * np.pi / sides + 0.4
        ring = np.cos(q)[:, None] * across + np.sin(q)[:, None] * up
        p, long, n = np.vstack([a + ring * thick / 2, b + ring * thick / 2]), np.linalg.norm(b - a), sides + 1
        uv = np.vstack([np.column_stack([np.linspace(0, 0.1, n), np.full(n, far)]) for far in (0.0, long / 2)])
        t = [w for i in range(sides) for w in ([i, i + 1, n + i + 1], [i, n + i + 1, n + i])]
        return [shape(p, uv, np.vstack([ring, ring]), 0.9, colour, steel, 1, t)]

    kinds = {}
    for count, step in STACKS.items():
        for name, tilt in slopes(step):
            for dressed in ("bare", "painted", "belt") if count == 4 else ("bare", "belt"):
                kinds[f"{dressed}_{count}_{name}"] = [tyres(count, tilt, dressed, level) for level in range(3)]
    kinds["door"] = [door(level) for level in range(3)]
    kinds["plate"] = [plate()] * 3
    return kinds


# ---- The sheet

def noise(rng, high, wide, up, along):
    """From -1 to 1 or so, with bumps of about these sizes in pixels. It repeats without a seam."""
    raw = np.fft.rfft2(rng.standard_normal((high, wide)))
    y, x = np.fft.fftfreq(high)[:, None], np.fft.rfftfreq(wide)[None]
    out = np.fft.irfft2(raw * np.exp(-0.5 * ((y * up * 2.2) ** 2 + (x * along * 2.2) ** 2) * np.pi), (high, wide))
    return out / max(np.abs(out).std() * 2.2, 1e-9)


def linear(seen):
    return np.where(seen <= 0.04045, seen / 12.92, ((seen + 0.055) / 1.055) ** 2.4)


def painted(k):
    """Treads, belt, rail and plain steel, each a band 4 m long. Colours are those of colours.txt."""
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

    # Treads: a band is a whole turn of 2 m, seen from its lower shoulder to the upper one.
    high = 192
    rows, columns = np.arange(high)[:, None], np.arange(wide)[None]
    share = rows / high
    grooves = sum(np.exp(-((share - middle) / 0.013) ** 2) for middle in (0.32, 0.44, 0.56, 0.68))
    tread = smooth(0.29 - np.abs(share - 0.5), 0, 0.03)
    slant = (columns + 26 * np.abs(share - 0.5) * 8) % 16
    sipes = np.exp(-((slant - 8) / 1.1) ** 2) * tread * (np.abs(share - 0.5) > 0.07)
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
    high = 128
    post = paint("galvanised", 1.2) * scan("steel_painted", high, 2) ** 0.8 * (1 + 0.14 * noise(rng, high, wide, 12, 12))[..., None]
    post = mix(post, paint("rust_fresh"), 0.8 * smooth(noise(rng, high, wide, 8, 14), 1.1, 1.7))
    out[slice(*STEEL)] = post
    return k.add_sheet(coded(np.clip(out, 0.004, 0.75)).astype(np.float32))


# ---- Where they stand, for places/TRACK/barriers.py. It runs without Blender.

def remember(land):
    """For `clear` of a track's places: the faces of its own walls, before `land` leaves out what the kits replace."""
    high = land.upright[:, 5] - land.upright[:, 4]
    faces = land.upright[(high > 0.95) & (high < 1.7)]
    # A town has hundreds of thousands of them, and few are near a wall.
    land.faces_of_walls = faces[np.abs(land.past_walls((faces[:, :2] + faces[:, 2:4]) / 2)[0]) < 2.0]


def lay(land, doors=()):
    """Tyres and plates where the track's own scene has tyres and rails. `doors` has places (d, side) in the fences: 2 m after a
    multiple of 4 is in the middle between two posts."""
    out = []
    for side in (1, -1):
        for line in stretches(land, side, BEHIND, -1, 1.09):
            out += tyre_wall(land, line)
        for line in stretches(land, side, 0.08, 1, 0.95):
            # The export leaves out short faces, so not each end that it shows is one.
            is_end = lambda place: len({kind_at(land, land.line.query(place)[1] + by, side) for by in (-6, 6)}) > 1
            # One plate at each end, a hand's width from it.
            for a, b, way in ((line[0], *point_after(line, 0.17)), (line[-1], *point_after(line[::-1], 0.17))):
                if not is_end(a):
                    continue
                along = way if a is line[0] else -way
                out.append(row(land, "plate", b, land.height(b)[0], along))
    for d, side in doors:
        foot, way, _ = land.beside(d, side, FROM_FACE - 0.035)
        out.append(row(land, "door", foot, land.height(land.beside(d, side, 0)[0])[0] + WALL, way))
    return out


def kind_at(land, d, side):
    """1 is for rails, 2 for tyres and 0 for concrete, as `Scene::barrier` has it."""
    found = 0
    for one in land.scene.get("barriers", []):
        if one["side"] == side and (d - one["from"]) % land.length < (one["to"] - one["from"]) % land.length:
            found = one["kind"]
    return found


def point_after(line, far):
    """A place on a line, and the way there."""
    long = np.concatenate([[0], np.cumsum(np.hypot(*np.diff(line, axis=0).T))])
    i = min(max(int(np.searchsorted(long, far)), 1), len(line) - 1)
    way = (line[i] - line[i - 1]) / max(long[i] - long[i - 1], 1e-9)
    return line[i - 1] + way * (far - long[i - 1]), way


def stretches(land, side, behind, way, least):
    """Where the wall's face is, in the way of x, for each stretch of one kind: along the lap on the left and against it on the right.
    The kind is known by its upright faces, `behind` m behind the wall's own, which look to the track (-1) or away from it (1)."""
    from scipy.spatial import cKDTree

    count = len(land.road)
    wall = land.road[:, 10 if side > 0 else 11]
    there = wall < 90
    base = land.middle + side * land.left * np.where(there, wall, 0)[:, None]
    # The curve in steps of 5 cm, to see where along it a face is.
    share = np.arange(20) / 20
    good = there & np.append(there[1:], there[0])
    fine = (base[:, None] + (np.append(base[1:], base[:1], 0) - base)[:, None] * share[None, :, None])[good].reshape(-1, 2)
    at = (np.arange(count)[:, None] + share)[good].ravel()
    curve = cKDTree(fine)
    faces = land.faces_of_walls
    faces = faces[faces[:, 5] - faces[:, 4] > least]
    d, points = [], []
    for end in (0, 2):
        xy = faces[:, end : end + 2]
        away = side * land.left[np.clip(np.round(at[curve.query(xy)[1]]).astype(int), 0, count - 1)]
        xy = xy - away * behind
        off, near = curve.query(xy)
        mine = (off < 0.05) & ((faces[:, 6:] * away).sum(1) * way > 0.5)
        d.append(at[near[mine]])
        points.append(xy[mine])
    d, points = np.concatenate(d), np.concatenate(points)
    if not len(d):
        return []
    order = np.argsort(d, kind="stable")
    d, points = d[order], points[order]
    # Two faces of one stretch are 4 m apart at most. Where the lap begins, two stretches may be one.
    cuts = np.flatnonzero(np.diff(d) > 6) + 1
    parts = [*zip(np.split(d, cuts), np.split(points, cuts))]
    if len(parts) > 1 and parts[0][0][0] + land.length - parts[-1][0][-1] < 6:
        (one, two), (three, four) = parts.pop(0), parts.pop()
        parts.append((np.append(three, one + land.length), np.vstack([four, two])))
    out = []
    for d, points in parts:
        # The metres of road.txt between them, since the wall is round and its faces are straight.
        metres = np.arange(np.ceil(d[0] + 0.2), d[-1] - 0.2)
        d, points = np.append(d, metres), np.vstack([points, base[metres.astype(int) % count]])
        order = np.argsort(d, kind="stable")
        line = [points[order[0]]]
        for one in points[order[1:]]:
            if np.hypot(*(one - line[-1])) > 0.12:
                line.append(one)
        out.append(np.array(line)[::side])
    return out


def spread(land, xy, stacks, wide, flat, level):
    """Straight pieces along a line: for each how many stacks it has, its slope as a number of steps, its middle, way and size. Each is
    the longest one that stays within `flat` m of the line and `level` m of the land."""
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
            for count, step in stacks.items():
                size, last = count * wide, count == min(stacks)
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
                    # In a bend its ends are a little before the line, and its middle as much behind it.
                    middle = (a[:2] + b[:2]) / 2 + np.array([-way[1], way[0]]) * (y.max() + y.min()) / 2
                    got.append((count, number, *middle, (rest.max() + rest.min()) / 2, *way, chord / size))
                    break
            s, a, first = e, b, after
        return got

    # A little longer or shorter, all of them, so that the last one ends where the line does.
    got, stretch = tried(1.0), 1.0
    for _ in range(6):
        left = got[-1][7] * min(stacks) * wide if got[-1][0] == min(stacks) else 0.0
        short = left if left < 0.5 * wide else left - wide
        if abs(got[-1][7] - 1) < 0.03 or abs(short) < 0.01:
            break
        stretch *= 1 + short / whole
        got = tried(stretch)
    return got


def row(land, name, xy, z, way, size=1.0, bright=1.0):
    return np.array([[land.kind("barriers/" + name), *xy, z, np.arctan2(way[1], way[0]), size, bright, 0.0]])


def tyre_wall(land, line):
    """Belts where cars hit it hardest, in its middle, and paint every now and then on both sides of that."""
    out = []
    parts = spread(land, line, STACKS, 2 * RADIUS, 0.015, 0.018)
    for i, (count, number, x, y, z, a, b, scale) in enumerate(parts):
        share = (i + 0.5) / len(parts)
        dressed = "belt" if 0.3 < share < 0.72 else "painted" if count == 4 and i % 4 == 1 else "bare"
        way, middle = np.array([a, b]), np.array([x, y])
        if scale < 0.95:
            # No room for a whole stack: the track's own wall ends before that too.
            continue
        name = f"{dressed}_{count}_{'m' if number < 0 else 'p'}{abs(number)}"
        out.append(row(land, name, middle, z, way, scale, land.rng.uniform(0.92, 1.08)))
    return out
