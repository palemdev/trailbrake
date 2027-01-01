// The real backend from end to end: window, sound and graphics, through tb_backend.h and nothing else.
//
// tb_init works once per process, so each case is a process of its own. Every call is timed, as each one
// has to return whatever happens, and an alarm ends a case in which one doesn't. It needs sway, which
// tools/offscreen provides, to do from outside what a user does to a window, and grim to see the screen.
#define _GNU_SOURCE
#include "tb_backend.h"
#include <math.h>
#include <pthread.h>
#include <stdatomic.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

#define COUNT(array) (sizeof(array) / sizeof((array)[0]))
#define TITLE "tb whole test"
#define CASE_SECONDS 100
// How long a call may take, in milliseconds, with sanitizers and validation on.
#define CALL_MS 700
#define SLOW_CALL_MS 5000 // tb_init, tb_shutdown, and calls with very much data

#define CHECK(condition)                                                          \
    do {                                                                          \
        if (!(condition)) {                                                       \
            fprintf(stderr, "%s:%d: failed: %s\n", __FILE__, __LINE__, #condition); \
            _exit(1);                                                             \
        }                                                                         \
    } while (0)

static double now_ms(void) {
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    return (double)now.tv_sec * 1e3 + (double)now.tv_nsec / 1e6;
}

static void sleep_ms(long ms) {
    nanosleep(&(struct timespec){.tv_sec = ms / 1000, .tv_nsec = ms % 1000 * 1000000}, NULL);
}

static double slowest; // of the calls with CALL_MS

static int32_t timed(int32_t code, double start, double limit, int line) {
    double took = now_ms() - start;
    if (limit == CALL_MS && took > slowest) {
        slowest = took;
    }
    if (took > limit) {
        fprintf(stderr, "%s:%d: a call took %.0f ms\n", __FILE__, line, took);
        _exit(1);
    }
    return code;
}

static double call_start; // the owner's thread only
#define CALL_WITHIN(limit, call) (call_start = now_ms(), timed((call), call_start, limit, __LINE__))
#define CALL(call) CALL_WITHIN(CALL_MS, call)

static void expect(int32_t wanted, int32_t code, int line) {
    if (code != wanted) {
        fprintf(stderr, "%s:%d: wanted %d, got %d\n", __FILE__, line, wanted, code);
        _exit(1);
    }
}
#define EXPECT(wanted, call) expect(wanted, CALL(call), __LINE__)

// ---- A scene ---------------------------------------------------------------------------------

static const char *shader_dir;
static int32_t left_half; // a white mesh, in light so bright that it shows as white

static TbCamera camera_of(float red, float green, float blue) { // draws in clip space
    TbCamera camera = {
        .clear_colour = {red, green, blue, 1},
        .light = {.sun_direction = {0, 0, 1}, .from_above = {99, 99, 99}, .from_below = {99, 99, 99}},
    };
    for (int i = 0; i < 16; i += 5) {
        camera.view_projection[i] = 1;
    }
    return camera;
}

static TbDraw draw_of(int32_t mesh) {
    TbDraw draw = {.tint = {1, 1, 1, 1}, .mesh = mesh};
    for (int i = 0; i < 16; i += 5) {
        draw.transform[i] = 1;
    }
    return draw;
}

static int32_t create_left_half(void) {
    const TbVertex vertices[] = {
        {{-1, -1, 0.5f}, {1, 1, 1}, {0, 0}, {0, 0}, 255u << 8},
        {{0, -1, 0.5f}, {1, 1, 1}, {0, 0}, {0, 0}, 255u << 8},
        {{0, 1, 0.5f}, {1, 1, 1}, {0, 0}, {0, 0}, 255u << 8},
        {{-1, 1, 0.5f}, {1, 1, 1}, {0, 0}, {0, 0}, 255u << 8},
    };
    const uint32_t indices[] = {0, 1, 2, 0, 2, 3, 0, 2, 1, 0, 3, 2}; // seen from both sides
    return CALL(tb_mesh_create(vertices, 4, indices, COUNT(indices)));
}

static int32_t draw_frame(float red, float green, float blue) {
    const TbCamera camera = camera_of(red, green, blue);
    const TbDraw draw = draw_of(left_half);
    const TbLineVertex lines[] = {{{-1, -1, 0.7f}, {1, 1, 0, 1}}, {{1, 1, 0.7f}, {1, 1, 0, 1}}};
    const TbQuad quad = {.x = 5, .y = 5, .w = 20, .h = 10, .colour = {0, 0, 1, 0.5f}};
    int32_t code = CALL(tb_frame_draw(&camera, &draw, 1, lines, 2, &quad, 1, NULL, NULL, 0, NULL, 0, NULL, 0, NULL));
    CHECK(code == TB_OK || code == TB_SKIPPED);
    return code;
}

static bool pixel_is(const uint8_t *rgba, uint32_t width, uint32_t x, uint32_t y, const uint8_t *wanted) {
    return memcmp(rgba + ((size_t)y * width + x) * 4, wanted, 4) == 0;
}

static const uint8_t WHITE[] = {255, 255, 255, 255}, GREEN[] = {0, 255, 0, 255}, MAGENTA[] = {255, 0, 255, 255};

static TbStats stats(void);

static void check_offscreen(void) { // the mesh on the left, the background, and a quad
    enum { WIDTH = 64, HEIGHT = 48 };
    static uint8_t rgba[WIDTH * HEIGHT * 4];
    const TbCamera camera = camera_of(1, 0, 1);
    const TbDraw draw = draw_of(left_half);
    const TbQuad quad = {.x = 40, .y = 10, .w = 10, .h = 10, .colour = {0, 1, 0, 1}};
    memset(rgba, 7, sizeof rgba);
    EXPECT(TB_OK, tb_draw_offscreen(WIDTH, HEIGHT, &camera, &draw, 1, NULL, 0, &quad, 1,
                                    NULL, NULL, 0, NULL, 0, NULL, 0, NULL, rgba, sizeof rgba));
    CHECK(pixel_is(rgba, WIDTH, 45, 15, GREEN));
    if (stats().quality == TB_QUALITY_PHOTO) { // what is bright glows over what is beside it
        CHECK(rgba[(5 * WIDTH + 5) * 4 + 1] > 200 && rgba[(5 * WIDTH + 63) * 4 + 1] < 90);
        return;
    }
    CHECK(pixel_is(rgba, WIDTH, 5, 5, WHITE) && pixel_is(rgba, WIDTH, 28, 44, WHITE));
    CHECK(pixel_is(rgba, WIDTH, 36, 5, MAGENTA) && pixel_is(rgba, WIDTH, 63, 47, MAGENTA));
}

static TbStats stats(void) {
    TbStats out;
    EXPECT(TB_OK, tb_stats(&out));
    return out;
}

static void check_no_validation_errors(void) {
    CHECK(stats().validation_errors == 0);
}

// ---- Every function at once ------------------------------------------------------------------

static int32_t init(uint32_t flags) {
    const TbConfig config = {.width = 480, .height = 270, .flags = flags, .audio_rate = 48000};
    return CALL_WITHIN(SLOW_CALL_MS, tb_init(&config, (const uint8_t *)TITLE, strlen(TITLE),
                                             (const uint8_t *)shader_dir, strlen(shader_dir)));
}

// Calls every function, with addresses that can't be read, and checks that each is refused with one of
// two codes. A refused call may not look at its arguments.
static void refused(int32_t code, int32_t one, int32_t other, int line) {
    if (code != one && code != other) {
        fprintf(stderr, "%s:%d: wanted %d or %d, got %d\n", __FILE__, line, one, other, code);
        _exit(1);
    }
}
static void call_all_refused(int32_t one, int32_t other) {
#define REFUSED(call) refused(call, one, other, __LINE__)
    void *bad = (void *)(uintptr_t)0x10;
    const size_t many = 60000;
    REFUSED(tb_shutdown());
    REFUSED(tb_poll_events(bad, many));
    REFUSED(tb_pad_rumble(1, 1, 1, 100));
    REFUSED(tb_window_set_size(100, 100));
    REFUSED(tb_window_minimise());
    REFUSED(tb_window_restore());
    REFUSED(tb_window_set_fullscreen(1));
    REFUSED(tb_mouse_mode(1));
    REFUSED(tb_key_name(26, bad, many));
    REFUSED(tb_copy_text(bad, many));
    REFUSED(tb_site_ask(TB_SITE_RELEASES));
    REFUSED(tb_site_read(bad, 100));
    REFUSED(tb_open_downloads());
    REFUSED(tb_computer(bad));
    REFUSED(tb_stats(bad));
    REFUSED(tb_graphics_set(TB_QUALITY_LOW, 100));
    REFUSED(tb_mesh_create(bad, many, bad, many));
    REFUSED(tb_mesh_destroy(1));
    REFUSED(tb_texture_create(100, 100, bad, 40000));
    REFUSED(tb_texture_destroy(1));
    REFUSED(tb_frame_draw(bad, bad, many, bad, many, bad, many, bad, bad, many, bad, many, bad, many, bad));
    REFUSED(tb_frame_wait());
    REFUSED(tb_draw_offscreen(100, 100, bad, bad, many, bad, many, bad, many, bad, bad, many, bad, many, bad, many, bad, bad, 40000));
    REFUSED(tb_debug_provoke_validation());
    REFUSED(tb_audio_push(bad, many));
    REFUSED(tb_audio_queued());
#undef REFUSED
}

// Threads that call everything all the time, from before tb_init until after tb_shutdown.
static _Atomic bool stop_intruders;
static _Atomic uint64_t intrusions;

static void *intrude(void *unused) {
    (void)unused;
    while (!stop_intruders) {
        call_all_refused(TB_ERR_STATE, TB_ERR_THREAD);
        int32_t code = tb_init(NULL, NULL, 0, NULL, 0); // so that it never wins
        CHECK(code == TB_ERR_ARGUMENT || code == TB_ERR_THREAD || code == TB_ERR_STATE);
        intrusions++;
        usleep(200);
    }
    return NULL;
}

static void *call_from_thread(void *wanted) {
    const int32_t code = *(const int32_t *)wanted;
    call_all_refused(code, code);
    expect(code, tb_init(NULL, NULL, 0, NULL, 0), __LINE__);
    return NULL;
}

static void on_other_thread(int32_t wanted) {
    pthread_t thread;
    CHECK(pthread_create(&thread, NULL, call_from_thread, &wanted) == 0);
    CHECK(pthread_join(thread, NULL) == 0);
}

static void shut_down(void) {
    expect(TB_OK, CALL_WITHIN(SLOW_CALL_MS, tb_shutdown()), __LINE__);
    call_all_refused(TB_ERR_STATE, TB_ERR_STATE);
    on_other_thread(TB_ERR_STATE);
    expect(TB_ERR_STATE, init(TB_INIT_HEADLESS), __LINE__);
}

// ---- What a user does ------------------------------------------------------------------------

static void sway(const char *command) {
    char line[512];
    snprintf(line, sizeof line, "swaymsg -q '[title=\"^" TITLE "$\"] %s'", command);
    CHECK(system(line) == 0);
}

static uint32_t kinds_seen; // a bit for each kind of event

static void poll_events(void) {
    TbEvent events[16];
    int32_t count;
    do {
        count = CALL(tb_poll_events(events, COUNT(events)));
        CHECK(count >= 0 && count <= (int32_t)COUNT(events));
        for (int32_t i = 0; i < count; i++) {
            CHECK(events[i].kind >= TB_EVENT_QUIT && events[i].kind <= TB_EVENT_FULLSCREEN);
            kinds_seen |= 1u << events[i].kind;
        }
    } while (count == (int32_t)COUNT(events));
}

// Keeps a quarter of a second of sound queued.
static void feed_sound(void) {
    float samples[1200];
    for (size_t i = 0; i < COUNT(samples); i++) {
        samples[i] = 0.1f * sinf((float)i * 0.0523599f);
    }
    int32_t queued = CALL(tb_audio_queued());
    CHECK(queued >= 0);
    if (queued < 12000) {
        EXPECT(TB_OK, tb_audio_push(samples, COUNT(samples)));
    }
}

static int play(double ms) { // the loop of a game; gives how many frames were presented
    int shown = 0;
    for (double end = now_ms() + ms; now_ms() < end;) {
        poll_events();
        feed_sound();
        if (draw_frame(1, 0, 1) == TB_OK) {
            shown++;
        } else {
            sleep_ms(2);
        }
    }
    return shown;
}

static void play_until_size(uint32_t width, uint32_t height) {
    TbStats now = stats();
    for (int i = 0; i < 40 && (now.width != width || now.height != height); i++) {
        (void)play(50);
        now = stats();
    }
    if (now.width != width || now.height != height) {
        fprintf(stderr, "wanted %ux%u, is %ux%u\n", width, height, now.width, now.height);
        _exit(1);
    }
}

// How many pixels of the screen have exactly this colour.
static size_t count_on_screen(const uint8_t *colour) {
    FILE *image = popen("grim -t ppm -", "r");
    CHECK(image != NULL);
    int width = 0, height = 0;
    CHECK(fscanf(image, "P6 %d %d 255", &width, &height) == 2 && fgetc(image) != EOF);
    size_t found = 0;
    for (int64_t i = 0; i < (int64_t)width * height; i++) {
        uint8_t pixel[3];
        CHECK(fread(pixel, 1, 3, image) == 3);
        found += memcmp(pixel, colour, 3) == 0;
    }
    CHECK(pclose(image) == 0);
    return found;
}

// ---- Hostile arguments -----------------------------------------------------------------------

static const float BAD_FLOATS[] = {NAN, -NAN, INFINITY, -INFINITY};
static const int32_t BAD_HANDLES[] = {-1, INT32_MIN, INT32_MAX, 0x00010000, 0x7fff0001, 123456};

static void hostile_meshes(void) {
    TbVertex vertices[3] = {{{0, 0, 0}, {1, 1, 1}, {0, 0}, {0, 0}, 0}, {{1, 0, 0}, {1, 1, 1}, {0, 0}, {0, 0}, 0},
                            {{0, 1, 0}, {1, 1, 1}, {0, 0}, {0, 0}, 0}};
    uint32_t indices[] = {0, 1, 2, 0};
    EXPECT(TB_ERR_ARGUMENT, tb_mesh_create(NULL, 3, indices, 3));
    EXPECT(TB_ERR_ARGUMENT, tb_mesh_create(vertices, 3, NULL, 3));
    EXPECT(TB_ERR_ARGUMENT, tb_mesh_create(vertices, 0, indices, 3));
    EXPECT(TB_ERR_ARGUMENT, tb_mesh_create(vertices, 3, indices, 0));
    EXPECT(TB_ERR_ARGUMENT, tb_mesh_create(vertices, 3, indices, 4));
    EXPECT(TB_ERR_ARGUMENT, tb_mesh_create(vertices, SIZE_MAX, indices, 3));
    EXPECT(TB_ERR_ARGUMENT, tb_mesh_create(vertices, 3, indices, SIZE_MAX / 3 * 3));
    EXPECT(TB_ERR_ARGUMENT, tb_mesh_create(vertices, SIZE_MAX / sizeof(TbVertex) + 2, indices, 3));
    static const uint32_t bad_indices[] = {3, 0x80000000u, UINT32_MAX};
    for (size_t at = 0; at < 3; at++) {
        for (size_t i = 0; i < COUNT(bad_indices); i++) {
            uint32_t some[] = {0, 1, 2};
            some[at] = bad_indices[i];
            EXPECT(TB_ERR_ARGUMENT, tb_mesh_create(vertices, 3, some, 3));
        }
    }
    for (size_t at = 0; at < 3 * sizeof(TbVertex) / sizeof(float); at += 7) {
        if (at % (sizeof(TbVertex) / sizeof(float)) >= offsetof(TbVertex, packed_normal) / sizeof(float)) {
            continue; // no float
        }
        for (size_t i = 0; i < COUNT(BAD_FLOATS); i++) {
            TbVertex some[3];
            memcpy(some, vertices, sizeof some);
            memcpy((char *)some + at * sizeof(float), &BAD_FLOATS[i], sizeof(float));
            EXPECT(TB_ERR_ARGUMENT, tb_mesh_create(some, 3, indices, 3));
        }
    }
    // Finite, but as wild as it gets. The GPU may draw anything, without an error.
    for (int i = 0; i < 3; i++) {
        vertices[i].position[i] = i % 2 ? -3e38f : 3e38f;
        vertices[i].place[1] = 1e-45f;
        vertices[i].packed_normal[0] = INT16_MIN;
        vertices[i].colour[2] = -3e38f;
        vertices[i].surface = UINT32_MAX;
    }
    const int32_t wild = CALL(tb_mesh_create(vertices, 3, indices, 3));
    CHECK(wild >= 0);
    TbCamera camera = camera_of(0, 0, 0);
    camera.view_projection[3] = 3e38f;
    camera.light.sun_colour[1] = -1e30f;
    camera.light.maps[0][5] = 3e38f;
    camera.light.cars[0][3] = -3e38f;
    camera.light.car_sizes[0][2] = camera.light.car_sizes[1][2] = 3e38f;
    camera.light.car_sizes[1][0] = -3e38f;
    camera.clear_colour[0] = 3e38f;
    TbDraw draw = draw_of(wild);
    draw.transform[5] = -3e38f;
    const TbQuad quads[] = {{.x = -3e38f, .w = 3e38f, .h = -3e38f, .u1 = 3e38f, .colour = {3e38f, 0, 0, 1}},
                            {.x = 1, .y = 1, .colour = {1, 1, 1, -1}}};
    const TbLineVertex lines[] = {{{3e38f, 0, 0}, {1, 1, 1, 1}}, {{-3e38f, 0, 0}, {1, 1, 1, 1}}, {{0}, {0}}};
    static uint8_t rgba[32 * 32 * 4];
    for (int i = 0; i < 3; i++) {
        EXPECT(TB_OK, tb_draw_offscreen(32, 32, &camera, &draw, 1, lines, 2, quads, 2,
                                        NULL, NULL, 0, NULL, 0, NULL, 0, NULL, rgba, sizeof rgba));
    }
    EXPECT(TB_OK, tb_mesh_destroy(wild));
    EXPECT(TB_ERR_ARGUMENT, tb_mesh_destroy(wild)); // it is gone
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(32, 32, &camera, &draw, 1, NULL, 0, NULL, 0,
                                              NULL, NULL, 0, NULL, 0, NULL, 0, NULL, rgba, sizeof rgba));
    for (size_t i = 0; i < COUNT(BAD_HANDLES); i++) {
        EXPECT(TB_ERR_ARGUMENT, tb_mesh_destroy(BAD_HANDLES[i]));
        EXPECT(TB_ERR_ARGUMENT, tb_texture_destroy(BAD_HANDLES[i]));
    }
    EXPECT(TB_ERR_ARGUMENT, tb_texture_destroy(0)); // the white one belongs to the backend
}

