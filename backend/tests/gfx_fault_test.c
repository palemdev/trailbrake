// link: -Wl,--wrap=vkCreateInstance,--wrap=vkCreateDevice,--wrap=vkAllocateMemory,--wrap=vkMapMemory
// link: -Wl,--wrap=vkCreateBuffer,--wrap=vkBindBufferMemory,--wrap=vkCreateImage,--wrap=vkBindImageMemory
// link: -Wl,--wrap=vkCreateImageView,--wrap=vkCreateSampler,--wrap=vkCreateShaderModule
// link: -Wl,--wrap=vkCreateDescriptorSetLayout,--wrap=vkCreateDescriptorPool,--wrap=vkAllocateDescriptorSets
// link: -Wl,--wrap=vkCreatePipelineLayout,--wrap=vkCreateGraphicsPipelines,--wrap=vkCreateSemaphore
// link: -Wl,--wrap=vkCreateFence,--wrap=vkCreateCommandPool,--wrap=vkAllocateCommandBuffers
// link: -Wl,--wrap=vkResetCommandPool,--wrap=vkBeginCommandBuffer,--wrap=vkEndCommandBuffer
// link: -Wl,--wrap=vkQueueSubmit2,--wrap=vkWaitSemaphores,--wrap=vkWaitForFences,--wrap=vkResetFences
// link: -Wl,--wrap=vkCreateSwapchainKHR,--wrap=vkGetSwapchainImagesKHR,--wrap=vkAcquireNextImageKHR
// link: -Wl,--wrap=vkQueuePresentKHR,--wrap=vkGetPhysicalDeviceSurfaceCapabilitiesKHR
// link: -Wl,--wrap=vkGetPhysicalDeviceSurfaceFormatsKHR,--wrap=vkEnumerateDeviceExtensionProperties
// link: -Wl,--wrap=vkGetPhysicalDeviceProperties,--wrap=vkGetSemaphoreCounterValue
// link: -Wl,--wrap=vkGetDeviceProcAddr,--wrap=vkGetPhysicalDeviceSurfacePresentModesKHR
// link: -Wl,--wrap=vkCreateQueryPool,--wrap=vkGetQueryPoolResults
// link: -Wl,--wrap=vkGetPhysicalDeviceQueueFamilyProperties
//
// Makes Vulkan calls fail one at a time, and pretends to be a lesser GPU. The linker sends the
// backend's calls through the functions below. Nothing may crash, hang or leak: the validation layer
// reports objects that are left over at the end, and any use of an object that shouldn't exist.
#include "gfx_support.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static _Atomic uint32_t calls;  // since the last arm(). Several threads make the pipelines
static uint32_t fail_at;        // fail this call, counted from 1; 0: none
static const char *fail_name;   // count only calls of this function; null: all
static uint32_t fail_count = 1; // and fail this many in a row
static VkResult fail_with;
static const char *_Atomic fired; // the function that failed
static uint32_t allocations;
static bool is_card_full; // there is only the memory of the computer
static bool hide_maintenance, hide_present_wait, hide_msaa, hide_rgba, slow_gpu;
static bool hide_mailbox, hide_immediate, hide_clock, hide_card;
static VkPresentModeKHR used_mode; // of the last swapchain

static void arm(const char *name, uint32_t at, uint32_t count, VkResult result) {
    calls = 0;
    fail_name = name;
    fail_at = at;
    fail_count = count;
    fail_with = result;
    fired = NULL;
}

static bool due(const char *name) {
    if (fail_name && strcmp(name, fail_name) != 0) {
        return false;
    }
    const uint32_t call = ++calls;
    if (fail_at == 0 || call < fail_at || call >= fail_at + fail_count) {
        return false;
    }
    fired = name;
    return true;
}

#define WRAP(name, parameters, arguments)    \
    VkResult __real_##name parameters;       \
    VkResult __wrap_##name parameters;       \
    VkResult __wrap_##name parameters {      \
        return due(#name) ? fail_with : __real_##name arguments; \
    }
#define WRAP_CREATE(name, Info, Object)                                                                \
    WRAP(name, (VkDevice device, const Info *info, const VkAllocationCallbacks *allocator, Object *out), \
         (device, info, allocator, out))

WRAP(vkCreateInstance, (const VkInstanceCreateInfo *info, const VkAllocationCallbacks *a, VkInstance *out),
     (info, a, out))
WRAP(vkCreateDevice,
     (VkPhysicalDevice physical, const VkDeviceCreateInfo *info, const VkAllocationCallbacks *a, VkDevice *out),
     (physical, info, a, out))
WRAP(vkMapMemory,
     (VkDevice device, VkDeviceMemory memory, VkDeviceSize offset, VkDeviceSize size, VkMemoryMapFlags flags,
      void **out),
     (device, memory, offset, size, flags, out))
WRAP_CREATE(vkCreateBuffer, VkBufferCreateInfo, VkBuffer)
WRAP_CREATE(vkCreateImage, VkImageCreateInfo, VkImage)
WRAP_CREATE(vkCreateImageView, VkImageViewCreateInfo, VkImageView)
WRAP_CREATE(vkCreateSampler, VkSamplerCreateInfo, VkSampler)
WRAP_CREATE(vkCreateShaderModule, VkShaderModuleCreateInfo, VkShaderModule)
WRAP_CREATE(vkCreateDescriptorSetLayout, VkDescriptorSetLayoutCreateInfo, VkDescriptorSetLayout)
WRAP_CREATE(vkCreateDescriptorPool, VkDescriptorPoolCreateInfo, VkDescriptorPool)
WRAP_CREATE(vkCreatePipelineLayout, VkPipelineLayoutCreateInfo, VkPipelineLayout)
WRAP_CREATE(vkCreateSemaphore, VkSemaphoreCreateInfo, VkSemaphore)
WRAP_CREATE(vkCreateFence, VkFenceCreateInfo, VkFence)
WRAP_CREATE(vkCreateCommandPool, VkCommandPoolCreateInfo, VkCommandPool)
WRAP_CREATE(vkCreateQueryPool, VkQueryPoolCreateInfo, VkQueryPool)
WRAP(vkGetQueryPoolResults,
     (VkDevice device, VkQueryPool pool, uint32_t first, uint32_t count, size_t size, void *out,
      VkDeviceSize stride, VkQueryResultFlags flags),
     (device, pool, first, count, size, out, stride, flags))
