#include "gfx_internal.h"
#include <math.h>
#include <string.h>

// ---- Uploads ---------------------------------------------------------------------------------

// Starts recording an upload with a mapped staging buffer of the given size.
static int32_t upload_begin(VkDeviceSize size, TbContext **out) {
    TbContext *upload = &tb_gfx.uploads[tb_gfx.upload];
    int32_t code = tb_gfx_context_begin(upload, TB_GPU_TIMEOUT);
    if (code == TB_SKIPPED) {
        tb_log("the GPU is too busy for an upload");
        return TB_ERR_GRAPHICS;
    }
    if (code != TB_OK) {
        return code;
    }
    tb_gfx_buffer_destroy(&upload->stream);
    *out = upload;
    return tb_gfx_buffer_create(size, VK_BUFFER_USAGE_TRANSFER_SRC_BIT, TB_MEMORY_UPLOAD, &upload->stream);
}

static int32_t upload_submit(TbContext *upload) {
    int32_t code = tb_gfx_context_submit(upload, VK_NULL_HANDLE);
    if (code == TB_OK) {
        tb_gfx.upload = (tb_gfx.upload + 1) % TB_UPLOADS_IN_FLIGHT;
    }
    return code;
}

// ---- Slots -----------------------------------------------------------------------------------

static void mesh_free(uint32_t index) {
    tb_gfx_buffer_destroy(&tb_gfx.meshes[index].buffer);
    tb_slot_free(&tb_gfx.mesh_slots, index);
}

static void texture_free(uint32_t index) {
    tb_gfx_image_destroy(&tb_gfx.textures[index].image);
    tb_slot_free(&tb_gfx.texture_slots, index);
}

static void collect_slots(TbSlotTable *table, void (*destroy)(uint32_t)) {
    for (uint32_t i = 0; table->dying > 0 && i < table->count; i++) {
        if (table->slots[i].state == TB_SLOT_DYING && tb_gfx_is_complete(table->slots[i].serial)) {
            destroy(i);
        }
    }
}

void tb_gfx_resource_collect(void) {
    collect_slots(&tb_gfx.mesh_slots, mesh_free);
    collect_slots(&tb_gfx.texture_slots, texture_free);
    for (uint32_t i = 0; i < TB_UPLOADS_IN_FLIGHT; i++) {
        TbContext *upload = &tb_gfx.uploads[i];
        if (upload->stream.handle && tb_gfx_is_complete(upload->serial)) {
            tb_gfx_buffer_destroy(&upload->stream);
        }
    }
}

// Takes a slot. If all are in use but some are dying, it waits for the GPU to be done with those.
static int32_t take_slot(TbSlotTable *table, const char *what, uint32_t *out) {
    tb_gfx_resource_collect();
    int32_t index = tb_slot_take(table);
    if (index < 0 && table->dying > 0) {
        int32_t code = tb_gfx_wait(tb_gfx.submitted, TB_GPU_TIMEOUT);
        if (code < 0) {
            return code;
        }
        tb_gfx_resource_collect();
        index = tb_slot_take(table);
    }
    if (index < 0) {
        tb_log("there are already %u %s", table->count, what);
        return TB_ERR_LIMIT;
    }
    *out = (uint32_t)index;
    return TB_OK;
}

// ---- Meshes ----------------------------------------------------------------------------------

static bool all_finite(const float *values, size_t count) {
    for (size_t i = 0; i < count; i++) {
        if (!isfinite(values[i])) {
            return false;
        }
    }
    return true;
}

static bool mesh_is_valid(const TbVertex *vertices, size_t vertex_count, const uint32_t *indices,
                          size_t index_count) {
    if (vertex_count == 0 || index_count == 0 || index_count % 3 != 0) {
        return false;
    }
    for (size_t i = 0; i < vertex_count; i++) {
        if (!all_finite(vertices[i].position, 3) || !all_finite(vertices[i].normal, 3) ||
            !all_finite(vertices[i].colour, 3)) {
            return false;
        }
    }
    for (size_t i = 0; i < index_count; i++) {
        if (indices[i] >= vertex_count) {
            return false;
        }
    }
    return true;
}

