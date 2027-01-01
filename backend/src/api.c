// The public functions of the backend: every check that keeps them safe for any arguments on any
// thread, and nothing else. The work is done by platform.c, audio.c and gfx*.c.
//
// Why a call is safe on ANY thread at ANY moment. A call first runs `admit`, which reads only the
// atomic `stage` and the caller's own thread-local `is_owner`. It lets a call through only if the
// calling thread is the one that won tb_init and the backend is running. All other state of the
// backend, here and in the parts, is touched only after `admit` or by the thread that is inside
// tb_init or tb_shutdown, which is that same thread. So no two threads ever share it, and a refused
// call reads no argument memory and never enters SDL or Vulkan. (The audio callback runs on SDL's
// own thread; audio.c shares only atomics and a ring buffer with it. The thread for wheels is
// wheel.c's own, and shares only atomics and the slots described there.)
//
// tb_wheel_swap is the one function for any thread. It doesn't run `admit`, reads `stage`, and touches
// only atomics of wheel.c, which are there from the start of the process to its end.
//
// The owner is a thread-local flag and not a stored thread id, because an id can be reused: if the
// owner ended without tb_shutdown, a later thread could inherit its id, but never its flag.
//
// Why a call is safe for ANY arguments. Rattle guarantees that a non-empty slice is valid,
// initialised, aligned memory that nobody writes during the call. The checks here cover the rest:
// lengths are compared with fixed limits before they are used in arithmetic, the address of an empty
// slice is never used (the parts see null instead), numbers are range-checked, and floats have to be
// finite. The parts check handles.
//
// Why a call returns. No lock is taken here, every loop is bounded by a checked length, and tb_log
// drops a line instead of waiting for standard error.
#ifndef _POSIX_C_SOURCE
#define _POSIX_C_SOURCE 200809L
#endif
#include "tb_internal.h"
#include <stdarg.h>
#include <stdatomic.h>
#include <stdio.h>
#include <string.h>
#ifndef _WIN32
#include <poll.h>
#include <unistd.h>
#endif

#define MAX_WINDOW_SIDE 16384u
#define MIN_AUDIO_RATE 8000u
#define MAX_AUDIO_RATE 192000u
#define ALL_INIT_FLAGS (TB_INIT_VALIDATION | TB_INIT_HEADLESS | TB_INIT_NO_AUDIO | TB_INIT_VSYNC \
    | TB_INIT_FULLSCREEN | TB_INIT_VR)
#define TITLE_BYTES 256u       // with the terminating zero; well below Wayland's 4096-byte messages
#define SHADER_DIR_BYTES 4096u // Linux's PATH_MAX, which counts the terminating zero too

// The interface has no padding, and the finiteness checks below rely on where the floats are.
_Static_assert(sizeof(TbConfig) == 16, "TbConfig");
_Static_assert(sizeof(TbEvent) == 32, "TbEvent");
_Static_assert(sizeof(TbStats) == 88, "TbStats");
_Static_assert(sizeof(TbWheelAxes) == 24, "TbWheelAxes");
_Static_assert(sizeof(TbWheelAbout) == 92, "TbWheelAbout");
_Static_assert(sizeof(TbComputer) == 596, "TbComputer");
_Static_assert(sizeof(TbWheelStats) == 48, "TbWheelStats");
_Static_assert(sizeof(TbVertex) == 40 && offsetof(TbVertex, packed_normal) == 8 * sizeof(float), "TbVertex");
_Static_assert(sizeof(TbLineVertex) == 7 * sizeof(float), "TbLineVertex");
_Static_assert(sizeof(TbCamera) == 263 * sizeof(float), "TbCamera");
_Static_assert(sizeof(TbSide) == 68 && offsetof(TbSide, draws) == 16 * sizeof(float), "TbSide");
_Static_assert(sizeof(TbEye) == 19 * sizeof(float) && sizeof(TbHeadset) == 292
    && offsetof(TbHeadset, pane_width) == 70 * sizeof(float), "TbHeadset");
