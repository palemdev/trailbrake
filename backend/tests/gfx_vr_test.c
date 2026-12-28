// link: -ldl
//
// The way to a headset, against the made-up one of vr_runtime.c: it is found, drawn for, taken off, centred, lost and
// left, and hangs, and through all of it the window goes on and no call takes long. It never touches a real headset.
//
// Each case is a process of its own, since OpenXR's loader and NVIDIA's driver want only one start in each. If Khronos's
// checking layer is installed, every call goes through it too.
#define _GNU_SOURCE
#include "gfx_support.h"
#include "vr_runtime.h"
#include <dlfcn.h>
#include <math.h>
#include <openxr/openxr.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

#define COUNT(array) (int)(sizeof(array) / sizeof *(array))
#define TITLE "tb vr test"
#define SLOWEST_MS 900.0 // for a wait and a frame, with sanitizers and other tests beside it
#define LAYER "/usr/share/openxr/1/api_layers/explicit.d/XrApiLayer_core_validation.json"
#define YAW 0.5f // of the head in the player's room

static const char *shader_dir, *out_dir;
static const char *name; // of the case
static Made *made;
static SDL_Window *window;
static int32_t square;
static TbHeadset headset;
static TbVrState state;
static TbVrEye eyes[TB_EYES];
static uint64_t period_ns; // as it was known while a frame was under way
static double slowest_ms;
static char report[512]; // of Khronos's layer

static double now_ms(void) {
    return (double)SDL_GetTicksNS() / 1e6;
}

static void near(const float *found, const float *wanted, int count, const char *what) {
    for (int i = 0; i < count; i++) {
        if (!(fabsf(found[i] - wanted[i]) < 1e-3f)) {
            fprintf(stderr, "%s: number %d is %f instead of %f\n", what, i, (double)found[i], (double)wanted[i]);
            CHECK(false);
        }
    }
}

