#include "gfx_internal.h"
#include <SDL3/SDL_vulkan.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAX_EXTENSIONS 32u
#define MAX_PRINTED_MESSAGES 100u

static const char *const VALIDATION_LAYER = "VK_LAYER_KHRONOS_validation";
static const char *const PORTABILITY_SUBSET = "VK_KHR_portability_subset"; // its macro is only in Vulkan's beta header

// The layer may call back on any thread.
static atomic_uint_fast64_t validation_errors;
static atomic_uint_fast64_t messages;

uint64_t tb_gfx_validation_errors(void) {
    return atomic_load(&validation_errors);
}

void tb_gfx_validation_reset(void) {
    atomic_store(&validation_errors, 0);
    atomic_store(&messages, 0);
}

static VKAPI_ATTR VkBool32 VKAPI_CALL on_message(VkDebugUtilsMessageSeverityFlagBitsEXT severity,
                                                 VkDebugUtilsMessageTypeFlagsEXT types,
                                                 const VkDebugUtilsMessengerCallbackDataEXT *data, void *user) {
    (void)user;
    bool error = severity >= VK_DEBUG_UTILS_MESSAGE_SEVERITY_ERROR_BIT_EXT;
    // The loader reports its own troubles as general messages. Those aren't ours.
    if (error && (types & VK_DEBUG_UTILS_MESSAGE_TYPE_VALIDATION_BIT_EXT)) {
        atomic_fetch_add(&validation_errors, 1);
    }
    uint64_t number = atomic_fetch_add(&messages, 1);
    if (number < MAX_PRINTED_MESSAGES) {
        tb_log("vulkan %s: %s: %s", error ? "error" : "warning", data->pMessageIdName ? data->pMessageIdName : "",
               data->pMessage ? data->pMessage : "");
    } else if (number == MAX_PRINTED_MESSAGES) {
        tb_log("vulkan: further messages are counted but not printed");
    }
    return VK_FALSE;
}

static const VkDebugUtilsMessengerCreateInfoEXT MESSENGER_INFO = {
    .sType = VK_STRUCTURE_TYPE_DEBUG_UTILS_MESSENGER_CREATE_INFO_EXT,
    .messageSeverity =
        VK_DEBUG_UTILS_MESSAGE_SEVERITY_WARNING_BIT_EXT | VK_DEBUG_UTILS_MESSAGE_SEVERITY_ERROR_BIT_EXT,
    .messageType = VK_DEBUG_UTILS_MESSAGE_TYPE_GENERAL_BIT_EXT | VK_DEBUG_UTILS_MESSAGE_TYPE_VALIDATION_BIT_EXT,
    .pfnUserCallback = on_message,
};

static const char *result_name(VkResult result) {
    switch (result) {
    case VK_ERROR_OUT_OF_HOST_MEMORY: return "out of host memory";
    case VK_ERROR_OUT_OF_DEVICE_MEMORY: return "out of device memory";
    case VK_ERROR_INITIALIZATION_FAILED: return "initialisation failed";
    case VK_ERROR_DEVICE_LOST: return "device lost";
    case VK_ERROR_LAYER_NOT_PRESENT: return "layer not present";
    case VK_ERROR_EXTENSION_NOT_PRESENT: return "extension not present";
    case VK_ERROR_FEATURE_NOT_PRESENT: return "feature not present";
    case VK_ERROR_INCOMPATIBLE_DRIVER: return "no compatible driver";
    case VK_ERROR_SURFACE_LOST_KHR: return "surface lost";
    case VK_ERROR_NATIVE_WINDOW_IN_USE_KHR: return "window in use";
    default: return "error";
    }
}

int32_t tb_gfx_fail(VkResult result, const char *what) {
    tb_log("%s: %s (VkResult %d)", what, result_name(result), (int)result);
    if (result == VK_ERROR_DEVICE_LOST) {
        tb_gfx.lost = true;
        return TB_ERR_DEVICE_LOST;
    }
    return TB_ERR_GRAPHICS;
}

// ---- Instance --------------------------------------------------------------------------------

typedef struct Extensions {
    VkExtensionProperties *items;
    uint32_t count;
} Extensions;

