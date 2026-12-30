// How much the GPU is asked to do: the level of quality, and how large the world is drawn before it fills the image.
//
// What is wanted and what is in use are apart. New images are made before the old ones go, so a change for which there is
// no memory leaves everything as it was. Without memory for the start, or for a new size of the window, the level falls.
#include "gfx_internal.h"

static const TbLevel LEVELS[] = {
    [TB_QUALITY_LOW] = {.map_side = 1024, .map_mask = 1u << 0 | 1u << 2 | 1u << 3, .map_samples = 1, .grain = false},
    [TB_QUALITY_MEDIUM] = {.map_side = 2048, .map_mask = 15u, .map_samples = 3, .grain = true},
    [TB_QUALITY_HIGH] = {.map_side = 3072, .map_mask = 15u, .map_samples = 4, .grain = true},
    [TB_QUALITY_PHOTO] = {.map_side = 3072, .map_mask = 15u, .map_samples = 4, .grain = true},
};

#define MIN_SCALE 50u
#define MAX_SCALE 100u
#define LOW_SCALE 70u // of the lowest level, if it is left to us

const TbLevel *tb_gfx_level(void) {
    return &LEVELS[tb_gfx.used.quality];
}

bool tb_gfx_is_photo(void) {
    return tb_gfx.used.quality == TB_QUALITY_PHOTO;
}

static const char *name_of(uint32_t quality) {
    return quality == TB_QUALITY_LOW ? "low" : quality == TB_QUALITY_MEDIUM ? "medium" : "high";
}

// A card whose memory is full can draw to the computer's, but far too slowly. So a level above the lowest counts as one
// that doesn't fit then. The lowest takes what it gets, since there is nothing below it.
TbMemory tb_gfx_level_memory(void) {
    return tb_gfx.is_discrete && tb_gfx.used.quality > TB_QUALITY_LOW ? TB_MEMORY_CARD : TB_MEMORY_GPU;
}

static uint32_t scale_for(uint32_t quality) {
    if (tb_gfx.asked.scale != 0) {
        return tb_gfx.asked.scale;
    }
    return quality == TB_QUALITY_LOW ? LOW_SCALE : MAX_SCALE;
}

static bool can_be_photo(void) {
    return !tb_vr_is_open() && tb_gfx.samples == VK_SAMPLE_COUNT_4_BIT;
}

// Whether the quality "photo" is asked for and still being made. An image without a window waits for it instead.
static bool awaits_photo(void) {
    return tb_gfx.asked.quality == TB_QUALITY_PHOTO && tb_gfx.window && can_be_photo() && !tb_gfx_photo_is_ready() && !tb_gfx_photo_has_failed();
}

// With numbers in place of "automatic".
TbSettings tb_gfx_settings_wanted(void) {
    uint32_t quality = tb_gfx.asked.quality;
    if (quality == TB_QUALITY_AUTO) {
        quality = tb_gfx.is_discrete ? TB_QUALITY_MEDIUM : TB_QUALITY_LOW;
    }
    if (quality == TB_QUALITY_PHOTO && !can_be_photo()) {
        quality = TB_QUALITY_HIGH;
    }
    return (TbSettings){quality, scale_for(quality)};
}

// What can be in use now: the same, but while the quality "photo" is being made, the one before.
static TbSettings settings_now(void) {
    if (!awaits_photo()) {
        return tb_gfx_settings_wanted();
    }
    const uint32_t quality = tb_gfx.used.quality != TB_QUALITY_AUTO ? tb_gfx.used.quality : TB_QUALITY_HIGH;
    return (TbSettings){quality, scale_for(quality)};
}

static bool same(TbSettings a, TbSettings b) {
    return a.quality == b.quality && a.scale == b.scale;
}

bool tb_gfx_settings_lack_memory(void) {
    const TbSettings wanted = tb_gfx_settings_wanted();
    return same(wanted, tb_gfx.refused) && !same(wanted, tb_gfx.used);
}

int32_t tb_gfx_graphics_set(uint32_t quality, uint32_t scale) {
    if (!tb_gfx.initialised) {
        return TB_ERR_STATE;
    }
    if (tb_gfx.lost) {
        return TB_ERR_DEVICE_LOST;
    }
    if (quality > TB_QUALITY_PHOTO || (scale != 0 && (scale < MIN_SCALE || scale > MAX_SCALE))) {
        return TB_ERR_ARGUMENT;
    }
    tb_gfx.asked = (TbSettings){quality, scale};
    tb_gfx_photo_forget();
    tb_gfx.refused = (TbSettings){0}; // so a wish that failed is tried again
    return TB_OK;
}

