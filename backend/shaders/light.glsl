// How things look: the sky's light and the sun's on a surface, and what a screen makes of it.
//
// Light is linear RGB. A white surface that faces a sun of brightness 1 and nothing else has a colour of 1.
#ifndef LIGHT_GLSL
#define LIGHT_GLSL

#include "../include/tb_material.h"

layout(set = 1, binding = 0) uniform Frame {
    vec4 sun;         // xyz: towards it, unit length; w: the haze's density
    vec4 sunlight;    // on a surface that faces it; w: how high the trees at the horizon stand, as a sine
    vec4 horizon;     // the sky's colours, and the haze's
    vec4 middle;
    vec4 zenith;
    vec4 glow;        // around the sun
    vec4 from_above;  // what a surface that looks up gets from the whole sky, and below, one that looks down
    vec4 from_below;
    vec4 trees;
    vec4 eye;         // xyz: the camera's place in the world, for the grain
    mat4 maps[4];     // from a place to each shadow map. The last is the cabin's, and counts first
    mat4 cars[4];     // from a place to each car's axes, from the middle of its underside
    vec4 car_sizes[4]; // half its length, half its width, how much of the sky it hides. One that hides none ends the list
    vec4 texels;      // the size of a texel of each map in m
    vec4 detail;      // samples in a row for a shadow's edge; 1 if there is grain; bit i says whether map i is there
} frame;
layout(set = 1, binding = 1) uniform sampler2DArrayShadow shadow_maps;

float square(float x) {
    return x * x;
}

// ---- The sky ---------------------------------------------------------------------------------

// Without the sun itself. `direction` has length 1.
vec3 sky(vec3 direction) {
    float up = max(direction.z, 0.0);
    vec3 colour = mix(frame.horizon.rgb, frame.middle.rgb, 1.0 - exp(-7.0 * up));
    colour = mix(colour, frame.zenith.rgb, smoothstep(0.05, 1.0, up));
    float near = max(dot(direction, frame.sun.xyz), 0.0);
    return colour + frame.glow.rgb * (0.22 * square(square(near)) + 0.9 * pow(near, 40.0));
}

float chance(ivec2 cell) {
    uint n = uint(cell.x) * 1597334677u ^ uint(cell.y) * 3812015801u;
    n = (n ^ n >> 16) * 2654435769u;
    return float(n >> 8) / 16777216.0;
}

// Smooth hills and dales from 0 to 1, with `octaves` of ever smaller ones on them.
float billows(vec2 at, int octaves) {
    float sum = 0.0, share = 0.5;
    for (int i = 0; i < octaves; i++) {
        vec2 corner = floor(at), t = at - corner;
        t = t * t * (3.0 - 2.0 * t);
        ivec2 cell = ivec2(corner);
        float low = mix(chance(cell), chance(cell + ivec2(1, 0)), t.x);
        float high = mix(chance(cell + ivec2(0, 1)), chance(cell + ivec2(1, 1)), t.x);
        sum += share * mix(low, high, t.y);
        share *= 0.5;
        at = mat2(1.6, 1.2, -1.2, 1.6) * at;
    }
    return sum;
}

// The sky's colour in a direction, with the clouds before it. They are one thin layer, lit by the sun, so there are none
// without a sun. More octaves show finer wisps.
vec3 clouded(vec3 colour, vec3 direction, int octaves) {
    float share = smoothstep(0.015, 0.14, direction.z) * min(frame.sunlight.g, 1.0);
    if (share <= 0.0) {
        return colour;
    }
    vec2 at = direction.xy / (direction.z + 0.16) * 1.6 + 40.0;
    float thick = smoothstep(0.49, 0.78, billows(at, octaves));
    if (thick <= 0.0) {
        return colour;
    }
    // Where there is more cloud towards the sun, less light gets through.
    float lit = clamp(1.3 - 1.2 * billows(at + 0.12 * frame.sun.xy, 3), 0.0, 1.0);
    vec3 cloud = mix(0.25, 0.58, lit) * frame.sunlight.rgb + frame.from_above.rgb;
    return mix(colour, cloud, 0.9 * thick * share);
}

// The disc of the sun, a little larger than the real one, with a bright rim.
vec3 sun_disc(vec3 direction) {
    float away = length(cross(direction, frame.sun.xyz));
    float share = dot(direction, frame.sun.xyz) < 0.0 ? 0.0
        : max(1.0 - smoothstep(0.0075, 0.0110, away), 0.16 * square(max(1.0 - away / 0.055, 0.0)));
    return share * frame.sunlight.rgb * 4.0;
}

