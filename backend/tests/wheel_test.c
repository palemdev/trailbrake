// Tests of wheel.c, for people without a wheel. Run it through wheel.sh.
//
//   wheel_test          every case, each in a process of its own
//   wheel_test CASE     one case in this process
//   wheel_test kernel   the force through SDL and the kernel to wheel_device.c, for wheel_linux.sh
//
// The wheel and the pedals are virtual joysticks of SDL. For all cases but `kernel`, the program brings its own version
// of SDL's functions for force, which the linker takes before SDL's. They work a motor with a rim, and can hang or fail.
#define _GNU_SOURCE
#include "platform_stub.h"
#include <dlfcn.h>
#include <math.h>
#include <pthread.h>
#include <signal.h>
#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

#define COUNT(array) (sizeof(array) / sizeof((array)[0]))
#define TIME_LIMIT_S 40

// The dummy driver has no Vulkan.
SDL_Window *SDL_CreateWindow(const char *title, int w, int h, SDL_WindowFlags flags) {
    SDL_Window *(*real)(const char *, int, int, SDL_WindowFlags);
    *(void **)&real = dlsym(RTLD_NEXT, "SDL_CreateWindow");
    return real(title, w, h, flags & ~SDL_WINDOW_VULKAN);
}

#ifndef TB_REAL_FORCE
// ---- A motor instead of a driver -------------------------------------------------------------

static _Atomic int motor_level = 0;     // of the effect that runs
static _Atomic int opens = 0, closes = 0;
static _Atomic int updates = 0;
static _Atomic int runs = 0;
static _Atomic uint64_t ran_ns = 0;     // when the effect was last started
static _Atomic int hang_ms = 0;         // the next update takes so long
static _Atomic int slow_ms = 0;         // every update does
static _Atomic bool refuses_open = false, refuses_updates = false, has_constant = true;
static _Atomic bool gone = false;       // the joystick was closed
static _Atomic(pthread_t) force_thread;
static _Atomic bool force_known = false;
static int a_device;

// All calls for force have to come from one thread, which isn't the owner's.
static void check_thread(void) {
    if (!atomic_exchange(&force_known, true)) atomic_store(&force_thread, pthread_self());
    CHECK(pthread_equal(atomic_load(&force_thread), pthread_self()));
    CHECK(!pthread_equal(pthread_self(), stub_owner()));
}

bool SDL_IsJoystickHaptic(SDL_Joystick *joystick) {
    return SDL_GetJoystickType(joystick) == SDL_JOYSTICK_TYPE_WHEEL;
}

SDL_Haptic *SDL_OpenHapticFromJoystick(SDL_Joystick *joystick) {
    check_thread();
    CHECK(SDL_GetJoystickID(joystick) != 0); // nobody has closed it
    // As SDL does if somebody has just pulled the plug.
    if (!SDL_JoystickConnected(joystick)) return NULL;
    if (atomic_load(&refuses_open)) return NULL;
    CHECK(atomic_fetch_add(&opens, 1) == atomic_load(&closes));
    return (SDL_Haptic *)&a_device;
}

Uint32 SDL_GetHapticFeatures(SDL_Haptic *haptic) {
    (void)haptic;
    return atomic_load(&has_constant) ? SDL_HAPTIC_CONSTANT : SDL_HAPTIC_SINE;
}

SDL_HapticEffectID SDL_CreateHapticEffect(SDL_Haptic *haptic, const SDL_HapticEffect *effect) {
    check_thread();
    CHECK(haptic == (SDL_Haptic *)&a_device && effect->type == SDL_HAPTIC_CONSTANT);
    CHECK(effect->constant.level == 0 && effect->constant.length == SDL_HAPTIC_INFINITY);
    return 0;
}

bool SDL_RunHapticEffect(SDL_Haptic *haptic, SDL_HapticEffectID effect, Uint32 iterations) {
    (void)haptic;
    check_thread();
    atomic_store(&ran_ns, SDL_GetTicksNS());
    atomic_fetch_add(&runs, 1);
    return effect == 0 && iterations == 1;
}

