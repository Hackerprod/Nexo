/* Funciones externas de std/ (*.n) para el ejecutable nativo. src/rt.rs tiene las
 * mismas en Rust y las dos deben dar el mismo resultado. Una externa que puede
 * fallar devuelve un código (0 = bien) y deja el valor en un puntero.
 * Solo usa C11, libc y, en Windows, kernel32 y shell32. */
#ifndef NX_STD_H
#define NX_STD_H

#ifdef _WIN32
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>
#include <shellapi.h>
#include <fcntl.h>
#include <io.h>
#ifdef _MSC_VER
#pragma comment(lib, "shell32")
#endif
#else
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#endif
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "nx_core.h"

enum {
    NX_END = 1,
    NX_CONSOLE_READ = -9001,
    NX_CONSOLE_WRITE = -9002,
    NX_PARSE_SYNTAX = -9101,
    NX_PARSE_RANGE = -9102,
    NX_NOT_UTF8 = -9120,
    NX_NOT_FOUND = -9201,
    NX_DENIED = -9202,
    NX_EXISTS = -9203,
    NX_IS_DIR = -9204,
    NX_NOT_DIR = -9205,
    NX_BAD_PATH = -9206,
    NX_DISK_FULL = -9207,
    NX_NOT_EMPTY = -9208,
    NX_IN_USE = -9209,
    NX_CLOSED = -9210,
    NX_OTHER_FILE = -9299
};

/* ---- Búfer que crece ---- */

typedef struct { char *p; int64_t n, c; } NxBuf;

static inline void nx_buf_room(NxBuf *b, int64_t extra) {
    if (extra > INT64_MAX / 4 - b->n) nx_fault_memory();
    if (b->n + extra <= b->c) return;
    int64_t c = b->c ? b->c * 2 : 64;
    while (c < b->n + extra) c *= 2;
    b->p = (char *)realloc(b->p, (size_t)c);
    if (!b->p) nx_fault_memory();
    b->c = c;
}
static inline void nx_buf_add(NxBuf *b, const char *p, int64_t n) {
    if (n <= 0) return;
    nx_buf_room(b, n);
    memcpy(b->p + b->n, p, (size_t)n);
    b->n += n;
}
static inline void nx_buf_scalar(NxBuf *b, uint32_t c) {
    char s[4];
    int n;
    if (c < 0x80) { s[0] = (char)c; n = 1; }
    else if (c < 0x800) { s[0] = (char)(0xC0 | c >> 6); s[1] = (char)(0x80 | (c & 63)); n = 2; }
    else if (c < 0x10000) {
        s[0] = (char)(0xE0 | c >> 12); s[1] = (char)(0x80 | (c >> 6 & 63)); s[2] = (char)(0x80 | (c & 63)); n = 3;
    } else {
        s[0] = (char)(0xF0 | c >> 18); s[1] = (char)(0x80 | (c >> 12 & 63));
        s[2] = (char)(0x80 | (c >> 6 & 63)); s[3] = (char)(0x80 | (c & 63)); n = 4;
    }
    nx_buf_add(b, s, n);
}
static inline NxStr nx_buf_take(NxBuf *b) {
    NxStr s = nx_str_from(b->p ? b->p : "", b->n);
    free(b->p);
    memset(b, 0, sizeof *b);
    return s;
}
/* Cambia el valor de un parámetro `edit`. */
static inline void nx_put_str(NxStr *out, NxStr value) {
    nx_str_drop(out);
    *out = value;
}

/* ---- UTF-8 ---- */

