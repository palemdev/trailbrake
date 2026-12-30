// The quality "photo". The world is drawn into 16 bits a colour, where light keeps its range, and each sample is kept. The passes
// here then find the shade in corners and the glow round bright things, and bring each sample into the screen's range.
//
//   the world -> shade, half as large -> soft shade
//   the world -> half, a quarter .. of it -> back up, each over the larger one: the glow
//   all of them -> the final image, or the smaller one of the world
//
// Its pipelines and pools are only made once somebody wants this quality.
#include "gfx_internal.h"
#include <math.h>
#include <string.h>

#define COUNT(array) ((uint32_t)(sizeof(array) / sizeof(array)[0]))
#define FIXED 4u // images in the second set of photo.glsl
#define MAX_ATTACHMENTS (TB_MAX_RETIRED_CHAINS + 4u)
#define GLOW 0.045f // the share of all light that a lens spreads

typedef enum Step { STEP_SHADE, STEP_SOFT, STEP_FIRST, STEP_DOWN, STEP_UP, STEP_END } Step;
_Static_assert(STEP_END + 1 == TB_PHOTO_STEPS, "a pipeline for each step");

typedef struct Push {
    float lens[4], step[4]; // see photo.glsl
} Push;

static int32_t step_create(Step step, VkPipeline *out) {
    static const struct {
        TbShader frag;
        VkFormat format; // undefined: that of the final image
    } STEPS[] = {
        [STEP_SHADE] = {TB_SHADER_PHOTO_SHADE_FRAG, TB_SHADE_FORMAT}, [STEP_SOFT] = {TB_SHADER_PHOTO_SOFT_FRAG, TB_SHADE_FORMAT},
        [STEP_FIRST] = {TB_SHADER_PHOTO_FIRST_FRAG, TB_GLOW_FORMAT},  [STEP_DOWN] = {TB_SHADER_PHOTO_DOWN_FRAG, TB_GLOW_FORMAT},
        [STEP_UP] = {TB_SHADER_PHOTO_UP_FRAG, TB_GLOW_FORMAT},        [STEP_END] = {TB_SHADER_PHOTO_END_FRAG, VK_FORMAT_UNDEFINED},
    };
    const VkFormat format = STEPS[step].format == VK_FORMAT_UNDEFINED ? tb_gfx.format : STEPS[step].format;
    const VkPipelineShaderStageCreateInfo stages[] = {
        {.sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, .stage = VK_SHADER_STAGE_VERTEX_BIT,
         .module = tb_gfx.shaders[TB_SHADER_SCREEN_VERT], .pName = "main"},
        {.sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, .stage = VK_SHADER_STAGE_FRAGMENT_BIT,
         .module = tb_gfx.shaders[STEPS[step].frag], .pName = "main"},
    };
    const VkPipelineVertexInputStateCreateInfo input = {.sType = VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO};
    const VkPipelineInputAssemblyStateCreateInfo assembly = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO, .topology = VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST};
    const VkPipelineViewportStateCreateInfo viewport = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO, .viewportCount = 1, .scissorCount = 1};
    const VkPipelineRasterizationStateCreateInfo raster = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO, .cullMode = VK_CULL_MODE_NONE, .lineWidth = 1.0f};
    const VkPipelineMultisampleStateCreateInfo multisample = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO, .rasterizationSamples = VK_SAMPLE_COUNT_1_BIT};
    const VkPipelineColorBlendAttachmentState over = {
        .blendEnable = step == STEP_UP,
        .srcColorBlendFactor = VK_BLEND_FACTOR_SRC_ALPHA,
        .dstColorBlendFactor = VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA,
        .srcAlphaBlendFactor = VK_BLEND_FACTOR_ONE,
        .dstAlphaBlendFactor = VK_BLEND_FACTOR_ZERO,
        .colorWriteMask = VK_COLOR_COMPONENT_R_BIT | VK_COLOR_COMPONENT_G_BIT | VK_COLOR_COMPONENT_B_BIT | VK_COLOR_COMPONENT_A_BIT,
    };
    const VkPipelineColorBlendStateCreateInfo blend = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO, .attachmentCount = 1, .pAttachments = &over};
    const VkDynamicState states[] = {VK_DYNAMIC_STATE_VIEWPORT, VK_DYNAMIC_STATE_SCISSOR};
    const VkPipelineDynamicStateCreateInfo dynamic = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO, .dynamicStateCount = COUNT(states), .pDynamicStates = states};
    const VkPipelineRenderingCreateInfo rendering = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO, .colorAttachmentCount = 1, .pColorAttachmentFormats = &format};
    const VkGraphicsPipelineCreateInfo info = {
        .sType = VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO,
        .pNext = &rendering,
        .stageCount = COUNT(stages),
        .pStages = stages,
        .pVertexInputState = &input,
        .pInputAssemblyState = &assembly,
        .pViewportState = &viewport,
        .pRasterizationState = &raster,
        .pMultisampleState = &multisample,
        .pColorBlendState = &blend,
        .pDynamicState = &dynamic,
        .layout = tb_gfx.photo.pipeline_layout,
    };
    const VkResult result = vkCreateGraphicsPipelines(tb_gfx.device, VK_NULL_HANDLE, 1, &info, NULL, out);
    if (result != VK_SUCCESS) {
        *out = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateGraphicsPipelines");
    }
    return TB_OK;
}

