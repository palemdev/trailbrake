// The graphics of the demo in a browser: what gfx*.c and vr.c do behind tb_internal.h, with WebGL2 in place of Vulkan.
// tools/web/build compiles it, with the shaders that shaders.py makes of those in backend/shaders.
//
// Images are drawn with Vulkan's own clip space (EXT_clip_control), row 0 on top, and turned over only for the canvas.
// There is no headset and no monitor at the side, so those parts of a scene count for nothing.
#include "tb_internal.h"
#include <GLES3/gl3.h>
#include <emscripten/em_js.h>
#include <emscripten/emscripten.h>
#include <emscripten/html5.h>
#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define MAX_MESHES 4096
#define MAX_TEXTURES 1024
// More pixels than this of the world cost a laptop too much, so a large screen gets them enlarged, unless the player says
// how many they want.
#define MOST_PIXELS (1920.0 * 1200.0)
// If so many frames in a row take longer than this on average, in ms, the quality falls, unless the player has chosen one.
#define JUDGED_FRAMES 150
#define SLOW_FRAME 23.0
#define BPTC 0x8E8C // of EXT_texture_compression_bptc, and the next one is the same in sRGB
#define ANISOTROPY 0x84FE
typedef struct { GLuint vao, buffer, indices; GLsizei count; } Mesh;
typedef struct { GLuint name; } Texture;
// As in gfx_quality.c.
typedef struct { uint32_t side, mask, samples; bool grain; } Level;
static const Level LEVELS[] = {{0}, {1024, 13, 1, false}, {2048, 15, 3, true}, {3072, 15, 4, true}};
typedef struct {
    float sun[4], sunlight[4], horizon[4], middle[4], zenith[4], glow[4], from_above[4], from_below[4], trees[4], eye[4];
    float maps[TB_SHADOW_MAPS][16], cars[TB_DARK_CARS][16], car_sizes[TB_DARK_CARS][4], texels[4], detail[4], viewer[4], land[4], clouds[4];
    float wet[4], puddles[TB_PUDDLES][4], puddle_depths[TB_PUDDLES];
    float lamps[4], pools[4], pool_place[4], inside[4], rain[4], place[4];
} Block;
// In the order of `Frame` in light.glsl, as `TbFrameBlock` is. The compiler can't compare them. shaders.py --check compares the names, not the sizes.
_Static_assert(offsetof(Block, wet) == 816 && offsetof(Block, lamps) == offsetof(Block, wet) + 176 && sizeof(Block) == offsetof(Block, wet) + 272, "uniform block layout");
enum { P_MESH, P_GHOST_DEPTH, P_GHOST, P_GLASS, P_LINE, P_LEAVES, P_MAP, P_MAP_LEAVES, P_SCREEN, P_QUAD, P_CANVAS, P_COUNT };
static struct {
    bool lost; // the browser has taken the graphics card away
    GLuint programs[P_COUNT];
    GLint pushes[P_COUNT], clip, origin;
    Mesh meshes[MAX_MESHES];
    Texture textures[MAX_TEXTURES];
    GLuint images[TB_IMAGE_KINDS], none, none_sheet;
    bool has[TB_IMAGE_KINDS];
    GLuint maps, map_frames[TB_SHADOW_MAPS];
    uint32_t map_side, quality, scale; // the last is 0 if it is left to us
    bool is_automatic, was_slow;
    double woke, waited; // when the last frame began, and the sum of the last ones in ms
    uint32_t judged;
    GLuint block, stream, plain_vao, line_vao, quad_vao;
    GLuint ms_frame, ms_colour, ms_depth, world_frame, world, final_frame, final;
    uint32_t width, height, ww, wh; // of the final image and of the world
    uint64_t frames;
} g;

// Depth from 0 to 1, as the matrices have it.
EM_JS(int, web_clip_control, (void), {
    const e = GLctx.getExtension('EXT_clip_control');
    if (!e) return 0;
    e.clipControlEXT(e.LOWER_LEFT_EXT, e.ZERO_TO_ONE_EXT);
    return 1;
});
// 0 if the browser can't have what the pictures need.
EM_JS(int, web_can_draw, (void), {
    const card = GLctx.getExtension('WEBGL_debug_renderer_info');
    console.info('The graphics card is ' + GLctx.getParameter(card ? card.UNMASKED_RENDERER_WEBGL : GLctx.RENDERER));
    GLctx.getExtension('EXT_texture_filter_anisotropic');
    return GLctx.getExtension('EXT_texture_compression_bptc') ? 1 : 0;
});

static bool on_lost(int type, const void *reserved, void *data) {
    (void)type; (void)reserved; (void)data;
    g.lost = true;
    return true;
}

