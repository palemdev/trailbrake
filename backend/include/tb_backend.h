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

#include "tb_material.h"
#include <stddef.h>
#include <stdint.h>

#define TB_SHADOW_MAPS 4u
#define TB_DARK_CARS 4u // that can have a dark place below them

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
#define TB_EVENT_WHEEL_ADDED 14u   // device; see "Wheels and pedals"
#define TB_EVENT_WHEEL_REMOVED 15u // device
#define TB_EVENT_WHEEL_BUTTON 16u  // device, a: button, below TB_WHEEL_BUTTONS, b: 1 down, 0 up
#define TB_EVENT_TYPED 17u         // a: a character that was typed or pasted, 0x20 to 0x7e; only while tb_typing is on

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

// Whether the player writes something: then TB_EVENT_TYPED comes too, as the keyboard's layout has it, and Ctrl or Command
// with V gives what is in the clipboard, at most 256 characters of it. What can't be a TB_EVENT_TYPED is left out. The
// events of the keys come as always. TB_ERR_STATE without a window.
int32_t tb_typing(uint32_t on);

// What the player's keyboard layout calls a key, such as "Z" for SDL's scancode of Y on a German keyboard. Writes UTF-8
// without a terminating zero and returns its length: 0 if the key has no name. TB_ERR_LIMIT if it doesn't fit.
// TB_ERR_STATE without a window.
int32_t tb_key_name(uint32_t scancode, uint8_t *out, size_t out_len);

// ---- Wheels and pedals -----------------------------------------------------------------------
//
// Every joystick that isn't a gamepad: a wheel, pedals with a plug of their own, or anything else. Buttons come as
// events. Axes don't, since they have to be quicker: a thread of the backend reads them a thousand times a second and
// sends the wheel its force. `tb_wheel_swap` is the way to that thread.

#define TB_MAX_WHEELS 4u
#define TB_WHEEL_AXES 8u      // of each device; the rest is ignored
#define TB_WHEEL_BUTTONS 128u
#define TB_WHEEL_NAME_BYTES 64u

typedef struct TbWheelAxes {
    uint32_t device;  // 0: nothing here
    // Since the device was looked at, at most 2^32 - 1. If it grows, the device hangs, and `axes` are old. They are as
    // the device sends them; an axis that hasn't moved yet may be 0, wherever it is.
    uint32_t age_ns;
    int16_t axes[TB_WHEEL_AXES];
} TbWheelAxes;

// Gives the force and takes the axes of all devices. `level` is -1 to 1, a share of the most that the base can do, for
// the device of `tb_wheel_use` and held to its limit. What its sign means is up to the device. It holds until the next
// call, but at most 50 ms. `out` has room for TB_MAX_WHEELS.
//
// The one function for ANY thread. It never waits, whatever the device does. TB_ERR_STATE before tb_init has ended and
// after tb_shutdown has begun; TB_ERR_ARGUMENT for a level out of its range, which is then taken as 0.
int32_t tb_wheel_swap(float level, TbWheelAxes *out);

// Which device gets the force, or 0 for none, and the most that it may get, 0 to 1. Nothing is ever sent to a device
// that this wasn't called for. It takes a moment; TbWheelStats.force tells what became of it. To try a device again
// that refused, call it again.
int32_t tb_wheel_use(uint32_t device, float most);

typedef struct TbWheelAbout {
    uint32_t vendor;     // USB numbers
    uint32_t product;
    uint32_t axes;       // at most TB_WHEEL_AXES
    uint32_t buttons;
    uint32_t is_wheel;   // 1 if SDL knows it as one; many wheels it doesn't know
    uint32_t has_force;
    uint32_t name_length;
    uint8_t name[TB_WHEEL_NAME_BYTES]; // UTF-8, without a terminating zero
} TbWheelAbout;

int32_t tb_wheel_about(uint32_t device, TbWheelAbout *out);

