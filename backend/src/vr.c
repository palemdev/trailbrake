// The way to a headset, through OpenXR. Nothing outside of this file knows it.
//
// Khronos's loader finds the headset's software. It is loaded at run time and only for TB_INIT_VR, so the game also starts
// without it. Two calls of OpenXR may never return, so each has a thread of its own: xrCreateInstance at the start, and
// xrWaitFrame. If one hangs, its thread is left alone, with all that it may still use. All other calls are the owner's, whose
// thread has the graphics queue.
//
// Every frame that was begun is ended, with nothing in it if nobody drew. A failure of the headset is never an error of the
// game: it goes on in the window, and `tb_vr_state` says why.
//
// OpenXR's x is right, y up and z back. Ours is x forward, y left and z up, from where the head was when the view was centred.
#define _POSIX_C_SOURCE 200809L // clock_gettime
#include "gfx_internal.h"
#include <math.h>
#include <stdlib.h>
#include <string.h>

TbVrLimits tb_vr_limits = {.answer_ms = 10000, .lost_ms = 10000};

#if !defined(__APPLE__) && __has_include(<openxr/openxr.h>)

#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <unknwn.h>
#define XR_USE_PLATFORM_WIN32
#define TIME_EXTENSION XR_KHR_WIN32_CONVERT_PERFORMANCE_COUNTER_TIME_EXTENSION_NAME
#else
#include <time.h>
#define XR_USE_TIMESPEC
#define TIME_EXTENSION XR_KHR_CONVERT_TIMESPEC_TIME_EXTENSION_NAME
#endif
#define XR_USE_GRAPHICS_API_VULKAN
#define XR_NO_PROTOTYPES
#include <openxr/openxr.h>
#include <openxr/openxr_platform.h>

#define WAIT_MS 100u          // for the headset to want an image, and for an image to draw into
#define STALE_MS 1000u        // after so long without one, the headset counts as unseen
#define SHUTDOWN_MS 1000u     // for a call under way to come back
#define MOST_EVENTS 64u       // read at once
#define MOST_FAILURES 100u    // in a row, before the headset counts as lost
#define MOST_LOGGED 20u

#define FUNCTIONS(X)                                                                                                          \
    X(DestroyInstance) X(GetInstanceProperties) X(GetSystem) X(GetSystemProperties) X(PollEvent) X(ResultToString)            \
    X(EnumerateViewConfigurationViews) X(EnumerateEnvironmentBlendModes) X(CreateSession) X(DestroySession) X(BeginSession)   \
    X(EndSession) X(CreateReferenceSpace) X(EnumerateSwapchainFormats) X(CreateSwapchain) X(DestroySwapchain)                 \
    X(EnumerateSwapchainImages) X(AcquireSwapchainImage) X(WaitSwapchainImage) X(ReleaseSwapchainImage) X(WaitFrame)          \
    X(BeginFrame) X(EndFrame) X(LocateViews) X(GetVulkanGraphicsRequirements2KHR) X(CreateVulkanInstanceKHR)                  \
    X(GetVulkanGraphicsDevice2KHR) X(CreateVulkanDeviceKHR)

typedef struct Functions {
#define X(name) PFN_xr##name name;
    FUNCTIONS(X)
#undef X
#ifdef _WIN32
    PFN_xrConvertTimeToWin32PerformanceCounterKHR ToClock;
#else
    PFN_xrConvertTimeToTimespecTimeKHR ToClock;
#endif
} Functions;

static Functions xr;

// One of OpenXR's swapchains.
typedef struct Images {
    XrSwapchain handle; // null: there is none
    VkExtent2D extent;
    uint32_t count;
    VkImage images[TB_MAX_VR_IMAGES];
    VkImageView views[TB_MAX_VR_IMAGES];
    VkDescriptorSet sets[TB_MAX_VR_IMAGES]; // to read them; null for the right eye's
    uint32_t image;
    bool holding; // `image` is acquired, and not released yet
    bool is_free; // the headset no longer reads it
} Images;

typedef struct Vr {
    uint32_t why;       // TB_VR_WHY_*
    XrInstance instance; // null: there is no way to a headset
    XrSystemId system;
    XrEnvironmentBlendMode blend;
    bool has_presence;
    VkExtent2D wished; // for each eye
    VkExtent2D most;

    XrSession session; // null: no session, or none any more
    XrSpace space;
    XrSessionState state;
    bool running; // between xrBeginSession and xrEndSession
    bool stopping;
    bool worn;
    bool lost, ended;
    uint32_t failures; // in a row
    uint32_t logged;

    bool has_frame; // begun, and not ended yet
    XrFrameState frame;
    uint64_t asked_at; // when the wait under way began
    uint64_t waited_at;
    TbVrState counts;
    XrTime last_seen; // the time of the frame before; 0: there was none that counts

    bool is_known;
    XrView views[TB_EYES]; // as OpenXR gave them, for the frame that is being drawn
    bool wants_centre;
    XrVector3f origin; // of the centred seat, in OpenXR's space
    float yaw;         // and its direction, around y

    Images eyes[TB_EYES];
    Images pane;
    TbAttachments eye_attachments, pane_attachments;
} Vr;

static Vr vr;

static const XrPosef NOWHERE = {.orientation = {0, 0, 0, 1}};

static void log_failure(XrResult result, const char *what) {
    if (vr.logged >= MOST_LOGGED) {
        return;
    }
    vr.logged++;
    char name[XR_MAX_RESULT_STRING_SIZE] = "";
    if (vr.instance && !vr.lost && xr.ResultToString(vr.instance, result, name) == XR_SUCCESS) {
        tb_log("headset: %s: %s", what, name);
    } else {
        tb_log("headset: %s: error %d", what, (int)result);
    }
}

// ---- The thread that waits -------------------------------------------------------------------

typedef enum Step { RESTS, WAITS, BACK } Step;

static struct {
    SDL_Thread *thread; // null: there is none
    SDL_Mutex *lock;
    SDL_Condition *changed;
    // Under the lock.
    Step step;
    bool quits;
    XrSession session;
    PFN_xrWaitFrame wait;
    XrResult result;
    XrFrameState frame;
} waiter;

static int SDLCALL wait_for_frames(void *unused) {
    (void)unused;
    SDL_LockMutex(waiter.lock);
    for (;;) {
        while (waiter.step != WAITS && !waiter.quits) {
            SDL_WaitCondition(waiter.changed, waiter.lock);
        }
        if (waiter.step != WAITS) {
            break;
        }
        const XrSession session = waiter.session;
        const PFN_xrWaitFrame wait = waiter.wait;
        SDL_UnlockMutex(waiter.lock);
        XrFrameState frame = {.type = XR_TYPE_FRAME_STATE};
        const XrFrameWaitInfo info = {.type = XR_TYPE_FRAME_WAIT_INFO};
        const XrResult result = wait(session, &info, &frame);
        SDL_LockMutex(waiter.lock);
        waiter.frame = frame;
        waiter.result = result;
        waiter.step = BACK;
        SDL_BroadcastCondition(waiter.changed);
    }
    SDL_UnlockMutex(waiter.lock);
    return 0;
}

static bool waiter_start(void) {
    waiter.lock = SDL_CreateMutex();
    waiter.changed = SDL_CreateCondition();
    waiter.step = RESTS;
    waiter.quits = false;
    waiter.thread = waiter.lock && waiter.changed ? SDL_CreateThread(wait_for_frames, "headset", NULL) : NULL;
    if (!waiter.thread) {
        tb_log("headset: no thread: %s", SDL_GetError());
        SDL_DestroyCondition(waiter.changed);
        SDL_DestroyMutex(waiter.lock);
        waiter.changed = NULL;
        waiter.lock = NULL;
    }
    return waiter.thread != NULL;
}

