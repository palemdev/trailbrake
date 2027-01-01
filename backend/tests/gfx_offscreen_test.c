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
    TbScene scene = {&camera, draws, 7, lines, 4, quads, 5, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    Image image = image_create(WIDTH, HEIGHT);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_save(&image, out_dir, "scene");
    CHECK(validation_errors() == 0);

    int r0 = srgb(0.05f), g0 = srgb(0.1f), b0 = srgb(0.2f);
    image_expect(&image, 320, 60, r0, g0, b0, 1); // clear colour
    CHECK(image.rgba[(60 * WIDTH + 320) * 4 + 3] == 255);
    // Lit straight on: 0.75 from the sun and 0.25 from the sky. The squares are 0.5 grey.
    image_expect_light(&image, 140, 110, 0.5f, 0.25f, 0, 1); // orange over green, drawn first
    image_expect_light(&image, 80, 110, 0, 0.5f, 0, 1);
    image_expect_light(&image, 140, 250, 0.5f, 0.25f, 0, 1); // orange over green, drawn last
    image_expect_light(&image, 80, 250, 0, 0.5f, 0, 1);
    image_expect(&image, 140, 180, r0, g0, b0, 1); // between the two
    // The cube's front is at x = 3: from y = 240 down. Its top is turned away from the sun.
    image_expect_light(&image, 320, 300, 1, 1, 1, 1);
    image_expect_light(&image, 320, 230, 0.25f, 0.25f, 0.25f, 1);
    // Transforming the normal like a position would light this differently.
    image_expect_light(&image, 500, 180, 0, 0, 0.5f * (0.25f + 0.75f * s), 1);
    // The line is one pixel high. With 4 samples it may share its light with a neighbour.
    int yellow = 0;
    for (uint32_t y = 109; y < 116; y++) {
        const uint8_t *pixel = &image.rgba[(y * WIDTH + 320) * 4];
        yellow += pixel[0] > 150 && pixel[1] > 150 && pixel[2] < 110;
    }
    CHECK(yellow >= 1 && yellow <= 2);
    image_expect_light(&image, 320, 270, 1, 1, 1, 1); // in front of the hidden line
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
    CHECK_CODE(TB_OK, draw(&(TbScene){&camera, nowhere, 0, nowhere, 0, nowhere, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image));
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

// The sun shines from the left behind the camera, past a small square, onto a wall. The wall is 8 m away, where a point
// (8, y, z) lands on pixel (320 - 22.5 y, 180 - 22.5 z).
static void test_shadows(const char *out_dir) {
    const float half[4] = {0.5f, 0.5f, 0.5f, 1}, wide[3] = {1, 9, 9}, wall_at[3] = {8, 0, 0};
    int32_t grey = square_create(half), small = square_create(half);
    CHECK(grey >= 0 && small >= 0);
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    TbLight *light = &camera.light;
    memcpy(light->sun_direction, (float[]){-0.6f, 0.8f, 0}, 12);
    // On its way to the wall, 3 m further, the light goes 4 m to the right. So the shadow is at y = -3 to -1.
    TbDraw draws[] = {
        draw_at(grey, wide, wall_at, WHITE),
        draw_at(small, ONE, (float[]){5, 2, 0}, WHITE), // x 212 to 284
    };
    TbScene scene = {&camera, draws, 2, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    Image image = image_create(WIDTH, HEIGHT);
    const float shade = 0.5f * 0.25f, sunny = 0.5f * (0.25f + 0.75f * 0.6f);
#define EXPECT_AT(x, y, level) image_expect_light(&image, x, y, level, level, level, 1)

    // Without maps, everything is in the sun, whatever the flags.
    draws[1].flags = TB_DRAW_MAP_NEAR | TB_DRAW_MAP_MIDDLE | TB_DRAW_MAP_FAR;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, sunny);

    // Each map alone, and where the smaller one ends: the wall's right part is in the next one.
    const float middles[3][3] = {{8, -2, 0}, {8, -2, 0}, {8, 0, 0}}, halves[3] = {2, 6, 40};
    for (uint32_t i = 0; i < 3; i++) {
        map_place(light, i, middles[i], halves[i], 20);
    }
    for (int unseen = 0; unseen < 2; unseen++) {
        const uint32_t all = TB_DRAW_MAP_NEAR | TB_DRAW_MAP_MIDDLE | TB_DRAW_MAP_FAR;
        draws[1].flags = unseen ? all | TB_DRAW_UNSEEN : all;
        CHECK_CODE(TB_OK, draw(&scene, &image));
        image_save(&image, out_dir, unseen ? "shadows_of_unseen" : "shadows");
        EXPECT_AT(365, 180, shade);
        EXPECT_AT(346, 161, shade); // the corners of the shadow, which goes from x 342.5 to 387.5, and y 157.5 to 202.5
        EXPECT_AT(384, 199, shade);
        EXPECT_AT(338, 180, sunny);
        EXPECT_AT(392, 180, sunny);
        EXPECT_AT(365, 153, sunny);
        EXPECT_AT(365, 207, sunny);
        EXPECT_AT(248, 180, sunny); // the small square itself, or the wall behind it
        EXPECT_AT(500, 100, sunny);
    }
    // Only what is in a map throws a shadow there.
    draws[1].flags = TB_DRAW_MAP_FAR;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, sunny);
    // But this sun is low, so the middle map counts where the smallest one does.
    draws[1].flags = TB_DRAW_MAP_MIDDLE | TB_DRAW_MAP_FAR;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, shade);
    memset(light->maps[0], 0, sizeof light->maps[0]);
    light->maps[0][12] = 5; // everything is beside this one
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, shade);
    memcpy(light->maps[1], light->maps[0], sizeof light->maps[1]);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, shade);
    draws[1].flags = TB_DRAW_MAP_NEAR | TB_DRAW_MAP_MIDDLE;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, sunny);
    // What is nearer to the sun than the map reaches still counts.
    map_place(light, 0, middles[0], 2, 1);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, shade);

    // The cabin's map counts before the smallest one, and leaves the rest to it.
    draws[1].flags = TB_DRAW_MAP_CABIN;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, sunny);
    map_place(light, 3, middles[0], 2, 20);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, shade);
    draws[1].flags = TB_DRAW_MAP_NEAR;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, sunny);
    memset(light->maps[3], 0, sizeof light->maps[3]);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(365, 180, shade);

    // The wall throws no shadow on itself, in any map and wherever the map's texels lie.
    draws[0].flags = TB_DRAW_MAP_NEAR | TB_DRAW_MAP_MIDDLE | TB_DRAW_MAP_FAR;
    draws[1] = draws[0];
    for (int step = 0; step < 5; step++) {
        for (uint32_t i = 0; i < 3; i++) {
            const float aside = 0.23f * (float)step * halves[i] / 1024;
            map_place(light, i, (float[]){8 + aside, middles[i][1] + 0.7f * aside, aside}, halves[i], 20);
        }
        CHECK_CODE(TB_OK, draw(&scene, &image));
        for (uint32_t y = 0; y < HEIGHT; y += 3) {
            for (uint32_t x = 140; x < 500; x++) {
                EXPECT_AT(x, y, sunny);
            }
        }
    }
    // Nor if the map isn't deep enough for all of it, with more of it towards one side than towards the other.
    memset(light->maps, 0, sizeof light->maps);
    light->maps[1][12] = light->maps[2][12] = 5; // everything is beside these
    for (int side = -1; side < 2; side += 2) {
        map_place(light, 0, (float[]){8, 3.0f * (float)side, 0}, 2, 3);
        CHECK_CODE(TB_OK, draw(&scene, &image));
        for (uint32_t x = 140; x < 500; x++) {
            EXPECT_AT(x, 180, sunny);
        }
    }

    // A line has its colour in the sun, and less of it in the shade.
    memcpy(light->sun_direction, (float[]){0, 0.6f, 0.8f}, 12);
    memset(light->maps, 0, sizeof light->maps);
    const TbLineVertex lines[] = {{{4, 2, -1.5f}, {0.6f, 0.6f, 0.6f, 1}}, {{4, -2, -1.5f}, {0.6f, 0.6f, 0.6f, 1}}};
    scene = (TbScene){&camera, NULL, 0, lines, 2, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    CHECK_CODE(TB_OK, draw(&scene, &image));
    int brightest = 0;
    for (uint32_t y = 244; y < 251; y++) {
        brightest = image.rgba[(y * WIDTH + 320) * 4] > brightest ? image.rgba[(y * WIDTH + 320) * 4] : brightest;
    }
    CHECK(brightest > 100 && brightest <= srgb(grey_shown(0.6f)) + 1);
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(grey));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(small));
    CHECK(validation_errors() == 0);
}

// The top of a large cube is the ground, 2 m below the eye. (6, y, -2) lands on pixel (320 - 30 y, 240).
static void test_below_car(const char *out_dir) {
    int32_t cube = cube_create();
    CHECK(cube >= 0);
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    TbDraw ground = draw_at(cube, (float[]){100, 100, 1}, (float[]){0, 0, -3}, WHITE);
    TbScene scene = {&camera, &ground, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    Image image = image_create(WIDTH, HEIGHT);
    // The underside is 0.1 m above the ground, 3 m long and 2 m wide.
    for (int i = 0; i < 16; i += 5) {
        camera.light.cars[0][i] = 1;
    }
    camera.light.cars[0][12] = -6;
    camera.light.cars[0][14] = 1.9f;
    memcpy(camera.light.car_sizes[0], (float[]){1.5f, 1, 0.8f}, 12);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_save(&image, out_dir, "below_car");
    const float middle = 1.5f / sqrtf(2.26f) / sqrtf(1.01f); // of the sky that the underside hides, as in light.glsl
    image_expect_light(&image, 320, 240, 0.25f * (1 - 0.8f * middle), 0.25f * (1 - 0.8f * middle),
                       0.25f * (1 - 0.8f * middle), 2);
    // Half as much below its edge, and nothing 3 m beside it.
    const float edge = 0.25f * (1 - 0.8f * 0.5f * 1.5f / sqrtf(2.26f));
    // It changes fast there, and the edge lies between two pixels.
    const int across = image.rgba[(240 * WIDTH + 289) * 4] + image.rgba[(240 * WIDTH + 290) * 4];
    CHECK(abs(across - 2 * srgb(grey_shown(edge))) <= 6);
    image_expect_light(&image, 200, 240, 0.25f, 0.25f, 0.25f, 1);
    // The last car of four is 4 m beside it. Each is as dark as one alone, and two in one place hide more.
    for (int i = 1; i < 4; i++) {
        memcpy(camera.light.cars[i], camera.light.cars[0], sizeof camera.light.cars[0]);
        camera.light.cars[i][13] = i == 3 ? -4 : 60;
        memcpy(camera.light.car_sizes[i], camera.light.car_sizes[0], sizeof camera.light.car_sizes[0]);
    }
    CHECK_CODE(TB_OK, draw(&scene, &image));
    const float one = 0.25f * (1 - 0.8f * middle);
    image_expect_light(&image, 320, 240, one, one, one, 2);
    image_expect_light(&image, 200, 240, one, one, one, 2);
    camera.light.cars[3][13] = 0;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    const float both = one * (1 - 0.8f * middle);
    image_expect_light(&image, 320, 240, both, both, both, 2);
    // The list ends at the first that hides nothing.
    camera.light.cars[3][13] = -4;
    camera.light.car_sizes[2][2] = 0;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect_light(&image, 320, 240, one, one, one, 2);
    image_expect_light(&image, 200, 240, 0.25f, 0.25f, 0.25f, 1);
    // Above the underside there is nothing dark, and a car that hides nothing changes nothing.
    camera.light.cars[0][14] = 2.1f;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect_light(&image, 320, 240, 0.25f, 0.25f, 0.25f, 1);
    camera.light.cars[0][14] = 1.9f;
    camera.light.car_sizes[0][2] = 0;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect_light(&image, 320, 240, 0.25f, 0.25f, 0.25f, 1);
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(cube));
    CHECK(validation_errors() == 0);
}