// Of a device, or if that is null, of a layer, or if that is null too, of the loader and drivers.
static Extensions extensions_of(VkPhysicalDevice device, const char *layer) {
    Extensions all = {0};
    uint32_t count = 0;
    VkResult result = device ? vkEnumerateDeviceExtensionProperties(device, layer, &count, NULL)
                             : vkEnumerateInstanceExtensionProperties(layer, &count, NULL);
    if (result != VK_SUCCESS || count == 0) {
        return all;
    }
    all.items = calloc(count, sizeof *all.items);
    if (!all.items) {
        return all;
    }
    result = device ? vkEnumerateDeviceExtensionProperties(device, layer, &count, all.items)
                    : vkEnumerateInstanceExtensionProperties(layer, &count, all.items);
    all.count = result == VK_SUCCESS || result == VK_INCOMPLETE ? count : 0;
    return all;
}

static bool has_extension(const Extensions *all, const char *name) {
    for (uint32_t i = 0; i < all->count; i++) {
        if (strcmp(all->items[i].extensionName, name) == 0) {
            return true;
        }
    }
    return false;
}

static bool has_validation_layer(void) {
    uint32_t count = 0;
    if (vkEnumerateInstanceLayerProperties(&count, NULL) != VK_SUCCESS || count == 0) {
        return false;
    }
    VkLayerProperties *layers = calloc(count, sizeof *layers);
    bool found = false;
    if (layers && vkEnumerateInstanceLayerProperties(&count, layers) >= VK_SUCCESS) {
        for (uint32_t i = 0; i < count; i++) {
            found = found || strcmp(layers[i].layerName, VALIDATION_LAYER) == 0;
        }
    }
    free(layers);
    return found;
}

static int32_t create_instance(void) {
    uint32_t version = 0;
    if (vkEnumerateInstanceVersion(&version) != VK_SUCCESS || version < VK_API_VERSION_1_3) {
        tb_log("the Vulkan loader is older than 1.3");
        return TB_ERR_GRAPHICS;
    }
    const char *names[MAX_EXTENSIONS];
    uint32_t count = 0;
    if (tb_gfx.window) {
        Uint32 needed = 0;
        const char *const *extensions = SDL_Vulkan_GetInstanceExtensions(&needed);
        if (!extensions || needed > MAX_EXTENSIONS - 8) {
            tb_log("SDL_Vulkan_GetInstanceExtensions: %s", SDL_GetError());
            return TB_ERR_GRAPHICS;
        }
        for (Uint32 i = 0; i < needed; i++) {
            names[count++] = extensions[i];
        }
        Extensions all = extensions_of(VK_NULL_HANDLE, NULL);
        if (has_extension(&all, VK_KHR_GET_SURFACE_CAPABILITIES_2_EXTENSION_NAME) &&
            has_extension(&all, VK_EXT_SURFACE_MAINTENANCE_1_EXTENSION_NAME)) {
            names[count++] = VK_KHR_GET_SURFACE_CAPABILITIES_2_EXTENSION_NAME;
            names[count++] = VK_EXT_SURFACE_MAINTENANCE_1_EXTENSION_NAME;
            tb_gfx.surface_maintenance = true;
        }
        free(all.items);
    }

    // Our messenger does the printing. The layer's limit on repeated messages would hide errors from
    // the count.
    static const VkBool32 yes = VK_TRUE, no = VK_FALSE;
    const VkLayerSettingEXT settings[] = {
        {VALIDATION_LAYER, "validate_sync", VK_LAYER_SETTING_TYPE_BOOL32_EXT, 1, &yes},
        {VALIDATION_LAYER, "enable_message_limit", VK_LAYER_SETTING_TYPE_BOOL32_EXT, 1, &no},
    };
    VkDebugUtilsMessengerCreateInfoEXT messenger = MESSENGER_INFO;
    const VkLayerSettingsCreateInfoEXT layer_settings = {
        .sType = VK_STRUCTURE_TYPE_LAYER_SETTINGS_CREATE_INFO_EXT,
        .pNext = &messenger,
        .settingCount = 2,
        .pSettings = settings,
    };
    if (tb_gfx.validation) {
        Extensions all = {0};
        if (has_validation_layer()) {
            all = extensions_of(VK_NULL_HANDLE, VALIDATION_LAYER);
        }
        bool usable = has_extension(&all, VK_EXT_DEBUG_UTILS_EXTENSION_NAME) &&
                      has_extension(&all, VK_EXT_LAYER_SETTINGS_EXTENSION_NAME);
        free(all.items);
        if (!usable) {
            tb_log("%s is missing or too old", VALIDATION_LAYER);
            return TB_ERR_GRAPHICS;
        }
        names[count++] = VK_EXT_DEBUG_UTILS_EXTENSION_NAME;
        names[count++] = VK_EXT_LAYER_SETTINGS_EXTENSION_NAME;
    }

    const VkApplicationInfo application = {
        .sType = VK_STRUCTURE_TYPE_APPLICATION_INFO,
        .pApplicationName = "Trailbrake",
        .pEngineName = "Trailbrake",
        .apiVersion = VK_API_VERSION_1_3,
    };
    const VkInstanceCreateInfo info = {
        .sType = VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO,
        .pNext = tb_gfx.validation ? &layer_settings : NULL,
        .pApplicationInfo = &application,
        .enabledLayerCount = tb_gfx.validation ? 1 : 0,
        .ppEnabledLayerNames = &VALIDATION_LAYER,
        .enabledExtensionCount = count,
        .ppEnabledExtensionNames = names,
    };
    VkResult result = tb_vr_is_open() ? tb_vr_create_instance(&info, &tb_gfx.instance) : vkCreateInstance(&info, NULL, &tb_gfx.instance);
    if (result != VK_SUCCESS) {
        tb_gfx.instance = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateInstance");
    }
    if (tb_gfx.validation) {
        PFN_vkCreateDebugUtilsMessengerEXT create = (PFN_vkCreateDebugUtilsMessengerEXT)vkGetInstanceProcAddr(
            tb_gfx.instance, "vkCreateDebugUtilsMessengerEXT");
        result = create ? create(tb_gfx.instance, &MESSENGER_INFO, NULL, &tb_gfx.messenger)
                        : VK_ERROR_EXTENSION_NOT_PRESENT;
        if (result != VK_SUCCESS) {
            tb_gfx.messenger = VK_NULL_HANDLE;
            return tb_gfx_fail(result, "vkCreateDebugUtilsMessengerEXT");
        }
    }
    return TB_OK;
}

