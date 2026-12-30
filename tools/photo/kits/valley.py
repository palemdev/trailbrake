"""The Rabenkamm's valley: a waterfall in a spur of rock with its pool, the stream down to the culvert, a footbridge, and a village.

A shape can't be bent when it is placed, and all of this lies on a slope. So `HEIGHTS` has the land there as the track has it, and
each shape is made for its one place: `PLACES` says where. `tools/photo/places/rabenkamm/valley.py` refuses land that has changed.
x and y are those of the world in here, but for the houses, whose front looks to -y until they are turned.
"""
import numpy as np

try:
    from lib.solids import Solids
except ImportError:
    # The places use the numbers and the land, without Blender.
    Solids = object

from lib.files import SIDE, WATER
from lib.shapes import coded, moved, shape, together, unit

# The land in cm, each 20 m: a row for each y from Y0 on, with a number for each x from X0 on. Made by `heights` in the places file.
X0, Y0, EACH = -280, 220, 20
HEIGHTS = """
293 513 -280 -222 -76 78 231 328 412 469 501 512 506 488 465 443 430 429 443
-205 150 341 317 17 124 258 426 506 548 576 584 576 557 533 510 494 491 504
14 49 146 232 222 315 425 487 636 637 653 653 641 619 593 568 550 546 559
605 618 625 630 639 657 684 693 745 735 732 720 699 674 645 618 599 593 605
1186 1185 1169 1139 1095 1038 969 878 886 832 807 782 753 722 690 660 640 633 644
1532 1508 1467 1409 1336 1246 1122 1037 1005 914 873 836 798 762 725 693 671 663 673
1674 1631 1576 1496 1405 1319 1236 1152 1037 976 925 879 835 793 753 718 694 684 693
1752 1684 1613 1546 1468 1355 1246 1157 1082 1018 962 911 862 815 771 733 706 695 703
1719 1678 1618 1540 1452 1358 1266 1183 1110 1046 986 931 877 826 777 737 708 695 701
1731 1677 1610 1533 1447 1359 1273 1194 1122 1055 993 933 875 819 767 723 692 678 683
1703 1649 1583 1509 1429 1347 1265 1189 1116 1048 983 918 855 794 739 692 659 644 648
1658 1605 1543 1472 1396 1318 1240 1165 1092 1020 950 881 813 748 689 640 606 589 594
1597 1547 1489 1422 1349 1273 1196 1119 1043 967 892 817 743 674 612 562 527 511 517
1528 1480 1423 1356 1282 1204 1123 1041 959 876 794 713 635 563 499 449 417 404 412
1456 1410 1352 1281 1199 1113 1024 932 839 748 658 571 490 416 353 306 278 270 283
1383 1338 1275 1195 1101 998 894 788 682 579 481 389 306 234 174 133 111 111 131
1307 1261 1191 1097 984 860 731 605 483 368 262 167 85 18 -34 -67 -79 -70 -40
1230 1180 1093 973 830 677 522 371 233 110 0 -93 -168 -226 -267 -286 -285 -265 -225
1145 1083 976 827 648 449 266 96 -54 -182 -289 -374 -437 -482 -509 -514 -497 -464 -412
1046 961 818 625 404 172 -36 -218 -370 -493 -591 -662 -710 -737 -747 -737 -706 -659 -595
918 793 598 353 91 -159 -380 -560 -701 -809 -889 -941 -971 -981 -973 -946 -902 -843 -768
736 548 290 -7 -289 -539 -745 -906 -1023 -1100 -1157 -1188 -1198 -1192 -1169 -1129 -1072 -1003 -919
464 200 -118 -431 -709 -932 -1100 -1221 -1305 -1360 -1387 -1399 -1393 -1372 -1337 -1285 -1219 -1141 -1050
75 -254 -587 -880 -1109 -1277 -1396 -1478 -1531 -1556 -1571 -1569 -1551 -1519 -1474 -1415 -1341 -1256 -1159
-413 -750 -1046 -1271 -1431 -1541 -1616 -1665 -1695 -1710 -1712 -1699 -1673 -1634 -1583 -1517 -1438 -1348 -1246
-909 -1192 -1402 -1547 -1645 -1712 -1757 -1787 -1805 -1812 -1808 -1789 -1759 -1717 -1661 -1592 -1509 -1415 -1310
-1302 -1496 -1624 -1708 -1764 -1805 -1836 -1858 -1872 -1877 -1871 -1852 -1821 -1776 -1719 -1647 -1561 -1464 -1357
-1548 -1660 -1730 -1779 -1816 -1847 -1873 -1894 -1909 -1915 -1911 -1893 -1862 -1817 -1758 -1685 -1597 -1497 -1387
-1665 -1726 -1767 -1800 -1812 -1825 -1849 -1882 -1916 -1934 -1934 -1918 -1888 -1843 -1783 -1707 -1618 -1516 -1404
"""
WIDE = 4.0  # m of rock in its sheet

# ---- The land


def table():
    return np.array([line.split() for line in HEIGHTS.strip().splitlines()], float) / 100


def land(x, y):
    """How high it is, smoothly between the numbers."""
    x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
    t = table()
    u, v = (x - X0) / EACH, (y - Y0) / EACH
    i, j = np.clip(u.astype(int), 1, t.shape[1] - 3), np.clip(v.astype(int), 1, t.shape[0] - 3)
    parts = lambda s: ((-s + 2 * s * s - s**3) / 2, (2 - 5 * s * s + 3 * s**3) / 2, (s + 4 * s * s - 3 * s**3) / 2, (-s * s + s**3) / 2)
    return sum(a * b * t[j + n - 1, i + m - 1] for m, a in enumerate(parts(u - i)) for n, b in enumerate(parts(v - j)))


