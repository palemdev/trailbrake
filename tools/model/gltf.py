"""Reads a car's model from a binary glTF file, in the game's axes, and refuses all that assets/cars/README.md doesn't list.

The numbers are only added, multiplied, divided and rooted, since those give the same bits with every version of Python.
"""
import json
import math
import struct

# What the nodes may be called. The first ones have a mesh, and the others are only places.
PARTS = ("body", "cabin", "driver", "glass", "brake_lamps", "steering_wheel",
         "tyre_front", "rim_front", "caliper_front", "tyre_rear", "rim_rear", "caliper_rear")
PLACES = ("driver_eye", "bonnet_camera", "steering_axis")

# The keys that each kind of thing may have.
KEYS = {
    "file": "asset scene scenes nodes materials meshes accessors bufferViews buffers",
    "asset": "version generator copyright",
    "scene": "name nodes",
    "node": "name mesh children translation rotation scale matrix",
    "mesh": "name primitives",
    "primitive": "attributes indices material mode",
    "attributes": "POSITION NORMAL COLOR_0",
    "material": "name pbrMetallicRoughness alphaMode",
    "pbrMetallicRoughness": "baseColorFactor metallicFactor roughnessFactor",
    "accessor": "bufferView byteOffset componentType normalized count type min max",
    "bufferView": "buffer byteOffset byteLength target",
    "buffer": "byteLength",
}
KEYS = {kind: set(keys.split()) for kind, keys in KEYS.items()}
SIZES = {"SCALAR": 1, "VEC3": 3, "VEC4": 4}
FLOAT, BYTE, SHORT, LONG = 5126, 5121, 5123, 5125
LETTERS = {FLOAT: "f", BYTE: "B", SHORT: "H", LONG: "I"}
TRIANGLES = 4
# How far a length may be from 1, and the three parts of a grey from each other.
SLACK = 0.001


class ModelError(Exception):
    """The model isn't as agreed, and why."""


def refuse_if(is_wrong, why):
    if is_wrong:
        raise ModelError(why)


class Piece:
    """The triangles of one part that have the same material."""

    def __init__(self, material, points, normals, opens, triangles):
        self.material, self.points, self.normals, self.opens, self.triangles = material, points, normals, opens, triangles


class Node:
    """A named place in the car: `place` is its origin and `axes` its x, y and z, in the game's axes."""

    def __init__(self, place, axes, pieces):
        self.place, self.axes, self.pieces = place, axes, pieces


