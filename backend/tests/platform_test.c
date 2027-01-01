// Tests of api.c, platform.c and audio.c on SDL's dummy drivers. Run it through platform.sh.
//
//   platform_test          runs every case, each in a process of its own, since tb_init works once
//   platform_test CASE     runs one case in this process
//
// The linker redirects a few SDL calls of the backend to the __wrap_ functions below (--wrap).
#define _GNU_SOURCE
#include "platform_stub.h"
#include <fcntl.h>
#include <float.h>
#include <math.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define COUNT(array) (sizeof(array) / sizeof((array)[0]))
#define TIME_LIMIT_S 120 // per case; a call that doesn't return ends the case with SIGALRM

// ---- Redirected SDL calls --------------------------------------------------------------------

static float fake_density = 0.0f; // 0: ask SDL
static int asked_width, asked_height;
static bool refuse_audio = false;

SDL_Window *__real_SDL_CreateWindow(const char *title, int w, int h, SDL_WindowFlags flags);
SDL_Window *__wrap_SDL_CreateWindow(const char *title, int w, int h, SDL_WindowFlags flags);
float __real_SDL_GetWindowPixelDensity(SDL_Window *window);
float __wrap_SDL_GetWindowPixelDensity(SDL_Window *window);
bool __real_SDL_SetWindowSize(SDL_Window *window, int w, int h);
bool __wrap_SDL_SetWindowSize(SDL_Window *window, int w, int h);
bool __real_SDL_PutAudioStreamData(SDL_AudioStream *stream, const void *data, int bytes);
bool __wrap_SDL_PutAudioStreamData(SDL_AudioStream *stream, const void *data, int bytes);

SDL_AudioStream *__real_SDL_OpenAudioDeviceStream(SDL_AudioDeviceID device, const SDL_AudioSpec *spec,
                                                  SDL_AudioStreamCallback feed, void *data);
SDL_AudioStream *__wrap_SDL_OpenAudioDeviceStream(SDL_AudioDeviceID device, const SDL_AudioSpec *spec,
                                                  SDL_AudioStreamCallback feed, void *data);

SDL_AudioStream *__wrap_SDL_OpenAudioDeviceStream(SDL_AudioDeviceID device, const SDL_AudioSpec *spec,
                                                  SDL_AudioStreamCallback feed, void *data) {
    if (!refuse_audio) return __real_SDL_OpenAudioDeviceStream(device, spec, feed, data);
    SDL_SetError("refused by the test");
    return NULL;
}

// The dummy driver has no Vulkan, so the flag is checked here and taken out.
SDL_Window *__wrap_SDL_CreateWindow(const char *title, int w, int h, SDL_WindowFlags flags) {
    CHECK(flags == (SDL_WINDOW_VULKAN | SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIGH_PIXEL_DENSITY
                    | SDL_WINDOW_HIDDEN));
    if (strcmp(SDL_GetCurrentVideoDriver(), "dummy") == 0) flags &= ~SDL_WINDOW_VULKAN;
    return __real_SDL_CreateWindow(title, w, h, flags);
}

float __wrap_SDL_GetWindowPixelDensity(SDL_Window *window) {
    return fake_density != 0.0f ? fake_density : __real_SDL_GetWindowPixelDensity(window);
}

bool __wrap_SDL_SetWindowSize(SDL_Window *window, int w, int h) {
    CHECK(w > 0 && h > 0);
    asked_width = w;
    asked_height = h;
    return __real_SDL_SetWindowSize(window, w, h);
}

// Records what reaches the device, but for silence before and after sounds.
#define MAX_HEARD (1u << 20)
static pthread_mutex_t heard_lock = PTHREAD_MUTEX_INITIALIZER;
static float heard[MAX_HEARD];
static size_t heard_count = 0;

bool __wrap_SDL_PutAudioStreamData(SDL_AudioStream *stream, const void *data, int bytes) {
    CHECK(bytes > 0 && bytes % 4 == 0);
    const float *samples = data;
    pthread_mutex_lock(&heard_lock);
    for (int i = 0; i < bytes / 4; i++) {
        CHECK(samples[i] >= -1.0f && samples[i] <= 1.0f);
        if (samples[i] != 0.0f && heard_count < MAX_HEARD) heard[heard_count++] = samples[i];
    }
    pthread_mutex_unlock(&heard_lock);
    return __real_SDL_PutAudioStreamData(stream, data, bytes);
}

// ---- Helpers ---------------------------------------------------------------------------------

static void sleep_ms(long ms) {
    struct timespec time = { ms / 1000, ms % 1000 * 1000000 };
    nanosleep(&time, NULL);
}

static int32_t start(uint32_t flags) {
    const TbConfig config = { 640, 480, flags, 48000 };
    return tb_init(&config, (const uint8_t *)"Test", 4, (const uint8_t *)"shaders", 7);
}

static void *garbage(void) {
    return (void *)(uintptr_t)0xdead0001; // not mapped, and not aligned
}

static TbCamera good_camera(void) {
    TbCamera camera;
    memset(&camera, 0, sizeof camera);
    camera.light.sun_direction[2] = 1.0f;
    return camera;
}

static void expect(int32_t result, bool state_allowed, bool thread_allowed) {
    CHECK((state_allowed && result == TB_ERR_STATE) || (thread_allowed && result == TB_ERR_THREAD));
}

// Calls every function but tb_init in a situation where it has to refuse. The addresses are not
// mapped, so this also shows that a refused call reads and writes nothing.
static void call_all_refused(bool state_allowed, bool thread_allowed) {
#define REFUSED(call) expect(call, state_allowed, thread_allowed)
    void *bad = garbage();
    REFUSED(tb_shutdown());
    REFUSED(tb_poll_events(bad, 100));
    REFUSED(tb_poll_events(NULL, 0));
    REFUSED(tb_pad_rumble(1, NAN, 2.0f, 100));
    REFUSED(tb_window_set_size(0, UINT32_MAX));
    REFUSED(tb_window_minimise());
    REFUSED(tb_window_restore());
    REFUSED(tb_window_set_fullscreen(1));
    REFUSED(tb_mouse_mode(99));
    REFUSED(tb_typing(1));
    REFUSED(tb_key_name(UINT32_MAX, bad, 100));
    REFUSED(tb_copy_text(bad, 100));
    REFUSED(tb_site_ask(TB_SITE_RELEASES));
    REFUSED(tb_site_read(bad, 100));
    REFUSED(tb_open_downloads());
    REFUSED(tb_computer(bad));
    REFUSED(tb_stats(bad));
    REFUSED(tb_graphics_set(UINT32_MAX, UINT32_MAX));
    REFUSED(tb_mesh_create(bad, 100, bad, 300));
    REFUSED(tb_mesh_destroy(-1));
    REFUSED(tb_texture_create(16, 16, bad, 1024));
    REFUSED(tb_texture_destroy(INT32_MAX));
    REFUSED(tb_frame_draw(bad, bad, 1, bad, 2, bad, 1, bad, bad, 1, bad, 2, bad, 1, bad));
    REFUSED(tb_frame_wait());
    REFUSED(tb_draw_offscreen(16, 16, bad, bad, 1, bad, 2, bad, 1, bad, bad, 1, bad, 2, bad, 1, bad, bad, 1024));
    REFUSED(tb_vr_state(bad));
    REFUSED(tb_vr_eyes(bad, 2));
    REFUSED(tb_vr_centre());
    REFUSED(tb_debug_provoke_validation());
    REFUSED(tb_audio_push(bad, 100));
    REFUSED(tb_audio_queued());
#undef REFUSED
}

typedef struct Refusal { bool state_allowed, thread_allowed; } Refusal;

static void *refused_thread(void *argument) {
    const Refusal *refusal = argument;
    call_all_refused(refusal->state_allowed, refusal->thread_allowed);
    expect(start(TB_INIT_HEADLESS), refusal->state_allowed, refusal->thread_allowed);
    return NULL;
}

static void on_other_thread(bool state_allowed, bool thread_allowed) {
    Refusal refusal = { state_allowed, thread_allowed };
    pthread_t thread;
    CHECK(pthread_create(&thread, NULL, refused_thread, &refusal) == 0);
    CHECK(pthread_join(thread, NULL) == 0);
}

// Everything that is pending, up to `max`.
static size_t drain(TbEvent *out, size_t max) {
    int32_t count = tb_poll_events(out, max);
    CHECK(count >= 0 && (size_t)count <= max);
    return (size_t)count;
}

static void discard_events(void) {
    TbEvent events[64];
    while (drain(events, 64) == 64) {}
}

static void push(SDL_Event event) {
    CHECK(SDL_PushEvent(&event));
}

static SDL_Event event_of(SDL_EventType type) {
    SDL_Event event;
    SDL_zero(event);
    event.type = type;
    return event;
}

static void push_window_event(SDL_EventType type, int a, int b) {
    SDL_Event event = event_of(type);
    event.window.windowID = SDL_GetWindowID(tb_platform_window());
    event.window.data1 = a;
    event.window.data2 = b;
    push(event);
}

// ---- State and threads -----------------------------------------------------------------------

static void *before_init_thread(void *unused) {
    (void)unused;
    call_all_refused(true, false);
    return NULL;
}

static void test_before_init(void) {
    call_all_refused(true, false);
    pthread_t thread;
    CHECK(pthread_create(&thread, NULL, before_init_thread, NULL) == 0);
    CHECK(pthread_join(thread, NULL) == 0);
}

static void test_wrong_thread(void) {
    CHECK(start(0) == TB_OK);
    CHECK(start(0) == TB_ERR_STATE); // at most once
    on_other_thread(false, true);
    CHECK(tb_shutdown() == TB_OK);
}

static void test_after_shutdown(void) {
    CHECK(start(0) == TB_OK);
    CHECK(tb_shutdown() == TB_OK);
    CHECK(stub.inits == 1 && stub.shutdowns == 1);
    CHECK(SDL_WasInit(0) == 0);
    call_all_refused(true, false);
    CHECK(start(0) == TB_ERR_STATE);
    on_other_thread(true, false);
}

static atomic_bool stop_hammering;
static atomic_bool init_was_called;
static atomic_uint_fast64_t hammer_rounds;

static void *hammer(void *unused) {
    (void)unused;
    while (!atomic_load(&stop_hammering)) {
        // Read first: once this is set, tb_init belongs to the main thread.
        bool late = atomic_load(&init_was_called);
        call_all_refused(true, true);
        if (late) expect(start(0), true, true);
        atomic_fetch_add(&hammer_rounds, 1);
    }
    return NULL;
}

static void start_hammers(pthread_t *threads, size_t count) {
    for (size_t i = 0; i < count; i++) CHECK(pthread_create(&threads[i], NULL, hammer, NULL) == 0);
}

static void stop_hammers(pthread_t *threads, size_t count) {
    atomic_store(&stop_hammering, true);
    for (size_t i = 0; i < count; i++) CHECK(pthread_join(threads[i], NULL) == 0);
}

// Other threads call everything while the main thread starts, runs and stops the backend.
static void test_hammered_lifecycle(void) {
    pthread_t threads[4];
    start_hammers(threads, COUNT(threads));
    while (atomic_load(&hammer_rounds) < 100) sleep_ms(1);
    CHECK(start(0) == TB_OK);
    atomic_store(&init_was_called, true);
    for (int i = 0; i < 100; i++) {
        TbEvent events[8];
        TbStats stats;
        float samples[480] = { 0.1f };
        CHECK(tb_poll_events(events, 8) >= 0);
        CHECK(tb_stats(&stats) == TB_OK);
        int32_t pushed = tb_audio_push(samples, COUNT(samples));
        CHECK(pushed == TB_OK || pushed == TB_ERR_LIMIT);
        sleep_ms(1);
    }
    CHECK(tb_shutdown() == TB_OK);
    uint64_t rounds = atomic_load(&hammer_rounds);
    while (atomic_load(&hammer_rounds) < rounds + 100) sleep_ms(1);
    stop_hammers(threads, COUNT(threads));
}

static pthread_barrier_t starting_line;
static atomic_int winners;

static void *racer(void *unused) {
    (void)unused;
    pthread_barrier_wait(&starting_line);
    int32_t result = start(TB_INIT_HEADLESS | TB_INIT_NO_AUDIO);
    if (result == TB_OK) {
        atomic_fetch_add(&winners, 1);
        CHECK(tb_audio_queued() == TB_ERR_STATE);
        CHECK(tb_shutdown() == TB_OK);
    } else {
        expect(result, true, true);
    }
    return NULL;
}

static void test_init_race(void) {
    pthread_t threads[8];
    CHECK(pthread_barrier_init(&starting_line, NULL, COUNT(threads)) == 0);
    for (size_t i = 0; i < COUNT(threads); i++) CHECK(pthread_create(&threads[i], NULL, racer, NULL) == 0);
    for (size_t i = 0; i < COUNT(threads); i++) CHECK(pthread_join(threads[i], NULL) == 0);
    CHECK(atomic_load(&winners) == 1 && stub.inits == 1 && stub.shutdowns == 1);
}

static void *start_and_leave(void *id) {
    *(pthread_t *)id = pthread_self();
    CHECK(start(TB_INIT_HEADLESS | TB_INIT_NO_AUDIO) == TB_OK);
    return NULL;
}

static void *report_id(void *id) {
    *(pthread_t *)id = pthread_self();
    call_all_refused(false, true);
    return NULL;
}

