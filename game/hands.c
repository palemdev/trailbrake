// Hands for game/check.sh: loaded before SDL, it adds a gamepad and sends input at given times. Nothing else can press
// a button on a desktop that has no devices.
//
//   HANDS=FILE LD_PRELOAD=hands.so game ...
//
// Each line of the file is a time in ms since the game's first look at its events, what happens, and two numbers:
//   axis AXIS VALUE | button BUTTON DOWN | key SCANCODE DOWN | mouse RIGHT DOWN | point X Y | click BUTTON DOWN |
//   wheel RIGHT AWAY | type CODE 0 | unplug 0 0 | small DOWN 0 | focus HAS 0 | quit 0 0 | until NUMBER 0
// and what game/base.c says for its steering wheel, which is there too if BASE names a file.
// `mouse` is a push, and `point` a place in the window, where clicks are then. The gamepad is there before the game asks
// for one. `small` minimises the window or brings it back, which no
// desktop without a panel can do. `until` waits for a file FILE.goNUMBER, and what follows is as much later.
//
// It also writes down that it waits, and when the pointer is shown, hidden or captured, since no picture has it.
#define _GNU_SOURCE
#include <SDL3/SDL.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

typedef struct {
    int at;
    char what[8];
    int a, b;
} Act;

#define MOST_ACTS 256

static Act acts[MOST_ACTS];
static int count, next;
static Uint64 began;
static float x, y; // of the pointer
static SDL_Joystick *pad;
static SDL_JoystickID pad_id;

static void give_up(const char *what) {
    fprintf(stderr, "hands: %s: %s\n", what, SDL_GetError());
    exit(3);
}

#include "base.c"

bool SDL_Init(SDL_InitFlags flags) {
    bool (*real)(SDL_InitFlags) = dlsym(RTLD_NEXT, "SDL_Init");
    if (!real(flags)) return false;
    FILE *file = fopen(getenv("HANDS"), "r");
    if (file == NULL) give_up("no list");
    while (count < MOST_ACTS && fscanf(file, "%d %7s %d %d", &acts[count].at, acts[count].what, &acts[count].a, &acts[count].b) == 4) count++;
    fclose(file);

    SDL_VirtualJoystickDesc desc;
    SDL_INIT_INTERFACE(&desc);
    desc.type = SDL_JOYSTICK_TYPE_GAMEPAD;
    desc.naxes = SDL_GAMEPAD_AXIS_COUNT;
    desc.nbuttons = SDL_GAMEPAD_BUTTON_COUNT;
    // The only gamepad that tools/offscreen lets through.
    desc.vendor_id = 0x1209;
    desc.product_id = 0xffff;
    desc.name = "check.sh";
    pad_id = SDL_AttachVirtualJoystick(&desc);
    pad = SDL_OpenJoystick(pad_id);
    if (pad == NULL) give_up("no gamepad");
    SDL_SetJoystickVirtualAxis(pad, SDL_GAMEPAD_AXIS_LEFT_TRIGGER, SDL_JOYSTICK_AXIS_MIN);
    SDL_SetJoystickVirtualAxis(pad, SDL_GAMEPAD_AXIS_RIGHT_TRIGGER, SDL_JOYSTICK_AXIS_MIN);
    base_plug();
    return true;
}

