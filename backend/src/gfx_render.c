#include "gfx_internal.h"
#include <math.h>
#include <string.h>

#define MIN_STREAM_SIZE ((VkDeviceSize)64 << 10)

// What a picture shows of a scene.
typedef struct TbShown {
    const TbScene *scene;
    TbView view;         // whose light the world has
    const float *matrix; // the camera's or the eye's; null: nothing of the world
    float clear[4];      // what is behind it all, multiplied by its alpha
    bool has_display;    // the mirror and the quads
} TbShown;

static bool draws_are_good(const TbDraw *draws, size_t count) {
    for (size_t i = 0; i < count; i++) {
        if ((draws[i].flags & ~TB_DRAW_ALL_FLAGS) != 0 || !tb_gfx_mesh_find(draws[i].mesh)) {
            return false;
        }
    }
    return true;
}

static int32_t scene_check(const TbScene *scene) {
    if (scene->draw_count > TB_MAX_DRAWS || scene->mirror_draw_count > TB_MAX_DRAWS ||
        scene->side_draw_count > TB_MAX_SIDE_DRAWS ||
        scene->line_vertex_count > TB_MAX_LINE_VERTICES ||
        scene->quad_count > TB_MAX_QUADS) {
        return TB_ERR_LIMIT;
    }
    if (!draws_are_good(scene->draws, scene->draw_count) ||
        !draws_are_good(scene->mirror_draws, scene->mirror_draw_count) ||
        !draws_are_good(scene->side_draws, scene->side_draw_count)) {
        return TB_ERR_ARGUMENT;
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

static bool has_photographed_sky(const TbLight *light) {
    return light->photo > 0.0f && tb_gfx.images[TB_IMAGES_SKY].handle != VK_NULL_HANDLE;
}

static bool shines_in_the_dark(const TbLight *light) {
    float sum = light->shine + light->stars + light->pools[0] + light->pools[1] + light->pools[2];
    for (uint32_t i = 0; i < TB_DARK_CARS; i++) {
        sum += light->lamps[i];
    }
    return sum != 0.0f;
}

// `place` is the viewer's, from the camera's, and may be null for the same.
static void block_fill(TbContext *context, TbView view, const TbLight *light, const float place[3]) {
    TbFrameBlock block = {0};
    context->is_dark[view] = shines_in_the_dark(light);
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
    copy_colour(block.land, light->land);
    copy_colour(block.clouds, light->clouds);
    block.wet[0] = light->wetness;
    block.wet[1] = light->veil;
    memcpy(block.puddles, light->puddles, sizeof block.puddles);
    memcpy(block.puddle_depths, light->puddle_depths, sizeof block.puddle_depths);
    memcpy(block.lamps, light->lamps, sizeof block.lamps);
    copy_colour(block.pools, light->pools);
    block.pools[3] = light->shine;
    copy_colour(block.pool_place, light->pool_place);
    block.pool_place[3] = light->stars;
    block.inside[0] = light->inside;
    block.inside[1] = has_photographed_sky(light) ? 1.0f : 0.0f;
    const bool has_plants = tb_gfx.images[TB_IMAGES_PLANTS].handle != VK_NULL_HANDLE;
    block.inside[2] = has_plants ? light->wear : 0.0f;
    copy_colour(block.place, light->place);
    block.place[3] = has_plants ? light->scans : 0.0f;
    memcpy(block.rain, light->rain, sizeof block.rain);
    memcpy(block.maps, light->maps, sizeof block.maps);
    memcpy(block.cars, light->cars, sizeof block.cars);
    for (uint32_t i = 0; i < TB_DARK_CARS; i++) {
        copy_colour(block.car_sizes[i], light->car_sizes[i]);
    }
    for (uint32_t i = 0; i < TB_SHADOW_MAPS; i++) {
        double per_metre = tb_gfx_map_per_metre(light, i);
        block.texels[i] = per_metre > 0.0 ? (float)(2.0 / (per_metre * tb_gfx.maps.side)) : 0.0f;
    }
    const TbLevel *level = tb_gfx_level();
    block.detail[0] = (float)level->map_samples;
    block.detail[1] = level->grain ? 1.0f : 0.0f;
    block.detail[2] = (float)tb_gfx_map_mask(light);
    block.detail[3] = (float)tb_gfx_images_mask();
    if (place) {
        copy_colour(block.viewer, place);
    }
    memcpy((uint8_t *)context->block.alloc.mapped + view * sizeof block, &block, sizeof block);
}

// Where each part of a scene is in the context's stream.
typedef struct TbParts {
    size_t lines, quads, mirror_draws, side_draws, end; // the draws are at 0
} TbParts;

static TbParts parts_of(const TbScene *scene) {
    TbParts at;
    at.lines = scene->draw_count * sizeof *scene->draws;
    at.quads = at.lines + scene->line_vertex_count * sizeof *scene->lines;
    at.mirror_draws = at.quads + scene->quad_count * sizeof *scene->quads;
    at.side_draws = at.mirror_draws + scene->mirror_draw_count * sizeof *scene->mirror_draws;
    at.end = at.side_draws + scene->side_draw_count * sizeof *scene->side_draws;
    return at;
}

// An empty slice may have any address, so don't pass it on.
static void part_copy(uint8_t *to, const void *from, size_t size) {
    if (size > 0) {
        memcpy(to, from, size);
    }
}

// Copies the lights into the context's blocks, and the rest of the scene into its other buffer, which grows if it has to.
static int32_t buffers_fill(TbContext *context, const TbScene *scene) {
    block_fill(context, TB_VIEW_MAIN, &scene->camera->light, NULL);
    if (scene->mirror) {
        block_fill(context, TB_VIEW_MIRROR, &scene->mirror->camera.light, NULL);
    }
    for (uint32_t i = 0; scene->headset && i < TB_EYES; i++) {
        block_fill(context, TB_VIEW_LEFT_EYE + i, &scene->camera->light, scene->headset->eyes[i].place);
    }
    const TbParts parts = parts_of(scene);
    VkDeviceSize size = MIN_STREAM_SIZE;
    while (size < parts.end) {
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
    uint8_t *at = context->stream.alloc.mapped;
    part_copy(at, scene->draws, parts.lines);
    part_copy(at + parts.lines, scene->lines, parts.quads - parts.lines);
    part_copy(at + parts.quads, scene->quads, parts.mirror_draws - parts.quads);
    part_copy(at + parts.mirror_draws, scene->mirror_draws, parts.side_draws - parts.mirror_draws);
    part_copy(at + parts.side_draws, scene->side_draws, parts.end - parts.side_draws);
    return TB_OK;
}

void tb_gfx_record_draws(VkCommandBuffer cmd, VkBuffer stream, VkDeviceSize at, const TbDraw *draws, TbPipeline pipeline,
                         TbWhich which) {
    const uint32_t mask = which.mask;
    bool bound = false;
    for (size_t first = which.from, end = first; first < which.to; first = end) {
        // Draws of the same mesh in a row become one instanced draw.
        int32_t handle = draws[first].mesh;
        uint32_t kind = draws[first].flags & mask;
        while (end < which.to && draws[end].mesh == handle && (draws[end].flags & mask) == kind) {
            end++;
        }
        const TbMesh *mesh = tb_gfx_mesh_find(handle);
        if (!mesh || kind != which.wanted) {
            continue;
        }
        if (!bound) {
            vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx_pipeline_now(pipeline));
            bound = true;
        }
        const VkBuffer buffers[] = {mesh->buffer.handle, stream};
        const VkDeviceSize offsets[] = {0, at};
        vkCmdBindVertexBuffers(cmd, 0, 2, buffers, offsets);
        vkCmdBindIndexBuffer(cmd, mesh->buffer.handle, mesh->index_offset, VK_INDEX_TYPE_UINT32);
        vkCmdDrawIndexed(cmd, mesh->index_count, (uint32_t)(end - first), 0, 0, (uint32_t)first);
    }
}

// All but the see-through draws, in their order: whoever made the scene knows what hides what.
static void record_solid(VkCommandBuffer cmd, VkBuffer stream, VkDeviceSize at, const TbDraw *draws, size_t count) {
    const bool have_sheets = tb_gfx.images[TB_IMAGES_SHEET].handle != VK_NULL_HANDLE;
    const uint32_t others = TB_DRAW_UNSEEN | TB_DRAW_SEE_THROUGH | (have_sheets ? TB_DRAW_LEAVES : 0);
    const uint32_t leaves = have_sheets ? TB_DRAW_LEAVES : 0;
    for (size_t first = 0, end = 0; first < count; first = end) {
        const uint32_t kind = draws[first].flags & leaves;
        while (end < count && (draws[end].flags & leaves) == kind) {
            end++;
        }
        tb_gfx_record_draws(cmd, stream, at, draws, kind ? TB_PIPELINE_LEAVES : TB_PIPELINE_MESH,
                            (TbWhich){first, end, others, kind});
    }
}

// In their order. All other draws have to be there already.
static void record_see_through(VkCommandBuffer cmd, VkBuffer stream, VkDeviceSize at, const TbDraw *draws, size_t count) {
    const uint32_t mask = TB_DRAW_SEE_THROUGH | TB_DRAW_UNSEEN;
    for (size_t first = 0, end = 0; first < count; first = end) {
        const uint32_t kind = draws[first].flags & TB_DRAW_SEE_THROUGH;
        while (end < count && (draws[end].flags & TB_DRAW_SEE_THROUGH) == kind) {
            end++;
        }
        const TbWhich which = {first, end, mask, kind};
        if (kind == TB_DRAW_GHOST) {
            tb_gfx_record_draws(cmd, stream, at, draws, TB_PIPELINE_GHOST_DEPTH, which);
            tb_gfx_record_draws(cmd, stream, at, draws, TB_PIPELINE_GHOST, which);
        } else if (kind == TB_DRAW_GLASS) {
            tb_gfx_record_draws(cmd, stream, at, draws, TB_PIPELINE_GLASS, which);
        }
    }
}

// The columns of an image from `from` until before `to`.
typedef struct TbColumns {
    uint32_t from, to;
} TbColumns;

// Where the camera's part of an image is: all of it, or the middle of three. `Side::edges` of tb_types has the same edges.
static TbColumns middle_of(const TbScene *scene, uint32_t width) {
    if (scene->side_count == 0) {
        return (TbColumns){0, width};
    }
    const uint64_t twice = 2 * (uint64_t)width;
    return (TbColumns){(uint32_t)((twice + 3) / 6), (uint32_t)((2 * twice + 3) / 6)};
}

// Where the edge at `at` of an image that is `final` pixels wide or high is in the smaller or equal one of the world.
static uint32_t to_world(uint64_t at, uint32_t final, uint32_t world) {
    return (uint32_t)((2 * at * world + final) / (2 * (uint64_t)final));
}

static void record_lines(VkCommandBuffer cmd, VkBuffer stream, VkDeviceSize offset, const TbScene *scene) {
    if (scene->line_vertex_count == 0) {
        return;
    }
    vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx_pipeline_now(TB_PIPELINE_LINE));
    vkCmdBindVertexBuffers(cmd, 0, 1, &stream, &offset);
    vkCmdDraw(cmd, (uint32_t)scene->line_vertex_count, 1, 0, 0);
}

static void record_quads(VkCommandBuffer cmd, VkBuffer stream, VkDeviceSize offset, const TbScene *scene,
                         VkExtent2D extent) {
    if (scene->quad_count == 0) {
        return;
    }
    const float push[4] = {2.0f / (float)extent.width, 2.0f / (float)extent.height, (float)middle_of(scene, extent.width).from, 0.0f};
    vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipelines[TB_PIPELINE_QUAD]);
    vkCmdPushConstants(cmd, tb_gfx.pipeline_layout, VK_SHADER_STAGE_VERTEX_BIT, 0, sizeof push, push);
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

// The mirror's part of the smaller or equal image `world` that becomes one of the size `final`. False if there is none.
static bool mirror_area(const TbScene *scene, VkExtent2D final, VkExtent2D world, VkRect2D *out) {
    if (!scene->mirror) {
        return false;
    }
    const TbColumns middle = middle_of(scene, final.width);
    const uint64_t x = (uint64_t)middle.from + scene->mirror->place[0], y = scene->mirror->place[1];
    const uint64_t right = x + scene->mirror->place[2], bottom = y + scene->mirror->place[3];
    if (right > middle.to || bottom > final.height) {
        return false;
    }
    const uint32_t left_at = to_world(x, final.width, world.width), right_at = to_world(right, final.width, world.width);
    const uint32_t top_at = to_world(y, final.height, world.height), bottom_at = to_world(bottom, final.height, world.height);
    *out = (VkRect2D){{(int32_t)left_at, (int32_t)top_at}, {right_at - left_at, bottom_at - top_at}};
    return out->extent.width > 0 && out->extent.height > 0;
}

static void view_bind(const TbContext *context, TbView view, const float matrix[16]) {
    tb_gfx.is_dark = context->is_dark[view];
    vkCmdPushConstants(context->cmd, tb_gfx.pipeline_layout, VK_SHADER_STAGE_VERTEX_BIT, 0, 16 * sizeof *matrix, matrix);
    vkCmdBindDescriptorSets(context->cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipeline_layout, 1, 1,
                            &context->block_sets[view], 0, NULL);
}

// Whatever comes next is only drawn there, and fills it.
static void area_set(VkCommandBuffer cmd, const VkRect2D *area) {
    const VkViewport viewport = {(float)area->offset.x, (float)area->offset.y, (float)area->extent.width,
                                 (float)area->extent.height, 0.0f, 1.0f};
    vkCmdSetViewport(cmd, 0, 1, &viewport);
    vkCmdSetScissor(cmd, 0, 1, area);
}

// What a camera sees of the world, whose draws are in the stream from `at` on.
typedef struct TbSeen {
    const float *matrix;
    const TbDraw *draws;
    size_t count;
    VkDeviceSize at;
    TbColumns columns; // of the world's image
    TbView view;
} TbSeen;

static void record_seen(const TbContext *context, const TbScene *scene, uint32_t height, const TbSeen *seen) {
    if (seen->columns.to <= seen->columns.from) { // Vulkan has no viewport without a width
        return;
    }
    VkCommandBuffer cmd = context->cmd;
    VkBuffer stream = context->stream.handle;
    const TbColumns columns = seen->columns;
    area_set(cmd, &(VkRect2D){{(int32_t)columns.from, 0}, {columns.to - columns.from, height}});
    view_bind(context, seen->view, seen->matrix);
    record_solid(cmd, stream, seen->at, seen->draws, seen->count);
    record_lines(cmd, stream, parts_of(scene).lines, scene);
    record_see_through(cmd, stream, seen->at, seen->draws, seen->count);
}

// The camera's part of an image that becomes one of the size `final`, and the sides'.
static void record_parts(const TbContext *context, const TbShown *shown, VkExtent2D final, VkExtent2D world) {
    const TbScene *scene = shown->scene;
    const TbColumns middle = middle_of(scene, final.width);
    const uint32_t from = to_world(middle.from, final.width, world.width);
    const uint32_t to = to_world(middle.to, final.width, world.width);
    record_seen(context, scene, world.height, &(TbSeen){
        shown->matrix, scene->draws, scene->draw_count, 0, {from, to}, shown->view});
    const TbColumns columns[TB_SIDES] = {{0, from}, {to, world.width}};
    size_t first = 0;
    for (size_t i = 0; i < scene->side_count; i++) {
        const TbSide *side = &scene->sides[i];
        record_seen(context, scene, world.height, &(TbSeen){
            side->view_projection, scene->side_draws + first, side->draws,
            parts_of(scene).side_draws + first * sizeof *scene->side_draws, columns[i], shown->view});
        first += side->draws;
    }
}

// Over what the world shows there.
static void record_mirror(const TbContext *context, const TbScene *scene, const VkRect2D *area) {
    VkCommandBuffer cmd = context->cmd;
    const TbCamera *camera = &scene->mirror->camera;
    area_set(cmd, area);
    const float *clear = camera->clear_colour;
    const VkClearAttachment empty[] = {
        {VK_IMAGE_ASPECT_COLOR_BIT, 0, {.color = {.float32 = {clear[0], clear[1], clear[2], clear[3]}}}},
        {VK_IMAGE_ASPECT_DEPTH_BIT, 0, {.depthStencil = {.depth = 0.0f}}},
    };
    const VkClearRect all = {*area, 0, 1};
    vkCmdClearAttachments(cmd, 2, empty, 1, &all);
    view_bind(context, TB_VIEW_MIRROR, camera->view_projection);
    const VkDeviceSize at = parts_of(scene).mirror_draws;
    record_solid(cmd, context->stream.handle, at, scene->mirror_draws, scene->mirror_draw_count);
    record_see_through(cmd, context->stream.handle, at, scene->mirror_draws, scene->mirror_draw_count);
}

// Draws the world into an image of the attachments' size, which is ready for it and stays so. `final` is the size of the
// whole image.
static void record_world(const TbContext *context, const TbShown *shown, VkExtent2D final, const TbAttachments *attachments,
                         VkImageView out) {
    VkCommandBuffer cmd = context->cmd;
    const bool multisampled = attachments->colour.handle != VK_NULL_HANDLE;
    // Frames in flight share the attachments, so wait for the previous frame's writes.
    if (multisampled) {
        to_attachment(cmd, attachments->colour.handle, VK_IMAGE_LAYOUT_UNDEFINED,
                      VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT | (attachments->is_photo ? VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT : 0),
                      VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT);
    }
    const VkPipelineStageFlags2 depth_stages =
        VK_PIPELINE_STAGE_2_EARLY_FRAGMENT_TESTS_BIT | VK_PIPELINE_STAGE_2_LATE_FRAGMENT_TESTS_BIT;
    tb_gfx_image_barrier(cmd, &(TbImageBarrier){
                                  .image = attachments->depth.handle,
                                  .aspect = VK_IMAGE_ASPECT_DEPTH_BIT,
                                  .from = VK_IMAGE_LAYOUT_UNDEFINED,
                                  .to = VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL,
                                  .before = depth_stages | (attachments->is_photo ? VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT : 0),
                                  .before_access = VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT,
                                  .after = depth_stages,
                                  .after_access = VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT |
                                                  VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_READ_BIT,
                              });

    const float *clear = shown->clear;
    VkRenderingAttachmentInfo colour = {
        .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
        .imageView = out,
        .imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR,
        .storeOp = VK_ATTACHMENT_STORE_OP_STORE,
        .clearValue = {.color = {.float32 = {clear[0], clear[1], clear[2], clear[3]}}},
    };
    if (attachments->is_photo) {
        colour.imageView = attachments->colour.view;
        colour.clearValue.color.float32[3] = 0.0f; // see photo.glsl
    } else if (multisampled) {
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
        .storeOp = attachments->is_photo ? VK_ATTACHMENT_STORE_OP_STORE : VK_ATTACHMENT_STORE_OP_DONT_CARE,
        .clearValue = {.depthStencil = {.depth = 0.0f}}, // reversed: 0 is far
    };
    begin_rendering(cmd, attachments->extent, &colour, &depth);
    if (shown->matrix) {
        record_parts(context, shown, final, attachments->extent);
    }
    VkRect2D area;
    if (shown->has_display && mirror_area(shown->scene, final, attachments->extent, &area)) {
        record_mirror(context, shown->scene, &area);
    }
    vkCmdEndRendering(cmd);
    if (attachments->is_photo) {
        const TbScene *scene = shown->scene;
        const float *matrix = shown->matrix ? shown->matrix : scene->camera->view_projection;
        // The side monitors look elsewhere, and the shade goes by one direction.
        tb_gfx_photo_record(cmd, attachments, matrix, shown->matrix && scene->side_count == 0, has_photographed_sky(&scene->camera->light), out);
    }
}

static void to_be_read(VkCommandBuffer cmd, VkImage image) {
    tb_gfx_image_barrier(cmd, &(TbImageBarrier){
                                  .image = image,
                                  .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
                                  .from = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
                                  .to = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
                                  .before = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                                  .before_access = VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT,
                                  .after = VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT,
                                  .after_access = VK_ACCESS_2_SHADER_SAMPLED_READ_BIT,
                              });
}

// Whether a picture has anything with a depth.
static bool has_world(const TbShown *shown, VkExtent2D extent) {
    VkRect2D area;
    return shown->matrix || (shown->has_display && mirror_area(shown->scene, extent, extent, &area));
}

static bool is_smaller(const TbTarget *target) {
    return target->attachments->world.handle != VK_NULL_HANDLE;
}

// The part of a picture that lies in the world, and the mirror. The target is a colour attachment then, but at a scale below
// 100 its content is still to come.
static void record_depths(const TbContext *context, const TbShown *shown, const TbTarget *target) {
    VkCommandBuffer cmd = context->cmd;
    const TbAttachments *attachments = target->attachments;
    // The semaphore or fence of the target's last use has made it free.
    to_attachment(cmd, target->image, VK_IMAGE_LAYOUT_UNDEFINED, VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT, 0);
    if (!has_world(shown, target->extent)) {
        return;
    }
    if (is_smaller(target)) {
        // The frame or the eye before may still read it.
        to_attachment(cmd, attachments->world.handle, VK_IMAGE_LAYOUT_UNDEFINED, VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT, 0);
        record_world(context, shown, target->extent, attachments, attachments->world.view);
        to_be_read(cmd, attachments->world.handle);
    } else {
        record_world(context, shown, target->extent, attachments, target->view);
        to_attachment(cmd, target->image, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
                      VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT, VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT);
    }
}

static void record_screen(VkCommandBuffer cmd, TbPipeline pipeline, VkDescriptorSet image) {
    vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipelines[pipeline]);
    vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipeline_layout, 0, 1, &image, 0, NULL);
    vkCmdDraw(cmd, 3, 1, 0, 0);
}