// The owner ends without a shutdown. A later thread with the same id must not take over.
static void test_owner_gone(void) {
    pthread_t thread, owner_id, id;
    CHECK(pthread_create(&thread, NULL, start_and_leave, &owner_id) == 0);
    CHECK(pthread_join(thread, NULL) == 0);
    int reused = 0;
    for (int i = 0; i < 50; i++) {
        CHECK(pthread_create(&thread, NULL, report_id, &id) == 0);
        CHECK(pthread_join(thread, NULL) == 0);
        reused += pthread_equal(id, owner_id) != 0;
    }
    printf("    %d of 50 threads reused the owner's id\n", reused);
    _exit(0); // nobody is left who could shut down, so skip the leak check
}

// ---- tb_init ---------------------------------------------------------------------------------

static int32_t init_text(const char *title, size_t title_len, const char *dir, size_t dir_len) {
    const TbConfig config = { 640, 480, TB_INIT_HEADLESS | TB_INIT_NO_AUDIO, 48000 };
    return tb_init(&config, (const uint8_t *)title, title_len, (const uint8_t *)dir, dir_len);
}

static void test_init_arguments(void) {
    const TbConfig bad[] = {
        { 0, 480, 0, 48000 }, { 640, 0, 0, 48000 }, { 16385, 480, 0, 48000 }, { 640, UINT32_MAX, 0, 48000 },
        { 640, 480, 64, 48000 }, { 640, 480, UINT32_MAX, 48000 },
        { 640, 480, TB_INIT_VR | TB_INIT_HEADLESS, 48000 }, { 640, 480, 0, 0 }, { 640, 480, 0, 7999 },
        { 640, 480, 0, 192001 }, { 640, 480, 0, UINT32_MAX },
    };
    for (size_t i = 0; i < COUNT(bad); i++) {
        CHECK(tb_init(&bad[i], NULL, 0, (const uint8_t *)"s", 1) == TB_ERR_ARGUMENT);
    }
    CHECK(tb_init(NULL, NULL, 0, NULL, 0) == TB_ERR_ARGUMENT);

    static char big[5000];
    memset(big, 'a', sizeof big);
    CHECK(init_text(NULL, 1, "s", 1) == TB_ERR_ARGUMENT);
    CHECK(init_text("t", 1, NULL, 1) == TB_ERR_ARGUMENT);
    CHECK(init_text(big, 256, "s", 1) == TB_ERR_ARGUMENT);
    CHECK(init_text("t", 1, big, 4096) == TB_ERR_ARGUMENT);
    CHECK(init_text(garbage(), SIZE_MAX, "s", 1) == TB_ERR_ARGUMENT); // refused by its length alone
    CHECK(init_text("t", 1, garbage(), SIZE_MAX) == TB_ERR_ARGUMENT);
    CHECK(init_text("a\0b", 3, "s", 1) == TB_ERR_ARGUMENT);
    CHECK(init_text("t", 1, "s\0", 2) == TB_ERR_ARGUMENT);

    static const char *const not_utf8[] = {
        "\x80", "\xbf", "\xc0\x80", "\xc1\xbf", "\xc3", "\xc3(", "\xe2\x82", "\xe2(\xa1", "\xe0\x80\x80",
        "\xed\xa0\x80", "\xf0\x80\x80\x80", "\xf4\x90\x80\x80", "\xf0\x9f\x98", "\xf5\x80\x80\x80", "\xff", "a\xfe",
    };
    for (size_t i = 0; i < COUNT(not_utf8); i++) {
        CHECK(init_text(not_utf8[i], strlen(not_utf8[i]), "s", 1) == TB_ERR_ARGUMENT);
    }

    // None of these calls started anything, so tb_init still works, with texts at the limit.
    call_all_refused(true, false);
    CHECK(stub.inits == 0);
    memcpy(big, "\xc3\xa9\xe2\x82\xac\xf0\x9f\x98\x80\xed\x9f\xbf\xf4\x8f\xbf\xbf", 16);
    CHECK(init_text(big, 255, big, 4095) == TB_OK);
    CHECK(strlen(stub.shader_dir) == 4095 && memcmp(stub.shader_dir, big, 4095) == 0);
    CHECK(tb_shutdown() == TB_OK);
}

static void check_dead(int32_t result, int32_t expected) {
    CHECK(result == expected);
    CHECK(SDL_WasInit(0) == 0);
    CHECK(tb_platform_window() == NULL);
    CHECK(stub.shutdowns == 0);
    call_all_refused(true, false);
    CHECK(start(TB_INIT_HEADLESS) == TB_ERR_STATE);
    on_other_thread(true, false);
}

static void test_no_video(void) {
    setenv("SDL_VIDEO_DRIVER", "none-such", 1);
    check_dead(start(0), TB_ERR_PLATFORM);
}

static uint64_t underruns(void) {
    TbStats stats;
    CHECK(tb_stats(&stats) == TB_OK);
    return stats.audio_underruns;
}

// The game goes on, and what it pushes is dropped, however much it is. Bad calls are still refused.
static void test_no_audio_device(void) {
    setenv("SDL_AUDIO_DRIVER", "none-such", 1);
    CHECK(start(0) == TB_OK);
    static float samples[48000] = { 0.5f, NAN };
    for (int i = 0; i < 10; i++) {
        CHECK(tb_audio_push(samples, COUNT(samples)) == TB_OK);
        CHECK(tb_audio_queued() == 0);
    }
    CHECK(tb_audio_push(garbage(), 0) == TB_OK);
    CHECK(tb_audio_push(NULL, 1) == TB_ERR_ARGUMENT);
    CHECK(underruns() == 0);
    on_other_thread(false, true);
    TbEvent out[8];
    (void)drain(out, 8);
    CHECK(tb_shutdown() == TB_OK);
    call_all_refused(true, false);
}

// The driver is there, but it can't open an output.
static void test_no_audio_output(void) {
    refuse_audio = true;
    CHECK(start(0) == TB_OK);
    CHECK(tb_audio_push((const float[]){ 0.5f }, 1) == TB_OK);
    CHECK(tb_audio_queued() == 0);
    CHECK(tb_shutdown() == TB_OK);
}

static void test_no_graphics(void) {
    stub.init_result = TB_ERR_GRAPHICS;
    check_dead(start(0), TB_ERR_GRAPHICS);
}

static void test_headless(void) {
    TbEvent events[8];
    CHECK(start(TB_INIT_HEADLESS | TB_INIT_VALIDATION) == TB_OK);
    CHECK(tb_window_set_size(100, 100) == TB_ERR_STATE);
    CHECK(tb_window_set_size(0, 100) == TB_ERR_ARGUMENT);
    CHECK(tb_window_minimise() == TB_ERR_STATE);
    CHECK(tb_window_restore() == TB_ERR_STATE);
    CHECK(tb_window_set_fullscreen(1) == TB_ERR_STATE);
    CHECK(tb_mouse_mode(TB_MOUSE_HIDDEN) == TB_ERR_STATE);
    CHECK(tb_key_name(SDL_SCANCODE_W, garbage(), 100) == TB_ERR_STATE);
    CHECK(tb_typing(1) == TB_ERR_STATE);
    CHECK(tb_copy_text((const uint8_t *)"a", 1) == TB_ERR_STATE);
    TbCamera camera = good_camera();
    uint8_t rgba[2 * 3 * 4] = { 0 };
    CHECK(tb_frame_draw(&camera, garbage(), 0, garbage(), 0, garbage(), 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL) == TB_ERR_STATE);
    CHECK(tb_frame_wait() == TB_ERR_STATE);
    CHECK(tb_draw_offscreen(2, 3, &camera, garbage(), 0, garbage(), 0, garbage(), 0,
                            NULL, NULL, 0, NULL, 0, NULL, 0, NULL, rgba, sizeof rgba) == TB_OK);
    CHECK(rgba[0] == 0x5a && rgba[sizeof rgba - 1] == 0x5a);
    CHECK(tb_debug_provoke_validation() == TB_OK);
    CHECK(tb_pad_rumble(1, 0, 0, 0) == TB_ERR_ARGUMENT);
    CHECK(tb_audio_queued() == 0); // sound is a separate flag
    discard_events();
    CHECK(raise(SIGTERM) == 0);
    CHECK(drain(events, 8) == 1 && events[0].kind == TB_EVENT_QUIT);
    CHECK(tb_shutdown() == TB_OK);
}

// ---- Arguments -------------------------------------------------------------------------------

static void test_arguments(void) {
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    const float samples[4] = { 0 };
    CHECK(tb_audio_push(samples, 4) == TB_ERR_STATE);
    CHECK(tb_audio_queued() == TB_ERR_STATE);
    CHECK(tb_debug_provoke_validation() == TB_ERR_STATE);

    CHECK(tb_poll_events(NULL, 1) == TB_ERR_ARGUMENT);
    CHECK(tb_poll_events(garbage(), 0) == 0);
    CHECK(tb_stats(NULL) == TB_ERR_ARGUMENT);
    TbVrState headset_state;
    memset(&headset_state, 0xaa, sizeof headset_state);
    CHECK(tb_vr_state(NULL) == TB_ERR_ARGUMENT);
    CHECK(tb_vr_state(&headset_state) == TB_OK && headset_state.eye_width == 7 && headset_state.spare == 0);
    TbVrEye seen[3];
    memset(seen, 0xaa, sizeof seen);
    CHECK(tb_vr_eyes(NULL, 2) == TB_ERR_ARGUMENT && tb_vr_eyes(seen, 1) == TB_ERR_ARGUMENT);
    CHECK(tb_vr_eyes(seen, 3) == TB_ERR_ARGUMENT && tb_vr_eyes(garbage(), SIZE_MAX) == TB_ERR_ARGUMENT);
    CHECK(tb_vr_eyes(seen, 2) == TB_OK && seen[0].place[0] == 0 && seen[1].sides[3] == 7);
    CHECK(tb_vr_centre() == TB_ERR_STATE);
    TbStats stats;
    memset(&stats, 0xff, sizeof stats);
    CHECK(tb_stats(&stats) == TB_OK && stats.audio_underruns == 0 && stats.validation_errors == 0);
    CHECK(tb_graphics_set(TB_QUALITY_HIGH, 100) == TB_OK);
    CHECK(tb_graphics_set(TB_QUALITY_PHOTO + 1, 100) == TB_ERR_ARGUMENT);
    CHECK(tb_window_set_size(0, 1) == TB_ERR_ARGUMENT);
    CHECK(tb_window_set_size(1, 16385) == TB_ERR_ARGUMENT);

    TbVertex vertices[3];
    memset(vertices, 0, sizeof vertices);
    uint32_t indices[4] = { 0, 1, 2, 0 };
    CHECK(tb_mesh_create(vertices, 3, indices, 4) == TB_ERR_ARGUMENT);
    CHECK(tb_mesh_create(vertices, 0, indices, 3) == TB_ERR_ARGUMENT);
    CHECK(tb_mesh_create(vertices, 3, indices, 0) == TB_ERR_ARGUMENT);
    CHECK(tb_mesh_create(NULL, 3, indices, 3) == TB_ERR_ARGUMENT);
    CHECK(tb_mesh_create(vertices, 3, NULL, 3) == TB_ERR_ARGUMENT);
    CHECK(tb_mesh_create(garbage(), TB_MAX_VERTICES + 1u, indices, 3) == TB_ERR_ARGUMENT);
    CHECK(tb_mesh_create(garbage(), SIZE_MAX / sizeof(TbVertex) + 2, indices, 3) == TB_ERR_ARGUMENT);
    CHECK(tb_mesh_create(garbage(), 3, indices, SIZE_MAX) == TB_ERR_ARGUMENT);
    static uint8_t blocks[2 * 3 * 16]; // two layers of 4, 2 and 1 pixels
    CHECK(tb_images_set(TB_IMAGES_SHEET, 4, 2, blocks, sizeof blocks) == TB_OK);
    CHECK(tb_images_set(TB_IMAGES_SHEET, 0, 0, NULL, 0) == TB_OK);
    CHECK(tb_images_set(TB_IMAGE_KINDS, 4, 2, blocks, sizeof blocks) == TB_ERR_ARGUMENT);
    CHECK(tb_images_set(TB_IMAGES_SHEET, 4, 2, blocks, sizeof blocks - 1) == TB_ERR_ARGUMENT);
    CHECK(tb_images_set(TB_IMAGES_SHEET, 4, 2, NULL, sizeof blocks) == TB_ERR_ARGUMENT);
    CHECK(tb_images_set(TB_IMAGES_SHEET, 4, 0, blocks, sizeof blocks) == TB_ERR_ARGUMENT);
    const uint32_t bad_sides[] = { 0, 1, 2, 3, 5, 6, 8192, 0x80000000u, UINT32_MAX };
    for (size_t i = 0; i < COUNT(bad_sides); i++) {
        CHECK(tb_images_set(TB_IMAGES_SHEET, bad_sides[i], 2, blocks, sizeof blocks) == TB_ERR_ARGUMENT);
    }
    CHECK(tb_images_set(TB_IMAGES_SHEET, 4, 129, garbage(), 129 * 3 * 16) == TB_ERR_ARGUMENT);
    CHECK(tb_images_set(TB_IMAGES_SHEET, 4, UINT32_MAX, garbage(), SIZE_MAX) == TB_ERR_ARGUMENT);
    vertices[2].colour[2] = INFINITY;
    CHECK(tb_mesh_create(vertices, 3, indices, 3) == TB_ERR_ARGUMENT);
    vertices[2].colour[2] = FLT_MAX;
    vertices[1].surface = UINT32_MAX; // NaN, if it were a float
    int32_t mesh = tb_mesh_create(vertices, 3, indices, 3);
    CHECK(mesh >= 0);

    uint8_t pixels[3 * 2 * 4] = { 0 };
    CHECK(tb_texture_create(3, 2, pixels, sizeof pixels - 1) == TB_ERR_ARGUMENT);
    CHECK(tb_texture_create(3, 2, NULL, sizeof pixels) == TB_ERR_ARGUMENT);
    CHECK(tb_texture_create(0, 2, pixels, 0) == TB_ERR_ARGUMENT);
    CHECK(tb_texture_create(0x10000, 0x10000, pixels, 0) == TB_ERR_ARGUMENT); // 2^34 bytes: 0 in 32 bits
    CHECK(tb_texture_create(0x80000000u, 2, pixels, 0) == TB_ERR_ARGUMENT);
    int32_t texture = tb_texture_create(3, 2, pixels, sizeof pixels);
    CHECK(texture > 0);

    TbCamera camera = good_camera();
    TbDraw draw;
    memset(&draw, 0, sizeof draw);
    draw.mesh = mesh;
    TbQuad quad;
    memset(&quad, 0, sizeof quad);
    quad.texture = texture;
    TbLineVertex lines[2];
    memset(lines, 0, sizeof lines);
#define FRAME() tb_frame_draw(&camera, &draw, 1, lines, 2, &quad, 1, NULL, NULL, 0, NULL, 0, NULL, 0, NULL)
    CHECK(FRAME() == TB_OK);
    CHECK(tb_frame_wait() == TB_OK);
    CHECK(tb_frame_draw(&camera, garbage(), 0, garbage(), 0, garbage(), 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL) == TB_OK);
    CHECK(tb_frame_draw(NULL, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL) == TB_ERR_ARGUMENT);
    CHECK(tb_frame_draw(&camera, NULL, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL) == TB_ERR_ARGUMENT);
    CHECK(tb_frame_draw(&camera, NULL, 0, NULL, 1, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL) == TB_ERR_ARGUMENT);
    CHECK(tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 1, NULL, NULL, 0, NULL, 0, NULL, 0, NULL) == TB_ERR_ARGUMENT);
    CHECK(tb_frame_draw(&camera, garbage(), TB_MAX_DRAWS + 1u, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL) == TB_ERR_ARGUMENT);
    CHECK(tb_frame_draw(&camera, NULL, 0, garbage(), TB_MAX_LINE_VERTICES + 1u, NULL, 0,
                        NULL, NULL, 0, NULL, 0, NULL, 0, NULL) == TB_ERR_ARGUMENT);
    CHECK(tb_frame_draw(&camera, NULL, 0, NULL, 0, garbage(), SIZE_MAX, NULL, NULL, 0, NULL, 0, NULL, 0, NULL) == TB_ERR_ARGUMENT);
    TbMirror mirror = {.camera = camera, .place = {1, 2, UINT32_MAX, UINT32_MAX}};
