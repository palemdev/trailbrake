// Trailbrake.exe, which is what a player starts. It does on Windows what the `start` script of tools/install-test does
// on Linux: it runs the game, which is a program for the command line, with the right files, writes what it says to a
// log, and shows a message if it fails.
//
// The game is a process of its own, so that any end of it can be told: also a crash, or a missing DLL, with which it
// would never get to run. What the player gives as arguments goes on to the game.
//
// VERSION comes from tools/windows/build.
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <knownfolders.h>
#include <psapi.h>
#include <shlobj.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#include <wchar.h>

#define WIDEN_(text) L##text
#define WIDEN(text) WIDEN_(text)
#define NAME L"Trailbrake " WIDEN(VERSION)
#define ROOM 32768          // the longest path or command line that Windows takes, with its end
#define DAMAGED_IMAGE 0xC000007Bul // STATUS_INVALID_IMAGE_FORMAT, which windows.h doesn't have
#define LOG_ROOM (16 * 1024) // how much of the log's end is looked at
#define LINES 4             // how many lines of it are shown

static wchar_t place[ROOM], game[ROOM], folder[ROOM], data[ROOM], log_path[ROOM], command[ROOM], message[ROOM];
static char log_end[LOG_ROOM + 1];
static wchar_t log_text[LOG_ROOM + 1];
static HANDLE log_file = INVALID_HANDLE_VALUE; // without a log the game runs all the same

static bool print(wchar_t *out, const wchar_t *format, ...) {
    va_list arguments;
    va_start(arguments, format);
    int length = _vsnwprintf_s(out, ROOM, _TRUNCATE, format, arguments);
    va_end(arguments);
    return length >= 0;
}

static void write_line(HANDLE file, const wchar_t *text) {
    static char line[4 * ROOM];
    int length = WideCharToMultiByte(CP_UTF8, 0, text, -1, line, sizeof line - 1, NULL, NULL);
    if (length <= 0) return;
    line[length - 1] = '\n';
    DWORD written;
    WriteFile(file, line, (DWORD)length, &written, NULL);
}

static int show_error(const wchar_t *text, const wchar_t *for_log) {
    if (log_file != INVALID_HANDLE_VALUE) write_line(log_file, for_log);
    MessageBoxW(NULL, text, NAME, MB_OK | MB_ICONERROR | MB_SETFOREGROUND);
    return 1;
}

static int refuse(const wchar_t *text) {
    return show_error(text, text);
}

// What a report has to say about the PC.
static void describe(HANDLE file) {
    wchar_t text[256];
    write_line(file, NAME);
    // GetVersionEx gives the version that a program was made for, and this one the real one.
    typedef LONG(WINAPI * RtlGetVersion)(OSVERSIONINFOW *);
    HMODULE ntdll = GetModuleHandleW(L"ntdll.dll");
    RtlGetVersion get_version = ntdll ? (RtlGetVersion)(void *)GetProcAddress(ntdll, "RtlGetVersion") : NULL;
    OSVERSIONINFOW version = {.dwOSVersionInfoSize = sizeof version};
    if (get_version && get_version(&version) == 0) {
        _snwprintf_s(text, 256, _TRUNCATE, L"Windows %lu.%lu.%lu", version.dwMajorVersion, version.dwMinorVersion,
                     version.dwBuildNumber);
        write_line(file, text);
    }
    DISPLAY_DEVICEW device = {.cb = sizeof device};
    for (DWORD i = 0; EnumDisplayDevicesW(NULL, i, &device, 0); i++) {
        if (device.StateFlags & DISPLAY_DEVICE_ATTACHED_TO_DESKTOP) {
            _snwprintf_s(text, 256, _TRUNCATE, L"%ls on %ls", device.DeviceName, device.DeviceString);
            write_line(file, text);
        }
        device.cb = sizeof device;
    }
}

static LONGLONG size_of(HANDLE file) {
    LARGE_INTEGER size;
    return GetFileSizeEx(file, &size) ? size.QuadPart : 0;
}

// The last lines that the game wrote, in `log_text`. Its part of the log starts at `begin`. The list of functions after
// a panic isn't for players.
static const wchar_t *last_lines(HANDLE file, LONGLONG begin) {
    LARGE_INTEGER from;
    DWORD length = 0;
    LONGLONG size = size_of(file);
    from.QuadPart = size - begin > LOG_ROOM ? size - LOG_ROOM : begin;
    if (!SetFilePointerEx(file, from, NULL, FILE_BEGIN) || !ReadFile(file, log_end, LOG_ROOM, &length, NULL)) return L"";
    log_end[length] = '\0';
    char *trace = strstr(log_end, "stack backtrace:");
    if (trace) *trace = '\0';
    size_t end = strlen(log_end);
    while (end > 0 && strchr("\r\n ", log_end[end - 1])) log_end[--end] = '\0';
    size_t start = end;
    for (int lines = 0; start > 0; start--) {
        if (log_end[start - 1] == '\n' && ++lines == LINES) break;
    }
    int wide = MultiByteToWideChar(CP_UTF8, 0, log_end + start, -1, log_text, LOG_ROOM);
    return wide > 0 ? log_text : L"";
}