static TbScene scene_create(TbCamera *camera, TbDraw *draw, uint32_t width, uint32_t height) {
    static const TbQuad quads[] = {{.x = 10, .y = 20, .w = 100, .h = 50, .colour = {0, 1, 0, 1}},
                                   {.x = 10, .y = 100, .w = 100, .h = 50, .colour = {0, 0, 1, 0.5f}}};
    *camera = camera_create(width, height);
    memcpy(camera->clear_colour, (float[]){0.1f, 0.1f, 0.1f, 1}, 16);
    *draw = draw_at(square, (float[]){1, 0.4f, 0.4f}, (float[]){1.5f, 0, 0}, (float[]){1, 0, 0, 1});
    return (TbScene){camera, draw, 1, NULL, 0, quads, 2, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
}

// One turn of the game's loop. TB_OK if the headset or else the window got an image.
static int32_t turn(void) {
    const double start = now_ms();
    const int32_t waited = tb_gfx_frame_wait();
    CHECK(waited == TB_OK || waited == TB_SKIPPED);
    SDL_Event event;
    while (SDL_PollEvent(&event)) {
        if (event.type >= SDL_EVENT_WINDOW_FIRST && event.type <= SDL_EVENT_WINDOW_LAST) {
            tb_gfx_window_changed();
        }
    }
    tb_vr_state_get(&state);
    period_ns = state.has_frame ? state.period_ns : period_ns;
    const bool draws = state.has_frame && tb_vr_eyes_get(eyes) == TB_OK;
    int width = 0, height = 0;
    SDL_GetWindowSizeInPixels(window, &width, &height);
    TbCamera camera;
    TbDraw draw;
    TbScene scene = scene_create(&camera, &draw, draws ? MADE_WIDTH : (uint32_t)width, draws ? MADE_HEIGHT : (uint32_t)height);
    if (draws) {
        for (int i = 0; i < 2; i++) { // each eye a bit to its side
            TbCamera eye = camera_create(MADE_WIDTH, MADE_HEIGHT);
            memcpy(headset.eyes[i].view_projection, eye.view_projection, sizeof eye.view_projection);
            headset.eyes[i].view_projection[12] += i == 0 ? 0.2f : -0.2f;
        }
        scene.headset = &headset;
    }
    const int32_t code = tb_gfx_frame(&scene);
    CHECK(code == TB_OK || code == TB_SKIPPED);
    const double took = now_ms() - start;
    slowest_ms = took > slowest_ms ? took : slowest_ms;
    CHECK(took < SLOWEST_MS);
    tb_vr_state_get(&state);
    return code;
}

// Goes on until `condition` holds, and fails if it takes too long.
#define UNTIL(condition)                                                                                                      \
    do {                                                                                                                      \
        const double end_ = now_ms() + 8000;                                                                                  \
        while (!(condition)) {                                                                                                \
            if (now_ms() > end_) {                                                                                            \
                fprintf(stderr, "%s: never came: %s (state %u, why %u, %d full, %d empty)\n", name, #condition, state.state,  \
                        state.why, atomic_load(&made->full), atomic_load(&made->empty));                                      \
                CHECK(false);                                                                                                 \
            }                                                                                                                 \
            (void)turn();                                                                                                     \
        }                                                                                                                     \
    } while (0)

static void more(atomic_int *counter, int by) {
    const int from = atomic_load(counter);
    UNTIL(atomic_load(counter) >= from + by);
}

static uint64_t presented(void) {
    TbStats stats = {0};
    tb_gfx_stats(&stats);
    return stats.frames;
}

static void window_goes_on(void) {
    const uint64_t from = presented();
    UNTIL(presented() >= from + 5);
}

static void start(uint32_t wanted_why) {
    CHECK(SDL_Init(SDL_INIT_VIDEO));
    window = SDL_CreateWindow(TITLE, 480, 270, SDL_WINDOW_VULKAN);
    CHECK(window != NULL);
    const TbConfig config = {.width = 480, .height = 270, .flags = TB_INIT_VR | TB_INIT_VALIDATION, .audio_rate = 48000};
    CHECK_CODE(TB_OK, tb_gfx_init(window, &config, shader_dir));
    square = square_create((float[]){1, 1, 1, 1});
    CHECK(square > 0);
    // 1 m ahead of the seat, 0.8 m by 0.6 m, its middle 0.2 m below the eyes.
    headset = (TbHeadset){.pane_width = 400, .pane_height = 300};
    memcpy(headset.pane, (float[16]){0, -0.8f, 0, 0, 0, 0, -0.6f, 0, 0, 0, 0, 0, 1, 0.4f, 0.1f, 1}, sizeof headset.pane);
    memcpy(headset.seat, (float[16]){1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1}, sizeof headset.seat);
    tb_vr_state_get(&state);
    CHECK(state.why == wanted_why);
    CHECK(state.state == (wanted_why == TB_VR_WHY_NOT ? TB_VR_ASLEEP : TB_VR_NONE));
}

// Khronos's layer writes down each call that isn't valid.
static void check_report(void) {
    FILE *file = fopen(report, "r");
    if (!file) {
        CHECK(access(LAYER, F_OK) != 0 || strncmp(name, "no-", 3) == 0); // it may never have got as far as the layer
        return;
    }
    char line[2048];
    bool is_clean = true;
    while (fgets(line, sizeof line, file)) {
        if (!strstr(line, "VALID_DEBUG") && (strstr(line, "VUID") || strstr(line, "ERROR"))) {
            fprintf(stderr, "%s: %s", name, line);
            is_clean = false;
        }
    }
    fclose(file);
    CHECK(is_clean);
}

// `is_clean`: the software of the headset is still there, so nothing of it may be left.
static void stop(bool is_clean) {
    const bool is_left = state.state == TB_VR_LOST && !atomic_load(&made->wait_hangs);
    if (is_left) {
        made->clean();
    }
    const double from = now_ms();
    tb_gfx_shutdown();
    CHECK(now_ms() - from < 4000);
    if (is_left) {
        made->end(); // so that the checker for leaks finds only what is ours
    }
    CHECK(atomic_load(&made->mistakes) == 0);
    CHECK(validation_errors() == 0);
    if (is_clean) {
        CHECK(atomic_load(&made->instances) == 0 && atomic_load(&made->sessions) == 0 && atomic_load(&made->swapchains) == 0);
    }
    check_report();
    SDL_DestroyWindow(window);
    SDL_Quit();
}

static void put_on(void) {
    made->state(XR_SESSION_STATE_READY);
    UNTIL(atomic_load(&made->is_running));
    made->presence(true);
    made->state(XR_SESSION_STATE_VISIBLE);
    made->state(XR_SESSION_STATE_FOCUSED);
    UNTIL(state.state == TB_VR_IN_USE);
    more(&made->full, 3);
}

// ---- Cases -----------------------------------------------------------------------------------

static const uint8_t *pixel(const MadePicture *picture, uint32_t x, uint32_t y) {
    return &picture->rgba[(y * picture->width + x) * 4];
}

// The eyes got what the same scene gives without a window, each its own, and the pane display and nothing else.
static void check_pictures(void) {
    Image both = image_create(2 * MADE_WIDTH, MADE_HEIGHT);
    TbCamera camera;
    TbDraw draw;
    TbScene scene = scene_create(&camera, &draw, MADE_WIDTH, MADE_HEIGHT);
    scene.quads = NULL;
    scene.quad_count = 0;
    scene.headset = &headset;
    CHECK_CODE(TB_OK, tb_gfx_offscreen(both.width, both.height, &scene, both.rgba));
    for (uint32_t i = 0; i < 2; i++) {
        const MadePicture *picture = &made->pictures[i];
        CHECK(picture->width == MADE_WIDTH && picture->height == MADE_HEIGHT);
        const Image image = {picture->width, picture->height, picture->rgba};
        image_save(&image, out_dir, i == 0 ? "left" : "right");
        size_t differ = 0;
        for (uint32_t y = 0; y < MADE_HEIGHT; y++) {
            for (uint32_t x = 0; x < MADE_WIDTH; x++) {
                differ += memcmp(pixel(picture, x, y), &both.rgba[(y * both.width + i * MADE_WIDTH + x) * 4], 3) != 0;
            }
        }
        if (differ) {
            fprintf(stderr, "eye %u: %zu pixels differ\n", i, differ);
        }
        CHECK(differ == 0);
    }
    free(both.rgba);
    const MadePicture *pane = &made->pictures[MADE_PANE_AT];
    CHECK(made->has_pane && pane->width == headset.pane_width && pane->height == headset.pane_height);
    CHECK(memcmp(pixel(pane, 300, 200), (uint8_t[4]){0, 0, 0, 0}, 4) == 0);
    CHECK(memcmp(pixel(pane, 50, 40), (uint8_t[4]){0, 255, 0, 255}, 4) == 0);
    const uint8_t *half = pixel(pane, 50, 120); // its colour is multiplied by its alpha
    CHECK(half[0] == 0 && half[1] == 0 && abs(half[2] - srgb(0.5f)) <= 1 && abs(half[3] - 128) <= 1);
}

// The window shows the red square of the left eye, and the pane's green over it.
static bool window_is_right(void) {
    char path[600], command[700];
    snprintf(path, sizeof path, "%s/%s-window.ppm", out_dir, name);
    snprintf(command, sizeof command, "swaymsg -q '[title=\"^" TITLE "$\"] fullscreen enable' && sleep 0.3");
    // The window has to be drawn meanwhile.
    const pid_t child = fork();
    if (child == 0) {
        execl("/bin/sh", "sh", "-c", command, (char *)NULL);
        _exit(1);
    }
    int status = 0;
    UNTIL(waitpid(child, &status, WNOHANG) == child);
    CHECK(status == 0);
    more(&made->full, 20);
    snprintf(command, sizeof command, "grim -t ppm '%s'", path);
    CHECK(system(command) == 0);
    FILE *file = fopen(path, "rb");
    int width = 0, height = 0;
    CHECK(file && fscanf(file, "P6 %d %d 255", &width, &height) == 2 && fgetc(file) != EOF);
    size_t red = 0, green = 0;
    for (int i = 0; i < width * height; i++) {
        uint8_t rgb[3];
        CHECK(fread(rgb, 1, 3, file) == 3);
        red += rgb[0] > 120 && rgb[1] < 90 && rgb[2] < 90;
        green += rgb[1] > 230 && rgb[0] < 30 && rgb[2] < 30;
    }
    fclose(file);
    // The pane, 400 x 300, fills the height, so its green, 100 x 50, is 25 / 6 % of 4 / 3 of the height squared.
    const double wanted = 100.0 * 50 * height * height / (300.0 * 300);
    printf("the window: %zu red pixels, %zu green, %.0f calculated\n", red, green, wanted);
    return red > 1000 && fabs((double)green - wanted) < 0.03 * wanted;
}

// The window of another case that opens meanwhile ends the fullscreen, so then it looks once more.
static void check_window(void) {
    int tries = 0;
    while (!window_is_right()) {
        CHECK(++tries < 6);
    }
}

static void drive(void) {
    start(TB_VR_WHY_NOT);
    CHECK(state.eye_width == MADE_WIDTH && state.eye_height == MADE_HEIGHT);
    // Before the headset wants images, the window goes on without it.
    window_goes_on();
    CHECK(state.state == TB_VR_ASLEEP && atomic_load(&made->waited) == 0);

    // Lying on the table: it wants images and knows no eyes, although it says so.
    atomic_store(&made->is_blind, true);
    made->state(XR_SESSION_STATE_READY);
    more(&made->empty, 3);
    CHECK(state.state == TB_VR_UNSEEN);
    made->state(XR_SESSION_STATE_VISIBLE);
    UNTIL(state.state == TB_VR_UNWORN);
    more(&made->empty, 3);
    CHECK(atomic_load(&made->full) == 0);
    atomic_store(&made->is_blind, false);
    made->presence(true);
    UNTIL(state.state == TB_VR_BEHIND);
    made->state(XR_SESSION_STATE_FOCUSED);
    UNTIL(state.state == TB_VR_IN_USE);
    more(&made->full, 5);
    CHECK(period_ns == MADE_PERIOD_NS);

    // Where the eyes are, first in the middle of the headset's own space.
    const float sides[] = {tanf(0.8f), tanf(0.7f), tanf(0.75f), tanf(0.85f)};
    const float half = made->apart / 2, c = cosf(YAW), s = sinf(YAW);
    near(eyes[0].sides, sides, 4, "sides");
    near(eyes[0].place, (float[]){0.3f - half * s, -0.1f + half * c, 1.2f}, 3, "left eye");
    near(eyes[1].place, (float[]){0.3f + half * s, -0.1f - half * c, 1.2f}, 3, "right eye");
    near(eyes[0].turn, (float[]){0, 0, sinf(YAW / 2), cosf(YAW / 2)}, 4, "turn");
    near(made->pane_at, (float[]){0, -0.2f, -1}, 3, "pane");
    // Then from the seat. While the eyes are unknown, they stay where they were.
    atomic_store(&made->is_lost, true);
    more(&made->full, 2);
    CHECK_CODE(TB_OK, tb_vr_centre_view());
    more(&made->full, 2);
    CHECK(eyes[0].place[2] > 1);
    atomic_store(&made->is_lost, false);
    UNTIL(fabsf(eyes[0].place[2]) < 0.1f);
    more(&made->full, 1);
    near(eyes[0].place, (float[]){0, half, 0}, 3, "left eye, centred");
    near(eyes[1].place, (float[]){0, -half, 0}, 3, "right eye, centred");
    near(eyes[0].turn, (float[]){0, 0, 0, 1}, 4, "turn, centred");
    near(made->pane_at, (float[]){0.1f - s, 1.2f - 0.2f, -0.3f - c}, 3, "pane, centred");
    near(made->pane_turn, (float[]){0, sinf(YAW / 2), 0, cosf(YAW / 2)}, 4, "pane's turn");
    near(made->pane_size, (float[]){0.8f, 0.6f}, 2, "pane's size");
    // The head goes 0.2 m ahead, 0.1 m up, and nods by 0.3.
    memcpy(made->head, (float[]){0.1f - 0.2f * s, 1.3f, -0.3f - 0.2f * c}, 12);
    memcpy(made->turn, (float[]){-sinf(0.15f) * cosf(YAW / 2), sinf(YAW / 2) * cosf(0.15f), sinf(0.15f) * sinf(YAW / 2),
                                 cosf(0.15f) * cosf(YAW / 2)}, 16);
    UNTIL(eyes[0].place[0] > 0.1f);
    more(&made->full, 1);
    near(eyes[0].place, (float[]){0.2f, half, 0.1f}, 3, "left eye, moved");
    near(eyes[0].turn, (float[]){0, sinf(0.15f), 0, cosf(0.15f)}, 4, "turn, moved"); // around y, down is positive

    check_pictures();
    check_window();

    // Other settings, and another pane.
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_LOW, 70));
    headset.pane_width = 600;
    more(&made->full, 3);
    CHECK(made->pictures[MADE_PANE_AT].width == 600);
    headset.pane_width = 400;
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_MEDIUM, 100));
    more(&made->full, 3);
    check_pictures();

    // Taken off, under a menu, and shown to nobody.
    made->presence(false);
    UNTIL(state.state == TB_VR_UNWORN);
    made->presence(true);
    made->state(XR_SESSION_STATE_VISIBLE);
    UNTIL(state.state == TB_VR_BEHIND);
    more(&made->full, 2);
    atomic_store(&made->is_hidden, true);
    made->state(XR_SESSION_STATE_SYNCHRONIZED);
    UNTIL(state.state == TB_VR_UNSEEN);
    window_goes_on();
    atomic_store(&made->is_hidden, false);
    made->state(XR_SESSION_STATE_VISIBLE);
    made->state(XR_SESSION_STATE_FOCUSED);
    more(&made->full, 2);

    // An image that isn't free for a while, of the left eye, the right one and the pane. The swapchains are 1 to 5: two
    // panes were replaced since.
    for (int i = 1; i <= 5; i += i == 2 ? 3 : 1) {
        atomic_store(&made->stuck, i);
        const int full = atomic_load(&made->full);
        more(&made->empty, 2);
        CHECK(atomic_load(&made->full) <= full + 1);
        atomic_store(&made->stuck, 0);
        more(&made->full, 2);
    }
    atomic_store(&made->end_fails, 5); // too few to give up
    more(&made->full, 2);
    CHECK(state.state == TB_VR_IN_USE);

    // The headset's own button brings its space to the head, so ours is gone.
    made->recentred();
    UNTIL(eyes[0].place[2] > 1);

    // It goes to sleep, and comes back.
    for (int i = 0; i < 2; i++) {
        made->state(XR_SESSION_STATE_STOPPING);
        UNTIL(!atomic_load(&made->is_running));
        window_goes_on();
        CHECK(state.state == TB_VR_ASLEEP);
        put_on();
    }
    check_pictures();
    made->state(XR_SESSION_STATE_STOPPING);
    UNTIL(!atomic_load(&made->is_running));
    made->state(XR_SESSION_STATE_IDLE);
    made->state(XR_SESSION_STATE_EXITING);
    UNTIL(state.state == TB_VR_ENDED);
    CHECK_CODE(TB_ERR_STATE, tb_vr_centre_view());
    window_goes_on();
    stop(true);
}