#define MIRRORED() tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 0, &mirror, &draw, 1, NULL, 0, NULL, 0, NULL)
    CHECK(MIRRORED() == TB_OK);
    CHECK(tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 0, &mirror, garbage(), 0, NULL, 0, NULL, 0, NULL) == TB_OK);
    CHECK(tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 0, &mirror, NULL, 1, NULL, 0, NULL, 0, NULL) == TB_ERR_ARGUMENT);
    CHECK(tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 0, &mirror, garbage(), TB_MAX_DRAWS + 1u, NULL, 0, NULL, 0, NULL) == TB_ERR_ARGUMENT);
    for (size_t i = 0; i < sizeof mirror.camera / sizeof(float); i++) {
        float *part = (float *)&mirror.camera + i, was = *part;
        *part = NAN;
        CHECK(MIRRORED() == TB_ERR_ARGUMENT);
        *part = was;
    }
    draw.tint[3] = INFINITY;
    CHECK(MIRRORED() == TB_ERR_ARGUMENT);
    draw.tint[3] = 0;
    draw.flags = TB_DRAW_SEE_THROUGH;
    CHECK(MIRRORED() == TB_ERR_ARGUMENT);
    draw.flags = 0;
    draw.mesh = -1;
    CHECK(MIRRORED() == TB_ERR_ARGUMENT);
    draw.mesh = mesh;

    TbSide sides[3];
    memset(sides, 0, sizeof sides);
    TbDraw side_draws[2] = {draw, draw};
#define BESIDE(count, draw_count) \
    tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, sides, count, side_draws, draw_count, NULL)
    CHECK(BESIDE(2, 0) == TB_OK);
    sides[1].draws = 2;
    CHECK(BESIDE(2, 2) == TB_OK);
    sides[0].draws = 1;
    sides[1].draws = 1;
    CHECK(BESIDE(2, 2) == TB_OK);
    // One, three, other numbers of draws than there are, also if their sum runs over 32 bits, and nothing at an address.
    CHECK(BESIDE(1, 1) == TB_ERR_ARGUMENT);
    CHECK(BESIDE(3, 2) == TB_ERR_ARGUMENT);
    CHECK(BESIDE(0, 2) == TB_ERR_ARGUMENT);
    CHECK(BESIDE(2, 1) == TB_ERR_ARGUMENT);
    CHECK(BESIDE(2, 0) == TB_ERR_ARGUMENT);
    sides[0].draws = UINT32_MAX;
    sides[1].draws = 3;
    CHECK(BESIDE(2, 2) == TB_ERR_ARGUMENT);
    sides[0].draws = sides[1].draws = 1;
    CHECK(BESIDE(SIZE_MAX, 2) == TB_ERR_ARGUMENT);
    CHECK(BESIDE(2, TB_MAX_SIDE_DRAWS + 1u) == TB_ERR_ARGUMENT);
    CHECK(tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 2, side_draws, 2, NULL) == TB_ERR_ARGUMENT);
    CHECK(tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, sides, 2, NULL, 2, NULL) == TB_ERR_ARGUMENT);
    sides[1].view_projection[15] = NAN;
    CHECK(BESIDE(2, 2) == TB_ERR_ARGUMENT);
    sides[1].view_projection[15] = 0;
    side_draws[1].tint[3] = INFINITY;
    CHECK(BESIDE(2, 2) == TB_ERR_ARGUMENT);
    side_draws[1].tint[3] = 0;
    side_draws[1].mesh = -1;
    CHECK(BESIDE(2, 2) == TB_ERR_ARGUMENT);

    TbHeadset headset = {.pane_width = 640, .pane_height = 360};
#define SEEN() tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, &headset)
    CHECK(SEEN() == TB_OK);
    sides[0].draws = sides[1].draws = 0;
    sides[1].view_projection[15] = 0;
    CHECK(tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, sides, 2, NULL, 0, &headset) == TB_ERR_ARGUMENT);
    for (int bit = 0; bit < 32; bit++) {
        headset.flags = 1u << bit;
        CHECK(SEEN() == (headset.flags == TB_PANE_HAS_WORLD ? TB_OK : TB_ERR_ARGUMENT));
    }
    headset.flags = 0;
    for (size_t i = 0; i < offsetof(TbHeadset, pane_width) / 4; i++) {
        ((float *)&headset)[i] = NAN;
        CHECK(SEEN() == TB_ERR_ARGUMENT);
        ((float *)&headset)[i] = 0;
    }
    headset.pane_height = 0;
    CHECK(SEEN() == TB_ERR_ARGUMENT);
    headset.pane_height = 8193;
    CHECK(SEEN() == TB_ERR_ARGUMENT);
    headset.pane_width = 0; // no headset
    CHECK(SEEN() == TB_OK);

    // Every float of a scene, one at a time.
    struct { void *data; size_t floats; } parts[] = {
        { &camera, sizeof camera / 4 }, { &draw, offsetof(TbDraw, mesh) / 4 },
        { &quad, offsetof(TbQuad, texture) / 4 }, { lines, sizeof lines / 4 },
    };
    const float hostile[] = { INFINITY, -INFINITY, NAN };
    for (size_t part = 0; part < COUNT(parts); part++) {
        for (size_t i = 0; i < parts[part].floats; i++) {
            unsigned char *at = (unsigned char *)parts[part].data + i * 4;
            float saved;
            memcpy(&saved, at, 4);
            for (size_t k = 0; k < COUNT(hostile); k++) {
                memcpy(at, &hostile[k], 4);
                CHECK(FRAME() == TB_ERR_ARGUMENT);
            }
            memcpy(at, &saved, 4);
        }
    }
    CHECK(FRAME() == TB_OK);
    for (uint32_t flags = 0; flags <= TB_DRAW_ALL_FLAGS; flags++) {
        draw.flags = flags; // a ghost can't be glass too
        CHECK(FRAME() == ((flags & TB_DRAW_GHOST) != 0 && (flags & TB_DRAW_GLASS) != 0 ? TB_ERR_ARGUMENT : TB_OK));
    }
    for (int bit = 8; bit < 32; bit++) {
        draw.flags = 1u << bit | TB_DRAW_MAP_NEAR;
        CHECK(FRAME() == TB_ERR_ARGUMENT);
    }
    draw.flags = 0;
    {
        float *const haze = &camera.light.haze_density;
        const float good[] = { 1.0f, 0.5f, 1e-45f, -0.0f, 0.0f }, bad[] = { -1e-45f, 1.0000001f, -1.0f, 3e38f };
        for (size_t k = 0; k < COUNT(bad); k++) {
            *haze = bad[k];
            CHECK(FRAME() == TB_ERR_ARGUMENT);
        }
        for (size_t k = 0; k < COUNT(good); k++) {
            *haze = good[k];
            CHECK(FRAME() == TB_OK);
        }
    }
    quad.flags = 0x80000000u;
    CHECK(FRAME() == TB_ERR_ARGUMENT);
    quad.flags = 0;
#undef FRAME

    CHECK(tb_draw_offscreen(3, 2, &camera, &draw, 1, lines, 2, &quad, 1,
                            NULL, NULL, 0, NULL, 0, NULL, 0, NULL, pixels, sizeof pixels) == TB_OK);
    CHECK(tb_draw_offscreen(3, 2, &camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, pixels, 23) == TB_ERR_ARGUMENT);
    CHECK(tb_draw_offscreen(3, 2, &camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 24) == TB_ERR_ARGUMENT);
    CHECK(tb_draw_offscreen(8193, 1, &camera, NULL, 0, NULL, 0, NULL, 0,
                            NULL, NULL, 0, NULL, 0, NULL, 0, NULL, garbage(), 32772) == TB_ERR_ARGUMENT);
    CHECK(tb_mesh_destroy(mesh) == TB_OK && tb_mesh_destroy(mesh) == TB_ERR_ARGUMENT);
    CHECK(tb_texture_destroy(texture) == TB_OK && tb_texture_destroy(texture) == TB_ERR_ARGUMENT);
    CHECK(tb_shutdown() == TB_OK);
}

// ---- Events ----------------------------------------------------------------------------------

static void test_events(void) {
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    discard_events();
    TbEvent out[32];
    CHECK(drain(out, 32) == 0);

    // Unknown events and repeats in between must not take up room.
    push(event_of(SDL_EVENT_USER));
    SDL_Event key = event_of(SDL_EVENT_KEY_DOWN);
    key.key.scancode = SDL_SCANCODE_W;
    key.key.down = true;
    key.key.timestamp = 12345;
    push(key);
    key.key.repeat = true;
    push(key);
    push(key);
    key = event_of(SDL_EVENT_KEY_UP);
    key.key.scancode = SDL_SCANCODE_W;
    push(key);
    push(event_of(SDL_EVENT_CLIPBOARD_UPDATE));
    SDL_Event motion = event_of(SDL_EVENT_MOUSE_MOTION);
    motion.motion.x = 100.75f;
    motion.motion.y = -0.25f;
    motion.motion.xrel = 3.5f;
    motion.motion.yrel = -2.0f;
    push(motion);
    SDL_Event button = event_of(SDL_EVENT_MOUSE_BUTTON_DOWN);
    button.button.button = SDL_BUTTON_RIGHT;
    button.button.down = true;
    button.button.x = 12.5f;
    button.button.y = 479;
    push(button);
    button.type = SDL_EVENT_MOUSE_BUTTON_UP;
    button.button.down = false;
    push(button);
    SDL_Event wheel = event_of(SDL_EVENT_MOUSE_WHEEL);
    wheel.wheel.x = -1.0f;
    wheel.wheel.y = 0.5f;
    push(wheel);
    push_window_event(SDL_EVENT_WINDOW_FOCUS_LOST, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_FOCUS_GAINED, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_ENTER_FULLSCREEN, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_LEAVE_FULLSCREEN, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_CLOSE_REQUESTED, 0, 0);
    push(event_of(SDL_EVENT_QUIT));

    const TbEvent expected[] = {
        { 12345, TB_EVENT_KEY, 0, SDL_SCANCODE_W, 1, 0, 0 },
        { 0, TB_EVENT_KEY, 0, SDL_SCANCODE_W, 0, 0, 0 },
        { 0, TB_EVENT_MOUSE_MOVE, 0, 100, -1, 3.5f, -2.0f },
        { 0, TB_EVENT_MOUSE_BUTTON, 0, SDL_BUTTON_RIGHT, 1, 12, 479 },
        { 0, TB_EVENT_MOUSE_BUTTON, 0, SDL_BUTTON_RIGHT, 0, 12, 479 },
        { 0, TB_EVENT_MOUSE_WHEEL, 0, 0, 0, -1.0f, 0.5f },
        { 0, TB_EVENT_FOCUS, 0, 0, 0, 0, 0 },
        { 0, TB_EVENT_FOCUS, 0, 1, 0, 0, 0 },
        { 0, TB_EVENT_FULLSCREEN, 0, 1, 0, 0, 0 },
        { 0, TB_EVENT_FULLSCREEN, 0, 0, 0, 0, 0 },
        { 0, TB_EVENT_QUIT, 0, 0, 0, 0, 0 },
        { 0, TB_EVENT_QUIT, 0, 0, 0, 0, 0 },
    };
    // In slices of three, so that events beyond the slice have to wait.
    size_t count = 0;
    for (;;) {
        TbEvent some[4];
        memset(some, 0xee, sizeof some);
        size_t got = drain(some, 3);
        const unsigned char *beyond = (const unsigned char *)&some[got];
        for (size_t i = 0; i < (4 - got) * sizeof(TbEvent); i++) CHECK(beyond[i] == 0xee);
        CHECK(count + got <= COUNT(out));
        memcpy(out + count, some, got * sizeof(TbEvent));
        count += got;
        if (got < 3) break;
    }
    CHECK(count == COUNT(expected));
    for (size_t i = 0; i < count; i++) {
        CHECK(out[i].time_ns != 0 && (expected[i].time_ns == 0 || expected[i].time_ns == out[i].time_ns));
        CHECK(out[i].kind == expected[i].kind && out[i].device == expected[i].device);
        CHECK(out[i].a == expected[i].a && out[i].b == expected[i].b);
        CHECK(out[i].x == expected[i].x && out[i].y == expected[i].y);
    }

    // Values that no real device sends.
    motion.motion.xrel = INFINITY;
    motion.motion.yrel = NAN;
    motion.motion.x = NAN;
    motion.motion.y = -FLT_MAX;
    push(motion);
    key.key.scancode = (SDL_Scancode)100000;
    push(key);
    SDL_Event axis = event_of(SDL_EVENT_GAMEPAD_AXIS_MOTION);
    axis.gaxis.which = 77; // no such pad
    push(axis);
    SDL_Event added = event_of(SDL_EVENT_GAMEPAD_ADDED);
    added.gdevice.which = 77;
    push(added);
    CHECK(drain(out, 32) == 1);
    CHECK(out[0].kind == TB_EVENT_MOUSE_MOVE && out[0].x == 0.0f && out[0].y == 0.0f);
    CHECK(out[0].a == 0 && out[0].b == -1000000);
    CHECK(tb_shutdown() == TB_OK);
}