WRAP(vkBindBufferMemory, (VkDevice device, VkBuffer buffer, VkDeviceMemory memory, VkDeviceSize offset),
     (device, buffer, memory, offset))
WRAP(vkBindImageMemory, (VkDevice device, VkImage image, VkDeviceMemory memory, VkDeviceSize offset),
     (device, image, memory, offset))
WRAP(vkAllocateDescriptorSets, (VkDevice device, const VkDescriptorSetAllocateInfo *info, VkDescriptorSet *out),
     (device, info, out))
WRAP(vkCreateGraphicsPipelines,
     (VkDevice device, VkPipelineCache cache, uint32_t count, const VkGraphicsPipelineCreateInfo *infos,
      const VkAllocationCallbacks *a, VkPipeline *out),
     (device, cache, count, infos, a, out))
WRAP(vkAllocateCommandBuffers, (VkDevice device, const VkCommandBufferAllocateInfo *info, VkCommandBuffer *out),
     (device, info, out))
WRAP(vkResetCommandPool, (VkDevice device, VkCommandPool pool, VkCommandPoolResetFlags flags),
     (device, pool, flags))
WRAP(vkBeginCommandBuffer, (VkCommandBuffer cmd, const VkCommandBufferBeginInfo *info), (cmd, info))
WRAP(vkEndCommandBuffer, (VkCommandBuffer cmd), (cmd))
WRAP(vkQueueSubmit2, (VkQueue queue, uint32_t count, const VkSubmitInfo2 *infos, VkFence fence),
     (queue, count, infos, fence))
WRAP(vkWaitSemaphores, (VkDevice device, const VkSemaphoreWaitInfo *info, uint64_t timeout),
     (device, info, timeout))
WRAP(vkWaitForFences, (VkDevice device, uint32_t count, const VkFence *fences, VkBool32 all, uint64_t timeout),
     (device, count, fences, all, timeout))
WRAP(vkResetFences, (VkDevice device, uint32_t count, const VkFence *fences), (device, count, fences))
WRAP(vkGetSwapchainImagesKHR, (VkDevice device, VkSwapchainKHR chain, uint32_t *count, VkImage *out),
     (device, chain, count, out))
WRAP(vkAcquireNextImageKHR,
     (VkDevice device, VkSwapchainKHR chain, uint64_t timeout, VkSemaphore semaphore, VkFence fence,
      uint32_t *image),
     (device, chain, timeout, semaphore, fence, image))
WRAP(vkGetPhysicalDeviceSurfaceCapabilitiesKHR,
     (VkPhysicalDevice physical, VkSurfaceKHR surface, VkSurfaceCapabilitiesKHR *out), (physical, surface, out))

VkResult __real_vkGetPhysicalDeviceSurfaceFormatsKHR(VkPhysicalDevice, VkSurfaceKHR, uint32_t *, VkSurfaceFormatKHR *);
VkResult __wrap_vkGetPhysicalDeviceSurfaceFormatsKHR(VkPhysicalDevice, VkSurfaceKHR, uint32_t *, VkSurfaceFormatKHR *);
VkResult __wrap_vkGetPhysicalDeviceSurfaceFormatsKHR(VkPhysicalDevice physical, VkSurfaceKHR surface,
                                                     uint32_t *count, VkSurfaceFormatKHR *out) {
    if (due("vkGetPhysicalDeviceSurfaceFormatsKHR")) {
        return fail_with;
    }
    VkResult result = __real_vkGetPhysicalDeviceSurfaceFormatsKHR(physical, surface, count, out);
    for (uint32_t i = 0; hide_rgba && i < *count; i++) {
        if (out[i].format == VK_FORMAT_R8G8B8A8_SRGB) {
            out[i].format = VK_FORMAT_R8G8B8A8_UNORM;
        }
    }
    return result;
}

VkResult __real_vkCreateSwapchainKHR(VkDevice, const VkSwapchainCreateInfoKHR *, const VkAllocationCallbacks *,
                                     VkSwapchainKHR *);
VkResult __wrap_vkCreateSwapchainKHR(VkDevice, const VkSwapchainCreateInfoKHR *, const VkAllocationCallbacks *,
                                     VkSwapchainKHR *);
VkResult __wrap_vkCreateSwapchainKHR(VkDevice device, const VkSwapchainCreateInfoKHR *info,
                                     const VkAllocationCallbacks *a, VkSwapchainKHR *out) {
    used_mode = info->presentMode;
    return due("vkCreateSwapchainKHR") ? fail_with : __real_vkCreateSwapchainKHR(device, info, a, out);
}

VkResult __real_vkGetPhysicalDeviceSurfacePresentModesKHR(VkPhysicalDevice, VkSurfaceKHR, uint32_t *,
                                                          VkPresentModeKHR *);
VkResult __wrap_vkGetPhysicalDeviceSurfacePresentModesKHR(VkPhysicalDevice, VkSurfaceKHR, uint32_t *,
                                                          VkPresentModeKHR *);
VkResult __wrap_vkGetPhysicalDeviceSurfacePresentModesKHR(VkPhysicalDevice physical, VkSurfaceKHR surface,
                                                          uint32_t *count, VkPresentModeKHR *out) {
    if (due("vkGetPhysicalDeviceSurfacePresentModesKHR")) {
        return fail_with;
    }
    VkResult result = __real_vkGetPhysicalDeviceSurfacePresentModesKHR(physical, surface, count, out);
    for (uint32_t i = 0; out && i < *count; i++) {
        if ((hide_mailbox && out[i] == VK_PRESENT_MODE_MAILBOX_KHR) ||
            (hide_immediate && out[i] == VK_PRESENT_MODE_IMMEDIATE_KHR)) {
            out[i] = VK_PRESENT_MODE_FIFO_KHR;
        }
    }
    return result;
}

static PFN_vkWaitForPresentKHR real_wait_for_present;
static VkResult VKAPI_CALL wait_for_present(VkDevice device, VkSwapchainKHR chain, uint64_t id, uint64_t timeout) {
    return due("vkWaitForPresentKHR") ? fail_with : real_wait_for_present(device, chain, id, timeout);
}

