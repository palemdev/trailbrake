// The window, its events and the gamepads, through SDL. Everything here runs on the owner thread.
//
// Quitting: SDL turns SIGINT and SIGTERM into SDL_EVENT_QUIT, which reaches the caller as
// TB_EVENT_QUIT like a click on the close button does. The program then ends by its own choice.
// SDL installs its handlers without SA_RESTART, so a system call that blocks on any other thread may
// return EINTR when such a signal arrives.
#include "tb_internal.h"
#if defined(__x86_64__)
#include <cpuid.h>
#endif
#include <math.h>
#include <string.h>

#define MAX_PADS 16u
// SDL holds at most 65535 events. The limit makes a poll return even if events arrive as fast as they
// are read; the rest waits for the next poll.
#define MAX_EVENTS_PER_POLL 65536u
// How long a window manager gets to follow a new size. The user can't resize the window meanwhile.
#define RESIZE_NS (250 * SDL_NS_PER_MS)

typedef struct Pad {
    SDL_JoystickID id; // 0 for a free entry; SDL never uses 0
    SDL_Gamepad *gamepad;
} Pad;

static SDL_Window *window = NULL;
static Pad pads[MAX_PADS];
static bool minimised = false;
// Until then, on SDL's clock, the window's limits hold it at the size that was asked for. 0: they don't.
static uint64_t resize_until = 0;
// The size at the last poll, to notice a change whose event is still queued.
static int last_width = 0;
static int last_height = 0;
// Whether the caller wants to know what is written, and what of that waits for a poll, the oldest first.
static bool typing = false;
#define MAX_TYPED 256u
static char typed[MAX_TYPED];
static size_t typed_at = 0;
static size_t typed_end = 0;

// What one move of a wheel's D-pad came to, and what of it was handed out. A diagonal is two directions.
static TbEvent hat_events[4];
static size_t hat_at = 0, hat_end = 0;

// The program that asks trailbrake.gg, and what it has said so far.
static SDL_Process *asking = NULL;
static uint8_t answer[TB_MAX_SITE];
static size_t answer_length = 0;

static void stop_asking(void) {
    if (asking == NULL) return;
    int code;
    // One that has ended is only laid to rest.
    if (!SDL_WaitProcess(asking, false, &code)) SDL_KillProcess(asking, true);
    SDL_DestroyProcess(asking);
    asking = NULL;
}

// ---- Lifecycle -------------------------------------------------------------------------------

// SDL's own handler may open a dialog or abort. This one lets SDL carry on.
static SDL_AssertState SDLCALL on_assertion(const SDL_AssertData *data, void *unused) {
    (void)unused;
    tb_log("SDL assertion failed: %s at %s:%d", data->condition, data->filename, data->linenum);
    return SDL_ASSERTION_ALWAYS_IGNORE;
}

static float finite_or(float value, float otherwise) {
    uint32_t bits;
    memcpy(&bits, &value, sizeof bits); // the bits tell even in a build with -ffast-math
    return (bits & 0x7f800000u) == 0x7f800000u ? otherwise : value;
}

// Pixels per point, the unit in which SDL measures windows and mouse motion.
static float pixel_density(void) {
    float density = window == NULL ? 1.0f : finite_or(SDL_GetWindowPixelDensity(window), 1.0f);
    return density < 0.1f ? 1.0f : density; // 0 is SDL's error value
}

// Asks for a size in pixels. True if SDL accepted it, which doesn't mean that the window gets it.
//
// SDL_SetWindowSize is enough on most desktops, but Hyprland 0.57 ignores it, since a Wayland client has
// no request for a size there. It does follow the limits of a floating window, so for a moment they allow
// only the new size. `end_resize` frees them, or the user couldn't resize the window any more. A tiled
// window keeps the size that its place in the layout gives it, whatever the client asks for.
bool tb_platform_set_size(uint32_t width, uint32_t height) {
    const float density = pixel_density();
    const int wide = SDL_max((int)lroundf((float)width / density), 1);
    const int high = SDL_max((int)lroundf((float)height / density), 1);
    resize_until = SDL_GetTicksNS() + RESIZE_NS;
    // The minimum may never be above the maximum, so first drop the one of a request before this.
    // Limits that are refused only cost the help on Hyprland.
    SDL_SetWindowMinimumSize(window, 0, 0);
    SDL_SetWindowMaximumSize(window, wide, high);
    SDL_SetWindowMinimumSize(window, wide, high);
    return SDL_SetWindowSize(window, wide, high);
}