/* Un escalar de texto ya válido; avanza *at. */
static inline uint32_t nx_scalar(const char *text, int64_t *at) {
    const unsigned char *p = (const unsigned char *)text + *at;
    if (p[0] < 0x80) { *at += 1; return p[0]; }
    if (p[0] < 0xE0) { *at += 2; return (uint32_t)(p[0] & 31) << 6 | (p[1] & 63u); }
    if (p[0] < 0xF0) { *at += 3; return (uint32_t)(p[0] & 15) << 12 | (uint32_t)(p[1] & 63) << 6 | (p[2] & 63u); }
    *at += 4;
    return (uint32_t)(p[0] & 7) << 18 | (uint32_t)(p[1] & 63) << 12 | (uint32_t)(p[2] & 63) << 6 | (p[3] & 63u);
}
/* Bytes del carácter que empieza en p, o 0 si no es UTF-8 válido. */
static inline int nx_utf8_step(const unsigned char *p, int64_t left) {
    unsigned char a = p[0], lo = 0x80, hi = 0xBF;
    int n;
    if (a < 0x80) return 1;
    if (a < 0xC2 || a > 0xF4) return 0;
    if (a < 0xE0) n = 2;
    else if (a < 0xF0) { n = 3; if (a == 0xE0) lo = 0xA0; if (a == 0xED) hi = 0x9F; }
    else { n = 4; if (a == 0xF0) lo = 0x90; if (a == 0xF4) hi = 0x8F; }
    if (left < n || p[1] < lo || p[1] > hi) return 0;
    for (int i = 2; i < n; i++) if ((p[i] & 0xC0) != 0x80) return 0;
    return n;
}
static inline bool nx_utf8_valid(const char *p, int64_t n) {
    int64_t at = 0;
    while (at < n) {
        int step = nx_utf8_step((const unsigned char *)p + at, n - at);
        if (!step) return false;
        at += step;
    }
    return true;
}
static inline bool nx_space(uint32_t c) {
    return (c >= 9 && c <= 13) || c == 32 || c == 0x85 || c == 0xA0 || c == 0x1680 || (c >= 0x2000 && c <= 0x200A)
        || c == 0x2028 || c == 0x2029 || c == 0x202F || c == 0x205F || c == 0x3000;
}
static inline uint32_t nx_upper(uint32_t c) {
    if ((c >= 0x61 && c <= 0x7A) || (c >= 0xE0 && c <= 0xFE && c != 0xF7) || (c >= 0x430 && c <= 0x44F)) return c - 32;
    if (c < 0xFF) return c;
    if (c == 0xFF) return 0x178;
    if ((c >= 0x100 && c <= 0x12F) || (c >= 0x132 && c <= 0x137) || (c >= 0x14A && c <= 0x177)) return c & ~1u;
    if ((c >= 0x139 && c <= 0x148) || (c >= 0x179 && c <= 0x17E)) return c % 2 ? c : c - 1;
    if (c == 0x3AC) return 0x386;
    if (c >= 0x3AD && c <= 0x3AF) return c - 37;
    if (c == 0x3C2) return 0x3A3;
    if (c >= 0x3B1 && c <= 0x3CB) return c - 32;
    if (c == 0x3CC) return 0x38C;
    if (c == 0x3CD || c == 0x3CE) return c - 63;
    if (c >= 0x450 && c <= 0x45F) return c - 80;
    return c;
}
static inline uint32_t nx_lower(uint32_t c) {
    if ((c >= 0x41 && c <= 0x5A) || (c >= 0xC0 && c <= 0xDE && c != 0xD7) || (c >= 0x410 && c <= 0x42F)) return c + 32;
    if (c < 0x100) return c;
    if (c == 0x178) return 0xFF;
    if ((c >= 0x100 && c <= 0x12F) || (c >= 0x132 && c <= 0x137) || (c >= 0x14A && c <= 0x177)) return c | 1u;
    if ((c >= 0x139 && c <= 0x148) || (c >= 0x179 && c <= 0x17E)) return c % 2 ? c + 1 : c;
    if (c == 0x386) return 0x3AC;
    if (c >= 0x388 && c <= 0x38A) return c + 37;
    if ((c >= 0x391 && c <= 0x3A1) || (c >= 0x3A3 && c <= 0x3AB)) return c + 32;
    if (c == 0x38C) return 0x3CC;
    if (c == 0x38E || c == 0x38F) return c + 63;
    if (c >= 0x400 && c <= 0x40F) return c + 80;
    return c;
}

/* ---- Texto ---- */