PFN_vkVoidFunction __real_vkGetDeviceProcAddr(VkDevice, const char *);
PFN_vkVoidFunction __wrap_vkGetDeviceProcAddr(VkDevice, const char *);
PFN_vkVoidFunction __wrap_vkGetDeviceProcAddr(VkDevice device, const char *name) {
    CHECK(strcmp(name, "vkWaitForPresentKHR") == 0);
    real_wait_for_present = (PFN_vkWaitForPresentKHR)__real_vkGetDeviceProcAddr(device, name);
    return real_wait_for_present ? (PFN_vkVoidFunction)wait_for_present : NULL;
}

// On a slow GPU, nothing is complete until it was waited for. Without this, the GPU is always faster
// than the test, and synchronization validation has nothing to look at between submissions.
VkResult __real_vkGetSemaphoreCounterValue(VkDevice, VkSemaphore, uint64_t *);
VkResult __wrap_vkGetSemaphoreCounterValue(VkDevice, VkSemaphore, uint64_t *);
VkResult __wrap_vkGetSemaphoreCounterValue(VkDevice device, VkSemaphore semaphore, uint64_t *out) {
    if (slow_gpu) {
        *out = 0;
        return VK_SUCCESS;
    }
    return __real_vkGetSemaphoreCounterValue(device, semaphore, out);
}

VkResult __real_vkAllocateMemory(VkDevice, const VkMemoryAllocateInfo *, const VkAllocationCallbacks *,
                                 VkDeviceMemory *);
VkResult __wrap_vkAllocateMemory(VkDevice, const VkMemoryAllocateInfo *, const VkAllocationCallbacks *,
                                 VkDeviceMemory *);
VkResult __wrap_vkAllocateMemory(VkDevice device, const VkMemoryAllocateInfo *info, const VkAllocationCallbacks *a,
                                 VkDeviceMemory *out) {
    allocations++;
    if (is_card_full && tb_gfx.memory.memoryTypes[info->memoryTypeIndex].propertyFlags & VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT) {
        return VK_ERROR_OUT_OF_DEVICE_MEMORY;
    }
    return due("vkAllocateMemory") ? fail_with : __real_vkAllocateMemory(device, info, a, out);
}

// The presentation really happens first for the results after which it does in Vulkan too.
VkResult __real_vkQueuePresentKHR(VkQueue, const VkPresentInfoKHR *);
VkResult __wrap_vkQueuePresentKHR(VkQueue, const VkPresentInfoKHR *);
VkResult __wrap_vkQueuePresentKHR(VkQueue queue, const VkPresentInfoKHR *info) {
    if (!due("vkQueuePresentKHR")) {
        return __real_vkQueuePresentKHR(queue, info);
    }
    if (fail_with == VK_SUBOPTIMAL_KHR || fail_with == VK_ERROR_OUT_OF_DATE_KHR ||
        fail_with == VK_ERROR_SURFACE_LOST_KHR) {
        (void)__real_vkQueuePresentKHR(queue, info);
    }
    return fail_with;
}

VkResult __real_vkEnumerateDeviceExtensionProperties(VkPhysicalDevice, const char *, uint32_t *,
                                                     VkExtensionProperties *);
VkResult __wrap_vkEnumerateDeviceExtensionProperties(VkPhysicalDevice, const char *, uint32_t *,
                                                     VkExtensionProperties *);
VkResult __wrap_vkEnumerateDeviceExtensionProperties(VkPhysicalDevice physical, const char *layer, uint32_t *count,
                                                     VkExtensionProperties *out) {
    VkResult result = __real_vkEnumerateDeviceExtensionProperties(physical, layer, count, out);
    for (uint32_t i = 0; out && i < *count; i++) {
        const char *name = out[i].extensionName;
        if ((hide_maintenance && strcmp(name, VK_EXT_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME) == 0) ||
            (hide_present_wait && strcmp(name, VK_KHR_PRESENT_WAIT_EXTENSION_NAME) == 0)) {
            out[i].extensionName[0] = '-';
        }
    }
    return result;
}

void __real_vkGetPhysicalDeviceProperties(VkPhysicalDevice, VkPhysicalDeviceProperties *);
void __wrap_vkGetPhysicalDeviceProperties(VkPhysicalDevice, VkPhysicalDeviceProperties *);
void __wrap_vkGetPhysicalDeviceProperties(VkPhysicalDevice physical, VkPhysicalDeviceProperties *out) {
    __real_vkGetPhysicalDeviceProperties(physical, out);
    if (hide_msaa) {
        out->limits.framebufferColorSampleCounts = VK_SAMPLE_COUNT_1_BIT;
    }
    if (hide_card) {
        out->deviceType = VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU;
    }
}

void __real_vkGetPhysicalDeviceQueueFamilyProperties(VkPhysicalDevice, uint32_t *, VkQueueFamilyProperties *);
void __wrap_vkGetPhysicalDeviceQueueFamilyProperties(VkPhysicalDevice, uint32_t *, VkQueueFamilyProperties *);
void __wrap_vkGetPhysicalDeviceQueueFamilyProperties(VkPhysicalDevice physical, uint32_t *count,
                                                     VkQueueFamilyProperties *out) {
    __real_vkGetPhysicalDeviceQueueFamilyProperties(physical, count, out);
    for (uint32_t i = 0; hide_clock && out && i < *count; i++) {
        out[i].timestampValidBits = 0;
    }
}

// ---- Scenarios -------------------------------------------------------------------------------

static const char *shader_dir;
static SDL_Window *window;
static const TbConfig VSYNC = {
    .width = 320, .height = 180, .flags = TB_INIT_VALIDATION | TB_INIT_VSYNC, .audio_rate = 48000};
static const TbConfig CONFIG = {
    .width = 320, .height = 180, .flags = TB_INIT_VALIDATION, .audio_rate = 48000};

static const uint8_t ORANGE[] = {200, 100, 0, 255};

typedef struct Result {
    bool initialised;
    int errors; // how many steps failed
    bool lacked_memory; // so the settings aren't those that were wanted
} Result;

static TbStats stats_now(void) {
    TbStats stats = {0};
    tb_gfx_stats(&stats);
    return stats;
}

