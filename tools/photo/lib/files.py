"""Files and numbers that all of tools/photo share. It needs numpy only, so Blender's Python can use it as well."""
import ast
import hashlib
import json
import os
import struct
from pathlib import Path

import numpy as np

HERE = Path(__file__).resolve().parent.parent
# What the kits may bring in place of the track's own, and its number in plants.places.
REPLACED = {"people": 1, "rails": 2, "stands": 4, "tyres": 8, "fences": 16, "windows": 32, "shops": 64, "street": 128, "boats": 256, "yards": 512,
            "beach": 1024, "gardens": 2048, "chapel": 4096, "vines": 8192}
SIDE = 1024  # of a sheet, in pixels
AS_IT_IS = 0.2  # as in backend/shaders/light.glsl
GREY = 0.4845  # the same, coded as the screen's: a shared surface that isn't there yet

# Numbers of sheets, as FORMATS.md says. Inside a kit its own sheets count from OWN on, and joining moves them.
GROUND, OWN = 12, 60
WATER, GRASS, EARTH, GRAVEL, TAR = 0, 8, 9, 10, 11

# What the game takes: game/scenery/src/all/shapes.rs, game/photo/src/all/plants.rs and FORMATS.md.
MOST_SHEETS, MOST_KINDS, MOST_CORNERS, MOST_BYTES, MOST_PLACES = 128, 512, 100_000, 60_000_000, 200_000

CORNER = np.dtype([("place", "<f4", 3), ("uv", "<u2", 2), ("normal", "i1", 3), ("sees", "u1"), ("colour", "u1", 3), ("what", "u1")])


class Wrong(Exception):
    """A mistake that the one who builds can mend. Only its words are shown."""


def table(name):
    return [line.split() for line in (HERE / name).read_text().splitlines() if line.strip() and line[0] != "#"]


def colours():
    """Those of colours.txt by name: what a surface throws back, from 0 to 1."""
    return {row[0]: tuple(map(float, row[1:4])) for row in table("colours.txt")}


def surfaces():
    """The shared surfaces of surfaces.txt: number, m of a wall in one sheet, by name."""
    return {row[1]: (int(row[0]), float(row[2])) for row in table("surfaces.txt")}


class Scans:
    """Folders with scans. A scan is taken from the first of them that has it, and `used` remembers which files were."""

    def __init__(self, folders):
        self.folders, self.used = [Path(folder).resolve() for folder in str(folders).split(":")], {}

    def find(self, *parts):
        """A file, or None."""
        for folder in self.folders:
            path = folder.joinpath(*parts)
            if path.exists():
                return path
        return None

    def file(self, *parts):
        path = self.find(*parts)
        if path is None:
            raise Wrong(f"no scan {'/'.join(map(str, parts))} in {', '.join(map(str, self.folders))}")
        self.used["/".join(map(str, parts))] = mark(path)
        return path


def mark(path):
    """Tells whether a large file is still the same, without reading it."""
    at = os.stat(path)
    return [at.st_size, at.st_mtime_ns]


def told(*paths):
    """A short name for what is in some files, or in all files of some folders."""
    every = hashlib.sha256()
    for path in map(Path, paths):
        for one in sorted(p for p in path.rglob("*") if p.is_file()) if path.is_dir() else [path]:
            every.update(str(one.name).encode() + b"\0" + hashlib.sha256(one.read_bytes()).digest())
    return every.hexdigest()[:16]


def name_of(what):
    """The same for plain values."""
    return hashlib.sha256(json.dumps(what).encode()).hexdigest()[:16]


def constants(path):
    """The plain values at the top of a script, which isn't run for that."""
    try:
        tree = ast.parse(Path(path).read_text(), str(path))
    except SyntaxError as error:
        raise Wrong(f"{path}:{error.lineno}: {error.msg}") from None
    found = {}
    for line in tree.body:
        if isinstance(line, ast.Assign) and len(line.targets) == 1 and isinstance(line.targets[0], ast.Name):
            try:
                found[line.targets[0].id] = ast.literal_eval(line.value)
            except ValueError:
                pass
    return found