// Plates in front of a grey wall, all in full light. A ghost of 0.25 leaves three quarters of what is behind it.
static void test_see_through(const char *out_dir) {
    const float half[4] = {0.5f, 0.5f, 0.5f, 1}, white[3] = {1, 1, 1}, black[3] = {0, 0, 0};
    const float red[4] = {0.7f, 0, 0, 0.25f}, green[4] = {0, 0.7f, 0, 0.25f}, blue[4] = {0, 0, 0.7f, 1};
    int32_t grey = square_create(half), plate = plate_create(white, TB_MATERIAL_PLAIN), pane = plate_create(black, TB_MATERIAL_GLASS);
    CHECK(grey >= 0 && plate >= 0 && pane >= 0);
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    Image image = image_create(WIDTH, HEIGHT);
    const TbDraw wall = draw_at(grey, (float[]){1, 9, 9}, (float[]){9, 0, 0}, WHITE);
    TbDraw near = draw_at(plate, ONE, (float[]){3, 0, 0}, red), far = draw_at(plate, ONE, (float[]){4, 0, 0}, green);
    TbDraw solid = draw_at(plate, ONE, (float[]){6, 0, 0}, blue), glass = draw_at(pane, ONE, (float[]){5, 0, 0}, WHITE);
    near.flags = far.flags = TB_DRAW_GHOST;
    glass.flags = TB_DRAW_GLASS;
#define DRAW(...) do { \
        TbDraw list[] = {__VA_ARGS__}; \
        CHECK_CODE(TB_OK, draw(&(TbScene){&camera, list, sizeof list / sizeof *list, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image)); \
        CHECK(image.rgba[(180 * WIDTH + 320) * 4 + 3] == 255); \
    } while (0)
    // Things are blended as the screen shows them, after the tone curve. The numbers below are of that.
    const float grey_wall = grey_shown(0.5f);
    float red_ghost[3] = {0.7f, 0, 0}, blue_thing[3] = {0, 0, 0.7f}, dim_ghost[3] = {0.175f, 0, 0};
    light_shown(red_ghost), light_shown(blue_thing), light_shown(dim_ghost);
#define EXPECT_MIDDLE(r, g, b) image_expect(&image, 320, 180, srgb(r), srgb(g), srgb(b), 1)
    // Also if it comes before the wall.
    DRAW(near, wall);
    EXPECT_MIDDLE(0.75f * grey_wall + 0.25f * red_ghost[0], 0.75f * grey_wall, 0.75f * grey_wall);
    image_expect_light(&image, 180, 180, 0.5f, 0.5f, 0.5f, 1);
    // Ghosts in a row are one thing, of which only the nearest surface shows, in either order.
    DRAW(wall, near, far);
    image_save(&image, out_dir, "ghosts");
    EXPECT_MIDDLE(0.75f * grey_wall + 0.25f * red_ghost[0], 0.75f * grey_wall, 0.75f * grey_wall);
    DRAW(wall, far, near);
    EXPECT_MIDDLE(0.75f * grey_wall + 0.25f * red_ghost[0], 0.75f * grey_wall, 0.75f * grey_wall);
    // What is solid hides a ghost behind it, and shows through one before it.
    DRAW(solid, wall, near);
    EXPECT_MIDDLE(0.25f * red_ghost[0], 0, 0.75f * blue_thing[2]);
    solid.transform[12] = 2;
    DRAW(near, solid, wall);
    EXPECT_MIDDLE(0, 0, blue_thing[2]);
    // As solid as can be, it looks like anything else. With 0, there is nothing. An unseen one isn't there either.
    near.tint[3] = 1;
    DRAW(wall, near);
    EXPECT_MIDDLE(red_ghost[0], 0, 0);
    near.tint[3] = 0;
    DRAW(wall, near);
    EXPECT_MIDDLE(grey_wall, grey_wall, grey_wall);
    near.tint[3] = 0.25f;
    near.flags |= TB_DRAW_UNSEEN;
    DRAW(wall, near);
    EXPECT_MIDDLE(grey_wall, grey_wall, grey_wall);
    near.flags = TB_DRAW_GHOST;
    // Plain glass is shade: it takes away what it doesn't see of the sky, and its colour doesn't show.
    const float quarter_open[4] = {1, 0, 0, 0.25f};
    int32_t shade = square_create(quarter_open);
    CHECK(shade >= 0);
    TbDraw shading = draw_at(shade, ONE, (float[]){4, 0, 0}, WHITE);
    shading.flags = TB_DRAW_GLASS;
    DRAW(shading, wall);
    EXPECT_MIDDLE(0.25f * grey_wall, 0.25f * grey_wall, 0.25f * grey_wall);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(shade));

    // The sun from behind lights no side that we see. Then black glass that mirrors a black sky only takes light away: 8%,
    // and what its two sides mirror, 2 * 0.04 / 1.04 where one looks straight at it. The wall has a light of 0.125 left.
    camera.light.sun_direction[0] = 1;
    const float left = 0.92f * (1 - 0.08f / 1.04f), lit = grey_shown(0.125f);
#define EXPECT_ABOVE(r, g, b) image_expect(&image, 320, 160, srgb(r), srgb(g), srgb(b), 1) // where it mirrors the sky
    DRAW(glass, wall);
    EXPECT_ABOVE(lit * left, lit * left, lit * left);
    // A sky of 0.5 comes back from both sides.
    for (int i = 0; i < 3; i++) {
        camera.light.horizon[i] = camera.light.middle[i] = camera.light.zenith[i] = 0.5f;
    }
    DRAW(glass, wall);
    const float sky = 0.5f * 0.08f / 1.04f;
    EXPECT_ABOVE(lit * left + sky, lit * left + sky, lit * left + sky);
    // The nearer thing comes last. Here that is the ghost, whose red has a light of 0.25.
    DRAW(wall, glass, near);
    image_save(&image, out_dir, "ghost_before_glass");
    const float behind = 0.75f * (lit * left + sky);
    EXPECT_ABOVE(behind + 0.25f * dim_ghost[0], behind, behind);
    // And here the glass, with 2.5 m between it and the camera.
    glass.transform[12] = 2.5f;
    DRAW(wall, near, glass);
    EXPECT_ABOVE((0.75f * lit + 0.25f * dim_ghost[0]) * left + sky, 0.75f * lit * left + sky, 0.75f * lit * left + sky);
    // A ghost hides glass behind it that comes after it. So the caller has to sort.
    glass.transform[12] = 5;
    DRAW(wall, near, glass);
    EXPECT_ABOVE(0.75f * lit + 0.25f * dim_ghost[0], 0.75f * lit, 0.75f * lit);
#undef DRAW
#undef EXPECT_MIDDLE
#undef EXPECT_ABOVE
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(grey));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(plate));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(pane));
    free(image.rgba);
}

// A black fence of wire in front of a grey wall, without light: what is left of the wall is what the wires don't hide.
static void test_net(void) {
    const float half[4] = {0.5f, 0.5f, 0.5f, 1};
    // Both wires cross the light's way with a share of 0.0035 / 0.055 each, and a cable of 16 mm every 0.5 m.
    const float thin = 1 - 0.0035f / 0.055f, far_off = thin * thin * (1 - 0.016f / 0.5f);
    const struct {
        float middle[2], reach; // of the fence, in m
        float left; // of the light behind it
    } looks[] = {
        {{0.2722f, 0.2333f}, 0.01f, 1},    // through a mesh
        {{0.2540f, 0.2151f}, 0.01f, 0},    // at a wire
        {{0.2722f, 0.0080f}, 0.01f, 0},    // at a cable
        {{0, 0}, 500, far_off},            // from so far that 14 m of it are in a pixel
    };
    int32_t grey = square_create(half);
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    Image image = image_create(WIDTH, HEIGHT);
    for (size_t look = 0; look < sizeof looks / sizeof *looks; look++) {
        TbVertex vertices[4];
        for (int i = 0; i < 4; i++) {
            const float y = i & 1 ? 1.0f : -1.0f, z = i & 2 ? 1.0f : -1.0f;
            vertices[i] = (TbVertex){
                .position = {0, y, z},
                .place = {looks[look].middle[0] + y * looks[look].reach, looks[look].middle[1] + z * looks[look].reach},
                .packed_normal = {-32767, 0},
                .surface = 255u << 8 | TB_MATERIAL_NET,
            };
        }
        int32_t net = tb_gfx_mesh_create(vertices, 4, (uint32_t[]){0, 1, 2, 2, 1, 3}, 6);
        CHECK(net >= 0);
        TbDraw draws[] = {draw_at(net, ONE, (float[]){5, 0, 0}, WHITE), draw_at(grey, (float[]){1, 9, 9}, (float[]){8, 0, 0}, WHITE)};
        draws[0].flags = TB_DRAW_GLASS;
        CHECK_CODE(TB_OK, draw(&(TbScene){&camera, draws, 2, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image));
        const int left = srgb(grey_shown(0.5f) * looks[look].left);
        image_expect(&image, 320, 180, left, left, left, 1);
        CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(net));
    }
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(grey));
}

