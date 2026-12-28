// What a test tells the made-up headset of vr_runtime.c, and what it has seen. The test finds it by the name `made`.
#ifndef VR_RUNTIME_H
#define VR_RUNTIME_H

#include <stdatomic.h>
#include <stdbool.h>
#include <stdint.h>

#define MADE_EYES 2
#define MADE_IMAGES 3
#define MADE_PANE_AT 2 // its place among `pictures`, after the eyes'
#define MADE_PERIOD_NS 5000000 // 200 Hz, so that the test is short
#define MADE_WIDTH 320
#define MADE_HEIGHT 300

typedef struct MadePicture {
    uint32_t width, height;
    uint8_t *rgba; // as the runtime was handed it; it belongs to the runtime
} MadePicture;

typedef struct Made {
    // What it is like. The test sets it before the headset is looked for.
    uint32_t width, height; // of an eye's picture
    int64_t period_ns;
    bool no_software, no_headset, no_presence, cannot_tell_presence, no_time, no_vulkan_device, no_session, no_pane, only_bgra;
    atomic_bool create_hangs; // xrCreateInstance doesn't return before this is false again
    // What it does. The test may change these at any time.
    atomic_bool wait_hangs;
    atomic_int stuck;      // this swapchain, counted from 1 in their order, has no free image
    atomic_bool is_hidden; // it wants frames, but no pictures
    atomic_bool is_gone;   // each call fails, as if the software had ended
    atomic_int end_fails;  // so many calls of xrEndFrame
    atomic_bool is_blind;  // it says that it knows the eyes, and gives zeros
    atomic_bool is_lost;   // it says that it doesn't know them
    float head[3];         // in OpenXR's axes, in the middle between the eyes
    float turn[4];
    float apart;           // the distance between the eyes
    float angles[MADE_EYES][4]; // left, right, up, down

    // What it saw.
    atomic_int mistakes;   // of whoever calls it, each printed
    atomic_int instances, sessions, swapchains; // that exist
    atomic_int waited, begun, full, empty; // frames
    atomic_bool is_running;
    float pane_at[3], pane_turn[4], pane_size[2]; // of the last full frame, in OpenXR's axes
    bool has_pane;
    MadePicture pictures[MADE_EYES + 1]; // of the last full frame

    // Adds a piece of news.
    void (*state)(int state); // an XrSessionState
    void (*presence)(bool worn);
    void (*recentred)(void);
    void (*loss)(void); // of the instance
    void (*clean)(void); // after a loss: frees its images, as its end would
    void (*end)(void);   // after that and the game's end: takes away the graphics device, which has to be left to it
} Made;

#endif
