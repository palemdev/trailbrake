"""Makes sky.images, the photographed sky of the quality "photo", from one that has no sun in it.

    blender -b --factory-startup --disable-autoexec -P tools/photo/sky.py -- unpack SKY.exr SKY.npy
    python3 -I tools/photo/sky.py pack SKY.npy SKY.json OUT.images

SKY.json has what the sun gave before it was taken out, and what the sky gives level ground: {"sun": [r, g, b], "sky": [..]}.
backend/include/tb_backend.h says what is in the file, under TB_IMAGES_SKY. It prints the light that game/photo has.
"""
import json
import multiprocessing
import struct
import sys

import numpy as np

SIDE = 4096
TURN = 10.8  # degrees about the vertical, which bring its sun to where ours is at 15:00
SUN_UP = 7 / 11  # the height of our sun then, as a sine
STRONGER = 1.4  # than the photograph's sun, which stood higher
BRIGHT = 2.9  # what white level ground is then, in the units of the tone curve
GROUND = np.array([0.115, 0.125, 0.060])  # what the land throws back, below the horizon


def unpack(source, out):
    import bpy

    image = bpy.data.images.load(source)
    width, height = image.size
    pixels = np.empty(width * height * 4, np.float32)
    image.pixels.foreach_get(pixels)
    np.save(out, pixels.reshape(height, width, 4)[:, :, :3])


def halved(a):
    return 0.25 * (a[0::2, 0::2] + a[1::2, 0::2] + a[0::2, 1::2] + a[1::2, 1::2])


def directions(side):
    """Of each pixel of the octahedron."""
    at = (np.arange(side, dtype=np.float32) + 0.5) / side * 2 - 1
    x, y = np.meshgrid(at, at)
    z = 1 - np.abs(x) - np.abs(y)
    fold = np.maximum(-z, 0)
    d = np.stack([x - np.where(x >= 0, fold, -fold), y - np.where(y >= 0, fold, -fold), z], -1)
    return d / np.linalg.norm(d, axis=-1, keepdims=True)


class Sky:
    """The photograph in ever smaller sizes. Its rows go from straight down to straight up."""

    def __init__(self, whole):
        self.sizes = [whole]
        while self.sizes[-1].shape[0] > 16:
            self.sizes.append(halved(self.sizes[-1]))

    def look(self, d, size=0):
        """Smoothly between four pixels."""
        a = self.sizes[size]
        height, width = a.shape[:2]
        # As Blender looks into it: x is at the left edge, and -x in the middle.
        around = np.arctan2(d[..., 1], d[..., 0]) + np.radians(TURN)
        x = (-around / (2 * np.pi)) % 1.0 * width - 0.5
        y = np.clip((np.arcsin(np.clip(d[..., 2], -1, 1)) / np.pi + 0.5) * height - 0.5, 0, height - 1.001)
        i, j = np.floor(x).astype(int), np.floor(y).astype(int)
        t, u = (x - i)[..., None].astype(np.float32), (y - j)[..., None].astype(np.float32)
        low = a[j, i % width] * (1 - t) + a[j, (i + 1) % width] * t
        high = a[j + 1, i % width] * (1 - t) + a[j + 1, (i + 1) % width] * t
        return low * (1 - u) + high * u