static void leave(void) { // in the middle of it
    start(TB_VR_WHY_NOT);
    put_on();
    CHECK_CODE(TB_OK, tb_gfx_frame_wait());
    stop(true);
}

static void plain(void) { // software that can say little, and has one format only
    made->no_presence = strcmp(name, "no-presence") == 0;
    made->cannot_tell_presence = !made->no_presence;
    made->only_bgra = true;
    start(TB_VR_WHY_NOT);
    made->state(XR_SESSION_STATE_READY);
    UNTIL(atomic_load(&made->is_running));
    made->state(XR_SESSION_STATE_VISIBLE);
    UNTIL(state.state == TB_VR_UNWORN);
    made->state(XR_SESSION_STATE_FOCUSED);
    UNTIL(state.state == TB_VR_IN_USE);
    more(&made->full, 2);
    check_pictures();
    stop(true);
}

static void missing(uint32_t why) {
    start(why);
    window_goes_on();
    CHECK(state.state == TB_VR_NONE && state.why == why);
    CHECK_CODE(TB_ERR_STATE, tb_vr_centre_view());
    stop(true);
}

static void no_software(void) {
    made->no_software = true;
    missing(TB_VR_WHY_NO_SOFTWARE);
}

static void no_manifest(void) { // as tools/offscreen has it
    CHECK(setenv("XR_RUNTIME_JSON", "/dev/null", 1) == 0);
    missing(TB_VR_WHY_NO_SOFTWARE);
}

