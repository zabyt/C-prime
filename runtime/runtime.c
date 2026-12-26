/* Small C runtime linked into every C-Prime program. It hides the platform
 * differences the standard library needs and reports runtime errors. */
#include <stdio.h>
#include <stdlib.h>

void cp_bounds_fail(unsigned long long index, unsigned long long length) {
    fflush(stdout);
    fprintf(stderr, "runtime error: index %lld out of bounds (length %llu)\n",
            (long long)index, length);
    exit(101);
}

void cp_div_fail(void) {
    fflush(stdout);
    fprintf(stderr, "runtime error: division by zero\n");
    exit(101);
}

#ifdef _WIN32
__declspec(dllimport) void __stdcall Sleep(unsigned long ms);
__declspec(dllimport) char *__stdcall GetCommandLineA(void);

int cp_is_windows(void) { return 1; }
void cp_sleep_ms(long long ms) { Sleep((unsigned long)ms); }
const char *cp_cmd_line(void) { return GetCommandLineA(); }
#else
#include <time.h>
#ifdef __APPLE__
#include <crt_externs.h>
#endif

int cp_is_windows(void) { return 0; }

void cp_sleep_ms(long long ms) {
    struct timespec t = { ms / 1000, (ms % 1000) * 1000000L };
    nanosleep(&t, NULL);
}

/* The arguments joined by spaces, like the Windows command line. */
const char *cp_cmd_line(void) {
    static char line[32768];
    size_t n = 0;
#ifdef __APPLE__
    int argc = *_NSGetArgc();
    char **argv = *_NSGetArgv();
    for (int i = 0; i < argc && n < sizeof line - 1; i++) {
        int w = snprintf(line + n, sizeof line - n, "%s%s", i ? " " : "", argv[i]);
        if (w < 0) break;
        n += (size_t)w;
    }
#else
    FILE *f = fopen("/proc/self/cmdline", "rb");
    if (f) {
        n = fread(line, 1, sizeof line - 1, f);
        fclose(f);
        if (n > 0) n--; /* trailing NUL */
        for (size_t i = 0; i < n; i++)
            if (line[i] == '\0') line[i] = ' ';
        line[n] = '\0';
    }
#endif
    return line;
}
#endif
