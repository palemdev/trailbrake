#include "gfx_internal.h"
#include <math.h>
#include <string.h>

#define MIN_STREAM_SIZE ((VkDeviceSize)64 << 10)

typedef struct TbTarget {
    VkImage image;
    VkImageView view;
    VkExtent2D extent;
    const TbAttachments *attachments;
} TbTarget;

static int32_t scene_check(const TbScene *scene) {
    if (scene->draw_count > TB_MAX_DRAWS || scene->line_vertex_count > TB_MAX_LINE_VERTICES ||
        scene->quad_count > TB_MAX_QUADS) {
        return TB_ERR_LIMIT;
    }
    for (size_t i = 0; i < scene->draw_count; i++) {
        if ((scene->draws[i].flags & ~TB_DRAW_ALL_FLAGS) != 0 ||
            !tb_gfx_mesh_find(scene->draws[i].mesh)) {
            return TB_ERR_ARGUMENT;
        }
    }
    for (size_t i = 0; i < scene->quad_count; i++) {
        if (scene->quads[i].flags != 0 || !tb_gfx_texture_find(scene->quads[i].texture)) {
            return TB_ERR_ARGUMENT;
        }
    }
    return scene->line_vertex_count % 2 == 0 ? TB_OK : TB_ERR_ARGUMENT;
}

static void copy_colour(float out[4], const float in[3]) {
    memcpy(out, in, 3 * sizeof *in);
}

static void block_fill(TbContext *context, const TbLight *light) {
    TbFrameBlock block = {0};
    // In double, so that no finite float overflows.
    double x = light->sun_direction[0], y = light->sun_direction[1], z = light->sun_direction[2];
    double size = sqrt(x * x + y * y + z * z);
    double scale = size > 0.0 ? 1.0 / size : 0.0;
    block.sun[0] = (float)(x * scale);
    block.sun[1] = (float)(y * scale);
    block.sun[2] = (float)(z * scale);
    block.sun[3] = light->haze_density;
    copy_colour(block.sunlight, light->sun_colour);
    block.sunlight[3] = light->tree_line;
    copy_colour(block.horizon, light->horizon);
    copy_colour(block.middle, light->middle);
    copy_colour(block.zenith, light->zenith);
    copy_colour(block.glow, light->glow);
    copy_colour(block.from_above, light->from_above);
    copy_colour(block.from_below, light->from_below);
    copy_colour(block.trees, light->trees);
    copy_colour(block.eye, light->eye);
    memcpy(block.maps, light->maps, sizeof block.maps);
    memcpy(block.cars, light->cars, sizeof block.cars);
    for (uint32_t i = 0; i < TB_DARK_CARS; i++) {
        copy_colour(block.car_sizes[i], light->car_sizes[i]);
    }
    for (uint32_t i = 0; i < TB_SHADOW_MAPS; i++) {
        // A map is 2 wide in its own axes. The first row says how much of that a metre is.
        const float *m = light->maps[i];
        double per_metre = sqrt((double)m[0] * m[0] + (double)m[4] * m[4] + (double)m[8] * m[8]);
        double texel = per_metre > 1e-6 ? 2.0 / (per_metre * tb_gfx.maps.side) : 0.0;
        block.texels[i] = (float)texel;
    }
    const TbLevel *level = tb_gfx_level();
    block.detail[0] = (float)level->map_samples;
    block.detail[1] = level->grain ? 1.0f : 0.0f;
    block.detail[2] = (float)level->map_mask;
    memcpy(context->block.alloc.mapped, &block, sizeof block);
}