bool SDL_UpdateHapticEffect(SDL_Haptic *haptic, SDL_HapticEffectID effect, const SDL_HapticEffect *data) {
    check_thread();
    CHECK(haptic == (SDL_Haptic *)&a_device && effect == 0 && atomic_load(&opens) == atomic_load(&closes) + 1);
    CHECK(data->constant.direction.type == SDL_HAPTIC_STEERING_AXIS);
    const int hang = atomic_exchange(&hang_ms, 0) + atomic_load(&slow_ms);
    if (hang > 0) SDL_Delay((Uint32)hang);
    if (atomic_load(&refuses_updates)) return SDL_SetError("refused by the test");
    atomic_store(&motor_level, data->constant.level);
    atomic_fetch_add(&updates, 1);
    return true;
}

void SDL_CloseHaptic(SDL_Haptic *haptic) {
    check_thread();
    CHECK(haptic == (SDL_Haptic *)&a_device);
    CHECK(!atomic_load(&gone)); // the force goes before the joystick does
    atomic_store(&motor_level, 0);
    atomic_fetch_add(&closes, 1);
}
#endif

// ---- Tools -----------------------------------------------------------------------------------

static void begin(void) {
    const TbConfig config = { 640, 360, TB_INIT_NO_AUDIO, 48000 };
    CHECK(tb_init(&config, (const uint8_t *)"wheel", 5, (const uint8_t *)"x", 1) == TB_OK);
}

static void wait_ms(int ms) {
    SDL_Delay((Uint32)ms);
}

// Polls for up to a second until this kind of event comes, and returns it.
static TbEvent await(uint32_t kind) {
    for (int i = 0; i < 1000; i++) {
        TbEvent event;
        while (tb_poll_events(&event, 1) == 1) {
            if (event.kind == kind) return event;
            CHECK(event.kind < TB_EVENT_PAD_ADDED || event.kind == TB_EVENT_FULLSCREEN);
        }
        wait_ms(1);
    }
    fprintf(stderr, "no event of kind %u\n", kind);
    CHECK(false);
}

static TbWheelStats stats(void) {
    TbWheelStats out;
    CHECK(tb_wheel_stats(&out) == TB_OK);
    return out;
}

#ifndef TB_REAL_FORCE

static SDL_JoystickID attach(SDL_JoystickType type, int axes, const char *name) {
    SDL_VirtualJoystickDesc desc;
    SDL_INIT_INTERFACE(&desc);
    desc.type = (Uint16)type;
    desc.vendor_id = 0x1209; // for open-source devices, so not one that SDL knows
    desc.product_id = type == SDL_JOYSTICK_TYPE_WHEEL ? 0xb001 : 0xb002;
    desc.naxes = (Uint16)axes;
    desc.nbuttons = 12;
    desc.nhats = 1;
    desc.name = name;
    const SDL_JoystickID id = SDL_AttachVirtualJoystick(&desc);
    CHECK(id != 0);
    return id;
}

// Until the eyes have looked at it once. As they start, they ask the system for a high priority, and on a Linux desktop
// that takes over 20 ms, by D-Bus. The device counts as absent until then.
static void await_look(uint32_t device) {
    TbWheelAxes all[TB_MAX_WHEELS];
    for (int i = 0; i < 1000; i++) {
        CHECK(tb_wheel_swap(0.0f, all) == TB_OK);
        for (size_t j = 0; j < TB_MAX_WHEELS; j++) {
            if (all[j].device == device) return;
        }
        wait_ms(1);
    }
    fprintf(stderr, "nobody looked at device %u\n", device);
    CHECK(false);
}

static uint32_t attach_wheel(void) {
    const SDL_JoystickID id = attach(SDL_JOYSTICK_TYPE_WHEEL, 3, "Stand-in wheel");
    CHECK(await(TB_EVENT_WHEEL_ADDED).device == id);
    await_look(id);
    return id;
}

static void await_force(uint32_t state) {
    for (int i = 0; i < 1000 && stats().force != state; i++) wait_ms(1);
    CHECK(stats().force == state);
}