static Step waiter_step(void) {
    if (!waiter.thread) {
        return RESTS;
    }
    SDL_LockMutex(waiter.lock);
    const Step step = waiter.step;
    SDL_UnlockMutex(waiter.lock);
    return step;
}

static void waiter_ask(void) {
    SDL_LockMutex(waiter.lock);
    waiter.session = vr.session;
    waiter.wait = xr.WaitFrame;
    waiter.step = WAITS;
    SDL_BroadcastCondition(waiter.changed);
    SDL_UnlockMutex(waiter.lock);
    vr.asked_at = SDL_GetTicksNS();
}

// Takes the answer to `waiter_ask`. False if there is none in time.
static bool waiter_take(uint32_t ms, XrResult *result, XrFrameState *frame) {
    const uint64_t until = SDL_GetTicksNS() + ms * TB_MS;
    SDL_LockMutex(waiter.lock);
    while (waiter.step == WAITS) {
        const uint64_t now = SDL_GetTicksNS();
        if (now >= until) {
            break;
        }
        SDL_WaitConditionTimeout(waiter.changed, waiter.lock, (Sint32)((until - now) / TB_MS + 1));
    }
    const bool is_back = waiter.step == BACK;
    if (is_back) {
        *result = waiter.result;
        *frame = waiter.frame;
        waiter.step = RESTS;
    }
    SDL_UnlockMutex(waiter.lock);
    return is_back;
}

// False if it hangs. Then nothing that it uses may be freed.
static bool waiter_stop(void) {
    if (!waiter.thread) {
        return true;
    }
    XrResult result;
    XrFrameState frame;
    if (waiter_step() == WAITS && !waiter_take(SHUTDOWN_MS, &result, &frame)) {
        SDL_DetachThread(waiter.thread);
        waiter.thread = NULL;
        return false;
    }
    SDL_LockMutex(waiter.lock);
    waiter.step = RESTS;
    waiter.quits = true;
    SDL_BroadcastCondition(waiter.changed);
    SDL_UnlockMutex(waiter.lock);
    SDL_WaitThread(waiter.thread, NULL);
    SDL_DestroyCondition(waiter.changed);
    SDL_DestroyMutex(waiter.lock);
    waiter.thread = NULL;
    waiter.changed = NULL;
    waiter.lock = NULL;
    return true;
}

// ---- Losing it -------------------------------------------------------------------------------

// Frees what is ours of the images. The headset's own go with the session.
static void images_forget(Images *images) {
    for (uint32_t i = 0; i < images->count; i++) {
        vkDestroyImageView(tb_gfx.device, images->views[i], NULL);
        if (images->sets[i]) {
            (void)vkFreeDescriptorSets(tb_gfx.device, tb_gfx.world_pool, 1, &images->sets[i]);
        }
    }
    *images = (Images){0};
}

static void all_images_forget(void) {
    for (uint32_t i = 0; i < TB_EYES; i++) {
        images_forget(&vr.eyes[i]);
    }
    images_forget(&vr.pane);
    tb_gfx_attachments_destroy(&vr.eye_attachments);
    tb_gfx_attachments_destroy(&vr.pane_attachments);
}

// From here on, nothing of OpenXR is called any more. The graphics device stays, although the headset's software made it.
static void lose(void) {
    if (vr.lost) {
        return;
    }
    tb_log("headset: lost after %llu frames", (unsigned long long)vr.counts.frames);
    vr.lost = true;
    vr.why = TB_VR_WHY_LOST;
    vr.running = false;
    vr.stopping = false;
    vr.has_frame = false;
    if (tb_gfx_wait(tb_gfx.submitted, TB_FRAME_TIMEOUT) == TB_OK) {
        all_images_forget();
    } // else the GPU may still use them, so they stay until the end
}

// After a failed call. Always TB_SKIPPED, since the game goes on.
static int32_t failed(XrResult result, const char *what) {
    log_failure(result, what);
    vr.failures++;
    if (result == XR_ERROR_SESSION_LOST || result == XR_ERROR_INSTANCE_LOST || vr.failures >= MOST_FAILURES) {
        lose();
    }
    return TB_SKIPPED;
}

// ---- Finding a headset -----------------------------------------------------------------------

// What the first thread finds out. It belongs to that thread for good if the answer comes too late.
typedef struct Search {
    SDL_Semaphore *done;
    Functions xr;
    XrInstance instance;
    bool has_presence;
    uint32_t why;
} Search;

static SDL_SharedObject *loader_open(void) {
    char path[4096];
    const char *folder = SDL_GetBasePath();
#ifdef _WIN32
    // Only by its full path, or Windows would also look in folders that anybody may write to.
    if (!folder || SDL_snprintf(path, sizeof path, "%sopenxr_loader.dll", folder) >= (int)sizeof path) {
        return NULL;
    }
    return SDL_LoadObject(path);
#else
    SDL_SharedObject *loader = SDL_LoadObject("libopenxr_loader.so.1");
    if (!loader && folder && SDL_snprintf(path, sizeof path, "%slib/libopenxr_loader.so.1", folder) < (int)sizeof path) {
        loader = SDL_LoadObject(path);
    }
    return loader;
#endif
}

static uint32_t instance_create(Search *search) {
    SDL_SharedObject *loader = loader_open();
    // It stays loaded, since a thread of it may live on.
    const PFN_xrGetInstanceProcAddr get =
        loader ? (PFN_xrGetInstanceProcAddr)SDL_LoadFunction(loader, "xrGetInstanceProcAddr") : NULL;
    if (!get) {
        tb_log("headset: no OpenXR loader: %s", SDL_GetError());
        return TB_VR_WHY_NO_LOADER;
    }
    PFN_xrEnumerateInstanceExtensionProperties enumerate = NULL;
    PFN_xrCreateInstance create = NULL;
    if (get(XR_NULL_HANDLE, "xrEnumerateInstanceExtensionProperties", (PFN_xrVoidFunction *)&enumerate) != XR_SUCCESS ||
        get(XR_NULL_HANDLE, "xrCreateInstance", (PFN_xrVoidFunction *)&create) != XR_SUCCESS || !enumerate || !create) {
        return TB_VR_WHY_NO_LOADER;
    }
    uint32_t count = 0;
    XrResult result = enumerate(NULL, 0, &count, NULL);
    if (XR_FAILED(result)) {
        tb_log("headset: no software for one: error %d", (int)result);
        return TB_VR_WHY_NO_SOFTWARE;
    }
    XrExtensionProperties *all = calloc(count > 0 ? count : 1, sizeof *all);
    if (!all) {
        return TB_VR_WHY_NO_SOFTWARE;
    }
    for (uint32_t i = 0; i < count; i++) {
        all[i].type = XR_TYPE_EXTENSION_PROPERTIES;
    }
    const uint32_t room = count;
    result = enumerate(NULL, room, &count, all);
    bool has_vulkan = false, has_time = false;
    for (uint32_t i = 0; XR_SUCCEEDED(result) && i < count && i < room; i++) {
        has_vulkan = has_vulkan || strcmp(all[i].extensionName, XR_KHR_VULKAN_ENABLE2_EXTENSION_NAME) == 0;
        has_time = has_time || strcmp(all[i].extensionName, TIME_EXTENSION) == 0;
        search->has_presence = search->has_presence || strcmp(all[i].extensionName, XR_EXT_USER_PRESENCE_EXTENSION_NAME) == 0;
    }
    free(all);
    if (!has_vulkan || !has_time) {
        tb_log("headset: its software lacks %s", has_vulkan ? TIME_EXTENSION : XR_KHR_VULKAN_ENABLE2_EXTENSION_NAME);
        return TB_VR_WHY_LACKS;
    }
    const char *names[] = {XR_KHR_VULKAN_ENABLE2_EXTENSION_NAME, TIME_EXTENSION, XR_EXT_USER_PRESENCE_EXTENSION_NAME};
    XrInstanceCreateInfo info = {
        .type = XR_TYPE_INSTANCE_CREATE_INFO,
        .applicationInfo = {.applicationName = "Trailbrake", .applicationVersion = 1, .engineName = "Trailbrake",
                            .engineVersion = 1, .apiVersion = XR_API_VERSION_1_0},
        .enabledExtensionCount = search->has_presence ? 3 : 2,
        .enabledExtensionNames = names,
    };
    result = create(&info, &search->instance); // may wait for ever
    if (XR_FAILED(result)) {
        search->instance = XR_NULL_HANDLE;
        tb_log("headset: xrCreateInstance: error %d", (int)result);
        return TB_VR_WHY_NO_SOFTWARE;
    }
    bool complete = true;
#define FIND(field, name)                                                                                                     \
    complete = complete && get(search->instance, name, (PFN_xrVoidFunction *)&search->xr.field) == XR_SUCCESS && search->xr.field;
#define X(name) FIND(name, "xr" #name)
    FUNCTIONS(X)
#undef X
#ifdef _WIN32
    FIND(ToClock, "xrConvertTimeToWin32PerformanceCounterKHR")
#else
    FIND(ToClock, "xrConvertTimeToTimespecTimeKHR")
#endif
    return complete ? TB_VR_WHY_NOT : TB_VR_WHY_LACKS;
}

