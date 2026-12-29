#include "gfx_support.h"
#include <math.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>

// api.c has the real one. This one stands in while that isn't linked.
__attribute__((weak)) void tb_log(const char *format, ...) {
    va_list args;
    va_start(args, format);
    fputs("tb: ", stderr);
    vfprintf(stderr, format, args);
    fputc('\n', stderr);
    va_end(args);
}

// Without a report about leaks, which would bury the reason.
static _Noreturn void fail(void) {
    fflush(NULL);
    _Exit(1);
}

void gfx_check(bool ok, const char *file, int line, const char *what) {
    if (!ok) {
        fprintf(stderr, "%s:%d: failed: %s\n", file, line, what);
        fail();
    }
}

void gfx_check_code(int32_t expected, int32_t actual, const char *file, int line, const char *what) {
    if (expected != actual) {
        fprintf(stderr, "%s:%d: failed: %s gave %d, not %d\n", file, line, what, actual, expected);
        fail();
    }
}

Image image_create(uint32_t width, uint32_t height) {
    Image image = {width, height, malloc((size_t)width * height * 4)};
    CHECK(image.rgba != NULL);
    return image;
}

void image_save(const Image *image, const char *dir, const char *name) {
    char path[4096];
    snprintf(path, sizeof path, "%s/%s.ppm", dir, name);
    FILE *file = fopen(path, "wb");
    CHECK(file != NULL);
    fprintf(file, "P6 %u %u 255\n", image->width, image->height);
    for (size_t i = 0; i < (size_t)image->width * image->height; i++) {
        fwrite(&image->rgba[i * 4], 1, 3, file);
    }
    CHECK(fclose(file) == 0);
}

void image_expect(const Image *image, uint32_t x, uint32_t y, int r, int g, int b, int tolerance) {
    const uint8_t *pixel = &image->rgba[((size_t)y * image->width + x) * 4];
    if (abs(pixel[0] - r) > tolerance || abs(pixel[1] - g) > tolerance || abs(pixel[2] - b) > tolerance) {
        fprintf(stderr, "pixel %u,%u is %d %d %d, not %d %d %d\n", x, y, pixel[0], pixel[1], pixel[2], r, g, b);
        fail();
    }
}

uint64_t validation_errors(void) {
    TbStats stats = {0};
    tb_gfx_stats(&stats);
    return stats.validation_errors;
}

uint8_t srgb(float linear) {
    float value = linear <= 0.0031308f ? linear * 12.92f : 1.055f * powf(linear, 1.0f / 2.4f) - 0.055f;
    return (uint8_t)lroundf(value * 255.0f);
}

// A copy of `display` in light.glsl, with the numbers written out.
void light_shown(float light[3]) {
    const float bright = 0.2126f * light[0] + 0.7152f * light[1] + 0.0722f * light[2];
    const float gain = powf((bright + 0.03f) / 0.23f, 0.22f);
    for (int i = 0; i < 3; i++) {
        light[i] = fmaxf(1.1f * light[i] - 0.1f * bright, 0) * gain;
    }
    const float peak = fmaxf(light[0], fmaxf(light[1], light[2]));
    if (peak > 0.72f) {
        float shown = 1 - 0.0784f / (peak - 0.44f);
        float pale = 1 - 1 / (0.15f * (peak - shown) + 1);
        for (int i = 0; i < 3; i++) {
            light[i] = light[i] * shown / peak * (1 - pale) + shown * pale;
        }
    }
}

float grey_shown(float light) {
    float grey[3] = {light, light, light};
    light_shown(grey);
    return grey[0];
}

void image_expect_light(const Image *image, uint32_t x, uint32_t y, float r, float g, float b, int tolerance) {
    float light[3] = {r, g, b};
    light_shown(light);
    image_expect(image, x, y, srgb(light[0]), srgb(light[1]), srgb(light[2]), tolerance);
}

