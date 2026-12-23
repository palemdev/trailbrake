#version 460
// Lit triangles. Each instance is a TbDraw.
layout(push_constant) uniform Push {
    mat4 view_projection;
    vec4 sun; // xyz: towards the sun, unit length; w: ambient
} push;

layout(location = 0) in vec3 position;
layout(location = 1) in vec3 normal;
layout(location = 2) in vec4 colour;
layout(location = 3) in mat4 transform; // locations 3 to 6
layout(location = 7) in vec4 tint;

layout(location = 0) out vec3 world_normal;
layout(location = 1) out vec3 out_colour;

void main() {
    gl_Position = push.view_projection * (transform * vec4(position, 1.0));
    // The cofactor matrix is the inverse transpose times the determinant. It keeps normals right under
    // a scale that differs by axis, and it exists for a flat transform too.
    vec3 x = transform[0].xyz, y = transform[1].xyz, z = transform[2].xyz;
    mat3 cofactor = mat3(cross(y, z), cross(z, x), cross(x, y));
    world_normal = cofactor * normal * (dot(x, cofactor[0]) < 0.0 ? -1.0 : 1.0);
    out_colour = colour.rgb * tint.rgb;
}