_Static_assert(sizeof(TbVrState) == 64 && offsetof(TbVrState, state) == 40 && sizeof(TbVrEye) == 44, "TbVrState");
_Static_assert(sizeof(TbDraw) == 88 && offsetof(TbDraw, mesh) == 20 * sizeof(float), "TbDraw");
_Static_assert(sizeof(TbQuad) == 56 && offsetof(TbQuad, texture) == 12 * sizeof(float), "TbQuad");
// A browser has 32 bits. The largest products of checked lengths fit there too, which each build checks.
_Static_assert((uint64_t)TB_MAX_VERTICES * sizeof(TbVertex) <= UINT32_MAX && (uint64_t)TB_MAX_INDICES * 4 <= UINT32_MAX
    && (uint64_t)TB_MAX_OFFSCREEN_SIDE * TB_MAX_OFFSCREEN_SIDE * 4 <= UINT32_MAX
    && ((uint64_t)TB_MAX_IMAGE_LAYERS * (3u << 23)) <= UINT32_MAX, "products of checked lengths don't fit");

// ---- State -----------------------------------------------------------------------------------

typedef enum Stage {
    STAGE_BEFORE,   // tb_init has not been accepted yet
    STAGE_STARTING, // the owner is inside tb_init
    STAGE_RUNNING,
    STAGE_STOPPING, // the owner is inside tb_shutdown
    STAGE_AFTER     // tb_shutdown has run, or tb_init failed part-way; final
} Stage;

// Only moves forward. One thread moves it out of STAGE_BEFORE; that thread makes all later moves.
static _Atomic int stage = STAGE_BEFORE;
// True on the thread that moved `stage` out of STAGE_BEFORE.
static _Thread_local bool is_owner = false;
// The flags of tb_init. Used by the owner only.
static uint32_t init_flags = 0;

// TB_OK if the calling thread may use the backend now, or the error to return.
static int32_t admit(void) {
    int now = atomic_load_explicit(&stage, memory_order_acquire);
    if (now == STAGE_BEFORE || now == STAGE_AFTER) return TB_ERR_STATE;
    if (!is_owner) return TB_ERR_THREAD;
    return now == STAGE_RUNNING ? TB_OK : TB_ERR_STATE;
}

// ---- Checks ----------------------------------------------------------------------------------

// Whether `words` floats from `data` on are all finite. It looks at the bits, so it also holds in a
// build with -ffast-math, and has no early exit, so that the compiler can vectorise it.
static bool all_finite(const void *data, size_t words) {
    const unsigned char *bytes = data;
    uint32_t bad = 0;
    for (size_t i = 0; i < words; i++) {
        uint32_t bits;
        memcpy(&bits, bytes + i * sizeof bits, sizeof bits);
        bad |= (uint32_t)((bits & 0x7f800000u) == 0x7f800000u);
    }
    return bad == 0;
}

static bool valid_slice(const void *address, size_t length, size_t max_length) {
    return length <= max_length && (length == 0 || address != NULL);
}

static bool valid_side(uint32_t side, uint32_t max_side) {
    return side >= 1 && side <= max_side;
}

// Whether `text` is UTF-8 without zeros: no stray or missing continuation bytes, overlong forms,
// surrogates or values above U+10FFFF. Wayland may drop a client that sends it anything else.
static bool valid_text(const uint8_t *text, size_t length) {
    size_t i = 0;
    while (i < length) {
        uint32_t lead = text[i];
        uint32_t code, least;
        size_t more;
        if (lead == 0) return false;
        if (lead < 0x80) {
            i++;
            continue;
        }
        if (lead >= 0xc2 && lead <= 0xdf) { more = 1; code = lead & 0x1fu; least = 0x80; }
        else if (lead >= 0xe0 && lead <= 0xef) { more = 2; code = lead & 0x0fu; least = 0x800; }
        else if (lead >= 0xf0 && lead <= 0xf4) { more = 3; code = lead & 0x07u; least = 0x10000; }
        else return false;
        if (length - i <= more) return false;
        for (size_t k = 1; k <= more; k++) {
            uint32_t next = text[i + k];
            if ((next & 0xc0u) != 0x80u) return false;
            code = code << 6 | (next & 0x3fu);
        }
        if (code < least || code > 0x10ffff || (code >= 0xd800 && code <= 0xdfff)) return false;
        i += more + 1;
    }
    return true;
}

// Copies `text` to `out` and terminates it. False if it doesn't fit or is not valid.
static bool copy_text(char *out, size_t out_bytes, const uint8_t *text, size_t length) {
    if (!valid_slice(text, length, out_bytes - 1)) return false;
    if (length > 0) {
        if (!valid_text(text, length)) return false;
        memcpy(out, text, length);
    }
    out[length] = '\0';
    return true;
}