// A long queue comes out whole and in order.
static void test_event_flood(void) {
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    discard_events();
    enum { SENT = 20000 };
    for (int i = 0; i < SENT; i++) {
        SDL_Event wheel = event_of(SDL_EVENT_MOUSE_WHEEL);
        wheel.wheel.y = (float)(i + 1);
        push(wheel);
        push(event_of(SDL_EVENT_USER));
    }
    int seen = 0;
    static TbEvent out[777];
    size_t got;
    do {
        got = drain(out, COUNT(out));
        for (size_t i = 0; i < got; i++) CHECK(out[i].y == (float)++seen);
    } while (got == COUNT(out));
    CHECK(seen == SENT);
    CHECK(tb_shutdown() == TB_OK);
}

static void test_window(void) {
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    SDL_Window *window = tb_platform_window();
    CHECK(window != NULL && strcmp(SDL_GetWindowTitle(window), "Test") == 0);
    int width, height;
    CHECK(SDL_GetWindowSizeInPixels(window, &width, &height) && width == 640 && height == 480);
    discard_events();
    TbEvent out[8];

    // A real resize.
    int before = stub.window_changes;
    CHECK(tb_window_set_size(800, 600) == TB_OK);
    CHECK(stub.window_changes == before + 1);
    CHECK(drain(out, 8) == 1);
    CHECK(out[0].kind == TB_EVENT_RESIZED && out[0].a == 800 && out[0].b == 600);
    CHECK(stub.window_changes == before + 2);
    CHECK(drain(out, 8) == 0 && stub.window_changes == before + 2);

    // The event for the size is out of the slice's reach, but the graphics part hears of it.
    sleep_ms(300); // then the window may have any size again
    CHECK(drain(out, 8) == 0);
    before = stub.window_changes;
    push(event_of(SDL_EVENT_QUIT));
    CHECK(SDL_SetWindowSize(window, 320, 200));
    CHECK(drain(out, 1) == 1 && out[0].kind == TB_EVENT_QUIT);
    CHECK(stub.window_changes == before + 1);
    CHECK(drain(out, 8) == 1 && out[0].kind == TB_EVENT_RESIZED && out[0].a == 320);

    // Minimised is reported once per change, and leaving a maximised state is not "restored".
    before = stub.window_changes;
    push_window_event(SDL_EVENT_WINDOW_RESTORED, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_MINIMIZED, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_MINIMIZED, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_RESTORED, 0, 0);
    push_window_event(SDL_EVENT_WINDOW_MINIMIZED, 0, 0);
    CHECK(drain(out, 8) == 3);
    CHECK(out[0].kind == TB_EVENT_MINIMISED && out[0].a == 1);
    CHECK(out[1].kind == TB_EVENT_MINIMISED && out[1].a == 0);
    CHECK(out[2].kind == TB_EVENT_MINIMISED && out[2].a == 1);
    CHECK(stub.window_changes == before + 1);
    push_window_event(SDL_EVENT_WINDOW_MAXIMIZED, 0, 0); // straight from minimised
    CHECK(drain(out, 8) == 1 && out[0].a == 0);

    // The dummy driver can't minimise, which has to come back as an error.
    CHECK(tb_window_minimise() == TB_ERR_PLATFORM);
    CHECK(tb_window_restore() == TB_ERR_PLATFORM);

    // Sizes are in pixels, SDL's in points.
    fake_density = 1.5f;
    CHECK(tb_window_set_size(1200, 1) == TB_OK && asked_width == 800 && asked_height == 1);
    discard_events();
    SDL_Event motion = event_of(SDL_EVENT_MOUSE_MOTION);
    motion.motion.xrel = 2.0f;
    motion.motion.x = 101.0f;
    push(motion);
    CHECK(drain(out, 8) == 1 && out[0].x == 3.0f && out[0].a == 151);
    SDL_Event button = event_of(SDL_EVENT_MOUSE_BUTTON_DOWN);
    button.button.x = 41.0f;
    button.button.y = 101.0f;
    push(button);
    CHECK(drain(out, 8) == 1 && out[0].x == 61.0f && out[0].y == 151.0f);
    // A captured mouse reports its own steps.
    CHECK(tb_mouse_mode(TB_MOUSE_CAPTURED) == TB_OK && tb_mouse_mode(TB_MOUSE_CAPTURED) == TB_OK);
    discard_events();
    push(motion);
    CHECK(drain(out, 8) == 1 && out[0].x == 2.0f);
    CHECK(tb_mouse_mode(TB_MOUSE_SHOWN) == TB_OK);
    discard_events();
    push(motion);
    CHECK(drain(out, 8) == 1 && out[0].x == 3.0f);
    fake_density = NAN;
    CHECK(tb_window_set_size(1200, 900) == TB_OK && asked_width == 1200 && asked_height == 900);
    fake_density = 0.0f;
    CHECK(tb_shutdown() == TB_OK);
}

static void check_limits(int min_width, int min_height, int max_width, int max_height) {
    SDL_Window *window = tb_platform_window();
    int width = -1, height = -1;
    CHECK(SDL_GetWindowMinimumSize(window, &width, &height) && width == min_width && height == min_height);
    CHECK(SDL_GetWindowMaximumSize(window, &width, &height) && width == max_width && height == max_height);
}

// Hyprland follows only the limits of a window. They hold the new size for a moment, then the user can
// resize the window again.
static void test_resize_limits(void) {
    TbEvent out[8];
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    CHECK((SDL_GetWindowFlags(tb_platform_window()) & SDL_WINDOW_HIDDEN) == 0);
    check_limits(640, 480, 640, 480); // so that it floats
    sleep_ms(300);
    (void)drain(out, 8);
    check_limits(0, 0, 0, 0);
    CHECK(tb_window_set_size(300, 200) == TB_OK);
    (void)drain(out, 8);
    check_limits(300, 200, 300, 200);
    CHECK(tb_window_set_size(900, 100) == TB_OK); // larger and smaller than the limits
    (void)drain(out, 8);
    check_limits(900, 100, 900, 100);
    sleep_ms(150);
    CHECK(tb_window_set_size(16384, 1) == TB_OK); // begins the wait anew
    sleep_ms(150);
    (void)drain(out, 8);
    check_limits(16384, 1, 16384, 1);
    sleep_ms(150);
    (void)drain(out, 8);
    check_limits(0, 0, 0, 0);
    int width = 0, height = 0;
    CHECK(SDL_GetWindowSize(tb_platform_window(), &width, &height) && width == 16384 && height == 1);
    CHECK(tb_window_set_size(640, 480) == TB_OK);
    CHECK(tb_shutdown() == TB_OK); // while it is pending
}

// The graphics part has to look at its swapchain after anything that may change the size in pixels.
static void test_window_changes(void) {
    static const SDL_EventType types[] = {
        SDL_EVENT_WINDOW_SHOWN, SDL_EVENT_WINDOW_EXPOSED, SDL_EVENT_WINDOW_RESIZED,
        SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED, SDL_EVENT_WINDOW_MINIMIZED, SDL_EVENT_WINDOW_MAXIMIZED,
        SDL_EVENT_WINDOW_RESTORED, SDL_EVENT_WINDOW_DISPLAY_CHANGED, SDL_EVENT_WINDOW_DISPLAY_SCALE_CHANGED,
        SDL_EVENT_WINDOW_ENTER_FULLSCREEN, SDL_EVENT_WINDOW_LEAVE_FULLSCREEN,
    };
    TbEvent out[8];
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    discard_events();
    for (size_t i = 0; i < COUNT(types); i++) {
        const int before = stub.window_changes;
        push_window_event(types[i], 640, 480);
        (void)drain(out, 8);
        CHECK(stub.window_changes == before + 1);
    }
    CHECK(tb_shutdown() == TB_OK);
}

static void test_dense_window(void) {
    fake_density = 2.0f;
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    CHECK(asked_width == 320 && asked_height == 240);
    CHECK(tb_shutdown() == TB_OK);
}

static void test_signals(void) {
    setenv("SDL_NO_SIGNAL_HANDLERS", "1", 1); // the environment has no say in this
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    discard_events();
    const int signals[] = { SIGINT, SIGTERM };
    TbEvent out[4];
    for (size_t i = 0; i < COUNT(signals); i++) {
        CHECK(raise(signals[i]) == 0);
        CHECK(drain(out, 4) == 1 && out[0].kind == TB_EVENT_QUIT);
    }
    CHECK(tb_shutdown() == TB_OK);
}

// ---- Gamepads --------------------------------------------------------------------------------

#define PAD_VENDOR 0x1234
#define PAD_PRODUCT 0x5678

typedef struct Motors {
    int calls;
    uint16_t low, high;
} Motors;

static bool SDLCALL on_rumble(void *motors, Uint16 low, Uint16 high) {
    *(Motors *)motors = (Motors){ ((Motors *)motors)->calls + 1, low, high };
    return true;
}

static SDL_JoystickID attach_pad_of(Motors *motors, uint16_t vendor, uint16_t product) {
    SDL_VirtualJoystickDesc desc;
    SDL_INIT_INTERFACE(&desc);
    desc.type = SDL_JOYSTICK_TYPE_GAMEPAD;
    desc.vendor_id = vendor;
    desc.product_id = product;
    desc.naxes = SDL_GAMEPAD_AXIS_COUNT;
    desc.nbuttons = 15;
    desc.name = "Test pad";
    desc.userdata = motors;
    if (motors != NULL) desc.Rumble = on_rumble;
    SDL_JoystickID id = SDL_AttachVirtualJoystick(&desc);
    CHECK(id != 0);
    return id;
}

static SDL_JoystickID attach_pad(Motors *motors) {
    return attach_pad_of(motors, PAD_VENDOR, PAD_PRODUCT);
}

static void set_axis(SDL_JoystickID id, int axis, int16_t value) {
    CHECK(SDL_SetJoystickVirtualAxis(SDL_GetJoystickFromID(id), axis, value));
}

// Polls once and returns the only event.
static TbEvent only_event(void) {
    TbEvent out[8];
    size_t count = drain(out, 8);
    for (size_t i = 0; count != 1 && i < count; i++) {
        printf("    kind %u device %u a %d b %d x %g\n", out[i].kind, out[i].device, out[i].a, out[i].b, (double)out[i].x);
    }
    CHECK(count == 1);
    return out[0];
}

// By the ids of real pads: a DualSense, a DualShock 4 and one for the Xbox.
static void test_pad_kinds(void) {
    static const struct { uint16_t vendor, product; int32_t kind; } known[] = {
        { 0x054c, 0x0ce6, TB_PAD_PLAYSTATION },
        { 0x054c, 0x09cc, TB_PAD_PLAYSTATION },
        { 0x045e, 0x0b12, TB_PAD_XBOX },
        { PAD_VENDOR, PAD_PRODUCT, TB_PAD_XBOX },
    };
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    discard_events();
    for (size_t i = 0; i < COUNT(known); i++) {
        SDL_JoystickID id = attach_pad_of(NULL, known[i].vendor, known[i].product);
        TbEvent event = only_event();
        CHECK(event.kind == TB_EVENT_PAD_ADDED && event.device == id && event.a == known[i].kind);
        CHECK(event.b == 0 && event.x == 0.0f && event.y == 0.0f);
    }
    CHECK(tb_shutdown() == TB_OK);
}

// A program of the system, as a script in a folder of its own that is the only one on the PATH besides the usual two.
static char programs[] = "/tmp/tb-programs.XXXXXX";

