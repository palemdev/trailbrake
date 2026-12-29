#version 460
#extension GL_GOOGLE_include_directive : require
#include "photo.glsl"
// Half the size of the last one.

layout(location = 0) out vec4 colour;

void main() {
    vec3 sum = texture(before, uv).rgb * 4.0;
    for (int i = 0; i < 4; i++) {
        sum += texture(before, uv + (vec2(i & 1, i >> 1) * 2.0 - 1.0) * push.step.xy).rgb;
    }
    colour = vec4(sum / 8.0, 1.0);
}