// Copies the light into the context's block, and draws, lines and quads, in this order, into its other buffer, which
// grows if it has to.
static int32_t buffers_fill(TbContext *context, const TbScene *scene) {
    block_fill(context, &scene->camera->light);
    size_t draws = scene->draw_count * sizeof *scene->draws;
    size_t lines = scene->line_vertex_count * sizeof *scene->lines;
    size_t quads = scene->quad_count * sizeof *scene->quads;
    VkDeviceSize size = MIN_STREAM_SIZE;
    while (size < draws + lines + quads) {
        size *= 2;
    }
    if (size > context->stream.size) {
        tb_gfx_buffer_destroy(&context->stream);
        int32_t code = tb_gfx_buffer_create(size, VK_BUFFER_USAGE_VERTEX_BUFFER_BIT, TB_MEMORY_UPLOAD,
                                            &context->stream);
        if (code != TB_OK) {
            return code;
        }
    }
    // An empty slice may have any address, so don't pass it on.
    uint8_t *at = context->stream.alloc.mapped;
    if (draws > 0) {
        memcpy(at, scene->draws, draws);
    }
    if (lines > 0) {
        memcpy(at + draws, scene->lines, lines);
    }
    if (quads > 0) {
        memcpy(at + draws + lines, scene->quads, quads);
    }
    return TB_OK;
}

void tb_gfx_record_draws(VkCommandBuffer cmd, VkBuffer stream, const TbScene *scene, TbPipeline pipeline, TbWhich which) {
    const uint32_t mask = which.mask;
    bool bound = false;
    for (size_t first = which.from, end = first; first < which.to; first = end) {
        // Draws of the same mesh in a row become one instanced draw.
        int32_t handle = scene->draws[first].mesh;
        uint32_t kind = scene->draws[first].flags & mask;
        while (end < which.to && scene->draws[end].mesh == handle &&
               (scene->draws[end].flags & mask) == kind) {
            end++;
        }
        const TbMesh *mesh = tb_gfx_mesh_find(handle);
        if (!mesh || kind != which.wanted) {
            continue;
        }
        if (!bound) {
            vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipelines[pipeline]);
            bound = true;
        }
        const VkBuffer buffers[] = {mesh->buffer.handle, stream};
        const VkDeviceSize offsets[] = {0, 0};
        vkCmdBindVertexBuffers(cmd, 0, 2, buffers, offsets);
        vkCmdBindIndexBuffer(cmd, mesh->buffer.handle, mesh->index_offset, VK_INDEX_TYPE_UINT32);
        vkCmdDrawIndexed(cmd, mesh->index_count, (uint32_t)(end - first), 0, 0, (uint32_t)first);
    }
}

// In the scene's order. All other draws have to be there already.
static void record_see_through(VkCommandBuffer cmd, VkBuffer stream, const TbScene *scene) {
    const uint32_t mask = TB_DRAW_SEE_THROUGH | TB_DRAW_UNSEEN;
    for (size_t first = 0, end = 0; first < scene->draw_count; first = end) {
        const uint32_t kind = scene->draws[first].flags & TB_DRAW_SEE_THROUGH;
        while (end < scene->draw_count && (scene->draws[end].flags & TB_DRAW_SEE_THROUGH) == kind) {
            end++;
        }
        const TbWhich which = {first, end, mask, kind};
        if (kind == TB_DRAW_GHOST) {
            tb_gfx_record_draws(cmd, stream, scene, TB_PIPELINE_GHOST_DEPTH, which);
            tb_gfx_record_draws(cmd, stream, scene, TB_PIPELINE_GHOST, which);
        } else if (kind == TB_DRAW_GLASS) {
            tb_gfx_record_draws(cmd, stream, scene, TB_PIPELINE_GLASS, which);
        }
    }
}

static void record_lines(VkCommandBuffer cmd, VkBuffer stream, VkDeviceSize offset, const TbScene *scene) {
    if (scene->line_vertex_count == 0) {
        return;
    }
    vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipelines[TB_PIPELINE_LINE]);
    vkCmdBindVertexBuffers(cmd, 0, 1, &stream, &offset);
    vkCmdDraw(cmd, (uint32_t)scene->line_vertex_count, 1, 0, 0);
}

