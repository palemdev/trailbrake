// Private to gfx*.c: the state of the Vulkan part, and what its files call from one another.
//
//   gfx.c            init, shutdown, statistics
//   gfx_device.c     instance, validation, device, queue, submitting and waiting
//   gfx_memory.c     memory allocator, buffers, images
//   gfx_slot.c       handles with a generation; no Vulkan
//   gfx_resource.c   meshes, textures, uploads
//   gfx_images.c     the images that surfaces and leaves are made of
//   gfx_shader.c     SPIR-V files
//   gfx_pipeline.c   pipelines and their layout
//   gfx_swapchain.c  surface and swapchain
//   gfx_shadow.c     the shadow maps
//   gfx_quality.c    the level of quality, and the size at which the world is drawn
//   gfx_photo.c      what the quality "photo" makes of the world's light
//   gfx_render.c     recording a scene, window frames, a headset's frames, offscreen images
//   vr.c             the way to a headset
//
// How the GPU is synchronised: everything goes to one queue. Each submission signals the next value,
// its serial, of one timeline semaphore. Something the GPU may still use is freed when the serial of
// the last submission before its destruction is complete. No submission waits for the compositor: an
// image is acquired with a fence, which the CPU waits for with a timeout. So a hidden window, for which
// the compositor gives no images, can never stall the queue.
//
// How frames are paced: never by VK_PRESENT_MODE_FIFO_KHR on Wayland. If the compositor has no
// wp_fifo_v1, as sway 1.12, NVIDIA's vkQueuePresentKHR (620.85) waits there without a timeout for the
// frame callback of the last frame, which never comes once the window is hidden or on a workspace that
// isn't shown. A mailbox swapchain never waits in a present. With vsync, a frame then waits until the
// last one is on the screen, with a timeout. See `pace` in gfx_swapchain.c.
//
// Functions return TB_* codes unless they say otherwise. A function that fails has logged why.
#ifndef TB_GFX_INTERNAL_H
#define TB_GFX_INTERNAL_H

#include "tb_internal.h"
#include <vulkan/vulkan.h>

#define TB_FRAMES_IN_FLIGHT 2u
#define TB_UPLOADS_IN_FLIGHT 8u
#define TB_MAX_MESHES 4096u
#define TB_MAX_TEXTURES 1024u
#define TB_MAX_SWAPCHAIN_IMAGES 16u
#define TB_MAX_RETIRED_CHAINS 4u
#define TB_MAX_VR_IMAGES 8u // in one of a headset's swapchains

#define TB_MS UINT64_C(1000000)
#define TB_ACQUIRE_TIMEOUT (100 * TB_MS)   // for the compositor to hand over an image
#define TB_PACE_TIMEOUT (100 * TB_MS)      // for the compositor to show a frame
#define TB_FRAME_TIMEOUT (1000 * TB_MS)    // for the GPU to finish an earlier frame
#define TB_GPU_TIMEOUT (10000 * TB_MS)     // for the GPU where there is no frame to skip

// ---- Memory ----------------------------------------------------------------------------------

typedef struct TbBlock TbBlock;
typedef struct TbRegion TbRegion;

typedef struct TbAlloc {
    TbBlock *block; // null: nothing allocated
    TbRegion *region;
    VkDeviceMemory memory;
    VkDeviceSize offset;
    void *mapped; // null unless the memory is host visible
} TbAlloc;

typedef struct TbBuffer {
    VkBuffer handle;
    VkDeviceSize size;
    TbAlloc alloc;
} TbBuffer;

typedef struct TbImage {
    VkImage handle;
    VkImageView view;
    TbAlloc alloc;
} TbImage;

typedef enum TbMemory {
    TB_MEMORY_GPU,      // device local if possible, not mapped
    TB_MEMORY_CARD,     // device local or none: what the graphics card draws to is far too slow anywhere else
    TB_MEMORY_UPLOAD,   // the CPU writes it in order
    TB_MEMORY_READBACK, // the CPU reads it
} TbMemory;

// These three leave `out` zeroed on failure. The destroy functions accept a zeroed object and zero it.
int32_t tb_gfx_buffer_create(VkDeviceSize size, VkBufferUsageFlags usage, TbMemory memory, TbBuffer *out);
int32_t tb_gfx_image_create(VkExtent2D extent, VkFormat format, VkSampleCountFlagBits samples,
                            VkImageUsageFlags usage, VkImageAspectFlags aspect, TbMemory memory, TbImage *out);
