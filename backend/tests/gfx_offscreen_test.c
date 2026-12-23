// Headless: the content of an offscreen image, refused arguments, limits, and shader files.
#include "gfx_support.h"
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define WIDTH 640u
#define HEIGHT 360u

static const TbConfig CONFIG = {
    .width = 1, .height = 1, .flags = TB_INIT_HEADLESS | TB_INIT_VALIDATION, .audio_rate = 48000};
static const float WHITE[4] = {1, 1, 1, 1};
static const float ONE[3] = {1, 1, 1};

static int32_t draw(const TbScene *scene, Image *image) {
    memset(image->rgba, 0xAA, (size_t)image->width * image->height * 4);
    return tb_gfx_offscreen(image->width, image->height, scene, image->rgba);
}

// At depth d, a point (d, y, z) lands on pixel (320 - y / d * 180, 180 - z / d * 180).
static void test_scene(const char *out_dir) {
    const float half[4] = {0.5f, 0.5f, 0.5f, 1};
    int32_t grey = square_create(half), cube = cube_create();
    CHECK(grey >= 0 && cube >= 0 && grey != cube);
    const uint8_t checker[] = {255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 0};
    int32_t texture = tb_gfx_texture_create(2, 2, checker);
    CHECK(texture > 0);

    const float orange[4] = {1, 0.5f, 0, 1}, green[4] = {0, 1, 0, 1}, blue[4] = {0, 0, 1, 1};
    TbDraw draws[] = {
        // Left: the near orange square covers part of the far green one, in either drawing order.
        draw_at(grey, ONE, (float[]){4, 4, 1.5f}, orange),                 // x 95 to 185, y 67 to 157
        draw_at(grey, (float[]){1, 3, 3}, (float[]){8, 8, 4}, green),      // x 72 to 207, y 22 to 157
        draw_at(grey, (float[]){1, 3, 3}, (float[]){8, 8, -4}, green),     // x 72 to 207, y 202 to 337
        draw_at(grey, ONE, (float[]){4, 4, -1.5f}, orange),                // x 95 to 185, y 202 to 292
        // Middle: a cube below the eye, so that its top shows.
        draw_at(cube, ONE, (float[]){4, 0, -2}, WHITE),
        // Right: a square turned by 45 degrees about y after a stretch along z.
        draw_at(grey, ONE, (float[]){4, -4, 0}, blue),
        // Behind the camera: must not appear.
        draw_at(cube, ONE, (float[]){-4, 0, 0}, WHITE),
    };
    // The local axis z becomes (1, 0, 1) and x becomes (s, 0, -s), so the normal (-1, 0, 0) becomes
    // (-s, 0, s), and its cosine with the sun is s.
    const float s = 0.70710678f;
    memcpy(draws[5].transform, (float[16]){s, 0, -s, 0, 0, 1, 0, 0, 1, 0, 1, 0, 4, -4, 0, 1}, 64);
    const TbLineVertex lines[] = {
        {{4, 2, 1.5f}, {1, 1, 0, 1}},  {{4, -2, 1.5f}, {1, 1, 0, 1}},  // seen: y = 112.5
        {{9, 1, -4.5f}, {1, 0, 1, 1}}, {{9, -1, -4.5f}, {1, 0, 1, 1}}, // hidden by the cube: y = 270
    };
    const TbQuad quads[] = {
        {.x = 10, .y = 10, .w = 50, .h = 20, .colour = {1, 0, 0, 1}},
        {.x = 250, .y = 10, .w = 50, .h = 20, .colour = {1, 1, 1, 0.5f}},
        {.x = 400, .y = 10, .w = 40, .h = 40, .u1 = 1, .v1 = 1, .colour = {1, 1, 1, 1}, .texture = texture},
        {.x = 600, .y = 340, .w = 100, .h = 100, .colour = {0, 1, 1, 1}}, // reaches over the edge
        {.x = 610, .y = 350, .w = 5, .h = 5, .colour = {0, 0, 0, 1}},     // later ones are on top
    };
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    TbScene scene = {&camera, draws, 7, lines, 4, quads, 5};
    Image image = image_create(WIDTH, HEIGHT);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_save(&image, out_dir, "scene");
    CHECK(validation_errors() == 0);

    int r0 = srgb(0.05f), g0 = srgb(0.1f), b0 = srgb(0.2f), mid = srgb(0.5f), quarter = srgb(0.25f);
    CHECK(mid == 188);
    image_expect(&image, 320, 60, r0, g0, b0, 1); // clear colour
    CHECK(image.rgba[(60 * WIDTH + 320) * 4 + 3] == 255);
    // Lit straight on: ambient + (1 - ambient) = 1. The squares are 0.5 grey.
    image_expect(&image, 140, 110, mid, quarter, 0, 1); // orange over green, drawn first
    image_expect(&image, 80, 110, 0, mid, 0, 1);
    image_expect(&image, 140, 250, mid, quarter, 0, 1); // orange over green, drawn last
    image_expect(&image, 80, 250, 0, mid, 0, 1);
    image_expect(&image, 140, 180, r0, g0, b0, 1); // between the two
    // The cube's front is at x = 3: from y = 240 down. Its top is in the shade: only ambient.
    image_expect(&image, 320, 300, 255, 255, 255, 1);
    image_expect(&image, 320, 230, quarter, quarter, quarter, 1);
    // Transforming the normal like a position would light this differently.
    image_expect(&image, 500, 180, 0, 0, srgb(0.5f * (0.25f + 0.75f * s)), 1);
    // The line is one pixel high. With 4 samples it may share its light with a neighbour.
    int yellow = 0;
    for (uint32_t y = 109; y < 116; y++) {
        const uint8_t *pixel = &image.rgba[(y * WIDTH + 320) * 4];
        yellow += pixel[0] > 150 && pixel[1] > 150 && pixel[2] < 110;
    }
    CHECK(yellow >= 1 && yellow <= 2);
    image_expect(&image, 320, 270, 255, 255, 255, 1); // in front of the hidden line
    // Quads, to the pixel.
    image_expect(&image, 10, 10, 255, 0, 0, 0);
    image_expect(&image, 59, 29, 255, 0, 0, 0);
    image_expect(&image, 9, 10, r0, g0, b0, 1);
    image_expect(&image, 60, 20, r0, g0, b0, 1);
    image_expect(&image, 59, 30, r0, g0, b0, 1);
    image_expect(&image, 270, 20, srgb(0.525f), srgb(0.55f), srgb(0.6f), 1); // blended in linear light
    image_expect(&image, 403, 13, 255, 0, 0, 0);
    image_expect(&image, 436, 13, 0, 255, 0, 0);
    image_expect(&image, 403, 46, 0, 0, 255, 0);
    image_expect(&image, 436, 46, r0, g0, b0, 1); // the transparent texel
    image_expect(&image, 639, 359, 0, 255, 255, 0);
    image_expect(&image, 612, 352, 0, 0, 0, 0);
    if (tb_gfx.samples != VK_SAMPLE_COUNT_1_BIT) {
        // The turned square has slanted edges, so some of its pixels are part covered.
        int partial = 0;
        for (uint32_t y = 100; y < 260; y++) {
            for (uint32_t x = 440; x < 600; x++) {
                const uint8_t *pixel = &image.rgba[(y * WIDTH + x) * 4];
                partial += pixel[0] > 4 && pixel[0] < r0 - 4;
            }
        }
        CHECK(partial > 20);
    }

    // The same scene again gives the same image, and other sizes work.
    Image again = image_create(WIDTH, HEIGHT);
    CHECK_CODE(TB_OK, draw(&scene, &again));
    CHECK(memcmp(image.rgba, again.rgba, (size_t)WIDTH * HEIGHT * 4) == 0);
    free(again.rgba);
    again = image_create(1, 1);
    CHECK_CODE(TB_OK, draw(&scene, &again));
    free(again.rgba);
    // An empty scene, with addresses that may not be read.
    void *nowhere = (void *)(uintptr_t)1;
    CHECK_CODE(TB_OK, draw(&(TbScene){&camera, nowhere, 0, nowhere, 0, nowhere, 0}, &image));
    image_expect(&image, 320, 300, r0, g0, b0, 1);
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(grey));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(cube));
    CHECK_CODE(TB_OK, tb_gfx_texture_destroy(texture));
    CHECK(validation_errors() == 0);
}

