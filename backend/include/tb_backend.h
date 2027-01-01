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
#define TB_PUDDLES 8u // of water on the road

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
// Look for a headset too, which can take 10 s, and starts its software if need be. It isn't an error if there is none, see
// tb_vr_state. Not together with TB_INIT_HEADLESS.
#define TB_INIT_VR 32u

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
#define TB_EVENT_WHEEL_BUTTON 16u  // device, a: button, below TB_WHEEL_BUTTONS, or of a hat, see there; b: 1 down, 0 up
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

// Puts UTF-8 text into the system's clipboard, up to its first zero. TB_ERR_LIMIT above TB_MAX_COPIED bytes, and
// TB_ERR_STATE without a window.
#define TB_MAX_COPIED 4096u
int32_t tb_copy_text(const uint8_t *text, size_t text_len);

// Asks trailbrake.gg for one of these files, by a program that the system has for that: curl, or else wget. It sends nothing
// but the question, and always to that one address. TB_ERR_ARGUMENT for another file, TB_ERR_STATE while an answer is still
// awaited, and TB_ERR_PLATFORM if there is no such program.
#define TB_SITE_RELEASES 0u // which versions are out
#define TB_SITE_SERVERS 1u  // which servers one can join
int32_t tb_site_ask(uint32_t file);
// The answer, as text without a terminating zero: its length, or 0 as long as it is on its way. TB_ERR_STATE if nothing was
// asked, TB_ERR_LIMIT if it doesn't fit into `out` and TB_ERR_PLATFORM if none came, such as without a network. After each
// of these the question is over.
#define TB_MAX_SITE 131072u
int32_t tb_site_read(uint8_t *out, size_t out_len);
// Opens the page with the download for this system in the player's browser, which starts it: always that one.
int32_t tb_open_downloads(void);

// The computer, as its parts name themselves. The names have no terminating zero, and a length of 0 is not known.
typedef struct TbComputer {
    uint32_t card_length;
    uint32_t driver_length;
    uint32_t processor_length;
    uint32_t threads;   // that the processor runs at once
    uint32_t memory_mb; // without the graphics card's
    uint8_t card[256];
    uint8_t driver[256]; // with its version
    uint8_t processor[64];
} TbComputer;

int32_t tb_computer(TbComputer *out);

// ---- Wheels and pedals -----------------------------------------------------------------------
//
// Every joystick that isn't a gamepad: a wheel, pedals with a plug of their own, or anything else. Buttons come as
// events. Axes don't, since they have to be quicker: a thread of the backend reads them a thousand times a second and
// sends the wheel its force. `tb_wheel_swap` is the way to that thread.

#define TB_MAX_WHEELS 4u
#define TB_WHEEL_AXES 8u      // of each device; the rest is ignored
#define TB_WHEEL_BUTTONS 128u
// A D-pad is a hat to SDL. Its directions come as buttons from here on, four for each hat: up, right, down and left.
#define TB_WHEEL_HAT_BUTTONS TB_WHEEL_BUTTONS
#define TB_WHEEL_HATS 4u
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
    float colour[3]; // linear RGB
    float place[2];  // where on its material this is, in m, for what goes along with the surface; see shaders/light.glsl
    // A direction of any length: x and y of the octahedron |x| + |y| + |z| = 1, times 32767. Its lower half is folded out
    // into the corners of the square, so (0, 0) is up and (32767, 32767) down. Any numbers are safe.
    int16_t packed_normal[2];
    // Bits 0 to 7: TB_MATERIAL_*, the same at all corners of a triangle. Bits 8 to 15: how much of the sky the surface
    // sees, where 255 is all of it. Bits 16 to 23, for TB_DRAW_LEAVES: the layer of TB_IMAGES_SHEET. Else a second material
    // that lies over the first, the same at all corners of a triangle, and in bits 24 to 31 how much of it there is: rubber,
    // gravel or dirt, in colours of their own. Any number is safe.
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
#define TB_DRAW_GLASS 32u     // it has the look of TB_MATERIAL_GLASS, unless its material is TB_MATERIAL_NET, or
                              // TB_MATERIAL_PLAIN: then it is shade, and darkens by what it doesn't see of the sky,
                              // TB_MATERIAL_RUBBER: a mark on the road, as dark as the tint's alpha says, whose `place`
                              // goes from -1 to 1 across it, or
                              // TB_MATERIAL_GLOW: a piece of smoke that faces the camera, as thick as the tint's alpha
                              // says. `place` is 0 in its middle, and 1 away from it nothing is left. The tint's red is
                              // 0 for smoke, 1 for dust and 2 for that of gravel, green differs from piece to piece,
                              // and blue is the height of the ground above the camera in m.
