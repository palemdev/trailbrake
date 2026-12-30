#version 460
// As leaf.frag, with the sheets that the quality "photo" has besides: see PLANTS in light.glsl.
layout(set = 1, binding = 4) uniform sampler2DArray sheets;
layout(set = 1, binding = 7) uniform sampler2DArray plants;

layout(location = 0) in vec2 on_sheet;
layout(location = 1) flat in uint sheet;

void main() {
    float solid = sheet < 128u ? texture(sheets, vec3(on_sheet, sheet)).a : texture(plants, vec3(on_sheet, sheet - 128u)).a;
    if (solid < 0.5) {
        discard;
    }
}
