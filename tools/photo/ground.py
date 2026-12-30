"""Makes the ground's sheets of the quality "photo": python -I tools/photo/ground.py SCANS OUT GRASS FLOOR GRAVEL ASPHALT, for tools/photo/build.
The last four are names of scans. SCANS may be several folders with : between them.

00 to 07   what has happened to the road, over a stretch of eight sheets that goes round the lap several times: along the
           road from left to right, and 20 m across it from top to bottom. Red: marks of tyres. Green: how light the asphalt is,
           with 0.5 as it was. Blue: seams, cracks and the edges of patches. Alpha: dust.
08 to 11   grass, forest floor, gravel and asphalt from scans, as bright as AS_IT_IS on average, with their height as alpha.

The numbers are read as light, so what is stored is coded as the screen's.
"""

import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageFilter

sys.path.insert(0, str(Path(__file__).resolve().parent))
sys.dont_write_bytecode = True
from lib.files import Scans

SCANS, OUT, NAMES = Scans(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:7]
SIDE, SHEETS, ACROSS = 1024, 8, 20.0
AS_IT_IS = 0.2  # as in backend/shaders/light.glsl
ALONG = 49.73  # of one sheet in m, about: the shader stretches them to fit the lap
LONG = SIDE * SHEETS
rng = np.random.default_rng(11)


def coded(light):
    light = np.clip(light, 0, 1)
    return np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055)


