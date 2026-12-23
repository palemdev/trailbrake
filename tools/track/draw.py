"""The map and the plots, as SVG."""
import math
from html import escape

from circuit import SIDES
from geometry import LEFT, RIGHT
from lap import KMH

FONT = 'font-family="Inter, Noto Sans, DejaVu Sans, sans-serif"'
INK, MUTED, GRID, PAPER = "#1a1a19", "#6b6a64", "#e4e3dd", "#fcfcfb"
# One hue from light to dark: the faster, the darker.
SPEEDS = ["#cde2fb", "#9ec5f4", "#6da7ec", "#3987e5", "#256abf", "#184f95", "#0d366b"]
MEADOW, FOREST, TREE, GRAVEL, ASPHALT, ROAD = "#e6ecd9", "#c3d3ad", "#7f9c66", "#e9d9b0", "#cfcfcc", "#fbfbf9"
STAND, STAND_EDGE, WALL, KERB = "#b9b4cf", "#7f789f", "#55544f", "#d03b3b"


def speed_colour(kmh):
    place = max(0.0, min(0.9999, (kmh - 50) / 175)) * len(SPEEDS)
    return SPEEDS[int(place)]


class Sheet:
    def __init__(self, width, height):
        self.width, self.height, self.parts = width, height, []

    def add(self, text):
        self.parts.append(text)

    def text(self, x, y, words, size=13, colour=INK, anchor="start", weight=400, halo=False):
        rim = f' stroke="{PAPER}" stroke-width="{size * 0.28:.1f}" stroke-linejoin="round" paint-order="stroke"' if halo else ""
        self.add(f'<text x="{x:.1f}" y="{y:.1f}" font-size="{size}" fill="{colour}" text-anchor="{anchor}" font-weight="{weight}"{rim}>{escape(words)}</text>')

    def path(self, points, closed=False, **style):
        words = " ".join(f'{name.replace("_", "-")}="{value}"' for name, value in style.items())
        self.add(f'<path d="M{"L".join(f"{x:.1f} {y:.1f}" for x, y in points)}{"Z" if closed else ""}" {words}/>')

    def render(self):
        return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.width:.0f} {self.height:.0f}" width="{self.width:.0f}" {FONT}>'
                f'<rect width="100%" height="100%" fill="{PAPER}"/>' + "\n".join(self.parts) + "</svg>\n")