def smooth(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def wave(x, seed, size):
    """Smooth chance along a line, about from -1 to 1."""
    p = np.random.default_rng(seed).uniform(0, 6.28, 3)
    return sum(a * np.sin(np.asarray(x) / size * f + q) for a, f, q in zip((0.6, 0.4, 0.25), (1.0, 2.3, 4.9), p))


def curve(points, step):
    """Evenly along a line that goes softly through some points."""
    p = np.asarray(points, float)
    q = np.vstack([2 * p[0] - p[1], p, 2 * p[-1] - p[-2]])
    out = []
    for a, b, c, d in zip(q[:-3], q[1:-2], q[2:-1], q[3:]):
        s = np.linspace(0, 1, 40, endpoint=False)[:, None]
        out.append(0.5 * (2 * b + (c - a) * s + (2 * a - 5 * b + 4 * c - d) * s**2 + (3 * b - a - 3 * c + d) * s**3))
    out = np.vstack([*out, p[-1:]])
    far = np.r_[0, np.cumsum(np.hypot(*np.diff(out, axis=0).T))]
    at = np.linspace(0, far[-1], int(far[-1] / step) + 1)
    return np.column_stack([np.interp(at, far, out[:, i]) for i in range(out.shape[1])])


# ---- The spur of rock. Its face looks to the track, and it runs out to the east.

FALL = 307.0  # y of the waterfall
FACE = (264.0, 351.0)  # where the face begins and ends
POOL = 9.35  # the water's height


def foot(y):
    """x of the face's foot: it stands back at the fall, and headlands come forward beside it."""
    y = np.asarray(y, float)
    return -67.0 + 1.6 * wave(y, 3, 7.0) + 5.5 * np.exp(-(((y - FALL) / 5.0) ** 2)) + 4.5 * smooth(334, 337.5, y) + 5.0 * smooth(345, 352, y) + 3.5 * (1 - smooth(282.5, 286, y)) + 5.0 * (1 - smooth(262, 272, y))


def crest(y):
    """How high the face is above the land at its foot: two shoulders, and the highest part between them."""
    y = np.asarray(y, float)
    south, north = 3.2 * smooth(FACE[0] - 1, 269, y) + 3.4 * smooth(277, 280, y) + 4.0 * smooth(285.5, 291, y), 4.2 * (1 - smooth(346, FACE[1] + 1, y)) + 3.1 * (1 - smooth(335.5, 339, y)) + 3.9 * (1 - smooth(323, 328, y))
    high = np.minimum(south, north) + (0.55 * wave(y, 5, 4.5) + 0.3 * wave(y, 6, 1.5)) * smooth(FACE[0], 270, y) * (1 - smooth(345, FACE[1], y))
    return np.maximum(high - 1.0 * np.exp(-(((y - FALL) / 1.9) ** 2)), 0.0)


# The beds, from below the ground up: where each begins, with thick ones and thin ones.
def beds():
    rng, z, out = np.random.default_rng(12), -1.6, []
    while z < 13:
        out.append(z)
        z += rng.choice((0.35, 0.55, 0.9, 1.4, 2.0), p=(0.2, 0.25, 0.25, 0.2, 0.1)) * rng.uniform(0.85, 1.15)
    return np.array(out)


def top_of(x, y):
    """The spur's top behind the face, and the land where there is none of it. `x` and `y` are of the world."""
    x, y = np.broadcast_arrays(np.asarray(x, float), np.asarray(y, float))
    back = x - foot(y) - 3.5
    along = np.clip(back / 105, 0, 1)
    # It gets narrower on its way, and bends a little to the south.
    middle = 306 - 9 * along**2
    across = np.abs(y - middle) / (43 * (1 - 0.45 * along))
    # A slope as the hillsides beside it have, with a flat step half way.
    fall = (1 - smooth(0, 1, along)) * (1 - 0.0 * along)
    body = 11.2 * fall * (1 - smooth(0.30, 1.0, across))
    body = np.where(back < 6, np.minimum(body, crest(y) + 0.10 * np.maximum(back, 0)), body)
    # The brook has cut itself in.
    body = body - 1.3 * np.exp(-(((y - FALL) / 3.2) ** 2)) * smooth(2, 6, back) * (1 - smooth(18, 45, back)) * (body > 1.5)
    rough = 0.35 * wave(x + 0.4 * y, 11, 9) * smooth(0, 3, body)
    return land(x, y) + np.where(back > -0.5, np.maximum(body + rough, 0) - 0.3 * (body <= 0.02), -0.3)


# ---- The stream: x, y, how wide it is

COURSE = ((-74, 317, 2.6), (-73, 332, 2.4), (-66, 350, 2.4), (-52, 370, 2.6), (-32, 390, 2.8), (-19, 412, 3.0), (-12, 440, 3.4), (-14, 482, 4.2), (-24, 522, 5.0),
          (-25, 560, 5.4), (-22.2, 602, 5.0), (-24.5, 621.8, 5.0), (-26.8, 642, 5.0), (-42, 690, 5.0), (-61, 733, 4.0))
BRIDGE, ROAD_BRIDGE = (-60.5, 359.0), (-13.3, 462.0)


def stream(step=3.0):
    """Along its middle: x, y, how wide it is, and how high the water is. It never runs up a hill, and is a little above the land."""
    line = curve(COURSE, step)
    here = land(line[:, 0], line[:, 1]) + 0.18
    level = np.maximum.accumulate(here[::-1])[::-1]
    return np.column_stack([line, np.minimum(level, POOL - 0.05)])


def from_stream(xy):
    line = stream(2.0)
    return np.hypot(*(np.asarray(xy, float)[:, None, :2] - line[None, :, :2]).transpose(2, 0, 1)).min(1)


# ---- The village: its lanes, and each house as x, y, which way its front looks in degrees (0 is to -y), and what it is

LANES = {"main": (((-236, 462), (-205, 456), (-172, 462), (-140, 470), (-108, 466), (-76, 462), (-44, 463), (-13, 462), (8, 460), (24, 452)), 5.0),
         "church": (((-140, 470), (-136, 490), (-128, 512), (-108, 530), (-82, 540)), 3.6), "mill": (((-76, 462), (-66, 486), (-58, 512), (-50, 536)), 3.4),
         "upper": (((-172, 462), (-178, 484), (-176, 508), (-164, 530)), 3.4), "station": (((-164, 530), (-174, 552), (-196, 570), (-221, 587)), 3.4),
         "track": (((-108, 466), (-104, 446), (-92, 424), (-72, 398), (-62, 364)), 2.4)}
# Large farmhouse, house, cottage, barn, house with a wing.
HOUSES = (
    # Along the main street, on its south side, with their fronts to the street, and behind them only gardens and the track.
    (-222, 444, 176, "farm"), (-198, 443, 186, "house"), (-181, 446, 170, "cottage"), (-162, 450, 192, "wing"), (-140, 456, 182, "house"), (-122, 453, 175, "house"),
    (-90, 449, 182, "house"), (-73, 448, 178, "cottage"), (-54, 449, 183, "farm"), (-34, 449, 174, "cottage"),
    # On its north side.
    (-226, 477, 2, "barn"), (-204, 471, -8, "house"), (-187, 474, 6, "house"), (-157, 482, 12, "house"), (-120, 482, 2, "wing"), (-102, 480, -4, "house"), (-86, 478, 1, "house"),
    (-50, 478, 4, "wing"), (-32, 477, -5, "house"),
    # Around the church and down to the stream.
    (-150, 500, 96, "house"), (-146, 519, 104, "cottage"), (-132, 535, 150, "house"), (-114, 547, 160, "farm"), (-92, 553, 172, "house"), (-72, 555, 190, "cottage"),
    (-73, 494, 96, "cottage"), (-71, 512, 98, "house"), (-45, 497, -80, "house"), (-39, 517, -74, "cottage"), (-37, 541, -60, "barn"),
    # Up the hill.
    (-192, 489, 88, "cottage"), (-191, 507, 94, "house"), (-184, 526, 110, "farm"), (-163, 503, -82, "cottage"), (-151, 547, -170, "house"), (-168, 548, 160, "barn"),
    # Across the stream.
    (3, 476, 8, "wing"))
CHURCH = (-103, 510, 14)
# Which of them are one shape: each house belongs to the nearest of these.
GROUPS = {"a": (-212, 456), "b": (-178, 468), "c": (-143, 465), "d": (-106, 466), "e": (-72, 462), "f": (-41, 465), "g": (-184, 508), "h": (-151, 520), "i": (-105, 548), "j": (-64, 512), "k": (3, 476)}

# Where each shape stands. Its foot is at the land's height there, by `land`.
PLACES = {"spur": (-66.0, 306.0), "turf": (-10.0, 306.0), "water": (-72.0, FALL), "pool": (-74.0, 310.0), "footbridge": BRIDGE, "bridge": ROAD_BRIDGE, "culvert": (-61.5, 735.0),
          **{f"stream_{i}": None for i in range(6)}, "church": CHURCH[:2], **{f"houses_{name}": at for name, at in GROUPS.items()}}


def reaches():
    """The stream's pieces, from one place of its line to another."""
    count = len(stream())
    cuts = np.linspace(0, count - 1, 7).astype(int)
    return [(a, b) for a, b in zip(cuts[:-1], cuts[1:])]


for _i, (_a, _b) in enumerate(reaches() if HEIGHTS.strip() else ()):
    PLACES[f"stream_{_i}"] = tuple(stream()[(_a + _b) // 2, :2])


def origin(name):
    x, y = PLACES[name]
    return np.array([x, y, float(land(x, y))])


# ---- Sheets

def linear(seen):
    return np.where(seen <= 0.04045, seen / 12.92, ((seen + 0.055) / 1.055) ** 2.4)


def soft(a, down, across):
    """Blurred, over the edges of the sheet."""
    y, x = np.fft.fftfreq(a.shape[0])[:, None], np.fft.fftfreq(a.shape[1])[None]
    g = np.exp(-2 * np.pi**2 * ((x * across) ** 2 + (y * down) ** 2))
    return np.fft.ifft2(np.fft.fft2(a, axes=(0, 1)) * (g[..., None] if a.ndim == 3 else g), axes=(0, 1)).real


def rock_sheet(k):
    """The rock of the Hohlweg, as kits/rock.py mixes it from two scans, so that both places are of the same stone."""
    beds, grain = (linear(k.squared(name, "Diffuse.jpg")[..., :3].astype(float)) for name in ("cliff_side", "worn_rock_natural_01"))
    relief, fine = (k.squared(name, "Displacement.jpg")[..., 0].astype(float) for name in ("cliff_side", "worn_rock_natural_01"))
    out = []
    for seen, pale in ((beds, 0.42), (grain, 0.6)):
        seen = seen / soft(seen, 150, 150)
        seen = seen / seen.mean((0, 1))
        grey = seen.mean(-1, keepdims=True)
        out.append(grey + (seen - grey) * pale)
    hollow = np.clip(1 + 2.6 * (relief - soft(relief, 14, 14)) / (relief.std() * 3) + 0.5 * (fine - soft(fine, 5, 5)) / (fine.std() * 3), 0.35, 1.5)
    both = out[0] ** 0.62 * out[1] ** 0.6 * hollow[..., None]
    return k.add_sheet(coded(np.clip(both / both.mean((0, 1)) * 0.2, 0.004, 0.9)))


# Parts of the second sheet, as shares of it: left, top, right, bottom. Water that falls in one mass, water in single threads, foam.
MASS, THREADS_, FOAM = (0.0, 0.0, 0.5, 1.0), (0.5, 0.0, 1.0, 0.62), (0.5, 0.64, 1.0, 1.0)


def water_sheet(k):
    rng = np.random.default_rng(77)
    noise = lambda down, across, high, wide: (lambda a: a / a.std())(soft(rng.standard_normal((high, wide)), down, across))
    colour, alpha = np.full((SIDE, SIDE, 3), 0.3), np.zeros((SIDE, SIDE))

    def put(part, white, solid):
        left, top, right, bottom = (int(round(v * SIDE)) for v in part)
        # Thin water shows the wet rock behind it, thick water is white with a little blue in its shade.
        shade = np.clip(white, 0, 1)[..., None]
        colour[top:bottom, left:right] = np.array((0.070, 0.080, 0.080)) * (1 - shade) + np.array((0.44, 0.47, 0.485)) * shade
        alpha[top:bottom, left:right] = np.clip(solid, 0, 1)

    size = lambda part: (int(round(part[3] * SIDE)) - int(round(part[1] * SIDE)), int(round(part[2] * SIDE)) - int(round(part[0] * SIDE)))
    high, wide = size(MASS)
    x = np.linspace(-1, 1, wide)[None]
    streaks = 0.6 * noise(70, 2.2, high, wide) + 0.5 * noise(28, 1.1, high, wide) + 0.35 * noise(5, 3, high, wide)
    side = 1 - np.abs(x + 0.10 * noise(60, 30, high, wide)) ** 3.0
    put(MASS, 0.60 + 0.30 * streaks, 0.55 + 0.85 * (side - 0.42) + 0.20 * streaks)
    high, wide = size(THREADS_)
    streaks = 0.75 * noise(90, 2.0, high, wide) + 0.45 * noise(30, 1.2, high, wide) + 0.25 * noise(4, 2, high, wide)
    x = np.linspace(-1, 1, wide)[None]
    put(THREADS_, 0.55 + 0.25 * streaks, 0.32 + 0.33 * streaks - 0.5 * np.abs(x) ** 6)
    high, wide = size(FOAM)
    y, x = np.linspace(-1, 1, high)[:, None], np.linspace(-1, 1, wide)[None]
    bubbles = 0.7 * noise(9, 9, high, wide) + 0.5 * noise(3, 3, high, wide)
    put(FOAM, 0.66 + 0.16 * bubbles, 0.85 - 0.95 * np.hypot(x, y) ** 1.6 + 0.26 * bubbles)
    return k.add_sheet(coded(colour), alpha[..., None])


# ---- Shapes

def grid(p, uv, sees, colour, sheet, bark=1, out=(0, 0, 1)):
    """A net of places, n by m, of which one sees the side that looks to `out`."""
    n, m = p.shape[:2]
    sees, colour = np.broadcast_to(sees if np.ndim(sees) else [[[sees]]], (n, m, 1)), np.broadcast_to(colour, (n, m, 3))
    f = np.cross(p[1:, 1:] - p[:-1, :-1], p[:-1, 1:] - p[1:, :-1])
    if f.sum((0, 1)) @ out < 0:
        p, uv, sees, colour = (one[::-1] for one in (p, uv, sees, colour))
        f = -f[::-1]
    around = np.zeros((n, m, 3))
    for i in (0, 1):
        for j in (0, 1):
            around[i : n - 1 + i, j : m - 1 + j] += f
    at = lambda i, j: i * m + j
    t = [w for i in range(n - 1) for j in range(m - 1) for w in ([at(i, j), at(i + 1, j), at(i + 1, j + 1)], [at(i, j), at(i + 1, j + 1), at(i, j + 1)])]
    t = np.array(t)
    q = p.reshape(-1, 3)
    size = np.linalg.norm(np.cross(q[t[:, 1]] - q[t[:, 0]], q[t[:, 2]] - q[t[:, 0]]), axis=1)
    uv = uv.reshape(-1, 2)
    return shape(q, uv - np.floor(uv.min(0)), unit(around).reshape(-1, 3), sees.reshape(-1, 1), colour.reshape(-1, 3), sheet, bark, t[size > 1e-4])


class Valley(Solids):
    def __init__(self, k):
        super().__init__(k)
        k.dice(1107)
        self.rock, self.white = rock_sheet(k), water_sheet(k)
        self.beds = beds()
        rng = np.random.default_rng(44)
        self.clefts = np.sort(np.concatenate([rng.uniform(FACE[0] + 3, FACE[1] - 3, 13), [FALL - 3.4, FALL + 3.6]]))
        self.parts = rng.normal(0, 0.55, len(self.clefts) + 1)
        s, c = k.surface, k.colour
        self.planks, self.dark_planks, self.plain, self.glass = s("planks_painted"), s("planks_grey"), s("plaster_smooth"), s("glass")
        self.stones = [np.array(c(name)) for name in ("vineyard_stone", "sandstone", "stone_rubble", "vineyard_stone", "smithy_stone", "stone_dry")]
        self.moss, self.earth, self.turf_colour = np.array(c("moss")), np.array(c("earth")), np.array((0.52, 0.53, 0.185))
        # The ground's own sheets differ from track to track. Dry stalks in the colour of a meadow look like one from where one sees it.
        self.grass = s("roof_thatch")

    # ---- Rock

    def dip(self, y):
        """The beds aren't level."""
        return 0.05 * (y - FALL) + 0.35 * float(wave(y, 21, 14))

    def face_at(self, y, z, ground):
        """x of the rock at a height above the land: beds that stand out more or less, broken by joints into blocks, clefts from top to
        bottom, and two steps where the water lands."""
        high = max(float(crest(y)), 0.05)
        u = z / 11.2
        lean = 0.13 * z + 1.9 * smooth(0.36, 0.42, u) + 1.1 * smooth(0.70, 0.75, u)
        number = int(np.clip(np.searchsorted(self.beds, z + self.dip(y) + 1e-6) - 1, 0, len(self.beds) - 2))
        rng = np.random.default_rng(900 + number)
        thick = self.beds[number + 1] - self.beds[number]
        joints = np.sort(rng.uniform(*FACE, int(30 / (0.5 + thick))))
        block = int(np.searchsorted(joints, y))
        own = 0.35 * rng.normal() + 0.42 * rng.normal(0, 1, len(joints) + 1)[block]
        # Clefts go through several beds, and what is between two of them stands out or back as a whole.
        wander = y + 0.5 * wave(z, 25, 2.0)
        part = int(np.searchsorted(self.clefts, wander))
        cleft = np.abs(self.clefts - wander).min()
        push = np.clip(own, -0.6, 0.9) + self.parts[part] + 0.45 * wave(y + 0.5 * z, 23, 4.5) + 0.3 * wave(z - 0.3 * y, 24, 2.4)
        push -= 0.95 * np.exp(-((cleft / 0.42) ** 2)) + 0.30 * np.exp(-((np.abs(joints - y).min() / 0.2) ** 2))
        push *= smooth(0, 1.8, high) * (1 - 0.6 * smooth(high - 0.9, high, z))
        # Only some blocks are hollow below.
        hollow = rng.random(len(joints) + 1)[block] < 0.45
        return float(foot(y)) + lean * smooth(0, 5, high) - push, number, block, bool(hollow)

    def spur(self, step, rows):
        """The face. Its turf begins at its edge and is `turf`, which goes on to the back."""
        o = origin("spur")
        ys = np.arange(FACE[0], FACE[1] + 0.01, step)
        ys[1:-1] += np.random.default_rng(6).uniform(-0.25, 0.25, len(ys) - 2) * step
        thick = np.diff(self.beds)
        levels = np.array([(z + row * high, row) for z, high in zip(self.beds[:-1], thick) for row in (rows if high > 0.6 else rows[:1] + rows[-1:])])
        p, sees, colour, uv = (np.zeros((len(ys), len(levels) + 2, w)) for w in (3, 1, 3, 2))
        for i, y in enumerate(ys):
            ground, high = float(land(foot(y), y)), float(crest(y))
            wet_by = np.exp(-(((y - FALL) / 4.2) ** 2))
            for j, (level, u) in enumerate(levels):
                z = min(level - self.dip(y), high)
                x, number, block, hollow = self.face_at(y, z + 0.02, ground)
                x += 0.16 * (hollow and u == 0)
                p[i, j] = (x, y, ground + z)
                stone = self.stones[int(number * 7 + block * 3) % len(self.stones)] * (0.92 + 0.16 * ((number * 5 + block * 11) % 7) / 7)
                paint = stone * (1 + 0.15 * wave(y * 1.2 + z, 31, 1.6))
                # Wet and dark beside the water, green where spray reaches, with streaks below the edge elsewhere.
                wet = np.clip(1.1 * wet_by + 0.6 * smooth(0.35, 0.9, wave(y + 0.15 * z, 32, 1.3)), 0, 1)
                paint = paint * (1 - 0.62 * wet)
                green = smooth(0.1, 0.8, 0.8 * wave(y + 0.8 * z, 33, 2.1) + 0.9 * np.exp(-(((abs(y - FALL) - 4.2) / 2.6) ** 2)) + 0.3 * (u > 0.5) - 0.15) * 0.75
                paint = paint + (self.moss * 0.8 - paint) * green
                soil = 0.8 * smooth(high - 0.7, high - 0.1, z)
                colour[i, j] = paint + (self.earth * 0.8 - paint) * soil
                sees[i, j] = np.clip((0.45 if u == 0 and hollow else 0.72 if u == 0 else 0.88) * (0.62 + 0.38 * smooth(0, 5, z)) * (1 - 0.25 * wet_by), 0.2, 0.95)
                uv[i, j] = (-y / WIDE, -(z * 0.95 - 0.45 * (x - foot(y))) / WIDE)
            # The turf hangs over the edge, and goes back below the other shape.
            x, _, top = p[i, -3]
            for j, by, up in ((-2, -0.10, 0.12), (-1, 1.2, 0.02)):
                p[i, j], colour[i, j], sees[i, j] = (x + by, y, top + up * smooth(0, 1, high)), self.moss * 0.7 + self.earth * 0.25, 0.85
                uv[i, j] = (-y / WIDE, -(high + by) / WIDE)
        p -= o
        return grid(p, uv, sees, colour, self.rock, 1, (-1, 0, 0.2))

    def turf(self, step):
        """The spur's back: grass, down into the meadow around it."""
        o = origin("turf")
        ys = np.arange(FACE[0] - 6, FACE[1] + 6.01, step)
        back = np.concatenate([[0.0, 1.2, 3.0], np.arange(6, 112, step * 1.5)])
        p, sees, colour = np.zeros((len(back), len(ys), 3)), np.zeros((len(back), len(ys), 1)), np.zeros((len(back), len(ys), 3))
        for i, b in enumerate(back):
            high = crest(ys)
            x = np.array([self.face_at(y, h, 0)[0] for y, h in zip(ys, high)]) + 0.12 + b
            z = top_of(x, ys)
            if b < 6:
                edge = land(foot(ys), ys) + high + 0.16
                z = edge * (1 - smooth(0, 6, b)) + z * smooth(0, 6, b) - 0.5 * (high < 0.1)
            p[i] = np.column_stack([x, ys, z])
            dry = 0.5 + 0.35 * wave(x + 1.7 * ys, 41, 8) + 0.3 * wave(ys - 0.6 * x, 42, 3.5)
            colour[i] = self.turf_colour * (0.85 + 0.25 * np.clip(dry, 0, 1))[:, None] * np.array((1 + 0.15, 1, 0.95))
            sees[i] = 0.92
        uv = p[..., :2] / 4.0
        return grid(p - o, uv, sees, colour, self.grass)

    def boulder(self, at, size, seed, sides, rings, wet=0.0):
        """A block with worn edges: a ball that some planes cut."""
        rng = np.random.default_rng(seed)
        size = np.asarray(size, float)
        planes, far = unit(rng.normal(0, 1, (11, 3))), rng.uniform(0.62, 0.92, 11)
        v = [(0, 0, 1.0)] + [(np.sin(q) * np.cos(a), np.sin(q) * np.sin(a), np.cos(q)) for q in np.pi * np.arange(1, rings) / rings for a in np.arange(sides) / sides * 2 * np.pi] + [(0, 0, -1.0)]
        v = np.array(v)
        reach = np.min(np.where(v @ planes.T > 0.05, far / np.maximum(v @ planes.T, 0.05), 9), 1)
        p = v * np.minimum(reach, 1.15)[:, None] * size / 2
        t = [[0, 1 + i, 1 + (i + 1) % sides] for i in range(sides)]
        for r in range(rings - 2):
            for i in range(sides):
                a, b = 1 + r * sides + i, 1 + r * sides + (i + 1) % sides
                t += [[a, a + sides, b + sides], [a, b + sides, b]]
        last, a = len(v) - 1, 1 + (rings - 2) * sides
        t = np.array(t + [[last, a + (i + 1) % sides, a + i] for i in range(sides)])
        n = np.zeros_like(p)
        flat = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
        for i in range(3):
            np.add.at(n, t[:, i], flat)
        n = unit(n)
        paint = self.stones[rng.integers(len(self.stones))] * rng.uniform(0.8, 1.1) * (1 - 0.55 * wet)
        green = np.clip(n[:, 2:3] * 1.4 - 0.5, 0, 1) * rng.uniform(0.2, 0.9)
        uv = np.column_stack([np.arctan2(v[:, 1], v[:, 0]) / 6.283 * max(size) * 1.5 / WIDE, -p[:, 2] / WIDE]) + rng.uniform(1, 2, 2)
        return shape(p + np.asarray(at, float), uv, n, np.clip(0.6 + 0.35 * n[:, 2:3], 0.3, 0.95), paint + (self.moss * 0.85 - paint) * green, self.rock, 1, t)

    # ---- Water

    def sheet_of_water(self, line, wide, part, shift=0.0, long=5.0, bright=1.0, bulge=0.25, columns=5):
        """Falling water along a line of places from the top down, `wide` for each: it bends round a little at its sides. The picture
        turns back at its end, so that it can go on for any length."""
        left, top, right, bottom = part
        line, wide = np.asarray(line, float), np.broadcast_to(np.asarray(wide, float), len(line))
        far = np.r_[0, np.cumsum(np.linalg.norm(np.diff(line, axis=0), axis=1))] / long + shift
        there = 1 - np.abs(far % 2 - 1)
        across = np.linspace(-0.5, 0.5, columns)
        p, uv = np.zeros((columns, len(line), 3)), np.zeros((columns, len(line), 2))
        for i, a in enumerate(across):
            # From the south to the north, as one looks at it from the track with the north on the left.
            p[i] = line + np.column_stack([bulge * wide * (2 * a) ** 2, -a * wide, np.zeros(len(line))])
            uv[i] = np.column_stack([np.full(len(line), left + 0.004 + (a + 0.5) * (right - left - 0.008)), top + 0.004 + there * (bottom - top - 0.008)])
        # Brighter and darker along its way, and darker at its sides, where one sees the wet rock through it.
        light = bright * (0.72 + 0.28 * wave(far * long, int(1000 * shift) + 7, 0.7)) * (1 - 0.55 * np.abs(2 * across[:, None]))
        c, t = grid(p, uv, 0.95, np.repeat(np.maximum(light, 0.08)[..., None], 3, -1) * np.array((0.96, 1.0, 1.02)), self.white, 1, (-1, 0, 0.2))
        # Light comes from all sides in foam, so it looks up more than its place says.
        c[:, 5:8] = unit(c[:, 5:8] * 0.6 + np.array([-0.35, 0, 0.75]))
        return c, t

    def foam(self, at, wide, deep, turn, up=0.0, bright=1.0, upright=0.0):
        left, top, right, bottom = FOAM
        c, s = np.cos(turn), np.sin(turn)
        out = []
        for u, v in ((0, 0), (1, 0), (1, 1), (0, 1)):
            x, y = (u - 0.5) * wide, (v - 0.5) * deep
            out.append((at[0] + c * x - s * y * (1 - upright), at[1] + s * x + c * y * (1 - upright), at[2] + up + upright * y))
        uv = [(left + 0.004 + u * (right - left - 0.008), bottom - 0.004 - v * (bottom - top - 0.008)) for u, v in ((0, 0), (1, 0), (1, 1), (0, 1))]
        return shape(out, uv, (-0.2, 0, 0.98), 0.95, (bright,) * 3, self.white, 1, [[0, 1, 2], [0, 2, 3]])

    def falls(self, fine):
        """Three steps: a free fall from the edge, a slide over the first step, and threads down into the pool."""
        o, ground, out = origin("water"), float(land(foot(FALL), FALL)), []
        rock = lambda z, y=FALL: self.face_at(y, z, 0)[0]
        lip = float(crest(FALL))
        # The brook on the top, out of the wood, and over the edge.
        brook = [(rock(lip) + b, FALL, min(float(top_of(rock(lip) + b, FALL)), ground + lip + 0.05 * b) + 0.12) for b in (0.2, 2.5, 5)]
        for (ax, ay, az), (bx, by, bz) in zip(brook[:-1], brook[1:]):
            out.append(shape([(ax, ay + 0.9, az), (ax, ay - 0.9, az), (bx, by - 0.8, bz), (bx, by + 0.8, bz)], np.full((4, 2), 0.5), (0, 0, 1), 1, (0.10, 0.12, 0.09), WATER, 1, [[0, 1, 2], [0, 2, 3]]))
        upper, middle = 0.73 * 11.2, 0.40 * 11.2
        # Strands from the edge to the pool, which lie close to the rock, spread on each step and let wet rock show between them.
        rng = np.random.default_rng(31)
        count, bottom_ = 26 if fine else 14, POOL - ground - 0.2
        for i in range(30):
            # First a thin veil in seven strips side by side, then the strands before it.
            veil = i < 7
            aside = (i / 6 - 0.5) * 1.7 if veil else ((i - 7) / 22 - 0.5) * 2 + rng.uniform(-0.09, 0.09)
            begin = lip + 0.12 - 1.2 * (abs(aside) > 0.75) * rng.uniform(0.6, 2.2)
            z = np.linspace(begin, bottom_, count)
            spread = 1.15 + 0.55 * (1 - smooth(upper - 0.9, upper + 0.3, z)) + 0.75 * (1 - smooth(middle - 0.9, middle + 0.3, z))
            y = FALL + aside * spread + (0.03 if veil else 0.09) * wave(z, 700 + i, 1.4)
            # Smoother than the rock, so that it falls clear of what is hollow.
            x = np.array([min(rock(np.clip(one + by, 0, lip), at) for by in (-0.5, 0, 0.5, 1.0)) for one, at in zip(z, y)])
            x = np.minimum(x, np.convolve(np.pad(x, 1, "edge"), (0.3, 0.4, 0.3), "valid")) - (0.08 if veil else 0.14 + 0.10 * rng.random())
            wide = 0.42 * spread if veil else (0.34 - 0.10 * abs(aside)) * (1 + 0.45 * wave(z, 740 + i, 0.9)) * (0.85 + 0.35 * (1 - smooth(middle, upper, z)))
            part = THREADS_ if veil or i % 3 else MASS
            out.append(self.sheet_of_water(np.column_stack([x, y, ground + z]), np.maximum(wide, 0.12), part, rng.uniform(0, 1), 4.0, 0.42 if veil else rng.uniform(0.45, 1.0), 0.04 if veil else 0.10, 3))
        # Where it lands.
        for z, wide, count in ((upper, 2.6, 3), (middle, 4.0, 5)):
            for i in range(count):
                y = FALL + rng.uniform(-0.5, 0.5) * wide
                out.append(self.foam((rock(z + 0.1, y) - 0.7, y, ground + z), 1.5, 1.0, -np.pi / 2, 0.28, 1.0, 0.75))
        for i in range(9):
            y = FALL + rng.uniform(-3.0, 3.0)
            out.append(self.foam((rock(0.3, y) - rng.uniform(0.5, 1.6), y, POOL), rng.uniform(1.5, 2.6), rng.uniform(1.0, 1.7), rng.uniform(0, 6), 0.04 + 0.008 * i))
        for i in range(5):
            y = FALL + rng.uniform(-2.6, 2.6)
            out.append(self.foam((rock(0.6, y) - 0.55, y, POOL), 1.9, 1.0, -np.pi / 2, 0.30, 0.95, 0.85))
        c, t = together(out)
        c[:, :3] -= o
        return c, t

    def pool_edge(self, s=1.0, count=40):
        q = np.arange(count) / count * 2 * np.pi
        r = 1 + 0.07 * np.sin(2 * q + 1) + 0.05 * np.sin(5 * q)
        return np.column_stack([-70.5 + 8.2 * s * r * np.cos(q), 310.0 + 11.0 * s * r * np.sin(q)])

    def pool(self, fine):
        o, count, out = origin("pool"), 40 if fine else 20, []
        edge = self.pool_edge(1.0, count)
        out.append(shape(np.column_stack([np.vstack([[-70.5, 310.0], edge]), np.full(count + 1, POOL)]), np.full((count + 1, 2), 0.5), (0, 0, 1), 1, (0.09, 0.13, 0.10), WATER, 1, [[0, 1 + i, 1 + (i + 1) % count] for i in range(count)]))
        rings = []
        for s, z in ((0.97, POOL - 0.25), (1.04, POOL + 0.28), (1.10, POOL + 0.15), (1.30, None)):
            ring = self.pool_edge(s, count)
            ring = ring + (ring - (-70.5, 310.0)) * (0.06 * np.sin(np.arange(count) / count * 44))[:, None] * (s > 1)
            z = land(ring[:, 0], ring[:, 1]) - 0.25 if z is None else np.full(count, z)
            # No bank below the fall, against the rock, and where the stream leaves.
            is_open = (ring[:, 0] > foot(ring[:, 1]) - 2.2) | (from_stream(ring) < 1.7)
            rings.append(np.column_stack([ring, np.where(is_open, np.minimum(z, POOL - 0.5), z)]))
        p = np.stack([np.vstack([ring, ring[:1]]) for ring in rings], 0)
        out.append(grid(p[::-1], p[::-1][..., :2] / 4, 0.8, self.turf_colour * 0.72, self.grass))
        rng = np.random.default_rng(8)
        for i in range(34 if fine else 20):
            q = rng.uniform(0, 2 * np.pi)
            spot = self.pool_edge(rng.uniform(0.96, 1.10), 360)[int(q / 6.284 * 360)]
            size = rng.uniform(0.5, 1.5) * np.array((1.2, 1.0, 0.75))
            out.append(self.boulder((*spot, POOL + 0.1), size, 200 + i, 8 if fine else 6, 5 if fine else 4, 0.8))
        # Blocks that have come down from the face, on both sides of the pool.
        for i in range(26 if fine else 16):
            y = rng.uniform(274, 342)
            if abs(y - FALL) > 6:
                x = float(foot(y)) - rng.uniform(0.3, 3.8)
                out.append(self.boulder((x, y, float(land(x, y)) + 0.2), rng.uniform(0.7, 2.3) * np.array((1.2, 1, 0.8)), 300 + i, 9 if fine else 6, 6 if fine else 4, 0.2))
        c, t = together(out)
        c[:, :3] -= o
        return c, t

    def reach_of(self, number, fine):
        """A piece of the stream with its banks, foam where it is steep, and stones."""
        a, b = reaches()[number]
        whole = stream()
        line = whole[a : b + 1]
        way = unit(np.gradient(whole[:, :2], axis=0))[a : b + 1]
        aside = np.column_stack([way[:, 1], -way[:, 0]])  # to the right of the way down
        half, level = line[:, 2] / 2, line[:, 3]
        rows = []
        for sign, far, up in ((-1, 3.4, None), (-1, 1.1, 0.16), (-1, 0.40, 0.17), (-1, -0.05, -0.15), (1, -0.05, -0.15), (1, 0.40, 0.17), (1, 1.1, 0.16), (1, 3.4, None)):
            ragged = (0.45 if far < 2 else 0.9) * wave(np.arange(a, b + 1) * 1.0, 160 + 40 * sign, 1.6)
            xy = line[:, :2] + aside * (sign * (half + far + ragged))[:, None]
            rows.append(np.column_stack([xy, land(xy[:, 0], xy[:, 1]) - 0.25 if up is None else level + up]))
        paint = self.turf_colour * 0.72
        out = []
        for side in (rows[:4], rows[4:]):
            p = np.stack(side, 0)[::-1]
            colour = np.zeros((*p.shape[:2], 3)) + paint
            colour[1:3] = paint * 0.85
            colour[0 if side is not rows[:4] else 0] = paint
            out.append(grid(p, p[..., :2] / 4, 0.85, colour, self.grass))
        p = np.stack([np.column_stack([line[:, :2] + aside * (s * half)[:, None], level]) for s in (1, -1)], 0)
        water = grid(p, p[..., :2] / 4, 1.0, (0.085, 0.115, 0.075), WATER)
        water[0][:, 5:8] = (0, 0, 1)
        out.append(water)
        fall = -np.gradient(whole[:, 3])[a : b + 1] / 3.0
        rng = np.random.default_rng(400 + number)
        for i in range(len(line)):
            steep = float(fall[i])
            if steep > 0.06 and i + 1 < len(line) and rng.random() < 0.7:
                # White threads over the stones, as wide as the water, where it runs down fast.
                for shift in (0.0, 0.5) if steep > 0.14 else (0.0,):
                    left, top, right, bottom = THREADS_
                    ends = [line[j, :2] + aside[j] * s_ * half[j] * rng.uniform(0.25, 0.75) for j, s_ in ((i, -1), (i, 1), (i + 1, 1), (i + 1, -1))]
                    v = rng.uniform(0.0, 0.5)
                    down = lambda share: top + (bottom - top) * share
                    corners = [(*ends[0], level[i] + 0.05 + 0.03 * shift), (*ends[1], level[i] + 0.05 + 0.03 * shift), (*ends[2], level[i + 1] + 0.05 + 0.03 * shift), (*ends[3], level[i + 1] + 0.05 + 0.03 * shift)]
                    flat = [(left + 0.004, down(v)), (right - 0.004, down(v)), (right - 0.004, down(v + 0.45)), (left + 0.004, down(v + 0.45))]
                    order = [0, 1, 2, 3] if np.cross(np.subtract(corners[1], corners[0]), np.subtract(corners[2], corners[0]))[2] > 0 else [3, 2, 1, 0]
                    out.append(shape([corners[q] for q in order], [flat[q] for q in order], (0, 0, 1), 0.95, (rng.uniform(0.22, 0.5),) * 3, self.white, 1, [[0, 1, 2], [0, 2, 3]]))
            if rng.random() < (0.75 if fine else 0.5):
                sign = rng.choice((-1, 1))
                spot = line[i, :2] + aside[i] * sign * (half[i] + rng.uniform(-0.5, 0.35)) + way[i] * rng.uniform(-1.4, 1.4)
                out.append(self.boulder((*spot, float(level[i]) + 0.02), rng.uniform(0.35, 1.0) * np.array((1.2, 1, 0.8)), 500 + 60 * number + i, 7 if fine else 5, 5 if fine else 3, 0.6))
        c, t = together(out)
        c[:, :3] -= origin(f"stream_{number}")
        return c, t

    # ---- Bridges

    def across(self, at):
        """The way over the stream there, its width, and its water's height."""
        line = stream(1.0)
        i = np.hypot(*(line[:, :2] - at).T).argmin()
        way = unit(line[min(i + 1, len(line) - 1), :2] - line[max(i - 1, 0), :2])
        return np.array([-way[1], way[0]]), line[i, 2], line[i, 3]

    def footbridge(self, fine):
        """Two trunks, planks across them, and a rail of poles, that rises a little in the middle."""
        side, wide, level = self.across(BRIDGE)
        o = origin("footbridge")
        half, wood, grey = wide / 2 + 2.4, self.k.surface("planks_grey"), np.array(self.k.colour("planks_grey"))
        bark = self.k.surface("bark")
        up = lambda x: level - o[2] + 0.75 + 0.35 * (1 - (x / half) ** 2)
        out = []
        for y in (-0.5, 0.5):
            at = np.linspace(-half, half, 5 if fine else 3)
            for a, b in zip(at[:-1], at[1:]):
                out += self.log((a, y, up(a) - 0.16), (b, y, up(b) - 0.16), 0.13, 7 if fine else 5, bark, None, self.k.colour("bark"))
        count = 30 if fine else 6
        step = 2 * half / count
        for i in range(count):
            x = -half + (i + 0.5) * step
            out += self.box((x - step * 0.46, x + step * 0.46), (-0.72, 0.72), (up(x) - 0.03, up(x) + 0.025), wood, grey * self.k.rng.uniform(0.8, 1.15), sees=0.85)
        for y in (-0.68, 0.68):
            posts = np.linspace(-half + 0.2, half - 0.2, 5)
            for x in posts:
                out += self.beam((x, y, up(x) - 0.25), (x, y, up(x) + 1.05), 0.10, wood, grey * 0.95)
            for a, b in zip(posts[:-1], posts[1:]):
                for high in (1.0, 0.55):
                    out += self.beam((a, y, up(a) + high), (b, y, up(b) + high), 0.075, wood, grey * 1.05)
            if fine:
                out += self.beam((posts[1], y, up(posts[1]) + 0.1), (posts[2], y, up(posts[2]) + 0.95), 0.06, wood, grey) + self.beam((posts[3], y, up(posts[3]) + 0.1), (posts[2], y, up(posts[2]) + 0.95), 0.06, wood, grey)
        for x in (-half + 0.1, half - 0.1):
            out += self.box((x - 0.55, x + 0.55), (-0.95, 0.95), (-1.0, up(half) - 0.2), self.k.surface("stone_rubble"), self.k.colour("vineyard_stone", 0.9))
        return moved(together(out), turn=float(np.arctan2(side[1], side[0])))

    def road_bridge(self, fine):
        """A stone arch, by which the village's street crosses the stream."""
        side, wide, level = self.across(ROAD_BRIDGE)
        o = origin("bridge")
        z0, half, stone, paint = level - o[2], wide / 2 + 0.4, self.k.surface("stone_rubble"), self.k.colour("vineyard_stone")
        reach, crown, deep = half + 5.0, z0 + 1.75, 2.6
        road = lambda x: crown + 0.25 - (crown + 0.25 - 0.10) * (abs(x) / reach) ** 1.6
        arch = [(half * np.cos(q), z0 - 0.4 + 1.75 * np.sin(q)) for q in np.linspace(np.pi, 0, 9 if fine else 7)]
        xs = [-reach, *(x for x, _ in arch), reach]
        lower = [-0.8, *(z for _, z in arch), -0.8]
        out = []
        for a, b, za, zb in zip(xs[:-1], xs[1:], lower[:-1], lower[1:]):
            if a == -reach or b == reach:
                za = zb = -0.8
            for y, order in ((-deep, 1), (deep, -1)):
                c = [(a, y, za), (b, y, zb), (b, y, road(b) + 0.75), (a, y, road(a) + 0.75)][::order]
                out.append(self.face(c, stone, paint, sees=0.85))
                c = [(a, y * 0.86, road(a)), (b, y * 0.86, road(b)), (b, y * 0.86, road(b) + 0.75), (a, y * 0.86, road(a) + 0.75)][::-order]
                out.append(self.face(c, stone, paint, sees=0.7))
            out.append(self.face([(a, -deep, road(a) + 0.76), (b, -deep, road(b) + 0.76), (b, -deep * 0.86, road(b) + 0.76), (a, -deep * 0.86, road(a) + 0.76)], self.k.surface("stone_steps"), self.k.colour("limestone", 0.75), sees=0.95))
            out.append(self.face([(a, deep * 0.86, road(a) + 0.76), (b, deep * 0.86, road(b) + 0.76), (b, deep, road(b) + 0.76), (a, deep, road(a) + 0.76)], self.k.surface("stone_steps"), self.k.colour("limestone", 0.75), sees=0.95))
            out.append(self.face([(a, -deep * 0.86, road(a)), (b, -deep * 0.86, road(b)), (b, deep * 0.86, road(b)), (a, deep * 0.86, road(a))], self.k.surface("concrete_stained"), self.k.colour("farm_track"), None, 0.85))
        for (a, za), (b, zb) in zip(arch[:-1], arch[1:]):
            out.append(self.face([(a, deep, za), (b, deep, zb), (b, -deep, zb), (a, -deep, za)], stone, np.array(paint) * 0.7, sees=0.35))
        return moved(together(out), turn=float(np.arctan2(side[1], side[0])))

    def culvert(self, fine):
        """Where the stream goes below the track: a wall of stone with a dark arch."""
        line = stream()
        way = line[-1, :2] - line[-3, :2]
        z0 = line[-1, 3] - origin("culvert")[2]
        stone, paint, half, high = self.k.surface("stone_rubble"), self.k.colour("smithy_stone"), 1.5, 1.3
        arch = [(half * np.cos(q), z0 - 0.3 + high * np.sin(q)) for q in np.linspace(np.pi, 0, 7)]
        out = [self.face([(x, -0.02, z) for x, z in arch][::-1], self.plain, (0.02, 0.02, 0.02), sees=0.2)]
        xs, top = [-4.2, *(x for x, _ in arch), 4.2], z0 + 1.5
        low = [-0.8, *(z for _, z in arch), -0.8]
        for i, (a, b, za, zb) in enumerate(zip(xs[:-1], xs[1:], low[:-1], low[1:])):
            if i in (0, len(xs) - 2):
                za = zb = -0.8
            if b - a > 0.01:
                out.append(self.face([(a, -0.12, za), (b, -0.12, zb), (b, -0.12, top), (a, -0.12, top)], stone, paint, sees=0.75))
        out += self.box((-4.35, 4.35), (-0.25, 0.4), (top, top + 0.16), self.k.surface("stone_steps"), self.k.colour("stone_steps"), sees=0.9)
        out.append(self.face([(4.2, 0.4, -0.8), (-4.2, 0.4, -0.8), (-4.2, 0.4, top), (4.2, 0.4, top)], stone, paint, sees=0.8))
        return moved(together(out), turn=float(np.arctan2(way[1], way[0]) - np.pi / 2))

    # ---- Houses, front to -y

    def pane(self, x, z, y, wide, high, fine, shutters=None, side=None):
        """A window. `side` turns it to a gable: -1 looks to -x and 1 to +x, and then `x` is the wall's place and `y` is along it."""
        frame, glass = self.k.colour("wood_white", 0.85), self.k.colour("glass")
        out = []

        def flat(a, b, low, top, off, sheet, colour, sees=0.85):
            if side is None:
                c = [(a, y - off, low), (b, y - off, low), (b, y - off, top), (a, y - off, top)]
            elif side < 0:
                c = [(x - off, b, low), (x - off, a, low), (x - off, a, top), (x - off, b, top)]
            else:
                c = [(x + off, a, low), (x + off, b, low), (x + off, b, top), (x + off, a, top)]
            out.append(self.face(c, sheet, colour, sees=sees))

        middle = x if side is None else y
        flat(middle - wide / 2 - 0.1, middle + wide / 2 + 0.1, z - 0.1, z + high + 0.1, 0.03, self.plain, frame)
        flat(middle - wide / 2, middle + wide / 2, z, z + high, 0.05, self.glass, glass)
        if fine:
            flat(middle - 0.035, middle + 0.035, z, z + high, 0.07, self.plain, frame)
            flat(middle - wide / 2, middle + wide / 2, z + 0.62 * high, z + 0.62 * high + 0.06, 0.07, self.plain, frame)
        if shutters is not None:
            for s in (-1, 1):
                near = middle + s * (wide / 2 + 0.12)
                a, b = sorted((near, near + s * wide * 0.5))
                flat(a, b, z - 0.06, z + high + 0.06, 0.06, self.planks, shutters)
        return out

    def roofed(self, x, y, eaves, ridge, roof, over, fine):
        """Two slopes with the ridge along x, tiles on top, boards below, and a line of ridge tiles."""
        sheet, colour = roof
        middle, fall = (y[0] + y[1]) / 2, (ridge - eaves) / ((y[1] - y[0]) / 2)
        out, x0, x1, thick = [], x[0] - over * 0.6, x[1] + over * 0.6, 0.16
        for edge, sign in ((y[0] - over, 1), (y[1] + over, -1)):
            low = eaves - fall * over
            c = [(x0, edge, low), (x1, edge, low), (x1, middle, ridge), (x0, middle, ridge)][::sign]
            out.append(self.face(c, sheet, colour, sees=0.96))
            wood = self.k.colour("planks_grey", 0.7)
            out.append(self.face([(a, b, h - thick) for a, b, h in c[::-1]], self.dark_planks, wood, sees=0.3))
            out.append(self.face([(x0, edge, low - thick), (x1, edge, low - thick), (x1, edge, low), (x0, edge, low)][::sign], self.dark_planks, wood, sees=0.8))
            for at, turn in ((x0, sign), (x1, -sign)):
                out.append(self.face([(at, middle, ridge - thick), (at, edge, low - thick), (at, edge, low), (at, middle, ridge)][::turn], self.dark_planks, wood, sees=0.8))
        if fine:
            out += self.box((x0, x1), (middle - 0.13, middle + 0.13), (ridge - 0.06, ridge + 0.09), sheet, np.array(colour) * 0.85, sees=0.95)
        return out

    def walls(self, x, y, low, eaves, ridge, sheet, colour):
        middle = (y[0] + y[1]) / 2
        out = self.box(x, y, (low, eaves), sheet, colour, top=False)
        out.append(self.face([(x[0], y[1], eaves), (x[0], y[0], eaves), (x[0], middle, ridge)], sheet, colour, sees=0.85))
        out.append(self.face([(x[1], y[0], eaves), (x[1], y[1], eaves), (x[1], middle, ridge)], sheet, colour, sees=0.85))
        return out

    def timbers(self, x, y, low, eaves, ridge):
        """Beams on both gables and along the front, of a timbered house."""
        beam, colour = self.k.surface("timber_beam"), self.k.colour("timber_tarred")
        middle, out = (y[0] + y[1]) / 2, []

        def strip(a, b, thick=0.2):
            """On one of the walls, from one place to another."""
            a, b = np.array(a, float), np.array(b, float)
            n = np.array([0, -1.0, 0]) if a[1] == b[1] == y[0] else np.array([0, 1.0, 0]) if a[1] == b[1] == y[1] else np.array([np.sign(a[0]), 0, 0])
            side = unit(np.cross(n, b - a)) * thick / 2
            a, b = a + n * 0.035, b + n * 0.035
            out.append(self.face([a - side, b - side, b + side, a + side], beam, colour, sees=0.85, normal=n))

        for wall in y:
            for z in (low, eaves - 0.12):
                strip((x[0], wall, z), (x[1], wall, z))
            for at in np.linspace(x[0] + 0.12, x[1] - 0.12, 7):
                strip((at, wall, low), (at, wall, eaves))
            strip((x[0] + 0.1, wall, low), (x[0] + (x[1] - x[0]) / 6, wall, eaves)), strip((x[1] - 0.1, wall, low), (x[1] - (x[1] - x[0]) / 6, wall, eaves))
        for at in x:
            for z in (low, eaves):
                strip((at, y[0], z), (at, y[1], z))
            for share in (-0.6, -0.2, 0.2, 0.6):
                strip((at, middle + share * (y[1] - middle), low), (at, middle + share * (y[1] - middle), eaves + (1 - abs(share)) * (ridge - eaves) - 0.1))
        return out

    def house(self, kind, seed, fine):
        rng, k = np.random.default_rng(7000 + seed), self.k
        clay = [(k.surface("tiles_clay"), k.colour(name)) for name in ("tile_red", "tile_red_dark", "tile_red_pale", "tiles_clay", "tile_red_dark")]
        slate = [(k.surface("tiles_slate"), k.colour(name)) for name in ("slate", "slate_pale")]
        flat = [(k.surface("tiles_flat"), k.colour("tile_brown", 1.2)), (k.surface("tiles_mossy"), k.colour("tiles_mossy"))]
        roof = [*clay, *clay, *slate, *flat][rng.integers(14)]
        roof = (roof[0], np.array(roof[1]) * rng.uniform(0.85, 1.12))
        paint = np.array(k.colour(("paint_chalk", "paint_cream", "paint_ivory", "paint_cream", "paint_sand", "paint_ochre", "paint_white", "paint_rose")[rng.integers(8)], rng.uniform(0.82, 0.98)))
        wall = k.surface(("plaster_rough", "plaster_smooth", "plaster_worn")[rng.integers(3)])
        shutters = k.colour(("wood_green", "wood_grey", "wood_red", "door_brown")[rng.integers(4)])
        shutters = shutters if rng.random() < 0.7 else None
        rubble, plinth = k.surface("stone_rubble"), k.colour("vineyard_stone", 0.9)
        out, foot_ = [], -1.6
        size = {"farm": (15.0, 9.4, 5.4, 10.2), "house": (10.4, 8.2, 4.9, 9.2), "cottage": (8.6, 6.8, 2.9, 6.6), "barn": (14.0, 9.6, 4.6, 9.4), "wing": (12.2, 8.2, 5.0, 9.4)}[kind]
        w, d, eaves, ridge = np.array(size) * rng.uniform(0.94, 1.07, 4)
        x, y = (-w / 2, w / 2), (-d / 2, d / 2)
        if kind == "barn":
            # Stone below, planks above, and a gate that a cart fits through.
            out += self.box(x, y, (foot_, 1.5), rubble, plinth, top=False)
            out += self.walls(x, y, 1.5, eaves, ridge, self.dark_planks, k.colour("planks_grey", rng.uniform(0.75, 1.0)))
            out += self.roofed(x, y, eaves, ridge, roof, 0.6, fine)
            for wall_y, order in ((y[0] - 0.05, 1), (y[1] + 0.05, -1)):
                out.append(self.face([(-1.9, wall_y, 0.05), (1.9, wall_y, 0.05), (1.9, wall_y, 3.7), (-1.9, wall_y, 3.7)][::order], self.planks, k.colour("door_brown", 1.2), sees=0.8))
            return out
        timbered = kind in ("farm", "house") and rng.random() < 0.38
        out += self.box((x[0] - 0.06, x[1] + 0.06), (y[0] - 0.06, y[1] + 0.06), (foot_, 0.55), rubble, plinth, top=False)
        out += self.walls(x, y, 0.5, eaves, ridge, wall, paint)
        if timbered:
            out += self.timbers(x, y, 2.75, eaves, ridge)
            shutters = None
        out += self.roofed(x, y, eaves, ridge, roof, 0.55, fine)
        storeys = (0.95, 3.35) if eaves > 4 else (0.95,)
        count = max(2, int(w / 3.0))
        spots = np.linspace(x[0] + 1.5, x[1] - 1.5, count)
        door = rng.integers(count)
        for wall_y, sign in ((y[0], 1), (y[1], -1)):
            for z in storeys:
                for i, at in enumerate(spots):
                    if sign > 0 and i == door and z < 1:
                        out.append(self.face([(at - 0.65, wall_y - 0.09, -0.1), (at + 0.65, wall_y - 0.09, -0.1), (at + 0.65, wall_y - 0.09, 2.45), (at - 0.65, wall_y - 0.09, 2.45)], self.plain, k.colour("paint_trim", 0.8), sees=0.8))
                        out.append(self.face([(at - 0.5, wall_y - 0.11, -0.1), (at + 0.5, wall_y - 0.11, -0.1), (at + 0.5, wall_y - 0.11, 2.2), (at - 0.5, wall_y - 0.11, 2.2)], self.planks, k.colour(("door_green", "door_brown", "door_red")[rng.integers(3)], 1.3), sees=0.8))
                        continue
                    if sign > 0 or i != door:
                        parts = self.pane(at, z, y[0], 0.95, 1.25, fine, shutters)
                        # Those at the back are the front's, turned round.
                        out += parts if sign > 0 else [moved(part, turn=np.pi) for part in parts]
        for side, at in ((-1, x[0]), (1, x[1])):
            for z in storeys:
                for along in (-d / 4, d / 4):
                    out += self.pane(at, z, along, 0.9, 1.2, fine, shutters, side)
            out += self.pane(at, eaves + 0.9 if eaves > 4 else eaves + 0.6, 0, 0.75, 0.95, fine, None, side)
        # One or two chimneys, beside the ridge.
        for at in ([x[0] + w * 0.25, x[1] - w * 0.2] if kind == "farm" else [x[0] + w * rng.uniform(0.25, 0.75)]):
            brick = k.surface("brick_old")
            out += self.box((at - 0.42, at + 0.42), (0.3, 1.0), (ridge - 1.6, ridge + 1.0), brick, k.colour("brick_brown", 1.2), sees=0.9)
            if fine:
                out += self.box((at - 0.5, at + 0.5), (0.22, 1.08), (ridge + 0.85, ridge + 1.0), self.k.surface("stone_steps"), k.colour("stone_steps"), sees=0.9)
        if rng.random() < 0.45 and kind != "cottage":
            # A window in the roof, with a small roof of its own.
            fall = (ridge - eaves) / (d / 2)
            for at in ((-w / 5, w / 5) if kind == "farm" else (0,)):
                z = eaves + 0.75
                front = y[0] + 0.75 / fall - 0.05
                back = front + 1.35 / fall
                out += self.box((at - 0.75, at + 0.75), (front, back), (z - 0.2, z + 1.3), wall, paint, top=False, sees=0.85)
                out += self.pane(at, z + 0.12, front, 0.85, 0.95, fine)
                out.append(self.face([(at - 1.0, front - 0.25, z + 1.2), (at + 1.0, front - 0.25, z + 1.2), (at + 1.0, back + 0.5, z + 1.2 + 0.28 * fall), (at - 1.0, back + 0.5, z + 1.2 + 0.28 * fall)], roof[0], roof[1], sees=0.95))
        if kind == "wing":
            # A lower part at the back, whose ridge goes across.
            sub = self.walls((-4.0, 4.0), (-2.9, 2.9), foot_, 3.4, 6.4, wall, paint * 0.95) + self.roofed((-4.0, 4.0), (-2.9, 2.9), 3.4, 6.4, roof, 0.45, fine)
            for z, at in ((1.0, -1.6), (1.0, 1.4)):
                sub += self.pane(at, z, -2.9, 0.95, 1.2, fine, shutters)
            out += [moved(part, (w * 0.22, d / 2 + 3.4, 0), np.pi / 2) for part in sub]
        if fine and rng.random() < 0.6:
            # Wood for the stove along a wall.
            out += self.box((x[1] - 3.4, x[1] - 1.0), (y[1] + 0.05, y[1] + 0.6), (-0.3, 1.3), self.k.surface("bark"), k.colour("bark", 1.1), sees=0.7)
        return out

    def houses(self, name, fine):
        o = origin("houses_" + name)
        centres = np.array(list(GROUPS.values()), float)
        mine, out = list(GROUPS).index(name), []
        for number, (x, y, turn, kind) in enumerate(HOUSES):
            if np.hypot(*(centres - (x, y)).T).argmin() == mine:
                low = float(land(x, y))
                out.append(moved(together(self.house(kind, number, fine)), np.array([x, y, low]) - o, np.radians(turn)))
        return together(out)

    def church(self, fine):
        """A nave with a choir, and a tower with a pointed roof of slate, 33 m high. The tower looks to -x."""
        k = self.k
        wall, paint = k.surface("plaster_rough"), np.array(k.colour("paint_chalk", 0.95))
        stone, trim = k.surface("stone_dressed"), k.colour("sandstone")
        slate, dark = k.surface("tiles_slate"), k.colour("slate")
        foot_, out = -1.8, []
        x, y = (-8.0, 11.0), (-5.0, 5.0)
        out += self.box((x[0] - 0.12, x[1] + 0.12), (y[0] - 0.12, y[1] + 0.12), (foot_, 0.9), stone, trim, top=False)
        out += self.walls(x, y, 0.8, 8.2, 14.6, wall, paint)
        out += self.roofed(x, y, 8.2, 14.6, (k.surface("tiles_clay"), k.colour("tile_red_dark")), 0.5, fine)
        # The choir: half an octagon, with a roof to one point.
        ring = [(11.0, -3.8), (14.0, -3.8), (16.6, -1.5), (16.6, 1.5), (14.0, 3.8), (11.0, 3.8)]
        for (ax, ay), (bx, by) in zip(ring[:-1], ring[1:]):
            out.append(self.face([(ax, ay, foot_), (bx, by, foot_), (bx, by, 7.0), (ax, ay, 7.0)], wall, paint))
            grow = lambda px, py: (11 + (px - 11) * 1.09, py * 1.10, 6.8)
            out.append(self.face([grow(ax, ay), grow(bx, by), (11.6, 0, 11.6)], slate, dark, sees=0.95))

        def arched(at, wide, low, high, face_y, sign, steps):
            """A window with a pointed top, in a wall that looks to -y or +y."""
            for grow, off, sheet, colour in ((0.22, 0.04, stone, trim), (0.0, 0.07, self.glass, k.colour("glass", 1.3))):
                w, top = wide / 2 + grow, high + grow
                c = [(at - w, low - grow), (at + w, low - grow), (at + w, top - 1.1 * w)] + [(at + w * np.cos(q), top - 1.1 * w + 1.1 * w * np.sin(q)) for q in np.linspace(0, np.pi, steps)[1:-1]] + [(at - w, top - 1.1 * w)]
                c = [(px, face_y - sign * off, pz) for px, pz in c]
                out.append(self.face(c if sign > 0 else c[::-1], sheet, colour, sees=0.85))

        for face_y, sign in ((y[0], 1), (y[1], -1)):
            for at in (-4.6, -0.2, 4.2, 8.6):
                arched(at, 1.25, 2.6, 6.8, face_y, sign, 7 if fine else 5)
            for at in (-7.6, -2.4, 2.0, 6.4, 10.6):
                near, far = sorted((face_y - sign * 0.95, face_y))
                out += self.box((at - 0.4, at + 0.4), (near, far), (foot_, 5.6), stone, trim)
        # The tower, with a clock on three sides and openings for the bells.
        t = 3.3
        tx = -8.0 - t + 0.6
        out += self.box((tx - t - 0.15, tx + t + 0.15), (-t - 0.15, t + 0.15), (foot_, 1.3), stone, trim, top=False)
        out += self.box((tx - t, tx + t), (-t, t), (1.2, 19.6), wall, paint, top=False)
        for z in (7.2, 13.4, 19.4):
            out += self.box((tx - t - 0.14, tx + t + 0.14), (-t - 0.14, t + 0.14), (z, z + 0.32), stone, trim, sees=0.9)
        for sx in (-1, 1):
            for sy in (-1, 1):
                out += self.box((tx + sx * t - 0.28, tx + sx * t + 0.28), (sy * t - 0.28, sy * t + 0.28), (foot_, 19.5), stone, trim, sees=0.85)
        sides = []
        for bell in (-1.05, 1.05):
            for grow, off, sheet, colour in ((0.2, 0.04, stone, trim), (0, 0.07, self.dark_planks, k.colour("planks_grey", 0.35))):
                w = 0.6 + grow
                sides.append(self.face([(bell - w, -t - off, 14.6 - grow), (bell + w, -t - off, 14.6 - grow), (bell + w, -t - off, 17.3), (bell, -t - off, 18.4 + grow), (bell - w, -t - off, 17.3)], sheet, colour, sees=0.8))
        ring = [(1.05 * np.cos(q), -t - 0.06, 11.4 + 1.05 * np.sin(q)) for q in np.arange(12) * np.pi / 6]
        sides.append(self.face(ring, self.plain, k.colour("wood_white"), sees=0.9))
        for q, long in ((0.6, 0.85), (2.3, 0.6)):
            way, off = np.array([np.sin(q), 0, np.cos(q)]), np.array([np.cos(q), 0, -np.sin(q)]) * 0.07
            m = np.array([0, -t - 0.09, 11.4])
            sides.append(self.face([m - off, m + off, m + off + way * long, m - off + way * long][::-1], self.plain, (0.1, 0.1, 0.1), sees=0.9, normal=(0, -1, 0)))
        for q in range(4):
            out += [moved(part, (tx, 0, 0), q * np.pi / 2) for part in sides]
        # The roof goes from four sides to eight.
        low = [(tx + sx * (t + 0.45), sy * (t + 0.45), 19.6) for sx, sy in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
        eight = [(tx + 2.15 * np.cos(q), 2.15 * np.sin(q), 23.4) for q in np.arange(8) * np.pi / 4 + np.pi / 8 + np.pi]
        for i in range(4):
            a, b = low[i], low[(i + 1) % 4]
            c, d = eight[(2 * i + 1) % 8], eight[(2 * i + 2) % 8]
            out.append(self.face([a, b, d, c], slate, dark, sees=0.95))
            out.append(self.face([a, c, eight[2 * i % 8]], slate, dark, sees=0.95))
        for i in range(8):
            out.append(self.face([eight[i], eight[(i + 1) % 8], (tx, 0, 33.0)], slate, dark, sees=0.98))
        out += self.beam((tx, 0, 32.6), (tx, 0, 35.0), 0.12, k.surface("steel_painted"), k.colour("iron")) + self.beam((tx, -0.55, 34.2), (tx, 0.55, 34.2), 0.10, k.surface("steel_painted"), k.colour("iron"))
        # A porch on the side of the street, with the door.
        out += [moved(part, (3.0, -6.3, 0), 0) for part in self.walls((-1.7, 1.7), (-1.4, 1.4), foot_, 3.0, 4.6, wall, paint) + self.roofed((-1.7, 1.7), (-1.4, 1.4), 3.0, 4.6, (slate, dark), 0.3, fine)]
        out.append(self.face([(2.2, -7.76, -0.1), (3.8, -7.76, -0.1), (3.8, -7.76, 2.5), (2.2, -7.76, 2.5)], self.planks, k.colour("door_brown", 1.2), sees=0.7))
        # The wall around the churchyard, in steps with the slope.
        c, t_ = moved(together(out), turn=np.radians(CHURCH[2]))
        out, o = [(c, t_)], origin("church")
        yard = [(-19, -13), (-2, -14.5), (1.2, -14.5), None, (5.0, -14.5), (22, -12.5), (23, 11.5), (-19, 12.5), (-19, -13)]
        turn = np.radians(CHURCH[2])
        for a, b in zip(yard[:-1], yard[1:]):
            if a is None or b is None:
                continue
            count = max(1, int(np.hypot(b[0] - a[0], b[1] - a[1]) / (4.5 if fine else 9)))
            for i in range(count):
                ends = [np.array(a) + (np.array(b) - a) * j / count for j in (i, i + 1)]
                world = [np.array([np.cos(turn) * e[0] - np.sin(turn) * e[1], np.sin(turn) * e[0] + np.cos(turn) * e[1]]) for e in ends]
                z = max(float(land(*(w + o[:2]))) for w in world) - o[2]
                way = world[1] - world[0]
                block = together(self.box((0, np.hypot(*way)), (-0.24, 0.24), (-1.4, 1.15), k.surface("stone_dry"), k.colour("vineyard_stone"), sees=0.8))
                out.append(moved(block, (*world[0], z), float(np.arctan2(way[1], way[0]))))
        return together(out)


def make(k):
    v = Valley(k)
    kinds = {"spur": [v.spur(0.7, (0, 0.1, 0.85))] * 2 + [v.spur(1.1, (0, 0.12, 0.9))], "turf": [v.turf(3.5)] * 2 + [v.turf(6.0)],
             "water": [v.falls(True)] * 2 + [v.falls(False)], "pool": [v.pool(True)] + [v.pool(False)] * 2, "culvert": [v.culvert(True)] * 3,
             "footbridge": [v.footbridge(True), v.footbridge(False), v.footbridge(False)], "bridge": [v.road_bridge(True), v.road_bridge(False), v.road_bridge(False)]}
    for i in range(6):
        kinds[f"stream_{i}"] = [v.reach_of(i, True)] + [v.reach_of(i, False)] * 2
    for name in GROUPS:
        near, far = v.houses(name, True), v.houses(name, False)
        kinds["houses_" + name] = [near, far, far]
    kinds["church"] = [v.church(True), v.church(False), v.church(False)]
    return kinds