static int SDLCALL search_run(void *data) {
    Search *search = data;
    search->why = instance_create(search);
    SDL_SignalSemaphore(search->done);
    return 0;
}

static uint32_t search_for_software(void) {
    static Search *search; // not on the stack, so that one that is left alone doesn't look like a leak
    search = calloc(1, sizeof *search);
    if (search) {
        search->done = SDL_CreateSemaphore(0);
    }
    SDL_Thread *thread = search && search->done ? SDL_CreateThread(search_run, "headset search", search) : NULL;
    if (!thread) {
        tb_log("headset: no thread: %s", SDL_GetError());
        if (search) {
            SDL_DestroySemaphore(search->done);
        }
        free(search);
        return TB_VR_WHY_NO_SOFTWARE;
    }
    if (!SDL_WaitSemaphoreTimeout(search->done, (Sint32)tb_vr_limits.answer_ms)) {
        tb_log("headset: its software doesn't answer, so the game goes on without it");
        SDL_DetachThread(thread); // with all of `search`
        return TB_VR_WHY_NO_ANSWER;
    }
    SDL_WaitThread(thread, NULL);
    const uint32_t why = search->why;
    xr = search->xr;
    vr.instance = search->instance;
    vr.has_presence = search->has_presence;
    SDL_DestroySemaphore(search->done);
    free(search);
    return why;
}

static uint32_t system_find(void) {
    XrInstanceProperties software = {.type = XR_TYPE_INSTANCE_PROPERTIES};
    if (xr.GetInstanceProperties(vr.instance, &software) == XR_SUCCESS) {
        tb_log("headset: the software is %s %u.%u.%u", software.runtimeName, (unsigned)XR_VERSION_MAJOR(software.runtimeVersion),
               (unsigned)XR_VERSION_MINOR(software.runtimeVersion), (unsigned)XR_VERSION_PATCH(software.runtimeVersion));
    }
    const XrSystemGetInfo wanted = {.type = XR_TYPE_SYSTEM_GET_INFO, .formFactor = XR_FORM_FACTOR_HEAD_MOUNTED_DISPLAY};
    XrResult result = xr.GetSystem(vr.instance, &wanted, &vr.system);
    if (XR_FAILED(result)) {
        log_failure(result, "xrGetSystem");
        return TB_VR_WHY_NO_HEADSET;
    }
    XrSystemUserPresencePropertiesEXT presence = {.type = XR_TYPE_SYSTEM_USER_PRESENCE_PROPERTIES_EXT};
    XrSystemProperties system = {.type = XR_TYPE_SYSTEM_PROPERTIES, .next = vr.has_presence ? &presence : NULL};
    result = xr.GetSystemProperties(vr.instance, vr.system, &system);
    if (XR_FAILED(result)) {
        log_failure(result, "xrGetSystemProperties");
        return TB_VR_WHY_NO_HEADSET;
    }
    vr.has_presence = vr.has_presence && presence.supportsUserPresence;
    XrViewConfigurationView views[TB_EYES] = {{.type = XR_TYPE_VIEW_CONFIGURATION_VIEW}, {.type = XR_TYPE_VIEW_CONFIGURATION_VIEW}};
    uint32_t count = 0;
    result = xr.EnumerateViewConfigurationViews(vr.instance, vr.system, XR_VIEW_CONFIGURATION_TYPE_PRIMARY_STEREO, TB_EYES, &count, views);
    if (XR_FAILED(result) || count != TB_EYES) {
        log_failure(result, "xrEnumerateViewConfigurationViews");
        return TB_VR_WHY_LACKS;
    }
    // One size for both, so that they can share what they are drawn with.
    for (uint32_t i = 0; i < TB_EYES; i++) {
        const XrViewConfigurationView *view = &views[i];
        vr.wished.width = SDL_max(vr.wished.width, view->recommendedImageRectWidth);
        vr.wished.height = SDL_max(vr.wished.height, view->recommendedImageRectHeight);
        vr.most.width = i == 0 ? view->maxImageRectWidth : SDL_min(vr.most.width, view->maxImageRectWidth);
        vr.most.height = i == 0 ? view->maxImageRectHeight : SDL_min(vr.most.height, view->maxImageRectHeight);
    }
    vr.wished.width = SDL_min(vr.wished.width, vr.most.width);
    vr.wished.height = SDL_min(vr.wished.height, vr.most.height);
    XrEnvironmentBlendMode modes[8];
    result = xr.EnumerateEnvironmentBlendModes(vr.instance, vr.system, XR_VIEW_CONFIGURATION_TYPE_PRIMARY_STEREO, 8, &count, modes);
    if (XR_FAILED(result) || count == 0 || vr.wished.width == 0 || vr.wished.height == 0) {
        log_failure(result, "xrEnumerateEnvironmentBlendModes");
        return TB_VR_WHY_LACKS;
    }
    vr.blend = modes[0];
    for (uint32_t i = 0; i < count; i++) {
        vr.blend = modes[i] == XR_ENVIRONMENT_BLEND_MODE_OPAQUE ? modes[i] : vr.blend;
    }
    tb_log("headset: %s, %ux%u for each eye, %ux%u at most, %s whether it is worn", system.systemName, vr.wished.width,
           vr.wished.height, vr.most.width, vr.most.height, vr.has_presence ? "says" : "doesn't say");
    return TB_VR_WHY_NOT;
}

static void instance_close(void) {
    if (vr.instance) {
        (void)xr.DestroyInstance(vr.instance);
    }
    vr.instance = XR_NULL_HANDLE;
}

