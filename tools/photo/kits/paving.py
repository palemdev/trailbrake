"""What lies in the streets of the Möwenkai: kerbstones, gutters of small stones, drains, manhole covers, and patches of asphalt where somebody dug.

The cobbles themselves are the ground's sheets, and not from here. All of this lies within 5 cm of the ground. A shape stands upright wherever
it is, so its pieces come leaning along x: `edge_+04` rises 4 cm for each m. `leaning` has the one that fits best. What looks the same from both
ends leans up only, and is turned round where the ground falls. The steps are so coarse that no end is more than 1.5 cm too high or too low.
"""
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, shape, together

LONG = 1.5  # of a piece of kerb or gutter in m
SHEET = 3.0  # of gutter that a sheet shows, in m: twice the same, so that pieces of half of it fit together
GUTTER, STONE = 0.375, 0.14  # how wide they are
HIGH = 0.035  # the kerb, above the ground
FLAT = 0.014  # what lies on the ground, above it
# Colours of colours.txt, in light: these sheets are painted, so nothing multiplies them.
IRON, DARK, CONCRETE = np.array([0.090, 0.086, 0.080]), np.array([0.012, 0.012, 0.012]), np.array([0.175, 0.155, 0.122])
DUST = np.array([0.150, 0.130, 0.100])


# The size in m along x and y of what lies there alone.
SHORT = {"cover_ribs": (0.8, 0.8), "cover_filled": (0.8, 0.8), "drain": (0.5, 0.34)}
# How far each goes on leaning, in cm for each m, and in which steps. Gutters lie in steep lanes too.
LEANS = {"edge": (8, 2), "runnel": (24, 2), "wide": (8, 2), "drain": (8, 2), "cover_ribs": (8, 4), "cover_filled": (8, 4)}


def leaning(name, slope):
    """The name of the piece for a slope, as a part of 1, how much it really leans, and whether it has to be turned round for that."""
    most, step = LEANS[name]
    cm = int(np.clip(round(slope * 100 / step) * step, -most, most))
    turned = name != "edge" and cm < 0
    return f"paving/{name}_{abs(cm) if turned else cm:+03d}", cm / 100, turned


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
    high = round(SIDE * GUTTER / SHEET)
    begin = 240
    stones = smaller(stones[begin : begin + 4 * high], high, SIDE // 2)
    stones = np.tile(stones, (1, 2, 1))
    stones *= np.array([0.120, 0.111, 0.097]) / stones.mean((0, 1))
    # Water has left silt in the middle, and more of it here than there.
    y = np.abs(np.arange(high) / high - 0.5)[:, None]
    # It has to meet itself at the ends of the piece.
    wave = np.cos(np.arange(SIDE) / SIDE * 4 * np.pi)[None]
    silt = np.clip(0.55 - 1.5 * y + 0.12 * wave, 0, 1)[..., None] * 0.55
    out.put("gutter", 0, 0, stones * (1 - silt) + 0.5 * DUST * silt, np.ones((high, SIDE)))
    out.put("cover_ribs", 0, 160, *round_cover(rng, 440, False))
    out.put("cover_filled", 450, 160, *round_cover(rng, 440, True))
    out.put("drain", 410, 610, *grating(rng, 400))
    out.number = k.add_sheet(coded(np.clip(out.colour, 0, 1)), out.cover[..., None])
    return out


def of_asphalt(k):
    """A patch, 2.6 by 1.3 m."""
    k.dice(42)
    out, rng = Sheet(), k.rng
    scan = light(k.squared("clean_asphalt", "Diffuse.jpg")[..., :3])
    scan = scan / scan.mean((0, 1)) * np.array([0.125, 0.118, 0.107])
    high = 512
    x, y = np.meshgrid(np.arange(SIDE), np.arange(high))
    from_edge = np.minimum(np.minimum(x, SIDE - 1 - x), np.minimum(y, high - 1 - y)) / SIDE * 2.6
    # A saw has cut it, and pieces have broken off since.
    ragged = from_edge - 0.012 - 0.035 * np.clip(noise(rng, high, SIDE, 28) - 0.45, 0, 1) * 2
    cover = np.clip(ragged / 0.006 + 0.5, 0, 1)
    colour = scan[:high] * (0.75 + 0.5 * noise(rng, high, SIDE, 170))[..., None]
    tar = np.clip(1 - np.abs(ragged - 0.018) / 0.018, 0, 1) * np.clip(noise(rng, high, SIDE, 60) * 2.4 - 0.6, 0, 0.85)
    colour = colour * (1 - tar[..., None]) + np.array([0.035, 0.034, 0.033]) * tar[..., None]
    dust = np.clip((noise(rng, high, SIDE, 110) - 0.45) * 1.8, 0, 0.45)[..., None]
    out.put("patch", 0, 0, colour * (1 - dust) + 0.9 * DUST * dust, cover)
    out.number = k.add_sheet(coded(np.clip(out.colour, 0, 1)), out.cover[..., None])
    return out


# ---- The shapes

def lying(sheet, name, wide, deep, z, y=0.0, sees=0.92, share=1.0):
    """A picture of a sheet flat on the ground, or the first `share` of it."""
    u0, v0, u1, v1 = sheet.at[name]
    u1 = u0 + (u1 - u0) * share
    x0, x1, y0, y1 = -wide / 2, wide / 2, y - deep / 2, y + deep / 2
    return shape([(x0, y0, z), (x1, y0, z), (x1, y1, z), (x0, y1, z)], [(u0, v1), (u1, v1), (u1, v0), (u0, v0)], (0, 0, 1.0), sees, (1, 1, 1), sheet.number, 1, [[0, 1, 2], [0, 2, 3]])


def leaned(one, slope):
    corners = one[0].copy()
    corners[:, 2] += slope * corners[:, 0]
    return corners, one[1]


def kerb(s, fine, y0=0.0):
    """Stones of granite, each of which has settled a little. The rounded edge is to the front. The sheet of granite has the joints of a wall."""
    stone, out = s.k.surface("concrete_clean"), []
    count = 2 if fine else 1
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


def gutter(iron, y=0.0):
    return lying(iron, "gutter", LONG, GUTTER, FLAT, y, share=LONG / SHEET)


def edge(s, iron, slope, fine):
    """What is between a street and its pavement: the gutter to the front, and the kerb behind it."""
    return leaned(together([gutter(iron, -GUTTER / 2)] + kerb(s, fine)), slope)


def make(k):
    # Here and not above, since the places read this file's numbers without Blender.
    from lib.solids import Solids, low

    s, iron, asphalt = Solids(k), of_iron(k), of_asphalt(k)
    flat = {"runnel": gutter(iron), "wide": lying(asphalt, "patch", 2.6, 1.3, FLAT + 0.004)}
    flat |= {name: lying(iron, name, *size, FLAT + 0.006) for name, size in SHORT.items()}
    out = {}
    for name, (most, step) in LEANS.items():
        for cm in range(-most if name == "edge" else 0, most + 1, step):
            at = cm / 100
            out[f"{name}_{cm:+03d}"] = low(lambda fine: edge(s, iron, at, fine)) if name == "edge" else [leaned(flat[name], at)] * 2 + [None]
    return out