static void note(Result *result, int32_t code) {
    CHECK(code >= 0 || code == TB_ERR_GRAPHICS || code == TB_ERR_DEVICE_LOST);
    result->errors += code < 0;
}

static int32_t draw(int32_t mesh, int32_t texture, uint32_t size) {
    TbCamera camera = camera_create(size, size);
    TbDraw one = draw_at(mesh, (float[]){1, 1, 1}, (float[]){4, 0, 0}, (float[]){1, 1, 1, 1});
    TbQuad quad = {.w = 9, .h = 9, .colour = {1, 1, 1, 1}, .texture = texture};
    TbScene scene = {&camera, &one, 1, NULL, 0, &quad, 1, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    Image image = image_create(size, size);
    int32_t code = tb_gfx_offscreen(size, size, &scene, image.rgba);
    if (code == TB_OK) {
        image_expect_light(&image, size / 2, size / 2, 1, 1, 1, 1);
        image_expect(&image, 1, 1, 200, 100, 0, 1);
    }
    free(image.rgba);
    return code;
}

// Init, some work, shutdown. One of the calls may fail. Everything that comes later has to work.
static Result headless(void) {
    Result result = {0};
    TbConfig config = CONFIG;
    config.flags |= TB_INIT_HEADLESS;
    int32_t code = tb_gfx_init(NULL, &config, shader_dir);
    note(&result, code);
    result.initialised = code == TB_OK;
    if (code != TB_OK) {
        CHECK_CODE(TB_ERR_STATE, tb_gfx_mesh_destroy(0));
        return result;
    }
    int32_t mesh = -1, texture = -1;
    while ((mesh = square_create((float[]){1, 1, 1, 1})) < 0 && !tb_gfx.lost) {
        note(&result, mesh);
    }
    while (!tb_gfx.lost && (texture = tb_gfx_texture_create(1, 1, ORANGE)) < 0) {
        note(&result, texture);
    }
    for (int i = 0; i < 2; i++) {
        while (!tb_gfx.lost && (code = draw(mesh, texture, 32)) != TB_OK) {
            note(&result, code);
        }
    }
    result.lacked_memory = stats_now().lacks_memory;
    if (!tb_gfx.lost) {
        CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_HIGH, 50));
        while (!tb_gfx.lost && (code = draw(mesh, texture, 32)) != TB_OK) {
            note(&result, code);
        }
        const TbStats stats = stats_now();
        result.lacked_memory = result.lacked_memory || stats.lacks_memory;
        // All of it or nothing.
        CHECK(tb_gfx.lost || (stats.lacks_memory ? stats.quality < TB_QUALITY_HIGH && stats.scale != 50
                                                 : stats.quality == TB_QUALITY_HIGH && stats.scale == 50));
    }
    if (tb_gfx.lost) {
        result.errors++;
        CHECK_CODE(TB_ERR_DEVICE_LOST, tb_gfx_graphics_set(TB_QUALITY_LOW, 0));
        CHECK_CODE(TB_ERR_DEVICE_LOST, draw(mesh, texture, 32));
        CHECK_CODE(TB_ERR_DEVICE_LOST, tb_gfx_mesh_destroy(mesh));
        CHECK_CODE(TB_ERR_DEVICE_LOST, tb_gfx_texture_create(1, 1, ORANGE));
        CHECK_CODE(TB_ERR_DEVICE_LOST, tb_gfx_provoke_validation());
    }
    tb_gfx_shutdown();
    return result;
}

static void test_headless(void) {
    uint32_t points = 0, inits = 0, lacks = 0;
    for (uint32_t at = 1;; at++) {
        arm(NULL, at, 1, VK_ERROR_OUT_OF_DEVICE_MEMORY);
        Result result = headless();
        CHECK(validation_errors() == 0);
        if (!fired) {
            CHECK(result.errors == 0 && !result.lacked_memory);
            break;
        }
        points++;
        inits += !result.initialised;
        lacks += result.lacked_memory;
        // The allocator tries again with a smaller block or another type of memory, and shutdown goes
        // on after a failed wait. Without a time, there is just one image less that has one. Shadow maps for which there
        // is no memory make way for smaller ones.
        bool tolerated = result.lacked_memory || strcmp(fired, "vkAllocateMemory") == 0 || strcmp(fired, "vkMapMemory") == 0 ||
                         strcmp(fired, "vkWaitSemaphores") == 0 || strcmp(fired, "vkGetQueryPoolResults") == 0;
        if (result.errors != 1 && !(tolerated && result.errors == 0)) {
            fprintf(stderr, "%s, call %u: %d errors\n", fired, at, result.errors);
            exit(1);
        }
    }
    CHECK(points > 60 && inits > 40 && lacks > 5);
    printf("%u failures headless, %u of them ended init, and after %u the settings were others\n", points, inits, lacks);

    // No memory at all.
    arm("vkAllocateMemory", 1, UINT32_MAX - 1, VK_ERROR_OUT_OF_DEVICE_MEMORY);
    CHECK(!headless().initialised);
    CHECK(validation_errors() == 0);
    // The device is lost, in init (its two submissions are the white texture and the empty image of surfaces) and later.
    for (uint32_t at = 1; at <= 5; at++) {
        arm("vkQueueSubmit2", at, UINT32_MAX - at, VK_ERROR_DEVICE_LOST);
        Result result = headless();
        CHECK(fired && result.errors > 0 && result.initialised == (at > 2));
        CHECK(validation_errors() == 0);
    }
    // A GPU that is stuck for a while: the image is given up, and a later one works.
    TbConfig config = CONFIG;
    config.flags |= TB_INIT_HEADLESS;
    arm(NULL, 0, 0, VK_SUCCESS);
    CHECK_CODE(TB_OK, tb_gfx_init(NULL, &config, shader_dir));
    int32_t mesh = square_create((float[]){1, 1, 1, 1});
    int32_t texture = tb_gfx_texture_create(1, 1, ORANGE);
    CHECK_CODE(TB_OK, draw(mesh, texture, 32));
    arm("vkWaitSemaphores", 2, 2, VK_TIMEOUT); // the one for the image, and the one before the next image
    CHECK_CODE(TB_ERR_GRAPHICS, draw(mesh, texture, 32));
    CHECK_CODE(TB_ERR_GRAPHICS, draw(mesh, texture, 32));
    CHECK_CODE(TB_OK, draw(mesh, texture, 64));

    // Many meshes need few allocations.
    allocations = 0;
    for (int i = 0; i < 2000; i++) {
        CHECK(square_create((float[]){1, 1, 1, 1}) > 0);
    }
    printf("2000 meshes: %u allocations\n", allocations);
    CHECK(allocations <= 2);
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);
}

