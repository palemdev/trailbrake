// Steering wheels and pedals: every joystick that isn't a gamepad. Two threads of their own, a thousand times a second:
// the eyes read the axes, and the motor sends the wheel's force.
//
// Who may touch what:
//   the owner   opens and closes joysticks, in tb_wheel_*; starts and ends both threads
//   the eyes    SDL_UpdateJoysticks and the axes
//   the motor   every call for force, since SDL's part for it isn't safe from several threads
//   any thread  tb_wheels_swap, which touches only atomics and never waits
//
// They are two because of SDL's lock for joysticks. SDL holds it while it looks for new devices, and that takes as long as
// Windows or a driver likes. The eyes have to wait for it. The motor doesn't, but for the moment when it opens a force, so
// that a force can always end. The axes are old then, which the reader sees by their time.
//
// Each device has a `Slot`, and only its state says whose turn it is:
//
//   FREE --owner--> OPEN --owner--> LEAVING --motor--> LET_GO --eyes--> GONE --owner--> FREE
//
// A call for force may hang for as long as the device does; the kernel of Linux waits up to 30 s for a driver. Then only
// the motor hangs. The reader sees that too, since the axes of the device with the force count as old as the motor's last
// round. tb_wheels_shutdown gives a thread up after a second. It then still uses SDL, so SDL may not be ended, and the
// process has to end soon.
//
// The force ends by itself if no new number comes for FRESH_NS, whatever the rest of the program does.
#include "tb_internal.h"
#include <math.h>
#include <stdatomic.h>
#include <stdlib.h>
#include <string.h>
#ifdef __APPLE__
#include <mach/mach.h>
#include <mach/mach_time.h>
#include <mach/thread_policy.h>
#include <pthread.h>
#endif

#define PERIOD_NS SDL_NS_PER_MS
#define FRESH_NS (50 * SDL_NS_PER_MS)
#define SHUTDOWN_NS (1000 * SDL_NS_PER_MS)
// A call for force that takes longer than this is slow. Enough of them, and the force is renewed less often.
#define SLOW_NS (2 * SDL_NS_PER_MS)
#define SLOW_WEIGHT 8u
#define SLOW_LIMIT 64u
#define MOST_EVERY 4u
// So many failures in a row, and the device doesn't want this force.
#define MOST_FAILURES 10u
// SDL 3.4 gives DirectInput and macOS an endless effect as one of 4,294,966,296 us, since it counts in 32 bits. Some
// bases, such as Simagic's, keep only 16 bits of it in ms, and let the force go after 35 s. So the effect is started again
// after CALM_NS, as soon as the force is too weak for anybody to feel a gap, and after RESTART_NS at the latest. Linux
// has an endless effect of its own. The tests set the times themselves.
#ifndef TB_RESTART_MS
#if defined(_WIN32) || defined(__APPLE__)
#define TB_RESTART_MS 10000
#else
#define TB_RESTART_MS 0 // never
#endif
#endif
#define RESTART_NS ((uint64_t)TB_RESTART_MS * SDL_NS_PER_MS)
#define CALM_NS (RESTART_NS / 2)
#define CALM_LEVEL 1000 // of 32767

enum { FREE, OPEN, LEAVING, LET_GO, GONE };

typedef struct Slot {
    _Atomic int state;
    // Written while the slot is FREE, and read only when it isn't.
    SDL_Joystick *joystick;
    int axes;
    _Atomic uint32_t id; // atomic, since tb_wheels_swap may look while the slot changes hands
    // From the eyes. Two words of four axes each, and the time of the look, which is written last.
    _Atomic uint64_t axis_words[2];
    _Atomic uint64_t seen_ns;
    uint8_t hats[TB_WHEEL_HATS]; // SDL's bits, as the last events had them. The owner's.
} Slot;

static Slot slots[TB_MAX_WHEELS];
static SDL_Thread *eyes_thread = NULL, *motor_thread = NULL; // the owner's
// Those that came while no slot was free. The owner's.
static SDL_JoystickID waiting[2 * TB_MAX_WHEELS];
static bool has_force_part = false;        // the owner's: SDL_INIT_HAPTIC succeeded

