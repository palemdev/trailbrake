#include "gfx_internal.h"
#include <SDL3/SDL_vulkan.h>

int32_t tb_gfx_image_set_create(VkImageView view, VkDescriptorSet *out) {
    const VkDescriptorSetAllocateInfo info = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
        .descriptorPool = tb_gfx.world_pool,
        .descriptorSetCount = 1,
        .pSetLayouts = &tb_gfx.set_layout,
    };
    VkResult result = vkAllocateDescriptorSets(tb_gfx.device, &info, out);
    if (result != VK_SUCCESS) {
        *out = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkAllocateDescriptorSets");
    }
    const VkDescriptorImageInfo image = {
        .imageView = view,
        .imageLayout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    };
    const VkWriteDescriptorSet write = {
        .sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
        .dstSet = *out,
        .descriptorCount = 1,
        .descriptorType = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
        .pImageInfo = &image,
    };
    vkUpdateDescriptorSets(tb_gfx.device, 1, &write, 0, NULL);
    return TB_OK;
}

int32_t tb_gfx_attachments_create(VkExtent2D final, TbMemory memory, TbAttachments *out) {
    const VkExtent2D extent = tb_gfx_world_extent(final);
    *out = (TbAttachments){.extent = extent, .is_photo = tb_gfx_is_photo()};
    const VkImageUsageFlags kept = out->is_photo ? VK_IMAGE_USAGE_SAMPLED_BIT : VK_IMAGE_USAGE_TRANSIENT_ATTACHMENT_BIT;
    int32_t code = TB_OK;
    if (tb_gfx.used.scale < 100) {
        code = tb_gfx_image_create(extent, tb_gfx.format, VK_SAMPLE_COUNT_1_BIT,
                                   VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT,
                                   VK_IMAGE_ASPECT_COLOR_BIT, memory, &out->world);
        if (code == TB_OK) {
            code = tb_gfx_image_set_create(out->world.view, &out->world_set);
        }
    }
    if (code == TB_OK && tb_gfx.samples != VK_SAMPLE_COUNT_1_BIT) {
        code = tb_gfx_image_create(extent, out->is_photo ? TB_WIDE_FORMAT : tb_gfx.format, tb_gfx.samples,
                                   VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | kept,
                                   VK_IMAGE_ASPECT_COLOR_BIT, memory, &out->colour);
    }
    if (code == TB_OK) {
        code = tb_gfx_image_create(
            extent, VK_FORMAT_D32_SFLOAT, tb_gfx.samples,
            VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT | kept,
            VK_IMAGE_ASPECT_DEPTH_BIT, memory, &out->depth);
    }
    if (code == TB_OK && out->is_photo) {
        code = tb_gfx_photo_images_create(out, memory);
    }
    if (code != TB_OK) {
        tb_gfx_attachments_destroy(out);
    }
    return code;
}

void tb_gfx_attachments_destroy(TbAttachments *attachments) {
    tb_gfx_image_destroy(&attachments->colour);
    tb_gfx_image_destroy(&attachments->depth);
    tb_gfx_image_destroy(&attachments->world);
    tb_gfx_photo_images_destroy(&attachments->photo);
    if (attachments->world_set) {
        (void)vkFreeDescriptorSets(tb_gfx.device, tb_gfx.world_pool, 1, &attachments->world_set);
    }
    *attachments = (TbAttachments){0};
}

// ---- Surface ---------------------------------------------------------------------------------

int32_t tb_gfx_surface_create(void) {
    if (!SDL_Vulkan_CreateSurface(tb_gfx.window, tb_gfx.instance, NULL, &tb_gfx.surface)) {
        tb_gfx.surface = VK_NULL_HANDLE;
        tb_log("SDL_Vulkan_CreateSurface: %s", SDL_GetError());
        return TB_ERR_GRAPHICS;
    }
    return TB_OK;
}

// Logged once, as every frame gets here if the compositor is gone for good.
static void note_surface_lost(const char *what) {
    tb_gfx.surface_lost = true;
    if (!tb_gfx.surface_loss_logged) {
        tb_log("%s: surface lost, making a new one", what);
    }
    tb_gfx.surface_loss_logged = true;
}

