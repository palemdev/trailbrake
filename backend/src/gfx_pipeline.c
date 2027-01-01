#include "gfx_internal.h"
#include <SDL3/SDL_cpuinfo.h>
#include <SDL3/SDL_events.h>
#include <SDL3/SDL_thread.h>
#include <SDL3/SDL_timer.h>
#include <stdatomic.h>
#include <string.h>

// The renderings of an image. Each has its own attachments.
typedef enum Pass {
    PASS_WORLD,  // multisampled colours and 32 bits of depth
    PASS_MAP,    // 16 bits of depth and no colours
    PASS_SCREEN, // the final image alone
} Pass;

typedef struct PipelineDesc {
    TbShader vert, frag;
    VkPrimitiveTopology topology;
    const VkVertexInputBindingDescription *bindings;
    uint32_t binding_count;
    const VkVertexInputAttributeDescription *attributes;
    uint32_t attribute_count;
    bool depth_test, depth_write;
    VkCompareOp depth_compare;
    const VkPipelineColorBlendAttachmentState *blend;
    Pass pass;
    uint32_t kind; // of the mesh's fragment shader: 0 solid, 1 a ghost, 2 glass, 3 leaves
} PipelineDesc;

#define LEAVES 3u

#define NO_SHADER TB_SHADER_COUNT

#define VEC2 VK_FORMAT_R32G32_SFLOAT
#define VEC3 VK_FORMAT_R32G32B32_SFLOAT
#define VEC4 VK_FORMAT_R32G32B32A32_SFLOAT
#define COUNT(array) ((uint32_t)(sizeof(array) / sizeof(array)[0]))

// The GPU reads the interface's own structs, so their layout is fixed here.
_Static_assert(sizeof(TbVertex) == 40 && sizeof(TbLineVertex) == 28, "vertex layout");
_Static_assert(sizeof(TbDraw) == 88 && offsetof(TbDraw, tint) == 64, "draw layout");
_Static_assert(sizeof(TbQuad) == 56 && offsetof(TbQuad, u0) == 16 && offsetof(TbQuad, colour) == 32, "quad layout");
// A multiple of 256, which is as much as a GPU may ask for between two blocks in a buffer.
_Static_assert(sizeof(TbFrameBlock) == 1280, "uniform block layout");

#define PUSH_SIZE 64u // a matrix; 128 bytes are guaranteed

static const VkVertexInputBindingDescription mesh_bindings[] = {
    {0, sizeof(TbVertex), VK_VERTEX_INPUT_RATE_VERTEX},
    {1, sizeof(TbDraw), VK_VERTEX_INPUT_RATE_INSTANCE},
};
static const VkVertexInputAttributeDescription mesh_attributes[] = {
    {0, 0, VEC3, offsetof(TbVertex, position)},
    {1, 0, VK_FORMAT_R16G16_SNORM, offsetof(TbVertex, packed_normal)},
    {2, 0, VEC3, offsetof(TbVertex, colour)},
    {8, 0, VEC2, offsetof(TbVertex, place)},
    {9, 0, VK_FORMAT_R8G8B8A8_UINT, offsetof(TbVertex, surface)}, // its bits from the lowest on
    {3, 1, VEC4, 0}, // the columns of transform
    {4, 1, VEC4, 16},
    {5, 1, VEC4, 32},
    {6, 1, VEC4, 48},
    {7, 1, VEC4, offsetof(TbDraw, tint)},
};
static const VkVertexInputBindingDescription line_bindings[] = {
    {0, sizeof(TbLineVertex), VK_VERTEX_INPUT_RATE_VERTEX},
};
static const VkVertexInputAttributeDescription line_attributes[] = {
    {0, 0, VEC3, offsetof(TbLineVertex, position)},
    {1, 0, VEC4, offsetof(TbLineVertex, colour)},
};
static const VkVertexInputBindingDescription quad_bindings[] = {
    {0, sizeof(TbQuad), VK_VERTEX_INPUT_RATE_INSTANCE},
};
static const VkVertexInputAttributeDescription quad_attributes[] = {
    {0, 0, VEC4, offsetof(TbQuad, x)},
    {1, 0, VEC4, offsetof(TbQuad, u0)},
    {2, 0, VEC4, offsetof(TbQuad, colour)},
};