static void write_program(const char *name, const char *script) {
    char path[64];
    snprintf(path, sizeof path, "%s/%s", programs, name);
    FILE *file = fopen(path, "w");
    CHECK(file != NULL && fprintf(file, "#!/bin/sh\n%s\n", script) > 0 && fclose(file) == 0);
    CHECK(chmod(path, 0700) == 0);
}

static int32_t answer_of(uint8_t *out, size_t out_len) {
    int32_t length = 0;
    for (int i = 0; i < 500 && (length = tb_site_read(out, out_len)) == 0; i++) sleep_ms(10);
    CHECK(tb_site_read(out, out_len) == TB_ERR_STATE); // that was the end of it
    return length;
}

static void test_releases(void) {
    CHECK(mkdtemp(programs) != NULL);
    // The scripts name the tools of the system by their paths, so that nothing asks the real network.
    // Without a session bus, since SDL would open the page in the real browser of whoever runs this.
    CHECK(setenv("PATH", programs, 1) == 0 && setenv("DBUS_SESSION_BUS_ADDRESS", "unix:path=/nowhere", 1) == 0);
    CHECK(start(TB_INIT_HEADLESS) == TB_OK);
    static uint8_t out[TB_MAX_SITE];
    CHECK(tb_site_read(out, sizeof out) == TB_ERR_STATE);
    CHECK(tb_site_read(NULL, 0) == TB_ERR_ARGUMENT);
    CHECK(tb_site_ask(TB_SITE_SERVERS + 1) == TB_ERR_ARGUMENT && tb_site_ask(UINT32_MAX) == TB_ERR_ARGUMENT);
    CHECK(tb_site_ask(TB_SITE_RELEASES) == TB_ERR_PLATFORM && tb_open_downloads() != TB_ERR_STATE); // there is no program yet

    write_program("curl", "echo \"$*\"; /bin/sleep 0.1; echo end; echo loud >&2");
    CHECK(tb_site_ask(TB_SITE_RELEASES) == TB_OK && tb_site_ask(TB_SITE_RELEASES) == TB_ERR_STATE);
    int32_t length = answer_of(out, sizeof out);
    const char *said = "-q -sf --proto =https --max-time 10 -A Trailbrake https://trailbrake.gg/releases.txt\nend\n";
    CHECK(length == (int32_t)strlen(said) && memcmp(out, said, strlen(said)) == 0);
    CHECK(tb_site_ask(TB_SITE_RELEASES) == TB_OK && answer_of(out, 10) == TB_ERR_LIMIT);
    CHECK(tb_site_ask(TB_SITE_SERVERS) == TB_OK && (length = answer_of(out, sizeof out)) > 0);
    out[length] = 0;
    CHECK(strstr((char *)out, " https://trailbrake.gg/servers.txt\n") != NULL);

    // Without a network, with an empty answer, and with one that is as long as it may be and longer.
    write_program("curl", "echo half; exit 6");
    CHECK(tb_site_ask(TB_SITE_RELEASES) == TB_OK && answer_of(out, sizeof out) == TB_ERR_PLATFORM);
    write_program("curl", "exit 0");
    CHECK(tb_site_ask(TB_SITE_RELEASES) == TB_OK && answer_of(out, sizeof out) == TB_ERR_PLATFORM);
    write_program("curl", "/usr/bin/head -c 131072 /dev/zero");
    CHECK(tb_site_ask(TB_SITE_RELEASES) == TB_OK && answer_of(out, sizeof out) == TB_MAX_SITE);
    write_program("curl", "/usr/bin/head -c 131073 /dev/zero; exec /bin/sleep 100");
    CHECK(tb_site_ask(TB_SITE_RELEASES) == TB_OK && answer_of(out, sizeof out) == TB_ERR_LIMIT);

    // Without curl, by wget.
    char path[64];
    snprintf(path, sizeof path, "%s/curl", programs);
    CHECK(unlink(path) == 0);
    write_program("wget", "for last; do :; done; echo \"$last\"");
    CHECK(tb_site_ask(TB_SITE_RELEASES) == TB_OK && answer_of(out, sizeof out) == 35);
    CHECK(memcmp(out, "https://trailbrake.gg/releases.txt\n", 35) == 0);
    snprintf(path, sizeof path, "%s/wget", programs);
    CHECK(unlink(path) == 0);

    // The browser, by the desktop's own program.
    snprintf(path, sizeof path, "%s/opened", programs);
    write_program("xdg-open", "echo \"$1\" > \"${0%/*}/part\"; /bin/mv \"${0%/*}/part\" \"${0%/*}/opened\"");
    CHECK(tb_open_downloads() == TB_OK);
    FILE *opened = NULL;
    for (int i = 0; i < 500 && (opened = fopen(path, "r")) == NULL; i++) sleep_ms(10);
    CHECK(opened != NULL && fgets((char *)out, sizeof out, opened) != NULL && fclose(opened) == 0);
    CHECK(strcmp((char *)out, "https://trailbrake.gg/download.html?linux\n") == 0);
    CHECK(unlink(path) == 0);
    snprintf(path, sizeof path, "%s/xdg-open", programs);
    CHECK(unlink(path) == 0);

    // The end of the backend doesn't wait for an answer.
    write_program("curl", "exec /bin/sleep 100");
    CHECK(tb_site_ask(TB_SITE_RELEASES) == TB_OK && tb_site_read(out, sizeof out) == 0);
    snprintf(path, sizeof path, "%s/curl", programs);
    const time_t before = time(NULL);
    CHECK(tb_shutdown() == TB_OK && time(NULL) - before < 5);
    CHECK(unlink(path) == 0 && rmdir(programs) == 0);
}

static void test_copy_and_computer(void) {
    CHECK(start(0) == TB_OK);
    static uint8_t text[TB_MAX_COPIED + 1];
    memset(text, 'x', sizeof text);
    CHECK(tb_copy_text(text, TB_MAX_COPIED) == TB_OK);
    char *copied = SDL_GetClipboardText();
    CHECK(strlen(copied) == TB_MAX_COPIED);
    SDL_free(copied);
    CHECK(tb_copy_text(garbage(), sizeof text) == TB_ERR_LIMIT);
    CHECK(tb_copy_text(NULL, 1) == TB_ERR_ARGUMENT);
    CHECK(tb_copy_text(NULL, 0) == TB_OK);
    TbComputer computer;
    memset(&computer, 0xee, sizeof computer);
    CHECK(tb_computer(NULL) == TB_ERR_ARGUMENT);
    CHECK(tb_computer(&computer) == TB_OK);
    CHECK(computer.card_length == 4 && computer.driver_length == 0 && computer.threads > 0 && computer.memory_mb > 0);
    CHECK(computer.processor_length <= 48);
    CHECK(tb_shutdown() == TB_OK);
}

static void test_key_names(void) {
    uint8_t name[64];
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    memset(name, 0xee, sizeof name);
    CHECK(tb_key_name(SDL_SCANCODE_W, name, sizeof name) == 1 && name[0] == 'W' && name[1] == 0xee);
    CHECK(tb_key_name(SDL_SCANCODE_LSHIFT, name, sizeof name) == 10 && memcmp(name, "Left Shift", 10) == 0);
    CHECK(name[10] == 0xee);
    CHECK(tb_key_name(SDL_SCANCODE_LSHIFT, name, 10) == 10);
    CHECK(tb_key_name(SDL_SCANCODE_LSHIFT, garbage(), 9) == TB_ERR_LIMIT);
    CHECK(tb_key_name(SDL_SCANCODE_W, NULL, 0) == TB_ERR_LIMIT);
    CHECK(tb_key_name(SDL_SCANCODE_W, NULL, 64) == TB_ERR_ARGUMENT);
    CHECK(tb_key_name(SDL_SCANCODE_UNKNOWN, garbage(), 64) == 0);
    CHECK(tb_key_name(SDL_SCANCODE_COUNT, name, sizeof name) == TB_ERR_ARGUMENT);
    CHECK(tb_key_name(UINT32_MAX, name, sizeof name) == TB_ERR_ARGUMENT);
    for (uint32_t i = 0; i < SDL_SCANCODE_COUNT; i++) CHECK(tb_key_name(i, name, sizeof name) >= 0);
    CHECK(tb_shutdown() == TB_OK);
}

static void push_text(const char *text) {
    SDL_Event event = event_of(SDL_EVENT_TEXT_INPUT);
    event.text.text = text;
    push(event);
}

static void push_v(SDL_Keymod mod, bool down) {
    SDL_Event key = event_of(down ? SDL_EVENT_KEY_DOWN : SDL_EVENT_KEY_UP);
    key.key.scancode = SDL_SCANCODE_V;
    key.key.mod = mod;
    key.key.down = down;
    push(key);
}

// How many of the events are characters, which are those of `text` in this order.
static size_t count_typed(const TbEvent *out, size_t count, const char *text) {
    size_t found = 0;
    for (size_t i = 0; i < count; i++) {
        if (out[i].kind != TB_EVENT_TYPED) continue;
        CHECK(text[found] != 0 && out[i].a == text[found]);
        found++;
    }
    return found;
}

static void test_typing(void) {
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    SDL_Window *window = tb_platform_window();
    static TbEvent out[1024];
    CHECK(SDL_SetClipboardText("from the\tclipboard\n"));
    discard_events();

    // Nothing of it before anybody asks.
    push_text("abc");
    push_v(SDL_KMOD_LCTRL, true);
    CHECK(drain(out, 1024) == 1 && out[0].kind == TB_EVENT_KEY);

    CHECK(tb_typing(1) == TB_OK && tb_typing(7) == TB_OK && SDL_TextInputActive(window));
    push_text("a B\x7f~\xc3\xa4!");
    push_text(NULL);
    push_text("");
    CHECK(count_typed(out, drain(out, 1024), "a B~!") == 5);
    // One at a time, and in the order in which it came.
    push_text("xy");
    push_v(SDL_KMOD_NONE, true);
    push_text("z");
    CHECK(tb_poll_events(out, 1) == 1 && out[0].kind == TB_EVENT_TYPED && out[0].a == 'x' && out[0].b == 0);
    CHECK(tb_poll_events(out, 1) == 1 && out[0].kind == TB_EVENT_TYPED && out[0].a == 'y');
    CHECK(tb_poll_events(out, 1) == 1 && out[0].kind == TB_EVENT_KEY);
    CHECK(tb_poll_events(out, 1) == 1 && out[0].kind == TB_EVENT_TYPED && out[0].a == 'z');
    CHECK(tb_poll_events(out, 1) == 0);

    push_v(SDL_KMOD_LCTRL, true);
    push_v(SDL_KMOD_LCTRL, false);
    push_v(SDL_KMOD_RGUI, true);
    CHECK(count_typed(out, drain(out, 1024), "from theclipboardfrom theclipboard") == 34);

    // A long one is cut off, and there is room again once it was read.
    char many[1000];
    memset(many, 'm', sizeof many);
    many[sizeof many - 1] = 0;
    CHECK(SDL_SetClipboardText(many));
    discard_events();
    push_v(SDL_KMOD_LCTRL, true);
    CHECK(count_typed(out, drain(out, 1024), many) == 256);
    push_text("more");
    CHECK(count_typed(out, drain(out, 1024), "more") == 4);

    // What wasn't read yet is gone with the end.
    push_text("lost");
    CHECK(tb_poll_events(out, 1) == 1);
    CHECK(tb_typing(0) == TB_OK && !SDL_TextInputActive(window));
    CHECK(tb_typing(1) == TB_OK && drain(out, 1024) == 0);
    CHECK(tb_shutdown() == TB_OK);
}

static void test_mouse_modes(void) {
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    SDL_Window *window = tb_platform_window();
    for (uint32_t from = 0; from < 3; from++) {
        for (uint32_t to = 0; to < 3; to++) {
            CHECK(tb_mouse_mode(from) == TB_OK && tb_mouse_mode(to) == TB_OK);
            CHECK(SDL_GetWindowRelativeMouseMode(window) == (to == TB_MOUSE_CAPTURED));
            CHECK(SDL_CursorVisible() == (to != TB_MOUSE_HIDDEN));
        }
    }
    CHECK(tb_mouse_mode(3) == TB_ERR_ARGUMENT && tb_mouse_mode(UINT32_MAX) == TB_ERR_ARGUMENT);
    CHECK(tb_shutdown() == TB_OK);
}

