#include "gfx_internal.h"
#include <SDL3/SDL_vulkan.h>

TbGfx tb_gfx;

static int32_t init(SDL_Window *window, const TbConfig *config, const char *shader_dir) {
    tb_gfx_validation_reset();
    tb_gfx = (TbGfx){
        .window = window,
        .validation = (config->flags & TB_INIT_VALIDATION) != 0,
        .vsync = (config->flags & TB_INIT_VSYNC) != 0,
    };
    int32_t code = tb_gfx_device_init();
    if (code == TB_OK) {
        code = tb_gfx_shaders_load(shader_dir);
    }
    if (code == TB_OK) {
        code = tb_gfx_pipeline_init();
    }
    // Offscreen images use the format of the window, so that both share the pipelines.
    VkFormat format = VK_FORMAT_R8G8B8A8_SRGB;
    if (code == TB_OK && window) {
        code = tb_gfx_surface_format(&format);
    }
    if (code == TB_OK) {
        code = tb_gfx_pipeline_set_format(format);
    }
    if (code == TB_OK) {
        code = tb_gfx_resource_init();
    }
    if (code == TB_OK && window) {
        code = tb_gfx_chain_init();
    }
    if (code == TB_OK && tb_vr_is_open()) {
        code = tb_vr_images_create();
    }
    if (code != TB_OK) {
        tb_gfx_shutdown();
        return code;
    }
    tb_gfx.initialised = true;
    return TB_OK;
}

int32_t tb_gfx_init(SDL_Window *window, const TbConfig *config, const char *shader_dir) {
    if (tb_gfx.initialised) {
        return TB_ERR_STATE;
    }
    const bool has_headset = window && (config->flags & TB_INIT_VR) != 0 && tb_vr_open();
    int32_t code = init(window, config, shader_dir);
    if (code != TB_OK && has_headset) {
        // What a headset's software makes may not do for the game. Then all of it is made anew the usual way.
        tb_log("no headset then, so it starts again without one");
        tb_vr_refuse(TB_VR_WHY_GRAPHICS);
        code = init(window, config, shader_dir);
    }
    return code;
}

// Also cleans up after an init that failed half way.
void tb_gfx_shutdown(void) {
    if (tb_gfx.device) {
        if (tb_gfx_wait(tb_gfx.submitted, TB_GPU_TIMEOUT) == TB_SKIPPED) {
            // Nothing may be freed while the GPU uses it, and vkDeviceWaitIdle could block for ever.
            // The process is about to end, and the driver cleans up then.
            tb_log("the GPU is stuck, so its objects are left to the driver");
            tb_gfx_photo_abandon(); // its thread reads what goes now
            tb_gfx = (TbGfx){0};
            return;
        }
        (void)vkDeviceWaitIdle(tb_gfx.device); // in case that wait failed for another reason
    }
    // The session uses the device, so it goes first.
    const bool is_free = tb_vr_shutdown();
    if (tb_gfx.device) {
        tb_gfx_chain_shutdown();
        tb_gfx_resource_shutdown();
        tb_gfx_offscreen_free();
        tb_gfx_pipeline_shutdown();
    }
    tb_gfx_device_shutdown(is_free);
    tb_gfx = (TbGfx){0};
}

void tb_gfx_window_changed(void) {
    tb_gfx.window_changed = true;
}

int32_t tb_gfx_provoke_validation(void) {
    if (!tb_gfx.initialised || !tb_gfx.validation) {
        return TB_ERR_STATE;
    }
    if (tb_gfx.lost) {
        return TB_ERR_DEVICE_LOST;
    }
    // Resetting no fences is invalid (the count has to be above 0), but there is nothing to do wrong.
    const VkFence none = VK_NULL_HANDLE;
    (void)vkResetFences(tb_gfx.device, 0, &none);
    return TB_OK;
}

void tb_gfx_stats(TbStats *out) {
    out->frames = tb_gfx.frames_presented;
    out->skipped_frames = tb_gfx.frames_skipped;
    out->swapchains_created = tb_gfx.chains_created;
    out->validation_errors = tb_gfx_validation_errors(); // still there after a shutdown
    out->width = tb_gfx.chain.extent.width;
    out->height = tb_gfx.chain.extent.height;
    out->timed_images = tb_gfx.times.images;
    out->image_ns = tb_gfx.times.image;
    out->world_ns = tb_gfx.times.world;
    out->shadows_ns = tb_gfx.times.shadows;
    out->display_ns = tb_gfx.times.display;
    if (tb_gfx.initialised) {
        const TbSettings wanted = tb_gfx_settings_wanted();
        out->wanted_quality = wanted.quality;
        out->quality = tb_gfx.used.quality;
        out->scale = tb_gfx.used.scale;
        out->lacks_memory = tb_gfx_settings_lack_memory();
    }
}
