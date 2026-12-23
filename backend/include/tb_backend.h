// The interface between Trailbrake's Rattle code and its C backend.
//
// Rattle declares every function here as `safe`, so its proofs assume that each one is safe for ANY
// arguments on ANY thread. The game also needs every call to return soon. The backend therefore has to:
//   - check every handle, count, enum value and float before use, and return an error code;
//   - return TB_ERR_THREAD if called from a thread other than the one that called tb_init;
//   - return TB_ERR_STATE if called before tb_init, or after tb_shutdown;
//   - never keep a pointer that it was given, never call back, and never call exit or abort.
//
// Only fixed-width numbers, handles, slices, and structs of those cross. A slice is an address and a
// length. The address of an empty slice may be anything, so test the length first. No struct has
// padding, so that every byte of one is always initialised. Matrices are column-major. World space
// is right-handed, x forward, y left, z up, in metres and relative to the camera.
#ifndef TB_BACKEND_H
#define TB_BACKEND_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

// Results. Functions that give a handle or a count return it as a value >= 0.
#define TB_OK 0
#define TB_ERR_STATE (-1)      // not initialised, or in the wrong state for this call
#define TB_ERR_THREAD (-2)     // not the thread that called tb_init
#define TB_ERR_ARGUMENT (-3)   // a bad handle, size, enum value or a float that is not finite
#define TB_ERR_LIMIT (-4)      // a fixed limit is reached
#define TB_ERR_PLATFORM (-5)   // SDL failed; details are on standard error
#define TB_ERR_GRAPHICS (-6)   // Vulkan failed; details are on standard error
#define TB_ERR_DEVICE_LOST (-7)
#define TB_ERR_FILE (-8)       // a shader file is missing or malformed
#define TB_SKIPPED 1           // tb_frame_draw: nothing was presented, which is normal; see there

// TbConfig.flags
#define TB_INIT_VALIDATION 1u  // enable VK_LAYER_KHRONOS_validation; fail if it is missing
#define TB_INIT_HEADLESS 2u    // no window; only tb_draw_offscreen works
#define TB_INIT_NO_AUDIO 4u    // the two functions for sound return TB_ERR_STATE
#define TB_INIT_VSYNC 8u
#define TB_INIT_FULLSCREEN 16u  // the window covers the monitor, and has its size only once it no longer does

typedef struct TbConfig {
    uint32_t width;    // of the window, in pixels: 1 to 16384
    uint32_t height;
    uint32_t flags;    // TB_INIT_*
    uint32_t audio_rate; // samples per second: 8000 to 192000
} TbConfig;

// Opens everything. `title` and `shader_dir` are UTF-8 without a terminating zero. At most once per process.
// Without an audio device it succeeds, prints a line on standard error, and the game is silent.
int32_t tb_init(const TbConfig *config, const uint8_t *title, size_t title_len,
                const uint8_t *shader_dir, size_t shader_dir_len);
// Waits for the GPU, then frees everything.
int32_t tb_shutdown(void);

// ---- Window and input ------------------------------------------------------------------------

#define TB_EVENT_QUIT 1u
#define TB_EVENT_RESIZED 2u        // a, b: new size in pixels
#define TB_EVENT_FOCUS 3u          // a: 1 gained, 0 lost
#define TB_EVENT_MINIMISED 4u      // a: 1 minimised, 0 restored
#define TB_EVENT_KEY 5u            // a: SDL scancode, b: 1 down, 0 up (repeats are dropped)
#define TB_EVENT_MOUSE_MOVE 6u     // x, y: relative motion in pixels, or in the mouse's own steps while captured;
                                   // a, b: the pointer's place in the window, in pixels; no meaning while captured
#define TB_EVENT_MOUSE_BUTTON 7u   // a: SDL button, b: 1 down, 0 up; x, y: the place, whole pixels
#define TB_EVENT_MOUSE_WHEEL 8u    // x, y
#define TB_EVENT_PAD_ADDED 9u      // device, a: TB_PAD_*
#define TB_EVENT_PAD_REMOVED 10u   // device
#define TB_EVENT_PAD_BUTTON 11u    // device, a: SDL_GamepadButton, b: 1 down, 0 up
#define TB_EVENT_PAD_AXIS 12u      // device, a: SDL_GamepadAxis, x: -1 to 1, or 0 to 1 for a trigger
#define TB_EVENT_FULLSCREEN 13u    // a: 1 the window covers the monitor, 0 it no longer does