static void end_resize(void) {
    if (resize_until == 0 || SDL_GetTicksNS() < resize_until) return;
    resize_until = 0;
    SDL_SetWindowMinimumSize(window, 0, 0);
    SDL_SetWindowMaximumSize(window, 0, 0);
}

int32_t tb_platform_init(const TbConfig *config, const char *title) {
    const bool headless = (config->flags & TB_INIT_HEADLESS) != 0;
    SDL_SetAssertionHandler(on_assertion, NULL);
    // These decide how a program ends, so the environment may not change them. The close button is
    // reported from its own event; without the first hint, SDL would send a second one for it.
    SDL_SetHintWithPriority(SDL_HINT_QUIT_ON_LAST_WINDOW_CLOSE, "0", SDL_HINT_OVERRIDE);
    SDL_SetHintWithPriority(SDL_HINT_NO_SIGNAL_HANDLERS, "0", SDL_HINT_OVERRIDE);
    SDL_SetAppMetadata(title, NULL, "trailbrake");

    // Without a window there are still events, for the sake of the quit signals.
    if (!SDL_Init(headless ? SDL_INIT_EVENTS : SDL_INIT_VIDEO | SDL_INIT_GAMEPAD)) {
        tb_log("starting SDL: %s", SDL_GetError());
        tb_platform_shutdown();
        return TB_ERR_PLATFORM;
    }
    if (headless) return TB_OK;

    const bool fullscreen = (config->flags & TB_INIT_FULLSCREEN) != 0;
#ifdef __EMSCRIPTEN__
    // The page has keys of its own while the canvas hasn't got the focus.
    SDL_SetHint(SDL_HINT_EMSCRIPTEN_KEYBOARD_ELEMENT, "#canvas");
    const SDL_WindowFlags graphics = 0;
#else
    const SDL_WindowFlags graphics = SDL_WINDOW_VULKAN;
#endif
    const SDL_WindowFlags flags =
        graphics | SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIGH_PIXEL_DENSITY | SDL_WINDOW_HIDDEN
        | (fullscreen ? SDL_WINDOW_FULLSCREEN : 0);
    window = SDL_CreateWindow(title, (int)config->width, (int)config->height, flags);
    if (window == NULL) {
        tb_log("opening the window: %s", SDL_GetError());
        tb_platform_shutdown();
        return TB_ERR_PLATFORM;
    }
    // Tiling window managers let a window float if its limits allow only one size when it appears. So set
    // them first and show it then; otherwise its size would be up to the layout, now and later.
    if (!fullscreen) tb_platform_set_size(config->width, config->height);
    if (!SDL_ShowWindow(window)) {
        tb_log("showing the window: %s", SDL_GetError());
        tb_platform_shutdown();
        return TB_ERR_PLATFORM;
    }
    // The density is known only once the window is on a monitor.
    if (!fullscreen && pixel_density() != 1.0f) tb_platform_set_size(config->width, config->height);
    if (!SDL_GetWindowSizeInPixels(window, &last_width, &last_height)) last_width = last_height = 0;
    return TB_OK;
}

// Also called after a part of tb_platform_init has failed.
void tb_platform_shutdown(void) {
    const bool wheels_ended = tb_wheels_shutdown();
    stop_asking();
    for (size_t i = 0; i < MAX_PADS; i++) {
        if (pads[i].id != 0) SDL_CloseGamepad(pads[i].gamepad);
        pads[i] = (Pad){ 0, NULL };
    }
    if (window != NULL) SDL_DestroyWindow(window);
    window = NULL;
    resize_until = 0;
    typing = false;
    typed_at = typed_end = 0;
    // With a wheel that hangs, SDL is left to the end of the process.
    if (wheels_ended) SDL_Quit();
}