static int32_t frame(void) {
    SDL_Event event;
    while (SDL_PollEvent(&event)) {
        if (event.type >= SDL_EVENT_WINDOW_FIRST && event.type <= SDL_EVENT_WINDOW_LAST) {
            tb_gfx_window_changed();
        }
    }
    TbCamera camera = camera_create(320, 180);
    TbQuad quad = {.x = 20, .y = 20, .w = 90, .h = 90, .colour = {0, 0.5f, 1, 1}};
    return tb_gfx_frame(&(TbScene){&camera, NULL, 0, NULL, 0, &quad, 1, NULL, NULL, 0, NULL, 0, NULL, 0, NULL});
}

static void frames_work(void) {
    int shown = 0;
    for (int i = 0; i < 40 && shown < 6; i++) {
        int32_t code = frame();
        CHECK(code == TB_OK || code == TB_SKIPPED);
        shown += code == TB_OK;
    }
    CHECK(shown == 6);
}

static void open_window(const TbConfig *config) {
    arm(NULL, 0, 0, VK_SUCCESS);
    CHECK_CODE(TB_OK, tb_gfx_init(window, config, shader_dir));
    frames_work();
}

// What frames do when a call fails: which code may they give?
typedef struct Fault {
    const char *name;
    VkResult result;
    int32_t code;     // the worst one that is allowed
    bool in_recreate; // make a new swapchain while the fault is armed
} Fault;

static uint32_t run_faults(const Fault *faults, size_t fault_count) {
    uint32_t points = 0;
    for (size_t i = 0; i < fault_count; i++) {
        const Fault *fault = &faults[i];
        for (uint32_t at = 1; at <= 3; at++) {
            for (uint32_t count = 1; count <= 6; count += 5) { // once, and several times in a row
                arm(fault->name, at, count, fault->result);
                bool was_worst = false;
                for (int j = 0; j < 10; j++) {
                    tb_gfx.chain_stale = tb_gfx.chain_stale || (fault->in_recreate && j % 3 == 0);
                    int32_t code = frame();
                    bool allowed = code == TB_OK || code == fault->code || (count > 1 && code == TB_SKIPPED);
                    if (!allowed) {
                        fprintf(stderr, "%s, result %d, call %u: %d\n", fault->name, (int)fault->result, at, code);
                        exit(1);
                    }
                    was_worst = was_worst || code == fault->code;
                }
                points += fired != NULL;
                // An error has to be reported. (Except that of a look at an old swapchain, which is
                // looked at again in the next frame, and of one image, which is made once more without the old
                // swapchain.) A frame that would be skipped may be saved.
                const bool is_tried_again = strcmp(fault->name, "vkWaitForFences") == 0 ||
                                            (count == 1 && strncmp(fault->name, "vkCreateImage", 13) == 0);
                CHECK(!fired || was_worst || fault->code >= 0 || is_tried_again || stats_now().lacks_memory);
                arm(NULL, 0, 0, VK_SUCCESS);
                CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_MEDIUM, at == 2 ? 60 : 100));
                frames_work();
                CHECK(!stats_now().lacks_memory && stats_now().quality == TB_QUALITY_MEDIUM);
                CHECK(validation_errors() == 0);
            }
        }
    }
    return points;
}