static void record_quads(VkCommandBuffer cmd, VkBuffer stream, VkDeviceSize offset, const TbScene *scene,
                         VkExtent2D extent) {
    if (scene->quad_count == 0) {
        return;
    }
    const float clip_per_pixel[2] = {2.0f / (float)extent.width, 2.0f / (float)extent.height};
    vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipelines[TB_PIPELINE_QUAD]);
    vkCmdPushConstants(cmd, tb_gfx.pipeline_layout, VK_SHADER_STAGE_VERTEX_BIT, 0, sizeof clip_per_pixel,
                       clip_per_pixel);
    vkCmdBindVertexBuffers(cmd, 0, 1, &stream, &offset);
    for (size_t first = 0, end = 0; first < scene->quad_count; first = end) {
        int32_t handle = scene->quads[first].texture;
        while (end < scene->quad_count && scene->quads[end].texture == handle) {
            end++;
        }
        const TbTexture *texture = tb_gfx_texture_find(handle);
        if (!texture) {
            continue;
        }
        vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipeline_layout, 0, 1, &texture->set,
                                0, NULL);
        vkCmdDraw(cmd, 4, (uint32_t)(end - first), 0, (uint32_t)first);
    }
}

static void to_attachment(VkCommandBuffer cmd, VkImage image, VkImageLayout from, VkPipelineStageFlags2 before,
                          VkAccessFlags2 before_access) {
    tb_gfx_image_barrier(cmd, &(TbImageBarrier){
                                  .image = image,
                                  .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
                                  .from = from,
                                  .to = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
                                  .before = before,
                                  .before_access = before_access,
                                  .after = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                                  .after_access = VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT | VK_ACCESS_2_COLOR_ATTACHMENT_READ_BIT,
                              });
}

static void begin_rendering(VkCommandBuffer cmd, VkExtent2D extent, const VkRenderingAttachmentInfo *colour,
                            const VkRenderingAttachmentInfo *depth) {
    const VkRect2D area = {.extent = extent};
    const VkViewport viewport = {.width = (float)extent.width, .height = (float)extent.height, .maxDepth = 1.0f};
    const VkRenderingInfo rendering = {
        .sType = VK_STRUCTURE_TYPE_RENDERING_INFO,
        .renderArea = area,
        .layerCount = 1,
        .colorAttachmentCount = 1,
        .pColorAttachments = colour,
        .pDepthAttachment = depth,
    };
    vkCmdBeginRendering(cmd, &rendering);
    vkCmdSetViewport(cmd, 0, 1, &viewport);
    vkCmdSetScissor(cmd, 0, 1, &area);
}

// Draws the world into an image of the attachments' size, which is ready for it and stays so.
static void record_world(const TbContext *context, const TbScene *scene, const TbAttachments *attachments, VkImageView out) {
    VkCommandBuffer cmd = context->cmd;
    VkBuffer stream = context->stream.handle;
    const bool multisampled = attachments->colour.handle != VK_NULL_HANDLE;
    // Frames in flight share the attachments, so wait for the previous frame's writes.
    if (multisampled) {
        to_attachment(cmd, attachments->colour.handle, VK_IMAGE_LAYOUT_UNDEFINED,
                      VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT, VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT);
    }
    const VkPipelineStageFlags2 depth_stages =
        VK_PIPELINE_STAGE_2_EARLY_FRAGMENT_TESTS_BIT | VK_PIPELINE_STAGE_2_LATE_FRAGMENT_TESTS_BIT;
    tb_gfx_image_barrier(cmd, &(TbImageBarrier){
                                  .image = attachments->depth.handle,
                                  .aspect = VK_IMAGE_ASPECT_DEPTH_BIT,
                                  .from = VK_IMAGE_LAYOUT_UNDEFINED,
                                  .to = VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL,
                                  .before = depth_stages,
                                  .before_access = VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT,
                                  .after = depth_stages,
                                  .after_access = VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT |
                                                  VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_READ_BIT,
                              });

    const float *clear = scene->camera->clear_colour;
    VkRenderingAttachmentInfo colour = {
        .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
        .imageView = out,
        .imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR,
        .storeOp = VK_ATTACHMENT_STORE_OP_STORE,
        .clearValue = {.color = {.float32 = {clear[0], clear[1], clear[2], clear[3]}}},
    };
    if (multisampled) {
        colour.imageView = attachments->colour.view;
        colour.storeOp = VK_ATTACHMENT_STORE_OP_DONT_CARE;
        colour.resolveMode = VK_RESOLVE_MODE_AVERAGE_BIT;
        colour.resolveImageView = out;
        colour.resolveImageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL;
    }
    const VkRenderingAttachmentInfo depth = {
        .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
        .imageView = attachments->depth.view,
        .imageLayout = VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL,
        .loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR,
        .storeOp = VK_ATTACHMENT_STORE_OP_DONT_CARE,
        .clearValue = {.depthStencil = {.depth = 0.0f}}, // reversed: 0 is far
    };
    begin_rendering(cmd, attachments->extent, &colour, &depth);
    vkCmdPushConstants(cmd, tb_gfx.pipeline_layout, VK_SHADER_STAGE_VERTEX_BIT, 0,
                       sizeof scene->camera->view_projection, scene->camera->view_projection);
    vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipeline_layout, 1, 1, &context->block_set, 0,
                            NULL);
    tb_gfx_record_draws(cmd, stream, scene, TB_PIPELINE_MESH,
                        (TbWhich){0, scene->draw_count, TB_DRAW_UNSEEN | TB_DRAW_SEE_THROUGH, 0});
    record_lines(cmd, stream, scene->draw_count * sizeof *scene->draws, scene);
    record_see_through(cmd, stream, scene);
    vkCmdEndRendering(cmd);
}