// The rest of a picture after `record_depths`: the display, which always has the target's full size. Leaves the target as a
// colour attachment.
static void record_flat(const TbContext *context, const TbShown *shown, const TbTarget *target) {
    VkCommandBuffer cmd = context->cmd;
    const bool is_empty = !has_world(shown, target->extent);
    if (!is_empty && !is_smaller(target) && !shown->has_display) {
        return;
    }
    const float *clear = shown->clear;
    const VkRenderingAttachmentInfo colour = {
        .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
        .imageView = target->view,
        .imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .loadOp = is_empty             ? VK_ATTACHMENT_LOAD_OP_CLEAR
                  : is_smaller(target) ? VK_ATTACHMENT_LOAD_OP_DONT_CARE
                                       : VK_ATTACHMENT_LOAD_OP_LOAD,
        .storeOp = VK_ATTACHMENT_STORE_OP_STORE,
        .clearValue = {.color = {.float32 = {clear[0], clear[1], clear[2], clear[3]}}},
    };
    begin_rendering(cmd, target->extent, &colour, NULL);
    if (!is_empty && is_smaller(target)) {
        record_screen(cmd, TB_PIPELINE_SCREEN, target->attachments->world_set);
    }
    if (shown->has_display) {
        record_quads(cmd, context->stream.handle, parts_of(shown->scene).quads, shown->scene, target->extent);
    }
    vkCmdEndRendering(cmd);
}