static void test_window_faults(void) {
    static const VkResult no_memory = VK_ERROR_OUT_OF_DEVICE_MEMORY;
    static const Fault faults[] = {
        {"vkGetPhysicalDeviceSurfacePresentModesKHR", VK_ERROR_SURFACE_LOST_KHR, TB_SKIPPED, true},
        {"vkGetPhysicalDeviceSurfacePresentModesKHR", no_memory, TB_ERR_GRAPHICS, true},
        {"vkAcquireNextImageKHR", VK_TIMEOUT, TB_SKIPPED, false},
        {"vkAcquireNextImageKHR", VK_ERROR_OUT_OF_DATE_KHR, TB_OK, false}, // the same call tries again
        {"vkAcquireNextImageKHR", VK_ERROR_SURFACE_LOST_KHR, TB_SKIPPED, false},
        {"vkAcquireNextImageKHR", no_memory, TB_ERR_GRAPHICS, false},
        {"vkQueuePresentKHR", VK_SUBOPTIMAL_KHR, TB_OK, false},
        {"vkQueuePresentKHR", VK_ERROR_OUT_OF_DATE_KHR, TB_SKIPPED, false},
        {"vkQueuePresentKHR", VK_ERROR_SURFACE_LOST_KHR, TB_SKIPPED, false},
        {"vkQueuePresentKHR", no_memory, TB_ERR_GRAPHICS, false},
        {"vkQueueSubmit2", no_memory, TB_ERR_GRAPHICS, false},
        {"vkBeginCommandBuffer", no_memory, TB_ERR_GRAPHICS, false},
        {"vkGetQueryPoolResults", no_memory, TB_OK, false},
        {"vkGetQueryPoolResults", VK_NOT_READY, TB_OK, false},
        {"vkEndCommandBuffer", no_memory, TB_ERR_GRAPHICS, false},
        {"vkResetFences", no_memory, TB_ERR_GRAPHICS, false},
        {"vkWaitForFences", VK_TIMEOUT, TB_SKIPPED, false},
        {"vkWaitForFences", no_memory, TB_ERR_GRAPHICS, false},
        {"vkWaitSemaphores", VK_TIMEOUT, TB_SKIPPED, false},
        {"vkWaitForFences", VK_TIMEOUT, TB_SKIPPED, true},
        {"vkGetPhysicalDeviceSurfaceCapabilitiesKHR", VK_ERROR_SURFACE_LOST_KHR, TB_SKIPPED, true},
        {"vkGetPhysicalDeviceSurfaceCapabilitiesKHR", no_memory, TB_ERR_GRAPHICS, true},
        {"vkGetPhysicalDeviceSurfaceFormatsKHR", VK_ERROR_SURFACE_LOST_KHR, TB_SKIPPED, true},
        {"vkGetPhysicalDeviceSurfaceFormatsKHR", no_memory, TB_ERR_GRAPHICS, true},
        {"vkCreateSwapchainKHR", VK_ERROR_OUT_OF_DATE_KHR, TB_OK, true},
        {"vkCreateSwapchainKHR", VK_ERROR_SURFACE_LOST_KHR, TB_SKIPPED, true},
        {"vkCreateSwapchainKHR", no_memory, TB_ERR_GRAPHICS, true},
        {"vkGetSwapchainImagesKHR", no_memory, TB_ERR_GRAPHICS, true},
        {"vkGetSwapchainImagesKHR", VK_INCOMPLETE, TB_ERR_GRAPHICS, true},
        {"vkCreateFence", no_memory, TB_ERR_GRAPHICS, true},
        {"vkCreateSemaphore", no_memory, TB_ERR_GRAPHICS, true},
        {"vkCreateImageView", no_memory, TB_ERR_GRAPHICS, true},
        {"vkCreateImage", no_memory, TB_ERR_GRAPHICS, true},
    };
    open_window(&CONFIG);
    uint32_t points = run_faults(faults, sizeof faults / sizeof *faults);
    printf("%u failures with a window\n", points);
    CHECK(points > 120);
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);

    // Always suboptimal, as on some compositors: that mustn't make a new swapchain in every frame.
    open_window(&CONFIG);
    TbStats before = {0}, after = {0};
    tb_gfx_stats(&before);
    arm("vkQueuePresentKHR", 1, UINT32_MAX - 1, VK_SUBOPTIMAL_KHR);
    for (int i = 0; i < 30; i++) {
        (void)frame();
    }
    tb_gfx_stats(&after);
    CHECK(after.swapchains_created - before.swapchains_created <= 2);
    CHECK(after.frames - before.frames >= 25);
    // Each frame has its time taken, but for those that the GPU still has.
    arm(NULL, 0, 0, VK_SUCCESS);
    CHECK(after.timed_images - before.timed_images >= after.frames - before.frames - TB_FRAMES_IN_FLIGHT);
    CHECK(after.image_ns > 0);
    // A failure costs only the time.
    arm("vkGetQueryPoolResults", 1, UINT32_MAX - 1, VK_ERROR_OUT_OF_HOST_MEMORY);
    frames_work();
    tb_gfx_stats(&before);
    CHECK(before.timed_images == after.timed_images);
    arm(NULL, 0, 0, VK_SUCCESS);
    frames_work();
    tb_gfx_stats(&before);
    CHECK(before.timed_images > after.timed_images);
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);
}

// Another setting while the calls that it needs fail. Either it is in use then, or all of the one before.
static void test_settings(void) {
    static const char *const names[] = {"vkCreateImage", "vkCreateImageView", "vkAllocateMemory", "vkBindImageMemory"};
    const uint32_t settings[][2] = {{TB_QUALITY_HIGH, 60}, {TB_QUALITY_MEDIUM, 80}, {TB_QUALITY_LOW, 100}, {TB_QUALITY_PHOTO, 100}};
    open_window(&CONFIG);
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_graphics_set(TB_QUALITY_PHOTO + 1, 0));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_graphics_set(TB_QUALITY_HIGH, 49));
    // The first time, a thread makes the pipelines of the quality "photo". It may fail at any of them, and the next wish starts it again.
    for (uint32_t at = 1;; at += 7) {
        CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_MEDIUM, 100));
        frames_work();
        arm("vkCreateGraphicsPipelines", at, 1, VK_ERROR_OUT_OF_DEVICE_MEMORY);
        CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_PHOTO, 100));
        TbStats stats = stats_now();
        for (int i = 0; i < 2000 && stats.quality != TB_QUALITY_PHOTO && !stats.lacks_memory; i++) {
            SDL_Delay(10);
            frames_work();
            stats = stats_now();
        }
        CHECK(stats.lacks_memory == (fired != NULL) && (stats.quality == TB_QUALITY_PHOTO) == (fired == NULL));
        if (!fired) {
            break;
        }
    }
    CHECK(stats_now().quality == TB_QUALITY_PHOTO);
    uint32_t points = 0, kept = 0;
    for (size_t i = 0; i < sizeof names / sizeof *names; i++) {
        for (size_t j = 0; j < sizeof settings / sizeof *settings; j++) {
            const uint32_t quality = settings[j][0], scale = settings[j][1];
            for (uint32_t at = 1;; at++) {
                CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_MEDIUM, 100));
                frames_work();
                CHECK(stats_now().quality == TB_QUALITY_MEDIUM && stats_now().scale == 100);
                arm(names[i], at, 1, VK_ERROR_OUT_OF_DEVICE_MEMORY);
                CHECK_CODE(TB_OK, tb_gfx_graphics_set(quality, scale));
                CHECK(!stats_now().lacks_memory && stats_now().wanted_quality == quality);
                frames_work();
                const bool has_fired = fired != NULL;
                TbStats stats = stats_now();
                if (stats.lacks_memory) {
                    CHECK(has_fired && stats.quality == TB_QUALITY_MEDIUM && stats.scale == 100);
                    // It isn't tried again until somebody asks.
                    const uint32_t before = calls;
                    frames_work();
                    CHECK(calls == before);
                } else {
                    CHECK(stats.quality == quality && stats.scale == scale);
                }
                points += has_fired;
                kept += stats.lacks_memory;
                arm(NULL, 0, 0, VK_SUCCESS);
                CHECK_CODE(TB_OK, tb_gfx_graphics_set(quality, scale));
                frames_work();
                stats = stats_now();
                CHECK(!stats.lacks_memory && stats.quality == quality && stats.scale == scale);
                CHECK(validation_errors() == 0);
                if (!has_fired) {
                    break;
                }
            }
        }
    }
    printf("%u failures while the settings changed, and %u times they stayed\n", points, kept);
    CHECK(kept > 20);

    // The GPU is too slow to let go of the old images: no frame until it does, and no lack of memory.
    for (uint32_t at = 1; at <= 3; at++) {
        CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_MEDIUM, 100));
        frames_work();
        slow_gpu = true;
        arm("vkWaitSemaphores", at, 2, VK_TIMEOUT);
        CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_LOW, 50));
        int skipped = 0;
        for (int i = 0; i < 10; i++) {
            int32_t code = frame();
            CHECK(code == TB_OK || code == TB_SKIPPED);
            skipped += code == TB_SKIPPED;
        }
        CHECK(fired && skipped > 0);
        slow_gpu = false;
        arm(NULL, 0, 0, VK_SUCCESS);
        frames_work();
        CHECK(stats_now().quality == TB_QUALITY_LOW && stats_now().scale == 50 && !stats_now().lacks_memory);
    }

    // There is no memory for a new size of the window. Without the images of the old size, there may be. Otherwise the level
    // falls, once or twice, and every frame still comes.
    for (uint32_t count = 1; count <= 3; count++) {
        CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_HIGH, 0));
        frames_work();
        CHECK(stats_now().quality == TB_QUALITY_HIGH && !stats_now().lacks_memory);
        arm("vkCreateImage", 1, count, VK_ERROR_OUT_OF_DEVICE_MEMORY);
        tb_gfx.chain_stale = true;
        frames_work();
        TbStats stats = stats_now();
        CHECK(fired && stats.wanted_quality == TB_QUALITY_HIGH && stats.lacks_memory == (count > 1));
        CHECK(stats.quality == TB_QUALITY_HIGH + 1 - count && stats.scale == (count == 3 ? 70 : 100));
        arm(NULL, 0, 0, VK_SUCCESS);
    }

    // The card is full, while the computer still has memory. That one is only for the lowest level.
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_LOW, 0));
    frames_work();
    is_card_full = true;
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_HIGH, 0));
    frames_work();
    CHECK(stats_now().quality == TB_QUALITY_LOW && stats_now().lacks_memory);
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);
    open_window(&CONFIG);
    frames_work();
    CHECK(stats_now().quality == TB_QUALITY_LOW && stats_now().wanted_quality == TB_QUALITY_MEDIUM && stats_now().lacks_memory);
    is_card_full = false;
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_AUTO, 0));
    frames_work();
    CHECK(stats_now().quality == TB_QUALITY_MEDIUM && !stats_now().lacks_memory);
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);
}

