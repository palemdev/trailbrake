#version 460
layout(push_constant) uniform Push {
    mat4 view_projection;
    vec4 sun;
} push;

layout(location = 0) in vec3 world_normal;
layout(location = 1) in vec3 colour;
layout(location = 0) out vec4 out_colour;

void main() {
    float size = length(world_normal);
    float sun = size > 0.0 ? max(dot(world_normal / size, push.sun.xyz), 0.0) : 0.0;
    out_colour = vec4(colour * mix(sun, 1.0, push.sun.w), 1.0);
}