// Swaps each ms for this long, and returns the axes of the last time.
static TbWheelAxes swap_for(int ms, float level, uint32_t device) {
    TbWheelAxes all[TB_MAX_WHEELS];
    for (int i = 0; i < ms; i++) {
        CHECK(tb_wheel_swap(level, all) == TB_OK);
        wait_ms(1);
    }
    CHECK(tb_wheel_swap(level, all) == TB_OK);
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) {
        if (all[i].device == device) return all[i];
    }
    return (TbWheelAxes){ 0 };
}

// ---- Cases -----------------------------------------------------------------------------------

static void nobody(void) {
    TbWheelAxes all[TB_MAX_WHEELS];
    CHECK(tb_wheel_swap(0.0f, all) == TB_ERR_STATE);
    begin();
    // A gamepad isn't a wheel.
    attach(SDL_JOYSTICK_TYPE_GAMEPAD, SDL_GAMEPAD_AXIS_COUNT, "A pad");
    CHECK(await(TB_EVENT_PAD_ADDED).device != 0);
    TbEvent event;
    wait_ms(20);
    while (tb_poll_events(&event, 1) == 1) CHECK(event.kind != TB_EVENT_WHEEL_ADDED);
    // Without a wheel there is no thread, and SDL's part for force isn't started.
    CHECK(stats().rounds == 0 && (SDL_WasInit(0) & SDL_INIT_HAPTIC) == 0);
    CHECK(swap_for(3, 0.5f, 0).device == 0);
    TbWheelAbout about;
    CHECK(tb_wheel_about(1, &about) == TB_ERR_ARGUMENT && tb_wheel_use(77, 0.5f) == TB_ERR_ARGUMENT);
    CHECK(tb_wheel_use(0, 0.0f) == TB_OK);
    CHECK(tb_shutdown() == TB_OK);
    CHECK(tb_wheel_swap(0.0f, all) == TB_ERR_STATE);
}

static void axes(void) {
    begin();
    const uint32_t wheel = attach_wheel();
    const SDL_JoystickID pedals = attach(SDL_JOYSTICK_TYPE_THROTTLE, 11, "Stand-in pedals \xc3\xbc");
    CHECK(await(TB_EVENT_WHEEL_ADDED).device == pedals);
    TbWheelAbout about;
    CHECK(tb_wheel_about(wheel, &about) == TB_OK);
    CHECK(about.vendor == 0x1209 && about.product == 0xb001 && about.axes == 3 && about.buttons == 12);
    CHECK(about.is_wheel == 1 && about.has_force == 1);
    CHECK(about.name_length == 14 && memcmp(about.name, "Stand-in wheel", 14) == 0);
    CHECK(tb_wheel_about(pedals, &about) == TB_OK);
    CHECK(about.axes == TB_WHEEL_AXES && about.is_wheel == 0 && about.has_force == 0);

    CHECK(SDL_SetJoystickVirtualAxis(SDL_GetJoystickFromID(wheel), 0, -32768));
    CHECK(SDL_SetJoystickVirtualAxis(SDL_GetJoystickFromID(wheel), 2, 77));
    CHECK(SDL_SetJoystickVirtualAxis(SDL_GetJoystickFromID(pedals), 1, 32767));
    CHECK(SDL_SetJoystickVirtualAxis(SDL_GetJoystickFromID(pedals), 7, -5));
    const TbWheelAxes at = swap_for(20, 0.0f, wheel), feet = swap_for(1, 0.0f, pedals);
    CHECK(at.axes[0] == -32768 && at.axes[1] == 0 && at.axes[2] == 77 && at.axes[3] == 0);
    CHECK(feet.axes[0] == 0 && feet.axes[1] == 32767 && feet.axes[7] == -5);
    CHECK(at.age_ns < 20 * SDL_NS_PER_MS);

    CHECK(SDL_SetJoystickVirtualButton(SDL_GetJoystickFromID(wheel), 5, true));
    const TbEvent press = await(TB_EVENT_WHEEL_BUTTON);
    CHECK(press.device == wheel && press.a == 5 && press.b == 1);
    // The D-pad from the middle to up, on to up and right, over to down, to left, and back. Each move begins with what is let go.
    const Uint8 moves[] = { SDL_HAT_UP, SDL_HAT_RIGHTUP, SDL_HAT_DOWN, SDL_HAT_LEFT, SDL_HAT_CENTERED };
    const int32_t expected[][2] = { { 0, 1 }, { 1, 1 }, { 0, 0 }, { 1, 0 }, { 2, 1 }, { 2, 0 }, { 3, 1 }, { 3, 0 } };
    for (size_t i = 0; i < SDL_arraysize(moves); i++) {
        CHECK(SDL_SetJoystickVirtualHat(SDL_GetJoystickFromID(wheel), 0, moves[i]));
        SDL_UpdateJoysticks();
    }
    for (size_t i = 0; i < SDL_arraysize(expected); i++) {
        const TbEvent turn = await(TB_EVENT_WHEEL_BUTTON);
        CHECK(turn.device == wheel && turn.a == (int32_t)TB_WHEEL_HAT_BUTTONS + expected[i][0] && turn.b == expected[i][1]);
    }
    // Nobody asked for force, so nobody touched it.
    CHECK(atomic_load(&opens) == 0 && stats().force == TB_FORCE_NONE);
    CHECK(tb_shutdown() == TB_OK);
}