static inline int64_t nx_find_bytes(const char *p, int64_t n, const char *q, int64_t m, int64_t from) {
    if (m == 0) return from;
    while (n - from >= m) {
        const char *hit = (const char *)memchr(p + from, q[0], (size_t)(n - from - m + 1));
        if (!hit) return -1;
        from = hit - p;
        if (memcmp(hit, q, (size_t)m) == 0) return from;
        from++;
    }
    return -1;
}
static inline bool nx_boundary(const NxStr *s, int64_t at) {
    int64_t n = nx_str_len(s);
    return at == 0 || at == n || (at > 0 && at < n && (nx_str_ptr(s)[at] & 0xC0) != 0x80);
}
static inline int64_t nx_text_byte_len(const NxStr *s) { return nx_str_len(s); }
static inline int64_t nx_text_byte_at(const NxStr *s, int64_t at) {
    return at < 0 || at >= nx_str_len(s) ? -1 : (unsigned char)nx_str_ptr(s)[at];
}
static inline int64_t nx_text_scalar_len(const NxStr *s) {
    int64_t count = 0;
    for (int64_t i = 0; i < nx_str_len(s); i++) count += (nx_str_ptr(s)[i] & 0xC0) != 0x80;
    return count;
}
static inline bool nx_text_is_boundary(const NxStr *s, int64_t at) { return nx_boundary(s, at); }
static inline NxStr nx_text_slice(const NxStr *s, int64_t start, int64_t end) {
    if (start < 0 || end < start || !nx_boundary(s, start) || !nx_boundary(s, end)) return nx_str_from("", 0);
    return nx_str_from(nx_str_ptr(s) + start, end - start);
}
static inline int64_t nx_text_find(const NxStr *s, const NxStr *part, int64_t from) {
    if (from < 0 || !nx_boundary(s, from)) return -1;
    return nx_find_bytes(nx_str_ptr(s), nx_str_len(s), nx_str_ptr(part), nx_str_len(part), from);
}
static inline int64_t nx_text_find_last(const NxStr *s, const NxStr *part) {
    int64_t m = nx_str_len(part);
    for (int64_t at = nx_str_len(s) - m; at >= 0; at--)
        if (memcmp(nx_str_ptr(s) + at, nx_str_ptr(part), (size_t)m) == 0) return at;
    return -1;
}
static inline bool nx_text_starts_with(const NxStr *s, const NxStr *part) {
    int64_t m = nx_str_len(part);
    return nx_str_len(s) >= m && memcmp(nx_str_ptr(s), nx_str_ptr(part), (size_t)m) == 0;
}
static inline bool nx_text_ends_with(const NxStr *s, const NxStr *part) {
    int64_t n = nx_str_len(s), m = nx_str_len(part);
    return n >= m && memcmp(nx_str_ptr(s) + n - m, nx_str_ptr(part), (size_t)m) == 0;
}
static inline void nx_text_append(NxStr *s, const NxStr *other) { nx_str_append(s, nx_str_ptr(other), nx_str_len(other)); }
static inline NxStr nx_text_trim_start(const NxStr *s) {
    const char *p = nx_str_ptr(s);
    int64_t n = nx_str_len(s), at = 0;
    while (at < n) {
        int64_t next = at;
        if (!nx_space(nx_scalar(p, &next))) break;
        at = next;
    }
    return nx_str_from(p + at, n - at);
}
static inline NxStr nx_text_trim_end(const NxStr *s) {
    const char *p = nx_str_ptr(s);
    int64_t n = nx_str_len(s);
    while (n > 0) {
        int64_t at = n - 1, next;
        while ((p[at] & 0xC0) == 0x80) at--;
        next = at;
        if (!nx_space(nx_scalar(p, &next))) break;
        n = at;
    }
    return nx_str_from(p, n);
}
static inline NxStrArray nx_text_words(const NxStr *s) {
    NxStrArray out = {0};
    const char *p = nx_str_ptr(s);
    int64_t n = nx_str_len(s), at = 0, start = -1;
    while (at < n) {
        int64_t here = at;
        if (nx_space(nx_scalar(p, &at))) {
            if (start >= 0) nx_strs_push(&out, nx_str_from(p + start, here - start));
            start = -1;
        } else if (start < 0) start = here;
    }
    if (start >= 0) nx_strs_push(&out, nx_str_from(p + start, n - start));
    return out;
}
static inline NxStrArray nx_text_lines(const NxStr *s) {
    NxStrArray out = {0};
    const char *p = nx_str_ptr(s);
    int64_t n = nx_str_len(s), start = 0;
    while (start < n) {
        const char *hit = (const char *)memchr(p + start, '\n', (size_t)(n - start));
        int64_t end = hit ? hit - p : n, cut = end;
        if (cut > start && p[cut - 1] == '\r') cut--;
        nx_strs_push(&out, nx_str_from(p + start, cut - start));
        start = end + 1;
    }
    return out;
}
static inline NxStrArray nx_text_split(const NxStr *s, const NxStr *separator) {
    NxStrArray out = {0};
    const char *p = nx_str_ptr(s);
    int64_t n = nx_str_len(s), m = nx_str_len(separator), start = 0, hit;
    while (m && (hit = nx_find_bytes(p, n, nx_str_ptr(separator), m, start)) >= 0) {
        nx_strs_push(&out, nx_str_from(p + start, hit - start));
        start = hit + m;
    }
    nx_strs_push(&out, nx_str_from(p + start, n - start));
    return out;
}
static inline NxStr nx_text_join(const NxStrArray *parts, const NxStr *separator) {
    NxBuf b = {0};
    for (int64_t i = 0; i < parts->n; i++) {
        if (i) nx_buf_add(&b, nx_str_ptr(separator), nx_str_len(separator));
        nx_buf_add(&b, nx_str_ptr(&parts->p[i]), nx_str_len(&parts->p[i]));
    }
    return nx_buf_take(&b);
}
static inline NxStr nx_text_replace(const NxStr *s, const NxStr *from, const NxStr *to) {
    NxBuf b = {0};
    const char *p = nx_str_ptr(s);
    int64_t n = nx_str_len(s), m = nx_str_len(from), start = 0, hit;
    while (m && (hit = nx_find_bytes(p, n, nx_str_ptr(from), m, start)) >= 0) {
        nx_buf_add(&b, p + start, hit - start);
        nx_buf_add(&b, nx_str_ptr(to), nx_str_len(to));
        start = hit + m;
    }
    nx_buf_add(&b, p + start, n - start);
    return nx_buf_take(&b);
}
static inline NxStr nx_text_repeat(const NxStr *s, int64_t count) {
    NxBuf b = {0};
    int64_t n = nx_str_len(s);
    if (count <= 0 || n == 0) return nx_str_from("", 0);
    if (count > INT64_MAX / 4 / n) nx_fault_memory();
    nx_buf_room(&b, n * count);
    while (count-- > 0) nx_buf_add(&b, nx_str_ptr(s), n);
    return nx_buf_take(&b);
}
static inline NxStr nx_text_map(const NxStr *s, uint32_t (*change)(uint32_t)) {
    NxBuf b = {0};
    for (int64_t at = 0; at < nx_str_len(s);) nx_buf_scalar(&b, change(nx_scalar(nx_str_ptr(s), &at)));
    return nx_buf_take(&b);
}
static inline NxStr nx_text_upper(const NxStr *s) { return nx_text_map(s, nx_upper); }
static inline NxStr nx_text_lower(const NxStr *s) { return nx_text_map(s, nx_lower); }
static inline NxI64Array nx_text_scalars(const NxStr *s) {
    NxI64Array out = {0};
    for (int64_t at = 0; at < nx_str_len(s);) nx_i64s_push(&out, (int64_t)nx_scalar(nx_str_ptr(s), &at));
    return out;
}
static inline int64_t nx_text_from_scalars(const NxI64Array *codes, NxStr *out) {
    NxBuf b = {0};
    for (int64_t i = 0; i < codes->n; i++) {
        int64_t c = codes->p[i];
        if (c < 0 || c > 0x10FFFF || (c >= 0xD800 && c <= 0xDFFF)) { free(b.p); return NX_NOT_UTF8; }
        nx_buf_scalar(&b, (uint32_t)c);
    }
    nx_put_str(out, nx_buf_take(&b));
    return 0;
}

/* ---- Números ---- */

