"""The Falkenbruchring: what its designer decided. The rest of the tool works out everything else from this.

The circuit is fictional. It lies in a flat forest: a fast part through the trees out to a hairpin at the far end in the
east, a slow part back, and a stadium in the south-west. x points east, y north, and the lap runs clockwise. Lengths are
in m and angles in degrees here, and the file that comes out has radians.
"""
from parts import ASPHALT, FAST, FREE, GRASS, GRAVEL, LEFT, MEDIUM, PIT_LANE, RIGHT, SLOW, Corner, Straight, Targets

NAME = "Falkenbruchring"
# The way the start straight runs: north.
HEADING = 90.0

# From docs/TRACK.md.
TARGETS = Targets(
    turns=RIGHT, length=(4000, 4600), corners=(14, 17), width=(12, 15), longest_stretch=(900, 1300),
    hairpin_speed=(55, 65), banked={"Schüssel": (5, 7)}, height_range=(0, 5.0), slope=0.025, lightness=0.10,
    crest=None, dip=None, ground_slope=None,
)

# Comments in the track's file. They stay as they are, also where a name in them is old: recordings and servers know a
# track by its whole text.
HEADER = """\
The Falkenbruchring, a fictional circuit in a flat forest: a long flat-out stretch out to a hairpin, a slow way back
and a stadium. MADE BY tools/track/track.py FROM tools/track/layout.py: change the layout and run the tool, not this
file. Units are m and rad. Distances run along the centreline from the start line, clockwise. `side` is 1 for left
and -1 for right. docs/M1B.md describes the format."""
SECTORS = "Sector 1 is the fast part, up to the braking for Köhlerkehre. Sector 2 is the slow part, and 3 the stadium."

# Corner(number, name, side, [(radius, angle), ...], [easing curves], bank, width, kerb)
# The bank leans into the turn. The easing curves are longer at the exit, where the throttle opens.
ELEMENTS = [
    Straight(240),
    # Flat out in fifth up to here. A lift or a dab of the brakes, and trust in the outside kerb.
    Corner(1, "Sägewerk", RIGHT, [(185, 60)], [55, 65], bank=2.5, width=15, kerb=FAST),
    Straight(165),
    # Left and right as a pair: who is greedy in the first is late on the throttle in the second.
    Corner(2, "Weiher", LEFT, [(80, 48)], [40, 40], bank=2, width=13, kerb=MEDIUM),
    Straight(25),
    # The most important exit of the lap, since the long flat-out stretch follows.
    Corner(3, "Försterei", RIGHT, [(56, 106)], [35, 60], bank=2.5, width=13, kerb=MEDIUM),
    # The aisle through the forest, flat out with two bends that hide the hairpin.
    Straight(230),
    Corner(4, "Schneise", RIGHT, [(800, 12)], [50, 50], bank=1, width=14, kerb=FAST, kerbs="apex"),
    Straight(60),
    Corner(5, "Hochsitz", LEFT, [(700, 30)], [60, 60], bank=1.5, width=14, kerb=FAST, kerbs="apex", label=78),
    Straight(220),
    # The hardest braking, from top speed down to second gear. It is wide, to leave room for two cars and two lines.
    Corner(6, "Köhlerkehre", RIGHT, [(22, 160)], [20, 28], bank=1.5, width=15, kerb=SLOW),
    Straight(265),
    # A fast kink, almost flat, that points the car at the next braking.
    Corner(7, "Wildwechsel", RIGHT, [(130, 38)], [40, 40], bank=2, width=13, kerb=FAST),
    Straight(115),
    # One long left that tightens: the brakes come off slowly, all the way from fourth to second gear.
    Corner(8, "Dachsbau", LEFT, [(85, 48), (34, 86)], [35, 30, 28], bank=1.5, width=13, kerb=SLOW),
    Straight(60),
    Corner(10, "Holzplatz", RIGHT, [(52, 100)], [28, 40], bank=2, width=13, kerb=MEDIUM),
    Straight(FREE),
    # Flat out on the right line, with the grandstands ahead.
    Corner(11, "Steinbruch", LEFT, [(105, 36)], [35, 35], bank=2, width=13, kerb=FAST),
    Straight(110),
    # Into the stadium: long, medium fast, and blind until the grandstands open up.
    Corner(12, "Stadiontor", RIGHT, [(95, 112)], [40, 45], bank=3, width=14, kerb=MEDIUM),
    Straight(90),
    # The banked bowl. It holds a car that brakes late and deep.
    Corner(13, "Schüssel", LEFT, [(42, 150)], [35, 40], bank=6, width=14, kerb=SLOW),
    Straight(115),
    # The last two rights are one line for a good driver: out of the first, wait, and then flat onto the start straight.
    Corner(14, "Kanzel", RIGHT, [(62, 85)], [35, 30], bank=2.5, width=13, kerb=MEDIUM),
    Straight(20),
    Corner(15, "Heimkehr", RIGHT, [(56, 85)], [25, 50], bank=2.5, width=14, kerb=MEDIUM),
    Straight(FREE),
]
# "Dachsbau" counts as two corners, 8 and 9, since it is two arcs.
CORNER_COUNT = 15