static void force(void) {
    begin();
    const uint32_t wheel = attach_wheel();
    swap_for(10, 1.0f, wheel);
    CHECK(tb_wheel_use(wheel, 0.5f) == TB_OK);
    await_force(TB_FORCE_READY);
    swap_for(20, 0.25f, wheel);
    CHECK(abs(atomic_load(&motor_level) - 8192) <= 1);
    swap_for(20, -0.25f, wheel);
    CHECK(abs(atomic_load(&motor_level) + 8192) <= 1);
    // Never above the limit, also right after it was lowered.
    swap_for(20, -1.0f, wheel);
    CHECK(abs(atomic_load(&motor_level) + 16384) <= 1);
    CHECK(tb_wheel_use(wheel, 0.1f) == TB_OK);
    swap_for(20, 1.0f, wheel);
    CHECK(abs(atomic_load(&motor_level) - 3277) <= 1 && atomic_load(&opens) == 1);
    // What isn't a share counts as no force.
    TbWheelAxes all[TB_MAX_WHEELS];
    for (int i = 0; i < 4; i++) {
        swap_for(10, 1.0f, wheel);
        CHECK(tb_wheel_swap((float[]){ NAN, INFINITY, 1.1f, -1.1f }[i], all) == TB_ERR_ARGUMENT);
        wait_ms(20);
        CHECK(atomic_load(&motor_level) == 0);
    }
    CHECK(tb_wheel_use(wheel, NAN) == TB_ERR_ARGUMENT && tb_wheel_use(wheel, 1.5f) == TB_ERR_ARGUMENT);
    // The force that nobody renews ends by itself.
    swap_for(20, 1.0f, wheel);
    CHECK(atomic_load(&motor_level) != 0);
    wait_ms(100);
    CHECK(atomic_load(&motor_level) == 0);
    swap_for(20, 1.0f, wheel);
    CHECK(atomic_load(&motor_level) != 0);
    CHECK(tb_wheel_use(0, 0.0f) == TB_OK);
    await_force(TB_FORCE_NONE);
    CHECK(atomic_load(&motor_level) == 0 && atomic_load(&closes) == 1);
    // And on quitting.
    CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
    await_force(TB_FORCE_READY);
    swap_for(20, 1.0f, wheel);
    CHECK(atomic_load(&motor_level) == 32767);
    CHECK(tb_shutdown() == TB_OK);
    CHECK(atomic_load(&motor_level) == 0 && atomic_load(&closes) == 2);
}

