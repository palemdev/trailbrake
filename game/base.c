// A made-up steering wheel with a motor, for game/hands.c. It is a virtual joystick of SDL, and it takes the place of SDL's
// functions for force. Behind them is a rim with a weight and friction, which the motor and a pretended hand turn.
//
// With BASE=FILE in the environment it is plugged in from the start, and writes there how the rim did, one line for each
// ms: the time since the start in ms, the motor's torque in N m, the rim's angle in rad, and the hand's torque in N m.
// Left is positive, and it is what the rim feels, whatever the game believes. Lines with # say what happened.
//
//   BASE_NM       how strong the motor is: 8 if left out
//   BASE_OPENS    how many ms it takes to give its force to a game: 0 if left out
//   BASE_REVERSED 1 if it turns the rim the other way than the game asks for
//
// What it adds to the list of hands.c:
//   rim DEGREES MS     a hand takes the rim there, positive to the left, in so long, and holds it
//   free 0 0           it lets go
//   push NMM MS        it pushes with so many N mm instead, wherever the rim is, for so long, and lets go
//   pedal AXIS VALUE   1 is the throttle and 2 the brake. The value is what the device says: 32767 at rest, -32768 pressed
//   knob BUTTON DOWN  a button on the wheel, from 0
//   hat BITS 0         its D-pad: 1 is up, 2 right, 4 down and 8 left
//   gone 0 0           the wheel is unplugged
//   hang MS 0          the next call for force takes so long
//   refuse YES 0       every call for force fails
#include <math.h>

#define BASE_AXES 3
#define BASE_BUTTONS 12
#define BASE_HALF_TURN 7.853981633974483 // 450 degrees
#define BASE_INERTIA 0.06
#define BASE_FRICTION 0.15
#define BASE_DELAY 4 // ms

static FILE *base_file;
static SDL_Joystick *base_stick;
static SDL_JoystickID base_id;
static SDL_Thread *base_thread;
static SDL_AtomicInt base_ends;
static double base_strength = 8.0;
static SDL_AtomicInt base_level, base_hang, base_refuses, base_gone;
static int base_device;
// Of the hand.
static SDL_AtomicInt hand_mode, hand_target, hand_time, hand_push, push_time; // mode: 0 nothing, 1 holds, 2 pushes

static double base_sign(double value) {
    return value > 0.0 ? 1.0 : value < 0.0 ? -1.0 : 0.0;
}

static int SDLCALL base_run(void *unused) {
    (void)unused;
    double angle = 0.0, rate = 0.0, target = 0.0, began_at = 0.0;
    int levels[BASE_DELAY] = { 0 };
    int last_goal = 0, last_mode = 0;
    Uint64 since = 0;
    const Uint64 start = SDL_GetTicksNS();
    Uint64 before = start;
    for (int round = 0; !SDL_GetAtomicInt(&base_ends); round++) {
        SDL_DelayNS(SDL_NS_PER_MS);
        const Uint64 now = SDL_GetTicksNS();
        const double dt = SDL_min(now - before, 20 * SDL_NS_PER_MS) * 1e-9;
        before = now;
        const int level = levels[round % BASE_DELAY];
        levels[round % BASE_DELAY] = SDL_GetAtomicInt(&base_level);
        const double motor = level / 32767.0 * base_strength;
        int mode = SDL_GetAtomicInt(&hand_mode);
        const int goal = SDL_GetAtomicInt(&hand_target);
        // Counted here, so that a late picture makes no push shorter.
        if (mode == 2 && last_mode != 2) since = now;
        if (mode == 2 && now - since > (Uint64)SDL_GetAtomicInt(&push_time) * SDL_NS_PER_MS) {
            SDL_CompareAndSwapAtomicInt(&hand_mode, 2, 0);
            mode = 0;
        }
        if (mode == 1) {
            if (last_mode != 1 || goal != last_goal) (began_at = angle, since = now, last_goal = goal);
            const double share = SDL_min(1.0, (now - since) * 1e-6 / SDL_max(1, SDL_GetAtomicInt(&hand_time)));
            const double end = goal * 0.017453292519943295;
            target = began_at + (end - began_at) * share;
        }
        last_mode = mode;
        double hand = 0.0;
        for (int step = 0; step < 10; step++) {
            hand = mode == 1 ? SDL_clamp(120.0 * (target - angle) - 5.0 * rate, -40.0, 40.0)
                 : mode == 2 ? SDL_GetAtomicInt(&hand_push) * 1e-3 : 0.0;
            const double push = motor + hand;
            const double h = 0.1 * dt;
            if (rate == 0.0 && fabs(push) <= BASE_FRICTION) continue;
            const double friction = rate != 0.0 ? base_sign(rate) * BASE_FRICTION : base_sign(push) * BASE_FRICTION;
            const double next = rate + h * (push - friction) / BASE_INERTIA;
            rate = next * rate < 0.0 && fabs(push) <= BASE_FRICTION ? 0.0 : next;
            angle += h * rate;
            if (fabs(angle) > BASE_HALF_TURN) (angle = base_sign(angle) * BASE_HALF_TURN, rate = 0.0);
        }
        if (!SDL_GetAtomicInt(&base_gone)) {
            // To the right is more, as on a real one.
            SDL_SetJoystickVirtualAxis(base_stick, 0, (Sint16)lround(-angle / BASE_HALF_TURN * 32767.0));
        }
        fprintf(base_file, "%.1f %.3f %.4f %.3f\n", (now - start) * 1e-6, motor, angle, hand);
        if (round % 50 == 0) fflush(base_file);
    }
    return 0;
}