static int32_t mesh_upload(TbMesh *mesh, const TbVertex *vertices, size_t vertex_size, const uint32_t *indices,
                           size_t index_size) {
    TbContext *upload = NULL;
    int32_t code = tb_gfx_buffer_create(vertex_size + index_size,
                                        VK_BUFFER_USAGE_TRANSFER_DST_BIT | VK_BUFFER_USAGE_VERTEX_BUFFER_BIT |
                                            VK_BUFFER_USAGE_INDEX_BUFFER_BIT,
                                        TB_MEMORY_GPU, &mesh->buffer);
    if (code == TB_OK) {
        code = upload_begin(vertex_size + index_size, &upload);
    }
    if (code != TB_OK) {
        return code;
    }
    uint8_t *staging = upload->stream.alloc.mapped;
    memcpy(staging, vertices, vertex_size);
    memcpy(staging + vertex_size, indices, index_size);
    const VkBufferCopy copy = {.size = vertex_size + index_size};
    vkCmdCopyBuffer(upload->cmd, upload->stream.handle, mesh->buffer.handle, 1, &copy);
    const VkBufferMemoryBarrier2 barrier = {
        .sType = VK_STRUCTURE_TYPE_BUFFER_MEMORY_BARRIER_2,
        .srcStageMask = VK_PIPELINE_STAGE_2_COPY_BIT,
        .srcAccessMask = VK_ACCESS_2_TRANSFER_WRITE_BIT,
        .dstStageMask = VK_PIPELINE_STAGE_2_VERTEX_ATTRIBUTE_INPUT_BIT | VK_PIPELINE_STAGE_2_INDEX_INPUT_BIT,
        .dstAccessMask = VK_ACCESS_2_VERTEX_ATTRIBUTE_READ_BIT | VK_ACCESS_2_INDEX_READ_BIT,
        .srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED,
        .dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED,
        .buffer = mesh->buffer.handle,
        .size = VK_WHOLE_SIZE,
    };
    const VkDependencyInfo dependency = {
        .sType = VK_STRUCTURE_TYPE_DEPENDENCY_INFO,
        .bufferMemoryBarrierCount = 1,
        .pBufferMemoryBarriers = &barrier,
    };
    vkCmdPipelineBarrier2(upload->cmd, &dependency);
    return upload_submit(upload);
}

int32_t tb_gfx_mesh_create(const TbVertex *vertices, size_t vertex_count, const uint32_t *indices,
                           size_t index_count) {
    if (!tb_gfx.initialised) {
        return TB_ERR_STATE;
    }
    if (tb_gfx.lost) {
        return TB_ERR_DEVICE_LOST;
    }
    if (vertex_count > TB_MAX_VERTICES || index_count > TB_MAX_INDICES) {
        return TB_ERR_LIMIT;
    }
    if (!mesh_is_valid(vertices, vertex_count, indices, index_count)) {
        return TB_ERR_ARGUMENT;
    }
    uint32_t index = 0;
    int32_t code = take_slot(&tb_gfx.mesh_slots, "meshes", &index);
    if (code != TB_OK) {
        return code;
    }
    TbMesh *mesh = &tb_gfx.meshes[index];
    *mesh = (TbMesh){
        .index_offset = vertex_count * sizeof *vertices,
        .index_count = (uint32_t)index_count,
    };
    code = mesh_upload(mesh, vertices, vertex_count * sizeof *vertices, indices, index_count * sizeof *indices);
    if (code != TB_OK) {
        mesh_free(index);
        return code;
    }
    return tb_slot_handle(&tb_gfx.mesh_slots, index);
}

const TbMesh *tb_gfx_mesh_find(int32_t handle) {
    int32_t index = tb_slot_find(&tb_gfx.mesh_slots, handle);
    return index < 0 ? NULL : &tb_gfx.meshes[index];
}

static int32_t destroy_handle(TbSlotTable *table, int32_t handle) {
    if (!tb_gfx.initialised) {
        return TB_ERR_STATE;
    }
    if (tb_gfx.lost) {
        return TB_ERR_DEVICE_LOST;
    }
    int32_t index = tb_slot_find(table, handle);
    if (index < 0) {
        return TB_ERR_ARGUMENT;
    }
    tb_slot_retire(table, (uint32_t)index, tb_gfx.submitted);
    return TB_OK;
}

int32_t tb_gfx_mesh_destroy(int32_t mesh) {
    return destroy_handle(&tb_gfx.mesh_slots, mesh);
}

// ---- Textures --------------------------------------------------------------------------------