typedef struct Scene {
    TbCamera camera;
    TbDraw draws[2];
    TbLineVertex lines[2];
    TbQuad quads[2];
} Scene;

static Scene good_scene(void) {
    Scene scene = {.camera = camera_of(0, 0, 0), .draws = {draw_of(left_half), draw_of(left_half)}};
    for (int i = 0; i < 2; i++) {
        scene.quads[i] = (TbQuad){.w = 9, .h = 9, .colour = {1, 1, 1, 1}};
    }
    return scene;
}

static uint8_t scene_rgba[16 * 16 * 4];

// Sends a scene through both functions that take one.
static void expect_scene(int32_t wanted, const Scene *scene, bool with_window, int line) {
    expect(wanted, CALL(tb_draw_offscreen(16, 16, &scene->camera, scene->draws, 2, scene->lines, 2, scene->quads, 2,
                                          NULL, NULL, 0, NULL, 0, NULL, 0, NULL,
                                          scene_rgba, sizeof scene_rgba)), line);
    if (with_window) {
        int32_t code = CALL(tb_frame_draw(&scene->camera, scene->draws, 2, scene->lines, 2, scene->quads, 2,
                                          NULL, NULL, 0, NULL, 0, NULL, 0, NULL));
        expect(wanted, code == TB_SKIPPED ? TB_OK : code, line);
    }
}