static GLuint shader(GLenum kind, const char *name) {
    char path[128];
    snprintf(path, sizeof path, "/shaders/%s", name);
    FILE *file = fopen(path, "rb");
    if (!file) { tb_log("%s is missing", path); return 0; }
    static char text[1 << 17];
    const size_t length = fread(text, 1, sizeof text - 1, file);
    fclose(file);
    text[length] = 0;
    const char *source = text;
    GLuint out = glCreateShader(kind);
    glShaderSource(out, 1, &source, NULL);
    glCompileShader(out);
    GLint good = 0;
    glGetShaderiv(out, GL_COMPILE_STATUS, &good);
    if (!good) { static char log[4096]; glGetShaderInfoLog(out, sizeof log, NULL, log); tb_log("%s: %s", name, log); }
    return out;
}

static bool program(int which, const char *vert, const char *frag, const char *push) {
    const GLuint p = glCreateProgram(), first = shader(GL_VERTEX_SHADER, vert), second = shader(GL_FRAGMENT_SHADER, frag);
    if (!first || !second) return false;
    glAttachShader(p, first);
    glAttachShader(p, second);
    glLinkProgram(p);
    GLint good = 0;
    glGetProgramiv(p, GL_LINK_STATUS, &good);
    if (!good) { static char log[4096]; glGetProgramInfoLog(p, sizeof log, NULL, log); tb_log("%s %s: %s", vert, frag, log); return false; }
    g.programs[which] = p;
    g.pushes[which] = push ? glGetUniformLocation(p, push) : -1;
    glUseProgram(p);
    static const char *NAMES[] = {"shadow_maps", "colours", "leanings", "sheets", "image"};
    for (int i = 0; i < 5; i++) glUniform1i(glGetUniformLocation(p, NAMES[i]), i);
    glUniform1i(glGetUniformLocation(p, "lamp_map"), 4); // no program has `image` too
    GLuint block = glGetUniformBlockIndex(p, "Frame");
    if (block != GL_INVALID_INDEX) glUniformBlockBinding(p, block, 0);
    return true;
}

static void sampling(GLenum target, GLint min, GLint wrap) {
    glTexParameteri(target, GL_TEXTURE_MIN_FILTER, min);
    glTexParameteri(target, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
    glTexParameteri(target, GL_TEXTURE_WRAP_S, wrap);
    glTexParameteri(target, GL_TEXTURE_WRAP_T, wrap);
}

static void maps_make(void) {
    const uint32_t side = LEVELS[g.quality].side;
    if (side == g.map_side) return;
    glDeleteTextures(1, &g.maps);
    glGenTextures(1, &g.maps);
    glActiveTexture(GL_TEXTURE0);
    glBindTexture(GL_TEXTURE_2D_ARRAY, g.maps);
    glTexStorage3D(GL_TEXTURE_2D_ARRAY, 1, GL_DEPTH_COMPONENT16, (GLsizei)side, (GLsizei)side, TB_SHADOW_MAPS);
    sampling(GL_TEXTURE_2D_ARRAY, GL_LINEAR, GL_CLAMP_TO_EDGE);
    glTexParameteri(GL_TEXTURE_2D_ARRAY, GL_TEXTURE_COMPARE_MODE, GL_COMPARE_REF_TO_TEXTURE);
    glTexParameteri(GL_TEXTURE_2D_ARRAY, GL_TEXTURE_COMPARE_FUNC, GL_GEQUAL);
    if (!g.map_frames[0]) glGenFramebuffers(TB_SHADOW_MAPS, g.map_frames);
    for (int i = 0; i < (int)TB_SHADOW_MAPS; i++) {
        glBindFramebuffer(GL_FRAMEBUFFER, g.map_frames[i]);
        glFramebufferTextureLayer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, g.maps, 0, i);
        const GLenum nothing = GL_NONE;
        glDrawBuffers(1, &nothing);
        glReadBuffer(GL_NONE);
    }
    g.map_side = side;
}

static void buffer_make(GLuint *name, GLenum format, uint32_t w, uint32_t h, GLenum attachment) {
    if (!*name) glGenRenderbuffers(1, name);
    glBindRenderbuffer(GL_RENDERBUFFER, *name);
    glRenderbufferStorageMultisample(GL_RENDERBUFFER, 4, format, (GLsizei)w, (GLsizei)h);
    glFramebufferRenderbuffer(GL_FRAMEBUFFER, attachment, GL_RENDERBUFFER, *name);
}
static void texture_target(GLuint *name, GLuint *frame, uint32_t w, uint32_t h) {
    glDeleteTextures(1, name);
    glGenTextures(1, name);
    glActiveTexture(GL_TEXTURE4);
    glBindTexture(GL_TEXTURE_2D, *name);
    glTexStorage2D(GL_TEXTURE_2D, 1, GL_SRGB8_ALPHA8, (GLsizei)w, (GLsizei)h);
    sampling(GL_TEXTURE_2D, GL_LINEAR, GL_CLAMP_TO_EDGE);
    if (!*frame) glGenFramebuffers(1, frame);
    glBindFramebuffer(GL_FRAMEBUFFER, *frame);
    glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, *name, 0);
}
static uint32_t scale_of(uint32_t w, uint32_t h) {
    if (g.scale) return g.scale;
    const double pixels = (double)w * h, most = pixels > MOST_PIXELS ? 100 * sqrt(MOST_PIXELS / pixels) : 100;
    return (uint32_t)SDL_max(g.quality == TB_QUALITY_LOW ? 0.7 * most : most, 30.0);
}
static void targets_make(uint32_t w, uint32_t h) {
    const uint32_t ww = SDL_max((w * scale_of(w, h) + 50) / 100, 1), wh = SDL_max((h * scale_of(w, h) + 50) / 100, 1);
    if (g.width == w && g.height == h && g.ww == ww && g.wh == wh) return;
    if (!g.ms_frame) glGenFramebuffers(1, &g.ms_frame);
    glBindFramebuffer(GL_FRAMEBUFFER, g.ms_frame);
    buffer_make(&g.ms_colour, GL_SRGB8_ALPHA8, ww, wh, GL_COLOR_ATTACHMENT0);
    buffer_make(&g.ms_depth, GL_DEPTH_COMPONENT32F, ww, wh, GL_DEPTH_ATTACHMENT);
    if (glCheckFramebufferStatus(GL_FRAMEBUFFER) != GL_FRAMEBUFFER_COMPLETE) tb_log("the framebuffer isn't complete");
    texture_target(&g.world, &g.world_frame, ww, wh);
    texture_target(&g.final, &g.final_frame, w, h);
    g.width = w; g.height = h; g.ww = ww; g.wh = wh;
}