static inline int64_t nx_parse_i64(const NxStr *s, int64_t *out) {
    const char *p = nx_str_ptr(s);
    int64_t n = nx_str_len(s), at = n > 0 && p[0] == '-';
    bool negative = at, fits = true;
    uint64_t value = 0, limit = (uint64_t)INT64_MAX + negative;
    if (at == n) return NX_PARSE_SYNTAX;
    for (; at < n; at++) {
        if (p[at] < '0' || p[at] > '9') return NX_PARSE_SYNTAX;
        unsigned digit = (unsigned)(p[at] - '0');
        if (value > (limit - digit) / 10) fits = false;
        else value = value * 10 + digit;
    }
    if (!fits) return NX_PARSE_RANGE;
    *out = negative ? (int64_t)(0 - value) : (int64_t)value;
    return 0;
}
static inline bool nx_digits(const char *p, int64_t n, int64_t *at) {
    int64_t start = *at;
    while (*at < n && p[*at] >= '0' && p[*at] <= '9') ++*at;
    return *at > start;
}
static inline int64_t nx_parse_f64(const NxStr *s, double *out) {
    const char *p = nx_str_ptr(s);
    int64_t n = nx_str_len(s), at = n > 0 && p[0] == '-';
    bool good = nx_digits(p, n, &at);
    if (good && at < n && p[at] == '.') { at++; good = nx_digits(p, n, &at); }
    if (good && at < n && (p[at] == 'e' || p[at] == 'E')) {
        at++;
        if (at < n && (p[at] == '+' || p[at] == '-')) at++;
        good = nx_digits(p, n, &at);
    }
    if (!good || at != n) return NX_PARSE_SYNTAX;
    NxBuf b = {0};
    nx_buf_add(&b, p, n);
    nx_buf_add(&b, "", 1);
    double value = strtod(b.p, NULL);
    free(b.p);
    if (!isfinite(value)) return NX_PARSE_RANGE;
    *out = value;
    return 0;
}
static inline NxStr nx_text_fixed(double value, int64_t decimals) {
    char buffer[400];
    if (isnan(value)) return nx_str_from("NaN", 3);
    int n = snprintf(buffer, sizeof buffer, "%.*f", (int)(decimals < 0 ? 0 : decimals > 17 ? 17 : decimals), value);
    return nx_str_from(buffer, n);
}
static inline double nx_math_floor(double x) { return floor(x); }
static inline double nx_math_ceil(double x) { return ceil(x); }
static inline double nx_math_round(double x) { return round(x); }
static inline double nx_math_sqrt(double x) { return sqrt(x); }
static inline double nx_math_pow(double x, double y) { return pow(x, y); }
static inline double nx_math_exp(double x) { return exp(x); }
static inline double nx_math_ln(double x) { return log(x); }
static inline double nx_math_sin(double x) { return sin(x); }
static inline double nx_math_cos(double x) { return cos(x); }
static inline double nx_math_atan2(double y, double x) { return atan2(y, x); }

/* ---- Sistema: lo único que cambia entre Windows y el resto ---- */

#ifdef _WIN32
typedef HANDLE NxHandle;
#define NX_NO_HANDLE INVALID_HANDLE_VALUE
typedef wchar_t NxPathChar;