SDL_Window *tb_platform_window(void) {
    return window;
}

// Capturing is SDL's relative mode, which hides the pointer too. SDL ends it with the focus and takes it up again by
// itself.
bool tb_platform_mouse_mode(uint32_t mode) {
    const bool captured = mode == TB_MOUSE_CAPTURED;
    if (SDL_GetWindowRelativeMouseMode(window) != captured && !SDL_SetWindowRelativeMouseMode(window, captured)) {
        return false;
    }
    return mode == TB_MOUSE_HIDDEN ? SDL_HideCursor() : SDL_ShowCursor();
}

// ---- Gamepads --------------------------------------------------------------------------------

static Pad *find_pad(SDL_JoystickID id) {
    if (id == 0) return NULL;
    for (size_t i = 0; i < MAX_PADS; i++) {
        if (pads[i].id == id) return &pads[i];
    }
    return NULL;
}

// False if the pad is already open or can't be opened. The caller then never hears of it.
static bool open_pad(SDL_JoystickID id) {
    if (id == 0 || find_pad(id) != NULL) return false;
    for (size_t i = 0; i < MAX_PADS; i++) {
        if (pads[i].id != 0) continue;
        SDL_Gamepad *gamepad = SDL_OpenGamepad(id);
        if (gamepad == NULL) {
            tb_log("opening gamepad %u: %s", (unsigned)id, SDL_GetError());
            return false;
        }
        pads[i] = (Pad){ id, gamepad };
        return true;
    }
    tb_log("ignoring gamepad %u: %u are open already", (unsigned)id, MAX_PADS);
    return false;
}

static bool close_pad(SDL_JoystickID id) {
    Pad *pad = find_pad(id);
    if (pad == NULL) return false;
    SDL_CloseGamepad(pad->gamepad);
    *pad = (Pad){ 0, NULL };
    return true;
}

static int32_t pad_kind(SDL_JoystickID id) {
    const Pad *pad = find_pad(id);
    if (pad == NULL) return TB_PAD_XBOX;
    switch (SDL_GetGamepadType(pad->gamepad)) {
    case SDL_GAMEPAD_TYPE_PS3:
    case SDL_GAMEPAD_TYPE_PS4:
    case SDL_GAMEPAD_TYPE_PS5: return TB_PAD_PLAYSTATION;
    default: return TB_PAD_XBOX;
    }
}

// SDL's axes run from -32768 to 32767, and its triggers from 0 to 32767.
static float axis_value(uint32_t axis, int16_t raw) {
    if (axis == SDL_GAMEPAD_AXIS_LEFT_TRIGGER || axis == SDL_GAMEPAD_AXIS_RIGHT_TRIGGER) {
        return raw <= 0 ? 0.0f : (float)raw / 32767.0f;
    }
    return raw < 0 ? (float)raw / 32768.0f : (float)raw / 32767.0f;
}

// A duration of 0 stops the pad, as a strength of 0 does. SDL itself would rumble without end.
int32_t tb_platform_rumble(uint32_t device, float low, float high, uint32_t duration_ms) {
    Pad *pad = find_pad(device);
    if (pad == NULL) return TB_ERR_ARGUMENT;
    if (duration_ms == 0) low = high = 0.0f;
    const uint16_t low_raw = (uint16_t)lroundf(low * 65535.0f);
    const uint16_t high_raw = (uint16_t)lroundf(high * 65535.0f);
    // Not logged, since a game asks for this many times a second.
    return SDL_RumbleGamepad(pad->gamepad, low_raw, high_raw, duration_ms) ? TB_OK : TB_ERR_PLATFORM;
}

// ---- Events ----------------------------------------------------------------------------------

// A place in the window from SDL's points to whole pixels. The limit keeps what any code may push within an int32_t, and
// exact as a float.
static int32_t pixel_of(float place, float density) {
    return (int32_t)floorf(SDL_clamp(finite_or(place * density, 0.0f), -1e6f, 1e6f));
}

