"""The Rabenkamm: what its designer decided. The rest of the tool works out everything else from this.

The circuit is fictional. It climbs from a valley over a wooded ridge, falls back down into the valley's lowest place, and
comes home along a hillside. x points east, y north, and the lap runs anticlockwise. Lengths are in m and angles in
degrees here, and the file that comes out has radians. docs/TRACK-2.md says why it is as it is.
"""
from parts import ASPHALT, FAST, FREE, GRASS, GRAVEL, LEFT, MEDIUM, PIT_LANE, RIGHT, SLOW, Corner, Pits, Straight, Targets

NAME = "Rabenkamm"
# The way the start straight runs: east.
HEADING = 0.0


def pit_strips(at):
    """From, to, the nearer and the farther offset, and how far the ground may be above or below the road beside it."""
    return [
        # The way in, on the left in the last part of Kessel, where all cars go out to the right.
        (at.after(14, -60), at.after(14, 60), 8.0, 20.0, 1.0),
        # The lane, the garages, and the paddock behind them, whose west end lies lower.
        (at.after(14, 60), at.before(1, 90), 11.5, 20.0, 0.5),
        (-260.0, 130.0, 21.0, 37.0, 0.5),
        (-260.0, 160.0, 37.0, 65.0, 1.6),
        (-380.0, -260.0, 37.0, 58.0, 4.2),
        # The way out has a lane of its own inside Kapelle, and joins the road on the left where nobody drives.
        (at.before(1, 90), at.after(1, 85), 14.0, 20.0, 1.6),
        (at.after(1, 85), at.after(1, 155), 7.5, 20.0, 1.6),
    ]


# From docs/TRACK-2.md.
TARGETS = Targets(
    turns=LEFT, length=(4400, 4800), corners=(13, 15), width=(13, 15), longest_stretch=(800, 900),
    hairpin_speed=(58, 66), banked={"Kessel": (7, 7), "Absturz": (4, 4)}, height_range=(60, 70), slope=0.10,
    lightness=0.15, crest=1250, dip=1750, ground_slope=0.25,
    pits=Pits(LEFT, pit_strips),
)

HEADER = """\
The Rabenkamm, a fictional circuit in the hills: up over a wooded ridge, a long way down to the valley's lowest place,
and back along a hillside. MADE BY tools/track/track.py FROM tools/track/layouts/rabenkamm.py: change the layout and
run the tool, not this file. Units are m and rad. Distances run along the centreline from the start line,
anticlockwise. `side` is 1 for left and -1 for right. docs/M1B.md describes the format."""
SECTORS = "Sector 1 is the climb over the ridge. Sector 2 is the descent, the valley and the hillside, and 3 the way home."