// An 8-bit sRGB format that the surface takes, and the headset if there is one. Keeps the current one if it can.
int32_t tb_gfx_surface_format(VkFormat *out) {
    VkSurfaceFormatKHR formats[128];
    uint32_t count = 128;
    VkResult result = vkGetPhysicalDeviceSurfaceFormatsKHR(tb_gfx.physical, tb_gfx.surface, &count, formats);
    if (result == VK_ERROR_SURFACE_LOST_KHR) {
        note_surface_lost("vkGetPhysicalDeviceSurfaceFormatsKHR");
        return TB_ERR_GRAPHICS;
    }
    if (result != VK_SUCCESS && result != VK_INCOMPLETE) {
        return tb_gfx_fail(result, "vkGetPhysicalDeviceSurfaceFormatsKHR");
    }
    VkFormat found = VK_FORMAT_UNDEFINED;
    for (uint32_t i = 0; i < count; i++) {
        VkFormat format = formats[i].format;
        if ((format != VK_FORMAT_B8G8R8A8_SRGB && format != VK_FORMAT_R8G8B8A8_SRGB) ||
            formats[i].colorSpace != VK_COLOR_SPACE_SRGB_NONLINEAR_KHR) {
            continue;
        }
        if (tb_vr_is_open() && !tb_vr_has_format(format)) {
            continue; // both draw with the same pipelines
        }
        if (found == VK_FORMAT_UNDEFINED || format == tb_gfx.format) {
            found = format;
        }
    }
    if (found == VK_FORMAT_UNDEFINED) {
        tb_log("the window has no 8-bit sRGB format");
        return TB_ERR_GRAPHICS;
    }
    *out = found;
    return TB_OK;
}

// ---- Swapchain -------------------------------------------------------------------------------

// Only for a chain that neither the GPU nor the compositor uses.
static void chain_destroy(TbChain *chain) {
    for (uint32_t i = 0; i < TB_MAX_SWAPCHAIN_IMAGES; i++) {
        vkDestroyImageView(tb_gfx.device, chain->views[i], NULL);
    }
    vkDestroySwapchainKHR(tb_gfx.device, chain->handle, NULL);
    for (uint32_t i = 0; i < TB_MAX_SWAPCHAIN_IMAGES; i++) {
        vkDestroySemaphore(tb_gfx.device, chain->rendered[i], NULL);
        vkDestroyFence(tb_gfx.device, chain->presented[i], NULL);
    }
    vkDestroyFence(tb_gfx.device, chain->acquired, NULL);
    tb_gfx_attachments_destroy(&chain->attachments);
    *chain = (TbChain){0};
}

static uint64_t time_left(uint64_t deadline) {
    uint64_t now = SDL_GetTicksNS();
    return now < deadline ? deadline - now : 0;
}

// Waits until nothing uses a retired chain. TB_SKIPPED if the time is up.
static int32_t chain_wait(TbChain *chain, uint64_t timeout_ns) {
    uint64_t deadline = SDL_GetTicksNS() + timeout_ns;
    int32_t code = tb_gfx_wait(chain->serial, timeout_ns);
    if (code != TB_OK) {
        return code;
    }
    VkFence fences[TB_MAX_SWAPCHAIN_IMAGES + 1];
    uint32_t count = 0;
    if (chain->acquiring) {
        fences[count++] = chain->acquired;
    }
    for (uint32_t i = 0; i < chain->image_count; i++) {
        if (chain->presenting[i]) {
            fences[count++] = chain->presented[i];
        }
    }
    if (count > 0) {
        VkResult result = vkWaitForFences(tb_gfx.device, count, fences, VK_TRUE, time_left(deadline));
        if (result == VK_TIMEOUT) {
            return TB_SKIPPED;
        }
        if (result != VK_SUCCESS) {
            return tb_gfx_fail(result, "vkWaitForFences");
        }
    }
    if (!tb_gfx.swapchain_maintenance) {
        // Without present fences, an idle queue is the best sign that presenting is over. The queue has
        // no work left that could wait for anything, so this doesn't block.
        VkResult result = vkQueueWaitIdle(tb_gfx.queue);
        if (result != VK_SUCCESS) {
            return tb_gfx_fail(result, "vkQueueWaitIdle");
        }
    }
    return TB_OK;
}

