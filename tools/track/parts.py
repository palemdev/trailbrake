"""What the layouts of all tracks are made of, and what a layout says about itself."""
from geometry import FREE, LEFT, RIGHT, Corner, Straight

# How a kerb is built, by how fast the corner is: width and height. Fast ones are flat and wide, so that a car stays
# calm on them. Slow ones are higher, so that cutting costs something.
FAST, MEDIUM, SLOW = (1.5, 0.025), (1.2, 0.035), (1.0, 0.050)
# Ribs that rattle: how high they are from valley to top, and how far apart. The kerb's height is half way up.
RIBS, SMOOTH = (0.008, 0.45), (0.0, 0.0)

# From the edge of the asphalt or kerb outwards: kinds and widths. Grass follows by itself.
ASPHALT, GRASS, GRAVEL = 0, 2, 3
# The only run-off that goes on behind a wall.
PIT_LANE = [(GRASS, 3.5), (ASPHALT, 9.0)]
WALL_HEIGHT = 1.0

# The most speed across a wall in km/h with which each car hits it that goes straight on. A tyre barrier takes 60. No
# run-off of a sensible size keeps the GT3 car to that, so it gets what it does at the worst place of the Falkenbruchring,
# which has been driven and accepted: 167.41, into Köhlerkehre from 250 km/h. Don't raise it for another track. Only a
# street circuit, which has no room, may have a limit of its own, and the owner decides which.
IMPACT = {"roadster": 60.0, "gt3": 167.5}


def ribs(kerb, place):
    """On every exit, and at the apex of medium corners, where one may lean on the kerb. Fast corners would lift the
    light inner wheel, slow ones are high enough already, and at the entries one brakes."""
    return RIBS if place == "exit" or (place == "apex" and kerb == MEDIUM) else SMOOTH


# The bumps take at least this many m from none to their full strength.
BUMPS_CHANGE = 60.0


class Places:
    """Places along the lap, so that a layout's lists move with its corners."""

    def __init__(self, line):
        self.line = line

    def before(self, number, distance=0):
        """Before the corner's first easing curve."""
        return self.line.corner(number).start - distance

    def after(self, number, distance=0):
        """After the corner's last easing curve."""
        return self.line.corner(number).end + distance

    def middle(self, number, distance=0):
        return self.line.corner(number).middle + distance


class Targets:
    """What a layout has to keep to. Pairs are the least and the most. Lengths are in m, and slopes are shares."""

    def __init__(self, *, turns, length, corners, width, longest_stretch, hairpin_speed, banked, height_range, slope,
                 lightness, crest, dip, ground_slope, pits=None, impact=None, jerk=25.0, wall_step=3.0, spacing=5.0,
                 lowest_gear=2, is_paved=False):
        # LEFT or RIGHT: the way that the lap goes round.
        self.turns = turns
        self.length, self.corners, self.width = length, corners, width
        # Flat out, for the roadster.
        self.longest_stretch = longest_stretch
        # Of the roadster at its slowest place, in km/h and in `lowest_gear`.
        self.hairpin_speed = hairpin_speed
        # The corners that lean more than the others, by name, with their banking in degrees.
        self.banked = banked
        # Between the lowest and the highest place, and the steepest that the road climbs or falls.
        self.height_range, self.slope = height_range, slope
        # How much of the car's weight a crest may take away, and the least radius of a crest and of a dip.
        self.lightness, self.crest, self.dip = lightness, crest, dip
        # The steepest ground between the asphalt and the walls, and None if it isn't looked at.
        self.ground_slope = ground_slope
        # The room that is kept for pits: see `Pits`.
        self.pits = pits
        # The most speed across a wall in km/h, by car. Every car with a limit is tried.
        self.impact = impact or IMPACT
        # Change of lateral acceleration along the centreline in m/s^3: more is a jerk that no driver can follow on a wide
        # circuit. Between walls, corners come at once.
        self.jerk = jerk
        # The file has one offset for each row of a wall. Where a wall comes closer or goes away, it is rows whose offsets
        # differ by up to this much in m, and `sim/track` leads one smoothly over into the next.
        self.wall_step = wall_step
        # About how far apart the points of the centreline are. See `check.py` for how well a smooth curve through them fits.
        self.spacing = spacing
        # First gear is mostly only for starts.
        self.lowest_gear = lowest_gear
        # Whether all is asphalt up to the walls, as in a town.
        self.is_paved = is_paved


class Pits:
    """The room for a pit lane, garages and paddock beside the start straight. Nothing may stand on it.

    `strips` are rows of from, to, the nearer and the farther offset, and how far the ground may be above or below the
    road's centreline beside it.
    """

    def __init__(self, side, strips):
        self.side, self.strips = side, strips