// Takes what can be a TB_EVENT_TYPED, as far as there is room. The rest of a long text gets lost.
static void keep_typed(const char *text) {
    if (!typing || text == NULL) return;
    if (typed_at == typed_end) typed_at = typed_end = 0;
    for (; *text != 0 && typed_end < MAX_TYPED; text++) {
        if (*text >= 0x20 && *text <= 0x7e) typed[typed_end++] = *text;
    }
}

static void paste(void) {
    char *text = SDL_GetClipboardText(); // the caller's to free, and empty if there is none
    keep_typed(text);
    SDL_free(text);
}

bool tb_platform_copy(const char *text) {
    return SDL_SetClipboardText(text);
}

static SDL_Process *begin(const char *const *words) {
    const SDL_PropertiesID how = SDL_CreateProperties();
    if (how == 0) return NULL;
    // SDL only reads the words.
    SDL_SetPointerProperty(how, SDL_PROP_PROCESS_CREATE_ARGS_POINTER, (void *)(uintptr_t)words);
    SDL_SetNumberProperty(how, SDL_PROP_PROCESS_CREATE_STDIN_NUMBER, SDL_PROCESS_STDIO_NULL);
    SDL_SetNumberProperty(how, SDL_PROP_PROCESS_CREATE_STDOUT_NUMBER, SDL_PROCESS_STDIO_APP);
    SDL_SetNumberProperty(how, SDL_PROP_PROCESS_CREATE_STDERR_NUMBER, SDL_PROCESS_STDIO_NULL);
    SDL_Process *process = SDL_CreateProcessWithProperties(how);
    SDL_DestroyProperties(how);
    return process;
}

// By their numbers, TB_SITE_RELEASES and TB_SITE_SERVERS.
static const char *const site[] = { "https://trailbrake.gg/releases.txt", "https://trailbrake.gg/servers.txt" };

int32_t tb_platform_ask(uint32_t file) {
    if (asking != NULL) return TB_ERR_STATE;
    answer_length = 0;
#ifdef _WIN32
    // By its whole path, since Windows would look for it in the game's folder and the present one first.
    const char *system = SDL_getenv("SystemRoot");
    char curl[300];
    const int length = SDL_snprintf(curl, sizeof curl, "%s\\System32\\curl.exe", system == NULL ? "C:\\Windows" : system);
    if (length < 0 || (size_t)length >= sizeof curl) return TB_ERR_PLATFORM;
#else
    const char *const curl = "curl";
#endif
    // -q leaves out the player's own settings for it.
    const char *const by_curl[] = { curl, "-q", "-sf", "--proto", "=https", "--max-time", "10", "-A", "Trailbrake", site[file], NULL };
    asking = begin(by_curl);
#ifndef _WIN32
    const char *const by_wget[] = { "wget", "--no-config", "-q", "-O", "-", "-T", "10", "-t", "1", "--max-redirect=0",
                                    "-U", "Trailbrake", site[file], NULL };
    if (asking == NULL) asking = begin(by_wget);
#endif
    return asking == NULL ? TB_ERR_PLATFORM : TB_OK;
}

int32_t tb_platform_answer(uint8_t *out, size_t out_len) {
    if (asking == NULL) return TB_ERR_STATE;
    SDL_IOStream *from = SDL_GetProcessOutput(asking);
    int32_t result = TB_ERR_PLATFORM;
    while (from != NULL) {
        uint8_t beyond;
        const bool is_full = answer_length == sizeof answer;
        const size_t got = SDL_ReadIO(from, is_full ? &beyond : answer + answer_length, is_full ? 1 : sizeof answer - answer_length);
        if (got == 0) {
            const SDL_IOStatus status = SDL_GetIOStatus(from);
            if (status == SDL_IO_STATUS_NOT_READY) return 0;
            if (status != SDL_IO_STATUS_EOF) break;
            int code;
            // It has said all, but may still be about to end.
            if (!SDL_WaitProcess(asking, false, &code)) return 0;
            if (code == 0 && answer_length > 0) result = answer_length > out_len ? TB_ERR_LIMIT : (int32_t)answer_length;
            break;
        }
        if (is_full) {
            result = TB_ERR_LIMIT;
            break;
        }
        answer_length += got;
    }
    if (result > 0) memcpy(out, answer, answer_length);
    stop_asking();
    return result;
}