static _Atomic bool wants_end = false;
static _Atomic bool eyes_ended = true, motor_ended = true;
static _Atomic uint64_t motor_ns = 0; // when the motor's last round ended
// The device that gets the force, or 0, and the most that it may get, 0 to 32767. In one word, so that a limit never
// meets another device. The number of the request is in it too, so that asking again tries again.
static _Atomic uint64_t wanted_use = 0;
// What the force should be, -32767 to 32767, and since when. In two words: a reader that sees a new time with an old
// force is one round late.
static _Atomic int wanted_level = 0;
static _Atomic uint64_t wanted_ns = 0;

static _Atomic uint32_t force_state = TB_FORCE_NONE;
static _Atomic uint64_t rounds = 0;
static _Atomic uint64_t sends = 0;
static _Atomic uint64_t late_rounds = 0;
static _Atomic uint64_t longest_gap_ns = 0;
static _Atomic uint64_t longest_send_ns = 0;
static _Atomic uint32_t send_every = 1;

// ---- The motor -------------------------------------------------------------------------------

// Used by the motor only.
typedef struct Force {
    SDL_Haptic *haptic; // null if none is open
    SDL_JoystickID id;
    uint64_t use;       // the request that led here
    SDL_HapticEffectID effect;
    SDL_HapticEffect data;
    int sent;
    int most;
    uint32_t failures;
    uint32_t slowness;
    uint64_t started_ns; // when the effect was last started
} Force;

static void note(_Atomic uint64_t *highest, uint64_t value) {
    if (value > atomic_load_explicit(highest, memory_order_relaxed)) {
        atomic_store_explicit(highest, value, memory_order_relaxed);
    }
}

// Whatever the system allows. If it refuses, the thread stays an ordinary one, and is late more often.
static void hurry(void) {
#ifdef __APPLE__
    mach_timebase_info_data_t base;
    if (mach_timebase_info(&base) != KERN_SUCCESS) return;
    const double per_us = 1000.0 * base.denom / base.numer;
    thread_time_constraint_policy_data_t policy = {
        .period = (uint32_t)(1000 * per_us),
        .computation = (uint32_t)(100 * per_us),
        .constraint = (uint32_t)(500 * per_us),
        .preemptible = TRUE,
    };
    (void)thread_policy_set(pthread_mach_thread_np(pthread_self()), THREAD_TIME_CONSTRAINT_POLICY,
                            (thread_policy_t)&policy, THREAD_TIME_CONSTRAINT_POLICY_COUNT);
#else
    (void)SDL_SetCurrentThreadPriority(SDL_THREAD_PRIORITY_TIME_CRITICAL);
#endif
}

static void force_close(Force *force, uint32_t state) {
    if (force->haptic != NULL) SDL_CloseHaptic(force->haptic); // it stops and removes the effect
    force->haptic = NULL;
    force->sent = 0;
    atomic_store(&force_state, state);
}

static bool force_send(Force *force, int level) {
    if (level == force->sent) return true;
    force->data.constant.level = (Sint16)level;
    const uint64_t began = SDL_GetTicksNS();
    const bool sent = SDL_UpdateHapticEffect(force->haptic, force->effect, &force->data);
    const uint64_t took = SDL_GetTicksNS() - began;
    note(&longest_send_ns, took);
    atomic_fetch_add_explicit(&sends, 1, memory_order_relaxed);
    if (took > SLOW_NS) force->slowness += SLOW_WEIGHT;
    else if (force->slowness > 0) force->slowness--;
    const uint32_t every = atomic_load_explicit(&send_every, memory_order_relaxed);
    if (force->slowness >= SLOW_LIMIT && every < MOST_EVERY) {
        atomic_store_explicit(&send_every, 2 * every, memory_order_relaxed);
        force->slowness = 0;
        tb_log("the wheel's force is slow; it is now renewed every %u ms", 2 * every);
    }
    if (sent) {
        force->sent = level;
        force->failures = 0;
    } else {
        force->failures++;
    }
    return sent;
}

