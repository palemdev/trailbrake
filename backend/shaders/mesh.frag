#version 460
layout(push_constant) uniform Push {
    mat4 view_projection;
    vec4 sun;
    vec4 haze;
} push;

layout(location = 0) in vec3 world_normal;
layout(location = 1) in vec4 colour;
layout(location = 2) in vec3 place;
layout(location = 3) flat in float haze_density;
layout(location = 0) out vec4 out_colour;

// Until see-through things are drawn in an order of their own, a pattern of holes makes them, by the alpha.
const float HOLES[16] = float[](0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5);

void main() {
    ivec2 at = ivec2(gl_FragCoord.xy) & 3;
    if (colour.a < 1.0 && colour.a * 16.0 < HOLES[at.y * 4 + at.x] + 0.5) {
        discard;
    }
    float size = length(world_normal);
    float sun = size > 0.0 ? max(dot(world_normal / size, push.sun.xyz), 0.0) : 0.0;
    vec3 lit = colour.rgb * mix(sun, 1.0, push.sun.w);
    out_colour = vec4(mix(push.haze.rgb, lit, exp(-length(place) * haze_density)), 1.0);
}