static inline int64_t nx_os_error(void) {
    switch (GetLastError()) {
    case 2: case 3: case 53: case 67: return NX_NOT_FOUND;
    case 5: case 19: return NX_DENIED;
    case 32: case 33: return NX_IN_USE;
    case 39: case 112: return NX_DISK_FULL;
    case 80: case 183: return NX_EXISTS;
    case 123: case 161: case 206: return NX_BAD_PATH;
    case 145: return NX_NOT_EMPTY;
    case 267: return NX_NOT_DIR;
    default: return NX_OTHER_FILE;
    }
}
static inline wchar_t *nx_wide(const char *p, int64_t n, int extra) {
    if (n > INT32_MAX / 2) nx_fault_memory();
    int w = n ? MultiByteToWideChar(CP_UTF8, 0, p, (int)n, NULL, 0) : 0;
    wchar_t *out = (wchar_t *)malloc(((size_t)w + (size_t)extra + 1) * sizeof *out);
    if (!out) nx_fault_memory();
    if (n) MultiByteToWideChar(CP_UTF8, 0, p, (int)n, out, w);
    out[w] = 0;
    return out;
}
/* Una ruta larga necesita la forma \\?\ con la ruta completa. */
static inline wchar_t *nx_os_path(const char *p, int64_t n) {
    wchar_t *path = nx_wide(p, n, 2);
    if (wcslen(path) < 240 || wcsncmp(path, L"\\\\?\\", 4) == 0) return path;
    DWORD need = GetFullPathNameW(path, 0, NULL, NULL);
    if (!need) return path;
    wchar_t *full = (wchar_t *)malloc(((size_t)need + 12) * sizeof *full);
    if (!full) nx_fault_memory();
    GetFullPathNameW(path, need, full + 8, NULL);
    free(path);
    if (full[8] == L'\\' && full[9] == L'\\') {
        memmove(full + 8, full + 10, (wcslen(full + 10) + 1) * sizeof *full);
        memcpy(full, L"\\\\?\\UNC\\", 8 * sizeof *full);
    } else {
        memmove(full + 4, full + 8, (wcslen(full + 8) + 1) * sizeof *full);
        memcpy(full, L"\\\\?\\", 4 * sizeof *full);
    }
    return full;
}
static inline NxHandle nx_os_open(const wchar_t *path, int64_t mode) {
    DWORD access = mode == 0 ? GENERIC_READ : mode == 1 ? GENERIC_WRITE : FILE_APPEND_DATA | SYNCHRONIZE;
    DWORD create = mode == 0 ? OPEN_EXISTING : mode == 1 ? CREATE_ALWAYS : OPEN_ALWAYS;
    return CreateFileW(path, access, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, create,
        FILE_ATTRIBUTE_NORMAL, NULL);
}
static inline int64_t nx_os_read(NxHandle h, char *p, int64_t n) {
    DWORD mode, got = 0;
    if (GetConsoleMode(h, &mode)) {
        wchar_t wide[4097];
        DWORD want = (DWORD)(n / 3 < 4096 ? n / 3 : 4096);
        if (!ReadConsoleW(h, wide, want, &got, NULL)) return -1;
        if (got == 0 || wide[0] == 0x1A) return 0;
        if (wide[got - 1] >= 0xD800 && wide[got - 1] < 0xDC00) {
            DWORD one = 0;
            if (ReadConsoleW(h, wide + got, 1, &one, NULL)) got += one;
        }
        return WideCharToMultiByte(CP_UTF8, 0, wide, (int)got, p, (int)n, NULL, NULL);
    }
    if (!ReadFile(h, p, (DWORD)(n < (1 << 30) ? n : (1 << 30)), &got, NULL))
        return GetLastError() == ERROR_BROKEN_PIPE ? 0 : -1;
    return got;
}
static inline bool nx_os_write(NxHandle h, const char *p, int64_t n) {
    while (n > 0) {
        DWORD put = 0;
        if (!WriteFile(h, p, (DWORD)(n < (1 << 30) ? n : (1 << 30)), &put, NULL) || !put) return false;
        p += put;
        n -= put;
    }
    return true;
}
static inline void nx_os_close(NxHandle h) { CloseHandle(h); }
static inline NxHandle nx_os_stdin(void) { return GetStdHandle(STD_INPUT_HANDLE); }
/* 0 no existe, 1 archivo, 2 carpeta */
static inline int nx_os_kind(const wchar_t *path, int64_t *size) {
    WIN32_FILE_ATTRIBUTE_DATA data;
    if (!GetFileAttributesExW(path, GetFileExInfoStandard, &data)) return 0;
    if (size) *size = (int64_t)((uint64_t)data.nFileSizeHigh << 32 | data.nFileSizeLow);
    return data.dwFileAttributes & FILE_ATTRIBUTE_DIRECTORY ? 2 : 1;
}
static inline bool nx_os_make_dir(const wchar_t *path) { return CreateDirectoryW(path, NULL); }
static inline bool nx_os_remove_dir(const wchar_t *path) { return RemoveDirectoryW(path); }
static inline bool nx_os_remove(const wchar_t *path) {
    if (DeleteFileW(path)) return true;
    DWORD failed = GetLastError(), old = GetFileAttributesW(path);
    if (failed == ERROR_ACCESS_DENIED && old != INVALID_FILE_ATTRIBUTES && (old & FILE_ATTRIBUTE_READONLY)) {
        SetFileAttributesW(path, old & ~(DWORD)FILE_ATTRIBUTE_READONLY);
        if (DeleteFileW(path)) return true;
        failed = GetLastError();
        SetFileAttributesW(path, old);
    }
    SetLastError(failed);
    return false;
}
static inline bool nx_os_rename(const wchar_t *from, const wchar_t *to) {
    return MoveFileExW(from, to, MOVEFILE_REPLACE_EXISTING);
}
static inline bool nx_is_separator(wchar_t c) { return c == L'/' || c == L'\\'; }
static inline int64_t nx_os_list(wchar_t *path, NxStrArray *out) {
    WIN32_FIND_DATAW data;
    size_t n = wcslen(path);
    if (!nx_is_separator(path[n - 1])) path[n++] = L'\\';
    path[n] = L'*';
    path[n + 1] = 0;
    HANDLE h = FindFirstFileW(path, &data);
    if (h == INVALID_HANDLE_VALUE) return nx_os_error();
    int64_t result = 0;
    do {
        const wchar_t *name = data.cFileName;
        if (wcscmp(name, L".") == 0 || wcscmp(name, L"..") == 0) continue;
        char bytes[1024];
        int m = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, name, (int)wcslen(name), bytes, sizeof bytes, NULL, NULL);
        if (m <= 0) { result = NX_NOT_UTF8; break; }
        nx_strs_push(out, nx_str_from(bytes, m));
    } while (FindNextFileW(h, &data));
    if (!result && GetLastError() != ERROR_NO_MORE_FILES) result = nx_os_error();
    FindClose(h);
    return result;
}
static inline int64_t nx_time_unix_millis(void) {
    FILETIME t;
    GetSystemTimeAsFileTime(&t);
    return (int64_t)(((uint64_t)t.dwHighDateTime << 32 | t.dwLowDateTime) / 10000) - 11644473600000LL;
}
static inline int64_t nx_clock(void) {
    LARGE_INTEGER now, rate;
    QueryPerformanceCounter(&now);
    QueryPerformanceFrequency(&rate);
    return now.QuadPart / rate.QuadPart * 1000000000LL + now.QuadPart % rate.QuadPart * 1000000000LL / rate.QuadPart;
}
#else
typedef int NxHandle;
#define NX_NO_HANDLE (-1)
typedef char NxPathChar;