#define RGB (VK_COLOR_COMPONENT_R_BIT | VK_COLOR_COMPONENT_G_BIT | VK_COLOR_COMPONENT_B_BIT)
#define RGBA (RGB | VK_COLOR_COMPONENT_A_BIT)

static const VkPipelineColorBlendAttachmentState OPAQUE = {.colorWriteMask = RGBA};
// Its alpha isn't for the picture, which stays as solid as it was.
static const VkPipelineColorBlendAttachmentState COLOUR_ALONE = {.colorWriteMask = RGB};
static const VkPipelineColorBlendAttachmentState OVER = {
    .blendEnable = true,
    .srcColorBlendFactor = VK_BLEND_FACTOR_SRC_ALPHA,
    .dstColorBlendFactor = VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA,
    .colorBlendOp = VK_BLEND_OP_ADD,
    .srcAlphaBlendFactor = VK_BLEND_FACTOR_ONE,
    .dstAlphaBlendFactor = VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA,
    .alphaBlendOp = VK_BLEND_OP_ADD,
    .colorWriteMask = RGBA,
};
// For a colour that is multiplied by its alpha already, so that light mirrored by glass stays whole.
static const VkPipelineColorBlendAttachmentState ONTO = {
    .blendEnable = true,
    .srcColorBlendFactor = VK_BLEND_FACTOR_ONE,
    .dstColorBlendFactor = VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA,
    .colorBlendOp = VK_BLEND_OP_ADD,
    .srcAlphaBlendFactor = VK_BLEND_FACTOR_ONE,
    .dstAlphaBlendFactor = VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA,
    .alphaBlendOp = VK_BLEND_OP_ADD,
    .colorWriteMask = RGBA,
};
static const VkPipelineColorBlendAttachmentState NOTHING = {.colorWriteMask = 0};
#define MESH_INPUT VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST, \
    mesh_bindings, COUNT(mesh_bindings), mesh_attributes, COUNT(mesh_attributes)

