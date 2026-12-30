// Scans on walls and roofs in the quality "photo", for surface.glsl. A vertex says which sheet of `plants` it is.

#include "scans.glsl"

bool has_scan(uint material, uint sheet, float over) {
    if (sheet < TB_SCAN_FIRST || sheet > TB_SCAN_LAST || over > 0.0 || frame.place.w <= 0.0) {
        return false;
    }
    // On the ground it is the number of a second material, of which there is none here.
    switch (material) {
        case TB_MATERIAL_ASPHALT:
        case TB_MATERIAL_LINE:
        case TB_MATERIAL_KERB:
        case TB_MATERIAL_GRAVEL:
        case TB_MATERIAL_GRASS:
        case TB_MATERIAL_DIRT:
        case TB_MATERIAL_WATER: return false;
        default: return true;
    }
}

// How a solid thing of a kit looks whose sheet, at `on`, is one of the shared surfaces. Its colour is there already. The thing may
// be turned any way, so the relief goes by how the sheet lies in the picture.
Look lay_surface(uint sheet, vec2 on, vec3 to_right, vec3 to_below, vec2 right, vec2 below, float pixel, inout vec3 normal) {
    Scan scan = scan_of(sheet);
    // What is rough mirrors hardly at all, and paint has the varnish of a car's.
    Look look = Look(scan.rough, 0.0, clamp(1.7 * (1.0 - scan.rough), 0.0, 1.0), scan.rough <= 0.4 ? 1.0 : 0.0);
    float clear = 1.0 - smoothstep(0.008, 0.03, pixel);
    if (clear > 0.0 && scan.relief >= 0.002) {
        float step = max(1.0 / float(textureSize(scans, 0).x), 0.5 * max(length(right), length(below)));
        float here = textureGrad(scans, vec3(on, sheet), right, below).a;
        vec2 rise = vec2(textureGrad(scans, vec3(on.x + step, on.y, sheet), right, below).a, textureGrad(scans, vec3(on.x, on.y + step, sheet), right, below).a) - here;
        rise = clamp(rise * scan.relief / (step * scan.size), -1.5, 1.5) * scan.size * clear;
        vec3 one = cross(to_below, normal), two = cross(normal, to_right);
        float area = dot(to_right, one);
        normal = normalize(abs(area) * normal - sign(area) * (dot(rise, right) * one + dot(rise, below) * two));
    }
    return look;
}

// A window of a car or a house, which nobody looks into: `colour` is the dark behind it. Both sides of the pane mirror the sky. What
// stands across the street isn't in it, so low down it shows something dim.
vec3 pane(Surface s) {
    float to_view = max(abs(dot(s.normal, s.view)), 1e-3), once = 0.08 + 0.92 * pow(1.0 - to_view, 5.0); // two panes, one behind the other
    float mirrored = 2.0 * once / (1.0 + once);
    vec3 way = reflect(-s.view, s.normal);
    float roofs = smoothstep(-0.04, 0.14, way.z);
    vec3 seen = mix(0.4 * around(normalize(vec3(way.xy, 0.3))), reflected(way, s.look.rough), roofs) * s.open;
    float to_sun = max(dot(s.normal, frame.sun.xyz), 0.0);
    vec3 inside = s.colour * (0.5 * frame.sunlight.rgb * s.sunny * to_sun + around(s.normal) * s.open);
    vec3 light = inside * (1.0 - mirrored) + mirrored * seen + frame.sunlight.rgb * s.sunny * highlight(s, vec3(0.04), s.look.rough, to_sun, to_view);
    of_sky = 0.0;
    return light;
}