static TbShown camera_shown(const TbScene *scene) {
    TbShown shown = {.scene = scene, .view = TB_VIEW_MAIN, .matrix = scene->camera->view_projection, .has_display = true};
    memcpy(shown.clear, scene->camera->clear_colour, sizeof shown.clear);
    return shown;
}

// Draws the scene from the context's buffer: the shadow maps, the world, and over it the display. Leaves the target as a
// colour attachment.
static void record_scene(const TbContext *context, const TbScene *scene, const TbTarget *target) {
    const TbShown shown = camera_shown(scene);
    tb_gfx_context_mark(context, TB_MARK_START);
    tb_gfx_maps_record(context, scene);
    tb_gfx_context_mark(context, TB_MARK_SHADOWS);
    record_depths(context, &shown, target);
    tb_gfx_context_mark(context, TB_MARK_WORLD);
    record_flat(context, &shown, target);
    tb_gfx_context_mark(context, TB_MARK_END);
}

// The same for a headset: what each eye sees, and the pane apart from it. The eyes may share their attachments. The caller
// marks the end.
static void record_headset(const TbContext *context, const TbScene *scene, const TbTarget eyes[TB_EYES], const TbTarget *pane) {
    const TbHeadset *headset = scene->headset;
    const bool is_flat = (headset->flags & TB_PANE_HAS_WORLD) != 0;
    tb_gfx_context_mark(context, TB_MARK_START);
    tb_gfx_maps_record(context, scene);
    tb_gfx_context_mark(context, TB_MARK_SHADOWS);
    for (uint32_t i = 0; i < TB_EYES; i++) {
        TbShown shown = camera_shown(scene);
        shown.view = TB_VIEW_LEFT_EYE + i;
        shown.matrix = is_flat ? NULL : headset->eyes[i].view_projection;
        shown.has_display = false;
        record_depths(context, &shown, &eyes[i]);
        record_flat(context, &shown, &eyes[i]);
    }
    tb_gfx_context_mark(context, TB_MARK_WORLD);
    TbShown shown = camera_shown(scene);
    if (!is_flat) { // like glass: whatever draws into the world leaves the clear colour's alpha, so the mirror is solid
        shown.matrix = NULL;
        memset(shown.clear, 0, sizeof shown.clear);
    }
    record_depths(context, &shown, pane);
    record_flat(context, &shown, pane);
}