// How far a pixel's point on a plane across the view is from the eye, for a plane at depth d.
static float distance_at(float d, uint32_t x, uint32_t y) {
    const float across = ((float)x + 0.5f - 320) / 180, down = ((float)y + 0.5f - 180) / 180;
    return d * sqrtf(1 + across * across + down * down);
}

static void test_shadows(const char *out_dir) {
    const float half[4] = {0.5f, 0.5f, 0.5f, 1}, stained[4] = {0.9f, 0, 7, 0.5f}, far_size[3] = {1, 4, 4};
    int32_t grey = square_create(half), dark = square_create(stained); // half of a shadow's strength is its vertices'
    CHECK(grey >= 0 && dark >= 0);
    const float weak[4] = {1, 1, 1, 0.8f}, strong[4] = {0, 0, 0, 1.4f};
    TbDraw draws[] = {
        // In front of everything, but no shadow hides anything, whatever comes first.
        draw_at(dark, ONE, (float[]){5, 2, 0}, weak),        // x 212 to 284, y 144 to 216
        draw_at(dark, ONE, (float[]){5, 1, 0}, strong),      // x 248 to 320: over the half of the weak one
        draw_at(dark, ONE, (float[]){4.5f, 1.8f, 0}, weak),  // x 208 to 288: about where the first one is
        draw_at(dark, ONE, (float[]){5, -2, 0}, (float[]){1, 1, 1, 99}),  // x 356 to 428: takes all of the light
        draw_at(dark, ONE, (float[]){5, -5, 0}, (float[]){1, 1, 1, -99}), // x 464 to 536: takes none
        draw_at(dark, ONE, (float[]){9, 0, 6}, weak),        // y 40 to 80: behind the square, and above it
        draw_at(grey, far_size, (float[]){8, 0, 0}, WHITE),  // x 230 to 410, y 90 to 270
        draw_at(dark, (float[]){1, 3, 1}, (float[]){9, 0, 0}, strong), // behind it
    };
    for (size_t i = 0; i < sizeof draws / sizeof *draws; i++) {
        draws[i].flags = draws[i].mesh == dark ? TB_DRAW_SHADOW : 0;
    }
    const TbLineVertex lines[] = {{{8, 4, 0}, {1, 1, 0, 1}}, {{8, -4, 0}, {1, 1, 0, 1}}}; // y = 180
    const TbQuad quad = {.x = 260, .y = 200, .w = 9, .h = 9, .colour = {1, 1, 1, 1}};
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    TbScene scene = {&camera, draws, 8, lines, 2, &quad, 1};
    Image image = image_create(WIDTH, HEIGHT);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_save(&image, out_dir, "shadows");
    int mid = srgb(0.5f), r0 = srgb(0.05f), g0 = srgb(0.1f), b0 = srgb(0.2f);
    image_expect(&image, 320, 100, mid, mid, mid, 0);
    int light = srgb(0.5f * 0.6f), heavy = srgb(0.5f * 0.3f);
    image_expect(&image, 240, 160, light, light, light, 1); // two weak ones count once
    image_expect(&image, 265, 160, heavy, heavy, heavy, 1); // the strongest of three, whatever comes first
    image_expect(&image, 310, 160, heavy, heavy, heavy, 1);
    image_expect(&image, 340, 160, mid, mid, mid, 0); // there is one behind the square
    image_expect(&image, 390, 160, 0, 0, 0, 0);
    image_expect(&image, 390, 230, mid, mid, mid, 0);
    image_expect(&image, 220, 160, srgb(0.03f), srgb(0.06f), srgb(0.12f), 1); // on the background too
    image_expect(&image, 500, 160, r0, g0, b0, 1);
    image_expect(&image, 320, 60, srgb(0.03f), srgb(0.06f), srgb(0.12f), 1);
    image_expect(&image, 264, 204, 255, 255, 255, 0); // quads come later
    for (size_t i = 3; i < (size_t)WIDTH * HEIGHT * 4; i += 4) {
        CHECK(image.rgba[i] == 255); // nothing is left of how the shadows are made
    }
    // The line shows through, and is darker by as much. It may share its light with a neighbour.
    const uint32_t columns[] = {340, 310, 240};
    const float shares[] = {1, 0.3f, 0.6f};
    for (int i = 0; i < 3; i++) {
        int found = 0;
        for (uint32_t y = 178; y < 183; y++) {
            const uint8_t *pixel = &image.rgba[(y * WIDTH + columns[i]) * 4];
            found += abs(pixel[0] - srgb(shares[i])) <= 1 && pixel[2] <= 1;
            CHECK(pixel[2] <= srgb(0.5f * shares[i]) + 1);
        }
        CHECK(found == 1 || tb_gfx.samples != VK_SAMPLE_COUNT_1_BIT);
    }

    // In haze, some of the light that comes from a shadow's place is the haze's own.
    scene = (TbScene){&camera, draws, 8, NULL, 0, NULL, 0};
    memcpy(camera.haze_colour, (float[]){0.2f, 0.4f, 0.8f}, 12);
    camera.haze_density = 0.05f;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    float left = expf(-0.05f * distance_at(8, 310, 160)), through = 1 - 0.7f * expf(-0.05f * distance_at(5, 310, 160));
    image_expect(&image, 310, 160, srgb((0.2f + 0.3f * left) * through), srgb((0.4f + 0.1f * left) * through),
                 srgb((0.8f - 0.3f * left) * through), 1);
    draws[1].flags |= TB_DRAW_CLEAR;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect(&image, 310, 160, srgb((0.2f + 0.3f * left) * 0.3f), srgb((0.4f + 0.1f * left) * 0.3f),
                 srgb((0.8f - 0.3f * left) * 0.3f), 1);
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(grey));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(dark));
    CHECK(validation_errors() == 0);
}