static bool valid_config(const TbConfig *config) {
    return valid_side(config->width, MAX_WINDOW_SIDE) && valid_side(config->height, MAX_WINDOW_SIDE)
        && (config->flags & ~ALL_INIT_FLAGS) == 0
        && (config->flags & (TB_INIT_VR | TB_INIT_HEADLESS)) != (TB_INIT_VR | TB_INIT_HEADLESS)
        && config->audio_rate >= MIN_AUDIO_RATE && config->audio_rate <= MAX_AUDIO_RATE;
}

static bool within_one(float value) {
    return value >= 0.0f && value <= 1.0f;
}

// Finite, and with a haze that can only take light away.
static bool valid_camera(const TbCamera *camera) {
    return all_finite(camera, sizeof(TbCamera) / sizeof(float)) && within_one(camera->light.haze_density);
}

static bool valid_draws(const TbDraw *draws, size_t count) {
    for (size_t i = 0; i < count; i++) {
        const TbDraw *draw = &draws[i];
        if ((draw->flags & ~TB_DRAW_ALL_FLAGS) != 0 || (draw->flags & TB_DRAW_SEE_THROUGH) == TB_DRAW_SEE_THROUGH
            || !all_finite(draw, offsetof(TbDraw, mesh) / sizeof(float))) return false;
    }
    return true;
}

// None or two, whose draws are exactly those that are there. The sum can't overflow in 64 bits.
static bool valid_sides(const TbSide *sides, size_t count, size_t draw_count) {
    if (count != 0 && count != TB_SIDES) return false;
    size_t sum = 0;
    for (size_t i = 0; i < count; i++) {
        if (!all_finite(sides[i].view_projection, 16)) return false;
        sum += sides[i].draws;
    }
    return sum == draw_count;
}

// Two eyes in place of three monitors. The graphics part decides whether the card can have a pane of that size.
static bool valid_headset(const TbHeadset *headset, size_t side_count) {
    return side_count == 0 && all_finite(headset, offsetof(TbHeadset, pane_width) / sizeof(float))
        && valid_side(headset->pane_width, TB_MAX_PANE_SIDE) && valid_side(headset->pane_height, TB_MAX_PANE_SIDE)
        && (headset->flags & ~TB_PANE_HAS_WORLD) == 0;
}

// Checks all of a scene but its handles, and replaces the addresses of empty slices by null. The other
// ranges in the header that go beyond "finite", such as a sun direction of unit length, only affect
// colours, so they are not enforced.
static bool valid_scene(TbScene *scene) {
    if (scene->camera == NULL
        || !valid_slice(scene->draws, scene->draw_count, TB_MAX_DRAWS)
        || !valid_slice(scene->lines, scene->line_vertex_count, TB_MAX_LINE_VERTICES)
        || !valid_slice(scene->quads, scene->quad_count, TB_MAX_QUADS)
        || !valid_slice(scene->mirror_draws, scene->mirror_draw_count, TB_MAX_DRAWS)
        || !valid_slice(scene->sides, scene->side_count, TB_SIDES)
        || !valid_slice(scene->side_draws, scene->side_draw_count, TB_MAX_SIDE_DRAWS)) return false;
    if (scene->draw_count == 0) scene->draws = NULL;
    if (scene->line_vertex_count == 0) scene->lines = NULL;
    if (scene->quad_count == 0) scene->quads = NULL;
    if (scene->mirror_draw_count == 0) scene->mirror_draws = NULL;
    if (scene->side_count == 0) scene->sides = NULL;
    if (scene->side_draw_count == 0) scene->side_draws = NULL;
    if (scene->headset != NULL && scene->headset->pane_width == 0) scene->headset = NULL;
    if (scene->headset != NULL && !valid_headset(scene->headset, scene->side_count)) return false;

    if (!valid_camera(scene->camera) || !valid_draws(scene->draws, scene->draw_count)
        || !valid_draws(scene->mirror_draws, scene->mirror_draw_count)
        || !valid_sides(scene->sides, scene->side_count, scene->side_draw_count)
        || !valid_draws(scene->side_draws, scene->side_draw_count)) return false;
    // The graphics part decides by the image's size whether its place is in there.
    if (scene->mirror != NULL && !valid_camera(&scene->mirror->camera)) return false;
    for (size_t i = 0; i < scene->quad_count; i++) {
        const TbQuad *quad = &scene->quads[i];
        if (quad->flags != 0 || !all_finite(quad, offsetof(TbQuad, texture) / sizeof(float))) return false;
    }
    return scene->line_vertex_count == 0
        || all_finite(scene->lines, scene->line_vertex_count * (sizeof(TbLineVertex) / sizeof(float)));
}