static void test_pads(void) {
    CHECK(start(TB_INIT_NO_AUDIO) == TB_OK);
    discard_events();
    Motors motors = { 0, 0, 0 };
    SDL_JoystickID first = attach_pad(&motors);
    TbEvent event = only_event();
    CHECK(event.kind == TB_EVENT_PAD_ADDED && event.device == first);
    SDL_JoystickID second = attach_pad(NULL);
    CHECK(second != first);
    event = only_event();
    CHECK(event.kind == TB_EVENT_PAD_ADDED && event.device == second);
    // With the first input of a virtual pad, SDL reports where all of its axes are, some twice.
    set_axis(first, SDL_GAMEPAD_AXIS_LEFTX, 0);
    set_axis(second, SDL_GAMEPAD_AXIS_LEFTX, 0);
    TbEvent out[64];
    size_t count = drain(out, 64);
    CHECK(count >= 2);
    for (size_t i = 0; i < count; i++) CHECK(out[i].kind == TB_EVENT_PAD_AXIS && out[i].x == 0.0f);

    // A second "added" for the same pad must not open it twice.
    SDL_Event again = event_of(SDL_EVENT_GAMEPAD_ADDED);
    again.gdevice.which = first;
    push(again);
    CHECK(drain(out, 64) == 0);

    // Axes. SDL maps a virtual pad's trigger from its whole range to 0..32767.
    const struct { int axis; int16_t raw; float value; } moves[] = {
        { SDL_GAMEPAD_AXIS_LEFTX, 32767, 1.0f },   { SDL_GAMEPAD_AXIS_LEFTX, -32768, -1.0f },
        { SDL_GAMEPAD_AXIS_LEFTX, 0, 0.0f },       { SDL_GAMEPAD_AXIS_RIGHTY, -16384, -0.5f },
        { SDL_GAMEPAD_AXIS_LEFT_TRIGGER, 32767, 1.0f }, { SDL_GAMEPAD_AXIS_LEFT_TRIGGER, -32768, 0.0f },
        { SDL_GAMEPAD_AXIS_RIGHT_TRIGGER, 0, 0.5f },
    };
    for (size_t i = 0; i < COUNT(moves); i++) {
        set_axis(second, moves[i].axis, moves[i].raw);
        event = only_event();
        CHECK(event.kind == TB_EVENT_PAD_AXIS && event.device == second && event.a == moves[i].axis);
        CHECK(fabsf(event.x - moves[i].value) < 0.001f);
        CHECK(moves[i].value == 0.5f || moves[i].value == -0.5f || event.x == moves[i].value);
    }
    SDL_Event axis = event_of(SDL_EVENT_GAMEPAD_AXIS_MOTION);
    axis.gaxis.which = first;
    axis.gaxis.axis = SDL_GAMEPAD_AXIS_RIGHT_TRIGGER;
    axis.gaxis.value = -5;
    push(axis);
    CHECK(only_event().x == 0.0f);
    axis.gaxis.axis = SDL_GAMEPAD_AXIS_COUNT;
    push(axis);
    CHECK(drain(out, 64) == 0);

    // Buttons.
    CHECK(SDL_SetJoystickVirtualButton(SDL_GetJoystickFromID(first), SDL_GAMEPAD_BUTTON_EAST, true));
    event = only_event();
    CHECK(event.kind == TB_EVENT_PAD_BUTTON && event.device == first);
    CHECK(event.a == SDL_GAMEPAD_BUTTON_EAST && event.b == 1);
    CHECK(SDL_SetJoystickVirtualButton(SDL_GetJoystickFromID(first), SDL_GAMEPAD_BUTTON_EAST, false));
    CHECK(only_event().b == 0);

    // Rumble.
    CHECK(tb_pad_rumble(first, 1.0f, 0.5f, 100) == TB_OK);
    CHECK(motors.low == 65535 && motors.high == 32768);
    CHECK(tb_pad_rumble(first, 1.0f, 1.0f, 0) == TB_OK && motors.low == 0 && motors.high == 0);
    CHECK(tb_pad_rumble(first, 0.25f, 0.0f, 50) == TB_OK && motors.low == 16384);
    for (int i = 0; i < 100 && motors.low != 0; i++) {
        sleep_ms(10);
        discard_events();
    }
    CHECK(motors.low == 0); // it ended by itself
    const int calls = motors.calls;
    CHECK(tb_pad_rumble(second, 0.5f, 0.5f, 100) == TB_ERR_PLATFORM);
    CHECK(tb_pad_rumble(0, 0.5f, 0.5f, 100) == TB_ERR_ARGUMENT);
    CHECK(tb_pad_rumble(first + 1000, 0.5f, 0.5f, 100) == TB_ERR_ARGUMENT);
    const float bad[] = { -0.01f, 1.01f, NAN, INFINITY, -INFINITY };
    for (size_t i = 0; i < COUNT(bad); i++) {
        CHECK(tb_pad_rumble(first, bad[i], 0.0f, 100) == TB_ERR_ARGUMENT);
        CHECK(tb_pad_rumble(first, 0.0f, bad[i], 100) == TB_ERR_ARGUMENT);
    }
    CHECK(motors.calls == calls);

    // Unplugged: SDL first centres whatever was held, then the pad goes.
    set_axis(second, SDL_GAMEPAD_AXIS_LEFTY, 20000);
    CHECK(only_event().x > 0.6f);
    CHECK(SDL_DetachVirtualJoystick(second));
    const int32_t gone = tb_pad_rumble(second, 0.5f, 0.5f, 100);
    CHECK(gone == TB_ERR_PLATFORM || gone == TB_ERR_ARGUMENT);
    count = drain(out, 64);
    CHECK(count >= 2);
    bool centred = false;
    for (size_t i = 0; i + 1 < count; i++) {
        CHECK(out[i].kind == TB_EVENT_PAD_AXIS && out[i].device == second && out[i].x == 0.0f);
        centred = centred || out[i].a == SDL_GAMEPAD_AXIS_LEFTY;
    }
    CHECK(centred && out[count - 1].kind == TB_EVENT_PAD_REMOVED && out[count - 1].device == second);
    CHECK(tb_pad_rumble(second, 0.5f, 0.5f, 100) == TB_ERR_ARGUMENT);
    CHECK(SDL_GetGamepadFromID(second) == NULL); // closed
    CHECK(tb_pad_rumble(first, 0.0f, 0.0f, 0) == TB_OK);

    // More pads than there is room for, and room again once some have gone.
    SDL_JoystickID more[20];
    for (size_t i = 0; i < COUNT(more); i++) more[i] = attach_pad(NULL);
    CHECK(drain(out, 64) == 15);
    for (size_t i = 0; i < COUNT(more); i++) CHECK(SDL_DetachVirtualJoystick(more[i]));
    size_t removed = 0;
    do {
        count = drain(out, 64);
        for (size_t i = 0; i < count; i++) removed += out[i].kind == TB_EVENT_PAD_REMOVED;
    } while (count == 64);
    CHECK(removed == 15);
    second = attach_pad(&motors);
    event = only_event();
    CHECK(event.kind == TB_EVENT_PAD_ADDED && event.device == second);

    CHECK(tb_shutdown() == TB_OK); // with two pads open
}

// ---- Audio -----------------------------------------------------------------------------------

static void wait_until_played(void) {
    int32_t queued;
    while ((queued = tb_audio_queued()) > 0) sleep_ms(2);
    CHECK(queued == 0);
}

static void test_audio(void) {
    CHECK(start(TB_INIT_HEADLESS) == TB_OK);
    sleep_ms(200);
    CHECK(tb_audio_queued() == 0 && underruns() == 0); // nothing has been played yet
    CHECK(tb_audio_push(garbage(), 0) == TB_OK);
    CHECK(tb_audio_push(NULL, 1) == TB_ERR_ARGUMENT);

    // Hostile samples between two markers.
    const float odd[] = { 0.25f, NAN, INFINITY, -INFINITY, -NAN, 1e30f, -7.0f, 1.0f, -1.0f, 0.75f };
    CHECK(tb_audio_push(odd, COUNT(odd)) == TB_OK);
    wait_until_played();
    sleep_ms(300);
    CHECK(underruns() == 1); // one gap, however long
    const float expected[] = { 0.25f, 1.0f, -1.0f, 1.0f, -1.0f, 0.75f };
    pthread_mutex_lock(&heard_lock);
    CHECK(heard_count == COUNT(expected) && memcmp(heard, expected, sizeof expected) == 0);
    heard_count = 0;
    pthread_mutex_unlock(&heard_lock);

    // The queue holds two seconds and refuses a push that doesn't fit as a whole.
    enum { CAPACITY = 2 * 48000 };
    static float samples[CAPACITY + 1];
    for (size_t i = 0; i < COUNT(samples); i++) samples[i] = 0.5f;
    CHECK(tb_audio_push(samples, CAPACITY + 1) == TB_ERR_LIMIT);
    CHECK(tb_audio_push(garbage(), SIZE_MAX) == TB_ERR_LIMIT); // refused by its length alone
    CHECK(tb_audio_queued() == 0);
    CHECK(tb_audio_push(samples, CAPACITY) == TB_OK);
    int32_t queued = tb_audio_queued();
    CHECK(queued > 0 && queued <= CAPACITY);
    CHECK(tb_audio_push(samples, CAPACITY) == TB_ERR_LIMIT);
    CHECK(tb_audio_queued() <= queued);
    CHECK(underruns() == 1);
    CHECK(tb_shutdown() == TB_OK); // with sound still queued
}

// A numbered sequence several times as long as the queue arrives whole and in order. The dummy
// device runs ten times as fast here.
static void test_audio_stream(void) {
    setenv("SDL_AUDIO_DUMMY_TIMESCALE", "0.1", 1);
    CHECK(start(TB_INIT_HEADLESS) == TB_OK);
    enum { TOTAL = 500000, PART = 4801 };
    static float part[PART];
    int sent = 0;
    while (sent < TOTAL) {
        int count = SDL_min(PART, TOTAL - sent);
        for (int i = 0; i < count; i++) part[i] = (float)(sent + i + 1) / 1048576.0f;
        int32_t result = tb_audio_push(part, (size_t)count);
        CHECK(result == TB_OK || result == TB_ERR_LIMIT);
        if (result == TB_OK) sent += count;
        else sleep_ms(1);
    }
    wait_until_played();
    uint64_t gaps = underruns();
    CHECK(tb_shutdown() == TB_OK);
    CHECK(heard_count == TOTAL);
    for (int i = 0; i < TOTAL; i++) CHECK(heard[i] == (float)(i + 1) / 1048576.0f);
    printf("    %d samples in order, %llu underruns\n", TOTAL, (unsigned long long)gaps);
}

// ---- Log -------------------------------------------------------------------------------------

static void test_log(void) {
    int pipe_ends[2];
    CHECK(pipe2(pipe_ends, O_CLOEXEC) == 0);
    int saved = dup(STDERR_FILENO);
    CHECK(saved >= 0 && dup2(pipe_ends[1], STDERR_FILENO) >= 0);
    tb_log("two\nlines %d", 7);
    static char text[8192];
    ssize_t length = read(pipe_ends[0], text, sizeof text);
    CHECK(length == 16 && memcmp(text, "tb: two lines 7\n", 16) == 0);
    memset(text, 'x', sizeof text - 1);
    tb_log("%s", text); // too long: cut off
    length = read(pipe_ends[0], text, sizeof text);
    CHECK(length > 1000 && length <= 1024 && text[length - 1] == '\n');
    for (int i = 0; i < 5000; i++) tb_log("nobody reads this %d", i); // must not block
    close(pipe_ends[0]);
    tb_log("nobody can read this"); // must not raise SIGPIPE
    dup2(saved, STDERR_FILENO);
}

// ---- Random calls ----------------------------------------------------------------------------

static uint64_t random_state;

static uint32_t random_bits(void) { // splitmix64
    uint64_t z = (random_state += 0x9e3779b97f4a7c15u);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
    return (uint32_t)((z ^ (z >> 31)) >> 16);
}

static uint32_t below(uint32_t limit) {
    return random_bits() % limit;
}

static bool one_in(uint32_t n) {
    return below(n) == 0;
}

static uint32_t hostile_u32(void) {
    static const uint32_t special[] = { 0, 1, 2, 3, 4, 7, 8, 15, 16, 255, 256, 8191, 8192, 8193, 16384, 16385,
        0x7fff, 0x8000, 0xffff, 0x10000, 0x7fffffff, 0x80000000u, 0xfffffffeu, 0xffffffffu, 0x40000000 };
    return one_in(3) ? random_bits() : special[below(COUNT(special))];
}

static float hostile_f32(void) {
    static const float special[] = { 0.0f, -0.0f, 1.0f, -1.0f, 0.5f, 1.0000001f, FLT_MAX, -FLT_MAX, FLT_MIN,
        1e-45f, INFINITY, -INFINITY, NAN };
    if (one_in(2)) return special[below(COUNT(special))];
    uint32_t bits = random_bits();
    float value;
    memcpy(&value, &bits, sizeof value);
    return value;
}

// Fills with floats. `hostile` puts something bad in now and then.
static void fill_floats(void *out, size_t count, bool hostile) {
    for (size_t i = 0; i < count; i++) {
        float value = hostile && one_in(40) ? hostile_f32() : (float)below(2001) / 1000.0f - 1.0f;
        memcpy((unsigned char *)out + i * 4, &value, 4);
    }
}

static bool floats_finite(const void *data, size_t count) {
    for (size_t i = 0; i < count; i++) {
        float value;
        memcpy(&value, (const unsigned char *)data + i * 4, 4);
        if (!isfinite(value)) return false;
    }
    return true;
}

// A slice as Rattle could pass it: valid memory of exactly the right size, so that the address
// sanitizer sees any access beyond it, or a wild address with length 0. A hostile one may also claim
// a length above the limit, which has to be refused before the memory is touched.
typedef struct Slice {
    void *memory;
    void *address;
    size_t length;
    bool valid; // as far as address and length go
} Slice;

static Slice make_slice(size_t element, size_t usual, size_t limit, bool hostile) {
    Slice slice = { NULL, NULL, below((uint32_t)usual + 1), true };
    if (hostile && one_in(12)) {
        const size_t lengths[] = { limit + 1, limit * 2, SIZE_MAX, SIZE_MAX / element + 2, (size_t)1 << 32, (size_t)1 << 63 };
        slice.length = lengths[below(COUNT(lengths))];
        slice.address = one_in(2) ? garbage() : NULL;
        slice.valid = false;
    } else if (hostile && one_in(20)) {
        slice.length = 1 + below(100);
        slice.valid = false; // null
    } else if (slice.length == 0) {
        slice.address = one_in(2) ? garbage() : NULL;
    } else {
        slice.memory = slice.address = calloc(slice.length, element);
        CHECK(slice.memory != NULL);
    }
    return slice;
}

