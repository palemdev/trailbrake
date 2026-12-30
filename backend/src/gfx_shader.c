#include "gfx_internal.h"
#include <stdio.h>
#include <string.h>

#define MAX_SHADER_SIZE (1u << 20)

#define SPIRV_MAGIC 0x07230203u
#define SPIRV_VERSION_1_0 0x00010000u
#define SPIRV_VERSION_1_6 0x00010600u // the newest that Vulkan 1.3 accepts
#define SPIRV_HEADER_WORDS 5u
#define OP_ENTRY_POINT 15u
#define OP_FUNCTION 54u
#define OP_FUNCTION_END 56u
#define SPIRV_VERTEX 0u
#define SPIRV_FRAGMENT 4u

bool tb_gfx_spirv_valid(const uint32_t *words, size_t count, uint32_t model) {
    static const char name[8] = "main";
    if (count < SPIRV_HEADER_WORDS || words[0] != SPIRV_MAGIC || words[1] < SPIRV_VERSION_1_0 ||
        words[1] > SPIRV_VERSION_1_6 || words[3] == 0 || words[4] != 0) {
        return false;
    }
    uint32_t entry = 0; // the id of the entry point's function; 0 is not a valid id
    bool defined = false, inside = false;
    size_t at = SPIRV_HEADER_WORDS;
    while (at < count) {
        uint32_t op = words[at] & 0xffffu;
        size_t length = words[at] >> 16;
        if (length == 0 || length > count - at) {
            return false;
        }
        const uint32_t *word = &words[at];
        if (op == OP_ENTRY_POINT && length >= 5 && word[1] == model && memcmp(&word[3], name, sizeof name) == 0) {
            entry = word[2];
        } else if (op == OP_FUNCTION) {
            if (inside || length != 5) {
                return false;
            }
            inside = true;
            defined = defined || (entry != 0 && word[2] == entry);
        } else if (op == OP_FUNCTION_END) {
            if (!inside) {
                return false;
            }
            inside = false;
        }
        at += length;
    }
    return defined && !inside;
}

static int32_t load(const char *shader_dir, const char *name, uint32_t model, VkShaderModule *out) {
    char path[4096];
    int length = snprintf(path, sizeof path, "%s/%s.spv", shader_dir, name);
    if (length < 0 || (size_t)length >= sizeof path) {
        tb_log("the path of the shaders is too long");
        return TB_ERR_FILE;
    }
    // Only read a regular file: a pipe could block for ever.
    SDL_PathInfo info;
    if (!SDL_GetPathInfo(path, &info) || info.type != SDL_PATHTYPE_FILE) {
        tb_log("%s: no such file", path);
        return TB_ERR_FILE;
    }
    if (info.size > MAX_SHADER_SIZE) {
        tb_log("%s: too large for a shader", path);
        return TB_ERR_FILE;
    }
    size_t size = 0;
    uint32_t *words = SDL_LoadFile(path, &size); // from malloc, so it is aligned
    if (!words) {
        tb_log("%s: %s", path, SDL_GetError());
        return TB_ERR_FILE;
    }
    int32_t code = TB_OK;
    if (size % 4 != 0 || !tb_gfx_spirv_valid(words, size / 4, model)) {
        tb_log("%s: not a complete SPIR-V shader of the right stage", path);
        code = TB_ERR_FILE;
    } else {
        const VkShaderModuleCreateInfo module = {
            .sType = VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO,
            .codeSize = size,
            .pCode = words,
        };
        VkResult result = vkCreateShaderModule(tb_gfx.device, &module, NULL, out);
        if (result != VK_SUCCESS) {
            *out = VK_NULL_HANDLE;
            code = tb_gfx_fail(result, "vkCreateShaderModule");
        }
    }
    SDL_free(words);
    return code;
}

int32_t tb_gfx_shaders_load(const char *shader_dir) {
    static const struct {
        const char *name;
        uint32_t model;
    } files[TB_SHADER_COUNT] = {
        [TB_SHADER_MESH_VERT] = {"mesh.vert", SPIRV_VERTEX},   [TB_SHADER_MESH_FRAG] = {"mesh.frag", SPIRV_FRAGMENT},
        [TB_SHADER_LINE_VERT] = {"line.vert", SPIRV_VERTEX},   [TB_SHADER_LINE_FRAG] = {"line.frag", SPIRV_FRAGMENT},
        [TB_SHADER_MAP_VERT] = {"map.vert", SPIRV_VERTEX},
        [TB_SHADER_LEAF_VERT] = {"leaf.vert", SPIRV_VERTEX},   [TB_SHADER_LEAF_FRAG] = {"leaf.frag", SPIRV_FRAGMENT},
        [TB_SHADER_QUAD_VERT] = {"quad.vert", SPIRV_VERTEX},   [TB_SHADER_QUAD_FRAG] = {"quad.frag", SPIRV_FRAGMENT},
        [TB_SHADER_SCREEN_VERT] = {"screen.vert", SPIRV_VERTEX}, [TB_SHADER_PANE_VERT] = {"pane.vert", SPIRV_VERTEX},
        [TB_SHADER_PHOTO_MESH_FRAG] = {"photo_mesh.frag", SPIRV_FRAGMENT},
        [TB_SHADER_PHOTO_LEAVES_FRAG] = {"photo_leaves.frag", SPIRV_FRAGMENT},
        [TB_SHADER_PHOTO_LINE_FRAG] = {"photo_line.frag", SPIRV_FRAGMENT},
        [TB_SHADER_PHOTO_LEAF_FRAG] = {"photo_leaf.frag", SPIRV_FRAGMENT},
        [TB_SHADER_PHOTO_SHADE_FRAG] = {"photo_shade.frag", SPIRV_FRAGMENT},
        [TB_SHADER_PHOTO_SOFT_FRAG] = {"photo_soft.frag", SPIRV_FRAGMENT},
        [TB_SHADER_PHOTO_FIRST_FRAG] = {"photo_first.frag", SPIRV_FRAGMENT},
        [TB_SHADER_PHOTO_DOWN_FRAG] = {"photo_down.frag", SPIRV_FRAGMENT},
        [TB_SHADER_PHOTO_UP_FRAG] = {"photo_up.frag", SPIRV_FRAGMENT},
        [TB_SHADER_PHOTO_END_FRAG] = {"photo_end.frag", SPIRV_FRAGMENT},
    };
    for (uint32_t i = 0; i < TB_SHADER_COUNT; i++) {
        int32_t code = load(shader_dir, files[i].name, files[i].model, &tb_gfx.shaders[i]);
        if (code != TB_OK) {
            return code;
        }
    }
    return TB_OK;
}