# Corner(number, name, side, [(radius, angle), ...], [easing curves], bank, width, kerb)
# The bank leans into the turn. The easing curves are longer at the exit, where the throttle opens.
ELEMENTS = [
    Straight(252),
    # Three bends that flow into each other, all uphill. The first is braked for, and the way out of the last one counts.
    Corner(1, "Kapelle", LEFT, [(80, 70)], [45, 50], bank=3, width=14, kerb=MEDIUM),
    Straight(45),
    Corner(2, "Weinberg", RIGHT, [(120, 52)], [45, 45], bank=2, width=13, kerb=FAST),
    Straight(20),
    Corner(3, "Rebstock", LEFT, [(105, 69)], [45, 55], bank=3, width=13, kerb=FAST),
    Straight(122),
    # Over the ridge, where the car gets light.
    Corner(4, "Kamm", RIGHT, [(210, 36)], [60, 60], bank=1.5, width=14, kerb=FAST),
    Straight(105),
    # Behind the crest, and blind: one brakes for it before one sees it.
    Corner(5, "Absturz", LEFT, [(46, 125)], [35, 50], bank=4, width=14, kerb=MEDIUM),
    # The long way down, flat out through a kink.
    Straight(339),
    Corner(6, "Lichtung", LEFT, [(600, 13)], [50, 50], bank=1.5, width=14, kerb=FAST, kerbs="apex"),
    Straight(265),
    # The valley's lowest place, fast, in a dip that presses the car down.
    Corner(7, "Talsohle", RIGHT, [(190, 52)], [70, 70], bank=3, width=15, kerb=FAST),
    # Long enough to get beside another car before the braking.
    Straight(230),
    # The only hairpin, braked for uphill.
    Corner(8, "Schmiede", LEFT, [(24, 149)], [24, 30], bank=2.5, width=15, kerb=SLOW),
    Straight(250),
    # Along the hillside: five bends of all kinds, up over a second hump and down again.
    Corner(9, "Hang", LEFT, [(160, 33)], [40, 40], bank=2, width=13, kerb=FAST),
    Straight(20),
    Corner(10, "Viadukt", RIGHT, [(85, 64)], [40, 40], bank=2, width=13, kerb=MEDIUM),
    Straight(30),
    Corner(11, "Buckel", LEFT, [(70, 89)], [40, 45], bank=2.5, width=13, kerb=MEDIUM),
    Straight(FREE),
    Corner(12, "Wasserfall", RIGHT, [(52, 142)], [35, 45], bank=2.5, width=14, kerb=MEDIUM),
    Straight(FREE),
    Corner(13, "Hohlweg", RIGHT, [(170, 19)], [35, 35], bank=2, width=13, kerb=FAST),
    Straight(71),
    # One long banked bowl, uphill onto the start straight.
    Corner(14, "Kessel", LEFT, [(64, 177)], [50, 90], bank=7, width=14, kerb=MEDIUM),
    Straight(478),
]
CORNER_COUNT = 14

# Where the car begins: on the start straight, far enough before the line that the first lap is as quick as the next ones.
START = -250.0
# On the racing line, which is outside before Kapelle.
POLE = RIGHT


def sectors(at):
    return [at.after(5, 60), at.after(10, 12)]


def heights(at):
    """The height of the centreline. A closed cubic spline runs through these."""
    return [
        (0.0, 0.0),
        (at.before(1, 100), 1.0),
        (at.middle(1), 5.5),
        (at.middle(2), 19.0),
        (at.middle(3), 32.0),
        (at.middle(4, -40), 44.0),
        (at.before(5, 20), 42.0),
        (at.middle(5), 35.0),
        (at.before(6), 7.0),
        (at.before(7, 60), -19.0),
        (at.middle(7), -18.0),
        (at.before(8, 40), -9.0),
        (at.middle(8), -3.5),
        (at.middle(9), 3.0),
        (at.middle(10), 11.5),
        (at.middle(11), 18.0),
        (at.middle(12), 8.0),
        (at.before(13, 40), -8.0),
        (at.middle(13), -11.0),
        (at.middle(14, -45), -11.5),
        (at.after(14, 0), -2.6),
        (at.after(14, 110), -0.5),
    ]


# Each track has bumps of its own.
PATTERN = 2


def bumps(at):
    """How strong the asphalt's bumps are: a mountain road after many winters.
    0 is as smooth as glass, and 1 a very good public road. It goes over smoothly from one place to the next."""
    return [
        (at.before(1, 60), 0.35), (at.after(2), 0.35),
        (at.middle(3), 0.50),
        # Less where the car gets light, and in the blind braking behind it.
        (at.before(4, -20), 0.25), (at.after(4, 10), 0.25),
        (at.before(5, 45), 0.45), (at.after(5), 0.45),
        (at.after(5, 100), 0.40), (at.after(6, 60), 0.40),
        # The valley, where the water stands, and the hardest braking.
        (at.before(7, -20), 0.75), (at.after(7, 20), 0.75),
        (at.before(8, 130), 1.0), (at.before(8, 5), 1.0),
        (at.after(8), 0.55), (at.after(9, -30), 0.55),
        # A newer bridge.
        (at.before(10, -20), 0.15), (at.after(10), 0.15),
        (at.middle(11), 0.65), (at.after(12, 20), 0.65),
        (at.before(13, 20), 0.80), (at.after(13, 10), 0.80),
        (at.before(14, -60), 0.40), (at.after(14, 40), 0.40),
    ]