#if TB_RESTART_MS > 0
// Starts the effect again before the base lets it go. It keeps its level.
static void force_keep(Force *force) {
    const uint64_t began = SDL_GetTicksNS(), since = began - force->started_ns;
    if (since < CALM_NS || (since < RESTART_NS && abs(force->sent) > CALM_LEVEL)) return;
    // If it fails, the next try has as much time as after a start, so that a base that refuses isn't asked all the time.
    force->started_ns = began;
    if (!SDL_RunHapticEffect(force->haptic, force->effect, 1)) {
        tb_log("the wheel's force can't be started again: %s", SDL_GetError());
    }
    note(&longest_send_ns, SDL_GetTicksNS() - began);
}
#endif

static void force_open(Force *force, SDL_Joystick *joystick) {
    atomic_store(&force_state, TB_FORCE_OPENING);
    const char *step = "opening it";
    force->haptic = SDL_OpenHapticFromJoystick(joystick);
    if (force->haptic != NULL) {
        step = "it has no steady force";
        if ((SDL_GetHapticFeatures(force->haptic) & SDL_HAPTIC_CONSTANT) != 0) {
            // It lasts until it is changed. Changing the direction restarts the effect on some devices, so only the
            // level ever changes, and its sign is the direction.
            // Not by `{ 0 }`: this is a union, and from version 15 on GCC then clears only its first member. The rest,
            // such as the level, would be whatever was there before.
            SDL_zero(force->data);
            force->data.type = SDL_HAPTIC_CONSTANT;
            force->data.constant.direction.type = SDL_HAPTIC_STEERING_AXIS;
            force->data.constant.length = SDL_HAPTIC_INFINITY;
            force->sent = 0;
            force->failures = 0;
            force->slowness = 0;
            step = "starting the effect";
            force->effect = SDL_CreateHapticEffect(force->haptic, &force->data);
            if (force->effect >= 0 && SDL_RunHapticEffect(force->haptic, force->effect, 1)) {
                force->started_ns = SDL_GetTicksNS();
                atomic_store_explicit(&send_every, 1, memory_order_relaxed);
                atomic_store(&force_state, TB_FORCE_READY);
                return;
            }
        }
    }
    tb_log("the wheel's force: %s: %s", step, SDL_GetError());
    force_close(force, TB_FORCE_REFUSED);
}

static uint64_t use_of(SDL_JoystickID id, int most, uint32_t request) {
    return (uint64_t)id << 32 | (uint64_t)(uint16_t)request << 16 | (uint64_t)(uint16_t)most;
}

// Opens or closes the force as the owner wishes.
static void force_follow(Force *force) {
    const uint64_t use = atomic_load(&wanted_use);
    if (use == force->use) return;
    const SDL_JoystickID id = (SDL_JoystickID)(use >> 32);
    force->use = use;
    force->most = (int)(use & 0xffffu);
    if (force->haptic != NULL && force->id == id) return; // only the limit is new
    force_close(force, TB_FORCE_NONE);
    force->id = id;
    if (id == 0) return;
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) {
        if (atomic_load(&slots[i].state) == OPEN && slots[i].id == id) {
            force_open(force, slots[i].joystick);
            return;
        }
    }
}

static int level_now(const Force *force) {
    const uint64_t since = atomic_load_explicit(&wanted_ns, memory_order_acquire);
    const uint64_t now = SDL_GetTicksNS();
    if (since == 0 || (now > since && now - since > FRESH_NS)) return 0;
    const int level = atomic_load_explicit(&wanted_level, memory_order_relaxed);
    return SDL_clamp(level, -force->most, force->most);
}

// Waits for the next ms. `last` is when the last round ended.
static void keep_pace(uint64_t *due, uint64_t *last) {
    const uint64_t now = SDL_GetTicksNS();
    if (*last != 0) {
        note(&longest_gap_ns, now - *last);
        if (now - *last > PERIOD_NS + PERIOD_NS / 2) atomic_fetch_add_explicit(&late_rounds, 1, memory_order_relaxed);
    }
    *last = now;
    *due += PERIOD_NS;
    if (*due > now) SDL_DelayNS(*due - now);
    else *due = now; // what was missed is gone
}

