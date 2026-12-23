"""Pictures of the finished file, drawn by Cycles on the processor. They need no window.

Three ways to look at it: `grey` shows the shape, `colour` has about the game's colours and its sun, and `shade` shows
nothing but the soft shade that is stored in the file.
"""

import math
import os
import sys

import bpy
import numpy as np
from mathutils import Matrix, Vector

from .dimensions import EYES, ROOT, along

SIZE = (1600, 900)
# In the game's axes, from the ground: where the camera is, what it looks at, and its field of view in degrees.
VIEWS = {
    "front-three-quarter": ((5.9, 3.7, 1.70), (0.16, 0.0, 0.50), 32),
    "rear-three-quarter": ((-5.7, 3.9, 1.90), (0.02, 0.0, 0.48), 32.5),
    "side": ((0.13, 13.0, 1.05), (0.13, 0.0, 0.60), 19.5),
    "front": ((14.0, 0.0, 0.95), (0.0, 0.0, 0.60), 11.5),
    "rear": ((-14.0, 0.0, 0.95), (0.0, 0.0, 0.60), 11.5),
    "top": ((0.13, 0.0, 14.0), (0.13, 0.0, 0.0), 18.5),
    "low-three-quarter": ((4.7, 2.7, 0.42), (0.25, 0.05, 0.52), 41),
}
# Only with --views.
CLOSE = {
    "nose": ((4.2, 1.7, 1.1), (1.5, 0.35, 0.45), 26),
    "tail": ((-3.6, 1.6, 1.1), (-1.5, 0.3, 0.5), 32),
    "door": ((1.9, 3.6, 1.5), (0.2, 0.7, 0.5), 32),
    "flank": ((-1.6, 4.2, 1.0), (0.0, 0.8, 0.45), 34),
    "cockpit": ((1.9, 2.4, 1.9), (0.1, 0.2, 0.72), 34),
    "wheel": ((2.0, 3.0, 0.7), (1.245, 0.8, 0.35), 22),
    "headlamp": ((3.1, 1.5, 1.15), (1.72, 0.62, 0.50), 20),
    "bonnet": ((2.9, 0.9, 1.9), (1.1, 0.0, 0.65), 36),
    "hood": ((1.35, 0.75, 1.35), (0.52, 0.30, 0.78), 26),
    "deck": ((-2.6, 1.9, 1.9), (-1.0, 0.3, 0.75), 32),
    "inside": ((-1.0, 0.0, 1.85), (0.35, 0.0, 0.45), 52),
    "passenger": ((0.75, 0.75, 1.75), (-0.20, -0.25, 0.45), 48),
    "driver": ((1.35, 1.45, 1.55), (0.0, 0.33, 0.70), 34),
    "hands": ((0.95, 0.75, 1.25), (0.25, 0.33, 0.70), 30),
    # The cockpit camera of the game, which looks down by 0.085 for each metre ahead and sees 56 degrees from top to
    # bottom, and closer looks from the same place. The driver isn't there.
    "eye": (EYES, (EYES[0] + 1.0, EYES[1], EYES[2] - 0.085), 86.8),
    "eye-dials": (EYES, (0.50, 0.33, 0.80), 30),
    "eye-left": (EYES, (0.45, 0.62, 0.72), 50),
    "eye-right": (EYES, (0.45, -0.25, 0.70), 50),
}
GREY = {
    "paint": ((0.43, 0.43, 0.43), 0.36, 0.0),
    "dark plastic": ((0.025, 0.025, 0.027), 0.55, 0.0),
    "glass": ((0.04, 0.05, 0.06), 0.05, 0.0),
    "lamp": ((0.85, 0.85, 0.85), 0.15, 0.0),
    "brake lamp": ((0.16, 0.16, 0.16), 0.20, 0.0),
    "mirror": ((0.60, 0.60, 0.62), 0.08, 1.0),
    "alloy": ((0.34, 0.34, 0.35), 0.36, 0.8),
    "rubber": ((0.022, 0.022, 0.023), 0.80, 0.0),
    "brake disc": ((0.20, 0.20, 0.20), 0.40, 0.9),
    "caliper": ((0.10, 0.10, 0.10), 0.40, 0.0),
    "cloth": ((0.06, 0.06, 0.06), 0.85, 0.0),
    "leather": ((0.03, 0.03, 0.03), 0.60, 0.0),
    "suit": ((0.20, 0.20, 0.21), 0.85, 0.0),
    "helmet": ((0.55, 0.55, 0.55), 0.35, 0.0),
    "visor": ((0.02, 0.02, 0.02), 0.12, 0.0),
    "stripe": ((0.06, 0.06, 0.06), 0.36, 0.0),
    "lining": ((0.05, 0.05, 0.05), 0.90, 0.0),
    "steel": ((0.12, 0.12, 0.12), 0.45, 0.8),
    "instrument": ((0.012, 0.012, 0.012), 0.50, 0.0),
    "marking": ((0.70, 0.70, 0.70), 0.90, 0.0),
    "mark": ((0.40, 0.40, 0.40), 0.90, 0.0),
    "belt": ((0.10, 0.10, 0.10), 0.90, 0.0),
    "thread": ((0.40, 0.40, 0.40), 0.90, 0.0),
}
# The roughness of the game's materials, and whether they are metal, from backend/shaders/light.glsl.
ROUGH = {"Plain": (1.0, 0), "Paint": (0.5, 0), "Plastic": (0.48, 0), "Rubber": (0.75, 0), "Metal": (0.32, 1), "Glass": (0.05, 0), "Steel": (0.45, 0)}