// Some bases let an effect go a while after its start, however endless it is meant to be.
static void lasting(void) {
    begin();
    const uint32_t wheel = attach_wheel();
    CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
    await_force(TB_FORCE_READY);
    for (int case_ = 0; case_ < 2; case_++) {
        // A strong force is started again at the latest moment, and a weak one earlier.
        const float level = case_ == 0 ? 0.5f : 0.01f;
        const uint64_t wanted = (case_ == 0 ? TB_RESTART_MS : TB_RESTART_MS / 2) * SDL_NS_PER_MS;
        swap_for(TB_RESTART_MS + 50, level, wheel);
        const int before = atomic_load(&runs);
        const uint64_t began = SDL_GetTicksNS();
        uint64_t oldest = 0;
        for (int i = 0; i < 4 * TB_RESTART_MS; i++) {
            swap_for(1, level, wheel);
            oldest = SDL_max(oldest, SDL_GetTicksNS() - atomic_load(&ran_ns));
            CHECK(atomic_load(&motor_level) != 0);
        }
        // Not earlier, and with room for a busy machine.
        const int more = atomic_load(&runs) - before;
        CHECK(oldest >= wanted - 10 * SDL_NS_PER_MS && oldest < wanted + 90 * SDL_NS_PER_MS);
        const int most = (int)((SDL_GetTicksNS() - began) / wanted) + 1;
        CHECK(more >= 3 && more <= most);
    }
    CHECK(atomic_load(&opens) == 1);
    CHECK(tb_shutdown() == TB_OK);
}

static void unplugged(void) {
    begin();
    for (int i = 1; i <= 6; i++) { // more often than there are slots
        const uint32_t wheel = attach_wheel();
        CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
        await_force(TB_FORCE_READY);
        swap_for(10, 1.0f, wheel);
        CHECK(atomic_load(&motor_level) == 32767);
        CHECK(SDL_DetachVirtualJoystick(wheel));
        CHECK(await(TB_EVENT_WHEEL_REMOVED).device == wheel);
        await_force(TB_FORCE_NONE);
        CHECK(atomic_load(&motor_level) == 0 && atomic_load(&closes) == i);
        CHECK(swap_for(5, 1.0f, wheel).device == 0);
        CHECK(tb_wheel_use(wheel, 1.0f) == TB_ERR_ARGUMENT);
    }
    CHECK(tb_shutdown() == TB_OK);
}

static void crowd(void) {
    begin();
    SDL_JoystickID ids[TB_MAX_WHEELS];
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) ids[i] = attach_wheel();
    attach(SDL_JOYSTICK_TYPE_WHEEL, 1, "One too many");
    TbEvent event;
    wait_ms(30);
    while (tb_poll_events(&event, 1) == 1) CHECK(event.kind != TB_EVENT_WHEEL_ADDED);
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) CHECK(swap_for(3, 0.0f, ids[i]).device == ids[i]);
    // The force moves from one to the next, and only one has it.
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) {
        CHECK(tb_wheel_use(ids[i], 1.0f) == TB_OK);
        while (atomic_load(&opens) != (int)i + 1) wait_ms(1);
        await_force(TB_FORCE_READY);
    }
    CHECK(tb_shutdown() == TB_OK && atomic_load(&closes) == (int)TB_MAX_WHEELS);
}

// All go and others come before anybody looks. Each one still counts.
static void swapped(void) {
    begin();
    SDL_JoystickID ids[TB_MAX_WHEELS];
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) ids[i] = attach_wheel();
    CHECK(tb_wheel_use(ids[0], 1.0f) == TB_OK);
    await_force(TB_FORCE_READY);
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) CHECK(SDL_DetachVirtualJoystick(ids[i]));
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) ids[i] = attach(SDL_JOYSTICK_TYPE_WHEEL, 3, "Another wheel");
    size_t left = 0, came = 0;
    for (int i = 0; i < 1000 && came < TB_MAX_WHEELS; i++) {
        TbEvent event;
        while (tb_poll_events(&event, 1) == 1) {
            left += event.kind == TB_EVENT_WHEEL_REMOVED;
            came += event.kind == TB_EVENT_WHEEL_ADDED;
        }
        wait_ms(1);
    }
    CHECK(left == TB_MAX_WHEELS && came == TB_MAX_WHEELS);
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) CHECK(swap_for(5, 0.0f, ids[i]).device == ids[i]);
    // One that waits and goes again never counts.
    const SDL_JoystickID extra = attach(SDL_JOYSTICK_TYPE_WHEEL, 3, "One too many");
    TbEvent event;
    wait_ms(20);
    CHECK(tb_poll_events(&event, 1) == 0);
    CHECK(SDL_DetachVirtualJoystick(extra) && SDL_DetachVirtualJoystick(ids[0]));
    CHECK(await(TB_EVENT_WHEEL_REMOVED).device == ids[0]);
    for (int i = 0; i < 30; i++) {
        CHECK(tb_poll_events(&event, 1) == 0);
        wait_ms(1);
    }
    CHECK(tb_shutdown() == TB_OK);
}

