#!/usr/bin/python3 -I
"""Makes the model of each car that the game reads, from the glTF file that Blender wrote.

    convert.py [CAR]...             writes content/cars/CAR.model
    convert.py [CAR]... --check     changes nothing, and fails if the file isn't what the inputs give
    convert.py [CAR]... --report    also says what it measured, and works with either

It reads assets/cars/CAR.glb and content/cars/CAR.car. Without a CAR, it takes every one that has a glTF file. It stops
if that file isn't as assets/cars/README.md promises (gltf.py), or if the model doesn't fit the car file (fit.py).
game/model/src/all.rs describes the format. It needs nothing but Python, and gives the same bytes with each version.
"""
import argparse
import multiprocessing
import os
import struct
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))

import fit
import gltf
from gltf import ModelError, refuse_if

TOP = Path(__file__).resolve().parents[2]

# --- How it looks: the game's material and a linear colour for each material of the glTF file ---------------------------
# From game/view/src/all/{body,wheel,cabin}.rs, whose names are behind the lines. The others are the model's own.
LOOKS = {
    # The game colours each zone of the paint itself.
    **{zone: (f"Zone {i}", (1.0, 1.0, 1.0)) for i, zone in enumerate(fit.ZONES)},
    "dark plastic": ("Plastic", (0.030, 0.030, 0.034)),  # DARK
    "alloy": ("Metal", (0.42, 0.43, 0.46)),  # METAL
    "rubber": ("Rubber", (0.030, 0.030, 0.033)),  # TYRE
    "brake disc": ("Metal", (0.30, 0.29, 0.28)),  # DISC
    "caliper": ("Paint", (0.70, 0.03, 0.02)),  # CALIPER
    "glass": ("Glass", (0.10, 0.12, 0.12)),  # GLASS
    "lamp": ("Glow", (2.4, 2.5, 2.6)),  # The headlamps shine, always and in every car.
    "brake lamp": ("Paint", (0.42, 0.012, 0.010)),  # REAR_LAMP, while not braking
    "mirror": ("Metal", (0.75, 0.78, 0.80)),
    "cloth": ("Plain", (0.085, 0.080, 0.080)),
    "leather": ("Plastic", (0.022, 0.022, 0.024)),  # LEATHER
    "suit": ("Plain", (0.030, 0.055, 0.20)),  # OVERALL
    "helmet": ("Paint", (0.80, 0.80, 0.80)),  # HELMET
    "visor": ("Paint", (0.015, 0.020, 0.035)),  # VISOR
    "lining": ("Plain", (0.040, 0.040, 0.044)),
    "steel": ("Steel", (0.12, 0.12, 0.13)),  # SPOKE
    "instrument": ("Plastic", (0.010, 0.010, 0.012)),
    "marking": ("Plain", (0.80, 0.80, 0.76)),
    "mark": ("Plain", (0.85, 0.55, 0.03)),  # MARK
    "belt": ("Plain", (0.55, 0.035, 0.020)),
    "thread": ("Plain", (0.62, 0.20, 0.012)),
}

# --- The format, as in game/model/src/all.rs ----------------------------------------------------------------------------
MAGIC = b"TBCM"
VERSION = 3
# The file's own numbers, which the reader turns into the game's. The zones are the paint, which each car has in its own colours.
MATERIALS = {"Plain": 0, "Glow": 1, "Paint": 2, "Plastic": 3, "Rubber": 4, "Metal": 5, "Glass": 6, "Steel": 7, **{f"Zone {i}": 8 + i for i in range(len(fit.ZONES))}, "Lantern": 16}
# The cars with a roof, as in assets/cars/modelling/dimensions.py. All others are open.
CLOSED = ("gt3", "touring")
# Below a roof, light also comes from the seats, the floor and the driver, which the shade of the file leaves out. So nothing
# there gets less than this share of the sky's light. Without it, a closed cabin is almost black.
BOUNCED = 0.50
INSIDE = ("cabin", "steering_wheel", "driver")
# And its dark materials are so many times lighter there, up to a middle grey.
LIGHTER, DARK = 1.8, 0.13
# The reader refuses more.
MOST_BYTES, MOST_VERTICES, MOST_INDICES = 20_000_000, 300_000, 1_000_000


def encode(nodes, is_closed=False):
    """The bytes of a model. The parts are numbered as in `gltf.PARTS`."""
    axis = nodes["steering_axis"]
    places = []
    for end in ("front", "rear"):
        tyre = nodes[f"tyre_{end}"]
        places += [*tyre.place, *fit.size(tyre)]
    places += [*nodes["driver_eye"].place, *nodes["bonnet_camera"].place, *axis.place, *axis.axes[0]]
    shown = display(nodes)
    table, vertices, indices = [], [], []
    for number, name in enumerate(gltf.PARTS):
        pieces = nodes[name].pieces
        least = BOUNCED if is_closed and name in INSIDE else 0.0
        table.append(struct.pack("<BB", number, len(pieces)))
        for piece in pieces:
            material, colour = LOOKS[piece.material]
            if not is_closed and name == "cabin" and piece.material == "marking":
                # On the dials of an open car, which shine at night. Below a roof it is on belts and cloth.
                material = "Lantern"
            if is_closed and name == "cabin" and max(colour) < DARK:
                colour = tuple(LIGHTER * part for part in colour)
            table.append(struct.pack("<B3fII", MATERIALS[material], *colour, len(piece.points), 3 * len(piece.triangles)))
            for point, normal, sky in zip(piece.points, piece.normals, piece.opens):
                vertices.append(struct.pack("<6fB", *point, *normal, int((least + (1.0 - least) * sky) * 255 + 0.5)))
            indices += [struct.pack("<3I", *triangle) for triangle in piece.triangles]
    refuse_if(len(vertices) > MOST_VERTICES or 3 * len(indices) > MOST_INDICES, "the model has too many vertices or triangles")
    head = MAGIC + struct.pack("<HII22f", VERSION, len(vertices), 3 * len(indices), *places)
    head += struct.pack("<B", shown is not None) + struct.pack(f"<{len(shown or ())}f", *(shown or ()))
    data = b"".join([head, *table, *vertices, *indices])
    refuse_if(len(data) > MOST_BYTES, "the model has too many bytes")
    return data


