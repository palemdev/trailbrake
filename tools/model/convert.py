#!/usr/bin/python3 -I
"""Makes the car's model that the game reads, from the glTF file that Blender wrote.

    convert.py             writes content/cars/roadster.model
    convert.py --check     changes nothing, and fails if the file isn't what the inputs give
    convert.py --report    also says what it measured, and works with either

It reads assets/cars/roadster.glb and content/cars/roadster.car, or what --glb and --car name, and writes to --out. It stops
if the glTF file isn't as assets/cars/README.md promises (gltf.py), or if the model doesn't fit the car file (fit.py).
game/model/src/all.rs describes the format. It needs nothing but Python, and gives the same bytes with each version.
"""
import argparse
import struct
import sys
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
    "paint": ("Livery", (0.78, 0.245, 0.007)),  # PAINT
    "stripe": ("Paint", (0.016, 0.016, 0.018)),  # STRIPE
    "dark plastic": ("Plastic", (0.030, 0.030, 0.034)),  # DARK
    "alloy": ("Metal", (0.42, 0.43, 0.46)),  # METAL
    "rubber": ("Rubber", (0.030, 0.030, 0.033)),  # TYRE
    "brake disc": ("Metal", (0.30, 0.29, 0.28)),  # DISC
    "caliper": ("Paint", (0.70, 0.03, 0.02)),  # CALIPER
    "glass": ("Glass", (0.10, 0.12, 0.12)),  # GLASS
    "lamp": ("Paint", (0.55, 0.60, 0.66)),  # LAMP_GLASS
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
VERSION = 2
# The file's own numbers, which the reader turns into the game's. Livery is the paint that each car has in its own colour.
MATERIALS = {"Plain": 0, "Glow": 1, "Paint": 2, "Plastic": 3, "Rubber": 4, "Metal": 5, "Glass": 6, "Steel": 7, "Livery": 8}
# The reader refuses more.
MOST_BYTES, MOST_VERTICES, MOST_INDICES = 20_000_000, 300_000, 1_000_000


def encode(nodes):
    """The bytes of a model. The parts are numbered as in `gltf.PARTS`."""
    axis = nodes["steering_axis"]
    places = []
    for end in ("front", "rear"):
        tyre = nodes[f"tyre_{end}"]
        places += [*tyre.place, *fit.size(tyre)]
    places += [*nodes["driver_eye"].place, *nodes["bonnet_camera"].place, *axis.place, *axis.axes[0]]
    table, vertices, indices = [], [], []
    for number, name in enumerate(gltf.PARTS):
        pieces = nodes[name].pieces
        table.append(struct.pack("<BB", number, len(pieces)))
        for piece in pieces:
            material, colour = LOOKS[piece.material]
            table.append(struct.pack("<B3fII", MATERIALS[material], *colour, len(piece.points), 3 * len(piece.triangles)))
            for point, normal, sky in zip(piece.points, piece.normals, piece.opens):
                vertices.append(struct.pack("<6fB", *point, *normal, int(sky * 255 + 0.5)))
            indices += [struct.pack("<3I", *triangle) for triangle in piece.triangles]
    refuse_if(len(vertices) > MOST_VERTICES or 3 * len(indices) > MOST_INDICES, "the model has too many vertices or triangles")
    head = MAGIC + struct.pack("<HII22f", VERSION, len(vertices), 3 * len(indices), *places)
    data = b"".join([head, *table, *vertices, *indices])
    refuse_if(len(data) > MOST_BYTES, "the model has too many bytes")
    return data


def agree(nodes):
    """What the contract says of the nodes together."""
    for name, node in nodes.items():
        for piece in node.pieces:
            refuse_if((piece.material == "glass") != (name == "glass"), f"`{name}` has the material `{piece.material}`")
    centres = [("steering_wheel", "steering_axis")]
    centres += [(f"{part}_{end}", f"tyre_{end}") for part in ("rim", "caliper") for end in ("front", "rear")]
    for own, other in centres:
        away = gltf.minus(nodes[own].place, nodes[other].place)
        refuse_if(gltf.dot(away, away) > 0.0001 ** 2, f"`{own}` and `{other}` aren't at the same place")
    axis, wheel = nodes["steering_axis"].axes, nodes["steering_wheel"].axes
    refuse_if(gltf.dot(axis[0], wheel[0]) < 0.99999, "the steering wheel doesn't turn round the steering axis")


def convert(glb, car):
    """The model's bytes, and the fit that the caller has to look at. `car` is the text of a car file."""
    nodes = gltf.read(glb, LOOKS)
    agree(nodes)
    return encode(nodes), fit.check(nodes, fit.read_car(car))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--report", action="store_true")
    parser.add_argument("--glb", type=Path, default=TOP / "assets/cars/roadster.glb")
    parser.add_argument("--car", type=Path, default=TOP / "content/cars/roadster.car")
    parser.add_argument("--out", type=Path, default=TOP / "content/cars/roadster.model")
    options = parser.parse_args()
    try:
        data, own = convert(options.glb.read_bytes(), options.car.read_text())
    except (ModelError, OSError) as error:
        sys.exit(f"convert.py: {error}")
    if options.report:
        print("\n".join(own.said))
    if own.faults:
        sys.exit("\n".join(f"convert.py: the model doesn't fit: {fault}" for fault in own.faults))
    if options.check:
        if not options.out.exists() or options.out.read_bytes() != data:
            sys.exit(f"convert.py: {options.out} isn't what {options.glb} gives. Run tools/model/convert.py.")
        print(f"convert.py: {options.out.name} is up to date")
    else:
        options.out.write_bytes(data)
        print(f"wrote {options.out}, {len(data)} bytes")


if __name__ == "__main__":
    main()