bool tb_vr_open(void) {
    vr = (Vr){0};
    vr.why = search_for_software();
    if (vr.why == TB_VR_WHY_NOT) {
        vr.why = system_find();
    }
    if (vr.why != TB_VR_WHY_NOT) {
        instance_close();
    }
    return vr.why == TB_VR_WHY_NOT;
}

void tb_vr_refuse(uint32_t why) {
    vr.why = why;
}

bool tb_vr_is_open(void) {
    return vr.instance && !vr.lost;
}

// ---- Vulkan ----------------------------------------------------------------------------------

VkResult tb_vr_create_instance(const VkInstanceCreateInfo *info, VkInstance *out) {
    XrGraphicsRequirementsVulkan2KHR needs = {.type = XR_TYPE_GRAPHICS_REQUIREMENTS_VULKAN2_KHR};
    XrResult result = xr.GetVulkanGraphicsRequirements2KHR(vr.instance, vr.system, &needs);
    if (XR_FAILED(result)) {
        log_failure(result, "xrGetVulkanGraphicsRequirements2KHR");
        return VK_ERROR_INITIALIZATION_FAILED;
    }
    if (needs.minApiVersionSupported > XR_MAKE_VERSION(1, 3, 0xffffffff)) {
        tb_log("headset: its software wants a newer Vulkan");
        return VK_ERROR_INCOMPATIBLE_DRIVER;
    }
    const XrVulkanInstanceCreateInfoKHR create = {
        .type = XR_TYPE_VULKAN_INSTANCE_CREATE_INFO_KHR,
        .systemId = vr.system,
        .pfnGetInstanceProcAddr = vkGetInstanceProcAddr,
        .vulkanCreateInfo = info,
    };
    VkResult made = VK_ERROR_INITIALIZATION_FAILED;
    result = xr.CreateVulkanInstanceKHR(vr.instance, &create, out, &made);
    if (XR_FAILED(result)) {
        log_failure(result, "xrCreateVulkanInstanceKHR");
        return made != VK_SUCCESS ? made : VK_ERROR_INITIALIZATION_FAILED;
    }
    return made;
}

VkPhysicalDevice tb_vr_physical_device(void) {
    const XrVulkanGraphicsDeviceGetInfoKHR info = {
        .type = XR_TYPE_VULKAN_GRAPHICS_DEVICE_GET_INFO_KHR,
        .systemId = vr.system,
        .vulkanInstance = tb_gfx.instance,
    };
    VkPhysicalDevice device = VK_NULL_HANDLE;
    const XrResult result = xr.GetVulkanGraphicsDevice2KHR(vr.instance, &info, &device);
    if (XR_FAILED(result)) {
        log_failure(result, "xrGetVulkanGraphicsDevice2KHR");
        return VK_NULL_HANDLE;
    }
    return device;
}

VkResult tb_vr_create_device(const VkDeviceCreateInfo *info, VkDevice *out) {
    const XrVulkanDeviceCreateInfoKHR create = {
        .type = XR_TYPE_VULKAN_DEVICE_CREATE_INFO_KHR,
        .systemId = vr.system,
        .pfnGetInstanceProcAddr = vkGetInstanceProcAddr,
        .vulkanPhysicalDevice = tb_gfx.physical,
        .vulkanCreateInfo = info,
    };
    VkResult made = VK_ERROR_INITIALIZATION_FAILED;
    const XrResult result = xr.CreateVulkanDeviceKHR(vr.instance, &create, out, &made);
    if (XR_FAILED(result)) {
        log_failure(result, "xrCreateVulkanDeviceKHR");
        return made != VK_SUCCESS ? made : VK_ERROR_INITIALIZATION_FAILED;
    }
    return made;
}

// ---- Session ---------------------------------------------------------------------------------

int32_t tb_vr_session_create(void) {
    const XrGraphicsBindingVulkan2KHR binding = {
        .type = XR_TYPE_GRAPHICS_BINDING_VULKAN2_KHR,
        .instance = tb_gfx.instance,
        .physicalDevice = tb_gfx.physical,
        .device = tb_gfx.device,
        .queueFamilyIndex = tb_gfx.queue_family,
    };
    const XrSessionCreateInfo info = {.type = XR_TYPE_SESSION_CREATE_INFO, .next = &binding, .systemId = vr.system};
    XrResult result = xr.CreateSession(vr.instance, &info, &vr.session);
    if (XR_FAILED(result)) {
        vr.session = XR_NULL_HANDLE;
        log_failure(result, "xrCreateSession");
        return TB_ERR_GRAPHICS;
    }
    // Made for sitting: its middle is where the head is, and its floor is level.
    const XrReferenceSpaceCreateInfo space = {
        .type = XR_TYPE_REFERENCE_SPACE_CREATE_INFO,
        .referenceSpaceType = XR_REFERENCE_SPACE_TYPE_LOCAL,
        .poseInReferenceSpace = NOWHERE,
    };
    result = xr.CreateReferenceSpace(vr.session, &space, &vr.space);
    if (XR_FAILED(result)) {
        vr.space = XR_NULL_HANDLE;
        log_failure(result, "xrCreateReferenceSpace");
        return TB_ERR_GRAPHICS;
    }
    return waiter_start() ? TB_OK : TB_ERR_GRAPHICS;
}

bool tb_vr_has_format(VkFormat format) {
    int64_t formats[128];
    uint32_t count = 0;
    const XrResult result = xr.EnumerateSwapchainFormats(vr.session, 128, &count, formats);
    if (XR_FAILED(result)) {
        log_failure(result, "xrEnumerateSwapchainFormats");
        return false;
    }
    for (uint32_t i = 0; i < count; i++) {
        if (formats[i] == (int64_t)format) {
            return true;
        }
    }
    return false;
}

// ---- Images ----------------------------------------------------------------------------------

// Only while neither the GPU nor the headset uses them.
static void images_destroy(Images *images) {
    const XrSwapchain handle = images->handle;
    images_forget(images);
    if (handle) {
        (void)xr.DestroySwapchain(handle);
    }
}

// A failure leaves it zeroed. TB_ERR_GRAPHICS also if there is no memory.
static int32_t images_create(VkExtent2D extent, bool is_read, Images *out) {
    *out = (Images){.extent = extent};
    const XrSwapchainCreateInfo info = {
        .type = XR_TYPE_SWAPCHAIN_CREATE_INFO,
        .usageFlags = XR_SWAPCHAIN_USAGE_COLOR_ATTACHMENT_BIT | XR_SWAPCHAIN_USAGE_SAMPLED_BIT,
        .format = tb_gfx.format,
        .sampleCount = 1,
        .width = extent.width,
        .height = extent.height,
        .faceCount = 1,
        .arraySize = 1,
        .mipCount = 1,
    };
    XrResult result = xr.CreateSwapchain(vr.session, &info, &out->handle);
    if (XR_FAILED(result)) {
        *out = (Images){0};
        log_failure(result, "xrCreateSwapchain");
        return TB_ERR_GRAPHICS;
    }
    XrSwapchainImageVulkan2KHR images[TB_MAX_VR_IMAGES];
    for (uint32_t i = 0; i < TB_MAX_VR_IMAGES; i++) {
        images[i] = (XrSwapchainImageVulkan2KHR){.type = XR_TYPE_SWAPCHAIN_IMAGE_VULKAN2_KHR};
    }
    uint32_t count = 0;
    result = xr.EnumerateSwapchainImages(out->handle, TB_MAX_VR_IMAGES, &count, (XrSwapchainImageBaseHeader *)images);
    int32_t code = TB_OK;
    if (XR_FAILED(result)) {
        log_failure(result, "xrEnumerateSwapchainImages");
        code = TB_ERR_GRAPHICS;
    }
    for (uint32_t i = 0; code == TB_OK && i < count; i++) {
        out->count = i + 1;
        out->images[i] = images[i].image;
        const VkImageViewCreateInfo view = {
            .sType = VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO,
            .image = images[i].image,
            .viewType = VK_IMAGE_VIEW_TYPE_2D,
            .format = tb_gfx.format,
            .subresourceRange = {.aspectMask = VK_IMAGE_ASPECT_COLOR_BIT, .levelCount = 1, .layerCount = 1},
        };
        const VkResult made = vkCreateImageView(tb_gfx.device, &view, NULL, &out->views[i]);
        if (made != VK_SUCCESS) {
            out->views[i] = VK_NULL_HANDLE;
            code = tb_gfx_fail(made, "vkCreateImageView");
        } else if (is_read) {
            code = tb_gfx_image_set_create(out->views[i], &out->sets[i]);
        }
    }
    if (code != TB_OK) {
        images_destroy(out);
    }
    return code;
}

