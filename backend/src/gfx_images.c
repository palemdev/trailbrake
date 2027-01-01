// The images that the world is made of: colours and normals of surfaces, and sheets of leaves and other flat things. Each
// kind is one stack that is bound for the whole world, and a vertex says which layer is its own. So no draw needs images
// of its own. A kind that isn't there has one white pixel in its place, which no shader looks at.
#include "gfx_internal.h"

#include <string.h>

// What each kind is stored as: four by four pixels take 16 bytes in all of them, also in the one that isn't packed.
static const VkFormat FORMATS[TB_IMAGE_KINDS] = {
    [TB_IMAGES_COLOUR] = VK_FORMAT_BC7_SRGB_BLOCK,
    [TB_IMAGES_NORMAL] = VK_FORMAT_BC5_UNORM_BLOCK,
    [TB_IMAGES_SHEET] = VK_FORMAT_BC7_SRGB_BLOCK,
    [TB_IMAGES_POOLS] = VK_FORMAT_R8_UNORM,
    [TB_IMAGES_SKY] = VK_FORMAT_BC6H_UFLOAT_BLOCK,
    [TB_IMAGES_PLANTS] = VK_FORMAT_BC7_SRGB_BLOCK,
};
#define BLOCK_BYTES 16u
#define MAX_LEVELS 13u // of 4096 pixels

static uint32_t blocks_across(uint32_t side, uint32_t level) {
    const uint32_t pixels = side >> level > 0 ? side >> level : 1;
    return (pixels + 3) / 4;
}

static uint32_t levels_of(uint32_t side) {
    uint32_t levels = 1;
    while (side >> levels > 0) {
        levels++;
    }
    return levels;
}

static void to_layout(VkCommandBuffer cmd, VkImage image, bool is_filled) {
    const TbImageBarrier fill = {
        .image = image,
        .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
        .from = VK_IMAGE_LAYOUT_UNDEFINED,
        .to = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
        .after = VK_PIPELINE_STAGE_2_COPY_BIT,
        .after_access = VK_ACCESS_2_TRANSFER_WRITE_BIT,
    };
    const TbImageBarrier read = {
        .image = image,
        .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
        .from = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
        .to = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
        .before = VK_PIPELINE_STAGE_2_COPY_BIT,
        .before_access = VK_ACCESS_2_TRANSFER_WRITE_BIT,
        .after = VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT,
        .after_access = VK_ACCESS_2_SHADER_SAMPLED_READ_BIT,
    };
    tb_gfx_image_barrier(cmd, is_filled ? &read : &fill);
}

// `data` has the layers one after another, each from its full size down to one pixel.
static int32_t upload(TbImage *image, uint32_t side, uint32_t layers, const uint8_t *data, size_t length) {
    TbContext *context = NULL;
    int32_t code = tb_gfx_upload_begin(length, &context);
    if (code != TB_OK) {
        return code;
    }
    memcpy(context->stream.alloc.mapped, data, length);
    to_layout(context->cmd, image->handle, false);
    VkDeviceSize at = 0;
    const uint32_t levels = levels_of(side);
    for (uint32_t layer = 0; layer < layers; layer++) {
        VkBufferImageCopy copies[MAX_LEVELS];
        for (uint32_t level = 0; level < levels; level++) {
            const uint32_t pixels = side >> level, across = blocks_across(side, level);
            copies[level] = (VkBufferImageCopy){
                .bufferOffset = at,
                .imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, level, layer, 1},
                .imageExtent = {pixels, pixels, 1},
            };
            at += (VkDeviceSize)across * across * BLOCK_BYTES;
        }
        vkCmdCopyBufferToImage(context->cmd, context->stream.handle, image->handle, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                               levels, copies);
    }
    to_layout(context->cmd, image->handle, true);
    return tb_gfx_upload_submit(context);
}

int32_t tb_gfx_images_set(uint32_t kind, uint32_t side, uint32_t layers, const uint8_t *data, size_t length) {
    if (!tb_gfx.initialised) {
        return TB_ERR_STATE;
    }
    if (tb_gfx.lost) {
        return TB_ERR_DEVICE_LOST;
    }
    TbImage image = {0};
    if (layers > 0) {
        if ((!tb_gfx.packed_images && kind != TB_IMAGES_POOLS) || side > tb_gfx.limits.maxImageDimension2D ||
            layers > tb_gfx.limits.maxImageArrayLayers) {
            tb_log("this graphics card can't read packed images");
            return TB_ERR_LIMIT;
        }
        const TbLayers shape = {{side, side}, layers, levels_of(side), FORMATS[kind], VK_SAMPLE_COUNT_1_BIT};
        int32_t code = tb_gfx_layers_create(&shape, VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_SAMPLED_BIT,
                                            VK_IMAGE_ASPECT_COLOR_BIT, TB_MEMORY_GPU, &image);
        if (code == TB_OK) {
            code = upload(&image, side, layers, data, length);
        }
        if (code != TB_OK) {
            tb_gfx_image_destroy(&image);
            return code;
        }
    }
    // Images under way may use the old ones.
    int32_t code = tb_gfx_wait(tb_gfx.submitted, TB_GPU_TIMEOUT);
    if (code != TB_OK) {
        if (code != TB_SKIPPED) { // else the GPU still uses it, and the shutdown can't free it either
            tb_gfx_image_destroy(&image);
        }
        return code == TB_SKIPPED ? TB_ERR_GRAPHICS : code;
    }
    tb_gfx_image_destroy(&tb_gfx.images[kind]);
    tb_gfx.images[kind] = image;
    tb_gfx_frame_bind();
    return TB_OK;
}