def display(nodes):
    """Its middle, the ways to the driver's right and up, and half its width and height. None if the car has no display."""
    if "display" not in nodes:
        return None
    middle, (out, right, up) = nodes["display"].place, nodes["display"].axes
    refuse_if(gltf.dot(gltf.cross(out, right), up) < 0.99999, "the display's axes aren't at right angles")
    # The game refuses twice as much.
    refuse_if(abs(gltf.dot(right, up)) > 0.0005, "the display's edges aren't at right angles")
    refuse_if(gltf.dot(out, gltf.minus(nodes["driver_eye"].place, middle)) <= 0, "the display looks away from the driver")
    corner = gltf.minus(nodes["display_corner"].place, middle)
    refuse_if(abs(gltf.dot(corner, out)) > 0.0001, "the display's corner isn't in its plane")
    half = gltf.dot(corner, right), gltf.dot(corner, up)
    refuse_if(min(half) < 0.01, "the display has no size, or its corner isn't the upper right one")
    return [*middle, *right, *up, *half]


def agree(nodes):
    """What the contract says of the nodes together."""
    for name, node in nodes.items():
        for piece in node.pieces:
            refuse_if((piece.material == "glass") != (name == "glass"), f"`{name}` has the material `{piece.material}`")
            is_right = name in ("body", "cabin") or name == "driver" and piece.material == fit.ZONES[0]
            refuse_if(piece.material in fit.ZONES and not is_right, f"`{name}` has paint of the zone `{piece.material}`")
        refuse_if(all(piece.material in fit.ZONES for piece in node.pieces) and node.pieces, f"`{name}` is nothing but paint")
    zones = {piece.material for name in ("body", "cabin") for piece in nodes[name].pieces}
    for zone in fit.ZONES:
        refuse_if(zone not in zones, f"nothing has paint of the zone `{zone}`")
    centres = [("steering_wheel", "steering_axis")]
    centres += [(f"{part}_{end}", f"tyre_{end}") for part in ("rim", "caliper") for end in ("front", "rear")]
    for own, other in centres:
        away = gltf.minus(nodes[own].place, nodes[other].place)
        refuse_if(gltf.dot(away, away) > 0.0001 ** 2, f"`{own}` and `{other}` aren't at the same place")
    axis, wheel = nodes["steering_axis"].axes, nodes["steering_wheel"].axes
    refuse_if(gltf.dot(axis[0], wheel[0]) < 0.99999, "the steering wheel doesn't turn round the steering axis")


def convert(glb, car, is_closed=False):
    """The model's bytes, and the fit that the caller has to look at. `car` is the text of a car file."""
    nodes = gltf.read(glb, LOOKS)
    agree(nodes)
    return encode(nodes, is_closed), fit.check(nodes, fit.read_car(car), is_closed)


def names():
    """Of all cars that have a file from Blender or a model. One without the other is a fault."""
    found = {path.stem for path in (TOP / "assets/cars").glob("*.glb")} | {path.stem for path in (TOP / "content/cars").glob("*.model")}
    refuse_if(not found, "there is no car with a model")
    return sorted(found)


def make(name, is_check, is_report):
    """The model of one car, or what is wrong with it. Returns (lines, error_text)."""
    glb, car, out = TOP / f"assets/cars/{name}.glb", TOP / f"content/cars/{name}.car", TOP / f"content/cars/{name}.model"
    lines = []
    try:
        data, own = convert(glb.read_bytes(), car.read_text(), name in CLOSED)
        if is_report:
            lines.append("\n".join([f"{name}:", *own.said]))
        if own.faults:
            raise ModelError("\nconvert.py: ".join(f"the model doesn't fit: {fault}" for fault in own.faults))
        if not is_check:
            out.write_bytes(data)
            lines.append(f"wrote {out}, {len(data)} bytes")
        elif not out.exists() or out.read_bytes() != data:
            raise ModelError(f"{out} isn't what {glb} gives. Run tools/model/convert.py.")
        else:
            lines.append(f"convert.py: {out.name} is up to date")
    except (ModelError, OSError) as error:
        return lines, str(error)
    return lines, None


def _make_task(item):
    name, is_check, is_report = item
    return make(name, is_check, is_report)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("car", nargs="*", help="its name, as in content/cars, without an ending")
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--report", action="store_true")
    options = parser.parse_args()
    try:
        todo = options.car or names()
        if len(todo) > 1:
            limit = int(os.environ.get("MODEL_CONVERT_JOBS") or min(4, os.cpu_count() or 4))
            workers = max(1, min(len(todo), limit))
            ctx = multiprocessing.get_context("fork") if "fork" in multiprocessing.get_all_start_methods() else None
            with ProcessPoolExecutor(max_workers=workers, mp_context=ctx) as pool:
                for lines, error in pool.map(_make_task, [(name, options.check, options.report) for name in todo]):
                    for line in lines:
                        print(line)
                    if error is not None:
                        sys.exit(f"convert.py: {error}")
        else:
            for name in todo:
                lines, error = make(name, options.check, options.report)
                for line in lines:
                    print(line)
                if error is not None:
                    sys.exit(f"convert.py: {error}")
    except (ModelError, OSError) as error:
        sys.exit(f"convert.py: {error}")


if __name__ == "__main__":
    main()