// The same as an array of `layers` images, whose view shows them all. 0 is one image that is no array.
typedef struct TbLayers {
    VkExtent2D extent;
    uint32_t layers;
    uint32_t levels; // from the full size on, each half as wide as the one before
    VkFormat format;
    VkSampleCountFlagBits samples;
} TbLayers;
int32_t tb_gfx_layers_create(const TbLayers *shape, VkImageUsageFlags usage, VkImageAspectFlags aspect, TbMemory memory,
                             TbImage *out);
void tb_gfx_buffer_destroy(TbBuffer *buffer);
void tb_gfx_image_destroy(TbImage *image);
void tb_gfx_memory_shutdown(void); // frees every block

// ---- Handles ---------------------------------------------------------------------------------

// A handle is kind (bit 30), generation (18 bits, never 0) and index (12 bits). A slot whose
// generations are used up is never used again, so a stale handle can't match a newer object.
#define TB_SLOT_INDEX_BITS 12u
#define TB_SLOT_GENERATION_BITS 18u
#define TB_SLOT_GENERATION_MAX ((1u << TB_SLOT_GENERATION_BITS) - 1u)

typedef enum TbSlotState { TB_SLOT_FREE, TB_SLOT_LIVE, TB_SLOT_DYING } TbSlotState;

typedef struct TbSlot {
    uint64_t serial; // while dying: free once the GPU has completed this
    uint32_t generation;
    TbSlotState state;
} TbSlot;

typedef struct TbSlotTable {
    TbSlot *slots;
    uint32_t count;
    uint32_t kind; // 0 or 1
    uint32_t dying;
} TbSlotTable;

int32_t tb_slot_take(TbSlotTable *table);                           // an index, or -1 if none is free
int32_t tb_slot_handle(const TbSlotTable *table, uint32_t index);   // of a live slot
int32_t tb_slot_find(const TbSlotTable *table, int32_t handle);     // an index, or -1 for a bad handle
void tb_slot_retire(TbSlotTable *table, uint32_t index, uint64_t serial); // the handle is dead at once
void tb_slot_free(TbSlotTable *table, uint32_t index);              // a live or dying slot

// ---- State -----------------------------------------------------------------------------------

// What a scene shows the world through, each with a light of its own.
typedef enum TbView { TB_VIEW_MAIN, TB_VIEW_MIRROR, TB_VIEW_LEFT_EYE, TB_VIEW_RIGHT_EYE, TB_VIEW_COUNT } TbView;

// A command buffer that is recorded again after the GPU has finished it, and buffers of the same life.
typedef struct TbContext {
    VkCommandPool pool;
    VkCommandBuffer cmd;
    uint64_t serial; // of its last submission
    TbBuffer stream; // draws, lines, quads, and the mirror's and the sides' draws of a frame, or the staging buffer of an upload
    TbBuffer block; // a TbFrameBlock for each view; null for uploads, as the next two
    VkDescriptorSet block_sets[TB_VIEW_COUNT]; // belong to frame_pool
    bool is_dark[TB_VIEW_COUNT]; // whether any lamp shines there
    VkQueryPool marks; // null for uploads, and if the GPU has no clock
    bool marked;       // its last submission wrote all marks, and nobody has read them
} TbContext;

// Moments at which the GPU has finished all that came before.
typedef enum TbMark {
    TB_MARK_START,
    TB_MARK_SHADOWS,
    TB_MARK_WORLD,
    TB_MARK_END,
    TB_MARK_COUNT
} TbMark;

// See TbStats.
typedef struct TbTimes {
    uint64_t images;
    uint32_t image, world, shadows, display;
} TbTimes;

// What tb_gfx.photo makes its last passes with, one after another. See gfx_photo.c.
#define TB_WIDE_FORMAT VK_FORMAT_R16G16B16A16_SFLOAT // of the world
#define TB_GLOW_FORMAT VK_FORMAT_B10G11R11_UFLOAT_PACK32
#define TB_SHADE_FORMAT VK_FORMAT_R16G16_SFLOAT
#define TB_GLOWS 6u
#define TB_SHADES 2u
#define TB_PHOTO_STEPS 6u