// Puts an image that is ready to be read into a picture, which is a colour attachment and stays one. The matrix brings the
// corners (0, 0) and (1, 1) to where they are on the picture.
static void record_pane(VkCommandBuffer cmd, VkDescriptorSet image, const float matrix[16], const TbTarget *target) {
    const VkRenderingAttachmentInfo colour = {
        .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
        .imageView = target->view,
        .imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .loadOp = VK_ATTACHMENT_LOAD_OP_LOAD,
        .storeOp = VK_ATTACHMENT_STORE_OP_STORE,
    };
    to_attachment(cmd, target->image, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL, VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                  VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT);
    begin_rendering(cmd, target->extent, &colour, NULL);
    vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipelines[TB_PIPELINE_PANE]);
    vkCmdPushConstants(cmd, tb_gfx.pipeline_layout, VK_SHADER_STAGE_VERTEX_BIT, 0, 16 * sizeof *matrix, matrix);
    vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.pipeline_layout, 0, 1, &image, 0, NULL);
    vkCmdDraw(cmd, 4, 1, 0, 0);
    vkCmdEndRendering(cmd);
}

// ---- Window ----------------------------------------------------------------------------------

// The semaphore makes the write visible to the presentation.
static void to_present(VkCommandBuffer cmd, VkImage image) {
    tb_gfx_image_barrier(cmd, &(TbImageBarrier){
                                  .image = image,
                                  .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
                                  .from = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
                                  .to = VK_IMAGE_LAYOUT_PRESENT_SRC_KHR,
                                  .before = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                                  .before_access = VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT,
                                  .after = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
                              });
}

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
    to_present(context->cmd, target.image);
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
    if (code != TB_OK) {
        return code;
    }
    if (!tb_vr_is_running()) {
        return tb_gfx_chain_wait();
    }
    tb_gfx.paced = true; // whatever the window shows, the headset sets the pace
    return tb_vr_wait();
}