static void hostile_scenes(bool with_window) {
    Scene scene = good_scene();
    expect_scene(TB_OK, &scene, with_window, __LINE__);
    // One float after the other, in every struct.
    float *const parts[] = {(float *)&scene.camera, (float *)&scene.draws[1], (float *)&scene.lines[1],
                            (float *)&scene.quads[1]};
    const size_t floats[] = {sizeof(TbCamera) / sizeof(float), 20, 7, 12};
    for (size_t part = 0; part < COUNT(parts); part++) {
        for (size_t at = 0; at < floats[part]; at++) {
            const float before = parts[part][at];
            parts[part][at] = BAD_FLOATS[(part + at) % COUNT(BAD_FLOATS)];
            expect_scene(TB_ERR_ARGUMENT, &scene, with_window, __LINE__);
            parts[part][at] = before;
        }
    }
    for (size_t i = 0; i < COUNT(BAD_HANDLES); i++) {
        scene = good_scene();
        scene.draws[1].mesh = BAD_HANDLES[i];
        expect_scene(TB_ERR_ARGUMENT, &scene, with_window, __LINE__);
        scene = good_scene();
        scene.quads[1].texture = BAD_HANDLES[i];
        expect_scene(TB_ERR_ARGUMENT, &scene, with_window, __LINE__);
    }
    scene = good_scene();
    scene.draws[0].flags = TB_DRAW_MAP_NEAR | TB_DRAW_MAP_FAR;
    scene.camera.light.haze_density = 1;
    // A draw may be a ghost or glass, and not both.
    const uint32_t others = TB_DRAW_ALL_FLAGS & ~TB_DRAW_SEE_THROUGH;
    const uint32_t good[] = {others, others | TB_DRAW_GHOST, others | TB_DRAW_GLASS};
    for (size_t i = 0; i < COUNT(good); i++) {
        scene.draws[1].flags = good[i];
        expect_scene(TB_OK, &scene, with_window, __LINE__);
    }
    const uint32_t bad_flags[] = {TB_DRAW_SEE_THROUGH, TB_DRAW_ALL_FLAGS, TB_DRAW_ALL_FLAGS + 1, 0x80000000u};
    for (size_t i = 0; i < COUNT(bad_flags); i++) {
        scene.draws[1].flags = bad_flags[i];
        expect_scene(TB_ERR_ARGUMENT, &scene, with_window, __LINE__);
    }
    for (int i = 0; i < 2; i++) {
        scene = good_scene();
        scene.camera.light.haze_density = i ? 1.001f : -0.001f;
        expect_scene(TB_ERR_ARGUMENT, &scene, with_window, __LINE__);
    }
    scene = good_scene();
    scene.quads[0].flags = 0x80000000u;
    expect_scene(TB_ERR_ARGUMENT, &scene, with_window, __LINE__);

    // Lengths and addresses.
    scene = good_scene();
    const TbCamera *camera = &scene.camera;
    uint8_t *out = scene_rgba;
    const size_t size = sizeof scene_rgba;
    const void *bad = (const void *)(uintptr_t)0x10; // never read if the length is 0 or too large
    EXPECT(TB_OK, tb_draw_offscreen(16, 16, camera, bad, 0, bad, 0, bad, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 16, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 16, camera, NULL, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 16, camera, bad, SIZE_MAX, NULL, 0, NULL, 0,
                                              NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 16, camera, NULL, 0, bad, SIZE_MAX, NULL, 0,
                                              NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 16, camera, NULL, 0, NULL, 0, bad, SIZE_MAX,
                                              NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 16, camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, size));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 16, camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size - 1));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 17, camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(0, 16, camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, 0));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(8193, 1, camera, NULL, 0, NULL, 0, NULL, 0,
                                              NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, 8193 * 4));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(0x10000, 0x10000, camera, NULL, 0, NULL, 0, NULL, 0,
                                              NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, 0));
    EXPECT(TB_ERR_ARGUMENT, tb_texture_create(0, 1, out, 0));
    EXPECT(TB_ERR_ARGUMENT, tb_texture_create(2, 2, out, 15));
    EXPECT(TB_ERR_ARGUMENT, tb_texture_create(8193, 1, bad, 8193 * 4));
    EXPECT(TB_ERR_ARGUMENT, tb_texture_create(1, 1, NULL, 4));
}