// Plates straight ahead, one after the other, whose light can be worked out by hand.
static void test_materials(void) {
    const float colour[3] = {0.5f, 0.3f, 0.1f};
    Image image = image_create(65, 65);
    TbCamera camera = camera_create(65, 65);
    TbLight *light = &camera.light;
    int32_t plates[TB_MATERIAL_COUNT];
    for (uint32_t i = 0; i < TB_MATERIAL_COUNT; i++) {
        plates[i] = plate_create(colour, i);
        CHECK(plates[i] >= 0);
    }
#define DRAW(material) do { \
        TbDraw one = draw_at(plates[material], (float[]){1, 9, 9}, (float[]){4, 0, 0}, WHITE); \
        CHECK_CODE(TB_OK, draw(&(TbScene){&camera, &one, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image)); \
    } while (0)
    // In a grey fog of 0.6 without a sun, a plate mirrors 0.6 and gets 0.6. What isn't metal mirrors 4% of it straight
    // back, times how shiny it is.
    memset(light->sun_colour, 0, 12);
    float *const parts[] = {light->horizon, light->middle, light->zenith, light->from_above, light->from_below, light->trees};
    for (size_t i = 0; i < sizeof parts / sizeof *parts; i++) {
        parts[i][0] = parts[i][1] = parts[i][2] = 0.6f;
    }
    const struct {
        uint32_t material;
        float dull, mirrored;
    } fog[] = {
        {TB_MATERIAL_PLAIN, 1, 0}, {TB_MATERIAL_METAL, 1, 0}, {TB_MATERIAL_GLASS, 1, 0.04f}, {TB_MATERIAL_PLASTIC, 1, 0.04f},
        {TB_MATERIAL_PAINT, 0.96f, 0.04f}, {TB_MATERIAL_ASPHALT, 1, 0.02f}, {TB_MATERIAL_GRASS, 1, 0.01f},
    };
    for (size_t i = 0; i < sizeof fog / sizeof *fog; i++) {
        DRAW(fog[i].material);
        const float dull = 0.6f * fog[i].dull, mirrored = 0.6f * fog[i].mirrored;
        // The grain changes asphalt and grass by up to a third.
        const bool has_grain = fog[i].material == TB_MATERIAL_ASPHALT || fog[i].material == TB_MATERIAL_GRASS;
        image_expect_light(&image, 32, 32, colour[0] * dull + mirrored, colour[1] * dull + mirrored,
                           colour[2] * dull + mirrored, has_grain ? 45 : 2);
    }
    DRAW(TB_MATERIAL_GLOW);
    image_expect_light(&image, 32, 32, 0.5f, 0.3f, 0.1f, 1);
    // Without grain, dirt over grass leaves it as it is, or hides it, and rubber darkens asphalt by up to 55%.
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_LOW, 100));
    const struct {
        uint32_t material, over, share;
        float expected[3];
    } covered[] = {
        {TB_MATERIAL_GRASS, TB_MATERIAL_DIRT, 0, {0.306f, 0.186f, 0.066f}},
        {TB_MATERIAL_GRASS, TB_MATERIAL_DIRT, 255, {0.097f, 0.074f, 0.049f}},
        {TB_MATERIAL_PLAIN, TB_MATERIAL_DIRT, 255, {0.097f, 0.074f, 0.049f}},
        {TB_MATERIAL_ASPHALT, TB_MATERIAL_RUBBER, 0, {0.312f, 0.192f, 0.072f}},
    };
    for (size_t i = 0; i < sizeof covered / sizeof *covered; i++) {
        int32_t plate = covered_create(colour, covered[i].material, covered[i].over, covered[i].share);
        TbDraw one = draw_at(plate, (float[]){1, 9, 9}, (float[]){4, 0, 0}, WHITE);
        CHECK_CODE(TB_OK, draw(&(TbScene){&camera, &one, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image));
        const float *expected = covered[i].expected;
        image_expect_light(&image, 32, 32, expected[0], expected[1], expected[2], 2);
        CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(plate));
    }
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(0, 0));
    DRAW(TB_MATERIAL_SKY);
    image_expect_light(&image, 32, 32, 0.6f, 0.6f, 0.6f, 1);

    // The sun alone, straight ahead. By GGX, plastic with a roughness of 0.48 then throws back 0.04 / 4 / 0.48^4 of it.
    memset(light, 0, sizeof *light);
    light->sun_direction[0] = -1;
    light->sun_colour[0] = light->sun_colour[1] = light->sun_colour[2] = 0.8f;
    DRAW(TB_MATERIAL_PLASTIC);
    const float shine = 0.8f * 0.01f / (0.48f * 0.48f * 0.48f * 0.48f);
    image_expect_light(&image, 32, 32, 0.4f + shine, 0.24f + shine, 0.08f + shine, 2);
    // From behind, a plate is in its own shade.
    light->sun_direction[0] = 1;
    DRAW(TB_MATERIAL_PLASTIC);
    image_expect_light(&image, 32, 32, 0, 0, 0, 1);
#undef DRAW
    for (uint32_t i = 0; i < TB_MATERIAL_COUNT; i++) {
        CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(plates[i]));
    }

    // The tone curve, at six brightnesses, in numbers that were worked out apart from the shader and image_expect_light.
    const float white[3] = {1, 1, 1};
    int32_t lamp = plate_create(white, TB_MATERIAL_GLOW);
    CHECK(lamp >= 0);
    const struct {
        float light;
        float shown;
    } curve[] = {{0.05f, 0.039634f}, {0.2f, 0.2f}, {0.7f, 0.830488f}, {1, 0.917537f}, {2, 0.971892f}, {10, 0.996516f}};
    for (size_t i = 0; i < sizeof curve / sizeof *curve; i++) {
        const float level = curve[i].light;
        TbDraw one = draw_at(lamp, (float[]){1, 9, 9}, (float[]){4, 0, 0}, (float[]){level, level, level, 1});
        CHECK_CODE(TB_OK, draw(&(TbScene){&camera, &one, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image));
        int wanted = srgb(curve[i].shown);
        image_expect(&image, 32, 32, wanted, wanted, wanted, 1);
    }
    // A colour that is too bright gets stronger first, then it pales and keeps its hue. Without that, its blue would be 0.
    TbDraw one = draw_at(lamp, (float[]){1, 9, 9}, (float[]){4, 0, 0}, (float[]){2, 1, 0, 1});
    CHECK_CODE(TB_OK, draw(&(TbScene){&camera, &one, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image));
    image_expect(&image, 32, 32, srgb(0.969179f), srgb(0.576698f), srgb(0.224906f), 1);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(lamp));
    free(image.rgba);
    CHECK(validation_errors() == 0);
}

static void test_haze(const char *out_dir) {
    const float half[4] = {0.5f, 0.5f, 0.5f, 1};
    int32_t grey = square_create(half), lamp = plate_create(half, TB_MATERIAL_GLOW);
    CHECK(grey >= 0 && lamp >= 0);
    // One mesh in a row, so all of them are one instanced draw.
    TbDraw draws[] = {
        draw_at(grey, (float[]){1, 3, 9}, (float[]){10, 8, 0}, WHITE),       // x 122 to 230
        draw_at(grey, (float[]){1, 3, 9}, (float[]){10, 0, 0}, WHITE),       // x 266 to 374
        draw_at(grey, (float[]){1, 300, 900}, (float[]){1000, -800, 0}, WHITE), // x 410 to 518
    };
    const TbLineVertex lines[] = {{{10, 5, 0}, {1, 1, 1, 1}}, {{10, -5, 0}, {1, 1, 1, 1}}}; // x 230 to 410
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    memcpy(camera.light.horizon, (float[]){0.2f, 0.4f, 0.7f}, 12);
    camera.light.haze_density = 0.05f;
    TbScene scene = {&camera, draws, 3, lines, 2, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    Image image = image_create(WIDTH, HEIGHT);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_save(&image, out_dir, "haze");
    // By the distance and not the depth, so there is more of it towards the picture's edge.
    const uint32_t places[][2] = {{130, 40}, {200, 180}};
    for (int i = 0; i < 2; i++) {
        uint32_t x = places[i][0], y = places[i][1];
        float left = expf(-0.05f * distance_at(10, x, y));
        image_expect_light(&image, x, y, 0.2f + 0.3f * left, 0.4f + 0.1f * left, 0.7f - 0.2f * left, 1);
    }
    image_expect_light(&image, 460, 180, 0.2f, 0.4f, 0.7f, 1);
    image_expect(&image, 600, 180, srgb(0.05f), srgb(0.1f), srgb(0.2f), 1); // the background has none
    int brightest = 0; // of the line, which lies on that background at x = 390
    for (uint32_t y = 177; y < 184; y++) {
        int red = image.rgba[(y * WIDTH + 390) * 4];
        brightest = red > brightest ? red : brightest;
    }
    const float share = expf(-0.05f * distance_at(10, 390, 180));
    float line_light[3] = {0.2f + 0.8f * share, 0.4f + 0.6f * share, 0.7f + 0.3f * share};
    light_shown(line_light);
    int line = srgb(line_light[0]);
    CHECK(brightest > srgb(0.05f) + 20 && brightest <= line + 1);

    camera.light.haze_density = 1; // the most
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect_light(&image, 200, 100, 0.2f, 0.4f, 0.7f, 1);
    camera.light.haze_density = 0;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect_light(&image, 200, 100, 0.5f, 0.5f, 0.5f, 1);
    image_expect_light(&image, 460, 100, 0.5f, 0.5f, 0.5f, 1);
    // The glow of the sun is in the haze too, straight towards it.
    camera.light.haze_density = 1;
    memcpy(camera.light.sun_direction, (float[]){1, 0, 0}, 12);
    memcpy(camera.light.glow, (float[]){0.1f, 0, 0}, 12);
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect_light(&image, 320, 180, 0.2f + 0.112f, 0.4f, 0.7f, 1);
    // What glows has no haze in front of it.
    draws[1].mesh = lamp;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect_light(&image, 320, 100, 0.5f, 0.5f, 0.5f, 1);
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(grey));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(lamp));
    CHECK(validation_errors() == 0);
}

static void set(uint32_t quality, uint32_t scale) {
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(quality, scale));
}

static void expect_in_use(uint32_t quality, uint32_t scale) {
    TbStats stats = {0};
    tb_gfx_stats(&stats);
    CHECK(stats.wanted_quality == quality && stats.quality == quality && stats.scale == scale && !stats.lacks_memory);
}