// Depth is reversed: 1 is near and 0 is far.
static const PipelineDesc PIPELINES[TB_PIPELINE_COUNT] = {
    [TB_PIPELINE_MESH] = {
        TB_SHADER_MESH_VERT, TB_SHADER_MESH_FRAG, MESH_INPUT,
        true, true, VK_COMPARE_OP_GREATER, &OPAQUE, PASS_WORLD, 0,
    },
    [TB_PIPELINE_GHOST_DEPTH] = {
        TB_SHADER_MESH_VERT, NO_SHADER, MESH_INPUT,
        true, true, VK_COMPARE_OP_GREATER, &NOTHING, PASS_WORLD, 0,
    },
    [TB_PIPELINE_GHOST] = {
        TB_SHADER_MESH_VERT, TB_SHADER_MESH_FRAG, MESH_INPUT,
        true, false, VK_COMPARE_OP_EQUAL, &ONTO, PASS_WORLD, 1,
    },
    [TB_PIPELINE_GLASS] = {
        TB_SHADER_MESH_VERT, TB_SHADER_MESH_FRAG, MESH_INPUT,
        true, false, VK_COMPARE_OP_GREATER, &ONTO, PASS_WORLD, 2,
    },
    // "or equal", so that a line on a surface wins where depths are the same.
    [TB_PIPELINE_LINE] = {
        TB_SHADER_LINE_VERT, TB_SHADER_LINE_FRAG, VK_PRIMITIVE_TOPOLOGY_LINE_LIST,
        line_bindings, COUNT(line_bindings), line_attributes, COUNT(line_attributes),
        true, false, VK_COMPARE_OP_GREATER_OR_EQUAL, &OVER, PASS_WORLD, 0,
    },
    // Pushed away from the sun a little, or a surface would throw a shadow on itself. light.glsl does the rest.
    [TB_PIPELINE_MAP] = {
        TB_SHADER_MAP_VERT, NO_SHADER, MESH_INPUT,
        true, true, VK_COMPARE_OP_GREATER, NULL, PASS_MAP, 0,
    },
    [TB_PIPELINE_LEAVES] = {
        TB_SHADER_MESH_VERT, TB_SHADER_MESH_FRAG, MESH_INPUT,
        true, true, VK_COMPARE_OP_GREATER, &COLOUR_ALONE, PASS_WORLD, LEAVES,
    },
    [TB_PIPELINE_MAP_LEAVES] = {
        TB_SHADER_LEAF_VERT, TB_SHADER_LEAF_FRAG, MESH_INPUT,
        true, true, VK_COMPARE_OP_GREATER, NULL, PASS_MAP, 0,
    },
    [TB_PIPELINE_SCREEN] = {
        TB_SHADER_SCREEN_VERT, TB_SHADER_QUAD_FRAG, VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST, NULL, 0, NULL, 0,
        false, false, VK_COMPARE_OP_ALWAYS, &OPAQUE, PASS_SCREEN, 0,
    },
    [TB_PIPELINE_QUAD] = {
        TB_SHADER_QUAD_VERT, TB_SHADER_QUAD_FRAG, VK_PRIMITIVE_TOPOLOGY_TRIANGLE_STRIP,
        quad_bindings, COUNT(quad_bindings), quad_attributes, COUNT(quad_attributes),
        false, false, VK_COMPARE_OP_ALWAYS, &OVER, PASS_SCREEN, 0,
    },
    // Quads over nothing leave colours that are multiplied by their alpha.
    [TB_PIPELINE_PANE] = {
        TB_SHADER_PANE_VERT, TB_SHADER_QUAD_FRAG, VK_PRIMITIVE_TOPOLOGY_TRIANGLE_STRIP, NULL, 0, NULL, 0,
        false, false, VK_COMPARE_OP_ALWAYS, &ONTO, PASS_SCREEN, 0,
    },
};

static bool shades_meshes(TbShader frag) {
    return frag == TB_SHADER_MESH_FRAG || frag == TB_SHADER_PHOTO_MESH_FRAG || frag == TB_SHADER_PHOTO_LEAVES_FRAG;
}