#define TB_FORCE_NONE 0u
#define TB_FORCE_OPENING 1u  // if it stays so, the device hangs
#define TB_FORCE_READY 2u
#define TB_FORCE_REFUSED 3u  // it can't, or it failed ten times in a row; standard error has the reason

typedef struct TbWheelStats {
    uint64_t rounds;          // of the thread, one a millisecond
    uint64_t late_rounds;     // that came over 0.5 ms late
    uint64_t sends;           // of a force that had changed
    uint64_t longest_gap_ns;  // between two rounds
    uint64_t longest_send_ns; // without one that hasn't returned yet
    uint32_t force;           // TB_FORCE_*
    uint32_t send_every_ms;   // 1, or 2 or 4 for a device that is slow
} TbWheelStats;

int32_t tb_wheel_stats(TbWheelStats *out);

typedef struct TbStats {
    uint64_t frames;             // presented
    uint64_t skipped_frames;
    uint64_t swapchains_created; // 1 after tb_init with a window
    uint64_t validation_errors;  // see tb_debug_provoke_validation
    uint64_t audio_underruns;
    uint32_t width;              // of the swapchain, or 0
    uint32_t height;
    // How long the GPU worked on the last image that it finished, of the window or offscreen. That is known one or
    // two frames after it was drawn.
    uint64_t timed_images;       // how many had their time taken; stays 0 if the GPU has no clock
    uint32_t image_ns;           // the whole image; 2^32 - 1 if it was longer
    uint32_t world_ns;           // meshes and lines, up to the finished picture of the world
    uint32_t shadows_ns;         // the shadow maps, which come first
    uint32_t display_ns;         // the quads, and before them the world's picture made larger
    // Of tb_graphics_set. What was wanted, or chosen if it was left to the backend, is in use from the next image on.
    uint32_t wanted_quality;     // TB_QUALITY_LOW to TB_QUALITY_HIGH
    uint32_t quality;            // in use
    uint32_t scale;              // in use, in percent
    uint32_t lacks_memory;       // 1 if there wasn't enough for what was wanted, so that something else is in use
} TbStats;

int32_t tb_stats(TbStats *out);

// ---- Drawing ---------------------------------------------------------------------------------

typedef struct TbVertex {
    float position[3];
    float normal[3]; // of length 1
    float colour[3]; // linear RGB
    // Bits 0 to 7: TB_MATERIAL_*, the same at all corners of a triangle. Bits 8 to 15: how much of the sky the surface
    // sees, where 255 is all of it. Any number is safe.
    uint32_t surface;
} TbVertex;

typedef struct TbLineVertex {
    float position[3];
    float colour[4];
} TbLineVertex;

// TbDraw.flags. TB_DRAW_MAP_* say in which shadow maps the mesh is, so that it throws its shadow there.
#define TB_DRAW_MAP_NEAR 1u   // TbLight.maps[0]
#define TB_DRAW_MAP_MIDDLE 2u // [1]
#define TB_DRAW_MAP_FAR 4u    // [2]
#define TB_DRAW_UNSEEN 8u     // it is only there for its shadow, and the camera doesn't see it
// What shows the things behind it, with at most one of these. It is drawn after all others, in the scene's order, so what
// is further away has to come first. It isn't in anything's way, except that a ghost hides what comes after it.
#define TB_DRAW_GHOST 16u     // as solid as the tint's alpha says. Ghosts in a row are one thing without insides.
#define TB_DRAW_GLASS 32u     // it has the look of TB_MATERIAL_GLASS, whatever its vertices say
#define TB_DRAW_MAP_CABIN 64u // [3]
#define TB_DRAW_SEE_THROUGH (TB_DRAW_GHOST | TB_DRAW_GLASS)
#define TB_DRAW_ALL_FLAGS 127u

