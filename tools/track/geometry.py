"""The centreline as straights, arcs and easing curves, and what lies beside it.

Curvature is a function of distance made of straight pieces: 0 on a straight, constant on an arc, and rising or falling
evenly on an easing curve (a clothoid) between them. So it never jumps. Headings and places follow from it by
integration. Left is positive, as everywhere in the game.
"""
import bisect
import copy
import math

# Gauss-Legendre with 5 points: exact to 1e-12 m for pieces of a few metres at our radii.
GAUSS = [(0.0, 128 / 225)]
for _root, _weight in ((5 - 2 * math.sqrt(10 / 7), 322 + 13 * math.sqrt(70)), (5 + 2 * math.sqrt(10 / 7), 322 - 13 * math.sqrt(70))):
    GAUSS += [(sign * math.sqrt(_root) / 3, _weight / 900) for sign in (-1, 1)]

RIGHT, LEFT = -1, 1


class LayoutError(Exception):
    """The layout can't be built or breaks a rule."""


class Straight:
    """`length` in m, or FREE for the two straights whose lengths close the lap."""

    def __init__(self, length):
        self.length = length


FREE = None


class Corner:
    """An arc, or several with the same direction that follow each other.

    `arcs` are pairs of radius in m and angle in degrees. `eases` are the lengths of the easing curves in m: before the
    first arc, between the arcs, and after the last one. The angles include the easing curves' share.
    """

    def __init__(self, number, name, side, arcs, eases, **features):
        if len(eases) != len(arcs) + 1:
            raise LayoutError(f"{name}: needs {len(arcs) + 1} easing curves")
        self.number, self.name, self.side, self.arcs, self.eases = number, name, side, arcs, eases
        self.features = features
        self.angle = sum(angle for _, angle in arcs)
        self.radius = min(radius for radius, _ in arcs)
        # Set by `Centreline`: where the first easing curve begins, the arcs begin and end, and the last curve ends.
        self.start = self.arc_start = self.arc_end = self.end = 0.0

    @property
    def middle(self):
        return 0.5 * (self.arc_start + self.arc_end)

    def pieces(self):
        """Tuples of length and curvature at both ends."""
        bends = [0.0] + [self.side / radius for radius, _ in self.arcs] + [0.0]
        result = []
        for i, (radius, angle) in enumerate(self.arcs):
            # Of an easing curve's angle, each neighbour gets the half that its own curvature makes.
            length = math.radians(angle) * radius - 0.5 * (self.eases[i] + self.eases[i + 1])
            if length < 0:
                raise LayoutError(f"{self.name}: its easing curves are {-length:.1f} m too long for its angle")
            result.append((self.eases[i], bends[i], bends[i + 1]))
            result.append((length, bends[i + 1], bends[i + 1]))
        result.append((self.eases[-1], bends[-2], 0.0))
        return result


class Centreline:
    """Closed, from the start line at the origin."""

    def __init__(self, elements, heading):
        # The free lengths and the corners' places are filled in below, and the layout stays as it is.
        self.elements = copy.deepcopy(elements)
        self.corners = [e for e in self.elements if isinstance(e, Corner)]
        turned = sum(c.side * c.angle for c in self.corners)
        if abs(turned + 360) > 1e-9:
            raise LayoutError(f"the corners turn by {turned:g} degrees instead of -360, once round clockwise")
        self._close(heading)
        self._build(heading)

    def _close(self, heading):
        """Finds the two free lengths. The end moves in a straight line with each, so this is exact."""
        free = []
        angle = math.radians(heading)
        x = y = 0.0
        for element in self.elements:
            if isinstance(element, Straight):
                if element.length is FREE:
                    free.append((element, math.cos(angle), math.sin(angle)))
                    continue
                x += element.length * math.cos(angle)
                y += element.length * math.sin(angle)
            else:
                for length, first, last in element.pieces():
                    for part, a, b in _split(length, first, last):
                        dx, dy, angle = _advance(angle, a, b, part, part)
                        x, y = x + dx, y + dy
        if len(free) != 2:
            raise LayoutError("exactly two straights have to be FREE")
        (one, ax, ay), (two, bx, by) = free
        determinant = ax * by - bx * ay
        if abs(determinant) < 0.2:
            raise LayoutError("the two free straights are almost parallel")
        one.length = (-x * by + y * bx) / determinant
        two.length = (-y * ax + x * ay) / determinant
        for straight in (one, two):
            if straight.length <= 0:
                raise LayoutError(f"the lap closes only with a straight of {straight.length:.1f} m")

    def _build(self, heading):
        self.knots, self.states = [], []
        s, x, y, angle = 0.0, 0.0, 0.0, math.radians(heading)

        def add(length, first, last):
            nonlocal s, x, y, angle
            for part, a, b in _split(length, first, last):
                self.knots.append(s)
                self.states.append((x, y, angle, a, b, part))
                dx, dy, angle = _advance(angle, a, b, part, part)
                s, x, y = s + part, x + dx, y + dy

        for element in self.elements:
            if isinstance(element, Straight):
                add(element.length, 0.0, 0.0)
                continue
            pieces = element.pieces()
            element.start = s
            for i, (length, first, last) in enumerate(pieces):
                if i == 1:
                    element.arc_start = s
                if i == len(pieces) - 1:
                    element.arc_end = s
                if length > 0:
                    add(length, first, last)
            element.end = s
        self.length = s
        self.gap = math.hypot(x, y)
        self.turned = math.degrees(angle) - heading

    def at(self, s):
        """x, y, heading and curvature."""
        s %= self.length
        i = bisect.bisect_right(self.knots, s) - 1
        x, y, angle, a, b, length = self.states[i]
        t = s - self.knots[i]
        dx, dy, turned = _advance(angle, a, b, length, t)
        return x + dx, y + dy, turned, a + (b - a) * t / length

    def beside(self, s, offset):
        """The point `offset` m to the left of the centreline."""
        x, y, angle, _ = self.at(s)
        return x - offset * math.sin(angle), y + offset * math.cos(angle)

    def corner(self, number):
        return next(c for c in self.corners if c.number == number)

    def difference(self, a, b):
        """a - b the short way round."""
        return (a - b + 0.5 * self.length) % self.length - 0.5 * self.length


