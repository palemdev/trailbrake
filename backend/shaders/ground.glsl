// The ground of the quality "photo", for surface.glsl: worn, dirty and of more than one colour. tools/photo/ground.py makes the first
// sheets of `plants`, which this looks at.

const uint WORN_SHEETS = 8u, FLOOR_SHEET = 9u;
const float WORN_ACROSS = 20.0;

// What has happened to the road here. Red: marks of tyres. Green: how light it is, with 0.5 as it was. Blue: seams and cracks.
// Alpha: dust. `frame.inside.z` is how many m each of the eight shows, so that they fit into the lap a whole number of times.
vec4 worn(vec2 on, vec2 right, vec2 below) {
    if (frame.inside.z <= 0.0) {
        return vec4(0.0, 0.5, 0.0, 0.0);
    }
    float along = on.x / frame.inside.z;
    vec2 scale = vec2(1.0 / frame.inside.z, -1.0 / WORN_ACROSS);
    return textureGrad(plants, vec3(fract(along), clamp(0.5 - on.y / WORN_ACROSS, 0.002, 0.998), float(uint(max(along, 0.0)) % WORN_SHEETS)), right * scale, below * scale);
}

// `rubber` is how much of it lies there, 0 to 1, since most cars drive there.
void wear_road(vec2 on, vec2 right, vec2 below, vec3 at, float pixel, float rubber, inout vec3 colour, inout float rough) {
    colour *= vec3(1.10, 1.03, 0.93);
    float spots = 0.20 * grain(at.xy, 8.0, pixel) + 0.12 * grain(at.xy, 1.0, pixel);
    if (on.x <= 0.0) {
        // Beside the road nobody sweeps.
        colour = mix(colour * (1.0 + 1.6 * spots), vec3(0.20, 0.17, 0.13), clamp(0.14 + 1.2 * grain(at.xy, 4.0, pixel), 0.0, 0.45));
        return;
    }
    vec4 seen = worn(on, right, below);
    colour *= (0.42 + 1.16 * seen.g) * (1.0 + spots) * (1.0 - 0.62 * seen.b);
    float marks = seen.r * (0.30 + 0.70 * rubber);
    colour = mix(colour, vec3(0.017), clamp(marks, 0.0, 0.85));
    rough = mix(rough, 0.55, 0.6 * marks);
    colour = mix(colour, vec3(0.20, 0.17, 0.13), 0.42 * seen.a * (1.0 - 0.8 * rubber));
}

// Dry and lush spots, and earth and old leaves where trees keep the light away.
void grow(vec3 at, vec3 to_right, vec3 to_below, float pixel, float open, inout vec3 colour) {
    float dry = 0.5 + 1.1 * grain(at.xy, 16.0, pixel) + 0.6 * grain(at.yx, 4.0, pixel);
    colour *= vec3(0.485, 0.310, 0.60) * mix(vec3(0.80, 0.86, 0.60), vec3(1.10, 0.92, 0.66), clamp(dry, 0.0, 1.0));
    // Tufts, and the dark between them.
    colour *= 1.0 + 0.45 * grain(at.xy, 1.0 / 2.0, pixel) + 0.55 * grain(at.yx, 1.0 / 4.0, pixel);
    float shade = smoothstep(0.88, 0.62, open + 0.25 * grain(at.xy, 2.0, pixel));
    if (shade > 0.0) {
        vec3 floor_there = frame.inside.z <= 0.0 ? vec3(1.0)
            : textureGrad(plants, vec3(at.xy / 2.3, FLOOR_SHEET), to_right.xy / 2.3, to_below.xy / 2.3).rgb / AS_IT_IS;
        colour = mix(colour, vec3(0.105, 0.075, 0.042) * floor_there, shade);
    }
}

// Gravel that lies loose: rain and wheels sort it, and earth comes through.
void sift(vec3 at, float pixel, inout vec3 colour) {
    float mixed = 0.6 * grain(at.xy, 8.0, pixel) + 0.5 * grain(at.yx, 2.0, pixel);
    float fine = 0.5 * grain(at.xy, 1.0 / 4.0, pixel) + 0.6 * grain(at.yx, 1.0 / 16.0, pixel);
    colour *= vec3(0.66, 0.635, 0.60) * (1.0 + 0.45 * mixed + 0.55 * fine);
    colour = mix(colour, vec3(0.155, 0.125, 0.090), 0.55 * smoothstep(0.15, 0.55, mixed + 0.3 * fine));
}