static void test_vsync(void) {
    static const Fault faults[] = {
        {"vkWaitForPresentKHR", VK_TIMEOUT, TB_SKIPPED, false},
        {"vkWaitForPresentKHR", VK_SUBOPTIMAL_KHR, TB_OK, false},
        {"vkWaitForPresentKHR", VK_ERROR_OUT_OF_DATE_KHR, TB_OK, false}, // the same call replaces the swapchain
        {"vkWaitForPresentKHR", VK_ERROR_SURFACE_LOST_KHR, TB_OK, false},
        {"vkWaitForPresentKHR", VK_ERROR_OUT_OF_DEVICE_MEMORY, TB_ERR_GRAPHICS, false},
        {"vkWaitForPresentKHR", VK_TIMEOUT, TB_SKIPPED, true},
        {"vkQueuePresentKHR", VK_ERROR_OUT_OF_DATE_KHR, TB_SKIPPED, false},
        {"vkQueuePresentKHR", VK_ERROR_SURFACE_LOST_KHR, TB_SKIPPED, false},
        {"vkAcquireNextImageKHR", VK_TIMEOUT, TB_SKIPPED, false},
    };
    open_window(&VSYNC);
    CHECK(tb_gfx.present_wait);
    uint32_t points = run_faults(faults, sizeof faults / sizeof *faults);
    printf("%u failures with vsync\n", points);
    CHECK(points > 40);

    // Nobody sees the frames, and nothing else tells us: every other call still tries one.
    arm("vkWaitForPresentKHR", 1, UINT32_MAX - 1, VK_TIMEOUT);
    (void)frame(); // may be in the second after a slow frame
    tb_gfx.slow_until = 0;
    int shown = 0;
    for (int i = 0; i < 20; i++) {
        int32_t code = frame();
        CHECK(code == TB_OK || code == TB_SKIPPED);
        shown += code == TB_OK;
    }
    CHECK(shown == 10);
    // The compositor needs more than a refresh for each frame: only the first call waits for that.
    arm(NULL, 0, 0, VK_SUCCESS);
    frames_work();
    tb_gfx.slow_until = SDL_GetTicksNS() + 10000 * TB_MS;
    arm("vkWaitForPresentKHR", 1, UINT32_MAX - 1, VK_TIMEOUT);
    for (int i = 0; i < 20; i++) {
        CHECK_CODE(TB_OK, frame());
    }
    CHECK(calls == 20);
    arm(NULL, 0, 0, VK_SUCCESS);
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);

    // A driver without VK_KHR_present_wait: a timer sets the pace.
    hide_present_wait = true;
    open_window(&VSYNC);
    CHECK(!tb_gfx.present_wait);
    uint64_t start = SDL_GetTicksNS();
    for (int i = 0; i < 30; i++) {
        CHECK_CODE(TB_OK, frame());
    }
    double ms = (double)(SDL_GetTicksNS() - start) / 1e6;
    CHECK(ms > 480 && ms < 700); // 60 Hz
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);
    hide_present_wait = false;
}

// A FIFO swapchain can block for ever on Wayland, so the backend never makes one there.
static void test_present_modes(void) {
    CHECK(strcmp(SDL_GetCurrentVideoDriver(), "wayland") == 0);
    for (int i = 0; i < 2; i++) {
        const TbConfig *config = i ? &VSYNC : &CONFIG;
        open_window(config);
        CHECK(used_mode == VK_PRESENT_MODE_MAILBOX_KHR);
        tb_gfx_shutdown();
        hide_mailbox = true;
        open_window(config);
        CHECK(used_mode == VK_PRESENT_MODE_IMMEDIATE_KHR);
        tb_gfx_shutdown();
        hide_immediate = true;
        CHECK_CODE(TB_ERR_GRAPHICS, tb_gfx_init(window, config, shader_dir));
        hide_mailbox = hide_immediate = false;
        CHECK(validation_errors() == 0);
    }
}