// With a system behind it, the page starts that download by itself and shows nothing of the others.
#if defined(_WIN32)
#define DOWNLOADS "https://trailbrake.gg/download.html?windows"
#elif defined(__APPLE__)
#define DOWNLOADS "https://trailbrake.gg/download.html?mac"
#else
#define DOWNLOADS "https://trailbrake.gg/download.html?linux"
#endif

bool tb_platform_downloads(void) {
    return SDL_OpenURL(DOWNLOADS);
}

// Writes the processor's own name for itself, of 48 bytes with zeros at the end, or nothing.
static uint32_t name_processor(uint8_t *out) {
#if defined(__x86_64__)
    unsigned int words[12] = {0};
    for (unsigned int i = 0; i < 3; i++) {
        unsigned int *four = &words[4 * i];
        if (!__get_cpuid(0x80000002u + i, &four[0], &four[1], &four[2], &four[3])) return 0;
    }
    char name[sizeof words + 1] = {0};
    memcpy(name, words, sizeof words);
    const char *first = name;
    while (*first == ' ') first++;
    size_t length = strlen(first);
    while (length > 0 && first[length - 1] == ' ') length--;
    memcpy(out, first, length);
    return (uint32_t)length;
#else
    (void)out;
    return 0;
#endif
}

void tb_platform_computer(TbComputer *out) {
    _Static_assert(sizeof out->processor >= 48, "a processor's name fits");
    out->processor_length = name_processor(out->processor);
    const int threads = SDL_GetNumLogicalCPUCores(), memory = SDL_GetSystemRAM();
    out->threads = threads > 0 ? (uint32_t)threads : 0;
    out->memory_mb = memory > 0 ? (uint32_t)memory : 0;
}

bool tb_platform_typing(bool on) {
    if (on == typing) return true;
    typed_at = typed_end = 0;
    if (!(on ? SDL_StartTextInput(window) : SDL_StopTextInput(window))) return false;
    typing = on;
    return true;
}

// SDL has the bits in this order: up, right, down and left. What is let go comes first, so that the new direction is the
// last one. Nothing is left of the move before, since poll hands that out before it takes another event.
static void turn_hat(const SDL_JoyHatEvent *hat) {
    const uint8_t now = hat->value & 15u;
    const uint8_t changed = tb_wheels_turn_hat(hat->which, hat->hat, now);
    hat_at = hat_end = 0;
    for (int down = 0; down < 2; down++) {
        for (int direction = 0; direction < 4; direction++) {
            if (!(changed >> direction & 1) || (now >> direction & 1) != down) continue;
            hat_events[hat_end++] = (TbEvent){
                .time_ns = hat->timestamp,
                .kind = TB_EVENT_WHEEL_BUTTON,
                .device = hat->which,
                .a = (int32_t)TB_WHEEL_HAT_BUTTONS + 4 * hat->hat + direction,
                .b = down,
            };
        }
    }
}