// ---- Device ----------------------------------------------------------------------------------

// The first queue family that draws and, if there is a window, presents. UINT32_MAX if there is none.
static uint32_t find_queue_family(VkPhysicalDevice device) {
    VkQueueFamilyProperties families[16];
    uint32_t count = 16;
    vkGetPhysicalDeviceQueueFamilyProperties(device, &count, families);
    for (uint32_t i = 0; i < count; i++) {
        VkBool32 presents = VK_TRUE;
        if (tb_gfx.surface &&
            vkGetPhysicalDeviceSurfaceSupportKHR(device, i, tb_gfx.surface, &presents) != VK_SUCCESS) {
            presents = VK_FALSE;
        }
        if ((families[i].queueFlags & VK_QUEUE_GRAPHICS_BIT) && presents) {
            return i;
        }
    }
    return UINT32_MAX;
}

typedef struct Candidate {
    uint32_t family;
    bool maintenance, present_wait;
} Candidate;

static bool is_usable(VkPhysicalDevice device, Candidate *out) {
    VkPhysicalDeviceProperties properties;
    vkGetPhysicalDeviceProperties(device, &properties);
    if (properties.apiVersion < VK_API_VERSION_1_3) {
        return false;
    }
    Extensions all = extensions_of(device, NULL);
    bool swapchain = has_extension(&all, VK_KHR_SWAPCHAIN_EXTENSION_NAME);
    out->maintenance = tb_gfx.surface_maintenance && has_extension(&all, VK_EXT_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME);
    out->present_wait = swapchain && tb_gfx.window && has_extension(&all, VK_KHR_PRESENT_ID_EXTENSION_NAME) &&
                        has_extension(&all, VK_KHR_PRESENT_WAIT_EXTENSION_NAME);
    free(all.items);
    // The features of an extension may only be asked for if the device has it.
    VkPhysicalDevicePresentWaitFeaturesKHR wait_features = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRESENT_WAIT_FEATURES_KHR,
    };
    VkPhysicalDevicePresentIdFeaturesKHR id_features = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRESENT_ID_FEATURES_KHR,
        .pNext = &wait_features,
    };
    void *optional = out->present_wait ? &id_features : NULL;
    VkPhysicalDeviceSwapchainMaintenance1FeaturesEXT chain_features = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_EXT,
        .pNext = optional,
    };
    VkPhysicalDeviceVulkan13Features features13 = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES,
        .pNext = out->maintenance ? &chain_features : optional,
    };
    VkPhysicalDeviceVulkan12Features features12 = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES,
        .pNext = &features13,
    };
    VkPhysicalDeviceFeatures2 features = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_FEATURES_2,
        .pNext = &features12,
    };
    vkGetPhysicalDeviceFeatures2(device, &features);
    out->maintenance = out->maintenance && chain_features.swapchainMaintenance1;
    out->present_wait = out->present_wait && id_features.presentId && wait_features.presentWait;
    VkFormatProperties depth;
    vkGetPhysicalDeviceFormatProperties(device, VK_FORMAT_D32_SFLOAT, &depth);
    out->family = find_queue_family(device);
    return (swapchain || !tb_gfx.window) && features12.timelineSemaphore && features13.synchronization2 &&
           features13.dynamicRendering && features13.shaderDemoteToHelperInvocation &&
           (depth.optimalTilingFeatures & VK_FORMAT_FEATURE_DEPTH_STENCIL_ATTACHMENT_BIT) && out->family != UINT32_MAX;
}