def blurred(sky, side, rough, count=192):
    """As a surface of this roughness mirrors it, looked at from straight above."""
    normal = directions(side).reshape(-1, 3)
    a2 = max(rough * rough, 1e-3) ** 2
    out = np.zeros_like(normal)
    weights = np.zeros((len(normal), 1), np.float32)
    up = np.where(np.abs(normal[:, 2:]) < 0.9, [[0, 0, 1.0]], [[1.0, 0, 0]])
    right = np.cross(up, normal)
    right /= np.linalg.norm(right, axis=1, keepdims=True)
    ahead = np.cross(normal, right)
    height = sky.sizes[0].shape[0]
    for k in range(count):
        share, turn = (k + 0.5) / count, 2 * np.pi * ((k * 0.6180339887) % 1)
        up_by = np.sqrt((1 - share) / (1 + (a2 - 1) * share))  # of the half vector
        aside = np.sqrt(1 - up_by * up_by)
        half = right * (aside * np.cos(turn)) + ahead * (aside * np.sin(turn)) + normal * up_by
        d = 2 * up_by * half - normal
        facing = 2 * up_by * up_by - 1
        if facing <= 0:
            continue
        chance = a2 / (np.pi * ((up_by * up_by) * (a2 - 1) + 1) ** 2) / 4
        wide = np.sqrt(1 / (count * chance))  # the angle that this sample stands for
        size = int(np.clip(np.log2(max(wide * height / np.pi, 1)), 0, len(sky.sizes) - 1))
        out += sky.look(d, size) * facing
        weights += facing
    return (out / weights).reshape(side, side, 3)


def dull(sky, side):
    """What a dull surface gets that looks that way."""
    a = sky.sizes[-3]
    height, width = a.shape[:2]
    up = ((np.arange(height) + 0.5) / height - 0.5) * np.pi
    around = -(np.arange(width) + 0.5) / width * 2 * np.pi - np.radians(TURN)
    d = np.stack([np.cos(up)[:, None] * np.cos(around), np.cos(up)[:, None] * np.sin(around), np.repeat(np.sin(up)[:, None], width, 1)], -1)
    share = (np.cos(up)[:, None] * (np.pi / height) * (2 * np.pi / width) / np.pi)[..., None]
    light = (a * share).reshape(-1, 3)
    return (np.maximum(directions(side).reshape(-1, 3) @ d.reshape(-1, 3).T, 0) @ light).reshape(side, side, 3)


WEIGHTS = np.array([0, 4, 9, 13, 17, 21, 26, 30, 34, 38, 43, 47, 51, 55, 60, 64])