static inline int64_t nx_os_error(void) {
    switch (errno) {
    case ENOENT: case ENOTDIR: return NX_NOT_FOUND;
    case EACCES: case EPERM: case EROFS: return NX_DENIED;
    case EEXIST: return NX_EXISTS;
    case EISDIR: return NX_IS_DIR;
    case ENAMETOOLONG: return NX_BAD_PATH;
    case ENOSPC: case EDQUOT: return NX_DISK_FULL;
#if ENOTEMPTY != EEXIST
    case ENOTEMPTY: return NX_NOT_EMPTY;
#endif
    case EBUSY: case ETXTBSY: return NX_IN_USE;
    default: return NX_OTHER_FILE;
    }
}
static inline char *nx_os_path(const char *p, int64_t n) {
    char *out = (char *)malloc((size_t)n + 1);
    if (!out) nx_fault_memory();
    memcpy(out, p, (size_t)n);
    out[n] = 0;
    return out;
}
static inline NxHandle nx_os_open(const char *path, int64_t mode) {
    int flags = mode == 0 ? O_RDONLY : O_WRONLY | O_CREAT | (mode == 1 ? O_TRUNC : O_APPEND);
    int h;
    do h = open(path, flags | O_CLOEXEC, 0666); while (h < 0 && errno == EINTR);
    return h;
}
static inline int64_t nx_os_read(NxHandle h, char *p, int64_t n) {
    ssize_t got;
    do got = read(h, p, (size_t)n); while (got < 0 && errno == EINTR);
    return got;
}
static inline bool nx_os_write(NxHandle h, const char *p, int64_t n) {
    while (n > 0) {
        ssize_t put = write(h, p, (size_t)n);
        if (put < 0 && errno == EINTR) continue;
        if (put <= 0) return false;
        p += put;
        n -= put;
    }
    return true;
}
static inline void nx_os_close(NxHandle h) { close(h); }
static inline NxHandle nx_os_stdin(void) { return 0; }
static inline int nx_os_kind(const char *path, int64_t *size) {
    struct stat data;
    if (stat(path, &data) != 0) return 0;
    if (size) *size = (int64_t)data.st_size;
    return S_ISDIR(data.st_mode) ? 2 : 1;
}
static inline bool nx_os_make_dir(const char *path) { return mkdir(path, 0777) == 0; }
static inline bool nx_os_remove_dir(const char *path) { return rmdir(path) == 0; }
static inline bool nx_os_remove(const char *path) { return unlink(path) == 0; }
static inline bool nx_os_rename(const char *from, const char *to) { return rename(from, to) == 0; }
static inline bool nx_is_separator(char c) { return c == '/'; }
static inline int64_t nx_os_list(char *path, NxStrArray *out) {
    DIR *d = opendir(path);
    if (!d) return nx_os_error();
    int64_t result = 0;
    for (;;) {
        errno = 0;
        struct dirent *e = readdir(d);
        if (!e) { if (errno) result = nx_os_error(); break; }
        if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
        int64_t n = (int64_t)strlen(e->d_name);
        if (!nx_utf8_valid(e->d_name, n)) { result = NX_NOT_UTF8; break; }
        nx_strs_push(out, nx_str_from(e->d_name, n));
    }
    closedir(d);
    return result;
}
static inline int64_t nx_time_unix_millis(void) {
    struct timespec t;
    clock_gettime(CLOCK_REALTIME, &t);
    return (int64_t)t.tv_sec * 1000 + t.tv_nsec / 1000000;
}
static inline int64_t nx_clock(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return (int64_t)t.tv_sec * 1000000000LL + t.tv_nsec;
}
#endif

/* ---- Lectura por líneas ---- */

#define NX_CHUNK 65536
typedef struct {
    NxHandle h;
    int64_t at, n, mode; /* mode: 0 leer, 1 escribir, 2 añadir */
    bool started;
    char p[NX_CHUNK];
} NxFile;

static inline bool nx_mark(const char *p, int64_t n) { return n >= 3 && memcmp(p, "\xEF\xBB\xBF", 3) == 0; }

static inline int64_t nx_next_line(NxFile *f, NxStr *out, int64_t on_failure) {
    NxBuf b = {0};
    bool any = false, done = false;
    while (!done) {
        if (f->at == f->n) {
            f->at = 0;
            f->n = nx_os_read(f->h, f->p, NX_CHUNK);
            if (f->n < 0) { f->n = 0; free(b.p); return on_failure; }
            if (f->n == 0) break;
        }
        any = true;
        const char *hit = (const char *)memchr(f->p + f->at, '\n', (size_t)(f->n - f->at));
        int64_t end = hit ? hit - f->p : f->n;
        nx_buf_add(&b, f->p + f->at, end - f->at);
        done = hit != NULL;
        f->at = end + done;
    }
    if (!any) { free(b.p); return NX_END; }
    if (done && b.n && b.p[b.n - 1] == '\r') b.n--;
    int64_t skip = !f->started && nx_mark(b.p, b.n) ? 3 : 0;
    f->started = true;
    if (!nx_utf8_valid(b.p + skip, b.n - skip)) { free(b.p); return NX_NOT_UTF8; }
    nx_put_str(out, nx_str_from(b.n ? b.p + skip : "", b.n - skip));
    free(b.p);
    return 0;
}

/* ---- Consola, argumentos y reloj ---- */

static struct {
    NxStrArray args;
    NxFile *input;
    int64_t start;
    bool interactive;
#ifdef _WIN32
    UINT code_page;
#endif
} nx_host;