static void no_headset(void) {
    made->no_headset = true;
    missing(TB_VR_WHY_NO_HEADSET);
}

static void no_time(void) {
    made->no_time = true;
    missing(TB_VR_WHY_LACKS);
}

static void no_device(void) {
    made->no_vulkan_device = true;
    missing(TB_VR_WHY_GRAPHICS);
}

static void no_session(void) {
    made->no_session = true;
    missing(TB_VR_WHY_GRAPHICS);
}

static void no_answer(void) {
    tb_vr_limits.answer_ms = 200;
    atomic_store(&made->create_hangs, true);
    start(TB_VR_WHY_NO_ANSWER);
    window_goes_on();
    atomic_store(&made->create_hangs, false); // too late: nobody waits for it any more
    while (atomic_load(&made->instances) == 0) {
        SDL_Delay(1);
    }
    window_goes_on();
    CHECK(state.state == TB_VR_NONE && state.why == TB_VR_WHY_NO_ANSWER);
    stop(false);
}

static void lost(void) {
    start(TB_VR_WHY_NOT);
    put_on();
    if (strcmp(name, "session-lost") == 0) {
        made->state(XR_SESSION_STATE_LOSS_PENDING);
    } else if (strcmp(name, "instance-lost") == 0) {
        made->loss();
    } else if (strcmp(name, "gone") == 0) {
        atomic_store(&made->is_gone, true);
    } else {
        atomic_store(&made->end_fails, 1000);
    }
    UNTIL(state.state == TB_VR_LOST);
    CHECK(state.why == TB_VR_WHY_LOST);
    const int waited = atomic_load(&made->waited), begun = atomic_load(&made->begun);
    window_goes_on();
    CHECK(atomic_load(&made->waited) <= waited + 1 && atomic_load(&made->begun) == begun);
    CHECK_CODE(TB_ERR_STATE, tb_vr_centre_view());
    stop(false);
}