// How many pixels of the column in the middle are neither in the sun nor in the shade.
static int soft_pixels(const Image *image, float shade, float sunny) {
    int count = 0;
    for (uint32_t y = 0; y < HEIGHT; y++) {
        int level = image->rgba[(y * WIDTH + 320) * 4];
        count += level > srgb(grey_shown(shade)) + 1 && level < srgb(grey_shown(sunny)) - 1;
    }
    return count;
}

// The sun is behind the camera. What hides it reaches from the horizon down, so the lower half of the wall is in shade.
static void test_levels(void) {
    int32_t wall = square_create((float[]){0.5f, 0.5f, 0.5f, 1}), road = plate_create(ONE, TB_MATERIAL_ASPHALT);
    CHECK(wall >= 0 && road >= 0);
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    TbDraw draws[] = {
        draw_at(wall, (float[]){1, 99, 99}, (float[]){8, 0, 0}, WHITE),
        draw_at(wall, (float[]){1, 300, 300}, (float[]){5, 0, -300}, WHITE),
    };
    draws[1].flags = TB_DRAW_UNSEEN | TB_DRAW_MAP_NEAR;
    TbDraw near = draw_at(road, ONE, (float[]){1, 0, 0}, (float[]){0.3f, 0.3f, 0.3f, 1});
    const TbScene scene = {&camera, draws, 2, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL},
                  asphalt = {&camera, &near, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    const float shade = 0.5f * 0.25f, sunny = 0.5f;
    Image image = image_create(WIDTH, HEIGHT), grain = image_create(WIDTH, HEIGHT);
    // One texel of a map with 1024 in a row is 10 pixels on the wall, and the softer edges are several texels wide.
    const float half = 1024 * 10 / 22.5f / 2;
    const int edges[] = {[TB_QUALITY_LOW] = 10, [TB_QUALITY_MEDIUM] = 15, [TB_QUALITY_HIGH] = 13};
    for (uint32_t quality = TB_QUALITY_LOW; quality <= TB_QUALITY_HIGH; quality++) {
        const bool is_low = quality == TB_QUALITY_LOW;
        set(quality, 100);
        memset(camera.light.maps, 0, sizeof camera.light.maps);
        map_place(&camera.light, 0, (float[]){8, 0, 0}, half, 20);
        CHECK_CODE(TB_OK, draw(&scene, &image));
        expect_in_use(quality, 100);
        image_expect_light(&image, 320, 150, sunny, sunny, sunny, 1);
        image_expect_light(&image, 320, 210, shade, shade, shade, 1);
        int soft = soft_pixels(&image, shade, sunny);
        printf("quality %u: the shadow's edge has %d pixels\n", quality, soft);
        CHECK(abs(soft - edges[quality]) <= 1);

        // The low quality has no map in the middle, and what is only in there throws no shadow.
        memset(camera.light.maps, 0, sizeof camera.light.maps);
        camera.light.maps[0][12] = camera.light.maps[2][12] = 5;
        map_place(&camera.light, 1, (float[]){8, 0, 0}, half, 20);
        draws[1].flags = TB_DRAW_UNSEEN | TB_DRAW_MAP_MIDDLE;
        CHECK_CODE(TB_OK, draw(&scene, &image));
        const float below = is_low ? sunny : shade;
        image_expect_light(&image, 320, 210, below, below, below, 1);
        draws[1].flags = TB_DRAW_UNSEEN | TB_DRAW_MAP_NEAR;

        // And its asphalt has no grain.
        CHECK_CODE(TB_OK, draw(&asphalt, &grain));
        int differ = 0;
        for (uint32_t x = 201; x < 440; x++) {
            differ += abs(grain.rgba[(180 * WIDTH + x) * 4] - grain.rgba[(180 * WIDTH + 200) * 4]) > 1;
        }
        CHECK(is_low ? differ == 0 : differ > 50);
    }
    set(TB_QUALITY_MEDIUM, 100);
    free(image.rgba);
    free(grain.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(wall));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(road));
    CHECK(validation_errors() == 0);
}

// The quality "photo" without its sky: what is evenly lit looks as in the others, and one can go
// from it to each of them.
static void test_photo(void) {
    int32_t wall = square_create((float[]){0.5f, 0.5f, 0.5f, 1});
    CHECK(wall >= 0);
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    TbDraw even = draw_at(wall, (float[]){1, 99, 99}, (float[]){8, 0, 0}, WHITE);
    const TbScene scene = {&camera, &even, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    Image high = image_create(WIDTH, HEIGHT), photo = image_create(WIDTH, HEIGHT);
    for (uint32_t other = TB_QUALITY_LOW; other <= TB_QUALITY_HIGH; other++) {
        set(other, 100);
        CHECK_CODE(TB_OK, draw(&scene, &high));
        set(TB_QUALITY_PHOTO, other == TB_QUALITY_LOW ? 70 : 100);
        CHECK_CODE(TB_OK, draw(&scene, &photo));
        expect_in_use(TB_QUALITY_PHOTO, other == TB_QUALITY_LOW ? 70 : 100);
        for (uint32_t c = 0; c < 3; c++) {
            const size_t middle = (180 * WIDTH + 320) * 4 + c;
            CHECK(abs(high.rgba[middle] - photo.rgba[middle]) <= 2);
        }
        CHECK(validation_errors() == 0);
    }
    set(TB_QUALITY_MEDIUM, 100);
    free(high.rgba);
    free(photo.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(wall));
}

// The world is drawn smaller and lands on the same pixels, and the display keeps its own.
static void test_scales(const char *out_dir) {
    int32_t square = square_create((float[]){0.5f, 0.5f, 0.5f, 1});
    CHECK(square >= 0);
    const uint32_t sizes[][2] = {{WIDTH, HEIGHT}, {333, 217}, {1, 1}};
    const uint32_t scales[][2] = {{100, 100}, {50, 50}, {51, 51}, {70, 70}, {99, 99}, {0, 100}}; // asked for, and in use
    for (uint32_t i = 0; i < 3; i++) {
        const uint32_t width = sizes[i][0], height = sizes[i][1];
        TbCamera camera = camera_create(width, height);
        // Above and to the left of the middle, so that nothing that is upside down can look right.
        TbDraw one = draw_at(square, ONE, (float[]){4, 1, 0.5f}, WHITE);
        const TbQuad quads[] = {{.x = 10, .y = 11, .w = 1, .h = 1, .colour = {1, 0, 0, 1}, .texture = 0}};
        const TbScene scene = {&camera, &one, 1, NULL, 0, quads, 1, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
        const float unit = (float)height / 2 / 4, right = (float)width / 2, bottom = (float)height / 2 + 0.5f * unit;
        const float left = right - 2 * unit, top = bottom - 2 * unit;
        Image full = image_create(width, height), image = image_create(width, height);
        for (uint32_t j = 0; j < sizeof scales / sizeof *scales; j++) {
            set(TB_QUALITY_MEDIUM, scales[j][0]);
            CHECK_CODE(TB_OK, draw(&scene, j == 0 ? &full : &image));
            expect_in_use(TB_QUALITY_MEDIUM, scales[j][1]);
            const Image *got = j == 0 ? &full : &image;
            if (i == 0 && j == 1) {
                image_save(got, out_dir, "half_scale");
            }
            for (uint32_t y = 0; i < 2 && y < height; y++) {
                for (uint32_t x = 0; x < width; x++) {
                    const float fx = (float)x + 0.5f, fy = (float)y + 0.5f;
                    const float in = fminf(fminf(fx - left, right - fx), fminf(fy - top, bottom - fy)); // how far
                    // A pixel of the smaller world may be partly covered, and blends into the half of the next one.
                    const float edge = 1.5f * 100 / (float)scales[j][1] + 0.1f;
                    if (x == 10 && y == 11) {
                        image_expect(got, x, y, 255, 0, 0, 0);
                    } else if (in > edge) {
                        image_expect_light(got, x, y, 0.5f, 0.5f, 0.5f, 1);
                    } else if (in < -edge) {
                        image_expect(got, x, y, srgb(0.05f), srgb(0.1f), srgb(0.2f), 1);
                    }
                }
            }
            const bool is_same = memcmp(full.rgba, image.rgba, (size_t)width * height * 4) == 0;
            CHECK(j == 0 || i == 2 || is_same == (scales[j][1] == 100));
        }
        free(full.rgba);
        free(image.rgba);
    }
    // Left to the backend, the low quality has a scale of its own.
    TbCamera camera = camera_create(1, 1);
    uint8_t pixel[4];
    set(TB_QUALITY_LOW, 0);
    CHECK_CODE(TB_OK, tb_gfx_offscreen(1, 1, &(TbScene){.camera = &camera}, pixel));
    expect_in_use(TB_QUALITY_LOW, 70);
    // What isn't valid changes nothing.
    const uint32_t bad[][2] = {{TB_QUALITY_PHOTO + 1, 0}, {UINT32_MAX, 100}, {1, 1}, {2, 49}, {3, 101}, {0, UINT32_MAX}};
    for (size_t i = 0; i < sizeof bad / sizeof *bad; i++) {
        CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_graphics_set(bad[i][0], bad[i][1]));
        CHECK_CODE(TB_OK, tb_gfx_offscreen(1, 1, &(TbScene){.camera = &camera}, pixel));
        expect_in_use(TB_QUALITY_LOW, 70);
    }
    set(TB_QUALITY_MEDIUM, 100);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(square));
    CHECK(validation_errors() == 0);
}

// Sixteen pixels of one colour: BC7's mode 6, whose colours have 7 bits and share the last one. So all have to be even.
static void block_of(uint8_t out[16], int r, int g, int b, int a) {
    const int parts[4] = {r, g, b, a};
    uint64_t bits = 1u << 6;
    for (int i = 0; i < 4; i++) {
        bits |= (uint64_t)(parts[i] / 2) << (7 + 14 * i) | (uint64_t)(parts[i] / 2) << (14 + 14 * i);
    }
    memset(out, 0, 16);
    for (int i = 0; i < 8; i++) {
        out[i] = (uint8_t)(bits >> (8 * i));
    }
}

static uint8_t level_at(const Image *image, uint32_t x, uint32_t y) {
    return image->rgba[(y * image->width + x) * 4];
}