// What haze looks like in this direction: the sky's edge behind it.
vec3 hazy(vec3 direction) {
    return sky(vec3(direction.xy, 0.0));
}

// What a dull surface with this normal gets from everywhere but the sun.
vec3 around(vec3 normal) {
    return mix(frame.from_below.rgb, frame.from_above.rgb, 0.5 + 0.5 * normal.z);
}

// What a surface sees in a direction, blurred by how rough it is, 0 to 1. Only smooth ones show clouds. Trees
// stand all round the horizon.
vec3 reflected(vec3 direction, float rough) {
    float blur = 0.015 + 0.6 * rough;
    vec3 above = sky(normalize(vec3(direction.xy, max(direction.z, 0.0) + 0.5 * rough + 1e-4)));
    if (rough < 0.2) {
        above = clouded(above, normalize(vec3(direction.xy, max(direction.z, 1e-4))), 3);
    }
    vec3 below = mix(frame.from_below.rgb, frame.trees.rgb, smoothstep(-blur, blur, direction.z));
    vec3 seen = mix(below, above, smoothstep(-blur, blur, direction.z - frame.sunlight.w));
    return mix(seen, around(direction), square(rough));
}

// ---- Materials -------------------------------------------------------------------------------

struct Look {
    float rough;
    float metal;  // 1: its colour is that of its reflections
    float shine;  // of what a surface that isn't metal reflects, how much is left
    float coat;   // 1: a clear, smooth layer on top
};

const Look LOOKS[TB_MATERIAL_COUNT] = Look[](
    Look(1.00, 0.0, 0.0, 0.0),  // plain
    Look(1.00, 0.0, 0.0, 0.0),  // glow
    Look(0.50, 0.0, 0.0, 1.0),  // paint, whose coat does the shining
    Look(0.48, 0.0, 1.0, 0.0),  // plastic
    Look(0.75, 0.0, 0.7, 0.0),  // rubber
    Look(0.32, 1.0, 1.0, 0.0),  // metal
    Look(0.05, 0.0, 1.0, 0.0),  // glass
    Look(0.85, 0.0, 0.5, 0.0),  // asphalt
    Look(0.60, 0.0, 0.9, 0.0),  // line
    Look(0.50, 0.0, 1.0, 0.0),  // kerb
    Look(0.88, 0.0, 0.7, 0.0),  // concrete
    Look(0.95, 0.0, 0.4, 0.0),  // gravel
    Look(0.90, 0.0, 0.25, 0.0), // grass
    Look(0.80, 0.0, 0.35, 0.0), // leaves
    Look(0.45, 0.0, 1.0, 0.0),  // steel
    Look(1.00, 0.0, 0.0, 0.0)   // sky
);
const float COAT_ROUGH = 0.09;

// ---- Shadows ---------------------------------------------------------------------------------
//
// A place is relative to the camera, in m.

// How much of the sun gets to a place, by one map: the mean of `row` times `row` smooth samples.
float sunny_by(int map, vec3 at, int row) {
    vec2 middle = at.xy * 0.5 + 0.5;
    float texel = 1.0 / float(textureSize(shadow_maps, 0).x);
    vec2 first = middle - 0.5 * float(row - 1) * texel;
    float sum = 0.0;
    for (int i = 0; i < row * row; i++) {
        sum += texture(shadow_maps, vec4(first + vec2(i % row, i / row) * texel, map, at.z));
    }
    return sum / float(row * row);
}

const int CABIN = 3;

// The smallest map that has the place counts. Near its edge, the next one takes over bit by bit. `facing` is the cosine
// between the normal and the sun.
float sunny(vec3 place, vec3 normal, float facing) {
    if (facing <= 0.0) {
        return 0.0;
    }
    // A texel covers more of a surface the more this one leans away, so go out of it by that much, or it would be in its
    // own shadow.
    vec3 out_of_it = normal * (0.5 + 2.0 * sqrt(max(1.0 - facing * facing, 0.0)));
    float sum = 0.0, rest = 1.0;
    for (int i = 0; i < 4; i++) {
        int map = (i + CABIN) % 4;
        if ((int(frame.detail.z) >> map & 1) == 0) {
            continue;
        }
        vec3 at = (frame.maps[map] * vec4(place + out_of_it * frame.texels[map], 1.0)).xyz;
        float inside = clamp((0.98 - max(abs(at.x), abs(at.y))) * 8.0, 0.0, 1.0);
        if (inside > 0.0) {
            // The driver sees the cabin's from so near that its edges are smooth at every quality.
            int row = map == CABIN ? max(int(frame.detail.x), 3) : int(frame.detail.x);
            sum += rest * inside * sunny_by(map, at, row);
            rest *= 1.0 - inside;
        }
        if (rest <= 0.0) {
            break;
        }
    }
    return sum + rest;
}