// The pane's images are made with the first picture. Without them the game goes on in the window, as it was.
static void no_pane(void) {
    made->no_pane = true;
    start(TB_VR_WHY_NOT);
    const uint32_t quality = tb_gfx.used.quality;
    made->state(XR_SESSION_STATE_READY);
    made->state(XR_SESSION_STATE_VISIBLE);
    made->state(XR_SESSION_STATE_FOCUSED);
    made->presence(true);
    UNTIL(state.state == TB_VR_LOST);
    window_goes_on();
    CHECK(tb_gfx.used.quality == quality);
    stop(false);
}

static void hangs(void) { // as WiVRn does when the headset is switched off
    start(TB_VR_WHY_NOT);
    tb_vr_limits.lost_ms = strcmp(name, "wakes") == 0 ? 6000 : 1800;
    put_on();
    atomic_store(&made->wait_hangs, true);
    if (strcmp(name, "wakes") == 0) {
        UNTIL(state.state == TB_VR_UNSEEN);
        window_goes_on();
        atomic_store(&made->wait_hangs, false);
        UNTIL(state.state == TB_VR_IN_USE);
        more(&made->full, 3);
        stop(true);
        return;
    }
    UNTIL(state.state == TB_VR_UNSEEN);
    window_goes_on();
    if (strcmp(name, "hangs") == 0) {
        UNTIL(state.state == TB_VR_LOST);
        window_goes_on();
    }
    stop(false);
}

