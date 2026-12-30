"""Makes the shared surfaces of surfaces.txt: python -I tools/photo/surfaces.py SCANS OUT [NAME...]. All take about 40 s with four threads.

Writes NN.raw for each, 1024x1024 RGBA as FORMATS.md says: as bright as AS_IT_IS on average, also in each colour, with the
height as alpha. OUT/overview.jpg shows each of them nine times beside its name, in its colour of colours.txt. What is missing in SCANS is fetched from
the addresses of sources.txt, and a file whose SHA-256 differs is refused.

Whatever has a direction stands upright: planks, seams, grain. Only boards_level lies.
"""

import hashlib
import io
import sys
import urllib.request
import zipfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw
from scipy.ndimage import gaussian_filter, gaussian_filter1d
from scipy.signal import find_peaks

HERE, SCANS, OUT, ONLY = Path(__file__).resolve().parent, Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:]
SIDE = 1024
AS_IT_IS = 0.2  # as in backend/shaders/light.glsl
BRIGHTNESS = np.array((0.2126, 0.7152, 0.0722), np.float32)
ROWS = [line.split() for line in (HERE / "surfaces.txt").read_text().splitlines() if line and line[0] != "#"]
COLOURS = {line.split()[0]: [float(x) for x in line.split()[1:4]] for line in (HERE / "colours.txt").read_text().splitlines() if line and line[0] != "#"}
SOURCES = [line.split() for line in (HERE / "sources.txt").read_text().splitlines() if line and line[0] != "#"]


# ---- Reading


def fetched(source):
    name, address, wanted = source
    path = SCANS / name
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        request = urllib.request.Request(address, headers={"User-Agent": "asset-catalogue-lookup/1.0"})
        data = urllib.request.urlopen(request, timeout=300).read()
    else:
        data = path.read_bytes()
    if hashlib.sha256(data).hexdigest() != wanted:
        sys.exit(f"{path} isn't the file of sources.txt")
    if not path.exists():
        path.write_bytes(data)


def picture(scan, kind, mode):
    """A scan's picture, from the folder or, with a capital, from ambientCG's archive."""
    if scan[0].isupper():
        with zipfile.ZipFile(SCANS / scan / f"{scan}.zip") as pack:
            ending = {"Diffuse": "_Color.jpg", "Displacement": "_Displacement.jpg"}[kind]
            data = io.BytesIO(pack.read(next(n for n in pack.namelist() if n.endswith(ending))))
    else:
        data = SCANS / scan / f"{kind}.jpg"
    image = Image.open(data)
    if mode == "L" and image.mode != "L":
        image = image.getchannel(0)
    return np.asarray(image.convert(mode).resize((SIDE, SIDE), Image.BOX), np.float32) / 255