static void hostile_others(void) {
    EXPECT(TB_ERR_ARGUMENT, tb_stats(NULL));
    EXPECT(TB_ERR_ARGUMENT, tb_graphics_set(TB_QUALITY_PHOTO + 1, 0));
    EXPECT(TB_ERR_ARGUMENT, tb_graphics_set(TB_QUALITY_LOW, 49));
    EXPECT(TB_ERR_ARGUMENT, tb_graphics_set(TB_QUALITY_LOW, UINT32_MAX));
    EXPECT(TB_ERR_ARGUMENT, tb_poll_events(NULL, 1));
    EXPECT(0, tb_poll_events(NULL, 0));
    EXPECT(TB_ERR_ARGUMENT, tb_pad_rumble(999, 0.5f, 0.5f, 10));
    EXPECT(TB_ERR_ARGUMENT, tb_pad_rumble(1, NAN, 0, 10));
    EXPECT(TB_ERR_ARGUMENT, tb_audio_push(NULL, 1));
    EXPECT(TB_ERR_STATE, init(TB_INIT_HEADLESS));
    CHECK(tb_audio_push((const float *)(uintptr_t)0x10, SIZE_MAX) == TB_ERR_LIMIT); // more than fits: not read
}

// The most that a call may be given.
static void largest_scene(void) {
    enum { DRAWS = 1 << 16, LINES = 1 << 20, QUADS = 1 << 16 };
    TbDraw *draws = malloc((DRAWS + 1) * sizeof *draws);
    TbLineVertex *lines = calloc(LINES + 2, sizeof *lines);
    TbQuad *quads = malloc((QUADS + 1) * sizeof *quads);
    CHECK(draws && lines && quads);
    for (int i = 0; i <= DRAWS; i++) {
        draws[i] = draw_of(left_half);
    }
    for (int i = 0; i <= QUADS; i++) {
        quads[i] = (TbQuad){.x = (float)(i % 16), .w = 1, .h = 1, .colour = {1, 1, 1, 1}};
    }
    const TbCamera camera = camera_of(0, 0, 0);
    uint8_t *out = scene_rgba;
    const size_t size = sizeof scene_rgba;
    for (int i = 0; i < 3; i++) {
        expect(TB_OK, CALL_WITHIN(SLOW_CALL_MS, tb_draw_offscreen(16, 16, &camera, draws, DRAWS, lines, LINES, quads,
                                                                  QUADS, NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size)), __LINE__);
    }
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 16, &camera, draws, DRAWS + 1, NULL, 0, NULL, 0,
                                              NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 16, &camera, NULL, 0, lines, LINES + 2, NULL, 0,
                                              NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size));
    EXPECT(TB_ERR_ARGUMENT, tb_draw_offscreen(16, 16, &camera, NULL, 0, NULL, 0, quads, QUADS + 1,
                                              NULL, NULL, 0, NULL, 0, NULL, 0, NULL, out, size));
    free(draws);
    free(lines);
    free(quads);
}