VkExtent2D tb_gfx_world_extent(VkExtent2D extent) {
    uint32_t width = (extent.width * tb_gfx.used.scale + 50) / 100, height = (extent.height * tb_gfx.used.scale + 50) / 100;
    return (VkExtent2D){width > 0 ? width : 1, height > 0 ? height : 1};
}

int32_t tb_gfx_settings_init(void) {
    tb_gfx.used = settings_now();
    int32_t code = tb_gfx_maps_create(tb_gfx_level()->map_side, &tb_gfx.maps);
    return code == TB_ERR_GRAPHICS ? tb_gfx_settings_lower() : code;
}

int32_t tb_gfx_settings_lower(void) {
    int32_t code = tb_gfx_wait(tb_gfx.submitted, TB_FRAME_TIMEOUT);
    if (code != TB_OK) {
        return code;
    }
    code = TB_ERR_GRAPHICS;
    while (code == TB_ERR_GRAPHICS && tb_gfx.used.quality > TB_QUALITY_LOW) {
        tb_gfx.used.quality--;
        tb_gfx.used.scale = scale_for(tb_gfx.used.quality);
        tb_log("not enough graphics memory, so the quality is %s", name_of(tb_gfx.used.quality));
        tb_gfx.refused = tb_gfx_settings_wanted();
        tb_gfx_maps_destroy(&tb_gfx.maps); // first, since the memory is needed
        code = tb_gfx_maps_create(tb_gfx_level()->map_side, &tb_gfx.maps);
    }
    if (code == TB_OK) {
        tb_gfx_frame_bind();
    }
    return code;
}

int32_t tb_gfx_settings_apply(void) {
    if (tb_gfx.maps.side == 0) { // the last attempt to go lower failed
        int32_t code = tb_gfx_maps_create(tb_gfx_level()->map_side, &tb_gfx.maps);
        if (code != TB_OK) {
            return code;
        }
        tb_gfx_frame_bind();
    }
    if (awaits_photo()) {
        const int32_t code = tb_gfx_photo_advance();
        if (code == TB_ERR_GRAPHICS) {
            tb_gfx.refused = tb_gfx_settings_wanted();
            tb_log("the graphics settings stay as they were");
        } else if (code != TB_OK) {
            return code;
        }
    }
    const TbSettings wanted = settings_now(), before = tb_gfx.used;
    if (same(wanted, before) || same(wanted, tb_gfx.refused)) {
        return TB_OK;
    }
    // Frames under way may use what goes. If they take too long, all stays, and the next image tries again.
    int32_t code = tb_gfx_wait(tb_gfx.submitted, TB_FRAME_TIMEOUT);
    if (code != TB_OK) {
        return code;
    }
    tb_gfx.used = wanted;
    const uint32_t side = tb_gfx_level()->map_side;
    const bool new_maps = side != tb_gfx.maps.side;
    const bool new_look = (wanted.quality == TB_QUALITY_PHOTO) != (before.quality == TB_QUALITY_PHOTO);
    const bool new_attachments = (wanted.scale != before.scale || new_look) && tb_gfx.chain.handle != VK_NULL_HANDLE;
    TbMaps maps = {0};
    TbAttachments attachments = {0};
    if (tb_gfx_is_photo()) {
        code = tb_gfx_photo_prepare();
    }
    if (code == TB_OK && new_maps) {
        code = tb_gfx_maps_create(side, &maps);
    }
    if (code == TB_OK && new_attachments) {
        code = tb_gfx_attachments_create(tb_gfx.chain.extent, tb_gfx_level_memory(), &attachments);
    }
    if (code != TB_OK) {
        tb_gfx_maps_destroy(&maps);
        tb_gfx.used = before;
        tb_gfx.refused = wanted;
        tb_log("the graphics settings stay as they were");
        return code == TB_ERR_GRAPHICS ? TB_OK : code;
    }
    if (new_maps) {
        tb_gfx_maps_destroy(&tb_gfx.maps);
        tb_gfx.maps = maps;
        tb_gfx_frame_bind();
    }
    if (new_attachments) {
        tb_gfx_attachments_destroy(&tb_gfx.chain.attachments);
        tb_gfx.chain.attachments = attachments;
    }
    return TB_OK;
}