static void test_window_lost_device(void) {
    static const char *const names[] = {"vkQueueSubmit2", "vkQueuePresentKHR", "vkAcquireNextImageKHR",
                                        "vkWaitSemaphores", "vkWaitForFences", "vkCreateSwapchainKHR",
                                        "vkWaitForPresentKHR"};
    for (size_t i = 0; i < sizeof names / sizeof *names; i++) {
        open_window(&VSYNC);
        arm(names[i], 1, UINT32_MAX - 1, VK_ERROR_DEVICE_LOST);
        tb_gfx.chain_stale = true;
        int32_t code = TB_OK;
        for (int j = 0; j < 10 && code >= 0; j++) {
            code = frame();
        }
        CHECK_CODE(TB_ERR_DEVICE_LOST, code);
        CHECK_CODE(TB_ERR_DEVICE_LOST, frame());
        arm(NULL, 0, 0, VK_SUCCESS); // The GPU isn't really lost, so let shutdown wait for it.
        tb_gfx_shutdown();
        CHECK(validation_errors() == 0);
    }
}

static void test_window_init(void) {
    // What init does only with a window.
    static const char *const names[] = {"vkCreateSwapchainKHR", "vkGetSwapchainImagesKHR", "vkCreateFence",
                                        "vkGetPhysicalDeviceSurfaceFormatsKHR", "vkCreateGraphicsPipelines"};
    for (size_t i = 0; i < sizeof names / sizeof *names; i++) {
        arm(names[i], 1, 6, VK_ERROR_OUT_OF_DEVICE_MEMORY); // several threads may fail at once
        CHECK_CODE(TB_ERR_GRAPHICS, tb_gfx_init(window, &CONFIG, shader_dir));
        CHECK(fired && validation_errors() == 0);
    }
}

static void test_lesser_gpu(void) {
    hide_maintenance = true;
    hide_msaa = true;
    hide_clock = true;
    hide_card = true;
    open_window(&CONFIG);
    CHECK(!tb_gfx.swapchain_maintenance && tb_gfx.samples == VK_SAMPLE_COUNT_1_BIT);
    for (int i = 0; i < 20; i++) {
        tb_gfx.chain_stale = i % 4 == 0;
        int32_t code = frame();
        CHECK(code == TB_OK || code == TB_SKIPPED);
    }
    int32_t mesh = square_create((float[]){1, 1, 1, 1});
    int32_t texture = tb_gfx_texture_create(1, 1, ORANGE);
    CHECK_CODE(TB_OK, draw(mesh, texture, 64));
    TbStats stats = {0};
    tb_gfx_stats(&stats);
    CHECK(stats.timed_images == 0 && stats.image_ns == 0);
    // Left to itself, the backend asks less of such a GPU.
    CHECK(stats.quality == TB_QUALITY_LOW && stats.scale == 70 && !stats.lacks_memory);
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_AUTO, 100));
    frames_work();
    CHECK(stats_now().quality == TB_QUALITY_LOW && stats_now().scale == 100);
    CHECK_CODE(TB_OK, draw(mesh, texture, 64));
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);
    hide_maintenance = hide_msaa = hide_clock = hide_card = false;
}

static void test_bgra(void) {
    open_window(&CONFIG);
    CHECK(tb_gfx.format == VK_FORMAT_R8G8B8A8_SRGB);
    int32_t mesh = square_create((float[]){1, 1, 1, 1});
    int32_t texture = tb_gfx_texture_create(1, 1, ORANGE);
    CHECK_CODE(TB_OK, draw(mesh, texture, 64));
    // As if the window had moved to a monitor with other formats.
    hide_rgba = true;
    tb_gfx.chain_stale = true;
    frames_work();
    CHECK(tb_gfx.format == VK_FORMAT_B8G8R8A8_SRGB);
    CHECK_CODE(TB_OK, draw(mesh, texture, 64));
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_MEDIUM, 60));
    frames_work();
    CHECK_CODE(TB_OK, draw(mesh, texture, 64));
    tb_gfx_shutdown();
    hide_rgba = false;
    CHECK(validation_errors() == 0);
}

// Frames, uploads and offscreen images overlap on the GPU, and meshes and textures die in flight.
static void test_slow_gpu(void) {
    open_window(&CONFIG);
    slow_gpu = true;
    for (int i = 0; i < 40; i++) {
        int32_t mesh = square_create((float[]){1, 1, 1, 1});
        int32_t texture = tb_gfx_texture_create(1, 1, ORANGE);
        CHECK(mesh > 0 && texture > 0);
        TbCamera camera = camera_create(320, 180);
        TbDraw one = draw_at(mesh, (float[]){1, 1, 1}, (float[]){4, 0, 0}, (float[]){1, 1, 1, 1});
        TbQuad quad = {.w = 9, .h = 9, .colour = {1, 1, 1, 1}, .texture = texture};
        int32_t code = tb_gfx_frame(&(TbScene){&camera, &one, 1, NULL, 0, &quad, 1, NULL, NULL, 0, NULL, 0, NULL, 0, NULL});
        CHECK(code == TB_OK || code == TB_SKIPPED);
        if (i % 4 == 3) {
            CHECK_CODE(TB_OK, draw(mesh, texture, 32));
        }
        if (i % 10 == 9) {
            tb_gfx.chain_stale = true;
        }
        if (i % 7 == 6) {
            CHECK_CODE(TB_OK, tb_gfx_graphics_set(1 + (uint32_t)i % 3, i % 2 ? 50 : 100));
        }
        CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(mesh));
        CHECK_CODE(TB_OK, tb_gfx_texture_destroy(texture));
    }
    slow_gpu = false;
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);
}

int main(int argc, char **argv) {
    CHECK(argc == 3);
    shader_dir = argv[1];
    test_headless();
    CHECK(SDL_Init(SDL_INIT_VIDEO));
    window = SDL_CreateWindow("tb gfx fault test", 320, 180, SDL_WINDOW_VULKAN);
    CHECK(window != NULL);
    test_window_init();
    test_window_faults();
    test_settings();
    test_vsync();
    test_present_modes();
    test_window_lost_device();
    test_lesser_gpu();
    test_bgra();
    test_slow_gpu();
    SDL_DestroyWindow(window);
    SDL_Quit();
    puts("gfx_fault_test: passed");
    return 0;
}