static int32_t layouts_create(void) {
    TbPhoto *photo = &tb_gfx.photo;
    VkDescriptorSetLayoutBinding bindings[FIXED];
    for (uint32_t i = 0; i < FIXED; i++) {
        bindings[i] = (VkDescriptorSetLayoutBinding){i, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, NULL};
    }
    const VkDescriptorSetLayoutCreateInfo layout = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO, .bindingCount = FIXED, .pBindings = bindings};
    VkResult result = vkCreateDescriptorSetLayout(tb_gfx.device, &layout, NULL, &photo->layout);
    if (result != VK_SUCCESS) {
        photo->layout = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateDescriptorSetLayout");
    }
    const VkDescriptorSetLayout sets[] = {tb_gfx.set_layout, photo->layout};
    const VkPushConstantRange push = {VK_SHADER_STAGE_FRAGMENT_BIT, 0, sizeof(Push)};
    const VkPipelineLayoutCreateInfo all = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO,
        .setLayoutCount = COUNT(sets),
        .pSetLayouts = sets,
        .pushConstantRangeCount = 1,
        .pPushConstantRanges = &push,
    };
    result = vkCreatePipelineLayout(tb_gfx.device, &all, NULL, &photo->pipeline_layout);
    if (result != VK_SUCCESS) {
        photo->pipeline_layout = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreatePipelineLayout");
    }
    const uint32_t single = TB_GLOWS + TB_SHADES;
    const VkDescriptorPoolSize size = {VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, MAX_ATTACHMENTS * (single + FIXED)};
    const VkDescriptorPoolCreateInfo pool = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO,
        .flags = VK_DESCRIPTOR_POOL_CREATE_FREE_DESCRIPTOR_SET_BIT,
        .maxSets = MAX_ATTACHMENTS * (single + 1),
        .poolSizeCount = 1,
        .pPoolSizes = &size,
    };
    result = vkCreateDescriptorPool(tb_gfx.device, &pool, NULL, &photo->pool);
    if (result != VK_SUCCESS) {
        photo->pool = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateDescriptorPool");
    }
    return TB_OK;
}

static void pipelines_destroy(void) {
    TbPhoto *photo = &tb_gfx.photo;
    for (uint32_t i = 0; i < TB_PHOTO_STEPS; i++) {
        vkDestroyPipeline(tb_gfx.device, photo->steps[i], NULL);
        photo->steps[i] = VK_NULL_HANDLE;
    }
    for (uint32_t i = 0; i < TB_PIPELINE_COUNT; i++) {
        vkDestroyPipeline(tb_gfx.device, photo->world[0][i], NULL);
        vkDestroyPipeline(tb_gfx.device, photo->world[1][i], NULL);
        photo->world[0][i] = photo->world[1][i] = VK_NULL_HANDLE;
    }
    photo->format = VK_FORMAT_UNDEFINED;
}

static int32_t pipelines_create(void) {
    TbPhoto *photo = &tb_gfx.photo;
    int32_t code = TB_OK;
    for (uint32_t i = 0; i < TB_PHOTO_STEPS && code == TB_OK; i++) {
        code = step_create((Step)i, &photo->steps[i]);
        code = code == TB_OK ? tb_gfx_photo_go_on() : code;
    }
    if (code == TB_OK) {
        code = tb_gfx_pipelines_for_photo(photo->world);
    }
    if (code != TB_OK) {
        pipelines_destroy();
    }
    return code;
}

// A driver takes a second or more to compile them, unless it has done so before. With a window, a thread of its own does that
// while the frames go on in the quality that is in use. Until it has ended, nobody else touches the pipelines or tb_gfx.format.
static struct {
    SDL_Thread *thread;
    _Atomic bool is_done;
    _Atomic bool is_unwanted; // so it ends after the pipeline that it is at
    int32_t code;
    bool has_failed;
} maker;