// Handles until there are no more. Then everything still works.
static void exhaust_handles(void) {
    static int32_t meshes[10000], textures[10000];
    size_t mesh_count = 0, texture_count = 0;
    int32_t code;
    while ((code = create_left_half()) >= 0) {
        CHECK(mesh_count < COUNT(meshes));
        meshes[mesh_count++] = code;
    }
    CHECK(code == TB_ERR_LIMIT && mesh_count > 1000);
    while ((code = CALL(tb_texture_create(1, 1, GREEN, 4))) >= 0) {
        CHECK(code > 0 && texture_count < COUNT(textures));
        textures[texture_count++] = code;
    }
    CHECK(code == TB_ERR_LIMIT && texture_count > 500);
    check_offscreen();
    for (size_t i = 0; i < mesh_count; i++) {
        EXPECT(TB_OK, tb_mesh_destroy(meshes[i]));
    }
    for (size_t i = 0; i < texture_count; i++) {
        EXPECT(TB_OK, tb_texture_destroy(textures[i]));
    }
    const int32_t again = create_left_half();
    CHECK(again >= 0);
    for (size_t i = 0; i < mesh_count; i++) {
        EXPECT(TB_ERR_ARGUMENT, tb_mesh_destroy(meshes[i])); // an old handle doesn't mean the new mesh
    }
    EXPECT(TB_OK, tb_mesh_destroy(again));
}