def smooth(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


def noise(along, across, seed, octaves=4):
    """0 to 1, with bumps of so many m, and it meets itself at the end of the stretch."""
    own, total, share = np.random.default_rng(seed), np.zeros((SIDE, LONG), np.float32), 0.5
    for octave in range(octaves):
        columns = max(3, round(ALONG * SHEETS / along * 2**octave))
        rows = max(3, round(ACROSS / across * 2**octave))
        raw = own.random((rows + 1, columns)).astype(np.float32)
        raw = np.concatenate([raw[:, -2:], raw, raw[:, :2]], 1)
        wide = Image.fromarray(raw).resize((LONG, SIDE), Image.BICUBIC, box=(2, 0, columns + 2, rows + 1))
        total += share * np.asarray(wide)
        share /= 2
    return np.clip((total - 0.47) * 1.6 + 0.5, 0, 1)


def drawing():
    image = Image.new("L", (LONG, SIDE))
    return image, ImageDraw.Draw(image)


def at(along, across):
    """The pixel of a place in m along the stretch and to the left of the middle."""
    return along / ALONG * SIDE, (0.5 - across / ACROSS) * SIDE


def blurred(image, radius):
    return np.asarray(image.filter(ImageFilter.GaussianBlur(radius)), np.float32) / 255


def road():
    whole = ALONG * SHEETS
    across = (0.5 - (np.arange(SIDE) + 0.5) / SIDE)[:, None] * ACROSS
    # Marks of single cars, always two beside each other.
    marks, pen = drawing()
    for _ in range(460):
        start, long, off, drift = rng.uniform(0, whole - 60), rng.uniform(8, 55), rng.normal(0, 3.0), rng.normal(0, 1.0)
        dark, wide = int(rng.uniform(25, 150)), int(rng.integers(7, 12))
        for side in (-0.78, 0.78):
            if rng.random() < 0.25:
                continue
            t = np.linspace(0, 1, 14)
            pen.line([at(start + long * x, off + side + drift * x * x) for x in t], fill=dark, width=wide)
    streaks = 0.75 * noise(70, 0.10, 1) + 0.35 * noise(21, 0.25, 2)
    rubber = np.clip(blurred(marks, 1.2) * (0.5 + 0.6 * noise(6, 0.15, 5)) + 0.55 * np.clip(streaks - 0.42, 0, 1), 0, 1)
    # Lanes that the paver laid, each piece a little lighter or darker, and patches. None goes over the stretch's end.
    light = np.full((SIDE, LONG), 0.5, np.float32)
    for right, left in ((-10, -5.9), (-5.9, -2.0), (-2.0, 2.0), (2.0, 5.9), (5.9, 10)):
        cuts = [0, *np.sort(rng.uniform(30, whole - 30, 3)), whole]
        for a, b in zip(cuts, cuts[1:]):
            (x0, y0), (x1, y1) = at(a, left), at(b, right)
            light[int(y0) : int(y1), int(x0) : int(x1)] += rng.normal(0, 0.075)
    seams, line = drawing()
    for x in (-5.9, -2.0, 2.0, 5.9):
        line.line([at(a, x + rng.normal(0, 0.012)) for a in np.arange(0, whole + 1, 2)], fill=150, width=3)
    for _ in range(20):
        a, x, long, wide = rng.uniform(5, whole - 25), rng.uniform(-6.8, 5), rng.uniform(1.5, 14), rng.uniform(0.8, 2.6)
        (x0, y0), (x1, y1) = at(a, x + wide), at(a + long, x)
        light[int(y0) : int(y1), int(x0) : int(x1)] = 0.5 + rng.uniform(-0.24, -0.08)
        line.rectangle([x0, y0, x1, y1], outline=int(rng.uniform(60, 130)), width=1)
    # Cracks, some of them filled with tar.
    for _ in range(60):
        p, lengthwise, way = np.array([rng.uniform(8, whole - 16), rng.uniform(-7.2, 7.2)]), rng.random() < 0.7, 0.0
        points = [p]
        for _ in range(int(rng.uniform(12, 90))):
            way = way * 0.90 + rng.normal(0, 0.20)
            turned = way if lengthwise else way + np.pi / 2
            points.append(points[-1] + 0.12 * np.array([np.cos(turned), np.sin(turned)]))
        line.line([at(*q) for q in points if abs(q[1]) < 7.6 and 0 < q[0] < whole], fill=int(rng.uniform(50, 170)), width=int(rng.choice([1, 1, 2])))
    light += 0.30 * (noise(15, 6, 3) - 0.5) + 0.12 * (noise(0.7, 0.35, 4) - 0.5)
    dust = (smooth(3.5, 9.5, np.abs(across)) * 0.55 + 0.08) * (0.35 + 1.1 * noise(8, 0.8, 6))
    all_of = np.stack([rubber, light, blurred(seams, 0.7), dust], -1)
    return np.clip(all_of, 0, 1)


def kept(number, picture):
    (picture * 255 + 0.5).astype(np.uint8).tofile(OUT / f"{number:02}.raw")


def scanned(number, name, pale=1.0):
    read = lambda file, mode: np.asarray(Image.open(SCANS.file(name, file)).convert(mode).resize((SIDE, SIDE), Image.LANCZOS), np.float32) / 255
    raw = read("Diffuse.jpg", "RGB")
    colour = np.where(raw <= 0.04045, raw / 12.92, ((raw + 0.055) / 1.055) ** 2.4)
    grey = colour.mean(-1, keepdims=True)
    colour = grey + (colour - grey) * pale
    high = read("Displacement.jpg", "L")
    high = (high - np.percentile(high, 2)) / max(np.percentile(high, 98) - np.percentile(high, 2), 1e-3)
    print(name, "is", np.round(colour.mean((0, 1)), 3))
    kept(number, np.dstack([coded(colour / colour.mean((0, 1)) * AS_IT_IS), np.clip(high, 0, 1)]))


OUT.mkdir(parents=True, exist_ok=True)
with ThreadPoolExecutor(4) as pool:
    jobs = [pool.submit(scanned, number, name) for number, name in enumerate(NAMES, 8)]
    picture = road()
    for number in range(SHEETS):
        one = picture[:, number * SIDE : (number + 1) * SIDE]
        jobs.append(pool.submit(kept, number, np.dstack([coded(one[..., :3]), one[..., 3]])))
    for job in jobs:
        job.result()