// A plate that is seen from the front, with an image and without one. Without grain, which is only there without one.
static void test_images(void) {
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_LOW, 100));
    TbCamera camera = camera_create(64, 64);
    Image image = image_create(64, 64);
    const float at[3] = {0.5f, 0, 0}, half[3] = {0.5f, 0.5f, 0.5f};
    // A linear 0.1022, which is 0.511 of what leaves a colour as it is, and three quarters as much again from the wide one.
    const float darker = 0.5f * 0.511f * (0.25f + 0.75f * 0.511f);
    int32_t plate = plate_create(half, TB_MATERIAL_ASPHALT), dark = plate_create((float[]){darker, darker, darker}, TB_MATERIAL_ASPHALT);
    int32_t plain = plate_create(half, TB_MATERIAL_PLAIN);
    TbDraw draws[] = {draw_at(plate, ONE, at, WHITE), draw_at(dark, ONE, at, WHITE), draw_at(plain, ONE, at, WHITE)};
    TbScene scene = {&camera, draws, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    CHECK_CODE(TB_OK, draw(&scene, &image));
    const uint8_t without = level_at(&image, 32, 32);
    scene.draws = &draws[1];
    CHECK_CODE(TB_OK, draw(&scene, &image));
    const uint8_t expected = level_at(&image, 32, 32);
    CHECK(expected + 20 < without);

    uint8_t blocks[4 * 3][16]; // four layers of 4, 2 and 1 pixels
    for (int i = 0; i < 12; i++) {
        block_of(blocks[i], 90, 90, 90, 216);
    }
    CHECK_CODE(TB_OK, tb_gfx_images_set(TB_IMAGES_COLOUR, 4, 4, blocks[0], sizeof blocks));
    scene.draws = &draws[0];
    CHECK_CODE(TB_OK, draw(&scene, &image));
    CHECK(abs(level_at(&image, 32, 32) - expected) <= 1);
    scene.draws = &draws[2]; // a material without a layer
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_expect_light(&image, 32, 32, 0.5f, 0.5f, 0.5f, 1);

    // Normals that don't lean change nothing. Others turn it from the sun.
    scene.draws = &draws[0];
    for (int lean = 0; lean < 2; lean++) {
        for (int i = 0; i < 12; i++) {
            memset(blocks[i], 0, 16);
            blocks[i][0] = blocks[i][1] = lean ? 255 : 128;
            blocks[i][8] = blocks[i][9] = 128;
        }
        CHECK_CODE(TB_OK, tb_gfx_images_set(TB_IMAGES_NORMAL, 4, 4, blocks[0], sizeof blocks));
        CHECK_CODE(TB_OK, draw(&scene, &image));
        const int level = level_at(&image, 32, 32);
        CHECK(lean ? level + 5 < expected && level > expected / 2 : abs(level - expected) <= 1);
    }
    // Every level of quality reads them, and with fewer layers than materials the others are plain.
    CHECK_CODE(TB_OK, tb_gfx_images_set(TB_IMAGES_NORMAL, 0, 0, NULL, 0));
    for (uint32_t quality = TB_QUALITY_MEDIUM; quality <= TB_QUALITY_HIGH; quality++) {
        CHECK_CODE(TB_OK, tb_gfx_graphics_set(quality, 100));
        CHECK_CODE(TB_OK, draw(&scene, &image));
        CHECK(abs(level_at(&image, 32, 32) - expected) <= 1);
    }
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(TB_QUALITY_LOW, 100));
    CHECK_CODE(TB_OK, tb_gfx_images_set(TB_IMAGES_COLOUR, 0, 0, NULL, 0));
    CHECK_CODE(TB_OK, draw(&scene, &image));
    CHECK(level_at(&image, 32, 32) == without);
    CHECK_CODE(TB_OK, tb_gfx_graphics_set(0, 0));
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(plate));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(dark));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(plain));
    CHECK(validation_errors() == 0);
}

// As test_shadows, but the small square is a sheet whose half with y below 0 is a hole.
static void test_leaves(const char *out_dir) {
    const float half[4] = {0.5f, 0.5f, 0.5f, 1}, wide[3] = {1, 9, 9}, wall_at[3] = {8, 0, 0};
    TbVertex vertices[4];
    for (int i = 0; i < 4; i++) {
        vertices[i] = (TbVertex){
            .position = {0, i & 1 ? 1.0f : -1.0f, i & 2 ? 1.0f : -1.0f},
            .colour = {0.5f, 0.5f, 0.5f},
            .place = {i & 1 ? 1.0f : 0.0f, i & 2 ? 1.0f : 0.0f},
            .packed_normal = {-32767, 0},
            .surface = 1u << 16 | 255u << 8 | TB_MATERIAL_PLAIN,
        };
    }
    int32_t grey = square_create(half), leaf = tb_gfx_mesh_create(vertices, 4, (uint32_t[]){0, 1, 2, 2, 1, 3}, 6);
    CHECK(grey >= 0 && leaf >= 0);
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    memcpy(camera.light.sun_direction, (float[]){-0.6f, 0.8f, 0}, 12);
    map_place(&camera.light, 0, (float[]){8, -2, 0}, 4, 20);
    TbDraw draws[] = {draw_at(leaf, ONE, (float[]){5, 2, 0}, WHITE), draw_at(grey, wide, wall_at, WHITE)};
    draws[0].flags = TB_DRAW_LEAVES | TB_DRAW_MAP_NEAR;
    TbScene scene = {&camera, draws, 2, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    Image image = image_create(WIDTH, HEIGHT);
    const float shade = 0.5f * 0.25f, sunny = 0.5f * (0.25f + 0.75f * 0.6f);
    // Without sheets it is as solid as anything.
    CHECK_CODE(TB_OK, draw(&scene, &image));
    EXPECT_AT(353, 180, shade);
    EXPECT_AT(377, 180, shade);

    uint8_t blocks[2 * 7][16]; // two layers of 8, 4, 2 and 1 pixels, and only the second is right
    for (int i = 0; i < 14; i++) {
        const bool is_hole = i >= 7 && i < 11 && (i - 7) % 2 == 0;
        block_of(blocks[i], i < 7 ? 254 : 90, i < 7 ? 0 : 90, i < 7 ? 0 : 90, is_hole ? 0 : 254);
    }
    CHECK_CODE(TB_OK, tb_gfx_images_set(TB_IMAGES_SHEET, 8, 2, blocks[0], sizeof blocks));
    CHECK_CODE(TB_OK, draw(&scene, &image));
    image_save(&image, out_dir, "leaves");
    // The leaf goes from x 212 to 284. Its solid half is the left one, in the image's colours, and the wall is behind the other.
    const float leaf_level = sunny * 0.511f;
    EXPECT_AT(225, 180, leaf_level);
    EXPECT_AT(240, 150, leaf_level);
    EXPECT_AT(256, 180, sunny);
    EXPECT_AT(275, 210, sunny);
    // Its shadow has the same hole.
    EXPECT_AT(350, 180, shade);
    EXPECT_AT(358, 180, shade);
    EXPECT_AT(372, 180, sunny);
    EXPECT_AT(380, 180, sunny);
    // The less of a pixel it may cover, the more of the wall one sees through it, and never the leaf where the wall is.
    uint32_t last = 0;
    for (int i = 0; i <= 4; i++) {
        draws[0].tint[3] = (float)i / 4;
        CHECK_CODE(TB_OK, draw(&scene, &image));
        uint32_t sum = 0;
        for (uint32_t at = 0; at < 256; at++) sum += level_at(&image, 222 + at % 16, 172 + at / 16);
        CHECK(i == 0 || sum + 256 * 5 < last);
        last = sum;
        if (i == 0) EXPECT_AT(225, 180, sunny);
        EXPECT_AT(275, 210, sunny);
    }
    CHECK_CODE(TB_OK, tb_gfx_images_set(TB_IMAGES_SHEET, 0, 0, NULL, 0));
    free(image.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(grey));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(leaf));
    CHECK(validation_errors() == 0);
}

#undef EXPECT_AT

// What shines in the dark, on plates across the view. Where one is d away, its point (y, z) is on pixel (320 - y / d * 180,
// 180 - z / d * 180).
static void test_lamps(const char *out_dir) {
    const float colour[3] = {0.5f, 0.3f, 0.1f}, grey[3] = {0.5f, 0.5f, 0.5f};
    int32_t lantern = plate_create(colour, TB_MATERIAL_LANTERN), plain = plate_create(grey, TB_MATERIAL_PLAIN);
    int32_t sky = plate_create(grey, TB_MATERIAL_SKY);
    CHECK(lantern >= 0 && plain >= 0 && sky >= 0);
    Image image = image_create(WIDTH, HEIGHT);
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    TbLight *light = &camera.light;
#define DRAW(mesh, distance) do { \
        TbDraw one = draw_at(mesh, (float[]){1, 9, 9}, (float[]){distance, 0, 0}, WHITE); \
        CHECK_CODE(TB_OK, draw(&(TbScene){&camera, &one, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image)); \
    } while (0)
#define EXPECT_DARK(x, y) image_expect(&image, x, y, 0, 0, 0, 0)
    // By day a lantern is as dull as plaster, and at night it gives its own light.
    DRAW(lantern, 4);
    image_expect_light(&image, 320, 180, 0.5f, 0.3f, 0.1f, 1);
    memset(light, 0, sizeof *light);
    DRAW(lantern, 4);
    EXPECT_DARK(320, 180);
    light->shine = 0.8f;
    DRAW(lantern, 4);
    image_expect_light(&image, 320, 180, 0.4f, 0.24f, 0.08f, 1);
    DRAW(plain, 4);
    EXPECT_DARK(320, 180);
    light->shine = 0;

    // The headlamps of a car below the camera light what is ahead of it, and less above them than below.
    for (uint32_t car = 0; car < TB_DARK_CARS; car++) {
        light->cars[car][0] = light->cars[car][5] = light->cars[car][10] = light->cars[car][15] = 1;
        light->cars[car][14] = 0.5f;
    }
    light->lamps[0] = 40;
    DRAW(plain, 8);
    image_save(&image, out_dir, "headlamps");
    CHECK(level_at(&image, 320, 184) > 60 && level_at(&image, 320, 184) > level_at(&image, 320, 140) + 30);
    CHECK(abs(level_at(&image, 290, 184) - level_at(&image, 349, 184)) <= 2); // one on each side
    DRAW(plain, 250);
    EXPECT_DARK(320, 180);
    light->cars[0][0] = light->cars[0][5] = -1; // turned round
    DRAW(plain, 8);
    EXPECT_DARK(320, 184);
    light->cars[0][0] = light->cars[0][5] = 1;
    // Those of a car 10 m behind don't shine into the one in which the camera is, but past it.
    light->lamps[0] = 0;
    light->lamps[1] = 1000;
    light->cars[1][12] = 10;
    DRAW(plain, 2.2f);
    CHECK(level_at(&image, 320, 184) > 50 && level_at(&image, 197, 184) > 50);
    light->inside = 1;
    DRAW(plain, 2.2f);
    EXPECT_DARK(320, 184);
    CHECK(level_at(&image, 197, 184) > 50);
    light->lamps[1] = light->inside = 0;

    // A map of 16 m whose corner is 3 m ahead and 8 m to the right, with one bright pixel: 0 along x and 5 along y.
    uint8_t map[64 + 3 * 16] = {0};
    map[5 * 8] = 255;
    memcpy(light->pools, (float[]){1, 0.5f, 0.25f}, 12);
    memcpy(light->pool_place, (float[]){3, -8, 1 / 16.0f}, 12);
    DRAW(plain, 4);
    EXPECT_DARK(185, 180);
    CHECK_CODE(TB_OK, tb_gfx_images_set(TB_IMAGES_POOLS, 8, 1, map, sizeof map));
    DRAW(plain, 4);
    image_expect_light(&image, 185, 180, 0.2f, 0.1f, 0.05f, 2); // an upright one gets 0.4 of it
    EXPECT_DARK(455, 180);
    CHECK_CODE(TB_OK, tb_gfx_images_set(TB_IMAGES_POOLS, 0, 0, NULL, 0));
    memset(light->pools, 0, 12);

    // A few stars, and only above the horizon.
    light->stars = 1;
    DRAW(sky, 4);
    image_save(&image, out_dir, "stars");
    uint32_t above = 0, below = 0;
    for (uint32_t i = 0; i < WIDTH * HEIGHT; i++) {
        *(i < WIDTH * HEIGHT / 2 ? &above : &below) += image.rgba[i * 4 + 1] > 20;
    }
    CHECK(above > 20 && above < WIDTH * HEIGHT / 100 && below == 0);
#undef EXPECT_DARK
#undef DRAW
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(lantern));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(plain));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(sky));
    free(image.rgba);
    CHECK(validation_errors() == 0);
}