// Brings an image from its corner (0, 0) to (1, 1) into the middle of one of the size `to`, in its own proportions: as large
// as it fits, or so large that it covers all of it.
static void matrix_place(float out[16], VkExtent2D from, VkExtent2D to, bool covers) {
    const float across = (float)to.width / (float)from.width, down = (float)to.height / (float)from.height;
    const float scale = covers ? fmaxf(across, down) : fminf(across, down);
    const float x = scale / across, y = scale / down; // half of the image, where the whole is 2 wide
    memcpy(out, (float[16]){2 * x, 0, 0, 0, 0, 2 * y, 0, 0, 0, 0, 1, 0, -x, -y, 0, 1}, 16 * sizeof *out);
}

// The left eye's picture without its edges, and all of the pane on it. If the pane is the only thing there, just that.
static void record_window(VkCommandBuffer cmd, const TbScene *scene, const TbVrTarget *from, const TbTarget *window) {
    const VkClearColorValue black = {.float32 = {0, 0, 0, 1}};
    const VkRenderingAttachmentInfo colour = {
        .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
        .imageView = window->view,
        .imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .loadOp = VK_ATTACHMENT_LOAD_OP_CLEAR,
        .storeOp = VK_ATTACHMENT_STORE_OP_STORE,
        .clearValue = {.color = black},
    };
    to_attachment(cmd, window->image, VK_IMAGE_LAYOUT_UNDEFINED, VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT, 0);
    begin_rendering(cmd, window->extent, &colour, NULL);
    vkCmdEndRendering(cmd);
    float matrix[16];
    if ((scene->headset->flags & TB_PANE_HAS_WORLD) == 0) {
        matrix_place(matrix, from->eyes[0].extent, window->extent, true);
        record_pane(cmd, from->left_set, matrix, window);
    }
    matrix_place(matrix, from->pane.extent, window->extent, false);
    record_pane(cmd, from->pane_set, matrix, window);
}

