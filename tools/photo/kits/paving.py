"""What lies in the streets of the Möwenkai: kerbstones, gutters of small stones, drains, manhole covers, and patches of asphalt where somebody dug.

The cobbles themselves are the ground's sheets, and not from here. All of this lies within 5 cm of the ground. A shape stands upright wherever
it is, so long pieces come leaning along x: `edge_+03` rises 3 cm for each m. `SLOPES` has them all, and `leaning` the one that fits best.
"""
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, shape, together

LONG = 3.0  # of a piece of kerb or gutter in m
SLOPES = tuple(range(-9, 10, 1))  # in cm for each m
GUTTER, STONE = 0.375, 0.14  # how wide they are
HIGH = 0.035  # the kerb, above the ground
FLAT = 0.014  # what lies on the ground, above it
# Colours of colours.txt, in light: these sheets are painted, so nothing multiplies them.
IRON, DARK, CONCRETE = np.array([0.062, 0.060, 0.058]), np.array([0.012, 0.012, 0.012]), np.array([0.175, 0.155, 0.122])
DUST = np.array([0.150, 0.130, 0.100])


def leaning(name, slope):
    """The name of the piece for a slope, as a part of 1."""
    return f"paving/{name}_{int(np.clip(round(slope * 100), SLOPES[0], SLOPES[-1])):+03d}"


# ---- The sheets

def light(coded_):
    return np.where(coded_ <= 0.04045, coded_ / 12.92, ((coded_ + 0.055) / 1.055) ** 2.4)


def noise(rng, high, wide, cell):
    """0 to 1 with a mean of 0.5, smooth over `cell` pixels."""
    out, share = np.zeros((high, wide)), 0.0
    for part in range(3):
        step = max(cell / 2**part, 2)
        raw = rng.random((int(high / step) + 3, int(wide / step) + 3))
        y, x = np.arange(high) / step, np.arange(wide) / step
        i, j = y.astype(int), x.astype(int)
        u, v = (y - i)[:, None], (x - j)[None]
        u, v = u * u * (3 - 2 * u), v * v * (3 - 2 * v)
        out += 0.5**part * ((raw[i][:, j] * (1 - v) + raw[i][:, j + 1] * v) * (1 - u) + (raw[i + 1][:, j] * (1 - v) + raw[i + 1][:, j + 1] * v) * u)
        share += 0.5**part
    return np.clip(out / share, 0, 1)


def soft(x, edge):
    """1 inside, where x is below 0, and 0 outside, over `edge`."""
    return np.clip(0.5 - x / edge, 0, 1)


def worn_iron(rng, up, size):
    """Cast iron: `up` is 1 on its raised parts and 0 in the hollows, where dust lies. Feet have polished what is raised."""
    high, wide = up.shape
    big, small = noise(rng, high, wide, 90), noise(rng, high, wide, 5)
    colour = IRON * (0.45 + 0.9 * up + 0.5 * (small - 0.5))[..., None]
    rust = np.clip((big - 0.52) * 3, 0, 0.55)[..., None]
    colour = colour * (1 - rust) + np.array([0.090, 0.050, 0.030]) * rust
    dust = (np.clip(0.55 - 0.45 * up, 0, 1) * np.clip(0.35 + 1.1 * (noise(rng, high, wide, 40) - 0.35), 0, 1))[..., None]
    return colour * (1 - dust) + DUST * dust


def grid(size, across, down=None):
    """x and y in m from the middle of a picture `across` m wide and `size` pixels."""
    down = down or across
    high = round(size * down / across)
    return np.meshgrid((np.arange(size) + 0.5) / size * across - across / 2, (np.arange(high) + 0.5) / high * down - down / 2)