static const struct {
    const char *name;
    void (*run)(void);
} CASES[] = {
    {"drive", drive}, {"leave", leave}, {"no-presence", plain}, {"cannot-tell", plain}, {"no-software", no_software},
    {"no-manifest", no_manifest}, {"no-headset", no_headset}, {"no-time", no_time}, {"no-device", no_device},
    {"no-session", no_session}, {"no-answer", no_answer}, {"session-lost", lost}, {"instance-lost", lost}, {"gone", lost},
    {"fails", lost}, {"no-pane", no_pane}, {"hangs", hangs}, {"hangs-at-the-end", hangs}, {"wakes", hangs},
};

static void run_case(const char *folder, int at) {
    name = CASES[at].name;
    alarm(100);
    char path[600];
    snprintf(path, sizeof path, "%s/vr_runtime.so", folder);
    char *library = realpath(path, NULL);
    CHECK(library != NULL);
    // The loader opens the same file, so it gets the same `made`.
    void *opened = dlopen(library, RTLD_NOW);
    made = opened ? dlsym(opened, "made") : NULL;
    if (!made) {
        fprintf(stderr, "%s\n", dlerror());
        CHECK(false);
    }
    snprintf(path, sizeof path, "%s/%s.json", out_dir, name);
    FILE *manifest = fopen(path, "w");
    CHECK(manifest != NULL);
    fprintf(manifest, "{\"file_format_version\": \"1.0.0\", \"runtime\": {\"library_path\": \"%s\"}}\n", library);
    CHECK(fclose(manifest) == 0);
    free(library);
    char *full = realpath(path, NULL);
    CHECK(full && setenv("XR_RUNTIME_JSON", full, 1) == 0);
    free(full);
    snprintf(report, sizeof report, "%s/%s-openxr.txt", out_dir, name);
    (void)remove(report);
    if (access(LAYER, F_OK) == 0) {
        CHECK(setenv("XR_ENABLE_API_LAYERS", "XR_APILAYER_LUNARG_core_validation", 1) == 0);
        CHECK(setenv("XR_CORE_VALIDATION_EXPORT_TYPE", "text", 1) == 0);
        CHECK(setenv("XR_CORE_VALIDATION_FILE_NAME", report, 1) == 0);
    }
    memcpy(made->head, (float[]){0.1f, 1.2f, -0.3f}, 12);
    memcpy(made->turn, (float[]){0, sinf(YAW / 2), 0, cosf(YAW / 2)}, 16);
    made->apart = 0.064f;
    for (int i = 0; i < 2; i++) {
        memcpy(made->angles[i], (float[]){-0.8f, 0.7f, 0.75f, -0.85f}, 16);
    }
    CASES[at].run();
    printf("%s: %d frames, the slowest took %.0f ms\n", name, atomic_load(&made->full), slowest_ms);
    // What still hangs would keep the process from ending in order.
    if (atomic_load(&made->wait_hangs)) {
        fflush(NULL);
        _exit(0);
    }
}