# Where the car begins: far enough before the line that the first lap is as quick as the next ones, on the straight
# before the last corner. Then the second and third sector. The first sector is the fast part, up to the braking for the
# hairpin. The second is the slow part, and the third is the stadium. Each boundary is on a straight at a steady
# throttle, where a car crosses it at much the same speed each lap.
START = -250.0


def sectors(at):
    return [at.after(5, 30), at.after(10, 60)]


def heights(at):
    """The height of the centreline. A closed cubic spline runs through these. The stadium lies in a shallow bowl."""
    return [
        (0.0, 0.0),
        (at.before(1, 20), 0.6),
        (at.after(1, 60), 1.8),
        (at.middle(3), 2.4),
        (at.middle(4), 1.0),
        (at.middle(5), -0.8),
        (at.after(5, 100), -1.0),
        (at.middle(6), 0.0),
        (at.middle(7), 0.8),
        (at.middle(8), -0.4),
        (at.middle(10), -1.2),
        (at.middle(11), -0.7),
        (at.middle(12), -1.6),
        (at.middle(13), -2.2),
        (at.middle(14), -1.5),
        (at.after(15), -0.6),
    ]


# Each track has bumps of its own.
PATTERN = 1


def bumps(at):
    """How strong the asphalt's bumps are: new asphalt in the stadium and at the start, and an old road in the forest.
    0 is as smooth as glass, and 1 a very good public road. It goes over smoothly from one place to the next."""
    return [
        (at.before(1, 60), 0.15), (at.after(1, 40), 0.20),
        (at.before(2), 0.30), (at.after(3, 20), 0.30),
        # The roots of the trees have lifted the road, most of all where the braking for the hairpin begins.
        (at.before(4, 40), 0.60), (at.after(5, 60), 0.60),
        (at.before(6, 130), 0.85), (at.before(6, 10), 0.85),
        (at.after(6), 0.40), (at.after(7, 20), 0.40),
        (at.before(8, 20), 0.50), (at.after(10, 40), 0.50),
        # Where the quarry's lorries drove.
        (at.before(11, 20), 0.70), (at.after(11, 10), 0.70),
        (at.before(12), 0.20), (at.after(15, 100), 0.15),
    ]


def ground(at):
    """Rows of from, to, side and layers."""
    return [
        # The pit lane, behind its wall on the inside of the start straight. It is only for the picture.
        (at.after(15, 60), at.before(1, 70), RIGHT, PIT_LANE),
        # Sägewerk: a fast exit, so asphalt to save a car that slides wide, then gravel for one that spun.
        (at.before(1, -40), at.after(1, 60), LEFT, [(ASPHALT, 5.0), (GRAVEL, 22.0)]),
        (at.before(2, 50), at.after(2, 10), RIGHT, [(ASPHALT, 10.0), (GRAVEL, 33.0)]),
        (at.before(3, -20), at.after(3, 50), LEFT, [(ASPHALT, 4.0), (GRAVEL, 14.0)]),
        # The hairpin: straight on there is asphalt to slow down and turn round, with gravel behind it.
        (at.before(6, 90), at.middle(6, 12), LEFT, [(ASPHALT, 20.0), (GRAVEL, 36.0)]),
        (at.middle(6, 12), at.after(6, 5), LEFT, [(ASPHALT, 16.0), (GRAVEL, 28.0)]),
        (at.after(6, 5), at.after(6, 40), LEFT, [(ASPHALT, 10.0), (GRAVEL, 18.0)]),
        (at.before(7, -30), at.after(7, 45), LEFT, [(GRASS, 2.0), (GRAVEL, 16.0)]),
        (at.before(8, 30), at.after(8, -20), RIGHT, [(ASPHALT, 3.0), (GRAVEL, 18.0)]),
        (at.before(10, -10), at.after(10, 30), LEFT, [(GRASS, 1.5), (GRAVEL, 12.0)]),
        (at.before(11, 0), at.after(11, 40), RIGHT, [(GRASS, 2.0), (GRAVEL, 14.0)]),
        (at.before(12, -10), at.after(12, 15), LEFT, [(ASPHALT, 4.0), (GRAVEL, 18.0)]),
        (at.before(13, 10), at.after(13, 10), RIGHT, [(ASPHALT, 10.0)]),
        (at.before(14, 0), at.after(14, 5), LEFT, [(GRASS, 1.5), (GRAVEL, 12.0)]),
        (at.after(14, 5), at.after(15, 40), LEFT, [(ASPHALT, 8.0)]),
    ]