static bool same_extent(VkExtent2D a, VkExtent2D b) {
    return a.width == b.width && a.height == b.height;
}

static int32_t eyes_create(VkExtent2D extent) {
    int32_t code = tb_gfx_attachments_create(extent, tb_gfx_level_memory(), &vr.eye_attachments);
    for (uint32_t i = 0; code == TB_OK && i < TB_EYES; i++) {
        code = images_create(extent, i == 0, &vr.eyes[i]);
    }
    if (code != TB_OK) {
        tb_gfx_attachments_destroy(&vr.eye_attachments);
        for (uint32_t i = 0; i < TB_EYES; i++) {
            images_destroy(&vr.eyes[i]);
        }
    }
    return code;
}

int32_t tb_vr_images_create(void) {
    // Without memory, first a smaller size, then a lower quality.
    static const uint32_t SHARES[] = {100, 85, 70};
    int32_t code = TB_ERR_GRAPHICS;
    for (;;) {
        for (uint32_t i = 0; i < 3 && code == TB_ERR_GRAPHICS; i++) {
            code = eyes_create((VkExtent2D){vr.wished.width * SHARES[i] / 100, vr.wished.height * SHARES[i] / 100});
        }
        if (code != TB_ERR_GRAPHICS || tb_gfx.used.quality <= TB_QUALITY_LOW) {
            break;
        }
        const int32_t lowered = tb_gfx_settings_lower();
        if (lowered != TB_OK) {
            return lowered;
        }
    }
    if (code == TB_OK) {
        tb_log("headset: the eyes are %ux%u", vr.eyes[0].extent.width, vr.eyes[0].extent.height);
    }
    return code;
}

// After a change of the settings, or of the pane's size.
static int32_t images_fit(VkExtent2D pane) {
    const bool new_pane = !vr.pane.handle || !same_extent(vr.pane.extent, pane);
    const bool new_eyes = !same_extent(vr.eye_attachments.extent, tb_gfx_world_extent(vr.eyes[0].extent));
    const bool new_glass = !same_extent(vr.pane_attachments.extent, tb_gfx_world_extent(pane));
    if (!new_pane && !new_eyes && !new_glass) {
        return TB_OK;
    }
    int32_t code = tb_gfx_wait(tb_gfx.submitted, TB_FRAME_TIMEOUT);
    if (code == TB_OK && new_pane) {
        images_destroy(&vr.pane);
        code = images_create(pane, true, &vr.pane);
        if (code == TB_ERR_GRAPHICS) {
            lose();
            return TB_SKIPPED;
        }
    }
    if (code == TB_OK && new_eyes) {
        tb_gfx_attachments_destroy(&vr.eye_attachments);
        code = tb_gfx_attachments_create(vr.eyes[0].extent, tb_gfx_level_memory(), &vr.eye_attachments);
    }
    if (code == TB_OK && new_glass) {
        tb_gfx_attachments_destroy(&vr.pane_attachments);
        code = tb_gfx_attachments_create(pane, tb_gfx_level_memory(), &vr.pane_attachments);
    }
    if (code == TB_ERR_GRAPHICS) { // for want of memory. The next frame tries again, with less.
        if (tb_gfx.used.quality <= TB_QUALITY_LOW) {
            lose();
            return TB_SKIPPED;
        }
        code = tb_gfx_settings_lower();
        return code == TB_OK ? TB_SKIPPED : code;
    }
    return code;
}

static int32_t image_hold(Images *images, uint64_t until) {
    if (!images->holding) {
        const XrSwapchainImageAcquireInfo info = {.type = XR_TYPE_SWAPCHAIN_IMAGE_ACQUIRE_INFO};
        const XrResult result = xr.AcquireSwapchainImage(images->handle, &info, &images->image);
        if (XR_FAILED(result) || images->image >= images->count) {
            return failed(result, "xrAcquireSwapchainImage");
        }
        images->holding = true;
        images->is_free = false;
    }
    if (!images->is_free) {
        const uint64_t now = SDL_GetTicksNS();
        const XrSwapchainImageWaitInfo info = {
            .type = XR_TYPE_SWAPCHAIN_IMAGE_WAIT_INFO,
            .timeout = now < until ? (XrDuration)(until - now) : 0,
        };
        const XrResult result = xr.WaitSwapchainImage(images->handle, &info);
        if (result == XR_TIMEOUT_EXPIRED) {
            return TB_SKIPPED; // It stays ours for the next frame.
        }
        if (XR_FAILED(result)) {
            return failed(result, "xrWaitSwapchainImage");
        }
        images->is_free = true;
    }
    return TB_OK;
}

static bool image_release(Images *images) {
    const XrSwapchainImageReleaseInfo info = {.type = XR_TYPE_SWAPCHAIN_IMAGE_RELEASE_INFO};
    const XrResult result = xr.ReleaseSwapchainImage(images->handle, &info);
    if (XR_FAILED(result)) {
        (void)failed(result, "xrReleaseSwapchainImage");
        return false;
    }
    images->holding = false;
    return true;
}

// ---- Turning ---------------------------------------------------------------------------------

typedef XrQuaternionf Turn;

static Turn turn_after(Turn a, Turn b) { // first b, then a
    return (Turn){
        a.w * b.x + a.x * b.w + a.y * b.z - a.z * b.y,
        a.w * b.y - a.x * b.z + a.y * b.w + a.z * b.x,
        a.w * b.z + a.x * b.y - a.y * b.x + a.z * b.w,
        a.w * b.w - a.x * b.x - a.y * b.y - a.z * b.z,
    };
}

static XrVector3f turned(Turn by, XrVector3f v) {
    const Turn back = {-by.x, -by.y, -by.z, by.w};
    const Turn out = turn_after(turn_after(by, (Turn){v.x, v.y, v.z, 0}), back);
    return (XrVector3f){out.x, out.y, out.z};
}

static Turn around_y(float angle) {
    return (Turn){0, sinf(angle / 2), 0, cosf(angle / 2)};
}

static bool finite3(XrVector3f v) {
    return isfinite(v.x) && isfinite(v.y) && isfinite(v.z);
}

// The headset may say that all is well and give nothing but zeros, as WiVRn does before somebody wears it.
static bool view_is_known(const XrView *view) {
    const XrQuaternionf q = view->pose.orientation;
    const XrFovf fov = view->fov;
    const float length = q.x * q.x + q.y * q.y + q.z * q.z + q.w * q.w;
    return finite3(view->pose.position) && length > 0.9f && length < 1.1f && isfinite(fov.angleLeft) && isfinite(fov.angleRight) &&
           isfinite(fov.angleUp) && isfinite(fov.angleDown) && fov.angleRight - fov.angleLeft > 0.1f &&
           fov.angleUp - fov.angleDown > 0.1f && fov.angleLeft > -1.55f && fov.angleRight < 1.55f && fov.angleDown > -1.55f &&
           fov.angleUp < 1.55f;
}