static int32_t create(const PipelineDesc *desc, bool is_dark, VkFormat format, VkPipeline *out) {
    const bool has_frag = desc->frag != NO_SHADER, is_map = desc->pass == PASS_MAP;
    const uint32_t constants[] = {desc->kind, is_dark ? VK_TRUE : VK_FALSE, (uint32_t)tb_gfx.samples};
    const VkSpecializationMapEntry entries[] = {
        {0, 0, sizeof *constants}, {1, sizeof *constants, sizeof *constants}, {2, 2 * sizeof *constants, sizeof *constants}};
    const VkSpecializationInfo special = {COUNT(entries), entries, sizeof constants, constants};
    const VkPipelineShaderStageCreateInfo stages[] = {
        {
            .sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO,
            .stage = VK_SHADER_STAGE_VERTEX_BIT,
            .module = tb_gfx.shaders[desc->vert],
            .pName = "main",
        },
        {
            .sType = VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO,
            .stage = VK_SHADER_STAGE_FRAGMENT_BIT,
            .module = has_frag ? tb_gfx.shaders[desc->frag] : VK_NULL_HANDLE,
            .pName = "main",
            .pSpecializationInfo = shades_meshes(desc->frag) ? &special : NULL,
        },
    };
    const VkPipelineVertexInputStateCreateInfo input = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO,
        .vertexBindingDescriptionCount = desc->binding_count,
        .pVertexBindingDescriptions = desc->bindings,
        .vertexAttributeDescriptionCount = desc->attribute_count,
        .pVertexAttributeDescriptions = desc->attributes,
    };
    const VkPipelineInputAssemblyStateCreateInfo assembly = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO,
        .topology = desc->topology,
    };
    const VkPipelineViewportStateCreateInfo viewport = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO,
        .viewportCount = 1,
        .scissorCount = 1,
    };
    const VkPipelineRasterizationStateCreateInfo raster = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO,
        .polygonMode = VK_POLYGON_MODE_FILL,
        .cullMode = VK_CULL_MODE_NONE, // the interface doesn't fix a winding order
        .frontFace = VK_FRONT_FACE_COUNTER_CLOCKWISE,
        .depthBiasEnable = is_map,
        .depthBiasConstantFactor = -2.0f,
        .depthBiasSlopeFactor = -1.5f,
        .lineWidth = 1.0f,
    };
    const VkPipelineMultisampleStateCreateInfo multisample = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO,
        .rasterizationSamples = desc->pass == PASS_WORLD ? tb_gfx.samples : VK_SAMPLE_COUNT_1_BIT,
        // Its alpha says how many of a pixel's samples it covers. For the quality "photo", the shader says so by itself.
        .alphaToCoverageEnable = desc->kind == LEAVES && desc->frag == TB_SHADER_MESH_FRAG,
    };
    const VkPipelineDepthStencilStateCreateInfo depth = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO,
        .depthTestEnable = desc->depth_test,
        .depthWriteEnable = desc->depth_write,
        .depthCompareOp = desc->depth_compare,
    };
    const VkPipelineColorBlendStateCreateInfo blend = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO,
        .attachmentCount = is_map ? 0 : 1,
        .pAttachments = desc->blend,
    };
    const VkDynamicState dynamic_states[] = {VK_DYNAMIC_STATE_VIEWPORT, VK_DYNAMIC_STATE_SCISSOR};
    const VkPipelineDynamicStateCreateInfo dynamic = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO,
        .dynamicStateCount = COUNT(dynamic_states),
        .pDynamicStates = dynamic_states,
    };
    const VkPipelineRenderingCreateInfo rendering = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_RENDERING_CREATE_INFO,
        .colorAttachmentCount = is_map ? 0 : 1,
        .pColorAttachmentFormats = &format,
        .depthAttachmentFormat = is_map                    ? VK_FORMAT_D16_UNORM
                                 : desc->pass == PASS_WORLD ? VK_FORMAT_D32_SFLOAT
                                                            : VK_FORMAT_UNDEFINED,
    };
    const VkGraphicsPipelineCreateInfo info = {
        .sType = VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO,
        .pNext = &rendering,
        .stageCount = has_frag ? COUNT(stages) : 1,
        .pStages = stages,
        .pVertexInputState = &input,
        .pInputAssemblyState = &assembly,
        .pViewportState = &viewport,
        .pRasterizationState = &raster,
        .pMultisampleState = &multisample,
        .pDepthStencilState = &depth,
        .pColorBlendState = &blend,
        .pDynamicState = &dynamic,
        .layout = tb_gfx.pipeline_layout,
    };
    VkResult result = vkCreateGraphicsPipelines(tb_gfx.device, VK_NULL_HANDLE, 1, &info, NULL, out);
    if (result != VK_SUCCESS) {
        *out = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateGraphicsPipelines");
    }
    return TB_OK;
}

static void destroy_pipelines(VkPipeline pipelines[TB_PIPELINE_COUNT]) {
    for (uint32_t i = 0; i < TB_PIPELINE_COUNT; i++) {
        vkDestroyPipeline(tb_gfx.device, pipelines[i], NULL);
        pipelines[i] = VK_NULL_HANDLE;
    }
}

// A driver takes two seconds or more to compile them all, unless it has done so before: at the first start of a new version, and
// after an update of the driver. So several threads share them, and the window goes on answering the system meanwhile.
#define MAX_MAKERS 8

typedef struct Making {
    VkFormat format;
    _Atomic uint32_t next, ended;
    _Atomic int32_t code; // of the first one that failed, and then no more are begun
    VkPipeline pipelines[2][TB_PIPELINE_COUNT]; // the second ones for the dark, where there are any
} Making;