def place(x, y, z):
    """From the game's axes to Blender's."""
    return Vector((y, -x, z))


def dressed(own, name, look):
    """Gives a material its colour for these pictures."""
    nodes, links = own.node_tree.nodes, own.node_tree.links
    shader = nodes["Principled BSDF"]
    if look == "shade":
        stored, light = nodes.new("ShaderNodeVertexColor"), nodes.new("ShaderNodeEmission")
        links.new(stored.outputs[0], light.inputs[0])
        links.new(light.outputs[0], nodes["Material Output"].inputs[0])
        return
    colour, rough, metal = GREY[name]
    if look == "colour":
        sys.path.insert(0, os.path.join(ROOT, "tools", "model"))
        from convert import LOOKS

        kind, colour = LOOKS[name]
        rough, metal = ROUGH[kind]
        shader.inputs["Coat Weight"].default_value = 1.0 if kind == "Paint" else 0.0
        shader.inputs["Coat Roughness"].default_value = 0.09
        shader.inputs["Specular IOR Level"].default_value = 0.0 if kind in ("Plain", "Paint") else 0.5
    shader.inputs["Base Color"].default_value = (*colour, 1)
    shader.inputs["Roughness"].default_value = rough
    shader.inputs["Metallic"].default_value = metal


def draw(path, car, folder, samples, views=None, size=100, look="grey"):
    os.makedirs(folder, exist_ok=True)
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=path)
    scene = bpy.context.scene
    for thing in scene.objects:
        if thing.parent is None:
            thing.matrix_world = Matrix.Translation((0, 0, car.mass_height)) @ thing.matrix_world
    bpy.context.view_layer.update()
    wheels(scene, car)
    for name in GREY:
        if name in bpy.data.materials:
            dressed(bpy.data.materials[name], name, look)
    if look == "shade":
        scene.objects["glass"].hide_render = True
    else:
        light(scene, look == "colour")
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = samples
    scene.cycles.seed = 1
    scene.cycles.use_denoising = True
    scene.cycles.max_bounces = 6
    scene.render.resolution_x, scene.render.resolution_y = SIZE
    scene.render.resolution_percentage = size
    scene.render.use_persistent_data = True
    scene.view_settings.view_transform = "AgX"
    scene.view_settings.look = "AgX - Medium High Contrast"
    scene.view_settings.exposure = 0.35
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.lens_unit = "FOV"
    scene.collection.objects.link(camera)
    scene.camera = camera
    drawn = []
    for name in views or VIEWS:
        eye, target, field = {**VIEWS, **CLOSE}[name]
        camera.location = place(*eye)
        way = place(*target) - place(*eye)
        camera.rotation_euler = way.to_track_quat("-Z", "Y" if name != "top" else "X").to_euler()
        if name == "top":
            # The nose to the left, as from the side.
            camera.rotation_euler = (0, 0, -0.5 * math.pi)
        camera.data.angle = math.radians(field)
        scene.objects["driver"].hide_render = name.startswith("eye")
        scene.render.filepath = os.path.join(folder, name + ".png")
        bpy.ops.render.render(write_still=True)
        drawn.append(scene.render.filepath)
    if not views:
        sheet(drawn, os.path.join(folder, "contact-sheet.png"))