// The seat's middle comes to between the eyes, and its front to where they look.
static void centre(void) {
    const XrVector3f a = vr.views[0].pose.position, b = vr.views[1].pose.position;
    const XrVector3f ahead = turned(vr.views[0].pose.orientation, (XrVector3f){0, 0, -1});
    if (ahead.x * ahead.x + ahead.z * ahead.z < 0.01f) {
        return; // straight up or down: it waits until the player looks ahead
    }
    vr.origin = (XrVector3f){(a.x + b.x) / 2, (a.y + b.y) / 2, (a.z + b.z) / 2};
    vr.yaw = (float)atan2(-ahead.x, -ahead.z); // atan2f would want glibc 2.43
    vr.wants_centre = false;
}

// ---- Frames ----------------------------------------------------------------------------------

// From the pane in our axes to its place in OpenXR's. False if it has no area or isn't a rectangle.
static bool pane_place(const float m[16], XrPosef *pose, XrExtent2Df *size) {
    // Across to the right and down, as OpenXR has its axes.
    const XrVector3f right = {-m[1], m[2], -m[0]}, down = {-m[5], m[6], -m[4]};
    const XrVector3f corner = {-m[13], m[14], -m[12]};
    const float width = sqrtf(right.x * right.x + right.y * right.y + right.z * right.z);
    const float height = sqrtf(down.x * down.x + down.y * down.y + down.z * down.z);
    if (!(width > 1e-3f && width < 1e3f && height > 1e-3f && height < 1e3f) || !finite3(corner)) {
        return false;
    }
    const float x[3] = {right.x / width, right.y / width, right.z / width};
    const float y[3] = {-down.x / height, -down.y / height, -down.z / height};
    const float z[3] = {x[1] * y[2] - x[2] * y[1], x[2] * y[0] - x[0] * y[2], x[0] * y[1] - x[1] * y[0]};
    if (fabsf(x[0] * y[0] + x[1] * y[1] + x[2] * y[2]) > 1e-3f) {
        return false;
    }
    // Of the four ways to the quaternion, the one whose root is the largest.
    const float trace[4] = {x[0] - y[1] - z[2], y[1] - x[0] - z[2], z[2] - x[0] - y[1], x[0] + y[1] + z[2]};
    int most = 0;
    for (int i = 1; i < 4; i++) {
        most = trace[i] > trace[most] ? i : most;
    }
    const float root = sqrtf(1 + trace[most]), half = 0.5f / root;
    Turn turn;
    switch (most) {
    case 0: turn = (Turn){root / 2, (x[1] + y[0]) * half, (z[0] + x[2]) * half, (y[2] - z[1]) * half}; break;
    case 1: turn = (Turn){(x[1] + y[0]) * half, root / 2, (y[2] + z[1]) * half, (z[0] - x[2]) * half}; break;
    case 2: turn = (Turn){(z[0] + x[2]) * half, (y[2] + z[1]) * half, root / 2, (x[1] - y[0]) * half}; break;
    default: turn = (Turn){(y[2] - z[1]) * half, (z[0] - x[2]) * half, (x[1] - y[0]) * half, root / 2}; break;
    }
    const XrVector3f middle = {corner.x + (right.x + down.x) / 2, corner.y + (right.y + down.y) / 2, corner.z + (right.z + down.z) / 2};
    const Turn seat = around_y(vr.yaw);
    const XrVector3f at = turned(seat, middle);
    pose->orientation = turn_after(seat, turn);
    pose->position = (XrVector3f){at.x + vr.origin.x, at.y + vr.origin.y, at.z + vr.origin.z};
    *size = (XrExtent2Df){width, height};
    return true;
}

// Hands in the frame that was begun: with both eyes and the pane, or empty if `headset` is null.
static void frame_end(const TbHeadset *headset) {
    XrCompositionLayerProjectionView views[TB_EYES];
    for (uint32_t i = 0; i < TB_EYES; i++) {
        views[i] = (XrCompositionLayerProjectionView){
            .type = XR_TYPE_COMPOSITION_LAYER_PROJECTION_VIEW,
            .pose = vr.views[i].pose, // exactly as they came, so that it can correct for the head's last movement
            .fov = vr.views[i].fov,
            .subImage = {.swapchain = vr.eyes[i].handle,
                         .imageRect = {.extent = {(int32_t)vr.eyes[i].extent.width, (int32_t)vr.eyes[i].extent.height}}},
        };
    }
    const XrCompositionLayerProjection world = {
        .type = XR_TYPE_COMPOSITION_LAYER_PROJECTION, .space = vr.space, .viewCount = TB_EYES, .views = views};
    XrCompositionLayerQuad pane = {
        .type = XR_TYPE_COMPOSITION_LAYER_QUAD,
        .layerFlags = XR_COMPOSITION_LAYER_BLEND_TEXTURE_SOURCE_ALPHA_BIT, // its colours are multiplied by it already
        .space = vr.space,
        .eyeVisibility = XR_EYE_VISIBILITY_BOTH,
        .subImage = {.swapchain = vr.pane.handle,
                     .imageRect = {.extent = {(int32_t)vr.pane.extent.width, (int32_t)vr.pane.extent.height}}},
    };
    const XrCompositionLayerBaseHeader *layers[] = {(const XrCompositionLayerBaseHeader *)&world,
                                                    (const XrCompositionLayerBaseHeader *)&pane};
    const bool has_pane = headset && pane_place(headset->pane, &pane.pose, &pane.size);
    const XrFrameEndInfo info = {
        .type = XR_TYPE_FRAME_END_INFO,
        .displayTime = vr.frame.predictedDisplayTime,
        .environmentBlendMode = vr.blend,
        .layerCount = !headset ? 0 : has_pane ? 2 : 1,
        .layers = headset ? layers : NULL,
    };
    vr.has_frame = false;
    const XrResult result = xr.EndFrame(vr.session, &info);
    if (XR_FAILED(result)) {
        (void)failed(result, "xrEndFrame");
        return;
    }
    vr.failures = 0;
    if (headset) {
        vr.counts.frames++;
    }
}

void tb_vr_drop(void) {
    if (vr.has_frame) {
        frame_end(NULL);
    }
}

static void session_begin(void) {
    const XrSessionBeginInfo info = {
        .type = XR_TYPE_SESSION_BEGIN_INFO,
        .primaryViewConfigurationType = XR_VIEW_CONFIGURATION_TYPE_PRIMARY_STEREO,
    };
    const XrResult result = xr.BeginSession(vr.session, &info);
    if (XR_FAILED(result)) {
        (void)failed(result, "xrBeginSession");
        return;
    }
    vr.running = true;
    vr.last_seen = 0;
    vr.waited_at = 0;
}

// Ends the session once nothing of a frame is under way. If the wait doesn't come back in time, the next look tries again.
static void session_end(void) {
    tb_vr_drop();
    if (vr.lost) {
        return;
    }
    if (waiter_step() != RESTS) {
        XrResult result;
        if (!waiter_take(WAIT_MS, &result, &vr.frame)) {
            return;
        }
        const XrFrameBeginInfo info = {.type = XR_TYPE_FRAME_BEGIN_INFO};
        if (XR_SUCCEEDED(result) && XR_SUCCEEDED(xr.BeginFrame(vr.session, &info))) {
            frame_end(NULL);
        }
        if (vr.lost) {
            return;
        }
    }
    vr.stopping = false;
    vr.running = false;
    const XrResult result = xr.EndSession(vr.session);
    if (XR_FAILED(result)) {
        (void)failed(result, "xrEndSession");
    }
}

