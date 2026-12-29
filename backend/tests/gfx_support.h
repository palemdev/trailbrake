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
// What the screen shows of linear light in the world: linear too, after the shaders' tone curve.
void light_shown(float light[3]);
float grey_shown(float light);
// Like image_expect, for linear light in the world, which goes through the shaders' tone curve first.
void image_expect_light(const Image *image, uint32_t x, uint32_t y, float r, float g, float b, int tolerance);

// A camera at the origin that looks along +x, with a vertical field of view of 90 degrees. The sun is behind it, of
// brightness 0.75. The sky and the ground give 0.25 from all sides, but nothing to mirror. There are no shadows.
TbCamera camera_create(uint32_t width, uint32_t height);
// Scales, then moves.
TbDraw draw_at(int32_t mesh, const float scale[3], const float position[3], const float tint[4]);
// Places a shadow map that looks along the sun's rays, which have to be level. Its middle is `middle`, and it reaches
// `half` to each side, and `depth` towards the sun and away from it.
void map_place(TbLight *light, uint32_t map, const float middle[3], float half, float depth);
// A square from -1 to 1 in y and z that faces the camera, in one colour. The fourth part is how much of the sky it sees.
int32_t square_create(const float colour[4]);
int32_t plate_create(const float colour[3], uint32_t material); // the same square, which sees all of the sky
// With `share` of 255 of another material over it.
int32_t covered_create(const float colour[3], uint32_t material, uint32_t over, uint32_t share);
int32_t cube_create(void); // -1 to 1, white

#endif
