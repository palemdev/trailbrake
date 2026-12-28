#version 460
// A rectangle that stands in the world, for quad.frag.
layout(push_constant) uniform Push {
    mat4 from_pane; // whose corners are (0, 0) and (1, 1)
} push;

layout(location = 0) out vec2 uv;
layout(location = 1) out vec4 colour;

void main() {
    uv = vec2(gl_VertexIndex & 1, gl_VertexIndex >> 1);
    colour = vec4(1.0);
    gl_Position = push.from_pane * vec4(uv, 0.0, 1.0);
}