static int SDLCALL make(void *unused) {
    (void)unused;
    maker.code = pipelines_create();
    maker.is_done = true;
    return 0;
}

int32_t tb_gfx_photo_go_on(void) {
    return maker.is_unwanted ? TB_SKIPPED : TB_OK;
}

void tb_gfx_photo_abandon(void) {
    maker.is_unwanted = true;
    tb_gfx_photo_settle();
    maker.is_unwanted = false;
}

void tb_gfx_photo_settle(void) {
    if (!maker.thread) {
        return;
    }
    SDL_WaitThread(maker.thread, NULL);
    maker.thread = NULL;
    maker.has_failed = maker.code != TB_OK && maker.code != TB_SKIPPED;
    if (maker.code == TB_OK) {
        tb_gfx.photo.format = tb_gfx.format;
    }
}

bool tb_gfx_photo_is_ready(void) {
    return !maker.thread && tb_gfx.photo.format == tb_gfx.format;
}

bool tb_gfx_photo_has_failed(void) {
    return maker.has_failed;
}

void tb_gfx_photo_forget(void) {
    maker.has_failed = false;
}

// All but the pipelines. None is there afterwards.
static int32_t begin(void) {
    const int32_t code = tb_gfx_wait(tb_gfx.submitted, TB_FRAME_TIMEOUT);
    if (code != TB_OK) {
        return code;
    }
    if (!tb_gfx.photo.pool) {
        tb_gfx_photo_shutdown(); // of what an earlier failure has left
        return layouts_create();
    }
    pipelines_destroy();
    tb_gfx.photo.format = VK_FORMAT_UNDEFINED;
    return TB_OK;
}

int32_t tb_gfx_photo_prepare(void) {
    tb_gfx_photo_settle();
    if (tb_gfx_photo_is_ready()) {
        return TB_OK;
    }
    int32_t code = begin();
    if (code == TB_OK) {
        code = pipelines_create();
    }
    if (code == TB_OK) {
        tb_gfx.photo.format = tb_gfx.format;
    }
    return code;
}

int32_t tb_gfx_photo_advance(void) {
    if (maker.thread) {
        if (!maker.is_done) {
            return TB_OK;
        }
        tb_gfx_photo_settle();
        return maker.code;
    }
    int32_t code = begin();
    if (code == TB_OK) {
        maker.is_done = false;
        maker.thread = SDL_CreateThread(make, "photo pipelines", NULL);
        if (!maker.thread) {
            code = tb_gfx_photo_prepare();
        }
    }
    maker.has_failed = code == TB_ERR_GRAPHICS;
    return code;
}

void tb_gfx_photo_shutdown(void) {
    tb_gfx_photo_abandon();
    maker.has_failed = false;
    TbPhoto *photo = &tb_gfx.photo;
    pipelines_destroy();
    vkDestroyPipelineLayout(tb_gfx.device, photo->pipeline_layout, NULL);
    vkDestroyDescriptorPool(tb_gfx.device, photo->pool, NULL);
    vkDestroyDescriptorSetLayout(tb_gfx.device, photo->layout, NULL);
    *photo = (TbPhoto){0};
}

// ---- Images ----------------------------------------------------------------------------------

static int32_t set_allocate(VkDescriptorSetLayout layout, VkDescriptorSet *out) {
    const VkDescriptorSetAllocateInfo info = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
        .descriptorPool = tb_gfx.photo.pool,
        .descriptorSetCount = 1,
        .pSetLayouts = &layout,
    };
    const VkResult result = vkAllocateDescriptorSets(tb_gfx.device, &info, out);
    if (result != VK_SUCCESS) {
        *out = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkAllocateDescriptorSets");
    }
    return TB_OK;
}

static void set_write(VkDescriptorSet set, uint32_t binding, VkImageView view, VkImageLayout layout) {
    const VkDescriptorImageInfo image = {.sampler = tb_gfx.sampler, .imageView = view, .imageLayout = layout};
    const VkWriteDescriptorSet write = {
        .sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
        .dstSet = set,
        .dstBinding = binding,
        .descriptorCount = 1,
        .descriptorType = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
        .pImageInfo = &image,
    };
    vkUpdateDescriptorSets(tb_gfx.device, 1, &write, 0, NULL);
}

static uint32_t halved(uint32_t size, uint32_t times) {
    return (size >> times) > 0 ? size >> times : 1;
}

