// A small allocator. It takes memory from Vulkan in blocks and hands out regions of them, first fit.
// The regions of a block form a list in address order, and neighbours that are free are merged.
#include "gfx_internal.h"
#include <stdlib.h>

#define BLOCK_SIZE ((VkDeviceSize)64 << 20)
#define MIN_SPLIT 256u // a smaller rest stays with its region

struct TbRegion {
    TbRegion *prev, *next;
    VkDeviceSize offset, size;
    bool used;
};

struct TbBlock {
    TbBlock *next;
    TbRegion *first;
    VkDeviceMemory memory;
    VkDeviceSize size;
    uint8_t *mapped;
    uint32_t type;
    bool images; // Images and buffers don't share a block, so bufferImageGranularity never matters.
    uint32_t used;
};

static bool block_take(TbBlock *block, const VkMemoryRequirements *need, TbAlloc *out) {
    for (TbRegion *region = block->first; region; region = region->next) {
        VkDeviceSize offset = (region->offset + need->alignment - 1) & ~(need->alignment - 1);
        VkDeviceSize end = offset + need->size;
        VkDeviceSize region_end = region->offset + region->size;
        if (region->used || end > region_end) {
            continue;
        }
        if (region_end - end >= MIN_SPLIT) {
            TbRegion *rest = calloc(1, sizeof *rest);
            if (rest) { // without it, the region just stays whole
                *rest = (TbRegion){.prev = region, .next = region->next, .offset = end, .size = region_end - end};
                if (rest->next) {
                    rest->next->prev = rest;
                }
                region->next = rest;
                region->size = end - region->offset;
            }
        }
        region->used = true;
        block->used++;
        *out = (TbAlloc){
            .block = block,
            .region = region,
            .memory = block->memory,
            .offset = offset,
            .mapped = block->mapped ? block->mapped + offset : NULL,
        };
        return true;
    }
    return false;
}

static void block_destroy(TbBlock *block) {
    while (block->first) {
        TbRegion *next = block->first->next;
        free(block->first);
        block->first = next;
    }
    vkFreeMemory(tb_gfx.device, block->memory, NULL); // unmaps it too
    free(block);
}

// Null if there is no memory.
static TbBlock *block_create(VkDeviceSize size, uint32_t type, bool images) {
    TbBlock *block = calloc(1, sizeof *block);
    TbRegion *region = calloc(1, sizeof *region);
    if (!block || !region) {
        free(block);
        free(region);
        return NULL;
    }
    region->size = size;
    block->first = region;
    block->size = size;
    block->type = type;
    block->images = images;
    VkMemoryAllocateInfo info = {
        .sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
        .allocationSize = size,
        .memoryTypeIndex = type,
    };
    if (vkAllocateMemory(tb_gfx.device, &info, NULL, &block->memory) != VK_SUCCESS) {
        block->memory = VK_NULL_HANDLE;
        block_destroy(block);
        return NULL;
    }
    if (tb_gfx.memory.memoryTypes[type].propertyFlags & VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT) {
        void *mapped = NULL;
        if (vkMapMemory(tb_gfx.device, block->memory, 0, VK_WHOLE_SIZE, 0, &mapped) != VK_SUCCESS) {
            block_destroy(block);
            return NULL;
        }
        block->mapped = mapped;
    }
    block->next = tb_gfx.blocks;
    tb_gfx.blocks = block;
    return block;
}

static bool allocate_from_type(const VkMemoryRequirements *need, uint32_t type, bool images, TbAlloc *out) {
    for (TbBlock *block = tb_gfx.blocks; block; block = block->next) {
        if (block->type == type && block->images == images && block_take(block, need, out)) {
            return true;
        }
    }
    VkDeviceSize heap = tb_gfx.memory.memoryHeaps[tb_gfx.memory.memoryTypes[type].heapIndex].size;
    VkDeviceSize shared = heap / 16 < BLOCK_SIZE ? heap / 16 : BLOCK_SIZE;
    // Something large gets a block of its own, which is freed with it.
    TbBlock *block = need->size <= shared / 2 ? block_create(shared, type, images) : NULL;
    if (!block) {
        block = block_create(need->size, type, images);
    }
    return block && block_take(block, need, out);
}