def scan(name, wide=1, lying=False):
    """Its colour in light and its height, `wide` times beside and above each other. `lying`: a quarter turn."""
    raw = picture(name, "Diffuse", "RGB")
    colour = np.where(raw <= 0.04045, raw / 12.92, ((raw + 0.055) / 1.055) ** 2.4)
    both = np.dstack([colour, picture(name, "Displacement", "L")]).astype(np.float32)
    if lying:
        both = np.rot90(both).copy()
    print(f"{name} is {' '.join(f'{x:.3f}' for x in both[..., :3].mean((0, 1)))}")
    if wide > 1:
        small = both.reshape(SIDE // wide, wide, SIDE // wide, wide, 4).mean((1, 3))
        both = np.tile(small, (wide, wide, 1))
    return both[..., :3], both[..., 3]


# ---- Changing. All of it goes on over the edge, so that no seam comes.


def blurred(x, across, down=None):
    down = across if down is None else down
    return gaussian_filter(x, (down, across) + (0,) * (x.ndim - 2), mode="wrap")


def cloud(seed, across, down=None):
    """Noise around 0 with a spread of 1, whose bumps are about so many pixels wide and high."""
    x = blurred(np.random.default_rng(seed).normal(size=(SIDE, SIDE)).astype(np.float32), across, down)
    return (x - x.mean()) / x.std()


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def calm(colour, pale=1.0, contrast=1.0, even=0.0, reach=110):
    """`pale`: how much stays of its colours. `even`: how much goes of spots larger than `reach`, which one would see again and again."""
    colour = colour / colour.mean((0, 1))
    light = (colour @ BRIGHTNESS)[..., None]
    colour = np.maximum(light + (colour - light) * pale, 1e-3)
    if even:
        colour = colour / (blurred(colour, reach) / colour.mean((0, 1))) ** even
    return colour**contrast


def level(high, over=60):
    """Without its large bumps, which don't show on a wall but take the range from the small ones."""
    return high - blurred(high, over)


def stirred(colour, high, seed, wide=60):
    """Takes other parts of the scan here and there, so that its copies aren't alike. Only for what has no pattern."""
    here, both = smooth(-0.25, 0.25, cloud(seed, wide))[..., None], np.dstack([colour, high])
    dice = np.random.default_rng(seed)
    for _ in range(2):
        other = np.roll(both, dice.integers(100, 900, 2), (0, 1))
        both = both * here + other * (1 - here)
        here = smooth(-0.25, 0.25, cloud(seed + 100, wide))[..., None]
    return both[..., :3], both[..., 3]


def shuffled(colour, high, seed, least, lying=False, by_colour=False):
    """Slides each plank along its length by itself. They are at least `least` pixels wide, with a dark gap between."""
    both = np.dstack([colour, high])
    if lying:
        both = both.transpose(1, 0, 2)
    line = both[..., :3].mean((0, 2)) if by_colour else both[..., 3].mean(0)
    line = line - gaussian_filter1d(line, least / 2, mode="wrap")
    three = np.tile(-line, 3)
    gaps = [g - SIDE for g in find_peaks(three, distance=least, prominence=0.6 * line.std())[0] if SIDE <= g < 2 * SIDE]
    dice, out = np.random.default_rng(seed), both.copy()
    for a, b in zip(gaps, gaps[1:] + [gaps[0] + SIDE]):
        columns = np.arange(a, b) % SIDE
        out[:, columns] = np.roll(both[:, columns], dice.integers(0, SIDE), 0) * (*[dice.uniform(0.9, 1.1)] * 3, 1)
    if lying:
        out = out.transpose(1, 0, 2)
    return out[..., :3], out[..., 3]


def box(x0, y0, x1, y1, soft=5):
    """1 inside, over the edge too if x1 or y1 is beyond it."""
    inside = np.zeros((SIDE, SIDE), np.float32)
    inside[np.ix_(np.arange(y0, y1) % SIDE, np.arange(x0, x1) % SIDE)] = 1
    return np.clip(blurred(inside, soft / 2), 0, 1)[..., None]


def from_scan(name, wide=1, lying=False, stir=0, over=60, planks=None, by_colour=False, own=0.0, copy=(), dim=(), most=9.0, dirt=0.0, **how):
    """`own`: how much of the height comes from the colour, where the scan's own height misses what one sees.
    What would catch the eye in each copy of the sheet: `copy` covers a box with what is so many pixels beside and below it,
    and `dim` makes one darker. `most`: nothing is brighter than so many times the average."""
    colour, high = scan(name, wide, lying)
    for *where, x, y in copy:
        here = box(*where, soft=3)
        colour = colour * (1 - here) + np.roll(colour, (-y, -x), (0, 1)) * here
        high = high * (1 - here[..., 0]) + np.roll(high, (-y, -x), (0, 1)) * here[..., 0]
    for *where, share in dim:
        colour = colour * (1 - box(*where) * (1 - share))
    if stir:
        colour, high = stirred(colour, high, stir)
    if planks:
        colour, high = shuffled(colour, high, 5, *planks, by_colour=by_colour)
    high = level(high, over)
    if own:
        light = level(np.sqrt(colour @ BRIGHTNESS), 20)
        high = high / high.std() * (1 - own) + light / light.std() * own
    colour = np.minimum(calm(colour, **how), most)
    if dirt:
        colour = colour * grey(1 + dirt * (0.5 * cloud(41, 60, 90) - 0.7 * np.clip(cloud(42, 3, 110), 0, 3)))
    return colour, high


# ---- Drawing


def lines(points_of, count, seed, spare=1):
    """A picture of `count` lines that go on over its edges: points_of gives points, brightness and width."""
    image, dice = Image.new("F", (SIDE, SIDE)), np.random.default_rng(seed)
    pen = ImageDraw.Draw(image)
    for _ in range(count):
        points, bright, wide = points_of(dice)
        for x in range(-spare, spare + 1):
            for y in range(-spare, spare + 1):
                moved = points + (x * SIDE, y * SIDE)
                if (moved.max(0) >= -wide).all() and (moved.min(0) < SIDE + wide).all():
                    pen.line([tuple(p) for p in moved], fill=float(bright), width=int(wide), joint="curve")
    return np.asarray(image)


def scratch(dice):
    start, way, long = dice.uniform(0, SIDE, 2), dice.uniform(0, 7), dice.uniform(15, 130)
    bent = way + dice.normal(0, 0.15)
    middle = start + 0.5 * long * np.array((np.cos(way), np.sin(way)))
    return np.array([start, middle, middle + 0.5 * long * np.array((np.cos(bent), np.sin(bent)))]), dice.uniform(0.3, 1), 1


def every(count, wide, soft=1.5, shift=0.0, along=1):
    """1 on `count` straight lines over the sheet, `wide` pixels wide. along=1: upright."""
    far = np.abs((np.arange(SIDE) + 0.5) / SIDE * count - shift - np.round((np.arange(SIDE) + 0.5) / SIDE * count - shift)) * SIDE / count
    line = 1 - smooth(wide / 2 - soft / 2, wide / 2 + soft / 2, far)
    return np.broadcast_to(line[None] if along else line[:, None], (SIDE, SIDE)).astype(np.float32)


def grey(light):
    return np.repeat(np.maximum(light, 0.02)[..., None], 3, -1).astype(np.float32)


def sheet_roof(seams, seed, **how):
    """Sheet metal with standing seams, each strip with a tone of its own, over the streaks of a weathered scan."""
    colour, high = scan("blue_plaster_weathered")
    tones = np.random.default_rng(seed).normal(0, 0.05, seams)[((np.arange(SIDE) + 0.5) / SIDE * seams).astype(int)]
    seam, beside = every(seams, 9, 3), every(seams, 34, 30)
    colour = calm(colour, **how) * grey((1 + tones) * (1 + 0.05 * cloud(seed, 5, 90)) * (1 - 0.22 * (beside - seam)) * (1 + 0.12 * seam))
    # The cross joints are folded flat, and not at one height.
    for strip in range(seams):
        where = slice(strip * SIDE // seams, (strip + 1) * SIDE // seams)
        y = int(np.random.default_rng(seed + strip).uniform(0, SIDE - 8))
        colour[y : y + 3, where] *= 0.72
        colour[y + 3 : y + 6, where] *= 1.1
    return colour, seam + 0.02 * cloud(seed + 1, 40) + 0.01 * level(high) / high.std()


def roof_metal():
    return sheet_roof(4, 21, pale=0.10, contrast=0.45, even=0.6)


def copper_green():
    return sheet_roof(4, 31, pale=0.75, contrast=0.8, even=0.5)


def steel_painted():
    high = level(picture("Plastic010", "Displacement", "L"))
    marks = blurred(lines(scratch, 130, 3), 0.5)
    runs = np.clip(cloud(4, 2.5, 120), 0, 3)
    light = 1 + 0.025 * cloud(1, 90) + 0.02 * cloud(2, 14, 50) - 0.022 * runs + 0.012 * cloud(5, 1) + 0.10 * marks
    return grey(light), high / high.std() + 0.5 * cloud(6, 3) - 2 * marks


def cloth():
    colour, high = scan("rough_linen", 4)
    light = 1 + 0.06 * cloud(1, 110, 150) + 0.05 * cloud(2, 12, 60) - 0.05 * np.clip(cloud(3, 25), 0, 3)
    return calm(colour, 0.2, 0.9) * grey(light), level(high) / high.std() + 0.7 * cloud(4, 45, 90)


def rope_net():
    """A heap of fishing nets: nets of twisted twine, one over the other, each turned and pulled another way."""
    dice = np.random.default_rng(7)
    y, x = np.mgrid[0:SIDE, 0:SIDE].astype(np.float32) / SIDE
    light, high = np.full((SIDE, SIDE), 0.10, np.float32), np.zeros((SIDE, SIDE), np.float32)
    for turn, ((a, b), (c, d)) in enumerate([((9, 5), (-6, 10)), ((3, 12), (11, -4)), ((10, -7), (6, 9)), ((-2, 9), (10, 3)), ((7, 7), (-8, 6))]):
        bent_x, bent_y = 0.020 * cloud(50 + turn, 70) + 0.004 * cloud(60 + turn, 18), 0.020 * cloud(70 + turn, 70) + 0.004 * cloud(80 + turn, 18)
        u, v, tone = x + bent_x, y + bent_y, dice.uniform(0.75, 1.25)
        for p, q in ((a, b), (c, d)):
            across = u * p + v * q
            far = (across - np.round(across)) * SIDE / np.hypot(p, q)
            along = (u * -q + v * p) / np.hypot(p, q) * SIDE
            twine = np.sqrt(np.clip(1 - (far / 6.5) ** 2, 0, 1))
            twist = 0.72 + 0.28 * np.sin((along + far * 1.4) / 9 * 2 * np.pi)
            here = twine > 0.15
            light = np.where(here, tone * twist * (0.45 + 0.55 * twine) * (0.62 + 0.095 * turn), light * (1 - 0.35 * np.exp(-((far / 10) ** 2))))
            high = np.where(here, turn + twine + 0.2 * twist, high)
        both = [(u * p + v * q - np.round(u * p + v * q)) * SIDE / np.hypot(p, q) for p, q in ((a, b), (c, d))]
        knot = np.clip(1 - (both[0] ** 2 + both[1] ** 2) / 12.0**2, 0, 1)
        light, high = np.where(knot > 0, tone * (0.5 + 0.6 * knot) * (0.62 + 0.095 * turn), light), np.where(knot > 0, turn + 1 + 0.6 * knot, high)
    faded = 1 + 0.10 * cloud(9, 60)
    return grey(light * faded), high


def rubber_old():
    colour, high = scan("Rubber004", 2)
    colour, high = stirred(colour, high, 3)
    marks = blurred(lines(scratch, 260, 8), 0.7)
    dust = np.clip(0.5 + 0.3 * cloud(9, 30) + 0.3 * cloud(10, 6), 0, 2)
    return calm(colour, 0.4, 0.5) * grey(0.95 + 0.07 * dust + 0.35 * marks) * (1 + dust[..., None] * (0.02, 0.0, -0.03)), high / high.std() - 1.5 * marks


def plastic_worn():
    colour, high = scan("Plastic002")
    return calm(colour, 0.2, 0.16, 0.8) * grey(1 + 0.03 * cloud(1, 100)), level(high)


def hull_paint():
    """Plates of 2 m by 4 m, welded, with paint rolled over old rust that runs down from the seams."""
    level_seam = np.maximum(every(2, 4, 3, along=0), 0)
    upright = np.where(np.arange(SIDE)[:, None] < SIDE // 2, every(1, 4, 3, 0.2), every(1, 4, 3, 0.7))
    weld = np.maximum(level_seam, upright)
    y = (np.arange(SIDE)[:, None] % (SIDE // 2)) / (SIDE // 2)
    runs = np.clip(cloud(12, 2.2, 45) - 1.1, 0, 2) * np.exp(-y * 4) + 0.25 * np.clip(cloud(13, 6, 60) - 1.4, 0, 2)
    rust = np.clip(runs + 0.8 * weld * np.clip(cloud(14, 14) - 0.4, 0, 1), 0, 1)[..., None]
    paint = grey(1 + 0.04 * cloud(15, 60) + 0.02 * cloud(18, 9) + 0.008 * cloud(16, 1) - 0.015 * np.clip(cloud(19, 7, 120), 0, 3) - 0.10 * weld)
    ribs = every(8, 30, 30)
    return paint * (1 - 0.75 * rust) + 0.75 * rust * np.array((0.95, 0.50, 0.28), np.float32), weld + 0.25 * cloud(17, 50) - 0.25 * ribs


def weed():
    """Bladder wrack and gut weed that hang from a quay when the water is low."""
    dice, image = np.random.default_rng(5), Image.new("RGB", (SIDE, SIDE), (22, 24, 12))
    height = Image.new("L", (SIDE, SIDE))
    pen, mark = ImageDraw.Draw(image), ImageDraw.Draw(height)
    where = cloud(6, 22)
    for turn in range(5200):
        root, long, wide = dice.uniform(0, SIDE, 2), dice.uniform(40, 170), dice.uniform(2.5, 8)
        green = where[int(root[1]), int(root[0])] + dice.normal(0, 0.5) > 0.9
        if green:
            wide *= 0.45
        base = np.array((96, 118, 34) if green else (104, 84, 38)) * dice.uniform(0.45, 1.25) * (0.55 + 0.45 * turn / 5200)
        t = np.linspace(0, 1, 9)
        sway, bend = dice.uniform(-20, 20), dice.uniform(0, 6)
        line = np.stack([root[0] + sway * t + 7 * np.sin(bend + 5 * t), root[1] + long * t], -1)
        for dx in (-SIDE, 0, SIDE):
            for dy in (-SIDE, 0):
                moved = line + (dx, dy)
                if moved[:, 0].max() < -9 or moved[:, 0].min() > SIDE + 9 or moved[:, 1].max() < 0:
                    continue
                for i in range(8):
                    w = wide * (1 - 0.6 * t[i])
                    a, b, colour = tuple(moved[i]), tuple(moved[i + 1]), base * (0.75 + 0.45 * t[i])
                    pen.line([a, b], fill=tuple(int(c) for c in colour), width=max(1, round(w)))
                    mark.line([a, b], fill=int(40 + 215 * turn / 5200 * (0.8 + 0.2 * t[i])), width=max(1, round(w)))
                    if not green and w > 4:
                        pen.line([a, b], fill=tuple(int(min(c * 1.35, 255)) for c in colour), width=1)
                if not green and wide > 5:
                    for i in (3, 5):
                        cx, cy = moved[i] + (wide * 0.6, 0)
                        pen.ellipse([cx - 3, cy - 4, cx + 3, cy + 4], fill=tuple(int(min(c * 1.25, 255)) for c in base))
    raw = np.asarray(image, np.float32) / 255
    return calm(blurred(raw**2.2, 0.6) + 0.002, pale=0.7, contrast=0.8), blurred(np.asarray(height, np.float32), 0.8)


def plaster_grooved():
    """Plaster with joints drawn into it as if it were stone: blocks of 0.4 m by 0.8 m over 2.4 m."""
    colour, high = scan("painted_plaster_wall")
    row = (np.arange(SIDE) * 6 // SIDE)[:, None]
    joint = np.maximum(every(6, 9, 5, along=0), np.where(row % 2, every(3, 9, 5), every(3, 9, 5, 0.5)))
    below = np.roll(joint, 7, 0) - joint
    return calm(colour, 0.7, 1.1, 0.4) * grey(1 - 0.28 * joint - 0.05 * np.clip(below, 0, 1)), 0.03 * level(high) / high.std() - joint


def roof_felt():
    """Strips of 1 m that overlap, stuck with tar."""
    colour, high = scan("granular_concrete")
    colour, high = stirred(colour, high, 4)
    edge = every(3, 5, 3)
    step = ((np.arange(SIDE) / SIDE * 3 + 0.5) % 1)[None]
    tar = np.roll(every(3, 16, 8), 9, 1) * smooth(-0.3, 0.6, cloud(23, 3, 14))
    light = (1 + 0.04 * cloud(20, 40) + 0.04 * cloud(21, 7, 50)) * (1 - 0.35 * edge) * (1 - 0.30 * tar)
    return calm(colour, 0.5, 0.8, 0.8) * grey(light), 0.8 * (1 - step) + 0.08 * cloud(22, 30) + 0.05 * level(high) / high.std()


def stone_steps():
    """Worn stone without joints, as steps have all lengths."""
    colour, high = scan("granular_concrete")
    colour, high = stirred(colour, high, 6)
    spots = calm(scan("brushed_concrete_2")[0], 0.8, 1.0, 0.6)
    return calm(colour, 0.8, 1.1, 0.8) * spots * grey(1 + 0.05 * cloud(7, 40)), level(high, 6) / level(high, 6).std() + 0.4 * cloud(8, 14)


MADE = {
    "plaster_rough": lambda: from_scan("white_plaster_02", 2, stir=2, over=8, own=0.5, even=0.9, reach=60, contrast=0.9),
    "plaster_smooth": lambda: from_scan("painted_plaster_wall", even=0.3),
    "plaster_worn": lambda: from_scan("worn_mossy_plasterwall", stir=3, pale=0.6, contrast=0.55, even=0.6),
    "brick_old": lambda: from_scan("medieval_red_brick", pale=0.9, even=0.9, reach=60),
    "brick_painted": lambda: from_scan("painted_brick", pale=0.12, contrast=0.6, even=0.8, reach=60, over=40),
    "brick_dark": lambda: from_scan("brick_wall_10", copy=[(698, 564, 720, 586, -40, 0), (654, 482, 674, 500, -30, 0)], pale=0.7, contrast=0.6, even=0.5),
    "stone_dressed": lambda: from_scan("seaworn_sandstone_brick", contrast=1.2, even=0.5),
    "stone_rubble": lambda: from_scan("castle_wall_varriation", pale=0.6, contrast=0.9, even=0.5),
    "stone_dry": lambda: from_scan("castle_wall_slates", dim=[(129, 436, 244, 556, 0.5)], pale=0.6, contrast=0.9, even=0.8),
    "stone_steps": stone_steps,
    "concrete_clean": lambda: from_scan("concrete_wall_007", even=0.7),
    "concrete_stained": lambda: from_scan("concrete_wall_006", over=20, own=0.4, pale=0.7, contrast=0.9, even=0.7, reach=70),
    "tiles_clay": lambda: from_scan("roof_09", pale=0.75, contrast=0.8, even=0.6, over=120),
    "tiles_slate": lambda: from_scan("grey_roof_tiles_02", copy=[(394, 490, 422, 518, 0, 27)], pale=0.7, contrast=0.9, even=0.7),
    "roof_metal": roof_metal,
    "copper_green": copper_green,
    "steel_painted": steel_painted,
    "steel_chipped": lambda: from_scan("PaintedMetal010", pale=0.85, contrast=0.6),
    "rust": lambda: from_scan("Rust006", pale=0.8, contrast=0.8, even=0.7),
    "steel_corrugated": lambda: from_scan("box_profile_metal_sheet", pale=0.4, contrast=0.8, even=0.6, over=200, most=1.15, dirt=0.05),
    "container": lambda: from_scan("container_side", pale=0.6, even=0.4, over=200, dirt=0.05),
    "planks_raw": lambda: from_scan("wooden_planks", lying=True, planks=(45,), pale=0.6, even=0.4),
    "planks_grey": lambda: from_scan("brown_planks_03", 2, planks=(40,), by_colour=True, over=12, own=0.4, pale=0.8, even=0.5),
    "planks_painted": lambda: from_scan("green_rough_planks", lying=True, planks=(120,), over=25, own=0.3, pale=0.3, contrast=0.6, even=0.5),
    "timber_beam": lambda: from_scan("rough_wood", 2, stir=9, over=12, own=0.6, pale=0.8, even=0.6),
    "bark": lambda: from_scan("bark_willow_02", even=0.5),
    "cloth": cloth,
    "rope_net": rope_net,
    "rubber_old": rubber_old,
    "plastic_worn": plastic_worn,
    "hull_paint": hull_paint,
    "weed": weed,
    "brick_new": lambda: from_scan("red_brick", pale=0.8, even=0.9, reach=60),
    "brick_yellow": lambda: from_scan("yellow_brick", pale=0.7, contrast=0.8, even=0.5),
    "brick_whitewashed": lambda: from_scan("white_bricks", pale=0.4, contrast=0.5, even=0.9, reach=60),
    "brick_bands": lambda: from_scan("sandstone_brick_wall_01", pale=0.7, contrast=0.7, over=40),
    "brick_sooty": lambda: from_scan("castle_brick_07", pale=0.45, contrast=0.8, even=0.8, over=30),
    "plaster_broken": lambda: from_scan("damaged_plaster", pale=0.7, contrast=0.8, even=0.3),
    "plaster_grooved": plaster_grooved,
    "stone_granite": lambda: from_scan("japanese_stone_wall", dim=[(690, 280, 866, 402, 0.72), (965, 668, 1254, 796, 0.75), (773, 848, 955, 990, 0.75)], pale=0.8, even=0.4, over=100),
    "stone_blocks": lambda: from_scan("stone_wall_05", pale=0.7, contrast=0.8, even=0.6),
    "boards_level": lambda: from_scan("brown_planks_07", 2, planks=(70, True), by_colour=True, pale=0.8, even=0.3, over=90),
    "boards_tarred": lambda: from_scan("black_painted_planks", planks=(60,), pale=0.4, contrast=0.45, even=0.6),
    "tiles_flat": lambda: from_scan("clay_roof_tiles_03", pale=0.6, contrast=0.8, even=0.6, over=120),
    "tiles_mossy": lambda: from_scan("grey_roof_tiles", pale=0.45, contrast=0.8, even=0.8, reach=70, over=120),
    "tiles_glazed": lambda: from_scan("RoofingTiles013A", copy=[(470, 574, 552, 800, 146, 0)], pale=0.4, even=0.7, over=120),
    "roof_thatch": lambda: from_scan("ThatchedRoof001A", contrast=1.2, even=0.8, reach=70, over=30),
    "roof_felt": roof_felt,
}


# ---- Writing


def coded(light):
    light = np.clip(light, 0, 1)
    return np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055)


def kept(row):
    number, name = row[:2]
    colour, high = MADE[name]()
    for _ in range(4):  # Very bright places are cut off, which makes the rest darker.
        colour = np.clip(colour / colour.mean((0, 1)) * AS_IT_IS, 0, 1)
    low, top = np.percentile(high, 1), np.percentile(high, 99)
    sheet = np.dstack([coded(colour), np.clip((high - low) / max(top - low, 1e-6), 0, 1)])
    assert sheet.shape == (SIDE, SIDE, 4) and np.isfinite(sheet).all(), name
    (sheet * 255 + 0.5).astype(np.uint8).tofile(OUT / f"{number}.raw")


def overview():
    """Each surface three times beside and below each other, in its colour of colours.txt, and its height once."""
    tile, across = 168, 6
    wide, tall = 3 * tile + 8, 3 * tile + 24
    whole = Image.new("RGB", (across * wide, -(-len(ROWS) // across) * tall), "white")
    pen = ImageDraw.Draw(whole)
    for i, row in enumerate(ROWS):
        x, y = i % across * wide, i // across * tall
        sheet = np.fromfile(OUT / f"{row[0]}.raw", np.uint8).reshape(SIDE, SIDE, 4)
        small = sheet[..., :3].reshape(256, 4, 256, 4, 3) / 255.0
        small = np.where(small <= 0.04045, small / 12.92, ((small + 0.055) / 1.055) ** 2.4).mean((1, 3))
        small = coded(small / AS_IT_IS * COLOURS[row[1]])
        one = Image.fromarray((small * 255 + 0.5).astype(np.uint8)).resize((tile, tile), Image.LANCZOS)
        for a in range(9):
            whole.paste(one, (x + a % 3 * tile, y + 20 + a // 3 * tile))
        whole.paste(Image.fromarray(sheet[..., 3]).resize((84, 84), Image.LANCZOS), (x + 3 * tile - 84, y + 20 + 3 * tile - 84))
        pen.text((x + 4, y + 3), f"{row[0]} {row[1]}, {row[2]} m, below right its height", fill="black", font_size=13)
    whole.save(OUT / "overview.jpg", quality=90)


if {row[1] for row in ROWS} != set(MADE):
    sys.exit(f"Not both here and in surfaces.txt: {sorted({row[1] for row in ROWS} ^ set(MADE))}")
OUT.mkdir(parents=True, exist_ok=True)
with ThreadPoolExecutor(4) as pool:
    list(pool.map(fetched, SOURCES))
    list(pool.map(kept, [row for row in ROWS if not ONLY or row[1] in ONLY]))
if all((OUT / f"{row[0]}.raw").exists() for row in ROWS):
    overview()
