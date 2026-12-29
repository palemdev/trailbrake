"""The Möwenkai: what its designer decided. The rest of the tool works out everything else from this.

A fictional street circuit: along a harbour quay, up into an old town, and back down past the shipyard, between walls all the
way. x points east, y north, and the lap runs clockwise. Lengths are in m and angles in degrees here, and the file that comes
out has radians. docs/TRACK-3.md says why it is as it is.
"""
from parts import ASPHALT, FAST, FREE, LEFT, MEDIUM, RIGHT, SLOW, Corner, Pits, Straight, Targets

NAME = "Möwenkai"
# The way the start straight runs: west.
HEADING = 180.0


def pit_strips(at):
    """From, to, the nearer and the farther offset, and how far the ground may be above or below the road beside it."""
    return [
        # The lane begins where Promenade is over, and ends before the braking for Zollhaus is.
        (-415.0, 110.0, 9.0, 54.0, 1.6),
    ]


# From docs/TRACK-3.md.
TARGETS = Targets(
    turns=RIGHT, length=(3100, 3700), corners=(13, 17), width=(11, 13), longest_stretch=(500, 900),
    hairpin_speed=(40, 60), banked={}, height_range=(14, 24), slope=0.08,
    lightness=0.15, crest=600, dip=800, ground_slope=None,
    pits=Pits(RIGHT, pit_strips),
    # The owner decided the roadster's on 2026-12-27, for street circuits only. The GT3 car keeps to the limit of all tracks, and
    # the touring car gets its own in the same way: 125.58 km/h is its worst on the Falkenbruchring.
    impact={"roadster": 90.0, "gt3": 167.5, "touring": 125.6},
    # Zollhaus and Speicher have 55 as one turns into them, and all three cars drive them cleanly. With half of its easing curve
    # Zollhaus would have 102.
    jerk=60.0,
    # A step of 3 m would stand on the road, where the wall is only 0.6 m behind the kerb.
    wall_step=0.4,
    # Closer together, since a curve through points 5 m apart misses the tightest corners by 19 mm.
    spacing=3.0,
    # Kornmarkt is slower than any corner of the other tracks.
    lowest_gear=1,
    is_paved=True,
)

HEADER = """\
The Möwenkai, a fictional street circuit: along a harbour quay, up into an old town, and back down past the shipyard,
between walls all the way. MADE BY tools/track/track.py FROM tools/track/layouts/moewenkai.py: change the layout and
run the tool, not this file. Units are m and rad. Distances run along the centreline from the start line, clockwise.
`side` is 1 for left and -1 for right. docs/M1B.md describes the format."""
SECTORS = "Sector 1 is the quay, the climb and the cathedral. Sector 2 is the old town and the way down, and 3 the harbour."

# Corner(number, name, side, [(radius, angle), ...], [easing curves], bank, width, kerb)
# The bank leans into the turn. The easing curves are longer at the exit, where the throttle opens.
ELEMENTS = [
    Straight(170),
    Corner(1, "Zollhaus", RIGHT, [(18, 90)], [12, 16], bank=1, width=13, kerb=SLOW),
    Straight(FREE),
    Corner(2, "Burgberg", LEFT, [(115, 45)], [38, 38], bank=2, width=12, kerb=FAST),
    Straight(85),
    Corner(3, "Rosentor", RIGHT, [(24, 90)], [14, 18], bank=1, width=11, kerb=SLOW),
    Straight(60),
    Corner(4, "Domplatz", RIGHT, [(65, 58)], [22, 22], bank=1.5, width=11, kerb=MEDIUM),
    Straight(95),
    Corner(5, "Lange Gasse", LEFT, [(170, 21)], [25, 25], bank=1, width=11, kerb=MEDIUM, kerbs="apex"),
    Straight(195),
    Corner(6, "Kornmarkt", RIGHT, [(14, 163)], [12, 16], bank=1, width=13, kerb=SLOW),
    Straight(195),
    Corner(7, "Apotheke", LEFT, [(22, 110)], [13, 15], bank=1, width=11, kerb=SLOW),
    Straight(45),
    Corner(8, "Werfttor", LEFT, [(45, 45)], [16, 20], bank=1, width=11, kerb=SLOW),
    Straight(360),
    Corner(9, "Speicher", RIGHT, [(19, 85)], [12, 15], bank=1, width=12, kerb=SLOW),
    Straight(75),
    Corner(10, "Trockendock", LEFT, [(48, 50)], [18, 14], bank=1, width=12, kerb=MEDIUM),
    Straight(15),
    Corner(11, "Fischmarkt", RIGHT, [(48, 50)], [14, 18], bank=1, width=12, kerb=MEDIUM),
    Straight(55),
    Corner(12, "Slip", LEFT, [(26, 85)], [13, 15], bank=1, width=12, kerb=SLOW),
    Straight(70),
    Corner(13, "Leuchtturm", RIGHT, [(24, 132)], [16, 24], bank=1.5, width=13, kerb=SLOW),
    Straight(235),
    Corner(14, "Promenade", RIGHT, [(92, 48)], [30, 36], bank=2, width=13, kerb=FAST),
    Straight(FREE),
]
CORNER_COUNT = 14
START = -250.0


def sectors(at):
    return [at.after(4, 40), at.after(8, 60)]