int32_t tb_gfx_init(SDL_Window *window, const TbConfig *config, const char *shader_dir) {
    (void)window; (void)config; (void)shader_dir; // the shaders are part of the program
    EmscriptenWebGLContextAttributes a;
    emscripten_webgl_init_context_attributes(&a);
    a.majorVersion = 2; a.antialias = false; a.alpha = false; a.depth = false;
    a.powerPreference = EM_WEBGL_POWER_PREFERENCE_HIGH_PERFORMANCE;
    EMSCRIPTEN_WEBGL_CONTEXT_HANDLE c = emscripten_webgl_create_context("#canvas", &a);
    if (c <= 0) { tb_log("there is no WebGL2: %d", (int)c); return TB_ERR_GRAPHICS; }
    emscripten_webgl_make_context_current(c);
    emscripten_set_webglcontextlost_callback("#canvas", NULL, true, on_lost);
    if (!web_clip_control() || !web_can_draw()) { tb_log("WebGL2 can't do all that the pictures need"); return TB_ERR_GRAPHICS; }
    bool good = program(P_MESH, "mesh.vert", "mesh0.frag", "push_view_projection")
        && program(P_GHOST_DEPTH, "mesh.vert", "none.frag", "push_view_projection")
        && program(P_GHOST, "mesh.vert", "mesh1.frag", "push_view_projection")
        && program(P_GLASS, "mesh.vert", "mesh2.frag", "push_view_projection")
        && program(P_LEAVES, "mesh.vert", "mesh3.frag", "push_view_projection")
        && program(P_LINE, "line.vert", "line.frag", "push_view_projection")
        && program(P_MAP, "map.vert", "none.frag", "push_from_place")
        && program(P_MAP_LEAVES, "leaf.vert", "leaf.frag", "push_from_place")
        && program(P_SCREEN, "screen.vert", "quad.frag", NULL)
        && program(P_QUAD, "quad.vert", "quad.frag", NULL)
        && program(P_CANVAS, "screen.vert", "canvas.frag", NULL);
    if (!good) return TB_ERR_FILE;
    g.clip = glGetUniformLocation(g.programs[P_QUAD], "push_clip_per_pixel");
    g.origin = glGetUniformLocation(g.programs[P_QUAD], "push_origin");
    glGenBuffers(1, &g.block);
    glGenBuffers(1, &g.stream);
    glGenVertexArrays(1, &g.plain_vao);
    glGenVertexArrays(1, &g.line_vao);
    glGenVertexArrays(1, &g.quad_vao);
    g.quality = TB_QUALITY_MEDIUM;
    g.is_automatic = true;
    const uint8_t white[4] = {255, 255, 255, 255};
    glGenTextures(1, &g.none);
    glActiveTexture(GL_TEXTURE1);
    glBindTexture(GL_TEXTURE_2D_ARRAY, g.none);
    glTexImage3D(GL_TEXTURE_2D_ARRAY, 0, GL_RGBA8, 1, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, white);
    sampling(GL_TEXTURE_2D_ARRAY, GL_LINEAR, GL_REPEAT);
    glGenTextures(1, &g.textures[0].name);
    glActiveTexture(GL_TEXTURE4);
    glBindTexture(GL_TEXTURE_2D, g.textures[0].name);
    glTexImage2D(GL_TEXTURE_2D, 0, GL_SRGB8_ALPHA8, 1, 1, 0, GL_RGBA, GL_UNSIGNED_BYTE, white);
    sampling(GL_TEXTURE_2D, GL_LINEAR, GL_CLAMP_TO_EDGE);
    return TB_OK;
}
// The page may go on, but nothing else is drawn there. The canvas keeps its last picture, and the browser frees the rest.
void tb_gfx_shutdown(void) {}
void tb_gfx_window_changed(void) {} // each frame asks for the size