// Draws the scene from the context's buffer: the shadow maps, the world, and over it the display, which always has the
// target's full size. Leaves the target as a colour attachment.
static void record_scene(const TbContext *context, const TbScene *scene, const TbTarget *target) {
    VkCommandBuffer cmd = context->cmd;
    const TbAttachments *attachments = target->attachments;
    const bool is_smaller = attachments->world.handle != VK_NULL_HANDLE;

    tb_gfx_context_mark(context, TB_MARK_START);
    tb_gfx_maps_record(cmd, context->stream.handle, scene);
    tb_gfx_context_mark(context, TB_MARK_SHADOWS);

    // The semaphore or fence of the target's last use has made it free.
    to_attachment(cmd, target->image, VK_IMAGE_LAYOUT_UNDEFINED, VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT, 0);
    if (is_smaller) {
        // The frame before may still read it.
        to_attachment(cmd, attachments->world.handle, VK_IMAGE_LAYOUT_UNDEFINED, VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT, 0);
        record_world(context, scene, attachments, attachments->world.view);
        tb_gfx_image_barrier(cmd, &(TbImageBarrier){
                                      .image = attachments->world.handle,
                                      .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
                                      .from = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
                                      .to = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
                                      .before = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                                      .before_access = VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT,
                                      .after = VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT,
                                      .after_access = VK_ACCESS_2_SHADER_SAMPLED_READ_BIT,
                                  });
    } else {
        record_world(context, scene, attachments, target->view);
        to_attachment(cmd, target->image, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
                      VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT, VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT);
    }
    tb_gfx_context_mark(context, TB_MARK_WORLD);

    const VkRenderingAttachmentInfo colour = {
        .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
        .imageView = target->view,
        .imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .loadOp = is_smaller ? VK_ATTACHMENT_LOAD_OP_DONT_CARE : VK_ATTACHMENT_LOAD_OP_LOAD,
        .storeOp = VK_ATTACHMENT_STORE_OP_STORE,
    };
    begin_rendering(cmd, target->extent, &colour, NULL);
    if (is_smaller) {
        vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipelines[TB_PIPELINE_SCREEN]);
        vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipeline_layout, 0, 1, &attachments->world_set, 0,
                                NULL);
        vkCmdDraw(cmd, 3, 1, 0, 0);
    }
    const VkDeviceSize quads_at =
        scene->draw_count * sizeof *scene->draws + scene->line_vertex_count * sizeof *scene->lines;
    record_quads(cmd, context->stream.handle, quads_at, scene, target->extent);
    vkCmdEndRendering(cmd);
    tb_gfx_context_mark(context, TB_MARK_END);
}

// ---- Window ----------------------------------------------------------------------------------

