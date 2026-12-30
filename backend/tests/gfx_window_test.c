// link: -Wl,--wrap=SDL_GetWindowFlags
//
// A window for a few seconds: draws, resizes from inside and outside, minimises, hides, restores, and
// shuts down, with and without vsync. No call may take long, whatever the compositor does. It needs
// sway, which tools/offscreen provides.
//
// What compositors do with a window that nobody sees differs, and both ways have to work:
//   - sway 1.12 has no wp_fifo_v1, tells nobody that a window is on a workspace that isn't shown, and
//     then sends no frame callbacks. With a FIFO swapchain, vkQueuePresentKHR never returned there.
//   - Hyprland 0.57 has wp_fifo_v1 and suspends such a window, which SDL reports as occluded.
// Both ignore a request to minimise, and leave the window as it is.
#include "gfx_support.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define TITLE "tb gfx test"
#define SLOWEST_MS 600.0 // a frame may wait for the compositor three times, 100 ms each

static bool hide_flags; // pretend that SDL hasn't noticed yet that the window is hidden

SDL_WindowFlags __real_SDL_GetWindowFlags(SDL_Window *window);
SDL_WindowFlags __wrap_SDL_GetWindowFlags(SDL_Window *window);
SDL_WindowFlags __wrap_SDL_GetWindowFlags(SDL_Window *window) {
    return hide_flags ? 0 : __real_SDL_GetWindowFlags(window);
}

static SDL_Window *window;
static int32_t cube;
static Image reference; // the scene, drawn without a window
static double slowest_ms;
static bool waits;           // call tb_gfx_frame_wait before each frame
static double drawing_ms;    // of tb_gfx_frame alone, in all frames that were presented
static int drawn;

static double now_ms(void) {
    return (double)SDL_GetTicksNS() / 1e6;
}

static void poll_window(void) {
    SDL_Event event;
    while (SDL_PollEvent(&event)) {
        if (event.type >= SDL_EVENT_WINDOW_FIRST && event.type <= SDL_EVENT_WINDOW_LAST) {
            tb_gfx_window_changed();
        }
    }
}

static TbScene make_scene(TbCamera *camera, TbDraw *draws, uint32_t width, uint32_t height, int32_t extra) {
    static const TbLineVertex lines[] = {{{4, 2, 1.5f}, {1, 1, 0, 1}}, {{4, -2, 1.5f}, {1, 1, 0, 1}}};
    static const TbQuad quads[] = {{.x = 10, .y = 10, .w = 50, .h = 20, .colour = {1, 0, 0, 0.5f}}};
    *camera = camera_create(width, height);
    draws[0] = draw_at(cube, (float[]){1, 1, 1}, (float[]){4, 0, -1.5f}, (float[]){0.2f, 0.5f, 1, 1});
    draws[1] = draw_at(extra, (float[]){1, 1, 1}, (float[]){6, 3, 0}, (float[]){1, 1, 1, 1});
    return (TbScene){camera, draws, extra ? 2 : 1, lines, 2, quads, 1, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
}

// Also destroys a mesh in each frame while the GPU still draws it.
static int32_t frame(void) {
    if (waits) {
        double begin = now_ms();
        int32_t waited = tb_gfx_frame_wait();
        CHECK(waited == TB_OK || waited == TB_SKIPPED);
        CHECK(now_ms() - begin < SLOWEST_MS);
    }
    poll_window();
    int width = 0, height = 0;
    SDL_GetWindowSizeInPixels(window, &width, &height);
    int32_t extra = square_create((float[]){1, 0, 0, 1});
    CHECK(extra > 0);
    TbCamera camera;
    TbDraw draws[2];
    TbScene scene = make_scene(&camera, draws, (uint32_t)width, (uint32_t)height, extra);
    double start = now_ms();
    int32_t code = tb_gfx_frame(&scene);
    double took = now_ms() - start;
    slowest_ms = took > slowest_ms ? took : slowest_ms;
    CHECK(took < SLOWEST_MS);
    if (code == TB_OK) {
        drawing_ms += took;
        drawn++;
    }
    CHECK(code == TB_OK || code == TB_SKIPPED);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(extra));
    return code;
}

static int frames_for(double ms) { // how many were presented
    int shown = 0;
    for (double end = now_ms() + ms; now_ms() < end;) {
        if (frame() == TB_OK) {
            shown++;
        } else {
            SDL_Delay(2);
        }
    }
    return shown;
}

static void wait_for_frames(void) { // after something that may take the compositor a while
    int shown = 0;
    for (double end = now_ms() + 3000; shown < 5 && now_ms() < end;) {
        shown += frame() == TB_OK;
    }
    CHECK(shown == 5);
}

