// What the last passes of the quality "photo" share: photo_*.frag. gfx_photo.c runs them.
layout(set = 0, binding = 0) uniform sampler2D before;   // what the last pass made
layout(set = 1, binding = 0) uniform sampler2DMS world;  // light in its whole range; alpha: how much of it comes from the sky
layout(set = 1, binding = 1) uniform sampler2DMS depths; // near / how far, along the view's axis
layout(set = 1, binding = 2) uniform sampler2D shade;    // half as large: how open a corner is, and how far away
layout(set = 1, binding = 3) uniform sampler2D glow;     // half as large, soft

layout(push_constant) uniform Push {
    vec4 lens; // xy: half of what the camera sees at 1 m, to the right and down; z: its near plane in m; w: 1 if there is shade
    vec4 step; // xy: 1 / the size of `before`; z: how much glow; w: 1 for the photograph's tones, 0 for those of the other qualities
} push;

layout(location = 0) in vec2 uv;
layout(location = 1) in vec4 unused;

// How far away what a pixel shows is, in m along the view's axis. The sky is very far.
float far_at(ivec2 pixel) {
    return push.lens.z / max(texelFetch(depths, clamp(pixel, ivec2(0), textureSize(depths) - 1), 0).r, 1e-6);
}
