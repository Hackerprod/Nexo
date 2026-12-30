/* Lanza un programa, con lo que escribe en un archivo, y dice cuánto procesador ha gastado y cuánto ha llegado a ocupar. */
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
static const char *words[64];
static int count;
void medidor_palabra(const char *word) {
    if (count == 63) abort();
    size_t n = strlen(word) + 1;
    char *own = malloc(n);
    memcpy(own, word, n);
    words[count++] = own;
}
static int64_t micros, bytes;
int64_t medidor_micros(void) { return micros; }
int64_t medidor_bytes(void) { return bytes; }
#ifdef _WIN32
#include <windows.h>
#include <psapi.h>
#pragma comment(lib, "psapi")
/* Windows cuenta los segundos de un proceso de quince en quince milésimas. Los ciclos, de uno en uno: aquí se ve cuántos da en un segundo un hilo que
 * no para, y vale la vez que menos le han interrumpido. */
static double hertz(void) {
    double best = 0;
    LARGE_INTEGER unit, from, now;
    QueryPerformanceFrequency(&unit);
    for (int i = 0; i < 10; i++) {
        ULONG64 a, b;
        QueryPerformanceCounter(&from);
        QueryThreadCycleTime(GetCurrentThread(), &a);
        do QueryPerformanceCounter(&now); while ((now.QuadPart - from.QuadPart) * 50 < unit.QuadPart);
        QueryThreadCycleTime(GetCurrentThread(), &b);
        QueryPerformanceCounter(&now);
        double each = (double)(b - a) * (double)unit.QuadPart / (double)(now.QuadPart - from.QuadPart);
        if (each > best) best = each;
    }
    return best;
}
static wchar_t *wide(const char *s) {
    int n = MultiByteToWideChar(CP_UTF8, 0, s, -1, NULL, 0);
    wchar_t *w = malloc((size_t)n * sizeof *w);
    MultiByteToWideChar(CP_UTF8, 0, s, -1, w, n);
    return w;
}
bool medidor_una_cpu(void) { return SetProcessAffinityMask(GetCurrentProcess(), 4); }
/* Ninguna palabra lleva comillas: son rutas, opciones y números. */
int64_t medidor_lanzar(const char *out) {
    size_t n = 1;
    for (int i = 0; i < count; i++) n += strlen(words[i]) + 3;
    char *line = malloc(n), *p = line;
    for (int i = 0; i < count; i++) { *p++ = '"'; size_t k = strlen(words[i]); memcpy(p, words[i], k); p += k; *p++ = '"'; *p++ = ' '; }
    *p = 0;
    SECURITY_ATTRIBUTES pass = { sizeof pass, NULL, TRUE };
    HANDLE to = CreateFileW(wide(out), GENERIC_WRITE, FILE_SHARE_READ, &pass, CREATE_ALWAYS, 0, NULL);
    if (to == INVALID_HANDLE_VALUE) return -1;
    STARTUPINFOW si = { .cb = sizeof si, .dwFlags = STARTF_USESTDHANDLES, .hStdInput = GetStdHandle(STD_INPUT_HANDLE), .hStdOutput = to, .hStdError = GetStdHandle(STD_ERROR_HANDLE) };
    PROCESS_INFORMATION pi;
    if (!CreateProcessW(NULL, wide(line), NULL, NULL, TRUE, 0, NULL, NULL, &si, &pi)) return -1;
    CloseHandle(to);
    WaitForSingleObject(pi.hProcess, INFINITE);
    DWORD code = 1;
    ULONG64 cycles = 0;
    PROCESS_MEMORY_COUNTERS m = { .cb = sizeof m };
    if (!GetExitCodeProcess(pi.hProcess, &code) || !QueryProcessCycleTime(pi.hProcess, &cycles) || !GetProcessMemoryInfo(pi.hProcess, &m, sizeof m)) return -1;
    micros = (int64_t)((double)cycles / hertz() * 1e6);
    bytes = (int64_t)m.PeakWorkingSetSize;
    return (int64_t)code;
}
#else
#ifdef __linux__
#define _GNU_SOURCE
#include <sched.h>
#endif
#include <fcntl.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <unistd.h>
bool medidor_una_cpu(void) {
#ifdef __linux__
    unsigned long mask[16] = { 4 };
    int sched_setaffinity(pid_t, size_t, const cpu_set_t *);
    return sched_setaffinity(0, sizeof mask, (const cpu_set_t *)mask) == 0;
#else
    return false;
#endif
}
int64_t medidor_lanzar(const char *out) {
    pid_t id = fork();
    if (id < 0) return -1;
    if (id == 0) {
        int to = open(out, O_WRONLY | O_CREAT | O_TRUNC, 0644);
        if (to < 0 || dup2(to, 1) < 0) _exit(127);
        close(to);
        execv(words[0], (char *const *)words);
        _exit(127);
    }
    int status;
    struct rusage used;
    if (wait4(id, &status, 0, &used) != id) return -1;
    micros = ((int64_t)used.ru_utime.tv_sec + used.ru_stime.tv_sec) * 1000000 + used.ru_utime.tv_usec + used.ru_stime.tv_usec;
#ifdef __APPLE__
    bytes = used.ru_maxrss;
#else
    bytes = (int64_t)used.ru_maxrss * 1024;
#endif
    return WIFEXITED(status) ? WEXITSTATUS(status) : -1;
}
#endif