// Destroys retired chains, oldest first, while they are idle. Waits for each one for up to `timeout_ns`.
static int32_t retired_collect(uint64_t timeout_ns) {
    while (tb_gfx.retired_count > 0) {
        int32_t code = chain_wait(&tb_gfx.retired[0], timeout_ns);
        if (code != TB_OK) {
            return code;
        }
        chain_destroy(&tb_gfx.retired[0]);
        tb_gfx.retired_count--;
        for (uint32_t i = 0; i < tb_gfx.retired_count; i++) {
            tb_gfx.retired[i] = tb_gfx.retired[i + 1];
        }
        tb_gfx.retired[tb_gfx.retired_count] = (TbChain){0};
    }
    return TB_OK;
}

void tb_gfx_chain_collect(void) {
    (void)retired_collect(0);
}

// Puts the current chain aside until it is idle. The caller has made sure that there is room.
static void chain_retire(void) {
    if (tb_gfx.chain.handle) {
        tb_gfx.chain.serial = tb_gfx.submitted;
        tb_gfx.retired[tb_gfx.retired_count++] = tb_gfx.chain;
    }
    tb_gfx.chain = (TbChain){0};
}

static uint32_t clamp(uint32_t value, uint32_t low, uint32_t high) {
    return value < low ? low : value > high ? high : value;
}

// The size that a swapchain should have now. Zero if the window has no area.
static VkExtent2D wanted_extent(const VkSurfaceCapabilitiesKHR *surface) {
    if (surface->currentExtent.width != UINT32_MAX) {
        return surface->currentExtent;
    }
    // Wayland leaves the choice to us.
    int width = 0, height = 0;
    if (!SDL_GetWindowSizeInPixels(tb_gfx.window, &width, &height) || width <= 0 || height <= 0) {
        return (VkExtent2D){0, 0};
    }
    return (VkExtent2D){
        clamp((uint32_t)width, surface->minImageExtent.width, surface->maxImageExtent.width),
        clamp((uint32_t)height, surface->minImageExtent.height, surface->maxImageExtent.height),
    };
}

// After a failed call on the surface or the swapchain. Trouble that a new swapchain or surface cures
// isn't an error: it gives TB_SKIPPED.
static int32_t chain_fail(VkResult result, const char *what) {
    if (result == VK_ERROR_OUT_OF_DATE_KHR) {
        tb_gfx.chain_stale = true;
        return TB_SKIPPED;
    }
    if (result == VK_ERROR_SURFACE_LOST_KHR) {
        note_surface_lost(what);
        return TB_SKIPPED;
    }
    return tb_gfx_fail(result, what);
}

// A mode in which a present never waits for the compositor. `pace` does the waiting for vsync.
static int32_t choose_present_mode(VkPresentModeKHR *out) {
    VkPresentModeKHR modes[16];
    uint32_t count = 16;
    VkResult result = vkGetPhysicalDeviceSurfacePresentModesKHR(tb_gfx.physical, tb_gfx.surface, &count, modes);
    if (result != VK_SUCCESS && result != VK_INCOMPLETE) {
        return chain_fail(result, "vkGetPhysicalDeviceSurfacePresentModesKHR");
    }
    bool mailbox = false, immediate = false;
    for (uint32_t i = 0; i < count; i++) {
        mailbox = mailbox || modes[i] == VK_PRESENT_MODE_MAILBOX_KHR;
        immediate = immediate || modes[i] == VK_PRESENT_MODE_IMMEDIATE_KHR;
    }
    const char *driver = SDL_GetCurrentVideoDriver();
    bool wayland = driver && SDL_strcmp(driver, "wayland") == 0;
    if (mailbox) {
        *out = VK_PRESENT_MODE_MAILBOX_KHR;
    } else if (immediate && (wayland || !tb_gfx.vsync)) {
        *out = VK_PRESENT_MODE_IMMEDIATE_KHR; // on Wayland, this only allows tearing
    } else if (!wayland) {
        *out = VK_PRESENT_MODE_FIFO_KHR; // always there, and other window systems show hidden windows too
    } else {
        // Both Mesa and NVIDIA have a mailbox here. Without it, a present could block for ever.
        tb_log("the driver has no present mode that is safe on Wayland");
        return TB_ERR_GRAPHICS;
    }
    return TB_OK;
}