// ---- Cases -----------------------------------------------------------------------------------

static void window_case(uint32_t flags) {
    const bool vsync = (flags & TB_INIT_VSYNC) != 0;
    pthread_t intruders[2];
    for (size_t i = 0; i < COUNT(intruders); i++) {
        CHECK(pthread_create(&intruders[i], NULL, intrude, NULL) == 0);
    }
    call_all_refused(TB_ERR_STATE, TB_ERR_STATE);
    EXPECT(TB_ERR_ARGUMENT, tb_init(NULL, NULL, 0, NULL, 0));
    expect(TB_OK, init(flags | TB_INIT_VALIDATION), __LINE__);
    on_other_thread(TB_ERR_THREAD);
    TbStats now = stats();
    CHECK(now.swapchains_created == 1 && now.frames == 0 && now.width == 480 && now.height == 270);

    left_half = create_left_half();
    CHECK(left_half >= 0);
    (void)play(300);
    int shown = play(500);
    CHECK(vsync ? shown >= 26 && shown <= 33 : shown > 40);
    now = stats();
    CHECK(now.frames >= (uint64_t)shown);

    // The frames are really on the screen: half white, half magenta, and a few pixels of the others.
    const size_t half = 480 * 270 / 2;
    size_t white = count_on_screen(WHITE), magenta = count_on_screen(MAGENTA);
    CHECK(white > half * 9 / 10 && white < half * 11 / 10 && magenta > half * 9 / 10 && magenta <= half);

    hostile_meshes();
    hostile_scenes(true);
    hostile_others();
    check_no_validation_errors();

    // Sizes, from inside and outside.
    EXPECT(TB_ERR_ARGUMENT, tb_window_set_size(0, 100));
    EXPECT(TB_ERR_ARGUMENT, tb_window_set_size(100, 16385));
    kinds_seen = 0;
    EXPECT(TB_OK, tb_window_set_size(640, 360));
    play_until_size(640, 360);
    CHECK(kinds_seen & 1u << TB_EVENT_RESIZED);
    EXPECT(TB_OK, tb_window_set_size(300, 400));
    play_until_size(300, 400);
    (void)play(300); // then the user may resize it again
    sway("border none, resize set 520 310");
    play_until_size(520, 310);
    EXPECT(TB_OK, tb_window_minimise()); // sway leaves the window as it is
    (void)play(200);
    EXPECT(TB_OK, tb_window_restore());
    kinds_seen = 0;
    EXPECT(TB_OK, tb_window_set_fullscreen(1));
    play_until_size(1920, 1080);
    EXPECT(TB_OK, tb_window_set_fullscreen(1));
    (void)play(200);
    play_until_size(1920, 1080);
    CHECK(kinds_seen & 1u << TB_EVENT_FULLSCREEN);
    EXPECT(TB_OK, tb_window_set_fullscreen(0));
    play_until_size(520, 310);
    EXPECT(TB_OK, tb_mouse_mode(TB_MOUSE_CAPTURED));
    EXPECT(TB_OK, tb_mouse_mode(TB_MOUSE_CAPTURED));
    EXPECT(TB_OK, tb_mouse_mode(TB_MOUSE_HIDDEN));
    EXPECT(TB_OK, tb_mouse_mode(TB_MOUSE_SHOWN));
    EXPECT(TB_ERR_ARGUMENT, tb_mouse_mode(3));
    (void)play(200);

    // Hidden and shown while frames are drawn. A window that nobody sees gets no answer from the
    // compositor, and sway doesn't tell that it is hidden.
    static const char *const hide_and_show[][2] = {
        {"move container to workspace 7", "move container to workspace 1"},
        {"move scratchpad", "scratchpad show"},
    };
    for (size_t i = 0; i < 2 * COUNT(hide_and_show); i++) {
        EXPECT(TB_OK, tb_graphics_set(TB_QUALITY_LOW + (uint32_t)i % 3, i % 2 ? 100 : 50));
        sway(hide_and_show[i % COUNT(hide_and_show)][0]);
        (void)play(200);
        shown = play(400);
        CHECK(!vsync || shown <= 6);
        CHECK(count_on_screen(MAGENTA) == 0);
        check_offscreen();
        on_other_thread(TB_ERR_THREAD);
        if (i == 1) {
            EXPECT(TB_OK, tb_window_set_size(400, 300));
        }
        sway(hide_and_show[i % COUNT(hide_and_show)][1]);
        (void)play(300);
        shown = play(300);
        CHECK(shown >= 14);
        CHECK(count_on_screen(MAGENTA) > 20000);
    }
    play_until_size(400, 300);
    check_no_validation_errors();

    EXPECT(TB_OK, tb_debug_provoke_validation());
    CHECK(stats().validation_errors == 1);

    // Someone closes the window. The game decides what that means, so it goes on until it shuts down.
    kinds_seen = 0;
    sway("kill");
    (void)play(200);
    CHECK(kinds_seen & 1u << TB_EVENT_QUIT);
    sway("move container to workspace 7");
    (void)play(200);
    shut_down(); // while the window is hidden, with frames and sound in flight
    stop_intruders = true;
    for (size_t i = 0; i < COUNT(intruders); i++) {
        CHECK(pthread_join(intruders[i], NULL) == 0);
    }
    CHECK(intrusions > 1000);
}

