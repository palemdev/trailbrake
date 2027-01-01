// What the parts of the backend call from one another. Nothing here is visible to Rattle.
//
//   api.c       the public functions: state, thread and argument checks, then a call to a part
//   platform.c  SDL: window, events, gamepads, rumble
//   wheel.c     SDL: wheels, pedals and their force, on a thread of its own
//   audio.c     SDL: the audio stream
//   gfx*.c      Vulkan
//
// api.c has already checked the state, the thread, that counts are within TB_MAX_*, that pointers of
// non-empty slices are not null, that every float in a scene is finite, that draws have no unknown flags, and that
// the haze's density is 0 to 1. Each part checks what only it knows, such as handles and mesh indices. Results are the
// TB_* codes.
#ifndef TB_INTERNAL_H
#define TB_INTERNAL_H

#include "tb_backend.h"
#include <SDL3/SDL.h>
#include <stdbool.h>

#define TB_MAX_VERTICES (1u << 24)
#define TB_MAX_INDICES (1u << 26)
#define TB_MAX_DRAWS (1u << 16)
#define TB_SIDES 2u // or none
#define TB_MAX_SIDE_DRAWS (TB_SIDES * TB_MAX_DRAWS)
#define TB_MAX_LINE_VERTICES (1u << 20)
#define TB_MAX_QUADS (1u << 16)
#define TB_MAX_TEXTURE_SIDE 8192u
#define TB_MAX_IMAGE_SIDE 4096u
#define TB_MAX_IMAGE_LAYERS 128u
#define TB_MAX_OFFSCREEN_SIDE 8192u
#define TB_MAX_PANE_SIDE 8192u

typedef struct TbScene {
    const TbCamera *camera;
    const TbDraw *draws;
    size_t draw_count;
    const TbLineVertex *lines;
    size_t line_vertex_count;
    const TbQuad *quads;
    size_t quad_count;
    const TbMirror *mirror; // null if there is none
    const TbDraw *mirror_draws;
    size_t mirror_draw_count;
    const TbSide *sides;
    size_t side_count; // 0 or TB_SIDES
    const TbDraw *side_draws;
    size_t side_draw_count; // the sum of the sides'
    const TbHeadset *headset; // null if there is none
} TbScene;

// Prints one line to standard error, prefixed "tb: ".
void tb_log(const char *format, ...) __attribute__((format(printf, 1, 2)));

int32_t tb_platform_init(const TbConfig *config, const char *title); // no window if headless
void tb_platform_shutdown(void);
SDL_Window *tb_platform_window(void); // null if headless
bool tb_platform_set_size(uint32_t width, uint32_t height); // needs a window
bool tb_platform_typing(bool on);                            // needs a window
bool tb_platform_copy(const char *text);                     // needs a window
int32_t tb_platform_ask(uint32_t file);                      // TB_OK or a TB_ERR_*, as tb_site_ask, for a file that is known
// The length of the answer, 0 as long as it is on its way, or a TB_ERR_*, as tb_site_read.
int32_t tb_platform_answer(uint8_t *out, size_t out_len);
bool tb_platform_downloads(void);
void tb_platform_computer(TbComputer *out);                  // fills all but the card and its driver
bool tb_platform_mouse_mode(uint32_t mode);                 // needs a window; TB_MOUSE_*
void tb_platform_pads_everywhere(bool on); // gamepads count also while another window has the focus
int32_t tb_platform_poll(TbEvent *out, size_t out_len);
int32_t tb_platform_rumble(uint32_t device, float low, float high, uint32_t duration_ms);

bool tb_wheels_open(SDL_JoystickID id);  // false if it isn't one, or there is no room
bool tb_wheels_close(SDL_JoystickID id); // false if it isn't open
bool tb_wheels_has(SDL_JoystickID id);
uint8_t tb_wheels_turn_hat(SDL_JoystickID id, uint8_t hat, uint8_t now); // what is new: the bits that differ from before
void tb_wheels_sweep(void); // closes for good what the thread has let go
int32_t tb_wheels_about(uint32_t id, TbWheelAbout *out);
int32_t tb_wheels_use(uint32_t id, float most);
void tb_wheels_stats(TbWheelStats *out);
void tb_wheels_swap(float level, TbWheelAxes *out); // on any thread
bool tb_wheels_shutdown(void); // false if a device hangs: then SDL is still in use, and has to stay

int32_t tb_audio_init(uint32_t rate);
void tb_audio_shutdown(void);
int32_t tb_audio_write(const float *samples, size_t count);
int32_t tb_audio_pending(void);
uint64_t tb_audio_underrun_count(void);

int32_t tb_gfx_init(SDL_Window *window, const TbConfig *config, const char *shader_dir); // null window: headless
void tb_gfx_shutdown(void);
void tb_gfx_window_changed(void); // the size may have changed, so check the swapchain before the next frame
int32_t tb_gfx_mesh_create(const TbVertex *vertices, size_t vertex_count, const uint32_t *indices, size_t index_count);
int32_t tb_gfx_mesh_destroy(int32_t mesh);
int32_t tb_gfx_texture_create(uint32_t width, uint32_t height, const uint8_t *rgba);
int32_t tb_gfx_texture_destroy(int32_t texture);
int32_t tb_gfx_images_set(uint32_t kind, uint32_t side, uint32_t layers, const uint8_t *data, size_t length);
int32_t tb_gfx_frame(const TbScene *scene);
int32_t tb_gfx_frame_wait(void);
int32_t tb_gfx_offscreen(uint32_t width, uint32_t height, const TbScene *scene, uint8_t *rgba);
// After tb_gfx_init, whether or not there is a headset.
void tb_vr_state_get(TbVrState *out);
int32_t tb_vr_eyes_get(TbVrEye out[TB_EYES]); // TB_SKIPPED leaves `out` as it is
int32_t tb_vr_centre_view(void);
int32_t tb_gfx_provoke_validation(void);
int32_t tb_gfx_graphics_set(uint32_t quality, uint32_t scale);
void tb_gfx_computer(TbComputer *out); // fills the card and its driver
void tb_gfx_stats(TbStats *out); // fills all but audio_underruns

#endif
