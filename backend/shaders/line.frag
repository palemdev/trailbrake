#version 460
#extension GL_GOOGLE_include_directive : require
#include "light.glsl"

layout(location = 0) in vec4 colour;
layout(location = 1) in vec3 place;
layout(location = 0) out vec4 out_colour;

void main() {
    // Lines lie on the ground. Their colour is what they have in the sun.
    const vec3 up = vec3(0.0, 0.0, 1.0);
    vec3 sky = around(up), sun = frame.sunlight.rgb * max(frame.sun.z, 0.0);
    float sunlit = sunny(place, up, frame.sun.z);
    vec3 shaded = colour.rgb * mix(sky / max(sky + sun, vec3(1e-6)), vec3(1.0), sunlit);
    float far = length(place);
    vec3 light = mix(hazy(place / max(far, 1e-6)), shaded, exp(-far * frame.sun.w));
    out_colour = vec4(display(light), colour.a);
}