static VkResult chain_fill(TbChain *chain) {
    uint32_t count = TB_MAX_SWAPCHAIN_IMAGES;
    VkResult result = vkGetSwapchainImagesKHR(tb_gfx.device, chain->handle, &count, chain->images);
    if (result != VK_SUCCESS) { // including VK_INCOMPLETE: more images than we have room for
        return result == VK_INCOMPLETE ? VK_ERROR_INITIALIZATION_FAILED : result;
    }
    chain->image_count = count;
    const VkSemaphoreCreateInfo semaphore = {.sType = VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO};
    const VkFenceCreateInfo fence = {.sType = VK_STRUCTURE_TYPE_FENCE_CREATE_INFO};
    result = vkCreateFence(tb_gfx.device, &fence, NULL, &chain->acquired);
    if (result != VK_SUCCESS) {
        chain->acquired = VK_NULL_HANDLE;
    }
    for (uint32_t i = 0; result == VK_SUCCESS && i < count; i++) {
        const VkImageViewCreateInfo view = {
            .sType = VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO,
            .image = chain->images[i],
            .viewType = VK_IMAGE_VIEW_TYPE_2D,
            .format = tb_gfx.format,
            .subresourceRange = {.aspectMask = VK_IMAGE_ASPECT_COLOR_BIT, .levelCount = 1, .layerCount = 1},
        };
        result = vkCreateImageView(tb_gfx.device, &view, NULL, &chain->views[i]);
        if (result != VK_SUCCESS) {
            chain->views[i] = VK_NULL_HANDLE;
            break;
        }
        result = vkCreateSemaphore(tb_gfx.device, &semaphore, NULL, &chain->rendered[i]);
        if (result != VK_SUCCESS) {
            chain->rendered[i] = VK_NULL_HANDLE;
            break;
        }
        if (tb_gfx.swapchain_maintenance) {
            result = vkCreateFence(tb_gfx.device, &fence, NULL, &chain->presented[i]);
            if (result != VK_SUCCESS) {
                chain->presented[i] = VK_NULL_HANDLE;
            }
        }
    }
    return result;
}

