// A steering wheel with a motor that is a program: to the kernel of Linux it is a USB device, by `uinput`. It has a rim
// of 0.05 kg m^2 with some friction, a motor of 12 N m, and stops at 450 degrees to each side. See wheel_linux.sh.
//
//   wheel_device [HANG_AT HANG_FOR]   answers nothing for so many seconds, so long after the first push
//
// It prints the name of its input device and tells on standard error what it was asked to do. It ends with the last
// line "rest" or "pushing", by what the motor does then, when standard input closes.
#include <fcntl.h>
#include <linux/uinput.h>
#include <math.h>
#include <poll.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/ioctl.h>
#include <time.h>
#include <unistd.h>

#define LOCK 7.854
#define TORQUE 12.0
#define INERTIA 0.05
#define FRICTION 0.1

static double now(void) {
    struct timespec time;
    clock_gettime(CLOCK_MONOTONIC, &time);
    return (double)time.tv_sec + (double)time.tv_nsec * 1e-9;
}

static void need(int result, const char *what) {
    if (result >= 0) return;
    perror(what);
    exit(1);
}

static void report(int device, int type, int code, int value) {
    struct input_event event = { .type = (unsigned short)type, .code = (unsigned short)code, .value = value };
    need((int)write(device, &event, sizeof event), "reporting");
}

int main(int count, char **words) {
    const double hang_at = count > 2 ? atof(words[1]) : 1e9, hang_for = count > 2 ? atof(words[2]) : 0.0;
    const int device = open("/dev/uinput", O_RDWR | O_NONBLOCK);
    need(device, "/dev/uinput");
    need(ioctl(device, UI_SET_EVBIT, EV_KEY), "keys");
    need(ioctl(device, UI_SET_EVBIT, EV_ABS), "axes");
    need(ioctl(device, UI_SET_EVBIT, EV_FF), "force");
    for (int i = 0; i < 12; i++) need(ioctl(device, UI_SET_KEYBIT, BTN_JOYSTICK + i), "a button");
    // SDL takes a device for a joystick only if it has two axes and a trigger.
    const int axes[] = { ABS_X, ABS_Y, ABS_Z, ABS_RZ };
    for (int i = 0; i < 4; i++) {
        need(ioctl(device, UI_SET_ABSBIT, axes[i]), "an axis");
        struct uinput_abs_setup range = {
            .code = (unsigned short)axes[i], .absinfo = { .value = 32768, .minimum = 0, .maximum = 65535 }
        };
        need(ioctl(device, UI_ABS_SETUP, &range), "the range of an axis");
    }
    need(ioctl(device, UI_SET_FFBIT, FF_CONSTANT), "a steady force");
    need(ioctl(device, UI_SET_FFBIT, FF_GAIN), "the gain");
    // The numbers of a real base, so that SDL knows it as a wheel.
    struct uinput_setup setup = {
        .id = { .bustype = BUS_USB, .vendor = 0x346e, .product = 0x0004, .version = 1 }, .ff_effects_max = 16
    };
    strcpy(setup.name, "Stand-in base");
    need(ioctl(device, UI_DEV_SETUP, &setup), "the device");
    need(ioctl(device, UI_DEV_CREATE), "the device");
    char name[64] = { 0 };
    need(ioctl(device, UI_GET_SYSNAME(sizeof name), name), "its name");
    printf("%s\n", name);
    fflush(stdout);

    double angle = 0.5, rate = 0.0, last = now(), first = 0.0;
    int level = 0, uploads = 0, before = -1;
    bool plays = false, has_hung = false;
    for (;;) {
        struct pollfd ready[] = { { device, POLLIN, 0 }, { STDIN_FILENO, POLLIN, 0 } };
        poll(ready, 2, 1);
        if (ready[1].revents != 0) break;
        struct input_event event;
        while (read(device, &event, sizeof event) == (ssize_t)sizeof event) {
            if (event.type == EV_UINPUT && event.code == UI_FF_UPLOAD) {
                if (first == 0.0) first = now();
                if (!has_hung && now() - first > hang_at) {
                    has_hung = true;
                    usleep((useconds_t)(hang_for * 1e6));
                }
                struct uinput_ff_upload upload = { .request_id = (unsigned)event.value };
                need(ioctl(device, UI_BEGIN_FF_UPLOAD, &upload), "taking an effect");
                level = upload.effect.u.constant.level;
                upload.retval = 0;
                need(ioctl(device, UI_END_FF_UPLOAD, &upload), "accepting an effect");
                uploads++;
            } else if (event.type == EV_UINPUT && event.code == UI_FF_ERASE) {
                struct uinput_ff_erase erase = { .request_id = (unsigned)event.value };
                need(ioctl(device, UI_BEGIN_FF_ERASE, &erase), "dropping an effect");
                erase.retval = 0;
                need(ioctl(device, UI_END_FF_ERASE, &erase), "having dropped an effect");
                level = 0;
                fprintf(stderr, "    the base: the effect was erased, after %d changes\n", uploads);
            } else if (event.type == EV_FF && event.code != FF_GAIN) {
                plays = event.value != 0;
                fprintf(stderr, "    the base: the effect %s\n", plays ? "plays" : "stops");
            }
        }
        const double time = now(), dt = fmin(time - last, 0.01);
        last = time;
        const double push = plays ? level / 32767.0 * TORQUE : 0.0;
        rate += (push - FRICTION * tanh(50.0 * rate)) / INERTIA * dt;
        angle += rate * dt;
        if (fabs(angle) > LOCK) {
            angle = copysign(LOCK, angle);
            rate = 0.0;
        }
        const int at = (int)(32768.0 + angle / LOCK * 32767.0);
        if (at != before) {
            report(device, EV_ABS, ABS_X, at);
            report(device, EV_SYN, SYN_REPORT, 0);
            before = at;
        }
    }
    fprintf(stderr, "%s\n", plays && level != 0 ? "pushing" : "rest");
    return 0;
}