// ---- Log -------------------------------------------------------------------------------------

// Safe on any thread: it uses only its own stack and one write, which Linux keeps in one piece for a
// pipe because the line is shorter than PIPE_BUF. Standard error may be a pipe that nobody reads.
// Writing to a full one would hang the game and writing to a closed one would raise SIGPIPE, so the
// line is dropped unless there is room for it.
void tb_log(const char *format, ...) {
    char line[1024] = "tb: ";
    const size_t start = 4;
    va_list arguments;
    va_start(arguments, format);
    int wanted = vsnprintf(line + start, sizeof line - start - 1, format, arguments);
    va_end(arguments);
    if (wanted < 0) return;
    size_t length = start + strlen(line + start);
    for (size_t i = start; i < length; i++) {
        if (line[i] == '\n' || line[i] == '\r') line[i] = ' ';
    }
    line[length++] = '\n';

#ifdef _WIN32
    // Standard error is a file there, by the launcher of tools/windows, so this doesn't wait.
    fwrite(line, 1, length, stderr);
    fflush(stderr);
#else
    struct pollfd room = { .fd = STDERR_FILENO, .events = POLLOUT, .revents = 0 };
    if (poll(&room, 1, 0) != 1 || room.revents != POLLOUT) return;
    ssize_t written = write(STDERR_FILENO, line, length);
    (void)written; // there is nowhere left to report a failure
#endif
}

// ---- Lifecycle -------------------------------------------------------------------------------

// Any thread: the compare-and-swap lets exactly one call in the life of the process past it, and
// only a call with valid arguments tries, so a rejected call changes nothing. The winner is the only
// thread that `admit` lets through from then on. The loser of a race and all later calls are refused.
// Any arguments: the config is copied and range-checked, and the texts are length-checked, validated
// and copied to this stack frame. No part keeps a pointer to them.
// If a part fails, the ones opened before it are closed again and the backend is over for good.
// A part whose init fails cleans up after itself.
int32_t tb_init(const TbConfig *config, const uint8_t *title, size_t title_len,
                const uint8_t *shader_dir, size_t shader_dir_len) {
    if (atomic_load_explicit(&stage, memory_order_acquire) != STAGE_BEFORE) {
        int32_t refused = admit();
        return refused == TB_OK ? TB_ERR_STATE : refused;
    }
    if (config == NULL) return TB_ERR_ARGUMENT;
    const TbConfig checked = *config;
    char title_text[TITLE_BYTES];
    char shader_text[SHADER_DIR_BYTES];
    if (!valid_config(&checked) || !copy_text(title_text, sizeof title_text, title, title_len)
        || !copy_text(shader_text, sizeof shader_text, shader_dir, shader_dir_len)) return TB_ERR_ARGUMENT;

    int expected = STAGE_BEFORE;
    if (!atomic_compare_exchange_strong_explicit(&stage, &expected, STAGE_STARTING,
                                                 memory_order_acq_rel, memory_order_acquire)) {
        return expected == STAGE_AFTER ? TB_ERR_STATE : TB_ERR_THREAD;
    }
    is_owner = true;
    init_flags = checked.flags;

    int32_t result = tb_platform_init(&checked, title_text);
    if (result == TB_OK) {
        if ((checked.flags & TB_INIT_NO_AUDIO) == 0) result = tb_audio_init(checked.audio_rate);
        if (result == TB_OK) {
            result = tb_gfx_init(tb_platform_window(), &checked, shader_text);
            if (result != TB_OK) tb_audio_shutdown();
        }
        if (result != TB_OK) tb_platform_shutdown();
    }
    atomic_store_explicit(&stage, result == TB_OK ? STAGE_RUNNING : STAGE_AFTER, memory_order_release);
    return result;
}

