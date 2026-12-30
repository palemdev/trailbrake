#version 460
#extension GL_GOOGLE_include_directive : require
#include "photo.glsl"
// How much of the sky the corners between things don't see, at half the size: samples on a spiral around each pixel, by
// McGuire's "Scalable Ambient Obscurance" of 2012. photo_soft.frag takes its grain away.

layout(location = 0) out vec2 open_and_far;

const float REACH = 0.7; // in m
const int COUNT = 9;

vec3 place_of(vec2 pixel, float away) {
    vec2 size = vec2(textureSize(depths));
    return vec3((pixel / size * 2.0 - 1.0) * push.lens.xy, 1.0) * away;
}

vec3 place_at(ivec2 pixel) {
    return place_of(vec2(pixel) + 0.5, far_at(pixel));
}

void main() {
    ivec2 own = ivec2(gl_FragCoord.xy) * 2;
    vec3 at = place_at(own);
    open_and_far = vec2(1.0, at.z);
    float reach = REACH / (at.z * push.lens.y * 2.0) * float(textureSize(depths).y); // in pixels
    if (at.z > 250.0 || reach < 2.0) {
        return;
    }
    reach = min(reach, 180.0);
    vec3 right = place_at(own + ivec2(2, 0)) - at, left = at - place_at(own - ivec2(2, 0));
    vec3 below = place_at(own + ivec2(0, 2)) - at, above = at - place_at(own - ivec2(0, 2));
    vec3 across = abs(right.z) < abs(left.z) ? right : left, down = abs(below.z) < abs(above.z) ? below : above;
    vec3 normal = normalize(cross(down, across)); // towards the camera
    ivec2 cell = ivec2(gl_FragCoord.xy) & 3;
    float turn = float((cell.x * 4 + cell.y * 7 + (cell.x ^ cell.y) * 5) & 15) / 16.0;
    float sum = 0.0;
    for (int i = 0; i < COUNT; i++) {
        float share = (float(i) + 0.3 + 0.6 * turn) / float(COUNT), angle = 6.2831853 * (share * 4.0 + turn);
        vec3 to = place_at(own + ivec2(vec2(cos(angle), sin(angle)) * share * reach)) - at;
        float away = dot(to, to), up = dot(to, normal) - 0.012 - 0.0015 * at.z;
        float falls = max(1.0 - away / (REACH * REACH), 0.0);
        sum += falls * max(up * inversesqrt(away + 1e-4), 0.0);
    }
    open_and_far.x = clamp(1.0 - 1.9 * sum / float(COUNT), 0.0, 1.0);
}