// For a headset, and for the window if that has an image to spare.
static int32_t headset_draw(const TbScene *scene) {
    tb_gfx_resource_collect();
    tb_gfx_chain_collect();
    TbContext *context = &tb_gfx.frames[tb_gfx.frame];
    int32_t code = tb_gfx_wait(context->serial, TB_FRAME_TIMEOUT);
    if (code == TB_OK) {
        code = tb_gfx_settings_apply();
    }
    TbVrTarget target;
    if (code == TB_OK) {
        code = tb_vr_acquire(scene->headset, &target);
    }
    bool has_window = false;
    if (code == TB_OK) {
        const int32_t window = tb_gfx_chain_acquire_free();
        has_window = window == TB_OK;
        // A window that fails is no reason to leave the headset without an image. If the device is lost, that is another matter.
        code = tb_gfx.lost ? window : TB_OK;
    }
    if (code == TB_OK) {
        code = tb_gfx_context_begin(context, 0);
    }
    if (code == TB_OK) {
        code = buffers_fill(context, scene);
    }
    if (code != TB_OK) {
        return code;
    }
    VkCommandBuffer cmd = context->cmd;
    record_headset(context, scene, target.eyes, &target.pane);
    TbChain *chain = &tb_gfx.chain;
    if (has_window) {
        const TbTarget window = {chain->images[chain->image], chain->views[chain->image], chain->extent, &chain->attachments};
        to_be_read(cmd, target.eyes[0].image);
        to_be_read(cmd, target.pane.image);
        record_window(cmd, scene, &target, &window);
        to_present(cmd, window.image);
        // The headset wants them back as they were.
        to_attachment(cmd, target.eyes[0].image, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT, 0);
        to_attachment(cmd, target.pane.image, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT, 0);
    }
    tb_gfx_context_mark(context, TB_MARK_END);
    code = tb_gfx_context_submit(context, has_window ? chain->rendered[chain->image] : VK_NULL_HANDLE);
    if (code != TB_OK) {
        return code;
    }
    tb_gfx.frame = (tb_gfx.frame + 1) % TB_FRAMES_IN_FLIGHT;
    tb_vr_submitted(scene->headset);
    if (has_window) {
        code = tb_gfx_chain_present();
    }
    return code == TB_SKIPPED ? TB_OK : code;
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
        code = scene->headset ? headset_draw(scene) : frame_draw(scene);
    }
    tb_vr_drop(); // if it still waits for an image, there is none
    if (code == TB_OK) {
        tb_gfx.frames_presented++;
    } else if (code == TB_SKIPPED) {
        tb_gfx.frames_skipped++;
    }
    return code;
}