static int SDLCALL make_some(void *data) {
    Making *making = data;
    for (uint32_t i; making->code == TB_OK && (i = making->next++) < 2 * TB_PIPELINE_COUNT;) {
        const bool is_dark = i >= TB_PIPELINE_COUNT;
        const PipelineDesc *desc = &PIPELINES[i % TB_PIPELINE_COUNT];
        if (is_dark && desc->frag != TB_SHADER_MESH_FRAG) {
            continue;
        }
        const int32_t code = create(desc, is_dark, making->format, &making->pipelines[is_dark][i % TB_PIPELINE_COUNT]);
        int32_t before = TB_OK;
        if (code != TB_OK) {
            (void)atomic_compare_exchange_strong(&making->code, &before, code);
        }
    }
    making->ended++;
    return 0;
}

// The window's own thread calls this, as only that one may take the system's messages. They wait in SDL's queue.
static int32_t make_all(Making *making) {
    SDL_Thread *threads[MAX_MAKERS];
    uint32_t count = 0;
    const int cores = SDL_GetNumLogicalCPUCores();
    const uint32_t wanted = cores < 2 ? 1 : cores > MAX_MAKERS ? MAX_MAKERS : (uint32_t)cores;
    while (count < wanted && (threads[count] = SDL_CreateThread(make_some, "pipelines", making)) != NULL) {
        count++;
    }
    if (count == 0) {
        (void)make_some(making);
    }
    while (count > 0 && making->ended < count) {
        if (tb_gfx.window) {
            SDL_PumpEvents();
        }
        SDL_Delay(1);
    }
    for (uint32_t i = 0; i < count; i++) {
        SDL_WaitThread(threads[i], NULL);
    }
    return making->code;
}

int32_t tb_gfx_pipeline_set_format(VkFormat format) {
    if (tb_gfx.format == format) {
        return tb_gfx_is_photo() ? tb_gfx_photo_prepare() : TB_OK; // which may have failed the last time
    }
    int32_t code = tb_gfx_wait(tb_gfx.submitted, TB_FRAME_TIMEOUT);
    if (code != TB_OK) {
        return code;
    }
    tb_gfx_photo_abandon(); // it reads the format
    // Keep the old pipelines until the new ones exist, so that a failure leaves offscreen images working.
    Making making = {.format = format, .code = TB_OK};
    code = make_all(&making);
    if (code != TB_OK) {
        destroy_pipelines(making.pipelines[0]);
        destroy_pipelines(making.pipelines[1]);
        return code;
    }
    destroy_pipelines(tb_gfx.pipelines);
    destroy_pipelines(tb_gfx.dark_pipelines);
    memcpy(tb_gfx.pipelines, making.pipelines[0], sizeof making.pipelines[0]);
    memcpy(tb_gfx.dark_pipelines, making.pipelines[1], sizeof making.pipelines[1]);
    tb_gfx.format = format;
    return tb_gfx_is_photo() ? tb_gfx_photo_prepare() : TB_OK;
}

// The same with the shaders that keep light in its range. The alpha of that image is not for the picture: see photo.glsl.
static PipelineDesc for_photo(const PipelineDesc *plain, VkPipelineColorBlendAttachmentState *blend) {
    PipelineDesc desc = *plain;
    switch (plain->frag) {
        case TB_SHADER_MESH_FRAG: desc.frag = plain->kind == 3 ? TB_SHADER_PHOTO_LEAVES_FRAG : TB_SHADER_PHOTO_MESH_FRAG; break;
        case TB_SHADER_LINE_FRAG: desc.frag = TB_SHADER_PHOTO_LINE_FRAG; break;
        case TB_SHADER_LEAF_FRAG: desc.frag = TB_SHADER_PHOTO_LEAF_FRAG; break;
        default: break;
    }
    if (plain->blend && plain->blend != &NOTHING) {
        *blend = *plain->blend;
        blend->colorWriteMask = RGBA;
        blend->srcAlphaBlendFactor = VK_BLEND_FACTOR_ZERO;
        desc.blend = blend;
    }
    return desc;
}