static void draw_offscreen(Image *image) {
    TbCamera camera;
    TbDraw draws[2];
    TbScene scene = make_scene(&camera, draws, image->width, image->height, 0);
    double start = now_ms();
    CHECK_CODE(TB_OK, tb_gfx_offscreen(image->width, image->height, &scene, image->rgba));
    CHECK(now_ms() - start < 2000);
}

static void check_offscreen(void) {
    Image image = image_create(reference.width, reference.height);
    draw_offscreen(&image);
    CHECK(memcmp(image.rgba, reference.rgba, (size_t)image.width * image.height * 4) == 0);
    free(image.rgba);
}

static void check_size(void) {
    TbStats stats = {0};
    int width = 0, height = 0;
    CHECK(SDL_GetWindowSizeInPixels(window, &width, &height));
    tb_gfx_stats(&stats);
    CHECK(stats.width == (uint32_t)width && stats.height == (uint32_t)height);
}

// SDL_SetWindowSize is enough on sway. On Hyprland it does nothing, even if the window isn't resizable,
// but Hyprland follows a change of the limits.
static void set_size(int width, int height) {
    CHECK(SDL_SetWindowMinimumSize(window, 0, 0));
    CHECK(SDL_SetWindowMaximumSize(window, width, height));
    CHECK(SDL_SetWindowMinimumSize(window, width, height));
    CHECK(SDL_SetWindowSize(window, width, height));
}

static void resize(int width, int height) {
    TbStats before = {0}, after = {0};
    tb_gfx_stats(&before);
    set_size(width, height);
    SDL_SyncWindow(window);
    for (int i = 0; i < 100 && after.width != (uint32_t)width; i++) {
        (void)frame();
        SDL_Delay(5);
        tb_gfx_stats(&after);
    }
    CHECK(after.width == (uint32_t)width && after.height == (uint32_t)height);
    CHECK(after.swapchains_created > before.swapchains_created);
    check_size();
}

static void sway(const char *command) {
    char line[512];
    snprintf(line, sizeof line, "swaymsg -q '[title=\"^" TITLE "$\"] %s'", command);
    CHECK(system(line) == 0);
}

// Another program resizes the window, as a user or a tiling compositor would.
static void resize_from_outside(int width, int height) {
    CHECK(SDL_SetWindowMinimumSize(window, 0, 0) && SDL_SetWindowMaximumSize(window, 0, 0));
    (void)frame();
    SDL_SyncWindow(window);
    char command[64];
    snprintf(command, sizeof command, "border none, resize set %d %d", width, height);
    sway(command);
    TbStats stats = {0};
    for (int i = 0; i < 100 && stats.width != (uint32_t)width; i++) {
        (void)frame();
        SDL_Delay(5);
        tb_gfx_stats(&stats);
    }
    CHECK(stats.width == (uint32_t)width && stats.height == (uint32_t)height);
    check_size();
}

