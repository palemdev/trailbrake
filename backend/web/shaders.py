#!/usr/bin/python3 -I
"""Rewrites the shaders of backend/shaders for WebGL2, by text alone, so that both show the same.

    shaders.py SOURCE_FOLDER OUT_FOLDER
    shaders.py --check     whether glslang takes what comes of them. Nobody else builds the demo while the game's shaders change
"""
import re
import subprocess
import sys
import tempfile
from pathlib import Path

if sys.argv[1:] == ['--check']:
    with tempfile.TemporaryDirectory() as folder:
        subprocess.run([sys.executable, '-I', __file__, Path(__file__).resolve().parent.parent/'shaders', folder], check=True)
        made = sorted(Path(folder).iterdir())
        said = [subprocess.run(['glslangValidator', path], capture_output=True, text=True) for path in made]
    wrong = [one.stdout for one in said if one.returncode]
    # With a block that is smaller than the shaders' one, WebGL draws nothing of the world.
    here = Path(__file__).resolve().parent
    def fields(text, begin, end):
        text = re.sub(r'//.*', '', text.split(begin)[1].split(end)[0])
        return re.findall(r'(\w+)(?:\[\w+\])*\s*[,;]', text)
    theirs = fields((here.parent/'shaders/light.glsl').read_text(), 'uniform Frame {', '} frame;')
    ours = fields((here/'gfx_web.c').read_text().split('} Level;')[1], 'typedef struct {', '} Block;')
    if theirs != ours:
        wrong.append(f'shaders.py: `Block` in gfx_web.c is {ours},\nand `Frame` in light.glsl is {theirs}')
    sys.exit(''.join(wrong) if wrong else print(f'shaders.py: glslang takes all {len(made)} shaders of the demo'))
src, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
# ES has no implicit step from int to uint, so the materials' numbers say that they are unsigned.
material = re.sub(r'(#define TB_MATERIAL_(?!COUNT)\w+ \d+)', r'\1u', (src/'../include/tb_material.h').read_text())
def read(name):
    """With what it includes, and without what is only for the quality "photo", which the demo doesn't have."""
    lines, ways = [], []
    for line in (src/name).read_text().splitlines(keepends=True):
        word = line.split()[:2] or ['']
        if word[0] in ('#ifdef', '#ifndef', '#if'):
            ways.append(word in (['#ifdef', 'PHOTO'], ['#ifdef', 'LEAVES']) and 'photo')
            if ways[-1]:
                continue
        elif word[0] == '#else' and ways[-1]:
            ways[-1] = 'plain'
            continue
        elif word[0] == '#endif' and ways.pop():
            continue
        if 'photo' not in ways:
            lines.append(line)
    text = ''.join(lines).replace('#include "../include/tb_material.h"', material)
    return re.sub(r'#include "(\w+\.glsl)"', lambda m: light if m[1] == 'light.glsl' and light else read(m[1]), text)
light = ''
light = read('light.glsl')
# The demo's images are half as large, and their fourth level is as blurred as the fifth of the game's.
BLUR = 'max(blur, 4.0)'
if light.count(BLUR) != 1:
    sys.exit(f'shaders.py: light.glsl has no {BLUR} any more')
light = light.replace(BLUR, 'max(blur, 3.0)')
HEAD = '#version 300 es\nprecision highp float;\nprecision highp int;\nprecision highp sampler2DArray;\nprecision highp sampler2DArrayShadow;\n'
def convert(name, kind=None):
    s = read(name)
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