// ---- Offscreen -------------------------------------------------------------------------------

// Copies a picture into the readback, whose rows are `row` pixels long, from its column `column` on.
static void record_readback(VkCommandBuffer cmd, const TbTarget *target, uint32_t column, uint32_t row, VkBuffer readback) {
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
        .bufferOffset = (VkDeviceSize)column * 4,
        .bufferRowLength = row,
        .imageSubresource = {.aspectMask = VK_IMAGE_ASPECT_COLOR_BIT, .layerCount = 1},
        .imageExtent = {target->extent.width, target->extent.height, 1},
    };
    vkCmdCopyImageToBuffer(cmd, target->image, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, readback, 1, &copy);
    const VkMemoryBarrier2 barrier = {
        .sType = VK_STRUCTURE_TYPE_MEMORY_BARRIER_2,
        .srcStageMask = VK_PIPELINE_STAGE_2_COPY_BIT,
        .srcAccessMask = VK_ACCESS_2_TRANSFER_WRITE_BIT,
        // The other eye's rows lie between these.
        .dstStageMask = VK_PIPELINE_STAGE_2_HOST_BIT | VK_PIPELINE_STAGE_2_COPY_BIT,
        .dstAccessMask = VK_ACCESS_2_HOST_READ_BIT | VK_ACCESS_2_TRANSFER_WRITE_BIT,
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
    tb_gfx_image_destroy(&tb_gfx.offscreen.second);
    TbPane *pane = &tb_gfx.offscreen.pane;
    tb_gfx_attachments_destroy(&pane->attachments);
    tb_gfx_image_destroy(&pane->image);
    if (pane->set) {
        (void)vkFreeDescriptorSets(tb_gfx.device, tb_gfx.world_pool, 1, &pane->set);
    }
    *pane = (TbPane){0};
}