EM_ASYNC_JS(double, web_wait, (void), {
    return await new Promise(go => requestAnimationFrame(() => go(performance.now())));
});

static void mesh_attributes(const Mesh *m) {
    glBindBuffer(GL_ARRAY_BUFFER, m->buffer);
#define AT(i, n, type, field) glEnableVertexAttribArray(i); glVertexAttribPointer(i, n, type, type == GL_SHORT, sizeof(TbVertex), (void *)offsetof(TbVertex, field))
    AT(0, 3, GL_FLOAT, position); AT(1, 2, GL_SHORT, packed_normal); AT(2, 3, GL_FLOAT, colour); AT(8, 2, GL_FLOAT, place);
    glEnableVertexAttribArray(9);
    glVertexAttribIPointer(9, 4, GL_UNSIGNED_BYTE, sizeof(TbVertex), (void *)offsetof(TbVertex, surface));
    for (GLuint i = 3; i <= 7; i++) { glEnableVertexAttribArray(i); glVertexAttribDivisor(i, 1); }
}
int32_t tb_gfx_mesh_create(const TbVertex *vertices, size_t vertex_count, const uint32_t *indices, size_t index_count) {
    for (int32_t i = 1; i < MAX_MESHES; i++) {
        Mesh *m = &g.meshes[i];
        if (m->vao) continue;
        glGenVertexArrays(1, &m->vao);
        glBindVertexArray(m->vao);
        glGenBuffers(1, &m->buffer);
        glGenBuffers(1, &m->indices);
        glBindBuffer(GL_ARRAY_BUFFER, m->buffer);
        glBufferData(GL_ARRAY_BUFFER, (GLsizeiptr)(vertex_count * sizeof *vertices), vertices, GL_STATIC_DRAW);
        glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, m->indices);
        glBufferData(GL_ELEMENT_ARRAY_BUFFER, (GLsizeiptr)(index_count * sizeof *indices), indices, GL_STATIC_DRAW);
        m->count = (GLsizei)index_count;
        mesh_attributes(m);
        glBindVertexArray(0);
        return i;
    }
    return TB_ERR_LIMIT;
}
int32_t tb_gfx_mesh_destroy(int32_t mesh) {
    if (mesh < 1 || mesh >= MAX_MESHES || !g.meshes[mesh].vao) return TB_ERR_ARGUMENT;
    Mesh *m = &g.meshes[mesh];
    glDeleteVertexArrays(1, &m->vao); glDeleteBuffers(1, &m->buffer); glDeleteBuffers(1, &m->indices);
    *m = (Mesh){0};
    return TB_OK;
}
int32_t tb_gfx_texture_create(uint32_t width, uint32_t height, const uint8_t *rgba) {
    for (int32_t i = 1; i < MAX_TEXTURES; i++) {
        if (g.textures[i].name) continue;
        glGenTextures(1, &g.textures[i].name);
        glActiveTexture(GL_TEXTURE4);
        glBindTexture(GL_TEXTURE_2D, g.textures[i].name);
        glTexImage2D(GL_TEXTURE_2D, 0, GL_SRGB8_ALPHA8, (GLsizei)width, (GLsizei)height, 0, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
        sampling(GL_TEXTURE_2D, GL_LINEAR, GL_CLAMP_TO_EDGE);
        return i;
    }
    return TB_ERR_LIMIT;
}
int32_t tb_gfx_texture_destroy(int32_t t) {
    if (t < 1 || t >= MAX_TEXTURES || !g.textures[t].name) return TB_ERR_ARGUMENT;
    glDeleteTextures(1, &g.textures[t].name);
    g.textures[t].name = 0;
    return TB_OK;
}
int32_t tb_gfx_images_set(uint32_t kind, uint32_t side, uint32_t layers, const uint8_t *data, size_t length) {
    (void)length;
    if (g.has[kind]) { glDeleteTextures(1, &g.images[kind]); g.has[kind] = false; }
    // It is always afternoon in the demo.
    if (layers == 0 || kind >= TB_IMAGES_POOLS) return TB_OK;
    // Firefox takes no BC5 here, so tools/web/build packs the normals in the same way as the rest.
    const GLenum format = kind == TB_IMAGES_NORMAL ? BPTC : BPTC + 1;
    GLsizei levels = 1;
    while (side >> levels > 0) levels++;
    glGenTextures(1, &g.images[kind]);
    glActiveTexture(GL_TEXTURE1 + kind);
    glBindTexture(GL_TEXTURE_2D_ARRAY, g.images[kind]);
    glTexStorage3D(GL_TEXTURE_2D_ARRAY, levels, format, (GLsizei)side, (GLsizei)side, (GLsizei)layers);
    sampling(GL_TEXTURE_2D_ARRAY, GL_LINEAR_MIPMAP_LINEAR, GL_REPEAT);
    if (kind != TB_IMAGES_SHEET) glTexParameterf(GL_TEXTURE_2D_ARRAY, ANISOTROPY, 4);
    for (uint32_t layer = 0; layer < layers; layer++) {
        for (GLsizei level = 0; level < levels; level++) {
            const uint32_t pixels = side >> level, across = (pixels + 3) / 4, size = across * across * 16;
            glCompressedTexSubImage3D(GL_TEXTURE_2D_ARRAY, level, 0, 0, (GLint)layer, (GLsizei)pixels, (GLsizei)pixels, 1, format, (GLsizei)size, data);
            data += size;
        }
    }
    const GLenum error = glGetError();
    g.has[kind] = error == GL_NO_ERROR;
    if (g.has[kind]) return TB_OK;
    glDeleteTextures(1, &g.images[kind]);
    tb_log("images of kind %u: WebGL says %x", kind, error);
    return error == GL_OUT_OF_MEMORY ? TB_ERR_GRAPHICS : TB_ERR_LIMIT;
}

static double per_metre_of(const TbLight *l, uint32_t map) {
    const float *m = l->maps[map];
    double p = sqrt((double)m[0] * m[0] + (double)m[4] * m[4] + (double)m[8] * m[8]);
    return p > 1e-6 ? p : 0;
}
static uint32_t mask_of(const TbLight *l) {
    uint32_t mask = LEVELS[g.quality].mask;
    for (uint32_t i = 0; i < TB_SHADOW_MAPS; i++) if (per_metre_of(l, i) == 0) mask &= ~(1u << i);
    return mask;
}
static void light_set(const TbLight *l) {
    Block b = {0};
    double x = l->sun_direction[0], y = l->sun_direction[1], z = l->sun_direction[2], size = sqrt(x * x + y * y + z * z), s = size > 0 ? 1 / size : 0;
    b.sun[0] = (float)(x * s); b.sun[1] = (float)(y * s); b.sun[2] = (float)(z * s); b.sun[3] = l->haze_density;
#define C(to, from) memcpy(b.to, l->from, 12)
    C(sunlight, sun_colour); b.sunlight[3] = l->tree_line;
    C(horizon, horizon); C(middle, middle); C(zenith, zenith); C(glow, glow); C(from_above, from_above); C(from_below, from_below); C(trees, trees); C(eye, eye); C(land, land); C(clouds, clouds);
    b.wet[0] = l->wetness; b.wet[1] = l->veil;
    memcpy(b.puddles, l->puddles, sizeof b.puddles);
    memcpy(b.puddle_depths, l->puddle_depths, sizeof b.puddle_depths);
    memcpy(b.lamps, l->lamps, 16); C(pools, pools); b.pools[3] = l->shine; C(pool_place, pool_place); b.pool_place[3] = l->stars; b.inside[0] = l->inside;
    memcpy(b.rain, l->rain, sizeof b.rain);
    C(place, place); // and its fourth stays 0, as no scans lie on walls here
    memcpy(b.maps, l->maps, sizeof b.maps);
    memcpy(b.cars, l->cars, sizeof b.cars);
    for (uint32_t i = 0; i < TB_DARK_CARS; i++) memcpy(b.car_sizes[i], l->car_sizes[i], 12);
    for (uint32_t i = 0; i < TB_SHADOW_MAPS; i++) { double p = per_metre_of(l, i); b.texels[i] = p > 0 ? (float)(2 / (p * g.map_side)) : 0; }
    const Level *level = &LEVELS[g.quality];
    b.detail[0] = (float)level->samples; b.detail[1] = level->grain; b.detail[2] = (float)mask_of(l);
    b.detail[3] = (float)(g.has[0] | g.has[1] << 1 | g.has[2] << 2);
    glBindBuffer(GL_UNIFORM_BUFFER, g.block);
    glBufferData(GL_UNIFORM_BUFFER, sizeof b, &b, GL_DYNAMIC_DRAW);
    glBindBufferBase(GL_UNIFORM_BUFFER, 0, g.block);
}

static void use(int which) {
    glUseProgram(g.programs[which]);
    const bool blends = which == P_GHOST || which == P_GLASS || which == P_LINE || which == P_QUAD, tests = which < P_SCREEN;
    (blends ? glEnable : glDisable)(GL_BLEND);
    if (blends) glBlendFuncSeparate(which == P_LINE || which == P_QUAD ? GL_SRC_ALPHA : GL_ONE, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA);
    (tests ? glEnable : glDisable)(GL_DEPTH_TEST);
    glDepthMask(which == P_MESH || which == P_GHOST_DEPTH || which == P_LEAVES || which == P_MAP || which == P_MAP_LEAVES);
    glDepthFunc(which == P_GHOST ? GL_EQUAL : which == P_LINE ? GL_GEQUAL : GL_GREATER);
    const GLboolean rgb = which != P_GHOST_DEPTH && which != P_MAP && which != P_MAP_LEAVES;
    glColorMask(rgb, rgb, rgb, rgb && which != P_LEAVES);
    (which == P_LEAVES ? glEnable : glDisable)(GL_SAMPLE_ALPHA_TO_COVERAGE);
    (which == P_MAP || which == P_MAP_LEAVES ? glEnable : glDisable)(GL_POLYGON_OFFSET_FILL);
}

typedef struct { size_t from, to; uint32_t mask, wanted; } Which;
static void draws_run(const TbDraw *draws, size_t at, int pipeline, const float *matrix, Which which) {
    bool bound = false;
    for (size_t first = which.from, end = first; first < which.to; first = end) {
        const int32_t handle = draws[first].mesh;
        const uint32_t kind = draws[first].flags & which.mask;
        while (end < which.to && draws[end].mesh == handle && (draws[end].flags & which.mask) == kind) end++;
        if (kind != which.wanted || handle < 1 || handle >= MAX_MESHES || !g.meshes[handle].vao) continue;
        if (!bound) { use(pipeline); glUniformMatrix4fv(g.pushes[pipeline], 1, GL_FALSE, matrix); bound = true; }
        const Mesh *m = &g.meshes[handle];
        glBindVertexArray(m->vao);
        glBindBuffer(GL_ARRAY_BUFFER, g.stream);
        for (GLuint i = 0; i < 5; i++) glVertexAttribPointer(3 + i, 4, GL_FLOAT, GL_FALSE, sizeof(TbDraw), (void *)(at + first * sizeof(TbDraw) + 16 * i));
        glDrawElementsInstanced(GL_TRIANGLES, m->count, GL_UNSIGNED_INT, NULL, (GLsizei)(end - first));
    }
}
static void solid_run(const TbDraw *draws, size_t count, size_t at, const float *matrix) {
    const uint32_t leaves = g.has[2] ? TB_DRAW_LEAVES : 0, others = TB_DRAW_UNSEEN | TB_DRAW_SEE_THROUGH | leaves;
    for (size_t first = 0, end = 0; first < count; first = end) {
        const uint32_t kind = draws[first].flags & leaves;
        while (end < count && (draws[end].flags & leaves) == kind) end++;
        draws_run(draws, at, kind ? P_LEAVES : P_MESH, matrix, (Which){first, end, others, kind});
    }
}
static void see_through_run(const TbDraw *draws, size_t count, size_t at, const float *matrix) {
    const uint32_t mask = TB_DRAW_SEE_THROUGH | TB_DRAW_UNSEEN;
    for (size_t first = 0, end = 0; first < count; first = end) {
        const uint32_t kind = draws[first].flags & TB_DRAW_SEE_THROUGH;
        while (end < count && (draws[end].flags & TB_DRAW_SEE_THROUGH) == kind) end++;
        const Which which = {first, end, mask, kind};
        if (kind == TB_DRAW_GHOST) { draws_run(draws, at, P_GHOST_DEPTH, matrix, which); draws_run(draws, at, P_GHOST, matrix, which); }
        else if (kind == TB_DRAW_GLASS) draws_run(draws, at, P_GLASS, matrix, which);
    }
}

static void bind_images(bool with_maps) {
    glActiveTexture(GL_TEXTURE0); glBindTexture(GL_TEXTURE_2D_ARRAY, with_maps ? g.maps : 0);
    for (int i = 0; i < TB_IMAGE_KINDS; i++) { glActiveTexture((GLenum)(GL_TEXTURE1 + i)); glBindTexture(GL_TEXTURE_2D_ARRAY, g.has[i] ? g.images[i] : g.none); }
}

static void scene_draw(const TbScene *s, uint32_t w, uint32_t h) {
    maps_make();
    targets_make(w, h);
    // The draws, lines, quads and the mirror's draws go into one buffer, as with Vulkan.
    const size_t lines_at = s->draw_count * sizeof(TbDraw), quads_at = lines_at + s->line_vertex_count * sizeof(TbLineVertex);
    const size_t mirror_at = quads_at + s->quad_count * sizeof(TbQuad), end = mirror_at + s->mirror_draw_count * sizeof(TbDraw);
    glBindVertexArray(0);
    glBindBuffer(GL_ARRAY_BUFFER, g.stream);
    glBufferData(GL_ARRAY_BUFFER, (GLsizeiptr)(end ? end : 4), NULL, GL_STREAM_DRAW);
    if (lines_at) glBufferSubData(GL_ARRAY_BUFFER, 0, (GLsizeiptr)lines_at, s->draws);
    if (quads_at > lines_at) glBufferSubData(GL_ARRAY_BUFFER, (GLintptr)lines_at, (GLsizeiptr)(quads_at - lines_at), s->lines);
    if (mirror_at > quads_at) glBufferSubData(GL_ARRAY_BUFFER, (GLintptr)quads_at, (GLsizeiptr)(mirror_at - quads_at), s->quads);
    if (end > mirror_at) glBufferSubData(GL_ARRAY_BUFFER, (GLintptr)mirror_at, (GLsizeiptr)(end - mirror_at), s->mirror_draws);

    // The shadow maps.
    glDisable(GL_SCISSOR_TEST);
    glDepthMask(GL_TRUE);
    glClearDepthf(0);
    glPolygonOffset(-1.5f, -2.0f);
    bind_images(false);
    const TbLight *light = &s->camera->light;
    static const uint32_t FLAGS[] = {TB_DRAW_MAP_NEAR, TB_DRAW_MAP_MIDDLE, TB_DRAW_MAP_FAR, TB_DRAW_MAP_CABIN};
    glViewport(0, 0, (GLsizei)g.map_side, (GLsizei)g.map_side);
    for (uint32_t i = 0; i < TB_SHADOW_MAPS; i++) {
        if (!(mask_of(light) >> i & 1)) continue;
        glBindFramebuffer(GL_FRAMEBUFFER, g.map_frames[i]);
        glDepthMask(GL_TRUE);
        glClear(GL_DEPTH_BUFFER_BIT);
        const uint32_t solid = g.has[2] ? FLAGS[i] | TB_DRAW_LEAVES : FLAGS[i];
        draws_run(s->draws, 0, P_MAP, light->maps[i], (Which){0, s->draw_count, solid, FLAGS[i]});
        if (g.has[2]) draws_run(s->draws, 0, P_MAP_LEAVES, light->maps[i], (Which){0, s->draw_count, solid, solid});
    }

    // The world.
    glBindFramebuffer(GL_FRAMEBUFFER, g.ms_frame);
    glViewport(0, 0, (GLsizei)g.ww, (GLsizei)g.wh);
    glColorMask(1, 1, 1, 1);
    glDepthMask(GL_TRUE);
    const float *c = s->camera->clear_colour;
    glClearColor(c[0], c[1], c[2], c[3]);
    glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
    bind_images(true);
    light_set(light);
    solid_run(s->draws, s->draw_count, 0, s->camera->view_projection);
    if (s->line_vertex_count) {
        use(P_LINE);
        glUniformMatrix4fv(g.pushes[P_LINE], 1, GL_FALSE, s->camera->view_projection);
        glBindVertexArray(g.line_vao);
        glBindBuffer(GL_ARRAY_BUFFER, g.stream);
        glEnableVertexAttribArray(0); glEnableVertexAttribArray(1);
        glVertexAttribPointer(0, 3, GL_FLOAT, GL_FALSE, sizeof(TbLineVertex), (void *)lines_at);
        glVertexAttribPointer(1, 4, GL_FLOAT, GL_FALSE, sizeof(TbLineVertex), (void *)(lines_at + 12));
        glDrawArrays(GL_LINES, 0, (GLsizei)s->line_vertex_count);
    }
    see_through_run(s->draws, s->draw_count, 0, s->camera->view_projection);
    if (s->mirror) {
        const uint32_t *p = s->mirror->place;
        #define WORLD(at, to, from) (GLint)((2 * (uint64_t)(at) * (to) + (from)) / (2 * (uint64_t)(from)))
        const GLint x = WORLD(p[0], g.ww, w), y = WORLD(p[1], g.wh, h);
        const GLsizei mw = WORLD(p[0] + p[2], g.ww, w) - x, mh = WORLD(p[1] + p[3], g.wh, h) - y;
        if (mw > 0 && mh > 0) {
            glEnable(GL_SCISSOR_TEST);
            glScissor(x, y, mw, mh);
            glViewport(x, y, mw, mh);
            glColorMask(1, 1, 1, 1);
            glDepthMask(GL_TRUE);
            const float *m = s->mirror->camera.clear_colour;
            glClearColor(m[0], m[1], m[2], m[3]);
            glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);
            light_set(&s->mirror->camera.light);
            solid_run(s->mirror_draws, s->mirror_draw_count, mirror_at, s->mirror->camera.view_projection);
            see_through_run(s->mirror_draws, s->mirror_draw_count, mirror_at, s->mirror->camera.view_projection);
            glDisable(GL_SCISSOR_TEST);
        }
    }
    glBindFramebuffer(GL_READ_FRAMEBUFFER, g.ms_frame);
    glBindFramebuffer(GL_DRAW_FRAMEBUFFER, g.world_frame);
    glBlitFramebuffer(0, 0, (GLint)g.ww, (GLint)g.wh, 0, 0, (GLint)g.ww, (GLint)g.wh, GL_COLOR_BUFFER_BIT, GL_NEAREST);
    const GLenum gone[] = {GL_COLOR_ATTACHMENT0, GL_DEPTH_ATTACHMENT};
    glInvalidateFramebuffer(GL_READ_FRAMEBUFFER, 2, gone);

    // The display.
    glBindFramebuffer(GL_FRAMEBUFFER, g.final_frame);
    glViewport(0, 0, (GLsizei)w, (GLsizei)h);
    use(P_SCREEN);
    glActiveTexture(GL_TEXTURE4);
    glBindTexture(GL_TEXTURE_2D, g.world);
    glBindVertexArray(g.plain_vao);
    glDrawArrays(GL_TRIANGLES, 0, 3);
    if (s->quad_count) {
        use(P_QUAD);
        glUniform2f(g.clip, 2.0f / (float)w, 2.0f / (float)h);
        glUniform2f(g.origin, 0, 0);
        glBindVertexArray(g.quad_vao);
        glBindBuffer(GL_ARRAY_BUFFER, g.stream);
        for (size_t first = 0, last = 0; first < s->quad_count; first = last) {
            const int32_t handle = s->quads[first].texture;
            while (last < s->quad_count && s->quads[last].texture == handle) last++;
            if (handle < 0 || handle >= MAX_TEXTURES || !g.textures[handle].name) continue;
            glBindTexture(GL_TEXTURE_2D, g.textures[handle].name);
            for (GLuint i = 0; i < 3; i++) {
                glEnableVertexAttribArray(i); glVertexAttribDivisor(i, 1);
                glVertexAttribPointer(i, 4, GL_FLOAT, GL_FALSE, sizeof(TbQuad), (void *)(quads_at + first * sizeof(TbQuad) + 16 * i));
            }
            glDrawArraysInstanced(GL_TRIANGLE_STRIP, 0, 4, (GLsizei)(last - first));
        }
    }
    glBindVertexArray(0);
}

