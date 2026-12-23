#include "gfx_internal.h"
#include <string.h>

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
    bool second_pass; // of shadow.frag
} PipelineDesc;

#define VEC2 VK_FORMAT_R32G32_SFLOAT
#define VEC3 VK_FORMAT_R32G32B32_SFLOAT
#define VEC4 VK_FORMAT_R32G32B32A32_SFLOAT
#define COUNT(array) ((uint32_t)(sizeof(array) / sizeof(array)[0]))

// The GPU reads the interface's own structs, so their layout is fixed here.
_Static_assert(sizeof(TbVertex) == 40 && sizeof(TbLineVertex) == 28, "vertex layout");
_Static_assert(sizeof(TbDraw) == 88 && offsetof(TbDraw, tint) == 64, "draw layout");
_Static_assert(sizeof(TbQuad) == 56 && offsetof(TbQuad, u0) == 16 && offsetof(TbQuad, colour) == 32, "quad layout");
_Static_assert(sizeof(TbPush) == 96, "push constant layout; 128 bytes are guaranteed");

static const VkVertexInputBindingDescription mesh_bindings[] = {
    {0, sizeof(TbVertex), VK_VERTEX_INPUT_RATE_VERTEX},
    {1, sizeof(TbDraw), VK_VERTEX_INPUT_RATE_INSTANCE},
};
static const VkVertexInputAttributeDescription mesh_attributes[] = {
    {0, 0, VEC3, offsetof(TbVertex, position)},
    {1, 0, VEC3, offsetof(TbVertex, normal)},
    {2, 0, VEC3, offsetof(TbVertex, colour)},
    {9, 0, VK_FORMAT_R8G8B8A8_UINT, offsetof(TbVertex, surface)}, // its bits from the lowest on
    {3, 1, VEC4, 0}, // the columns of transform
    {4, 1, VEC4, 16},
    {5, 1, VEC4, 32},
    {6, 1, VEC4, 48},
    {7, 1, VEC4, offsetof(TbDraw, tint)},
    {8, 1, VK_FORMAT_R32_UINT, offsetof(TbDraw, flags)},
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
// See shadow.frag.
static const VkPipelineColorBlendAttachmentState LEAST_ALPHA = {
    .blendEnable = true,
    .srcColorBlendFactor = VK_BLEND_FACTOR_ONE,
    .dstColorBlendFactor = VK_BLEND_FACTOR_ONE,
    .colorBlendOp = VK_BLEND_OP_ADD,
    .srcAlphaBlendFactor = VK_BLEND_FACTOR_ONE,
    .dstAlphaBlendFactor = VK_BLEND_FACTOR_ONE,
    .alphaBlendOp = VK_BLEND_OP_MIN,
    .colorWriteMask = VK_COLOR_COMPONENT_A_BIT,
};
static const VkPipelineColorBlendAttachmentState TIMES_ALPHA = {
    .blendEnable = true,
    .srcColorBlendFactor = VK_BLEND_FACTOR_ZERO,
    .dstColorBlendFactor = VK_BLEND_FACTOR_DST_ALPHA,
    .colorBlendOp = VK_BLEND_OP_ADD,
    .srcAlphaBlendFactor = VK_BLEND_FACTOR_ONE,
    .dstAlphaBlendFactor = VK_BLEND_FACTOR_ZERO,
    .alphaBlendOp = VK_BLEND_OP_ADD,
    .colorWriteMask = RGBA,
};

#define MESH_INPUT VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST, \
    mesh_bindings, COUNT(mesh_bindings), mesh_attributes, COUNT(mesh_attributes)

// Depth is reversed: 1 is near and 0 is far.
static const PipelineDesc PIPELINES[TB_PIPELINE_COUNT] = {
    [TB_PIPELINE_MESH] = {
        TB_SHADER_MESH_VERT, TB_SHADER_MESH_FRAG, MESH_INPUT,
        true, true, VK_COMPARE_OP_GREATER, &OPAQUE, false,
    },
    // "or equal", so that a line on a surface wins where depths are the same. Lines write no depth, so that a shadow
    // on the surface falls on them too.
    [TB_PIPELINE_LINE] = {
        TB_SHADER_LINE_VERT, TB_SHADER_LINE_FRAG, VK_PRIMITIVE_TOPOLOGY_LINE_LIST,
        line_bindings, COUNT(line_bindings), line_attributes, COUNT(line_attributes),
        true, false, VK_COMPARE_OP_GREATER_OR_EQUAL, &OVER, false,
    },
    [TB_PIPELINE_SHADOW_FIND] = {
        TB_SHADER_MESH_VERT, TB_SHADER_SHADOW_FRAG, MESH_INPUT,
        true, false, VK_COMPARE_OP_GREATER, &LEAST_ALPHA, false,
    },
    [TB_PIPELINE_SHADOW_APPLY] = {
        TB_SHADER_MESH_VERT, TB_SHADER_SHADOW_FRAG, MESH_INPUT,
        true, false, VK_COMPARE_OP_GREATER, &TIMES_ALPHA, true,
    },
    [TB_PIPELINE_QUAD] = {
        TB_SHADER_QUAD_VERT, TB_SHADER_QUAD_FRAG, VK_PRIMITIVE_TOPOLOGY_TRIANGLE_STRIP,
        quad_bindings, COUNT(quad_bindings), quad_attributes, COUNT(quad_attributes),
        false, false, VK_COMPARE_OP_ALWAYS, &OVER, false,
    },
};

static int32_t create(const PipelineDesc *desc, VkFormat format, VkPipeline *out) {
    const VkBool32 second_pass = desc->second_pass;
    const VkSpecializationMapEntry entry = {.constantID = 0, .offset = 0, .size = sizeof second_pass};
    const VkSpecializationInfo constants = {
        .mapEntryCount = 1,
        .pMapEntries = &entry,
        .dataSize = sizeof second_pass,
        .pData = &second_pass,
    };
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
            .module = tb_gfx.shaders[desc->frag],
            .pName = "main",
            .pSpecializationInfo = desc->frag == TB_SHADER_SHADOW_FRAG ? &constants : NULL,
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
        .lineWidth = 1.0f,
    };
    const VkPipelineMultisampleStateCreateInfo multisample = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO,
        .rasterizationSamples = tb_gfx.samples,
    };
    const VkPipelineDepthStencilStateCreateInfo depth = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_DEPTH_STENCIL_STATE_CREATE_INFO,
        .depthTestEnable = desc->depth_test,
        .depthWriteEnable = desc->depth_write,
        .depthCompareOp = desc->depth_compare,
    };
    const VkPipelineColorBlendStateCreateInfo blend = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO,
        .attachmentCount = 1,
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
        .colorAttachmentCount = 1,
        .pColorAttachmentFormats = &format,
        .depthAttachmentFormat = VK_FORMAT_D32_SFLOAT,
    };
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