// Translates one SDL event. False if there is nothing to report. Sets `*resized` if the swapchain has
// to be looked at. Ids, axes and buttons are checked because any code in the process can push events.
static bool translate(const SDL_Event *event, TbEvent *out, bool *resized) {
    memset(out, 0, sizeof *out);
    out->time_ns = event->common.timestamp;
    switch (event->type) {
    case SDL_EVENT_QUIT:
    case SDL_EVENT_WINDOW_CLOSE_REQUESTED:
        out->kind = TB_EVENT_QUIT;
        return true;

    case SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED:
        *resized = true;
        out->kind = TB_EVENT_RESIZED;
        out->a = event->window.data1;
        out->b = event->window.data2;
        return out->a >= 0 && out->b >= 0;
    // After these the size may be another one, or the old swapchain no longer fit, without an event
    // for the size in pixels. A look at the swapchain is cheap.
    case SDL_EVENT_WINDOW_SHOWN:
    case SDL_EVENT_WINDOW_EXPOSED:
    case SDL_EVENT_WINDOW_RESIZED:
    case SDL_EVENT_WINDOW_DISPLAY_CHANGED:
    case SDL_EVENT_WINDOW_DISPLAY_SCALE_CHANGED:
        *resized = true;
        return false;
    case SDL_EVENT_WINDOW_ENTER_FULLSCREEN:
    case SDL_EVENT_WINDOW_LEAVE_FULLSCREEN:
        *resized = true;
        out->kind = TB_EVENT_FULLSCREEN;
        out->a = event->type == SDL_EVENT_WINDOW_ENTER_FULLSCREEN;
        return true;
    case SDL_EVENT_WINDOW_FOCUS_GAINED:
    case SDL_EVENT_WINDOW_FOCUS_LOST:
        out->kind = TB_EVENT_FOCUS;
        out->a = event->type == SDL_EVENT_WINDOW_FOCUS_GAINED;
        return true;
    case SDL_EVENT_WINDOW_MINIMIZED:
        *resized = true;
        if (minimised) return false;
        minimised = true;
        out->kind = TB_EVENT_MINIMISED;
        out->a = 1;
        return true;
    case SDL_EVENT_WINDOW_RESTORED:
    case SDL_EVENT_WINDOW_MAXIMIZED:
        // Both also end a minimised state, and RESTORED also ends a maximised one.
        *resized = true;
        if (!minimised) return false;
        minimised = false;
        out->kind = TB_EVENT_MINIMISED;
        return true;

    case SDL_EVENT_KEY_DOWN:
    case SDL_EVENT_KEY_UP:
        if (event->key.repeat) return false;
        if (typing && event->key.down && event->key.scancode == SDL_SCANCODE_V
            && (event->key.mod & (SDL_KMOD_CTRL | SDL_KMOD_GUI)) != 0) {
            paste();
        }
        out->kind = TB_EVENT_KEY;
        out->a = (int32_t)event->key.scancode;
        out->b = event->key.down;
        return out->a >= 0 && out->a < SDL_SCANCODE_COUNT;
    case SDL_EVENT_TEXT_INPUT:
        keep_typed(event->text.text);
        return false;
    case SDL_EVENT_MOUSE_MOTION: {
        // A captured mouse reports its own steps, whatever the monitor's scale.
        const bool captured = window != NULL && SDL_GetWindowRelativeMouseMode(window);
        const float density = captured ? 1.0f : pixel_density();
        out->kind = TB_EVENT_MOUSE_MOVE;
        out->x = finite_or(event->motion.xrel * density, 0.0f);
        out->y = finite_or(event->motion.yrel * density, 0.0f);
        out->a = pixel_of(event->motion.x, pixel_density());
        out->b = pixel_of(event->motion.y, pixel_density());
        return true;
    }
    case SDL_EVENT_MOUSE_BUTTON_DOWN:
    case SDL_EVENT_MOUSE_BUTTON_UP:
        out->kind = TB_EVENT_MOUSE_BUTTON;
        out->a = event->button.button;
        out->b = event->button.down;
        out->x = (float)pixel_of(event->button.x, pixel_density());
        out->y = (float)pixel_of(event->button.y, pixel_density());
        return true;
    case SDL_EVENT_MOUSE_WHEEL:
        out->kind = TB_EVENT_MOUSE_WHEEL;
        out->x = finite_or(event->wheel.x, 0.0f);
        out->y = finite_or(event->wheel.y, 0.0f);
        return true;

    // SDL also reports the pads that were there at the start as added. It reports input only for
    // open pads, so nothing gets lost between this event and the opening.
    case SDL_EVENT_GAMEPAD_ADDED:
        out->kind = TB_EVENT_PAD_ADDED;
        out->device = event->gdevice.which;
        if (!open_pad(event->gdevice.which)) return false;
        out->a = pad_kind(event->gdevice.which);
        return true;
    case SDL_EVENT_GAMEPAD_REMOVED:
        out->kind = TB_EVENT_PAD_REMOVED;
        out->device = event->gdevice.which;
        return close_pad(event->gdevice.which);
    case SDL_EVENT_GAMEPAD_BUTTON_DOWN:
    case SDL_EVENT_GAMEPAD_BUTTON_UP:
        out->kind = TB_EVENT_PAD_BUTTON;
        out->device = event->gbutton.which;
        out->a = event->gbutton.button;
        out->b = event->gbutton.down;
        return event->gbutton.button < SDL_GAMEPAD_BUTTON_COUNT && find_pad(event->gbutton.which) != NULL;
    case SDL_EVENT_GAMEPAD_AXIS_MOTION:
        out->kind = TB_EVENT_PAD_AXIS;
        out->device = event->gaxis.which;
        out->a = event->gaxis.axis;
        out->x = axis_value(event->gaxis.axis, event->gaxis.value);
        return event->gaxis.axis < SDL_GAMEPAD_AXIS_COUNT && find_pad(event->gaxis.which) != NULL;

    // SDL reports a gamepad as a joystick too, and tb_wheels_open refuses it.
    case SDL_EVENT_JOYSTICK_ADDED:
        out->kind = TB_EVENT_WHEEL_ADDED;
        out->device = event->jdevice.which;
        return tb_wheels_open(event->jdevice.which);
    case SDL_EVENT_JOYSTICK_REMOVED:
        out->kind = TB_EVENT_WHEEL_REMOVED;
        out->device = event->jdevice.which;
        return tb_wheels_close(event->jdevice.which);
    case SDL_EVENT_JOYSTICK_BUTTON_DOWN:
    case SDL_EVENT_JOYSTICK_BUTTON_UP:
        out->kind = TB_EVENT_WHEEL_BUTTON;
        out->device = event->jbutton.which;
        out->a = event->jbutton.button;
        out->b = event->jbutton.down;
        return event->jbutton.button < TB_WHEEL_BUTTONS && tb_wheels_has(event->jbutton.which);
    case SDL_EVENT_JOYSTICK_HAT_MOTION:
        turn_hat(&event->jhat);
        return false;

    default:
        return false;
    }
}

