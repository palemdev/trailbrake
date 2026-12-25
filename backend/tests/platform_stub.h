// A stand-in for the Vulkan part, so that api.c, platform.c and audio.c can be tested alone. It
// checks everything that tb_internal.h promises to that part, and aborts if a promise is broken.
#ifndef TB_PLATFORM_STUB_H
#define TB_PLATFORM_STUB_H

#include "../src/tb_internal.h"
#include <pthread.h>

typedef struct Stub {
    int32_t init_result; // what tb_gfx_init returns; set before tb_init
    int inits, shutdowns;
    int window_changes;
    uint64_t scenes;     // drawn by tb_gfx_frame and tb_gfx_offscreen
    uint32_t init_flags;
    char shader_dir[4096];
} Stub;

extern Stub stub;

pthread_t stub_owner(void); // the thread that called tb_init

// Prints the failed check and ends the process, from any thread.
_Noreturn void check_failed(const char *file, int line, const char *what);
#define CHECK(condition) ((condition) ? (void)0 : check_failed(__FILE__, __LINE__, #condition))

#endif