def ground(at):
    """Rows of from, to, side and layers. Asphalt first, for a car that slides wide, and gravel for one that can't stop."""
    return [
        # Where the pit lane may be one day. Until then it is only for the picture.
        (at.after(14, 60), at.before(1, 90), LEFT, PIT_LANE),
        (at.before(1, 60), at.after(1, 35), RIGHT, [(ASPHALT, 32.0), (GRAVEL, 15.0)]),
        (at.before(2, -10), at.after(2, -5), LEFT, [(ASPHALT, 6.0), (GRAVEL, 14.0)]),
        (at.before(3, -10), at.after(3, 50), RIGHT, [(ASPHALT, 10.0), (GRAVEL, 21.0)]),
        (at.before(4, -20), at.after(4, 50), LEFT, [(ASPHALT, 10.0), (GRAVEL, 20.0)]),
        (at.before(5, 25), at.after(5, 45), RIGHT, [(ASPHALT, 16.0), (GRAVEL, 22.0)]),
        (at.before(7, 10), at.after(7, 38), LEFT, [(ASPHALT, 54.0), (GRAVEL, 7.0)]),
        (at.after(7, 38), at.after(7, 95), LEFT, [(ASPHALT, 32.0), (GRAVEL, 12.0)]),
        (at.after(7, 95), at.after(7, 130), LEFT, [(ASPHALT, 18.0), (GRAVEL, 14.0)]),
        (at.before(8, 85), at.after(8, 25), RIGHT, [(ASPHALT, 20.0), (GRAVEL, 26.0)]),
        (at.before(9, -10), at.after(9, 5), RIGHT, [(ASPHALT, 6.0), (GRAVEL, 15.0)]),
        (at.before(10, -15), at.after(10, 18), LEFT, [(ASPHALT, 6.0), (GRAVEL, 17.0)]),
        (at.before(11, -10), at.after(11, 35), RIGHT, [(ASPHALT, 6.0), (GRAVEL, 19.0)]),
        (at.before(12, -5), at.after(12, 25), LEFT, [(ASPHALT, 8.0), (GRAVEL, 23.0)]),
        (at.before(13, -5), at.after(13, 15), LEFT, [(ASPHALT, 6.0), (GRAVEL, 20.0)]),
        (at.before(14, 35), at.after(14, 45), RIGHT, [(ASPHALT, 16.0), (GRAVEL, 26.0)]),
    ]


def walls(at):
    """For each side, the wall's offset from the centreline, straight between the places."""
    return {
        LEFT: [
            (0.0, 11.5), (at.before(1, 90), 11.5), (at.before(1, 20), 17.0), (at.after(1, 0), 17.0),
            (at.before(2, -10), 29.0), (at.after(2, 0), 29.0), (at.before(3, -30), 17.0), (at.after(3, 0), 17.0),
            (at.before(4, 40), 17.0), (at.before(4, -20), 39.0), (at.after(4, 55), 39.0), (at.before(5, -10), 17.0),
            (at.after(5, 0), 17.0), (at.after(5, 60), 14.0), (at.before(6, 20), 16.0), (at.after(6, 20), 16.0),
            (at.before(7, 130), 16.0), (at.before(7, 10), 71.5), (at.after(7, 35), 71.5), (at.after(7, 70), 63.0), (at.after(7, 130), 42.0), (at.before(8, 0), 17.0),
            (at.after(9, 0), 17.0), (at.before(10, -15), 32.0), (at.after(10, 20), 32.0), (at.before(11, -20), 17.0),
            (at.after(11, 0), 17.0), (at.before(12, 60), 17.0), (at.before(12, -5), 40.0), (at.after(12, 30), 40.0),
            (at.after(12, 90), 14.0), (at.before(13, 35), 14.0), (at.before(13, -5), 35.0), (at.after(13, 20), 35.0),
            (at.before(14, -10), 17.0), (at.after(14, 0), 17.0), (at.after(14, 60), 11.5),
        ],
        RIGHT: [
            (0.0, 14.0), (at.before(1, 130), 14.0), (at.before(1, 60), 57.0), (at.after(1, 40), 57.0),
            (at.before(2, -45), 18.0), (at.after(2, -5), 18.0), (at.before(3, -10), 40.0), (at.after(3, 55), 40.0),
            (at.before(4, 0), 18.0), (at.after(4, 0), 18.0), (at.before(5, 25), 47.0), (at.after(5, 50), 47.0),
            (at.after(5, 130), 14.0), (at.before(6), 16.0), (at.before(7, 80), 16.0), (at.after(7, -10), 16.0),
            (at.before(8, 85), 55.5), (at.after(8, 30), 55.5), (at.after(8, 100), 14.0), (at.before(9, 40), 14.0),
            (at.before(9, -10), 29.5), (at.after(9, 5), 29.5), (at.before(10, -25), 17.0), (at.after(10, -10), 17.0),
            (at.before(11, -10), 33.5), (at.after(11, 40), 33.5), (at.before(12, 15), 17.0), (at.after(12, 0), 17.0),
            (at.after(13, 0), 17.0), (at.before(14, 35), 51.0), (at.after(14, 50), 51.0), (at.after(14, 130), 14.0),
        ],
    }


