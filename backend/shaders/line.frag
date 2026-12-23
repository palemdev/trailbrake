#version 460
layout(push_constant) uniform Push {
    mat4 view_projection;
    vec4 sun;
    vec4 haze;
} push;

layout(location = 0) in vec4 colour;
layout(location = 1) in vec3 place;
layout(location = 0) out vec4 out_colour;

void main() {
    out_colour = vec4(mix(push.haze.rgb, colour.rgb, exp(-length(place) * push.haze.a)), colour.a);
}