static uint64_t clock_mask_of(VkPhysicalDevice device, uint32_t family) {
    VkQueueFamilyProperties families[16];
    uint32_t count = 16;
    vkGetPhysicalDeviceQueueFamilyProperties(device, &count, families);
    uint32_t bits = family < count ? families[family].timestampValidBits : 0;
    return bits >= 64 ? UINT64_MAX : ((uint64_t)1 << bits) - 1;
}

// So that a tester's log says what they have.
static void log_device(void) {
    VkPhysicalDeviceDriverProperties driver = {.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DRIVER_PROPERTIES};
    VkPhysicalDeviceProperties2 properties = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2,
        .pNext = &driver,
    };
    vkGetPhysicalDeviceProperties2(tb_gfx.physical, &properties);
    tb_log("the GPU is %s, with %s %s%s", properties.properties.deviceName, driver.driverName, driver.driverInfo,
           tb_gfx.clock_mask == 0 ? ", and has no clock" : "");
}

static uint32_t keep_name(uint8_t *out, size_t room, const char *name) {
    size_t length = strlen(name);
    if (length > room) length = room;
    memcpy(out, name, length);
    return (uint32_t)length;
}

void tb_gfx_computer(TbComputer *out) {
    if (!tb_gfx.initialised) return;
    VkPhysicalDeviceDriverProperties driver = {.sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_DRIVER_PROPERTIES};
    VkPhysicalDeviceProperties2 properties = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PROPERTIES_2,
        .pNext = &driver,
    };
    vkGetPhysicalDeviceProperties2(tb_gfx.physical, &properties);
    char text[sizeof driver.driverName + sizeof driver.driverInfo + 1];
    (void)snprintf(text, sizeof text, "%s %s", driver.driverName, driver.driverInfo);
    out->card_length = keep_name(out->card, sizeof out->card, properties.properties.deviceName);
    out->driver_length = keep_name(out->driver, sizeof out->driver, text);
}

