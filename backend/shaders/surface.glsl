// How a pixel of a mesh looks, for mesh.frag, photo_mesh.frag and photo_leaves.frag.
layout(location = 0) in vec3 world_normal;
layout(location = 1) in vec4 colour;
layout(location = 2) in vec3 place;
layout(location = 3) flat in uint material;
layout(location = 4) flat in float solid; // of leaves: the share of a pixel that they cover at most
layout(location = 5) in vec2 on_sheet;
layout(location = 6) flat in uint sheet; // or the second material
layout(location = 7) in float over; // how much of that there is
#ifdef PHOTO
layout(location = 8) flat in vec3 facet; // the normal, the same for a whole triangle
#endif
layout(location = 0) out vec4 out_colour;

// Whatever glows further away than this, in m, is a hill or a forest at the horizon.
const float LAND = 1500.0;

#ifdef PHOTO
#include "ground.glsl"
#include "walls.glsl"
#include "land.glsl"
#endif

layout(constant_id = 0) const int KIND = 0; // 0 is solid, 1 a ghost, 2 glass, 3 leaves

void main() {
#ifdef LEAVES
    gl_SampleMask[0] = -1; // all of them: without a word they are undefined
#endif
    vec3 seen_from = place - frame.viewer.xyz;
    float far = length(seen_from);
    vec3 direction = seen_from / max(far, 1e-6);
    // These compare neighbouring pixels, so they come before anything that differs from one to the next.
    float size = length(world_normal);
    vec3 normal = size > 0.0 ? world_normal / size : -direction;
    vec3 across = dFdx(normal), down = dFdy(normal);
    vec3 to_right = dFdx(place), to_below = dFdy(place);
    float pixel = max(length(to_right), length(to_below));
    vec2 pixel_on = fwidth(on_sheet);
    float pixel_round = length(fwidth(direction));
#ifdef PHOTO
    vec2 road_right = dFdx(on_sheet), road_below = dFdy(on_sheet);
#endif
    // Seen from behind, a thin surface looks to this side. Which side that is, the triangle itself tells.
    vec3 facing = cross(to_right, to_below);
    // The leaves of a tree have the normals of its crown, which look away from the camera at its far side.
    if (!(KIND == 3 && material == TB_MATERIAL_LEAVES) && dot(facing, normal) * dot(facing, direction) > 0.0) {
        normal = -normal;
    }

    if (KIND == 2 && material == TB_MATERIAL_NET) {
        float cover = net(on_sheet, pixel_on, abs(dot(normal, direction)));
        vec3 light = mix(hazy(direction), lit_leaf(place, normal, colour.rgb, clamp(colour.a, 0.0, 1.0)), exp(-far * frame.sun.w));
        out_colour = vec4(display(light) * cover, cover);
        return;
    }
    if (KIND == 2 && material == TB_MATERIAL_PLAIN) {
        // Soft shade on the ground at the foot of something. It darkens what is below by what it doesn't see of the sky.
        out_colour = vec4(vec3(0.0), clamp(1.0 - colour.a, 0.0, 1.0) * exp(-far * frame.sun.w));
        return;
    }
    if (KIND == 2 && material == TB_MATERIAL_RUBBER) {
        // A mark on the road. The tread's outer ribs press the hardest, and its edges are a pixel wide.
        float at = abs(on_sheet.y), ribs = 0.72 + 0.28 * smoothstep(0.25, 0.75, at);
        float edge = clamp((1.0 - at) / max(pixel_on.y, 0.05), 0.0, 1.0) * min(1.0, 2.0 / max(pixel_on.y, 1e-3));
        out_colour = vec4(vec3(0.0), clamp(solid * ribs * edge, 0.0, 1.0) * exp(-far * frame.sun.w));
        return;
    }
    if (KIND == 2 && material == TB_MATERIAL_GLOW) {
        if (colour.r > 4.5) {
            // The red light at the back of a car, and round it what the wet air throws back.
            float away = length(on_sheet), lamp = 1.0 - smoothstep(0.10, 0.15, away), halo = square(max(1.0 - away, 0.0));
            float shown = solid * exp(-far * frame.sun.w);
            out_colour = vec4(display(vec3(1.0, 0.045, 0.03)) * (lamp + 0.45 * halo) * shown, lamp * shown);
            return;
        }
        if (colour.r > 3.5) {
            // Rain: a drop, as a line that is lit from all around, or a veil of many.
            // How far along its way it is from the eye, in periods. Before the end of one it is gone.
            bool is_veil = colour.r < 3.95;
            float along = colour.b + (is_veil ? on_sheet.y : 2.5 * (colour.r - 4.0));
            float line = solid * (1.0 - smoothstep(0.7, 1.0, abs(along)));
            if (is_veil) {
                // Its end on the ground would be a line across the road.
                line *= 0.38 * veil(on_sheet, pixel_on, int(10.0 * (colour.r - 3.5) + 0.5)) * smoothstep(-1.1, 0.7, place.z);
            } else {
                line *= colour.g * (1.0 - square(on_sheet.x)) * (1.0 - square(on_sheet.y));
            }
#ifdef PHOTO
            // Some pixels' middles lie outside of it, and an image that keeps light in its range takes less than nothing too.
            line = clamp(line, 0.0, 1.0);
#endif
            vec3 light = 0.9 * around(vec3(0.0, 0.0, 1.0));
            if (IS_DARK) {
                light += lamplight_in_smoke(place);
            }
            out_colour = vec4(display(light) * line, line);
            return;
        }
        // A piece of smoke, dust or spray: `colour` has its kind, a number of its own and the height of the ground.
        float round_it = length(on_sheet);
        if (round_it >= 1.0) {
            out_colour = vec4(0.0);
            return;
        }
        float cloud = billows(on_sheet * 1.3 + colour.g * 91.0, 2);
        float share = 1.0 - smoothstep(0.1, 1.0, round_it + 0.9 * (0.42 - cloud));
        // It ends softly on the ground.
        float cover = clamp(solid * share * smoothstep(0.0, 0.35, place.z - colour.b), 0.0, 1.0);
        // Much of a piece is too thin to be seen. It needs no light, of which the lamps' is dear.
        if (cover < 0.002) {
            out_colour = vec4(0.0);
            return;
        }
        vec3 right = normalize(cross(direction, vec3(0.0, 0.0, 1.0)));
        vec3 out_of = normalize(right * on_sheet.x + cross(right, direction) * on_sheet.y - direction * 0.7);
        vec3 own = colour.r < 0.5 ? vec3(0.62) : colour.r < 1.5 ? vec3(0.30, 0.24, 0.15) : colour.r < 2.5 ? vec3(0.52, 0.47, 0.38) : vec3(0.85);
        vec3 light = own * (frame.sunlight.rgb * (0.30 + 0.25 * dot(out_of, frame.sun.xyz)) + around(out_of));
        if (IS_DARK && cover > 0.01) {
            light += by_lamp(own) * lamplight_in_smoke(place);
        }
        light = mix(hazy(direction), light, exp(-far * frame.sun.w));
        out_colour = vec4(display(light) * cover, cover);
        return;
    }
    if (KIND == 2) {
        vec4 seen = glass(normal, -direction, colour.rgb, clamp(colour.a, 0.0, 1.0), sunny(place, normal, dot(normal, frame.sun.xyz), int(frame.detail.x)),
                          dot(across, across) + dot(down, down));
        float clear = exp(-far * frame.sun.w);
        // What it mirrors comes on top of what is behind it, so it isn't something dark by itself.
        seen.rgb = mix(hazy(direction) * seen.a, seen.rgb, clear);
        if (frame.rain.x > 0.0 && frame.inside.x > 0.0) {
            out_colour = rained_on(seen, place, direction, normal, pixel);
            return;
        }
        out_colour = vec4(fitted(seen.rgb), seen.a);
        return;
    }
    vec3 own = colour.rgb;
    float cover = 1.0;
#ifdef PHOTO
    float glass_share = 0.0;
    // No plant has the road's first sheet, so it stands for the water of a pond.
    bool is_pond = KIND == 3 && sheet == PLANTS;
#else
    const bool is_pond = false;
#endif
    if (KIND == 3 && !is_pond) {
#ifdef PHOTO
        vec4 seen = sheet < PLANTS ? texture(sheets, vec3(on_sheet, sheet)) : texture(plants, vec3(on_sheet, sheet - PLANTS));
        // Surfaces have their height there.
        seen.a = is_surface(sheet) ? 1.0 : seen.a;
        // 1 is a frame, 0.75 a pane, and below 0.5 there is a hole.
        glass_share = is_glazed(sheet) ? clamp(4.0 * (1.0 - seen.a), 0.0, 1.0) : 0.0;
#else
        vec4 seen = texture(sheets, vec3(on_sheet, sheet));
#endif
        own *= seen.rgb / AS_IT_IS;
#ifdef PHOTO
        // The other leaves have the colours of a brighter, simpler light.
        if (sheet < PLANTS && material == TB_MATERIAL_LEAVES) {
            own *= vec3(0.55, 0.46, 0.55);
        } else if (sheet < PLANTS) {
            own = bleached(place + frame.eye.xyz, normal, pixel, own);
        }
#endif
        // An edge is about a pixel wide, however large the hole is on the screen.
        cover = clamp((seen.a - 0.5) / max(fwidth(seen.a), 1e-3) + 0.5, 0.0, 1.0);
        if (material == TB_MATERIAL_LEAVES) {
            // The flat picture of a branch would be a streak from its edge.
            float seen_from = abs(dot(facing, direction)) / max(length(facing), 1e-12);
#ifdef PHOTO
            // Here whole trees are flat pictures, two across each other: the one that is seen better is enough.
            cover *= sheet < PLANTS ? smoothstep(0.06, 0.24, seen_from) : smoothstep(0.16, 0.42, seen_from);
#else
            cover *= smoothstep(0.06, 0.24, seen_from);
#endif
        }
        if (solid < 1.0) {
            // A tree that comes or goes. A fine grain fills the steps from one sample of the pixel to the next.
            float grain = fract(52.9829189 * fract(dot(gl_FragCoord.xy, vec2(0.06711056, 0.00583715))));
            cover *= clamp(solid * 1.25 + 0.25 * (grain - 1.0), 0.0, 1.0);
        }
        // Most of a branch's picture is holes, which need no light. No sample is written then.
        if (cover <= 0.0) {
#ifdef PHOTO
            discard;
#endif
            out_colour = vec4(0.0);
            return;
        }
#ifdef LEAVES
        gl_SampleMask[0] = covered(cover, gl_FragCoord.xy);
#endif
    }
    vec3 light;
    if (material == TB_MATERIAL_SKY) {
        light = clouded(sky(direction) + stars(direction, pixel_round), direction, 5) + sun_disc(direction);
#ifdef PHOTO
        if (has_photo() && frame.place.w > 0.0) {
            // The photograph has a meadow below its horizon, which would be a yellow line behind the sea.
            light = mix(photographed(normalize(vec3(direction.xy, 0.12)), 0.6), light, smoothstep(0.0, 0.012, direction.z));
        }
#endif
    } else if (material == TB_MATERIAL_GLOW) {
        light = far > LAND ? mix(own * frame.land.rgb, hazy(direction), frame.wet.y) : own;
#ifdef PHOTO
        if (far > LAND && has_photo() && frame.place.w > 0.0) {
            // Forests pale as the ground around them does. The hills behind them stand above the thickest haze, and what light
            // there is before them is bluer than the haze near the ground. It is blurred as before the sea.
            float high = smoothstep(7000.0, 12000.0, far);
            vec3 haze = mix(hazy(direction), photographed(normalize(vec3(direction.xy, 0.12)), 0.6) * vec3(0.72, 0.83, 0.96), high);
            light = mix(haze, light, exp(-far * frame.sun.w * mix(1.0, 0.45, high)));
        }
#endif
#ifdef PHOTO
    } else if (KIND == 0 && material == TB_MATERIAL_WATER) {
        // The edge of a cloud in the haze would be a line down the whole sea, so that is blurred here.
        vec3 haze = has_photo() ? photographed(normalize(vec3(direction.xy, 0.12)), 0.6) : hazy(direction);
        light = mix(haze, sea(place + frame.place.xyz, max(on_sheet.x, on_sheet.y), direction, own, to_right, to_below), exp(-far * frame.sun.w));
#endif
    } else if (is_pond || (KIND == 0 && material == TB_MATERIAL_WATER)) {
        light = mix(hazy(direction), water(place + frame.eye.xyz, direction, own, to_right, to_below), exp(-far * frame.sun.w));
        if (is_pond) {
            // It mirrors the forest round it more than the sky.
            light *= vec3(0.42, 0.50, 0.42);
        }
#ifdef PHOTO
    } else if (KIND == 3 && material != TB_MATERIAL_LEAVES && frame.place.w > 0.0 && is_surface(sheet) && sheet >= PLANTS + TB_SCAN_FIRST) {
        uint scan = sheet - PLANTS;
        Look look = lay_surface(scan, on_sheet, to_right, to_below, road_right, road_below, pixel, normal);
        float sun = sunny(place, normal, dot(normal, frame.sun.xyz), 2);
        Surface it = Surface(normal, -direction, own, clamp(colour.a, 0.0, 1.0), sun, look, dot(across, across) + dot(down, down));
        light = scan == TB_SCAN_GLASS ? pane(it) : lit(it);
        light = mix(hazy(direction), light + by_lamp(own) * lamplight(place, normal, 1.0), exp(-far * frame.sun.w));
        of_sky *= exp(-far * frame.sun.w);
#endif
    } else if (KIND == 3) {
#ifdef PHOTO
        shines_through = material == TB_MATERIAL_LEAVES ? 0.38 : 0.0;
#endif
        light = lit_leaf(place, normal, own, clamp(colour.a, 0.0, 1.0));
#ifdef PHOTO
        if (glass_share > 0.0) {
            // Its picture has what is behind the pane.
            Look look = Look(scan_of(TB_SCAN_GLASS).rough, 0.0, 1.0, 0.0);
            float dull = of_sky, sun = sunny(place, normal, dot(normal, frame.sun.xyz), 2);
            vec3 mirroring = pane(Surface(normal, -direction, own, clamp(colour.a, 0.0, 1.0), sun, look, dot(across, across) + dot(down, down)));
            light = mix(light, mirroring, glass_share);
            of_sky = dull * (1.0 - glass_share);
        }
#endif
        light = mix(hazy(direction), light, exp(-far * frame.sun.w));
#ifdef PHOTO
        of_sky *= exp(-far * frame.sun.w);
#endif
    } else {
        // An unknown number looks like the last material.
        uint kind = min(material, uint(TB_MATERIAL_COUNT - 1));
        Look look = look_of(kind);
        vec3 at = place + frame.eye.xyz, flat_normal = normal;
#ifdef PHOTO
        bool is_scanned = KIND == 0 && has_scan(kind, sheet, over);
        bool is_pane = is_scanned && sheet == TB_SCAN_GLASS;
        if (is_pane) {
            look = Look(scan_of(sheet).rough, 0.0, 1.0, 0.0);
        } else if (is_scanned) {
            // See EAVES in game/scenery/src/all/facade.rs.
            float eaves = on_sheet.y < -500.0 ? max(-1000.0 - on_sheet.y, 0.0) : -1.0;
            lay_scan(sheet, place, at, to_right, to_below, facet, pixel, clamp(colour.a, 0.0, 1.0), eaves, own, normal, look);
        } else
#else
        const bool is_scanned = false;
#endif
        if (!woven(kind, at, to_right, to_below, own, normal, look.rough)) {
            own *= speckle(kind, at, pixel);
        }
        if (KIND == 0 && !is_scanned) {
#ifdef PHOTO
            float land = kind == TB_MATERIAL_GRASS || kind == TB_MATERIAL_PAVING ? 1.0 : 0.0; // how much of what is here the map of the land may cover
#endif
            switch (kind) {
#ifdef PHOTO
                case TB_MATERIAL_ASPHALT:
                    wear_road(on_sheet, road_right, road_below, at, pixel, sheet == TB_MATERIAL_RUBBER ? clamp(over, 0.0, 1.0) : 0.0, own, look.rough);
                    break;
                case TB_MATERIAL_KERB: wear_kerb(at, pixel, own, look.rough); break;
                case TB_MATERIAL_GRAVEL: sift(at, pixel, own); break;
                case TB_MATERIAL_STEEL: weather(at, flat_normal, pixel, true, own, look.rough); break;
                case TB_MATERIAL_PLAIN:
                    // Plaster. What is painted otherwise may be on a car, which moves.
                    if (min(own.r, min(own.g, own.b)) > 0.55) {
                        weather(at, flat_normal, pixel, false, own, look.rough);
                    }
                    break;
                case TB_MATERIAL_RUBBER:
                    if (on_sheet == vec2(0.0)) {
                        wear_tyre(at, flat_normal, pixel, own, look.rough);
                    }
                    break;
#else
                case TB_MATERIAL_ASPHALT: lay_road(on_sheet, pixel_on, own); break;
#endif
                case TB_MATERIAL_GRASS:
                    mow(on_sheet, pixel_on, own);
#ifdef PHOTO
                    grow(at, to_right, to_below, pixel, colour.a, own);
                    // Blades stand every way: seen from low down, a lawn doesn't mirror the sky.
                    look.shine = 0.0;
#endif
                    break;
                case TB_MATERIAL_CONCRETE:
                    set_blocks(on_sheet, pixel_on, own);
#ifdef PHOTO
                    weather(at, flat_normal, pixel, false, own, look.rough);
#endif
                    break;
                case TB_MATERIAL_PAVING: lay_slabs(at.xy, pixel, own); break;
                default: break;
            }
            if (over > 0.0 && sheet == TB_MATERIAL_RUBBER) {
                lay_rubber(on_sheet, pixel_on, over, own, look.rough);
            } else if (over > 0.0) {
                float much = ragged(over, at, pixel);
                if (much > 0.0) {
                    uint second = min(sheet, uint(TB_MATERIAL_COUNT - 1));
                    vec3 colour_there = colour_over(second), normal_there = flat_normal;
                    Look there = look_of(second);
                    if (!woven(second, at, to_right, to_below, colour_there, normal_there, there.rough)) {
                        colour_there *= speckle(second, at, pixel);
                    }
                    own = mix(own, colour_there, much);
                    normal = normalize(mix(normal, normal_there, much));
                    look.rough = mix(look.rough, there.rough, much);
                    look.shine = mix(look.shine, there.shine, much);
#ifdef PHOTO
                    land = mix(land, second == TB_MATERIAL_GRASS || second == TB_MATERIAL_PAVING ? 1.0 : 0.0, much);
#endif
                }
            }
#ifdef PHOTO
            if (land > 0.0 && map_of_land() > 0) {
                lay_land(land, place, at, to_right, to_below, pixel, own, normal, look);
            }
#endif
        }
        if (KIND == 0 && frame.wet.x > 0.0) {
            if (kind == TB_MATERIAL_RUBBER && on_sheet.y > 0.0) {
                cut_tread(on_sheet, pixel_on, own, look);
            }
            moisten(kind, at, on_sheet, flat_normal, pixel, own, normal, look);
        }
        float open = clamp(colour.a, 0.0, 1.0) * beside_cars(place, normal);
        float sun = sunny(place, normal, dot(normal, frame.sun.xyz), int(frame.detail.x));
        Surface it = Surface(normal, -direction, own, open, sun, look, dot(across, across) + dot(down, down));
#ifdef PHOTO
        light = is_pane ? pane(it) : lit(it);
#else
        light = lit(it);
#endif
        light += by_lamp(own) * (1.0 - look.metal) * lamplight(place, normal, thrown_back(kind));
        if (KIND == 0 && frame.rain.x > 0.0 && flat_normal.z > 0.8 && (kind == TB_MATERIAL_ASPHALT || kind == TB_MATERIAL_LINE || kind == TB_MATERIAL_KERB
            || kind == TB_MATERIAL_CONCRETE || kind == TB_MATERIAL_PAVING)) {
            light = mix(light, 0.65 * around(vec3(0.0, 0.0, 1.0)) + 2.0 * light, 0.5 * open * splashes(at.xy, seen_from));
        }
        if (IS_DARK && kind == TB_MATERIAL_LANTERN) {
            // It outshines the light on it.
            light += own * mix(vec3(1.0), vec3(1.0, 0.66, 0.34), on_sheet.y) * (frame.pools.w * (on_sheet.x > 0.0 ? on_sheet.x : 1.0));
        }
        light = mix(hazy(direction), light, exp(-far * frame.sun.w));
#ifdef PHOTO
        of_sky *= exp(-far * frame.sun.w);
#endif
    }
    float share = KIND == 1 ? clamp(solid, 0.0, 1.0) : 1.0;
#ifdef PHOTO
    // The blending leaves a see-through surface's alpha out of the image, which keeps that of what is behind it.
    out_colour = KIND == 1 ? vec4(display(light) * share, share) : vec4(display(light), of_sky);
#else
    out_colour = vec4(dithered(display(light), gl_FragCoord.xy) * share, KIND == 3 ? cover : share);
#endif
}
