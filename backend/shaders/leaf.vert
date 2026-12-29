#version 460
// What throws a shadow and has holes. Else as map.vert.
layout(push_constant) uniform Push {
    mat4 from_place; // one of TbLight.maps
} push;

layout(location = 0) in vec3 position;
layout(location = 3) in mat4 transform; // locations 3 to 6
layout(location = 8) in vec2 along;
layout(location = 9) in uvec4 surface;

layout(location = 0) out vec2 on_sheet;
layout(location = 1) flat out uint sheet;

void main() {
    gl_Position = push.from_place * (transform * vec4(position, 1.0));
    gl_Position.z = min(gl_Position.z, 1.0);
    on_sheet = along;
    sheet = surface.z;
}
