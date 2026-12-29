"""How high the ground beside the track is. It does what `sim/track` does in `land.rs`, `read.rs` and `surface.rs`, since a
track's file has the height of its road only. Kerbs are left out.
"""
import math

from geometry import LEFT, RIGHT, smooth

# As in `sim/track`: between the land's heights, how far around the track it goes, and how far beside the asphalt the
# road's shape goes over into the land's.
CELL, MARGIN, MOST_CELLS = 16.0, 260.0, 200.0
RUN, USED = 15.0, 0.85
# Between the places whose heights make the land.
SAMPLE = 8.0
# From the first lean on, the land knows of the edges, and beyond the second one they count as much as the road's middle. It
# has their heights so far beside the asphalt, in m, or nearer where there is less room.
BANKED = math.sin(math.radians(7.5)), math.sin(math.radians(10))
BESIDE = 7.0, 19.0, 31.0
# The road's slope goes on beside it and gets level after so many m: slowly behind the raised edge, where a car would take off
# otherwise, and soon behind the lower one.
RAISED, LOWERED = 31.0, 10.0
# How far the narrowest place counts before and after it, in m.
REACH = 20.0


class Ground:
    def __init__(self, circuit):
        self.circuit = circuit
        line, length = circuit.line, circuit.length
        count = 4 * round(length / SAMPLE)
        self.samples = []
        for i in range(0, count, 4):
            s = i * length / count
            x, y, *_ = line.at(s)
            self.samples.append((x, y, circuit.height(s)))
        xs, ys = [p[0] for p in self.samples], [p[1] for p in self.samples]
        self.low, self.high = (min(xs), min(ys)), (max(xs), max(ys))
        self.mean = sum(p[2] for p in self.samples) / len(self.samples)
        widest = max(b - a for a, b in zip(self.low, self.high)) + 2 * MARGIN
        self.cell = max(CELL, widest / MOST_CELLS)
        self.corner = tuple(a - MARGIN - 3 * self.cell for a in self.low)
        # Only the heights that are asked for are worked out.
        self.nodes = {}
        self.runs = self._runs()
        self.edges = self._edges()

    def _runs(self):
        """For each side and station, how far the road's shape goes over into the land's."""
        circuit = self.circuit
        rooms, n = circuit.rooms(), len(circuit.stations)
        reach = round(REACH / (circuit.length / n))
        result = {}
        for side in (LEFT, RIGHT):
            values = [min(RUN, USED * room[side] - circuit.half_width(s)) for s, room in zip(circuit.stations, rooms)]
            values = [min(values[(i + j) % n] for j in range(-reach, reach + 1)) for i in range(n)]
            half = reach // 2
            for _ in range(2):
                values = [sum(values[(i + j) % n] for j in range(-half, half + 1)) / (2 * half + 1) for i in range(n)]
            result[side] = values
        return result

    def _edges(self):
        """Rows of x, y, height and weight beside the road where it leans a lot."""
        circuit = self.circuit
        rooms, n = circuit.rooms(), len(circuit.stations)
        count = len(self.samples)
        result = []
        for i, (_, _, height) in enumerate(self.samples):
            s = i * circuit.length / count
            width, lean = circuit.profile.at(s)
            weight = smooth(max(0.0, min(1.0, (abs(math.sin(lean)) - BANKED[0]) / (BANKED[1] - BANKED[0]))))
            if not weight:
                continue
            place = round(i * n / count) % n
            # As seen from above, the road is a little narrower than along its surface.
            half = 0.5 * width * math.cos(lean)
            for side in (LEFT, RIGHT):
                rise = side * math.tan(lean)
                level = RAISED if rise > 0 else LOWERED
                for beside in BESIDE:
                    beside = min(beside, USED * rooms[place][side] - half)
                    past = min(beside, level)
                    x, y = circuit.line.beside(s, side * (half + beside))
                    result.append((x, y, height + rise * (half + past * (1 - 0.5 * past / level)), weight))
        return result

    def _node(self, column, row):
        height = self.nodes.get((column, row))
        if height is None:
            x, y = self.corner[0] + column * self.cell, self.corner[1] + row * self.cell
            total = weights = 0.0
            for sx, sy, z in self.samples:
                near = 1 / ((x - sx) ** 2 + (y - sy) ** 2 + 100) ** 2
                total += near * z
                weights += near
            for sx, sy, z, weight in self.edges:
                near = weight / ((x - sx) ** 2 + (y - sy) ** 2 + 100) ** 2
                total += near * z
                weights += near
            outside = [max(a - p, p - b, 0.0) for p, a, b in zip((x, y), self.low, self.high)]
            far = smooth(max(0.0, min(1.0, (math.hypot(*outside) - 40) / (MARGIN - 50))))
            height = self.nodes[column, row] = total / weights + (self.mean - total / weights) * far
        return height

    def land(self, x, y):
        across, along = ((p - a) / self.cell for p, a in zip((x, y), self.corner))
        column, row = int(across), int(along)
        wx, wy = _weights(across - column), _weights(along - row)
        return sum(wy[i] * sum(wx[k] * self._node(column - 1 + k, row - 1 + i) for k in range(4)) for i in range(4))

    def height(self, s, offset):
        """Beside the centreline, `offset` to the left of it."""
        circuit = self.circuit
        width, lean = circuit.profile.at(s)
        road = circuit.height(s) + offset * math.tan(lean)
        outward = abs(offset) - 0.5 * width
        if outward <= 0:
            return road
        runs = self.runs[LEFT if offset > 0 else RIGHT]
        place = (s % circuit.length) / circuit.length * len(runs)
        i = int(place) % len(runs)
        run = max(0.1, runs[i] + (runs[(i + 1) % len(runs)] - runs[i]) * (place - int(place)))
        away = smooth(min(1.0, outward / run))
        return road + (self.land(*circuit.line.beside(s, offset)) - road) * away if away else road

    def slope(self, s, offset):
        """How steep the ground is, whichever way it falls."""
        bend = self.circuit.line.at(s)[3]
        along = (self.height(s + 0.5, offset) - self.height(s - 0.5, offset)) / (1 - bend * offset)
        return math.hypot(along, self.height(s, offset + 0.5) - self.height(s, offset - 0.5))


def _weights(t):
    """Of the four heights around a place, by a cubic B-spline."""
    u = 1 - t
    return u ** 3 / 6, (3 * t ** 3 - 6 * t * t + 4) / 6, (3 * u ** 3 - 6 * u * u + 4) / 6, t ** 3 / 6
