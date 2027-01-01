"""What has to hold for a layout and for the file made from it. Each check adds a line to `errors` if it fails."""
import math
import re
from collections import defaultdict

import parts
from circuit import ROOM_FOR_WALLS, SIDES, nearest_corner
from geometry import LEFT, RIGHT
from lap import GRAVITY, KMH

# A designer's rules for all tracks. What a layout wants for itself is in its `TARGETS`.
BANK = (0.9, 3.0)
# The slope of an edge against the centreline, as the surface leans over: more feels like a ramp.
EDGE_SLOPE = 0.012
# An inside edge, wall or run-off may use this much of the centreline's radius. At 1, the lines across the track meet.
INSIDE = 0.85
# What a car loses that slides, by the kind of ground, in g: asphalt, kerb, grass, gravel.
SLIDING = {0: 0.70, 1: 0.60, 2: 0.35, 3: 0.60}
# How far a smooth curve through the file's points may be from the design in m.
FIT = 0.01


def layout_errors(circuit):
    errors = []

    def expect(ok, message):
        if not ok:
            errors.append(message)

    line, length, layout, targets = circuit.line, circuit.length, circuit.layout, circuit.targets
    expect(line.gap < 1e-6 and abs(line.turned - 360 * targets.turns) < 1e-9, f"the lap doesn't close: {line.gap} m, {line.turned} degrees")
    expect(targets.length[0] <= length <= targets.length[1], f"the length is {length:.0f} m")
    expect(targets.corners[0] <= layout.CORNER_COUNT <= targets.corners[1], f"there are {layout.CORNER_COUNT} corners")
    expect(layout.CORNER_COUNT == sum(len(c.arcs) for c in circuit.corners), "the corners are counted wrongly")
    heights = [circuit.heights.at(s) for s in circuit.stations]
    span = max(h[0] for h in heights) - min(h[0] for h in heights)
    expect(targets.height_range[0] <= span <= targets.height_range[1], f"the height varies by {span:.1f} m")
    steepest = max(abs(h[1]) for h in heights)
    expect(steepest <= targets.slope, f"the steepest slope is {100 * steepest:.1f}%")
    sharpest = {what: max(range(len(heights)), key=lambda i: sign * heights[i][2]) for what, sign in (("crest", -1), ("dip", 1))}
    for what, i in sharpest.items():
        radius, least = 1 / max(1e-9, abs(heights[i][2])), getattr(targets, what)
        expect(least is None or radius >= least, f"the {what} at {circuit.stations[i]:.0f} m has a radius of {radius:.0f} m")
    for corner in circuit.corners:
        low, high = targets.banked.get(corner.name, BANK)
        expect(low <= corner.features["bank"] <= high, f"{corner.name} is banked by {corner.features['bank']} degrees")
        fastest = max(1 / radius / ease for ease, (radius, _) in zip(corner.eases, corner.arcs))
        expect(fastest < 0.01, f"{corner.name}: an easing curve is too short")
    step = 1.0
    for i in range(int(length)):
        s = i * step
        width, lean = circuit.profile.at(s)
        expect(targets.width[0] <= width <= targets.width[1], f"the track is {width:.1f} m wide at {s:.0f} m")
        rate = abs(circuit.profile.at(s + 1)[1] - lean) * 0.5 * width
        expect(rate <= EDGE_SLOPE, f"the banking changes too fast at {s:.0f} m: the edge rises by {100 * rate:.1f}%")
        curvature = line.at(s)[3]
        jump = abs(line.at(s + 0.01)[3] - curvature)
        expect(jump < 1e-4, f"the curvature jumps at {s:.0f} m")
        if abs(curvature) > 1e-5 and abs(curvature) * width / 2 > 0.02:
            into = -lean * math.copysign(1, curvature)
            expect(into > -math.radians(0.6), f"the surface leans out of the corner at {s:.0f} m")
        for side in SIDES:
            inside = curvature * side
            for what, offset in (("wall", circuit.wall_at(s, side)), ("run-off", circuit.ground_end(s, side))):
                expect(inside * offset < INSIDE, f"the {what} at {s:.0f} m reaches past the corner's centre")
            wall, ground = circuit.wall_at(s, side), circuit.ground_end(s, side)
            is_pit = any(layers is parts.PIT_LANE for a, b, its, layers in circuit.ground if its == side and circuit.is_within(s, a, b))
            if targets.is_paved:
                edge = circuit.edge(s, side)
                expect(wall >= edge + 0.5, f"the wall at {s:.0f} m, side {side}, near {nearest_corner(circuit, s).name}, is {wall:.1f} m out, and the kerb ends at {edge:.1f} m")
                expect(ground >= wall, f"the asphalt at {s:.0f} m, side {side}, ends {ground:.1f} m out, before the wall at {wall:.1f} m")
            else:
                expect(is_pit or wall >= ground + 0.5, f"the run-off at {s:.0f} m, side {side}, ends {ground:.1f} m out, and the wall is at {wall}")
            count = sum(1 for a, b, its, _ in circuit.ground if its == side and circuit.is_within(s, a, b))
            expect(count <= 1, f"two kinds of run-off lie on each other at {s:.0f} m, side {side}")
    # The rows of the file, which only come near to the walls that the layout wants.
    for start, end, side, offset, _ in circuit.walls:
        for i in range(max(1, math.ceil(2 * (end - start))) + 1):
            s = min(end, start + 0.5 * i)
            edge = circuit.edge(s, side)
            expect(offset > edge + 0.3, f"a row of the wall at {s:.0f} m, side {side}, near {nearest_corner(circuit, s).name}, stands on the road or its kerb, or nearly: it is {offset:.2f} m out, and they reach {edge:.2f} m")
    for s, room in zip(circuit.stations, circuit.rooms()):
        for side in SIDES:
            wall, edge = circuit.wall_at(s, side), circuit.edge(s, side)
            expect(wall <= ROOM_FOR_WALLS * room[side], f"the wall at {s:.0f} m, side {side}, is {wall} m out, but another stretch is as near from {room[side]:.1f} m on")
            expect(edge + 0.5 <= INSIDE * room[side], f"the track at {s:.0f} m, side {side}, has only {room[side]:.1f} m of room")
    _check_bumps(circuit, expect)
    _check_ranges(circuit, expect)
    _check_overlap(circuit, expect)
    _check_ground(circuit, expect)
    _check_pits(circuit, expect)
    return _first_of_each(errors)