typedef struct TbStepImage {
    TbImage image;
    VkExtent2D extent;
    VkDescriptorSet set; // to read it
} TbStepImage;

typedef struct TbPhotoImages {
    TbStepImage glows[TB_GLOWS], shades[TB_SHADES];
    VkDescriptorSet set; // to read the world, its depths, the shade and the glow
} TbPhotoImages;

// The images besides the final one that a scene is drawn with.
typedef struct TbAttachments {
    VkExtent2D extent; // of the world, which is smaller than the final image if the scale is below 100
    TbImage colour;    // multisampled; null if the device has no 4x MSAA
    TbImage depth;
    TbImage world;     // null at a scale of 100, where the world goes straight into the final image
    VkDescriptorSet world_set; // to read it
    bool is_photo;             // `colour` and `depth` are kept after the world, for the next one
    TbPhotoImages photo;
} TbAttachments;

// Where a picture is drawn.
typedef struct TbTarget {
    VkImage image;
    VkImageView view;
    VkExtent2D extent;
    const TbAttachments *attachments;
} TbTarget;

typedef struct TbMaps {
    TbImage image; // one layer for each map
    VkImageView layers[TB_SHADOW_MAPS];
    uint32_t side; // in texels; 0: there are none
} TbMaps;

// TB_QUALITY_* and a percentage. In what the caller asked for, 0 is "automatic".
typedef struct TbSettings {
    uint32_t quality, scale;
} TbSettings;

// What a TB_QUALITY_* means.
typedef struct TbLevel {
    uint32_t map_side;
    uint32_t map_mask;    // bit i: map i is there
    uint32_t map_samples; // in a row; a shadow's edge takes the square of it
    bool grain;
} TbLevel;

// The glass before a headset's eyes, as an image that they see in the world.
typedef struct TbPane {
    TbImage image;
    VkExtent2D extent;
    TbAttachments attachments;
    VkDescriptorSet set; // to read it
} TbPane;

// Everything of one offscreen image. It is only kept if the GPU didn't finish in time.
typedef struct TbOffscreen {
    TbContext context;
    TbImage image;
    TbImage second; // the right eye's, only for a headset
    TbAttachments attachments;
    TbPane pane;    // the same
    TbBuffer readback;
} TbOffscreen;

typedef struct TbMesh {
    TbBuffer buffer; // vertices, then indices
    VkDeviceSize index_offset;
    uint32_t index_count;
} TbMesh;

typedef struct TbTexture {
    TbImage image;
    VkDescriptorSet set; // belongs to the slot for good, and is rewritten for each new texture
} TbTexture;

typedef struct TbChain {
    VkSwapchainKHR handle; // null: there is none
    VkExtent2D extent;
    uint32_t image_count;
    VkImage images[TB_MAX_SWAPCHAIN_IMAGES];
    VkImageView views[TB_MAX_SWAPCHAIN_IMAGES];
    VkSemaphore rendered[TB_MAX_SWAPCHAIN_IMAGES]; // presenting image i waits for rendered[i]
    VkFence presented[TB_MAX_SWAPCHAIN_IMAGES];    // null without swapchain maintenance
    bool presenting[TB_MAX_SWAPCHAIN_IMAGES];      // presented[i] will be signalled
    TbAttachments attachments;
    VkFence acquired;
    bool holding;           // `image` is acquired and not yet presented
    bool acquiring;         // `acquired` will be signalled
    uint32_t image;
    uint64_t last_id;       // with present_wait: the id of the last presentation, counted from 1
    uint64_t awaited_id;    // and the last one that was waited for
    bool accept_suboptimal; // a new swapchain didn't help, so don't try again until the window changes
    uint64_t serial;        // once retired: its last possible use on the queue
} TbChain;

