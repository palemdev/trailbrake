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
//
// Makes Vulkan calls fail one at a time, and pretends to be a lesser GPU. The linker sends the
// backend's calls through the functions below. Nothing may crash, hang or leak: the validation layer
// reports objects that are left over at the end, and any use of an object that shouldn't exist.
#include "gfx_support.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

static uint32_t calls;          // since the last arm()
static uint32_t fail_at;        // fail this call, counted from 1; 0: none
static const char *fail_name;   // count only calls of this function; null: all
static uint32_t fail_count = 1; // and fail this many in a row
static VkResult fail_with;
static const char *fired; // the function that failed
static uint32_t allocations;
static bool hide_maintenance, hide_msaa, hide_rgba, slow_gpu;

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
    calls++;
    if (fail_at == 0 || calls < fail_at || calls >= fail_at + fail_count) {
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
WRAP_CREATE(vkCreateSwapchainKHR, VkSwapchainCreateInfoKHR, VkSwapchainKHR)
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
    for (uint32_t i = 0; out && hide_maintenance && i < *count; i++) {
        if (strcmp(out[i].extensionName, VK_EXT_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME) == 0) {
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
}

// ---- Scenarios -------------------------------------------------------------------------------

static const char *shader_dir;
static SDL_Window *window;
static const TbConfig CONFIG = {
    .width = 320, .height = 180, .flags = TB_INIT_VALIDATION, .audio_rate = 48000};

static const uint8_t ORANGE[] = {200, 100, 0, 255};

typedef struct Result {
    bool initialised;
    int errors; // how many steps failed
} Result;

static void note(Result *result, int32_t code) {
    CHECK(code >= 0 || code == TB_ERR_GRAPHICS || code == TB_ERR_DEVICE_LOST);
    result->errors += code < 0;
}

static int32_t draw(int32_t mesh, int32_t texture, uint32_t size) {
    TbCamera camera = camera_create(size, size);
    TbDraw one = draw_at(mesh, (float[]){1, 1, 1}, (float[]){4, 0, 0}, (float[]){1, 1, 1, 1});
    TbQuad quad = {.w = 9, .h = 9, .colour = {1, 1, 1, 1}, .texture = texture};
    TbScene scene = {&camera, &one, 1, NULL, 0, &quad, 1};
    Image image = image_create(size, size);
    int32_t code = tb_gfx_offscreen(size, size, &scene, image.rgba);
    if (code == TB_OK) {
        image_expect(&image, size / 2, size / 2, 255, 255, 255, 0);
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
    if (tb_gfx.lost) {
        result.errors++;
        CHECK_CODE(TB_ERR_DEVICE_LOST, draw(mesh, texture, 32));
        CHECK_CODE(TB_ERR_DEVICE_LOST, tb_gfx_mesh_destroy(mesh));
        CHECK_CODE(TB_ERR_DEVICE_LOST, tb_gfx_texture_create(1, 1, ORANGE));
        CHECK_CODE(TB_ERR_DEVICE_LOST, tb_gfx_provoke_validation());
    }
    tb_gfx_shutdown();
    return result;
}

static void test_headless(void) {
    uint32_t points = 0, inits = 0;
    for (uint32_t at = 1;; at++) {
        arm(NULL, at, 1, VK_ERROR_OUT_OF_DEVICE_MEMORY);
        Result result = headless();
        CHECK(validation_errors() == 0);
        if (!fired) {
            CHECK(result.errors == 0);
            break;
        }
        points++;
        inits += !result.initialised;
        // The allocator tries again with a smaller block or another type of memory, and shutdown goes
        // on after a failed wait.
        bool tolerated = strcmp(fired, "vkAllocateMemory") == 0 || strcmp(fired, "vkMapMemory") == 0 ||
                         strcmp(fired, "vkWaitSemaphores") == 0;
        if (result.errors != 1 && !(tolerated && result.errors == 0)) {
            fprintf(stderr, "%s, call %u: %d errors\n", fired, at, result.errors);
            exit(1);
        }
    }
    CHECK(points > 60 && inits > 40);
    printf("%u failures headless, %u of them during init\n", points, inits);

    // No memory at all.
    arm("vkAllocateMemory", 1, UINT32_MAX - 1, VK_ERROR_OUT_OF_DEVICE_MEMORY);
    CHECK(!headless().initialised);
    CHECK(validation_errors() == 0);
    // The device is lost, in init (the first submission is the white texture) and later.
    for (uint32_t at = 1; at <= 4; at++) {
        arm("vkQueueSubmit2", at, UINT32_MAX - at, VK_ERROR_DEVICE_LOST);
        Result result = headless();
        CHECK(fired && result.errors > 0 && result.initialised == (at > 1));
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
    return tb_gfx_frame(&(TbScene){&camera, NULL, 0, NULL, 0, &quad, 1});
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

static void open_window(void) {
    arm(NULL, 0, 0, VK_SUCCESS);
    CHECK_CODE(TB_OK, tb_gfx_init(window, &CONFIG, shader_dir));
    frames_work();
}

// What frames do when a call fails: which code may they give?
typedef struct Fault {
    const char *name;
    VkResult result;
    int32_t code;     // the worst one that is allowed
    bool in_recreate; // make a new swapchain while the fault is armed
} Fault;

static void test_window_faults(void) {
    static const VkResult no_memory = VK_ERROR_OUT_OF_DEVICE_MEMORY;
    static const Fault faults[] = {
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
    open_window();
    uint32_t points = 0;
    for (size_t i = 0; i < sizeof faults / sizeof *faults; i++) {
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
                // looked at again in the next frame.) A frame that would be skipped may be saved.
                CHECK(!fired || was_worst || fault->code >= 0 || strcmp(fault->name, "vkWaitForFences") == 0);
                arm(NULL, 0, 0, VK_SUCCESS);
                frames_work();
                CHECK(validation_errors() == 0);
            }
        }
    }
    printf("%u failures with a window\n", points);
    CHECK(points > 120);
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);

    // Always suboptimal, as on some compositors: that mustn't make a new swapchain in every frame.
    open_window();
    TbStats before = {0}, after = {0};
    tb_gfx_stats(&before);
    arm("vkQueuePresentKHR", 1, UINT32_MAX - 1, VK_SUBOPTIMAL_KHR);
    for (int i = 0; i < 30; i++) {
        (void)frame();
    }
    tb_gfx_stats(&after);
    CHECK(after.swapchains_created - before.swapchains_created <= 2);
    CHECK(after.frames - before.frames >= 25);
    arm(NULL, 0, 0, VK_SUCCESS);
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);
}

static void test_window_lost_device(void) {
    static const char *const names[] = {"vkQueueSubmit2", "vkQueuePresentKHR", "vkAcquireNextImageKHR",
                                        "vkWaitSemaphores", "vkWaitForFences", "vkCreateSwapchainKHR"};
    for (size_t i = 0; i < sizeof names / sizeof *names; i++) {
        open_window();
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
                                        "vkGetPhysicalDeviceSurfaceFormatsKHR"};
    for (size_t i = 0; i < sizeof names / sizeof *names; i++) {
        arm(names[i], 1, 1, VK_ERROR_OUT_OF_DEVICE_MEMORY);
        CHECK_CODE(TB_ERR_GRAPHICS, tb_gfx_init(window, &CONFIG, shader_dir));
        CHECK(fired && validation_errors() == 0);
    }
}

static void test_lesser_gpu(void) {
    hide_maintenance = true;
    hide_msaa = true;
    open_window();
    CHECK(!tb_gfx.swapchain_maintenance && tb_gfx.samples == VK_SAMPLE_COUNT_1_BIT);
    for (int i = 0; i < 20; i++) {
        tb_gfx.chain_stale = i % 4 == 0;
        int32_t code = frame();
        CHECK(code == TB_OK || code == TB_SKIPPED);
    }
    int32_t mesh = square_create((float[]){1, 1, 1, 1});
    int32_t texture = tb_gfx_texture_create(1, 1, ORANGE);
    CHECK_CODE(TB_OK, draw(mesh, texture, 64));
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);
    hide_maintenance = hide_msaa = false;
}

static void test_bgra(void) {
    open_window();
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
    tb_gfx_shutdown();
    hide_rgba = false;
    CHECK(validation_errors() == 0);
}

// Frames, uploads and offscreen images overlap on the GPU, and meshes and textures die in flight.
static void test_slow_gpu(void) {
    open_window();
    slow_gpu = true;
    for (int i = 0; i < 40; i++) {
        int32_t mesh = square_create((float[]){1, 1, 1, 1});
        int32_t texture = tb_gfx_texture_create(1, 1, ORANGE);
        CHECK(mesh > 0 && texture > 0);
        TbCamera camera = camera_create(320, 180);
        TbDraw one = draw_at(mesh, (float[]){1, 1, 1}, (float[]){4, 0, 0}, (float[]){1, 1, 1, 1});
        TbQuad quad = {.w = 9, .h = 9, .colour = {1, 1, 1, 1}, .texture = texture};
        int32_t code = tb_gfx_frame(&(TbScene){&camera, &one, 1, NULL, 0, &quad, 1});
        CHECK(code == TB_OK || code == TB_SKIPPED);
        if (i % 4 == 3) {
            CHECK_CODE(TB_OK, draw(mesh, texture, 32));
        }
        if (i % 10 == 9) {
            tb_gfx.chain_stale = true;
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
    test_window_lost_device();
    test_lesser_gpu();
    test_bgra();
    test_slow_gpu();
    SDL_DestroyWindow(window);
    SDL_Quit();
    puts("gfx_fault_test: passed");
    return 0;
}