// How much of the sky a place still sees past the cars above it: a car's underside is a rectangle.
float beside_cars(vec3 place, vec3 normal) {
    float open = 1.0;
    for (int car = 0; car < 4 && frame.car_sizes[car].z > 0.0; car++) {
        vec3 at = (frame.cars[car] * vec4(place, 1.0)).xyz, size = frame.car_sizes[car].xyz;
        if (at.z >= 0.0) {
            continue;
        }
        vec2 low = at.xy - size.xy, high = at.xy + size.xy;
        vec2 hidden = 0.5 * (high / sqrt(high * high + at.z * at.z) - low / sqrt(low * low + at.z * at.z));
        float up = max((mat3(frame.cars[car]) * normal).z, 0.0);
        open *= 1.0 - min(size.z, 1.0) * hidden.x * hidden.y * up;
    }
    return open;
}

// ---- Light on a surface ----------------------------------------------------------------------

struct Surface {
    vec3 normal;  // of length 1
    vec3 view;    // towards the camera, of length 1
    vec3 colour;
    float open;   // how much of the sky it sees
    float sunny;  // how much of the sun it sees
    Look look;
    float curve;  // how much the normal turns within a pixel, squared
};

// The sun's highlight by GGX, for a part `f0` of the light that is reflected straight back.
vec3 highlight(Surface s, vec3 f0, float rough, float to_sun, float to_view) {
    // A normal that turns within the pixel makes it wider, or it would flicker.
    float a2 = min(square(square(rough)) + min(2.0 * s.curve, 0.18), 1.0);
    vec3 middle = normalize(frame.sun.xyz + s.view);
    float d = square(max(dot(s.normal, middle), 0.0)) * (a2 - 1.0) + 1.0;
    float hidden = to_sun * sqrt(square(to_view) * (1.0 - a2) + a2) + to_view * sqrt(square(to_sun) * (1.0 - a2) + a2);
    vec3 fresnel = f0 + (max(s.look.shine, s.look.metal) - f0) * pow(1.0 - max(dot(s.view, middle), 0.0), 5.0);
    return fresnel * (a2 / max(d * d, 1e-7)) * (0.5 / max(hidden, 1e-4)) * to_sun;
}

vec3 lit(Surface s) {
    float to_sun = max(dot(s.normal, frame.sun.xyz), 0.0);
    float to_view = max(abs(dot(s.normal, s.view)), 1e-3);
    float edge = pow(1.0 - to_view, 5.0);
    vec3 sunlight = frame.sunlight.rgb * s.sunny;
    vec3 mirrored = reflect(-s.view, s.normal);

    vec3 f0 = mix(vec3(0.04 * s.look.shine), s.colour, s.look.metal);
    vec3 dull = s.colour * (1.0 - s.look.metal);
    vec3 result = dull * (sunlight * to_sun + around(s.normal) * s.open);
    vec3 seen = f0 + (max(vec3(1.0 - s.look.rough) * s.look.shine, f0) - f0) * edge;
    result += sunlight * highlight(s, f0, s.look.rough, to_sun, to_view) + seen * reflected(mirrored, s.look.rough) * s.open;
    if (s.look.coat > 0.0) {
        float through = 0.04 + 0.96 * edge;
        result = result * (1.0 - through) + sunlight * highlight(s, vec3(0.04), COAT_ROUGH, to_sun, to_view)
            + through * reflected(mirrored, COAT_ROUGH) * s.open;
    }
    return result;
}