typedef enum TbShader {
    TB_SHADER_MESH_VERT,
    TB_SHADER_MESH_FRAG,
    TB_SHADER_MAP_VERT,
    TB_SHADER_LEAF_VERT,
    TB_SHADER_LEAF_FRAG,
    TB_SHADER_LINE_VERT,
    TB_SHADER_LINE_FRAG,
    TB_SHADER_QUAD_VERT,
    TB_SHADER_QUAD_FRAG,
    TB_SHADER_SCREEN_VERT,
    TB_SHADER_PANE_VERT,
    TB_SHADER_PHOTO_MESH_FRAG,
    TB_SHADER_PHOTO_LEAVES_FRAG,
    TB_SHADER_PHOTO_LINE_FRAG,
    TB_SHADER_PHOTO_LEAF_FRAG,
    TB_SHADER_PHOTO_SHADE_FRAG,
    TB_SHADER_PHOTO_SOFT_FRAG,
    TB_SHADER_PHOTO_FIRST_FRAG,
    TB_SHADER_PHOTO_DOWN_FRAG,
    TB_SHADER_PHOTO_UP_FRAG,
    TB_SHADER_PHOTO_END_FRAG,
    TB_SHADER_COUNT
} TbShader;

// The uniform block of light.glsl.
typedef struct TbFrameBlock {
    float sun[4];
    float sunlight[4];
    float horizon[4];
    float middle[4];
    float zenith[4];
    float glow[4];
    float from_above[4];
    float from_below[4];
    float trees[4];
    float eye[4];
    float maps[TB_SHADOW_MAPS][16];
    float cars[TB_DARK_CARS][16];
    float car_sizes[TB_DARK_CARS][4];
    float texels[4]; // of each map, in m
    // Samples in a row for a shadow's edge, whether there is grain, bit i if map i is there, bit i if images i are.
    float detail[4];
    float viewer[4]; // the eye's place, from the camera's
    float land[4];
    float clouds[4];
    float wet[4]; // how wet the ground is, and how much of the land far away haze hides
    float puddles[TB_PUDDLES][4];
    float puddle_depths[TB_PUDDLES];
    float lamps[4];
    float pools[4];      // the last is the lanterns' shine
    float pool_place[4]; // the last is the stars'
    float inside[4];     // the first one counts. The second one is 1 if there is a photographed sky, and the third TbLight.wear
    float rain[4];
    float place[4];      // the camera's in the world, and TbLight.scans
    float spare[48]; // see the assertion in gfx_pipeline.c
} TbFrameBlock;

typedef enum TbPipeline {
    TB_PIPELINE_MESH,
    TB_PIPELINE_GHOST_DEPTH, // its nearest surfaces, before TB_PIPELINE_GHOST draws just those
    TB_PIPELINE_GHOST,
    TB_PIPELINE_GLASS,
    TB_PIPELINE_LINE,
    TB_PIPELINE_LEAVES,
    TB_PIPELINE_MAP,
    TB_PIPELINE_MAP_LEAVES,
    TB_PIPELINE_SCREEN, // the smaller world over the whole image
    TB_PIPELINE_QUAD,
    TB_PIPELINE_PANE, // an image that stands in the world, over all that is there
    TB_PIPELINE_COUNT
} TbPipeline;

// Of the quality "photo". All null until somebody wants it.
typedef struct TbPhoto {
    VkDescriptorSetLayout layout;
    VkPipelineLayout pipeline_layout;
    VkDescriptorPool pool;
    VkFormat format; // that `steps` end with
    VkPipeline steps[TB_PHOTO_STEPS];
    VkPipeline world[2][TB_PIPELINE_COUNT]; // in place of TbGfx.pipelines and dark_pipelines
} TbPhoto;

