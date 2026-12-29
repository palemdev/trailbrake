#!/usr/bin/python3 -I
"""Rewrites the shaders of backend/shaders for WebGL2, by text alone, so that both show the same.

    shaders.py SOURCE_FOLDER OUT_FOLDER
"""
import re
import sys
from pathlib import Path

src, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
# ES has no implicit step from int to uint, so the materials' numbers say that they are unsigned.
material = re.sub(r'(#define TB_MATERIAL_(?!COUNT)\w+ \d+)', r'\1u', (src/'../include/tb_material.h').read_text())
light = (src/'light.glsl').read_text().replace('#include "../include/tb_material.h"', material)
# The demo's images are half as large, and their fourth level is as blurred as the fifth of the game's.
BLUR = 'max(blur, 4.0)'
if light.count(BLUR) != 1:
    sys.exit(f'shaders.py: light.glsl has no {BLUR} any more')
light = light.replace(BLUR, 'max(blur, 3.0)')
HEAD = '#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2DArray;\nprecision highp sampler2DArrayShadow;\n'
def convert(name, kind=None):
    s = (src/name).read_text().replace('#include "light.glsl"', light)
    s = re.sub(r'#version 460\n|#extension GL_GOOGLE.*\n', '', s)
    s = s.replace('layout(set = 1, binding = 0) uniform Frame', 'layout(std140) uniform Frame')
    s = re.sub(r'layout\(set = \d+, binding = \d+\) uniform', 'uniform', s)
    s = re.sub(r'layout\(push_constant\) uniform Push \{(.*?)\} push;', lambda m: re.sub(r'(\w+) (\w+);', r'uniform \1 push_\2;', m[1]), s, flags=re.S)
    s = s.replace('push.', 'push_').replace('gl_VertexIndex', 'gl_VertexID')
    s = s.replace('layout(constant_id = 0) const int KIND = 0;', f'const int KIND = {kind or 0};')
    # The demo is always in the afternoon.
    s = s.replace('layout(constant_id = 1) const bool IS_DARK = true;', 'const bool IS_DARK = false;')
    # What goes from one stage to the next is matched by name in WebGL, and by number in Vulkan.
    way = 'out' if name.endswith('.vert') else 'in'
    for number, flat, type_, old in re.findall(rf'^layout\(location = (\d+)\) (flat )?{way} (\w+) (\w+);', s, re.M):
        s = re.sub(rf'^layout\(location = {number}\) (flat )?{way} \w+ {old};', f'{flat}{way} {type_} {old};', s, flags=re.M)
        s = re.sub(rf'\b{old}\b', f'between_{number}', s)
    s = re.sub(r'^layout\(location = \d+\) flat (in|out)', r'flat \1', s, flags=re.M)
    (out/(name if kind is None else name.replace('.', f'{kind}.'))).write_text(HEAD + s)
for name in ['mesh.vert', 'map.vert', 'leaf.vert', 'leaf.frag', 'line.vert', 'line.frag', 'quad.vert', 'quad.frag', 'screen.vert']:
    convert(name)
for kind in range(4):
    convert('mesh.frag', kind)
(out/'none.frag').write_text('#version 300 es\nvoid main() {}\n')
# WebGL's own canvas takes no linear light, so the last step does what an sRGB image does by itself.
(out/'canvas.frag').write_text('#version 300 es\nprecision highp float;\nuniform sampler2D image;\nin vec2 between_0;\nout vec4 colour;\nvoid main() {\n    vec3 l = texture(image, vec2(between_0.x, 1.0 - between_0.y)).rgb;\n    colour = vec4(mix(l * 12.92, 1.055 * pow(l, vec3(1.0 / 2.4)) - 0.055, step(0.0031308, l)), 1.0);\n}\n')