// Replaces the swapchain. TB_SKIPPED if the window has no area or the old ones are still in use.
static int32_t chain_create(const VkSurfaceCapabilitiesKHR *surface, VkExtent2D extent) {
    if (tb_gfx.retired_count == TB_MAX_RETIRED_CHAINS) {
        int32_t code = retired_collect(TB_ACQUIRE_TIMEOUT);
        if (tb_gfx.retired_count == TB_MAX_RETIRED_CHAINS) {
            return code;
        }
    }
    if (!tb_gfx.chain.handle) {
        // The last attempt failed. The swapchain before it should be retired, but if the driver didn't
        // get that far, a second one on the same window is a protocol error on Wayland, which ends the
        // connection. So the old ones have to be gone first.
        int32_t code = retired_collect(TB_ACQUIRE_TIMEOUT);
        if (code != TB_OK) {
            return code;
        }
    }
    VkFormat format = VK_FORMAT_UNDEFINED;
    int32_t code = tb_gfx_surface_format(&format);
    const bool is_new = code == TB_OK && format != tb_gfx.format;
    if (code == TB_OK) {
        code = tb_gfx_pipeline_set_format(format);
    }
    if (code == TB_OK && is_new) {
        // The window may have another size since, so this looks again. The chain that is there has the other format.
        tb_gfx.chain_stale = true;
        return TB_SKIPPED;
    }
    VkPresentModeKHR mode = VK_PRESENT_MODE_FIFO_KHR;
    if (code == TB_OK) {
        code = choose_present_mode(&mode);
    }
    if (code != TB_OK) {
        return tb_gfx.surface_lost ? TB_SKIPPED : code;
    }
    uint32_t images = surface->minImageCount + 1;
    if (surface->maxImageCount > 0 && images > surface->maxImageCount) {
        images = surface->maxImageCount;
    }
    // Opaque if it can be, otherwise the lowest bit that is there.
    VkCompositeAlphaFlagsKHR alpha = surface->supportedCompositeAlpha;
    alpha = alpha & VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR ? VK_COMPOSITE_ALPHA_OPAQUE_BIT_KHR : alpha & (~alpha + 1u);
    const VkSwapchainCreateInfoKHR info = {
        .sType = VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR,
        .surface = tb_gfx.surface,
        .minImageCount = images,
        .imageFormat = format,
        .imageColorSpace = VK_COLOR_SPACE_SRGB_NONLINEAR_KHR,
        .imageExtent = extent,
        .imageArrayLayers = 1,
        .imageUsage = VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT,
        .imageSharingMode = VK_SHARING_MODE_EXCLUSIVE,
        .preTransform = surface->currentTransform,
        .compositeAlpha = (VkCompositeAlphaFlagBitsKHR)alpha,
        .presentMode = mode,
        .clipped = VK_TRUE,
        .oldSwapchain = tb_gfx.chain.handle,
    };
    TbChain chain = {.extent = extent};
    VkResult result = vkCreateSwapchainKHR(tb_gfx.device, &info, NULL, &chain.handle);
    chain_retire(); // the old one is dead even if there is no new one
    if (result != VK_SUCCESS) {
        return chain_fail(result, "vkCreateSwapchainKHR");
    }
    tb_gfx.chains_created++;
    result = chain_fill(&chain);
    code = result == VK_SUCCESS ? tb_gfx_attachments_create(extent, tb_gfx_level_memory(), &chain.attachments)
                                : chain_fail(result, "setting up the swapchain");
    if (result == VK_SUCCESS && code == TB_ERR_GRAPHICS && tb_gfx.retired_count > 0) {
        // The images of the old size are still there. The settings would stay low for good, so those go first.
        code = retired_collect(TB_ACQUIRE_TIMEOUT);
        if (code == TB_OK) {
            code = tb_gfx_attachments_create(extent, tb_gfx_level_memory(), &chain.attachments);
        }
    }
    while (result == VK_SUCCESS && code == TB_ERR_GRAPHICS && tb_gfx.used.quality > TB_QUALITY_LOW) {
        code = tb_gfx_settings_lower();
        if (code == TB_OK) {
            code = tb_gfx_attachments_create(extent, tb_gfx_level_memory(), &chain.attachments);
        }
    }
    if (code != TB_OK) {
        chain_destroy(&chain);
        return code;
    }
    tb_gfx.chain = chain;
    tb_gfx.chain_stale = false;
    return TB_OK;
}

static int32_t surface_recover(void) {
    if (tb_gfx.chain.handle && tb_gfx.retired_count == TB_MAX_RETIRED_CHAINS) {
        int32_t code = retired_collect(TB_ACQUIRE_TIMEOUT);
        if (tb_gfx.retired_count == TB_MAX_RETIRED_CHAINS) {
            return code;
        }
    }
    chain_retire();
    int32_t code = retired_collect(TB_ACQUIRE_TIMEOUT); // the surface has to outlive its swapchains
    if (code != TB_OK) {
        return code;
    }
    if (tb_gfx.surface) {
        SDL_Vulkan_DestroySurface(tb_gfx.instance, tb_gfx.surface, NULL);
        tb_gfx.surface = VK_NULL_HANDLE;
    }
    code = tb_gfx_surface_create();
    tb_gfx.surface_lost = code != TB_OK;
    return code;
}

