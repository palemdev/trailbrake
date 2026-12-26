#version 460
#extension GL_GOOGLE_include_directive : require
#include "light.glsl"

layout(location = 0) in vec3 world_normal;
layout(location = 1) in vec4 colour;
layout(location = 2) in vec3 place;
layout(location = 3) flat in uint material;
layout(location = 4) flat in float solid;
layout(location = 0) out vec4 out_colour;

layout(constant_id = 0) const int KIND = 0; // 0 is solid, 1 a ghost, 2 glass

void main() {
    float far = length(place);
    vec3 direction = place / max(far, 1e-6);
    // These compare neighbouring pixels, so they come before anything that differs from one to the next.
    float size = length(world_normal);
    vec3 normal = size > 0.0 ? world_normal / size : -direction;
    vec3 across = dFdx(normal), down = dFdy(normal);
    vec3 to_right = dFdx(place), to_below = dFdy(place);
    float pixel = max(length(to_right), length(to_below));
    // Seen from behind, a thin surface looks to this side. Which side that is, the triangle itself tells.
    vec3 facing = cross(to_right, to_below);
    if (dot(facing, normal) * dot(facing, direction) > 0.0) {
        normal = -normal;
    }

    if (KIND == 2) {
        vec4 seen = glass(normal, -direction, colour.rgb, clamp(colour.a, 0.0, 1.0), sunny(place, normal, dot(normal, frame.sun.xyz)),
                          dot(across, across) + dot(down, down));
        float clear = exp(-far * frame.sun.w);
        out_colour = vec4(display(mix(hazy(direction) * seen.a, seen.rgb, clear)), seen.a);
        return;
    }
    vec3 light;
    if (material == TB_MATERIAL_SKY) {
        light = clouded(sky(direction), direction, 5) + sun_disc(direction);
    } else if (material == TB_MATERIAL_GLOW) {
        light = colour.rgb;
    } else {
        // An unknown number looks like the last material.
        uint kind = min(material, uint(TB_MATERIAL_COUNT - 1));
        vec3 speckled = colour.rgb * speckle(kind, place + frame.eye.xyz, pixel);
        float open = clamp(colour.a, 0.0, 1.0) * beside_cars(place, normal);
        float sun = sunny(place, normal, dot(normal, frame.sun.xyz));
        light = lit(Surface(normal, -direction, speckled, open, sun, LOOKS[kind], dot(across, across) + dot(down, down)));
        light = mix(hazy(direction), light, exp(-far * frame.sun.w));
    }
    float share = KIND == 1 ? clamp(solid, 0.0, 1.0) : 1.0;
    out_colour = vec4(dithered(display(light), gl_FragCoord.xy) * share, share);
}