static int32_t choose_device(void) {
    VkPhysicalDevice devices[16];
    uint32_t count = 16;
    VkResult result = vkEnumeratePhysicalDevices(tb_gfx.instance, &count, devices);
    if (result != VK_SUCCESS && result != VK_INCOMPLETE) {
        return tb_gfx_fail(result, "vkEnumeratePhysicalDevices");
    }
    int best = -1;
    const bool is_given = tb_vr_is_open(); // the headset hangs on one card, whatever others there are
    const VkPhysicalDevice given = is_given ? tb_vr_physical_device() : VK_NULL_HANDLE;
    for (uint32_t i = 0; i < count; i++) {
        Candidate candidate = {0};
        if (is_given && devices[i] != given) {
            continue;
        }
        if (!is_usable(devices[i], &candidate)) {
            continue;
        }
        VkPhysicalDeviceProperties properties;
        vkGetPhysicalDeviceProperties(devices[i], &properties);
        int score = properties.deviceType == VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU     ? 2
                    : properties.deviceType == VK_PHYSICAL_DEVICE_TYPE_INTEGRATED_GPU ? 1
                                                                                      : 0;
        if (score > best) {
            best = score;
            tb_gfx.physical = devices[i];
            tb_gfx.limits = properties.limits;
            tb_gfx.is_discrete = score == 2;
            tb_gfx.queue_family = candidate.family;
            tb_gfx.swapchain_maintenance = candidate.maintenance;
            tb_gfx.present_wait = candidate.present_wait;
        }
    }
    if (best < 0) {
        tb_log("no GPU has Vulkan 1.3 and what else the renderer needs");
        return TB_ERR_GRAPHICS;
    }
    vkGetPhysicalDeviceMemoryProperties(tb_gfx.physical, &tb_gfx.memory);
    tb_gfx.clock_mask = clock_mask_of(tb_gfx.physical, tb_gfx.queue_family);
    log_device();
    VkSampleCountFlags samples =
        tb_gfx.limits.framebufferColorSampleCounts & tb_gfx.limits.framebufferDepthSampleCounts;
    tb_gfx.samples = samples & VK_SAMPLE_COUNT_4_BIT ? VK_SAMPLE_COUNT_4_BIT : VK_SAMPLE_COUNT_1_BIT;
    return TB_OK;
}

static int32_t create_device(void) {
    const char *names[5];
    uint32_t count = 0;
    // A driver on top of Metal has this, and Vulkan then wants it enabled. We use nothing that such drivers lack.
    Extensions all = extensions_of(tb_gfx.physical, NULL);
    if (has_extension(&all, PORTABILITY_SUBSET)) {
        names[count++] = PORTABILITY_SUBSET;
    }
    free(all.items);
    if (tb_gfx.window) {
        names[count++] = VK_KHR_SWAPCHAIN_EXTENSION_NAME;
    }
    if (tb_gfx.swapchain_maintenance) {
        names[count++] = VK_EXT_SWAPCHAIN_MAINTENANCE_1_EXTENSION_NAME;
    }
    if (tb_gfx.present_wait) {
        names[count++] = VK_KHR_PRESENT_ID_EXTENSION_NAME;
        names[count++] = VK_KHR_PRESENT_WAIT_EXTENSION_NAME;
    }
    VkPhysicalDevicePresentWaitFeaturesKHR wait_features = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRESENT_WAIT_FEATURES_KHR,
        .presentWait = VK_TRUE,
    };
    VkPhysicalDevicePresentIdFeaturesKHR id_features = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_PRESENT_ID_FEATURES_KHR,
        .pNext = &wait_features,
        .presentId = VK_TRUE,
    };
    void *optional = tb_gfx.present_wait ? &id_features : NULL;
    VkPhysicalDeviceSwapchainMaintenance1FeaturesEXT chain_features = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_SWAPCHAIN_MAINTENANCE_1_FEATURES_EXT,
        .pNext = optional,
        .swapchainMaintenance1 = VK_TRUE,
    };
    VkPhysicalDeviceVulkan13Features features13 = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_3_FEATURES,
        .pNext = tb_gfx.swapchain_maintenance ? &chain_features : optional,
        .synchronization2 = VK_TRUE,
        .dynamicRendering = VK_TRUE,
        .shaderDemoteToHelperInvocation = VK_TRUE, // `discard` of leaf.frag
    };
    VkPhysicalDeviceVulkan12Features features12 = {
        .sType = VK_STRUCTURE_TYPE_PHYSICAL_DEVICE_VULKAN_1_2_FEATURES,
        .pNext = &features13,
        .timelineSemaphore = VK_TRUE,
    };
    const float priority = 1.0f;
    const VkDeviceQueueCreateInfo queue = {
        .sType = VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO,
        .queueFamilyIndex = tb_gfx.queue_family,
        .queueCount = 1,
        .pQueuePriorities = &priority,
    };
    VkPhysicalDeviceFeatures can;
    vkGetPhysicalDeviceFeatures(tb_gfx.physical, &can);
    tb_gfx.packed_images = can.textureCompressionBC && can.samplerAnisotropy;
    const VkPhysicalDeviceFeatures features = {
        .samplerAnisotropy = tb_gfx.packed_images,
        .textureCompressionBC = tb_gfx.packed_images,
    };
    const VkDeviceCreateInfo info = {
        .sType = VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO,
        .pNext = &features12,
        .pEnabledFeatures = &features,
        .queueCreateInfoCount = 1,
        .pQueueCreateInfos = &queue,
        .enabledExtensionCount = count,
        .ppEnabledExtensionNames = names,
    };
    VkResult result = tb_vr_is_open() ? tb_vr_create_device(&info, &tb_gfx.device) : vkCreateDevice(tb_gfx.physical, &info, NULL, &tb_gfx.device);
    if (result != VK_SUCCESS) {
        tb_gfx.device = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateDevice");
    }
    vkGetDeviceQueue(tb_gfx.device, tb_gfx.queue_family, 0, &tb_gfx.queue);
    if (tb_gfx.present_wait) {
        tb_gfx.wait_for_present =
            (PFN_vkWaitForPresentKHR)vkGetDeviceProcAddr(tb_gfx.device, "vkWaitForPresentKHR");
        tb_gfx.present_wait = tb_gfx.wait_for_present != NULL;
    }

    const VkSemaphoreTypeCreateInfo type = {
        .sType = VK_STRUCTURE_TYPE_SEMAPHORE_TYPE_CREATE_INFO,
        .semaphoreType = VK_SEMAPHORE_TYPE_TIMELINE,
    };
    const VkSemaphoreCreateInfo semaphore = {.sType = VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO, .pNext = &type};
    result = vkCreateSemaphore(tb_gfx.device, &semaphore, NULL, &tb_gfx.timeline);
    if (result != VK_SUCCESS) {
        tb_gfx.timeline = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateSemaphore");
    }
    return TB_OK;
}