# ---- What a kit has made: a folder with kit.npz, kit.images, and made.json, which says from what

def keep_kit(folder, kinds):
    """`kinds` has three shapes for each name, from near to far, each its corners and triangles, or None."""
    arrays = {"names": np.array(list(kinds))}
    for i, (name, three) in enumerate(kinds.items()):
        if len(three) != 3:
            raise Wrong(f"{name} needs three shapes, from near to far, of which the last ones may be None")
        for j, one in enumerate(three):
            if one is None:
                continue
            c, t = one
            if not np.isfinite(c).all() or t.min() < 0 or t.max() >= len(c):
                raise Wrong(f"{name} has a corner that isn't a number, or a triangle without a corner")
            if len(c) > MOST_CORNERS or t.size > MOST_CORNERS:
                raise Wrong(f"{name} has {len(t)} triangles in one shape, and the game takes {MOST_CORNERS // 3}")
            row = np.zeros(len(c), CORNER)
            row["place"], row["uv"] = c[:, :3], np.clip(np.round(c[:, 3:5] / 16 * 65535), 0, 65535)
            length = np.maximum(np.linalg.norm(c[:, 5:8], axis=-1, keepdims=True), 1e-9)
            row["normal"], row["sees"] = np.round(c[:, 5:8] / length * 127), np.round(np.clip(c[:, 8], 0, 1) * 255)
            row["colour"], row["what"] = np.round(np.sqrt(np.clip(c[:, 9:12], 0, 1)) * 255), c[:, 13]
            arrays[f"{i}.{j}.corners"], arrays[f"{i}.{j}.sheets"], arrays[f"{i}.{j}.triangles"] = row, c[:, 12].astype(np.uint8), t.astype("<u4")
    np.savez(folder / "kit.npz", **arrays)


class Kit:
    """A finished one. Each shape is its corners as in the file, the sheet of each corner, and the triangles."""

    def __init__(self, name, folder):
        self.name, self.folder, self.shapes = name, folder, {}
        with np.load(folder / "kit.npz") as file:
            for i, kind in enumerate(file["names"]):
                get = lambda j: tuple(file[f"{i}.{j}.{part}"] for part in ("corners", "sheets", "triangles")) if f"{i}.{j}.corners" in file else None
                self.shapes[f"{name}/{kind}"] = [get(j) for j in range(3)]
        self.sheets = json.loads((folder / "made.json").read_text())["sheets"]


def digest(data):
    """As `digest` in game/scenery/src/all/images.rs."""
    total = 0xCBF29CE484222325
    for (word,) in struct.iter_unpack("<Q", data):
        total = (total ^ word) * 0x9E3779B97F4A7C15 % 2**64
        total ^= total >> 32
    return total


def shapes_file(kinds, moved):
    """The file plants.shapes, version 16 of game/scenery/src/all/shapes.rs. `moved` gives the number of a sheet for each kit and its own number."""
    head, body = [], []
    for kit, three in kinds:
        for one in three:
            if one is None:
                head.append(struct.pack("<II", 0, 0))
                continue
            corners, sheets, triangles = one
            corners = corners.copy()
            corners["what"] += (moved[kit][sheets] * 2).astype(np.uint8)
            head.append(struct.pack("<II", len(corners), triangles.size))
            body += [corners.tobytes(), triangles.tobytes()]
    data = b"".join(head + body)
    data += bytes(-len(data) % 8)
    if len(data) + 24 > MOST_BYTES:
        raise Wrong(f"plants.shapes would have {len(data) / 1e6:.1f} MB, and the game takes {MOST_BYTES / 1e6:.0f}")
    return struct.pack("<4sIIIQ", b"TBTS", 16, len(kinds), 0, digest(data)) + data