static bool find_folders(void) {
    DWORD length = GetModuleFileNameW(NULL, place, ROOM);
    wchar_t *slash = wcsrchr(place, L'\\');
    if (length == 0 || length >= ROOM || !slash) return false;
    *slash = L'\0';
    PWSTR local = NULL;
    bool found = SHGetKnownFolderPath(&FOLDERID_LocalAppData, 0, NULL, &local) == S_OK
        && print(data, L"%ls\\Trailbrake", local) && print(log_path, L"%ls\\log.txt", data);
    CoTaskMemFree(local);
    return found && print(folder, L"%ls\\program", place) && print(game, L"%ls\\game.exe", folder);
}

int WINAPI wWinMain(HINSTANCE instance, HINSTANCE before, PWSTR arguments, int show) {
    (void)instance, (void)before, (void)show;
    // The game inherits this. Windows' own messages about a crash or a missing DLL would come before ours.
    SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX | SEM_NOOPENFILEERRORBOX);
    if (!find_folders()) return refuse(L"Trailbrake can't find its own folders.");
    // The log of the time before stays, since many people start a game again before they report that it crashed. A second
    // game at the same time can't open the log, and goes without.
    CreateDirectoryW(data, NULL);
    if (print(message, L"%ls\\log-before.txt", data)) MoveFileExW(log_path, message, MOVEFILE_REPLACE_EXISTING);
    SECURITY_ATTRIBUTES inherited = {sizeof inherited, NULL, TRUE};
    log_file = CreateFileW(log_path, GENERIC_READ | FILE_APPEND_DATA, FILE_SHARE_READ, &inherited, CREATE_ALWAYS,
                           FILE_ATTRIBUTE_NORMAL, NULL);
    if (log_file != INVALID_HANDLE_VALUE) describe(log_file);

    if (GetFileAttributesW(game) == INVALID_FILE_ATTRIBUTES) {
        return refuse(L"The game's files are missing. If you started Trailbrake from inside the zip file, unpack all of "
                      L"it into a folder first, and start it there.");
    }
    HMODULE vulkan = LoadLibraryExW(L"vulkan-1.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
    if (!vulkan) {
        return refuse(L"Trailbrake needs Vulkan 1.3, and this PC has no Vulkan.\n\nIt comes with the driver of the "
                      L"graphics card. Install the newest one from the maker of yours, such as nvidia.com, amd.com or "
                      L"intel.com, and start Trailbrake again.");
    }
    FreeLibrary(vulkan);

    if (!print(command, L"\"%ls\" --name \"%ls\" --content content --shaders shaders --recordings \"%ls\\recordings\" %ls",
               game, NAME, data, arguments)) {
        return refuse(L"The arguments are too long.");
    }
    LONGLONG begin = log_file != INVALID_HANDLE_VALUE ? size_of(log_file) : 0;
    SetEnvironmentVariableW(L"RUST_BACKTRACE", L"1");
    // If this process is ended, by the itch app for example, the game ends with it.
    HANDLE job = CreateJobObjectW(NULL, NULL);
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION limits = {0};
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    if (job) SetInformationJobObject(job, JobObjectExtendedLimitInformation, &limits, sizeof limits);

    STARTUPINFOW start = {.cb = sizeof start, .dwFlags = STARTF_USESTDHANDLES};
    if (log_file != INVALID_HANDLE_VALUE) start.hStdOutput = start.hStdError = log_file;
    PROCESS_INFORMATION process;
    // The folder makes the paths above short and plain, whatever the user's name is.
    if (!CreateProcessW(game, command, NULL, NULL, TRUE, CREATE_NO_WINDOW | CREATE_SUSPENDED, NULL, folder, &start,
                        &process)) {
        print(message, L"Windows didn't start the game (error %lu). An antivirus program may have stopped it.",
              GetLastError());
        return refuse(message);
    }
    if (job) AssignProcessToJobObject(job, process.hProcess);
    // Windows lets only the program that was just started come to the front, which is this one.
    AllowSetForegroundWindow(process.dwProcessId);
    ResumeThread(process.hThread);

    DWORD code = 1;
    WaitForSingleObject(process.hProcess, INFINITE);
    GetExitCodeProcess(process.hProcess, &code);
    // Read before our own line below, since only the game's words are for the message.
    const wchar_t *said = log_file != INVALID_HANDLE_VALUE ? last_lines(log_file, begin) : L"";
    PROCESS_MEMORY_COUNTERS memory;
    if (log_file != INVALID_HANDLE_VALUE && GetProcessMemoryInfo(process.hProcess, &memory, sizeof memory)) {
        print(command, L"memory, says Windows: %llu MB at most", (unsigned long long)memory.PeakWorkingSetSize >> 20);
        write_line(log_file, command);
    }
    if (code == 0) return 0;

    const wchar_t *advice = L"";
    if (code == STATUS_DLL_NOT_FOUND || code == DAMAGED_IMAGE || code == STATUS_ENTRYPOINT_NOT_FOUND) {
        said = L"Files of the game are missing or damaged. Unpack or install it again. An antivirus program may also have "
               L"removed one.";
    } else if (wcsstr(said, L"Vulkan") || wcsstr(said, L"Graphics")) {
        advice = L"\n\nThe newest driver for your graphics card may help. Trailbrake needs Vulkan 1.3.";
    } else if (!*said) {
        said = L"It crashed without a word.";
    }
    print(message, L"Trailbrake stopped (code %lX).\n\n%ls%ls\n\nIf you report this, please send this file along:\n%ls",
          code, said, advice, log_path);
    // The log has the game's own words already.
    print(command, L"the game ended with code %lX", code);
    show_error(message, command);
    return (int)code;
}
