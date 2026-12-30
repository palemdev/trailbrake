"""Makes the plants of the quality "photo" from scans, for `tools/photo/plants`, which says how to start it.

    blender -b --factory-startup --disable-autoexec -P tools/photo/plants.py -- SCANS EXPORT OUT

SCANS has the plants of Poly Haven, a folder each. EXPORT is that of tools/photo/export. OUT gets plants.shapes, kinds.txt with
the name of each shape's kind, and raw sheets, which tools/images/pack.rs packs. tools/photo/places.py plants them.

plants.shapes is as game/scenery/src/all/shapes.rs says, version 16. plants.places has eight f32 for each plant: its kind,
its foot, how it is turned, its size, how bright it is and a zero. Before them come eight for the track: -1, its length and zeros.
"""
import struct
import sys
import time
from pathlib import Path
from types import SimpleNamespace

import bpy
import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))
import things

SCANS, EXPORT, OUT = (Path(p) for p in sys.argv[sys.argv.index("--") + 1 :][:3])
SIDE = 1024
# The first sheets are the ground's, as backend/shaders/ground.glsl numbers them.
GROUND = 12
# Of those, for what isn't a plant. No plant has the first, which is the road's, so it stands for water.
WATER, EARTH, GRAVEL, TAR = 0, 9, 10, 11
AS_IT_IS = 0.2  # as in backend/shaders/light.glsl
rng = np.random.default_rng(7)
begun = time.time()

# So that they have the colours of the target pictures.
TINTS = {"fir": (0.64, 0.58, 0.72), "pine": (0.62, 0.72, 0.72), "tuft": (0.95, 0.98, 1.05), "blade": (0.95, 1.05, 0.95), "bark": (1.0, 1.0, 1.0),
         "broad": (0.80, 0.60, 0.58), "shrub": (0.62, 0.56, 0.60), "fern": (0.62, 0.70, 0.55), "nettle": (0.62, 0.72, 0.60)}


def say(*words):
    print("PLANTS", round(time.time() - begun, 1), *words, flush=True)


# ---- Sheets

def pixels(path):
    image = bpy.data.images.load(str(path), check_existing=True)
    image.colorspace_settings.name = "Non-Color"
    out = np.empty(len(image.pixels), np.float32)
    image.pixels.foreach_get(out)
    return out.reshape(image.size[1], image.size[0], 4)[::-1]


sheets = [None] * GROUND


def add_sheet(colour, alpha=None):
    whole = np.ones((SIDE, SIDE, 4), np.float32)
    whole[..., :3] = colour[..., :3]
    if alpha is not None:
        whole[..., 3] = alpha[..., 0]
    (np.clip(whole, 0, 1) * 255 + 0.5).astype(np.uint8).tofile(OUT / f"{len(sheets):02}.raw")
    sheets.append(whole)
    return len(sheets) - 1


def scan(name, part, ending="png", alpha=True):
    folder = SCANS / name / "textures"
    return add_sheet(pixels(folder / f"{part}_diff_1k.{ending}"), pixels(folder / f"{part}_alpha_1k.png") if alpha else None)


# ---- Shapes: arrays of corners (place 3, uv 2, normal 3, sees 1, colour 3, sheet 1, is bark 1) and triangles

def shape(place, uv, normal, sees, colour, sheet, bark, triangles):
    n = len(place)
    full = lambda a, w: np.broadcast_to(np.asarray(a, float).reshape(-1, w) if np.ndim(a) else np.full((1, w), float(a)), (n, w))
    return np.concatenate([full(place, 3), full(uv, 2), full(normal, 3), full(sees, 1), full(np.array(colour) * AS_IT_IS, 3), full(float(sheet), 1), full(float(bark), 1)], 1), np.asarray(triangles, int).reshape(-1, 3)


def together(parts):
    corners, triangles, at = [], [], 0
    for c, t in parts:
        corners.append(c)
        triangles.append(t + at)
        at += len(c)
    return np.concatenate(corners), np.concatenate(triangles)


def unit(a):
    return a / np.maximum(np.linalg.norm(a, axis=-1, keepdims=True), 1e-9)


