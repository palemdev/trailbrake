#version 460
// HUD rectangles as triangle strips of four vertices. Each instance is a TbQuad.
layout(push_constant) uniform Push {
    vec2 clip_per_pixel;
    vec2 origin; // of the quads' pixels, in the image's
} push;

layout(location = 0) in vec4 rect; // x, y, w, h in pixels from the origin
layout(location = 1) in vec4 uv;   // u0, v0, u1, v1
layout(location = 2) in vec4 colour;
layout(location = 0) out vec2 out_uv;
layout(location = 1) out vec4 out_colour;

void main() {
    vec2 corner = vec2(gl_VertexIndex & 1, gl_VertexIndex >> 1);
    gl_Position = vec4((rect.xy + corner * rect.zw + push.origin) * push.clip_per_pixel - 1.0, 0.0, 1.0);
    out_uv = mix(uv.xy, uv.zw, corner);
    out_colour = colour;
}
