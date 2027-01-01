"""Everything on and beside the track, worked out from the layout, as the rows of the file."""
import math

import parts
from geometry import LEFT, RIGHT, Blend, Centreline, Heights, LayoutError
from ground import Ground

# On a straight, water has to run off: 1 degree is a fall of 1.7%, to the inside of the next corner.
CROSSFALL = 1.0
# How far the surface takes to lean over to the other side on a straight.
TURNOVER = 70.0
# `sim/track` takes a wall only up to this share of the way to where another stretch is as near.
ROOM_FOR_WALLS = 0.95

SIDES = (LEFT, RIGHT)


class Circuit:
    def __init__(self, layout):
        self.layout, self.targets = layout, layout.TARGETS
        self.line = Centreline(layout.ELEMENTS, layout.HEADING, self.targets.turns)
        self.length = self.line.length
        self.corners = self.line.corners
        at = self.at = parts.Places(self.line)
        self.heights = Heights(layout.heights(at), self.length)
        self.sectors = layout.sectors(at)
        self.profile = Blend(self._profile(), self.length)
        self.kerbs = self._kerbs()
        self.bumps = [(s % self.length, strength) for s, strength in layout.bumps(at)]
        self.ground = [(a % self.length, b % self.length, side, layers) for a, b, side, layers in layout.ground(at)]
        self.wall_lines = {side: Offsets(rows, self.length) for side, rows in layout.walls(at).items()}
        self.noses = [(*self._nose(self.line.corner(number), side), side, offset) for number, side, offset in layout.NOSES]
        self.walls = self._walls()
        self.stands = [(a % self.length, b % self.length, *rest) for a, b, *rest in layout.stands(at)]
        self.trees = [(a % self.length, b % self.length, *rest) for a, b, *rest in layout.trees(at)]
        self.pools = [(s % self.length, *rest) for s, *rest in layout.pools(at)]
        count = round(self.length / self.targets.spacing)
        self.stations = [i * self.length / count for i in range(count)]
        self._rooms = None
        self.lie = Ground(self)

    def _profile(self):
        """Rows of distance, width in all, and lean to the left in rad.

        A corner keeps its bank from the start of its arc to the end. The easing curves take it up and down.
        """
        rows = []
        for i, corner in enumerate(self.corners):
            after = self.corners[(i + 1) % len(self.corners)]
            lean = -corner.side * math.radians(corner.features["bank"])
            width = corner.features["width"]
            rows += [(corner.arc_start, width, lean), (corner.arc_end, width, lean)]
            link = (after.start - corner.end) % self.length
            if link < TURNOVER + 60:
                # Too short to level out: straight from one bank to the next.
                continue
            fall = -corner.side * math.radians(CROSSFALL)
            rows.append((corner.end + 10, width, fall))
            if after.side != corner.side:
                rows.append((corner.end + 10 + TURNOVER, width, -fall))
            rows.append((after.start - 5, after.features["width"], -after.side * math.radians(CROSSFALL)))
        # The rows have to begin at the line.
        value = Blend(rows, self.length).at(0.0)
        return rows + [(0.0, *value)]

    def _kerbs(self):
        """Rows of from, to, side, width, height, the ribs' height and pitch, and what it is. Where a car can use them: before the corner on the
        outside, at the apex, and at the exit on the outside."""
        rows = []
        for corner in self.corners:
            kerb = corner.features["kerb"]
            arc = corner.arc_end - corner.arc_start
            inside, name = corner.side, corner.name
            apex = (corner.arc_start + 0.1 * arc, corner.arc_end + 0.25 * (corner.end - corner.arc_end), inside)
            if corner.features.get("kerbs") == "apex":
                # A bend so long and fast needs one only where the line touches.
                rows.append((corner.middle - 40, corner.middle + 40, inside, *kerb, *parts.ribs(kerb, "apex"), f"{name}, apex"))
                continue
            rows.append((*apex, *kerb, *parts.ribs(kerb, "apex"), f"{name}, apex"))
            turn_in = corner.start + 0.4 * (corner.arc_start - corner.start)
            rows.append((corner.start - 25, turn_in, -inside, *kerb, *parts.ribs(kerb, "entry"), f"{name}, entry"))
            rows.append((corner.arc_end - 0.1 * arc, corner.end + 25, -inside, *kerb, *parts.ribs(kerb, "exit"), f"{name}, exit"))
        result = []
        for side in SIDES:
            row = None
            for following in sorted(r for r in rows if r[2] == side):
                if row and following[0] < row[1] + 10:
                    if following[3:5] == row[3:5]:
                        # Two of the same shape become one, which has ribs if either has some.
                        row = (row[0], following[1], *row[2:5], *max(row[5:7], following[5:7]), f"{row[7]} and {following[7]}")
                        continue
                    row = (row[0], following[0] - 10, *row[2:])
                if row:
                    result.append(row)
                row = following
            result.append(row)
        for row in result:
            if not 0 < row[0] < row[1] < self.length or row[1] - row[0] < 12:
                raise LayoutError(f"the kerb `{row[7]}` runs from {row[0]:.0f} to {row[1]:.0f} m")
        return sorted(result)

    def _nose(self, corner, side):
        """Where the walls inside a hairpin almost meet: a place before the corner and one after it.

        Lines a little further out than the walls meet in one point, which leaves a gap of a few metres."""
        a, b = corner.start - 20, corner.end + 20
        walls = self.wall_lines[side]

        def gap(a, b):
            p = self.line.beside(a, side * walls.at(a) / (ROOM_FOR_WALLS - 0.01))
            q = self.line.beside(b, side * walls.at(b) / (ROOM_FOR_WALLS - 0.01))
            return p[0] - q[0], p[1] - q[1]

        for _ in range(50):
            x, y = gap(a, b)
            if math.hypot(x, y) < 1e-9:
                return a, b
            ax, ay = ((u - v) / 1e-4 for u, v in zip(gap(a + 1e-4, b), (x, y)))
            bx, by = ((u - v) / 1e-4 for u, v in zip(gap(a, b + 1e-4), (x, y)))
            determinant = ax * by - bx * ay
            a -= max(-10, min(10, (x * by - y * bx) / determinant))
            b -= max(-10, min(10, (y * ax - x * ay) / determinant))
        raise LayoutError(f"the walls inside {corner.name} don't meet")

    def _walls(self):
        """Rows of from, to, side, offset and height."""
        rows = []
        for side in SIDES:
            steps = self.wall_lines[side].steps(self.targets.wall_step)
            for start, end, nose_side, offset in self.noses:
                if nose_side == side:
                    steps = [part for a, b, o in steps for part in ((a, min(b, start), o), (max(a, end), b, o)) if part[0] < part[1]]
                    steps = sorted([*steps, (start, end, offset)])
            for a, b, offset in steps:
                rows.append((a, b, side, offset, parts.WALL_HEIGHT))
        return rows

    def is_within(self, s, start, end):
        return (s - start) % self.length <= (end - start) % self.length

    def half_width(self, s):
        return 0.5 * self.profile.at(s)[0]

    def lean(self, s):
        return self.profile.at(s)[1]

    def kerb_at(self, s, side):
        return next((row for row in self.kerbs if row[2] == side and row[0] <= s % self.length <= row[1]), None)

    def edge(self, s, side):
        """Where the asphalt and the kerb end."""
        kerb = self.kerb_at(s, side)
        return self.half_width(s) + (kerb[3] if kerb else 0.0)

    def layers_at(self, s, side):
        for start, end, its_side, layers in self.ground:
            if its_side == side and self.is_within(s, start, end):
                return layers
        return []

    def ground_end(self, s, side):
        return self.edge(s, side) + sum(width for _, width in self.layers_at(s, side))

    def surface_at(self, s, offset):
        """The kind of ground: 0 asphalt, 1 kerb, 2 grass, 3 gravel."""
        side = LEFT if offset > 0 else RIGHT
        rest = abs(offset) - self.half_width(s)
        if rest <= 0:
            return 0
        kerb = self.kerb_at(s, side)
        if kerb:
            rest -= kerb[3]
            if rest <= 0:
                return 1
        for kind, width in self.layers_at(s, side):
            rest -= width
            if rest <= 0:
                return kind
        return parts.GRASS

    def wall_at(self, s, side):
        for start, end, nose_side, offset in self.noses:
            if side == nose_side and self.is_within(s, start, end):
                return offset
        return self.wall_lines[side].at(s)

    def reach(self, s, side):
        """How far this stretch goes."""
        return self.wall_at(s, side)

    def rooms(self):
        """For each station the way to the left and right until another place of the centreline is as near: the radius
        of the largest circle that touches the centreline there and has nothing of it inside."""
        if self._rooms:
            return self._rooms
        places = [self.line.at(s) for s in self.stations]
        result = []
        for x, y, angle, _ in places:
            left_x, left_y = -math.sin(angle), math.cos(angle)
            most = least = 1e-4
            for px, py, _, _ in places:
                dx, dy = px - x, py - y
                square = dx * dx + dy * dy
                if square > 1e-6:
                    bend = (dx * left_x + dy * left_y) / square
                    most, least = max(most, bend), max(least, -bend)
            result.append({LEFT: 0.5 / most, RIGHT: 0.5 / least})
        self._rooms = result
        return result

    def height(self, s):
        return self.heights.at(s)[0]

    def split(self, row):
        """A row that crosses the start line as two, so that `from` is below `to` in the file."""
        if row[0] < row[1]:
            return [row]
        return [part for part in ((row[0], self.length, *row[2:]), (0.0, row[1], *row[2:])) if part[1] - part[0] > 0.01]


