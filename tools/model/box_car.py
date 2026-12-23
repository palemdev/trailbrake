"""A car made of boxes, for tests: a glTF file that is right in all that assets/cars/README.md asks for, and fits
content/cars/roadster.car. Each of its corners is somewhere that one can work out by hand.

Its nose, its left side and its roof carry a mark of a material that nothing else in that part has. So do the steering
wheel's top and each wheel. Some nodes are turned, scaled or inside others, and their numbers make up for that.
"""
import copy
import json
import math
import struct

HALF = math.sqrt(0.5)
GROUND = -0.47
FLOAT, BYTE, SHORT, LONG = 5126, 5121, 5123, 5125

# Material, and from where to where along x, y and z, in the game's axes and in m. The first five parts are measured from
# the ground below the centre of mass. The others are around their own centre, and the steering wheel's x is its axis.
BOXES = {
    "body": [
        ("paint", (0.85, 2.115), (-0.40, 0.40), (0.12, 0.45)),
        ("paint", (1.00, 1.25), (-0.87, 0.87), (0.675, 0.70)),
        ("paint", (-0.75, 0.85), (-0.87, 0.87), (0.12, 0.55)),
        ("paint", (-1.60, -0.75), (-0.55, 0.55), (0.12, 0.55)),
        ("paint", (-1.845, -1.60), (-0.87, 0.87), (0.12, 0.72)),
        ("stripe", (-1.80, -1.70), (-0.10, 0.10), (0.72, 0.725)),
        ("alloy", (-0.71, -0.61), (-0.55, 0.55), (0.55, 1.24)),
        # The nose, the left side and the roof.
        ("lamp", (2.10, 2.12), (0.10, 0.20), (0.30, 0.35)),
        ("mirror", (0.20, 0.30), (0.86, 0.88), (0.40, 0.45)),
        ("dark plastic", (-0.70, -0.66), (0.30, 0.40), (1.23, 1.25)),
    ],
    "cabin": [("cloth", (-0.60, -0.40), (0.10, 0.50), (0.56, 0.80)), ("dark plastic", (0.50, 0.60), (-0.50, 0.40), (0.56, 0.64))],
    "driver": [("suit", (-0.35, -0.20), (0.20, 0.46), (0.56, 0.90)), ("helmet", (-0.40, -0.15), (0.22, 0.44), (0.90, 1.18)), ("visor", (-0.15, -0.14), (0.25, 0.41), (1.05, 1.12))],
    "glass": [("glass", (0.70, 0.71), (-0.50, 0.60), (0.60, 0.90))],
    "brake_lamps": [("brake lamp", (-1.85, -1.84), (0.50, 0.70), (0.60, 0.65))],
    "steering_wheel": [("leather", (-0.01, 0.01), (-0.16, 0.16), (-0.12, 0.12)), ("alloy", (-0.01, 0.01), (-0.02, 0.02), (0.12, 0.16))],
    "tyre_front": [],
    "rim_front": [("alloy", (-0.15, 0.15), (-0.08, 0.09), (-0.15, 0.15)), ("brake disc", (0.15, 0.18), (0.08, 0.09), (0.00, 0.02))],
    "caliper_front": [("caliper", (-0.20, -0.16), (-0.03, 0.05), (0.02, 0.08))],
    "tyre_rear": [],
    "rim_rear": [("alloy", (-0.16, 0.16), (-0.09, 0.10), (-0.16, 0.16)), ("brake disc", (0.00, 0.02), (0.09, 0.10), (0.16, 0.20))],
    "caliper_rear": [("caliper", (0.16, 0.20), (-0.04, 0.06), (-0.08, -0.02))],
}
# Radius and width of the tyres, which have 16 sides.
TYRES = {"tyre_front": (0.306, 0.205), "tyre_rear": (0.306, 0.225)}
# How much of the sky all of a piece sees, and the kind of number that says so. The others have no colours.
SKIES = {("cabin", "cloth"): (0.2, BYTE), ("driver", "suit"): (0.403, FLOAT), ("driver", "helmet"): (0.6, SHORT)}