int32_t tb_gfx_pipelines_for_photo(VkPipeline out[2][TB_PIPELINE_COUNT]) {
    int32_t code = TB_OK;
    for (uint32_t i = 0; i < TB_PIPELINE_COUNT && code == TB_OK; i++) {
        if (PIPELINES[i].pass == PASS_SCREEN) {
            continue;
        }
        VkPipelineColorBlendAttachmentState blend;
        const PipelineDesc desc = for_photo(&PIPELINES[i], &blend);
        code = create(&desc, false, TB_WIDE_FORMAT, &out[0][i]);
        if (code == TB_OK && shades_meshes(desc.frag)) {
            code = tb_gfx_photo_go_on();
            code = code == TB_OK ? create(&desc, true, TB_WIDE_FORMAT, &out[1][i]) : code;
        }
        code = code == TB_OK ? tb_gfx_photo_go_on() : code;
    }
    return code;
}

VkPipeline tb_gfx_pipeline_now(TbPipeline pipeline) {
    const bool is_photo = tb_gfx_is_photo() && tb_gfx.photo.world[0][pipeline];
    const VkPipeline dark = is_photo ? tb_gfx.photo.world[1][pipeline] : tb_gfx.dark_pipelines[pipeline];
    if (tb_gfx.is_dark && dark) {
        return dark;
    }
    return is_photo ? tb_gfx.photo.world[0][pipeline] : tb_gfx.pipelines[pipeline];
}

static int32_t frame_layout_create(void) {
    const VkDescriptorSetLayoutBinding bindings[] = {
        {0, VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, NULL},
        {1, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, &tb_gfx.map_sampler},
        {TB_IMAGES_BINDING, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, NULL},
        {TB_IMAGES_BINDING + 1, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, NULL},
        {TB_IMAGES_BINDING + 2, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, NULL},
        {TB_IMAGES_BINDING + 3, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, NULL},
        {TB_IMAGES_BINDING + 4, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, NULL},
        {TB_IMAGES_BINDING + 5, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, NULL},
        {TB_SCANS_BINDING, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, NULL},
    };
    _Static_assert(COUNT(bindings) == TB_SCANS_BINDING + 1, "a binding for each kind, and one for walls");
    const VkDescriptorSetLayoutCreateInfo layout = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO,
        .bindingCount = COUNT(bindings),
        .pBindings = bindings,
    };
    VkResult result = vkCreateDescriptorSetLayout(tb_gfx.device, &layout, NULL, &tb_gfx.frame_layout);
    if (result != VK_SUCCESS) {
        tb_gfx.frame_layout = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateDescriptorSetLayout");
    }
    const uint32_t count = (TB_FRAMES_IN_FLIGHT + 1) * TB_VIEW_COUNT;
    const VkDescriptorPoolSize sizes[] = {
        {VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER, count},
        {VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, count * (2 + TB_IMAGE_KINDS)},
    };
    const VkDescriptorPoolCreateInfo pool = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO,
        .maxSets = count,
        .poolSizeCount = COUNT(sizes),
        .pPoolSizes = sizes,
    };
    result = vkCreateDescriptorPool(tb_gfx.device, &pool, NULL, &tb_gfx.frame_pool);
    if (result != VK_SUCCESS) {
        tb_gfx.frame_pool = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateDescriptorPool");
    }
    return TB_OK;
}

