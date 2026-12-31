// A page can't start other programs, and Emscripten's SDL leaves out the functions for it. So none ever starts here, and the
// demo doesn't ask which versions are out: tb_platform_ask says TB_ERR_PLATFORM, as on a computer without curl and wget.
#include <SDL3/SDL.h>

SDL_Process *SDL_CreateProcessWithProperties(SDL_PropertiesID how) {
    (void)how;
    SDL_Unsupported();
    return NULL;
}

SDL_IOStream *SDL_GetProcessOutput(SDL_Process *process) {
    (void)process;
    return NULL;
}

bool SDL_WaitProcess(SDL_Process *process, bool block, int *code) {
    (void)process, (void)block, (void)code;
    return false;
}

bool SDL_KillProcess(SDL_Process *process, bool force) {
    (void)process, (void)force;
    return false;
}

void SDL_DestroyProcess(SDL_Process *process) {
    (void)process;
}