// Paint that wheels have worn off, and their rubber on what is left.
void wear_kerb(vec3 at, float pixel, inout vec3 colour, inout float rough) {
    float fine = grain(at.xy, 1.0 / 16.0, pixel) + 0.8 * grain(at.xy, 1.0 / 4.0, pixel) + 0.6 * grain(at.yx, 2.0, pixel);
    colour *= vec3(0.90, 0.88, 0.84) * (1.0 + 0.25 * fine);
    float bare = smoothstep(0.42, 0.62, fine + 0.12);
    colour = mix(colour, vec3(0.23, 0.215, 0.195) * (1.0 + 0.5 * fine), 0.8 * bare);
    float black = smoothstep(-0.10, 0.75, grain(at.yx, 4.0, pixel) + 0.7 * grain(at.xy, 1.0 / 2.0, pixel) + 0.3 * fine);
    colour = mix(colour, vec3(0.030, 0.029, 0.028), 0.55 * black);
    rough = mix(rough, 0.85, 0.7 * max(bare, black));
}

// Where a point of something upright is on it, along and up. A fold in a rail hardly moves it.
vec2 upright(vec3 at, vec3 normal) {
    return vec2(abs(normal.x) > abs(normal.y) ? at.y : at.x, at.z);
}

// How dirty: `runs` that the rain has drawn down, and `patches`.
vec2 soiled(vec2 on, float pixel) {
    float runs = grain(on * vec2(1.0, 0.125), 1.0 / 16.0, pixel) + 0.8 * grain(on * vec2(1.0, 0.125) + 17.0, 1.0 / 4.0, pixel);
    return vec2(runs, grain(on, 2.0, pixel) + 0.5 * grain(on, 1.0 / 2.0, pixel));
}

// Rails and concrete: rain draws dirt down them, and some rust with it.
void weather(vec3 at, vec3 normal, float pixel, bool is_steel, inout vec3 colour, inout float rough) {
    vec2 on = upright(at, normal), by = soiled(on, pixel);
    float dirt = clamp(0.20 + 0.45 * by.x + 0.45 * by.y, 0.0, 0.8);
    colour = mix(colour * (is_steel ? 0.86 : 0.92), vec3(0.085, 0.075, 0.060), dirt);
    if (is_steel) {
        float rust = smoothstep(0.52, 0.80, by.y + 0.7 * by.x + 0.10);
        colour = mix(colour, vec3(0.16, 0.070, 0.030), 0.75 * rust);
        rough = mix(rough, 0.9, max(rust, 0.6 * dirt));
    }
}

// Printed boards, and pictures of people: the sun has bleached them, and what wheels throw up sticks to their lower part.
vec3 bleached(vec3 at, vec3 normal, float pixel, vec3 colour) {
    vec2 by = soiled(upright(at, normal), pixel);
    float grey = dot(colour, vec3(0.30, 0.59, 0.11));
    colour = mix(vec3(grey), colour, 0.78) * 0.82 + 0.012;
    return mix(colour, vec3(0.115, 0.100, 0.080), clamp(0.13 + 0.15 * by.x + 0.20 * by.y, 0.0, 0.5));
}

// Old tyres of a barrier: dust lies on what looks up, and paint has come off.
void wear_tyre(vec3 at, vec3 normal, float pixel, inout vec3 colour, inout float rough) {
    vec2 on = upright(at, normal);
    float fine = grain(on * vec2(1.0, 0.35), 1.0 / 32.0, pixel) + 0.8 * grain(on, 1.0 / 8.0, pixel), wide = grain(on, 1.0, pixel) + 0.6 * grain(on.yx, 4.0, pixel);
    float is_paint = smoothstep(0.1, 0.3, colour.g);
    colour = mix(colour * (1.0 + 0.5 * fine), vec3(0.030) * (1.0 + 0.6 * fine), is_paint * smoothstep(0.20, 0.45, 0.7 * fine + 0.4 * wide));
    colour *= mix(1.0, 0.72, is_paint);
    float dust = clamp(0.16 + 0.42 * max(normal.z, 0.0) + 0.30 * wide + 0.30 * fine, 0.0, 0.75);
    colour = mix(colour, vec3(0.125, 0.108, 0.085), dust);
    rough = mix(rough, 0.95, 0.5 + 0.5 * dust);
}
