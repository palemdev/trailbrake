// game/hands.c for macOS, where a library that is loaded first has to name the functions that it replaces:
//
//   HANDS=FILE DYLD_INSERT_LIBRARIES=hands.dylib game ...
#include <SDL3/SDL.h>
#include <dlfcn.h>
#include <string.h>

// dlsym gives the functions of this file again, so they would call themselves. What this library names itself is SDL's.
static void *real_function(const char *name) {
    if (strcmp(name, "SDL_Init") == 0) return (void *)SDL_Init;
    if (strcmp(name, "SDL_ShowCursor") == 0) return (void *)SDL_ShowCursor;
    if (strcmp(name, "SDL_HideCursor") == 0) return (void *)SDL_HideCursor;
    if (strcmp(name, "SDL_PeepEvents") == 0) return (void *)SDL_PeepEvents;
    if (strcmp(name, "SDL_Quit") == 0) return (void *)SDL_Quit;
    return (void *)SDL_PumpEvents;
}

#define dlsym(where, name) (real_function(name))
#define SDL_Init hands_init
#define SDL_ShowCursor hands_show_cursor
#define SDL_HideCursor hands_hide_cursor
#define SDL_PumpEvents hands_pump_events
#define SDL_PeepEvents hands_peep_events
#define SDL_Quit hands_quit
// Of the made-up wheel in game/base.c, which calls none of SDL's.
#define SDL_IsJoystickHaptic base_IsJoystickHaptic
#define SDL_OpenHapticFromJoystick base_OpenHapticFromJoystick
#define SDL_GetHapticFeatures base_GetHapticFeatures
#define SDL_CreateHapticEffect base_CreateHapticEffect
#define SDL_RunHapticEffect base_RunHapticEffect
#define SDL_UpdateHapticEffect base_UpdateHapticEffect
#define SDL_CloseHaptic base_CloseHaptic
#include "../../game/hands.c"
#undef dlsym
#undef SDL_Init
#undef SDL_ShowCursor
#undef SDL_HideCursor
#undef SDL_PumpEvents
#undef SDL_PeepEvents
#undef SDL_Quit
#undef SDL_IsJoystickHaptic
#undef SDL_OpenHapticFromJoystick
#undef SDL_GetHapticFeatures
#undef SDL_CreateHapticEffect
#undef SDL_RunHapticEffect
#undef SDL_UpdateHapticEffect
#undef SDL_CloseHaptic

#define IN_PLACE_OF(name, mine) \
    __attribute__((used, section("__DATA,__interpose"))) static const struct { \
        const void *mine, *theirs; \
    } in_place_of_##name = {(const void *)mine, (const void *)name}

IN_PLACE_OF(SDL_Init, hands_init);
IN_PLACE_OF(SDL_ShowCursor, hands_show_cursor);
IN_PLACE_OF(SDL_HideCursor, hands_hide_cursor);
IN_PLACE_OF(SDL_PumpEvents, hands_pump_events);
IN_PLACE_OF(SDL_PeepEvents, hands_peep_events);
IN_PLACE_OF(SDL_Quit, hands_quit);
IN_PLACE_OF(SDL_IsJoystickHaptic, base_IsJoystickHaptic);
IN_PLACE_OF(SDL_OpenHapticFromJoystick, base_OpenHapticFromJoystick);
IN_PLACE_OF(SDL_GetHapticFeatures, base_GetHapticFeatures);
IN_PLACE_OF(SDL_CreateHapticEffect, base_CreateHapticEffect);
IN_PLACE_OF(SDL_RunHapticEffect, base_RunHapticEffect);
IN_PLACE_OF(SDL_UpdateHapticEffect, base_UpdateHapticEffect);
IN_PLACE_OF(SDL_CloseHaptic, base_CloseHaptic);