static int SDLCALL run_motor(void *unused) {
    (void)unused;
    hurry();
    Force force = { 0 };
    uint64_t due = SDL_GetTicksNS(), last = 0;
    for (uint64_t round = 0; !atomic_load(&wants_end); round++) {
        for (size_t i = 0; i < TB_MAX_WHEELS; i++) {
            if (atomic_load(&slots[i].state) != LEAVING) continue;
            if (force.haptic != NULL && force.id == slots[i].id) force_close(&force, TB_FORCE_NONE);
            atomic_store(&slots[i].state, LET_GO);
        }
        force_follow(&force);
        if (force.haptic != NULL && round % atomic_load_explicit(&send_every, memory_order_relaxed) == 0) {
            if (!force_send(&force, level_now(&force)) && force.failures >= MOST_FAILURES) {
                tb_log("the wheel refuses its force: %s", SDL_GetError());
                force_close(&force, TB_FORCE_REFUSED);
            }
        }
#if TB_RESTART_MS > 0
        if (force.haptic != NULL) force_keep(&force);
#endif
        atomic_store_explicit(&motor_ns, SDL_GetTicksNS(), memory_order_relaxed);
        keep_pace(&due, &last);
    }
    if (force.haptic != NULL) (void)force_send(&force, 0);
    force_close(&force, TB_FORCE_NONE);
    atomic_store(&motor_ended, true);
    return 0;
}

// ---- The eyes --------------------------------------------------------------------------------

static void look(Slot *slot) {
    uint64_t words[2] = { 0, 0 };
    for (int axis = 0; axis < slot->axes; axis++) {
        words[axis / 4] |= (uint64_t)(uint16_t)SDL_GetJoystickAxis(slot->joystick, axis) << (16 * (axis % 4));
    }
    atomic_store_explicit(&slot->axis_words[0], words[0], memory_order_relaxed);
    atomic_store_explicit(&slot->axis_words[1], words[1], memory_order_relaxed);
    atomic_store_explicit(&slot->seen_ns, SDL_GetTicksNS(), memory_order_release);
}

static int SDLCALL run_eyes(void *unused) {
    (void)unused;
    hurry();
    uint64_t due = SDL_GetTicksNS(), last = 0;
    while (!atomic_load(&wants_end)) {
        SDL_UpdateJoysticks();
        for (size_t i = 0; i < TB_MAX_WHEELS; i++) {
            const int state = atomic_load(&slots[i].state);
            if (state == OPEN) look(&slots[i]);
            else if (state == LET_GO) atomic_store(&slots[i].state, GONE);
        }
        atomic_fetch_add_explicit(&rounds, 1, memory_order_relaxed);
        keep_pace(&due, &last);
    }
    atomic_store(&eyes_ended, true);
    return 0;
}

// ---- The owner -------------------------------------------------------------------------------

static Slot *find(SDL_JoystickID id) {
    for (size_t i = 0; id != 0 && i < TB_MAX_WHEELS; i++) {
        if (atomic_load(&slots[i].state) == OPEN && slots[i].id == id) return &slots[i];
    }
    return NULL;
}

// SDL tells of each device only once, so whoever found no slot is told of again when there is one.
static void call_the_next(void) {
    for (size_t i = 0; i < SDL_arraysize(waiting); i++) {
        if (waiting[i] == 0) continue;
        SDL_Event event;
        SDL_zero(event);
        event.type = SDL_EVENT_JOYSTICK_ADDED;
        event.jdevice.which = waiting[i];
        waiting[i] = 0;
        SDL_PushEvent(&event);
        return;
    }
}

static void forget_waiting(SDL_JoystickID id) {
    for (size_t i = 0; i < SDL_arraysize(waiting); i++) {
        if (waiting[i] == id) waiting[i] = 0;
    }
}

// Frees the slots that both threads have let go.
void tb_wheels_sweep(void) {
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) {
        if (atomic_load(&slots[i].state) != GONE) continue;
        SDL_CloseJoystick(slots[i].joystick);
        slots[i].joystick = NULL;
        slots[i].id = 0;
        atomic_store(&slots[i].state, FREE);
        call_the_next();
    }
}

