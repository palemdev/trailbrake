#version 460
#extension GL_GOOGLE_include_directive : require
#include "photo.glsl"
// The mean of four by four pixels of photo_shade.frag, whose pattern repeats as often, without those of something else.

layout(location = 0) out vec2 open_and_far;

void main() {
    ivec2 own = ivec2(gl_FragCoord.xy), most = textureSize(before, 0) - 1;
    vec2 middle = texelFetch(before, own, 0).rg;
    float sum = 0.0, count = 1e-4;
    for (int i = 0; i < 16; i++) {
        vec2 there = texelFetch(before, clamp(own + ivec2(i & 3, i >> 2) - 2, ivec2(0), most), 0).rg;
        float share = max(1.0 - abs(there.g - middle.g) / (0.04 * middle.g + 0.05), 0.0);
        sum += share * there.r;
        count += share;
    }
    open_and_far = vec2(sum / count, middle.g);
}