static inline void nx_std_finish(void) {
    fflush(stdout);
#ifdef _WIN32
    if (nx_host.code_page) SetConsoleOutputCP(nx_host.code_page);
    nx_host.code_page = 0;
#endif
}
static inline void nx_std_start(int argc, char **argv) {
    nx_host.start = nx_clock();
#ifdef _WIN32
    (void)argc; (void)argv;
    int count = 0;
    wchar_t **wide = CommandLineToArgvW(GetCommandLineW(), &count);
    for (int i = 1; wide && i < count; i++) {
        int w = (int)wcslen(wide[i]), n = w ? WideCharToMultiByte(CP_UTF8, 0, wide[i], w, NULL, 0, NULL, NULL) : 0;
        NxBuf b = {0};
        nx_buf_room(&b, n + 1);
        if (n) WideCharToMultiByte(CP_UTF8, 0, wide[i], w, b.p, n, NULL, NULL);
        b.n = n;
        nx_strs_push(&nx_host.args, nx_buf_take(&b));
    }
    if (wide) LocalFree(wide);
    _setmode(_fileno(stdout), _O_BINARY);
    _setmode(_fileno(stderr), _O_BINARY);
    nx_host.interactive = _isatty(_fileno(stdout)) != 0;
    if (nx_host.interactive || _isatty(_fileno(stderr))) {
        nx_host.code_page = GetConsoleOutputCP();
        SetConsoleOutputCP(CP_UTF8);
    }
#else
    for (int i = 1; i < argc; i++) {
        NxBuf b = {0};
        int64_t n = (int64_t)strlen(argv[i]);
        for (int64_t at = 0; at < n;) {
            int step = nx_utf8_step((const unsigned char *)argv[i] + at, n - at);
            if (step) nx_buf_add(&b, argv[i] + at, step);
            else nx_buf_scalar(&b, 0xFFFD);
            at += step ? step : 1;
        }
        nx_strs_push(&nx_host.args, nx_buf_take(&b));
    }
    nx_host.interactive = isatty(1);
#endif
    setvbuf(stdout, NULL, _IOFBF, NX_CHUNK);
    atexit(nx_std_finish);
}
/* La salida va por stdout, como Print: así conserva el orden. */
static inline int64_t nx_console_write(const NxStr *s, bool line) {
    int64_t n = nx_str_len(s);
    bool good = n == 0 || fwrite(nx_str_ptr(s), 1, (size_t)n, stdout) == (size_t)n;
    if (line) good = fputc('\n', stdout) != EOF && good;
    if (nx_host.interactive) good = fflush(stdout) == 0 && good;
    return good ? 0 : NX_CONSOLE_WRITE;
}
static inline int64_t nx_console_write_error(const NxStr *s) {
    int64_t n = nx_str_len(s);
    bool good = fflush(stdout) == 0;
    good = (n == 0 || fwrite(nx_str_ptr(s), 1, (size_t)n, stderr) == (size_t)n) && good;
    good = fputc('\n', stderr) != EOF && good;
    return fflush(stderr) == 0 && good ? 0 : NX_CONSOLE_WRITE;
}
static inline int64_t nx_console_read_line(NxStr *out) {
    if (fflush(stdout) != 0) return NX_CONSOLE_WRITE;
    if (!nx_host.input) {
        nx_host.input = (NxFile *)calloc(1, sizeof(NxFile));
        if (!nx_host.input) nx_fault_memory();
        nx_host.input->h = nx_os_stdin();
    }
    return nx_next_line(nx_host.input, out, NX_CONSOLE_READ);
}
static inline NxStrArray nx_cli_args(void) {
    NxStrArray out = {0};
    for (int64_t i = 0; i < nx_host.args.n; i++)
        nx_strs_push(&out, nx_str_from(nx_str_ptr(&nx_host.args.p[i]), nx_str_len(&nx_host.args.p[i])));
    return out;
}
static inline int64_t nx_time_ticks(void) { return nx_clock() - nx_host.start; }

/* ---- Archivos ---- */

