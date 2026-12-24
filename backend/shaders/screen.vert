#version 460
// One triangle that covers the whole image, for quad.frag.
layout(location = 0) out vec2 uv;
layout(location = 1) out vec4 colour;

void main() {
    uv = vec2(gl_VertexIndex & 1, gl_VertexIndex >> 1) * 2.0;
    colour = vec4(1.0);
    gl_Position = vec4(uv * 2.0 - 1.0, 0.0, 1.0);
}