// ---- Contexts --------------------------------------------------------------------------------

static int32_t context_create(TbContext *context) {
    const VkCommandPoolCreateInfo pool = {
        .sType = VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO,
        .flags = VK_COMMAND_POOL_CREATE_TRANSIENT_BIT,
        .queueFamilyIndex = tb_gfx.queue_family,
    };
    VkResult result = vkCreateCommandPool(tb_gfx.device, &pool, NULL, &context->pool);
    if (result != VK_SUCCESS) {
        context->pool = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateCommandPool");
    }
    const VkCommandBufferAllocateInfo info = {
        .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO,
        .commandPool = context->pool,
        .level = VK_COMMAND_BUFFER_LEVEL_PRIMARY,
        .commandBufferCount = 1,
    };
    result = vkAllocateCommandBuffers(tb_gfx.device, &info, &context->cmd);
    return result == VK_SUCCESS ? TB_OK : tb_gfx_fail(result, "vkAllocateCommandBuffers");
}

// For a context that draws images.
static int32_t context_create_marks(TbContext *context) {
    if (tb_gfx.clock_mask == 0) {
        return TB_OK;
    }
    const VkQueryPoolCreateInfo info = {
        .sType = VK_STRUCTURE_TYPE_QUERY_POOL_CREATE_INFO,
        .queryType = VK_QUERY_TYPE_TIMESTAMP,
        .queryCount = TB_MARK_COUNT,
    };
    VkResult result = vkCreateQueryPool(tb_gfx.device, &info, NULL, &context->marks);
    if (result != VK_SUCCESS) {
        context->marks = VK_NULL_HANDLE;
        return tb_gfx_fail(result, "vkCreateQueryPool");
    }
    return TB_OK;
}

static void context_destroy(TbContext *context) {
    tb_gfx_buffer_destroy(&context->stream);
    tb_gfx_buffer_destroy(&context->block);
    vkDestroyQueryPool(tb_gfx.device, context->marks, NULL);
    vkDestroyCommandPool(tb_gfx.device, context->pool, NULL);
    *context = (TbContext){0};
}