// What the buttons of a pad are called.
#define TB_PAD_XBOX 0              // A, B, X and Y; also for a pad that SDL doesn't know
#define TB_PAD_PLAYSTATION 1       // cross, circle, square and triangle

typedef struct TbEvent {
    uint64_t time_ns; // SDL's clock, which starts near tb_init
    uint32_t kind;    // TB_EVENT_*
    uint32_t device;  // gamepad id, or 0
    int32_t a;
    int32_t b;
    float x;
    float y;
} TbEvent;

// Fills `out` with pending events and returns how many. Call again while it returns `out_len`.
int32_t tb_poll_events(TbEvent *out, size_t out_len);
// Strengths are 0 to 1. TB_ERR_ARGUMENT if there is no such pad; TB_ERR_PLATFORM if it can't rumble.
int32_t tb_pad_rumble(uint32_t device, float low, float high, uint32_t duration_ms);
// These four ask the window system, which may take a while or not do it. TB_ERR_STATE without a window.
// Sizes are in pixels, 1 to 16384. TB_EVENT_RESIZED tells the real one: it can be a pixel off on a scaled
// monitor, and a tiled window keeps its own. The user can't resize the window until a tb_poll_events that
// comes a quarter of a second after the request.
int32_t tb_window_set_size(uint32_t width, uint32_t height);
int32_t tb_window_minimise(void);
int32_t tb_window_restore(void);
// Covers the monitor, or goes back to a window if `on` is 0. TB_EVENT_FULLSCREEN tells what became of it.
int32_t tb_window_set_fullscreen(uint32_t on);

#define TB_MOUSE_SHOWN 0u    // also after tb_init
#define TB_MOUSE_HIDDEN 1u   // no pointer above the window, which it can leave
// The pointer is hidden and stays in the window, and TB_EVENT_MOUSE_MOVE never stops at an edge. The window system lets
// go of the pointer while the window doesn't have the focus.
#define TB_MOUSE_CAPTURED 2u
int32_t tb_mouse_mode(uint32_t mode); // TB_MOUSE_*

// What the player's keyboard layout calls a key, such as "Z" for SDL's scancode of Y on a German keyboard. Writes UTF-8
// without a terminating zero and returns its length: 0 if the key has no name. TB_ERR_LIMIT if it doesn't fit.
// TB_ERR_STATE without a window.
int32_t tb_key_name(uint32_t scancode, uint8_t *out, size_t out_len);

typedef struct TbStats {
    uint64_t frames;             // presented
    uint64_t skipped_frames;
    uint64_t swapchains_created; // 1 after tb_init with a window
    uint64_t validation_errors;  // see tb_debug_provoke_validation
    uint64_t audio_underruns;
    uint32_t width;              // of the swapchain, or 0
    uint32_t height;
} TbStats;

int32_t tb_stats(TbStats *out);

// ---- Drawing ---------------------------------------------------------------------------------

typedef struct TbVertex {
    float position[3];
    float normal[3]; // of length 0: only the ambient light reaches it
    float colour[4]; // linear RGBA
} TbVertex;

typedef struct TbLineVertex {
    float position[3];
    float colour[4];
} TbLineVertex;

// TbDraw.flags
//
// A shadow takes light from the meshes and lines behind it, and leaves their colours as they are. Of its own colour
// only alpha counts: how much of the light it takes, 0 to 1. Where several lie on each other, whether in one mesh or in
// many, the strongest counts and the others don't. Shadows hide nothing, and they need clear_colour[3] to be 1.
#define TB_DRAW_SHADOW 1u
#define TB_DRAW_CLEAR 2u // the camera's haze leaves it as it is, such as the sky

typedef struct TbDraw {
    float transform[16]; // model to camera-relative world
    float tint[4];       // multiplies the vertex colour
    int32_t mesh;
    uint32_t flags;      // TB_DRAW_*
} TbDraw;