// SDL holds its lock while it looks for new devices, for as long as the system likes. The force has to end meanwhile.
static void locked(void) {
    begin();
    const uint32_t wheel = attach_wheel();
    CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
    await_force(TB_FORCE_READY);
    for (int case_ = 0; case_ < 2; case_++) {
        swap_for(20, 0.5f, wheel);
        CHECK(atomic_load(&motor_level) > 16000);
        SDL_LockJoysticks();
        // Once by a 0, and once since nobody renews it.
        TbWheelAxes all[TB_MAX_WHEELS];
        for (int i = 0; i < 100; i++) {
            if (case_ == 0) CHECK(tb_wheel_swap(0.0f, all) == TB_OK);
            wait_ms(1);
        }
        const int level = atomic_load(&motor_level);
        CHECK(tb_wheel_swap(0.0f, all) == TB_OK);
        SDL_UnlockJoysticks();
        CHECK(level == 0 && all[0].age_ns > 60 * SDL_NS_PER_MS);
    }
    CHECK(swap_for(20, 0.0f, wheel).age_ns < 20 * SDL_NS_PER_MS);
    CHECK(tb_shutdown() == TB_OK);
}

static void refused(void) {
    begin();
    const uint32_t wheel = attach_wheel();
    atomic_store(&refuses_open, true);
    CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
    await_force(TB_FORCE_REFUSED);
    atomic_store(&refuses_open, false);
    atomic_store(&has_constant, false);
    CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
    for (int i = 0; i < 1000 && atomic_load(&closes) == 0; i++) wait_ms(1);
    await_force(TB_FORCE_REFUSED);
    // Asking again tries again.
    atomic_store(&has_constant, true);
    CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
    await_force(TB_FORCE_READY);
    atomic_store(&refuses_updates, true);
    CHECK(swap_for(40, 1.0f, wheel).device == wheel);
    await_force(TB_FORCE_REFUSED);
    CHECK(atomic_load(&closes) == 2);
    // The wheel still steers.
    CHECK(swap_for(5, 1.0f, wheel).age_ns < 20 * SDL_NS_PER_MS);
    CHECK(tb_shutdown() == TB_OK);
}

static void hangs(void) {
    begin();
    const uint32_t wheel = attach_wheel();
    CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
    await_force(TB_FORCE_READY);
    swap_for(10, 0.5f, wheel);
    atomic_store(&hang_ms, 1500);
    uint64_t longest = 0, oldest = 0;
    TbWheelAxes all[TB_MAX_WHEELS];
    for (int i = 0; i < 1000; i++) {
        const uint64_t began = SDL_GetTicksNS();
        CHECK(tb_wheel_swap((float)(i % 2) * 0.5f, all) == TB_OK);
        TbEvent event;
        while (tb_poll_events(&event, 1) == 1) {}
        longest = SDL_max(longest, SDL_GetTicksNS() - began);
        oldest = SDL_max(oldest, all[0].age_ns);
        wait_ms(1);
    }
    printf("    neither the car's nor the main thread waited more than %.2f ms\n", (double)longest * 1e-6);
    CHECK(longest < 100 * SDL_NS_PER_MS && oldest > 500 * SDL_NS_PER_MS);
    wait_ms(900);
    CHECK(swap_for(20, 0.5f, wheel).age_ns < 20 * SDL_NS_PER_MS); // it goes on
    CHECK(stats().longest_send_ns >= 1400 * SDL_NS_PER_MS);

    // And one that never answers can't keep the game from ending.
    atomic_store(&hang_ms, 20000);
    swap_for(20, 0.9f, wheel);
    const uint64_t began = SDL_GetTicksNS();
    CHECK(tb_shutdown() == TB_OK);
    const uint64_t took = SDL_GetTicksNS() - began;
    printf("    the game ended after %.2f s\n", (double)took * 1e-9);
    CHECK(took >= 900 * SDL_NS_PER_MS && took < 2000 * SDL_NS_PER_MS);
    CHECK(tb_wheel_swap(0.5f, all) == TB_ERR_STATE);
}