// The scan gives structure, relief and dirt, and the vertex the colour. `facet` is the triangle's own normal: a smooth one would
// bend the scan. `seen_at` is from the camera, `at` as for `grain`, `open` how much of the sky the surface sees, and `eaves` how far
// below the eaves it is, in m, or less than 0 without any.
void lay_scan(uint sheet, vec3 seen_at, vec3 at, vec3 to_right, vec3 to_below, vec3 facet, float pixel, float open, float eaves,
              inout vec3 colour, inout vec3 normal, inout Look look) {
    Scan scan = scan_of(sheet);
    vec3 out_of = normalize(facet);
    // To the right as one looks at it, and up, which on a roof is up the slope.
    vec3 along = abs(out_of.z) > 0.985 ? vec3(1.0, 0.0, 0.0) : normalize(vec3(-out_of.y, out_of.x, 0.0));
    vec3 up = cross(out_of, along);
    // `frame.eye` won't do, since it starts again each 256 m.
    vec3 world = seen_at + frame.place.xyz;
    vec2 on = vec2(dot(along, world), -dot(up, world)) / scan.size;
    vec2 right = vec2(dot(along, to_right), -dot(up, to_right)) / scan.size, below = vec2(dot(along, to_below), -dot(up, to_below)) / scan.size;
    vec4 near = textureGrad(scans, vec3(on, sheet), right, below);
    // As in `woven`: larger, blurred and turned, or one would see it repeat.
    float footprint = max(length(right), length(below));
    float blur = log2(max(float(textureSize(scans, 0).x) / 7.0 * footprint, 1e-6));
    vec3 wide = textureLod(scans, vec3(on.yx / 7.0 + 0.37, sheet), max(blur, 4.0)).rgb;
    const vec3 BRIGHT = vec3(0.2126, 0.7152, 0.0722);

    float grey = dot(colour, BRIGHT);
    if (scan.is_own) {
        colour = 0.88 * mix(vec3(grey), colour, 0.80); // the reds and browns of tools/photo/colours.txt
    } else {
        // The sun has bleached it: the rule of tools/photo/colours.txt, and strong paint more than that.
        float strong = 1.0 - min(colour.r, min(colour.g, colour.b)) / max(max(colour.r, max(colour.g, colour.b)), 1e-3);
        colour = 0.72 * mix(vec3(grey), colour, 0.62 - 0.28 * smoothstep(0.55, 0.8, strong));
    }
    colour = mix(colour, scan.tone.rgb, scan.tone.a);
    vec3 structure = near.rgb / AS_IT_IS;
    colour *= mix(vec3(dot(structure, BRIGHT)), structure, 0.8) * mix(1.0, dot(wide, BRIGHT) / AS_IT_IS, 0.6);

    float clear = 1.0 - smoothstep(0.012, 0.045, pixel);
    if (clear > 0.0) {
        float step = max(1.0 / float(textureSize(scans, 0).x), 0.5 * footprint);
        float aside = textureGrad(scans, vec3(on.x + step, on.y, sheet), right, below).a, lower = textureGrad(scans, vec3(on.x, on.y + step, sheet), right, below).a;
        vec2 slope = clamp(vec2(aside - near.a, near.a - lower) * scan.relief / (step * scan.size), -1.5, 1.5) * clear;
        normal = normalize(normal - along * slope.x - up * slope.y);
    }

    vec2 on_wall = upright(at, out_of), by = soiled(on_wall, pixel);
    // No wall is even: parts as large as a house's side are darker or paler, and broad streaks go down it. The noise seldom comes
    // near its ends, so it counts for more, and both together change a wall by 15% at most.
    float uneven = 0.60 * grain(on_wall, 8.0, pixel) + 0.24 * grain(on_wall * vec2(1.0, 0.25) + 31.0, 2.0, pixel);
    colour *= 1.0 + clamp(uneven, -0.15, 0.15);
    // More of it lies in what is hollow, and near the ground, where less sky is.
    float dirt = clamp(0.10 + 0.32 * by.x + 0.34 * by.y + 0.30 * (0.5 - near.a) + 0.30 * max(0.85 - open, 0.0), 0.0, 0.65);
    if (eaves >= 0.0) {
        dirt = min(dirt + 0.30 * exp(-eaves / 0.9) * (0.7 + by.x), 0.7);
    }
    colour = mix(colour, vec3(0.085, 0.076, 0.062), dirt);
    // Rain and dust have made roofs dull, or a low sun would turn glazed tiles and sheet metal white.
    float rough = out_of.z > 0.2 ? max(scan.rough, 0.72) : scan.rough;
    look.rough = mix(rough, 0.95, dirt);
    look.shine = mix(max(look.shine, 1.0 - rough), 0.2, dirt);
}
