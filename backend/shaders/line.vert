#version 460
layout(push_constant) uniform Push {
    mat4 view_projection;
    vec4 sun;
    vec4 haze;
} push;

layout(location = 0) in vec3 position;
layout(location = 1) in vec4 colour;
layout(location = 0) out vec4 out_colour;
layout(location = 1) out vec3 place; // from the camera, in m

void main() {
    gl_Position = push.view_projection * vec4(position, 1.0);
    out_colour = colour;
    place = position;
}
