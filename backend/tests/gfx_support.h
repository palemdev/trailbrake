// Shared by the gfx tests. They call tb_gfx_* directly, so they need neither api.c nor platform.c.
#ifndef GFX_SUPPORT_H
#define GFX_SUPPORT_H

#include "gfx_internal.h"

#define CHECK(condition) gfx_check((condition), __FILE__, __LINE__, #condition)
#define CHECK_CODE(expected, actual) gfx_check_code((expected), (actual), __FILE__, __LINE__, #actual)
void gfx_check(bool ok, const char *file, int line, const char *what); // exits on failure
void gfx_check_code(int32_t expected, int32_t actual, const char *file, int line, const char *what);

typedef struct Image {
    uint32_t width, height;
    uint8_t *rgba;
} Image;
Image image_create(uint32_t width, uint32_t height);
void image_save(const Image *image, const char *dir, const char *name); // as PPM, without alpha
// Fails unless the pixel is within `tolerance` of the sRGB colour, per channel.
void image_expect(const Image *image, uint32_t x, uint32_t y, int r, int g, int b, int tolerance);

uint64_t validation_errors(void);
uint8_t srgb(float linear);

// A camera at the origin that looks along +x, with a vertical field of view of 90 degrees.
TbCamera camera_create(uint32_t width, uint32_t height);
// Scales, then moves.
TbDraw draw_at(int32_t mesh, const float scale[3], const float position[3], const float tint[4]);
// A square from -1 to 1 in y and z that faces the camera, in one colour.
int32_t square_create(const float colour[4]);
int32_t cube_create(void); // -1 to 1, white

#endif