static void slow(void) {
    begin();
    const uint32_t wheel = attach_wheel();
    CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
    await_force(TB_FORCE_READY);
    atomic_store(&slow_ms, 3);
    for (int i = 0; i < 400; i++) swap_for(1, (float)(i % 100) * 0.01f, wheel);
    CHECK(stats().send_every_ms == 4 && stats().force == TB_FORCE_READY);
    CHECK(tb_shutdown() == TB_OK);
}

// How well it keeps its time. On a busy machine only the numbers are of interest.
static void pace(void) {
    begin();
    const uint32_t wheel = attach_wheel();
    CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
    await_force(TB_FORCE_READY);
    const TbWheelStats before = stats();
    const uint64_t began = SDL_GetTicksNS();
    for (int i = 0; SDL_GetTicksNS() - began < 5 * SDL_NS_PER_SECOND; i++) swap_for(1, (float)(i % 100) * 0.01f, wheel);
    const double seconds = (double)(SDL_GetTicksNS() - began) * 1e-9;
    const TbWheelStats after = stats();
    const double rate = (double)(after.rounds - before.rounds) / seconds;
    const double late = (double)(after.late_rounds - before.late_rounds) / (double)(after.rounds - before.rounds);
    printf("    %.0f rounds a second, %.3f%% over 0.5 ms late, longest gap %.2f ms\n", rate, 100.0 * late,
           (double)after.longest_gap_ns * 1e-6);
    CHECK(rate > 900.0);
    if (getenv("TB_STRICT_PACE") != NULL) CHECK(late <= 0.001);
    CHECK(tb_shutdown() == TB_OK);
}

static _Atomic bool racing = true;

static void *racer(void *unused) {
    (void)unused;
    TbWheelAxes all[TB_MAX_WHEELS];
    uint64_t swaps = 0;
    for (float level = -1.0f; atomic_load(&racing); level = level >= 0.99f ? -1.0f : level + 0.001f) {
        const int32_t result = tb_wheel_swap(level, all);
        CHECK(result == TB_OK || result == TB_ERR_STATE);
        // Every other function refuses this thread.
        if (swaps++ % 64 == 0) {
            TbWheelStats out;
            const int32_t refused = tb_wheel_stats(&out);
            CHECK(refused == TB_ERR_THREAD || refused == TB_ERR_STATE);
            CHECK(tb_wheel_use(1, 1.0f) < 0);
        }
    }
    return NULL;
}

// Swaps from two threads while devices come and go. For the thread sanitizer above all.
static void race(void) {
    pthread_t threads[2];
    begin();
    for (size_t i = 0; i < COUNT(threads); i++) CHECK(pthread_create(&threads[i], NULL, racer, NULL) == 0);
    for (int i = 0; i < 40; i++) {
        const uint32_t wheel = attach_wheel();
        CHECK(tb_wheel_use(wheel, 0.5f) == TB_OK);
        if (i % 2 == 0) await_force(TB_FORCE_READY);
        CHECK(SDL_SetJoystickVirtualAxis(SDL_GetJoystickFromID(wheel), 0, (Sint16)i));
        wait_ms(i % 5);
        CHECK(SDL_DetachVirtualJoystick(wheel));
        CHECK(await(TB_EVENT_WHEEL_REMOVED).device == wheel);
    }
    CHECK(tb_shutdown() == TB_OK);
    atomic_store(&racing, false);
    for (size_t i = 0; i < COUNT(threads); i++) CHECK(pthread_join(threads[i], NULL) == 0);
    CHECK(atomic_load(&opens) == atomic_load(&closes) && atomic_load(&motor_level) == 0);
}