class Mesh:
    """Triangles of a scan, with their corners apart: place and uv of each."""

    def __init__(self, mesh):
        mesh.calc_loop_triangles()
        count = len(mesh.loop_triangles)
        self.t = self.get(mesh.loop_triangles, "vertices", count, 3, np.int32)
        loops = self.get(mesh.loop_triangles, "loops", count, 3, np.int32)
        self.material = self.get(mesh.loop_triangles, "material_index", count, 1, np.int32)[:, 0]
        self.names = [m.name if m else "" for m in mesh.materials]
        self.v = self.get(mesh.vertices, "co", len(mesh.vertices), 3, np.float32).astype(float)
        self.n = self.get(mesh.vertices, "normal", len(mesh.vertices), 3, np.float32).astype(float)
        kind = mesh.attributes["UVMap" if "UVMap" in mesh.attributes else mesh.uv_layers[0].name]
        wide = 2 if kind.data_type == "FLOAT2" else 3
        self.uv = self.get(kind.data, "vector", len(mesh.loops), wide, np.float32)[:, :2].astype(float)[loops]
        self.uv[..., 1] = 1 - self.uv[..., 1]

    @staticmethod
    def get(what, name, count, wide, kind):
        out = np.empty(count * wide, kind)
        what.foreach_get(name, out)
        return out.reshape(count, wide)

    def of(self, word):
        return np.isin(self.material, [i for i, name in enumerate(self.names) if word in name])

    def thinned(self, word, count):
        """Only this material, in so many triangles."""
        t, uv = self.t[self.of(word)], self.uv[self.of(word)]
        used, back = np.unique(t, return_inverse=True)
        mesh = bpy.data.meshes.new(word)
        mesh.from_pydata(self.v[used].tolist(), [], back.reshape(-1, 3).tolist())
        uv = np.column_stack([uv.reshape(-1, 2)[:, 0], 1 - uv.reshape(-1, 2)[:, 1]])
        mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", uv.astype(np.float32).ravel())
        mesh.materials.append(bpy.data.materials.new(word))
        thing = bpy.data.objects.new(word, mesh)
        bpy.context.scene.collection.objects.link(thing)
        decimate = thing.modifiers.new("fewer", "DECIMATE")
        decimate.ratio = min(1, count / max(len(t), 1))
        bpy.context.view_layer.update()
        fewer = Mesh(bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get())))
        bpy.data.objects.remove(thing)
        return fewer

    def islands(self, chosen):
        """The triangles of each connected part."""
        t = self.t[chosen]
        if not len(t):
            return []
        label = np.arange(len(self.v))
        while True:
            new = label.copy()
            low = label[t].min(1)
            for k in range(3):
                np.minimum.at(new, t[:, k], low)
            new = new[new]
            if (new == label).all():
                break
            label = new
        which = label[t[:, 0]]
        order = np.argsort(which, kind="stable")
        return np.split(np.flatnonzero(chosen)[order], np.flatnonzero(np.diff(which[order])) + 1)


def load(folder, names):
    with bpy.data.libraries.load(str(next((SCANS / folder).glob("*.blend")))) as (_, to):
        to.objects = list(names)
    for thing in to.objects:
        bpy.context.scene.collection.objects.link(thing)
    bpy.context.view_layer.update()
    return to.objects


class Crown:
    """How far a tree reaches at each height, which says how deep inside it something is."""

    def __init__(self, places):
        self.tall = places[:, 2].max()
        level = np.clip(places[:, 2] / self.tall * 24, 0, 23.99).astype(int)
        r = np.hypot(places[:, 0], places[:, 1])
        far = np.array([np.percentile(r[level == i], 92) if (level == i).sum() > 5 else 0.3 for i in range(24)])
        self.far = np.maximum(np.convolve(np.pad(far, 1, "edge"), [0.25, 0.5, 0.25], "valid"), 0.35)

    def outward(self, p):
        """How much of the sky a leaf sees, and a normal as of the whole crown."""
        far = np.interp(p[:, 2] / self.tall * 24 - 0.5, np.arange(24), self.far)
        out = np.clip(np.hypot(p[:, 0], p[:, 1]) / far, 0, 1.1)
        up = p[:, 2] / self.tall
        sees = np.clip(0.22 + 0.62 * out**1.6 + 0.22 * up**2, 0, 1)
        return sees, unit(np.column_stack([p[:, :2] / far[:, None], 0.35 + 0.5 * up]))


def leaves(mesh, crown, word, sheet, tint, share, larger, as_cards, most=10**9):
    """Some of a tree's twigs, larger instead, whole or each as one flat card."""
    parts = [i for i in mesh.islands(mesh.of(word)) if len(i) <= most]
    out = []
    # By number, not each by chance: a small plant has few parts, and must not lose them all.
    kept = rng.permutation(len(parts))[:max(1, round(share * len(parts)))]
    for i in (parts[k] for k in sorted(kept)):
        p, uv = mesh.v[mesh.t[i]].reshape(-1, 3), mesh.uv[i].reshape(-1, 2)
        low, high = uv.min(0), uv.max(0)
        if as_cards:
            if min(high - low) < 0.03:
                continue
            fit, *_ = np.linalg.lstsq(np.column_stack([uv, np.ones(len(uv))]), p, rcond=None)
            uv = np.array([[low[0], low[1]], [high[0], low[1]], [high[0], high[1]], [low[0], high[1]]])
            p = np.column_stack([uv, np.ones(4)]) @ fit
            t = np.array([[0, 1, 2], [0, 2, 3]])
        else:
            joined, back = np.unique(np.round(np.column_stack([p, uv]), 5), axis=0, return_inverse=True)
            p, uv, t = joined[:, :3], joined[:, 3:], back.reshape(-1, 3)
        # From the end that is nearest to the trunk, so that it still hangs on its branch.
        root = p[np.hypot(p[:, 0], p[:, 1]).argmin()]
        p = root + (p - root) * larger
        flat = unit(np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]]).sum(0))
        sees, outward = crown.outward(p)
        flat = flat * np.sign(flat @ outward.mean(0) or 1)
        c = np.array(tint) * rng.uniform(0.86, 1.12) * (1, rng.uniform(0.95, 1.05), 1)
        out.append(shape(p, uv, unit(0.45 * flat + 0.75 * outward), sees[:, None], c, sheet, 0, t))
    return out