// Makes sure that there is a swapchain that fits the window.
static int32_t chain_ensure(void) {
    if (tb_gfx.surface_lost) {
        int32_t code = surface_recover();
        if (code != TB_OK) {
            return code;
        }
    }
    if (tb_gfx.chain.handle && !tb_gfx.chain_stale && !tb_gfx.window_changed) {
        return TB_OK;
    }
    VkSurfaceCapabilitiesKHR surface;
    VkResult result = vkGetPhysicalDeviceSurfaceCapabilitiesKHR(tb_gfx.physical, tb_gfx.surface, &surface);
    if (result != VK_SUCCESS) {
        return chain_fail(result, "vkGetPhysicalDeviceSurfaceCapabilitiesKHR");
    }
    VkExtent2D extent = wanted_extent(&surface);
    if (extent.width == 0 || extent.height == 0) {
        return TB_SKIPPED; // and look again next time
    }
    bool resized = extent.width != tb_gfx.chain.extent.width || extent.height != tb_gfx.chain.extent.height;
    if (tb_gfx.window_changed) {
        tb_gfx.chain.accept_suboptimal = false;
    }
    if (!tb_gfx.chain.handle || tb_gfx.chain_stale || resized) {
        int32_t code = chain_create(&surface, extent);
        if (code != TB_OK) {
            return code;
        }
        // If this one is suboptimal at the same size, another one would be too.
        tb_gfx.chain.accept_suboptimal = !resized && !tb_gfx.window_changed;
    }
    tb_gfx.window_changed = false;
    return TB_OK;
}

static void note_suboptimal(void) {
    if (!tb_gfx.chain.accept_suboptimal) {
        tb_gfx.chain_stale = true;
    }
}

// TB_SKIPPED if the time is up.
static int32_t wait_for_fence(VkFence fence, uint64_t patience, const char *what) {
    VkResult result = vkWaitForFences(tb_gfx.device, 1, &fence, VK_TRUE, patience);
    return result == VK_SUCCESS ? TB_OK : result == VK_TIMEOUT ? TB_SKIPPED : tb_gfx_fail(result, what);
}

// Acquires an image from the current swapchain, or goes on with the one that is held.
static int32_t image_acquire(uint64_t patience) {
    TbChain *chain = &tb_gfx.chain;
    if (!chain->holding) {
        VkResult result = vkResetFences(tb_gfx.device, 1, &chain->acquired);
        if (result != VK_SUCCESS) {
            return tb_gfx_fail(result, "vkResetFences");
        }
        uint32_t image = 0;
        result = vkAcquireNextImageKHR(tb_gfx.device, chain->handle, patience, VK_NULL_HANDLE,
                                       chain->acquired, &image);
        if (result == VK_TIMEOUT || result == VK_NOT_READY) {
            return TB_SKIPPED;
        }
        if (result != VK_SUCCESS && result != VK_SUBOPTIMAL_KHR) {
            return chain_fail(result, "vkAcquireNextImageKHR");
        }
        chain->image = image;
        chain->holding = true;
        chain->acquiring = true;
        if (result == VK_SUBOPTIMAL_KHR) {
            note_suboptimal(); // This frame still works. The next one gets a new swapchain.
        }
    }
    if (chain->acquiring) {
        int32_t code = wait_for_fence(chain->acquired, patience, "waiting for a swapchain image");
        if (code != TB_OK) {
            return code;
        }
        chain->acquiring = false;
    }
    if (chain->presenting[chain->image]) {
        // Its last presentation has to be over before its semaphore and fence are used again.
        int32_t code = wait_for_fence(chain->presented[chain->image], patience, "waiting for a presentation");
        if (code != TB_OK) {
            return code;
        }
        chain->presenting[chain->image] = false;
    }
    return TB_OK;
}