def round_cover(rng, size, filled):
    """0.8 m wide with its frame. Either ribs of iron all over, or an iron ring round concrete, with holes for the air."""
    x, y = grid(size, 0.8)
    r, q, e = np.hypot(x, y), np.arctan2(y, x), 0.8 / size * 1.5
    if filled:
        up = np.where(r < 0.215, 0.0, 0.85)
        colour = worn_iron(rng, up, size)
        stone = CONCRETE * (0.72 + 0.55 * noise(rng, size, size, 7) * (0.6 + 0.8 * noise(rng, size, size, 70)))[..., None]
        inside = soft(r - 0.215, e)[..., None]
        colour = colour * (1 - inside) + stone * inside
        holes = np.min([np.hypot(x - 0.262 * np.cos(a), y - 0.262 * np.sin(a)) for a in np.arange(16) * np.pi / 8], 0) - 0.013
    else:
        # Blocks in rings, those of each ring beside the gaps of the last one.
        ring = np.floor(r / 0.05)
        many = np.maximum(np.round(2 * np.pi * (ring + 0.5) * 0.05 / 0.055), 1)
        turned = (q / (2 * np.pi) * many + 0.5 * (ring % 2)) % 1
        up = soft(np.maximum(np.abs((r / 0.05) % 1 - 0.5) - 0.34, np.abs(turned - 0.5) - 0.36) * 0.05, e)
        up = np.where(r > 0.285, 0.9, up)
        colour = worn_iron(rng, up, size)
        holes = np.minimum(np.abs(np.abs(x) - 0.215) - 0.028, 9) * 1.0
        holes = np.maximum(holes, np.abs(y) - 0.011)
    colour = colour * (1 - soft(holes, e))[..., None] + DARK * soft(holes, e)[..., None]
    # The gap round the lid, and the frame.
    gap = soft(np.abs(r - 0.315) - 0.0045, e)[..., None]
    colour = colour * (1 - gap) + (0.5 * DARK + 0.25 * DUST) * gap
    return colour, soft(r - 0.392, e)


def square_cover(rng, size):
    """0.7 m wide: a lid of iron with a pattern of ribs, in a frame, for cables."""
    x, y = grid(size, 0.7)
    e = 0.7 / size * 1.5
    # Ribs that change their way from square to square.
    i, j = np.floor(x / 0.07), np.floor(y / 0.07)
    along = np.where((i + j) % 2 == 0, x, y)
    up = soft(np.abs((along / 0.0233) % 1 - 0.5) * 0.0233 - 0.0062, e)
    far = np.maximum(np.abs(x), np.abs(y))
    up = np.where((far > 0.285) | (np.abs(x) < 0.012), 0.9, up)
    colour = worn_iron(rng, up, size)
    dark = np.maximum(soft(np.abs(far - 0.312) - 0.004, e), soft(np.abs(x) - 0.003, e) * (far < 0.312))
    for a in (-1, 1):
        dark = np.maximum(dark, soft(np.maximum(np.abs(x - a * 0.16) - 0.03, np.abs(np.abs(y) - 0.24) - 0.010), e))
    return colour * (1 - dark[..., None]) + DARK * dark[..., None], soft(far - 0.342, e)


def grating(rng, size):
    """A drain, 0.5 by 0.34 m: bars across the gutter, and the dark below them."""
    x, y = grid(size, 0.5, 0.34)
    e = 0.5 / size * 1.5
    bars = soft(0.0105 - np.abs((x / 0.036) % 1 - 0.5) * 0.036, e) * (np.abs(x) < 0.198) * soft(np.abs(np.abs(y) - 0.062) - 0.048, e)
    colour = worn_iron(rng, np.full(x.shape, 0.85), size)
    # Leaves and grit have caught in some of the slots.
    full = np.clip((noise(rng, *x.shape, 60) - 0.55) * 4, 0, 0.8)[..., None]
    below = DARK * (1 - full) + 0.45 * DUST * full
    colour = colour * (1 - bars[..., None]) + below * bars[..., None]
    gap = soft(np.abs(np.maximum(np.abs(x) - 0.222, np.abs(y) - 0.142)) - 0.004, e)[..., None]
    return colour * (1 - gap) + DARK * gap, soft(np.maximum(np.abs(x) - 0.246, np.abs(y) - 0.166), e)


def small_cap(rng, size, is_oval):
    """A lid over a valve of the water or gas, 0.24 m wide."""
    x, y = grid(size, 0.24)
    e = 0.24 / size * 1.5
    r = np.hypot(np.maximum(np.abs(x) - 0.035, 0), y) + 0.025 if is_oval else np.hypot(x, y)
    edge = 0.100 if is_oval else 0.108
    up = np.where(np.abs(r - 0.045) < 0.006, 0.0, 0.8)
    colour = worn_iron(rng, up, size)
    dark = np.maximum(soft(np.abs(r - 0.078) - 0.003, e), soft(np.maximum(np.abs(x) - 0.018, np.abs(y) - 0.006), e))
    return colour * (1 - dark[..., None]) + DARK * dark[..., None], soft(r - edge, e)


class Sheet:
    """One sheet with several pictures on it, and where each of them is."""

    def __init__(self):
        self.colour, self.cover, self.at = np.tile(0.1, (SIDE, SIDE, 3)), np.zeros((SIDE, SIDE)), {}

    def put(self, name, x, y, colour, cover):
        high, wide = cover.shape
        self.colour[y : y + high, x : x + wide], self.cover[y : y + high, x : x + wide] = colour, cover
        self.at[name] = (x / SIDE, y / SIDE, (x + wide) / SIDE, (y + high) / SIDE)