LEAN = [math.sin(0.19), 0.0, 0.0, math.cos(0.19)]
FRONT, REAR = [0.74, -0.1755, 1.245], [0.75, -0.1764, -1.105]
# glTF's own axes: x left, y up and z forward.
NODES = {
    "body": {"translation": [0, GROUND, 0]},
    # A quarter turn to the left, so that its z is the car's left and its x is backwards.
    "cabin": {"translation": [0, GROUND, 0], "rotation": [0, HALF, 0, HALF], "children": ["steering_wheel"]},
    "driver": {"translation": [0, GROUND, 0]},
    "glass": {"translation": [0, GROUND, 0]},
    "brake_lamps": {"translation": [0, GROUND, 0]},
    # Inside the cabin: a turn back and then the lean, and the place in the cabin's axes.
    "steering_wheel": {"translation": [-0.315, 0.695, 0.33], "rotation": None, "children": ["steering_axis"]},
    "steering_axis": {},
    "tyre_front": {"translation": FRONT},
    "rim_front": {"matrix": [1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, *FRONT, 1]},
    "caliper_front": {"translation": FRONT},
    "tyre_rear": {"translation": REAR},
    "rim_rear": {"translation": REAR},
    "caliper_rear": {"translation": REAR, "scale": [2, 2, 2]},
    "driver_eye": {"translation": [0.33, 0.62, -0.17]},
    "bonnet_camera": {"translation": [0, 0.53, 0.825]},
}


def turned(a, b):
    """The turn b and then a, as x, y, z and w."""
    (ax, ay, az, aw), (bx, by, bz, bw) = a, b
    return [aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx,
            aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]


NODES["steering_wheel"]["rotation"] = turned([0, -HALF, 0, HALF], LEAN)


def box(xs, ys, zs):
    """Six faces with corners of their own: points, normals and triangles, in the game's axes."""
    points, normals, triangles = [], [], []
    for axis in range(3):
        for side in (0, 1):
            normal = [0.0, 0.0, 0.0]
            normal[axis] = 2.0 * side - 1.0
            # Counterclockwise from outside.
            ring = [(0, 0), (1, 0), (1, 1), (0, 1)] if side else [(0, 0), (0, 1), (1, 1), (1, 0)]
            first = len(points)
            for u, v in ring:
                at = [0, 0, 0]
                at[axis], at[(axis + 1) % 3], at[(axis + 2) % 3] = side, u, v
                points.append((xs[at[0]], ys[at[1]], zs[at[2]]))
                normals.append(tuple(normal))
            triangles += [(first, first + 1, first + 2), (first, first + 2, first + 3)]
    return points, normals, triangles


def tyre(radius, width):
    points, normals, triangles = [], [], []

    def add(corners, normal):
        first = len(points)
        points.extend(corners)
        normals.extend([normal] * len(corners))
        triangles.extend((first, first + i, first + i + 1) for i in range(1, len(corners) - 1))

    turn = [math.pi * i / 8 for i in range(17)]
    ring = [(radius * math.cos(t), radius * math.sin(t)) for t in turn]
    half = 0.5 * width
    for i in range(16):
        (x, z), (u, v) = ring[i], ring[i + 1]
        middle = 0.5 * (turn[i] + turn[i + 1])
        add([(x, half, z), (u, half, v), (u, -half, v), (x, -half, z)], (math.cos(middle), 0.0, math.sin(middle)))
    add([(x, half, z) for x, z in reversed(ring[:16])], (0.0, 1.0, 0.0))
    add([(x, -half, z) for x, z in ring[:16]], (0.0, -1.0, 0.0))
    return points, normals, triangles


def to_file(part, v, by=1.0):
    """From the game's axes to those of the part's node."""
    x, y, z = v[0] * by, v[1] * by, v[2] * by
    return (-x, z, y) if part == "cabin" else (y, z, x)