static void test_haze(const char *out_dir) {
    const float half[4] = {0.5f, 0.5f, 0.5f, 1};
    int32_t grey = square_create(half);
    CHECK(grey >= 0);
    // One mesh in a row, so all of them are one instanced draw.
    TbDraw draws[] = {
        draw_at(grey, (float[]){1, 3, 9}, (float[]){10, 8, 0}, WHITE),       // x 122 to 230
        draw_at(grey, (float[]){1, 3, 9}, (float[]){10, 0, 0}, WHITE),       // x 266 to 374
        draw_at(grey, (float[]){1, 300, 900}, (float[]){1000, -800, 0}, WHITE), // x 410 to 518
    };
    draws[1].flags = TB_DRAW_CLEAR;
    const TbLineVertex lines[] = {{{10, 5, 0}, {1, 1, 1, 1}}, {{10, -5, 0}, {1, 1, 1, 1}}}; // x 230 to 410
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    memcpy(camera.haze_colour, (float[]){0.2f, 0.4f, 0.8f}, 12);
    camera.haze_density = 0.05f;
    TbScene scene = {&camera, draws, 3, lines, 2, NULL, 0};
    Image image = image_create(WIDTH, HEIGHT);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_save(&image, out_dir, "haze");
    // By the distance and not the depth, so there is more of it towards the picture's edge.
    const uint32_t places[][2] = {{130, 40}, {200, 180}};
    for (int i = 0; i < 2; i++) {
        uint32_t x = places[i][0], y = places[i][1];
        float left = expf(-0.05f * distance_at(10, x, y));
        image_expect(&image, x, y, srgb(0.2f + 0.3f * left), srgb(0.4f + 0.1f * left), srgb(0.8f - 0.3f * left), 1);
    }
    int mid = srgb(0.5f);
    image_expect(&image, 320, 100, mid, mid, mid, 0);
    image_expect(&image, 460, 180, srgb(0.2f), srgb(0.4f), srgb(0.8f), 1);
    image_expect(&image, 600, 180, srgb(0.05f), srgb(0.1f), srgb(0.2f), 1); // the background has none
    int brightest = 0; // of the line, which lies on that background at x = 390
    for (uint32_t y = 177; y < 184; y++) {
        int red = image.rgba[(y * WIDTH + 390) * 4];
        brightest = red > brightest ? red : brightest;
    }
    int line = srgb(0.2f + 0.8f * expf(-0.05f * distance_at(10, 390, 180)));
    CHECK(brightest > srgb(0.05f) + 20 && brightest <= line + 1);

    camera.haze_density = 1; // the most
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect(&image, 200, 100, srgb(0.2f), srgb(0.4f), srgb(0.8f), 1);
    camera.haze_density = 0;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect(&image, 200, 100, mid, mid, mid, 0);
    image_expect(&image, 460, 100, mid, mid, mid, 1);
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(grey));
    CHECK(validation_errors() == 0);
}

