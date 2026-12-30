// What a screen makes of light, whose range is wider.
#ifndef TONES_GLSL
#define TONES_GLSL

// ---- The screen ------------------------------------------------------------------------------

// `fitted` leaves everything below KNEE as it is. What is brighter comes ever closer to 1, and pales a little on the way, so that
// it keeps its hue instead of being cut off part by part.
const float KNEE = 0.72;
// Before that, `display` moves dark and bright apart around the brightness `MIDDLE`, and makes colours a little stronger.
const float MIDDLE = 0.20;
const float CONTRAST = 0.22;
const float VIVID = 1.10;
// Added to both sides, so that deep shade and dark cabins keep what one sees in them.
const float DEEP = 0.03;

vec3 fitted(vec3 light) {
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

vec3 display(vec3 light) {
    light = max(light, vec3(0.0));
    float bright = dot(light, vec3(0.2126, 0.7152, 0.0722));
    return fitted(mix(vec3(bright), light, VIVID) * pow((bright + DEEP) / (MIDDLE + DEEP), CONTRAST));
}

// Half a step of the screen's 8 bits up or down, in a fixed pattern, so that the sky shows no steps.
vec3 dithered(vec3 colour, vec2 pixel) {
    float noise = fract(52.9829189 * fract(dot(pixel, vec2(0.06711056, 0.00583715)))) - 0.5;
    // One step is that much light, since the screen's numbers are about its square root.
    return max(colour + noise * 2.0 * sqrt(colour) / 255.0, vec3(0.0));
}

#ifdef PHOTO
// ---- A photograph's tones ---------------------------------------------------------------------
//
// AgX by Troy Sobotka with the look "Punchy", as Blender has it, in which the target pictures were made. The curve is Benjamin
// Wrensch's polynomial, to about 0.4% of the range, under the licence in AGX-LICENCE.txt.

vec3 as_photo(vec3 light) {
    const mat3 INTO = mat3(0.842479062253094, 0.0423282422610123, 0.0423756549057051,
                           0.0784335999999992, 0.878468636469772, 0.0784336,
                           0.0792237451477643, 0.0791661274605434, 0.879142973793104);
    const mat3 BACK = mat3(1.19687900512017, -0.0528968517574562, -0.0529716355144438,
                           -0.0980208811401368, 1.15190312990417, -0.0980434501171241,
                           -0.0990297440797205, -0.0989611768448433, 1.15107367264116);
    const float DARKEST = -12.47393, BRIGHTEST = 4.026069; // in stops
    vec3 x = (clamp(log2(max(INTO * max(light, vec3(0.0)), vec3(1e-10))), DARKEST, BRIGHTEST) - DARKEST) / (BRIGHTEST - DARKEST);
    vec3 x2 = x * x, x4 = x2 * x2;
    x = 15.5 * x4 * x2 - 40.14 * x4 * x + 31.96 * x4 - 6.868 * x2 * x + 0.4298 * x2 + 0.1191 * x - 0.00232;
    x = pow(max(x, vec3(0.0)), vec3(1.35));
    x = max(mix(vec3(dot(x, vec3(0.2126, 0.7152, 0.0722))), x, 1.12), vec3(0.0));
    return pow(clamp(BACK * x, 0.0, 1.0), vec3(2.2));
}
#endif

#endif