def to_game(v):
    """glTF has x to the left, y up and z forward."""
    return (v[2], v[0], v[1])


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def minus(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def plus(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def unit(v, what):
    length = math.sqrt(dot(v, v))
    refuse_if(not 1e-9 < length < 1e9, f"{what} has no direction")
    return (v[0] / length, v[1] / length, v[2] / length)


def apply(columns, v):
    return tuple(columns[0][i] * v[0] + columns[1][i] * v[1] + columns[2][i] * v[2] for i in range(3))


def numbers(own, key, count, default, what):
    value = own.get(key, default)
    is_good = isinstance(value, list) and len(value) == count
    is_good = is_good and all(type(v) in (int, float) and abs(v) < 1e9 for v in value)
    refuse_if(not is_good, f"`{key}` of {what} has to be {count} numbers")
    return [float(v) for v in value]


def transform(node, what):
    """The columns of the node's matrix, and its place, in glTF's axes."""
    if "matrix" in node:
        refuse_if(any(key in node for key in ("translation", "rotation", "scale")), f"{what} has a matrix and a turn")
        m = numbers(node, "matrix", 16, None, what)
        refuse_if([m[3], m[7], m[11], m[15]] != [0, 0, 0, 1], f"the matrix of {what} isn't one of a place and a turn")
        return [tuple(m[0:3]), tuple(m[4:7]), tuple(m[8:11])], tuple(m[12:15])
    x, y, z, w = numbers(node, "rotation", 4, [0, 0, 0, 1], what)
    length = math.sqrt(x * x + y * y + z * z + w * w)
    refuse_if(abs(length - 1) > SLACK, f"the turn of {what} has the length {length}")
    x, y, z, w = x / length, y / length, z / length, w / length
    turn = [(1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w)),
            (2 * (x * y - z * w), 1 - 2 * (x * x + z * z), 2 * (y * z + x * w)),
            (2 * (x * z + y * w), 2 * (y * z - x * w), 1 - 2 * (x * x + y * y))]
    scale = numbers(node, "scale", 3, [1, 1, 1], what)
    columns = [tuple(part * by for part in column) for column, by in zip(turn, scale)]
    return columns, tuple(numbers(node, "translation", 3, [0, 0, 0], what))


class File:
    def __init__(self, data):
        refuse_if(len(data) < 28, "the file is too short for a binary glTF")
        magic, version, length = struct.unpack_from("<4sII", data)
        refuse_if(magic != b"glTF" or version != 2, "the file isn't a binary glTF 2.0")
        refuse_if(length != len(data), f"the file has {len(data)} bytes and says {length}")
        size, kind = struct.unpack_from("<I4s", data, 12)
        end = 20 + size
        refuse_if(kind != b"JSON" or end + 8 > len(data), "the file's first chunk isn't its JSON")
        size, kind = struct.unpack_from("<I4s", data, end)
        refuse_if(kind != b"BIN\0" or end + 8 + size != len(data), "the file's second and last chunk isn't its data")
        self.data = data[end + 8:]
        try:
            self.json = json.loads(data[20:end].decode(), object_pairs_hook=without_repeats, parse_constant=no_constant)
        except (ValueError, RecursionError) as error:
            raise ModelError(f"the file's JSON can't be read: {error}") from None
        only(self.json, "file", "the file")
        asset = self.json.get("asset")
        only(asset, "asset", "`asset`")
        refuse_if(asset.get("version") != "2.0", "the file isn't glTF 2.0")
        buffers = self.all("buffers", "buffer")
        refuse_if(len(buffers) != 1, "the file needs one buffer")
        length = whole(buffers[0], "byteLength", None, "the buffer")
        # The chunk is filled up to a multiple of four.
        refuse_if(not length <= len(self.data) < length + 4, "the buffer isn't as long as its chunk")
        self.accessors = self.all("accessors", "accessor")
        self.views = self.all("bufferViews", "bufferView")

    def all(self, key, kind):
        found = self.json.get(key)
        refuse_if(not isinstance(found, list), f"the file lacks its `{key}`")
        for i, own in enumerate(found):
            only(own, kind, f"{kind} {i}")
        return found

    def values(self, index, types, kinds, what):
        """The numbers of an accessor, in groups if its type has several, and the kind of number."""
        own = picked(self.accessors, index, what)
        kind, form = own.get("componentType"), own.get("type")
        refuse_if(form not in types or kind not in kinds, f"{what} is {form} of {kind}, which isn't in the contract")
        refuse_if(own.get("normalized", False) is not (what.endswith("colours") and kind != FLOAT), f"{what} is normalized, or lacks it")
        view = picked(self.views, own.get("bufferView"), what)
        refuse_if(view.get("buffer") != 0, f"{what} isn't in the file's buffer")
        count = whole(own, "count", None, what)
        start, inside = whole(view, "byteOffset", 0, what), whole(own, "byteOffset", 0, what)
        letters = f"<{SIZES[form]}{LETTERS[kind]}"
        size = struct.calcsize(letters)
        length = whole(view, "byteLength", None, what)
        refuse_if(count == 0, f"{what} is empty")
        refuse_if(inside + count * size > length or start + length > len(self.data), f"{what} reaches beyond the data")
        start += inside
        found = list(struct.iter_unpack(letters, self.data[start : start + count * size]))
        return found, kind


def without_repeats(pairs):
    found = dict(pairs)
    refuse_if(len(found) != len(pairs), "a key is there twice in the file's JSON")
    return found


def no_constant(name):
    raise ModelError(f"the file's JSON has the number {name}")


def only(own, kind, what):
    refuse_if(not isinstance(own, dict), f"{what} isn't there")
    for key in own:
        refuse_if(key not in KEYS[kind], f"{what} has `{key}`, which isn't in the contract")


def whole(own, key, default, what):
    value = own.get(key, default)
    refuse_if(type(value) is not int or value < 0, f"`{key}` of {what} has to be a whole number")
    return value


def picked(things, index, what):
    refuse_if(type(index) is not int or not 0 <= index < len(things), f"{what} points to nothing")
    return things[index]


def pieces_of(file, mesh, materials, columns, place, name):
    """Of a node with this matrix. The points are relative to the car, or to the file's origin."""
    # Normals go by the cofactors, which is the matrix itself if it only turns.
    lifted = [cross(columns[1], columns[2]), cross(columns[2], columns[0]), cross(columns[0], columns[1])]
    refuse_if(dot(columns[0], lifted[0]) <= 0, f"node `{name}` is mirrored or flat")
    primitives = mesh.get("primitives")
    refuse_if(not isinstance(primitives, list) or not primitives, f"the mesh of `{name}` is empty")
    found = {}
    for own in primitives:
        only(own, "primitive", f"the mesh of `{name}`")
        refuse_if(own.get("mode", TRIANGLES) != TRIANGLES, f"the mesh of `{name}` has something else than triangles")
        attributes = own.get("attributes")
        only(attributes, "attributes", f"the mesh of `{name}`")
        points, _ = file.values(attributes.get("POSITION"), ("VEC3",), (FLOAT,), f"`{name}`'s positions")
        normals, _ = file.values(attributes.get("NORMAL"), ("VEC3",), (FLOAT,), f"`{name}`'s normals")
        opens = [1.0] * len(points)
        if "COLOR_0" in attributes:
            colours, kind = file.values(attributes["COLOR_0"], ("VEC3", "VEC4"), (FLOAT, BYTE, SHORT), f"`{name}`'s colours")
            opens = [open_of(colour, {FLOAT: 1, BYTE: 255, SHORT: 65535}[kind], name) for colour in colours]
        refuse_if(not len(points) == len(normals) == len(opens), f"`{name}` hasn't as many normals or colours as positions")
        indices, _ = file.values(own.get("indices"), ("SCALAR",), (SHORT, LONG), f"`{name}`'s indices")
        indices = [index for index, in indices]
        refuse_if(len(indices) % 3 != 0, f"`{name}` ends inside a triangle")
        refuse_if(max(indices) >= len(points), f"`{name}` has a triangle whose corner isn't there")
        for normal in normals:
            # Not finite numbers fail it too.
            refuse_if(not abs(math.sqrt(dot(normal, normal)) - 1) <= SLACK, f"`{name}` has a normal whose length isn't 1")
        material = picked(materials, own.get("material"), f"the material of `{name}`")
        points = [to_game(plus(apply(columns, p), place)) for p in points]
        refuse_if(not all(abs(v) <= 10 for p in points for v in p), f"`{name}` has a point beyond 10 m")
        normals = [to_game(unit(apply(lifted, n), f"a normal of `{name}`")) for n in normals]
        # Primitives of one material become one piece.
        piece = found.setdefault(material, Piece(material, [], [], [], []))
        first = len(piece.points)
        piece.points += points
        piece.normals += normals
        piece.opens += opens
        piece.triangles += [(first + a, first + b, first + c) for a, b, c in zip(indices[::3], indices[1::3], indices[2::3])]
    return list(found.values())


def open_of(colour, most, name):
    """How much of the sky a vertex sees, 0 to 1. The contract stores it as a grey."""
    red, green, blue = (part / most for part in colour[:3])
    refuse_if(not 0 <= red <= 1, f"`{name}` has a colour that isn't from 0 to 1")
    refuse_if(not (abs(red - green) <= SLACK and abs(red - blue) <= SLACK), f"`{name}` has a colour that isn't grey")
    return red


def read(data, materials):
    """The nodes by their name. The file's materials have to be among those given. Points are from the car's centre of mass, except that a node with an own place, such as a
    wheel, has them from there."""
    file = File(data)
    names = []
    for own in file.all("materials", "material"):
        pbr = own.get("pbrMetallicRoughness", {})
        only(pbr, "pbrMetallicRoughness", f"material `{own.get('name')}`")
        refuse_if(own.get("name") not in materials, f"nobody knows the material `{own.get('name')}`")
        names.append(own["name"])
    meshes, nodes = file.all("meshes", "mesh"), file.all("nodes", "node")
    scene = picked(file.all("scenes", "scene"), file.json.get("scene", 0), "the scene")
    refuse_if(len(file.json["scenes"]) != 1, "the file has more than one scene")
    found, waiting = {}, []

    def add(children, columns, place):
        refuse_if(not isinstance(children, list), "a node's children aren't a list")
        waiting.extend((picked(nodes, child, "a node"), columns, place) for child in children)

    add(scene.get("nodes"), [(1.0, 0.0, 0.0), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)], (0.0, 0.0, 0.0))
    while waiting:
        node, outer, origin = waiting.pop(0)
        name = node.get("name")
        refuse_if(name not in PARTS + PLACES, f"node `{name}` isn't in the contract")
        refuse_if(name in found, f"node `{name}` is there twice")
        columns, place = transform(node, f"node `{name}`")
        columns, place = [apply(outer, column) for column in columns], plus(apply(outer, place), origin)
        add(node.get("children", []), columns, place)
        refuse_if((name in PARTS) != ("mesh" in node), f"node `{name}` has a mesh, or lacks it")
        refuse_if(not all(abs(v) <= 10 for v in place), f"node `{name}` is beyond 10 m")
        own_place = place if name not in PARTS[:5] else (0.0, 0.0, 0.0)
        pieces = []
        if name in PARTS:
            mesh = picked(meshes, node["mesh"], f"the mesh of `{name}`")
            pieces = pieces_of(file, mesh, names, columns, minus(place, own_place), name)
        # The game's x, y and z are glTF's z, x and y.
        axes = [to_game(unit(columns[i], f"node `{name}`")) for i in (2, 0, 1)]
        found[name] = Node(to_game(own_place if name in PARTS else place), axes, pieces)
    for name in PARTS + PLACES:
        refuse_if(name not in found, f"node `{name}` is missing")
    refuse_if(len(found) != len(nodes), "a node isn't in the scene")
    return found