def packed(image):
    """BC6H without signs, in modes 13 (12 bits, and 8 for the difference) and 11 (10 bits each)."""
    side = image.shape[0]
    if side < 4:
        image = np.repeat(np.repeat(image, 4 // side, 0), 4 // side, 1)
        side = 4
    n = side // 4
    half = np.clip(image, 0, 60000).astype(np.float16).view(np.uint16).astype(np.float32)
    blocks = half.reshape(n, 4, n, 4, 3).transpose(0, 2, 1, 3, 4).reshape(-1, 16, 3) * 64 / 31  # as the card counts, to 65535
    middle = blocks.mean(1, keepdims=True)
    away = blocks - middle
    axis = np.full((len(blocks), 3), 0.577, np.float32)
    spread = np.einsum("nki,nkj->nij", away, away)
    for _ in range(6):
        axis = np.einsum("nij,nj->ni", spread, axis) + 1e-6
        axis /= np.linalg.norm(axis, axis=1, keepdims=True)
    along = np.einsum("nki,ni->nk", away, axis)
    ends = [middle[:, 0] + axis * along.min(1)[:, None], middle[:, 0] + axis * along.max(1)[:, None]]
    out = np.zeros((len(blocks), 2), np.uint64)
    fine = np.ones(len(blocks), bool)
    best = None
    for bits in (12, 10):
        most = (1 << bits) - 1
        step = 65536 >> bits
        first, last = (np.clip(np.round(end / step - 0.5), 0, most).astype(np.int64) for end in ends)
        # A step apart, so that what lies between two numbers can be told.
        same = first == last
        last = np.where(same & (blocks.max(1) > (last + 0.5) * step) & (last < most), last + 1, last)
        first = np.where(same & (first == last) & (first > 0), first - 1, first)
        low, high = (np.where(e == 0, 0, np.where(e == most, 65535, e * step + step // 2)) for e in (first, last))
        shown = (low[:, None] * (64 - WEIGHTS)[None, :, None] + high[:, None] * WEIGHTS[None, :, None] + 32) >> 6
        off = ((blocks[:, :, None] - shown[:, None]) ** 2).sum(-1)
        index = off.argmin(-1)
        swap = index[:, 0] > 7
        first, last = np.where(swap[:, None], last, first), np.where(swap[:, None], first, last)
        index = np.where(swap[:, None], 15 - index, index)
        if bits == 12:
            fits = ((last - first >= -128) & (last - first <= 127)).all(1)
            best = (first, last, index, fits)
        else:
            f12, l12, i12, fits = best
            words = np.zeros((len(blocks), 128), np.uint8)

            def put(at, values, count, which):
                for b in range(count):
                    words[which, at + b] = (values[which] >> b) & 1

            put(0, np.full(len(blocks), 0x0B), 5, fits)
            put(0, np.full(len(blocks), 0x03), 5, ~fits)
            for c in range(3):
                put(5 + 10 * c, f12[:, c] & 1023, 10, fits)
                put(35 + 10 * c, (l12 - f12)[:, c] & 255, 8, fits)
                put(43 + 10 * c, f12[:, c] >> 11 & 1, 1, fits)
                put(44 + 10 * c, f12[:, c] >> 10 & 1, 1, fits)
                put(5 + 10 * c, first[:, c], 10, ~fits)
                put(35 + 10 * c, last[:, c], 10, ~fits)
            both = np.where(fits[:, None], i12, index)
            everything = np.ones(len(blocks), bool)
            put(65, both[:, 0], 3, everything)
            for k in range(1, 16):
                put(68 + 4 * (k - 1), both[:, k], 4, everything)
            out = np.packbits(words, axis=1, bitorder="little")
    return out.tobytes()


def digest(data):
    total = 0xCBF29CE484222325
    for (word,) in struct.iter_unpack("<Q", data):
        total = (total ^ word) * 0x9E3779B97F4A7C15 & 0xFFFFFFFFFFFFFFFF
        total ^= total >> 32
    return total


def write(path, kind, side, layers, data):
    """As `write_images` in game/scenery/src/all/images.rs."""
    with open(path, "wb") as file:
        file.write(struct.pack("<6IQ", 0x4D494254, 1, kind, side, layers, 0, digest(data)) + data)


shared = None


def one_size(size):
    side = SIDE >> size
    if size < 3:
        image = np.empty((side, side, 3), np.float32)
        d = directions(side)
        for row in range(0, side, 256):
            image[row : row + 256] = shared.look(d[row : row + 256], size)
    elif size < 7:
        image = blurred(shared, side, ((size - 2) / 5) ** 2)
    else:
        image = dull(shared, side)
    print("size", size, side, image.mean((0, 1)).round(3).tolist(), flush=True)
    return packed(image.astype(np.float32))


def pack(source, told, out):
    told = json.load(open(told))
    sun, level = np.array(told["sun"]) * STRONGER, np.array(told["sky"])
    exposure = BRIGHT / ((sun * SUN_UP + level).mean() / np.pi)
    sunlight, from_sky = sun / np.pi * exposure, level / np.pi * exposure
    ground = GROUND * (sunlight * SUN_UP + from_sky)
    whole = np.load(source) * np.float32(exposure)
    height = whole.shape[0]
    whole[: height // 2] = ground
    sky = Sky(whole)
    print("sun_colour", sunlight.round(3).tolist(), "from_above", from_sky.round(3).tolist(), "from_below", ground.round(4).tolist())
    # Side by side, since each takes one core for a while. They share the photograph.
    global shared
    shared = sky
    sizes = list(range(int(np.log2(SIDE)) + 1))
    with multiprocessing.get_context("fork").Pool(6) as pool:
        parts = pool.map(one_size, sizes, 1)
    write(out, 4, SIDE, 1, b"".join(parts))


if __name__ == "__main__":
    words = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else sys.argv[1:]
    {"unpack": unpack, "pack": pack}[words[0]](*words[1:])