def _first_of_each(errors):
    """The same error at one metre after the other is one error."""
    last, result = {}, []
    for message in errors:
        kind = re.sub(r"[-\d.]+", "", message)
        place = re.search(r"(\d+) m", message)
        place = int(place[1]) if place else 0
        if kind not in last or abs(place - last[kind]) > 12:
            result.append(message)
        last[kind] = place
    return result


def _check_bumps(circuit, expect):
    """What `sim/track` wants of them too, but told with the corner's name."""
    rows = circuit.bumps
    for (s, strength), (then, other) in zip(rows, rows[1:] + rows[:1]):
        name = nearest_corner(circuit, s).name
        expect(0 <= strength <= 1, f"the bumps at {s:.0f} m, near {name}, have a strength of {strength}")
        gap = then - s if (then, other) != rows[0] else then + circuit.length - s
        expect(gap > 0, f"the places of the bumps aren't in order at {s:.0f} m, near {name}")
        expect(abs(other - strength) * parts.BUMPS_CHANGE <= gap, f"the bumps change too fast after {s:.0f} m, near {name}")


def _check_ranges(circuit, expect):
    line = circuit.line
    sectors = circuit.sectors
    expect(len(sectors) == 2 and 0 < sectors[0] < sectors[1] < circuit.length, "the sectors aren't in order")
    for s in [0.0, *sectors]:
        expect(abs(line.at(s)[3]) < 1e-9, f"the boundary at {s:.0f} m isn't on a straight")
    expect(-400 <= circuit.layout.START < 0 and abs(line.at(circuit.layout.START)[3]) < 1e-9, "the car has to start before the line")
    for start, end, side, width, height, ribs, pitch, what in circuit.kerbs:
        expect(0.8 <= width <= 1.5 and 0.025 <= height <= 0.050, f"the kerb {what} is {width} m by {height} m")
        # ABS stops later than locked wheels do on ribs of 10 mm: docs/M2-KERBS.md.
        expect((ribs, pitch) in (parts.RIBS, parts.SMOOTH) and ribs < 0.010, f"the kerb {what} has ribs of {ribs} m")
    for s, offset, length, width, depth in circuit.pools:
        half = circuit.profile.at(s)[0] / 2
        expect(abs(offset) + width / 2 <= half, f"the pool at {s:.0f} m reaches {abs(offset) + width / 2:.1f} m out, and the asphalt {half:.1f}")
        expect(4 <= length <= 40 and 1 <= depth <= 4, f"the pool at {s:.0f} m is {length} m long and {depth} mm deep")
    for rows, what in ((circuit.stands, "stand"), (circuit.trees, "forest")):
        for start, end, side, offset, depth, _ in rows:
            for i in range(0, int((end - start) % circuit.length), 5):
                wall = circuit.wall_at(start + i, side)
                least = 1.5 if what == "stand" else 4.0
                expect(offset >= wall + least, f"the {what} at {start + i:.0f} m, side {side}, is {offset} m out, and the wall {wall}")