def smaller(image, high, wide):
    """The mean over blocks, for sizes that divide the picture's."""
    a, b = image.shape[0] // high, image.shape[1] // wide
    return image[: high * a, : wide * b].reshape(high, a, wide, b, -1).mean((1, 3))


def of_iron(k):
    """Three rows of small stones as a gutter, 3 m long, and all that is of iron."""
    k.dice(41)
    out, rng = Sheet(), k.rng
    # The scan shows 1.5 m, so it goes twice into the 3 m. Three of its rows are 0.375 m, and begin at a joint.
    stones = light(k.pixels("cobblestone_square", "Diffuse.jpg")[..., :3])
    high = round(SIDE * GUTTER / LONG)
    begin = 240
    stones = smaller(stones[begin : begin + 4 * high], high, SIDE // 2)
    stones = np.tile(stones, (1, 2, 1))
    stones *= np.array([0.120, 0.111, 0.097]) / stones.mean((0, 1))
    # Water has left silt in the middle, and more of it here than there.
    y = np.abs(np.arange(high) / high - 0.5)[:, None]
    # It has to meet itself at the ends of the piece.
    wave = np.cos(np.arange(SIDE) / SIDE * 2 * np.pi)[None]
    silt = np.clip(0.55 - 1.5 * y + 0.12 * wave, 0, 1)[..., None] * 0.55
    out.put("gutter", 0, 0, stones * (1 - silt) + 0.5 * DUST * silt, np.ones((high, SIDE)))
    out.put("cover_ribs", 0, 160, *round_cover(rng, 440, False))
    out.put("cover_filled", 450, 160, *round_cover(rng, 440, True))
    out.put("cover_square", 0, 610, *square_cover(rng, 400))
    out.put("drain", 410, 610, *grating(rng, 400))
    out.put("cap_round", 820, 610, *small_cap(rng, 160, False))
    out.put("cap_oval", 820, 780, *small_cap(rng, 160, True))
    out.number = k.add_sheet(coded(np.clip(out.colour, 0, 1)), out.cover[..., None])
    return out


def of_asphalt(k):
    """Two patches, 2.6 m long: one 1.3 m wide, and a trench of 0.7 m."""
    k.dice(42)
    out, rng = Sheet(), k.rng
    scan = light(k.squared("clean_asphalt", "Diffuse.jpg")[..., :3])
    scan = scan / scan.mean((0, 1)) * np.array([0.088, 0.084, 0.078])
    for name, top, high in (("patch_wide", 0, 512), ("patch_trench", 540, 276)):
        x, y = np.meshgrid(np.arange(SIDE), np.arange(high))
        from_edge = np.minimum(np.minimum(x, SIDE - 1 - x), np.minimum(y, high - 1 - y)) / SIDE * 2.6
        # A saw has cut it, and pieces have broken off since.
        ragged = from_edge - 0.012 - 0.035 * np.clip(noise(rng, high, SIDE, 28) - 0.45, 0, 1) * 2
        cover = np.clip(ragged / 0.006 + 0.5, 0, 1)
        colour = scan[top : top + high] * (0.75 + 0.5 * noise(rng, high, SIDE, 170))[..., None]
        tar = np.clip(1 - np.abs(ragged - 0.018) / 0.018, 0, 1) * np.clip(noise(rng, high, SIDE, 60) * 2.4 - 0.6, 0, 0.85)
        colour = colour * (1 - tar[..., None]) + np.array([0.020, 0.020, 0.021]) * tar[..., None]
        dust = np.clip((noise(rng, high, SIDE, 110) - 0.45) * 1.8, 0, 0.45)[..., None]
        out.put(name, 0, top, colour * (1 - dust) + 0.9 * DUST * dust, cover)
    out.number = k.add_sheet(coded(np.clip(out.colour, 0, 1)), out.cover[..., None])
    return out


# ---- The shapes

def lying(sheet, name, wide, deep, z, y=0.0, sees=0.92):
    """A picture of a sheet flat on the ground."""
    u0, v0, u1, v1 = sheet.at[name]
    x0, x1, y0, y1 = -wide / 2, wide / 2, y - deep / 2, y + deep / 2
    return shape([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], [(u0, v1), (u1, v1), (u1, v0), (u0, v0)], (0, 0, 1.0), sees, (1, 1, 1), sheet.number, 1, [[0, 1, 2], [0, 2, 3]])


def leaned(one, slope):
    corners = one[0].copy()
    corners[:, 2] += slope * corners[:, 0]
    return corners, one[1]


def kerb(s, fine, y0=0.0):
    """Stones of granite, each of which has settled a little. The rounded edge is to the front."""
    stone, out = s.k.surface("stone_granite"), []
    count = 3 if fine else 1
    s.k.dice(43)
    for i in range(count):
        wide = LONG / count
        joint = 0.006 if fine else 0.0
        x0, x1 = -LONG / 2 + i * wide + joint, -LONG / 2 + (i + 1) * wide - joint
        lift, aside, tone = (s.k.rng.uniform(-0.004, 0.004), s.k.rng.uniform(-0.004, 0.004), s.k.rng.uniform(0.88, 1.10)) if fine else (0, 0, 1.0)
        a, b, z, colour = y0 + aside, y0 + aside + STONE, HIGH + lift, s.k.colour("granite", tone)
        cut = 0.018
        add = lambda *corners: out.append(s.face(corners, stone, colour, sees=0.88))
        add((x0, a + cut, z), (x1, a + cut, z), (x1, b, z), (x0, b, z))
        add((x0, a, -0.10), (x1, a, -0.10), (x1, a, z - cut), (x0, a, z - cut))
        add((x0, a, z - cut), (x1, a, z - cut), (x1, a + cut, z), (x0, a + cut, z))
        add((x1, b, -0.10), (x0, b, -0.10), (x0, b, z), (x1, b, z))
        if fine:
            add((x1, a, -0.02), (x1, b, -0.02), (x1, b, z), (x1, a + cut, z), (x1, a, z - cut))
            add((x0, b, -0.02), (x0, a, -0.02), (x0, a, z - cut), (x0, a + cut, z), (x0, b, z))
    return out


def edge(s, iron, slope, fine):
    """What is between a street and its pavement: the gutter to the front, and the kerb behind it."""
    return leaned(together([lying(iron, "gutter", LONG, GUTTER, FLAT, -GUTTER / 2)] + kerb(s, fine)), slope)


def bare_kerb(s, slope, fine):
    return leaned(together(kerb(s, fine, -STONE / 2)), slope)


def runnel(iron, slope):
    """A gutter down the middle of a lane."""
    return leaned(lying(iron, "gutter", LONG, GUTTER, FLAT), slope)


def lid(s, iron, name, wide, deep, rim, sides):
    """A cover with an edge that goes into the ground, so that on a slope it never hangs in the air."""
    out = [lying(iron, name, wide, deep, 0.024)]
    q = np.arange(sides) / sides * 2 * np.pi + (np.pi / 4 if sides == 4 else 0)
    x, y = (wide / 2 * rim * np.cos(q), deep / 2 * rim * np.sin(q)) if sides > 4 else (wide / 2 * rim * np.sign(np.cos(q)), deep / 2 * rim * np.sign(np.sin(q)))
    steel, dark = s.k.surface("rust"), s.k.colour("iron", 0.8)
    for i in range(sides):
        j = (i + 1) % sides
        out.append(s.face([(x[i], y[i], -0.06), (x[j], y[j], -0.06), (x[j], y[j], 0.0235), (x[i], y[i], 0.0235)], steel, dark, sees=0.7))
    return together(out)


def make(k):
    # Here and not above, since the places read this file's numbers without Blender.
    from lib.solids import Solids, low

    s, iron, asphalt = Solids(k), of_iron(k), of_asphalt(k)
    out = {}
    for cm in SLOPES:
        at = cm / 100
        out[f"edge_{cm:+03d}"] = low(lambda fine: edge(s, iron, at, fine))
        out[f"kerb_{cm:+03d}"] = low(lambda fine: bare_kerb(s, at, fine))
        out[f"runnel_{cm:+03d}"] = [runnel(iron, at)] * 2 + [None]
        out[f"wide_{cm:+03d}"] = [leaned(lying(asphalt, "patch_wide", 2.6, 1.3, FLAT + 0.004), at)] * 2 + [None]
        out[f"trench_{cm:+03d}"] = [leaned(lying(asphalt, "patch_trench", 2.6, 0.7, FLAT + 0.004), at)] * 2 + [None]
    for name, wide, deep, rim, sides in (("cover_ribs", 0.8, 0.8, 0.975, 14), ("cover_filled", 0.8, 0.8, 0.975, 14), ("cover_square", 0.7, 0.7, 0.975, 4),
                                         ("drain", 0.5, 0.34, 0.97, 4), ("cap_round", 0.24, 0.24, 0.89, 8), ("cap_oval", 0.24, 0.24, 0.6, 4)):
        out[name] = [lid(s, iron, name, wide, deep, rim, sides), lying(iron, name, wide, deep, 0.024), None]
    return out