def heights(at):
    """The height of the centreline above the water. A closed cubic spline runs through these."""
    return [
        (0.0, 1.5),
        # Without this one, the curve would dip before the climb.
        (85.0, 1.5),
        (at.before(1, 30), 1.5),
        (at.after(1, 10), 2.5),
        (at.before(2, 30), 15.5),
        (at.after(3, 0), 19.5),
        (at.after(4, 60), 20.5),
        (at.before(6, 60), 19.5),
        (at.after(6, 10), 16.5),
        (at.before(7, 20), 6.0),
        (at.after(8, 20), 2.8),
        (at.after(8, 200), 2.0),
        (at.middle(9), 2.0),
        (at.middle(11), 1.8),
        (at.middle(13), 1.5),
    ]


# Corner: how much further out than along the street the wall is, on the side where a car goes straight on.
POCKETS = {1: 22.0, 2: 3.0, 3: 6.0, 6: 8.0, 7: 9.0, 9: 15.0, 13: 5.0, 14: 3.0}
# Behind the kerb there is a gutter, and then the wall.
GUTTER = 0.6


def beside(corner):
    """From the centreline to the wall along the street."""
    return 0.5 * corner.features["width"] + corner.features["kerb"][0] + GUTTER


def pocket(corner):
    """Where its wall begins to stand back, where it is all the way back, where it begins to come closer, and where it is
    close again. It moves by 1 m in about 1.1 m."""
    extra = POCKETS[corner.number]
    return corner.start - 6 - 1.1 * extra, corner.start - 5, corner.end - 3, corner.end + 1.1 * extra


# Each track has bumps of its own.
PATTERN = 3


def bumps(at):
    """How strong the asphalt's bumps are: a smooth quay, and a rough old town. Less where it is fast between walls.
    0 is as smooth as glass, and 1 a very good public road. It goes over smoothly from one place to the next."""
    return [
        (at.before(1, 150), 0.25),
        (at.before(1, 75), 0.75), (at.before(1, 5), 0.75),
        (at.after(1, 60), 0.45), (at.before(2, 80), 0.45),
        (at.before(2), 0.30), (at.after(2, 10), 0.30),
        (at.before(3, 20), 0.70), (at.after(4, 10), 0.70),
        # The old town's lanes.
        (at.before(5, 10), 0.85), (at.after(5, 60), 0.85),
        (at.before(6, 100), 1.0), (at.before(6, 5), 1.0),
        (at.after(6, 60), 0.85), (at.before(7, 120), 0.85),
        (at.before(7, 20), 0.60), (at.after(8, 20), 0.60),
        # The shipyard and the slip.
        (at.after(8, 120), 0.50), (at.after(11), 0.50),
        (at.before(12, -10), 0.70), (at.after(12, 10), 0.70),
        (at.before(13, -10), 0.40), (at.after(13, 20), 0.40),
        (at.after(13, 140), 0.25),
    ]


def ground(at):
    """Asphalt from the road to the walls, and on behind them, where houses will stand. The widths count from the asphalt's edge
    or from the kerb, so a kerb pushes the end out further."""
    rows = []
    for side in (LEFT, RIGHT):
        along = 3.0
        back = [(*pocket(corner)[::3], POCKETS[corner.number]) for corner in at.line.corners if corner.number in POCKETS and side == -corner.side]
        # The last one goes on over the start line to the first.
        for (first, last, extra), (following, *_) in zip(back, back[1:] + back[:1]):
            rows += [(first, last, side, [(ASPHALT, extra + along)]), (last, following, side, [(ASPHALT, along)])]
    return rows


def walls(at):
    """For each side, the wall's offset from the centreline, straight between the places."""
    result = {}
    for side in (LEFT, RIGHT):
        rows = []
        for corner in at.line.corners:
            near = beside(corner)
            if corner.number in POCKETS and side == -corner.side:
                far = near + POCKETS[corner.number]
                rows += zip(pocket(corner), (near, far, far, near))
            else:
                rows += [(corner.start - 4, near), (corner.end + 4, near)]
        kept = [(0.0, rows[0][1])]
        for s, offset in rows:
            # Two corners that follow each other closely share a wall.
            if s > kept[-1][0] + 1.5:
                kept.append((s, offset))
        result[side] = kept
    return result


NOSES = []


def stands(at):
    """Rows of from, to, side, offset, depth and height. On the quay, across from the room for pits."""
    return [(at.after(14, 60), at.after(14, 200), LEFT, 14.0, 12.0, 8.0)]


def trees(at):
    return []


def pools(at):
    """Rows of the middle's distance and offset to the left, length, width, and depth in mm when it rains. Water stands where
    the banking changes sides, and in dips. Only those of 1.2 mm are on the usual line."""
    return [
        (at.after(14, 546), -4, 24, 2.5, 2.5),
        (at.after(1, 46), 0, 16, 3, 2),
        (at.after(2, 47), -1, 16, 3, 2),
        (at.after(4, 59), -1, 18, 3, 2.5),
        (at.after(5, 46), 0.5, 14, 2.5, 1.2),
        (at.after(6, 45), 0, 14, 3, 1.5),
        (at.after(8, 45), 1.5, 16, 3, 2),
        (at.after(8, 263), -4, 24, 2.5, 2.5),
        (at.after(9, 40), -1, 16, 3, 2),
        (at.after(10, 8), -3.5, 14, 2.5, 2),
        (at.after(11, 25), 1.8, 14, 2.5, 2),
        (at.after(12, 29), -0.5, 12, 2.5, 1.2),
    ]