static const struct { const char *name; void (*run)(void); } CASES[] = {
    { "nobody", nobody }, { "axes", axes }, { "force", force }, { "lasting", lasting }, { "unplugged", unplugged }, { "crowd", crowd },
    { "swapped", swapped }, { "locked", locked },
    { "refused", refused }, { "hangs", hangs }, { "slow", slow }, { "pace", pace }, { "race", race },
};

int main(int count, char **words) {
    // Real gamepads on this computer stay out of it.
    setenv("SDL_GAMECONTROLLER_IGNORE_DEVICES_EXCEPT", "0x1234/0x5678", 1);
    SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, "1");
    int failed = 0;
    for (size_t i = 0; i < COUNT(CASES); i++) {
        if (count > 1) {
            if (strcmp(words[1], CASES[i].name) != 0) continue;
            alarm(TIME_LIMIT_S);
            CASES[i].run();
            return 0;
        }
        // A process of its own, started anew, since a fork with SDL's libraries inside isn't safe everywhere.
        fflush(stdout);
        const pid_t child = fork();
        CHECK(child >= 0);
        if (child == 0) {
            execl(words[0], words[0], CASES[i].name, (char *)NULL);
            _exit(127);
        }
        int status = 0;
        CHECK(waitpid(child, &status, 0) == child);
        const bool passed = WIFEXITED(status) && WEXITSTATUS(status) == 0;
        printf("%s %s\n", passed ? "ok  " : "FAIL", CASES[i].name);
        failed += !passed;
    }
    return count > 1 ? 2 : failed != 0;
}

#else
// ---- The real way, on Linux ------------------------------------------------------------------

// Centres the rim of wheel_device.c by a spring with damping, and says how that went.
int main(int count, char **words) {
    const double seconds = count > 1 ? atof(words[1]) : 3.0;
    const bool dies = count > 2;
    SDL_SetHint(SDL_HINT_JOYSTICK_ALLOW_BACKGROUND_EVENTS, "1");
    alarm(TIME_LIMIT_S);
    begin();
    const uint32_t wheel = await(TB_EVENT_WHEEL_ADDED).device;
    TbWheelAbout about;
    CHECK(tb_wheel_about(wheel, &about) == TB_OK && about.is_wheel == 1 && about.has_force == 1);
    CHECK(tb_wheel_use(wheel, 1.0f) == TB_OK);
    double before = 0.0, first = 0.0, angle = 0.0, longest = 0.0;
    uint32_t oldest = 0;
    const uint64_t began = SDL_GetTicksNS();
    for (int i = 0; (double)(SDL_GetTicksNS() - began) * 1e-9 < seconds; i++) {
        TbWheelAxes all[TB_MAX_WHEELS];
        const double push = -6.0 * angle - 0.6 * (angle - before) / 1e-3;
        before = angle;
        const uint64_t start = SDL_GetTicksNS();
        CHECK(tb_wheel_swap((float)SDL_clamp(push / 12.0, -1.0, 1.0), all) == TB_OK);
        longest = SDL_max(longest, (double)(SDL_GetTicksNS() - start) * 1e-6);
        angle = all[0].axes[0] / 32767.0 * 7.854;
        oldest = SDL_max(oldest, all[0].age_ns);
        if (i == 0) before = angle;
        if (fabs(angle) > fabs(first)) first = angle;
        wait_ms(1);
    }
    const TbWheelStats end = stats();
    printf("    the rim went from %.1f to %.2f degrees; %u sends, the longest %.1f ms; a swap %.2f ms at most, "
           "the axes at most %.0f ms old\n", first * 57.296, angle * 57.296, (unsigned)end.sends,
           (double)end.longest_send_ns * 1e-6, longest, oldest * 1e-6);
    fflush(stdout);
    CHECK(end.force == TB_FORCE_READY && fabs(first) > 0.4 && fabs(angle) < 0.05);
    if (dies) kill(getpid(), SIGKILL);
    CHECK(tb_shutdown() == TB_OK);
    return 0;
}
#endif