// The uniform blocks and the shadow maps for a context that draws images. The context frees the buffer, and the pool the sets.
static int32_t block_create(TbContext *context) {
    int32_t code = tb_gfx_buffer_create(TB_VIEW_COUNT * sizeof(TbFrameBlock), VK_BUFFER_USAGE_UNIFORM_BUFFER_BIT, TB_MEMORY_UPLOAD,
                                        &context->block);
    if (code != TB_OK) {
        return code;
    }
    VkDescriptorSetLayout layouts[TB_VIEW_COUNT];
    for (uint32_t i = 0; i < TB_VIEW_COUNT; i++) {
        layouts[i] = tb_gfx.frame_layout;
    }
    const VkDescriptorSetAllocateInfo info = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO,
        .descriptorPool = tb_gfx.frame_pool,
        .descriptorSetCount = TB_VIEW_COUNT,
        .pSetLayouts = layouts,
    };
    VkResult result = vkAllocateDescriptorSets(tb_gfx.device, &info, context->block_sets);
    if (result != VK_SUCCESS) {
        memset(context->block_sets, 0, sizeof context->block_sets);
        return tb_gfx_fail(result, "vkAllocateDescriptorSets");
    }
    for (uint32_t i = 0; i < TB_VIEW_COUNT; i++) {
        const VkDescriptorBufferInfo buffer = {context->block.handle, i * sizeof(TbFrameBlock), sizeof(TbFrameBlock)};
        const VkWriteDescriptorSet write = {
            .sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
            .dstSet = context->block_sets[i],
            .dstBinding = 0,
            .descriptorCount = 1,
            .descriptorType = VK_DESCRIPTOR_TYPE_UNIFORM_BUFFER,
            .pBufferInfo = &buffer,
        };
        vkUpdateDescriptorSets(tb_gfx.device, 1, &write, 0, NULL);
    }
    return TB_OK;
}

static void frame_bind(const TbContext *context) {
    if (!context->block_sets[0]) {
        return; // during init, its turn is still to come
    }
    const VkDescriptorImageInfo maps = {
        .imageView = tb_gfx.maps.image.view,
        .imageLayout = VK_IMAGE_LAYOUT_DEPTH_READ_ONLY_OPTIMAL,
    };
    for (uint32_t i = 0; i < TB_VIEW_COUNT; i++) {
        const VkWriteDescriptorSet write = {
            .sType = VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET,
            .dstSet = context->block_sets[i],
            .dstBinding = 1,
            .descriptorCount = 1,
            .descriptorType = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
            .pImageInfo = &maps,
        };
        vkUpdateDescriptorSets(tb_gfx.device, 1, &write, 0, NULL);
        tb_gfx_images_bind(context->block_sets[i]);
    }
}

void tb_gfx_frame_bind(void) {
    for (uint32_t i = 0; i < TB_FRAMES_IN_FLIGHT; i++) {
        frame_bind(&tb_gfx.frames[i]);
    }
    frame_bind(&tb_gfx.offscreen.context);
}

