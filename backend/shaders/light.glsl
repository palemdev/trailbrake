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
    // Samples in a row for a shadow's edge; 1 if there is grain; bit i says whether map i is there; and images of kind i.
    vec4 detail;
    vec4 viewer;      // xyz: the place of the eye that sees all this, from the camera's. Only a headset's eyes are elsewhere
    vec4 land;        // what hills and forests at the horizon are times, since they are painted for the afternoon
    vec4 clouds;      // the sun's light on them
    vec4 wet;         // x: how wet the ground is, 0 to 1; y: how much of the land far away haze hides
    vec4 puddles[8];    // how far along the road and to the left the middle of each is, half its length and half its width
    vec4 puddle_depths[2]; // in mm. One without any ends the list
    vec4 lamps;       // how bright the headlamps of each of `cars` are
    vec4 pools;       // what the lamps beside the track give where their map is white; w: the shine of what glows in the dark
    vec4 pool_place;  // xy: the map's corner, z: 1 / its width; w: the stars
    vec4 inside;      // x: 1 if the camera is in the first car; y: 1 if the photographed sky is there; z: see `wear` in tb_backend.h
    vec4 rain;        // see `rain` in tb_backend.h
    vec4 place;       // xyz: the camera's in the world; w: `scans` of TbLight
} frame;
layout(set = 1, binding = 1) uniform sampler2DArrayShadow shadow_maps;
layout(set = 1, binding = 2) uniform sampler2DArray colours; // see tb_images_set
layout(set = 1, binding = 3) uniform sampler2DArray leanings;
layout(set = 1, binding = 4) uniform sampler2DArray sheets;
layout(set = 1, binding = 5) uniform sampler2DArray lamp_map;

// With PHOTO, all is as for the quality "photo": light keeps its range until photo_end.frag, and may come from a photograph.
#ifdef PHOTO
layout(set = 1, binding = 6) uniform sampler2DArray sky_image; // see TB_IMAGES_SKY
layout(set = 1, binding = 7) uniform sampler2DArray plants;    // more sheets, from the number PLANTS on
layout(set = 1, binding = 8) uniform sampler2DArray scans;     // the same, sharp from aside too, for walls

const uint PLANTS = 128u;
layout(constant_id = 2) const int SAMPLES = 4; // of each pixel
// How much of a surface's light comes from the sky and all round, and not from the sun: shade in corners takes only that.
float of_sky = 0.0;

bool has_photo() {
    return frame.inside.y > 0.0;
}

// The photograph, blurred as a surface of this roughness mirrors it. At 1 it is what a dull surface gets that looks that way.
// tools/photo/sky.py makes it.
vec3 photographed(vec3 direction, float rough) {
    vec3 at = direction / (abs(direction.x) + abs(direction.y) + abs(direction.z));
    vec2 on = at.z >= 0.0 ? at.xy : (1.0 - abs(at.yx)) * vec2(at.x >= 0.0 ? 1.0 : -1.0, at.y >= 0.0 ? 1.0 : -1.0);
    return textureLod(sky_image, vec3(on * 0.5 + 0.5, 0.0), rough > 0.0 ? 2.0 + 5.0 * sqrt(rough) : 0.0).rgb;
}

// Whether a sheet is solid all over: the ground's, and those for walls if the track has them.
bool is_surface(uint sheet) {
    return sheet >= PLANTS && sheet < PLANTS + (frame.place.w > 0.0 ? TB_SCAN_LAST + 1 : TB_SCAN_FIRST);
}

// The first layer of the map of the land, or 0 without one.
int map_of_land() {
    return max(int(uint(frame.place.w) & 255u) - 1, 0);
}

// Whether the alpha of a sheet says where it has panes.
bool is_glazed(uint sheet) {
    uint first = uint(frame.place.w) >> 8 & 255u, many = uint(frame.place.w) >> 16;
    return sheet >= PLANTS + first && sheet < PLANTS + first + many;
}

// The samples of a pixel that something covers so much of. Which ones it is differs from pixel to pixel, so that the steps don't
// show.
int covered(float share, vec2 pixel) {
    float grain = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715))));
    int count = int(share * float(SAMPLES) + 0.2 + 0.6 * grain), first = int(grain * 64.0) % SAMPLES;
    int mask = (1 << count) - 1 << first;
    return (mask | mask >> SAMPLES) & (1 << SAMPLES) - 1;
}
#endif

// Whether anything shines in the dark. By day the shader is made without all that, since even a branch that isn't taken costs time.
layout(constant_id = 1) const bool IS_DARK = true;

float square(float x) {
    return x * x;
}

// ---- The sky ---------------------------------------------------------------------------------

