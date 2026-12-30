// What the map of the land lays on grass and paving in the quality "photo", for surface.glsl: cobbles, sand, fields, meadow.
// tools/photo/lib/painted.py makes the map: the last layers of `plants`, whose first one has the map's numbers in its edge.

const float MAP_SIDE = 1024.0, MAP_EDGE = 16.0, MAP_TURNS = 32.0;

// 20 bits, 5 in each part of a block of 4 by 4 pixels.
uint noted(int layer, int number) {
    vec4 coded = texelFetch(scans, ivec3(4 * number + 2, 2, layer), 0);
    vec3 low = 12.92 * coded.rgb, high = 1.055 * pow(coded.rgb, vec3(1.0 / 2.4)) - 0.055;
    uvec4 five = uvec4(round(31.0 * vec4(mix(high, low, lessThan(coded.rgb, vec3(0.0031308))), coded.a)));
    return five.r << 15 | five.g << 10 | five.b << 5 | five.a;
}

// `much` is how much of what is here may be covered. `at` is as for `grain`, and `seen_at` from the camera.
void lay_land(float much, vec3 seen_at, vec3 at, vec3 to_right, vec3 to_below, float pixel, inout vec3 colour, inout vec3 normal, inout Look look) {
    int first = map_of_land();
    vec2 world = seen_at.xy + frame.place.xy;
    // Damaged numbers may give a wrong picture, but no layer that isn't there and no division by 0. The game has checked that there
    // are two layers or eight.
    float wide = max(float(noted(first, 2)), 1.0);
    int tiles = clamp(int(noted(first, 3)), 1, textureSize(scans, 0).z - first >= 8 ? 2 : 1);
    vec2 low = vec2(noted(first, 0), noted(first, 1)) * 0.25 - 131072.0;
    // Beyond the map it is there once more, mirrored.
    vec2 on = mod((world - low) / wide, 2.0);
    on = float(tiles) * min(on, 2.0 - on);
    ivec2 tile = min(ivec2(on), tiles - 1);
    vec2 place_on = (MAP_EDGE + (on - vec2(tile)) * (MAP_SIDE - 2.0 * MAP_EDGE)) / MAP_SIDE;
    int shares_at = first + tile.y * tiles + tile.x, colours_at = shares_at + tiles * tiles;
    float level = clamp(log2(max(pixel * float(tiles) * (MAP_SIDE - 2.0 * MAP_EDGE) / wide, 1e-6)), 0.0, 3.0);
    vec4 shares = textureLod(scans, vec3(place_on, shares_at), level);
    if (dot(shares, vec4(1.0)) < 0.02) {
        return;
    }
    vec3 own = textureLod(scans, vec3(place_on, colours_at), level).rgb;
    // Which way the rows of a field run. Between two fields there is nothing in the middle.
    float turn = 3.14159265 / MAP_TURNS * floor(texelFetch(scans, ivec3(place_on * MAP_SIDE, colours_at), 0).a * MAP_TURNS);
    vec2 along = vec2(cos(turn), sin(turn)), aside = vec2(-along.y, along.x);
    vec2 turned = vec2(dot(along, world), dot(aside, world));
    vec2 right = vec2(dot(along, to_right.xy), dot(aside, to_right.xy)), below = vec2(dot(along, to_below.xy), dot(aside, to_below.xy));
    float footprint = max(length(right), length(below)), near = 1.0 - smoothstep(0.012, 0.045, pixel);

    vec3 laid = vec3(0.0);
    vec2 slope = vec2(0.0);
    float covered = 0.0, rough = 0.0;
    for (int kind = 0; kind < 4; kind++) {
        float share = shares[kind];
        if (share < 0.02) {
            continue;
        }
        uint sizes = noted(first, 4 + 2 * kind), more = noted(first, 5 + 2 * kind);
        uint sheet = min(more >> 5 & 255u, uint(first));
        vec3 structure = vec3(1.0);
        float high = 0.5;
        vec2 rise = vec2(0.0);
        if (sheet > 0u) {
            float size = max(0.01 * float(sizes >> 10), 0.01), relief = 1e-4 * float(sizes & 1023u);
            vec2 there = turned / size;
            vec4 seen = textureGrad(scans, vec3(there, sheet), right / size, below / size);
            high = seen.a;
            // As in `lay_scan`: larger, blurred and turned, or one would see it repeat.
            float blur = log2(max(MAP_SIDE / 7.0 * footprint / size, 1e-6));
            vec3 larger = textureLod(scans, vec3(there.yx / 7.0 + 0.37, sheet), max(blur, 4.0)).rgb;
            const vec3 BRIGHT = vec3(0.2126, 0.7152, 0.0722);
            structure = seen.rgb / AS_IT_IS * mix(1.0, dot(larger, BRIGHT) / AS_IT_IS, 0.6);
            if (near > 0.0) {
                float step = max(1.0 / MAP_SIDE, 0.5 * footprint / size);
                rise = vec2(textureGrad(scans, vec3(there.x + step, there.y, sheet), right / size, below / size).a,
                            textureGrad(scans, vec3(there.x, there.y + step, sheet), right / size, below / size).a) - high;
                rise = clamp(rise * relief / (step * size), -1.5, 1.5);
            }
        } else {
            // Grass, in tufts and with dry spots, as in `grow`.
            structure = (1.0 + 0.45 * grain(at.xy, 0.5, pixel) + 0.55 * grain(at.yx, 0.25, pixel))
                * mix(vec3(0.84, 0.92, 0.88), vec3(1.16, 1.03, 1.0), clamp(0.5 + 1.1 * grain(at.xy, 16.0, pixel) + 0.6 * grain(at.yx, 4.0, pixel), 0.0, 1.0));
        }
        vec3 of_kind = own * structure;
        if ((more & 1u) != 0u) {
            lay_slabs(turned, pixel, of_kind);
        }
        // Where it ends, its higher places go on the longest. Nowhere and everywhere stay so.
        share = clamp(share + 1.6 * share * (1.0 - share) * (high - 0.5 + 0.6 * grain(at.xy, 0.5, pixel)), 0.0, 1.0);
        laid += share * of_kind;
        rough += share * float(more >> 15) / 31.0;
        slope += share * rise;
        covered += share;
    }
    if (covered <= 0.0) {
        return;
    }
    laid /= covered;
    rough /= covered;
    much *= min(covered, 1.0);
    // No large piece of land is of one colour.
    laid *= 1.0 + 0.30 * grain(at.xy, 8.0, pixel) + 0.18 * grain(at.yx, 2.0, pixel);
    colour = mix(colour, laid, much);
    normal = normalize(normal - vec3(along * slope.x + aside * slope.y, 0.0) * (near * much / covered));
    look.rough = mix(look.rough, rough, much);
    look.shine = mix(look.shine, clamp(1.0 - rough, 0.0, 1.0), much);
}