static bool fits(uint32_t width, uint32_t height) {
    const VkPhysicalDeviceLimits *limits = &tb_gfx.limits;
    return width <= limits->maxImageDimension2D && height <= limits->maxImageDimension2D && width <= limits->maxFramebufferWidth &&
           height <= limits->maxFramebufferHeight && width <= limits->maxViewportDimensions[0] &&
           height <= limits->maxViewportDimensions[1];
}

// The images for one picture, or for both eyes and a pane. A failure leaves some of them.
static int32_t offscreen_create(VkExtent2D extent, const TbHeadset *headset) {
    TbOffscreen *off = &tb_gfx.offscreen;
    const VkImageUsageFlags usage = VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT;
    int32_t code = tb_gfx_image_create(extent, tb_gfx.format, VK_SAMPLE_COUNT_1_BIT, usage, VK_IMAGE_ASPECT_COLOR_BIT, TB_MEMORY_GPU,
                                       &off->image);
    if (code == TB_OK) {
        code = tb_gfx_attachments_create(extent, TB_MEMORY_GPU, &off->attachments);
    }
    if (code != TB_OK || !headset) {
        return code;
    }
    code = tb_gfx_image_create(extent, tb_gfx.format, VK_SAMPLE_COUNT_1_BIT, usage, VK_IMAGE_ASPECT_COLOR_BIT, TB_MEMORY_GPU,
                               &off->second);
    TbPane *pane = &off->pane;
    pane->extent = (VkExtent2D){headset->pane_width, headset->pane_height};
    if (code == TB_OK) {
        code = tb_gfx_image_create(pane->extent, tb_gfx.format, VK_SAMPLE_COUNT_1_BIT,
                                   VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT, VK_IMAGE_ASPECT_COLOR_BIT,
                                   TB_MEMORY_GPU, &pane->image);
    }
    if (code == TB_OK) {
        code = tb_gfx_attachments_create(pane->extent, TB_MEMORY_GPU, &pane->attachments);
    }
    return code == TB_OK ? tb_gfx_image_set_create(pane->image.view, &pane->set) : code;
}

// out = a * b, which may be the same
static void multiply(float out[16], const float a[16], const float b[16]) {
    float product[16];
    for (uint32_t i = 0; i < 16; i++) {
        double sum = 0.0;
        for (uint32_t k = 0; k < 4; k++) {
            sum += (double)a[k * 4 + i % 4] * b[i / 4 * 4 + k];
        }
        product[i] = (float)sum;
    }
    memcpy(out, product, sizeof product);
}

// Draws into those images and copies them into the readback, both eyes side by side.
static void offscreen_record(VkExtent2D extent, const TbScene *scene) {
    const TbOffscreen *off = &tb_gfx.offscreen;
    const TbContext *context = &off->context;
    const TbTarget eyes[TB_EYES] = {{off->image.handle, off->image.view, extent, &off->attachments},
                                    {off->second.handle, off->second.view, extent, &off->attachments}};
    if (!scene->headset) {
        record_scene(context, scene, &eyes[0]);
        record_readback(context->cmd, &eyes[0], 0, extent.width, off->readback.handle);
        return;
    }
    const TbPane *pane = &off->pane;
    const TbTarget glass = {pane->image.handle, pane->image.view, pane->extent, &pane->attachments};
    record_headset(context, scene, eyes, &glass);
    to_be_read(context->cmd, pane->image.handle);
    for (uint32_t i = 0; i < TB_EYES; i++) {
        float matrix[16];
        multiply(matrix, scene->headset->eyes[i].view_projection, scene->headset->seat);
        multiply(matrix, matrix, scene->headset->pane);
        record_pane(context->cmd, pane->set, matrix, &eyes[i]);
    }
    tb_gfx_context_mark(context, TB_MARK_END);
    for (uint32_t i = 0; i < TB_EYES; i++) {
        record_readback(context->cmd, &eyes[i], i * extent.width, TB_EYES * extent.width, off->readback.handle);
    }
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
    const TbHeadset *headset = scene->headset;
    if (headset && width % TB_EYES != 0) {
        return TB_ERR_ARGUMENT;
    }
    if (width > TB_MAX_OFFSCREEN_SIDE || height > TB_MAX_OFFSCREEN_SIDE || !fits(width, height) ||
        (headset && !fits(headset->pane_width, headset->pane_height))) {
        return TB_ERR_LIMIT;
    }
    int32_t code = scene_check(scene);
    if (code != TB_OK) {
        return code;
    }
    tb_gfx_resource_collect();

    const VkExtent2D extent = {headset ? width / TB_EYES : width, height};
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
        code = offscreen_create(extent, headset);
    }
    if (code == TB_OK) {
        code = tb_gfx_buffer_create(size, VK_BUFFER_USAGE_TRANSFER_DST_BIT, TB_MEMORY_READBACK, &off->readback);
    }
    if (code == TB_OK) {
        offscreen_record(extent, scene);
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