def wheels(scene, car):
    """Gives each wheel its camber at rest, and copies it to the right side."""
    for name, axle in (("front", car.front), ("rear", car.rear)):
        lean = along(axle.camber, 0.0)
        for part in ("tyre", "rim", "caliper"):
            left = scene.objects[f"{part}_{name}"]
            # The top leans to the car's middle. Blender's y points backwards, and its x to the left.
            left.matrix_world = left.matrix_world @ Matrix.Rotation(lean, 4, "Y")
            right = bpy.data.objects.new(left.name + "_right", left.data)
            scene.collection.objects.link(right)
            right.matrix_world = Matrix.Scale(-1, 4, (1, 0, 0)) @ left.matrix_world


def light(scene, is_sunny=False):
    """A bright overcast sky, and a soft sun from behind the car's right side, so that its left side is in half shade. Or
    a blue sky, and the sun from behind on its left, as in the game's fixed views."""
    world = bpy.data.worlds.new("sky")
    world.use_nodes = True
    scene.world = world
    nodes, links = world.node_tree.nodes, world.node_tree.links
    where, split, ramp = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeSeparateXYZ"), nodes.new("ShaderNodeValToRGB")
    links.new(where.outputs["Generated"], split.inputs[0])
    links.new(split.outputs[2], ramp.inputs[0])
    links.new(ramp.outputs[0], nodes["Background"].inputs[0])
    nodes["Background"].inputs[1].default_value = 0.62
    low, high = ramp.color_ramp.elements
    low.color, high.position, high.color = (0.42, 0.42, 0.43, 1), 0.7, (0.95, 0.97, 1.0, 1)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy, sun.data.angle = 3.2, 0.35
    sun.rotation_euler = place(-0.45, 0.62, -0.85).to_track_quat("-Z", "Y").to_euler()
    if is_sunny:
        low.color, high.color = (0.45, 0.50, 0.50, 1), (0.25, 0.42, 0.75, 1)
        sun.data.energy, sun.data.angle, sun.data.color = 4.0, 0.02, (1.0, 0.91, 0.76)
        sun.rotation_euler = place(0.55, -0.55, -0.62).to_track_quat("-Z", "Y").to_euler()
    scene.collection.objects.link(sun)
    # The ground bends up far away, so that no horizon cuts the pictures.
    profile = [(0.0, 0.0)] + [(radius, (radius - 15) ** 2 / 90) for radius in np.linspace(15, 90, 26)]
    points, faces, around = [], [], 96
    for radius, high in profile:
        points += [(radius * math.cos(2 * math.pi * k / around), radius * math.sin(2 * math.pi * k / around), high) for k in range(around)]
    for row in range(len(profile) - 1):
        for k in range(around):
            a, b = row * around + k, row * around + (k + 1) % around
            faces.append((a, a + around, b + around, b))
    data = bpy.data.meshes.new("ground")
    data.from_pydata(points, [], faces)
    data.polygons.foreach_set("use_smooth", [True] * len(faces))
    grey = bpy.data.materials.new("ground")
    grey.use_nodes = True
    grey.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0.32, 0.32, 0.33, 1)
    grey.node_tree.nodes["Principled BSDF"].inputs["Roughness"].default_value = 0.9
    data.materials.append(grey)
    scene.collection.objects.link(bpy.data.objects.new("ground", data))


def sheet(paths, to, columns=2, edge=12):
    """All pictures at half their size on one."""
    small = []
    for path in paths:
        image = bpy.data.images.load(path)
        image.colorspace_settings.name = "Non-Color"
        width, height = image.size
        pixels = np.empty(width * height * 4, np.float32)
        image.pixels.foreach_get(pixels)
        pixels = pixels.reshape(height, width, 4)
        small.append(pixels.reshape(height // 2, 2, width // 2, 2, 4).mean(axis=(1, 3)))
    rows = -(-len(small) // columns)
    height, width = small[0].shape[:2]
    whole = np.ones((rows * (height + edge) + edge, columns * (width + edge) + edge, 4), np.float32)
    for i, picture in enumerate(small):
        row, column = rows - 1 - i // columns, i % columns
        bottom, left = edge + row * (height + edge), edge + column * (width + edge)
        whole[bottom : bottom + height, left : left + width] = picture
    image = bpy.data.images.new("sheet", whole.shape[1], whole.shape[0])
    image.colorspace_settings.name = "Non-Color"
    image.pixels.foreach_set(whole.ravel())
    image.filepath_raw, image.file_format = to, "PNG"
    image.save()