typedef struct TbDraw {
    float transform[16]; // model to camera-relative world
    float tint[4];       // multiplies the vertex colour; its alpha counts only for a ghost, from 0 to 1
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

// The light of the world. Colours are linear RGB, and a white surface that faces a sun of colour 1, and gets no other
// light, looks as bright as 1. shaders/light.glsl says what the parts of the sky mean.
typedef struct TbLight {
    float sun_direction[3];    // towards the sun, unit length
    float haze_density;        // 0 to 1 per metre: of the light from d metres away, exp(-d * density) gets through
    float sun_colour[3];
    float tree_line;           // the sine of the angle that the trees round the horizon cover, in reflections
    float horizon[3];          // the sky's colours, from the horizon up; and of the haze
    float middle[3];
    float zenith[3];
    float glow[3];             // around the sun
    float from_above[3];       // what a surface gets from the sky if it looks up, and from the ground if it looks down
    float from_below[3];
    float trees[3];
    float eye[3];              // the camera's place in the world, each part modulo 256 m, for the grain of the ground
    // From camera-relative world space to the shadow maps: x and y from -1 to 1 across the map, and z from 0 to 1 towards
    // the sun. The last is for what is right before the camera, and counts before the others, which go from the smallest
    // to the largest. A place that is in none of them has no shadow, and a map of zeros isn't there.
    float maps[TB_SHADOW_MAPS][16];
    // The dark places below cars, from which the sky isn't seen. `cars` go from camera-relative world space to each car's
    // axes, in m from the middle of its underside, with z up. `car_sizes` are half the underside's length, half its width,
    // and how much of the sky it hides, 0 to 1. The first one that hides nothing ends the list.
    float cars[TB_DARK_CARS][16];
    float car_sizes[TB_DARK_CARS][3];
} TbLight;

typedef struct TbCamera {
    float view_projection[16]; // to Vulkan clip space: y down, depth 0 (far) to 1 (near), reversed
    float clear_colour[4];
    TbLight light;
} TbCamera;

// A second view of the world on top of the first, such as a mirror. Its image is part of the world's, so it has that one's
// scale and smooth edges, and the quads come over it. It throws no shadows of its own: its light has the maps of the
// first camera's, for its own place.
typedef struct TbMirror {
    TbCamera camera;   // a mirror image needs a view_projection that swaps left and right
    uint32_t place[4]; // x, y, width and height in pixels from the top left. Without an area, or if it isn't wholly in the
                       // image, there is none.
} TbMirror;

#define TB_QUALITY_AUTO 0u   // medium, or low without a graphics card of its own
#define TB_QUALITY_LOW 1u    // coarse shadow maps with hard edges and without the middle one, no grain
#define TB_QUALITY_MEDIUM 2u
#define TB_QUALITY_HIGH 3u   // finer shadows

// From the next image on, also offscreen. `scale` says how large the world is drawn before it fills the image, in percent
// of its width and height: 50 to 100, or 0 for 100, but 70 with the low quality. Quads keep their full size. If there isn't
// enough memory, the settings stay as they were, and at the start or for a larger window the quality falls. TbStats tells.
int32_t tb_graphics_set(uint32_t quality, uint32_t scale);

// Copies the data. Returns a handle. `indices` are triangles; each has to be below `vertex_count`.
int32_t tb_mesh_create(const TbVertex *vertices, size_t vertex_count,
                       const uint32_t *indices, size_t index_count);
int32_t tb_mesh_destroy(int32_t mesh);
// `rgba` has width * height * 4 bytes, sRGB. Returns a handle above 0.
int32_t tb_texture_create(uint32_t width, uint32_t height, const uint8_t *rgba, size_t rgba_len);
int32_t tb_texture_destroy(int32_t texture);

// Draws and presents one frame: the meshes, then the lines, the mirror and the quads. Returns TB_OK, TB_SKIPPED or an error.
// `mirror` may be null for none. Of its draws, those with TB_DRAW_UNSEEN are left out.
// Recreates the swapchain itself.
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
                      const TbQuad *quads, size_t quad_count,
                      const TbMirror *mirror, const TbDraw *mirror_draws, size_t mirror_draw_count);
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
                          const TbMirror *mirror, const TbDraw *mirror_draws, size_t mirror_draw_count,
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