int32_t tb_gfx_context_begin(TbContext *context, uint64_t timeout_ns) {
    int32_t code = tb_gfx_wait(context->serial, timeout_ns);
    if (code != TB_OK) {
        return code;
    }
    tb_gfx_context_times(context);
    VkResult result = vkResetCommandPool(tb_gfx.device, context->pool, 0);
    if (result != VK_SUCCESS) {
        return tb_gfx_fail(result, "vkResetCommandPool");
    }
    const VkCommandBufferBeginInfo info = {
        .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO,
        .flags = VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT,
    };
    result = vkBeginCommandBuffer(context->cmd, &info);
    return result == VK_SUCCESS ? TB_OK : tb_gfx_fail(result, "vkBeginCommandBuffer");
}

int32_t tb_gfx_context_submit(TbContext *context, VkSemaphore signal) {
    VkResult result = vkEndCommandBuffer(context->cmd);
    if (result != VK_SUCCESS) {
        return tb_gfx_fail(result, "vkEndCommandBuffer");
    }
    const VkCommandBufferSubmitInfo cmd = {
        .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_SUBMIT_INFO,
        .commandBuffer = context->cmd,
    };
    const VkSemaphoreSubmitInfo signals[] = {
        {
            .sType = VK_STRUCTURE_TYPE_SEMAPHORE_SUBMIT_INFO,
            .semaphore = tb_gfx.timeline,
            .value = tb_gfx.submitted + 1,
            .stageMask = VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT,
        },
        {
            .sType = VK_STRUCTURE_TYPE_SEMAPHORE_SUBMIT_INFO,
            .semaphore = signal,
            .stageMask = VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT,
        },
    };
    const VkSubmitInfo2 info = {
        .sType = VK_STRUCTURE_TYPE_SUBMIT_INFO_2,
        .commandBufferInfoCount = 1,
        .pCommandBufferInfos = &cmd,
        .signalSemaphoreInfoCount = signal ? 2 : 1,
        .pSignalSemaphoreInfos = signals,
    };
    result = vkQueueSubmit2(tb_gfx.queue, 1, &info, VK_NULL_HANDLE);
    if (result != VK_SUCCESS) {
        return tb_gfx_fail(result, "vkQueueSubmit2");
    }
    tb_gfx.submitted++;
    context->serial = tb_gfx.submitted;
    context->marked = context->marks != VK_NULL_HANDLE;
    return TB_OK;
}

void tb_gfx_context_mark(const TbContext *context, TbMark mark) {
    if (!context->marks) {
        return;
    }
    if (mark == TB_MARK_START) {
        vkCmdResetQueryPool(context->cmd, context->marks, 0, TB_MARK_COUNT);
    }
    // Also the start waits for all that came before, or it would count the end of the image before this one.
    vkCmdWriteTimestamp2(context->cmd, VK_PIPELINE_STAGE_2_ALL_COMMANDS_BIT, context->marks, mark);
}

static uint32_t ns_between(uint64_t from, uint64_t to) {
    double ns = (double)((to - from) & tb_gfx.clock_mask) * (double)tb_gfx.limits.timestampPeriod;
    return ns < (double)UINT32_MAX ? (uint32_t)ns : UINT32_MAX;
}

void tb_gfx_context_times(TbContext *context) {
    if (!context->marked) {
        return;
    }
    uint64_t at[TB_MARK_COUNT] = {0};
    VkResult result = vkGetQueryPoolResults(tb_gfx.device, context->marks, 0, TB_MARK_COUNT, sizeof at, at,
                                            sizeof at[0], VK_QUERY_RESULT_64_BIT);
    if (result == VK_NOT_READY) {
        return;
    }
    context->marked = false;
    if (result != VK_SUCCESS) {
        return;
    }
    tb_gfx.times = (TbTimes){
        .images = tb_gfx.times.images + 1,
        .image = ns_between(at[TB_MARK_START], at[TB_MARK_END]),
        .shadows = ns_between(at[TB_MARK_START], at[TB_MARK_SHADOWS]),
        .world = ns_between(at[TB_MARK_SHADOWS], at[TB_MARK_WORLD]),
        .display = ns_between(at[TB_MARK_WORLD], at[TB_MARK_END]),
    };
}

bool tb_gfx_is_complete(uint64_t serial) {
    uint64_t completed = 0;
    if (serial == 0) {
        return true;
    }
    return vkGetSemaphoreCounterValue(tb_gfx.device, tb_gfx.timeline, &completed) == VK_SUCCESS &&
           completed >= serial;
}

