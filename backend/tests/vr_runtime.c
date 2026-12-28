// A made-up headset: a library that takes the place of its software. OpenXR's loader finds it by XR_RUNTIME_JSON. It has only
// what src/vr.c calls, does what the test tells it through `made`, and counts each misuse that it sees.
//
// With MADE_FOLDER in the environment it needs no test: somebody wears it at once, and it looks for files in that folder, which
// say what happens next. See `obey`.
//
// It does what the specification says, and where that leaves a choice, what WiVRn 26.11 did on the owner's PC.
#define _POSIX_C_SOURCE 200809L
#define XR_USE_TIMESPEC
#define XR_USE_GRAPHICS_API_VULKAN
#include "vr_runtime.h"
#include <vulkan/vulkan.h>
#include <openxr/openxr.h>
#include <openxr/openxr_platform.h>
#include <openxr/openxr_loader_negotiation.h>
#include <pthread.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

#define CLOCK_OFFSET INT64_C(1234567890123) // its clock isn't ours
#define SYSTEM 7
#define MOST_NEWS 64
#define MOST_CHAINS 16

typedef struct Chain {
    bool lives;
    int number;
    uint32_t width, height;
    VkFormat format;
    VkImage images[MADE_IMAGES];
    VkDeviceMemory memory[MADE_IMAGES];
    int next;
    int acquired; // -1: none
    bool waited;
    int released; // the last one, or -1
} Chain;

static void add_state(int state);
static void add_presence(bool worn);
static void add_recentred(void);
static void add_loss(void);
static void clean(void);
static void end(void);

__attribute__((visibility("default"))) Made made = {.width = MADE_WIDTH, .height = MADE_HEIGHT, .period_ns = MADE_PERIOD_NS};

static pthread_mutex_t lock = PTHREAD_MUTEX_INITIALIZER;
static XrEventDataBuffer news[MOST_NEWS];
static int news_first, news_count;

static VkInstance vulkan;
static VkPhysicalDevice physical;
static VkDevice device;
static VkQueue queue;
static uint32_t family;

static bool has_presence_extension;
static XrSessionState state;
static bool told_exit;
static bool told_end; // the player wants it from the headset
static Chain chains[MOST_CHAINS];
static int chain_number;
static atomic_int waiting; // calls of xrWaitFrame under way
static bool frame_waited, frame_begun;
static XrTime waited_time, begun_time, located_time;
static XrView located[MADE_EYES];
static pthread_t owner;
static bool has_owner;

static void mistake(const char *what) {
    atomic_fetch_add(&made.mistakes, 1);
    fprintf(stderr, "vr_runtime: mistake: %s\n", what);
}