// The player has ended the game from the headset.
static void session_exit(void) {
    tb_log("headset: the player has ended the game there");
    vr.ended = true;
    vr.running = false;
    vr.stopping = false;
    vr.has_frame = false;
}

static void on_state(const XrEventDataSessionStateChanged *event) {
    if (event->session != vr.session) {
        return;
    }
    vr.state = event->state;
    switch (event->state) {
    case XR_SESSION_STATE_READY: session_begin(); break;
    case XR_SESSION_STATE_STOPPING: vr.stopping = true; break;
    case XR_SESSION_STATE_EXITING: session_exit(); break;
    case XR_SESSION_STATE_LOSS_PENDING: lose(); break;
    default: break;
    }
}

// Reads the headset's news.
static void look(void) {
    for (uint32_t i = 0; i < MOST_EVENTS && vr.session && !vr.lost && !vr.ended; i++) {
        XrEventDataBuffer event = {.type = XR_TYPE_EVENT_DATA_BUFFER};
        const XrResult result = xr.PollEvent(vr.instance, &event);
        if (result == XR_EVENT_UNAVAILABLE) {
            break;
        }
        if (XR_FAILED(result)) {
            (void)failed(result, "xrPollEvent");
            break;
        }
        switch (event.type) {
        case XR_TYPE_EVENT_DATA_SESSION_STATE_CHANGED: on_state((const XrEventDataSessionStateChanged *)&event); break;
        case XR_TYPE_EVENT_DATA_INSTANCE_LOSS_PENDING: lose(); break;
        case XR_TYPE_EVENT_DATA_USER_PRESENCE_CHANGED_EXT:
            vr.worn = ((const XrEventDataUserPresenceChangedEXT *)&event)->isUserPresent;
            break;
        case XR_TYPE_EVENT_DATA_REFERENCE_SPACE_CHANGE_PENDING:
            if (((const XrEventDataReferenceSpaceChangePending *)&event)->referenceSpaceType == XR_REFERENCE_SPACE_TYPE_LOCAL) {
                // The player has centred the view with the headset's own button, so ours would come on top.
                vr.origin = (XrVector3f){0};
                vr.yaw = 0;
                vr.wants_centre = false;
            }
            break;
        default: break;
        }
    }
    if (vr.stopping) {
        session_end();
    }
}

// How long it is until the headset's time `at`, in ns.
static int64_t time_until(XrTime at) {
#ifdef _WIN32
    LARGE_INTEGER then, now, rate;
    if (XR_FAILED(xr.ToClock(vr.instance, at, &then)) || !QueryPerformanceFrequency(&rate) || !QueryPerformanceCounter(&now)) {
        return 0;
    }
    return (int64_t)((double)(then.QuadPart - now.QuadPart) * 1e9 / (double)rate.QuadPart);
#else
    struct timespec then, now;
    if (XR_FAILED(xr.ToClock(vr.instance, at, &then)) || clock_gettime(CLOCK_MONOTONIC, &now) != 0) {
        return 0;
    }
    return (int64_t)(then.tv_sec - now.tv_sec) * 1000000000 + (then.tv_nsec - now.tv_nsec);
#endif
}

static void frame_count(uint64_t waited) {
    vr.counts.longest_wait_ns = SDL_max(vr.counts.longest_wait_ns, waited);
    const XrTime at = vr.frame.predictedDisplayTime;
    const XrDuration period = vr.frame.predictedDisplayPeriod;
    if (vr.last_seen != 0 && period > 0 && at - vr.last_seen > period + period / 2) {
        vr.counts.late += (uint64_t)((at - vr.last_seen + period / 2) / period - 1);
    }
    vr.last_seen = vr.frame.shouldRender ? at : 0;
}

// Whether the wait under way takes so long that the headset must have stopped asking, as when it was switched off.
static bool is_stale(void) {
    return waiter_step() == WAITS && SDL_GetTicksNS() - vr.asked_at > STALE_MS * TB_MS;
}

bool tb_vr_is_running(void) {
    look();
    if (vr.running && is_stale()) {
        if (SDL_GetTicksNS() - vr.asked_at > tb_vr_limits.lost_ms * TB_MS) {
            tb_log("headset: it no longer asks for images");
            lose();
        }
        return false; // the window needn't wait for it any more
    }
    return vr.running;
}

int32_t tb_vr_wait(void) {
    tb_vr_drop();
    if (!vr.running) {
        return TB_SKIPPED;
    }
    if (waiter_step() == RESTS) {
        waiter_ask();
    }
    XrResult result = XR_SUCCESS;
    XrFrameState frame;
    if (!waiter_take(WAIT_MS, &result, &frame)) {
        return TB_SKIPPED;
    }
    const uint64_t now = SDL_GetTicksNS();
    if (XR_FAILED(result)) {
        return failed(result, "xrWaitFrame");
    }
    vr.frame = frame;
    const XrFrameBeginInfo info = {.type = XR_TYPE_FRAME_BEGIN_INFO};
    result = xr.BeginFrame(vr.session, &info);
    if (XR_FAILED(result)) {
        return failed(result, "xrBeginFrame");
    }
    vr.has_frame = true;
    frame_count(now - vr.asked_at);
    // Some software doesn't wait while nobody sees the image. That would use all of a processor core.
    if (!frame.shouldRender && now - vr.waited_at < 5 * TB_MS) {
        SDL_DelayNS(5 * TB_MS);
    }
    vr.waited_at = now;
    return TB_OK;
}

int32_t tb_vr_acquire(const TbHeadset *headset, TbVrTarget *out) {
    // The session may have ended since the wait.
    look();
    if (!vr.has_frame || !vr.frame.shouldRender || !vr.is_known) {
        return TB_SKIPPED;
    }
    int32_t code = images_fit((VkExtent2D){headset->pane_width, headset->pane_height});
    if (code != TB_OK) {
        return code;
    }
    const uint64_t until = SDL_GetTicksNS() + WAIT_MS * TB_MS;
    Images *all[] = {&vr.eyes[0], &vr.eyes[1], &vr.pane};
    TbTarget *targets[] = {&out->eyes[0], &out->eyes[1], &out->pane};
    for (uint32_t i = 0; i < 3; i++) {
        code = image_hold(all[i], until);
        if (code != TB_OK) {
            return code;
        }
        const uint32_t image = all[i]->image;
        *targets[i] = (TbTarget){all[i]->images[image], all[i]->views[image], all[i]->extent,
                                 i < 2 ? &vr.eye_attachments : &vr.pane_attachments};
    }
    out->left_set = vr.eyes[0].sets[vr.eyes[0].image];
    out->pane_set = vr.pane.sets[vr.pane.image];
    return TB_OK;
}

void tb_vr_submitted(const TbHeadset *headset) {
    bool complete = image_release(&vr.eyes[0]);
    complete = complete && image_release(&vr.eyes[1]);
    complete = complete && image_release(&vr.pane);
    if (vr.has_frame) {
        frame_end(complete ? headset : NULL);
    }
}

// ---- What the game asks ----------------------------------------------------------------------

