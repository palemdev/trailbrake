#include "platform_stub.h"
#include <math.h>
#include <pthread.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

#define MAX_HANDLES 64

Stub stub;
static bool open_now = false;
static pthread_t owner;
static bool meshes[MAX_HANDLES];
static bool textures[MAX_HANDLES]; // 0 is the white one

_Noreturn void check_failed(const char *file, int line, const char *what) {
    fprintf(stderr, "%s:%d: failed: %s\n", file, line, what);
    _exit(1);
}

pthread_t stub_owner(void) {
    return owner;
}

// Plain reads of `open_now` and `owner`: if a call ever came from a second thread, the thread
// sanitizer would report it here as well.
static void check_owner(void) {
    CHECK(open_now);
    CHECK(pthread_equal(owner, pthread_self()));
}

static void check_floats(const float *values, size_t count) {
    for (size_t i = 0; i < count; i++) CHECK(isfinite(values[i]));
}

static bool known(const bool *handles, int32_t handle) {
    return handle >= 0 && handle < MAX_HANDLES && handles[handle];
}

static int32_t add(bool *handles, int first) {
    for (int i = first; i < MAX_HANDLES; i++) {
        if (handles[i]) continue;
        handles[i] = true;
        return i;
    }
    return TB_ERR_LIMIT;
}

int32_t tb_gfx_init(SDL_Window *window, const TbConfig *config, const char *shader_dir) {
    CHECK(!open_now);
    CHECK((window == NULL) == ((config->flags & TB_INIT_HEADLESS) != 0));
    CHECK(strlen(shader_dir) < sizeof stub.shader_dir);
    strcpy(stub.shader_dir, shader_dir);
    stub.init_flags = config->flags;
    stub.inits++;
    if (stub.init_result != TB_OK) return stub.init_result;
    owner = pthread_self();
    textures[0] = true;
    open_now = true;
    return TB_OK;
}

void tb_gfx_shutdown(void) {
    check_owner();
    CHECK(SDL_WasInit(SDL_INIT_EVENTS) != 0); // the window has to outlive the swapchain
    open_now = false;
    stub.shutdowns++;
}

void tb_gfx_window_changed(void) {
    check_owner();
    stub.window_changes++;
}

int32_t tb_gfx_graphics_set(uint32_t quality, uint32_t scale) {
    check_owner();
    return quality <= TB_QUALITY_PHOTO && scale <= 100 ? TB_OK : TB_ERR_ARGUMENT;
}

int32_t tb_gfx_mesh_create(const TbVertex *vertices, size_t vertex_count, const uint32_t *indices, size_t index_count) {
    check_owner();
    CHECK(vertices != NULL && vertex_count >= 1 && vertex_count <= TB_MAX_VERTICES);
    CHECK(indices != NULL && index_count >= 3 && index_count <= TB_MAX_INDICES && index_count % 3 == 0);
    for (size_t i = 0; i < vertex_count; i++) {
        check_floats(vertices[i].position, 3);
        check_floats(vertices[i].colour, 3);
        check_floats(vertices[i].place, 2);
    }
    for (size_t i = 0; i < index_count; i++) {
        if (indices[i] >= vertex_count) return TB_ERR_ARGUMENT;
    }
    return add(meshes, 0);
}

int32_t tb_gfx_mesh_destroy(int32_t mesh) {
    check_owner();
    if (!known(meshes, mesh)) return TB_ERR_ARGUMENT;
    meshes[mesh] = false;
    return TB_OK;
}

int32_t tb_gfx_texture_create(uint32_t width, uint32_t height, const uint8_t *rgba) {
    check_owner();
    CHECK(width >= 1 && width <= TB_MAX_TEXTURE_SIDE && height >= 1 && height <= TB_MAX_TEXTURE_SIDE);
    volatile uint32_t sum = 0; // reads all of it, for the address sanitizer
    for (size_t i = 0; i < (size_t)width * height * 4; i++) sum = sum + rgba[i];
    return add(textures, 1);
}

int32_t tb_gfx_texture_destroy(int32_t texture) {
    check_owner();
    if (texture == 0 || !known(textures, texture)) return TB_ERR_ARGUMENT;
    textures[texture] = false;
    return TB_OK;
}

int32_t tb_gfx_images_set(uint32_t kind, uint32_t side, uint32_t layers, const uint8_t *data, size_t length) {
    check_owner();
    CHECK(kind < TB_IMAGE_KINDS && side <= TB_MAX_IMAGE_SIDE && layers <= TB_MAX_IMAGE_LAYERS);
    CHECK((layers == 0) == (length == 0));
    volatile uint32_t sum = 0; // reads all of it, for the address sanitizer
    for (size_t i = 0; i < length; i++) sum = sum + data[i];
    return TB_OK;
}

