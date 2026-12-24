#version 460
// What throws a shadow, as the sun sees it: depth alone, where 1 is nearest to the sun. Each instance is a TbDraw.
layout(push_constant) uniform Push {
    mat4 from_place; // one of TbLight.maps
} push;

layout(location = 0) in vec3 position;
layout(location = 3) in mat4 transform; // locations 3 to 6

void main() {
    gl_Position = push.from_place * (transform * vec4(position, 1.0));
    // What is nearer to the sun than the map reaches still throws its shadow into it.
    gl_Position.z = clamp(gl_Position.z, 0.0, 1.0);
}