class Offsets:
    """An offset along the closed lap, straight between its rows."""

    def __init__(self, rows, length):
        self.length = length
        self.rows = sorted((s % length, offset) for s, offset in rows)
        for (a, _), (b, _) in zip(self.rows, self.rows[1:]):
            if b - a < 1:
                raise LayoutError(f"two places of a wall are {b - a:.1f} m apart at {a:.0f} m")
        # A wrong order of places would go unnoticed otherwise, since they are sorted.
        if [s % length for s, _ in rows] != [s for s, _ in self.rows]:
            wrong = next(s for (s, _), (t, _) in zip(rows, self.rows) if s % length != t)
            raise LayoutError(f"the places of a wall aren't in order at {wrong:.0f} m")

    def at(self, s):
        s %= self.length
        for (a, p), (b, q) in zip(self.rows, self.rows[1:] + [(self.rows[0][0] + self.length, self.rows[0][1])]):
            if a <= s <= b:
                return p + (q - p) * (s - a) / (b - a)
        raise AssertionError("the first row is at the start line")

    def steps(self, size):
        """Rows of from, to and a constant offset."""
        result = []
        for (a, p), (b, q) in zip(self.rows, self.rows[1:] + [(self.length, self.rows[0][1])]):
            count = max(1, math.ceil(abs(q - p) / size))
            for i in range(count):
                offset = p if count == 1 else p + (q - p) * (i + 0.5) / count
                start, end = a + (b - a) * i / count, a + (b - a) * (i + 1) / count
                if result and result[-1][2] == offset:
                    start = result.pop()[0]
                result.append((start, end, offset))
        return result


def nearest_corner(circuit, s):
    """For messages and comments."""
    return min(circuit.corners, key=lambda c: 0 if circuit.is_within(s, c.start, c.end) else
               min(abs(circuit.line.difference(s, c.start)), abs(circuit.line.difference(s, c.end))))