static int32_t frame_draw(const TbScene *scene) {
    tb_gfx_resource_collect();
    tb_gfx_chain_collect();
    TbContext *context = &tb_gfx.frames[tb_gfx.frame];
    int32_t code = tb_gfx_wait(context->serial, TB_FRAME_TIMEOUT);
    if (code == TB_OK) {
        code = tb_gfx_settings_apply();
    }
    if (code == TB_OK) {
        code = tb_gfx_chain_acquire();
    }
    // If something fails from here on, the chain holds the image for the next frame.
    if (code == TB_OK) {
        code = tb_gfx_context_begin(context, 0);
    }
    if (code == TB_OK) {
        code = buffers_fill(context, scene);
    }
    if (code != TB_OK) {
        return code;
    }
    TbChain *chain = &tb_gfx.chain;
    const TbTarget target = {
        .image = chain->images[chain->image],
        .view = chain->views[chain->image],
        .extent = chain->extent,
        .attachments = &chain->attachments,
    };
    record_scene(context, scene, &target);
    // The semaphore makes the write visible to the presentation.
    tb_gfx_image_barrier(context->cmd, &(TbImageBarrier){
                                           .image = target.image,
                                           .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
                                           .from = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
                                           .to = VK_IMAGE_LAYOUT_PRESENT_SRC_KHR,
                                           .before = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                                           .before_access = VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT,
                                           .after = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                                       });
    code = tb_gfx_context_submit(context, chain->rendered[chain->image]);
    if (code != TB_OK) {
        return code;
    }
    tb_gfx.frame = (tb_gfx.frame + 1) % TB_FRAMES_IN_FLIGHT;
    return tb_gfx_chain_present();
}

int32_t tb_gfx_frame_wait(void) {
    if (!tb_gfx.initialised || !tb_gfx.window) {
        return TB_ERR_STATE;
    }
    if (tb_gfx.lost) {
        return TB_ERR_DEVICE_LOST;
    }
    int32_t code = tb_gfx_wait(tb_gfx.frames[tb_gfx.frame].serial, TB_FRAME_TIMEOUT);
    return code == TB_OK ? tb_gfx_chain_wait() : code;
}

int32_t tb_gfx_frame(const TbScene *scene) {
    if (!tb_gfx.initialised || !tb_gfx.window) {
        return TB_ERR_STATE;
    }
    if (tb_gfx.lost) {
        return TB_ERR_DEVICE_LOST;
    }
    int32_t code = scene_check(scene);
    if (code == TB_OK) {
        code = frame_draw(scene);
    }
    if (code == TB_OK) {
        tb_gfx.frames_presented++;
    } else if (code == TB_SKIPPED) {
        tb_gfx.frames_skipped++;
    }
    return code;
}

// ---- Offscreen -------------------------------------------------------------------------------

static void record_readback(VkCommandBuffer cmd, const TbTarget *target, VkBuffer readback) {
    tb_gfx_image_barrier(cmd, &(TbImageBarrier){
                                  .image = target->image,
                                  .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
                                  .from = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
                                  .to = VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
                                  .before = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                                  .before_access = VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT,
                                  .after = VK_PIPELINE_STAGE_2_COPY_BIT,
                                  .after_access = VK_ACCESS_2_TRANSFER_READ_BIT,
                              });
    const VkBufferImageCopy copy = {
        .imageSubresource = {.aspectMask = VK_IMAGE_ASPECT_COLOR_BIT, .layerCount = 1},
        .imageExtent = {target->extent.width, target->extent.height, 1},
    };
    vkCmdCopyImageToBuffer(cmd, target->image, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, readback, 1, &copy);
    const VkMemoryBarrier2 barrier = {
        .sType = VK_STRUCTURE_TYPE_MEMORY_BARRIER_2,
        .srcStageMask = VK_PIPELINE_STAGE_2_COPY_BIT,
        .srcAccessMask = VK_ACCESS_2_TRANSFER_WRITE_BIT,
        .dstStageMask = VK_PIPELINE_STAGE_2_HOST_BIT,
        .dstAccessMask = VK_ACCESS_2_HOST_READ_BIT,
    };
    const VkDependencyInfo dependency = {
        .sType = VK_STRUCTURE_TYPE_DEPENDENCY_INFO,
        .memoryBarrierCount = 1,
        .pMemoryBarriers = &barrier,
    };
    vkCmdPipelineBarrier2(cmd, &dependency);
}