static void test_arguments(void) {
    TbCamera camera = camera_create(16, 16);
    Image image = image_create(16, 16);
    int32_t mesh = square_create(WHITE), stale = square_create(WHITE);
    int32_t texture = tb_gfx_texture_create(1, 1, (uint8_t[]){9, 9, 9, 9});
    CHECK(mesh >= 0 && stale >= 0 && texture > 0);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(stale));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_destroy(stale));
    CHECK_CODE(TB_OK, tb_gfx_wait(tb_gfx.submitted, TB_GPU_TIMEOUT));
    int32_t newer = square_create(WHITE);
    CHECK(newer >= 0 && newer != stale && (newer & 4095) == (stale & 4095)); // the same slot again

    const int32_t bad[] = {-1, INT32_MIN, INT32_MAX, 0, 1, 4095, stale, texture, mesh + 1000};
    for (size_t i = 0; i < sizeof bad / sizeof *bad; i++) {
        TbDraw draws[] = {draw_at(mesh, ONE, (float[]){4, 0, 0}, WHITE), draw_at(bad[i], ONE, ONE, WHITE)};
        CHECK_CODE(TB_ERR_ARGUMENT, draw(&(TbScene){&camera, draws, 2, NULL, 0, NULL, 0}, &image));
        CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_destroy(bad[i]));
    }
    TbDraw flagged = draw_at(mesh, ONE, (float[]){4, 0, 0}, WHITE);
    for (int bit = 2; bit < 32; bit++) {
        flagged.flags = 1u << bit;
        CHECK_CODE(TB_ERR_ARGUMENT, draw(&(TbScene){&camera, &flagged, 1, NULL, 0, NULL, 0}, &image));
    }
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_texture_destroy(0)); // plain white stays
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_texture_destroy(mesh));
    TbQuad quad = {.w = 1, .h = 1, .texture = mesh};
    TbScene scene = {.camera = &camera, .quads = &quad, .quad_count = 1};
    CHECK_CODE(TB_ERR_ARGUMENT, draw(&scene, &image));
    quad.texture = texture;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    quad.flags = 1;
    CHECK_CODE(TB_ERR_ARGUMENT, draw(&scene, &image));
    quad.flags = 0;
    CHECK_CODE(TB_OK, tb_gfx_texture_destroy(texture));
    CHECK_CODE(TB_ERR_ARGUMENT, draw(&scene, &image));
    const TbLineVertex lines[3] = {0};
    CHECK_CODE(TB_ERR_ARGUMENT, draw(&(TbScene){&camera, NULL, 0, lines, 3, NULL, 0}, &image));

    TbVertex vertices[3] = {0};
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(vertices, 3, (uint32_t[]){0, 1, 3}, 3));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(vertices, 3, (uint32_t[]){0, 1, UINT32_MAX}, 3));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(vertices, 3, (uint32_t[]){0, 1, 2, 0}, 4));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(vertices, 3, NULL, 0));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(NULL, 0, (uint32_t[]){0, 0, 0}, 3));
    vertices[1].normal[2] = INFINITY;
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(vertices, 3, (uint32_t[]){0, 1, 2}, 3));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_texture_create(0, 1, NULL));

    scene = (TbScene){.camera = &camera};
    CHECK_CODE(TB_ERR_STATE, tb_gfx_frame(&scene)); // there is no window
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_offscreen(0, 1, &scene, image.rgba));
    CHECK_CODE(TB_ERR_LIMIT, tb_gfx_offscreen(1, TB_MAX_OFFSCREEN_SIDE + 1, &scene, image.rgba));
    CHECK_CODE(TB_ERR_LIMIT, tb_gfx_texture_create(TB_MAX_TEXTURE_SIDE + 1, 1, NULL));
    CHECK_CODE(TB_ERR_LIMIT, tb_gfx_mesh_create(NULL, TB_MAX_VERTICES + 1, NULL, 3));
    CHECK_CODE(TB_ERR_STATE, tb_gfx_init(NULL, &CONFIG, "."));

    // Extreme but finite numbers must not upset anything.
    const float huge = 3.4e38f;
    TbDraw draws[] = {
        draw_at(mesh, (float[]){huge, huge, huge}, (float[]){huge, -huge, huge}, (float[]){huge, -huge, huge, 0}),
        draw_at(mesh, (float[]){0, 0, 0}, (float[]){0, 0, 0}, WHITE),
    };
    const TbLineVertex wild[] = {{{huge, huge, -huge}, {huge, 0, 0, 1}}, {{-huge, 0, 0}, {0, 0, 0, 1}}};
    quad = (TbQuad){.x = -huge, .y = huge, .w = huge, .h = -huge, .u0 = huge, .colour = {huge, 0, 0, huge}};
    for (int i = 0; i < 3; i++) {
        camera.sun_direction[i] = huge;
    }
    camera.clear_colour[0] = huge;
    camera.haze_density = 1;
    for (uint32_t flags = 0; flags < 4; flags++) {
        draws[0].flags = draws[1].flags = flags;
        CHECK_CODE(TB_OK, draw(&(TbScene){&camera, draws, 2, wild, 2, &quad, 1}, &image));
    }
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(mesh));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(newer));
    free(image.rgba);
    CHECK(validation_errors() == 0);
}