// A slow computer gets less to do, once or twice, and stays there: a picture that changes back and forth is worse.
static void judge(double now) {
    const double took = now - g.woke;
    g.woke = now;
    // The first frame, one after a page that nobody saw, or one that loaded something.
    if (took <= 0 || took > 500) return;
    g.waited += took;
    if (++g.judged < JUDGED_FRAMES) return;
    const bool is_slow = g.waited / g.judged > SLOW_FRAME;
    g.waited = g.judged = 0;
    // Twice in a row, since the first seconds have more to do.
    if (is_slow && g.was_slow && g.is_automatic && g.quality > TB_QUALITY_LOW) {
        g.quality--;
        tb_log("this browser draws slowly, so the quality is %s now", g.quality == TB_QUALITY_LOW ? "low" : "medium");
    }
    g.was_slow = is_slow;
}

int32_t tb_gfx_frame_wait(void) {
    judge(web_wait());
    return g.lost ? TB_ERR_DEVICE_LOST : TB_OK;
}

static void size_of_canvas(uint32_t *w, uint32_t *h) {
    int wide = 0, high = 0;
    emscripten_get_canvas_element_size("#canvas", &wide, &high);
    *w = (uint32_t)SDL_max(wide, 1);
    *h = (uint32_t)SDL_max(high, 1);
}