// Any thread: only the owner gets past `admit`, and only once, since the stage then never returns to
// running. Calls from other threads are refused while it runs and never touch what it frees.
// Sound stops first, and the window goes last because the swapchain refers to it.
int32_t tb_shutdown(void) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    atomic_store_explicit(&stage, STAGE_STOPPING, memory_order_release);
    tb_audio_shutdown();
    tb_gfx_shutdown();
    tb_platform_shutdown();
    atomic_store_explicit(&stage, STAGE_AFTER, memory_order_release);
    return TB_OK;
}

// ---- Window and input ------------------------------------------------------------------------

// Any thread: `admit`. Any arguments: a null slice with a length is refused; the platform writes at
// most `out_len` whole events and handles a bounded number of SDL events per call.
int32_t tb_poll_events(TbEvent *out, size_t out_len) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (!valid_slice(out, out_len, SIZE_MAX)) return TB_ERR_ARGUMENT;
    if (out_len == 0) return 0;
    // Whoever wears a headset doesn't see which window has the focus.
    TbVrState headset;
    tb_vr_state_get(&headset);
    tb_platform_pads_everywhere(headset.state == TB_VR_IN_USE);
    return tb_platform_poll(out, out_len);
}

// Any thread: `admit`. Any arguments: strengths have to be finite and from 0 to 1; the platform looks
// `device` up in its table of open pads; any duration is fine.
int32_t tb_pad_rumble(uint32_t device, float low, float high, uint32_t duration_ms) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (!all_finite(&low, 1) || !all_finite(&high, 1)
        || low < 0.0f || low > 1.0f || high < 0.0f || high > 1.0f) return TB_ERR_ARGUMENT;
    return tb_platform_rumble(device, low, high, duration_ms);
}

// Any thread at any moment, also while the owner is inside another function; see the top. Any
// arguments: a level that isn't from -1 to 1 counts as 0, and `out` is Rattle's to be valid.
int32_t tb_wheel_swap(float level, TbWheelAxes *out) {
    if (atomic_load_explicit(&stage, memory_order_acquire) != STAGE_RUNNING) return TB_ERR_STATE;
    if (out == NULL) return TB_ERR_ARGUMENT;
    const bool valid = all_finite(&level, 1) && level >= -1.0f && level <= 1.0f;
    tb_wheels_swap(valid ? level : 0.0f, out);
    return valid ? TB_OK : TB_ERR_ARGUMENT;
}

int32_t tb_wheel_use(uint32_t device, float most) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (!all_finite(&most, 1) || !within_one(most)) return TB_ERR_ARGUMENT;
    return tb_wheels_use(device, most);
}

int32_t tb_wheel_about(uint32_t device, TbWheelAbout *out) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    return out == NULL ? TB_ERR_ARGUMENT : tb_wheels_about(device, out);
}

int32_t tb_wheel_stats(TbWheelStats *out) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (out == NULL) return TB_ERR_ARGUMENT;
    tb_wheels_stats(out);
    return TB_OK;
}

// The result of a window request that SDL accepted or refused.
static int32_t window_request(bool accepted, const char *what) {
    if (!accepted) {
        tb_log("%s: %s", what, SDL_GetError());
        return TB_ERR_PLATFORM;
    }
    tb_gfx_window_changed();
    return TB_OK;
}

// Any thread: `admit`. Any arguments: both sides are range-checked. The window system may choose
// another size; the caller learns the real one from TB_EVENT_RESIZED.
int32_t tb_window_set_size(uint32_t width, uint32_t height) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (!valid_side(width, MAX_WINDOW_SIDE) || !valid_side(height, MAX_WINDOW_SIDE)) return TB_ERR_ARGUMENT;
    if (tb_platform_window() == NULL) return TB_ERR_STATE;
    return window_request(tb_platform_set_size(width, height), "resizing the window");
}

// Any thread: `admit`. No arguments. TB_ERR_STATE without a window.
int32_t tb_window_minimise(void) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    SDL_Window *window = tb_platform_window();
    if (window == NULL) return TB_ERR_STATE;
    return window_request(SDL_MinimizeWindow(window), "minimising the window");
}

// Any thread: `admit`. No arguments. TB_ERR_STATE without a window.
int32_t tb_window_restore(void) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    SDL_Window *window = tb_platform_window();
    if (window == NULL) return TB_ERR_STATE;
    return window_request(SDL_RestoreWindow(window), "restoring the window");
}

