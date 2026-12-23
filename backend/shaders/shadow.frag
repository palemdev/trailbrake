#version 460
// Shadows take light from what is behind them, however many triangles lie on each other. That takes two passes with
// the same triangles, and the picture's alpha, which is 1 everywhere before:
//   1. The least light that any of them lets through goes into alpha, and into nothing else.
//   2. The first one at a pixel multiplies the colour by alpha and sets alpha to 1 again, so that the others change nothing.
layout(constant_id = 0) const bool second = false;

layout(location = 1) in vec4 colour;
layout(location = 2) in vec3 place;
layout(location = 3) flat in float haze_density;
layout(location = 0) out vec4 out_colour;

void main() {
    // Haze in front of a shadow has its light still.
    float strength = clamp(colour.a, 0.0, 1.0) * exp(-length(place) * haze_density);
    out_colour = vec4(second ? 1.0 : 1.0 - strength);
}