static int32_t texture_upload(TbTexture *texture, VkExtent2D extent, const uint8_t *rgba) {
    TbContext *upload = NULL;
    VkDeviceSize size = (VkDeviceSize)extent.width * extent.height * 4;
    int32_t code = tb_gfx_image_create(extent, VK_FORMAT_R8G8B8A8_SRGB, VK_SAMPLE_COUNT_1_BIT,
                                       VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_SAMPLED_BIT,
                                       VK_IMAGE_ASPECT_COLOR_BIT, TB_MEMORY_GPU, &texture->image);
    if (code == TB_OK && !texture->set) {
        const VkDescriptorSetAllocateInfo info = {
            .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
            .descriptorPool = tb_gfx.set_pool,
            .descriptorSetCount = 1,
            .pSetLayouts = &tb_gfx.set_layout,
        };
        VkResult result = vkAllocateDescriptorSets(tb_gfx.device, &info, &texture->set);
        if (result != VK_SUCCESS) {
            texture->set = VK_NULL_HANDLE;
            code = tb_gfx_fail(result, "vkAllocateDescriptorSets");
        }
    }
    if (code == TB_OK) {
        code = upload_begin(size, &upload);
    }
    if (code != TB_OK) {
        return code;
    }
    const VkDescriptorImageInfo image = {
        .imageView = texture->image.view,
        .imageLayout = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
    };
    const VkWriteDescriptorSet write = {
        .sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
        .dstSet = texture->set,
        .descriptorCount = 1,
        .descriptorType = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
        .pImageInfo = &image,
    };
    vkUpdateDescriptorSets(tb_gfx.device, 1, &write, 0, NULL);

    memcpy(upload->stream.alloc.mapped, rgba, size);
    tb_gfx_image_barrier(upload->cmd, &(TbImageBarrier){
                                          .image = texture->image.handle,
                                          .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
                                          .from = VK_IMAGE_LAYOUT_UNDEFINED,
                                          .to = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                                          .after = VK_PIPELINE_STAGE_2_COPY_BIT,
                                          .after_access = VK_ACCESS_2_TRANSFER_WRITE_BIT,
                                      });
    const VkBufferImageCopy copy = {
        .imageSubresource = {.aspectMask = VK_IMAGE_ASPECT_COLOR_BIT, .layerCount = 1},
        .imageExtent = {extent.width, extent.height, 1},
    };
    vkCmdCopyBufferToImage(upload->cmd, upload->stream.handle, texture->image.handle,
                           VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1, &copy);
    tb_gfx_image_barrier(upload->cmd, &(TbImageBarrier){
                                          .image = texture->image.handle,
                                          .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
                                          .from = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                                          .to = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
                                          .before = VK_PIPELINE_STAGE_2_COPY_BIT,
                                          .before_access = VK_ACCESS_2_TRANSFER_WRITE_BIT,
                                          .after = VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT,
                                          .after_access = VK_ACCESS_2_SHADER_SAMPLED_READ_BIT,
                                      });
    return upload_submit(upload);
}

int32_t tb_gfx_texture_create(uint32_t width, uint32_t height, const uint8_t *rgba) {
    if (!tb_gfx.initialised) {
        return TB_ERR_STATE;
    }
    if (tb_gfx.lost) {
        return TB_ERR_DEVICE_LOST;
    }
    if (width == 0 || height == 0) {
        return TB_ERR_ARGUMENT;
    }
    uint32_t limit = tb_gfx.limits.maxImageDimension2D;
    if (width > TB_MAX_TEXTURE_SIDE || height > TB_MAX_TEXTURE_SIDE || width > limit || height > limit) {
        return TB_ERR_LIMIT;
    }
    uint32_t index = 0;
    int32_t code = take_slot(&tb_gfx.texture_slots, "textures", &index);
    if (code != TB_OK) {
        return code;
    }
    code = texture_upload(&tb_gfx.textures[index], (VkExtent2D){width, height}, rgba);
    if (code != TB_OK) {
        texture_free(index);
        return code;
    }
    return tb_slot_handle(&tb_gfx.texture_slots, index);
}

const TbTexture *tb_gfx_texture_find(int32_t handle) {
    if (handle == 0) {
        return &tb_gfx.white;
    }
    int32_t index = tb_slot_find(&tb_gfx.texture_slots, handle);
    return index < 0 ? NULL : &tb_gfx.textures[index];
}

int32_t tb_gfx_texture_destroy(int32_t texture) {
    return destroy_handle(&tb_gfx.texture_slots, texture);
}

// ---- Init and shutdown -----------------------------------------------------------------------

int32_t tb_gfx_resource_init(void) {
    static const uint8_t white[4] = {255, 255, 255, 255};
    tb_gfx.mesh_slots = (TbSlotTable){.slots = tb_gfx.mesh_slot_storage, .count = TB_MAX_MESHES, .kind = 0};
    tb_gfx.texture_slots = (TbSlotTable){.slots = tb_gfx.texture_slot_storage, .count = TB_MAX_TEXTURES, .kind = 1};
    return texture_upload(&tb_gfx.white, (VkExtent2D){1, 1}, white);
}

void tb_gfx_resource_shutdown(void) {
    for (uint32_t i = 0; i < TB_MAX_MESHES; i++) {
        tb_gfx_buffer_destroy(&tb_gfx.meshes[i].buffer);
    }
    for (uint32_t i = 0; i < TB_MAX_TEXTURES; i++) {
        tb_gfx_image_destroy(&tb_gfx.textures[i].image);
    }
    tb_gfx_image_destroy(&tb_gfx.white.image);
}