static bool begin_threads(void) {
    if (motor_thread != NULL && eyes_thread != NULL) return true;
    // Only now, so that a player without a wheel never pays for it.
    has_force_part = SDL_InitSubSystem(SDL_INIT_HAPTIC);
    if (!has_force_part) tb_log("no force for wheels: %s", SDL_GetError());
    atomic_store(&wants_end, false);
    if (motor_thread == NULL) {
        atomic_store(&motor_ns, 0);
        atomic_store(&motor_ended, false);
        motor_thread = SDL_CreateThread(run_motor, "tb wheel motor", NULL);
        if (motor_thread == NULL) atomic_store(&motor_ended, true);
    }
    if (motor_thread != NULL) {
        atomic_store(&eyes_ended, false);
        eyes_thread = SDL_CreateThread(run_eyes, "tb wheel eyes", NULL);
        if (eyes_thread != NULL) return true;
        atomic_store(&eyes_ended, true);
    }
    tb_log("starting the threads for wheels: %s", SDL_GetError());
    return false;
}

bool tb_wheels_open(SDL_JoystickID id) {
    tb_wheels_sweep();
    if (id == 0 || SDL_IsGamepad(id) || find(id) != NULL) return false;
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) {
        Slot *slot = &slots[i];
        if (atomic_load(&slot->state) != FREE) continue;
        SDL_Joystick *joystick = SDL_OpenJoystick(id);
        if (joystick == NULL) {
            tb_log("opening joystick %u: %s", (unsigned)id, SDL_GetError());
            return false;
        }
        const int axes = SDL_GetNumJoystickAxes(joystick);
        slot->id = id;
        slot->joystick = joystick;
        slot->axes = SDL_clamp(axes, 0, (int)TB_WHEEL_AXES);
        memset(slot->hats, 0, sizeof slot->hats);
        atomic_store(&slot->axis_words[0], 0);
        atomic_store(&slot->axis_words[1], 0);
        atomic_store(&slot->seen_ns, 0);
        if (!begin_threads()) {
            SDL_CloseJoystick(joystick);
            slot->joystick = NULL;
            slot->id = 0;
            return false;
        }
        atomic_store(&slot->state, OPEN);
        return true;
    }
    for (size_t i = 0; i < SDL_arraysize(waiting); i++) {
        if (waiting[i] != 0) continue;
        waiting[i] = id;
        return false;
    }
    tb_log("ignoring joystick %u: %u are open already", (unsigned)id, TB_MAX_WHEELS);
    return false;
}

bool tb_wheels_close(SDL_JoystickID id) {
    forget_waiting(id);
    Slot *slot = find(id);
    if (slot == NULL) return false;
    atomic_store(&slot->state, LEAVING);
    return true;
}

bool tb_wheels_has(SDL_JoystickID id) {
    return find(id) != NULL;
}

uint8_t tb_wheels_turn_hat(SDL_JoystickID id, uint8_t hat, uint8_t now) {
    Slot *slot = find(id);
    if (slot == NULL || hat >= TB_WHEEL_HATS) return 0;
    const uint8_t changed = slot->hats[hat] ^ now;
    slot->hats[hat] = now;
    return changed;
}

int32_t tb_wheels_about(uint32_t id, TbWheelAbout *out) {
    const Slot *slot = find(id);
    if (slot == NULL) return TB_ERR_ARGUMENT;
    memset(out, 0, sizeof *out);
    out->vendor = SDL_GetJoystickVendor(slot->joystick);
    out->product = SDL_GetJoystickProduct(slot->joystick);
    out->axes = (uint32_t)slot->axes;
    const int buttons = SDL_GetNumJoystickButtons(slot->joystick);
    out->buttons = (uint32_t)SDL_clamp(buttons, 0, (int)TB_WHEEL_BUTTONS);
    out->is_wheel = SDL_GetJoystickType(slot->joystick) == SDL_JOYSTICK_TYPE_WHEEL;
    out->has_force = has_force_part && SDL_IsJoystickHaptic(slot->joystick);
    const char *name = SDL_GetJoystickName(slot->joystick);
    if (name != NULL) {
        // SDL's copy cuts between characters and never inside one.
        char text[TB_WHEEL_NAME_BYTES + 1];
        SDL_utf8strlcpy(text, name, sizeof text);
        out->name_length = (uint32_t)strlen(text);
        memcpy(out->name, text, out->name_length);
    }
    return TB_OK;
}