static void base_note(const char *what, int a, int b) {
    if (base_file != NULL) fprintf(base_file, "# %s %d %d\n", what, a, b);
}

static void base_plug(void) {
    if (getenv("BASE") == NULL) return;
    base_file = fopen(getenv("BASE"), "w");
    if (base_file == NULL) give_up("no file for the wheel");
    if (getenv("BASE_NM") != NULL) base_strength = atof(getenv("BASE_NM"));
    if (getenv("BASE_REVERSED") != NULL) base_strength = -base_strength;
    SDL_VirtualJoystickDesc desc;
    SDL_INIT_INTERFACE(&desc);
    desc.type = SDL_JOYSTICK_TYPE_WHEEL;
    desc.vendor_id = 0x1209;
    desc.product_id = 0xb001;
    desc.naxes = BASE_AXES;
    desc.nbuttons = BASE_BUTTONS;
    desc.nhats = 1;
    desc.name = "Made-up wheel";
    base_id = SDL_AttachVirtualJoystick(&desc);
    base_stick = SDL_OpenJoystick(base_id);
    if (base_stick == NULL) give_up("no wheel");
    SDL_SetJoystickVirtualAxis(base_stick, 1, 32767);
    SDL_SetJoystickVirtualAxis(base_stick, 2, 32767);
    base_thread = SDL_CreateThread(base_run, "made-up wheel", NULL);
    if (base_thread == NULL) give_up("no thread for the wheel");
}

// Before SDL ends, which takes the joystick away.
static void base_end(void) {
    SDL_SetAtomicInt(&base_ends, 1);
    if (base_thread != NULL) SDL_WaitThread(base_thread, NULL);
    base_thread = NULL;
    if (base_file != NULL) fflush(base_file);
}

// False if it isn't for the wheel.
static bool base_act(const char *what, int a, int b) {
    if (strcmp(what, "rim") == 0) {
        SDL_SetAtomicInt(&hand_time, b);
        SDL_SetAtomicInt(&hand_target, a);
        SDL_SetAtomicInt(&hand_mode, 1);
    } else if (strcmp(what, "free") == 0) {
        SDL_SetAtomicInt(&hand_mode, 0);
    } else if (strcmp(what, "push") == 0) {
        SDL_SetAtomicInt(&hand_push, a);
        SDL_SetAtomicInt(&push_time, b);
        SDL_SetAtomicInt(&hand_mode, 2);
    } else if (strcmp(what, "pedal") == 0) {
        SDL_SetJoystickVirtualAxis(base_stick, a, (Sint16)b);
    } else if (strcmp(what, "knob") == 0) {
        SDL_SetJoystickVirtualButton(base_stick, a, b != 0);
    } else if (strcmp(what, "hat") == 0) {
        SDL_SetJoystickVirtualHat(base_stick, 0, (Uint8)a);
    } else if (strcmp(what, "gone") == 0) {
        SDL_SetAtomicInt(&base_gone, 1);
        SDL_DetachVirtualJoystick(base_id);
    } else if (strcmp(what, "hang") == 0) {
        SDL_SetAtomicInt(&base_hang, a);
    } else if (strcmp(what, "refuse") == 0) {
        SDL_SetAtomicInt(&base_refuses, a);
    } else {
        return false;
    }
    return true;
}

// ---- Instead of SDL's functions for force ----------------------------------------------------

bool SDL_IsJoystickHaptic(SDL_Joystick *joystick) {
    return SDL_GetJoystickType(joystick) == SDL_JOYSTICK_TYPE_WHEEL;
}

SDL_Haptic *SDL_OpenHapticFromJoystick(SDL_Joystick *joystick) {
    (void)joystick;
    if (getenv("BASE_OPENS") != NULL) SDL_Delay((Uint32)atoi(getenv("BASE_OPENS")));
    base_note("the force is opened", 0, 0);
    return (SDL_Haptic *)&base_device;
}

Uint32 SDL_GetHapticFeatures(SDL_Haptic *haptic) {
    (void)haptic;
    return SDL_HAPTIC_CONSTANT;
}

SDL_HapticEffectID SDL_CreateHapticEffect(SDL_Haptic *haptic, const SDL_HapticEffect *effect) {
    (void)haptic;
    SDL_SetAtomicInt(&base_level, effect->constant.level);
    return 0;
}

bool SDL_RunHapticEffect(SDL_Haptic *haptic, SDL_HapticEffectID effect, Uint32 iterations) {
    (void)haptic;
    return effect == 0 && iterations == 1;
}

bool SDL_UpdateHapticEffect(SDL_Haptic *haptic, SDL_HapticEffectID effect, const SDL_HapticEffect *data) {
    (void)haptic;
    (void)effect;
    const int hang = SDL_SetAtomicInt(&base_hang, 0);
    if (hang > 0) SDL_Delay((Uint32)hang);
    if (SDL_GetAtomicInt(&base_refuses)) return SDL_SetError("refused by the made-up wheel");
    SDL_SetAtomicInt(&base_level, data->constant.level);
    return true;
}

void SDL_CloseHaptic(SDL_Haptic *haptic) {
    (void)haptic;
    SDL_SetAtomicInt(&base_level, 0);
    base_note("the force is closed", 0, 0);
}