// Any thread: `admit`. Any argument: only whether it is 0 counts. TB_ERR_STATE without a window.
int32_t tb_window_set_fullscreen(uint32_t on) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    SDL_Window *window = tb_platform_window();
    if (window == NULL) return TB_ERR_STATE;
    return window_request(SDL_SetWindowFullscreen(window, on != 0), "changing between fullscreen and a window");
}

// Any thread: `admit`. Any argument: a mode that doesn't exist is refused. TB_ERR_STATE without a window. SDL returns
// at once, since a window system only gets a message.
int32_t tb_mouse_mode(uint32_t mode) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (mode > TB_MOUSE_CAPTURED) return TB_ERR_ARGUMENT;
    if (tb_platform_window() == NULL) return TB_ERR_STATE;
    if (tb_platform_mouse_mode(mode)) return TB_OK;
    tb_log("changing the mouse's mode: %s", SDL_GetError());
    return TB_ERR_PLATFORM;
}

// Any thread: `admit`. Any argument: every other number than 0 is on. TB_ERR_STATE without a window. SDL returns at once.
int32_t tb_typing(uint32_t on) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (tb_platform_window() == NULL) return TB_ERR_STATE;
    if (tb_platform_typing(on != 0)) return TB_OK;
    tb_log("reading what is typed: %s", SDL_GetError());
    return TB_ERR_PLATFORM;
}

// Any thread: `admit`. Any arguments: SDL only sees a scancode that it has, and at most `out_len` bytes are written.
// SDL reads the layout from its own table, and its text lives until the next poll at least.
int32_t tb_key_name(uint32_t scancode, uint8_t *out, size_t out_len) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (scancode >= SDL_SCANCODE_COUNT) return TB_ERR_ARGUMENT;
    if (tb_platform_window() == NULL) return TB_ERR_STATE;
    const SDL_Keycode key = SDL_GetKeyFromScancode((SDL_Scancode)scancode, SDL_KMOD_NONE, false);
    const char *name = SDL_GetKeyName(key);
    const size_t length = strlen(name);
    if (length == 0) return 0;
    if (length > out_len || length > INT32_MAX) return TB_ERR_LIMIT;
    if (out == NULL) return TB_ERR_ARGUMENT;
    memcpy(out, name, length);
    return (int32_t)length;
}

// Any thread: `admit`. Any arguments: at most TB_MAX_COPIED bytes are read, into a buffer that ends with a zero. SDL keeps
// a copy of its own.
int32_t tb_copy_text(const uint8_t *text, size_t text_len) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (text_len > TB_MAX_COPIED) return TB_ERR_LIMIT;
    if (text == NULL && text_len > 0) return TB_ERR_ARGUMENT;
    if (tb_platform_window() == NULL) return TB_ERR_STATE;
    char copy[TB_MAX_COPIED + 1] = {0};
    if (text_len > 0) memcpy(copy, text, text_len);
    if (tb_platform_copy(copy)) return TB_OK;
    tb_log("copying a text: %s", SDL_GetError());
    return TB_ERR_PLATFORM;
}

// Any thread: `admit`. SDL starts a program without waiting for it, and what it runs is fixed.
int32_t tb_site_ask(uint32_t file) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (file > TB_SITE_SERVERS) return TB_ERR_ARGUMENT;
    return tb_platform_ask(file);
}

// Any thread: `admit`. Any arguments: at most `out_len` bytes are written, and none if that is 0. The pipe never blocks.
int32_t tb_site_read(uint8_t *out, size_t out_len) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (out == NULL) return TB_ERR_ARGUMENT;
    return tb_platform_answer(out, out_len);
}

// Any thread: `admit`. SDL hands the address, which is fixed, to the system.
int32_t tb_open_downloads(void) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (tb_platform_downloads()) return TB_OK;
    tb_log("opening the page with the downloads: %s", SDL_GetError());
    return TB_ERR_PLATFORM;
}

// Any thread: `admit`. Any arguments: null is refused, and one whole struct is written.
int32_t tb_computer(TbComputer *out) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (out == NULL) return TB_ERR_ARGUMENT;
    memset(out, 0, sizeof *out);
    tb_platform_computer(out);
    tb_gfx_computer(out);
    return TB_OK;
}