typedef struct TbGfx {
    bool initialised;
    _Atomic bool lost; // the device is lost: only shutdown works. The thread that makes the photo's pipelines may say so
    bool validation;
    bool vsync;
    SDL_Window *window; // null: headless

    VkInstance instance;
    VkDebugUtilsMessengerEXT messenger;
    VkSurfaceKHR surface;
    VkPhysicalDevice physical;
    VkPhysicalDeviceLimits limits;
    bool is_discrete; // a card of its own, with memory of its own
    VkPhysicalDeviceMemoryProperties memory;
    VkSampleCountFlagBits samples;
    bool surface_maintenance; // the instance extensions that swapchain maintenance needs
    bool swapchain_maintenance;
    bool packed_images; // it reads BC7 and BC5, and filters along a slope
    bool present_wait;
    PFN_vkWaitForPresentKHR wait_for_present; // if present_wait
    VkDevice device;
    uint32_t queue_family;
    uint64_t clock_mask; // the bits of a mark that count; 0 if the GPU has no clock
    VkQueue queue;
    VkSemaphore timeline;
    uint64_t submitted; // serial of the last submission

    TbBlock *blocks;

    TbContext frames[TB_FRAMES_IN_FLIGHT];
    uint32_t frame;
    TbContext uploads[TB_UPLOADS_IN_FLIGHT];
    uint32_t upload;
    TbOffscreen offscreen;

    VkShaderModule shaders[TB_SHADER_COUNT];
    VkSampler sampler;
    VkDescriptorSetLayout set_layout;
    VkDescriptorPool set_pool;
    VkDescriptorSetLayout frame_layout; // set 1: what is the same for a whole image
    VkDescriptorPool frame_pool;
    VkDescriptorPool world_pool; // for TbAttachments.world_set
    TbMaps maps;
    TbImage images[TB_IMAGE_KINDS]; // null: there are none of this kind
    TbImage no_image;
    VkSampler image_samplers[TB_QUALITY_PHOTO + 1];
    VkSampler sky_sampler;
    VkSampler map_sampler; // compares a depth with a map's
    TbSettings asked, used;
    TbSettings refused; // what was wanted when the memory didn't do
    VkPipelineLayout pipeline_layout;
    VkFormat format; // of what the pipelines draw into: 8-bit sRGB, as BGRA or RGBA
    VkPipeline pipelines[TB_PIPELINE_COUNT];
    VkPipeline dark_pipelines[TB_PIPELINE_COUNT]; // of those that shade the world, for when lamps shine; null for the others
    bool is_dark; // of the view that is being recorded
    TbPhoto photo;

    TbSlotTable mesh_slots;
    TbSlotTable texture_slots;
    TbSlot mesh_slot_storage[TB_MAX_MESHES];
    TbSlot texture_slot_storage[TB_MAX_TEXTURES];
    TbMesh meshes[TB_MAX_MESHES];
    TbTexture textures[TB_MAX_TEXTURES];
    TbTexture white; // texture 0

    TbChain chain;
    TbChain retired[TB_MAX_RETIRED_CHAINS]; // oldest first
    uint32_t retired_count;
    uint64_t last_present; // SDL's clock
    bool paced;            // tb_frame_wait has waited for the next frame already
    uint64_t slow_until;   // until then, frames needn't be on the screen after one refresh
    bool window_changed; // compare the size of the window with the swapchain
    bool chain_stale;    // make a new swapchain
    bool surface_lost;   // make a new surface
    bool surface_loss_logged; // since the last frame that was presented

    uint64_t frames_presented;
    uint64_t frames_skipped;
    uint64_t chains_created;
    TbTimes times;
} TbGfx;

extern TbGfx tb_gfx;

// ---- Device ----------------------------------------------------------------------------------

int32_t tb_gfx_device_init(void); // instance, surface, device, timeline and contexts
void tb_gfx_device_shutdown(bool is_free); // or else device and instance stay, since somebody else may still use them
uint64_t tb_gfx_validation_errors(void);
void tb_gfx_validation_reset(void);

// Logs a failed call and returns the code for it. Notes a lost device.
int32_t tb_gfx_fail(VkResult result, const char *what);

bool tb_gfx_is_complete(uint64_t serial);
// TB_OK, TB_SKIPPED if the time is up, or an error.
int32_t tb_gfx_wait(uint64_t serial, uint64_t timeout_ns);

// Waits until the GPU has finished the context, then starts recording. TB_SKIPPED if the time is up.
int32_t tb_gfx_context_begin(TbContext *context, uint64_t timeout_ns);
// `signal` may be null. A context that fails to submit may be begun again.
int32_t tb_gfx_context_submit(TbContext *context, VkSemaphore signal);
// Once for each mark, in their order. TB_MARK_START has to be outside of a rendering.
void tb_gfx_context_mark(const TbContext *context, TbMark mark);
// Takes the times of the last submission, if the GPU has finished it. A failure only costs these times.
void tb_gfx_context_times(TbContext *context);

typedef struct TbImageBarrier {
    VkImage image;
    VkImageAspectFlags aspect;
    VkImageLayout from, to;
    VkPipelineStageFlags2 before, after;
    VkAccessFlags2 before_access, after_access;
} TbImageBarrier;
void tb_gfx_image_barrier(VkCommandBuffer cmd, const TbImageBarrier *barrier);