// Waits until the presentation `id` of the current swapchain is on the screen. TB_SKIPPED if it isn't
// after `timeout`. TB_OK also if the swapchain turns out to be useless, which is then marked.
static int32_t wait_until_shown(uint64_t id, uint64_t timeout) {
    VkResult result = tb_gfx.wait_for_present(tb_gfx.device, tb_gfx.chain.handle, id, timeout);
    if (result == VK_SUCCESS || result == VK_SUBOPTIMAL_KHR) {
        return TB_OK;
    }
    if (result == VK_TIMEOUT) {
        return TB_SKIPPED;
    }
    int32_t code = chain_fail(result, "vkWaitForPresentKHR");
    return code == TB_SKIPPED ? TB_OK : code;
}

// Waits for the last frame to be on the screen, for `patience` or longer if need be. TB_SKIPPED if the
// compositor doesn't show our frames.
//
// Only the last frame can tell, because the driver counts an older one as shown when a newer one
// replaces it in the mailbox, even if nobody sees either.
static int32_t wait_for_last_frame(uint64_t patience) {
    TbChain *chain = &tb_gfx.chain;
    int32_t code = wait_until_shown(chain->last_id, patience);
    if (code != TB_SKIPPED) {
        tb_gfx.slow_until = 0;
        return code;
    }
    // Some compositors take two refreshes to show a frame, as Hyprland does inside another one. Waiting
    // for each would halve the frame rate, so there one frame per second is enough.
    if (SDL_GetTicksNS() < tb_gfx.slow_until) {
        return TB_OK;
    }
    // After a timeout, the next call draws, as only a new frame can tell whether the window is visible
    // again. The old one may be gone for good.
    tb_gfx.slow_until = 0;
    if (chain->awaited_id == chain->last_id) {
        return TB_OK;
    }
    chain->awaited_id = chain->last_id;
    code = wait_until_shown(chain->last_id, TB_PACE_TIMEOUT);
    if (code == TB_OK) {
        tb_gfx.slow_until = SDL_GetTicksNS() + 1000 * TB_MS;
    }
    return code;
}

// With vsync, waits for the right moment to begin a frame: when the last one is on the screen, or one
// refresh after it was presented. TB_SKIPPED if the compositor doesn't show our frames.
static int32_t pace(void) {
    if (!tb_gfx.vsync) {
        return TB_OK;
    }
    const SDL_DisplayMode *display = SDL_GetCurrentDisplayMode(SDL_GetDisplayForWindow(tb_gfx.window));
    double rate = display && display->refresh_rate >= 20.0f ? (double)display->refresh_rate : 60.0;
    uint64_t distance = (uint64_t)(1e9 / rate);
    uint64_t since = SDL_GetTicksNS() - tb_gfx.last_present;
    if (tb_gfx.present_wait && tb_gfx.chain.handle && tb_gfx.chain.last_id > 0) {
        int32_t code = wait_for_last_frame(since < distance ? distance - since : 0);
        if (code != TB_OK) {
            return code;
        }
        // The display sets the pace now. This is for a compositor that says at once that a frame is shown.
        distance = distance / 4 * 3;
        since = SDL_GetTicksNS() - tb_gfx.last_present;
    }
    if (since < distance) {
        SDL_DelayNS(distance - since);
    }
    return TB_OK;
}

static bool is_hidden(void) {
    // SDL reports a window as occluded when the compositor has suspended it.
    return SDL_GetWindowFlags(tb_gfx.window) & (SDL_WINDOW_MINIMIZED | SDL_WINDOW_HIDDEN | SDL_WINDOW_OCCLUDED);
}

// The time to begin a frame has come even if `pace` ran out of time, since then a new frame has to try.
int32_t tb_gfx_chain_wait(void) {
    if (is_hidden()) {
        return TB_SKIPPED;
    }
    int32_t code = tb_gfx.paced ? TB_OK : pace();
    tb_gfx.paced = code == TB_OK || code == TB_SKIPPED;
    return code;
}

static int32_t chain_acquire(uint64_t patience) {
    int32_t code = TB_OK;
    // Out of date on the first try: replace the swapchain and go on with this frame.
    for (int attempt = 0; attempt < 2; attempt++) {
        code = chain_ensure();
        if (code == TB_OK) {
            code = image_acquire(patience);
        }
        if (code != TB_SKIPPED || !tb_gfx.chain_stale) {
            break;
        }
    }
    return code;
}