def walls(at):
    """For each side, the wall's offset from the centreline, straight between the places."""
    return {
        LEFT: [
            (0.0, 13.0), (at.before(1, 70), 13.0), (at.before(1, -40), 40.0), (at.after(1, 40), 40.0),
            (at.before(2, 20), 16.0), (at.after(2, -10), 16.0), (at.before(3, -30), 30.0), (at.after(3, 20), 30.0),
            (at.after(3, 160), 14.0), (at.before(6, 190), 14.0), (at.before(6, 90), 68.0), (at.middle(6, 14), 68.0), (at.after(6, 30), 46.0),
            (at.after(6, 110), 14.0), (at.before(7, 30), 14.0), (at.before(7, -40), 30.0), (at.after(7, 30), 30.0),
            (at.before(8, 20), 16.0), (at.after(8), 16.0), (at.before(10, -20), 24.0), (at.after(10, 10), 24.0),
            (at.after(10, 100), 14.0), (at.before(12, 50), 14.0), (at.before(12, -8), 34.0), (at.after(12, 0), 34.0),
            (at.before(13, -5), 16.0), (at.after(13, 5), 16.0), (at.before(14, -25), 24.0), (at.after(14, 15), 22.0),
            (at.after(15, 0), 22.0), (at.after(15, 80), 13.0),
        ],
        RIGHT: [
            (0.0, 10.5), (at.before(1, 70), 10.5), (at.before(1, 0), 16.0), (at.before(2, 160), 16.0),
            (at.before(2, 60), 56.0), (at.after(2, 10), 56.0), (at.before(3, -50), 18.0), (at.after(3, 20), 14.0), (at.before(6, 90), 14.0),
            (at.before(6, 20), 25.0), (at.after(6, 20), 25.0), (at.after(6, 90), 14.0), (at.before(8, 90), 14.0),
            (at.before(8, 20), 32.0), (at.after(8, -20), 32.0), (at.before(10, -5), 16.0), (at.before(11, 40), 16.0),
            (at.before(11, 10), 26.0), (at.after(11, 20), 26.0), (at.before(12, 0), 16.0), (at.after(12, 20), 16.0),
            (at.before(13, 0), 24.0), (at.after(13, 0), 24.0), (at.after(13, 50), 16.0), (at.after(15, 0), 16.0),
            (at.after(15, 60), 10.5),
        ],
    }


# Inside this corner, the walls of both legs nearly meet in a point, and one with this offset joins their ends.
NOSES = [(6, RIGHT, 18.5)]


def stands(at):
    """Rows of from, to, side, offset, depth and height."""
    return [
        # The main grandstand, and the pit building across from it.
        (at.after(15, 100), at.before(1, 90), LEFT, 17.0, 18.0, 12.0),
        (at.after(15, 110), at.before(1, 130), RIGHT, 22.0, 12.0, 7.0),
        # Round the stadium.
        (at.before(12, 0), at.after(12, 10), LEFT, 40.0, 20.0, 12.0),
        (at.before(13, 0), at.after(13, 0), RIGHT, 29.0, 18.0, 11.0),
        (at.before(14, -10), at.after(15, 20), LEFT, 28.0, 20.0, 12.0),
        (at.after(13, 50), at.before(14, 5), RIGHT, 21.0, 14.0, 9.0),
        # One at the end of the long stretch, where the overtaking is.
        (at.before(6, 200), at.before(6, 90), RIGHT, 30.0, 10.0, 6.0),
    ]


def trees(at):
    """Rows of from, to, side, offset, depth and trees for each square metre."""
    thick, thin = 0.020, 0.010
    return [
        (at.before(1, 0), at.before(2, 15), LEFT, 50.0, 50.0, thick),
        (at.before(3, -30), at.before(6, 195), LEFT, 38.0, 50.0, thick),
        (at.after(3, 60), at.after(4, 40), RIGHT, 22.0, 110.0, thick),
        (at.after(4, 40), at.before(6, 330), RIGHT, 22.0, 40.0, thick),
        (at.before(6, 60), at.after(6, 60), LEFT, 76.0, 40.0, thick),
        (at.after(6, 80), at.before(8, 0), LEFT, 38.0, 40.0, thick),
        (at.before(10, -20), at.before(12, 50), LEFT, 32.0, 40.0, thick),
        (at.before(1, -60), at.before(2, 170), RIGHT, 24.0, 70.0, thin),
        (at.after(10, 40), at.before(12, 60), RIGHT, 32.0, 40.0, thin),
    ]


def pools(at):
    """Rows of the middle's distance and offset to the left, length, width, and depth in mm when it rains. Water stands where
    the banking changes sides, and in dips. Only those of 1.2 mm are on the usual line."""
    return [
        (at.after(1, 45), 1.5, 16, 3, 2),
        (at.after(2, 7), -2.5, 18, 3, 2.5),
        (at.after(4, 25), -1, 14, 2.5, 1.2),
        (at.after(5, 45), -1.5, 20, 3.5, 2.5),
        (at.after(7, 64), 1, 16, 3, 2),
        (at.after(8, 25), 1, 16, 3, 2),
        (at.after(10, 46), 0.5, 18, 3, 2.5),
        (at.after(11, 45), -2, 16, 3, 2),
        (at.after(12, 21), -2, 14, 2.5, 1.2),
        (at.middle(13, -24), 6.3, 24, 1.4, 3),
        (at.after(13, 83), -2.8, 16, 3, 2),
    ]