static bool check_draws(const TbDraw *draws, size_t count, size_t most) {
    CHECK(count <= most && (count == 0) == (draws == NULL));
    bool handles_good = true;
    for (size_t i = 0; i < count; i++) {
        check_floats(draws[i].transform, 16);
        check_floats(draws[i].tint, 4);
        CHECK((draws[i].flags & ~TB_DRAW_ALL_FLAGS) == 0 && (draws[i].flags & TB_DRAW_SEE_THROUGH) != TB_DRAW_SEE_THROUGH);
        handles_good = handles_good && known(meshes, draws[i].mesh);
    }
    return handles_good;
}

static void check_camera(const TbCamera *camera) {
    check_floats(camera->view_projection, 16);
    check_floats(camera->clear_colour, 4);
    check_floats((const float *)&camera->light, sizeof(TbLight) / sizeof(float));
    CHECK(camera->light.haze_density >= 0 && camera->light.haze_density <= 1);
}

static int32_t check_scene(const TbScene *scene) {
    check_owner();
    CHECK(scene->camera != NULL);
    CHECK(scene->line_vertex_count <= TB_MAX_LINE_VERTICES
          && (scene->line_vertex_count == 0) == (scene->lines == NULL));
    CHECK(scene->quad_count <= TB_MAX_QUADS && (scene->quad_count == 0) == (scene->quads == NULL));
    check_camera(scene->camera);
    if (scene->mirror != NULL) check_camera(&scene->mirror->camera);
    for (size_t i = 0; i < scene->line_vertex_count; i++) {
        check_floats(scene->lines[i].position, 3);
        check_floats(scene->lines[i].colour, 4);
    }
    bool handles_good = check_draws(scene->draws, scene->draw_count, TB_MAX_DRAWS);
    handles_good = check_draws(scene->mirror_draws, scene->mirror_draw_count, TB_MAX_DRAWS) && handles_good;
    CHECK(scene->side_count == (scene->sides == NULL ? 0 : TB_SIDES));
    size_t side_draws = 0;
    for (size_t i = 0; i < scene->side_count; i++) {
        check_floats(scene->sides[i].view_projection, 16);
        side_draws += scene->sides[i].draws;
    }
    CHECK(side_draws == scene->side_draw_count);
    handles_good = check_draws(scene->side_draws, scene->side_draw_count, TB_MAX_SIDE_DRAWS) && handles_good;
    if (scene->headset != NULL) {
        CHECK(scene->side_count == 0 && scene->headset->pane_width > 0 && scene->headset->pane_width <= TB_MAX_PANE_SIDE);
        CHECK(scene->headset->pane_height > 0 && scene->headset->pane_height <= TB_MAX_PANE_SIDE);
        check_floats(scene->headset->eyes[0].view_projection, 70);
    }
    for (size_t i = 0; i < scene->quad_count; i++) {
        const TbQuad *quad = &scene->quads[i];
        const float corners[8] = { quad->x, quad->y, quad->w, quad->h, quad->u0, quad->v0, quad->u1, quad->v1 };
        check_floats(corners, 8);
        check_floats(quad->colour, 4);
        CHECK(quad->flags == 0);
        handles_good = handles_good && known(textures, quad->texture);
    }
    if (!handles_good) return TB_ERR_ARGUMENT;
    stub.scenes++;
    return TB_OK;
}

int32_t tb_gfx_frame(const TbScene *scene) {
    CHECK((stub.init_flags & TB_INIT_HEADLESS) == 0);
    return check_scene(scene);
}

int32_t tb_gfx_frame_wait(void) {
    CHECK((stub.init_flags & TB_INIT_HEADLESS) == 0);
    return TB_OK;
}

int32_t tb_gfx_offscreen(uint32_t width, uint32_t height, const TbScene *scene, uint8_t *rgba) {
    CHECK(width >= 1 && width <= TB_MAX_OFFSCREEN_SIDE && height >= 1 && height <= TB_MAX_OFFSCREEN_SIDE);
    int32_t result = check_scene(scene);
    if (result == TB_OK) memset(rgba, 0x5a, (size_t)width * height * 4);
    return result;
}

void tb_vr_state_get(TbVrState *out) {
    check_owner();
    out->eye_width = 7;
}

int32_t tb_vr_eyes_get(TbVrEye out[TB_EYES]) {
    check_owner();
    out[TB_EYES - 1].sides[3] = 7;
    return TB_OK;
}

int32_t tb_vr_centre_view(void) {
    check_owner();
    return TB_ERR_STATE;
}

int32_t tb_gfx_provoke_validation(void) {
    check_owner();
    CHECK((stub.init_flags & TB_INIT_VALIDATION) != 0);
    return TB_OK;
}

void tb_gfx_computer(TbComputer *out) {
    check_owner();
    memcpy(out->card, "Stub", 4);
    out->card_length = 4;
}

void tb_gfx_stats(TbStats *out) {
    check_owner();
    out->frames = stub.scenes;
    out->swapchains_created = 1;
}