/* Ruta lista para el sistema, o NULL si está vacía o lleva un NUL. */
static inline NxPathChar *nx_path(const NxStr *s) {
    int64_t n = nx_str_len(s);
    if (n == 0 || memchr(nx_str_ptr(s), 0, (size_t)n)) return NULL;
    return nx_os_path(nx_str_ptr(s), n);
}
/* Igual, pero falla también si es una carpeta. */
static inline int64_t nx_file_path(const NxStr *s, NxPathChar **out, int64_t *size) {
    *out = nx_path(s);
    if (!*out) return NX_BAD_PATH;
    if (nx_os_kind(*out, size) != 2) return 0;
    free(*out);
    return NX_IS_DIR;
}
static inline int64_t nx_open(const NxStr *s, int64_t mode, NxHandle *h) {
    NxPathChar *path;
    int64_t failed = nx_file_path(s, &path, NULL);
    if (failed) return failed;
    *h = nx_os_open(path, mode);
    failed = *h == NX_NO_HANDLE ? nx_os_error() : 0;
    free(path);
    return failed;
}
static inline int64_t nx_fs_read_text(const NxStr *s, NxStr *out) {
    NxHandle h;
    NxBuf b = {0};
    int64_t failed = nx_open(s, 0, &h), got = 0;
    if (failed) return failed;
    do {
        nx_buf_room(&b, NX_CHUNK);
        got = nx_os_read(h, b.p + b.n, b.c - b.n);
        if (got > 0) b.n += got;
    } while (got > 0);
    if (got < 0) failed = nx_os_error();
    nx_os_close(h);
    int64_t skip = nx_mark(b.p, b.n) ? 3 : 0;
    if (!failed && !nx_utf8_valid(b.p + skip, b.n - skip)) failed = NX_NOT_UTF8;
    if (!failed) nx_put_str(out, nx_str_from(b.p + skip, b.n - skip));
    free(b.p);
    return failed;
}
static inline int64_t nx_fs_write_text(const NxStr *s, const NxStr *text, bool append) {
    NxHandle h;
    int64_t failed = nx_open(s, append ? 2 : 1, &h);
    if (failed) return failed;
    if (!nx_os_write(h, nx_str_ptr(text), nx_str_len(text))) failed = nx_os_error();
    nx_os_close(h);
    return failed;
}
static inline int nx_kind(const NxStr *s) {
    NxPathChar *path = nx_path(s);
    int kind = path ? nx_os_kind(path, NULL) : 0;
    free(path);
    return kind;
}
static inline bool nx_fs_exists(const NxStr *s) { return nx_kind(s) != 0; }
static inline bool nx_fs_is_dir(const NxStr *s) { return nx_kind(s) == 2; }
static inline int64_t nx_fs_size(const NxStr *s, int64_t *out) {
    NxPathChar *path;
    int64_t size = 0, failed = nx_file_path(s, &path, NULL);
    if (failed) return failed;
    if (nx_os_kind(path, &size)) *out = size;
    else failed = nx_os_error();
    free(path);
    return failed;
}
static inline int nx_by_bytes(const void *a, const void *b) {
    const NxStr *x = (const NxStr *)a, *y = (const NxStr *)b;
    int64_t n = nx_str_len(x), m = nx_str_len(y);
    int order = memcmp(nx_str_ptr(x), nx_str_ptr(y), (size_t)(n < m ? n : m));
    return order ? order : (n > m) - (n < m);
}
static inline int64_t nx_fs_list_dir(const NxStr *s, NxStrArray *out) {
    NxPathChar *path = nx_path(s);
    NxStrArray names = {0};
    if (!path) return NX_BAD_PATH;
    int64_t failed = nx_os_kind(path, NULL) == 1 ? NX_NOT_DIR : nx_os_list(path, &names);
    free(path);
    if (failed) { nx_strs_drop(&names); return failed; }
    if (names.n) qsort(names.p, (size_t)names.n, sizeof *names.p, nx_by_bytes);
    nx_strs_drop(out);
    *out = names;
    return 0;
}
static inline int64_t nx_fs_create_dir(const NxStr *s) {
    NxPathChar *path = nx_path(s);
    int64_t failed = 0;
    if (!path) return NX_BAD_PATH;
    int kind = nx_os_kind(path, NULL);
    if (kind == 1) failed = NX_EXISTS;
    if (kind == 0) {
        /* Las de en medio pueden existir ya o ser una unidad: solo cuenta la última. */
        for (NxPathChar *p = path + 1; *p; p++) {
            NxPathChar keep = *p;
            if (!nx_is_separator(keep)) continue;
            *p = 0;
            if (!nx_os_make_dir(path)) { /* se verá al crear la última */ }
            *p = keep;
        }
        if (!nx_os_make_dir(path)) {
            failed = nx_os_error();
            if (nx_os_kind(path, NULL) == 2) failed = 0;
        }
    }
    free(path);
    return failed;
}
static inline int64_t nx_fs_delete(const NxStr *s) {
    NxPathChar *path;
    int64_t failed = nx_file_path(s, &path, NULL);
    if (failed) return failed;
    if (!nx_os_remove(path)) failed = nx_os_error();
    free(path);
    return failed;
}
static inline int64_t nx_fs_delete_dir(const NxStr *s) {
    NxPathChar *path = nx_path(s);
    if (!path) return NX_BAD_PATH;
    int64_t failed = nx_os_kind(path, NULL) == 1 ? NX_NOT_DIR : nx_os_remove_dir(path) ? 0 : nx_os_error();
    free(path);
    return failed;
}
static inline int64_t nx_fs_rename(const NxStr *from, const NxStr *to) {
    NxPathChar *a = nx_path(from), *b = nx_path(to);
    int64_t failed = 0;
    if (!a || !b) failed = NX_BAD_PATH;
    else if (nx_os_kind(a, NULL) && nx_os_kind(b, NULL)) failed = NX_EXISTS;
    else if (!nx_os_rename(a, b)) failed = nx_os_error();
    free(a);
    free(b);
    return failed;
}

/* Archivo abierto: el recurso es el puntero a NxFile. */
static inline int64_t nx_file_flush(NxFile *f) {
    bool good = nx_os_write(f->h, f->p, f->n);
    f->n = 0;
    return good ? 0 : nx_os_error();
}
static inline int64_t nx_file_close(uint64_t *r) {
    NxFile *f = (NxFile *)(uintptr_t)*r;
    *r = 0;
    if (!f) return 0;
    int64_t failed = f->mode ? nx_file_flush(f) : 0;
    nx_os_close(f->h);
    free(f);
    return failed;
}
static inline void nx_drop_File(uint64_t *r) { (void)nx_file_close(r); }
static inline int64_t nx_file_open(const NxStr *path, int64_t mode, uint64_t *out) {
    NxHandle h;
    int64_t failed = nx_open(path, mode, &h);
    if (failed) return failed;
    NxFile *f = (NxFile *)malloc(sizeof *f);
    if (!f) nx_fault_memory();
    f->h = h;
    f->at = f->n = 0;
    f->mode = mode;
    f->started = false;
    nx_drop_File(out);
    *out = (uint64_t)(uintptr_t)f;
    return 0;
}
static inline int64_t nx_file_read_line(const uint64_t *r, NxStr *out) {
    NxFile *f = (NxFile *)(uintptr_t)*r;
    return f && f->mode == 0 ? nx_next_line(f, out, NX_OTHER_FILE) : NX_CLOSED;
}
static inline int64_t nx_file_put(NxFile *f, const char *p, int64_t n) {
    if (f->n + n > NX_CHUNK) {
        int64_t failed = nx_file_flush(f);
        if (failed) return failed;
        if (n > NX_CHUNK) return nx_os_write(f->h, p, n) ? 0 : nx_os_error();
    }
    if (n) memcpy(f->p + f->n, p, (size_t)n);
    f->n += n;
    return 0;
}
static inline int64_t nx_file_write(const uint64_t *r, const NxStr *s, bool line) {
    NxFile *f = (NxFile *)(uintptr_t)*r;
    if (!f || !f->mode) return NX_CLOSED;
    int64_t failed = nx_file_put(f, nx_str_ptr(s), nx_str_len(s));
    return failed || !line ? failed : nx_file_put(f, "\n", 1);
}

#endif
