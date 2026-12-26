// Trailbrake.app's program. It runs the game, which is a program for the command line, with the right files, writes what
// it says to a log, and shows a message if it fails, as tools/windows/launcher.c does on Windows.
//
// This process becomes the game itself, since the Dock waits for the program that it started. A second process stays
// behind and watches how it ends, so that a crash or a missing library gets a message too.
//
// VERSION comes from tools/macos/build, and tools/macos/install-test gives a test version another NAME and a FOLDER of its
// own for the settings and all else that the game keeps. With TRAILBRAKE_QUIET set, for tests, the message goes only to the log.
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <mach-o/dyld.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/event.h>
#include <sys/stat.h>
#include <sys/wait.h>
#include <unistd.h>

#define LINES 4 // how many lines of the log's end are shown
#ifndef NAME
#define NAME "Trailbrake"
#define FOLDER "Trailbrake"
#endif

static char here[PATH_MAX], game[PATH_MAX], resources[PATH_MAX], support[PATH_MAX], data[PATH_MAX];
static char log_path[PATH_MAX], log_before[PATH_MAX];

static bool print(char *out, size_t room, const char *format, ...) __attribute__((format(printf, 3, 4)));
static bool print(char *out, size_t room, const char *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    const int length = vsnprintf(out, room, format, arguments);
    va_end(arguments);
    return length >= 0 && (size_t)length < room;
}

static bool find_places(void) {
    char given[PATH_MAX];
    uint32_t room = sizeof given;
    const char *home = getenv("HOME");
    if (_NSGetExecutablePath(given, &room) != 0 || realpath(given, here) == NULL || home == NULL) return false;
    *strrchr(here, '/') = '\0';
    return print(game, sizeof game, "%s/game", here) && print(resources, sizeof resources, "%s/../Resources", here)
        && print(support, sizeof support, "%s/Library/Application Support", home)
        && print(data, sizeof data, "%s/" FOLDER, support)
        && print(log_path, sizeof log_path, "%s/log.txt", data)
        && print(log_before, sizeof log_before, "%s/log-before.txt", data);
}

// Without a log the game runs all the same.
static void open_log(void) {
    (void)mkdir(support, 0700);
    (void)mkdir(data, 0755);
    (void)rename(log_path, log_before);
    const int file = open(log_path, O_WRONLY | O_CREAT | O_TRUNC | O_APPEND, 0644);
    if (file < 0) return;
    (void)dup2(file, STDOUT_FILENO);
    (void)dup2(file, STDERR_FILENO);
    if (file > STDERR_FILENO) close(file);
    puts(NAME " " VERSION);
    fflush(stdout);
}

// The last lines of the log, without the first one, which is the version.
static void read_end(char *out, size_t room) {
    char lines[LINES][512];
    size_t count = 0;
    out[0] = '\0';
    FILE *file = fopen(log_path, "r");
    if (file == NULL) return;
    while (fgets(lines[count % LINES], sizeof lines[0], file) != NULL) count++;
    fclose(file);
    for (size_t i = count > LINES ? count - LINES : 1; i < count; i++) strlcat(out, lines[i % LINES], room);
}

static _Noreturn void tell(const char *what) {
    static char message[8192], end[4096];
    read_end(end, sizeof end);
    print(message, sizeof message, "%s\n\n%s\nThe whole log is %s", what, end, log_path);
    fprintf(stderr, "launcher: %s\n", what);
    if (getenv("TRAILBRAKE_QUIET") == NULL) {
        execl("/usr/bin/osascript", "osascript", "-e", "on run words", "-e",
              "display alert \"" NAME "\" message (item 1 of words) as critical", "-e", "end run", message, (char *)NULL);
    }
    _exit(1);
}

// Says on `ready` that it watches, waits for the end of the process `id`, and tells it if that was a failure.
static _Noreturn void watch(pid_t id, int ready) {
    (void)setsid();
    const int queue = kqueue();
    struct kevent event;
    EV_SET(&event, (uintptr_t)id, EVFILT_PROC, EV_ADD | EV_ONESHOT, NOTE_EXIT | NOTE_EXITSTATUS, 0, NULL);
    const bool watches = queue >= 0 && kevent(queue, &event, 1, NULL, 0, NULL) == 0;
    close(ready);
    if (!watches) _exit(1);
    int got;
    while ((got = kevent(queue, NULL, 0, &event, 1, NULL)) < 0 && errno == EINTR) {}
    if (got != 1) _exit(1);
    const int status = (int)event.data;
    char what[128];
    if (WIFSIGNALED(status)) {
        print(what, sizeof what, "The game crashed (signal %d).", WTERMSIG(status));
    } else if (WEXITSTATUS(status) != 0) {
        print(what, sizeof what, "The game stopped (code %d).", WEXITSTATUS(status));
    } else {
        _exit(0);
    }
    tell(what);
}

int main(int count, char **arguments) {
    if (!find_places()) {
        fputs("Trailbrake: can't find its own folder or yours\n", stderr);
        return 1;
    }
    open_log();
    if (chdir(resources) != 0) tell("The game's files are missing.");
    // MoltenVK otherwise lists all that it can do. This leaves its errors.
    (void)setenv("MVK_CONFIG_LOG_LEVEL", "1", 0);

    int ready[2];
    if (pipe(ready) == 0) {
        const pid_t id = getpid();
        const pid_t child = fork();
        if (child == 0) {
            close(ready[0]);
            watch(id, ready[1]);
        }
        close(ready[1]);
        char nothing;
        while (read(ready[0], &nothing, 1) < 0 && errno == EINTR) {}
        close(ready[0]);
    }

    // What the player gives comes last, and so counts.
    const char *own[] = {game, "--name", NAME " " VERSION, "--content", "content", "--shaders", "shaders",
                         "--data", data};
    const size_t owned = sizeof own / sizeof own[0];
    const char **all = calloc(owned + (size_t)count, sizeof *all);
    if (all == NULL) return 1;
    memcpy(all, own, sizeof own);
    for (int i = 1; i < count; i++) all[owned + (size_t)i - 1] = arguments[i];
    execv(game, (char *const *)all);
    fprintf(stderr, "can't start %s: %s\n", game, strerror(errno));
    return 1; // which the other process tells
}