int32_t tb_wheels_use(uint32_t id, float most) {
    static uint32_t request = 0; // the owner's
    if (id != 0 && find(id) == NULL) return TB_ERR_ARGUMENT;
    if (id != 0 && !has_force_part) return TB_ERR_PLATFORM;
    request++;
    atomic_store(&wanted_use, id == 0 ? 0 : use_of(id, (int)lroundf(most * 32767.0f), request));
    return TB_OK;
}

void tb_wheels_stats(TbWheelStats *out) {
    memset(out, 0, sizeof *out);
    out->rounds = atomic_load(&rounds);
    out->late_rounds = atomic_load(&late_rounds);
    out->sends = atomic_load(&sends);
    out->longest_gap_ns = atomic_load(&longest_gap_ns);
    out->longest_send_ns = atomic_load(&longest_send_ns);
    out->force = atomic_load(&force_state);
    out->send_every_ms = atomic_load(&send_every);
}

// Waits for the end of a thread until `end`. False if it is left behind.
static bool end_thread(SDL_Thread **thread, const _Atomic bool *ended, uint64_t end) {
    if (*thread == NULL) return true;
    while (!atomic_load(ended) && SDL_GetTicksNS() < end) SDL_DelayNS(PERIOD_NS);
    const bool is_over = atomic_load(ended);
    if (is_over) SDL_WaitThread(*thread, NULL);
    else SDL_DetachThread(*thread);
    *thread = NULL;
    return is_over;
}

bool tb_wheels_shutdown(void) {
    atomic_store(&wants_end, true);
    const uint64_t end = SDL_GetTicksNS() + SHUTDOWN_NS;
    const bool motor_over = end_thread(&motor_thread, &motor_ended, end);
    const bool eyes_over = end_thread(&eyes_thread, &eyes_ended, end);
    if (!motor_over || !eyes_over) {
        tb_log("the wheel doesn't answer, so its thread is left behind");
        return false;
    }
    SDL_zeroa(waiting);
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) {
        if (atomic_load(&slots[i].state) == FREE) continue;
        SDL_CloseJoystick(slots[i].joystick);
        atomic_store(&slots[i].state, FREE);
    }
    return true;
}

// ---- Any thread ------------------------------------------------------------------------------

void tb_wheels_swap(float level, TbWheelAxes *out) {
    atomic_store_explicit(&wanted_level, (int)lroundf(level * 32767.0f), memory_order_relaxed);
    const uint64_t now = SDL_GetTicksNS();
    atomic_store_explicit(&wanted_ns, now, memory_order_release);
    memset(out, 0, TB_MAX_WHEELS * sizeof *out);
    // The device that the motor pushes is only as fresh as the motor.
    const uint32_t pushed = (uint32_t)(atomic_load(&wanted_use) >> 32);
    const uint64_t beat = atomic_load_explicit(&motor_ns, memory_order_relaxed);
    for (size_t i = 0; i < TB_MAX_WHEELS; i++) {
        Slot *slot = &slots[i];
        if (atomic_load(&slot->state) != OPEN) continue;
        uint64_t seen = atomic_load_explicit(&slot->seen_ns, memory_order_acquire);
        if (seen == 0) continue; // nobody has looked yet
        if (slot->id == pushed && beat != 0 && beat < seen) seen = beat;
        out[i].device = slot->id;
        out[i].age_ns = now > seen ? (uint32_t)SDL_min(now - seen, UINT32_MAX) : 0;
        for (size_t axis = 0; axis < TB_WHEEL_AXES; axis++) {
            const uint64_t word = atomic_load_explicit(&slot->axis_words[axis / 4], memory_order_relaxed);
            out[i].axes[axis] = (int16_t)(uint16_t)(word >> (16 * (axis % 4)));
        }
    }
}