// Any thread: `admit`. Any arguments: null is refused, and one whole struct is written.
int32_t tb_stats(TbStats *out) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (out == NULL) return TB_ERR_ARGUMENT;
    memset(out, 0, sizeof *out);
    tb_gfx_stats(out);
    out->audio_underruns = tb_audio_underrun_count();
    return TB_OK;
}

// ---- Drawing ---------------------------------------------------------------------------------

// Any thread: `admit`. Any arguments: tb_gfx_graphics_set refuses what is out of range.
int32_t tb_graphics_set(uint32_t quality, uint32_t scale) {
    int32_t refused = admit();
    return refused != TB_OK ? refused : tb_gfx_graphics_set(quality, scale);
}

// Any thread: `admit`. Any arguments: both counts are limited before the finiteness check multiplies
// one, null is refused, and every float has to be finite. A mesh with no vertices or no indices is
// refused because Vulkan has no empty buffers. The graphics part compares each index with the count.
int32_t tb_mesh_create(const TbVertex *vertices, size_t vertex_count,
                       const uint32_t *indices, size_t index_count) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (vertex_count == 0 || !valid_slice(vertices, vertex_count, TB_MAX_VERTICES)
        || index_count == 0 || !valid_slice(indices, index_count, TB_MAX_INDICES)
        || index_count % 3 != 0) return TB_ERR_ARGUMENT;
    for (size_t i = 0; i < vertex_count; i++) {
        if (!all_finite(&vertices[i], offsetof(TbVertex, packed_normal) / sizeof(float))) return TB_ERR_ARGUMENT;
    }
    return tb_gfx_mesh_create(vertices, vertex_count, indices, index_count);
}

// Any thread: `admit`. Any arguments: the graphics part checks the handle.
int32_t tb_mesh_destroy(int32_t mesh) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    return tb_gfx_mesh_destroy(mesh);
}

// Whether `rgba_len` is exactly the size of the image. The sides are limited before they are
// multiplied, so the product is at most 2^28 and can't overflow.
static bool valid_image(uint32_t width, uint32_t height, uint32_t max_side, const uint8_t *rgba, size_t rgba_len) {
    return valid_side(width, max_side) && valid_side(height, max_side)
        && rgba_len == (size_t)width * (size_t)height * 4 && rgba != NULL;
}

// Any thread: `admit`. Any arguments: `valid_image` ties the length of the slice to the size, so the
// graphics part reads exactly the slice. Any bytes are a valid image.
int32_t tb_texture_create(uint32_t width, uint32_t height, const uint8_t *rgba, size_t rgba_len) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (!valid_image(width, height, TB_MAX_TEXTURE_SIDE, rgba, rgba_len)) return TB_ERR_ARGUMENT;
    return tb_gfx_texture_create(width, height, rgba);
}

// Any thread: `admit`. Any arguments: the graphics part checks the handle.
int32_t tb_texture_destroy(int32_t texture) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    return tb_gfx_texture_destroy(texture);
}

// How many bytes a layer of tb_images_set has. For a power of 2 up to TB_MAX_IMAGE_SIDE it is below 3 * 2^23.
static size_t layer_bytes(uint32_t side) {
    size_t bytes = 0;
    for (uint32_t pixels = side; pixels > 0; pixels /= 2) {
        const size_t across = (pixels + 3) / 4;
        bytes += across * across * 16;
    }
    return bytes;
}

// Any thread: `admit`. Any arguments: the side and the layers are limited before they are multiplied, to less than 2^32,
// and tie the length of the slice, so the graphics part reads exactly the slice. Any bytes are valid blocks.
int32_t tb_images_set(uint32_t kind, uint32_t side, uint32_t layers, const uint8_t *blocks, size_t blocks_len) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (kind >= TB_IMAGE_KINDS || layers > TB_MAX_IMAGE_LAYERS) return TB_ERR_ARGUMENT;
    if (layers == 0) return blocks_len == 0 ? tb_gfx_images_set(kind, 0, 0, NULL, 0) : TB_ERR_ARGUMENT;
    if (side < 4 || side > TB_MAX_IMAGE_SIDE || (side & (side - 1)) != 0
        || blocks == NULL || blocks_len != layers * layer_bytes(side)) return TB_ERR_ARGUMENT;
    return tb_gfx_images_set(kind, side, layers, blocks, blocks_len);
}