// ---- Resources, shaders, pipelines -----------------------------------------------------------

int32_t tb_gfx_resource_init(void); // slots and the white texture
void tb_gfx_resource_shutdown(void);
void tb_gfx_resource_collect(void); // frees what the GPU no longer uses
const TbMesh *tb_gfx_mesh_find(int32_t handle);       // null for a bad handle
const TbTexture *tb_gfx_texture_find(int32_t handle); // null for a bad handle

int32_t tb_gfx_upload_begin(VkDeviceSize size, TbContext **out); // starts recording, with a mapped buffer of this size
int32_t tb_gfx_upload_submit(TbContext *upload);

#define TB_IMAGES_BINDING 2u // of the first kind, in frame_layout
#define TB_SCANS_BINDING (TB_IMAGES_BINDING + TB_IMAGE_KINDS) // TB_IMAGES_PLANTS again, with the sharp sampler
int32_t tb_gfx_images_init(void);
void tb_gfx_images_shutdown(void);
uint32_t tb_gfx_images_mask(void); // bit i: there are images of kind i
void tb_gfx_images_bind(VkDescriptorSet set);

int32_t tb_gfx_shaders_load(const char *shader_dir);
// Is this a complete SPIR-V module with an entry point `main` for the given execution model? It checks
// the header and the instruction framing, which catches a foreign or cut-off file. It doesn't check
// what the instructions mean.
bool tb_gfx_spirv_valid(const uint32_t *words, size_t count, uint32_t model);

int32_t tb_gfx_pipeline_init(void); // samplers, layouts, shadow maps, and the contexts' uniform blocks
int32_t tb_gfx_pipeline_set_format(VkFormat format); // makes the pipelines if the format is new
// Those that draw the world and the shadow maps, for TbPhoto: by day, and with lamps. A failure may leave some.
int32_t tb_gfx_pipelines_for_photo(VkPipeline out[2][TB_PIPELINE_COUNT]);
// What draws now, by quality and light.
VkPipeline tb_gfx_pipeline_now(TbPipeline pipeline);
void tb_gfx_pipeline_shutdown(void);

int32_t tb_gfx_photo_prepare(void); // makes what is missing for the present format
bool tb_gfx_photo_is_ready(void);
bool tb_gfx_photo_has_failed(void);
int32_t tb_gfx_photo_advance(void); // the same beside the frames: call it for each, until it is ready or has failed
void tb_gfx_photo_forget(void);     // a failure, so that it tries again
void tb_gfx_photo_settle(void);     // waits for what is being made
void tb_gfx_photo_abandon(void);    // the same, but it stops half way
int32_t tb_gfx_photo_go_on(void);   // TB_SKIPPED if nobody waits any more for what is being made
void tb_gfx_photo_shutdown(void);
int32_t tb_gfx_photo_images_create(TbAttachments *attachments, TbMemory memory); // a failure may leave some
void tb_gfx_photo_images_destroy(TbPhotoImages *images);
void tb_gfx_photo_record(VkCommandBuffer cmd, const TbAttachments *attachments, const float view_projection[16], bool has_shade,
                         bool is_photo, VkImageView out);

// ---- Swapchain and rendering -----------------------------------------------------------------

// A descriptor set of its own to read an image with, from world_pool.
int32_t tb_gfx_image_set_create(VkImageView view, VkDescriptorSet *out);
int32_t tb_gfx_attachments_create(VkExtent2D extent, TbMemory memory, TbAttachments *out);
void tb_gfx_attachments_destroy(TbAttachments *attachments);

int32_t tb_gfx_map_sampler_create(void);
int32_t tb_gfx_maps_create(uint32_t side, TbMaps *out); // a failure leaves it zeroed
void tb_gfx_maps_destroy(TbMaps *maps);
void tb_gfx_frame_bind(void); // makes the contexts read tb_gfx.maps and tb_gfx.images, while the GPU uses none of them
// Draws all maps, and leaves them ready to be read by fragment shaders. Not inside of a rendering.
// How much of a map's width, which is 2, a metre is. 0 for a map that isn't there.
double tb_gfx_map_per_metre(const TbLight *light, uint32_t map);
// Bit i: map i is there, by both the level and the light.
uint32_t tb_gfx_map_mask(const TbLight *light);
void tb_gfx_maps_record(const TbContext *context, const TbScene *scene);
// Which of a scene's draws: from `from` until before `to`, those whose flags, as far as they are in `mask`, are `wanted`.
typedef struct TbWhich {
    size_t from, to;
    uint32_t mask, wanted;
} TbWhich;
// `stream` has all of `draws` from `at` on.
void tb_gfx_record_draws(VkCommandBuffer cmd, VkBuffer stream, VkDeviceSize at, const TbDraw *draws, TbPipeline pipeline,
                         TbWhich which);