int32_t tb_gfx_chain_acquire(void) {
    if (is_hidden()) {
        return TB_SKIPPED;
    }
    int32_t code = tb_gfx.paced ? TB_OK : pace();
    tb_gfx.paced = false;
    return code == TB_OK ? chain_acquire(TB_ACQUIRE_TIMEOUT) : code;
}

int32_t tb_gfx_chain_acquire_free(void) {
    tb_gfx.paced = false;
    return is_hidden() ? TB_SKIPPED : chain_acquire(0);
}

int32_t tb_gfx_chain_present(void) {
    TbChain *chain = &tb_gfx.chain;
    uint32_t image = chain->image;
    if (tb_gfx.swapchain_maintenance) {
        VkResult result = vkResetFences(tb_gfx.device, 1, &chain->presented[image]);
        if (result != VK_SUCCESS) {
            tb_gfx.chain_stale = true;
            return tb_gfx_fail(result, "vkResetFences");
        }
    }
    const uint64_t id = chain->last_id + 1;
    const VkPresentIdKHR present_id = {
        .sType = VK_STRUCTURE_TYPE_PRESENT_ID_KHR,
        .swapchainCount = 1,
        .pPresentIds = &id,
    };
    const void *optional = tb_gfx.present_wait ? &present_id : NULL;
    const VkSwapchainPresentFenceInfoEXT fence = {
        .sType = VK_STRUCTURE_TYPE_SWAPCHAIN_PRESENT_FENCE_INFO_EXT,
        .pNext = optional,
        .swapchainCount = 1,
        .pFences = &chain->presented[image],
    };
    const VkPresentInfoKHR info = {
        .sType = VK_STRUCTURE_TYPE_PRESENT_INFO_KHR,
        .pNext = tb_gfx.swapchain_maintenance ? &fence : optional,
        .waitSemaphoreCount = 1,
        .pWaitSemaphores = &chain->rendered[image],
        .swapchainCount = 1,
        .pSwapchains = &chain->handle,
        .pImageIndices = &image,
    };
    VkResult result = vkQueuePresentKHR(tb_gfx.queue, &info);
    chain->holding = false;
    chain->last_id = id;
    tb_gfx.last_present = SDL_GetTicksNS();
    if (result == VK_SUBOPTIMAL_KHR) {
        note_suboptimal();
    }
    // These results still queue the presentation, so its fence will be signalled.
    chain->presenting[image] = tb_gfx.swapchain_maintenance &&
                               (result == VK_SUCCESS || result == VK_SUBOPTIMAL_KHR ||
                                result == VK_ERROR_OUT_OF_DATE_KHR || result == VK_ERROR_SURFACE_LOST_KHR);
    if (result == VK_SUCCESS || result == VK_SUBOPTIMAL_KHR) {
        tb_gfx.surface_loss_logged = false;
        return TB_OK;
    }
    // The semaphore may stay signalled and the image acquired, so don't use this swapchain again.
    tb_gfx.chain_stale = true;
    return chain_fail(result, "vkQueuePresentKHR");
}

int32_t tb_gfx_chain_init(void) {
    tb_gfx.window_changed = true;
    int32_t code = chain_ensure();
    return code == TB_SKIPPED ? TB_OK : code;
}

void tb_gfx_chain_shutdown(void) {
    (void)retired_collect(TB_FRAME_TIMEOUT);
    if (tb_gfx.retired_count < TB_MAX_RETIRED_CHAINS) {
        chain_retire();
        (void)retired_collect(TB_FRAME_TIMEOUT);
    }
    if (tb_gfx.chain.handle || tb_gfx.retired_count > 0) {
        tb_log("the compositor still holds a swapchain at shutdown");
        chain_destroy(&tb_gfx.chain);
        for (uint32_t i = 0; i < tb_gfx.retired_count; i++) {
            chain_destroy(&tb_gfx.retired[i]);
        }
        tb_gfx.retired_count = 0;
    }
}