static void act(const Act *it) {
    base_note(it->what, it->a, it->b);
    if (base_act(it->what, it->a, it->b)) return;
    SDL_Event event;
    memset(&event, 0, sizeof event);
    if (strcmp(it->what, "axis") == 0) {
        SDL_SetJoystickVirtualAxis(pad, it->a, (Sint16)it->b);
        return;
    }
    if (strcmp(it->what, "button") == 0) {
        SDL_SetJoystickVirtualButton(pad, it->a, it->b != 0);
        // SDL reads the state once per frame, and would miss a button that is let go and pressed again within one.
        SDL_UpdateJoysticks();
        return;
    }
    if (strcmp(it->what, "key") == 0) {
        event.type = it->b != 0 ? SDL_EVENT_KEY_DOWN : SDL_EVENT_KEY_UP;
        event.key.scancode = (SDL_Scancode)it->a;
        event.key.down = it->b != 0;
    } else if (strcmp(it->what, "mouse") == 0) {
        event.type = SDL_EVENT_MOUSE_MOTION;
        event.motion.xrel = (float)it->a;
        event.motion.yrel = (float)it->b;
        event.motion.x = x;
        event.motion.y = y;
    } else if (strcmp(it->what, "point") == 0) {
        event.type = SDL_EVENT_MOUSE_MOTION;
        event.motion.xrel = (float)it->a - x;
        event.motion.yrel = (float)it->b - y;
        event.motion.x = x = (float)it->a;
        event.motion.y = y = (float)it->b;
    } else if (strcmp(it->what, "click") == 0) {
        event.type = it->b != 0 ? SDL_EVENT_MOUSE_BUTTON_DOWN : SDL_EVENT_MOUSE_BUTTON_UP;
        event.button.button = (Uint8)it->a;
        event.button.down = it->b != 0;
        event.button.x = x;
        event.button.y = y;
    } else if (strcmp(it->what, "wheel") == 0) {
        event.type = SDL_EVENT_MOUSE_WHEEL;
        event.wheel.x = (float)it->a;
        event.wheel.y = (float)it->b;
    } else if (strcmp(it->what, "type") == 0) {
        // A character, as the keyboard's layout has it. SDL follows the text only once the event is taken.
        static char texts[128][2];
        texts[it->a & 127][0] = (char)(it->a & 127);
        event.type = SDL_EVENT_TEXT_INPUT;
        event.text.text = texts[it->a & 127];
    } else if (strcmp(it->what, "small") == 0) {
        SDL_Window **windows = SDL_GetWindows(NULL);
        if (windows == NULL || windows[0] == NULL) give_up("no window");
        event.type = it->a != 0 ? SDL_EVENT_WINDOW_MINIMIZED : SDL_EVENT_WINDOW_RESTORED;
        event.window.windowID = SDL_GetWindowID(windows[0]);
        SDL_free(windows);
    } else if (strcmp(it->what, "focus") == 0) {
        event.type = it->a != 0 ? SDL_EVENT_WINDOW_FOCUS_GAINED : SDL_EVENT_WINDOW_FOCUS_LOST;
    } else if (strcmp(it->what, "unplug") == 0) {
        SDL_DetachVirtualJoystick(pad_id);
        return;
    } else {
        event.type = SDL_EVENT_QUIT;
    }
    SDL_PushEvent(&event);
}

static bool may_go_on(int number) {
    char path[4096];
    snprintf(path, sizeof path, "%s.go%d", getenv("HANDS"), number);
    return access(path, F_OK) == 0;
}

bool SDL_ShowCursor(void) {
    bool (*real)(void) = dlsym(RTLD_NEXT, "SDL_ShowCursor");
    fprintf(stderr, "hands: the pointer is shown\n");
    return real();
}

bool SDL_HideCursor(void) {
    bool (*real)(void) = dlsym(RTLD_NEXT, "SDL_HideCursor");
    fprintf(stderr, "hands: the pointer is hidden\n");
    return real();
}

void SDL_PumpEvents(void) {
    void (*real)(void) = dlsym(RTLD_NEXT, "SDL_PumpEvents");
    // The backend also pumps while it compiles the shaders, which takes longer on some days than on others.
    if (began == 0) {
        real();
        return;
    }
    const Uint64 now = SDL_GetTicks();
    while (next < count && acts[next].at <= (int)(now - began)) {
        if (strcmp(acts[next].what, "until") == 0) {
            if (!may_go_on(acts[next].a)) {
                static int told = -1;
                if (told != next) fprintf(stderr, "hands: waiting for go%d\n", acts[next].a);
                told = next;
                break;
            }
            began = now - (Uint64)acts[next++].at;
            continue;
        }
        // With the made-up wheel, a late picture moves all that follows. Otherwise a pedal could be pressed and let go in the
        // same moment, and the game would never see it.
        if (getenv("BASE") != NULL) began = now - (Uint64)acts[next].at;
        act(&acts[next++]);
    }
    real();
}

int SDL_PeepEvents(SDL_Event *events, int most, SDL_EventAction action, Uint32 first, Uint32 last) {
    int (*real)(SDL_Event *, int, SDL_EventAction, Uint32, Uint32) = dlsym(RTLD_NEXT, "SDL_PeepEvents");
    if (began == 0) began = SDL_GetTicks();
    return real(events, most, action, first, last);
}

void SDL_Quit(void) {
    void (*real)(void) = dlsym(RTLD_NEXT, "SDL_Quit");
    base_end();
    real();
}