// A screen-space rectangle for the HUD, in pixels from the top left. Texture 0 is plain white.
typedef struct TbQuad {
    float x, y, w, h;
    float u0, v0, u1, v1;
    float colour[4];
    int32_t texture;
    uint32_t flags; // 0
} TbQuad;

typedef struct TbCamera {
    float view_projection[16]; // to Vulkan clip space: y down, depth 0 (far) to 1 (near), reversed
    float sun_direction[3];    // towards the sun, unit length
    float ambient;             // 0 to 1
    float clear_colour[4];
    float haze_colour[3];      // linear RGB, each 0 to 1; in front of meshes and lines, and not of clear_colour
    float haze_density;        // 0 to 1 per metre: of the light from d metres away, exp(-d * density) gets through
} TbCamera;

// Copies the data. Returns a handle. `indices` are triangles; each has to be below `vertex_count`.
int32_t tb_mesh_create(const TbVertex *vertices, size_t vertex_count,
                       const uint32_t *indices, size_t index_count);
int32_t tb_mesh_destroy(int32_t mesh);
// `rgba` has width * height * 4 bytes, sRGB. Returns a handle above 0.
int32_t tb_texture_create(uint32_t width, uint32_t height, const uint8_t *rgba, size_t rgba_len);
int32_t tb_texture_destroy(int32_t texture);

// Draws and presents one frame: the meshes, then the lines, the shadows and the quads. Returns TB_OK, TB_SKIPPED or an error. Recreates the swapchain itself.
//
// TB_SKIPPED means that nothing was presented, and that the next call tries again. There are two kinds:
//   - The window has no area, or is minimised, hidden, or suspended by the compositor. The call returns at
//     once, also with TB_INIT_VSYNC, so a loop that only draws has to sleep, or it uses all of a CPU core.
//   - The compositor or the GPU didn't answer in time, mostly because the window is on a workspace that isn't
//     shown. The call took about 0.1 s, or 1 s if it was the GPU.
//
// With TB_INIT_VSYNC, a call waits until the last frame is on the screen, so frames come at the display's
// rate. Without it, they come as fast as the GPU draws them. Call tb_frame_wait first to have that wait
// before the input is read.
int32_t tb_frame_draw(const TbCamera *camera, const TbDraw *draws, size_t draw_count,
                      const TbLineVertex *lines, size_t line_vertex_count,
                      const TbQuad *quads, size_t quad_count);
// Waits for the moment to begin a frame, as tb_frame_draw does otherwise; the next tb_frame_draw then doesn't.
// So the order is: wait, poll, draw. The picture is then as fresh as it can be. Returns TB_OK, an error, or
// TB_SKIPPED for the same reasons and after the same times as tb_frame_draw. Draw also after TB_SKIPPED, since
// only a new frame shows whether the window is visible again.
int32_t tb_frame_wait(void);
// The same scene into an image of the given size. Fills `rgba` (width * height * 4 bytes, sRGB, top
// row first). Works with TB_INIT_HEADLESS and while the window is minimised.
int32_t tb_draw_offscreen(uint32_t width, uint32_t height, const TbCamera *camera,
                          const TbDraw *draws, size_t draw_count,
                          const TbLineVertex *lines, size_t line_vertex_count,
                          const TbQuad *quads, size_t quad_count,
                          uint8_t *rgba, size_t rgba_len);
// Makes one harmless invalid Vulkan call, so that a test can see that validation is on. Returns
// TB_ERR_STATE without TB_INIT_VALIDATION. The caller checks TbStats.validation_errors.
int32_t tb_debug_provoke_validation(void);

// ---- Audio -----------------------------------------------------------------------------------

// Queues mono samples from -1 to 1, which are clamped; one that is not finite counts as 0. Queues all or
// none: TB_ERR_LIMIT if more than two seconds would wait. Without an audio device it drops them: TB_OK.
int32_t tb_audio_push(const float *samples, size_t count);
// Samples that are queued and not yet played, or an error. Always 0 without an audio device, so never push in
// a loop until enough are queued: it would not end.
int32_t tb_audio_queued(void);

#ifdef __cplusplus
}
#endif
#endif