static void test_vsync(void) {
    window_case(TB_INIT_VSYNC);
}

static void test_no_vsync(void) {
    window_case(0);
}

static void test_headless(void) {
    expect(TB_OK, init(TB_INIT_HEADLESS | TB_INIT_VALIDATION | TB_INIT_NO_AUDIO), __LINE__);
    on_other_thread(TB_ERR_THREAD);
    left_half = create_left_half();
    CHECK(left_half >= 0);
    check_offscreen();
    hostile_meshes();
    hostile_scenes(false);
    largest_scene();
    exhaust_handles();
    const TbCamera camera = camera_of(0, 0, 0);
    EXPECT(TB_ERR_STATE, tb_frame_draw(&camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL));
    EXPECT(TB_ERR_STATE, tb_frame_wait());
    EXPECT(TB_ERR_STATE, tb_window_set_size(100, 100));
    EXPECT(TB_ERR_STATE, tb_window_minimise());
    EXPECT(TB_ERR_STATE, tb_window_restore());
    EXPECT(TB_ERR_STATE, tb_window_set_fullscreen(1));
    EXPECT(TB_ERR_STATE, tb_mouse_mode(1));
    EXPECT(TB_ERR_STATE, tb_key_name(26, NULL, 0));
    EXPECT(TB_ERR_STATE, tb_audio_push(NULL, 0));
    EXPECT(TB_ERR_STATE, tb_audio_queued());
    const TbStats now = stats();
    CHECK(now.validation_errors == 0 && now.frames == 0 && now.swapchains_created == 0 && now.width == 0);
    shut_down();
}

// A computer without speakers.
static void test_no_sound(void) {
    setenv("SDL_AUDIO_DRIVER", "none-such", 1);
    expect(TB_OK, init(TB_INIT_VALIDATION | TB_INIT_VSYNC), __LINE__);
    left_half = create_left_half();
    CHECK(play(500) >= 20);
    static const float samples[200000];
    EXPECT(TB_OK, tb_audio_push(samples, COUNT(samples)));
    EXPECT(0, tb_audio_queued());
    check_no_validation_errors();
    shut_down();
}

// Nothing is left behind by a tb_init that fails at its last part.
static void test_no_shaders(void) {
    shader_dir = "/none/such";
    expect(TB_ERR_FILE, init(TB_INIT_VSYNC), __LINE__);
    call_all_refused(TB_ERR_STATE, TB_ERR_STATE);
    on_other_thread(TB_ERR_STATE);
    expect(TB_ERR_STATE, init(TB_INIT_VSYNC), __LINE__);
}

// Random calls with a mixture of good and bad arguments.
static uint32_t random_state = 2463534242u;
static uint32_t any(uint32_t below) {
    random_state ^= random_state << 13;
    random_state ^= random_state >> 17;
    random_state ^= random_state << 5;
    return random_state % below;
}

static float any_float(void) {
    switch (any(12)) {
        case 0: return any(20) ? 1e30f : NAN;
        case 1: return any(20) ? -1e-40f : INFINITY;
        default: return (float)any(2000) / 500 - 2;
    }
}