// Without the sun itself. `direction` has length 1.
vec3 sky(vec3 direction) {
#ifdef PHOTO
    if (has_photo()) {
        return photographed(direction, 0.0);
    }
#endif
    float up = max(direction.z, 0.0);
    vec3 colour = mix(frame.horizon.rgb, frame.middle.rgb, 1.0 - exp(-7.0 * up));
    colour = mix(colour, frame.zenith.rgb, smoothstep(0.05, 1.0, up));
    float near = max(dot(direction, frame.sun.xyz), 0.0);
    // Round a low sun the sky is so bright that the end of the first of these would look like an edge.
    float low = 1.0 - smoothstep(0.25, 0.6, frame.sun.z);
    float close = mix(pow(near, 40.0), 1.0 / (1.0 + 60.0 * (1.0 - near)), low);
    return colour + frame.glow.rgb * (0.22 * square(square(near)) + 0.9 * close);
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
// without its light. More octaves show finer wisps.
vec3 clouded(vec3 colour, vec3 direction, int octaves) {
#ifdef PHOTO
    if (has_photo()) {
        return colour; // it has clouds of its own
    }
#endif
    float share = smoothstep(0.015, 0.14, direction.z) * (frame.clouds.g > 0.0 ? 1.0 : 0.0);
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
    vec3 cloud = mix(0.25, 0.58, lit) * frame.clouds.rgb + frame.from_above.rgb;
    return mix(colour, cloud, 0.9 * thick * share);
}

// `pixel` is how far the directions of neighbouring pixels are apart.
vec3 stars(vec3 direction, float pixel) {
    const float CELLS = 170.0, FEW = 0.993;
    if (!IS_DARK || frame.pool_place.w <= 0.0 || direction.z <= 0.0) {
        return vec3(0.0);
    }
    vec3 at = direction * CELLS, corner = floor(at);
    ivec3 cell = ivec3(corner);
    float one = chance(cell.xy + cell.z * 911);
    if (one <= FEW) {
        return vec3(0.0);
    }
    // One that is smaller than a pixel would come and go as the camera moves, so it is larger and weaker.
    float size = 0.16, reach = clamp(pixel * CELLS, size, 0.45);
    float bright = (one - FEW) / (1.0 - FEW) * square(size / reach) * (1.0 - smoothstep(0.0, reach, length(at - corner - 0.5)));
    return frame.pool_place.w * smoothstep(0.02, 0.25, direction.z) * 1.6 * bright * vec3(0.90, 0.95, 1.0);
}

// The disc of the sun, a little larger than the real one, with a bright rim.
vec3 sun_disc(vec3 direction) {
    float away = length(cross(direction, frame.sun.xyz));
#ifdef PHOTO
    // Its rim comes from the glow that photo_end.frag puts round bright things.
    return dot(direction, frame.sun.xyz) < 0.0 ? vec3(0.0) : (1.0 - smoothstep(0.0055, 0.0075, away)) * frame.sunlight.rgb * 300.0;
#endif
    float share = dot(direction, frame.sun.xyz) < 0.0 ? 0.0
        : max(1.0 - smoothstep(0.0075, 0.0110, away), 0.16 * square(max(1.0 - away / 0.055, 0.0)));
    return share * frame.sunlight.rgb * 4.0;
}

// What haze looks like in this direction: the sky's edge behind it.
vec3 hazy(vec3 direction) {
#ifdef PHOTO
    if (has_photo()) {
        return photographed(normalize(vec3(direction.xy, 0.12)), 0.1);
    }
#endif
    return sky(vec3(direction.xy, 0.0));
}

#ifdef PHOTO
// What the sun lights across the street and on the ground throws some of that back into the shade: warm, on whatever looks away
// from the sun. The first track goes without, whose look is done.
vec3 thrown_into_shade(vec3 normal) {
    if (frame.place.w <= 0.0) {
        return vec3(0.0);
    }
    vec2 sun = frame.sun.xy / max(length(frame.sun.xy), 1e-3);
    float across = max(0.35 * length(normal.xy) - 0.65 * dot(normal.xy, sun), 0.0), below = 0.5 * max(-normal.z, 0.0);
    return frame.sunlight.rgb * vec3(0.120, 0.100, 0.078) * (across + below);
}
#endif

// What a dull surface with this normal gets from everywhere but the sun.
vec3 around(vec3 normal) {
#ifdef PHOTO
    if (has_photo()) {
        vec3 seen = photographed(normal, 1.0);
        // In the photograph there is a meadow below. Here most of it is road and concrete, whose light is grey.
        return mix(seen, dot(seen, vec3(0.30, 0.59, 0.11)) * vec3(1.02, 1.0, 0.95), 0.75 * smoothstep(0.1, 0.9, -normal.z)) + thrown_into_shade(normal);
    }
#endif
    return mix(frame.from_below.rgb, frame.from_above.rgb, 0.5 + 0.5 * normal.z);
}

// What a surface sees in a direction, blurred by how rough it is, 0 to 1. Only smooth ones show clouds. Trees
// stand all round the horizon.
vec3 reflected(vec3 direction, float rough) {
#ifdef PHOTO
    if (has_photo()) {
        vec3 seen = photographed(direction, max(rough, 0.01));
        float blur = 0.015 + 0.6 * rough;
        // Trees stand all round.
        return mix(mix(photographed(vec3(0.0, 0.0, -1.0), 1.0), 0.09 * photographed(vec3(direction.xy, 0.0), 1.0), smoothstep(-blur, blur, direction.z)), seen,
                   smoothstep(-blur, blur, direction.z - frame.sunlight.w));
    }
#endif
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

// A `switch` and not an array: MoltenVK copies a constant array for every pixel, which took half of the time of an image.
Look look_of(uint material) {
    switch (material) {
        case TB_MATERIAL_PLAIN: return Look(1.00, 0.0, 0.0, 0.0);
        case TB_MATERIAL_GLOW: return Look(1.00, 0.0, 0.0, 0.0);
        case TB_MATERIAL_PAINT: return Look(0.50, 0.0, 0.0, 1.0); // its coat does the shining
        case TB_MATERIAL_PLASTIC: return Look(0.48, 0.0, 1.0, 0.0);
        case TB_MATERIAL_RUBBER: return Look(0.75, 0.0, 0.7, 0.0);
        case TB_MATERIAL_METAL: return Look(0.32, 1.0, 1.0, 0.0);
        case TB_MATERIAL_GLASS: return Look(0.05, 0.0, 1.0, 0.0);
        case TB_MATERIAL_ASPHALT: return Look(0.85, 0.0, 0.5, 0.0);
        case TB_MATERIAL_LINE: return Look(0.60, 0.0, 0.9, 0.0);
        case TB_MATERIAL_KERB: return Look(0.50, 0.0, 1.0, 0.0);
        case TB_MATERIAL_CONCRETE: return Look(0.88, 0.0, 0.7, 0.0);
        case TB_MATERIAL_GRAVEL: return Look(0.95, 0.0, 0.4, 0.0);
        case TB_MATERIAL_GRASS: return Look(0.90, 0.0, 0.25, 0.0);
        case TB_MATERIAL_LEAVES: return Look(0.80, 0.0, 0.35, 0.0);
        case TB_MATERIAL_STEEL: return Look(0.45, 0.0, 1.0, 0.0);
        case TB_MATERIAL_DIRT: return Look(0.95, 0.0, 0.3, 0.0);
        case TB_MATERIAL_WATER: return Look(0.12, 0.0, 1.0, 0.0);
        case TB_MATERIAL_PAVING: return Look(0.86, 0.0, 0.7, 0.0);
        case TB_MATERIAL_LANTERN: return Look(1.00, 0.0, 0.0, 0.0);
        default: return Look(1.00, 0.0, 0.0, 0.0);
    }
}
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
// While the sun is lower than this, as a sine, trees aren't in the smallest maps if there is the middle one.
// game/view/src/all/shadows.rs has the same.
const float LOW_SUN = 0.4226;
const int MIDDLE_MAP = 1;

// How far a place in a map is from its edges: 0 is outside, and 1 where this map alone counts. While the sun is low, a map also
// ends towards the sun and away from it, long before its sides do.
float within(vec3 at) {
    float deep = frame.sun.z < LOW_SUN ? abs(2.0 * at.z - 1.0) : 0.0;
    return clamp((0.98 - max(max(abs(at.x), abs(at.y)), deep)) * 8.0, 0.0, 1.0);
}

// How much of the sun gets past the trees and hills to a place in the smallest map or the cabin's. One sample is enough: the texels are
// coarse, and the shadows of trees far off are soft.
float past_trees(vec3 place, vec3 out_of_it) {
    float sum = 0.0, rest = 1.0;
    for (int map = MIDDLE_MAP; map < CABIN && rest > 0.0; map++) {
        vec3 at = (frame.maps[map] * vec4(place + out_of_it * frame.texels[map], 1.0)).xyz;
        float inside = within(at);
        if (inside > 0.0) {
            sum += rest * inside * texture(shadow_maps, vec4(at.xy * 0.5 + 0.5, map, at.z));
            rest *= 1.0 - inside;
        }
    }
    return sum + rest;
}

// The smallest map that has the place counts. Near its edge, the next one takes over bit by bit. `facing` is the cosine
// between the normal and the sun. `most` is that of `row` in `sunny_by`, apart from the cabin.
float sunny(vec3 place, vec3 normal, float facing, int most) {
    if (facing <= 0.0 || frame.sunlight.g <= 0.0) {
        return 0.0;
    }
    // A texel covers more of a surface the more this one leans away, so go out of it by that much, or it would be in its
    // own shadow.
    vec3 out_of_it = normal * (0.5 + 2.0 * sqrt(max(1.0 - facing * facing, 0.0)));
    float sum = 0.0, rest = 1.0;
    bool is_low = frame.sun.z < LOW_SUN && (int(frame.detail.z) >> MIDDLE_MAP & 1) != 0;
    for (int i = 0; i < 4; i++) {
        int map = (i + CABIN) % 4;
        if ((int(frame.detail.z) >> map & 1) == 0) {
            continue;
        }
        vec3 at = (frame.maps[map] * vec4(place + out_of_it * frame.texels[map], 1.0)).xyz;
        float inside = within(at);
        if (inside > 0.0) {
            // The driver sees the cabin's from so near that its edges are smooth at every quality.
            int row = map == CABIN ? max(int(frame.detail.x), 3) : most;
            bool is_small = map == CABIN || map < MIDDLE_MAP;
            // The long shadows of a low sun take their time to draw, and this makes up for it.
            float share = sunny_by(map, at, is_low && !is_small ? min(row, 2) : row);
            if (is_low && is_small && share > 0.0) {
                share = min(share, past_trees(place, out_of_it));
            }
            sum += rest * inside * share;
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

// ---- Lamps -----------------------------------------------------------------------------------

// Of each lamp of a car: from the middle of its underside, in m.
const vec3 HEADLAMP = vec3(1.95, 0.70, 0.42);
const float FURTHEST = 240.0;
const float MOST_LIT = 0.35; // where the afternoon gives about 1

// What a car's lamps throw into a direction: a wide low beam with a flat upper edge, and a narrow one for far ahead. `aside` and
// `up` are how far it leads away from straight ahead, for each m.
float beam(float aside, float up) {
    float far = exp(-square(aside / 0.12) - square((up + 0.004) / 0.030));
    float near = exp(-square(aside / 0.62)) * (1.0 - smoothstep(-0.015, 0.03, up)) * exp(min(up, 0.0) / 0.10);
    // A little light goes everywhere.
    return far + 0.13 * near + 0.010 * exp(-square(aside / 0.7) - square(up / 0.3));
}

// What the lamps beside the track give there.
vec3 by_the_track(vec3 place) {
    if (frame.pools.g > 0.0 && (int(frame.detail.w) >> TB_IMAGES_POOLS & 1) != 0) {
        vec2 at = (place.xy - frame.pool_place.xy) * frame.pool_place.z;
        if (all(greaterThan(at, vec2(0.0))) && all(lessThan(at, vec2(1.0)))) {
            float root = textureLod(lamp_map, vec3(at, 0.0), 0.0).r;
            return frame.pools.rgb * (root * root);
        }
    }
    return vec3(0.0);
}

// What the lamps of the cars and those beside the track give a dull surface. `back` is how much more than others it throws back
// to where light comes from, as road markings do.
vec3 lamplight(vec3 place, vec3 normal, float back) {
    vec3 sum = vec3(0.0);
    if (!IS_DARK) {
        return sum;
    }
    float of_cars = 0.0;
    if (frame.lamps.x + frame.lamps.y + frame.lamps.z + frame.lamps.w > 0.0) {
        for (int car = 0; car < 4; car++) {
            if (frame.lamps[car] <= 0.0) {
                continue;
            }
            vec3 at = (frame.cars[car] * vec4(place, 1.0)).xyz;
            if (at.x < HEADLAMP.x || at.x > FURTHEST) {
                continue;
            }
            if (car > 0 && frame.inside.x > 0.0) {
                vec3 own = (frame.cars[0] * vec4(place, 1.0)).xyz;
                if (abs(own.x) < 2.3 && abs(own.y) < 1.05 && own.z > 0.0 && own.z < 1.4) {
                    continue;
                }
            }
            vec3 up = mat3(frame.cars[car]) * normal;
            float bright = 0.0;
            for (int side = -1; side <= 1; side += 2) {
                vec3 from = at - vec3(HEADLAMP.x, HEADLAMP.y * float(side), HEADLAMP.z);
                float away = dot(from, from), ahead = max(from.x, 1e-3);
                float facing = -dot(up, from) * inversesqrt(max(away, 1e-6));
                // A rough road, which the light only grazes, looks brighter from the lamps than a dull one would.
                facing = max(facing, 0.0) + 0.08 * back * smoothstep(0.0, 0.004, facing);
                bright += beam(from.y / ahead, from.z / ahead) * facing / (away + 9.0);
            }
            of_cars += bright * frame.lamps[car] * (1.0 - smoothstep(0.6 * FURTHEST, FURTHEST, at.x));
        }
        // Boards and cars face the lamps, and the road hardly does. Without a limit well below daylight, they would seem to glow
        // by themselves.
        sum += of_cars / (1.0 + of_cars / MOST_LIT) * vec3(1.0, 0.95, 0.86);
    }
    return sum + by_the_track(place) * (0.4 + 0.6 * max(normal.z, 0.0));
}

// The same for smoke, which has no surface: it gets as much from each side, and one lamp in the middle of a car will do. Many
// pieces lie behind each other, so this has to be quick.
vec3 lamplight_in_smoke(vec3 place) {
    float of_cars = 0.0;
    for (int car = 0; car < 4; car++) {
        if (frame.lamps[car] <= 0.0) {
            continue;
        }
        vec3 from = (frame.cars[car] * vec4(place, 1.0)).xyz - vec3(HEADLAMP.x, 0.0, HEADLAMP.z);
        if (from.x > 0.0 && from.x < FURTHEST) {
            float ahead = max(from.x, 1e-3);
            float reach = 1.0 - smoothstep(0.6 * FURTHEST, FURTHEST, from.x);
            of_cars += 2.0 * beam(from.y / ahead, from.z / ahead) / (dot(from, from) + 9.0) * frame.lamps[car] * reach;
        }
    }
    return of_cars / (1.0 + of_cars / MOST_LIT) * vec3(1.0, 0.95, 0.86) + 0.7 * by_the_track(place);
}

// A colour as it looks in the light of lamps, since eyes see less of it in the dark.
vec3 by_lamp(vec3 colour) {
    return mix(vec3(dot(colour, vec3(0.2126, 0.7152, 0.0722))), colour, 0.72);
}

// How much more than others a material throws back to the lamps.
float thrown_back(uint material) {
    return material == TB_MATERIAL_LINE ? 4.0 : material == TB_MATERIAL_KERB ? 2.0 : 1.0;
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
#ifdef PHOTO
    vec3 dull_sky = dull * around(s.normal) * s.open;
#endif
    vec3 seen = f0 + (max(vec3(1.0 - s.look.rough) * s.look.shine, f0) - f0) * edge;
    result += sunlight * highlight(s, f0, s.look.rough, to_sun, to_view) + seen * reflected(mirrored, s.look.rough) * s.open;
    if (s.look.coat > 0.0) {
        float through = 0.04 + 0.96 * edge;
        result = result * (1.0 - through) + sunlight * highlight(s, vec3(0.04), COAT_ROUGH, to_sun, to_view)
            + through * reflected(mirrored, COAT_ROUGH) * s.open;
    }
#ifdef PHOTO
    of_sky = clamp(dull_sky.g / max(result.g, 1e-5), 0.0, 1.0);
#endif
    return result;
}

#ifdef PHOTO
// Of the light on it. Wood and stone let none through.
float shines_through = 0.38;
#endif

// Leaves and bark, of which many lie behind each other: one sample of the shadows, and nothing is mirrored.
vec3 lit_leaf(vec3 place, vec3 normal, vec3 colour, float open) {
    float to_sun = dot(normal, frame.sun.xyz);
#ifdef PHOTO
    // Light also shines through a leaf, and takes on more of its colour there.
    vec3 front = colour * (1.0 - shines_through), behind = shines_through * colour * mix(vec3(1.0), colour / max(max(colour.r, max(colour.g, colour.b)), 1e-4), 0.5);
    // What the sky hardly reaches lies deep in the crown or the grass, and other leaves are between it and the sun too.
    vec3 from_sun = frame.sunlight.rgb * smoothstep(0.1, 1.0, open) * abs(to_sun) * sunny(place, to_sun < 0.0 ? -normal : normal, abs(to_sun), 1);
    vec3 from_sky = front * around(normal) * open + behind * around(-normal) * open;
    vec3 all = (to_sun < 0.0 ? behind : front) * from_sun + from_sky + by_lamp(colour) * lamplight(place, normal, 1.0);
    of_sky = clamp(from_sky.g / max(all.g, 1e-5), 0.0, 1.0);
    return all;
#endif
    return colour * (frame.sunlight.rgb * (max(to_sun, 0.0) * sunny(place, normal, to_sun, 1)) + around(normal) * open) + by_lamp(colour) * lamplight(place, normal, 1.0);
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
    Surface s = Surface(normal, view, colour, open, sunny, look_of(TB_MATERIAL_GLASS), curve);
    vec3 own = colour * (sunlight * to_sun + around(normal) * open);
    vec3 light = own * OWN * (1.0 - mirrored) + mirrored * reflected(reflect(-view, normal), s.look.rough) * open
        + sunlight * highlight(s, vec3(0.04), s.look.rough, to_sun, to_view);
    return vec4(light, 1.0 - (1.0 - mirrored) * (1.0 - OWN));
}

// ---- Wire ------------------------------------------------------------------------------------

// How much of a pixel lies on lines of this thickness, one for each whole number. `pixel` is how much of `at` it covers.
float lines(float at, float thick, float pixel) {
    float reach = max(pixel, 1e-4), low = at - 0.5 * reach, high = at + 0.5 * reach;
    float up_to = floor(high) * thick + min(fract(high), thick);
    return clamp((up_to - floor(low) * thick - min(fract(low), thick)) / reach, 0.0, 1.0);
}

// How much of a pixel the wires of a fence hide. `at` is in m. `facing` is how squarely one looks at it, as a cosine: from
// aside, the wires are as thick as before, and what is between them is narrower.
float net(vec2 at, vec2 pixel, float facing) {
    const float MESH = 0.055, WIRE = 0.0035, CABLES = 0.5, CABLE = 0.016;
    float thicker = 1.0 / max(facing, 0.2);
    vec2 across = vec2(at.x + at.y, at.x - at.y) / (MESH * 1.41421);
    float of_pixel = (pixel.x + pixel.y) / (MESH * 1.41421);
    float thick = min(WIRE * mix(1.0, thicker, 0.7) / MESH, 1.0);
    float open = (1.0 - lines(across.x, thick, of_pixel)) * (1.0 - lines(across.y, thick, of_pixel));
    return 1.0 - open * (1.0 - lines(at.y / CABLES, CABLE / CABLES, pixel.y / CABLES));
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
        case TB_MATERIAL_DIRT:
            return 1.0 + 0.75 * grain(at.xy, 1.0 / 32.0, pixel) + 0.25 * grain(at.xy, 1.0 / 4.0, pixel) + 0.12 * grain(at.xy, 2.0, pixel);
        case TB_MATERIAL_GRASS:
            return 1.0 + 0.60 * grain(at.xy, 1.0 / 32.0, pixel) + 0.35 * grain(at.xy, 1.0 / 4.0, pixel) + 0.22 * grain(at.xy, 2.0, pixel);
        case TB_MATERIAL_CONCRETE:
        case TB_MATERIAL_PAVING:
            return 1.0 + 0.10 * grain(at.xy + at.z, 1.0 / 32.0, pixel) + 0.08 * grain(at.xy + at.z, 1.0, pixel);
        default:
            return 1.0;
    }
}

// ---- Images ----------------------------------------------------------------------------------

// What an image has where it leaves a surface's own colour as it is.
const float AS_IT_IS = 0.2;

struct Weave {
    int layer;  // TB_LAYER_*, or -1
    float size; // how many m an image covers, a power of 2, so that it fits into GRAIN_WORLD
    float show; // how much of its colours counts, so that paint stays clear
    float bump; // the same of its slopes
};

Weave weave_of(uint material) { // see look_of
    switch (material) {
        case TB_MATERIAL_ASPHALT: return Weave(TB_LAYER_ASPHALT, 2.0, 1.0, 0.8);
        case TB_MATERIAL_LINE: return Weave(TB_LAYER_ASPHALT, 2.0, 0.4, 0.5); // the stones below it
        case TB_MATERIAL_KERB: return Weave(TB_LAYER_CONCRETE, 4.0, 0.6, 0.3);
        case TB_MATERIAL_CONCRETE: return Weave(TB_LAYER_CONCRETE, 4.0, 1.0, 1.0);
        case TB_MATERIAL_PAVING: return Weave(TB_LAYER_CONCRETE, 4.0, 0.7, 0.6);
        case TB_MATERIAL_GRAVEL: return Weave(TB_LAYER_GRAVEL, 2.0, 1.0, 1.0);
        case TB_MATERIAL_GRASS: return Weave(TB_LAYER_GRASS, 2.0, 1.0, 1.0);
        case TB_MATERIAL_DIRT: return Weave(TB_LAYER_DIRT, 2.0, 1.0, 1.0);
        default: return Weave(-1, 1.0, 0.0, 0.0);
    }
}

// Puts the material's image onto a surface, along the world's axes: straight from above, or from the side onto what
// stands. `at` is the place in the world, and the next two its change from pixel to pixel. False if there is no image.
bool woven(uint material, vec3 at, vec3 to_right, vec3 to_below, inout vec3 colour, inout vec3 normal, inout float rough) {
    Weave weave = weave_of(material);
    if ((int(frame.detail.w) >> TB_IMAGES_COLOUR & 1) == 0 || weave.layer < 0 || weave.layer >= textureSize(colours, 0).z) {
        return false;
    }
    vec3 size = abs(normal);
    int x = size.z < 0.5 && size.x > size.y ? 1 : 0, y = size.z < 0.5 ? 2 : 1;
    vec2 on = vec2(at[x], at[y]) / weave.size;
    vec2 right = vec2(to_right[x], to_right[y]) / weave.size, below = vec2(to_below[x], to_below[y]) / weave.size;
    vec4 near = textureGrad(colours, vec3(on, weave.layer), right, below);
    // The same image eight times as large lies over it, or one would see it repeat. It is blurred, so that no stone is
    // eight times as large.
    float blur = log2(max(float(textureSize(colours, 0).x) / 8.0 * max(length(right), length(below)), 1e-6));
    vec3 wide = textureLod(colours, vec3(on.yx / 8.0, weave.layer), max(blur, 4.0)).rgb;
    colour *= mix(vec3(1.0), near.rgb / AS_IT_IS * mix(vec3(1.0), wide / AS_IT_IS, 0.75), weave.show);
    // Some scans are far smoother than what they show, as if it were wet.
    rough = max(near.a, rough - 0.1);
    if ((int(frame.detail.w) >> TB_IMAGES_NORMAL & 1) != 0 && weave.layer < textureSize(leanings, 0).z) {
        vec2 lean = (textureGrad(leanings, vec3(on, weave.layer), right, below).rg * 255.0 - 128.0) / 127.0 * weave.bump;
        normal[x] += lean.x;
        normal[y] += lean.y;
        normal = normalize(normal);
    }
    return true;
}

// ---- Water -----------------------------------------------------------------------------------

// The slopes of smooth hills and dales, a cell of which is 1 wide.
vec2 slopes(vec2 at) {
    vec2 corner = floor(at), t = at - corner;
    vec2 soft = t * t * (3.0 - 2.0 * t), steep = 6.0 * t * (1.0 - t);
    ivec2 i = ivec2(corner);
    float a = chance(i), b = chance(i + ivec2(1, 0)), c = chance(i + ivec2(0, 1)), d = chance(i + ivec2(1, 1));
    return vec2(steep.x * mix(b - a, d - c, soft.y), steep.y * mix(c - a, d - b, soft.x));
}

// Level water with small waves. `at` is the place in the world, `colour` that of deep water, and `right` and `below` how
// far apart the places of neighbouring pixels are. From far away, the waves of a pixel blur what is mirrored.
vec3 water(vec3 at, vec3 direction, vec3 colour, vec3 right, vec3 below) {
    float pixel = max(length(right), length(below));
    vec2 lean = vec2(0.0);
    float lost = 0.0;
    float size = 9.0, steep = 0.045;
    mat2 turn = mat2(0.86, 0.51, -0.51, 0.86);
    vec2 on = at.xy;
    for (int i = 0; i < 4; i++) {
        float seen = 1.0 - smoothstep(0.25, 0.9, pixel / size);
        if (seen > 0.0) {
            // Longer across the wind than along it.
            vec2 slope = slopes(on / size * vec2(1.0, 0.55));
            for (int j = 0; j < i; j++) {
                slope = slope * turn; // back to the world's axes
            }
            lean += seen * steep * slope;
        }
        lost += (1.0 - seen) * steep * steep;
        on = turn * on + 17.0;
        size *= 0.36;
        steep *= 1.12;
    }
    vec3 normal = normalize(vec3(-lean, 1.0));
    // From a flat angle one sees the sides of waves that lean this way, so they mirror the sky further up.
    float to_view = max(dot(normal, -direction), 0.0) + 0.55 * sqrt(lost) + 0.02;
    vec3 mirrored = reflect(direction, normal);
    mirrored = normalize(vec3(mirrored.xy, abs(mirrored.z) + 1.4 * sqrt(lost) + 0.01));
    float share = 0.02 + 0.98 * pow(1.0 - min(to_view, 1.0), 5.0);
    vec3 above = clouded(sky(mirrored), mirrored, 3);
    vec3 inside = colour * (frame.from_above.rgb + 0.6 * frame.sunlight.rgb * max(frame.sun.z, 0.0));
    vec3 middle = normalize(frame.sun.xyz - direction);
    float a2 = 0.0025 + 2.5 * lost;
    float d = square(max(dot(normal, middle), 0.0)) * (a2 - 1.0) + 1.0;
    float glint = min(a2 / max(d * d, 1e-7), 60.0) * 0.25 * (0.02 + 0.98 * pow(1.0 - max(dot(middle, -direction), 0.0), 5.0));
    return mix(inside, above, share) + frame.sunlight.rgb * glint;
}

#ifdef PHOTO
// Waves on the sea from the longest to the shortest: how fast each turns in rad per m to the east and to the north, how fast in
// rad per s, and where it begins. The clock starts again after 1024 s, and by then each has turned whole turns. No two lengths are a multiple of each other, so nothing repeats in sight.
const int WAVES = 16;
const vec4 WAVE[WAVES] = vec4[](
    vec4(-0.2747, -0.1033, 1.699651, 4.99),
    vec4(-0.1797, -0.3227, 1.902136, 5.79),
    vec4(-0.4119, -0.3872, 2.356194, 5.92),
    vec4(-0.1122, -0.6654, 2.570952, 0.71),
    vec4(-0.3541, -0.8465, 3.000466, 3.41),
    vec4(-1.1477, 0.3246, 3.417709, 1.36),
    vec4(-1.6254, 0.3034, 4.025166, 4.81),
    vec4(-0.4584, -2.1821, 4.675573, 0.87),
    vec4(0.0228, -2.7350, 5.178719, 0.01),
    vec4(-3.4755, 0.0779, 5.841399, 1.35),
    vec4(-4.3552, 1.2059, 6.657477, 1.82),
    vec4(-4.1536, -4.3182, 7.663768, 4.26),
    vec4(-7.5893, 4.6974, 9.357283, 4.34),
    vec4(3.0189, -10.0137, 10.130409, 1.88),
    vec4(2.3634, -15.0081, 12.210487, 0.92),
    vec4(-21.0621, -1.3177, 14.388740, 3.79));

// The sea. `at` is the place in the world in m, `out_at_sea` how far that is from the quay, and `right` and `below` how far apart the
// places of neighbouring pixels are. What is finer than a pixel counts as roughness, so nothing flickers.
vec3 sea(vec3 at, float out_at_sea, vec3 direction, vec3 colour, vec3 right, vec3 below) {
    float pixel = max(length(right), length(below)), out_there = max(out_at_sea, 0.0);
    // Gusts ruffle some of it, and in the lee of the quay it is calm.
    vec2 on = at.xy + 9000.0;
    float gust = billows(on / vec2(210.0, 130.0), 3) / 0.875, group = billows(on.yx / 37.0 + 5.0, 2) / 0.75;
    float open_sea = smoothstep(0.0, 260.0, out_there);
    float strength = mix(0.55, 1.0, open_sea) * mix(0.55, 1.45, smoothstep(0.25, 0.75, gust));
    // Straight waves that cross would look woven, so their ways bend from place to place.
    vec2 bent = at.xy + 5.0 * slopes(on / 41.0) + 1.1 * slopes(on.yx / 8.3) + 0.22 * slopes(on / 1.9);
    vec2 lean = vec2(0.0);
    float lost = 0.0006, time = abs(frame.rain.x);
    for (int i = 0; i < WAVES; i++) {
        vec4 wave = WAVE[i];
        // Long waves come from the open sea, and they come in groups.
        float share = float(i) / float(WAVES - 1), other = (i & 1) == 0 ? group : 1.0 - group;
        float steep = 0.080 * strength * mix(mix(0.30, 1.0, open_sea), 1.0, share) * mix(0.35, 1.65, other);
        float turns = abs(dot(wave.xy, right.xy)) + abs(dot(wave.xy, below.xy));
        float seen = 1.0 - smoothstep(0.9, 2.6, turns);
        if (seen > 0.0) {
            // Each rides on those before it, and no crest is long.
            float phase = dot(wave.xy, bent) + 1.3 * dot(normalize(wave.xy), lean) - wave.z * time + wave.w;
            steep *= 1.0 + 0.75 * sin(0.31 * dot(vec2(-wave.y, wave.x), bent) + 0.13 * phase + 2.4 * wave.w);
            // Sharper at the top than in the dale.
            lean += seen * steep * 1.6 * cos(phase) * exp(sin(phase) - 1.0) * normalize(wave.xy);
        }
        lost += (1.0 - seen * seen) * 0.36 * steep * steep;
    }
    vec3 normal = normalize(vec3(-lean, 1.0));
    float ruffled = sqrt(lost);
    // From a flat angle one sees mostly the sides of waves that lean this way: they mirror less, and the sky further up.
    float to_view = clamp(dot(normal, -direction), 0.0, 1.0);
    float share = 0.02 + 0.98 * pow(1.0 - to_view, 5.0 * exp(-2.69 * ruffled)) / (1.0 + 22.7 * pow(ruffled, 1.5));
    vec3 mirrored = reflect(direction, normal);
    mirrored = normalize(vec3(mirrored.xy, abs(mirrored.z) + 1.2 * ruffled + 0.01));
    float rough = min(1.15 * sqrt(ruffled), 1.0);
    vec3 above = has_photo() ? photographed(mirrored, rough) : clouded(sky(mirrored), mirrored, 3);
    // Green and murky at the quay, and a little different from place to place.
    vec3 own = mix(vec3(0.030, 0.050, 0.030), colour * vec3(0.80, 0.78, 0.86), 1.0 - exp(-out_there / 45.0)) * mix(0.8, 1.2, gust);
    vec3 lit = frame.from_above.rgb + 0.6 * frame.sunlight.rgb * max(frame.sun.z, 0.0);
    // Thin wave tops let some light through.
    vec3 inside = own * lit * (1.0 + 1.6 * max(dot(lean, direction.xy), 0.0));
    vec3 middle = normalize(frame.sun.xyz - direction);
    float a2 = 0.002 + lost;
    float d = square(max(dot(normal, middle), 0.0)) * (a2 - 1.0) + 1.0;
    float glint = min(a2 / max(d * d, 1e-7), 60.0) * 0.25 * (0.02 + 0.98 * pow(1.0 - max(dot(middle, -direction), 0.0), 5.0));
    vec3 light = mix(inside, above, share) + frame.sunlight.rgb * glint;
    // Foam where the water laps at the wall, and what drifts there.
    if (out_there < 9.0 && pixel < 1.5) {
        float lace = abs(billows(at.xy * 2.3 + 0.10 * time, 3) - 0.44) * 9.0, lap = 0.12 + 0.5 * billows(at.xy * 0.45 + 300.0 - 0.06 * time, 2);
        float line = (1.0 - smoothstep(0.5 * lap, lap, out_there)) * (1.0 - 0.6 * smoothstep(0.3, 1.0, lace));
        float drift = (1.0 - smoothstep(0.1, 0.45, lace)) * smoothstep(0.50, 0.68, billows(at.xy * 0.21 + 80.0 + 0.02 * time, 2)) * (1.0 - smoothstep(2.0, 9.0, out_there));
        light = mix(light, 0.42 * lit, clamp(0.75 * line + 0.35 * drift, 0.0, 1.0) * (1.0 - smoothstep(0.3, 1.5, pixel)));
    }
    return light;
}
#endif

// ---- What goes along with a surface -----------------------------------------------------------
//
// `on` is the vertices' `place`, and `pixel` how much of each part of it a pixel covers. All of it is an even surface where
// `on` is 0, and fades before it is finer than a pixel.
//   asphalt, line  m along the road, and to the left of its middle
//   grass          m along the road, and how evenly it is mown
//   concrete       m along a wall, and how dirty it is

// How much of a pixel a line covers whose middle is `away` from here.
float stripe(float away, float width, float pixel) {
    float soft = max(pixel, 1e-4);
    return clamp((0.5 * (width + soft) - abs(away)) / soft, 0.0, 1.0) * min(width / soft, 1.0);
}

// From -0.5 to 0.5: long marks along the road, in cells of `size`.
float marks(vec2 on, vec2 size, float pixel) {
    float strength = 1.0 - smoothstep(0.4, 1.0, pixel / size.y);
    if (strength <= 0.0) {
        return 0.0;
    }
    vec2 cell = on / size, corner = floor(cell), t = cell - corner;
    t = t * t * (3.0 - 2.0 * t);
    ivec2 i = ivec2(corner);
    float right = mix(chance(i), chance(i + ivec2(1, 0)), t.x), left = mix(chance(i + ivec2(0, 1)), chance(i + ivec2(1, 1)), t.x);
    return strength * (mix(right, left, t.y) - 0.5);
}

// Lanes of 4 m were laid side by side, each with a joint across it now and then.
const float LANE = 4.0;
const float JOINT = 96.0;

void lay_road(vec2 on, vec2 pixel, inout vec3 colour) {
    // Seams are 2 m from the middle, 6 m, and so on.
    float across = on.y / LANE + 0.5, lane = floor(across);
    float from_seam = (0.5 - abs(across - lane - 0.5)) * LANE;
    float shift = 0.7 * (chance(ivec2(int(lane), 3)) - 0.5);
    float along = on.x / JOINT + shift;
    float from_joint = (0.5 - abs(along - floor(along) - 0.5)) * JOINT;
    if (on.x <= 0.0) {
        return;
    }
    float dark = max(stripe(from_seam, 0.035, pixel.y), 0.8 * stripe(from_joint, 0.05, pixel.x));
    colour *= (1.0 + 0.05 * (chance(ivec2(int(lane), int(floor(along)))) - 0.5)) * (1.0 - 0.38 * dark);
}

// Rubber that tyres have left, in long marks: darker and smoother than the road.
void lay_rubber(vec2 on, vec2 pixel, float share, inout vec3 colour, inout float rough) {
    float mark = 0.75 + 0.9 * marks(on, vec2(26.0, 0.34), pixel.y) + 0.6 * marks(on + 7.0, vec2(11.0, 0.10), pixel.y);
    float much = clamp(share * mark, 0.0, 1.0);
    colour *= 1.0 - 0.55 * much;
    rough = mix(rough, 0.62, 0.7 * much);
}

void mow(vec2 on, vec2 pixel, inout vec3 colour) {
    const float WIDE = 14.0;
    float wave = sin(3.14159265 * on.x / WIDE), soft = max(0.12, 3.0 * pixel.x / WIDE);
    colour *= 1.0 + 0.12 * on.y * (2.0 * smoothstep(-soft, soft, wave) - 1.0) * (1.0 - smoothstep(0.3, 0.9, pixel.x / WIDE));
}

// Blocks of 4 m in a row, with dirt that splashes up from the ground.
void set_blocks(vec2 on, vec2 pixel, inout vec3 colour) {
    float along = on.x / LANE;
    float from_joint = (abs(along - floor(along) - 0.5)) * LANE;
    colour *= 1.0 - 0.55 * stripe(from_joint, 0.03, pixel.x);
    colour *= mix(vec3(1.0), vec3(0.52, 0.47, 0.40), square(clamp(on.y, 0.0, 1.0)));
}

// Slabs of stone, in rows whose joints don't meet. `at` is the place in the world.
void lay_slabs(vec2 at, float pixel, inout vec3 colour) {
    const vec2 SLAB = vec2(0.75, 0.5);
    float clear = 1.0 - smoothstep(0.15, 0.5, pixel);
    if (clear <= 0.0) {
        return;
    }
    vec2 cell = at / SLAB;
    float row = floor(cell.y);
    cell.x += 0.5 * mod(row, 2.0);
    vec2 inside = fract(cell);
    vec2 to_joint = min(inside, 1.0 - inside) * SLAB;
    colour *= 1.0 + clear * 0.22 * (chance(ivec2(floor(cell))) - 0.5);
    colour *= 1.0 - clear * 0.4 * max(stripe(to_joint.x, 0.016, pixel), stripe(to_joint.y, 0.016, pixel));
}

// ---- One material over another ----------------------------------------------------------------

// The second material of a vertex brings its colour along. Gravel and paving have the same ones in game/scenery.
vec3 colour_over(uint material) {
    if (material == TB_MATERIAL_PAVING) {
        return vec3(0.300, 0.285, 0.262);
    }
    return material == TB_MATERIAL_GRAVEL ? vec3(0.46, 0.37, 0.24) : vec3(0.150, 0.112, 0.070);
}

// Where so much of it lies here, ragged instead of evenly thin: 0 is none, 1 is all.
float ragged(float share, vec3 at, float pixel) {
    float rough = 1.0 * grain(at.xy, 2.0, pixel) + 0.5 * grain(at.xy + 0.37, 1.0 / 2.0, pixel)
        + 0.7 * grain(at.xy, 1.0 / 8.0, pixel) + 0.5 * grain(at.xy, 1.0 / 32.0, pixel);
    // Never beyond the ends, where the next triangle has none.
    float room = min(1.0, 4.0 * min(share, 1.0 - share));
    return smoothstep(0.28, 0.72, share + 0.62 * room * rough);
}

// ---- Rain tyres ------------------------------------------------------------------------------

// The grooves of a rain tyre. `on` counts the blocks around it, and goes from 1 to 3 across it. `with_tread` in game/view
// gives it. Two grooves go around, and between the blocks slanted ones run out to the sides.
void cut_tread(vec2 on, vec2 pixel, inout vec3 own, inout Look look) {
    float across = abs(on.y - 2.0);
    float around = lines(across / 0.36 - 0.92, 0.17, pixel.y / 0.36) * step(0.2, across) * step(across, 0.9);
    float slanted = lines(on.x + 1.6 * across, 0.24, pixel.x + 1.6 * pixel.y) * smoothstep(0.06, 0.12, across);
    // They end at the shoulder.
    float cut = max(around, slanted) * (1.0 - smoothstep(0.93, 0.98, across));
    own *= mix(1.25, 0.22, cut);
    look.rough = mix(min(look.rough, 0.55), 1.0, cut);
    look.shine *= 1.0 - cut;
}

// ---- Wet ground -------------------------------------------------------------------------------

// The depth of the pool here in mm, by the same ellipses as in sim/track. `on` is as for `lay_road`.
float pool_at(vec2 on) {
    float deepest = 0.0;
    for (int i = 0; i < 8; i++) {
        float depth = frame.puddle_depths[i / 4][i % 4];
        if (depth <= 0.0) {
            break;
        }
        vec2 from_middle = (on - frame.puddles[i].xy) / frame.puddles[i].zw;
        deepest = max(deepest, depth * square(max(1.0 - dot(from_middle, from_middle), 0.0)));
    }
    return deepest;
}

vec2 ripples(vec2 at, float pixel); // see below

// What water makes of a surface: darker, smoother and level, up to a pool that mirrors the sky. `flat_normal` is without the
// image's slopes. Only the road has pools, and `on` tells where on it this is.
void moisten(uint material, vec3 at, vec2 on, vec3 flat_normal, float pixel, inout vec3 own, inout vec3 normal, inout Look look) {
    float up = smoothstep(0.70, 0.95, flat_normal.z);
    // While it dries, the higher places do so first.
    float wet = clamp(frame.wet.x + 2.0 * frame.wet.x * (1.0 - frame.wet.x) * (grain(at.xy, 4.0, pixel) + 0.6 * grain(at.xy, 0.5, pixel)), 0.0, 1.0);
    float dark, rough, shine, level; // of a surface that is as wet as it gets
    switch (material) {
        case TB_MATERIAL_ASPHALT:
            // The film is thicker in some places, and more level there. It is never as smooth as what shows clouds in `reflected`,
            // or else its edge there would look like a pool that no wheel feels.
            dark = 0.44; rough = 0.255 - 0.066 * (grain(at.xy, 8.0, pixel) + 0.6 * grain(at.xy, 2.0, pixel)); shine = 1.0; level = 0.75; break;
        case TB_MATERIAL_LINE: dark = 0.80; rough = 0.24; shine = 1.0; level = 0.75; break;
        case TB_MATERIAL_KERB: dark = 0.78; rough = 0.20; shine = 1.0; level = 0.80; break;
        case TB_MATERIAL_CONCRETE:
        case TB_MATERIAL_PAVING: dark = 0.66; rough = mix(0.70, 0.34, up); shine = 1.0; level = 0.5; break;
        case TB_MATERIAL_GRAVEL:
        case TB_MATERIAL_DIRT: dark = 0.60; rough = 0.72; shine = 0.7; level = 0.0; break;
        case TB_MATERIAL_GRASS: dark = 0.82; rough = 0.74; shine = 0.45; level = 0.0; break;
        default: return;
    }
    own *= mix(1.0, dark, wet);
    look.rough = mix(look.rough, min(look.rough, rough), wet);
    look.shine = mix(look.shine, max(look.shine, shine), wet);
    normal = normalize(mix(normal, flat_normal, level * wet * up));
    if ((material == TB_MATERIAL_ASPHALT || material == TB_MATERIAL_LINE) && on.x > 0.0) {
        // Its edge follows the grain of the road.
        float depth = pool_at(on);
        float pool = depth <= 0.0 ? 0.0 : up * smoothstep(0.12, 0.42, depth + min(depth * 4.0, 1.0)
            * (0.22 * sin(1.1 * on.x + 2.0 * sin(1.7 * on.y)) + 0.45 * grain(at.xy, 2.0, pixel) + 0.35 * grain(at.xy, 0.5, pixel) + 0.18 * grain(at.xy, 1.0 / 8.0, pixel)));
        own *= mix(1.0, 0.72, pool);
        look.rough = mix(look.rough, 0.05, pool);
        normal = normalize(mix(normal, flat_normal, 0.98 * pool));
        if (frame.rain.x > 0.0) {
            normal = normalize(normal + vec3(ripples(at.xy, pixel) * (0.35 + 0.65 * pool) * up, 0.0));
        }
    }
}

// ---- Rain ------------------------------------------------------------------------------------

// See below.
vec3 fitted(vec3 light);
vec3 display(vec3 light);

// The cells of a pattern that repeats with `frame.eye`.
float chance_in(ivec2 cell, int salt) {
    return chance(cell + ivec2(salt * 1543, salt * 769));
}

// The drops of a veil of rain, 0 to 1. `on` is how far round the eye and how far along their way this is, each from 0 to 1.
float veil(vec2 on, vec2 pixel, int number) {
    int columns = 1900 + 900 * number, rows = 20 + 5 * number;
    float x = max(on.x, 0.0) * float(columns);
    int column = int(floor(x)) % columns;
    float y = max(on.y, 0.0) * float(rows) + 7.0 * chance_in(ivec2(column, number), 71), high = fract(y);
    int row = int(floor(y)) % rows;
    float bright = chance_in(ivec2(column, row + 64 * number), 72);
    // Few are thick, and there are more in some places than in others.
    float gust = 0.5 + 0.5 * sin(6.2831853 * (2.0 * on.x + on.y + 0.3 * float(number)) + 2.0 * sin(6.2831853 * (3.0 * on.x - on.y)));
    float one = (1.0 - square(2.0 * fract(x) - 1.0)) * smoothstep(0.0, 0.4, high) * (1.0 - smoothstep(0.6, 1.0, high)) * square(bright);
    // Where a pixel has several, it shows their mean.
    return (0.45 + 0.55 * gust) * mix(one, 0.13, smoothstep(0.5, 1.6, pixel.x * float(columns)));
}

// Rings where drops fall into the water on the road, as a slope.
vec2 ripples(vec2 at, float pixel) {
    float strength = 0.5 * (1.0 - smoothstep(0.006, 0.030, pixel));
    if (strength <= 0.0) {
        return vec2(0.0);
    }
    vec2 slope = vec2(0.0);
    for (int layer = 0; layer < 2; layer++) {
        const float SIZE = 0.125;
        vec2 on = at / SIZE + 0.5 * float(layer);
        ivec2 cell = ivec2(floor(on)), same = cell & (int(GRAIN_WORLD / SIZE) - 1);
        float when = frame.rain.x * 2.2 + chance_in(same, 11 + layer);
        int turn = int(when);
        vec2 middle = 0.35 + 0.3 * vec2(chance_in(same + turn, 12), chance_in(same + turn, 13));
        vec2 off = (fract(on) - middle) * SIZE;
        float age = fract(when), far = length(off), ring = (far - 0.050 * age) / 0.006;
        slope += off / max(far, 1e-4) * sin(3.0 * ring) * exp(-ring * ring) * square(1.0 - age);
    }
    return strength * slope;
}

// How much of what is behind them the drops hide that splash up from the ground, 0 to 1. They stand up from it: one sees each
// before the ground behind it, so this looks for those between that ground and the eye. `seen_from` is from the eye.
float splashes(vec2 at, vec3 seen_from) {
    const float SIZE = 0.125, HIGH = 0.034, FURTHEST_ONE = 34.0;
    const int STEPS = 4;
    float far = length(seen_from.xy);
    float fades = 1.0 - smoothstep(0.35 * FURTHEST_ONE, FURTHEST_ONE, far);
    if (fades <= 0.0) {
        return 0.0;
    }
    vec2 way = seen_from.xy / max(far, 1e-3);
    float steep = max(-seen_from.z, 0.0) / max(far, 1e-3), pixel = 0.0010 * far;
    float reach = min(HIGH / max(steep, 0.02), float(STEPS) * SIZE), sum = 0.0;
    for (int i = 0; i < STEPS; i++) {
        vec2 on = (at - way * reach * (float(i) + 0.5) / float(STEPS)) / SIZE;
        ivec2 cell = ivec2(floor(on)), same = cell & (int(GRAIN_WORLD / SIZE) - 1);
        float when = frame.rain.x * 2.7 + chance_in(same, 21), life = fract(when) / 0.42;
        if (life >= 1.0) {
            continue;
        }
        int turn = int(when);
        vec2 middle = 0.1 + 0.8 * vec2(chance_in(same + turn, 22), chance_in(same + turn, 23));
        vec2 off = at - (vec2(cell) + middle) * SIZE;
        float size = chance_in(same + turn, 24), behind = dot(off, way), beside = abs(dot(off, vec2(-way.y, way.x)));
        float top = HIGH * (0.2 + 0.8 * size * size) * 4.0 * life * (1.0 - life) + 0.003;
        float half_wide = 0.003 + 0.013 * life * (0.3 + size), shown = max(half_wide, pixel);
        float high = behind * steep / top;
        // A crown: open in the middle, and higher at its sides.
        float round_it = beside / shown, hollow = mix(1.0, 0.35 + 0.65 * smoothstep(0.1, 0.8, round_it), clamp(half_wide / pixel - 1.0, 0.0, 1.0));
        float part = smoothstep(-0.4, 0.1, high) * (1.0 - smoothstep(0.0, 1.0, high)) * (1.0 - smoothstep(0.35, 1.0, round_it)) * hollow;
        sum = max(sum, part * (half_wide / shown) * (1.0 - 0.8 * life) * (0.25 + 0.75 * size));
    }
    return sum * fades;
}

// The nearest bead of water on glass in a pattern with cells of this size in m: where in it this is, -1 to 1, and how much of a
// pixel it covers. `since` is how long ago the glass was wiped, in s, and `turn` how often.
// Below 0, no wiper comes here: each bead runs off at a time of its own, and another one comes.
vec3 bead(vec2 on, float size, float since, int turn, int salt, float pixel) {
    vec2 at = on / size;
    ivec2 cell = ivec2(floor(at));
    float left = 1.0;
    if (since < 0.0) {
        const float LIFE = 6.4;
        float lives = frame.rain.x / LIFE + chance_in(cell + turn, salt + 5);
        turn += int(lives);
        since = 3.0 * LIFE * fract(lives);
        left = 1.0 - smoothstep(0.95, 1.0, fract(lives));
    }
    cell += ivec2(turn * 31, turn * 57);
    float large = chance_in(cell, salt), wide = size * (0.09 + 0.20 * large * large);
    if (chance_in(cell, salt + 1) > 0.85 * (1.0 - exp(-0.55 * since))) {
        return vec3(0.0);
    }
    vec2 off = (fract(at) - 0.31 - 0.38 * vec2(chance_in(cell, salt + 2), chance_in(cell, salt + 3))) * size / wide;
    // No bead is quite round.
    off.x *= 1.0 + 0.35 * chance_in(cell, salt + 4);
    float soft = clamp(pixel / wide, 0.12, 1.0);
    return vec3(off, (1.0 - smoothstep(1.0 - soft, 1.0 + 0.5 * soft, length(off))) * min(1.0, wide / pixel) * left);
}

// The rain on the car's own windows, over what they mirror. `normal` looks to the eye, and the result is as `glass` gives it, but
// fit for the screen. The wind drives the water up the windscreen and back along the others.
vec4 rained_on(vec4 pane, vec3 place, vec3 direction, vec3 normal, float pixel) {
    const float TURN = 1.6, MOST = 1.22, LEAST_REACH = 0.10, REACH = 0.80, BELOW = 0.07;
    const float TAU = 6.2831853;
    vec3 at = (frame.cars[0] * vec4(place, 1.0)).xyz, out_of = -(mat3(frame.cars[0]) * normal);
    if (any(greaterThan(abs(at.xy), frame.car_sizes[0].xy + vec2(0.6, 0.1))) || at.x > frame.rain.z + 0.1) {
        return pane;
    }
    bool is_aside = abs(out_of.y) > 0.6;
    vec2 on = is_aside ? vec2(at.z, frame.rain.z - at.x) : vec2(at.y, 1.1 * (frame.rain.z - at.x));
    // Elsewhere old beads run off and new ones come, each at a time of its own.
    float since = -1.0, blade = 0.0;
    int turn = is_aside ? (at.y > 0.0 ? 900 : 950) : 0;
    if (frame.rain.w > 0.0 && !is_aside && out_of.x > 0.05) {
        vec2 from = on + vec2(0.0, BELOW);
        float far = length(from), lean = atan(from.x, from.y), turned = frame.rain.x * TAU / TURN;
        if (abs(lean) < MOST && far > LEAST_REACH && far < REACH) {
            float passes = acos(lean / MOST), there = turned - passes, back = turned + passes;
            since = min(fract(there / TAU), fract(back / TAU)) * TURN;
            turn = int(floor(there / TAU) + floor(back / TAU)) & 1023;
        }
        // The rubber is as thick as a finger, and the arm that carries it even thicker.
        float beside = abs(sin(lean - MOST * cos(turned))) * far;
        float thick = far < 0.45 ? 0.0085 : 0.0050;
        blade = far < REACH && cos(lean - MOST * cos(turned)) > 0.0 ? 1.0 - smoothstep(thick - 0.5 * pixel, thick + 0.5 * pixel, beside) : 0.0;
    }
    vec3 drop = bead(on, 0.010, since, turn, 31, pixel);
    vec3 larger = bead(on, 0.021, since, turn, 41, pixel);
    drop = larger.z > drop.z ? larger : drop;
    larger = bead(on, 0.047, 0.7 * since, turn, 51, pixel);
    drop = larger.z > drop.z ? larger : drop;
    // What runs: down while the car stands, and with the wind when it is fast.
    float fast = smoothstep(11.0, 24.0, frame.rain.y), slow = 1.0 - smoothstep(3.0, 9.0, frame.rain.y);
    float runs = max(fast, slow) * (since < 0.0 ? 1.0 : 1.0 - exp(-0.8 * since));
    if (runs > 0.0) {
        const float WIDE = 0.019, LONG = 0.30;
        // Across its way and along it. Down is another way on each pane: the rear one leans the other way.
        bool is_rear = !is_aside && out_of.x < 0.0;
        vec2 way = slow <= 0.0 || is_rear ? on : is_aside ? vec2(on.y, -on.x) : vec2(on.x, -on.y);
        vec2 swayed = vec2(way.x + 0.0025 * sin(way.y * 31.0) + 0.0015 * sin(way.y * 77.0), way.y);
        int column = int(floor(swayed.x / WIDE));
        float own = chance_in(ivec2(column, 3), 61), moves = swayed.y / LONG - frame.rain.x * (slow > 0.0 ? 0.25 : 1.1 + 1.4 * own) + 17.0 * own;
        ivec2 cell = ivec2(column, int(floor(moves)));
        if (chance_in(cell, 62) < (slow > 0.0 ? 0.16 : 0.42)) {
            float tail = fract(moves), wide = 0.0012 + 0.0020 * chance_in(cell, 63) * tail;
            float beside = (fract(swayed.x / WIDE) - 0.5) * WIDE / wide, soft = clamp(pixel / wide, 0.15, 1.0);
            float cover = (1.0 - smoothstep(1.0 - soft, 1.0 + 0.5 * soft, abs(beside))) * tail * (1.0 - smoothstep(0.97, 1.0, tail)) * min(1.0, wide / pixel);
            if (cover * runs > drop.z) {
                float lengthwise = 0.4 * (2.0 * tail - 1.0);
                drop = vec3(slow <= 0.0 || is_rear ? vec2(beside, lengthwise) : is_aside ? vec2(-lengthwise, beside) : vec2(beside, -lengthwise), cover * runs);
            }
        }
    }
    // Each drop is a lens in which the world stands on its head: the road above and the sky below.
    vec3 right = normalize(cross(direction, vec3(0.0, 0.0, 1.0))), up = cross(right, direction);
    // The pane's own axes as one sees them from here.
    vec3 off = is_aside ? vec3(-drop.y, 0.0, drop.x) : vec3(-drop.y, drop.x, out_of.x > 0.0 ? 0.45 * drop.y : -0.45 * drop.y);
    off = off * mat3(frame.cars[0]);
    vec2 aslant = vec2(dot(off, right), dot(off, up));
    aslant *= length(drop.xy) / max(length(aslant), 1e-4);
    vec3 bent = normalize(direction - 0.55 * right * aslant.x - up * (0.75 * aslant.y - 0.10));
    vec3 light = reflected(bent, 0.30) * (1.05 - 0.45 * dot(drop.xy, drop.xy));
    float cover = clamp(drop.z, 0.0, 1.0) * (IS_DARK ? 0.45 : 0.72);
    vec4 seen = vec4(mix(fitted(pane.rgb), display(max(light, vec3(0.0))), cover), mix(pane.a, 1.0, cover));
    return mix(seen, vec4(display(0.012 * around(normal)), 1.0), blade);
}

#ifdef PHOTO
// photo_end.frag does what follows, once all is there. Nothing here may be more than the image holds, or no number at all.
vec3 fitted(vec3 light) {
    return min(max(light, vec3(0.0)), vec3(2000.0));
}

vec3 display(vec3 light) {
    return fitted(light);
}
#else
#include "tones.glsl"
#endif

#endif