static void test_limits(void) {
    static int32_t meshes[TB_MAX_MESHES], textures[TB_MAX_TEXTURES];
    for (uint32_t i = 0; i < TB_MAX_MESHES; i++) {
        meshes[i] = square_create(WHITE);
        CHECK(meshes[i] >= 0);
    }
    CHECK_CODE(TB_ERR_LIMIT, square_create(WHITE));
    // Destroying one makes room at once, even if the GPU still uses it.
    int32_t old = meshes[77];
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(old));
    meshes[77] = square_create(WHITE);
    CHECK(meshes[77] >= 0 && meshes[77] != old);
    CHECK_CODE(TB_ERR_LIMIT, square_create(WHITE));
    for (uint32_t i = 0; i < TB_MAX_TEXTURES; i++) {
        textures[i] = tb_gfx_texture_create(1, 1, (uint8_t[]){1, 2, 3, 4});
        CHECK(textures[i] > 0);
    }
    CHECK_CODE(TB_ERR_LIMIT, tb_gfx_texture_create(1, 1, (uint8_t[]){1, 2, 3, 4}));
    for (uint32_t i = 0; i < TB_MAX_MESHES; i++) {
        CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(meshes[i]));
    }
    for (uint32_t i = 0; i < TB_MAX_TEXTURES; i++) {
        CHECK_CODE(TB_OK, tb_gfx_texture_destroy(textures[i]));
    }

    // The largest scene that is allowed, then one more of each.
    int32_t mesh = square_create(WHITE);
    CHECK(mesh >= 0);
    TbCamera camera = camera_create(16, 16);
    Image image = image_create(16, 16);
    TbDraw *draws = calloc(TB_MAX_DRAWS + 1, sizeof *draws);
    TbLineVertex *lines = calloc(TB_MAX_LINE_VERTICES + 2, sizeof *lines);
    TbQuad *quads = calloc(TB_MAX_QUADS + 1, sizeof *quads);
    CHECK(draws && lines && quads);
    for (uint32_t i = 0; i < TB_MAX_DRAWS; i++) {
        draws[i].mesh = mesh;
        draws[i].flags = i & TB_DRAW_SHADOW; // so each is a draw call of its own, and every second one is two
    }
    TbScene scene = {&camera, draws, TB_MAX_DRAWS, lines, TB_MAX_LINE_VERTICES, quads, TB_MAX_QUADS};
    CHECK_CODE(TB_OK, draw(&scene, &image));
    scene.draw_count++;
    CHECK_CODE(TB_ERR_LIMIT, draw(&scene, &image));
    scene.draw_count = 0;
    scene.line_vertex_count += 2;
    CHECK_CODE(TB_ERR_LIMIT, draw(&scene, &image));
    scene.line_vertex_count = 0;
    scene.quad_count++;
    CHECK_CODE(TB_ERR_LIMIT, draw(&scene, &image));
    free(draws);
    free(lines);
    free(quads);
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(mesh));

    // A large image, which gets memory of its own.
    image = image_create(4096, 2160);
    camera = camera_create(4096, 2160);
    CHECK_CODE(TB_OK, draw(&(TbScene){.camera = &camera}, &image));
    image_expect(&image, 4095, 2159, srgb(0.05f), srgb(0.1f), srgb(0.2f), 1);
    free(image.rgba);
    CHECK(validation_errors() == 0);
}

