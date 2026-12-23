// Hands for game/check.sh: loaded before SDL, it adds a gamepad and sends input at given times. Nothing else can press
// a button on a desktop that has no devices.
//
//   HANDS=FILE LD_PRELOAD=hands.so game ...
//
// Each line of the file is a time in ms since the game's first look at its events, what happens, and two numbers:
//   axis AXIS VALUE | button BUTTON DOWN | key SCANCODE DOWN | mouse RIGHT DOWN | quit 0 0
// The gamepad is there before the game asks for one.
#define _GNU_SOURCE
#include <SDL3/SDL.h>
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    int at;
    char what[8];
    int a, b;
} Act;

static Act acts[64];
static int count, next;
static Uint64 began;
static SDL_Joystick *pad;

static void give_up(const char *what) {
    fprintf(stderr, "hands: %s: %s\n", what, SDL_GetError());
    exit(3);
}

bool SDL_Init(SDL_InitFlags flags) {
    bool (*real)(SDL_InitFlags) = dlsym(RTLD_NEXT, "SDL_Init");
    if (!real(flags)) return false;
    FILE *file = fopen(getenv("HANDS"), "r");
    if (file == NULL) give_up("no list");
    while (count < 64 && fscanf(file, "%d %7s %d %d", &acts[count].at, acts[count].what, &acts[count].a, &acts[count].b) == 4) count++;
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
    pad = SDL_OpenJoystick(SDL_AttachVirtualJoystick(&desc));
    if (pad == NULL) give_up("no gamepad");
    SDL_SetJoystickVirtualAxis(pad, SDL_GAMEPAD_AXIS_LEFT_TRIGGER, SDL_JOYSTICK_AXIS_MIN);
    SDL_SetJoystickVirtualAxis(pad, SDL_GAMEPAD_AXIS_RIGHT_TRIGGER, SDL_JOYSTICK_AXIS_MIN);
    return true;
}

static void act(const Act *it) {
    SDL_Event event;
    memset(&event, 0, sizeof event);
    if (strcmp(it->what, "axis") == 0) {
        SDL_SetJoystickVirtualAxis(pad, it->a, (Sint16)it->b);
        return;
    }
    if (strcmp(it->what, "button") == 0) {
        SDL_SetJoystickVirtualButton(pad, it->a, it->b != 0);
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
    } else {
        event.type = SDL_EVENT_QUIT;
    }
    SDL_PushEvent(&event);
}

void SDL_PumpEvents(void) {
    void (*real)(void) = dlsym(RTLD_NEXT, "SDL_PumpEvents");
    if (began == 0) began = SDL_GetTicks();
    while (next < count && acts[next].at <= (int)(SDL_GetTicks() - began)) act(&acts[next++]);
    real();
}