#define FUZZ_MESHES 32
static int32_t fuzz_meshes[FUZZ_MESHES], fuzz_textures[FUZZ_MESHES]; // -1 for a free entry

static int32_t pick(const int32_t *handles, bool hostile, bool *known) {
    if (hostile && one_in(30)) {
        *known = false;
        return (int32_t)(hostile_u32() | 0x100u); // the stub has no handles this large
    }
    for (uint32_t i = 0, at = below(FUZZ_MESHES); i < FUZZ_MESHES; i++, at = (at + 1) % FUZZ_MESHES) {
        if (handles[at] >= 0) return handles[at];
    }
    return -1;
}

static Slice fuzz_draws(size_t limit, bool hostile, bool *valid) {
    Slice draws = make_slice(sizeof(TbDraw), 20, limit, hostile);
    TbDraw *draw = draws.memory;
    for (size_t i = 0; draw != NULL && i < draws.length; i++) {
        fill_floats(&draw[i], 20, hostile);
        draw[i].mesh = pick(fuzz_meshes, hostile, valid);
        draw[i].flags = hostile && one_in(50) ? hostile_u32() : below(one_in(200) ? TB_DRAW_ALL_FLAGS + 1 : TB_DRAW_GLASS + 16);
        *valid = *valid && draw[i].flags <= TB_DRAW_ALL_FLAGS && floats_finite(&draw[i], 20) && draw[i].mesh >= 0
                 && (draw[i].flags & TB_DRAW_SEE_THROUGH) != TB_DRAW_SEE_THROUGH;
    }
    return draws;
}

static void fuzz_scene(void) {
    bool hostile = one_in(2);
    TbCamera camera;
    fill_floats(&camera, sizeof camera / 4, hostile);
    bool valid = floats_finite(&camera, sizeof camera / 4);
    float *const haze = &camera.light.haze_density;
    if (isfinite(*haze) && !(hostile && one_in(30))) *haze = (float)below(1001) / 1000.0f;
    valid = valid && *haze >= 0.0f && *haze <= 1.0f;

    Slice draws = fuzz_draws(TB_MAX_DRAWS, hostile, &valid), mirror_draws = fuzz_draws(TB_MAX_DRAWS, hostile, &valid);
    TbMirror mirror;
    fill_floats(&mirror.camera, sizeof mirror.camera / 4, hostile);
    mirror.camera.light.haze_density = 0.5f;
    for (int i = 0; i < 4; i++) {
        mirror.place[i] = one_in(4) ? hostile_u32() : below(20); // any place is fine
    }
    const TbMirror *mirror_address = one_in(3) ? NULL : &mirror;
    valid = valid && (mirror_address == NULL || floats_finite(&mirror.camera, sizeof mirror.camera / 4));
    // Mostly two sides that share the draws between them, or no sides without draws.
    Slice side_draws = fuzz_draws(TB_MAX_SIDE_DRAWS, hostile, &valid);
    TbSide sides[TB_SIDES];
    fill_floats(sides, sizeof sides / 4, hostile);
    size_t side_count = side_draws.length > 0 || one_in(2) ? TB_SIDES : 0;
    const uint32_t left_has = side_draws.memory == NULL ? 0 : below((uint32_t)side_draws.length + 1);
    sides[0].draws = left_has;
    sides[1].draws = (uint32_t)side_draws.length - left_has;
    if (hostile && one_in(30)) {
        side_count = 1;
        valid = false;
    }
    const TbSide *side_address = sides;
    for (size_t i = 0; i < side_count; i++) {
        valid = valid && floats_finite(sides[i].view_projection, 16);
    }
    TbHeadset headset;
    fill_floats(&headset, sizeof headset / 4, hostile);
    headset.pane_width = below(3) == 0 ? hostile_u32() : below(3) * 640;
    headset.pane_height = headset.pane_width;
    headset.flags = below(2);
    const TbHeadset *headset_address = one_in(2) ? NULL : &headset;
    if (headset_address != NULL && headset.pane_width != 0) {
        valid = valid && side_count == 0 && headset.pane_width <= 8192 && floats_finite(&headset, 70);
    }
    Slice lines = make_slice(sizeof(TbLineVertex), 60, TB_MAX_LINE_VERTICES, hostile);
    if (lines.memory != NULL) {
        fill_floats(lines.memory, lines.length * 7, hostile);
        valid = valid && floats_finite(lines.memory, lines.length * 7);
    }
    Slice quads = make_slice(sizeof(TbQuad), 20, TB_MAX_QUADS, hostile);
    TbQuad *quad = quads.memory;
    for (size_t i = 0; quad != NULL && i < quads.length; i++) {
        fill_floats(&quad[i], 12, hostile);
        quad[i].texture = one_in(4) ? 0 : pick(fuzz_textures, hostile, &valid);
        quad[i].flags = hostile && one_in(50) ? hostile_u32() : 0;
        valid = valid && quad[i].flags == 0 && floats_finite(&quad[i], 12) && quad[i].texture >= 0;
    }
    valid = valid && draws.valid && mirror_draws.valid && side_draws.valid && lines.valid && quads.valid;
    const TbCamera *camera_address = &camera;
    if (hostile && one_in(30)) {
        camera_address = NULL;
        valid = false;
    }

    int32_t result;
    if (one_in(2)) {
        result = tb_frame_draw(camera_address, draws.address, draws.length, lines.address, lines.length,
                               quads.address, quads.length, mirror_address, mirror_draws.address, mirror_draws.length,
                               side_address, side_count, side_draws.address, side_draws.length, headset_address);
    } else {
        uint32_t width = 1 + below(16), height = 1 + below(16);
        size_t length = (size_t)width * height * 4;
        uint8_t *rgba = malloc(length);
        CHECK(rgba != NULL);
        if (hostile && one_in(8)) {
            uint32_t *side = one_in(2) ? &width : &height;
            uint32_t was = *side;
            *side = hostile_u32();
            valid = valid && *side == was;
        }
        result = tb_draw_offscreen(width, height, camera_address, draws.address, draws.length, lines.address,
                                   lines.length, quads.address, quads.length, mirror_address, mirror_draws.address,
                                   mirror_draws.length,
                               side_address, side_count, side_draws.address, side_draws.length, headset_address, rgba, length);
        free(rgba);
    }
    CHECK(result == (valid ? TB_OK : TB_ERR_ARGUMENT));
    free(draws.memory);
    free(mirror_draws.memory);
    free(side_draws.memory);
    free(lines.memory);
    free(quads.memory);
}

static void fuzz_mesh(void) {
    uint32_t at = below(FUZZ_MESHES);
    if (fuzz_meshes[at] >= 0) {
        CHECK(tb_mesh_destroy(fuzz_meshes[at]) == TB_OK);
        CHECK(tb_mesh_destroy(fuzz_meshes[at]) == TB_ERR_ARGUMENT);
        fuzz_meshes[at] = -1;
        return;
    }
    bool hostile = one_in(2);
    Slice vertices = make_slice(sizeof(TbVertex), 30, TB_MAX_VERTICES, hostile);
    Slice indices = make_slice(sizeof(uint32_t), 90, TB_MAX_INDICES, hostile);
    bool valid = vertices.valid && indices.valid && vertices.length > 0 && indices.length > 0 && indices.length % 3 == 0;
    TbVertex *vertex = vertices.memory;
    for (size_t i = 0; vertex != NULL && i < vertices.length; i++) {
        fill_floats(&vertex[i], 8, hostile);
        const uint32_t normal = hostile_u32(); // any number is fine, and here
        memcpy(vertex[i].packed_normal, &normal, sizeof normal);
        vertex[i].surface = hostile_u32();
        valid = valid && floats_finite(&vertex[i], 8);
    }
    uint32_t *index = indices.memory;
    for (size_t i = 0; index != NULL && i < indices.length; i++) {
        index[i] = hostile && one_in(100) ? hostile_u32() : below((uint32_t)SDL_clamp(vertices.length, 1, 1000));
        valid = valid && index[i] < vertices.length;
    }
    int32_t result = tb_mesh_create(vertices.address, vertices.length, indices.address, indices.length);
    CHECK(valid ? result >= 0 : result == TB_ERR_ARGUMENT);
    if (valid) fuzz_meshes[at] = result;
    free(vertices.memory);
    free(indices.memory);
}

static void fuzz_texture(void) {
    uint32_t at = below(FUZZ_MESHES);
    if (fuzz_textures[at] >= 0) {
        CHECK(tb_texture_destroy(fuzz_textures[at]) == TB_OK);
        fuzz_textures[at] = -1;
        return;
    }
    uint32_t width = 1 + below(20), height = 1 + below(20);
    size_t length = (size_t)width * height * 4;
    bool valid = true;
    if (one_in(2)) {
        length = one_in(2) ? length + below(9) : below(1000);
        if (one_in(2)) width = hostile_u32();
        if (one_in(2)) height = hostile_u32();
        valid = width >= 1 && width <= 8192 && height >= 1 && height <= 8192
            && length == (uint64_t)width * height * 4;
    }
    uint8_t *rgba = malloc(SDL_max(length, 1));
    CHECK(rgba != NULL);
    memset(rgba, 0x33, SDL_max(length, 1));
    int32_t result = tb_texture_create(width, height, rgba, length);
    free(rgba);
    CHECK(valid ? result > 0 : result == TB_ERR_ARGUMENT);
    if (valid) fuzz_textures[at] = result;
}

static void check_event(const TbEvent *event) {
    CHECK(event->kind >= TB_EVENT_QUIT && (event->kind <= TB_EVENT_FULLSCREEN || event->kind == TB_EVENT_TYPED));
    CHECK(isfinite(event->x) && isfinite(event->y));
    CHECK((event->device != 0) == (event->kind >= TB_EVENT_PAD_ADDED && event->kind <= TB_EVENT_PAD_AXIS));
    switch (event->kind) {
    case TB_EVENT_RESIZED: CHECK(event->a >= 0 && event->b >= 0); break;
    case TB_EVENT_PAD_ADDED: CHECK(event->a == TB_PAD_XBOX || event->a == TB_PAD_PLAYSTATION); break;
    case TB_EVENT_MOUSE_MOVE: CHECK(abs(event->a) <= 1000000 && abs(event->b) <= 1000000); break;
    case TB_EVENT_MOUSE_BUTTON: CHECK(fabsf(event->x) <= 1e6f && fabsf(event->y) <= 1e6f); break;
    case TB_EVENT_FOCUS:
    case TB_EVENT_FULLSCREEN:
    case TB_EVENT_MINIMISED: CHECK((event->a == 0 || event->a == 1) && event->b == 0); break;
    case TB_EVENT_KEY: CHECK(event->a >= 0 && event->a < SDL_SCANCODE_COUNT && (event->b == 0 || event->b == 1)); break;
    case TB_EVENT_TYPED: CHECK(event->a >= 0x20 && event->a <= 0x7e && event->b == 0); break;
    case TB_EVENT_PAD_BUTTON: CHECK(event->a >= 0 && event->a < SDL_GAMEPAD_BUTTON_COUNT); break;
    case TB_EVENT_PAD_AXIS:
        CHECK(event->a >= 0 && event->a < SDL_GAMEPAD_AXIS_COUNT && event->x >= -1.0f && event->x <= 1.0f);
        CHECK(event->a < SDL_GAMEPAD_AXIS_LEFT_TRIGGER || event->x >= 0.0f);
        break;
    default: break;
    }
}

static SDL_JoystickID fuzz_pads[20];
static Motors fuzz_motors[COUNT(fuzz_pads)];

// Events with random contents, except for those kinds whose contents SDL itself follows as pointers.
static void fuzz_push_event(void) {
    static const uint32_t types[] = {
        SDL_EVENT_QUIT, SDL_EVENT_WINDOW_SHOWN, SDL_EVENT_WINDOW_EXPOSED, SDL_EVENT_WINDOW_MOVED,
        SDL_EVENT_WINDOW_RESIZED, SDL_EVENT_WINDOW_PIXEL_SIZE_CHANGED, SDL_EVENT_WINDOW_MINIMIZED,
        SDL_EVENT_WINDOW_MAXIMIZED, SDL_EVENT_WINDOW_RESTORED, SDL_EVENT_WINDOW_FOCUS_GAINED,
        SDL_EVENT_WINDOW_FOCUS_LOST, SDL_EVENT_WINDOW_CLOSE_REQUESTED, SDL_EVENT_KEY_DOWN, SDL_EVENT_KEY_UP,
        SDL_EVENT_MOUSE_MOTION, SDL_EVENT_MOUSE_BUTTON_DOWN, SDL_EVENT_MOUSE_BUTTON_UP, SDL_EVENT_MOUSE_WHEEL,
        SDL_EVENT_GAMEPAD_AXIS_MOTION, SDL_EVENT_GAMEPAD_BUTTON_DOWN, SDL_EVENT_GAMEPAD_BUTTON_UP,
        SDL_EVENT_GAMEPAD_ADDED, SDL_EVENT_GAMEPAD_REMAPPED, SDL_EVENT_TEXT_INPUT, SDL_EVENT_FINGER_DOWN, SDL_EVENT_USER, 0x7ffe,
    };
    SDL_Event event;
    unsigned char *bytes = (unsigned char *)&event;
    // Any bytes, but 0 or 1 where a bool is, since C gives other values there no meaning.
    for (size_t i = 0; i < sizeof event; i++) bytes[i] = (unsigned char)random_bits();
    event.type = types[below(COUNT(types))];
    if (event.type == SDL_EVENT_KEY_DOWN || event.type == SDL_EVENT_KEY_UP) {
        event.key.down = one_in(2);
        event.key.repeat = one_in(2);
        if (one_in(2)) event.key.scancode = (SDL_Scancode)below(SDL_SCANCODE_COUNT);
    } else if (event.type == SDL_EVENT_MOUSE_BUTTON_DOWN || event.type == SDL_EVENT_MOUSE_BUTTON_UP) {
        event.button.down = one_in(2);
    } else if (event.type == SDL_EVENT_TEXT_INPUT) {
        event.text.text = one_in(9) ? NULL : "any\x01\xc3\xa4 text";
    } else if (event.type >= SDL_EVENT_GAMEPAD_AXIS_MOTION && event.type <= SDL_EVENT_GAMEPAD_REMAPPED) {
        if (event.type == SDL_EVENT_GAMEPAD_BUTTON_DOWN || event.type == SDL_EVENT_GAMEPAD_BUTTON_UP) {
            event.gbutton.down = one_in(2);
            if (one_in(2)) event.gbutton.button = (Uint8)below(30);
        }
        if (event.type == SDL_EVENT_GAMEPAD_AXIS_MOTION && one_in(2)) event.gaxis.axis = (Uint8)below(8);
        if (!one_in(4)) event.gdevice.which = fuzz_pads[below(COUNT(fuzz_pads))]; // the same place in all of them
    }
    (void)SDL_PushEvent(&event);
}