#define TB_DRAW_MAP_CABIN 64u // [3]
#define TB_DRAW_SEE_THROUGH (TB_DRAW_GHOST | TB_DRAW_GLASS)
// It has the holes of a sheet, and its colours times its own. `place` of a vertex goes from (0, 0) at the sheet's top left
// corner to (1, 1). Without sheets it is solid. It counts for nothing together with the two before. Leaves and what is
// solid are drawn in the scene's order, which changes no picture: it is fastest if what hides other things comes first.
#define TB_DRAW_LEAVES 128u
#define TB_DRAW_ALL_FLAGS 255u

typedef struct TbDraw {
    float transform[16]; // model to camera-relative world
    float tint[4];       // multiplies the vertex colour; its alpha, from 0 to 1, counts for a ghost, and for leaves:
                         // they cover at most that share of each pixel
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
    float land[3];             // what a glow further away than 1500 m is times: hills and forests, painted for the afternoon
    float clouds[3];           // the sun's light on clouds; without any there are none
    float wetness;             // of the ground: 0 is dry, and 1 as it is in steady rain
    float veil;                // how much of the hills and forests further away than 1500 m haze hides, 0 to 1
    // Water that stands on the road, each an ellipse: how far along the road its middle is and how far to the left, as in
    // `place` of the road's vertices, and half its length and width, all in m. Then its depth in the middle in mm. The first
    // one without any ends the list.
    float puddles[TB_PUDDLES][4];
    float puddle_depths[TB_PUDDLES];
    float lamps[TB_DARK_CARS]; // how bright the headlamps of each of `cars` are; 0 is off
    float pools[3];            // what a level surface gets where TB_IMAGES_POOLS is white
    float pool_place[3];       // of that image: the corner with the least x and y, from the camera, and 1 / its width in m
    float shine;               // of TB_MATERIAL_LANTERN, 0 to 1
    float stars;               // 0 to 1
    float inside;              // 1 if the camera is in the first of `cars`, into which no other car's lamps shine
    float photo;               // 1: with TB_QUALITY_PHOTO, the sky and its light are those of TB_IMAGES_SKY, if it is there, and all
                               // colours of light are made for its tones
    float place[3];            // the camera's in the world, in m, by which the scans lie on walls
    float scans;               // 1 if the layers TB_SCAN_FIRST to TB_SCAN_LAST of TB_IMAGES_PLANTS are surfaces, for walls,
                               // and then a sum with the number of the first layer of a map of the land, as land.glsl has it, or 0;
                               // 256 times the first layer that has panes where its alpha is 0.75; and 65536 times how many do
    float wear;                // so many m of the road each of the first eight layers of TB_IMAGES_PLANTS shows; 0: they aren't there
    // While it rains: the time in s, above 0, by which drops fall on the road and on the glass of the first of `cars`; its
    // speed in m/s; the x of its windscreen's foot, in its axes in `cars`; and 1 if it has a wiper. Without rain, all 0 but the
    // time, which is below 0 then: only the sea's waves of the quality Photo go by it.
    float rain[4];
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

// What a monitor beside the middle one shows: the same world from the same place, in another direction and with the
// camera's light. With a left and a right one, the image is cut into three parts at a third and two thirds of its width, to
// the nearest pixel. The camera, the mirror and the quads are in the middle part then, and their places count from its top
// left corner. Quads may reach beyond it.
typedef struct TbSide {
    float view_projection[16]; // as in TbCamera
    uint32_t draws;            // so many of `side_draws` are this one's, after those of the side before it
} TbSide;

#define TB_EYES 2u

typedef struct TbEye {
    float view_projection[16]; // as in TbCamera, from the camera's place and not from the eye's
    float place[3];            // of the eye, from the camera's place, in m. Haze and reflections go by it
} TbEye;

#define TB_PANE_HAS_WORLD 1u

// What a headset shows: the world for two eyes, and in it a pane like a sheet of glass. The camera is in the middle between the
// eyes then, and its own view_projection counts only for the pane. Both eyes have the same draws and lines and the camera's
// light. The mirror and the quads are on the pane, and count their pixels from its top left corner.
typedef struct TbHeadset {
    TbEye eyes[TB_EYES];  // left and right
    float seat[16];       // from the seat of tb_vr_eyes to camera-relative world
    float pane[16];       // from the pane to the seat: x and y from (0, 0) at its top left to (1, 1), and z 0
    uint32_t pane_width;  // in pixels, 1 to 8192; 0: there is no headset, and all else counts for nothing
    uint32_t pane_height;
    // TB_PANE_HAS_WORLD: the camera's whole picture is on the pane, as on a screen, and the eyes see nothing but that in one
    // colour, the camera's clear_colour.
    uint32_t flags;
} TbHeadset;

#define TB_QUALITY_AUTO 0u   // medium, or low without a graphics card of its own
#define TB_QUALITY_LOW 1u    // coarse shadow maps with hard edges and without the middle one, no grain
#define TB_QUALITY_MEDIUM 2u
#define TB_QUALITY_HIGH 3u   // finer shadows
// Light in its whole range, glow and shade in corners, and with TbLight.photo a photographed sky and its light. It is TB_QUALITY_HIGH
// for a headset, and on a card without four samples a pixel.
#define TB_QUALITY_PHOTO 4u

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
// The images that surfaces are made of, in place of all before of this kind (TB_IMAGES_*): squares of `side` pixels, a
// power of 2 from 4 to 4096, and up to 128 layers of them. `blocks` has one layer after another, each from its full size
// down to one pixel, as blocks of 16 bytes for 4 x 4 pixels. Any bytes are safe. No layers and no bytes take a kind away.
//   COLOUR  BC7, sRGB. It multiplies a surface's colour, where a linear 0.2 leaves it as it is. Alpha: how rough it is.
//   NORMAL  BC5: how far the surface leans along the image's x and y, where 128 is not at all.
//   SHEET   BC7, sRGB, as COLOUR. Alpha: whether there is something, from 0.5 on.
//   POOLS   One layer of one byte a pixel, row by row and not in blocks: the root of the light there. Its rows go along x, from
//           the least y on. The smaller sizes, which take as many bytes as in the others, don't count.
//   SKY     One layer, BC6H: the light from each direction, in the octahedron of TbVertex.packed_normal. Its smaller sizes are
//           blurred as rougher surfaces mirror it: size i as one of the roughness ((i - 2) / 5)^2, and size 7 is what a dull one gets.
//   PLANTS  As SHEET. But in the first 12 layers, and with TbLight.scans up to TB_SCAN_LAST, alpha is the height.
// It waits for the GPU, so call it while nothing moves. TB_ERR_LIMIT if the graphics card can't read such images, and
// TB_ERR_GRAPHICS without memory for them; then all stays as it was.
int32_t tb_images_set(uint32_t kind, uint32_t side, uint32_t layers, const uint8_t *blocks, size_t blocks_len);

// Draws and presents one frame: the meshes, then the lines, the mirror and the quads. Returns TB_OK, TB_SKIPPED or an error.
// `mirror` may be null for none. Of its draws, those with TB_DRAW_UNSEEN are left out.
// `sides` are none, or the left and the right one. The two together have at most twice as many draws as an image without them,
// and `side_draw_count` has to be the sum of theirs. Whatever throws a shadow on them has to be in `draws`.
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
//
// With a `headset`, the image goes there if the headset wants one: see TbVrState.has_frame. Else the result is TB_SKIPPED. The
// window then shows what the left eye sees, but only if it can take an image at once. Without one, the headset goes without.
int32_t tb_frame_draw(const TbCamera *camera, const TbDraw *draws, size_t draw_count,
                      const TbLineVertex *lines, size_t line_vertex_count,
                      const TbQuad *quads, size_t quad_count,
                      const TbMirror *mirror, const TbDraw *mirror_draws, size_t mirror_draw_count,
                      const TbSide *sides, size_t side_count, const TbDraw *side_draws, size_t side_draw_count,
                      const TbHeadset *headset);
// Waits for the moment to begin a frame, as tb_frame_draw does otherwise; the next tb_frame_draw then doesn't.
// So the order is: wait, poll, draw. The picture is then as fresh as it can be. Returns TB_OK, an error, or
// TB_SKIPPED for the same reasons and after the same times as tb_frame_draw. Draw also after TB_SKIPPED, since
// only a new frame shows whether the window is visible again.
// While a headset runs, it sets the pace. TB_SKIPPED then means that it hasn't asked for an image within 0.1 s.
int32_t tb_frame_wait(void);
// The same scene into an image of the given size. Fills `rgba` (width * height * 4 bytes, sRGB, top
// row first). Works with TB_INIT_HEADLESS and while the window is minimised.
// With a `headset`, which may be null for none and can't be there together with sides, the left half is what the left eye sees
// and the right half what the right eye sees, each with the pane in its place.
int32_t tb_draw_offscreen(uint32_t width, uint32_t height, const TbCamera *camera,
                          const TbDraw *draws, size_t draw_count,
                          const TbLineVertex *lines, size_t line_vertex_count,
                          const TbQuad *quads, size_t quad_count,
                          const TbMirror *mirror, const TbDraw *mirror_draws, size_t mirror_draw_count,
                          const TbSide *sides, size_t side_count, const TbDraw *side_draws, size_t side_draw_count,
                          const TbHeadset *headset, uint8_t *rgba, size_t rgba_len);
// Makes one harmless invalid Vulkan call, so that a test can see that validation is on. Returns
// TB_ERR_STATE without TB_INIT_VALIDATION. The caller checks TbStats.validation_errors.
int32_t tb_debug_provoke_validation(void);

// ---- Headset ---------------------------------------------------------------------------------

// How it is.
#define TB_VR_NONE 0u   // it wasn't asked for, or can't be had
#define TB_VR_ASLEEP 1u // its software is there, but wants no images. The window sets the pace.
#define TB_VR_UNSEEN 2u // it wants images at its pace, but shows them to nobody, or has stopped asking for them
#define TB_VR_UNWORN 3u // nobody wears it
#define TB_VR_BEHIND 4u // the images are seen, with something of its software in front that has the input
#define TB_VR_IN_USE 5u
#define TB_VR_LOST 6u   // it was there, and won't come back before the next start. The window goes on.
#define TB_VR_ENDED 7u  // the player has ended the game from the headset

// Why it is TB_VR_NONE or TB_VR_LOST.
#define TB_VR_WHY_NOT 0u         // it wasn't asked for, or it is there
#define TB_VR_WHY_NO_LOADER 1u   // OpenXR's loader is missing
#define TB_VR_WHY_NO_SOFTWARE 2u // no software for a headset runs or can be started
#define TB_VR_WHY_NO_ANSWER 3u   // it didn't answer in time. With some software, the headset has to be connected first.
#define TB_VR_WHY_NO_HEADSET 4u  // the software is there, but no headset
#define TB_VR_WHY_LACKS 5u       // the software can't do something that is needed
#define TB_VR_WHY_GRAPHICS 6u    // its graphics card or its images don't do
#define TB_VR_WHY_LOST 7u
#define TB_VR_WHY_NOT_BUILT 8u   // this build has no VR

typedef struct TbVrState {
    int64_t seen_in_ns;       // from now until the image that tb_frame_wait has asked for is seen. 0 if there is none
    uint64_t period_ns;       // from one image to the next
    uint64_t frames;          // that the headset got
    uint64_t late;            // images for which it got none in time
    uint64_t longest_wait_ns; // in tb_frame_wait
    uint32_t state;           // TB_VR_*
    uint32_t why;             // TB_VR_WHY_*
    uint32_t has_frame;       // 1: it wants an image now, so call tb_vr_eyes, and tb_frame_draw with a TbHeadset
    uint32_t eye_width;       // of each eye's image
    uint32_t eye_height;
    uint32_t spare;           // 0
} TbVrState;

// As seen from the seat: x is forward, y left, z up, in m. It is where the head was when the view was centred, and level.
typedef struct TbVrEye {
    float place[3];
    float turn[4];  // a quaternion x, y, z, w
    float sides[4]; // how far it sees to the left, right, up and down, as tangents. All are above 0 where the lens isn't askew.
} TbVrEye;

int32_t tb_vr_state(TbVrState *out);
// Where the eyes will be when the image that tb_frame_wait has asked for is seen, or where they were last known to be. The
// later it is called, the better it knows. The eyes of the next tb_frame_draw have to be these. TB_SKIPPED if they aren't
// known, and `out` is all zeros then.
int32_t tb_vr_eyes(TbVrEye *out, size_t out_len); // out_len has to be TB_EYES
// Brings the seat to where the head is, as soon as that is known. TB_ERR_STATE without a headset.
int32_t tb_vr_centre(void);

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
