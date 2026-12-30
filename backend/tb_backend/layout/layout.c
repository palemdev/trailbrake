// The sizes and offsets of the interface's structs, the flags of a draw and the numbers of the materials, in the order of tb_backend's layout.rs.
#include "tb_backend.h"

#define SIZE(type) sizeof(type)
#define AT(type, field) offsetof(type, field)

static const uint64_t TABLE[] = {
    SIZE(TbConfig), AT(TbConfig, width), AT(TbConfig, height), AT(TbConfig, flags), AT(TbConfig, audio_rate),

    SIZE(TbEvent), AT(TbEvent, time_ns), AT(TbEvent, kind), AT(TbEvent, device), AT(TbEvent, a), AT(TbEvent, b),
    AT(TbEvent, x), AT(TbEvent, y),

    SIZE(TbStats), AT(TbStats, frames), AT(TbStats, skipped_frames), AT(TbStats, swapchains_created),
    AT(TbStats, validation_errors), AT(TbStats, audio_underruns), AT(TbStats, width), AT(TbStats, height),
    AT(TbStats, timed_images), AT(TbStats, image_ns), AT(TbStats, world_ns), AT(TbStats, shadows_ns),
    AT(TbStats, display_ns), AT(TbStats, wanted_quality), AT(TbStats, quality),
    AT(TbStats, scale), AT(TbStats, lacks_memory),

    SIZE(TbWheelAxes), AT(TbWheelAxes, device), AT(TbWheelAxes, age_ns), AT(TbWheelAxes, axes),
    TB_MAX_WHEELS * sizeof(TbWheelAxes),

    SIZE(TbWheelAbout), AT(TbWheelAbout, vendor), AT(TbWheelAbout, product), AT(TbWheelAbout, axes),
    AT(TbWheelAbout, buttons), AT(TbWheelAbout, is_wheel), AT(TbWheelAbout, has_force), AT(TbWheelAbout, name_length),
    AT(TbWheelAbout, name),

    SIZE(TbWheelStats), AT(TbWheelStats, rounds), AT(TbWheelStats, late_rounds), AT(TbWheelStats, sends),
    AT(TbWheelStats, longest_gap_ns), AT(TbWheelStats, longest_send_ns), AT(TbWheelStats, force),
    AT(TbWheelStats, send_every_ms),

    SIZE(TbComputer), AT(TbComputer, card_length), AT(TbComputer, driver_length), AT(TbComputer, processor_length), AT(TbComputer, threads),
    AT(TbComputer, memory_mb), AT(TbComputer, card), AT(TbComputer, driver), AT(TbComputer, processor),

    SIZE(TbVertex), AT(TbVertex, position), AT(TbVertex, colour), AT(TbVertex, place),
    AT(TbVertex, packed_normal), AT(TbVertex, surface),

    SIZE(TbLineVertex), AT(TbLineVertex, position), AT(TbLineVertex, colour),

    SIZE(TbDraw), AT(TbDraw, transform), AT(TbDraw, tint), AT(TbDraw, mesh), AT(TbDraw, flags),

    SIZE(TbQuad), AT(TbQuad, x), AT(TbQuad, y), AT(TbQuad, w), AT(TbQuad, h), AT(TbQuad, u0), AT(TbQuad, v0),
    AT(TbQuad, u1), AT(TbQuad, v1), AT(TbQuad, colour), AT(TbQuad, texture), AT(TbQuad, flags),

    SIZE(TbLight), AT(TbLight, sun_direction), AT(TbLight, haze_density), AT(TbLight, sun_colour), AT(TbLight, tree_line),
    AT(TbLight, horizon), AT(TbLight, middle), AT(TbLight, zenith), AT(TbLight, glow), AT(TbLight, from_above),
    AT(TbLight, from_below), AT(TbLight, trees), AT(TbLight, eye), AT(TbLight, maps),
    AT(TbLight, cars), AT(TbLight, car_sizes), AT(TbLight, land), AT(TbLight, clouds), AT(TbLight, wetness), AT(TbLight, veil),
    AT(TbLight, puddles), AT(TbLight, puddle_depths),
    AT(TbLight, lamps), AT(TbLight, pools), AT(TbLight, pool_place), AT(TbLight, shine), AT(TbLight, stars), AT(TbLight, inside),
    AT(TbLight, photo), AT(TbLight, place), AT(TbLight, scans), AT(TbLight, wear), AT(TbLight, rain),

    SIZE(TbCamera), AT(TbCamera, view_projection), AT(TbCamera, clear_colour), AT(TbCamera, light),

    SIZE(TbMirror), AT(TbMirror, camera), AT(TbMirror, place),

    SIZE(TbSide), AT(TbSide, view_projection), AT(TbSide, draws),

    SIZE(TbEye), AT(TbEye, view_projection), AT(TbEye, place),

    SIZE(TbHeadset), AT(TbHeadset, eyes), AT(TbHeadset, seat), AT(TbHeadset, pane), AT(TbHeadset, pane_width),
    AT(TbHeadset, pane_height), AT(TbHeadset, flags), TB_PANE_HAS_WORLD,

    SIZE(TbVrState), AT(TbVrState, seen_in_ns), AT(TbVrState, period_ns), AT(TbVrState, frames), AT(TbVrState, late),
    AT(TbVrState, longest_wait_ns), AT(TbVrState, state), AT(TbVrState, why), AT(TbVrState, has_frame),
    AT(TbVrState, eye_width), AT(TbVrState, eye_height),

    SIZE(TbVrEye), AT(TbVrEye, place), AT(TbVrEye, turn), AT(TbVrEye, sides),

    TB_DRAW_MAP_NEAR, TB_DRAW_MAP_MIDDLE, TB_DRAW_MAP_FAR, TB_DRAW_UNSEEN, TB_DRAW_GHOST, TB_DRAW_GLASS,
    TB_DRAW_MAP_CABIN, TB_DRAW_LEAVES,

    TB_MATERIAL_PLAIN, TB_MATERIAL_GLOW, TB_MATERIAL_PAINT, TB_MATERIAL_PLASTIC, TB_MATERIAL_RUBBER, TB_MATERIAL_METAL,
    TB_MATERIAL_GLASS, TB_MATERIAL_ASPHALT, TB_MATERIAL_LINE, TB_MATERIAL_KERB, TB_MATERIAL_CONCRETE, TB_MATERIAL_GRAVEL,
    TB_MATERIAL_GRASS, TB_MATERIAL_LEAVES, TB_MATERIAL_STEEL, TB_MATERIAL_SKY, TB_MATERIAL_DIRT, TB_MATERIAL_NET,
    TB_MATERIAL_WATER, TB_MATERIAL_PAVING, TB_MATERIAL_LANTERN,

    TB_QUALITY_LOW, TB_QUALITY_MEDIUM, TB_QUALITY_HIGH, TB_QUALITY_PHOTO,

    TB_IMAGES_COLOUR, TB_IMAGES_NORMAL, TB_IMAGES_SHEET, TB_IMAGES_POOLS, TB_IMAGES_SKY, TB_IMAGES_PLANTS,
};

uint64_t tb_layout_count(void);
uint64_t tb_layout_at(uint64_t index);

uint64_t tb_layout_count(void) {
    return sizeof TABLE / sizeof TABLE[0];
}

// 2^64 - 1 past the end.
uint64_t tb_layout_at(uint64_t index) {
    return index < tb_layout_count() ? TABLE[index] : UINT64_MAX;
}