static uint32_t state_now(void) {
    if (vr.ended) {
        return TB_VR_ENDED;
    }
    if (vr.lost) {
        return TB_VR_LOST;
    }
    if (!vr.session) {
        return TB_VR_NONE;
    }
    if (!vr.running) {
        return TB_VR_ASLEEP;
    }
    if (is_stale()) {
        return TB_VR_UNSEEN;
    }
    if (vr.state != XR_SESSION_STATE_VISIBLE && vr.state != XR_SESSION_STATE_FOCUSED) {
        return TB_VR_UNSEEN;
    }
    if (vr.has_presence && !vr.worn) {
        return TB_VR_UNWORN;
    }
    if (vr.state == XR_SESSION_STATE_FOCUSED) {
        return TB_VR_IN_USE;
    }
    return vr.has_presence ? TB_VR_BEHIND : TB_VR_UNWORN;
}

void tb_vr_state_get(TbVrState *out) {
    *out = vr.counts;
    out->state = state_now();
    out->why = vr.why;
    out->eye_width = vr.eyes[0].extent.width;
    out->eye_height = vr.eyes[0].extent.height;
    out->has_frame = vr.has_frame && vr.frame.shouldRender;
    if (vr.has_frame) {
        out->seen_in_ns = time_until(vr.frame.predictedDisplayTime);
        out->period_ns = vr.frame.predictedDisplayPeriod > 0 ? (uint64_t)vr.frame.predictedDisplayPeriod : 0;
    }
}

static void views_locate(void) {
    XrViewState state = {.type = XR_TYPE_VIEW_STATE};
    const XrViewLocateInfo info = {
        .type = XR_TYPE_VIEW_LOCATE_INFO,
        .viewConfigurationType = XR_VIEW_CONFIGURATION_TYPE_PRIMARY_STEREO,
        .displayTime = vr.frame.predictedDisplayTime,
        .space = vr.space,
    };
    XrView views[TB_EYES] = {{.type = XR_TYPE_VIEW}, {.type = XR_TYPE_VIEW}};
    uint32_t count = 0;
    const XrResult result = xr.LocateViews(vr.session, &info, &state, TB_EYES, &count, views);
    if (XR_FAILED(result)) {
        (void)failed(result, "xrLocateViews");
        return;
    }
    const XrViewStateFlags valid = XR_VIEW_STATE_ORIENTATION_VALID_BIT | XR_VIEW_STATE_POSITION_VALID_BIT;
    if (count != TB_EYES || (state.viewStateFlags & valid) != valid || !view_is_known(&views[0]) || !view_is_known(&views[1])) {
        return;
    }
    memcpy(vr.views, views, sizeof vr.views);
    if (!vr.is_known) {
        for (uint32_t i = 0; i < TB_EYES; i++) {
            const XrFovf fov = views[i].fov;
            const double degree = 180 / 3.14159265358979;
            tb_log("headset: the %s eye sees %.1f to the left, %.1f right, %.1f up, %.1f down, at %.1f Hz", i == 0 ? "left" : "right",
                   -fov.angleLeft * degree, fov.angleRight * degree, fov.angleUp * degree, -fov.angleDown * degree,
                   vr.frame.predictedDisplayPeriod > 0 ? 1e9 / (double)vr.frame.predictedDisplayPeriod : 0.0);
        }
    }
    vr.is_known = true;
    if (vr.wants_centre) {
        centre();
    }
}

int32_t tb_vr_eyes_get(TbVrEye out[TB_EYES]) {
    if (vr.has_frame) {
        views_locate();
    }
    if (vr.lost || vr.ended || !vr.is_known) {
        return TB_SKIPPED; // Where nothing is known yet, there is nothing to draw.
    }
    const Turn back = around_y(-vr.yaw);
    for (uint32_t i = 0; i < TB_EYES; i++) {
        const XrVector3f at = vr.views[i].pose.position;
        const XrVector3f place = turned(back, (XrVector3f){at.x - vr.origin.x, at.y - vr.origin.y, at.z - vr.origin.z});
        const Turn turn = turn_after(back, vr.views[i].pose.orientation);
        const XrFovf fov = vr.views[i].fov;
        out[i] = (TbVrEye){
            .place = {-place.z, -place.x, place.y},
            .turn = {-turn.z, -turn.x, turn.y, turn.w},
            .sides = {tanf(-fov.angleLeft), tanf(fov.angleRight), tanf(fov.angleUp), tanf(-fov.angleDown)},
        };
    }
    return TB_OK;
}

int32_t tb_vr_centre_view(void) {
    if (!vr.session || vr.lost || vr.ended) {
        return TB_ERR_STATE;
    }
    vr.wants_centre = true;
    return TB_OK;
}

// ---- The end ---------------------------------------------------------------------------------

bool tb_vr_shutdown(void) {
    if (vr.counts.frames > 0) {
        tb_log("headset: %llu frames, %llu images late, and the longest wait for one was %.1f ms", (unsigned long long)vr.counts.frames,
               (unsigned long long)vr.counts.late, (double)vr.counts.longest_wait_ns / 1e6);
    }
    if (!vr.lost && !vr.ended) {
        tb_vr_drop();
    }
    const bool came_back = waiter_stop();
    if (tb_gfx.device) {
        all_images_forget(); // the caller has waited for the GPU
    }
    if (!came_back) {
        tb_log("headset: its software hangs, so its objects are left to the system");
        return false;
    }
    const bool lost = vr.lost;
    if (!lost) {
        if (vr.session) {
            (void)xr.DestroySession(vr.session); // with its space and its swapchains
        }
        instance_close();
    }
    vr.session = XR_NULL_HANDLE;
    vr.instance = XR_NULL_HANDLE;
    vr.running = false;
    return !lost; // what is left of its software in this process may still use the device
}

#else // no OpenXR on this system, or in this build

static bool asked;

bool tb_vr_open(void) {
    asked = true;
    tb_log("headset: this version of the game has no VR");
    return false;
}

void tb_vr_refuse(uint32_t why) {
    (void)why;
}

bool tb_vr_is_open(void) {
    return false;
}

VkResult tb_vr_create_instance(const VkInstanceCreateInfo *info, VkInstance *out) {
    return vkCreateInstance(info, NULL, out);
}

VkPhysicalDevice tb_vr_physical_device(void) {
    return VK_NULL_HANDLE;
}

VkResult tb_vr_create_device(const VkDeviceCreateInfo *info, VkDevice *out) {
    return vkCreateDevice(tb_gfx.physical, info, NULL, out);
}

int32_t tb_vr_session_create(void) {
    return TB_ERR_STATE;
}

bool tb_vr_has_format(VkFormat format) {
    (void)format;
    return true;
}

int32_t tb_vr_images_create(void) {
    return TB_ERR_STATE;
}

bool tb_vr_is_running(void) {
    return false;
}

int32_t tb_vr_wait(void) {
    return TB_SKIPPED;
}

void tb_vr_drop(void) {}

int32_t tb_vr_acquire(const TbHeadset *headset, TbVrTarget *out) {
    (void)headset;
    (void)out;
    return TB_SKIPPED;
}

void tb_vr_submitted(const TbHeadset *headset) {
    (void)headset;
}

void tb_vr_state_get(TbVrState *out) {
    *out = (TbVrState){.state = TB_VR_NONE, .why = asked ? TB_VR_WHY_NOT_BUILT : TB_VR_WHY_NOT};
}

int32_t tb_vr_eyes_get(TbVrEye out[TB_EYES]) {
    (void)out;
    return TB_SKIPPED;
}

int32_t tb_vr_centre_view(void) {
    return TB_ERR_STATE;
}

bool tb_vr_shutdown(void) {
    return true;
}

#endif