// Makes, draws and destroys meshes of many sizes, and checks that each still has its own content.
static void test_allocator(void) {
    enum { LIVE = 48, SIZES = 7, LARGEST = 1000002 };
    static const uint32_t sizes[SIZES] = {3, 30, 333, 3000, 30000, 100002, LARGEST};
    struct {
        int32_t mesh;
        float level;
    } live[LIVE] = {0};
    TbCamera camera = camera_create(16, 16);
    Image image = image_create(16, 16);
    TbVertex *vertices = calloc(LARGEST, sizeof *vertices);
    uint32_t *indices = calloc(LARGEST, sizeof *indices);
    CHECK(vertices && indices);
    uint32_t random = 12345;
    for (int step = 0; step < 400; step++) {
        random = random * 1664525u + 1013904223u;
        uint32_t at = (random >> 8) % LIVE, count = sizes[(random >> 16) % SIZES];
        if (live[at].mesh) {
            TbDraw one = draw_at(live[at].mesh, (float[]){1, 9, 9}, (float[]){4, 0, 0}, WHITE);
            CHECK_CODE(TB_OK, draw(&(TbScene){&camera, &one, 1, NULL, 0, NULL, 0}, &image));
            int level = srgb(live[at].level);
            image_expect(&image, 8, 8, level, level, level, 1);
            CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(live[at].mesh));
        }
        float level = (float)((random >> 20) & 255) / 255.0f;
        live[at].level = level;
        for (uint32_t i = 0; i < count; i++) { // one triangle that fills the view, repeated
            const float corner[3][2] = {{-1, -1}, {3, -1}, {-1, 3}};
            vertices[i] = (TbVertex){{0, corner[i % 3][0], corner[i % 3][1]}, {-1, 0, 0}, {level, level, level, 1}};
            indices[i] = i;
        }
        live[at].mesh = tb_gfx_mesh_create(vertices, count, indices, count);
        CHECK(live[at].mesh > 0);
    }
    free(vertices);
    free(indices);
    free(image.rgba);
    CHECK(validation_errors() == 0); // The shutdown frees what is left, and validation checks that too.
}

