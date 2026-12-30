"""Shop fronts of the old town and of the blocks of about 1900, in parts that places/moewenkai/shops.py sets side by side.

A front is wood that stands 0.3 m before a house's wall. All its parts have their back on the wall, at y 0, and their foot on the pavement:

- `bay_SHOP` is a window with its goods, `bay_SHOP_mirrored` the same for the next window, and `door_PAINT` a door. Each has its own piece
  of the board above and of the plinth, and wings that stand back a little: it is WIDE in all. Set closer than that, down to CLOSE from
  middle to middle, the wings slide behind each other and behind the posts of their neighbours, so a few sizes fill any front.
- `pier_PAINT` goes further back behind the wings where a gap is left all the same, of 0.55 m at most.
- `name_SHOP` stands before the board above, with two lamps on it.
- `awning_CLOTH` is 2.4 m of an awning, and `sign_SHOP` hangs from the wall, with the lower edge of its board at 0.
- `menu` and `cask` stand on the pavement.

The goods are modelled here too, but in so many triangles that the game gets a picture of them: `Window` draws it, with light from
lamps above, and near by some of the same goods stand before it.
"""
import bpy
import numpy as np

from lib.files import SIDE
from lib.shapes import coded, moved, shape, together, unit
from lib.solids import FOOT, Solids

# Of the front, in m: the middle of a window to the edge of its glass, and from the pavement up to the parts above each other.
GLASS, HALF, SILL, LIGHT, TOP, HEAD = 0.88, 1.05, 0.68, 2.28, 2.55, 3.14
OUT, HIGH = 0.30, LIGHT - SILL
# With its wings, and how close the middles of two may come before a wing shows behind the glass beside it.
WIDE, CLOSE = 2.6, 2.2
# Paint of the wood, by the names of colours.txt, and the colour of the letters on it. All names are made up.
PAINTS = {"green": ("door_green", 1.25), "blue": ("door_blue", 1.35), "red": ("door_red", 1.45), "oak": ("varnish", 0.85)}
GOLD, BONE = (0.44, 0.31, 0.12), (0.50, 0.46, 0.36)
SHOPS = {
    "bakery": ("oak", "Bäckerei Krustmann", GOLD),
    "books": ("green", "Bücher Blätterwick", GOLD),
    "pub": ("red", "Zur krummen Boje", GOLD),
    "chandlery": ("blue", "Tauwerk Hinrup", BONE),
    "cheese": ("red", "Käse Lochmeier", BONE),
    "tea": ("green", "Tee Dünenblatt", BONE),
    "clocks": ("oak", "Uhren Tickebarth", BONE),
    "flowers": ("blue", "Blumen Rankwitt", GOLD),
}
# Two colours of each cloth, as they are after years in the sun, and how wide its stripes are.
CLOTHS = {"blue": ((0.46, 0.45, 0.41), (0.105, 0.155, 0.230), 0.15), "green": ((0.46, 0.44, 0.38), (0.110, 0.180, 0.135), 0.15),
          "red": ((0.45, 0.42, 0.36), (0.235, 0.085, 0.070), 0.20), "sand": ((0.40, 0.35, 0.26), (0.37, 0.32, 0.235), 0.60),
          # Without stripes, for shops behind braking boards, which are white.
          "dark": ((0.075, 0.095, 0.080), (0.070, 0.090, 0.075), 0.60)}

