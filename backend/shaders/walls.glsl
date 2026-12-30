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

// The scan gives structure, relief and dirt, and the vertex the colour. `facet` is the triangle's own normal: a smooth one would
// bend the scan. `seen_at` is from the camera, `at` as for `grain`, and `open` how much of the sky the surface sees.
void lay_scan(uint sheet, vec3 seen_at, vec3 at, vec3 to_right, vec3 to_below, vec3 facet, float pixel, float open,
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
    colour = 0.72 * mix(vec3(grey), colour, 0.62); // the sun has bleached it: the rule of tools/photo/colours.txt
    vec3 structure = near.rgb / AS_IT_IS;
    colour *= mix(vec3(dot(structure, BRIGHT)), structure, 0.8) * mix(1.0, dot(wide, BRIGHT) / AS_IT_IS, 0.6);

    float clear = 1.0 - smoothstep(0.012, 0.045, pixel);
    if (clear > 0.0) {
        float step = max(1.0 / float(textureSize(scans, 0).x), 0.5 * footprint);
        float aside = textureGrad(scans, vec3(on.x + step, on.y, sheet), right, below).a, lower = textureGrad(scans, vec3(on.x, on.y + step, sheet), right, below).a;
        vec2 slope = clamp(vec2(aside - near.a, near.a - lower) * scan.relief / (step * scan.size), -1.5, 1.5) * clear;
        normal = normalize(normal - along * slope.x - up * slope.y);
    }

    vec2 by = soiled(upright(at, out_of), pixel);
    // More of it lies in what is hollow, and near the ground, where less sky is.
    float dirt = clamp(0.10 + 0.32 * by.x + 0.34 * by.y + 0.30 * (0.5 - near.a) + 0.30 * max(0.85 - open, 0.0), 0.0, 0.65);
    colour = mix(colour, vec3(0.085, 0.076, 0.062), dirt);
    look.rough = mix(scan.rough, 0.95, dirt);
    look.shine = mix(max(look.shine, 1.0 - scan.rough), 0.2, dirt);
}