static void write_file(const char *path, const void *data, size_t size) {
    FILE *file = fopen(path, "wb");
    CHECK(file != NULL && fwrite(data, 1, size, file) == size && fclose(file) == 0);
}

static void test_shader_files(const char *shader_dir, const char *out_dir) {
    enum { FILES = 7 };
    static const char *const names[FILES] = {"mesh.vert", "mesh.frag", "shadow.frag", "line.vert",
                                             "line.frag", "quad.vert", "quad.frag"};
    char dir[3000], path[4096];
    snprintf(dir, sizeof dir, "%s/shaders", out_dir);
    CHECK(SDL_CreateDirectory(dir));
    void *data[FILES];
    size_t size[FILES];
    for (int i = 0; i < FILES; i++) {
        snprintf(path, sizeof path, "%s/%s.spv", shader_dir, names[i]);
        data[i] = SDL_LoadFile(path, &size[i]);
        CHECK(data[i] != NULL);
        snprintf(path, sizeof path, "%s/%s.spv", dir, names[i]);
        SDL_RemovePath(path); // a failed run may have left a directory
        write_file(path, data[i], size[i]);
    }
    CHECK_CODE(TB_OK, tb_gfx_init(NULL, &CONFIG, dir));
    tb_gfx_shutdown();
    CHECK_CODE(TB_ERR_FILE, tb_gfx_init(NULL, &CONFIG, "/nonexistent"));
    char *long_path = malloc(5001);
    CHECK(long_path != NULL);
    memset(long_path, 'a', 5000);
    long_path[5000] = 0;
    CHECK_CODE(TB_ERR_FILE, tb_gfx_init(NULL, &CONFIG, long_path));
    free(long_path);
    // `path` is the last one now, quad.frag.
    write_file(path, data[FILES - 1], size[FILES - 1] - 4);
    CHECK_CODE(TB_ERR_FILE, tb_gfx_init(NULL, &CONFIG, dir));
    write_file(path, data[FILES - 1], size[FILES - 1] - 1);
    CHECK_CODE(TB_ERR_FILE, tb_gfx_init(NULL, &CONFIG, dir));
    write_file(path, data[FILES - 2], size[FILES - 2]); // the wrong stage
    CHECK_CODE(TB_ERR_FILE, tb_gfx_init(NULL, &CONFIG, dir));
    write_file(path, "", 0);
    CHECK_CODE(TB_ERR_FILE, tb_gfx_init(NULL, &CONFIG, dir));
    write_file(path, "not a shader at all.", 20);
    CHECK_CODE(TB_ERR_FILE, tb_gfx_init(NULL, &CONFIG, dir));
    CHECK(SDL_RemovePath(path));
    CHECK_CODE(TB_ERR_FILE, tb_gfx_init(NULL, &CONFIG, dir));
    CHECK(SDL_CreateDirectory(path)); // a directory of that name
    CHECK_CODE(TB_ERR_FILE, tb_gfx_init(NULL, &CONFIG, dir));
    CHECK(SDL_RemovePath(path));
    for (int i = 0; i < FILES; i++) {
        SDL_free(data[i]);
    }
    CHECK(validation_errors() == 0);
}

static void test_validation(const char *shader_dir) {
    CHECK_CODE(TB_ERR_STATE, tb_gfx_provoke_validation()); // before init
    CHECK_CODE(TB_OK, tb_gfx_init(NULL, &CONFIG, shader_dir));
    for (uint64_t i = 1; i <= 20; i++) { // more often than the layer repeats a message by default
        CHECK_CODE(TB_OK, tb_gfx_provoke_validation());
        CHECK(validation_errors() == i);
    }
    tb_gfx_shutdown();
    CHECK(validation_errors() == 20);

    TbConfig config = CONFIG;
    config.flags = TB_INIT_HEADLESS;
    CHECK_CODE(TB_OK, tb_gfx_init(NULL, &config, shader_dir));
    CHECK_CODE(TB_ERR_STATE, tb_gfx_provoke_validation());
    CHECK(validation_errors() == 0);
    tb_gfx_shutdown();

    // Hide the layer from the loader.
    CHECK(SDL_setenv_unsafe("VK_LAYER_PATH", "/nonexistent", 1) == 0);
    CHECK_CODE(TB_ERR_GRAPHICS, tb_gfx_init(NULL, &CONFIG, shader_dir));
    CHECK(SDL_unsetenv_unsafe("VK_LAYER_PATH") == 0);
}

