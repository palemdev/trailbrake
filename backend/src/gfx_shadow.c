// The shadow maps: how far the sun's light gets, in squares of the world that TbLight.maps places. All images share them,
// since the GPU draws one after another.
#include "gfx_internal.h"

#include <math.h>

#define MAP_FORMAT VK_FORMAT_D16_UNORM // every GPU can draw into it and read it

int32_t tb_gfx_maps_create(uint32_t side, TbMaps *out) {
    *out = (TbMaps){.side = side};
    int32_t code = tb_gfx_layers_create((VkExtent2D){side, side}, TB_SHADOW_MAPS, MAP_FORMAT, VK_SAMPLE_COUNT_1_BIT,
                                        VK_IMAGE_USAGE_DEPTH_STENCIL_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT,
                                        VK_IMAGE_ASPECT_DEPTH_BIT, tb_gfx_level_memory(), &out->image);
    for (uint32_t i = 0; i < TB_SHADOW_MAPS && code == TB_OK; i++) {
        const VkImageViewCreateInfo view = {
            .sType = VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO,
            .image = out->image.handle,
            .viewType = VK_IMAGE_VIEW_TYPE_2D,
            .format = MAP_FORMAT,
            .subresourceRange = {VK_IMAGE_ASPECT_DEPTH_BIT, 0, 1, i, 1},
        };
        VkResult result = vkCreateImageView(tb_gfx.device, &view, NULL, &out->layers[i]);
        if (result != VK_SUCCESS) {
            out->layers[i] = VK_NULL_HANDLE;
            code = tb_gfx_fail(result, "vkCreateImageView");
        }
    }
    if (code != TB_OK) {
        tb_gfx_maps_destroy(out);
    }
    return code;
}

void tb_gfx_maps_destroy(TbMaps *maps) {
    for (uint32_t i = 0; i < TB_SHADOW_MAPS; i++) {
        vkDestroyImageView(tb_gfx.device, maps->layers[i], NULL);
    }
    tb_gfx_image_destroy(&maps->image);
    *maps = (TbMaps){0};
}

int32_t tb_gfx_map_sampler_create(void) {
    VkFormatProperties can;
    vkGetPhysicalDeviceFormatProperties(tb_gfx.physical, MAP_FORMAT, &can);
    const bool smooth = can.optimalTilingFeatures & VK_FORMAT_FEATURE_SAMPLED_IMAGE_FILTER_LINEAR_BIT;
    const VkSamplerCreateInfo sampler = {
        .sType = VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO,
        .magFilter = smooth ? VK_FILTER_LINEAR : VK_FILTER_NEAREST, // otherwise shadows have hard edges
        .minFilter = smooth ? VK_FILTER_LINEAR : VK_FILTER_NEAREST,
        .addressModeU = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        .addressModeV = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        .addressModeW = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        .compareEnable = VK_TRUE,
        .compareOp = VK_COMPARE_OP_GREATER_OR_EQUAL, // 1 if the place is as near to the sun as what the map shows
    };
    VkResult result = vkCreateSampler(tb_gfx.device, &sampler, NULL, &tb_gfx.map_sampler);
    if (result != VK_SUCCESS) {
        tb_gfx.map_sampler = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateSampler");
    }
    return TB_OK;
}

double tb_gfx_map_per_metre(const TbLight *light, uint32_t map) {
    // A map is 2 wide in its own axes. The first row says how much of that a metre is.
    const float *m = light->maps[map];
    double per_metre = sqrt((double)m[0] * m[0] + (double)m[4] * m[4] + (double)m[8] * m[8]);
    return per_metre > 1e-6 ? per_metre : 0.0;
}

uint32_t tb_gfx_map_mask(const TbLight *light) {
    uint32_t mask = tb_gfx_level()->map_mask;
    for (uint32_t i = 0; i < TB_SHADOW_MAPS; i++) {
        if (tb_gfx_map_per_metre(light, i) == 0.0) {
            mask &= ~(1u << i);
        }
    }
    return mask;
}

static void barrier(VkCommandBuffer cmd, bool to_read) {
    const VkPipelineStageFlags2 tests =
        VK_PIPELINE_STAGE_2_EARLY_FRAGMENT_TESTS_BIT | VK_PIPELINE_STAGE_2_LATE_FRAGMENT_TESTS_BIT;
    const TbImageBarrier to_draw = {
        .image = tb_gfx.maps.image.handle,
        .aspect = VK_IMAGE_ASPECT_DEPTH_BIT,
        .from = VK_IMAGE_LAYOUT_UNDEFINED,
        .to = VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL,
        .before = VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT, // the image before this one reads them
        .after = tests,
        .after_access = VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT | VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_READ_BIT,
    };
    const TbImageBarrier drawn = {
        .image = tb_gfx.maps.image.handle,
        .aspect = VK_IMAGE_ASPECT_DEPTH_BIT,
        .from = VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL,
        .to = VK_IMAGE_LAYOUT_DEPTH_READ_ONLY_OPTIMAL,
        .before = tests,
        .before_access = VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT,
        .after = VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT,
        .after_access = VK_ACCESS_2_SHADER_SAMPLED_READ_BIT,
    };
    tb_gfx_image_barrier(cmd, to_read ? &drawn : &to_draw);
}

void tb_gfx_maps_record(VkCommandBuffer cmd, VkBuffer stream, const TbScene *scene) {
    const VkRect2D area = {.extent = {tb_gfx.maps.side, tb_gfx.maps.side}};
    const VkViewport viewport = {.width = (float)area.extent.width, .height = (float)area.extent.height, .maxDepth = 1.0f};
    static const uint32_t FLAGS[TB_SHADOW_MAPS] = {TB_DRAW_MAP_NEAR, TB_DRAW_MAP_MIDDLE, TB_DRAW_MAP_FAR, TB_DRAW_MAP_CABIN};
    const uint32_t mask = tb_gfx_map_mask(&scene->camera->light);
    barrier(cmd, false);
    vkCmdSetViewport(cmd, 0, 1, &viewport);
    vkCmdSetScissor(cmd, 0, 1, &area);
    for (uint32_t i = 0; i < TB_SHADOW_MAPS; i++) {
        if ((mask >> i & 1) == 0) {
            continue;
        }
        const VkRenderingAttachmentInfo depth = {
            .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
            .imageView = tb_gfx.maps.layers[i],
            .imageLayout = VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL,
            .loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR,
            .storeOp = VK_ATTACHMENT_STORE_OP_STORE,
            .clearValue = {.depthStencil = {.depth = 0.0f}}, // the sun reaches everything
        };
        const VkRenderingInfo rendering = {
            .sType = VK_STRUCTURE_TYPE_RENDERING_INFO,
            .renderArea = area,
            .layerCount = 1,
            .pDepthAttachment = &depth,
        };
        const uint32_t flag = FLAGS[i];
        vkCmdBeginRendering(cmd, &rendering);
        vkCmdPushConstants(cmd, tb_gfx.pipeline_layout, VK_SHADER_STAGE_VERTEX_BIT, 0, sizeof scene->camera->light.maps[i],
                           scene->camera->light.maps[i]);
        tb_gfx_record_draws(cmd, stream, 0, scene->draws, TB_PIPELINE_MAP, (TbWhich){0, scene->draw_count, flag, flag});
        vkCmdEndRendering(cmd);
    }
    barrier(cmd, true);
}