def draw_map(circuit, lap, title, facts):
    line = circuit.line
    points = [line.beside(s, side * 60) for s in circuit.stations for side in SIDES]
    west, east = min(p[0] for p in points) - 50, max(p[0] for p in points) + 75
    south, north = min(p[1] for p in points) - 25, max(p[1] for p in points) + 110
    scale = 1.35
    sheet = Sheet((east - west) * scale, (north - south) * scale)

    def place(point):
        return (point[0] - west) * scale, (north - point[1]) * scale

    def beside(s, offset):
        return place(line.beside(s, offset))

    def band(start, end, near, far, step=4.0, **style):
        """The ground from one offset to another. Both are functions of the distance."""
        span = (end - start) % circuit.length or circuit.length
        count = max(1, math.ceil(span / step))
        places = [start + span * i / count for i in range(count + 1)]
        sheet.path([beside(s, near(s)) for s in places] + [beside(s, far(s)) for s in reversed(places)], closed=True, **style)

    sheet.add(f'<rect width="100%" height="100%" fill="{MEADOW}"/>')
    for start, end, side, offset, depth, density in circuit.trees:
        band(start, end, lambda s: side * offset, lambda s: side * (offset + depth), fill=FOREST, stroke=FOREST, stroke_width=3)
    for start, end, side, offset, depth, density in circuit.trees:
        # Dots in the forest, not the trees of the game. Their number goes by the density.
        span, row = (end - start) % circuit.length, 0
        gap = 1.35 / math.sqrt(density)
        while row * gap < depth - 3:
            for i in range(int(span / gap)):
                wobble = math.sin(12.9898 * i + 78.233 * row) * 43758.5453
                a, b = wobble % 1.0, (wobble * 7.31) % 1.0
                x, y = beside(start + (i + a) * gap, side * (offset + 3 + (row + 0.6 * b) * gap))
                sheet.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{2.6 + 1.2 * b:.1f}" fill="{TREE}" opacity="0.65"/>')
            row += 1
    # Everything up to the walls is mown grass, over what the forest may cover.
    for start, end, side, layers in circuit.ground:
        inner = 0.0
        for kind, width in layers:
            low, high = inner, inner + width
            if kind != 2:
                band(start, end, lambda s: side * (circuit.edge(s, side) + low), lambda s: side * (circuit.edge(s, side) + high),
                     fill=GRAVEL if kind == 3 else ASPHALT)
            inner = high
    for start, end, side, offset, depth, height in circuit.stands:
        band(start, end, lambda s: side * offset, lambda s: side * (offset + depth), fill=STAND, stroke=STAND_EDGE, stroke_width=1)
        for k in (0.33, 0.66):
            band(start, end, lambda s: side * (offset + k * depth), lambda s: side * (offset + k * depth), fill="none", stroke=STAND_EDGE, stroke_width=0.6)
    for side in SIDES:
        whole = [beside(s, side * circuit.half_width(s)) for s in circuit.stations]
        sheet.path(whole, closed=True, fill="none", stroke=INK, stroke_width=1.6)
    # The road covers the inner half of its edge lines.
    band(0.0, circuit.length, lambda s: circuit.half_width(s), lambda s: -circuit.half_width(s), fill=ROAD)
    for start, end, side, width, height, _ in circuit.kerbs:
        count = max(2, round((end - start) / 6))
        for i in range(count):
            a, b = start + (end - start) * i / count, start + (end - start) * (i + 1) / count
            band(a, b, lambda s: side * circuit.half_width(s), lambda s: side * (circuit.half_width(s) + 2.2), fill=KERB if i % 2 == 0 else "#ffffff",
                 stroke=KERB, stroke_width=0.4)
    for side in SIDES:
        # As designed, and `sim/track` makes nearly the same of the file's rows.
        gaps = [(end % circuit.length, start) for start, end, its_side in circuit.gaps if its_side == side] or [(0.0, circuit.length)]
        for start, end in gaps:
            span = (end - start) % circuit.length or circuit.length
            count = math.ceil(span / 4)
            places = [start + span * i / count for i in range(count + 1)]
            sheet.path([beside(s, side * circuit.wall_lines[side].at(s)) for s in places], fill="none", stroke=WALL, stroke_width=1.5)
    n = len(lap.places)
    for i in range(n):
        a, b = place(lap.places[i]), place(lap.places[(i + 1) % n])
        sheet.add(f'<line x1="{a[0]:.1f}" y1="{a[1]:.1f}" x2="{b[0]:.1f}" y2="{b[1]:.1f}" stroke="{speed_colour(lap.speed[i] * KMH)}" stroke-width="5" stroke-linecap="round"/>')

    # The line, the sectors and where the car starts.
    for s, words in [(0.0, "Start and finish")] + [(s, f"Sector {i + 2}") for i, s in enumerate(circuit.sectors)]:
        a, b = beside(s, 11), beside(s, -11)
        sheet.path([a, b], stroke=INK, stroke_width=3.5, fill="none")
        side = RIGHT if s == 0.0 else LEFT
        x, y = beside(s, side * (46 if s == 0.0 else 34))
        sheet.text(x, y, words, 13, INK, "start" if s == 0.0 else "middle", 600, halo=True)
    tip, left, right = beside(95, 0), beside(80, 4), beside(80, -4)
    sheet.path([left, tip, right], fill="none", stroke=INK, stroke_width=2.5)

    for corner in circuit.corners:
        places = [(corner.number, corner.middle)]
        if len(corner.arcs) > 1:
            places = [(corner.number + k, corner.start + share * (corner.end - corner.start)) for k, share in enumerate((0.33, 0.70))]
        for k, (number, s) in enumerate(places):
            x, y = beside(s, corner.side * (21 if corner.radius > 30 else 19))
            sheet.add(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="11" fill="{INK}"/>')
            sheet.text(x, y + 4.5, str(number), 12.5, "#ffffff", "middle", 700)
        s = corner.middle
        far = corner.features.get("label", -corner.side * 78)
        x, y = beside(s, far)
        speed = min(lap.speed[i] for i, t in enumerate(lap.stations) if corner.start <= t <= corner.end) * KMH
        low = min((i for i, t in enumerate(lap.stations) if corner.start <= t <= corner.end), key=lambda i: lap.speed[i])
        sheet.text(x, y - 3, corner.name, 16, INK, "middle", 700, halo=True)
        sheet.text(x, y + 13, f"{speed:.0f} km/h, gear {lap.gear[low]}", 12.5, INK, "middle", 400, halo=True)

    sheet.text(30, 48, title, 30, INK, "start", 700)
    for i, words in enumerate(facts):
        sheet.text(30, 74 + 18 * i, words, 14, INK)
    _map_key(sheet, scale)
    return sheet.render()


def _map_key(sheet, scale):
    x, y = sheet.width - 350, 34
    sheet.add(f'<rect x="{x - 16}" y="{y - 20}" width="346" height="150" rx="6" fill="{PAPER}" opacity="0.92"/>')
    sheet.text(x, y, "Speed on the racing line in km/h", 12.5, INK, "start", 600)
    for i, colour in enumerate(SPEEDS):
        sheet.add(f'<rect x="{x + 42 * i}" y="{y + 8}" width="40" height="10" fill="{colour}"/>')
        sheet.text(x + 42 * i, y + 31, f"{50 + 25 * i}", 11, MUTED)
    entries = [(KERB, "Kerb"), (GRAVEL, "Gravel"), (ASPHALT, "Asphalt run-off"), (WALL, "Wall"), (STAND, "Grandstand"), (FOREST, "Forest")]
    for i, (colour, words) in enumerate(entries):
        a, b = x + 105 * (i % 3), y + 52 + 20 * (i // 3)
        sheet.add(f'<rect x="{a}" y="{b - 9}" width="12" height="10" fill="{colour}" stroke="{MUTED}" stroke-width="0.5"/>')
        sheet.text(a + 17, b, words, 11.5)
    b = y + 108
    sheet.path([(x, b - 4), (x, b), (x + 200 * scale, b), (x + 200 * scale, b - 4)], fill="none", stroke=INK, stroke_width=1.5)
    sheet.text(x + 200 * scale + 6, b + 2, "200 m", 11.5)
    sheet.text(x + 200 * scale - 60, b - 8, "north is up", 11.5, MUTED)


def draw_plots(circuit, lap, title):
    """Speed, gear, curvature, lateral acceleration and height by distance, one below the other."""
    left, width, top = 84, 1440, 86
    line = circuit.line
    stations = lap.stations + [circuit.length]

    def closed(values):
        return values + values[:1]

    curvature = [1000 * line.at(s)[3] for s in lap.stations]
    panels = [
        ("Speed in km/h", 240, closed([v * KMH for v in lap.speed]), 0, 250, 50, "line"),
        ("Gear", 110, closed(lap.gear), 1, 6, 1, "steps"),
        ("Curvature in 1/km, left is up", 150, closed(curvature), -50, 50, 25, "line"),
        ("Lateral acceleration in g", 130, closed(lap.across), -1.5, 1.5, 0.5, "line"),
        ("Height in m", 120, closed([circuit.height(s) for s in lap.stations]), -3, 3, 1, "line"),
    ]
    sheet = Sheet(left + width + 40, top + sum(p[1] + 46 for p in panels) + 30)

    def across(s):
        return left + width * s / circuit.length

    sheet.text(left, 32, title, 20, INK, "start", 700)
    bottom = sheet.height - 40
    for corner in circuit.corners:
        a, b = across(corner.start), across(corner.end)
        sheet.add(f'<rect x="{a:.1f}" y="{top - 6}" width="{b - a:.1f}" height="{bottom - top - 20:.1f}" fill="#f0efec"/>')
        number = f"{corner.number}" if len(corner.arcs) == 1 else f"{corner.number}, {corner.number + 1}"
        sheet.text(0.5 * (a + b), top - 14, number, 12.5, INK, "middle", 600)
    sheet.text(left - 10, top - 14, "Corner", 12, MUTED, "end")
    y = top
    for name, height, values, low, high, step, kind in panels:
        def up(value):
            return y + height * (high - value) / (high - low)

        for k in range(round((high - low) / step) + 1):
            value = low + k * step
            sheet.path([(left, up(value)), (left + width, up(value))], stroke="#b8b7b0" if value == 0 else GRID, stroke_width=1, fill="none")
            sheet.text(left - 10, up(value) + 4, f"{value:g}", 11.5, MUTED, "end")
        for s in circuit.sectors:
            sheet.path([(across(s), y), (across(s), y + height)], stroke=MUTED, stroke_width=1, stroke_dasharray="4 4", fill="none")
        points = []
        for i, (s, value) in enumerate(zip(stations, values)):
            if kind == "steps" and i:
                points.append((across(s), up(values[i - 1])))
            points.append((across(s), up(value)))
        sheet.path(points, fill="none", stroke="#2a78d6", stroke_width=2, stroke_linejoin="round")
        sheet.text(left + 4, y - 8 if y > top else y + 14, name, 12.5, INK, "start", 600, halo=True)
        if name.startswith("Speed"):
            n = len(lap.speed)
            for i in range(n):
                around = [lap.speed[(i + k) % n] for k in range(-24, 25)]
                if lap.speed[i] in (min(around), max(around)) and around.index(lap.speed[i]) == 24:
                    is_low = lap.speed[i] == min(around)
                    sheet.text(across(lap.stations[i]), up(lap.speed[i] * KMH) + (17 if is_low else -7), f"{lap.speed[i] * KMH:.0f}", 11.5, INK, "middle", 400, halo=True)
        y += height + 46
    for s in range(0, int(circuit.length), 500):
        sheet.text(across(s), bottom + 2, f"{s}", 11.5, MUTED, "middle")
    sheet.text(left + width, bottom + 20, "Distance from the start line in m. Dashed lines are sector boundaries.", 12, MUTED, "end")
    return sheet.render()
