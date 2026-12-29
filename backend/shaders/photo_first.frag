#version 460
#extension GL_GOOGLE_include_directive : require
#include "photo.glsl"
// The world at half its size, for the glow. A single very bright pixel would flicker, so it counts for less.

layout(location = 0) out vec4 colour;

void main() {
    ivec2 own = ivec2(gl_FragCoord.xy) * 2, most = textureSize(world) - 1;
    vec4 sum = vec4(0.0);
    for (int i = 0; i < 4; i++) {
        vec3 light = texelFetch(world, min(own + ivec2(i & 1, i >> 1), most), i & 3).rgb;
        sum += vec4(light, 1.0) / (1.0 + 0.2 * max(light.r, max(light.g, light.b)));
    }
    colour = vec4(sum.rgb / sum.a, 1.0);
}
