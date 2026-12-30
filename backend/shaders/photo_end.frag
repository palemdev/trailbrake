#version 460
#extension GL_GOOGLE_include_directive : require
#define PHOTO
#include "photo.glsl"
#include "tones.glsl"
// Brings the world into the screen's range: each sample for itself, and only then their mean. The other way round, one bright
// sample of the sky would outweigh the dark leaves in the same pixel, and all edges against it would be jagged.

layout(location = 0) out vec4 colour;

float opened(ivec2 pixel) {
    // From the four pixels around, those as far away as this one.
    float away = far_at(pixel);
    vec2 at = (vec2(pixel) + 0.5) * 0.5 - 0.5;
    ivec2 corner = ivec2(floor(at)), most = textureSize(shade, 0) - 1;
    vec2 t = at - vec2(corner);
    float sum = 0.0, count = 1e-4;
    for (int i = 0; i < 4; i++) {
        ivec2 step = ivec2(i & 1, i >> 1);
        vec2 there = texelFetch(shade, clamp(corner + step, ivec2(0), most), 0).rg;
        vec2 near = mix(1.0 - t, t, vec2(step));
        float share = near.x * near.y / (0.02 + abs(there.g - away) / away);
        sum += share * there.r;
        count += share;
    }
    return sum / count;
}

void main() {
    ivec2 pixel = ivec2(gl_FragCoord.xy);
    float hidden = push.lens.w > 0.0 ? 1.0 - opened(pixel) : 0.0;
    vec3 soft = texture(glow, uv).rgb;
    vec3 sum = vec3(0.0), light[4];
    int count = textureSamples(world);
    float least = 1e9, most = 0.0;
    for (int i = 0; i < count; i++) {
        vec4 seen = texelFetch(world, pixel, i);
        light[i & 3] = mix(seen.rgb * (1.0 - clamp(seen.a, 0.0, 1.0) * hidden), soft, push.step.z);
        least = min(least, light[i & 3].g);
        most = max(most, light[i & 3].g);
    }
    // Nearly all pixels lie within one surface, where one sum does for all samples.
    bool is_even = most - least < 0.02 * most;
    if (is_even && count == 4) {
        light[0] = 0.25 * (light[0] + light[1] + light[2] + light[3]);
    }
    int needed = is_even ? 1 : count;
    for (int i = 0; i < needed; i++) {
        sum += push.step.w > 0.0 ? as_photo(light[i]) : display(light[i]);
    }
    colour = vec4(dithered(sum / float(needed), gl_FragCoord.xy), 1.0);
}