static void copy_as_rgba(uint8_t *out, const uint8_t *in, size_t size) {
    if (tb_gfx.format == VK_FORMAT_R8G8B8A8_SRGB) {
        memcpy(out, in, size);
        return;
    }
    for (size_t i = 0; i < size; i += 4) {
        out[i] = in[i + 2];
        out[i + 1] = in[i + 1];
        out[i + 2] = in[i];
        out[i + 3] = in[i + 3];
    }
}

void tb_gfx_offscreen_free(void) {
    tb_gfx_buffer_destroy(&tb_gfx.offscreen.readback);
    tb_gfx_attachments_destroy(&tb_gfx.offscreen.attachments);
    tb_gfx_image_destroy(&tb_gfx.offscreen.image);
}

static int32_t gpu_too_slow(void) {
    tb_log("the GPU didn't finish an offscreen image in time");
    return TB_ERR_GRAPHICS;
}

int32_t tb_gfx_offscreen(uint32_t width, uint32_t height, const TbScene *scene, uint8_t *rgba) {
    if (!tb_gfx.initialised) {
        return TB_ERR_STATE;
    }
    if (tb_gfx.lost) {
        return TB_ERR_DEVICE_LOST;
    }
    if (width == 0 || height == 0) {
        return TB_ERR_ARGUMENT;
    }
    const VkPhysicalDeviceLimits *limits = &tb_gfx.limits;
    if (width > TB_MAX_OFFSCREEN_SIDE || height > TB_MAX_OFFSCREEN_SIDE || width > limits->maxImageDimension2D ||
        height > limits->maxImageDimension2D || width > limits->maxFramebufferWidth ||
        height > limits->maxFramebufferHeight || width > limits->maxViewportDimensions[0] ||
        height > limits->maxViewportDimensions[1]) {
        return TB_ERR_LIMIT;
    }
    int32_t code = scene_check(scene);
    if (code != TB_OK) {
        return code;
    }
    tb_gfx_resource_collect();

    const VkExtent2D extent = {width, height};
    const size_t size = (size_t)width * height * 4;
    TbOffscreen *off = &tb_gfx.offscreen;
    code = tb_gfx_context_begin(&off->context, TB_GPU_TIMEOUT);
    if (code == TB_OK) {
        code = tb_gfx_settings_apply();
    }
    if (code != TB_OK) {
        return code == TB_SKIPPED ? gpu_too_slow() : code;
    }
    tb_gfx_offscreen_free();
    code = buffers_fill(&off->context, scene);
    if (code == TB_OK) {
        code = tb_gfx_image_create(extent, tb_gfx.format, VK_SAMPLE_COUNT_1_BIT,
                                   VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT,
                                   VK_IMAGE_ASPECT_COLOR_BIT, TB_MEMORY_GPU, &off->image);
    }
    if (code == TB_OK) {
        code = tb_gfx_attachments_create(extent, TB_MEMORY_GPU, &off->attachments);
    }
    if (code == TB_OK) {
        code = tb_gfx_buffer_create(size, VK_BUFFER_USAGE_TRANSFER_DST_BIT, TB_MEMORY_READBACK, &off->readback);
    }
    if (code == TB_OK) {
        const TbTarget target = {off->image.handle, off->image.view, extent, &off->attachments};
        record_scene(&off->context, scene, &target);
        record_readback(off->context.cmd, &target, off->readback.handle);
        code = tb_gfx_context_submit(&off->context, VK_NULL_HANDLE);
    }
    if (code == TB_OK) {
        code = tb_gfx_wait(off->context.serial, TB_GPU_TIMEOUT);
        if (code != TB_OK) {
            // The GPU may still use the images. The next call or shutdown waits for it and frees them.
            return code == TB_SKIPPED ? gpu_too_slow() : code;
        }
        tb_gfx_context_times(&off->context);
        copy_as_rgba(rgba, off->readback.alloc.mapped, size);
    }
    tb_gfx_offscreen_free();
    return code;
}