int32_t tb_gfx_wait(uint64_t serial, uint64_t timeout_ns) {
    if (serial == 0) {
        return TB_OK;
    }
    const VkSemaphoreWaitInfo info = {
        .sType = VK_STRUCTURE_TYPE_SEMAPHORE_WAIT_INFO,
        .semaphoreCount = 1,
        .pSemaphores = &tb_gfx.timeline,
        .pValues = &serial,
    };
    VkResult result = vkWaitSemaphores(tb_gfx.device, &info, timeout_ns);
    return result == VK_SUCCESS ? TB_OK
           : result == VK_TIMEOUT ? TB_SKIPPED
                                  : tb_gfx_fail(result, "vkWaitSemaphores");
}

void tb_gfx_image_barrier(VkCommandBuffer cmd, const TbImageBarrier *barrier) {
    const VkImageMemoryBarrier2 image = {
        .sType = VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER_2,
        .srcStageMask = barrier->before,
        .srcAccessMask = barrier->before_access,
        .dstStageMask = barrier->after,
        .dstAccessMask = barrier->after_access,
        .oldLayout = barrier->from,
        .newLayout = barrier->to,
        .srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED,
        .dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED,
        .image = barrier->image,
        .subresourceRange = {.aspectMask = barrier->aspect, .levelCount = VK_REMAINING_MIP_LEVELS,
                             .layerCount = VK_REMAINING_ARRAY_LAYERS},
    };
    const VkDependencyInfo info = {
        .sType = VK_STRUCTURE_TYPE_DEPENDENCY_INFO,
        .imageMemoryBarrierCount = 1,
        .pImageMemoryBarriers = &image,
    };
    vkCmdPipelineBarrier2(cmd, &info);
}

// ---- Init and shutdown -----------------------------------------------------------------------

int32_t tb_gfx_device_init(void) {
    int32_t code = create_instance();
    if (code == TB_OK && tb_gfx.window) {
        code = tb_gfx_surface_create();
    }
    if (code == TB_OK) {
        code = choose_device();
    }
    if (code == TB_OK) {
        code = create_device();
    }
    for (uint32_t i = 0; code == TB_OK && i < TB_FRAMES_IN_FLIGHT; i++) {
        code = context_create(&tb_gfx.frames[i]);
        if (code == TB_OK) {
            code = context_create_marks(&tb_gfx.frames[i]);
        }
    }
    for (uint32_t i = 0; code == TB_OK && i < TB_UPLOADS_IN_FLIGHT; i++) {
        code = context_create(&tb_gfx.uploads[i]);
    }
    if (code == TB_OK) {
        code = context_create(&tb_gfx.offscreen.context);
    }
    if (code == TB_OK) {
        code = context_create_marks(&tb_gfx.offscreen.context);
    }
    if (code == TB_OK && tb_vr_is_open()) {
        code = tb_vr_session_create();
    }
    return code;
}

void tb_gfx_device_shutdown(bool is_free) {
    if (tb_gfx.device) {
        for (uint32_t i = 0; i < TB_FRAMES_IN_FLIGHT; i++) {
            context_destroy(&tb_gfx.frames[i]);
        }
        for (uint32_t i = 0; i < TB_UPLOADS_IN_FLIGHT; i++) {
            context_destroy(&tb_gfx.uploads[i]);
        }
        context_destroy(&tb_gfx.offscreen.context);
        tb_gfx_memory_shutdown();
        vkDestroySemaphore(tb_gfx.device, tb_gfx.timeline, NULL);
        if (is_free) {
            vkDestroyDevice(tb_gfx.device, NULL);
        }
    }
    if (!tb_gfx.instance) {
        return;
    }
    if (tb_gfx.surface) {
        SDL_Vulkan_DestroySurface(tb_gfx.instance, tb_gfx.surface, NULL);
    }
    if (tb_gfx.messenger) {
        PFN_vkDestroyDebugUtilsMessengerEXT destroy = (PFN_vkDestroyDebugUtilsMessengerEXT)vkGetInstanceProcAddr(
            tb_gfx.instance, "vkDestroyDebugUtilsMessengerEXT");
        if (destroy) {
            destroy(tb_gfx.instance, tb_gfx.messenger, NULL);
        }
    }
    if (is_free) {
        vkDestroyInstance(tb_gfx.instance, NULL);
    }
}
