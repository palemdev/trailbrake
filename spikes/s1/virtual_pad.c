// A gamepad for tests, inside one process: `LD_PRELOAD=virtual_pad.so s1 play SHADERS`. No other program sees it.
//
// It takes the place of SDL_PumpEvents. The first call adds the pad and later ones move it: sticks and triggers after
// 0.3 s, A after 1 s, B after 1.5 s. The pad goes away after 5 s. It prints each rumble that it is asked for.
#include <SDL3/SDL.h>
#include <dlfcn.h>
#include <stdio.h>
#include <string.h>

static SDL_JoystickID id;
static SDL_Joystick *pad;
static Uint64 start;

static bool SDLCALL on_rumble(void *unused, Uint16 low, Uint16 high) {
    (void)unused;
    fprintf(stderr, "virtual pad: rumble %u %u\n", low, high);
    return true;
}

static void add(void) {
    SDL_VirtualJoystickDesc desc;
    SDL_INIT_INTERFACE(&desc);
    desc.type = SDL_JOYSTICK_TYPE_GAMEPAD;
    desc.naxes = SDL_GAMEPAD_AXIS_COUNT;
    desc.nbuttons = SDL_GAMEPAD_BUTTON_COUNT;
    desc.axis_mask = (1u << SDL_GAMEPAD_AXIS_COUNT) - 1;
    desc.button_mask = (1u << SDL_GAMEPAD_BUTTON_COUNT) - 1;
    desc.name = "Virtual pad";
    desc.Rumble = on_rumble;
    id = SDL_AttachVirtualJoystick(&desc);
    pad = SDL_OpenJoystick(id);
    start = SDL_GetTicks();
    if (pad == NULL) fprintf(stderr, "virtual pad: %s\n", SDL_GetError());
}

static void move(void) {
    const Uint64 now = SDL_GetTicks() - start;
    if (now > 5000) {
        SDL_CloseJoystick(pad);
        SDL_DetachVirtualJoystick(id);
        pad = NULL;
        return;
    }
    // Left stick half left and fully down, right stick fully right and half up, triggers a quarter and full.
    const Sint16 axes[] = {-16384, 32767, 32767, -16384, -16384, 32767};
    // SDL takes the first value of a stick as its rest, and reports the axis only once it leaves that.
    for (int i = 0; i < 6; i++) SDL_SetJoystickVirtualAxis(pad, i, now > 300 ? axes[i] : i < 4 ? 0 : -32768);
    SDL_SetJoystickVirtualButton(pad, SDL_GAMEPAD_BUTTON_SOUTH, now > 1000 && now < 1200);
    SDL_SetJoystickVirtualButton(pad, SDL_GAMEPAD_BUTTON_EAST, now > 1500 && now < 1700);
    SDL_SetJoystickVirtualButton(pad, SDL_GAMEPAD_BUTTON_DPAD_LEFT, now > 1000);
}

void SDL_PumpEvents(void) {
    static void (*real)(void);
    if (real == NULL) {
        void *symbol = dlsym(RTLD_NEXT, "SDL_PumpEvents");
        memcpy(&real, &symbol, sizeof real);
        add();
    }
    if (pad != NULL) move();
    real();
}