// The mirror's camera is the usual one with left and right swapped, and its image is far narrower than the world's.
static void test_mirror(const char *out_dir) {
    int32_t square = square_create((float[]){0.5f, 0.5f, 0.5f, 1});
    CHECK(square >= 0);
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    const float red[4] = {1, 0, 0, 1}, green[4] = {0, 1, 0, 1}, blue[4] = {0, 0, 1, 1};
    const TbDraw wall = draw_at(square, (float[]){1, 99, 99}, (float[]){8, 0, 0}, red);
    const TbQuad quad = {.x = 300, .y = 60, .w = 40, .h = 20, .colour = {1, 1, 1, 1}};
    TbMirror mirror = {.camera = camera_create(4, 1), .place = {200, 40, 240, 60}};
    for (int i = 0; i < 4; i++) {
        mirror.camera.view_projection[4 * i] *= -1;
    }
    mirror.camera.clear_colour[0] = mirror.camera.clear_colour[1] = 0;
    mirror.camera.clear_colour[2] = 1;
    // It is brighter in there, so its light is its own, but not so bright that the squares pale.
    for (int i = 0; i < 3; i++) {
        mirror.camera.light.from_above[i] = mirror.camera.light.from_below[i] = 0.4f;
    }
    // 30 pixels are the half of its height, so a square 2 m away is 30 pixels wide. The unseen one would hide all.
    TbDraw draws[] = {
        draw_at(square, ONE, (float[]){4, 8, 0}, green),   // left: x 252.5 to 267.5 without the swap
        draw_at(square, ONE, (float[]){4, -4, 2}, blue),   // right and up
        draw_at(square, (float[]){1, 99, 99}, (float[]){2, 0, 0}, WHITE),
        draw_at(square, ONE, (float[]){4, 8, 0}, (float[]){1, 1, 1, 0.5f}),
    };
    draws[2].flags = TB_DRAW_UNSEEN;
    draws[3].flags = TB_DRAW_GHOST;
    TbScene scene = {&camera, &wall, 1, NULL, 0, &quad, 1, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    Image bare = image_create(WIDTH, HEIGHT), image = image_create(WIDTH, HEIGHT);
    const uint32_t scales[] = {100, 70, 51, 50};
    for (uint32_t i = 0; i < sizeof scales / sizeof *scales; i++) {
        set(TB_QUALITY_MEDIUM, scales[i]);
        scene.mirror = NULL;
        scene.mirror_draw_count = 0;
        CHECK_CODE(TB_OK, draw(&scene, &bare));
        scene.mirror = &mirror;
        scene.mirror_draws = draws;
        scene.mirror_draw_count = 3;
        CHECK_CODE(TB_OK, draw(&scene, &image));
        if (i == 0) {
            image_save(&image, out_dir, "mirror");
        }
        // Each square is 15 pixels wide. What is on the left of the camera is on the right of a mirror's image.
        image_expect_light(&image, 380, 70, 0, 0.575f, 0, 1);
        image_expect_light(&image, 290, 55, 0, 0, 0.575f, 1);
        CHECK(memcmp(&image.rgba[(70 * WIDTH + 260) * 4], &image.rgba[(95 * WIDTH + 410) * 4], 4) == 0);
        image_expect(&image, 320, 70, 255, 255, 255, 0); // the display is on top
        // A smaller world blends into the half of its next pixel.
        const uint32_t edge = scales[i] == 100 ? 0 : 3;
        for (uint32_t y = 0; y < HEIGHT; y++) {
            for (uint32_t x = 0; x < WIDTH; x++) {
                const size_t at = (y * WIDTH + x) * 4;
                if (x + edge < 200 || x >= 440 + edge || y + edge < 40 || y >= 100 + edge) {
                    CHECK(memcmp(&bare.rgba[at], &image.rgba[at], 4) == 0);
                } else if (x >= 200 + edge && x + edge < 440 && y >= 40 + edge && y + edge < 100) {
                    CHECK(image.rgba[at] == 0 || (x >= 300 && x < 340)); // nothing of the red wall
                }
            }
        }
        scene.mirror_draw_count = 4;
        CHECK_CODE(TB_OK, draw(&scene, &image));
        CHECK(image.rgba[(70 * WIDTH + 380) * 4] > 50); // one sees the white one over the green one

        // Without an area or partly outside, there is none. The sums must not run over.
        const uint32_t nowhere[][4] = {{200, 40, 0, 60}, {200, 40, 240, 0}, {WIDTH, 0, 1, 1}, {401, 40, 240, 60},
                                       {200, 301, 240, 60}, {UINT32_MAX, 0, 2, 5}, {0, 0, UINT32_MAX, UINT32_MAX}};
        for (size_t j = 0; j < sizeof nowhere / sizeof *nowhere; j++) {
            TbMirror none = mirror;
            memcpy(none.place, nowhere[j], sizeof none.place);
            scene.mirror = &none;
            CHECK_CODE(TB_OK, draw(&scene, &image));
            CHECK(memcmp(bare.rgba, image.rgba, WIDTH * HEIGHT * 4) == 0);
        }
        // All of the image, and one pixel in its last corner.
        TbMirror other = mirror;
        scene.mirror = &other;
        memcpy(other.place, (uint32_t[]){0, 0, WIDTH, HEIGHT}, sizeof other.place);
        CHECK_CODE(TB_OK, draw(&scene, &image));
        image_expect(&image, 0, HEIGHT - 1, 0, 0, image.rgba[((HEIGHT - 1) * WIDTH) * 4 + 2], 0);
        memcpy(other.place, (uint32_t[]){WIDTH - 1, HEIGHT - 1, 1, 1}, sizeof other.place);
        CHECK_CODE(TB_OK, draw(&scene, &image));
    }
    set(TB_QUALITY_MEDIUM, 100);

    // Handles, flags and numbers.
    scene.mirror = &mirror;
    scene.mirror_draw_count = 1;
    TbDraw one = draws[0];
    scene.mirror_draws = &one;
    one.mesh = square + 1000;
    CHECK_CODE(TB_ERR_ARGUMENT, draw(&scene, &image));
    one.mesh = square;
    one.flags = 1u << 9;
    CHECK_CODE(TB_ERR_ARGUMENT, draw(&scene, &image));
    one.flags = 0;
    scene.mirror_draw_count = TB_MAX_DRAWS + 1;
    CHECK_CODE(TB_ERR_LIMIT, draw(&scene, &image));
    scene.mirror_draw_count = 1;
    for (size_t i = 0; i < sizeof mirror.camera / sizeof(float); i++) {
        ((float *)&mirror.camera)[i] = 3.4e38f;
    }
    mirror.camera.light.haze_density = 1;
    CHECK_CODE(TB_OK, draw(&scene, &image));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(square));
    free(bare.rgba);
    free(image.rgba);
    CHECK(validation_errors() == 0);
}