// A thin pane. Its alpha says how much of what is behind it is gone, and its colour is what comes instead: the sky and the
// sun, mirrored by both of its sides, and a little of its own colour.
vec4 glass(vec3 normal, vec3 view, vec3 colour, float open, float sunny, float curve) {
    const float OWN = 0.08;
    float to_view = max(abs(dot(normal, view)), 1e-3);
    float edge = pow(1.0 - to_view, 5.0);
    float once = 0.04 + 0.96 * edge;
    float mirrored = 2.0 * once / (1.0 + once);
    float to_sun = max(dot(normal, frame.sun.xyz), 0.0);
    vec3 sunlight = frame.sunlight.rgb * sunny;
    Surface s = Surface(normal, view, colour, open, sunny, LOOKS[TB_MATERIAL_GLASS], curve);
    vec3 own = colour * (sunlight * to_sun + around(normal) * open);
    vec3 light = own * OWN * (1.0 - mirrored) + mirrored * reflected(reflect(-view, normal), s.look.rough) * open
        + sunlight * highlight(s, vec3(0.04), s.look.rough, to_sun, to_view);
    return vec4(light, 1.0 - (1.0 - mirrored) * (1.0 - OWN));
}

// ---- Grain -----------------------------------------------------------------------------------

// The camera's place comes back to 0 after so many m, so that a float is fine enough. Cells are a part of it.
const float GRAIN_WORLD = 256.0;

// From -0.5 to 0.5, smooth over cells of `size` m, a power of 2. `pixel` is how much of the ground a pixel covers. It
// fades before its cells are as small as that.
float grain(vec2 at, float size, float pixel) {
    float strength = 1.0 - smoothstep(0.3, 0.8, pixel / size);
    if (strength <= 0.0) {
        return 0.0;
    }
    vec2 cell = at / size, corner = floor(cell), t = cell - corner;
    t = t * t * (3.0 - 2.0 * t);
    ivec2 i = ivec2(corner), wrap = ivec2(int(GRAIN_WORLD / size) - 1);
    float low = mix(chance(i & wrap), chance(i + ivec2(1, 0) & wrap), t.x);
    float high = mix(chance(i + ivec2(0, 1) & wrap), chance(i + ivec2(1, 1) & wrap), t.x);
    return strength * (mix(low, high, t.y) - 0.5);
}

// Multiplies a material's colour. `at` is the place in the world.
float speckle(uint material, vec3 at, float pixel) {
    if (frame.detail.y == 0.0) {
        return 1.0;
    }
    switch (material) {
        case TB_MATERIAL_ASPHALT:
            return 1.0 + 0.30 * grain(at.xy, 1.0 / 64.0, pixel) + 0.14 * grain(at.xy, 1.0 / 8.0, pixel) + 0.10 * grain(at.xy, 2.0, pixel);
        case TB_MATERIAL_GRAVEL:
            return 1.0 + 0.75 * grain(at.xy, 1.0 / 32.0, pixel) + 0.25 * grain(at.xy, 1.0 / 4.0, pixel) + 0.12 * grain(at.xy, 2.0, pixel);
        case TB_MATERIAL_GRASS:
            return 1.0 + 0.60 * grain(at.xy, 1.0 / 32.0, pixel) + 0.35 * grain(at.xy, 1.0 / 4.0, pixel) + 0.22 * grain(at.xy, 2.0, pixel);
        case TB_MATERIAL_CONCRETE:
            return 1.0 + 0.10 * grain(at.xy + at.z, 1.0 / 32.0, pixel) + 0.08 * grain(at.xy + at.z, 1.0, pixel);
        default:
            return 1.0;
    }
}

// ---- The screen ------------------------------------------------------------------------------

// Leaves everything below KNEE as it is. What is brighter comes ever closer to 1, and pales a little on the way, so that
// it keeps its hue instead of being cut off part by part.
const float KNEE = 0.72;

vec3 display(vec3 light) {
    light = max(light, vec3(0.0));
    float peak = max(light.r, max(light.g, light.b));
    if (!(peak > KNEE)) {
        return light;
    }
    float room = 1.0 - KNEE;
    float shown = 1.0 - room * room / (peak - KNEE + room);
    float pale = 1.0 - 1.0 / (0.15 * (peak - shown) + 1.0);
    return mix(light * (shown / peak), vec3(shown), pale);
}

// Half a step of the screen's 8 bits up or down, in a fixed pattern, so that the sky shows no steps.
vec3 dithered(vec3 colour, vec2 pixel) {
    float noise = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715)))) - 0.5;
    // One step is that much light, since the screen's numbers are about its square root.
    return max(colour + noise * 2.0 * sqrt(colour) / 255.0, vec3(0.0));
}

#endif