static void fuzz_poll(void) {
    size_t length = one_in(3) ? 1 + below(200) : below(5);
    if (one_in(30)) CHECK(tb_poll_events(NULL, (size_t)1 + hostile_u32()) == TB_ERR_ARGUMENT);
    TbEvent *out = malloc(length * sizeof *out + 1);
    CHECK(out != NULL);
    int32_t count = tb_poll_events(length == 0 ? garbage() : out, length);
    CHECK(count >= 0 && (size_t)count <= length);
    for (int32_t i = 0; i < count; i++) check_event(&out[i]);
    free(out);
}

static void fuzz_plug(void) {
    uint32_t at = below(COUNT(fuzz_pads));
    if (fuzz_pads[at] == 0) {
        fuzz_pads[at] = attach_pad(one_in(3) ? NULL : &fuzz_motors[at]);
    } else {
        CHECK(SDL_DetachVirtualJoystick(fuzz_pads[at]));
        fuzz_pads[at] = 0;
    }
}

static void fuzz_rumble(void) {
    uint32_t device = one_in(4) ? hostile_u32() : fuzz_pads[below(COUNT(fuzz_pads))];
    float low = hostile_f32(), high = hostile_f32();
    int32_t result = tb_pad_rumble(device, low, high, hostile_u32());
    if (!(low >= 0.0f && low <= 1.0f && high >= 0.0f && high <= 1.0f)) CHECK(result == TB_ERR_ARGUMENT);
    else CHECK(result == TB_OK || result == TB_ERR_ARGUMENT || result == TB_ERR_PLATFORM);
}

static void fuzz_audio(void) {
    Slice samples = make_slice(sizeof(float), 3000, 96000, true);
    float *sample = samples.memory;
    for (size_t i = 0; sample != NULL && i < samples.length; i++) {
        sample[i] = one_in(10) ? hostile_f32() : 0.1f;
    }
    int32_t result = tb_audio_push(samples.address, samples.length);
    if (samples.valid) CHECK(result == TB_OK || result == TB_ERR_LIMIT);
    else CHECK(result == TB_ERR_ARGUMENT || result == TB_ERR_LIMIT);
    int32_t queued = tb_audio_queued();
    CHECK(queued >= 0 && queued <= 96000);
    free(samples.memory);
}

static void fuzz_init_arguments(void) {
    static const uint8_t text[] = "abc";
    TbConfig config = { 640, 480, 0, 48000 };
    size_t title_len = 3, dir_len = 3;
    switch (below(6)) {
    case 0: config.width = hostile_u32(); break;
    case 1: config.height = hostile_u32(); break;
    case 2: config.flags = hostile_u32(); break;
    case 3: config.audio_rate = hostile_u32(); break;
    case 4: title_len = 256 + (size_t)hostile_u32(); break;
    default: dir_len = 4096 + (size_t)hostile_u32(); break;
    }
    bool valid = config.width >= 1 && config.width <= 16384 && config.height >= 1 && config.height <= 16384
        && config.flags < 32 && config.audio_rate >= 8000 && config.audio_rate <= 192000
        && title_len == 3 && dir_len == 3;
    if (!valid) CHECK(tb_init(&config, text, title_len, text, dir_len) == TB_ERR_ARGUMENT);
}

static void test_fuzz(void) {
    const char *seed = getenv("TB_FUZZ_SEED");
    const char *rounds_text = getenv("TB_FUZZ_ROUNDS");
    random_state = seed != NULL ? strtoull(seed, NULL, 0) : 1;
    const long rounds = rounds_text != NULL ? strtol(rounds_text, NULL, 0) : 20000;
    setenv("SDL_AUDIO_DUMMY_TIMESCALE", "0.1", 1);
    for (int i = 0; i < 2000; i++) fuzz_init_arguments();
    CHECK(start(TB_INIT_VALIDATION) == TB_OK);
    atomic_store(&init_was_called, true);
    pthread_t threads[2]; // these call everything with garbage at the same time
    start_hammers(threads, COUNT(threads));
    for (size_t i = 0; i < FUZZ_MESHES; i++) fuzz_meshes[i] = fuzz_textures[i] = -1;
    const TbVertex vertex = { { 0, 0, 0 }, { 1, 1, 1 }, { 0, 0 }, { 0, 0 }, 0 };
    const uint32_t indices[3] = { 0, 0, 0 };
    fuzz_meshes[0] = tb_mesh_create(&vertex, 1, indices, 3);
    CHECK(fuzz_meshes[0] >= 0);

    for (long i = 0; i < rounds; i++) {
        switch (below(14)) {
        case 0: case 1: case 2: fuzz_scene(); break;
        case 3: fuzz_mesh(); break;
        case 4: fuzz_texture(); break;
        case 5: case 6: fuzz_push_event(); break;
        case 7: case 8: fuzz_poll(); break;
        case 9: if (one_in(10)) fuzz_plug(); break;
        case 10: fuzz_rumble(); break;
        case 11: fuzz_audio(); break;
        case 12: {
            uint32_t width = hostile_u32(), height = hostile_u32();
            bool valid = width >= 1 && width <= 16384 && height >= 1 && height <= 16384;
            int32_t result = tb_window_set_size(width, height);
            CHECK(valid ? result == TB_OK || result == TB_ERR_PLATFORM : result == TB_ERR_ARGUMENT);
            break;
        }
        default: {
            int32_t handle = (int32_t)(hostile_u32() | 0x100u);
            CHECK(tb_mesh_destroy(handle) == TB_ERR_ARGUMENT);
            CHECK(tb_texture_destroy(handle) == TB_ERR_ARGUMENT);
            CHECK(tb_texture_destroy(0) == TB_ERR_ARGUMENT);
            CHECK(tb_debug_provoke_validation() == TB_OK);
            CHECK(start(hostile_u32()) == TB_ERR_STATE);
            if (one_in(400)) { // the dummy driver refuses, which logs a line
                (void)tb_window_minimise();
                (void)tb_window_restore();
            }
            const uint32_t mode = one_in(2) ? below(5) : hostile_u32();
            CHECK(tb_mouse_mode(mode) == (mode <= 2 ? TB_OK : TB_ERR_ARGUMENT));
            const int32_t covered = tb_window_set_fullscreen(hostile_u32());
            CHECK(covered == TB_OK || covered == TB_ERR_PLATFORM);
            CHECK(tb_typing(hostile_u32()) == TB_OK);
            const uint32_t scancode = one_in(2) ? below(SDL_SCANCODE_COUNT + 2) : hostile_u32();
            uint8_t name[32];
            memset(name, 0xee, sizeof name);
            const size_t room = below(sizeof name + 1);
            const int32_t length = tb_key_name(scancode, name, room);
            CHECK(length <= (int32_t)room && (length >= 0) == (scancode < SDL_SCANCODE_COUNT && length != TB_ERR_LIMIT));
            for (size_t at = length > 0 ? (size_t)length : 0; at < sizeof name; at++) CHECK(name[at] == 0xee);
            TbStats stats;
            CHECK(tb_stats(one_in(5) ? NULL : &stats) <= TB_OK);
            break;
        }
        }
    }
    CHECK(tb_shutdown() == TB_OK);
    call_all_refused(true, false);
    stop_hammers(threads, COUNT(threads));
    printf("    %ld rounds, %llu scenes drawn, %llu rounds on other threads\n", rounds,
           (unsigned long long)stub.scenes, (unsigned long long)atomic_load(&hammer_rounds));
}

// ---- The real desktop ------------------------------------------------------------------------

// Not part of the normal run: a real window and a quiet tone, for two seconds, under the GPU lock.
// The stub draws nothing, so on Wayland the window exists without being shown.
static void test_desktop(void) {
    // The sound stays with the dummy driver: a test may not play on the owner's speakers.
    CHECK(getenv("SWAYSOCK") != NULL); // set by tools/offscreen
    setenv("SDL_VIDEO_DRIVER", "wayland", 1);
    CHECK(start(0) == TB_OK);
    printf("    video %s, audio %s, density %g\n", SDL_GetCurrentVideoDriver(), SDL_GetCurrentAudioDriver(),
           (double)SDL_GetWindowPixelDensity(tb_platform_window()));
    int width = 0, height = 0;
    CHECK(SDL_GetWindowSizeInPixels(tb_platform_window(), &width, &height));
    printf("    window %d x %d pixels\n", width, height);
    int32_t sent = 0, seen = 0;
    for (int frame = 0; frame < 120; frame++) {
        TbEvent events[32];
        seen += (int32_t)drain(events, 32);
        while (tb_audio_queued() < 4800) {
            float samples[480];
            for (int i = 0; i < 480; i++) samples[i] = 0.02f * sinf((float)(sent++ % 48000) * 440.0f * 6.2831853f / 48000.0f);
            CHECK(tb_audio_push(samples, 480) == TB_OK);
        }
        if (frame == 30) printf("    resize: %d\n", tb_window_set_size(500, 400));
        if (frame == 60) printf("    minimise: %d\n", tb_window_minimise());
        if (frame == 90) printf("    restore: %d\n", tb_window_restore());
        sleep_ms(16);
    }
    printf("    %d events, %llu underruns, %d samples sent\n", seen, (unsigned long long)underruns(), sent);
    CHECK(underruns() == 0);
    CHECK(tb_shutdown() == TB_OK);
}

// ---- Running ---------------------------------------------------------------------------------

static const struct Case {
    const char *name;
    void (*run)(void);
} cases[] = {
    { "before_init", test_before_init },
    { "wrong_thread", test_wrong_thread },
    { "after_shutdown", test_after_shutdown },
    { "hammered_lifecycle", test_hammered_lifecycle },
    { "init_race", test_init_race },
    { "owner_gone", test_owner_gone },
    { "init_arguments", test_init_arguments },
    { "no_video", test_no_video },
    { "no_audio_device", test_no_audio_device },
    { "no_audio_output", test_no_audio_output },
    { "no_graphics", test_no_graphics },
    { "headless", test_headless },
    { "arguments", test_arguments },
    { "events", test_events },
    { "event_flood", test_event_flood },
    { "window", test_window },
    { "resize_limits", test_resize_limits },
    { "window_changes", test_window_changes },
    { "dense_window", test_dense_window },
    { "signals", test_signals },
    { "pads", test_pads },
    { "pad-kinds", test_pad_kinds },
    { "key-names", test_key_names },
    { "copy-and-computer", test_copy_and_computer },
    { "releases", test_releases },
    { "typing", test_typing },
    { "mouse-modes", test_mouse_modes },
    { "audio", test_audio },
    { "audio_stream", test_audio_stream },
    { "log", test_log },
    { "fuzz", test_fuzz },
    { "desktop", test_desktop }, // last, and only when named
};

static int run_case(const char *name) {
    for (size_t i = 0; i < COUNT(cases); i++) {
        if (strcmp(cases[i].name, name) != 0) continue;
        setenv("SDL_VIDEO_DRIVER", "dummy", 1);
        setenv("SDL_AUDIO_DRIVER", "dummy", 1);
        // Pads of the machine stay out of it, and the dummy window never has the focus.
        setenv("SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT", "0x1234/0x5678", 1);
        setenv("SDL_JOYSTICK_ALLOW_BACKGROUND_EVENTS", "1", 1);
        setvbuf(stdout, NULL, _IONBF, 0);
        alarm(TIME_LIMIT_S);
        cases[i].run();
        return 0;
    }
    fprintf(stderr, "no case %s\n", name);
    return 2;
}

int main(int argc, char **argv) {
    if (argc > 1) return run_case(argv[1]);
    int failed = 0;
    for (size_t i = 0; i + 1 < COUNT(cases); i++) {
        printf("%s\n", cases[i].name);
        fflush(stdout);
        pid_t child = fork();
        if (child < 0) return 1;
        if (child == 0) {
            execl("/proc/self/exe", argv[0], cases[i].name, (char *)NULL);
            _exit(127);
        }
        int status = 0;
        while (waitpid(child, &status, 0) < 0) {}
        if (WIFEXITED(status) && WEXITSTATUS(status) == 0) continue;
        failed++;
        printf("    FAILED: %s %d\n", WIFSIGNALED(status) ? "signal" : "status",
               WIFSIGNALED(status) ? WTERMSIG(status) : WEXITSTATUS(status));
    }
    printf("%zu cases, %d failed\n", COUNT(cases) - 1, failed);
    return failed == 0 ? 0 : 1;
}