class Car:
    """Change `boxes`, `tyres`, `nodes` or `skies` before `file`, or give it a function that changes the JSON."""

    def __init__(self):
        self.boxes, self.tyres, self.nodes, self.skies = (copy.deepcopy(own) for own in (BOXES, TYRES, NODES, SKIES))
        self.data = b""
        self.json = {}

    def store(self, rows, kind, form, **more):
        letters = f"<{len(rows[0])}" + {FLOAT: "f", BYTE: "B", SHORT: "H", LONG: "I"}[kind]
        data = b"".join(struct.pack(letters, *row) for row in rows)
        self.json["bufferViews"].append({"buffer": 0, "byteOffset": len(self.data), "byteLength": len(data)})
        self.data += data + bytes(-len(data) % 4)
        self.json["accessors"].append({"bufferView": len(self.json["bufferViews"]) - 1, "componentType": kind, "count": len(rows), "type": form, **more})
        return len(self.json["accessors"]) - 1

    def primitive(self, part, material, meshes):
        points, normals, triangles = [], [], []
        scale = 1 / self.nodes[part].get("scale", [1])[0]
        for own, up, corners in meshes:
            triangles += [tuple(len(points) + i for i in triangle) for triangle in corners]
            points += [to_file(part, p, scale) for p in own]
            normals += [to_file(part, n) for n in up]
        attributes = {"POSITION": self.store(points, FLOAT, "VEC3"), "NORMAL": self.store(normals, FLOAT, "VEC3")}
        if (part, material) in self.skies:
            sky, kind = self.skies[part, material]
            most = {FLOAT: 1, BYTE: 255, SHORT: 65535}[kind]
            # One number for all points, or a list that they take in turn.
            skies = sky if isinstance(sky, list) else [sky]
            greys = [own if kind == FLOAT else round(own * most) for own in skies]
            more = {} if kind == FLOAT else {"normalized": True}
            rows = [(grey, grey, grey) if kind == FLOAT else (grey, grey, grey, most) for grey in (greys[i % len(greys)] for i in range(len(points)))]
            attributes["COLOR_0"] = self.store(rows, kind, "VEC3" if kind == FLOAT else "VEC4", **more)
        indices = self.store([(i,) for triangle in triangles for i in triangle], LONG if part == "driver" else SHORT, "SCALAR")
        names = [own["name"] for own in self.json["materials"]]
        if material not in names:
            names.append(material)
            self.json["materials"].append({"name": material, "pbrMetallicRoughness": {"roughnessFactor": 0.5}})
        return {"attributes": attributes, "indices": indices, "material": names.index(material)}

    def file(self, change=None):
        self.data = b""
        self.json = {"asset": {"version": "2.0"}, "scene": 0, "scenes": [{}], "nodes": [], "materials": [], "meshes": [], "accessors": [], "bufferViews": []}
        names = list(self.nodes)
        for name, own in self.nodes.items():
            node = {"name": name, **own}
            if "children" in own:
                node["children"] = [names.index(child) for child in own["children"]]
            pieces = {}
            for material, *place in self.boxes.get(name, []):
                pieces.setdefault(material, []).append(box(*place))
            if name in self.tyres:
                pieces["rubber"] = [tyre(*self.tyres[name])]
            if pieces:
                self.json["meshes"].append({"name": name, "primitives": [self.primitive(name, *piece) for piece in pieces.items()]})
                node["mesh"] = len(self.json["meshes"]) - 1
            self.json["nodes"].append(node)
        inside = [child for own in self.nodes.values() for child in own.get("children", [])]
        self.json["scenes"][0]["nodes"] = [i for i, name in enumerate(names) if name not in inside]
        self.json["buffers"] = [{"byteLength": len(self.data)}]
        if change:
            change(self.json)
        text = json.dumps(self.json).encode()
        text += b" " * (-len(text) % 4)
        length = 28 + len(text) + len(self.data)
        return struct.pack("<4sIII4s", b"glTF", 2, length, len(text), b"JSON") + text + struct.pack("<I4s", len(self.data), b"BIN\0") + self.data
