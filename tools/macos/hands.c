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
    return (void *)SDL_PumpEvents;
}

#define dlsym(where, name) (real_function(name))
#define SDL_Init hands_init
#define SDL_ShowCursor hands_show_cursor
#define SDL_HideCursor hands_hide_cursor
#define SDL_PumpEvents hands_pump_events
#include "../../game/hands.c"
#undef dlsym
#undef SDL_Init
#undef SDL_ShowCursor
#undef SDL_HideCursor
#undef SDL_PumpEvents

#define IN_PLACE_OF(name, mine) \
    __attribute__((used, section("__DATA,__interpose"))) static const struct { \
        const void *mine, *theirs; \
    } in_place_of_##name = {(const void *)mine, (const void *)name}

IN_PLACE_OF(SDL_Init, hands_init);
IN_PLACE_OF(SDL_ShowCursor, hands_show_cursor);
IN_PLACE_OF(SDL_HideCursor, hands_hide_cursor);
IN_PLACE_OF(SDL_PumpEvents, hands_pump_events);