int32_t tb_gfx_pipeline_init(void) {
    const VkSamplerCreateInfo sampler = {
        .sType = VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO,
        .magFilter = VK_FILTER_LINEAR,
        .minFilter = VK_FILTER_LINEAR,
        .addressModeU = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        .addressModeV = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
        .addressModeW = VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE,
    };
    VkResult result = vkCreateSampler(tb_gfx.device, &sampler, NULL, &tb_gfx.sampler);
    if (result != VK_SUCCESS) {
        tb_gfx.sampler = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateSampler");
    }
    const VkDescriptorSetLayoutBinding binding = {
        .descriptorType = VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER,
        .descriptorCount = 1,
        .stageFlags = VK_SHADER_STAGE_FRAGMENT_BIT,
        .pImmutableSamplers = &tb_gfx.sampler,
    };
    const VkDescriptorSetLayoutCreateInfo set_layout = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO,
        .bindingCount = 1,
        .pBindings = &binding,
    };
    result = vkCreateDescriptorSetLayout(tb_gfx.device, &set_layout, NULL, &tb_gfx.set_layout);
    if (result != VK_SUCCESS) {
        tb_gfx.set_layout = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateDescriptorSetLayout");
    }
    const VkDescriptorPoolSize size = {VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, TB_MAX_TEXTURES + 1};
    const VkDescriptorPoolCreateInfo pool = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO,
        .maxSets = TB_MAX_TEXTURES + 1,
        .poolSizeCount = 1,
        .pPoolSizes = &size,
    };
    result = vkCreateDescriptorPool(tb_gfx.device, &pool, NULL, &tb_gfx.set_pool);
    if (result != VK_SUCCESS) {
        tb_gfx.set_pool = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateDescriptorPool");
    }
    // For the window's attachments, those of old swapchains, those of an offscreen image, and new ones in place of any. Then
    // twice for a pane: its picture and its world's. A headset has the same again, and each image that the window reads.
    const VkDescriptorPoolSize world_size = {VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, TB_MAX_RETIRED_CHAINS + 12 + 2 * TB_MAX_VR_IMAGES};
    const VkDescriptorPoolCreateInfo world_pool = {
        .sType = VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO,
        .flags = VK_DESCRIPTOR_POOL_CREATE_FREE_DESCRIPTOR_SET_BIT,
        .maxSets = world_size.descriptorCount,
        .poolSizeCount = 1,
        .pPoolSizes = &world_size,
    };
    result = vkCreateDescriptorPool(tb_gfx.device, &world_pool, NULL, &tb_gfx.world_pool);
    if (result != VK_SUCCESS) {
        tb_gfx.world_pool = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateDescriptorPool");
    }
    int32_t code = tb_gfx_map_sampler_create();
    if (code == TB_OK) {
        code = tb_gfx_settings_init();
    }
    if (code == TB_OK) {
        code = frame_layout_create();
    }
    if (code != TB_OK) {
        return code;
    }
    const VkDescriptorSetLayout sets[] = {tb_gfx.set_layout, tb_gfx.frame_layout};
    const VkPushConstantRange push = {VK_SHADER_STAGE_VERTEX_BIT, 0, PUSH_SIZE};
    const VkPipelineLayoutCreateInfo layout = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO,
        .setLayoutCount = COUNT(sets),
        .pSetLayouts = sets,
        .pushConstantRangeCount = 1,
        .pPushConstantRanges = &push,
    };
    result = vkCreatePipelineLayout(tb_gfx.device, &layout, NULL, &tb_gfx.pipeline_layout);
    if (result != VK_SUCCESS) {
        tb_gfx.pipeline_layout = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreatePipelineLayout");
    }
    for (uint32_t i = 0; i < TB_FRAMES_IN_FLIGHT && code == TB_OK; i++) {
        code = block_create(&tb_gfx.frames[i]);
    }
    if (code == TB_OK) {
        code = block_create(&tb_gfx.offscreen.context);
    }
    if (code == TB_OK) {
        code = tb_gfx_images_init();
    }
    if (code == TB_OK) {
        tb_gfx_frame_bind();
    }
    return code;
}

void tb_gfx_pipeline_shutdown(void) {
    destroy_pipelines(tb_gfx.pipelines);
    destroy_pipelines(tb_gfx.dark_pipelines);
    tb_gfx_photo_shutdown();
    tb_gfx.format = VK_FORMAT_UNDEFINED;
    vkDestroyPipelineLayout(tb_gfx.device, tb_gfx.pipeline_layout, NULL);
    vkDestroyDescriptorPool(tb_gfx.device, tb_gfx.frame_pool, NULL);
    vkDestroyDescriptorSetLayout(tb_gfx.device, tb_gfx.frame_layout, NULL);
    tb_gfx_maps_destroy(&tb_gfx.maps);
    tb_gfx_images_shutdown();
    vkDestroySampler(tb_gfx.device, tb_gfx.map_sampler, NULL);
    vkDestroyDescriptorPool(tb_gfx.device, tb_gfx.world_pool, NULL);
    vkDestroyDescriptorPool(tb_gfx.device, tb_gfx.set_pool, NULL);
    vkDestroyDescriptorSetLayout(tb_gfx.device, tb_gfx.set_layout, NULL);
    vkDestroySampler(tb_gfx.device, tb_gfx.sampler, NULL);
    for (uint32_t i = 0; i < TB_SHADER_COUNT; i++) {
        vkDestroyShaderModule(tb_gfx.device, tb_gfx.shaders[i], NULL);
    }
}