uint32_t tb_gfx_images_mask(void) {
    uint32_t mask = 0;
    for (uint32_t kind = 0; kind < TB_IMAGE_KINDS; kind++) {
        mask |= tb_gfx.images[kind].handle != VK_NULL_HANDLE ? 1u << kind : 0;
    }
    return mask;
}

void tb_gfx_images_bind(VkDescriptorSet set) {
    VkDescriptorImageInfo images[TB_IMAGE_KINDS + 1];
    VkWriteDescriptorSet writes[TB_IMAGE_KINDS + 1];
    for (uint32_t i = 0; i <= TB_IMAGE_KINDS; i++) {
        // The last one is TB_SCANS_BINDING.
        const uint32_t kind = i < TB_IMAGE_KINDS ? i : TB_IMAGES_PLANTS;
        const TbImage *image = tb_gfx.images[kind].handle ? &tb_gfx.images[kind] : &tb_gfx.no_image;
        // Leaves lean every way and lie behind each other by the dozen, so theirs is the quick one. The pools are soft anyway.
        const bool is_quick = i == TB_IMAGES_SHEET || i == TB_IMAGES_PLANTS || i == TB_IMAGES_POOLS;
        images[i] = (VkDescriptorImageInfo){
            .sampler = kind == TB_IMAGES_SKY ? tb_gfx.sky_sampler : tb_gfx.image_samplers[is_quick ? TB_QUALITY_LOW : tb_gfx.used.quality],
            .imageView = image->view,
            .imageLayout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
        };
        writes[i] = (VkWriteDescriptorSet){
            .sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
            .dstSet = set,
            .dstBinding = TB_IMAGES_BINDING + i,
            .descriptorCount = 1,
            .descriptorType = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            .pImageInfo = &images[i],
        };
    }
    vkUpdateDescriptorSets(tb_gfx.device, TB_IMAGE_KINDS + 1, writes, 0, NULL);
}

int32_t tb_gfx_images_init(void) {
    static const float SHARP[TB_QUALITY_PHOTO + 1] = {1, 1, 4, 16, 16}; // for each level of quality
    for (uint32_t i = TB_QUALITY_LOW; i <= TB_QUALITY_PHOTO; i++) {
        const float most = tb_gfx.packed_images ? tb_gfx.limits.maxSamplerAnisotropy : 1;
        const float samples = SHARP[i] < most ? SHARP[i] : most;
        const VkSamplerCreateInfo sampler = {
            .sType = VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO,
            .magFilter = VK_FILTER_LINEAR,
            .minFilter = VK_FILTER_LINEAR,
            .mipmapMode = VK_SAMPLER_MIPMAP_MODE_LINEAR,
            .addressModeU = VK_SAMPLER_ADDRESS_MODE_REPEAT,
            .addressModeV = VK_SAMPLER_ADDRESS_MODE_REPEAT,
            .addressModeW = VK_SAMPLER_ADDRESS_MODE_REPEAT,
            .anisotropyEnable = samples > 1,
            .maxAnisotropy = samples,
            .maxLod = VK_LOD_CLAMP_NONE,
        };
        VkResult result = vkCreateSampler(tb_gfx.device, &sampler, NULL, &tb_gfx.image_samplers[i]);
        if (result != VK_SUCCESS) {
            tb_gfx.image_samplers[i] = VK_NULL_HANDLE;
            return tb_gfx_fail(result, "vkCreateSampler");
        }
    }
    const VkSamplerCreateInfo sky = {
        .sType = VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO,
        .magFilter = VK_FILTER_LINEAR,
        .minFilter = VK_FILTER_LINEAR,
        .mipmapMode = VK_SAMPLER_MIPMAP_MODE_LINEAR,
        .addressModeU = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        .addressModeV = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        .addressModeW = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        .maxLod = VK_LOD_CLAMP_NONE,
    };
    const VkResult made = vkCreateSampler(tb_gfx.device, &sky, NULL, &tb_gfx.sky_sampler);
    if (made != VK_SUCCESS) {
        tb_gfx.sky_sampler = VK_NULL_HANDLE;
        return tb_gfx_fail(made, "vkCreateSampler");
    }
    const TbLayers shape = {{1, 1}, 1, 1, VK_FORMAT_R8G8B8A8_UNORM, VK_SAMPLE_COUNT_1_BIT};
    int32_t code = tb_gfx_layers_create(&shape, VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_SAMPLED_BIT,
                                        VK_IMAGE_ASPECT_COLOR_BIT, TB_MEMORY_GPU, &tb_gfx.no_image);
    return code == TB_OK ? upload(&tb_gfx.no_image, 1, 1, (const uint8_t[]){255, 255, 255, 255}, 4) : code;
}

void tb_gfx_images_shutdown(void) {
    for (uint32_t kind = 0; kind < TB_IMAGE_KINDS; kind++) {
        tb_gfx_image_destroy(&tb_gfx.images[kind]);
    }
    tb_gfx_image_destroy(&tb_gfx.no_image);
    vkDestroySampler(tb_gfx.device, tb_gfx.sky_sampler, NULL);
    tb_gfx.sky_sampler = VK_NULL_HANDLE;
    for (uint32_t i = 0; i <= TB_QUALITY_PHOTO; i++) {
        vkDestroySampler(tb_gfx.device, tb_gfx.image_samplers[i], NULL);
        tb_gfx.image_samplers[i] = VK_NULL_HANDLE;
    }
}