def wood(mesh, crown, word, sheet, most):
    """Bark, whose sheet repeats: the largest parts, up to so many triangles."""
    out = []
    size = lambda i: np.ptp(mesh.v[mesh.t[i]].reshape(-1, 3), 0).max()
    for i in sorted(mesh.islands(mesh.of(word)), key=size, reverse=True):
        most -= len(i)
        if most < 0:
            break
        rows = np.column_stack([mesh.t[i].ravel(), np.round(mesh.uv[i].reshape(-1, 2), 5)])
        joined, back = np.unique(rows, axis=0, return_inverse=True)
        at = joined[:, 0].astype(int)
        uv = joined[:, 1:] - np.floor(joined[:, 1:].min(0))
        uv *= min(1, 15.9 / max(uv.max(), 1e-6))
        sees, _ = crown.outward(mesh.v[at])
        out.append(shape(mesh.v[at], uv, mesh.n[at], np.clip(sees + 0.1, 0, 1)[:, None], TINTS["bark"], sheet, 1, back.reshape(-1, 3)))
    return out


# ---- The picture of a tree from afar

def set_up(whole, name):
    """Puts a shape into the scene alone, with its colours as if light came evenly from all of the sky."""
    corners, triangles = whole
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 12
    scene.cycles.use_denoising = False
    scene.cycles.transparent_max_bounces = 64
    scene.render.threads_mode, scene.render.threads = "FIXED", 8
    scene.render.film_transparent = True
    scene.view_settings.view_transform = "Raw"
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_mode = "RGBA"
    for thing in scene.collection.objects:
        thing.hide_render = True
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(corners[:, :3].tolist(), [], triangles.tolist())
    flat = triangles.ravel()
    uv = corners[flat, 3:5].copy()
    uv[:, 1] = 1 - uv[:, 1]
    mesh.uv_layers.new(name="UVMap").data.foreach_set("uv", uv.astype(np.float32).ravel())
    # Without this darkness in its depth it would be a flat green shape.
    # Each part of it looks another way, too, which one would miss.
    key = 0.55 + 0.60 * np.clip(corners[:, 5:8] @ np.array([0.35, -0.45, 0.82]), -0.4, 1)
    own = 0.72 + 0.56 * np.modf(np.abs(np.sin(np.round(corners[:, 8] * 200) + np.round(corners[:, 9] * 3000)) * 43758.5))[0]
    shown = np.column_stack([corners[:, 9:12] / AS_IT_IS * (0.08 + 1.05 * corners[:, 8:9] ** 1.4) * (key * own)[:, None], np.ones(len(corners))])
    mesh.color_attributes.new("shown", "FLOAT_COLOR", "POINT").data.foreach_set("color", shown.astype(np.float32).ravel())
    numbers = np.unique(corners[:, 12]).astype(int)
    for number in numbers:
        material = bpy.data.materials.new(f"{name} {number}")
        material.use_nodes = True
        tree = material.node_tree
        tree.nodes.clear()
        make = lambda kind: tree.nodes.new("ShaderNode" + kind)
        texture, light, clear, mix, out, times, colour = make("TexImage"), make("Emission"), make("BsdfTransparent"), make("MixShader"), make("OutputMaterial"), make("Mix"), make("VertexColor")
        image = bpy.data.images.new(f"{name} {number}", SIDE, SIDE, alpha=True, float_buffer=True, is_data=True)
        seen = sheets[number][::-1].copy()
        seen[..., :3] = np.where(seen[..., :3] <= 0.04045, seen[..., :3] / 12.92, ((seen[..., :3] + 0.055) / 1.055) ** 2.4)
        image.alpha_mode = "CHANNEL_PACKED"
        image.pixels.foreach_set(seen.ravel())
        texture.image = image
        colour.layer_name = "shown"
        times.data_type, times.blend_type = "RGBA", "MULTIPLY"
        times.inputs[0].default_value = 1
        link = tree.links.new
        link(texture.outputs[0], times.inputs[6])
        link(colour.outputs[0], times.inputs[7])
        link(times.outputs[2], light.inputs[0])
        link(texture.outputs[1], mix.inputs[0])
        link(clear.outputs[0], mix.inputs[1])
        link(light.outputs[0], mix.inputs[2])
        link(mix.outputs[0], out.inputs[0])
        mesh.materials.append(material)
    mesh.polygons.foreach_set("material_index", np.searchsorted(numbers, corners[triangles[:, 0], 12].astype(int)).astype(np.int32))
    thing = bpy.data.objects.new(name, mesh)
    scene.collection.objects.link(thing)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.data.type, camera.data.clip_end = "ORTHO", 500
    return thing, camera