// Three pictures beside each other are the same as each of them alone, in the display and the mirror too, whatever the width is.
static void test_sides(const char *out_dir) {
    int32_t square = square_create((float[]){0.5f, 0.5f, 0.5f, 1});
    CHECK(square >= 0);
    const float red[4] = {1, 0, 0, 1}, green[4] = {0, 1, 0, 1}, blue[4] = {0, 0, 1, 1};
    const uint32_t high = 90, widths[] = {639, 640, 641};
    const uint32_t scales[] = {100, 70, 50};
    for (uint32_t i = 0; i < 9; i++) {
        const uint32_t wide = widths[i % 3], scale = scales[i / 3];
        set(TB_QUALITY_MEDIUM, scale);
        const uint32_t from = (2 * wide + 3) / 6, to = (4 * wide + 3) / 6;
        const uint32_t edges[4] = {0, from, to, wide};
        // Each has a wall and before it a small ghost, a wide one, and something unseen that would hide all.
        const float *colours[3] = {red, green, blue};
        TbDraw draws[3][4];
        TbCamera cameras[3];
        for (uint32_t part = 0; part < 3; part++) {
            cameras[part] = camera_create(edges[part + 1] - edges[part], high);
            cameras[part].view_projection[4] *= 1.0f + 0.1f * (float)part;
            draws[part][0] = draw_at(square, (float[]){1, 99, 99}, (float[]){8, 0, 0}, colours[part]);
            draws[part][1] = draw_at(square, (float[]){1, 99, 99}, (float[]){1, 0, 0}, WHITE);
            draws[part][1].flags = TB_DRAW_UNSEEN;
            draws[part][2] = draw_at(square, ONE, (float[]){4, (float)part, 0}, (float[]){1, 1, 1, 0.5f});
            draws[part][2].flags = TB_DRAW_GHOST;
            // Black, so that at its edges only the wall has noise. Two noises together can round to two steps.
            draws[part][3] = draw_at(square, (float[]){1, 0.2f, 0.2f}, (float[]){2, 0, 1.5f}, (float[]){0, 0, 0, 1});
        }
        const TbLineVertex lines[2] = {{{3, -90, -1}, {1, 1, 1, 1}}, {{3, 90, -1}, {1, 1, 1, 1}}};
        const TbQuad quads[2] = {{.x = 10, .y = 30, .w = 40, .h = 20, .colour = {1, 1, 0, 1}},
                                 {.x = 100, .y = 70, .w = 5, .h = 5, .colour = {0, 1, 1, 0.5f}}};
        TbMirror mirror = {.camera = camera_create(4, 1), .place = {60, 10, 80, 20}};
        mirror.camera.clear_colour[2] = 1;
        // Lists of different lengths: the left one is without its last draw. And its unseen one comes first, so that neither
        // side could go by the other's list.
        TbDraw side_draws[7] = {draws[0][1], draws[0][0], draws[0][2]};
        memcpy(side_draws + 3, draws[2], 4 * sizeof *side_draws);
        TbSide sides[2] = {{.draws = 3}, {.draws = 4}};
        memcpy(sides[0].view_projection, cameras[0].view_projection, sizeof sides[0].view_projection);
        memcpy(sides[1].view_projection, cameras[2].view_projection, sizeof sides[1].view_projection);
        TbScene scene = {&cameras[1], draws[1], 4, lines, 2, quads, 2, &mirror, draws[2], 1, sides, 2, side_draws, 7, NULL};
        Image image = image_create(wide, high);
        CHECK_CODE(TB_OK, draw(&scene, &image));
        if (i == 0) {
            image_save(&image, out_dir, "sides");
        }
        // The pixel in the corner of each part, and at its other end: no gap, and nothing of a neighbour.
        const uint32_t edge = scale == 100 ? 0 : 2;
        for (uint32_t part = 0; part < 3; part++) {
            for (uint32_t x = edges[part] + (part > 0 ? edge : 0); x < edges[part + 1] - (part < 2 ? edge : 0); x++) {
                const uint8_t *pixel = &image.rgba[((high - 1) * wide + x) * 4];
                CHECK(pixel[part] > 100 && pixel[(part + 1) % 3] == 0 && pixel[(part + 2) % 3] == 0);
            }
        }
        image_expect(&image, from + 12, 32, 255, 255, 0, 0);
        for (uint32_t part = 0; scale == 100 && part < 3; part++) {
            const bool is_middle = part == 1;
            TbScene alone = {&cameras[part], draws[part], part == 0 ? 3 : 4, lines, 2, quads, is_middle ? 2 : 0,
                             is_middle ? &mirror : NULL, draws[2], is_middle ? 1 : 0, NULL, 0, NULL, 0, NULL};
            Image own = image_create(edges[part + 1] - edges[part], high);
            CHECK_CODE(TB_OK, draw(&alone, &own));
            for (uint32_t y = 0; y < high; y++) {
                for (uint32_t x = 0; x < own.width * 4; x++) {
                    // The noise against bands goes by the place in the whole image.
                    CHECK(abs(image.rgba[(y * wide + edges[part]) * 4 + x] - own.rgba[y * own.width * 4 + x]) <= 1);
                }
            }
            free(own.rgba);
        }
        // A display may reach over the sides, and a mirror may not.
        const TbQuad all = {.x = -(float)from, .w = (float)wide, .h = (float)high, .colour = {1, 1, 1, 1}};
        scene.quads = &all;
        scene.quad_count = 1;
        CHECK_CODE(TB_OK, draw(&scene, &image));
        for (uint32_t x = 0; x < wide; x++) {
            image_expect(&image, x, high / 2, 255, 255, 255, 0);
        }
        scene.quad_count = 0;
        scene.mirror = NULL;
        Image without = image_create(wide, high);
        CHECK_CODE(TB_OK, draw(&scene, &without));
        mirror.place[2] = to - from - mirror.place[0] + 1;
        scene.mirror = &mirror;
        CHECK_CODE(TB_OK, draw(&scene, &image));
        CHECK(memcmp(image.rgba, without.rgba, (size_t)wide * high * 4) == 0);
        free(without.rgba);
        // An image so narrow that a part has no pixels.
        for (uint32_t narrow = 1; narrow < 4; narrow++) {
            Image few = image_create(narrow, 1);
            CHECK_CODE(TB_OK, draw(&scene, &few));
            free(few.rgba);
        }
        side_draws[6].mesh = square + 1000;
        CHECK_CODE(TB_ERR_ARGUMENT, draw(&scene, &image));
        scene.side_draw_count = TB_MAX_SIDE_DRAWS + 1;
        CHECK_CODE(TB_ERR_LIMIT, draw(&scene, &image));
        free(image.rgba);
    }
    set(TB_QUALITY_MEDIUM, 100);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(square));
    CHECK(validation_errors() == 0);
}

// The largest difference between a half of a picture for two eyes and another picture, and how many bytes differ by more than 1.
typedef struct Apart {
    int most;
    size_t count;
} Apart;

static Apart apart(const Image *both, uint32_t half, const Image *one) {
    CHECK(both->width == 2 * one->width && both->height == one->height);
    Apart found = {0};
    for (uint32_t y = 0; y < one->height; y++) {
        const uint8_t *a = &both->rgba[(y * both->width + half * one->width) * 4], *b = &one->rgba[y * one->width * 4];
        for (uint32_t i = 0; i < one->width * 4; i++) {
            const int by = abs(a[i] - b[i]);
            found.most = by > found.most ? by : found.most;
            found.count += by > 1;
        }
    }
    return found;
}

// What a camera sees that has moved, but not turned: out(p) = m(p - by).
static void matrix_move(float out[16], const float m[16], const float by[3]) {
    memmove(out, m, 16 * sizeof *m);
    for (int row = 0; row < 4; row++) {
        for (int i = 0; i < 3; i++) {
            out[12 + row] -= m[i * 4 + row] * by[i];
        }
    }
}