NOSES = []


def stands(at):
    """Rows of from, to, side, offset, depth and height."""
    return [
        # They lean with the road, so they are where it is nearly level: the main one, and those at the two lowest places.
        (at.after(14, 150), at.before(1, 140), RIGHT, 21.0, 16.0, 11.0),
        (at.before(7, 20), at.middle(7, 20), RIGHT, 22.0, 12.0, 8.0),
        (at.before(13, -5), at.after(13, 15), LEFT, 38.0, 14.0, 9.0),
    ]


def trees(at):
    """Rows of from, to, side, offset, depth and trees for each square metre."""
    thick, thin = 0.020, 0.010
    return [
        # On the ridge, on both sides, and behind Absturz.
        (at.after(3, 70), at.after(5, 60), RIGHT, 52.0, 55.0, thick),
        (at.before(4, 40), at.after(4, 55), LEFT, 44.0, 45.0, thick),
        # An aisle down from the ridge. It opens at Lichtung.
        (at.after(5, 140), at.before(6, 40), RIGHT, 22.0, 60.0, thick),
        (at.after(5, 110), at.before(6, 40), LEFT, 22.0, 50.0, thick),
        # The valley, and round the hairpin.
        (at.before(7, 60), at.before(7, 30), RIGHT, 22.0, 60.0, thin),
        (at.middle(7, 25), at.after(7, -45), RIGHT, 22.0, 60.0, thin),
        (at.before(8, 60), at.after(8, 30), RIGHT, 61.0, 40.0, thick),
        # The hillside, above the road and below it.
        (at.after(8, 100), at.after(9, 0), RIGHT, 34.0, 45.0, thick),
        (at.after(9, 10), at.after(10, 20), LEFT, 37.0, 40.0, thin),
        (at.before(11, 0), at.after(11, 40), RIGHT, 38.0, 45.0, thick),
        (at.before(12, 10), at.after(12, 30), LEFT, 45.0, 35.0, thin),
    ]


def pools(at):
    """Rows of the middle's distance and offset to the left, length, width, and depth in mm when it rains. Water stands where
    the banking changes sides, and in dips. Only those of 1.2 mm are on the usual line."""
    return [
        (at.after(1, 30), 2, 16, 3, 1.5),
        (at.after(3, 90), 0.5, 16, 3, 2),
        (at.after(4, 9), 0, 18, 3, 2),
        (at.after(6, 45), -1.5, 16, 3, 1.5),
        (at.after(6, 257), 4, 16, 2.5, 1.2),
        (at.after(7, 45), -2.5, 18, 3.5, 2.5),
        (at.after(9, 10), -1.5, 16, 3, 1.5),
        (at.after(10, 12), 0, 14, 2.5, 1.2),
        (at.after(11, 51), -3, 16, 3, 2),
        (at.after(13, 13), -1, 18, 3, 2),
        (at.after(14, 428), 3.5, 22, 3.5, 2.5),
    ]