def shot(camera, place, turned, size, across, down):
    """What an even camera sees, `size` m along the longer side of the picture."""
    scene = bpy.context.scene
    scene.render.resolution_x, scene.render.resolution_y = across, down
    camera.location, camera.rotation_euler, camera.data.ortho_scale = place, turned, size
    scene.render.filepath = str(OUT / "far.exr")
    bpy.ops.render.render(write_still=True)
    image = bpy.data.images.load(str(OUT / "far.exr"))
    image.colorspace_settings.name = "Non-Color"
    got = np.empty(len(image.pixels), np.float32)
    image.pixels.foreach_get(got)
    bpy.data.images.remove(image)
    return got.reshape(down, across, 4)[::-1].copy()


def as_sheet(both, fuller=1.1):
    alpha = both[..., 3:]
    colour = np.where(alpha > 0.02, both[..., :3] / np.maximum(alpha, 0.02), 0)
    colour = np.where(alpha > 0.02, colour, colour.sum((0, 1)) / max((alpha > 0.02).sum(), 1))
    return add_sheet(coded(colour), np.minimum(alpha * fuller, 1))


def coded(light):
    """As the screen's numbers."""
    return np.where(light <= 0.0031308, light * 12.92, 1.055 * np.maximum(light, 1e-9) ** (1 / 2.4) - 0.055)


