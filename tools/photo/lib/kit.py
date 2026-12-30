"""What a kit gets as `k` in Blender: scans, sheets, thinning and pictures from afar. README.md says how to use it."""
from pathlib import Path

import bpy
import numpy as np

from lib.files import AS_IT_IS, GREY, GROUND, OWN, SIDE, Wrong, colours, mark, surfaces
from lib.shapes import coded, dice, shape, together, unit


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


class Kit:
    """One kit while it is made. `work` gets its raw sheets."""

    def __init__(self, scans, work, threads, shared):
        self.scans, self.work, self.threads, self.shared = scans, Path(work), threads, Path(shared)
        self.sheets, self.painted, self.tables = [], {}, set()
        self.rng = dice(1)

    def dice(self, seed, thrown=0, half=None):
        self.rng = dice(seed, thrown, half)

    # ---- Sheets

    def pixels(self, *path):
        """A picture of a scan, such as `"old_planks_02", "Diffuse.jpg"`: rows from the top, RGBA from 0 to 1."""
        image = bpy.data.images.load(str(self.scans.file(*path)), check_existing=True)
        image.colorspace_settings.name = "Non-Color"
        out = np.empty(len(image.pixels), np.float32)
        image.pixels.foreach_get(out)
        return out.reshape(image.size[1], image.size[0], 4)[::-1]

    def squared(self, *path):
        """The same, as large as a sheet."""
        seen = self.pixels(*path)
        high, wide = seen.shape[:2]
        if high != wide or high < SIDE or high % SIDE:
            raise Wrong(f"{'/'.join(map(str, path))} has {wide} by {high} pixels: a sheet needs a square of {SIDE} or a multiple")
        step = high // SIDE
        return seen.reshape(SIDE, step, SIDE, step, 4).mean((1, 3)) if step > 1 else seen

    def add_sheet(self, colour, alpha=None):
        """A sheet of the kit's own, and its number. Without `alpha` it is solid."""
        whole = np.ones((SIDE, SIDE, 4), np.float32)
        whole[..., :3] = colour[..., :3]
        if alpha is not None:
            whole[..., 3] = alpha[..., 0]
        (np.clip(whole, 0, 1) * 255 + 0.5).astype(np.uint8).tofile(self.work / f"{len(self.sheets):02}.raw")
        self.sheets.append(whole)
        return OWN + len(self.sheets) - 1

    def scan(self, name, part, ending="png", alpha=True):
        """The picture that a plant or thing of Poly Haven has on it."""
        return self.add_sheet(self.pixels(name, "textures", f"{part}_diff_1k.{ending}"), self.pixels(name, "textures", f"{part}_alpha_1k.png") if alpha else None)

    def painted_scan(self, *path, grey=0.0, mask=None, pale=1.0):
        """With `grey`, all its colours get that brightness, so that it can be painted. `pale` is how much of its colour stays.
        `mask` is the path of what is solid."""
        seen = self.squared(*path)
        light = seen[..., :3].mean(-1, keepdims=True)
        seen = np.concatenate([light + (seen[..., :3] - light) * pale, seen[..., 3:]], -1)
        if grey:
            light = seen[..., :3].mean(-1, keepdims=True)
            seen = np.repeat(np.clip(light / light.mean() * grey, 0, 1), 4, -1)
        return self.add_sheet(seen, None if mask is None else self.squared(*mask)[..., :1])

    def surface(self, name):
        """The number of a shared surface of surfaces.txt. The track's land.py has to say SURFACES = True."""
        self.tables.add("surfaces.txt")
        known = surfaces()
        if name not in known:
            raise Wrong(f"surfaces.txt has no {name}, only {', '.join(known)}")
        return known[name][0]

    def wide(self, sheet, own=2.0):
        """How many m of a wall a sheet covers: what surfaces.txt says, or `own` for one that isn't shared."""
        return next((wide for number, wide in surfaces().values() if number == sheet), own) if GROUND <= sheet < OWN else own

    def colour(self, name, times=1.0):
        """One of colours.txt, for a corner on a shared surface, `times` as bright."""
        self.tables.add("colours.txt")
        known = colours()
        if name not in known:
            raise Wrong(f"colours.txt has no {name}")
        return tuple(part * times / AS_IT_IS for part in known[name])

    def seen(self, number):
        """The pixels of any sheet that a shape may have."""
        if number >= OWN:
            return self.sheets[number - OWN]
        if number < GROUND:
            raise Wrong("a picture from afar can't show the ground's sheets")
        if number not in self.painted:
            path = self.shared / f"{number:02}.raw"
            self.scans.used[f"surfaces/{number:02}.raw"] = mark(path) if path.exists() else None
            if not path.exists():
                return np.dstack([np.full((SIDE, SIDE, 3), GREY, np.float32), np.ones((SIDE, SIDE), np.float32)])
            self.painted[number] = np.fromfile(path, np.uint8).reshape(SIDE, SIDE, 4).astype(np.float32) / 255
            # Their alpha is their height, and they are solid.
            self.painted[number][..., 3] = 1
        return self.painted[number]

    # ---- Models of scans

    def load(self, folder, names):
        """Objects of a scan's .blend file."""
        found = self.scans.find(folder)
        blend = next(iter(sorted(found.glob("*.blend"))), None) if found else None
        if blend is None:
            raise Wrong(f"no .blend file of the scan {folder}")
        with bpy.data.libraries.load(str(self.scans.file(folder, blend.name))) as (there, to):
            missing = set(names) - set(there.objects)
            if missing:
                raise Wrong(f"{folder} has no {', '.join(sorted(missing))}, only {', '.join(there.objects)}")
            to.objects = list(names)
        for thing in to.objects:
            bpy.context.scene.collection.objects.link(thing)
        bpy.context.view_layer.update()
        return to.objects

    def remove(self, thing):
        bpy.data.objects.remove(thing)

    # ---- Pictures from afar

    def set_up(self, whole, name):
        """Puts a shape into the scene alone, with its colours as if light came evenly from all of the sky."""
        corners, triangles = whole
        scene = bpy.context.scene
        scene.render.engine = "CYCLES"
        scene.cycles.device = "CPU"
        scene.cycles.samples = 12
        scene.cycles.use_denoising = False
        scene.cycles.transparent_max_bounces = 64
        scene.render.threads_mode, scene.render.threads = "FIXED", self.threads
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
            seen = self.seen(number)[::-1].copy()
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

    def shot(self, camera, place, turned, size, across, down):
        """What an even camera sees, `size` m along the longer side of the picture."""
        scene = bpy.context.scene
        scene.render.resolution_x, scene.render.resolution_y = across, down
        camera.location, camera.rotation_euler, camera.data.ortho_scale = place, turned, size
        scene.render.filepath = str(self.work / "far.exr")
        bpy.ops.render.render(write_still=True)
        image = bpy.data.images.load(str(self.work / "far.exr"))
        image.colorspace_settings.name = "Non-Color"
        got = np.empty(len(image.pixels), np.float32)
        image.pixels.foreach_get(got)
        bpy.data.images.remove(image)
        return got.reshape(down, across, 4)[::-1].copy()

    def as_sheet(self, both, fuller=1.1):
        alpha = both[..., 3:]
        colour = np.where(alpha > 0.02, both[..., :3] / np.maximum(alpha, 0.02), 0)
        colour = np.where(alpha > 0.02, colour, colour.sum((0, 1)) / max((alpha > 0.02).sum(), 1))
        return self.add_sheet(coded(colour), np.minimum(alpha * fuller, 1))

    def picture(self, whole, name):
        """From the front and from the side, beside each other."""
        corners, _ = whole
        thing, camera = self.set_up(whole, name)
        # Each picture is twice as high as it is wide.
        tall = max(corners[:, 2].max() * 1.01, 4 * np.abs(corners[:, :2]).max() * 1.01)
        both = np.zeros((SIDE, SIDE, 4), np.float32)
        for view in range(2):
            turn = view * np.pi / 2
            both[:, view * SIDE // 2 : (view + 1) * SIDE // 2] = self.shot(camera, (100 * np.sin(turn), -100 * np.cos(turn), tall / 2), (np.pi / 2, 0, turn), tall, SIDE // 2, SIDE)
        bpy.data.objects.remove(thing)
        return self.as_sheet(both), tall / 4, tall

    def from_afar(self, whole, name, bright=1.0):
        sheet, half, tall = self.picture(whole, name)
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