def _check_overlap(circuit, expect):
    """Lays lines across the track, up to its walls, and looks whether any point of them lies between the walls of
    another stretch. Then the same for grandstands and trees."""
    spacing = 4.0
    count = round(circuit.length / spacing)
    spacing = circuit.length / count
    lines = []
    for i in range(count):
        s = i * spacing
        x, y, angle, _ = circuit.line.at(s)
        lines.append((s, x, y, math.cos(angle), math.sin(angle), circuit.reach(s, LEFT), circuit.reach(s, RIGHT)))
    cell = 50.0
    grid = defaultdict(list)
    for entry in lines:
        grid[int(entry[1] // cell), int(entry[2] // cell)].append(entry)

    def owner(x, y, s, near):
        """Another stretch that the point belongs to, or None."""
        column, row = int(x // cell), int(y // cell)
        for i in (-1, 0, 1):
            for k in (-1, 0, 1):
                for t, px, py, ahead_x, ahead_y, left, right in grid.get((column + i, row + k), ()):
                    dx, dy = x - px, y - py
                    along, across = dx * ahead_x + dy * ahead_y, dy * ahead_x - dx * ahead_y
                    if abs(along) <= 0.55 * spacing and -right + 0.3 < across < left - 0.3 and abs(circuit.line.difference(t, s)) > near:
                        return t
        return None

    for s, *_, left, right in lines:
        for side, reach in ((LEFT, left), (RIGHT, right)):
            steps = math.ceil(reach / 2)
            for i in range(steps + 1):
                x, y = circuit.line.beside(s, side * (reach - 0.3) * i / steps)
                other = owner(x, y, s, 16)
                expect(other is None, f"the stretch at {s:.0f} m, side {side}, lies on the one at {other or 0:.0f} m")
    stand_points = defaultdict(list)
    for rows, what in ((circuit.stands, "stand"), (circuit.trees, "forest")):
        for start, end, side, offset, depth, _ in rows:
            for i in range(int(((end - start) % circuit.length) / 4) + 1):
                s = (start + 4 * i) % circuit.length
                inside = circuit.line.at(s)[3] * side * (offset + depth)
                expect(inside < 1, f"the {what} at {s:.0f} m, side {side}, reaches past the corner's centre")
                for k in range(int(depth / 4) + 1):
                    x, y = circuit.line.beside(s, side * min(offset + depth, offset + 4 * k))
                    other = owner(x, y, s, -1)
                    expect(other is None, f"the {what} at {s:.0f} m, side {side}, stands on the stretch at {other or 0:.0f} m")
                    if what == "stand":
                        stand_points[int(x // 10), int(y // 10)].append((x, y))
                    else:
                        near = [p for a in (-1, 0, 1) for b in (-1, 0, 1) for p in stand_points[int(x // 10) + a, int(y // 10) + b]]
                        expect(all(math.dist(p, (x, y)) > 5 for p in near), f"trees grow in the grandstand at {s:.0f} m, side {side}")


def _check_ground(circuit, expect):
    steepest = circuit.targets.ground_slope
    if steepest is None:
        return
    for s in circuit.stations:
        for side in SIDES:
            first, wall = circuit.half_width(s) + 1, circuit.wall_at(s, side)
            for k in range(int((wall - first) / 3) + 1):
                slope = circuit.lie.slope(s, side * (first + 3 * k))
                expect(slope <= steepest, f"the ground at {s:.0f} m, {first + 3 * k:.0f} m out on side {side}, has a slope of {100 * slope:.0f}%")


def _check_pits(circuit, expect):
    """Whether the room for pits is there, about as high as the road, and empty."""
    pits = circuit.targets.pits
    if pits is None:
        return
    rooms = circuit.rooms()
    for start, end, near, far, most in pits.strips(circuit.at):
        for i, s in enumerate(circuit.stations):
            if not circuit.is_within(s, start % circuit.length, end % circuit.length):
                continue
            expect(far <= INSIDE * rooms[i][pits.side], f"the pits at {s:.0f} m reach {far} m out, and another stretch is near from {rooms[i][pits.side]:.0f} m on")
            uneven = max(abs(circuit.lie.height(s, pits.side * offset) - circuit.height(s)) for offset in (near, 0.5 * (near + far), far))
            expect(uneven <= most, f"the pits at {s:.0f} m are {uneven:.1f} m above or below the road")
        _check_empty(circuit, expect, start % circuit.length, end % circuit.length, near, far)


def _check_empty(circuit, expect, start, end, near, far):
    """Whether no stand and no forest reaches into a strip of the pits, whatever stretch it belongs to."""
    step, side = 4.0, circuit.targets.pits.side
    frames = []
    for i in range(int((end - start) % circuit.length / step) + 1):
        x, y, angle, _ = circuit.line.at((start + i * step) % circuit.length)
        frames.append((x, y, math.cos(angle), math.sin(angle)))
    low = [min(frame[k] for frame in frames) - far for k in (0, 1)]
    high = [max(frame[k] for frame in frames) + far for k in (0, 1)]
    for rows, what in ((circuit.stands, "stand"), (circuit.trees, "forest")):
        for a, b, of, offset, depth, _ in rows:
            reach = (b - a) % circuit.length or circuit.length
            along, deep = math.ceil(reach / step), math.ceil(depth / step)
            for i in range(along + 1):
                for k in range(deep + 1):
                    s = (a + reach * i / along) % circuit.length
                    x, y = circuit.line.beside(s, of * (offset + depth * k / deep))
                    if not (low[0] < x < high[0] and low[1] < y < high[1]):
                        continue
                    for px, py, ahead_x, ahead_y in frames:
                        dx, dy = x - px, y - py
                        if abs(dx * ahead_x + dy * ahead_y) <= 0.6 * step and near < side * (dy * ahead_x - dx * ahead_y) < far:
                            expect(False, f"a {what} at {s:.0f} m is in the room for pits")
                            break


def run_off(circuit, lap, ways=None):
    """Where a car ends up that goes straight on, from each station: rows of station, distance to the wall, speed and
    speed across the wall there in m/s, or None if it stops before. With a dictionary as `ways`, cars on the same line share
    the ways that they go there, since only their speeds differ."""
    ways = {} if ways is None else ways
    line = tuple(lap.places)
    if line not in ways:
        ways[line] = [([], _straight_on(circuit, line, i, s)) for i, s in enumerate(lap.stations)]
    rows = []
    for s, first, (known, more) in zip(lap.stations, lap.speed, ways[line]):
        speed, result = first, None
        for travelled in range(1, 401):
            if len(known) < travelled:
                known.append(next(more))
            loss, across = known[travelled - 1]
            speed = math.sqrt(max(0.0, speed * speed - 2 * GRAVITY * loss))
            if speed < 1:
                break
            if across is not None:
                result = (travelled, speed, abs(speed * across))
                break
        rows.append((s, result))
    return rows


def _straight_on(circuit, places, i, s):
    """For each metre of the way straight on from place `i`, which is at `s`: what it takes from the speed, as a height in
    m, and None, or how much of the speed goes across the wall that is reached there."""
    lie = circuit.lie
    (x, y), (nx, ny) = places[i], places[(i + 1) % len(places)]
    size = math.hypot(nx - x, ny - y)
    ahead = ((nx - x) / size, (ny - y) / size)

    def beside(s):
        px, py, angle, curvature = circuit.line.at(s)
        cos, sin = math.cos(angle), math.sin(angle)
        return (x - px) * cos + (y - py) * sin, (y - py) * cos - (x - px) * sin, curvature

    offset = beside(s)[1]
    height = lie.height(s, offset)
    while True:
        slowing, before = SLIDING[circuit.surface_at(s, offset)], height
        x, y = x + ahead[0], y + ahead[1]
        for _ in range(3):
            along, offset, curvature = beside(s)
            s += along / max(0.1, 1 - curvature * offset)
        offset = beside(s)[1]
        height = lie.height(s, offset)
        side, across = LEFT if offset > 0 else RIGHT, None
        wall = circuit.wall_at(s, side)
        if wall is not None and abs(offset) >= wall:
            # The wall's own direction, which isn't the track's where it comes closer.
            (ax, ay), (bx, by) = (circuit.line.beside(t, side * circuit.wall_lines[side].at(t)) for t in (s - 1, s + 1))
            angle = math.atan2(by - ay, bx - ax)
            across = ahead[1] * math.cos(angle) - ahead[0] * math.sin(angle)
        # Uphill, the car's weight slows it as well, and downhill it drives it on.
        yield slowing + height - before, across


def _across(circuit, s, x, y):
    px, py, angle, _ = circuit.line.at(s)
    return (y - py) * math.cos(angle) - (x - px) * math.sin(angle)


def crash_errors(circuit, crashes, name):
    errors = []
    for s, crash in crashes:
        if crash and crash[2] * KMH > circuit.targets.impact[name]:
            corner = nearest_corner(circuit, s)
            errors.append(f"straight on from {s:.0f} m near {corner.name}, the {name} hits the wall after {crash[0]:.0f} m with {crash[2] * KMH:.0f} km/h across it")
    return _first_of_each(errors)


def driving_errors(circuit, lap, longest):
    """What depends on how fast the car is."""
    errors, targets = [], circuit.targets
    n = len(lap.stations)
    for i, s in enumerate(lap.stations):
        bend = circuit.heights.at(s)[2]
        lightness = -bend * lap.speed[i] ** 2 / GRAVITY
        if lightness > targets.lightness:
            errors.append(f"the crest at {s:.0f} m takes {100 * lightness:.0f}% of the weight away")
        change = abs(circuit.line.at(s + 5)[3] - circuit.line.at(s)[3]) / 5 * lap.speed[i] ** 3
        if change > targets.jerk:
            errors.append(f"the curvature at {s:.0f} m changes too fast for {lap.speed[i] * KMH:.0f} km/h: {change:.0f} m/s^3")
    if not targets.longest_stretch[0] <= longest <= targets.longest_stretch[1]:
        errors.append(f"the longest flat-out stretch is {longest:.0f} m")
    slowest = min(range(n), key=lambda i: lap.speed[i])
    corner = nearest_corner(circuit, lap.stations[slowest])
    speed = lap.speed[slowest] * KMH
    if not (targets.hairpin_speed[0] <= speed <= targets.hairpin_speed[1] and lap.gear[slowest] == targets.lowest_gear):
        errors.append(f"the slowest place is {corner.name} with {speed:.0f} km/h in gear {lap.gear[slowest]}")
    for i, s in enumerate(lap.stations):
        # The line has to stay where the asphalt or a kerb is.
        if abs(lap.offsets[i]) > circuit.half_width(s):
            errors.append(f"the line leaves the asphalt at {s:.0f} m")
    return _first_of_each(errors)


def periodic_spline(points):
    """The closed cubic spline through the points, each a unit of the parameter apart: a function of the piece and t."""
    n, extra = len(points), 40
    seconds = []
    for axis in range(len(points[0])):
        values = [points[i % n][axis] for i in range(-extra, n + extra)]
        m = len(values)
        # Second derivatives d: d[i - 1] + 4 d[i] + d[i + 1] = 6 times the second difference. The influence of an end
        # shrinks by 3.7 with each point, so 40 repeated points stand in for the closed lap.
        c, d = [0.0] * m, [0.0] * m
        for i in range(1, m - 1):
            right = 6 * (values[i - 1] - 2 * values[i] + values[i + 1])
            scale = 4 - c[i - 1]
            c[i], d[i] = 1 / scale, (right - d[i - 1]) / scale
        for i in reversed(range(1, m - 1)):
            d[i] -= c[i] * d[i + 1]
        seconds.append(d[extra:extra + n])

    def at(i, t):
        u, k = 1 - t, (i + 1) % n
        return [u * points[i][a] + t * points[k][a] + ((u ** 3 - u) * seconds[a][i] + (t ** 3 - t) * seconds[a][k]) / 6 for a in range(len(points[0]))]

    return at


def catmull_rom(points):
    """The curve whose direction at each point is that from the point before to the one after."""
    n = len(points)

    def at(i, t):
        a, b, c, d = points[i - 1], points[i], points[(i + 1) % n], points[(i + 2) % n]
        return [0.5 * (2 * q + (r - p) * t + (2 * p - 5 * q + 4 * r - w) * t * t + (3 * q - p - 3 * r + w) * t ** 3)
                for p, q, r, w in zip(a, b, c, d)]

    return at


def fit(circuit, points, curve):
    """How far a curve through the points gets from the design, across and in height, and its length less the design's."""
    n = len(points)
    across = high = length = 0.0
    before = points[0]
    for i in range(n):
        for k in range(1, 11):
            x, y, z = curve(i, k / 10)
            length += math.hypot(x - before[0], y - before[1])
            before = (x, y)
            s = (i + k / 10) * circuit.length / n
            across = max(across, abs(_across(circuit, s, x, y)))
            high = max(high, abs(z - circuit.height(s)))
    # Ten chords for each piece are shorter than the curve by a share of (kink per chord)^2 / 24, which is below 1e-5.
    return across, high, length - circuit.length