static int32_t allocate(const VkMemoryRequirements *need, TbMemory memory, bool images, TbAlloc *out) {
    VkMemoryPropertyFlags host = VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT;
    VkMemoryPropertyFlags required = memory == TB_MEMORY_GPU    ? 0
                                     : memory == TB_MEMORY_CARD ? VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT
                                                                : host;
    VkMemoryPropertyFlags preferred = memory == TB_MEMORY_GPU        ? VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT
                                      : memory == TB_MEMORY_READBACK ? VK_MEMORY_PROPERTY_HOST_CACHED_BIT
                                                                     : 0;
    // Types with other properties need a feature or have a special use.
    VkMemoryPropertyFlags known = host | VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT | VK_MEMORY_PROPERTY_HOST_CACHED_BIT;
    // The types that have the preferred property go first, then the others.
    for (int pass = 0; pass < 2; pass++) {
        for (uint32_t type = 0; type < tb_gfx.memory.memoryTypeCount; type++) {
            VkMemoryPropertyFlags flags = tb_gfx.memory.memoryTypes[type].propertyFlags;
            if ((need->memoryTypeBits & 1u << type) && !(flags & ~known) && (flags & required) == required &&
                ((flags & preferred) == preferred) == (pass == 0) && allocate_from_type(need, type, images, out)) {
                return TB_OK;
            }
        }
    }
    tb_log("out of memory for %llu bytes", (unsigned long long)need->size);
    return TB_ERR_GRAPHICS;
}

static void release(TbAlloc *alloc) {
    TbBlock *block = alloc->block;
    if (!block) {
        return;
    }
    TbRegion *region = alloc->region;
    region->used = false;
    block->used--;
    TbRegion *next = region->next;
    if (next && !next->used) {
        region->size += next->size;
        region->next = next->next;
        if (region->next) {
            region->next->prev = region;
        }
        free(next);
    }
    TbRegion *prev = region->prev;
    if (prev && !prev->used) {
        prev->size += region->size;
        prev->next = region->next;
        if (prev->next) {
            prev->next->prev = prev;
        }
        free(region);
    }
    *alloc = (TbAlloc){0};
    if (block->used > 0) {
        return;
    }
    // Keep one empty shared block of each kind, so that making and destroying one object doesn't
    // allocate each time.
    bool keep = block->size <= BLOCK_SIZE;
    TbBlock **link = &tb_gfx.blocks;
    for (TbBlock **at = &tb_gfx.blocks; *at; at = &(*at)->next) {
        if (*at == block) {
            link = at;
        } else if ((*at)->used == 0 && (*at)->type == block->type && (*at)->images == block->images) {
            keep = false;
        }
    }
    if (!keep) {
        *link = block->next;
        block_destroy(block);
    }
}

void tb_gfx_memory_shutdown(void) {
    while (tb_gfx.blocks) {
        TbBlock *next = tb_gfx.blocks->next;
        block_destroy(tb_gfx.blocks);
        tb_gfx.blocks = next;
    }
}

