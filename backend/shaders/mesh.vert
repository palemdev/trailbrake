#version 460
// Lit triangles, and shadows. Each instance is a TbDraw.
layout(push_constant) uniform Push {
    mat4 view_projection;
    vec4 sun;  // xyz: towards the sun, unit length; w: ambient
    vec4 haze; // rgb: its colour; a: its density
} push;

const uint DRAW_CLEAR = 2; // TB_DRAW_CLEAR

layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec3 colour;
layout(location = 3) in mat4 transform; // locations 3 to 6
layout(location = 7) in vec4 tint;
layout(location = 8) in uint flags;
layout(location = 9) in uvec4 surface; // the material, and how much of the sky it sees, 0 to 255

layout(location = 0) out vec3 world_normal;
layout(location = 1) out vec4 out_colour;
layout(location = 2) out vec3 place; // from the camera, in m
layout(location = 3) flat out float haze_density;
invariant gl_Position; // the two passes of a shadow have to cover the same samples

void main() {
    vec4 world = transform * vec4(position, 1.0);
    gl_Position = push.view_projection * world;
    // The cofactor matrix is the inverse transpose times the determinant. It keeps normals right under
    // a scale that differs by axis, and it exists for a flat transform too.
    vec3 x = transform[0].xyz, y = transform[1].xyz, z = transform[2].xyz;
    mat3 cofactor = mat3(cross(y, z), cross(z, x), cross(x, y));
    world_normal = cofactor * normal * (dot(x, cofactor[0]) < 0.0 ? -1.0 : 1.0);
    out_colour = vec4(colour, float(surface.y) / 255.0) * tint;
    place = world.xyz;
    haze_density = (flags & DRAW_CLEAR) != 0 ? 0.0 : push.haze.a;
}
