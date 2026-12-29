#version 460
#extension GL_GOOGLE_include_directive : require
#include "photo.glsl"
// The smaller one, softly, over the larger one: its alpha says how much of it.

layout(location = 0) out vec4 colour;

void main() {
    vec3 sum = texture(before, uv).rgb * 4.0;
    for (int i = 0; i < 4; i++) {
        float x = float(i & 1) * 2.0 - 1.0, y = float(i >> 1) * 2.0 - 1.0;
        sum += texture(before, uv + vec2(x, y) * push.step.xy).rgb * 1.0;
        sum += texture(before, uv + (i < 2 ? vec2(x, 0.0) : vec2(0.0, x)) * push.step.xy).rgb * 2.0;
    }
    colour = vec4(sum / 16.0, 0.6);
}