int32_t tb_gfx_buffer_create(VkDeviceSize size, VkBufferUsageFlags usage, TbMemory memory, TbBuffer *out) {
    *out = (TbBuffer){.size = size};
    VkBufferCreateInfo info = {
        .sType = VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO,
        .size = size,
        .usage = usage,
        .sharingMode = VK_SHARING_MODE_EXCLUSIVE,
    };
    VkResult result = vkCreateBuffer(tb_gfx.device, &info, NULL, &out->handle);
    if (result != VK_SUCCESS) {
        *out = (TbBuffer){0};
        return tb_gfx_fail(result, "vkCreateBuffer");
    }
    VkMemoryRequirements need;
    vkGetBufferMemoryRequirements(tb_gfx.device, out->handle, &need);
    int32_t code = allocate(&need, memory, false, &out->alloc);
    if (code == TB_OK) {
        result = vkBindBufferMemory(tb_gfx.device, out->handle, out->alloc.memory, out->alloc.offset);
        code = result == VK_SUCCESS ? TB_OK : tb_gfx_fail(result, "vkBindBufferMemory");
    }
    if (code != TB_OK) {
        tb_gfx_buffer_destroy(out);
    }
    return code;
}

void tb_gfx_buffer_destroy(TbBuffer *buffer) {
    vkDestroyBuffer(tb_gfx.device, buffer->handle, NULL);
    release(&buffer->alloc);
    *buffer = (TbBuffer){0};
}

int32_t tb_gfx_image_create(VkExtent2D extent, VkFormat format, VkSampleCountFlagBits samples,
                            VkImageUsageFlags usage, VkImageAspectFlags aspect, TbMemory memory, TbImage *out) {
    return tb_gfx_layers_create(extent, 0, format, samples, usage, aspect, memory, out);
}

int32_t tb_gfx_layers_create(VkExtent2D extent, uint32_t layers, VkFormat format, VkSampleCountFlagBits samples,
                             VkImageUsageFlags usage, VkImageAspectFlags aspect, TbMemory memory, TbImage *out) {
    *out = (TbImage){0};
    VkImageCreateInfo info = {
        .sType = VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO,
        .imageType = VK_IMAGE_TYPE_2D,
        .format = format,
        .extent = {extent.width, extent.height, 1},
        .mipLevels = 1,
        .arrayLayers = layers > 0 ? layers : 1,
        .samples = samples,
        .tiling = VK_IMAGE_TILING_OPTIMAL,
        .usage = usage,
        .sharingMode = VK_SHARING_MODE_EXCLUSIVE,
        .initialLayout = VK_IMAGE_LAYOUT_UNDEFINED,
    };
    VkResult result = vkCreateImage(tb_gfx.device, &info, NULL, &out->handle);
    if (result != VK_SUCCESS) {
        *out = (TbImage){0};
        return tb_gfx_fail(result, "vkCreateImage");
    }
    VkMemoryRequirements need;
    vkGetImageMemoryRequirements(tb_gfx.device, out->handle, &need);
    int32_t code = allocate(&need, memory, true, &out->alloc);
    if (code == TB_OK) {
        result = vkBindImageMemory(tb_gfx.device, out->handle, out->alloc.memory, out->alloc.offset);
        code = result == VK_SUCCESS ? TB_OK : tb_gfx_fail(result, "vkBindImageMemory");
    }
    if (code == TB_OK) {
        VkImageViewCreateInfo view = {
            .sType = VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO,
            .image = out->handle,
            .viewType = layers > 0 ? VK_IMAGE_VIEW_TYPE_2D_ARRAY : VK_IMAGE_VIEW_TYPE_2D,
            .format = format,
            .subresourceRange = {.aspectMask = aspect, .levelCount = 1, .layerCount = info.arrayLayers},
        };
        result = vkCreateImageView(tb_gfx.device, &view, NULL, &out->view);
        if (result != VK_SUCCESS) {
            out->view = VK_NULL_HANDLE;
            code = tb_gfx_fail(result, "vkCreateImageView");
        }
    }
    if (code != TB_OK) {
        tb_gfx_image_destroy(out);
    }
    return code;
}

void tb_gfx_image_destroy(TbImage *image) {
    vkDestroyImageView(tb_gfx.device, image->view, NULL);
    vkDestroyImage(tb_gfx.device, image->handle, NULL);
    release(&image->alloc);
    *image = (TbImage){0};
}