# Where things are on the two sheets, in pixels: left, top, wide, high.
CELL = SIDE // 3
PANES = {name: (i % 3 * CELL, i // 3 * CELL, CELL, CELL) for i, name in enumerate([*SHOPS, "curtain"])}
NAMES = {name: (i % 2 * 512, i // 2 * 92, 512, 88) for i, name in enumerate(SHOPS)}
STRIPES = {name: (i % 2 * 512, 372 + i // 2 * 148, 512, 144) for i, name in enumerate(CLOTHS)}
MOTIFS = {name: (i * 128, 672, 128, 128) for i, name in enumerate(SHOPS)}
MENU = (0, 804, 132, 220)
STRIPES["dark"] = (512, 804, 512, 144)
# The windows' pictures are behind glass, which mirrors the sky.
GLASS_SHEETS = (0,)


# ---- Bodies as places and faces, for the pictures and for near by

def block(x, y, z):
    p = np.array([[a, b, c] for c in z for a, b in ((x[0], y[0]), (x[1], y[0]), (x[1], y[1]), (x[0], y[1]))], float)
    return p, [[0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7], [4, 5, 6, 7], [3, 2, 1, 0]]


def turned(profile, sides=20):
    """Round about the vertical: `profile` has radius and height, from below."""
    q = np.arange(sides) / sides * 2 * np.pi
    p = np.concatenate([np.column_stack([r * np.cos(q), r * np.sin(q), np.full(sides, z)]) for r, z in profile])
    faces = [[k * sides + i, k * sides + (i + 1) % sides, (k + 1) * sides + (i + 1) % sides, (k + 1) * sides + i] for k in range(len(profile) - 1) for i in range(sides)]
    return p, faces + [list(range((len(profile) - 1) * sides, len(profile) * sides)), list(range(sides))[::-1]]


def ball(x, y, z, sides=16, rings=9):
    a = np.linspace(-np.pi / 2, np.pi / 2, rings)[1:-1]
    p, f = turned([(np.cos(q), np.sin(q)) for q in a], sides)
    return p * (x, y, z), f


def tube(path, radius, sides=8, closed=False):
    path = np.asarray(path, float)
    n = len(path)
    ahead = unit(np.roll(path, -1, 0) - np.roll(path, 1, 0)) if closed else unit(np.gradient(path, axis=0))
    side = unit(np.cross(ahead, np.where(np.abs(ahead[:, 1:2]) < 0.9, [[0, 1.0, 0]], [[1.0, 0, 0]])))
    up, q = np.cross(side, ahead), np.arange(sides) / sides * 2 * np.pi
    radius = np.broadcast_to(radius, n)
    p = (path[:, None] + radius[:, None, None] * (np.cos(q)[None, :, None] * side[:, None] + np.sin(q)[None, :, None] * up[:, None])).reshape(-1, 3)
    faces = [[k * sides + i, (k + 1) % n * sides + i, (k + 1) % n * sides + (i + 1) % sides, k * sides + (i + 1) % sides][::-1] for k in range(n if closed else n - 1) for i in range(sides)]
    return p, faces if closed else faces + [list(range(sides)), list(range((n - 1) * sides, n * sides))[::-1]]


def ring(radius, thick, steps=28, sides=8):
    """Standing, seen round from the front."""
    q = np.arange(steps) / steps * 2 * np.pi
    return tube(np.column_stack([radius * np.cos(q), 0 * q, radius * np.sin(q)]), thick, sides, True)


def placed(body, at=(0, 0, 0), roll=0.0, turn=0.0, lean=0.0, size=1.0):
    """`roll` turns it as a wheel seen from the front, `lean` tips its top back, and `turn` is about the vertical. In degrees."""
    p = body[0] * size
    for angle, (i, j) in ((roll, (2, 0)), (-lean, (1, 2)), (turn, (0, 1))):
        c, s = np.cos(np.radians(angle)), np.sin(np.radians(angle))
        a, b = p[:, i].copy(), p[:, j].copy()
        p = p.copy()
        p[:, i], p[:, j] = c * a - s * b, s * a + c * b
    return p + at, body[1]


def pretzel(steps=40):
    q = np.linspace(0, 1, steps)
    # One end, over the crossing, round both loops, and to the other end.
    knots = np.array([[-0.42, -0.62], [-0.12, -0.12], [0.30, 0.42], [0.72, 0.62], [1.0, 0.18], [0.74, -0.42], [0, -0.80], [-0.74, -0.42], [-1.0, 0.18], [-0.72, 0.62], [-0.30, 0.42], [0.12, -0.12], [0.42, -0.62]])
    at = np.linspace(0, 1, len(knots))
    line = np.column_stack([smooth(q, at, knots[:, 0]), 0.10 * np.cos(q * 2 * np.pi * 2.5), smooth(q, at, knots[:, 1])])
    return tube(line, 0.09 + 0.09 * np.sin(np.pi * q) ** 2, 8)


def smooth(x, at, values):
    """A curve through all values."""
    step = at[1] - at[0]
    slope = np.gradient(values, step)
    i = np.clip((x / step).astype(int), 0, len(at) - 2)
    t = x / step - i
    return (2 * t**3 - 3 * t**2 + 1) * values[i] + (t**3 - 2 * t**2 + t) * step * slope[i] + (3 * t**2 - 2 * t**3) * values[i + 1] + (t**3 - t**2) * step * slope[i + 1]


# ---- Pictures

class Studio:
    """Bodies before a camera that looks to +y. `goods` keeps what also stands in the shape from near by."""

    def __init__(self, k):
        self.k, self.things, self.bodies, self.goods = k, [], {}, []
        scene = bpy.context.scene
        scene.render.engine, scene.cycles.device = "CYCLES", "CPU"
        scene.render.threads_mode, scene.render.threads = "FIXED", k.threads
        scene.view_settings.view_transform = "Raw"
        scene.render.image_settings.file_format, scene.render.image_settings.color_mode = "OPEN_EXR", "RGBA"
        scene.render.film_transparent = True
        scene.cycles.max_bounces, scene.cycles.diffuse_bounces, scene.cycles.glossy_bounces = 3, 2, 1
        scene.world = bpy.data.worlds.new("sky")

    def put(self, body, colour, rough=0.6, glow=0.0, near=None, round_=True):
        """With `near`, a coarser body, it stands before the picture too."""
        self.bodies.setdefault((rough, glow, round_), []).append((np.asarray(body[0], float), body[1], colour))
        if near:
            self.goods.append((near, colour))

    def joined(self):
        """All bodies with the same gloss as one, since Blender takes long for thousands."""
        for (rough, glow, round_), bodies in self.bodies.items():
            places, faces, colours, at = [], [], [], 0
            for p, f, colour in bodies:
                places.append(p)
                faces += [[at + i for i in face] for face in f]
                colours.append(np.broadcast_to([*colour, 1.0], (len(p), 4)))
                at += len(p)
            mesh = bpy.data.meshes.new("bodies")
            mesh.from_pydata(np.concatenate(places).tolist(), [], faces)
            mesh.color_attributes.new("paint", "FLOAT_COLOR", "POINT").data.foreach_set("color", np.concatenate(colours).astype(np.float32).ravel())
            mesh.polygons.foreach_set("use_smooth", np.full(len(mesh.polygons), round_))
            if round_:
                mesh.set_sharp_from_angle(angle=0.8)
            made = bpy.data.materials.new("paint")
            made.use_nodes = True
            tree = made.node_tree
            paint = tree.nodes.new("ShaderNodeVertexColor")
            paint.layer_name = "paint"
            if glow:
                light = tree.nodes.new("ShaderNodeEmission")
                light.inputs[1].default_value = glow
                tree.links.new(paint.outputs[0], light.inputs[0])
                tree.links.new(light.outputs[0], next(node for node in tree.nodes if node.type == "OUTPUT_MATERIAL").inputs[0])
            else:
                body = tree.nodes["Principled BSDF"]
                body.inputs["Roughness"].default_value = rough
                tree.links.new(paint.outputs[0], body.inputs["Base Color"])
            mesh.materials.append(made)
            thing = bpy.data.objects.new("bodies", mesh)
            bpy.context.scene.collection.objects.link(thing)
            self.things.append(thing)
        self.bodies = {}

    def lamp(self, at, size, power, colour, down=True):
        light = bpy.data.lights.new("lamp", "AREA")
        light.shape, light.size, light.size_y, light.energy, light.color = "RECTANGLE", *size, power, colour
        thing = bpy.data.objects.new("lamp", light)
        thing.location = at
        thing.rotation_euler = (0, 0, 0) if down else (np.pi / 2, 0, 0)
        bpy.context.scene.collection.objects.link(thing)
        self.things.append(thing)

    def draw(self, wide, high, pixels, foot=0.0, samples=32, away=None):
        """`wide` by `high` m around x 0, from `foot` up. With `away` it is seen from there, in m, and else from very far."""
        self.joined()
        scene, data = bpy.context.scene, bpy.data.cameras.new("eye")
        eye = bpy.data.objects.new("eye", data)
        scene.collection.objects.link(eye)
        scene.camera, scene.cycles.samples, scene.cycles.seed = eye, samples, 1
        scene.cycles.use_denoising = bool(away)
        eye.location, eye.rotation_euler = (0, -(away or 20), foot + high / 2), (np.pi / 2, 0, 0)
        data.sensor_fit = "HORIZONTAL"
        if away:
            data.angle = 2 * np.arctan(wide / 2 / away)
        else:
            data.type, data.ortho_scale = "ORTHO", wide
        scene.render.resolution_x, scene.render.resolution_y = pixels
        scene.render.resolution_percentage = 100
        scene.render.pixel_aspect_x, scene.render.pixel_aspect_y = 1, (high / pixels[1]) / (wide / pixels[0])
        path = str(self.k.work / "far.exr")
        scene.render.filepath = path
        bpy.ops.render.render(write_still=True)
        image = bpy.data.images.load(path)
        image.colorspace_settings.name = "Non-Color"
        got = np.empty(len(image.pixels), np.float32)
        image.pixels.foreach_get(got)
        bpy.data.images.remove(image)
        bpy.data.objects.remove(eye)
        for thing in self.things:
            bpy.data.objects.remove(thing)
        self.things = []
        return got.reshape(pixels[1], pixels[0], 4)[::-1].copy()

    def words(self, text, high, at=(0, 0), wide=None, bold=0.0, glow=1.0):
        """Letters with their middle at `at`, not wider than `wide`."""
        curve = bpy.data.curves.new("words", "FONT")
        curve.body, curve.size, curve.align_x, curve.align_y, curve.offset, curve.space_character = text, 1, "CENTER", "CENTER", bold, 1.06
        thing = bpy.data.objects.new("words", curve)
        bpy.context.scene.collection.objects.link(thing)
        bpy.context.view_layer.update()
        mesh = bpy.data.meshes.new_from_object(thing.evaluated_get(bpy.context.evaluated_depsgraph_get()))
        bpy.data.objects.remove(thing)
        p = np.empty(len(mesh.vertices) * 3, np.float32)
        mesh.vertices.foreach_get("co", p)
        p = p.reshape(-1, 3)
        middle, size = (p.max(0) + p.min(0)) / 2, p.max(0) - p.min(0)
        press = min(high, wide / size[0]) if wide else high
        p = (p - middle) * (press, high, 1)
        self.put((np.column_stack([p[:, 0] + at[0], np.full(len(p), -0.5), p[:, 1] + at[1]]), [list(face.vertices) for face in mesh.polygons]), (1, 1, 1), glow=glow)

    def mask(self, wide, high, pixels, foot=0.0):
        return self.draw(wide, high, pixels, foot, 12)[..., :1]


WOOD, DARKWOOD, BRASS, IRON, PAPER = (0.16, 0.085, 0.040), (0.060, 0.034, 0.020), (0.42, 0.27, 0.08), (0.05, 0.05, 0.055), (0.50, 0.46, 0.36)


class Window(Studio):
    """What stands behind the glass, whose lower edge is at z 0."""

    def __init__(self, k, back=(0.22, 0.15, 0.09)):
        super().__init__(k)
        self.rng = k.rng
        for body in (block((-1.2, 1.2), (0.55, 0.6), (-0.1, 1.9)), block((-1.2, -1.0), (-0.3, 0.6), (-0.1, 1.9)), block((1.0, 1.2), (-0.3, 0.6), (-0.1, 1.9))):
            self.put(body, back, 0.8, round_=False)
        self.put(block((-1.2, 1.2), (-0.3, 0.6), (-0.1, 0.0)), WOOD, round_=False)

    def shelf(self, z, y=(0.12, 0.55), colour=WOOD):
        self.put(block((-1.1, 1.1), y, (z - 0.03, z)), colour, round_=False)

    def card(self, x, z, y=-0.05, size=0.09):
        self.put(placed(block((-size / 2, size / 2), (-0.002, 0.002), (0, size * 0.7)), (x, y, z), lean=12), PAPER, round_=False)
        self.put(placed(block((-size * 0.3, size * 0.3), (-0.004, -0.003), (size * 0.3, size * 0.42)), (x, y, z), lean=12), (0.08, 0.03, 0.03), round_=False)

    def row(self, z, y, x0, x1, gap, make):
        """`make(x, y, z)` puts something and says how wide it is."""
        x = x0
        while x < x1:
            x += make(x, y, z) + gap * self.rng.uniform(0.6, 1.4)

    def finish(self):
        self.lamp((0, -0.05, 1.85), (1.8, 0.5), 24, (1.0, 0.86, 0.66))
        self.lamp((0, -2.2, 1.6), (2.6, 1.8), 52, (0.92, 0.97, 1.0), down=False)
        seen = self.draw(2 * GLASS, HIGH, (CELL, CELL), away=4.5)[..., :3]
        # Stronger colours, since one sees it from a car.
        light = seen.mean(-1, keepdims=True)
        seen = np.clip(light + 1.15 * (seen - light), 0, None) ** 1.12 * 1.28
        return coded(np.clip(seen, 0, 1))


def bakery(w):
    crust = lambda: np.array([(0.42, 0.20, 0.065), (0.34, 0.145, 0.045), (0.48, 0.27, 0.10)][w.rng.integers(3)]) * w.rng.uniform(0.85, 1.15)
    for z in (0.56, 1.04):
        w.shelf(z)

    def loaf(x, y, z, near=False):
        r, h, colour = w.rng.uniform(0.10, 0.14), w.rng.uniform(0.065, 0.085), crust()
        at = (x + r, y, z + h * 0.8)
        w.put(placed(ball(r, 0.10, h), at), colour, 0.7, near=placed(ball(r, 0.10, h, 8, 6), at) if near else None)
        for i in range(-1, 2):
            w.put(placed(ball(0.012, 0.075, 0.012, 8, 5), (x + r + i * r * 0.45, y - 0.035, z + h * 1.62), roll=20), (0.62, 0.47, 0.27), 0.9)
        return 2 * r
    w.row(0.0, 0.32, -0.86, 0.80, 0.02, loaf)
    w.row(0.56, 0.28, -0.86, 0.80, 0.02, loaf)

    def round_(x, y, z):
        r, colour = w.rng.uniform(0.11, 0.135), crust()
        w.put(placed(ball(r, r * 0.6, r), (x + r, y, z + r)), colour, 0.75)
        for turn in (45, -45):
            w.put(placed(block((-r * 0.6, r * 0.6), (-0.01, 0.01), (-0.008, 0.008)), (x + r, y - r * 0.56, z + r), roll=turn), (0.66, 0.52, 0.32), 0.9)
        return 2 * r
    w.row(1.04, 0.30, -0.84, 0.76, 0.03, round_)
    # Rolls in baskets before them, and long loaves that stand in one.
    for middle in (-0.56, 0.02):
        basket = lambda sides: placed(turned([(0.19, 0), (0.24, 0.10), (0.25, 0.11)], sides), (middle, -0.03, 0))
        w.put(basket(24), (0.27, 0.16, 0.07), 0.9, near=basket(8))
        for i in range(16):
            q, r = i * 2.4, 0.055 * np.sqrt(i)
            at = (middle + r * np.cos(q), -0.03 + 0.8 * r * np.sin(q), 0.17 - 0.12 * r + (0.05 if i < 5 else 0))
            w.put(placed(ball(0.058, 0.048, 0.04), at, turn=w.rng.uniform(0, 180)), crust() * 1.15, 0.7, near=placed(ball(0.058, 0.048, 0.04, 6, 5), at) if i < 12 else None)
    w.put(placed(turned([(0.12, 0), (0.15, 0.30)], 20), (0.58, 0.0, 0)), (0.27, 0.16, 0.07), 0.9, near=placed(turned([(0.12, 0), (0.15, 0.30)], 8), (0.58, 0.0, 0)))
    for i in range(7):
        x, lean = 0.58 + 0.03 * (i - 3), 5 * (i - 3)
        body = lambda sides: placed(ball(0.032, 0.032, 0.30, sides, 7), (x + 0.022 * (i - 3), 0.0 + 0.03 * (i % 2), 0.36), roll=lean)
        w.put(body(12), crust() * 1.1, 0.7, near=body(6))
    for i in range(6):
        at = (-0.70 + 0.28 * i, 0.05, 1.42 - 0.03 * (i % 2))
        w.put(placed(pretzel(), at, size=0.105), (0.25, 0.085, 0.022), 0.35, near=placed(pretzel(14), at, size=0.105) if i % 2 else None)
    w.put(tube([(-1, 0.06, 1.505), (1, 0.06, 1.505)], 0.008), BRASS, 0.3)
    for x, z in ((-0.6, 0.56), (0.1, 0.56), (-0.25, 0.0), (0.3, 0.0)):
        w.card(x, z, 0.1)


SPINES = [(0.20, 0.045, 0.035), (0.045, 0.10, 0.17), (0.06, 0.13, 0.08), (0.42, 0.34, 0.20), (0.30, 0.17, 0.05), (0.10, 0.07, 0.05), (0.46, 0.44, 0.38), (0.20, 0.09, 0.14), (0.13, 0.21, 0.24)]


def books(w):
    def book(x, y, z):
        wide, high, colour = w.rng.uniform(0.022, 0.055), w.rng.uniform(0.21, 0.31), np.array(SPINES[w.rng.integers(len(SPINES))]) * w.rng.uniform(0.8, 1.3)
        w.put(block((x, x + wide), (y, y + 0.18), (z, z + high)), colour, 0.55, round_=False)
        for share in (0.16, 0.80):
            w.put(block((x - 0.0005, x + wide + 0.0005), (y - 0.002, y), (z + high * share, z + high * share + 0.012)), GOLD if colour.sum() < 0.7 else (0.12, 0.05, 0.04), 0.4, round_=False)
        return wide + 0.001
    for z in (0.74, 1.12):
        w.shelf(z, colour=DARKWOOD)
        for x0, x1 in ((-0.88, -0.32), (-0.22, 0.36), (0.44, 0.86)):
            w.row(z, 0.22, x0, x1, 0.0, book)
    w.shelf(0.36, (-0.02, 0.5), DARKWOOD)

    def cover(x, y, z, high=0.29, near=False):
        colour, wide = np.array(SPINES[w.rng.integers(len(SPINES))]) * 1.2, high * 0.70
        at = (x + wide / 2, y, z)
        body = placed(block((-wide / 2, wide / 2), (0, 0.03), (0, high)), at, lean=14)
        w.put(body, colour, 0.5, near=body if near else None, round_=False)
        pale = PAPER if colour.sum() < 0.9 else (0.12, 0.05, 0.04)
        for low, top, half in ((0.70, 0.78, 0.32), (0.60, 0.65, 0.22), (0.12, 0.45, 0.28)):
            part = placed(block((-wide * half, wide * half), (-0.003, 0), (high * low, high * top)), at, lean=14)
            w.put(part, pale if top != 0.45 else SPINES[w.rng.integers(len(SPINES))], 0.6, near=part if near else None, round_=False)
        return wide
    w.row(0.36, 0.14, -0.86, 0.72, 0.05, cover)
    w.row(0.0, -0.08, -0.84, -0.34, 0.05, lambda x, y, z: cover(x, y, z, 0.27, True))
    # A heap, an open one, and a globe.
    for i in range(5):
        body = placed(block((-0.13, 0.13), (-0.09, 0.09), (0, 0.035)), (0.02 + 0.012 * (i % 3), 0.0, 0.036 * i), turn=9 * (-1) ** i)
        w.put(body, np.array(SPINES[(i * 4 + 1) % 9]) * 1.2, near=body, round_=False)
    for side in (-1, 1):
        body = placed(block((-0.10, 0.10), (-0.008, 0.008), (0, 0.24)), (0.38 + 0.098 * side, -0.04, 0.05), turn=-14 * side, lean=38)
        w.put(body, (0.56, 0.52, 0.42), 0.8, near=body, round_=False)
        for i in range(9):
            w.put(placed(block((-0.075, 0.075), (-0.012, -0.0085), (0.03 + 0.021 * i, 0.036 + 0.021 * i)), (0.38 + 0.098 * side, -0.04, 0.05), turn=-14 * side, lean=38), (0.16, 0.14, 0.12), round_=False)
    ball_ = lambda sides: placed(ball(0.125, 0.125, 0.125, sides, sides // 2 + 1), (0.70, 0.0, 0.24))
    w.put(ball_(24), (0.10, 0.20, 0.23), 0.35, near=ball_(10))
    for i in range(7):
        a = np.array([w.rng.uniform(-1, 1), -1.2, w.rng.uniform(-0.9, 0.9)])
        w.put(placed(ball(0.055, 0.055, 0.04), np.array((0.70, 0, 0.24)) + 0.084 * unit(a)), (0.38, 0.30, 0.14), 0.4)
    w.put(placed(ring(0.145, 0.007), (0.70, 0, 0.24)), BRASS, 0.3)
    w.put(placed(turned([(0.09, 0), (0.08, 0.02), (0.015, 0.04), (0.012, 0.10)]), (0.70, 0, 0)), DARKWOOD, 0.4)


def bottle(w, x, y, z, colour, size=1.0, near=False, label=True):
    line = [(0.036, 0), (0.038, 0.01), (0.038, 0.17), (0.015, 0.215), (0.014, 0.28), (0.017, 0.282), (0.017, 0.30)]
    w.put(placed(turned(line, 16), (x, y, z), size=size), colour, 0.12, near=placed(turned(line[1:5], 6), (x, y, z), size=size) if near else None)
    if label:
        w.put(placed(turned([(0.0386, 0.05), (0.0386, 0.13)], 16), (x, y, z), size=size), PAPER, 0.8)
    return 0.08 * size


GLASSES = [(0.03, 0.09, 0.035), (0.13, 0.05, 0.012), (0.10, 0.12, 0.08), (0.05, 0.02, 0.012), (0.20, 0.13, 0.03)]


def pub(w):
    for z in (0.62, 1.06):
        w.shelf(z, colour=DARKWOOD)
        w.row(z, 0.24, -0.84, 0.86, 0.035, lambda x, y, z: bottle(w, x + 0.04, y, z, GLASSES[w.rng.integers(5)], w.rng.uniform(0.9, 1.15)))
    # Casks on their side, and mugs with foam.
    for x in (-0.60, 0.62):
        for r, sides in ((0.215, 28),):
            cask = lambda n: (lambda b: (b[0][:, [0, 2, 1]] * (1, 1, 1) + (x, -0.02, 0.24), [f[::-1] for f in b[1]]))(turned([(0.17, 0), (0.205, 0.10), (r, 0.20), (0.205, 0.30), (0.17, 0.40)], n))
            w.put(cask(sides), (0.24, 0.125, 0.050), 0.55, near=cask(10))
        for radius in (0.165, 0.10):
            w.put(placed(ring(radius, 0.007), (x, -0.025, 0.24)), IRON if radius > 0.12 else (0.13, 0.065, 0.03), 0.5)
        w.put(block((x - 0.02, x + 0.02), (-0.09, -0.02), (0.09, 0.13)), BRASS, 0.25)
        w.put(block((x - 0.22, x + 0.22), (-0.02, 0.35), (0, 0.045)), DARKWOOD, round_=False)
    for i, x in enumerate((-0.24, -0.08, 0.08, 0.24)):
        y = -0.08 if i % 2 else 0.02
        mug = lambda n: placed(turned([(0.050, 0), (0.054, 0.02), (0.050, 0.15)], n), (x, y, 0.0))
        foam = lambda n: placed(ball(0.052, 0.052, 0.03, n, 5), (x, y, 0.158))
        w.put(mug(18), (0.52, 0.27, 0.045), 0.1, near=mug(8))
        w.put(foam(14), (0.66, 0.62, 0.52), 0.9, near=foam(6))
        w.put(placed(ring(0.036, 0.009, 16), (x + 0.062, y, 0.08)), (0.40, 0.33, 0.20), 0.15)
    # A model of a ship on the wall of bottles, a board with dishes, and a lamp of green glass.
    w.put(placed(block((-0.22, 0.22), (0, 0.02), (0, 0.27)), (0.0, 0.12, 0.27), lean=6), (0.018, 0.022, 0.020), 0.9, round_=False)
    for i in range(6):
        w.put(placed(block((-0.17, 0.10 - 0.04 * (i * 7 % 3)), (-0.004, 0), (0.035 + 0.037 * i, 0.046 + 0.037 * i)), (0.0, 0.12, 0.27), lean=6), (0.45, 0.44, 0.40), 0.9, round_=False)
    for x in (-0.45, 0.45):
        w.put(placed(turned([(0.11, 0), (0.10, 0.05), (0.03, 0.12), (0.01, 0.13)]), (x, -0.05, 1.32)), (0.03, 0.13, 0.07), 0.2)
        w.put(placed(ball(0.035, 0.035, 0.035), (x, -0.05, 1.32)), (1, 0.75, 0.40), glow=6)
        w.put(tube([(x, -0.05, 1.45), (x, -0.05, 1.8)], 0.005), BRASS, 0.3)


def coil(w, x, z, colour, y=0.0, turns=4, radius=0.15, near=False):
    """Rope on a hook."""
    for i in range(turns):
        r = radius - 0.021 * i
        at = (x + 0.004 * (-1) ** i, y - 0.008 * i, z - 0.012 * i)
        w.put(placed(ring(r, 0.0115, 36), at, turn=3 * (-1) ** i), np.array(colour) * (0.8 + 0.4 * (i % 2)), 0.95, near=placed(ring(radius - 0.03, 0.036, 12, 5), at) if near and i == 1 else None)


def chandlery(w):
    ropes = [(0.40, 0.30, 0.16), (0.46, 0.43, 0.36), (0.30, 0.21, 0.10), (0.16, 0.20, 0.27)]
    w.put(tube([(-1, 0.0, 1.50), (1, 0.0, 1.50)], 0.012), BRASS, 0.3)
    for i in range(5):
        coil(w, -0.70 + 0.35 * i, 1.32, ropes[i % 4], radius=0.145, near=i % 2 == 0)
    w.shelf(0.62)

    def lantern(x, y, z, near=False):
        case = lambda n: placed(turned([(0.075, 0), (0.08, 0.05), (0.05, 0.06)], n), (x + 0.08, y, z))
        hat = lambda n: placed(turned([(0.062, 0.19), (0.07, 0.20), (0.03, 0.26), (0.02, 0.28)], n), (x + 0.08, y, z))
        light = lambda n: placed(turned([(0.05, 0.06), (0.062, 0.12), (0.05, 0.19)], n), (x + 0.08, y, z))
        for body, colour in ((case, BRASS), (hat, BRASS), (light, (0.50, 0.42, 0.24))):
            w.put(body(18), colour, 0.25, near=body(8) if near else None)
        w.put(placed(ring(0.065, 0.004, 20), (x + 0.08, y, z + 0.29)), BRASS, 0.3)
        return 0.17

    def tin(x, y, z):
        r, h, colour = w.rng.uniform(0.045, 0.06), w.rng.uniform(0.10, 0.17), np.array([(0.33, 0.05, 0.035), (0.05, 0.11, 0.20), (0.42, 0.38, 0.28), (0.09, 0.17, 0.10), (0.42, 0.25, 0.05)][w.rng.integers(5)])
        w.put(placed(turned([(r, 0), (r, h), (r * 0.9, h + 0.005)]), (x + r, y, z)), colour, 0.35)
        w.put(placed(turned([(r + 0.001, h * 0.3), (r + 0.001, h * 0.7)]), (x + r, y, z)), PAPER, 0.7)
        return 2 * r
    w.row(0.62, 0.28, -0.84, -0.20, 0.03, tin)
    w.row(0.62, 0.22, -0.12, 0.40, 0.05, lantern)
    w.row(0.62, 0.28, 0.46, 0.80, 0.03, tin)
    # A lifebuoy, an anchor, fenders, a bell and blocks for ropes.
    buoy = lambda n, m: placed(ring(0.17, 0.052, n, m), (-0.58, 0.05, 0.24), lean=8)
    w.put(buoy(36, 12), (0.52, 0.49, 0.42), 0.6, near=buoy(16, 6))
    for q in range(4):
        a = np.linspace(q * np.pi / 2 + 0.55, q * np.pi / 2 + 1.02, 6)
        w.put(placed(tube(np.column_stack([0.17 * np.cos(a), 0 * a, 0.17 * np.sin(a)]), 0.055, 12), (-0.58, 0.05, 0.24), lean=8), (0.40, 0.075, 0.035), 0.6)
    q = np.linspace(np.pi * 1.08, np.pi * 1.92, 14)
    for body in (tube([(0, 0, 0.0), (0, 0, 0.40)], 0.018), tube(np.column_stack([0.17 * np.cos(q), 0 * q, 0.17 + 0.17 * np.sin(q)]), 0.019), tube([(-0.12, 0, 0.33), (0.12, 0, 0.33)], 0.013), placed(ring(0.035, 0.009, 16), (0, 0, 0.435))):
        body = placed(body, (-0.08, -0.03, 0.03), roll=10, lean=10)
        w.put(body, (0.075, 0.08, 0.09), 0.45, near=body if len(body[1]) < 20 else None)
    for x, colour in ((0.20, (0.46, 0.45, 0.41)), (0.33, (0.06, 0.13, 0.24))):
        fender = lambda n: placed(turned([(0.02, 0), (0.055, 0.04), (0.06, 0.18), (0.055, 0.32), (0.02, 0.37), (0.02, 0.40)], n), (x, 0.0, 0.02))
        w.put(fender(16), colour, 0.4, near=fender(8))
    bell = lambda n: placed(turned([(0.10, 0), (0.095, 0.015), (0.065, 0.07), (0.055, 0.14), (0.02, 0.17)], n), (0.62, -0.04, 0.13))
    w.put(bell(24), BRASS, 0.2, near=bell(10))
    w.put(block((0.50, 0.74), (-0.1, 0.1), (0, 0.09)), DARKWOOD, near=block((0.50, 0.74), (-0.1, 0.1), (0, 0.09)), round_=False)


def cheese(w):
    rinds = [(0.50, 0.30, 0.06), (0.42, 0.14, 0.03), (0.46, 0.39, 0.23), (0.30, 0.18, 0.07), (0.33, 0.045, 0.03)]

    def wheel(x, y, z):
        """On its edge, with its face to the street."""
        r, colour = w.rng.uniform(0.135, 0.175), rinds[w.rng.integers(5)]
        b = turned([(r * 0.94, 0), (r, 0.02), (r, 0.09), (r * 0.94, 0.11)], 32)
        w.put(placed((b[0][:, [0, 2, 1]], [f[::-1] for f in b[1]]), (x + r, y, z + r), lean=8), colour, 0.5)
        w.put(placed(ring(r * 0.62, 0.004, 32), (x + r, y - 0.004, z + r), lean=8), np.array(colour) * 0.5, 0.6)
        w.put(placed(block((-r * 0.4, r * 0.4), (-0.006, 0), (-0.03, 0.03)), (x + r, y, z + r), lean=8), PAPER, 0.8, round_=False)
        return 2 * r
    for z in (0.50, 0.92):
        w.shelf(z)
        w.row(z, 0.30, -0.86, 0.72, 0.03, wheel)

    def wedge(x, z, size, turn, holes=8):
        p = np.array([(-0.5, -0.12, 0), (0.5, -0.12, 0), (0.0, 0.5, 0), (-0.5, -0.12, 0.42), (0.5, -0.12, 0.42), (0.0, 0.5, 0.42)]) * size
        body = placed((p, [[0, 1, 4, 3], [1, 2, 5, 4], [2, 0, 3, 5], [3, 4, 5], [2, 1, 0]]), (x, -0.05, z), turn=turn)
        w.put(body, (0.60, 0.40, 0.09), 0.5, near=body, round_=False)
        for _ in range(holes):
            at = np.array([w.rng.uniform(-0.40, 0.40), -0.115, w.rng.uniform(0.07, 0.35)]) * size
            hole = placed(ball(0.026, 0.004, 0.026, 10, 7), at * (1, 1.05, 1))
            w.put((placed((hole[0], hole[1]), (0, 0, 0), turn=turn)[0] + (x, -0.05, z), hole[1]), (0.30, 0.16, 0.025), 0.6)
    board = block((-0.84, 0.30), (-0.16, 0.12), (0, 0.035))
    w.put(board, WOOD, near=board, round_=False)
    wedge(-0.60, 0.035, 0.42, 8)
    wedge(-0.16, 0.035, 0.36, -10, 6)
    for i, x in enumerate((0.42, 0.62, 0.52)):
        cake = lambda n: placed(turned([(0.10, 0), (0.105, 0.02), (0.105, 0.075), (0.095, 0.085)], n), (x, 0.0, 0.088 * (i == 2)))
        w.put(cake(24), ((0.56, 0.52, 0.42), rinds[1], (0.52, 0.46, 0.30))[i], 0.6, near=cake(10))
    w.put(tube([(-1, 0.02, 1.52), (1, 0.02, 1.52)], 0.010), IRON, 0.4)
    for i in range(11):
        x, long, colour = -0.78 + 0.156 * i, 0.13 + 0.05 * (i * 5 % 3) / 2, ((0.20, 0.055, 0.035), (0.27, 0.10, 0.05), (0.40, 0.33, 0.24))[i * 2 % 3]
        sausage = lambda n: placed(ball(0.030, 0.030, long, n, 7), (x, 0.02, 1.46 - long))
        w.put(sausage(12), colour, 0.5, near=sausage(6) if i % 2 else None)
        w.put(tube([(x, 0.02, 1.45), (x, 0.02, 1.53)], 0.003, 5), PAPER)
    for x, z in ((-0.4, 0.5), (0.35, 0.5), (0.0, 0.92), (0.15, 0.036)):
        w.card(x, z, 0.08)


def tea(w):
    tins = [(0.05, 0.13, 0.09), (0.30, 0.055, 0.035), (0.045, 0.085, 0.15), (0.45, 0.28, 0.06), (0.05, 0.045, 0.04)]

    def tin(x, y, z):
        colour = tins[w.rng.integers(5)]
        w.put(block((x, x + 0.135), (y, y + 0.13), (z, z + 0.20)), colour, 0.3, round_=False)
        w.put(placed(turned([(0.045, 0.20), (0.045, 0.235), (0.04, 0.24)]), (x + 0.0675, y + 0.065, z)), colour, 0.3)
        w.put(block((x + 0.025, x + 0.11), (y - 0.002, y), (z + 0.05, z + 0.14)), (0.52, 0.42, 0.22), 0.6, round_=False)
        w.put(block((x + 0.04, x + 0.095), (y - 0.003, y - 0.002), (z + 0.085, z + 0.10)), (0.08, 0.04, 0.03), round_=False)
        return 0.135
    for z in (0.60, 0.90, 1.20):
        w.shelf(z, colour=DARKWOOD)
        w.row(z, 0.25, -0.86, 0.76, 0.014, tin)

    def pot(x, z, colour, size=1.0, near=True):
        belly = lambda n: placed(turned([(0.055, 0), (0.095, 0.04), (0.105, 0.085), (0.085, 0.135), (0.05, 0.155), (0.045, 0.165), (0.012, 0.18), (0.016, 0.20), (0.004, 0.21)], n), (x, -0.02, z), size=size)
        w.put(belly(24), colour, 0.2, near=belly(9) if near else None)
        spout = placed(tube([(0.09, 0, 0.055), (0.13, 0, 0.08), (0.155, 0, 0.14)], [0.022, 0.016, 0.010], 8), (x, -0.02, z), size=size)
        w.put(spout, colour, 0.2, near=spout if near else None)
        w.put(placed(ring(0.05, 0.008, 20), (x - 0.115 * size, -0.02, z + 0.09 * size), size=size), colour, 0.2)
    w.shelf(0.30, (0.05, 0.5))
    for x, colour in ((-0.62, (0.05, 0.12, 0.25)), (-0.20, (0.52, 0.50, 0.44)), (0.22, (0.28, 0.06, 0.03)), (0.64, (0.12, 0.21, 0.17))):
        w.put(placed(turned([(0.055, 0), (0.095, 0.04), (0.105, 0.085), (0.085, 0.135), (0.05, 0.155), (0.012, 0.18), (0.016, 0.20)]), (x, 0.16, 0.30)), colour, 0.2)
        w.put(placed(tube([(0.09, 0, 0.055), (0.13, 0, 0.08), (0.155, 0, 0.14)], [0.022, 0.016, 0.010], 8), (x, 0.16, 0.30)), colour, 0.2)
    pot(-0.60, 0.0, (0.54, 0.52, 0.46), 1.1)
    pot(0.52, 0.0, (0.045, 0.045, 0.045), 1.15)
    for i in range(5):
        cup = lambda n: placed(turned([(0.02, 0), (0.035, 0.012), (0.05, 0.06), (0.047, 0.061)], n), (-0.28 + 0.15 * i, -0.08 + 0.09 * (i % 2), 0.012))
        dish = lambda n: placed(turned([(0.04, 0), (0.075, 0.012), (0.07, 0.014)], n), (-0.28 + 0.15 * i, -0.08 + 0.09 * (i % 2), 0))
        for body in (cup, dish):
            w.put(body(18), ((0.56, 0.54, 0.49), (0.10, 0.18, 0.30))[i % 2], 0.2, near=body(7))


def clocks(w):
    def clock(x, z, r, y=0.40, rim=BRASS, hour=0, near=False):
        b = turned([(r, 0), (r, 0.03)], 32)
        plate = placed((b[0][:, [0, 2, 1]], [f[::-1] for f in b[1]]), (x, y, z))
        w.put(plate, (0.60, 0.57, 0.49), 0.6)
        w.put(placed(ring(r, r * 0.09, 36), (x, y, z)), rim, 0.3, near=placed(ring(r, r * 0.09, 12, 4), (x, y, z)) if near else None)
        for i in range(12):
            w.put(placed(block((-r * 0.025, r * 0.025), (-0.006, 0), (r * 0.68, r * 0.86)), (x, y, z), roll=30 * i), IRON, round_=False)
        for angle, long, thick in ((hour * 30 + 5, 0.5, 0.05), (hour * 77 % 360, 0.76, 0.032)):
            w.put(placed(block((-r * thick, r * thick), (-0.010, -0.004), (-r * 0.12, r * long)), (x, y, z), roll=angle), (0.02, 0.02, 0.025), round_=False)
    clock(-0.56, 1.24, 0.21, hour=10, rim=(0.20, 0.10, 0.04))
    clock(0.02, 1.30, 0.16, hour=2)
    clock(0.52, 1.22, 0.23, hour=8, rim=(0.045, 0.09, 0.07))
    clock(-0.20, 0.98, 0.12, hour=5, rim=IRON)
    clock(-0.70, 0.84, 0.11, hour=4)
    # Two long ones with a pendulum, a row on a shelf, and alarm clocks in front.
    for x in (0.22, 0.80):
        w.put(block((x - 0.13, x + 0.13), (0.30, 0.5), (0.36, 0.98)), (0.15, 0.07, 0.028), 0.35, round_=False)
        w.put(block((x - 0.09, x + 0.09), (0.295, 0.30), (0.40, 0.70)), (0.04, 0.025, 0.015), 0.2, round_=False)
        w.put(tube([(x, 0.28, 0.72), (x + 0.02, 0.28, 0.50)], 0.005), BRASS, 0.2)
        w.put(placed(ball(0.04, 0.01, 0.04), (x + 0.02, 0.275, 0.49)), BRASS, 0.15)
        clock(x, 0.84, 0.095, 0.29, hour=int(x * 9) + 3)
        w.put((np.array([(x - 0.15, 0.29, 0.98), (x + 0.15, 0.29, 0.98), (x, 0.29, 1.07), (x - 0.15, 0.5, 0.98), (x + 0.15, 0.5, 0.98), (x, 0.5, 1.07)]), [[0, 1, 2], [1, 4, 5, 2], [4, 3, 5], [3, 0, 2, 5]]), (0.17, 0.08, 0.03), 0.35, round_=False)
    w.shelf(0.36, (0.1, 0.55))
    for i, x in enumerate((-0.74, -0.48, -0.20)):
        w.put(block((x - 0.11, x + 0.11), (0.18, 0.32), (0.36, 0.60 + 0.03 * (i % 2))), ((0.19, 0.09, 0.035), (0.05, 0.05, 0.05), (0.24, 0.05, 0.03))[i], 0.3, round_=False)
        clock(x, 0.49, 0.075, 0.17, hour=3 * i + 1)
    for i, x in enumerate((-0.70, -0.42, -0.14, 0.14, 0.42, 0.70)):
        colour = ((0.30, 0.05, 0.035), BRASS, (0.07, 0.16, 0.14), (0.45, 0.42, 0.35), BRASS, (0.06, 0.11, 0.20))[i]
        b = lambda n: placed((lambda t: (t[0][:, [0, 2, 1]], [f[::-1] for f in t[1]]))(turned([(0.085, 0), (0.09, 0.01), (0.085, 0.07)], n)), (x, -0.03, 0.115))
        w.put(b(24), colour, 0.3, near=b(10))
        clock(x, 0.115, 0.075, -0.04, colour, 2 * i + 1)
        for side in (-1, 1):
            w.put(placed(ball(0.035, 0.03, 0.026), (x + 0.045 * side, 0.0, 0.215)), colour, 0.25)
            w.put(tube([(x + 0.05 * side, 0, 0.05), (x + 0.07 * side, 0, 0.0)], 0.008), colour, 0.3)


def flowers(w):
    petals = [(0.50, 0.06, 0.09), (0.60, 0.33, 0.04), (0.62, 0.57, 0.50), (0.42, 0.16, 0.36), (0.55, 0.20, 0.10), (0.22, 0.17, 0.42)]
    leaf = lambda: np.array((0.065, 0.13, 0.035)) * w.rng.uniform(0.6, 1.5)

    def bunch(x, y, z, colour, wide, high, count, pail, near=False):
        r = wide * 0.55
        bucket = lambda n: placed(turned([(r * 0.75, 0), (r, high * 0.42), (r * 1.05, high * 0.43)], n), (x, y, z))
        w.put(bucket(20), pail, 0.45, near=bucket(8) if near else None)
        crown = np.array((x, y, z + high * 0.72))
        for i in range(count):
            q, s = i * 2.39996, np.sqrt((i + 0.5) / count)
            up = np.array([np.cos(q) * s, np.sin(q) * s, 1.1 * np.sqrt(max(0, 1 - 0.8 * s * s))])
            at = crown + up * (wide, wide * 0.7, high * 0.36) * w.rng.uniform(0.9, 1.08)
            if i % 3 == 2:
                w.put(placed(ball(0.034, 0.008, 0.055, 8, 6), at, roll=w.rng.uniform(-60, 60), turn=w.rng.uniform(-60, 60)), leaf(), 0.7)
                continue
            size = w.rng.uniform(0.028, 0.040)
            tint = np.array(colour) * w.rng.uniform(0.75, 1.2)
            w.put(placed(ball(size, size, size * 0.75, 10, 7), at), tint, 0.8, near=placed(ball(size * 1.25, size, size, 5, 4), at) if near and i % 2 == 0 else None)
            w.put(placed(ball(size * 0.45, size * 0.3, size * 0.45, 8, 5), at + (0, -size * 0.85, size * 0.15)), (0.45, 0.26, 0.05) if colour[1] > 0.3 else np.array(colour) * 0.45, 0.8)
        for i in range(26):
            q = i * 2.39996
            at = crown + (np.cos(q) * wide * 0.85, np.sin(q) * wide * 0.6, -high * 0.16 + 0.05 * (i % 3))
            w.put(placed(ball(0.030, 0.008, 0.062, 8, 6), at, roll=70 * np.cos(q), lean=20), leaf(), 0.7)
        return 2 * wide
    zinc, clay = (0.20, 0.21, 0.21), (0.27, 0.10, 0.05)
    for z in (0.52, 1.02):
        w.shelf(z)
        for i in range(5):
            bunch(-0.70 + 0.35 * i, 0.30, z, petals[(i * 2 + int(z * 2)) % 6], 0.13, 0.38, 26, clay if i % 2 else zinc)
    for i, x in enumerate((-0.64, -0.22, 0.22, 0.64)):
        bunch(x, -0.02, 0.0, petals[(i * 5 + 1) % 6], 0.17, 0.42, 34, (zinc, clay, (0.10, 0.17, 0.16), zinc)[i], True)


def curtain(w):
    """Behind the glass of a door: a half curtain and a card."""
    w.put(tube([(-1, 0.0, 0.95), (1, 0.0, 0.95)], 0.012), BRASS, 0.3)
    x = np.linspace(-1, 1, 160)
    y = 0.02 + 0.022 * np.sin(x * 47) + 0.010 * np.sin(x * 29 + 1)
    p = np.concatenate([np.column_stack([x, y, np.full(160, z)]) for z in (-0.05, 0.95)])
    w.put((p, [[i, i + 1, 161 + i, 160 + i] for i in range(159)]), (0.46, 0.42, 0.33), 0.9)
    w.put(block((-0.34, 0.34), (-0.06, -0.05), (1.05, 1.32)), PAPER, 0.8, round_=False)
    for z, half in ((1.24, 0.24), (1.17, 0.16), (1.10, 0.20)):
        w.put(block((-half, half), (-0.064, -0.06), (z, z + 0.026)), (0.12, 0.045, 0.035), round_=False)


# ---- The sheet of names, cloth and signs

def motif(s, name):
    """What hangs over a shop's door, 2 m wide around the middle, white on black."""
    put = lambda body: s.put(body, (1, 1, 1), glow=1.0)
    bar = lambda a, b, r=0.07: put(tube([(a[0], 0, a[1]), (b[0], 0, b[1])], r, 10))
    if name == "bakery":
        put(placed(pretzel(60), size=0.72))
    elif name == "books":
        for side in (-1, 1):
            put((np.array([(0.04 * side, 0, -0.42), (0.74 * side, 0, -0.30), (0.74 * side, 0, 0.46), (0.04 * side, 0, 0.34)]), [[0, 1, 2, 3]]))
    elif name == "pub":
        put(block((-0.42, 0.24), (0, 0.01), (-0.55, 0.30)))
        for x in (-0.34, -0.10, 0.14):
            put(placed(ball(0.19, 0.1, 0.17), (x, 0, 0.40)))
        put(placed(ring(0.21, 0.06), (0.36, 0, -0.10)))
    elif name == "chandlery":
        q = np.linspace(np.pi * 1.06, np.pi * 1.94, 20)
        put(tube(np.column_stack([0.52 * np.cos(q), 0 * q, 0.0 + 0.56 * np.sin(q)]), 0.075))
        bar((0, -0.54), (0, 0.46))
        bar((-0.30, 0.28), (0.30, 0.28), 0.055)
        put(placed(ring(0.11, 0.045), (0, 0, 0.58)))
    elif name == "cheese":
        put((np.array([(-0.68, 0, -0.38), (0.66, 0, -0.38), (0.66, 0, 0.02), (-0.68, 0, 0.02)]), [[0, 1, 2, 3]]))
        put((np.array([(-0.62, 0, 0.10), (0.66, 0, 0.10), (0.30, 0, 0.50)]), [[0, 1, 2]]))
        for x, z, r in ((-0.34, -0.18, 0.10), (0.10, -0.10, 0.07), (0.38, -0.22, 0.09)):
            s.put(placed(ball(r, 0.02, r), (x, -0.1, z)), (0, 0, 0), glow=1.0)
    elif name == "tea":
        put(placed(ball(0.44, 0.1, 0.36), (0, 0, -0.10)))
        put(placed(ball(0.09, 0.1, 0.09), (0, 0, 0.36)))
        put(tube([(0.36, 0, -0.14), (0.58, 0, 0.0), (0.70, 0, 0.26)], [0.11, 0.08, 0.05], 10))
        put(placed(ring(0.20, 0.05), (-0.48, 0, -0.04)))
    elif name == "clocks":
        put(placed(ring(0.60, 0.06, 48), (0, 0, 0)))
        for i in range(12):
            q = i * np.pi / 6
            bar((0.42 * np.cos(q), 0.42 * np.sin(q)), (0.50 * np.cos(q), 0.50 * np.sin(q)), 0.03)
        bar((0, 0), (0.0, 0.38), 0.045)
        bar((0, 0), (0.25, -0.12), 0.05)
    else:
        for i in range(6):
            q = i * np.pi / 3
            put(placed(ball(0.21, 0.02, 0.21), (0.27 * np.cos(q), 0, 0.22 + 0.27 * np.sin(q))))
        s.put(placed(ball(0.11, 0.02, 0.11), (0, -0.2, 0.22)), (0, 0, 0), glow=1.0)
        bar((0, 0.0), (0.02, -0.68), 0.04)
        put(placed(ball(0.22, 0.02, 0.09), (0.20, 0, -0.42), roll=-30))


def second_sheet(k):
    s, light = Studio(k), np.zeros((SIDE, SIDE, 3), np.float32)
    rng = np.random.default_rng(15)

    def grain(high, wide, soft_y, soft_x):
        """About 0, with bumps of so many pixels."""
        raw = np.fft.rfft2(rng.standard_normal((high, wide)))
        fy, fx = np.fft.fftfreq(high)[:, None], np.fft.rfftfreq(wide)[None]
        out = np.fft.irfft2(raw * np.exp(-((fy * soft_y) ** 2 + (fx * soft_x) ** 2) * 6), (high, wide))
        return (out / out.std())[..., None]

    def lay(cell, colour):
        x, y, wide, high = cell
        light[y : y + high, x : x + wide] = colour

    paint = lambda name: np.array(k.colour(PAINTS[name][0], PAINTS[name][1])) * 0.2
    for name, (wood, text, ink) in SHOPS.items():
        s.words(text, 0.30, (0, 0.225), 2.25, 0.012)
        letters = s.mask(2.6, 0.45, (1024, 176)).reshape(88, 2, 512, 2, 1).mean((1, 3))
        ground = paint(wood) * (1 + 0.10 * grain(88, 512, 2, 40))
        worn = np.clip(0.93 + 0.10 * grain(88, 512, 5, 9), 0.55, 1)
        board = ground * (1 - letters * worn) + np.array(ink) * letters * worn
        line = np.zeros((88, 512, 1))
        line[5:7, 6:-6] = line[-7:-5, 6:-6] = 1
        line[5:-5, 6:8] = line[5:-5, -8:-6] = 1
        lay(NAMES[name], board * (1 - 0.8 * line) + 0.8 * line * np.array(ink))
    # Cloth: its slope is the upper five sixths, and below hangs its edge. Rain has left lines, and the folds are darker.
    x = (np.arange(512) + 0.5) / 512 * 2.4
    for name, (pale, strong, wide) in CLOTHS.items():
        edge = np.clip((np.abs((x / wide) % 2 - 1) - 0.5) * wide * 512 / 2.4 + 0.5, 0, 1)[None, :, None]
        cloth = np.array(pale) * (1 - edge) + np.array(strong) * edge
        down = np.linspace(0, 1, 144)[:, None, None]
        dirt = 1 - 0.16 * np.clip(grain(144, 512, 90, 9), 0, 2) * (0.4 + down) - 0.07 * grain(144, 512, 22, 30)
        dirt = dirt * (1 - 0.30 * np.exp(-((down - 0.80) / 0.03) ** 2)) * (1 - 0.18 * np.exp(-((down - 1) / 0.02) ** 2)) * (0.90 + 0.14 * down)
        weave = 1 + 0.05 * grain(144, 512, 1, 1)
        lay(STRIPES[name], cloth * np.clip(dirt, 0.5, 1.2) * weave)
    for name, (wood, _, _) in SHOPS.items():
        motif(s, name)
        sign = s.mask(2.0, 2.0, (256, 256), -1.0).reshape(128, 2, 128, 2, 1).mean((1, 3))
        y, x = np.mgrid[-1:1:128j, -1:1:128j]
        rim = np.clip(1 - np.abs(np.hypot(x, y) - 0.88) / 0.035, 0, 1)[..., None]
        worn = np.clip(0.95 + 0.08 * grain(128, 128, 6, 6), 0.6, 1)
        lay(MOTIFS[name], paint(wood) * 1.15 * (1 - np.maximum(sign, rim) * worn) + np.array(GOLD) * 1.1 * np.maximum(sign, rim) * worn)
    # The menu, in chalk.
    s.words("Heute", 0.13, (0, 0.87), 0.42, 0.01)
    for i, text in enumerate(("Labskaus", "Matjes mit Kartoffeln", "Krabbensuppe", "Rote Grütze", "Ofenfrisches Brot")):
        s.words(text, 0.060, (0, 0.70 - 0.125 * i), 0.50, 0.012)
    chalk = s.mask(0.60, 1.0, (264, 440)).reshape(220, 2, 132, 2, 1).mean((1, 3)) * np.clip(0.8 + 0.2 * grain(220, 132, 3, 3), 0.3, 1)
    slate = np.array([0.020, 0.022, 0.022]) * (1 + 0.25 * grain(220, 132, 30, 30)) + 0.006 * np.clip(grain(220, 132, 10, 40), 0, 2)
    lay(MENU, np.clip(slate, 0.008, 1) * (1 - chalk) + 0.48 * chalk)
    return k.add_sheet(coded(np.clip(light, 0, 1)))


# ---- The shapes

class Fronts(Solids):
    def __init__(self, k):
        super().__init__(k)
        # Joiner's work under many coats of old paint is as even as smooth plaster and as dull, and wrought iron as dull as old rubber.
        # On painted steel, the edges mirrored the sky as bright lines.
        self.wood_, self.oak, self.steel, self.iron = k.surface("plaster_smooth"), k.surface("planks_painted"), k.surface("steel_painted"), k.surface("rubber_old")
        self.glass, self.stone = k.surface("glass"), k.surface("stone_granite")
        self.things = {}
        pictures = np.zeros((SIDE, SIDE, 3), np.float32)
        for i, (name, (x, y, wide, high)) in enumerate(PANES.items()):
            k.dice(150 + i)
            window = Window(k)
            globals()[name](window)
            pictures[y : y + high, x : x + wide] = window.finish()
            self.things[name] = window.goods
        self.panes, self.prints = k.add_sheet(pictures, np.full((SIDE, SIDE, 1), 0.75)), second_sheet(k)

    def picture(self, corners, sheet, cell, colour=1.0, sees=0.95, part=(0, 0, 1, 1)):
        """Four corners, counterclockwise from the lower left, with `part` of a cell of a sheet: from its left and its top."""
        x, y, wide, high = cell
        inset = 0.75
        u = [x + inset + (wide - 2 * inset) * at for at in (part[0], part[2])]
        v = [y + inset + (high - 2 * inset) * at for at in (part[1], part[3])]
        uv = np.array([(u[0], v[1]), (u[1], v[1]), (u[1], v[0]), (u[0], v[0])]) / SIDE
        c = np.asarray(corners, float)
        return shape(c, uv, unit(np.cross(c[1] - c[0], c[3] - c[0])), sees, (colour,) * 3, sheet, 1, [[0, 1, 2], [0, 2, 3]])

    def flat(self, x, z, y):
        return [(x[0], y, z[0]), (x[1], y, z[0]), (x[1], y, z[1]), (x[0], y, z[1])]

    def body(self, body, sheet, colour, sees=0.8, smooth_=True):
        """One of the bodies above as a shape."""
        p, faces = body
        t = np.array([[f[0], f[i], f[i + 1]] for f in faces for i in range(1, len(f) - 1)])
        flat = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
        if not smooth_:
            p, n, t = p[t].reshape(-1, 3), np.repeat(unit(flat), 3, 0), np.arange(t.size).reshape(-1, 3)
        else:
            n = np.zeros_like(p)
            for i in range(3):
                np.add.at(n, t[:, i], flat)
        n = unit(n)
        uv = np.column_stack([p[:, 0] + p[:, 1], -p[:, 2]]) / self.k.wide(sheet) + 4
        return shape(p, np.clip(uv, 0, 15.9), n, np.clip(sees + 0.15 * n[:, 2:3], 0, 1), colour, sheet, 1, t)

    def panel(self, x, z, y, colour, fine, sees=None):
        """A raised field in the wood, with a line of shade around it."""
        dark, pale = tuple(0.55 * c for c in colour), tuple(1.12 * c for c in colour)
        out = [self.face(self.flat(x, z, y - (0.004 if fine else 0.008)), self.wood_, dark, sees=sees)]
        inner_x, inner_z = (x[0] + 0.025, x[1] - 0.025), (z[0] + 0.025, z[1] - 0.025)
        if not fine:
            return out + [self.face(self.flat(inner_x, inner_z, y - 0.022), self.wood_, pale, sees=sees)]
        return out + self.box(inner_x, (y - 0.022, y), inner_z, self.wood_, pale, sees=sees)

    def plinth(self, x, y, fine):
        # A little wider than the wood above it, or the two would flicker through each other at the sides.
        return self.box((x[0] - 0.01, x[1] + 0.01), (y, 0), (FOOT, 0.14), self.stone, self.k.colour("stone_granite", 0.55), sees=0.6)

    def post(self, x, colour, fine):
        """At the edge of a window or a door."""
        out = self.box(x, (-OUT - 0.03, 0), (0, TOP), self.wood_, colour)
        if fine:
            for z, more in ((0.14, 0.012), (0.40, 0.008), (TOP - 0.13, 0.018), (TOP - 0.05, 0.03)):
                out += self.box((x[0] - more * 0.3, x[1] + more * 0.3), (-OUT - 0.03 - more, -OUT), (z, z + 0.05), self.wood_, colour)
        return out

    def bay(self, level, name, mirrored=False):
        fine, colour = level == 0, self.k.colour(*PAINTS[SHOPS[name][0]])
        # Lamps shine on the goods. A picture is as bright in the shade as it is painted here.
        show, part = 1.55, (1, 0, 0, 1) if mirrored else (0, 0, 1, 1)
        if level == 2:
            return together([self.face(self.flat((-HALF, HALF), (FOOT, TOP), -OUT), self.wood_, colour),
                             self.picture(self.flat((-GLASS, GLASS), (SILL, LIGHT), -OUT - 0.04), self.panes, PANES[name], show, part=part),
                             *self.around(level, colour)])
        out = self.around(level, colour) + self.plinth((-HALF, HALF), -OUT - 0.05, fine)
        for side in (-1, 1):
            out += self.post((side * 0.975 - 0.075, side * 0.975 + 0.075), colour, fine)
        out += self.box((-0.9, 0.9), (-OUT, 0), (0.1, SILL - 0.05), self.wood_, colour)
        for x in (-0.44, 0.44):
            out += self.panel((x - 0.38, x + 0.38), (0.20, SILL - 0.11), -OUT, colour, fine)
        out += self.box((-0.9, 0.9), (-OUT - 0.06, 0), (SILL - 0.05, SILL), self.wood_, colour, sees=0.85)
        # The frame, what one sees of the box behind it, and the goods. Some houses' walls reach a few cm into the box.
        out += self.box((-0.9, 0.9), (-OUT, 0), (LIGHT, TOP), self.wood_, colour, sees=0.7)
        out.append(self.picture(self.flat((-0.9, 0.9), (SILL, LIGHT), -0.12), self.panes, PANES[name], show, part=part))
        bar = 0.035
        for z in (SILL, 1.90, LIGHT - bar):
            out += self.box((-0.9, 0.9), (-OUT + 0.01, -OUT + 0.05), (z, z + bar), self.wood_, colour, sees=0.8)
        for x in (-0.9, -bar / 2, 0.9 - bar):
            low = 1.90 if abs(x) < 0.1 else SILL
            out += self.box((x, x + bar), (-OUT + 0.012, -OUT + 0.048), (low, LIGHT), self.wood_, colour, sees=0.8)
        if fine:
            for side in (-1, 1):
                a, b = (-OUT, 0) if side < 0 else (0, -OUT)
                out.append(self.face([(side * 0.9, a, SILL), (side * 0.9, b, SILL), (side * 0.9, b, LIGHT), (side * 0.9, a, LIGHT)], self.wood_, self.k.colour("varnish", 1.6), sees=0.7))
            out.append(self.face([(-0.9, 0, LIGHT), (0.9, 0, LIGHT), (0.9, -OUT, LIGHT), (-0.9, -OUT, LIGHT)], self.wood_, self.k.colour("varnish", 1.2), sees=0.5))
            for body, tint in self.things[name]:
                p, faces = body[0].copy(), body[1]
                if mirrored:
                    p[:, 0], faces = -p[:, 0], [face[::-1] for face in faces]
                # The box is only as deep as the front, so all that is in it moves together, towards the street.
                p[:, 1] = -0.198 + np.clip(p[:, 1], -0.25, 0.25) * 0.30
                p[:, 2] += SILL
                sheet = self.k.surface("plastic_worn")
                out.append(self.body((p, faces), sheet, tuple(np.array(tint) * 1.35 / 0.2), 0.95, len(body[1]) > 8))
        return together(out)

    def door(self, level, paint):
        fine, colour = level == 0, self.k.colour(*PAINTS[paint])
        leaf = tuple(c * 1.25 for c in colour)
        light = ((-0.33, 0.33), (1.02, 1.94))
        if level == 2:
            return together([self.face(self.flat((-HALF, HALF), (FOOT, TOP), -OUT), self.wood_, colour),
                             self.face(self.flat((-0.48, 0.48), (0.05, 2.46), -OUT - 0.03), self.wood_, tuple(0.8 * c for c in leaf), sees=0.55),
                             self.picture(self.flat(*light, -OUT - 0.07), self.panes, PANES["curtain"], 1.1, part=(0.2, 0, 0.8, 0.95)),
                             *self.around(level, colour)])
        out = self.around(level, colour)
        for side in (-1, 1):
            out += self.post((side * 0.975 - 0.075, side * 0.975 + 0.075), colour, fine)
            x = tuple(sorted((side * 0.48, side * 0.9)))
            out += self.plinth(tuple(sorted((side * 0.48, side * HALF))), -OUT - 0.05, fine)
            out += self.box(x, (-OUT, 0), (0.1, TOP), self.wood_, colour)
            for z in ((0.20, 0.86), (0.96, 2.42)):
                out += self.panel((x[0] + 0.05, x[1] - 0.05), z, -OUT, colour, fine)
        # The door stands back in the wall of wood, behind a step.
        out += self.box((-0.48, 0.48), (-OUT - 0.10, 0), (FOOT, 0.05), self.stone, self.k.colour("stone_granite", 0.8), sees=0.75)
        out.append(self.face(self.flat((-0.48, 0.48), (0.05, 2.06), -0.07), self.wood_, leaf, sees=0.6))
        out += self.box((-0.48, 0.48), (-0.14, 0), (2.06, 2.14), self.wood_, colour, sees=0.6)
        out.append(self.face(self.flat((-0.48, 0.48), (2.14, 2.46), -0.08), self.glass, self.k.colour("glass", 1.6), sees=0.7))
        out += self.box((-0.48, 0.48), (-OUT, 0), (2.46, TOP), self.wood_, colour, sees=0.6)
        out.append(self.picture(self.flat(*light, -0.085), self.panes, PANES["curtain"], 1.15, 0.85, (0.2, 0, 0.8, 0.95)))
        out += self.panel((-0.36, 0.36), (0.22, 0.90), -0.075, leaf, fine, 0.6)
        if fine:
            for x, z in (((-0.37, -0.33), (0.98, 1.98)), ((0.33, 0.37), (0.98, 1.98)), ((-0.33, 0.33), (0.98, 1.02)), ((-0.33, 0.33), (1.94, 1.98)), ((-0.015, 0.015), (1.02, 1.94))):
                out += self.box(x, (-0.105, -0.07), z, self.wood_, leaf, sees=0.65)
            brass = self.k.colour("varnish", 2.6)
            out += self.box((0.39, 0.42), (-0.115, -0.07), (0.92, 1.12), self.steel, brass, sees=0.8)
            out += self.box((0.33, 0.42), (-0.14, -0.115), (1.04, 1.06), self.steel, brass, sees=0.8)
            out += self.box((-0.12, 0.12), (-0.085, -0.07), (0.945, 0.97), self.steel, brass, sees=0.8)
        return together(out)

    def around(self, level, colour):
        """The wings of a window or a door, and its piece of the board above. The right wing stands 1 cm further back than the left
        one, so that two that share a place don't fight for it."""
        out = self.head(level, colour, WIDE / 2)
        for side in (-1, 1):
            x, y = tuple(sorted((side * (HALF - 0.01), side * WIDE / 2))), -OUT + (0.04 if side < 0 else 0.05)
            end = [(x[side > 0], 0, 0), (x[side > 0], y, 0), (x[side > 0], y, TOP), (x[side > 0], 0, TOP)]
            out += [self.face(self.flat(x, (FOOT if level == 2 else 0.1, TOP), y), self.wood_, colour), self.face(end[::-side], self.wood_, colour)]
            if level < 2:
                out += self.plinth(x, y - 0.04, False)
        return out

    def pier(self, level, paint):
        colour, half, y = self.k.colour(*PAINTS[paint]), 0.30, -OUT + 0.06
        out = self.head(level, colour, half) + [self.face(self.flat((-half, half), (FOOT, TOP), y), self.wood_, colour)]
        if level < 2:
            out += self.plinth((-half, half), y - 0.04, True)
            for z in ((0.20, 0.57), (0.72, 2.42)):
                out += self.panel((0.09 - half, half - 0.09), z, y, colour, level == 0)
        return together(out)

    def head(self, level, colour, half):
        """The board above, so far to both sides. Pieces of it lie in each other, so all have the same grain in the same place: it
        doesn't change along the board."""
        x, lead = (-half, half), self.k.colour("zinc", 0.7)
        if level == 2:
            out = self.box(x, (-OUT - 0.06, 0), (TOP, HEAD), self.wood_, colour, sees=0.85)
        else:
            out = self.box(x, (-OUT - 0.01, 0), (TOP, 3.06), self.wood_, colour, sees=0.8)
            out += self.box(x, (-OUT - 0.10, 0), (3.06, 3.12), self.wood_, colour, sees=0.9)
            out += self.box(x, (-OUT - 0.115, 0), (3.12, HEAD), self.k.surface("roof_metal"), lead, sees=0.95)
        if level == 0:
            out += self.box(x, (-OUT - 0.05, 0), (3.02, 3.06), self.wood_, colour, sees=0.75)
            out += self.box(x, (-OUT - 0.04, 0), (TOP, TOP + 0.035), self.wood_, colour, sees=0.8)
        for corners, _ in out:
            corners[:, 3], corners[:, 4] = 0.37, (corners[:, 1] - corners[:, 2]) / self.k.wide(self.wood_) + 4
        return out

    def name(self, level, shop):
        y = -OUT - 0.075
        lamps = [moved(self.lamp(level), (x, 0, HEAD)) for x in (-0.75, 0.75)]
        if level == 2:
            return together([*lamps, self.picture(self.flat((-1.3, 1.3), (2.59, 3.04), y - 0.02), self.prints, NAMES[shop], 1.0, 0.9)])
        colour = self.k.colour(*PAINTS[SHOPS[shop][0]])
        out = self.box((-1.3, 1.3), (y, -OUT), (2.59, 3.04), self.wood_, colour, sees=0.85)[1:]
        return together([*lamps, self.picture(self.flat((-1.3, 1.3), (2.59, 3.04), y), self.prints, NAMES[shop], 1.0, 0.9), *out])

    def awning(self, level, cloth):
        """Cloth over a frame. It sags between the arms and has a waved edge. The game shows it from below too, as bright as
        from above: the sun comes through."""
        columns, rows = ((24, 4), (8, 2), (2, 1))[level]
        x, down = np.linspace(-1.2, 1.2, columns + 1), np.linspace(0, 1, rows + 1)
        # From the wall to the bar, and how much it hangs in the middle and at the bar.
        back, front = (-0.34, 3.04), (-1.36, 2.47)
        sag = 0.0 if level == 2 else 1.0
        belly = 0.075 * sag * np.sin(np.pi * down)[:, None] * (0.75 + 0.25 * np.cos(x * np.pi / 0.6 + np.pi))[None]
        drop = 0.030 * sag * down[:, None] ** 3 * np.sin((x + 1.2) / 2.4 * np.pi)[None] ** 2
        place = np.stack([np.broadcast_to(x, belly.shape), np.broadcast_to((back[0] + (front[0] - back[0]) * down)[:, None], belly.shape),
                          (back[1] + (front[1] - back[1]) * down)[:, None] - belly - drop], -1)
        edge = place[-1].copy()
        edge[:, 1] -= 0.012
        edge[:, 2] -= 0.235 - 0.045 * sag * np.abs(np.sin((x + 1.2) / 0.3 * np.pi)) if level == 0 else 0.215
        left, top, wide, high = STRIPES[cloth]
        out = []
        for grid, v in ((place, 0.80 * down), (np.stack([place[-1], edge]), np.array([0.81, 0.995]))):
            n = len(v)
            p = grid.reshape(-1, 3)
            u = np.tile(np.linspace(0.75, wide - 0.75, columns + 1), n)
            uv = np.column_stack([(left + u) / SIDE, (top + 0.75 + np.repeat(v, columns + 1) * (high - 1.5)) / SIDE])
            t = np.array([[a, a + columns + 1, a + columns + 2, a, a + columns + 2, a + 1] for r in range(n - 1) for a in range(r * (columns + 1), r * (columns + 1) + columns)]).reshape(-1, 3)
            flat = np.cross(p[t[:, 1]] - p[t[:, 0]], p[t[:, 2]] - p[t[:, 0]])
            normal = np.zeros_like(p)
            for i in range(3):
                np.add.at(normal, t[:, i], flat)
            normal = unit(normal)
            out.append(shape(p, uv, normal, 0.95, (1, 1, 1), self.prints, 1, t))
        steel = self.k.colour("steel_painted", 0.6)
        if level < 2:
            out += self.beam((-1.2, front[0] + 0.02, front[1] - 0.045), (1.2, front[0] + 0.02, front[1] - 0.045), 0.03, self.steel, steel)
            for side in (-0.95, 0.95):
                a, b, c = (side, -0.31, 2.62), (side * 0.93, -0.86, 2.52), (side, front[0] + 0.02, front[1] - 0.045)
                out += self.beam(a, b, 0.032, self.steel, steel) + self.beam(b, c, 0.028, self.steel, steel)
        if level == 0:
            out += self.box((-1.2, 1.2), (-0.40, -0.30), (3.0, 3.09), self.steel, steel, sees=0.8)
        return together(out)

    def sign(self, level, shop):
        """Seen from along the street. Its lower edge is at 0, and the bracket holds it from the wall."""
        iron, y, z, r = self.k.colour("iron", 1.3), -0.62, 0.35, 0.345
        sides = (24, 18, 10)[level]
        q = np.arange(sides) / sides * 2 * np.pi + np.pi / sides
        out, (left, top, wide, high) = [], MOTIFS[shop]
        for side in (-1, 1):
            p = np.column_stack([np.full(sides, side * 0.018), y + r * np.cos(q), z + r * np.sin(q)])
            # From both sides the picture is the right way round.
            uv = np.column_stack([left + wide / 2 + side * 62.5 * np.cos(q) * 0.96, top + high / 2 - 62.5 * np.sin(q) * 0.96]) / SIDE
            t = [[0, i, i + 1] if side > 0 else [0, i + 1, i] for i in range(1, sides - 1)]
            out.append(shape(p, uv, (side, 0, 0), 0.92, (1, 1, 1), self.prints, 1, t))
        if level < 2:
            hoop = np.column_stack([0 * q, y + r * np.cos(q), z + r * np.sin(q)])
            out.append(self.body(tube(hoop, 0.022, 4, True), self.iron, iron, 0.85))
        rod = 0.028 if level == 2 else 0.024
        out += self.beam((0, 0.0, 0.76), (0, -1.05, 0.76), rod, self.iron, iron)
        if level == 2:
            return together(out + self.beam((0, 0, 0.32), (0, -0.30, 0.74), rod, self.iron, iron))
        out += self.beam((0, 0.0, 0.18), (0, 0.0, 0.94), 0.034, self.iron, iron)
        for at in (-0.42, -0.82):
            out += self.beam((0, at, 0.76), (0, at, 0.62), 0.012, self.iron, iron)
        # Curls: one below in the corner, one above, and one at the tip.
        steps = 26 if level == 0 else 9
        for (cy, cz), size, start, turns in (((-0.155, 0.56), 0.155, 0.5, -1.55), ((-0.20, 0.875), 0.105, 1.5, 1.35), ((-1.07, 0.815), 0.055, 1.5, -1.3)):
            s = np.linspace(0, 1, steps)
            angle, reach = np.pi * (start + 2 * turns * s), size * (1 - 0.78 * s)
            out.append(self.body(tube(np.column_stack([0 * s, cy + reach * np.cos(angle), cz + reach * np.sin(angle)]), 0.011, 5 if level == 0 else 3), self.iron, iron, 0.85))
        return together(out)

    def lamp(self, level):
        """A bent arm, and a shade of enamel that looks down on the name."""
        iron, sides = self.k.colour("iron", 1.3), (12, 7, 5)[level]
        q = np.linspace(0, np.pi, (12, 6, 4)[level])
        path = np.concatenate([[(0, -0.36, 0)], np.column_stack([0 * q, -0.52 + 0.16 * np.cos(q), 0.20 + 0.16 * np.sin(q)])])
        out = [self.body(tube(path, 0.012, (6, 4, 3)[level]), self.iron, iron, 0.9)]
        end = path[-1]
        bell = placed(turned([(0.115, -0.13), (0.10, -0.09), (0.045, -0.03), (0.025, 0.02)], sides), end)
        out.append(self.body(bell, self.steel, self.k.colour("door_green", 1.4), 0.9))
        out.append(self.body(placed(turned([(0.085, -0.128), (0.03, -0.16)][::-1], sides), end), self.steel, (3.4, 2.7, 1.7), 1.0))
        return together(out)

    def menu(self, level):
        wood, out = self.k.colour("door_brown", 1.5), []
        for side in (-1, 1):
            lean, foot = 0.26, 0.27
            at = lambda x, z, off=0.0: (-x * side, side * (foot - lean * z + off), z)
            if level < 2:
                for x0, x1, z0, z1 in ((-0.36, -0.30, 0, 1.12), (0.30, 0.36, 0, 1.12), (-0.30, 0.30, 0.10, 0.16), (-0.30, 0.30, 1.06, 1.12)):
                    out.append(self.face([at(x0, z0, 0.012), at(x1, z0, 0.012), at(x1, z1, 0.012), at(x0, z1, 0.012)], self.wood_, wood, sees=0.85))
                    out.append(self.face([at(x1, z0, -0.012), at(x0, z0, -0.012), at(x0, z1, -0.012), at(x1, z1, -0.012)], self.wood_, wood, sees=0.4))
                for x in (-0.36, 0.36):
                    ends = [at(x, 0, -0.012), at(x, 0, 0.012), at(x, 1.12, 0.012), at(x, 1.12, -0.012)]
                    out.append(self.face(ends if x > 0 else ends[::-1], self.wood_, wood, sees=0.7))
            else:
                out.append(self.face([at(-0.36, 0), at(0.36, 0), at(0.36, 1.12), at(-0.36, 1.12)], self.wood_, wood, sees=0.85))
            off = 0.02 if level == 2 else 0.004
            out.append(self.picture([at(x, z, off) for x, z in ((-0.30, 0.16), (0.30, 0.16), (0.30, 1.06), (-0.30, 1.06))], self.prints, MENU, 1.0, 0.95))
        return together(out)

    def cask(self, level):
        """A barrel before the pub, for glasses."""
        sides = (20, 10, 7)[level]
        oak = tuple(1.5 * c for c in self.k.colour("varnish"))
        line = [(0.27, 0), (0.33, 0.25), (0.345, 0.46), (0.33, 0.68), (0.27, 0.93)] if level < 2 else [(0.28, 0), (0.345, 0.46), (0.28, 0.93)]
        out = [self.body(turned(line, sides), self.oak, oak, 0.7)]
        if level < 2:
            for r, z in ((0.292, 0.09), (0.332, 0.26), (0.332, 0.65), (0.292, 0.83)):
                out.append(self.body(turned([(r, z - 0.022), (r + 0.004, z + 0.022)], sides), self.steel, self.k.colour("steel_painted", 0.35), 0.75))
            out.append(self.body(placed(turned([(0.36, 0), (0.36, 0.03)], sides), (0, 0, 0.93)), self.oak, oak, 0.9))
        return together(out)


def make(k):
    f = Fronts(k)
    levels = lambda one, *rest: [one(level, *rest) for level in range(3)]
    shapes = {}
    for shop in SHOPS:
        shapes[f"bay_{shop}"], shapes[f"name_{shop}"], shapes[f"sign_{shop}"] = levels(f.bay, shop), levels(f.name, shop), levels(f.sign, shop)
        shapes[f"bay_{shop}_mirrored"] = levels(f.bay, shop, True)
    for paint in PAINTS:
        shapes[f"door_{paint}"] = levels(f.door, paint)
        shapes[f"pier_{paint}"] = levels(f.pier, paint)
    for cloth in CLOTHS:
        shapes[f"awning_{cloth}"] = levels(f.awning, cloth)
    shapes["menu"], shapes["cask"] = levels(f.menu), levels(f.cask)
    return shapes