static void test_random(void) {
    expect(TB_OK, init(TB_INIT_VALIDATION), __LINE__);
    left_half = create_left_half();
    CHECK(left_half >= 0);
    int32_t handles[16] = {0}; // of meshes and textures alike, alive and dead
    uint32_t counts[2] = {0}; // calls that worked, calls that didn't
    for (int round = 0; round < 3000; round++) {
        Scene scene = good_scene();
        TbVertex vertices[8] = {0};
        uint32_t indices[12];
        int32_t *handle = &handles[any(COUNT(handles))];
        int32_t code = 0;
        switch (any(13)) {
            case 0:
                for (int i = 0; i < 8; i++) {
                    for (int k = 0; k < 3; k++) {
                        vertices[i].position[k] = any_float();
                    }
                    vertices[i].colour[any(3)] = 1;
                    vertices[i].surface = any(UINT32_MAX);
                }
                for (int i = 0; i < 12; i++) {
                    indices[i] = any(any(9) ? 8 : 9);
                }
                code = CALL(tb_mesh_create(vertices, 8, indices, any(5) * 3));
                *handle = code >= 0 ? code : *handle;
                break;
            case 1: {
                const uint32_t width = any(5), height = any(5);
                code = CALL(tb_texture_create(width, height, scene_rgba, (size_t)width * height * 4));
                *handle = code >= 0 ? code : *handle;
                break;
            }
            case 2: code = *handle == left_half ? 0 : CALL(tb_mesh_destroy(*handle)); break;
            case 3: code = CALL(tb_texture_destroy(*handle)); break;
            case 4: poll_events(); break;
            case 5: feed_sound(); break;
            case 6:
                code = any(4) ? 0 : CALL(tb_window_set_size(any(700), any(500)));
                break;
            case 7: code = any(4) ? 0 : CALL(tb_graphics_set(any(6), any(2) ? 0 : 45 + any(60))); break;
            default:
                scene.camera.view_projection[any(16)] = any_float();
                scene.draws[1].transform[any(16)] = any_float();
                scene.draws[1].mesh = any(2) ? left_half : *handle;
                scene.draws[0].flags = any(48);
                scene.draws[1].flags = any(65);
                ((float *)&scene.camera.light)[any(sizeof(TbLight) / sizeof(float))] = any_float();
                scene.camera.light.haze_density = any(20) ? (float)any(101) / 100 : any_float();
                scene.lines[1].position[any(3)] = any_float();
                scene.quads[1].w = any_float();
                scene.quads[1].texture = any(2) ? 0 : *handle;
                code = any(2) ? CALL(tb_draw_offscreen(16, 16, &scene.camera, scene.draws, any(3), scene.lines,
                                                       any(3), scene.quads, any(3), NULL, NULL, 0, NULL, 0, NULL, 0, NULL, scene_rgba, sizeof scene_rgba))
                              : CALL(tb_frame_draw(&scene.camera, scene.draws, any(3), scene.lines, any(3),
                                                   scene.quads, any(3), NULL, NULL, 0, NULL, 0, NULL, 0, NULL));
                break;
        }
        CHECK(code >= 0 || code == TB_ERR_ARGUMENT);
        counts[code < 0]++;
    }
    printf("    %u calls worked, %u were refused\n", counts[0], counts[1]);
    CHECK(counts[0] > 1000 && counts[1] > 300);
    check_offscreen();
    check_no_validation_errors();
    shut_down();
}

// The thread that owns the backend ends without tb_shutdown. Nobody can use it then, and the process
// still ends as usual.
static void *own_and_end(void *unused) {
    (void)unused;
    expect(TB_OK, init(TB_INIT_VSYNC), __LINE__);
    left_half = create_left_half();
    (void)play(200);
    return NULL;
}

static void test_owner_gone(void) {
    pthread_t owner;
    CHECK(pthread_create(&owner, NULL, own_and_end, NULL) == 0);
    CHECK(pthread_join(owner, NULL) == 0);
    call_all_refused(TB_ERR_THREAD, TB_ERR_THREAD);
    on_other_thread(TB_ERR_THREAD);
}

static const struct {
    const char *name;
    void (*run)(void);
} cases[] = {
    {"vsync", test_vsync},           {"no_vsync", test_no_vsync},     {"headless", test_headless},
    {"no_sound", test_no_sound},     {"no_shaders", test_no_shaders}, {"random", test_random},
    {"owner_gone", test_owner_gone},
};

int main(int argc, char **argv) {
    CHECK(argc == 3 || argc == 4); // SHADER_DIR OUTPUT_DIR [CASE]
    shader_dir = argv[1];
    if (argc == 4) {
        for (size_t i = 0; i < COUNT(cases); i++) {
            if (strcmp(cases[i].name, argv[3]) == 0) {
                alarm(CASE_SECONDS);
                cases[i].run();
                printf("    %s: slowest call %.0f ms\n", cases[i].name, slowest);
                return 0;
            }
        }
        return 2;
    }
    int failed = 0;
    for (size_t i = 0; i < COUNT(cases); i++) {
        const pid_t child = fork();
        CHECK(child >= 0);
        if (child == 0) {
            if (cases[i].run == test_owner_gone) {
                setenv("ASAN_OPTIONS", "detect_leaks=0", 1); // nobody can free anything there
            }
            execl("/proc/self/exe", argv[0], argv[1], argv[2], cases[i].name, (char *)NULL);
            _exit(127);
        }
        int status = 0;
        CHECK(waitpid(child, &status, 0) == child);
        if (status != 0) {
            failed++;
            printf("    %s FAILED: %s %d\n", cases[i].name, WIFSIGNALED(status) ? "signal" : "status",
                   WIFSIGNALED(status) ? WTERMSIG(status) : WEXITSTATUS(status));
            fflush(stdout);
        }
    }
    printf("whole_test: %s\n", failed ? "FAILED" : "passed");
    return failed != 0;
}