int32_t tb_gfx_frame(const TbScene *scene) {
    if (g.lost) return TB_ERR_DEVICE_LOST;
    uint32_t w, h;
    size_of_canvas(&w, &h);
    scene_draw(scene, w, h);
    glBindFramebuffer(GL_FRAMEBUFFER, 0);
    glViewport(0, 0, (GLsizei)w, (GLsizei)h);
    use(P_CANVAS);
    glActiveTexture(GL_TEXTURE4);
    glBindTexture(GL_TEXTURE_2D, g.final);
    glBindVertexArray(g.plain_vao);
    glDrawArrays(GL_TRIANGLES, 0, 3);
    glBindVertexArray(0);
    g.frames++;
    return TB_OK;
}

int32_t tb_gfx_offscreen(uint32_t width, uint32_t height, const TbScene *scene, uint8_t *rgba) {
    if (g.lost) return TB_ERR_DEVICE_LOST;
    scene_draw(scene, width, height);
    glBindFramebuffer(GL_FRAMEBUFFER, g.final_frame);
    glReadPixels(0, 0, (GLsizei)width, (GLsizei)height, GL_RGBA, GL_UNSIGNED_BYTE, rgba);
    const GLenum error = glGetError();
    if (error) tb_log("WebGL says %x", error);
    return error ? TB_ERR_GRAPHICS : TB_OK;
}

