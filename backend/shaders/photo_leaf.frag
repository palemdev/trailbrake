#version 460
#extension GL_GOOGLE_include_directive : require
// As leaf.frag, with the sheets that the quality "photo" has besides: see PLANTS in light.glsl.
#define PHOTO
#include "light.glsl"

layout(location = 0) in vec2 on_sheet;
layout(location = 1) flat in uint sheet;

void main() {
    float solid = sheet < PLANTS ? texture(sheets, vec3(on_sheet, sheet)).a : texture(plants, vec3(on_sheet, sheet - PLANTS)).a;
    // Where the walls have no scans, as on the first track, things on the ground's sheets keep the shadows that they had.
    if (solid < 0.5 && !(frame.place.w > 0.0 && is_surface(sheet))) {
        discard;
    }
}