TbCamera camera_create(uint32_t width, uint32_t height) {
    const float near = 0.1f;
    TbCamera camera = {
        .clear_colour = {0.05f, 0.1f, 0.2f, 1},
        .light = {
            .sun_direction = {-1, 0, 0},
            .sun_colour = {0.75f, 0.75f, 0.75f},
            .from_above = {0.25f, 0.25f, 0.25f},
            .from_below = {0.25f, 0.25f, 0.25f},
        },
    };
    float *m = camera.view_projection;
    m[3] = 1;                             // w = x
    m[4] = -(float)height / (float)width; // right is -y
    m[9] = -1;                            // down is -z
    m[14] = near;                         // depth = near / x: 1 at the near plane, 0 at infinity
    return camera;
}

TbDraw draw_at(int32_t mesh, const float scale[3], const float position[3], const float tint[4]) {
    TbDraw draw = {.mesh = mesh};
    for (int i = 0; i < 3; i++) {
        draw.transform[i * 5] = scale[i];
        draw.transform[12 + i] = position[i];
    }
    draw.transform[15] = 1;
    for (int i = 0; i < 4; i++) {
        draw.tint[i] = tint[i];
    }
    return draw;
}

void map_place(TbLight *light, uint32_t map, const float middle[3], float half, float depth) {
    const float *sun = light->sun_direction;
    const float axes[3][3] = {{sun[1], -sun[0], 0}, {0, 0, 1}, {sun[0], sun[1], sun[2]}};
    const float scale[3] = {1 / half, 1 / half, 0.5f / depth}, offset[3] = {0, 0, 0.5f};
    float *m = light->maps[map];
    for (int row = 0; row < 3; row++) {
        m[12 + row] = offset[row];
        for (int i = 0; i < 3; i++) {
            m[i * 4 + row] = axes[row][i] * scale[row];
            m[12 + row] -= axes[row][i] * scale[row] * middle[i];
        }
    }
    m[15] = 1;
}

static int32_t square_with(const float colour[3], uint32_t surface) {
    TbVertex vertices[4];
    for (int i = 0; i < 4; i++) {
        vertices[i] = (TbVertex){
            .position = {0, i & 1 ? 1.0f : -1.0f, i & 2 ? 1.0f : -1.0f},
            .packed_normal = {-32767, 0},
            .colour = {colour[0], colour[1], colour[2]},
            .surface = surface,
        };
    }
    const uint32_t indices[] = {0, 1, 2, 2, 1, 3};
    return tb_gfx_mesh_create(vertices, 4, indices, 6);
}

int32_t square_create(const float colour[4]) {
    return square_with(colour, (uint32_t)lroundf(colour[3] * 255) << 8 | TB_MATERIAL_PLAIN);
}

int32_t plate_create(const float colour[3], uint32_t material) {
    return square_with(colour, 255u << 8 | material);
}

int32_t covered_create(const float colour[3], uint32_t material, uint32_t over, uint32_t share) {
    return square_with(colour, share << 24 | over << 16 | 255u << 8 | material);
}

int32_t cube_create(void) {
    TbVertex vertices[24];
    uint32_t indices[36];
    for (uint32_t face = 0; face < 6; face++) {
        uint32_t axis = face / 2;
        float side = face & 1 ? 1.0f : -1.0f;
        for (uint32_t i = 0; i < 4; i++) {
            TbVertex vertex = {.colour = {1, 1, 1}, .surface = 255u << 8};
            vertex.position[axis] = side;
            vertex.position[(axis + 1) % 3] = i & 1 ? 1.0f : -1.0f;
            vertex.position[(axis + 2) % 3] = i & 2 ? 1.0f : -1.0f;
            if (axis < 2) {
                vertex.packed_normal[axis] = side > 0 ? 32767 : -32767;
            } else if (side < 0) {
                vertex.packed_normal[0] = vertex.packed_normal[1] = 32767;
            }
            vertices[face * 4 + i] = vertex;
        }
        const uint32_t corners[] = {0, 1, 2, 2, 1, 3};
        for (uint32_t i = 0; i < 6; i++) {
            indices[face * 6 + i] = face * 4 + corners[i];
        }
    }
    return tb_gfx_mesh_create(vertices, 24, indices, 36);
}