int main(int argc, char **argv) {
    CHECK(argc == 3 || argc == 4);
    shader_dir = argv[1];
    out_dir = argv[2];
    char folder[512];
    snprintf(folder, sizeof folder, "%s", argv[0]);
    char *end = strrchr(folder, '/');
    CHECK(end != NULL);
    *end = 0;
    if (argc == 4) {
        for (int i = 0; i < COUNT(CASES); i++) {
            if (strcmp(argv[3], CASES[i].name) == 0) {
                run_case(folder, i);
                return 0;
            }
        }
        CHECK(false);
    }
    // Most of the time is spent waiting, so six at a time.
    bool passed = true;
    int running = 0;
    for (int i = 0; i < COUNT(CASES) || running > 0;) {
        if (i < COUNT(CASES) && running < 6) {
            fflush(NULL);
            const pid_t child = fork();
            CHECK(child >= 0);
            if (child == 0) {
                execl(argv[0], argv[0], argv[1], argv[2], CASES[i].name, (char *)NULL);
                _exit(1);
            }
            i++;
            running++;
            continue;
        }
        int status = 0;
        CHECK(wait(&status) > 0);
        running--;
        passed = passed && status == 0;
    }
    CHECK(passed);
    puts("gfx_vr_test: passed");
    return 0;
}
