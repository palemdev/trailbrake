#version 460
// What throws a shadow, as the sun sees it: depth alone, where 1 is nearest to the sun. Each instance is a TbDraw.
layout(push_constant) uniform Push {
    mat4 from_place; // one of TbLight.maps
} push;

layout(location = 0) in vec3 position;
layout(location = 3) in mat4 transform; // locations 3 to 6

void main() {
    gl_Position = push.from_place * (transform * vec4(position, 1.0));
    // What is nearer to the sun than the map reaches still throws its shadow into it. What is further away is left out. If its
    // corners were moved up to the map instead, a wide piece of level ground would tilt towards the sun and shade all above it.
    gl_Position.z = min(gl_Position.z, 1.0);
}