int32_t tb_gfx_provoke_validation(void) { return TB_ERR_STATE; }

int32_t tb_gfx_graphics_set(uint32_t quality, uint32_t scale) {
    if (quality > TB_QUALITY_HIGH || (scale != 0 && (scale < 50 || scale > 100))) return TB_ERR_ARGUMENT;
    const bool is_automatic = quality == TB_QUALITY_AUTO;
    // What was found out about this computer stays.
    if (!is_automatic) g.quality = quality;
    else if (!g.is_automatic) g.quality = TB_QUALITY_MEDIUM;
    g.is_automatic = is_automatic;
    g.scale = scale;
    return TB_OK;
}

// No page needs to know them.
void tb_gfx_computer(TbComputer *out) { out->card_length = 0; out->driver_length = 0; }

void tb_gfx_stats(TbStats *out) {
    size_of_canvas(&out->width, &out->height);
    out->frames = g.frames;
    out->swapchains_created = 1;
    out->wanted_quality = out->quality = g.quality;
    out->scale = scale_of(out->width, out->height);
}

// ---- No headset ------------------------------------------------------------------------------

void tb_vr_state_get(TbVrState *out) { *out = (TbVrState){.state = TB_VR_NONE, .why = TB_VR_WHY_NOT_BUILT}; }
int32_t tb_vr_eyes_get(TbVrEye out[TB_EYES]) { (void)out; return TB_SKIPPED; }
int32_t tb_vr_centre_view(void) { return TB_ERR_STATE; }