def picture(whole, name):
    """From the front and from the side, beside each other."""
    corners, _ = whole
    thing, camera = set_up(whole, name)
    # Each picture is twice as high as it is wide.
    tall = max(corners[:, 2].max() * 1.01, 4 * np.abs(corners[:, :2]).max() * 1.01)
    both = np.zeros((SIDE, SIDE, 4), np.float32)
    for view in range(2):
        turn = view * np.pi / 2
        both[:, view * SIDE // 2 : (view + 1) * SIDE // 2] = shot(camera, (100 * np.sin(turn), -100 * np.cos(turn), tall / 2), (np.pi / 2, 0, turn), tall, SIDE // 2, SIDE)
    bpy.data.objects.remove(thing)
    return as_sheet(both), tall / 4, tall


def from_afar(whole, name, bright=1.0):
    sheet, half, tall = picture(whole, name)
    out = []
    for view in range(2):
        across = np.array([[1.0, 0, 0], [0, 1.0, 0]][view])
        rows, columns = np.linspace(0, 1, 4), np.array([0, 0.5, 1])
        p, uv, n = [], [], []
        for v in rows:
            for u in columns:
                p.append(across * half * (2 * u - 1) + np.array([0, 0, tall * v]))
                uv.append([view / 2 + 0.002 + 0.496 * u, 0.998 - 0.995 * v])
                n.append(across * (2 * u - 1) * 0.8 + np.array([0, 0, 0.3 + 0.5 * v]))
        t = [[r * 3 + c, r * 3 + c + 1, r * 3 + c + 4] for r in range(3) for c in range(2)] + [[r * 3 + c, r * 3 + c + 4, r * 3 + c + 3] for r in range(3) for c in range(2)]
        out.append(shape(p, uv, unit(np.array(n)), 0.9, (bright, bright, bright), sheet, 0, t))
    return together(out)


# ---- Trees

def tree(folder, letter, leaf_sheet, bark_sheet, word, share, larger):
    coarse, = load(folder, [f"{folder}_{letter}_LOD2"])
    whole = Mesh(coarse.data)
    crown = Crown(whole.v[np.unique(whole.t[whole.of("twig")])])
    trunk_sheet = scan(folder, f"{folder}_trunk_{letter}", alpha=False)
    trunk = lambda count: wood(whole.thinned("trunk", count), crown, "trunk", trunk_sheet, 10**9)
    branches = lambda count: wood(whole.thinned("bark", count), crown, "bark", bark_sheet, count)
    is_pine = word == "pine"
    # The pine's cones and single needles are more than all the rest.
    twigs = lambda share, larger, as_cards: leaves(whole, crown, "twig", leaf_sheet, TINTS[word], share, larger, as_cards, 40 if is_pine else 10**9)
    near = trunk(700) + branches(2200) + twigs(share, larger, is_pine)
    middle = trunk(140) + branches(260) + twigs(share * 0.32, larger * 1.55, True)
    full = trunk(700) + branches(3000) + twigs(share * (1.5 if is_pine else 1.0), 1.1, is_pine)
    shapes = [together(near), together(middle), from_afar(together(full), folder + letter)]
    say(folder, letter, "triangles", [len(t) for _, t in shapes], "tall", round(crown.tall, 1))
    bpy.data.objects.remove(coarse)
    forest.append(together(full))
    return shapes


# Whole trees, for the pictures of a forest.
forest = []


def broad(number, bark_sheet, spray_sheet, spray):
    """A broadleaf tree 15 m high. Its leaves are cards with a spray of them each."""
    whole = broad_scan
    SCALE = 3.3
    parts = whole.islands(whole.of("leaves"))
    middles = np.array([whole.v[np.unique(whole.t[i])].mean(0) for i in parts]) * SCALE
    crown = Crown(middles)
    trunk = lambda word, count: [(np.concatenate([c[:, :3] * SCALE, c[:, 3:]], 1), t) for c, t in wood(whole.thinned(word, count * 2), scaled_crown, "", bark_sheet, count * 3)]
    scaled_crown = Crown(middles / SCALE)

    def sprays(count, size):
        chosen = middles[rng.choice(len(middles), count, replace=count > len(middles))]
        sees, outward = crown.outward(chosen)
        out = []
        for p, one_sees, way in zip(chosen, sees, outward):
            left, top = 0.5 * rng.integers(2), 0.5 * rng.integers(2)
            # Leaves lie flat, and hang a little on the outside.
            up = unit(np.array([0, 0, 1.0]) + 0.9 * way + rng.normal(0, 0.45, 3))
            across = unit(np.cross(up, rng.normal(0, 1, 3)))
            ahead = np.cross(up, across)
            half = 0.5 * size * rng.uniform(0.75, 1.25)
            corners = p + half * np.array([-across - ahead, across - ahead, across + ahead, -across + ahead])
            uv = np.array([left, top]) + 0.5 * np.array([[0.02, 0.98], [0.98, 0.98], [0.98, 0.02], [0.02, 0.02]])
            colour = np.array(TINTS["broad"]) * rng.uniform(0.82, 1.15) * (rng.uniform(0.92, 1.1), 1, 1)
            out.append(shape(corners, uv, unit(0.4 * up + 0.8 * way), one_sees, colour, spray_sheet, 0, [[0, 1, 2], [0, 2, 3]]))
        return out

    near = trunk("trunk", 260) + trunk("branches", 700) + sprays(1300, spray * 1.42)
    middle = trunk("trunk", 90) + trunk("branches", 60) + sprays(340, spray * 2.4)
    full = together(trunk("trunk", 260) + trunk("branches", 900) + sprays(3600, spray * 1.05))
    forest.append(full)
    shapes = [together(near), together(middle), from_afar(full, f"broad{number}", 0.78)]
    say("broad", number, "triangles", [len(t) for _, t in shapes], "leaves", len(parts), "tall", round(crown.tall, 1))
    return shapes


def sprays_of(folder, names, leaf_sheet):
    """A sheet with four sprays of leaves seen from above, and how many m wide each is there."""
    both, wide = np.zeros((SIDE, SIDE, 4), np.float32), 0.0
    things = load(folder, names)
    wide = max(max(thing.dimensions[:2]) for thing in things) * 1.04
    for number, thing in enumerate(things):
        mesh = Mesh(thing.data)
        corners = mesh.v[mesh.t].reshape(-1, 3)
        corners = corners - (corners.min(0) + corners.max(0)) / 2
        whole = shape(corners, mesh.uv.reshape(-1, 2), (0, 0, 1), 1.0, (1, 1, 1), leaf_sheet, 0, np.arange(len(corners)))
        seen, camera = set_up(whole, f"spray{number}")
        half = SIDE // 2
        both[number // 2 * half : (number // 2 + 1) * half, number % 2 * half : (number % 2 + 1) * half] = shot(camera, (0, 0, 50), (0, 0, 0), wide, half, half)
        bpy.data.objects.remove(seen)
        bpy.data.objects.remove(thing)
    return as_sheet(both), wide


# ---- Forest that is only a picture

def wall(name):
    """Some 16 m of dense forest: nothing is to be seen through its lower part."""
    WIDE, TALL = 16.0, 26.0
    parts = []
    for row in range(3):
        for i in range(5):
            corners, triangles = forest[rng.integers(len(forest))]
            size, turn = rng.uniform(0.8, 1.25) * (1 if row else 0.85), rng.uniform(0, 2 * np.pi)
            # It goes on at its ends, so that two walls beside each other match about.
            x = (i + rng.uniform(-0.4, 0.4)) / 5 * WIDE
            for aside in (-WIDE, 0, WIDE):
                c = corners.copy()
                c[:, 0] = size * (corners[:, 0] * np.cos(turn) - corners[:, 1] * np.sin(turn)) + x - WIDE / 2 + aside
                c[:, 1] = size * (corners[:, 0] * np.sin(turn) + corners[:, 1] * np.cos(turn)) + 3.2 * row
                c[:, 2] *= size
                # The rows behind are darker.
                c[:, 8] *= 1 - 0.25 * row
                parts.append((c, triangles))
    thing, camera = set_up(together(parts), name)
    seen = shot(camera, (0, -100, TALL / 2), (np.pi / 2, 0, 0), TALL, int(SIDE * WIDE / TALL) // 2 * 2, SIDE)
    bpy.data.objects.remove(thing)
    wide = np.asarray([np.interp(np.linspace(0, seen.shape[1] - 1, SIDE), np.arange(seen.shape[1]), row[:, k]) for row in seen for k in range(4)], np.float32).reshape(SIDE, 4, SIDE).transpose(0, 2, 1)
    # The gaps between trunks are dark.
    height = 1 - (np.arange(SIDE) + 0.5) / SIDE
    fill = np.clip((0.44 - height) / 0.08, 0, 1)[:, None] * (1 - wide[..., 3])
    wide[..., :3] += fill[..., None] * np.array([0.010, 0.016, 0.008])
    wide[..., 3] += fill
    # Its upper part gets narrower, or else a crown at its end would be cut straight.
    at = np.abs(np.linspace(-1, 1, SIDE))[None]
    ragged = sum(0.05 / k * np.sin(height[:, None] * 40 * k + 9 * k + 2 * np.sign(np.linspace(-1, 1, SIDE))[None]) for k in (1, 2.3, 5.1))
    wide *= np.clip((1 - 1.5 * np.maximum(height[:, None] - 0.40, 0) + ragged * (height[:, None] > 0.40) - at) * 40 + 1, 0, 1)[..., None]
    sheet = as_sheet(wide, 1.1)
    p = np.array([[x * WIDE / 2, 0, z * TALL] for z in (0, 0.5, 1) for x in (-1, 0, 1)])
    uv = np.array([[0.5 + x * 0.499, 0.997 - 0.994 * z] for z in (0, 0.5, 1) for x in (-1, 0, 1)])
    normal = unit(np.array([[0.5 * x, -0.9, 0.2 + 0.7 * z] for z in (0, 0.5, 1) for x in (-1, 0, 1)]))
    t = [[r * 3 + c, r * 3 + c + 1, r * 3 + c + 4] for r in range(2) for c in range(2)] + [[r * 3 + c, r * 3 + c + 4, r * 3 + c + 3] for r in range(2) for c in range(2)]
    say(name)
    # As bark, since what counts as leaves fades where it is seen from its edge, and one looks along these on every straight.
    return [shape(p, uv, normal, 0.75, (0.9, 0.9, 0.9), sheet, 1, t)] * 3


def litter(name):
    """Old leaves on the ground, 5 m wide, with a ragged edge."""
    at = np.stack(np.meshgrid(*[np.linspace(-1, 1, SIDE)] * 2), -1)
    around, away = np.arctan2(at[..., 1], at[..., 0]), np.hypot(at[..., 0], at[..., 1])
    edge = 0.80 + sum(0.13 / k ** 0.7 * np.sin(k * around + rng.uniform(0, 6.28)) for k in (2, 3, 5, 9, 17, 31))
    seen = pixels(SCANS / name / "Diffuse.jpg")
    step = len(seen) // SIDE
    seen = seen.reshape(SIDE, step, SIDE, step, 4).mean((1, 3))
    sheet = add_sheet(seen, np.clip((edge - away) * 12 + 0.5, 0, 1)[..., None])
    corners = np.array([[-1, -1], [1, -1], [1, 1], [-1, 1]])
    flat = shape(np.column_stack([corners * 2.5, np.full(4, 0.07)]), corners * 0.499 + 0.5, (0, 0, 1), 0.62, (0.46, 0.47, 0.44), sheet, 1, [[0, 1, 2], [0, 2, 3]])
    return [flat, flat, None]


# ---- What is low

def low(folder, name, sheet, tint, tall, word="", share=(1.0, 0.4), larger=(1.0, 1.6), cards=(False, False), foot=None):
    """A plant of a scan, `tall` m high, whole and in larger parts. `foot` is a sheet for its bark."""
    thing, = load(folder, [name])
    mesh = Mesh(thing.data)
    size = tall / np.ptp(mesh.v[:, 2])
    mesh.v = mesh.v * size
    mesh.v[:, 2] -= mesh.v[:, 2].min()
    crown = Crown(mesh.v)
    stem = lambda count: wood(mesh.thinned("branches", count * 2), crown, "", foot, count) if foot is not None else []
    out = [together(leaves(mesh, crown, word, sheet, tint, s, l, c) + stem(n)) for s, l, c, n in zip(share, larger, cards, (120, 30))]
    bpy.data.objects.remove(thing)
    say(name, "triangles", [len(t) for _, t in out])
    return [*out, None]


def stump(folder, name, sheet, count, size):
    thing, = load(folder, [name])
    mesh = Mesh(thing.data)
    mesh.v = mesh.v * size
    mesh.v[:, 2] -= mesh.v[:, 2].min() + 0.05
    crown = Crown(np.maximum(mesh.v, 0.01))
    out = [together(wood(mesh.thinned("", n), crown, "", sheet, 10**9)) for n in (count, count // 5)]
    bpy.data.objects.remove(thing)
    return [*out, None]


# ---- Grass, a square metre each

# Where each plant is on its scan's picture, in 640ths: left, top, right, bottom.
TUFTS = [(130, 480, 305, 569), (374, 482, 512, 551), (18, 556, 125, 628), (152, 566, 326, 628), (366, 566, 500, 636)]
BLADES = [(222, 14, 306, 201), (340, 14, 430, 150), (28, 268, 120, 348), (180, 254, 299, 346), (343, 224, 458, 350), (500, 200, 606, 350), (28, 430, 116, 636), (156, 398, 248, 636), (270, 434, 394, 636), (447, 420, 556, 636)]


def cards(count, rects, sheet, tint, height, wide, rows, dark, half=(1.0, 1.0)):
    out = []
    for _ in range(count):
        left, top, right, bottom = np.array(rects[rng.integers(len(rects))]) / 640
        h = height * rng.uniform(0.7, 1.3)
        w = h * (right - left) / (bottom - top) * wide
        turn, lean = rng.uniform(0, 2 * np.pi), rng.normal(0, 0.35)
        across, ahead = np.array([np.cos(turn), np.sin(turn), 0]), np.array([-np.sin(turn), np.cos(turn), 0])
        foot = np.array([*(rng.uniform(-1, 1, 2) * half), -0.012])
        p, uv, n, sees = [], [], [], []
        for v in np.linspace(0, 1, rows + 1):
            for u in (0, 1):
                p.append(foot + across * w * (u - 0.5) + ahead * lean * h * v * v + np.array([0, 0, h * v]))
                uv.append([left + (right - left) * u, bottom + (top - bottom) * v])
                n.append(np.array([0, 0, 1.0]) + ahead * 0.25 * np.sign(lean) + across * (u - 0.5) * 0.4)
                sees.append(dark + (1 - dark) * v**0.8)
        t = [q for r in range(rows) for q in ([2 * r, 2 * r + 1, 2 * r + 3], [2 * r, 2 * r + 3, 2 * r + 2])]
        dry = rng.random() < 0.07
        c = np.array(tint) * rng.uniform(0.8, 1.15) * ((1.18, 1.0, 0.85) if dry else (1, 1, 1))
        out.append(shape(p, uv, unit(np.array(n)), np.array(sees)[:, None], c, sheet, 0, t))
    return out


def square(tuft_sheet, blade_sheet, earth_sheet):
    """Of a lawn, 2 m wide."""
    # What one sees between the blades is dark, and not the lawn that is painted on the ground.
    corners = np.array([[-1, -1], [1, -1], [1, 1], [-1, 1]]) * 1.04
    mat = [shape(np.column_stack([corners, np.full(4, 0.035)]), corners + 1.5, (0, 0, 1), 0.75, (0.42, 0.62, 0.30), earth_sheet, 1, [[0, 1, 2], [0, 2, 3]])]
    near = cards(540, TUFTS, tuft_sheet, TINTS["tuft"], 0.095, 0.95, 2, 0.25) + cards(200, BLADES[-4:], blade_sheet, TINTS["blade"], 0.12, 0.55, 2, 0.3)
    middle = cards(210, TUFTS, tuft_sheet, TINTS["tuft"], 0.11, 1.75, 1, 0.35)
    return [together(near + mat), together(middle + mat), None]


def long_grass(tuft_sheet, blade_sheet):
    """A metre of what no mower reaches, along a wall."""
    half = (0.55, 0.22)
    dry = tuple(np.array(TINTS["blade"]) * (1.12, 1.0, 0.85))
    near = cards(70, BLADES, blade_sheet, dry, 0.34, 0.8, 3, 0.3, half) + cards(26, TUFTS, tuft_sheet, TINTS["tuft"], 0.15, 1.1, 2, 0.25, half)
    middle = cards(24, BLADES, blade_sheet, dry, 0.36, 1.5, 1, 0.35, half)
    return [together(near), together(middle), None]


def reeds(blade_sheet):
    half = (0.8, 0.5)
    tint = tuple(np.array(TINTS["blade"]) * (1.05, 0.92, 0.72))
    return [together(cards(n, BLADES[-4:], blade_sheet, tint, 1.55, wide, rows, 0.25, half)) for n, wide, rows in ((60, 0.42, 3), (22, 0.8, 1))] + [None]


def canopy(trees):
    """Some 16 m of the forest's inside, which one sees only from the air."""
    parts = []
    for i in range(7):
        corners, triangles = trees[rng.integers(len(trees))]
        c, turn, size = corners.copy(), rng.uniform(0, 2 * np.pi), rng.uniform(0.75, 1.15)
        x, y, nx, ny = corners[:, 0], corners[:, 1], corners[:, 5], corners[:, 6]
        at = np.array([i % 3 - 1, i // 3 - 1]) * 5.4 + rng.uniform(-2, 2, 2)
        c[:, 0], c[:, 1], c[:, 2] = size * (np.cos(turn) * x - np.sin(turn) * y) + at[0], size * (np.sin(turn) * x + np.cos(turn) * y) + at[1], corners[:, 2] * size
        c[:, 5], c[:, 6] = np.cos(turn) * nx - np.sin(turn) * ny, np.sin(turn) * nx + np.cos(turn) * ny
        c[:, 9:12] *= rng.uniform(0.8, 1.1)
        parts.append((c, triangles))
    return [None, None, together(parts)]


# ---- Files

def digest(data):
    """As `digest` in game/scenery/src/all/images.rs."""
    total = 0xCBF29CE484222325
    for (word,) in struct.iter_unpack("<Q", data):
        total = (total ^ word) * 0x9E3779B97F4A7C15 % 2**64
        total ^= total >> 32
    return total


def stored(kinds):
    head, body = [], []
    form = np.dtype([("place", "<f4", 3), ("uv", "<u2", 2), ("normal", "i1", 3), ("sees", "u1"), ("colour", "u1", 3), ("what", "u1")])
    for kind in kinds:
        for one in kind:
            if one is None:
                head.append(struct.pack("<II", 0, 0))
                continue
            c, t = one
            row = np.zeros(len(c), form)
            row["place"], row["uv"] = c[:, :3], np.clip(np.round(c[:, 3:5] / 16 * 65535), 0, 65535)
            row["normal"], row["sees"] = np.round(unit(c[:, 5:8]) * 127), np.round(np.clip(c[:, 8], 0, 1) * 255)
            row["colour"], row["what"] = np.round(np.sqrt(np.clip(c[:, 9:12], 0, 1)) * 255), c[:, 12] * 2 + c[:, 13]
            head.append(struct.pack("<II", len(c), t.size))
            body += [row.tobytes(), t.astype("<u4").tobytes()]
    data = b"".join(head + body)
    data += bytes(-len(data) % 8)
    return struct.pack("<4sIIIQ", b"TBTS", 16, len(kinds), 0, digest(data)) + data


OUT.mkdir(parents=True, exist_ok=True)
bpy.ops.wm.read_factory_settings(use_empty=True)
fir, pine = scan("fir_tree_01", "fir_tree_01_twig"), scan("pine_tree_01", "pine_tree_01_twig")
tuft, blade = scan("grass_medium_01", "grass_medium_01", "jpg"), scan("grass_bermuda_01", "grass_bermuda_01", "jpg")
fir_bark, pine_bark = scan("fir_tree_01", "fir_tree_01_bark", alpha=False), scan("pine_tree_01", "pine_tree_01_bark", alpha=False)
kinds = {}
for letter, share, larger in (("a", 0.5, 1.2), ("b", 0.8, 1.1), ("c", 1.0, 1.1)):
    kinds["fir_" + letter] = tree("fir_tree_01", letter, fir, fir_bark, "fir", share, larger)
for letter in "abc":
    kinds["pine_" + letter] = tree("pine_tree_01", letter, pine, pine_bark, "pine", 0.55, 1.5)
single = scan("tree_small_02", "tree_small_02_leaves")
spray, spray_wide = sprays_of("tree_small_02", [f"tree_small_02_leaves_{c}_LOD1" for c in "abcd"], single)
broad_bark = scan("tree_small_02", "tree_small_02", "jpg", alpha=False)
thing, = load("tree_small_02", ["tree_small_02_LOD1"])
broad_scan = Mesh(thing.data)
bpy.data.objects.remove(thing)
for number, letter in enumerate("ab"):
    kinds["broad_" + letter] = broad(number, broad_bark, spray, spray_wide * 3.3)
# Those deep in the forest, of which one sees next to nothing, are flat from everywhere.
kinds.update({"flat_" + name: [one[2]] * 3 for name, one in list(kinds.items())})
for letter in "ab":
    kinds["wall_" + letter] = wall("wall_" + letter)
for letter in "abcd":
    kinds["lawn_" + letter] = square(tuft, blade, fir_bark)
for letter in "ab":
    kinds["long_" + letter] = long_grass(tuft, blade)
shrub, fern, nettle = (scan(name, name, "jpg") for name in ("shrub_01", "fern_02", "nettle_plant"))
young, young_bark = scan("fir_sapling", "fir_sapling_twigs"), scan("fir_sapling", "fir_sapling_branches", alpha=False)
for letter, tall in (("a", 1.5), ("b", 1.1)):
    kinds["shrub_" + letter] = low("shrub_01", f"shrub_01_{letter}_LOD3", shrub, TINTS["shrub"], tall)
for letter, one, tall in (("a", "a", 0.55), ("b", "d", 0.45)):
    kinds["fern_" + letter] = low("fern_02", f"fern_02_{one}", fern, TINTS["fern"], tall, larger=(1.0, 1.3))
for letter, tall in (("a", 0.95), ("b", 0.8)):
    kinds["nettle_" + letter] = low("nettle_plant", f"nettle_plant_tall_{letter}_LOD3", nettle, TINTS["nettle"], tall)
for letter, tall in (("a", 1.7), ("b", 1.3)):
    kinds["young_" + letter] = low("fir_sapling", f"fir_sapling_{letter}", young, TINTS["fir"], tall, "twigs", (0.5, 0.14), (1.4, 2.4), (True, True), young_bark)
kinds["stump_a"] = stump("tree_stump_01", "tree_stump_01", scan("tree_stump_01", "tree_stump_01", "jpg", alpha=False), 500, 0.7)
kinds["stump_b"] = stump("dead_tree_trunk", "dead_tree_trunk", scan("dead_tree_trunk", "dead_tree_trunk", "jpg", alpha=False), 400, 1.2)
kinds["litter"] = litter("forest_floor")
kinds["reeds"] = reeds(blade)
kinds.update(things.make(SimpleNamespace(**globals())))
say("things")
for letter in "abc":
    kinds["canopy_" + letter] = canopy([one[2] for name, one in kinds.items() if name[:4] in ("fir_", "pine", "broa")])
(OUT / "kinds.txt").write_text("".join(name + "\n" for name in kinds))
(OUT / "plants.shapes").write_bytes(stored(list(kinds.values())))
say("sheets", len(sheets), "kinds", len(kinds))
(OUT / "far.exr").unlink(missing_ok=True)
say("done")