// A headset's two eyes, and the pane before them.
static void test_eyes(const char *out_dir) {
    int32_t square = square_create((float[]){0.5f, 0.5f, 0.5f, 1});
    int32_t shiny = plate_create((float[]){0.3f, 0.1f, 0.1f}, TB_MATERIAL_PAINT);
    CHECK(square >= 0 && shiny >= 0);
    TbCamera camera = camera_create(WIDTH, HEIGHT);
    TbLight *light = &camera.light;
    memcpy(light->sun_direction, (float[]){-0.6f, 0.8f, 0}, 12);
    memcpy(light->horizon, (float[]){0.2f, 0.4f, 0.7f}, 12);
    memcpy(light->zenith, (float[]){0.1f, 0.2f, 0.9f}, 12);
    light->haze_density = 0.05f;
    map_place(light, 1, (float[]){8, 0, 0}, 9, 20);
    TbDraw draws[] = {
        draw_at(square, (float[]){1, 9, 9}, (float[]){8, 0, 0}, WHITE),
        draw_at(square, ONE, (float[]){5, 2, 0}, WHITE), // throws a shadow
        draw_at(shiny, ONE, (float[]){4, -3, 1}, WHITE),
        draw_at(square, ONE, (float[]){3, 0, -2}, (float[]){1, 1, 0, 0.5f}),
    };
    draws[1].flags = TB_DRAW_MAP_MIDDLE;
    draws[3].flags = TB_DRAW_GHOST;
    const TbLineVertex lines[] = {{{6, 5, 1}, {1, 1, 1, 1}}, {{6, -5, 1}, {1, 1, 1, 1}}};
    const TbQuad quads[] = {{.x = 20, .y = 30, .w = 40, .h = 20, .colour = {1, 1, 0, 1}},
                            {.x = 50, .y = 40, .w = 60, .h = 50, .colour = {0, 0.5f, 1, 0.5f}},
                            {.x = 210, .y = 50, .w = 20, .h = 20, .colour = {1, 0, 1, 0.3f}}}; // on the mirror
    // Nothing in the mirror may make the pane transparent there.
    TbMirror mirror = {.camera = camera_create(4, 1), .place = {200, 40, 240, 60}};
    TbDraw behind = draw_at(square, (float[]){1, 9, 9}, (float[]){4, 0, 0}, (float[]){1, 0, 0, 0.3f});
    behind.flags = TB_DRAW_GHOST;
    // The pane fills the view, 2 m before the camera: its right is -y, and its lower end -z.
    TbHeadset headset = {.pane_width = WIDTH, .pane_height = HEIGHT};
    const float wide = 2.0f * WIDTH / HEIGHT, high = 2;
    memcpy(headset.pane, (float[16]){-2 * wide, 0, 0, 0, 0, 0, -2 * high, 0, 0, 0, 0, 0, wide, -2, high, 1}, sizeof headset.pane);
    // The seat is turned to the left, and the pane is where it would be without that.
    memcpy(headset.seat, (float[16]){0, 1, 0, 0, -1, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1}, sizeof headset.seat);
    for (int i = 0; i < 2; i++) {
        memcpy(headset.eyes[i].view_projection, camera.view_projection, sizeof camera.view_projection);
    }
    const TbScene plain = {&camera, draws, 4, lines, 2, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    Image one = image_create(WIDTH, HEIGHT), both = image_create(2 * WIDTH, HEIGHT);
    const uint32_t scales[] = {100, 70};
    for (int i = 0; i < 2; i++) {
        set(TB_QUALITY_MEDIUM, scales[i]);
        // Both at one place see what the camera sees, to the byte.
        TbScene scene = plain;
        CHECK_CODE(TB_OK, draw(&scene, &one));
        scene.headset = &headset;
        headset.flags = 0;
        CHECK_CODE(TB_OK, draw(&scene, &both));
        for (uint32_t half = 0; half < 2; half++) {
            CHECK(apart(&both, half, &one).most == 0);
        }
        // Display and mirror look the same on the pane as over the world. At a smaller scale, the mirror's edges blend.
        scene.quads = quads;
        scene.quad_count = 3;
        scene.mirror = &mirror;
        scene.mirror_draws = &behind;
        scene.mirror_draw_count = 1;
        scene.headset = NULL;
        CHECK_CODE(TB_OK, draw(&scene, &one));
        scene.headset = &headset;
        CHECK_CODE(TB_OK, draw(&scene, &both));
        if (i == 0) {
            image_save(&both, out_dir, "pane");
        }
        for (uint32_t half = 0; half < 2; half++) {
            const Apart found = apart(&both, half, &one);
            printf("the pane at %u%%: %zu bytes differ, by up to %d\n", scales[i], found.count, found.most);
            CHECK(i == 0 ? found.most <= 2 : found.count < 4 * 4 * (240 + 60) * 3);
        }
        // And with the whole picture on it, as on a screen.
        headset.flags = TB_PANE_HAS_WORLD;
        CHECK_CODE(TB_OK, draw(&scene, &both));
        for (uint32_t half = 0; half < 2; half++) {
            CHECK(apart(&both, half, &one).most <= 1);
        }
    }
    set(TB_QUALITY_MEDIUM, 100);
    headset.flags = 0;

    // Eyes that are 64 mm apart see the edge of something 0.5 m away 0.064 / 0.5 * 180 = 23 pixels apart, the left one further to
    // the right, and one of something 8 m away 1.4 pixels.
    TbDraw post = draw_at(square, (float[]){1, 0.05f, 0.05f}, (float[]){0.5f, 0, 0}, (float[]){1, 0, 0, 1});
    TbScene scene = {&camera, &post, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, &headset};
    light->haze_density = 0;
    memset(light->maps, 0, sizeof light->maps);
    float middles[2];
    for (int far = 0; far < 2; far++) {
        if (far) {
            post = draw_at(square, (float[]){1, 0.8f, 0.8f}, (float[]){8, 0, 0}, (float[]){1, 0, 0, 1});
        }
        for (int i = 0; i < 2; i++) {
            memcpy(headset.eyes[i].place, (float[]){0, i == 0 ? 0.032f : -0.032f, 0}, 12);
            matrix_move(headset.eyes[i].view_projection, camera.view_projection, headset.eyes[i].place);
        }
        CHECK_CODE(TB_OK, draw(&scene, &both));
        for (uint32_t half = 0; half < 2; half++) {
            uint32_t sum = 0, count = 0;
            for (uint32_t x = 0; x < WIDTH; x++) {
                const uint8_t *pixel = &both.rgba[(HEIGHT / 2 * 2 * WIDTH + half * WIDTH + x) * 4];
                if (pixel[0] > 100) {
                    sum += x;
                    count++;
                }
            }
            CHECK(count > 0);
            middles[half] = (float)sum / (float)count + 0.5f;
        }
        const float wanted = 0.064f / (far ? 8.0f : 0.5f) * 180;
        printf("eyes: %.2f pixels apart, %.2f calculated\n", (double)(middles[0] - middles[1]), (double)wanted);
        CHECK(fabsf(middles[0] - middles[1] - wanted) <= 1 && middles[0] > 320 && middles[1] < 320);
    }

    // An eye elsewhere sees what a camera there sees: its haze and what is mirrored go by the eye, shadows by the camera.
    light->haze_density = 0.05f;
    map_place(light, 1, (float[]){8, 0, 0}, 9, 20);
    const float place[3] = {0.5f, 1.5f, 0.75f};
    for (int i = 0; i < 2; i++) {
        memcpy(headset.eyes[i].place, place, sizeof place);
        matrix_move(headset.eyes[i].view_projection, camera.view_projection, place);
    }
    scene = plain;
    scene.headset = &headset;
    CHECK_CODE(TB_OK, draw(&scene, &both));
    TbCamera there = camera;
    map_place(&there.light, 1, (float[]){8 - place[0], -place[1], -place[2]}, 9, 20);
    TbDraw moved[4];
    memcpy(moved, draws, sizeof moved);
    for (int i = 0; i < 4; i++) {
        for (int axis = 0; axis < 3; axis++) {
            moved[i].transform[12 + axis] -= place[axis];
        }
    }
    TbLineVertex moved_lines[2] = {lines[0], lines[1]};
    for (int i = 0; i < 2; i++) {
        for (int axis = 0; axis < 3; axis++) {
            moved_lines[i].position[axis] -= place[axis];
        }
    }
    scene = (TbScene){&there, moved, 4, moved_lines, 2, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL};
    CHECK_CODE(TB_OK, draw(&scene, &one));
    for (uint32_t half = 0; half < 2; half++) {
        const Apart found = apart(&both, half, &one);
        printf("an eye elsewhere: %zu bytes differ, by up to %d\n", found.count, found.most);
        CHECK(found.count < 200); // at edges, by rounding
    }

    // Both halves are of the same size, and a pane has to fit the graphics card.
    scene = plain;
    scene.headset = &headset;
    Image odd = image_create(2 * WIDTH - 1, 2);
    CHECK_CODE(TB_ERR_ARGUMENT, draw(&scene, &odd));
    free(odd.rgba);
    headset.pane_width = UINT32_MAX;
    CHECK_CODE(TB_ERR_LIMIT, draw(&scene, &both));
    headset.pane_width = headset.pane_height = 1;
    CHECK_CODE(TB_OK, draw(&scene, &both));
    free(one.rgba);
    free(both.rgba);
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(square));
    CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(shiny));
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
        CHECK_CODE(TB_ERR_ARGUMENT, draw(&(TbScene){&camera, draws, 2, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image));
        CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_destroy(bad[i]));
    }
    TbDraw flagged = draw_at(mesh, ONE, (float[]){4, 0, 0}, WHITE);
    for (int bit = 8; bit < 32; bit++) {
        flagged.flags = 1u << bit;
        CHECK_CODE(TB_ERR_ARGUMENT, draw(&(TbScene){&camera, &flagged, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image));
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
    CHECK_CODE(TB_ERR_ARGUMENT, draw(&(TbScene){&camera, NULL, 0, lines, 3, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image));

    TbVertex vertices[3] = {0};
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(vertices, 3, (uint32_t[]){0, 1, 3}, 3));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(vertices, 3, (uint32_t[]){0, 1, UINT32_MAX}, 3));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(vertices, 3, (uint32_t[]){0, 1, 2, 0}, 4));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(vertices, 3, NULL, 0));
    CHECK_CODE(TB_ERR_ARGUMENT, tb_gfx_mesh_create(NULL, 0, (uint32_t[]){0, 0, 0}, 3));
    vertices[1].place[1] = INFINITY;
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
    for (size_t i = 0; i < sizeof camera.light / sizeof(float); i++) {
        ((float *)&camera.light)[i] = huge;
    }
    camera.clear_colour[0] = huge;
    camera.light.haze_density = 1;
    for (uint32_t flags = 0; flags <= TB_DRAW_ALL_FLAGS; flags++) {
        draws[0].flags = draws[1].flags = flags;
        CHECK_CODE(TB_OK, draw(&(TbScene){&camera, draws, 2, wild, 2, &quad, 1, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image));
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
        // So each is a draw call of its own, and every second one is four.
        draws[i].flags = i & 1 ? TB_DRAW_MAP_NEAR | TB_DRAW_MAP_MIDDLE | TB_DRAW_MAP_FAR : 0;
    }
    const TbMirror mirror = {camera, {4, 4, 8, 8}};
    TbScene scene = {&camera, draws, TB_MAX_DRAWS, lines, TB_MAX_LINE_VERTICES, quads, TB_MAX_QUADS,
                     &mirror, draws, TB_MAX_DRAWS, NULL, 0, NULL, 0, NULL};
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
            CHECK_CODE(TB_OK, draw(&(TbScene){&camera, &one, 1, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image));
            float level = live[at].level;
            image_expect_light(&image, 8, 8, level, level, level, 1);
            CHECK_CODE(TB_OK, tb_gfx_mesh_destroy(live[at].mesh));
        }
        float level = (float)((random >> 20) & 255) / 255.0f;
        live[at].level = level;
        for (uint32_t i = 0; i < count; i++) { // one triangle that fills the view, repeated
            const float corner[3][2] = {{-1, -1}, {3, -1}, {-1, 3}};
            vertices[i] = (TbVertex){{0, corner[i % 3][0], corner[i % 3][1]}, {level, level, level}, {0, 0}, {-32767, 0}, TB_MATERIAL_GLOW};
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
    enum { FILES = 21 };
    static const char *const names[FILES] = {"mesh.vert", "mesh.frag", "map.vert", "line.vert",
                                             "line.frag", "screen.vert", "quad.vert", "quad.frag",
                                             "pane.vert", "photo_mesh.frag", "photo_leaves.frag", "photo_line.frag", "photo_leaf.frag",
                                             "photo_shade.frag", "photo_soft.frag", "photo_first.frag", "photo_down.frag",
                                             "photo_up.frag", "photo_end.frag", "leaf.vert", "leaf.frag"};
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
    // `path` is the last one now, leaf.frag.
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
        // Each covers the whole picture and the whole map, and is nearer than the one before to the camera and the sun.
        draws[i] = draw_at(square, (float[]){1, 99, 99}, (float[]){50 - 0.1f * (float)i, 0, 0}, WHITE);
        draws[MANY + i] = draws[i];
        draws[MANY + i].flags = TB_DRAW_MAP_NEAR | TB_DRAW_UNSEEN;
        quads[i] = (TbQuad){.w = 1280, .h = 720, .colour = {1, 1, 1, 0.5f}};
    }
    TbCamera camera = camera_create(1280, 720);
    map_place(&camera.light, 0, (float[]){30, 0, 0}, 8, 40);
    Image image = image_create(1280, 720);
    TbStats none = times_of(&(TbScene){&camera, NULL, 0, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image);
    TbStats world = times_of(&(TbScene){&camera, draws, MANY, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image);
    TbStats shadows = times_of(&(TbScene){&camera, &draws[MANY], MANY, NULL, 0, NULL, 0, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image);
    TbStats display = times_of(&(TbScene){&camera, NULL, 0, NULL, 0, quads, MANY, NULL, NULL, 0, NULL, 0, NULL, 0, NULL}, &image);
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
    CHECK_CODE(TB_ERR_STATE, tb_gfx_graphics_set(TB_QUALITY_LOW, 0));
    tb_gfx_shutdown(); // does nothing

    CHECK_CODE(TB_OK, tb_gfx_init(NULL, &CONFIG, argv[1]));
    test_scene(argv[2]);
    test_shadows(argv[2]);
    test_below_car(argv[2]);
    test_see_through(argv[2]);
    test_net();
    test_materials();
    test_haze(argv[2]);
    test_images();
    test_leaves(argv[2]);
    test_lamps(argv[2]);
    test_levels();
    test_photo();
    test_scales(argv[2]);
    test_mirror(argv[2]);
    test_sides(argv[2]);
    test_eyes(argv[2]);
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