#define EXPECT(condition)                                                                                                     \
    do {                                                                                                                      \
        if (!(condition)) {                                                                                                   \
            mistake(#condition);                                                                                              \
        }                                                                                                                     \
    } while (0)

// All calls but two are one thread's, since it owns the graphics queue. After a loss, nobody calls at all.
static void check_caller(void) {
    if (!has_owner) {
        owner = pthread_self();
        has_owner = true;
    }
    EXPECT(pthread_equal(owner, pthread_self()));
}

// After the first call that failed for good, there may be no others.
static bool told_gone;
static bool is_gone(void) {
    if (!atomic_load(&made.is_gone)) {
        return false;
    }
    EXPECT(!told_gone);
    told_gone = true;
    return true;
}

static int64_t clock_ns(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (int64_t)now.tv_sec * 1000000000 + now.tv_nsec;
}

static void sleep_ns(int64_t ns) {
    const struct timespec time = {ns / 1000000000, ns % 1000000000};
    nanosleep(&time, NULL);
}

// ---- News ------------------------------------------------------------------------------------

static void add(const void *event, size_t size) {
    pthread_mutex_lock(&lock);
    if (news_count == MOST_NEWS) {
        mistake("too much news");
    } else {
        memcpy(&news[(news_first + news_count++) % MOST_NEWS], event, size);
    }
    pthread_mutex_unlock(&lock);
}

static void add_state(int to) {
    const XrEventDataSessionStateChanged event = {
        .type = XR_TYPE_EVENT_DATA_SESSION_STATE_CHANGED, .session = (XrSession)1, .state = (XrSessionState)to, .time = clock_ns()};
    add(&event, sizeof event);
}

static void add_presence(bool worn) {
    const XrEventDataUserPresenceChangedEXT event = {
        .type = XR_TYPE_EVENT_DATA_USER_PRESENCE_CHANGED_EXT, .session = (XrSession)1, .isUserPresent = worn};
    add(&event, sizeof event);
}

static void add_recentred(void) {
    const XrEventDataReferenceSpaceChangePending event = {
        .type = XR_TYPE_EVENT_DATA_REFERENCE_SPACE_CHANGE_PENDING, .session = (XrSession)1,
        .referenceSpaceType = XR_REFERENCE_SPACE_TYPE_LOCAL};
    add(&event, sizeof event);
}

static void add_loss(void) {
    const XrEventDataInstanceLossPending event = {.type = XR_TYPE_EVENT_DATA_INSTANCE_LOSS_PENDING};
    add(&event, sizeof event);
}

// ---- Without a test --------------------------------------------------------------------------

static const char *folder; // null if there is a test
static bool wants_pictures;

static FILE *file_in(const char *name, const char *mode) {
    char path[4096];
    snprintf(path, sizeof path, "%s/%s", folder, name);
    return fopen(path, mode);
}

// Whether there is such a file, which counts once.
static bool has_order(const char *name) {
    char path[4096];
    snprintf(path, sizeof path, "%s/%s", folder, name);
    return remove(path) == 0;
}

__attribute__((constructor)) static void begin_alone(void) {
    folder = getenv("MADE_FOLDER");
    if (!folder) return;
    const char *size = getenv("MADE_SIZE");
    if (size) sscanf(size, "%ux%u", &made.width, &made.height);
    made.period_ns = 11111111;
    made.turn[3] = 1;
    made.apart = 0.064f;
    // About those of the owner's Quest 3.
    memcpy(made.angles[0], (float[]){-0.94f, 0.70f, 0.77f, -0.96f}, 16);
    memcpy(made.angles[1], (float[]){-0.70f, 0.94f, 0.77f, -0.96f}, 16);
}

// The files, each of which is gone once it has counted: `head` has where the head is and how it is turned, in OpenXR's axes,
// `take` writes the next pictures as left.pam, right.pam and pane.pam, `off` and `on` are for whoever wears it, `gone` ends its
// software, and `end` ends the game from there.
static void obey(void) {
    if (atomic_load(&made.is_running) && state == XR_SESSION_STATE_SYNCHRONIZED) {
        add_state(XR_SESSION_STATE_VISIBLE);
        add_state(XR_SESSION_STATE_FOCUSED);
        add_presence(true);
        state = XR_SESSION_STATE_VISIBLE; // so that this comes once
    }
    if (state == XR_SESSION_STATE_IDLE) {
        add_state(told_end ? XR_SESSION_STATE_EXITING : XR_SESSION_STATE_READY);
        state = XR_SESSION_STATE_UNKNOWN;
    }
    FILE *head = file_in("head", "r");
    if (head) {
        float *at = made.head, *turn = made.turn;
        if (fscanf(head, "%f %f %f %f %f %f %f", &at[0], &at[1], &at[2], &turn[0], &turn[1], &turn[2], &turn[3]) != 7) {
            mistake("the file `head` needs 7 numbers");
        }
        fclose(head);
        has_order("head");
    }
    if (has_order("off")) add_presence(false);
    if (has_order("on")) add_presence(true);
    if (has_order("gone")) atomic_store(&made.is_gone, true);
    if (has_order("end")) {
        told_end = true;
        add_state(XR_SESSION_STATE_STOPPING);
    }
    wants_pictures = wants_pictures || has_order("take");
}

static void write_picture(const char *name, const MadePicture *picture) {
    FILE *file = file_in("half", "wb");
    if (!file) return;
    fprintf(file, "P7\nWIDTH %u\nHEIGHT %u\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n", picture->width, picture->height);
    fwrite(picture->rgba, 4, (size_t)picture->width * picture->height, file);
    fclose(file);
    // Whoever waits for it finds all of it.
    char from[4096], to[4096];
    snprintf(from, sizeof from, "%s/half", folder);
    snprintf(to, sizeof to, "%s/%s", folder, name);
    rename(from, to);
}

static XRAPI_ATTR XrResult XRAPI_CALL PollEvent(XrInstance instance, XrEventDataBuffer *out) {
    (void)instance;
    check_caller();
    if (folder) obey();
    if (is_gone()) return XR_ERROR_INSTANCE_LOST;
    EXPECT(out->type == XR_TYPE_EVENT_DATA_BUFFER);
    pthread_mutex_lock(&lock);
    const bool has = news_count > 0;
    if (has) {
        *out = news[news_first];
        news_first = (news_first + 1) % MOST_NEWS;
        news_count--;
    }
    pthread_mutex_unlock(&lock);
    if (has && out->type == XR_TYPE_EVENT_DATA_SESSION_STATE_CHANGED) {
        state = ((const XrEventDataSessionStateChanged *)out)->state;
        told_exit = told_exit || state == XR_SESSION_STATE_EXITING;
    }
    if (has && out->type == XR_TYPE_EVENT_DATA_INSTANCE_LOSS_PENDING) {
        atomic_store(&made.is_gone, true); // whatever is called now is a mistake
        told_gone = true;
    }
    return has ? XR_SUCCESS : XR_EVENT_UNAVAILABLE;
}

// ---- Instance and system ---------------------------------------------------------------------

static XRAPI_ATTR XrResult XRAPI_CALL EnumerateInstanceExtensionProperties(const char *layer, uint32_t room, uint32_t *count,
                                                                           XrExtensionProperties *out) {
    (void)layer;
    const char *names[3];
    uint32_t n = 0;
    names[n++] = XR_KHR_VULKAN_ENABLE2_EXTENSION_NAME;
    if (!made.no_time) names[n++] = XR_KHR_CONVERT_TIMESPEC_TIME_EXTENSION_NAME;
    if (!made.no_presence) names[n++] = XR_EXT_USER_PRESENCE_EXTENSION_NAME;
    *count = n;
    if (room == 0) return XR_SUCCESS;
    if (room < n) return XR_ERROR_SIZE_INSUFFICIENT;
    for (uint32_t i = 0; i < n; i++) {
        EXPECT(out[i].type == XR_TYPE_EXTENSION_PROPERTIES);
        snprintf(out[i].extensionName, sizeof out[i].extensionName, "%s", names[i]);
        out[i].extensionVersion = 1;
    }
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL CreateInstance(const XrInstanceCreateInfo *info, XrInstance *out) {
    while (atomic_load(&made.create_hangs)) sleep_ns(1000000);
    if (made.no_software) return XR_ERROR_RUNTIME_UNAVAILABLE;
    has_presence_extension = false;
    for (uint32_t i = 0; i < info->enabledExtensionCount; i++) {
        has_presence_extension =
            has_presence_extension || strcmp(info->enabledExtensionNames[i], XR_EXT_USER_PRESENCE_EXTENSION_NAME) == 0;
    }
    made.state = add_state;
    made.presence = add_presence;
    made.recentred = add_recentred;
    made.loss = add_loss;
    made.clean = clean;
    made.end = end;
    news_count = 0;
    told_gone = false;
    told_exit = false;
    has_owner = false;
    atomic_fetch_add(&made.instances, 1);
    *out = (XrInstance)1;
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL DestroyInstance(XrInstance instance) {
    (void)instance;
    check_caller();
    EXPECT(!told_gone);
    EXPECT(atomic_load(&made.sessions) == 0);
    atomic_fetch_sub(&made.instances, 1);
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL GetInstanceProperties(XrInstance instance, XrInstanceProperties *out) {
    (void)instance;
    check_caller();
    out->runtimeVersion = XR_MAKE_VERSION(1, 2, 3);
    snprintf(out->runtimeName, sizeof out->runtimeName, "made-up software");
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL ResultToString(XrInstance instance, XrResult value, char name[XR_MAX_RESULT_STRING_SIZE]) {
    (void)instance;
    snprintf(name, XR_MAX_RESULT_STRING_SIZE, "result %d", (int)value);
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL GetSystem(XrInstance instance, const XrSystemGetInfo *info, XrSystemId *out) {
    (void)instance;
    check_caller();
    EXPECT(info->formFactor == XR_FORM_FACTOR_HEAD_MOUNTED_DISPLAY);
    if (made.no_headset) return XR_ERROR_FORM_FACTOR_UNAVAILABLE;
    *out = SYSTEM;
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL GetSystemProperties(XrInstance instance, XrSystemId system, XrSystemProperties *out) {
    (void)instance;
    check_caller();
    EXPECT(system == SYSTEM);
    XrSystemUserPresencePropertiesEXT *presence = out->next;
    EXPECT((presence != NULL) == has_presence_extension);
    if (presence) {
        EXPECT(presence->type == XR_TYPE_SYSTEM_USER_PRESENCE_PROPERTIES_EXT);
        presence->supportsUserPresence = !made.cannot_tell_presence;
    }
    out->systemId = system;
    out->graphicsProperties = (XrSystemGraphicsProperties){4096, 4096, 16};
    out->trackingProperties = (XrSystemTrackingProperties){XR_TRUE, XR_TRUE};
    snprintf(out->systemName, sizeof out->systemName, "made-up headset");
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL EnumerateViewConfigurationViews(XrInstance instance, XrSystemId system,
                                                                      XrViewConfigurationType type, uint32_t room, uint32_t *count,
                                                                      XrViewConfigurationView *out) {
    (void)instance;
    check_caller();
    EXPECT(system == SYSTEM && type == XR_VIEW_CONFIGURATION_TYPE_PRIMARY_STEREO);
    *count = MADE_EYES;
    if (room == 0) return XR_SUCCESS;
    if (room < MADE_EYES) return XR_ERROR_SIZE_INSUFFICIENT;
    for (int i = 0; i < MADE_EYES; i++) {
        EXPECT(out[i].type == XR_TYPE_VIEW_CONFIGURATION_VIEW);
        out[i].recommendedImageRectWidth = made.width;
        out[i].maxImageRectWidth = 2 * made.width;
        out[i].recommendedImageRectHeight = made.height;
        out[i].maxImageRectHeight = 2 * made.height;
        out[i].recommendedSwapchainSampleCount = 1;
        out[i].maxSwapchainSampleCount = 4;
    }
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL EnumerateEnvironmentBlendModes(XrInstance instance, XrSystemId system,
                                                                     XrViewConfigurationType type, uint32_t room, uint32_t *count,
                                                                     XrEnvironmentBlendMode *out) {
    (void)instance;
    check_caller();
    EXPECT(system == SYSTEM && type == XR_VIEW_CONFIGURATION_TYPE_PRIMARY_STEREO);
    *count = 2;
    if (room == 0) return XR_SUCCESS;
    if (room < 2) return XR_ERROR_SIZE_INSUFFICIENT;
    out[0] = XR_ENVIRONMENT_BLEND_MODE_ALPHA_BLEND; // the player's room would show through this one
    out[1] = XR_ENVIRONMENT_BLEND_MODE_OPAQUE;
    return XR_SUCCESS;
}

// ---- Vulkan ----------------------------------------------------------------------------------

static bool asked_requirements;

static XRAPI_ATTR XrResult XRAPI_CALL GetVulkanGraphicsRequirements2KHR(XrInstance instance, XrSystemId system,
                                                                        XrGraphicsRequirementsVulkanKHR *out) {
    (void)instance;
    check_caller();
    EXPECT(system == SYSTEM && out->type == XR_TYPE_GRAPHICS_REQUIREMENTS_VULKAN2_KHR);
    out->minApiVersionSupported = XR_MAKE_VERSION(1, 0, 0);
    out->maxApiVersionSupported = XR_MAKE_VERSION(1, 3, 0);
    asked_requirements = true;
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL CreateVulkanInstanceKHR(XrInstance instance, const XrVulkanInstanceCreateInfoKHR *info,
                                                              VkInstance *out, VkResult *result) {
    (void)instance;
    check_caller();
    EXPECT(asked_requirements && info->systemId == SYSTEM);
    *result = vkCreateInstance(info->vulkanCreateInfo, info->vulkanAllocator, out);
    vulkan = *result == VK_SUCCESS ? *out : VK_NULL_HANDLE;
    return XR_SUCCESS; // also if Vulkan failed, so the caller has to look at both
}

static XRAPI_ATTR XrResult XRAPI_CALL GetVulkanGraphicsDevice2KHR(XrInstance instance, const XrVulkanGraphicsDeviceGetInfoKHR *info,
                                                                  VkPhysicalDevice *out) {
    (void)instance;
    check_caller();
    EXPECT(info->systemId == SYSTEM && info->vulkanInstance == vulkan);
    VkPhysicalDevice all[16];
    uint32_t count = 16;
    vkEnumeratePhysicalDevices(vulkan, &count, all);
    physical = count > 0 ? all[0] : VK_NULL_HANDLE;
    for (uint32_t i = 0; i < count; i++) {
        VkPhysicalDeviceProperties properties;
        vkGetPhysicalDeviceProperties(all[i], &properties);
        if (properties.deviceType == VK_PHYSICAL_DEVICE_TYPE_DISCRETE_GPU) physical = all[i];
    }
    *out = physical;
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL CreateVulkanDeviceKHR(XrInstance instance, const XrVulkanDeviceCreateInfoKHR *info,
                                                            VkDevice *out, VkResult *result) {
    (void)instance;
    check_caller();
    EXPECT(info->systemId == SYSTEM && info->vulkanPhysicalDevice == physical);
    if (made.no_vulkan_device) {
        *result = VK_ERROR_INITIALIZATION_FAILED;
        return XR_SUCCESS;
    }
    *result = vkCreateDevice(physical, info->vulkanCreateInfo, info->vulkanAllocator, out);
    device = *result == VK_SUCCESS ? *out : VK_NULL_HANDLE;
    return XR_SUCCESS;
}

// ---- Session ---------------------------------------------------------------------------------

static XRAPI_ATTR XrResult XRAPI_CALL CreateSession(XrInstance instance, const XrSessionCreateInfo *info, XrSession *out) {
    (void)instance;
    check_caller();
    if (made.no_session) return XR_ERROR_RUNTIME_FAILURE;
    const XrGraphicsBindingVulkanKHR *binding = info->next;
    EXPECT(binding && binding->type == XR_TYPE_GRAPHICS_BINDING_VULKAN2_KHR);
    EXPECT(binding->instance == vulkan && binding->physicalDevice == physical && binding->device == device);
    family = binding->queueFamilyIndex;
    vkGetDeviceQueue(device, family, binding->queueIndex, &queue);
    atomic_fetch_add(&made.sessions, 1);
    chain_number = 0;
    frame_waited = frame_begun = false;
    located_time = 0;
    atomic_store(&made.is_running, false);
    state = XR_SESSION_STATE_UNKNOWN;
    *out = (XrSession)1;
    add_state(XR_SESSION_STATE_IDLE);
    return XR_SUCCESS;
}

static void chain_free(Chain *chain) {
    for (int i = 0; i < MADE_IMAGES; i++) {
        vkDestroyImage(device, chain->images[i], NULL);
        vkFreeMemory(device, chain->memory[i], NULL);
    }
    *chain = (Chain){0};
    atomic_fetch_sub(&made.swapchains, 1);
}

static void clean(void) {
    vkDeviceWaitIdle(device);
    for (int i = 0; i < MOST_CHAINS; i++) {
        if (chains[i].lives) chain_free(&chains[i]);
    }
    for (int i = 0; i <= MADE_EYES; i++) {
        free(made.pictures[i].rgba);
        made.pictures[i] = (MadePicture){0};
    }
}

static void end(void) {
    vkDestroyDevice(device, NULL);
    vkDestroyInstance(vulkan, NULL);
}

static XRAPI_ATTR XrResult XRAPI_CALL DestroySession(XrSession session) {
    (void)session;
    check_caller();
    EXPECT(!told_gone);
    EXPECT(atomic_load(&waiting) == 0);
    clean();
    atomic_fetch_sub(&made.sessions, 1);
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL BeginSession(XrSession session, const XrSessionBeginInfo *info) {
    (void)session;
    check_caller();
    if (is_gone()) return XR_ERROR_SESSION_LOST;
    EXPECT(state == XR_SESSION_STATE_READY && !atomic_load(&made.is_running));
    EXPECT(info->primaryViewConfigurationType == XR_VIEW_CONFIGURATION_TYPE_PRIMARY_STEREO);
    atomic_store(&made.is_running, true);
    frame_waited = frame_begun = false;
    if (has_presence_extension && !made.cannot_tell_presence) add_presence(false); // as the extension demands
    add_state(XR_SESSION_STATE_SYNCHRONIZED);
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL EndSession(XrSession session) {
    (void)session;
    check_caller();
    if (is_gone()) return XR_ERROR_SESSION_LOST;
    EXPECT(state == XR_SESSION_STATE_STOPPING && atomic_load(&made.is_running));
    EXPECT(!frame_waited && !frame_begun && atomic_load(&waiting) == 0);
    atomic_store(&made.is_running, false);
    if (folder) add_state(XR_SESSION_STATE_IDLE);
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL CreateReferenceSpace(XrSession session, const XrReferenceSpaceCreateInfo *info, XrSpace *out) {
    (void)session;
    check_caller();
    EXPECT(info->referenceSpaceType == XR_REFERENCE_SPACE_TYPE_LOCAL && info->poseInReferenceSpace.orientation.w == 1);
    *out = (XrSpace)1;
    return XR_SUCCESS;
}

static bool looks_like(XrQuaternionf a, XrQuaternionf b) {
    return memcmp(&a, &b, sizeof a) == 0;
}

static XRAPI_ATTR XrResult XRAPI_CALL LocateViews(XrSession session, const XrViewLocateInfo *info, XrViewState *flags, uint32_t room,
                                                  uint32_t *count, XrView *out) {
    (void)session;
    check_caller();
    if (is_gone()) return XR_ERROR_SESSION_LOST;
    EXPECT(info->space == (XrSpace)1 && room == MADE_EYES && info->displayTime == begun_time);
    *count = MADE_EYES;
    flags->viewStateFlags = atomic_load(&made.is_lost) ? 0
                                                       : XR_VIEW_STATE_ORIENTATION_VALID_BIT | XR_VIEW_STATE_POSITION_VALID_BIT |
                                                             XR_VIEW_STATE_ORIENTATION_TRACKED_BIT | XR_VIEW_STATE_POSITION_TRACKED_BIT;
    const float x = made.turn[0], y = made.turn[1], z = made.turn[2], w = made.turn[3];
    // The direction from the head's middle to its right.
    const float right[3] = {1 - 2 * (y * y + z * z), 2 * (x * y + z * w), 2 * (x * z - y * w)};
    for (int i = 0; i < MADE_EYES; i++) {
        EXPECT(out[i].type == XR_TYPE_VIEW);
        if (atomic_load(&made.is_blind)) {
            out[i].pose = (XrPosef){0};
            out[i].fov = (XrFovf){0};
            continue;
        }
        const float by = (i == 0 ? -0.5f : 0.5f) * made.apart;
        out[i].pose.orientation = (XrQuaternionf){x, y, z, w};
        out[i].pose.position = (XrVector3f){made.head[0] + by * right[0], made.head[1] + by * right[1], made.head[2] + by * right[2]};
        out[i].fov = (XrFovf){made.angles[i][0], made.angles[i][1], made.angles[i][2], made.angles[i][3]};
    }
    if (!atomic_load(&made.is_blind) && !atomic_load(&made.is_lost)) {
        memcpy(located, out, sizeof located);
        located_time = info->displayTime;
    }
    return XR_SUCCESS;
}

// ---- Swapchains ------------------------------------------------------------------------------

static XRAPI_ATTR XrResult XRAPI_CALL EnumerateSwapchainFormats(XrSession session, uint32_t room, uint32_t *count, int64_t *out) {
    (void)session;
    check_caller();
    const int64_t formats[] = {VK_FORMAT_R16G16B16A16_SFLOAT, VK_FORMAT_B8G8R8A8_SRGB, VK_FORMAT_R8G8B8A8_SRGB};
    *count = made.only_bgra ? 2 : 3;
    if (room == 0) return XR_SUCCESS;
    if (room < *count) return XR_ERROR_SIZE_INSUFFICIENT;
    memcpy(out, formats, *count * sizeof *formats);
    return XR_SUCCESS;
}

static uint32_t memory_type(uint32_t bits, VkMemoryPropertyFlags wanted) {
    VkPhysicalDeviceMemoryProperties memory;
    vkGetPhysicalDeviceMemoryProperties(physical, &memory);
    for (uint32_t i = 0; i < memory.memoryTypeCount; i++) {
        if ((bits >> i & 1) && (memory.memoryTypes[i].propertyFlags & wanted) == wanted) return i;
    }
    return 0;
}

static XRAPI_ATTR XrResult XRAPI_CALL CreateSwapchain(XrSession session, const XrSwapchainCreateInfo *info, XrSwapchain *out) {
    (void)session;
    check_caller();
    EXPECT(info->sampleCount == 1 && info->arraySize == 1 && info->faceCount == 1 && info->mipCount == 1);
    EXPECT(info->width > 0 && info->width <= 4096 && info->height > 0 && info->height <= 4096);
    if (made.no_pane && chain_number == MADE_PANE_AT) return XR_ERROR_RUNTIME_FAILURE;
    int at = 0;
    while (at < MOST_CHAINS && chains[at].lives) at++;
    if (at == MOST_CHAINS) return XR_ERROR_LIMIT_REACHED;
    Chain *chain = &chains[at];
    *chain = (Chain){.lives = true, .number = ++chain_number, .width = info->width, .height = info->height,
                     .format = (VkFormat)info->format, .acquired = -1, .released = -1};
    for (int i = 0; i < MADE_IMAGES; i++) {
        const VkImageCreateInfo image = {
            .sType = VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO,
            .imageType = VK_IMAGE_TYPE_2D,
            .format = chain->format,
            .extent = {info->width, info->height, 1},
            .mipLevels = 1,
            .arrayLayers = 1,
            .samples = VK_SAMPLE_COUNT_1_BIT,
            .usage = VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT |
                     (info->usageFlags & XR_SWAPCHAIN_USAGE_SAMPLED_BIT ? VK_IMAGE_USAGE_SAMPLED_BIT : 0),
        };
        vkCreateImage(device, &image, NULL, &chain->images[i]);
        VkMemoryRequirements needs;
        vkGetImageMemoryRequirements(device, chain->images[i], &needs);
        const VkMemoryAllocateInfo memory = {
            .sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
            .allocationSize = needs.size,
            .memoryTypeIndex = memory_type(needs.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT),
        };
        vkAllocateMemory(device, &memory, NULL, &chain->memory[i]);
        vkBindImageMemory(device, chain->images[i], chain->memory[i], 0);
    }
    atomic_fetch_add(&made.swapchains, 1);
    *out = (XrSwapchain)(uintptr_t)(at + 1);
    return XR_SUCCESS;
}

static Chain *chain_of(XrSwapchain handle) {
    const uintptr_t at = (uintptr_t)handle;
    if (at < 1 || at > MOST_CHAINS || !chains[at - 1].lives) {
        mistake("no such swapchain");
        abort();
    }
    return &chains[at - 1];
}

static XRAPI_ATTR XrResult XRAPI_CALL DestroySwapchain(XrSwapchain handle) {
    check_caller();
    EXPECT(!told_gone);
    chain_free(chain_of(handle));
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL EnumerateSwapchainImages(XrSwapchain handle, uint32_t room, uint32_t *count,
                                                               XrSwapchainImageBaseHeader *out) {
    check_caller();
    const Chain *chain = chain_of(handle);
    *count = MADE_IMAGES;
    if (room == 0) return XR_SUCCESS;
    if (room < MADE_IMAGES) return XR_ERROR_SIZE_INSUFFICIENT;
    XrSwapchainImageVulkanKHR *images = (XrSwapchainImageVulkanKHR *)out;
    for (int i = 0; i < MADE_IMAGES; i++) {
        EXPECT(images[i].type == XR_TYPE_SWAPCHAIN_IMAGE_VULKAN2_KHR);
        images[i].image = chain->images[i];
    }
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL AcquireSwapchainImage(XrSwapchain handle, const XrSwapchainImageAcquireInfo *info,
                                                            uint32_t *out) {
    (void)info;
    check_caller();
    if (is_gone()) return XR_ERROR_SESSION_LOST;
    Chain *chain = chain_of(handle);
    EXPECT(chain->acquired == -1);
    chain->acquired = chain->next;
    chain->next = (chain->next + 1) % MADE_IMAGES;
    chain->waited = false;
    *out = (uint32_t)chain->acquired;
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL WaitSwapchainImage(XrSwapchain handle, const XrSwapchainImageWaitInfo *info) {
    check_caller();
    if (is_gone()) return XR_ERROR_SESSION_LOST;
    Chain *chain = chain_of(handle);
    EXPECT(chain->acquired != -1 && !chain->waited);
    EXPECT(info->timeout >= 0 && info->timeout <= 200000000);
    if (atomic_load(&made.stuck) == chain->number) {
        sleep_ns(info->timeout);
        return XR_TIMEOUT_EXPIRED;
    }
    chain->waited = true;
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL ReleaseSwapchainImage(XrSwapchain handle, const XrSwapchainImageReleaseInfo *info) {
    (void)info;
    check_caller();
    if (is_gone()) return XR_ERROR_SESSION_LOST;
    Chain *chain = chain_of(handle);
    EXPECT(chain->acquired != -1 && chain->waited);
    chain->released = chain->acquired;
    chain->acquired = -1;
    return XR_SUCCESS;
}

// Copies what was released last, once the GPU has drawn it. The images are colour attachments then, as the binding demands,
// and stay so.
static void take(const Chain *chain, MadePicture *out) {
    if (folder && !wants_pictures) return; // they are large, and each takes a while
    const VkDeviceSize size = (VkDeviceSize)chain->width * chain->height * 4;
    if (out->width != chain->width || out->height != chain->height) {
        free(out->rgba);
        *out = (MadePicture){chain->width, chain->height, malloc(size)};
    }
    const VkBufferCreateInfo buffer_info = {
        .sType = VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, .size = size, .usage = VK_BUFFER_USAGE_TRANSFER_DST_BIT};
    VkBuffer buffer;
    vkCreateBuffer(device, &buffer_info, NULL, &buffer);
    VkMemoryRequirements needs;
    vkGetBufferMemoryRequirements(device, buffer, &needs);
    const VkMemoryAllocateInfo memory_info = {
        .sType = VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO,
        .allocationSize = needs.size,
        .memoryTypeIndex = memory_type(needs.memoryTypeBits, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT |
                                                                 VK_MEMORY_PROPERTY_HOST_CACHED_BIT),
    };
    VkDeviceMemory memory;
    vkAllocateMemory(device, &memory_info, NULL, &memory);
    vkBindBufferMemory(device, buffer, memory, 0);
    const VkCommandPoolCreateInfo pool_info = {.sType = VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO, .queueFamilyIndex = family};
    VkCommandPool pool;
    vkCreateCommandPool(device, &pool_info, NULL, &pool);
    const VkCommandBufferAllocateInfo cmd_info = {
        .sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, .commandPool = pool, .commandBufferCount = 1};
    VkCommandBuffer cmd;
    vkAllocateCommandBuffers(device, &cmd_info, &cmd);
    const VkCommandBufferBeginInfo begin = {.sType = VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO};
    vkBeginCommandBuffer(cmd, &begin);
    VkImageMemoryBarrier barrier = {
        .sType = VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER,
        .srcAccessMask = VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT,
        .dstAccessMask = VK_ACCESS_TRANSFER_READ_BIT,
        .oldLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL,
        .newLayout = VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,
        .srcQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED,
        .dstQueueFamilyIndex = VK_QUEUE_FAMILY_IGNORED,
        .image = chain->images[chain->released],
        .subresourceRange = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1},
    };
    vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT, VK_PIPELINE_STAGE_TRANSFER_BIT, 0, 0, NULL, 0, NULL, 1, &barrier);
    const VkBufferImageCopy copy = {.imageSubresource = {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1},
                                    .imageExtent = {chain->width, chain->height, 1}};
    vkCmdCopyImageToBuffer(cmd, barrier.image, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, buffer, 1, &copy);
    barrier.srcAccessMask = 0;
    barrier.dstAccessMask = VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT;
    barrier.oldLayout = VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL;
    barrier.newLayout = VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL;
    vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_TRANSFER_BIT, VK_PIPELINE_STAGE_ALL_COMMANDS_BIT, 0, 0, NULL, 0, NULL, 1, &barrier);
    vkEndCommandBuffer(cmd);
    const VkSubmitInfo submit = {.sType = VK_STRUCTURE_TYPE_SUBMIT_INFO, .commandBufferCount = 1, .pCommandBuffers = &cmd};
    vkQueueSubmit(queue, 1, &submit, VK_NULL_HANDLE);
    vkQueueWaitIdle(queue);
    void *mapped = NULL;
    vkMapMemory(device, memory, 0, size, 0, &mapped);
    memcpy(out->rgba, mapped, size);
    if (chain->format == VK_FORMAT_B8G8R8A8_SRGB) {
        for (VkDeviceSize i = 0; i < size; i += 4) {
            const uint8_t blue = out->rgba[i];
            out->rgba[i] = out->rgba[i + 2];
            out->rgba[i + 2] = blue;
        }
    }
    vkDestroyCommandPool(device, pool, NULL);
    vkDestroyBuffer(device, buffer, NULL);
    vkFreeMemory(device, memory, NULL);
}

// ---- Frames ----------------------------------------------------------------------------------

static XRAPI_ATTR XrResult XRAPI_CALL WaitFrame(XrSession session, const XrFrameWaitInfo *info, XrFrameState *out) {
    (void)session;
    (void)info;
    EXPECT(atomic_fetch_add(&waiting, 1) == 0);
    EXPECT(atomic_load(&made.is_running));
    while (atomic_load(&made.wait_hangs)) sleep_ns(1000000);
    static int64_t last;
    const int64_t now = clock_ns();
    int64_t next = last + made.period_ns;
    if (next < now) next += (now - next + made.period_ns - 1) / made.period_ns * made.period_ns;
    // Real software wakes the game now and then some ms earlier than as a rule, though the pictures are seen at even times.
    static uint32_t chance;
    chance = chance * 1664525u + 1013904223u;
    const int64_t early = folder && chance >> 28 == 0 ? 4000000 : 0;
    sleep_ns(next - early - now);
    last = next;
    pthread_mutex_lock(&lock);
    waited_time = next + 2 * made.period_ns + CLOCK_OFFSET;
    frame_waited = true;
    out->predictedDisplayTime = waited_time;
    pthread_mutex_unlock(&lock);
    out->predictedDisplayPeriod = made.period_ns;
    out->shouldRender = !atomic_load(&made.is_hidden);
    atomic_fetch_add(&made.waited, 1);
    atomic_fetch_sub(&waiting, 1);
    return atomic_load(&made.is_gone) ? XR_ERROR_SESSION_LOST : XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL BeginFrame(XrSession session, const XrFrameBeginInfo *info) {
    (void)session;
    (void)info;
    check_caller();
    if (is_gone()) return XR_ERROR_SESSION_LOST;
    pthread_mutex_lock(&lock);
    EXPECT(frame_waited && !frame_begun);
    frame_waited = false;
    frame_begun = true;
    begun_time = waited_time;
    pthread_mutex_unlock(&lock);
    atomic_fetch_add(&made.begun, 1);
    return XR_SUCCESS;
}

static const Chain *shown(const XrSwapchainSubImage *part) {
    const Chain *chain = chain_of(part->swapchain);
    EXPECT(chain->released != -1 && chain->acquired == -1);
    EXPECT(part->imageRect.offset.x == 0 && part->imageRect.offset.y == 0 && part->imageArrayIndex == 0);
    EXPECT(part->imageRect.extent.width == (int32_t)chain->width && part->imageRect.extent.height == (int32_t)chain->height);
    return chain;
}

static XRAPI_ATTR XrResult XRAPI_CALL EndFrame(XrSession session, const XrFrameEndInfo *info) {
    (void)session;
    check_caller();
    if (is_gone()) return XR_ERROR_SESSION_LOST;
    EXPECT(frame_begun && info->displayTime == begun_time);
    EXPECT(info->environmentBlendMode == XR_ENVIRONMENT_BLEND_MODE_OPAQUE);
    frame_begun = false;
    if (atomic_load(&made.end_fails) > 0) {
        atomic_fetch_sub(&made.end_fails, 1);
        return XR_ERROR_RUNTIME_FAILURE;
    }
    if (info->layerCount == 0) {
        atomic_fetch_add(&made.empty, 1);
        return XR_SUCCESS;
    }
    EXPECT(!atomic_load(&made.is_hidden));
    const XrCompositionLayerProjection *world = (const XrCompositionLayerProjection *)info->layers[0];
    EXPECT(world->type == XR_TYPE_COMPOSITION_LAYER_PROJECTION && world->viewCount == MADE_EYES && world->space == (XrSpace)1);
    EXPECT(world->layerFlags == 0);
    EXPECT(world->views[0].subImage.swapchain != world->views[1].subImage.swapchain);
    for (uint32_t i = 0; i < MADE_EYES; i++) {
        // The eyes come back as they were given, for this very moment.
        const XrCompositionLayerProjectionView *view = &world->views[i];
        EXPECT(memcmp(&view->fov, &located[i].fov, sizeof view->fov) == 0);
        EXPECT(memcmp(&view->pose.position, &located[i].pose.position, sizeof view->pose.position) == 0);
        EXPECT(looks_like(view->pose.orientation, located[i].pose.orientation));
        take(shown(&view->subImage), &made.pictures[i]);
    }
    EXPECT(located_time == begun_time || atomic_load(&made.is_blind) || atomic_load(&made.is_lost));
    made.has_pane = info->layerCount == 2;
    if (made.has_pane) {
        const XrCompositionLayerQuad *pane = (const XrCompositionLayerQuad *)info->layers[1];
        EXPECT(pane->type == XR_TYPE_COMPOSITION_LAYER_QUAD && pane->space == (XrSpace)1);
        EXPECT(pane->eyeVisibility == XR_EYE_VISIBILITY_BOTH);
        EXPECT(pane->layerFlags == XR_COMPOSITION_LAYER_BLEND_TEXTURE_SOURCE_ALPHA_BIT);
        memcpy(made.pane_at, &pane->pose.position, sizeof made.pane_at);
        memcpy(made.pane_turn, &pane->pose.orientation, sizeof made.pane_turn);
        memcpy(made.pane_size, &pane->size, sizeof made.pane_size);
        take(shown(&pane->subImage), &made.pictures[MADE_PANE_AT]);
    }
    if (folder && wants_pictures) {
        wants_pictures = false;
        write_picture("left.pam", &made.pictures[0]);
        write_picture("right.pam", &made.pictures[1]);
        if (made.has_pane) write_picture("pane.pam", &made.pictures[MADE_PANE_AT]);
    }
    atomic_fetch_add(&made.full, 1);
    return XR_SUCCESS;
}

static XRAPI_ATTR XrResult XRAPI_CALL ConvertTimeToTimespecTimeKHR(XrInstance instance, XrTime time, struct timespec *out) {
    (void)instance;
    check_caller();
    EXPECT(!told_gone);
    out->tv_sec = (time - CLOCK_OFFSET) / 1000000000;
    out->tv_nsec = (time - CLOCK_OFFSET) % 1000000000;
    return XR_SUCCESS;
}

// ---- The loader's way in ---------------------------------------------------------------------

static XRAPI_ATTR XrResult XRAPI_CALL GetInstanceProcAddr(XrInstance instance, const char *name, PFN_xrVoidFunction *out) {
    (void)instance;
#define HAS(function)                                                                                                         \
    if (strcmp(name, "xr" #function) == 0) {                                                                                  \
        *out = (PFN_xrVoidFunction)function;                                                                                  \
        return XR_SUCCESS;                                                                                                    \
    }
    HAS(GetInstanceProcAddr) HAS(EnumerateInstanceExtensionProperties) HAS(CreateInstance) HAS(DestroyInstance)
    HAS(GetInstanceProperties) HAS(ResultToString) HAS(PollEvent) HAS(GetSystem) HAS(GetSystemProperties)
    HAS(EnumerateViewConfigurationViews) HAS(EnumerateEnvironmentBlendModes) HAS(GetVulkanGraphicsRequirements2KHR)
    HAS(CreateVulkanInstanceKHR) HAS(GetVulkanGraphicsDevice2KHR) HAS(CreateVulkanDeviceKHR) HAS(CreateSession)
    HAS(DestroySession) HAS(BeginSession) HAS(EndSession) HAS(CreateReferenceSpace) HAS(LocateViews)
    HAS(EnumerateSwapchainFormats) HAS(CreateSwapchain) HAS(DestroySwapchain) HAS(EnumerateSwapchainImages)
    HAS(AcquireSwapchainImage) HAS(WaitSwapchainImage) HAS(ReleaseSwapchainImage) HAS(WaitFrame) HAS(BeginFrame) HAS(EndFrame)
    HAS(ConvertTimeToTimespecTimeKHR)
    *out = NULL;
    return XR_ERROR_FUNCTION_UNSUPPORTED;
}

__attribute__((visibility("default"))) XRAPI_ATTR XrResult XRAPI_CALL
xrNegotiateLoaderRuntimeInterface(const XrNegotiateLoaderInfo *info, XrNegotiateRuntimeRequest *out);
__attribute__((visibility("default"))) XRAPI_ATTR XrResult XRAPI_CALL
xrNegotiateLoaderRuntimeInterface(const XrNegotiateLoaderInfo *info, XrNegotiateRuntimeRequest *out) {
    (void)info;
    out->runtimeInterfaceVersion = XR_CURRENT_LOADER_RUNTIME_VERSION;
    out->runtimeApiVersion = XR_MAKE_VERSION(1, 0, 34);
    out->getInstanceProcAddr = GetInstanceProcAddr;
    return XR_SUCCESS;
}