void tb_gfx_offscreen_free(void); // all but the context

// ---- Quality ---------------------------------------------------------------------------------

const TbLevel *tb_gfx_level(void);
bool tb_gfx_is_photo(void); // the level in use
TbMemory tb_gfx_level_memory(void); // for the images whose size depends on the settings         // the one in use
TbSettings tb_gfx_settings_wanted(void);   // as asked, with numbers in place of "automatic"
bool tb_gfx_settings_lack_memory(void);
VkExtent2D tb_gfx_world_extent(VkExtent2D extent); // for a final image of this size
int32_t tb_gfx_settings_init(void);        // with the shadow maps
// Before an image is recorded. TB_SKIPPED if the GPU doesn't finish in time what is under way.
int32_t tb_gfx_settings_apply(void);
// Goes at least one level down, for want of memory. TB_ERR_GRAPHICS if there is none that works.
int32_t tb_gfx_settings_lower(void);

int32_t tb_gfx_surface_create(void);
int32_t tb_gfx_surface_format(VkFormat *out);
// Makes `chain` ready with an acquired image, and sets up a swapchain if needed. TB_SKIPPED if there is
// nothing to draw to.
int32_t tb_gfx_chain_acquire(void);
// The same for a window beside a headset: it doesn't wait for an image, and never makes the headset wait for long.
int32_t tb_gfx_chain_acquire_free(void);
int32_t tb_gfx_chain_wait(void);
int32_t tb_gfx_chain_present(void); // the acquired image. TB_SKIPPED if it was not shown.
void tb_gfx_chain_collect(void);
void tb_gfx_chain_shutdown(void);
int32_t tb_gfx_chain_init(void); // a first swapchain, if the window has an area

// ---- Headset ---------------------------------------------------------------------------------

// In ms, and only a test changes them.
typedef struct TbVrLimits {
    uint32_t answer_ms; // for the headset's software to answer at the start
    uint32_t lost_ms;   // without asking for an image, until it counts as lost
} TbVrLimits;
extern TbVrLimits tb_vr_limits;

// Finds the headset, before anything of Vulkan. False if there is none, and tb_vr_state_get knows why.
bool tb_vr_open(void);
bool tb_vr_is_open(void);
void tb_vr_refuse(uint32_t why); // after a shutdown, for what comes without a headset
// Its software makes instance and device, and says which graphics card it has to be: null if it can't.
VkResult tb_vr_create_instance(const VkInstanceCreateInfo *info, VkInstance *out);
VkPhysicalDevice tb_vr_physical_device(void);
VkResult tb_vr_create_device(const VkDeviceCreateInfo *info, VkDevice *out);
int32_t tb_vr_session_create(void);
bool tb_vr_has_format(VkFormat format); // with a session
int32_t tb_vr_images_create(void);      // once the pipelines are there
// Whether it sets the pace. Reads its news first.
bool tb_vr_is_running(void);
int32_t tb_vr_wait(void); // until it wants an image, or TB_SKIPPED
void tb_vr_drop(void);    // ends the frame that was begun, if there is one, with nothing in it

typedef struct TbVrTarget {
    TbTarget eyes[TB_EYES], pane;
    VkDescriptorSet left_set, pane_set; // to read the left eye's image and the pane
} TbVrTarget;
// TB_SKIPPED if the headset wants no image, or has none that is free.
int32_t tb_vr_acquire(const TbHeadset *headset, TbVrTarget *out);
void tb_vr_submitted(const TbHeadset *headset); // hands in the frame, once the GPU has all commands for it
// False if its software hangs. Then neither device nor instance may be destroyed.
bool tb_vr_shutdown(void);

#endif