// The median of a few images, since other programs use the GPU too.
static TbStats times_of(const TbScene *scene, Image *image) {
    TbStats all[9];
    for (int i = 0; i < 9; i++) {
        TbStats before = {0}, now = {0};
        tb_gfx_stats(&before);
        CHECK_CODE(TB_OK, draw(scene, image));
        tb_gfx_stats(&now);
        CHECK(now.timed_images == before.timed_images + 1);
        // Each part is cut to whole nanoseconds.
        uint64_t parts = (uint64_t)now.world_ns + now.shadows_ns + now.display_ns;
        CHECK(now.image_ns >= parts && now.image_ns <= parts + 3);
        int at = i;
        for (; at > 0 && all[at - 1].image_ns > now.image_ns; at--) {
            all[at] = all[at - 1];
        }
        all[at] = now;
    }
    return all[4];
}

// More of one kind takes longer in its own part of the image.
static void test_times(void) {
    enum { MANY = 400 };
    static TbDraw draws[2 * MANY];
    static TbQuad quads[MANY];
    int32_t square = square_create((float[]){1, 1, 1, 0.5f});
    for (int i = 0; i < MANY; i++) {
        // Each covers the whole picture, and is nearer than the one before.
        draws[i] = draw_at(square, (float[]){1, 99, 99}, (float[]){50 - 0.1f * (float)i, 0, 0}, WHITE);
        draws[MANY + i] = draws[i];
        draws[MANY + i].flags = TB_DRAW_SHADOW;
        quads[i] = (TbQuad){.w = 1280, .h = 720, .colour = {1, 1, 1, 0.5f}};
    }
    TbCamera camera = camera_create(1280, 720);
    Image image = image_create(1280, 720);
    TbStats none = times_of(&(TbScene){&camera, NULL, 0, NULL, 0, NULL, 0}, &image);
    TbStats world = times_of(&(TbScene){&camera, draws, MANY, NULL, 0, NULL, 0}, &image);
    TbStats shadows = times_of(&(TbScene){&camera, &draws[MANY], MANY, NULL, 0, NULL, 0}, &image);
    TbStats display = times_of(&(TbScene){&camera, NULL, 0, NULL, 0, quads, MANY}, &image);
    printf("us for nothing: %u; world: %u of %u; shadows: %u of %u; display: %u of %u\n", none.image_ns / 1000,
           world.world_ns / 1000, world.image_ns / 1000, shadows.shadows_ns / 1000, shadows.image_ns / 1000,
           display.display_ns / 1000, display.image_ns / 1000);
    CHECK(none.image_ns > 0);
    CHECK(world.world_ns > 4 * none.image_ns && world.world_ns > world.image_ns / 2);
    CHECK(shadows.shadows_ns > 4 * none.image_ns && shadows.shadows_ns > shadows.image_ns / 2);
    CHECK(display.display_ns > 4 * none.image_ns && display.display_ns > display.image_ns / 2);
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(square));
    CHECK(validation_errors() == 0);
}

int main(int argc, char **argv) {
    CHECK(argc == 3);
    TbCamera camera = camera_create(1, 1);
    uint8_t pixel[4];
    CHECK_CODE(TB_ERR_STATE, tb_gfx_offscreen(1, 1, &(TbScene){.camera = &camera}, pixel));
    CHECK_CODE(TB_ERR_STATE, tb_gfx_mesh_destroy(0));
    tb_gfx_shutdown(); // does nothing

    CHECK_CODE(TB_OK, tb_gfx_init(NULL, &CONFIG, argv[1]));
    test_scene(argv[2]);
    test_shadows(argv[2]);
    test_haze(argv[2]);
    test_arguments();
    test_limits();
    test_allocator();
    test_times();
    tb_gfx_shutdown();
    CHECK(validation_errors() == 0);
    test_shader_files(argv[1], argv[2]);
    test_validation(argv[1]);
    puts("gfx_offscreen_test: passed");
    return 0;
}