int32_t tb_gfx_pipeline_set_format(VkFormat format) {
    if (tb_gfx.format == format) {
        return TB_OK;
    }
    int32_t code = tb_gfx_wait(tb_gfx.submitted, TB_FRAME_TIMEOUT);
    if (code != TB_OK) {
        return code;
    }
    // Keep the old pipelines until the new ones exist, so that a failure leaves offscreen images working.
    VkPipeline pipelines[TB_PIPELINE_COUNT] = {VK_NULL_HANDLE};
    for (uint32_t i = 0; i < TB_PIPELINE_COUNT; i++) {
        code = create(&PIPELINES[i], format, &pipelines[i]);
        if (code != TB_OK) {
            destroy_pipelines(pipelines);
            return code;
        }
    }
    destroy_pipelines(tb_gfx.pipelines);
    memcpy(tb_gfx.pipelines, pipelines, sizeof pipelines);
    tb_gfx.format = format;
    return TB_OK;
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
    const VkPushConstantRange push = {VK_SHADER_STAGE_VERTEX_BIT | VK_SHADER_STAGE_FRAGMENT_BIT, 0, sizeof(TbPush)};
    const VkPipelineLayoutCreateInfo layout = {
        .sType = VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO,
        .setLayoutCount = 1,
        .pSetLayouts = &tb_gfx.set_layout,
        .pushConstantRangeCount = 1,
        .pPushConstantRanges = &push,
    };
    result = vkCreatePipelineLayout(tb_gfx.device, &layout, NULL, &tb_gfx.pipeline_layout);
    if (result != VK_SUCCESS) {
        tb_gfx.pipeline_layout = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreatePipelineLayout");
    }
    return TB_OK;
}

void tb_gfx_pipeline_shutdown(void) {
    destroy_pipelines(tb_gfx.pipelines);
    tb_gfx.format = VK_FORMAT_UNDEFINED;
    vkDestroyPipelineLayout(tb_gfx.device, tb_gfx.pipeline_layout, NULL);
    vkDestroyDescriptorPool(tb_gfx.device, tb_gfx.set_pool, NULL);
    vkDestroyDescriptorSetLayout(tb_gfx.device, tb_gfx.set_layout, NULL);
    vkDestroySampler(tb_gfx.device, tb_gfx.sampler, NULL);
    for (uint32_t i = 0; i < TB_SHADER_COUNT; i++) {
        vkDestroyShaderModule(tb_gfx.device, tb_gfx.shaders[i], NULL);
    }
}