static int32_t step_image(VkExtent2D extent, VkFormat format, TbMemory memory, TbStepImage *out) {
    out->extent = extent;
    int32_t code = tb_gfx_image_create(extent, format, VK_SAMPLE_COUNT_1_BIT,
                                       VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_SAMPLED_BIT, VK_IMAGE_ASPECT_COLOR_BIT,
                                       memory, &out->image);
    if (code == TB_OK) {
        code = set_allocate(tb_gfx.set_layout, &out->set);
    }
    if (code == TB_OK) {
        set_write(out->set, 0, out->image.view, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
    }
    return code;
}

int32_t tb_gfx_photo_images_create(TbAttachments *attachments, TbMemory memory) {
    const VkExtent2D whole = attachments->extent;
    TbPhotoImages *images = &attachments->photo;
    int32_t code = TB_OK;
    for (uint32_t i = 0; i < TB_GLOWS && code == TB_OK; i++) {
        code = step_image((VkExtent2D){halved(whole.width, i + 1), halved(whole.height, i + 1)}, TB_GLOW_FORMAT, memory, &images->glows[i]);
    }
    for (uint32_t i = 0; i < TB_SHADES && code == TB_OK; i++) {
        code = step_image((VkExtent2D){halved(whole.width, 1), halved(whole.height, 1)}, TB_SHADE_FORMAT, memory, &images->shades[i]);
    }
    if (code == TB_OK) {
        code = set_allocate(tb_gfx.photo.layout, &images->set);
    }
    if (code == TB_OK) {
        set_write(images->set, 0, attachments->colour.view, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
        set_write(images->set, 1, attachments->depth.view, VK_IMAGE_LAYOUT_DEPTH_READ_ONLY_OPTIMAL);
        set_write(images->set, 2, images->shades[1].image.view, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
        set_write(images->set, 3, images->glows[0].image.view, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL);
    }
    return code;
}

static void set_free(VkDescriptorSet *set) {
    if (*set) {
        (void)vkFreeDescriptorSets(tb_gfx.device, tb_gfx.photo.pool, 1, set);
    }
    *set = VK_NULL_HANDLE;
}

void tb_gfx_photo_images_destroy(TbPhotoImages *images) {
    for (uint32_t i = 0; i < TB_GLOWS; i++) {
        tb_gfx_image_destroy(&images->glows[i].image);
        set_free(&images->glows[i].set);
    }
    for (uint32_t i = 0; i < TB_SHADES; i++) {
        tb_gfx_image_destroy(&images->shades[i].image);
        set_free(&images->shades[i].set);
    }
    set_free(&images->set);
}

// ---- Recording -------------------------------------------------------------------------------

static void barrier(VkCommandBuffer cmd, VkImage image, bool to_read, bool keep) {
    const TbImageBarrier write = {
        .image = image,
        .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
        .from = keep ? VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL : VK_IMAGE_LAYOUT_UNDEFINED,
        .to = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .before = VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT,
        .after = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
        .after_access = VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT | VK_ACCESS_2_COLOR_ATTACHMENT_READ_BIT,
    };
    const TbImageBarrier read = {
        .image = image,
        .aspect = VK_IMAGE_ASPECT_COLOR_BIT,
        .from = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .to = VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL,
        .before = VK_PIPELINE_STAGE_2_COLOR_ATTACHMENT_OUTPUT_BIT,
        .before_access = VK_ACCESS_2_COLOR_ATTACHMENT_WRITE_BIT,
        .after = VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT,
        .after_access = VK_ACCESS_2_SHADER_SAMPLED_READ_BIT,
    };
    tb_gfx_image_barrier(cmd, to_read ? &read : &write);
}

static void step_record(VkCommandBuffer cmd, Step step, VkImageView view, VkExtent2D extent, VkDescriptorSet source, const Push *push) {
    const VkRenderingAttachmentInfo colour = {
        .sType = VK_STRUCTURE_TYPE_RENDERING_ATTACHMENT_INFO,
        .imageView = view,
        .imageLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .loadOp = step == STEP_UP ? VK_ATTACHMENT_LOAD_OP_LOAD : VK_ATTACHMENT_LOAD_OP_DONT_CARE,
        .storeOp = VK_ATTACHMENT_STORE_OP_STORE,
    };
    const VkRect2D area = {.extent = extent};
    const VkRenderingInfo rendering = {
        .sType = VK_STRUCTURE_TYPE_RENDERING_INFO, .renderArea = area, .layerCount = 1, .colorAttachmentCount = 1, .pColorAttachments = &colour};
    const VkViewport viewport = {.width = (float)extent.width, .height = (float)extent.height, .maxDepth = 1.0f};
    vkCmdBeginRendering(cmd, &rendering);
    vkCmdSetViewport(cmd, 0, 1, &viewport);
    vkCmdSetScissor(cmd, 0, 1, &area);
    vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.photo.steps[step]);
    if (source) {
        vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.photo.pipeline_layout, 0, 1, &source, 0, NULL);
    }
    vkCmdPushConstants(cmd, tb_gfx.photo.pipeline_layout, VK_SHADER_STAGE_FRAGMENT_BIT, 0, sizeof *push, push);
    vkCmdDraw(cmd, 3, 1, 0, 0);
    vkCmdEndRendering(cmd);
}

static void into(VkCommandBuffer cmd, Step step, const TbStepImage *image, VkDescriptorSet source, const Push *push) {
    barrier(cmd, image->image.handle, false, step == STEP_UP);
    step_record(cmd, step, image->image.view, image->extent, source, push);
    barrier(cmd, image->image.handle, true, false);
}

static float row_length(const float matrix[16], uint32_t row) {
    const float x = matrix[row], y = matrix[row + 4], z = matrix[row + 8];
    return sqrtf(x * x + y * y + z * z);
}

// The world's image and its depths have just been drawn. `out` is a colour attachment, and stays one.
void tb_gfx_photo_record(VkCommandBuffer cmd, const TbAttachments *attachments, const float view_projection[16], bool has_shade,
                         bool is_photo, VkImageView out) {
    const TbPhotoImages *images = &attachments->photo;
    barrier(cmd, attachments->colour.handle, true, false);
    tb_gfx_image_barrier(cmd, &(TbImageBarrier){
                                  .image = attachments->depth.handle,
                                  .aspect = VK_IMAGE_ASPECT_DEPTH_BIT,
                                  .from = VK_IMAGE_LAYOUT_DEPTH_ATTACHMENT_OPTIMAL,
                                  .to = VK_IMAGE_LAYOUT_DEPTH_READ_ONLY_OPTIMAL,
                                  .before = VK_PIPELINE_STAGE_2_LATE_FRAGMENT_TESTS_BIT,
                                  .before_access = VK_ACCESS_2_DEPTH_STENCIL_ATTACHMENT_WRITE_BIT,
                                  .after = VK_PIPELINE_STAGE_2_FRAGMENT_SHADER_BIT,
                                  .after_access = VK_ACCESS_2_SHADER_SAMPLED_READ_BIT,
                              });
    // The first three parts of a projection's rows are as long as what it stretches by, and the last row's is 1.
    Push push = {.step = {0, 0, GLOW, is_photo ? 1.0f : 0.0f}};
    const float across = row_length(view_projection, 0), down = row_length(view_projection, 1);
    push.lens[0] = across > 0.0f ? 1.0f / across : 1.0f;
    push.lens[1] = down > 0.0f ? 1.0f / down : 1.0f;
    push.lens[2] = view_projection[14];
    push.lens[3] = has_shade ? 1.0f : 0.0f;
    vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, tb_gfx.photo.pipeline_layout, 1, 1, &images->set, 0, NULL);
    if (has_shade) {
        into(cmd, STEP_SHADE, &images->shades[0], images->glows[0].set, &push);
        into(cmd, STEP_SOFT, &images->shades[1], images->shades[0].set, &push);
    } else { // nobody looks at it, but it is bound
        barrier(cmd, images->shades[1].image.handle, false, false);
        barrier(cmd, images->shades[1].image.handle, true, false);
    }
    into(cmd, STEP_FIRST, &images->glows[0], images->shades[1].set, &push);
    for (uint32_t i = 1; i < TB_GLOWS; i++) {
        push.step[0] = 1.0f / (float)images->glows[i - 1].extent.width;
        push.step[1] = 1.0f / (float)images->glows[i - 1].extent.height;
        into(cmd, STEP_DOWN, &images->glows[i], images->glows[i - 1].set, &push);
    }
    for (uint32_t i = TB_GLOWS - 1; i > 0; i--) {
        push.step[0] = 1.0f / (float)images->glows[i].extent.width;
        push.step[1] = 1.0f / (float)images->glows[i].extent.height;
        into(cmd, STEP_UP, &images->glows[i - 1], images->glows[i].set, &push);
    }
    step_record(cmd, STEP_END, out, attachments->extent, images->glows[0].set, &push);
}