static void run(const char *shader_dir, uint32_t flags) {
    TbConfig config = {.width = 480, .height = 270, .flags = TB_INIT_VALIDATION | flags, .audio_rate = 48000};
    window = SDL_CreateWindow(TITLE, 480, 270, SDL_WINDOW_VULKAN | SDL_WINDOW_RESIZABLE | SDL_WINDOW_HIDDEN);
    CHECK(window != NULL);
    set_size(480, 270); // so that it floats
    CHECK(SDL_ShowWindow(window));
    SDL_SyncWindow(window);
    CHECK_CODE(TB_OK, tb_gfx_init(window, &config, shader_dir));
    TbStats stats = {0};
    tb_gfx_stats(&stats);
    CHECK(stats.swapchains_created == 1);
    cube = cube_create();
    CHECK(cube > 0);
    slowest_ms = 0;

    wait_for_frames();
    double start = now_ms();
    int shown = frames_for(500);
    printf("flags %u: %.0f frames per second", flags, shown * 1000.0 / (now_ms() - start));
    // The output has 60 Hz. Vsync neither misses refreshes nor draws frames that nobody sees.
    CHECK(flags & TB_INIT_VSYNC ? shown >= 27 && shown <= 33 : shown > 60);
    check_size();
    check_offscreen();
    resize(640, 360);
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_HIGH, 60));
    resize(300, 500);
    resize_from_outside(700, 400);
    resize_from_outside(420, 260);
    for (int i = 0; i < 40; i++) { // a drag of the window's edge
        set_size(300 + i * 5, 200 + i * 3);
        (void)frame();
    }
    SDL_SyncWindow(window);
    wait_for_frames();
    check_size();

    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_AUTO, 0));
    CHECK(SDL_MinimizeWindow(window));
    SDL_SyncWindow(window);
    shown = frames_for(400);
    printf(", minimised: %d", shown);
    check_offscreen();
    CHECK(SDL_RestoreWindow(window));
    SDL_SyncWindow(window);
    wait_for_frames();

    // The quality "photo" is made beside the frames, which `slowest_ms` checks, and until then the old one stays in use.
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_PHOTO, 100));
    frames_for(50);
    // Whoever quits meanwhile doesn't wait for all of it, and it can begin anew.
    start = now_ms();
    tb_gfx_photo_abandon();
    printf(", photo given up in %.0f ms", now_ms() - start);
    CHECK(now_ms() - start < 2000 && !tb_gfx_photo_has_failed());
    start = now_ms();
    tb_gfx_stats(&stats);
    while (stats.quality != TB_QUALITY_PHOTO && now_ms() - start < 20000) {
        frames_for(50);
        tb_gfx_stats(&stats);
        CHECK(!stats.lacks_memory);
    }
    CHECK(stats.quality == TB_QUALITY_PHOTO);
    printf(", photo after %.0f ms", now_ms() - start);
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_AUTO, 0));
    frames_for(50);

    CHECK(SDL_HideWindow(window));
    SDL_SyncWindow(window);
    CHECK(frames_for(200) == 0);
    check_offscreen();
    CHECK(SDL_ShowWindow(window));
    wait_for_frames();
    check_size();
    for (int round = 0; round < 2; round++) { // The second time, it stays hidden.
        hide_flags = round > 0;               // also if the compositor told SDL, rely on timeouts alone
        sway("move container to workspace 7");
        frames_for(300);
        double from = now_ms();
        shown = frames_for(700);
        printf(", other workspace: %d", shown);
        // With vsync, every other call finds out by a timeout that nobody sees the frames.
        CHECK(!(flags & TB_INIT_VSYNC) || shown <= (now_ms() - from) / 100 + 1);
        check_offscreen();
        tb_gfx.chain_stale = true; // also replace the swapchain while hidden
        frames_for(300);
        check_offscreen();
        if (round == 0) {
            sway("move container to workspace 1");
            wait_for_frames();
            resize_from_outside(480, 270);
            start = now_ms();
            shown = frames_for(500);
            CHECK(!(flags & TB_INIT_VSYNC) || (shown >= 27 && shown <= 33));
        }
    }
    hide_flags = false;
    printf(", slowest call %.0f ms\n", slowest_ms);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(cube));
    start = now_ms();
    tb_gfx_shutdown(); // while the window is hidden
    printf("  the shutdown took %.0f ms\n", now_ms() - start);
    CHECK(now_ms() - start < 3000);
    CHECK(validation_errors() == 0);
    SDL_DestroyWindow(window);
}

// Each run has a process of its own, as the game opens the graphics card once. NVIDIA's driver 620.85.02 takes 12 s in
// vkDestroyDevice for the third device that a process opens and closes, if that one drew without vsync, whatever flags,
// clock or quality it had. In the first and the second one, the same run takes 0.04 to 0.08 s. The driver spins there.
static int run_all(char **argv) {
    static const char *const names[] = {"vsync", "fast", "vsync-waits", "fast-waits"};
    for (int i = 0; i < 4; i++) {
        char line[1024];
        // The first one is as for a new player: NVIDIA's driver has none of the shaders on the disk.
        const char *const fresh = i == 0 ? "__GL_SHADER_DISK_CACHE=0" : "";
        int length = snprintf(line, sizeof line, "%s exec '%s' '%s' '%s' %s", fresh, argv[0], argv[1], argv[2], names[i]);
        CHECK(length > 0 && length < (int)sizeof line);
        fflush(stdout);
        CHECK(system(line) == 0);
    }
    puts("gfx_window_test: passed");
    return 0;
}

int main(int argc, char **argv) {
    CHECK(argc == 3 || argc == 4);
    if (argc == 3) {
        return run_all(argv);
    }
    const bool vsync = strncmp(argv[3], "vsync", 5) == 0;
    waits = strstr(argv[3], "waits") != NULL;
    CHECK(SDL_Init(SDL_INIT_VIDEO));
    TbConfig config = {.width = 1, .height = 1, .flags = TB_INIT_HEADLESS | TB_INIT_VALIDATION, .audio_rate = 48000};
    CHECK_CODE(TB_OK, tb_gfx_init(NULL, &config, argv[1]));
    reference = image_create(480, 270);
    cube = cube_create();
    CHECK(cube > 0);
    draw_offscreen(&reference);
    image_save(&reference, argv[2], "reference");
    tb_gfx_shutdown();

    run(argv[1], vsync ? TB_INIT_VSYNC : 0);
    if (vsync && waits) {
        // The waiting is done before, so that input read in between is fresh.
        printf("  after tb_gfx_frame_wait, a frame takes %.2f ms on average\n", drawing_ms / drawn);
        CHECK(drawing_ms / drawn < 4);
    }
    free(reference.rgba);
    SDL_Quit();
    return 0;
}