// Takes an event out of SDL's queue only while there is room for it, so the others stay queued.
// The graphics part has to know about a new size before the next frame, even if the caller's slice is
// full before the event for it is reached, so the size is also compared directly.
// Off, as SDL has it, a gamepad belongs to the window with the focus.
void tb_platform_pads_everywhere(bool on) {
    static int before = -1;
    if (before != (int)on) {
        before = (int)on;
        SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, on ? "1" : "0");
    }
}

int32_t tb_platform_poll(TbEvent *out, size_t out_len) {
    SDL_PumpEvents();
    if (window != NULL) end_resize();
    tb_wheels_sweep();

    bool resized = false;
    int width = 0, height = 0;
    if (window != NULL && SDL_GetWindowSizeInPixels(window, &width, &height)
        && (width != last_width || height != last_height)) {
        last_width = width;
        last_height = height;
        resized = true;
    }

    size_t count = 0;
    SDL_Event event;
    for (uint32_t taken = 0; taken < MAX_EVENTS_PER_POLL && count < out_len; taken++) {
        if (typed_at < typed_end) {
            memset(&out[count], 0, sizeof out[count]);
            out[count].time_ns = SDL_GetTicksNS();
            out[count].kind = TB_EVENT_TYPED;
            out[count++].a = typed[typed_at++];
            continue;
        }
        if (hat_at < hat_end) {
            out[count++] = hat_events[hat_at++];
            continue;
        }
        if (SDL_PeepEvents(&event, 1, SDL_GETEVENT, SDL_EVENT_FIRST, SDL_EVENT_LAST) != 1) break;
        TbEvent translated;
        if (translate(&event, &translated, &resized)) out[count++] = translated;
    }
    if (resized && window != NULL) tb_gfx_window_changed();
    return (int32_t)count; // at most MAX_EVENTS_PER_POLL
}