// Any thread: `admit`. Any arguments: `valid_scene` limits every count and checks every pointer,
// float and flag; the graphics part checks the handles. TB_ERR_STATE without a window.
int32_t tb_frame_draw(const TbCamera *camera, const TbDraw *draws, size_t draw_count,
                      const TbLineVertex *lines, size_t line_vertex_count,
                      const TbQuad *quads, size_t quad_count,
                      const TbMirror *mirror, const TbDraw *mirror_draws, size_t mirror_draw_count,
                      const TbSide *sides, size_t side_count, const TbDraw *side_draws, size_t side_draw_count,
                      const TbHeadset *headset) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    TbScene scene = { camera, draws, draw_count, lines, line_vertex_count, quads, quad_count,
                      mirror, mirror_draws, mirror_draw_count, sides, side_count, side_draws, side_draw_count, headset };
    if (!valid_scene(&scene)) return TB_ERR_ARGUMENT;
    if (tb_platform_window() == NULL) return TB_ERR_STATE;
    return tb_gfx_frame(&scene);
}

// Any thread: `admit`. TB_ERR_STATE without a window.
int32_t tb_frame_wait(void) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (tb_platform_window() == NULL) return TB_ERR_STATE;
    return tb_gfx_frame_wait();
}

// Any thread: `admit`. Any arguments: as for tb_frame_draw, and `valid_image` ties the length of the
// output to the size, so the graphics part writes exactly the slice.
int32_t tb_draw_offscreen(uint32_t width, uint32_t height, const TbCamera *camera,
                          const TbDraw *draws, size_t draw_count,
                          const TbLineVertex *lines, size_t line_vertex_count,
                          const TbQuad *quads, size_t quad_count,
                          const TbMirror *mirror, const TbDraw *mirror_draws, size_t mirror_draw_count,
                          const TbSide *sides, size_t side_count, const TbDraw *side_draws, size_t side_draw_count,
                          const TbHeadset *headset, uint8_t *rgba, size_t rgba_len) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    TbScene scene = { camera, draws, draw_count, lines, line_vertex_count, quads, quad_count,
                      mirror, mirror_draws, mirror_draw_count, sides, side_count, side_draws, side_draw_count, headset };
    if (!valid_image(width, height, TB_MAX_OFFSCREEN_SIDE, rgba, rgba_len) || !valid_scene(&scene)) {
        return TB_ERR_ARGUMENT;
    }
    return tb_gfx_offscreen(width, height, &scene, rgba);
}

// Any thread: `admit`. No arguments. Refused unless the validation layer is there to catch the call.
int32_t tb_debug_provoke_validation(void) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if ((init_flags & TB_INIT_VALIDATION) == 0) return TB_ERR_STATE;
    return tb_gfx_provoke_validation();
}

// ---- Headset ---------------------------------------------------------------------------------

// Any thread: `admit`. Any arguments: null is refused, and one whole struct is written.
int32_t tb_vr_state(TbVrState *out) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (out == NULL) return TB_ERR_ARGUMENT;
    memset(out, 0, sizeof *out);
    tb_vr_state_get(out);
    return TB_OK;
}

// Any thread: `admit`. Any arguments: only a slice of exactly two is taken, and is always written whole.
int32_t tb_vr_eyes(TbVrEye *out, size_t out_len) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (out == NULL || out_len != TB_EYES) return TB_ERR_ARGUMENT;
    memset(out, 0, TB_EYES * sizeof *out);
    return tb_vr_eyes_get(out);
}

// Any thread: `admit`. No arguments.
int32_t tb_vr_centre(void) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    return tb_vr_centre_view();
}

// ---- Audio -----------------------------------------------------------------------------------

// Any thread: `admit`. Any arguments: a null slice with a length is refused; the audio part compares
// the count with its free space before it reads a sample, and replaces samples that are not finite.
int32_t tb_audio_push(const float *samples, size_t count) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    if (!valid_slice(samples, count, SIZE_MAX)) return TB_ERR_ARGUMENT;
    return tb_audio_write(samples, count);
}

// Any thread: `admit`. No arguments. TB_ERR_STATE without audio.
int32_t tb_audio_queued(void) {
    int32_t refused = admit();
    if (refused != TB_OK) return refused;
    return tb_audio_pending();
}