def _split(length, first, last):
    """Pieces of at most 5 m, which `_advance` integrates exactly."""
    count = max(1, math.ceil(length / 5.0))
    step = (last - first) / count
    return [(length / count, first + step * i, first + step * (i + 1)) for i in range(count)]


def _advance(angle, first, last, length, t):
    """How x, y and the heading change over the first `t` m of a piece."""
    if length <= 0:
        return 0.0, 0.0, angle
    rate = (last - first) / length
    dx = dy = 0.0
    for root, weight in GAUSS:
        u = 0.5 * t * (1 + root)
        turned = angle + first * u + 0.5 * rate * u * u
        dx += weight * math.cos(turned)
        dy += weight * math.sin(turned)
    return 0.5 * t * dx, 0.5 * t * dy, angle + first * t + 0.5 * rate * t * t


def smooth(t):
    """From 0 to 1 with slope 0 at both ends."""
    return t * t * (3 - 2 * t)


class Blend:
    """Numbers along the closed lap, blended by `smooth` between rows of (distance, value, value, ...)."""

    def __init__(self, rows, length):
        self.length = length
        self.rows = sorted((row[0] % length, *row[1:]) for row in rows)
        self.places = [row[0] for row in self.rows]
        for a, b in zip(self.places, self.places[1:]):
            if b - a < 1.0:
                raise LayoutError(f"two rows of the profile are only {b - a:.2f} m apart at {a:.0f} m")

    def at(self, s):
        s %= self.length
        i = bisect.bisect_right(self.places, s) - 1
        low, high = self.rows[i], self.rows[(i + 1) % len(self.rows)]
        span = (high[0] - low[0]) % self.length
        t = smooth(((s - low[0]) % self.length) / span)
        return [a + (b - a) * t for a, b in zip(low[1:], high[1:])]


class Heights:
    """A closed cubic spline through (distance, height): slope and curvature don't jump."""

    def __init__(self, points, length):
        self.length = length
        self.points = sorted((s % length, z) for s, z in points)
        self.places = [s for s, _ in self.points]
        n = len(self.points)
        spans = [(self.points[(i + 1) % n][0] - self.points[i][0]) % length for i in range(n)]
        slopes = [(self.points[(i + 1) % n][1] - self.points[i][1]) / spans[i] for i in range(n)]
        # The second derivative at each point, by a small system of equations.
        matrix = [[0.0] * n for _ in range(n)]
        right = [0.0] * n
        for i in range(n):
            matrix[i][i - 1] += spans[i - 1]
            matrix[i][i] += 2 * (spans[i - 1] + spans[i])
            matrix[i][(i + 1) % n] += spans[i]
            right[i] = 6 * (slopes[i] - slopes[i - 1])
        self.spans, self.bends = spans, solve(matrix, right)

    def at(self, s):
        """Height, slope and vertical curvature, which is positive in a dip."""
        s %= self.length
        i = bisect.bisect_right(self.places, s) - 1
        j = (i + 1) % len(self.points)
        i %= len(self.points)
        h = self.spans[i]
        t = ((s - self.points[i][0]) % self.length) / h
        a, b = self.points[i][1], self.points[j][1]
        p, q = self.bends[i], self.bends[j]
        u = 1 - t
        height = u * a + t * b + h * h / 6 * ((u ** 3 - u) * p + (t ** 3 - t) * q)
        slope = (b - a) / h + h / 6 * ((1 - 3 * u * u) * p + (3 * t * t - 1) * q)
        return height, slope, u * p + t * q


def solve(matrix, right):
    """Gaussian elimination with pivoting."""
    n = len(right)
    rows = [row[:] + [value] for row, value in zip(matrix, right)]
    for i in range(n):
        best = max(range(i, n), key=lambda k: abs(rows[k][i]))
        rows[i], rows[best] = rows[best], rows[i]
        for k in range(i + 1, n):
            factor = rows[k][i] / rows[i][i]
            if factor:
                for m in range(i, n + 1):
                    rows[k][m] -= factor * rows[i][m]
    result = [0.0] * n
    for i in reversed(range(n)):
        result[i] = (rows[i][n] - sum(rows[i][m] * result[m] for m in range(i + 1, n))) / rows[i][i]
    return result
