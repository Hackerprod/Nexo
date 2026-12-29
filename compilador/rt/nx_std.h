/* Funciones externas de std/ (*.n) para el ejecutable nativo. src/rt.rs tiene las
 * mismas en Rust y las dos deben dar el mismo resultado. Una externa que puede
 * fallar devuelve un código (0 = bien) y deja el valor en un puntero.
 * Va detrás de nx_core.h. Solo usa C11, libc y, en Windows, kernel32 y shell32. */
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
#ifdef _MSC_VER
#pragma comment(lib, "shell32")
#endif
#else
#include <dirent.h>
#include <errno.h>
#include <fcntl.h>
#include <limits.h>
#include <sys/stat.h>
#ifdef __APPLE__
#include <mach-o/dyld.h>
#endif
#include <time.h>
#include <unistd.h>
#endif
#include <stdbool.h>

enum {
    NX_GONE = 1,
    NX_EXIT = -9300,
    NX_CONSOLE_READ = -9001,
    NX_CONSOLE_WRITE = -9002,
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

/* ---- Ayudas ---- */

static inline void nx_sb_scalar(nx_sb *b, uint32_t c) {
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
    nx_sb_put(b, s, n);
}
/* Cambia el valor de un parámetro `edit`. */
static inline void nx_put_str(nx_str *out, nx_str value) {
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
/* Mira UTF-8 byte a byte sin ningún salto: cada byte da una fila con el estado siguiente de cada estado, de seis en seis bits, y el estado es cuánto
   desplazarla. Con texto que no es solo inglés, un salto por letra no se acierta casi nunca. 0: está mal, y de ahí no sale; 6: hasta aquí, bien. */
#define NX_2(x) x, x
#define NX_4(x) NX_2(x), NX_2(x)
#define NX_8(x) NX_4(x), NX_4(x)
#define NX_16(x) NX_8(x), NX_8(x)
#define NX_32(x) NX_16(x), NX_16(x)
#define NX_64(x) NX_32(x), NX_32(x)
static const uint64_t nx_utf8_rows[256] = {
  NX_64(0x180u),NX_64(0x180u),
  NX_16(0x1200c012306000u),
  NX_16(0x48c012306000u),
  NX_32(0x480312306000u),
  NX_2(0),
  NX_16(0x300u),NX_8(0x300u),NX_4(0x300u),NX_2(0x300u),
  0x780u,
  NX_8(0x480u),NX_4(0x480u),
  0x900u,
  NX_2(0x480u),
  0xa80u,
  NX_2(0x600u),0x600u,
  0xc00u,
  NX_8(0),NX_2(0),0
};
static inline bool nx_utf8_valid(const char *p, int64_t n) {
    const unsigned char *u = (const unsigned char *)p;
    uint64_t state = 6, all[4], eight;
    int64_t at = 0, end;
    for (;;) {
        /* Lo normal es que casi todo sea ASCII: de 32 en 32, y luego de ocho en ocho. */
        while (at + 32 <= n && (memcpy(all, p + at, 32), !((all[0] | all[1] | all[2] | all[3]) & 0x8080808080808080u))) at += 32;
        if (at + 32 > n) while (at + 8 <= n && (memcpy(&eight, p + at, 8), !(eight & 0x8080808080808080u))) at += 8;
        if (at == n) return true;
        /* Y aquí, lo que no: hasta que un trozo acabe donde acaba una letra. */
        do {
            for (end = n - at < 32 ? n : at + 32; at < end; at++) state = nx_utf8_rows[u[at]] >> (state & 63);
            if (!(state & 63)) return false;
        } while (at < n && (state & 63) != 6);
        if (at == n) return (state & 63) == 6;
    }
}

/* ---- Errores ---- */

/* Último fallo con su ruta o mensaje, por si Main lo devuelve. */
typedef struct { int64_t code; nx_str detail; } nx_note_s;
NX_OWN(static NX_LOCAL nx_note_s nx_last;)

static inline int64_t nx_note(const nx_str *detail, int64_t failed) {
    if (failed) {
        nx_str_drop(&nx_last.detail);
        nx_last.detail = nx_str_copy(detail);
        nx_last.code = failed;
    }
    return failed;
}
static inline int64_t nx_app_last(void) { return nx_last.code; }
static inline nx_str nx_app_detail(void) { return nx_str_copy(&nx_last.detail); }
#ifdef _WIN32
static inline bool nx_system_windows(void) { return true; }
#else
static inline bool nx_system_windows(void) { return false; }
#endif
static inline int64_t nx_app_note(const nx_str *message, int64_t code) { return nx_note(message, code); }
/* `cli.Exit`: el código de salida y si el mensaje va a la salida normal. */
typedef struct { int64_t status; bool out; } nx_exit_s;
NX_OWN(static NX_LOCAL nx_exit_s nx_exit = {1, false};)
/* Ctrl+C y la señal de terminar. 1: desde ahora avisa; 0: vuelve a cerrar el programa; 2: ¿lo han pedido?
 * La segunda vez cierra sin esperar. */
#ifdef NX_USE_app_interrupt
#include <signal.h>
NX_OWN(static volatile sig_atomic_t nx_asked;)
#ifdef _WIN32
static BOOL WINAPI nx_asked_now(DWORD which) { (void)which; if (nx_asked) return FALSE; nx_asked = 1; return TRUE; }
#else
static void nx_asked_now(int which) { nx_asked = 1; signal(which, SIG_DFL); }
#endif
static inline bool nx_app_interrupt(int64_t what) {
    if (what == 2) return nx_asked != 0;
    if (what == 1) nx_asked = 0;
#ifdef _WIN32
    SetConsoleCtrlHandler(nx_asked_now, what == 1);
#else
    signal(SIGINT, what == 1 ? nx_asked_now : SIG_DFL);
    signal(SIGTERM, what == 1 ? nx_asked_now : SIG_DFL);
#endif
    return false;
}
#endif
static inline int64_t nx_app_exit(const nx_str *text, int64_t status, bool out) {
    nx_exit.status = status;
    nx_exit.out = out;
    return nx_note(text, NX_EXIT);
}
static inline int64_t nx_app_exit_status(int64_t code) {
    return code == NX_EXIT && nx_last.code == code ? nx_exit.status : 1;
}

/* ---- Texto ---- */

static inline bool nx_boundary(const nx_str *s, int64_t at) {
    int64_t n = nx_str_n(s);
    return at == 0 || at == n || (at > 0 && at < n && (nx_str_p(s)[at] & 0xC0) != 0x80);
}
static inline int64_t nx_text_byte_len(const nx_str *s) { return nx_str_n(s); }
NX_INLINE int64_t nx_byte_at(const char *p, int64_t n, int64_t at) { return (uint64_t)at < (uint64_t)n ? (unsigned char)p[at] : -1; }
static inline int64_t nx_text_byte_at(const nx_str *s, int64_t at) { return nx_byte_at(nx_str_p(s), nx_str_n(s), at); }
/* Ocho bytes seguidos como un número, con el primero abajo. Los que caen fuera son ceros. */
NX_INLINE uint64_t nx_word_at(const char *p, int64_t n, int64_t at) {
    uint64_t v = 0;
    if (at >= 0 && at <= n - 8) return nx_load8(p + at);
    if (at >= 0 && at < n) memcpy(&v, p + at, (size_t)(n - at));
    return v;
}
static inline uint64_t nx_text_word_at(const nx_str *s, int64_t at) { return nx_word_at(nx_str_p(s), nx_str_n(s), at); }
NX_INLINE int64_t nx_find_byte(const char *p, int64_t n, int64_t byte, int64_t from, int64_t end) {
    if (end < n) n = end;
    const char *hit = byte >= 0 && byte < 256 && from >= 0 && from < n ? (const char *)memchr(p + from, (int)byte, (size_t)(n - from)) : NULL;
    return hit ? hit - p : -1;
}
static inline int64_t nx_text_find_byte(const nx_str *s, int64_t byte, int64_t from, int64_t end) { return nx_find_byte(nx_str_p(s), nx_str_n(s), byte, from, end); }
/* Lo que ocupa su búfer, aunque de él solo se vea un trozo. */
static inline int64_t nx_text_held(const nx_str *s) { nx_strbuf *b = nx_str_buf(s); return b ? b->cap : 0; }
static inline nx_str nx_text_slice(const nx_str *s, int64_t start, int64_t end) {
    if (start == 0 && end == nx_str_n(s)) return nx_str_copy(s);
    if (start < 0 || end < start || !nx_boundary(s, start) || !nx_boundary(s, end)) return nx_str_lit("");
    return nx_str_slice(s, start, end - start);
}
/* Añade al final. En un bucle no recopia: se aprovecha el sitio que le sobra al valor o al búfer. */
static inline void nx_text_put(nx_str *s, const char *p, int64_t n) {
    nx_str more = {p, n, 0};
    const nx_str *both[2] = {s, &more};
    if (nx_str_last(s, n)) {
        memcpy(s->b->data + s->b->used, p, (size_t)n);
        s->b->used += n;
        s->n += n;
    } else if (!nx_str_n(s)) {
        nx_put_str(s, nx_str_new(p, n));
    } else if (nx_str_in(s) && nx_str_n(s) + n <= NX_SHORT) {
        memcpy((char *)s + nx_str_n(s), p, (size_t)n);
        ((unsigned char *)s)[NX_SHORT] += (unsigned char)n;
    } else nx_put_str(s, nx_str_concat(2, both));
}
static inline void nx_text_append(nx_str *s, const nx_str *other) {
    int64_t n = nx_str_n(other);
    /* Añadir a uno vacío es quedarse con el otro, si es todo lo que hay en su búfer y no le sobra mucho sitio: un trozo retendría el resto. */
    if (n > NX_SHORT && other->b && other->n == other->b->used && other->b->cap / 2 <= n + 32 && !nx_str_n(s) && !nx_str_last(s, n)) nx_put_str(s, nx_str_copy(other));
    else nx_text_put(s, nx_str_p(other), n);
}
/* Sitio para esos bytes más, si no lo hay ya. */
static inline void nx_text_room(nx_str *s, int64_t bytes) {
    int64_t n = nx_str_n(s);
    if (bytes <= 0 || nx_str_last(s, bytes)) return;
    if (bytes > INT64_MAX / 4 - n) nx_oom();
    if (n + bytes <= NX_SHORT) return;
    nx_strbuf *b = nx_strbuf_new(n + bytes);
    memcpy(b->data, nx_str_p(s), (size_t)n);
    b->used = n;
    nx_str_drop(s);
    s->p = b->data;
    s->n = n;
    s->b = b;
}
static inline void nx_bytes_append(nx_u8s *to, const nx_str *s, int64_t start, int64_t end) {
    int64_t n = end - start;
    if (n > to->c - to->n) {
        if (n > INT64_MAX / 4 || to->c > INT64_MAX / 4) nx_oom();
        int64_t c = to->c * 2 > to->n + n ? to->c * 2 : to->n + n;
        to->p = (uint8_t *)nx_realloc(to->p, (size_t)c);
        to->c = c;
    }
    if (n) memcpy(to->p + to->n, nx_str_p(s) + start, (size_t)n);
    to->n += n;
}
static inline nx_u8s nx_text_to_bytes(const nx_str *s) {
    nx_u8s out = {0};
    int64_t n = nx_str_n(s);
    if (n) {
        out.p = (uint8_t *)nx_alloc((size_t)n);
        memcpy(out.p, nx_str_p(s), (size_t)n);
        out.n = out.c = n;
    }
    return out;
}
/* Añade los bytes si son UTF-8. Si no, no toca nada. */
static inline bool nx_text_add_bytes(nx_str *out, nx_part bytes) {
    if (bytes.n <= NX_SHORT && !nx_str_n(out)) {
        /* Un campo corto, lo más frecuente: si es ASCII, ya está comprobado y guardado. */
        nx_str made = nx_str_short((const char *)bytes.p, bytes.n);
        uint64_t part[3];
        memcpy(part, &made, sizeof part);
        if (!((part[0] | part[1] | (part[2] & 0x0080FFFFFFFFFFFFu)) & 0x8080808080808080u)) {
            nx_put_str(out, made);
            return true;
        }
    }
    if (!nx_utf8_valid((const char *)bytes.p, bytes.n)) return false;
    if (bytes.n) nx_text_put(out, (const char *)bytes.p, bytes.n);
    return true;
}

/* ---- Números ---- */

static inline uint64_t nx_f64_bits(double x) { uint64_t bits; memcpy(&bits, &x, 8); return bits; }
static inline double nx_f64_of_bits(uint64_t bits) { double x; memcpy(&x, &bits, 8); return x; }
/* Un NaN sale siempre silencioso: al pasar de un tipo a otro, el procesador le enciende ese bit. */
static inline uint32_t nx_f32_quiet(uint32_t bits) { return (bits & 0x7fffffffu) > 0x7f800000u ? bits | 0x400000u : bits; }
static inline uint32_t nx_f32_bits(float x) { uint32_t bits; memcpy(&bits, &x, 4); return nx_f32_quiet(bits); }
static inline float nx_f32_of_bits(uint32_t bits) { float x; bits = nx_f32_quiet(bits); memcpy(&x, &bits, 4); return x; }
static inline void nx_float_unsign(double *x) { *x = nx_f64_of_bits(nx_f64_bits(*x) & ~(1ull << 63)); }
/* ---- Memoria por su dirección (std/raw.n) ---- */
#define NX_AT(at, o) ((char*)(intptr_t)((uint64_t)(at) + (uint64_t)(int64_t)(o)))
static inline int8_t nx_spot_get_i8(int64_t at, int64_t off) { int8_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_i8(int64_t at, int64_t off, int8_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline uint8_t nx_spot_get_u8(int64_t at, int64_t off) { uint8_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_u8(int64_t at, int64_t off, uint8_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline int16_t nx_spot_get_i16(int64_t at, int64_t off) { int16_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_i16(int64_t at, int64_t off, int16_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline uint16_t nx_spot_get_u16(int64_t at, int64_t off) { uint16_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_u16(int64_t at, int64_t off, uint16_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline int32_t nx_spot_get_i32(int64_t at, int64_t off) { int32_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_i32(int64_t at, int64_t off, int32_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline uint32_t nx_spot_get_u32(int64_t at, int64_t off) { uint32_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_u32(int64_t at, int64_t off, uint32_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline int64_t nx_spot_get_i64(int64_t at, int64_t off) { int64_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_i64(int64_t at, int64_t off, int64_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline uint64_t nx_spot_get_u64(int64_t at, int64_t off) { uint64_t v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_u64(int64_t at, int64_t off, uint64_t v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline float nx_spot_get_f32(int64_t at, int64_t off) { float v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_f32(int64_t at, int64_t off, float v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline double nx_spot_get_f64(int64_t at, int64_t off) { double v; memcpy(&v, NX_AT(at, off), sizeof v); return v; }
static inline void nx_spot_put_f64(int64_t at, int64_t off, double v) { memcpy(NX_AT(at, off), &v, sizeof v); }
static inline int64_t nx_spot_at(int64_t at, int64_t off) { return (int64_t)((uint64_t)at + (uint64_t)off); }
static inline void nx_spot_copy(int64_t to, int64_t source, int64_t n) { memmove(NX_AT(to, 0), NX_AT(source, 0), (size_t)n); }
static inline void nx_spot_zero(int64_t at, int64_t n) { memset(NX_AT(at, 0), 0, (size_t)n); }
static inline int64_t nx_spot_new(int64_t n) { return (int64_t)(intptr_t)nx_alloc((size_t)n); }
static inline int64_t nx_spot_grow(int64_t at, int64_t n) { return (int64_t)(intptr_t)nx_realloc(NX_AT(at, 0), (size_t)n); }
static inline void nx_spot_free(int64_t at) { nx_free(NX_AT(at, 0)); }
static inline nx_str nx_spot_text(int64_t at) { return nx_str_copy((const nx_str*)(const void*)NX_AT(at, 0)); }
static inline void nx_spot_put_text(int64_t at, const nx_str* s) { *(nx_str*)(void*)NX_AT(at, 0) = nx_str_copy(s); }
static inline void nx_spot_drop_text(int64_t at) { nx_str_drop((nx_str*)(void*)NX_AT(at, 0)); }
static inline void nx_spot_hold_text(int64_t at) { (void)nx_str_copy((const nx_str*)(const void*)NX_AT(at, 0)); }
static inline bool nx_spot_same_text(int64_t a, int64_t b) { return nx_str_eq((const nx_str*)(const void*)NX_AT(a, 0), (const nx_str*)(const void*)NX_AT(b, 0)); }
static inline int64_t nx_spot_text_len(int64_t at) { return nx_str_n((const nx_str*)(const void*)NX_AT(at, 0)); }
static inline int64_t nx_spot_text_data(int64_t at) { return (int64_t)(intptr_t)nx_str_p((const nx_str*)(const void*)NX_AT(at, 0)); }
/* Los 64 bits de arriba de un producto, y cuántos ceros tiene un número por arriba y por abajo: 64 si es cero. */
#if defined(_MSC_VER) && !defined(__clang__)
static inline uint64_t nx_u64_high(uint64_t a, uint64_t b) { return __umulh(a, b); }
static inline int64_t nx_u64_leading(uint64_t x) { unsigned long i; return _BitScanReverse64(&i, x) ? 63 - (int64_t)i : 64; }
static inline int64_t nx_u64_trailing(uint64_t x) { unsigned long i; return _BitScanForward64(&i, x) ? (int64_t)i : 64; }
#else
static inline uint64_t nx_u64_high(uint64_t a, uint64_t b) { return (uint64_t)((unsigned __int128)a * b >> 64); }
static inline int64_t nx_u64_leading(uint64_t x) { return x ? __builtin_clzll(x) : 64; }
static inline int64_t nx_u64_trailing(uint64_t x) { return x ? __builtin_ctzll(x) : 64; }
#endif
static inline double nx_math_sqrt(double x) { return sqrt(x); }

/* ---- Sistema: lo único que cambia entre Windows y el resto ---- */

/* Deja la lista vacía, con sitio para `n` bytes. */
static inline void nx_u8s_fit(nx_u8s *out, int64_t n) {
    out->n = 0;
    if (out->c >= n) return;
    nx_free(out->p);
    out->p = (uint8_t *)nx_alloc((size_t)n);
    out->c = n;
}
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
/* Los bytes de un nombre son UTF-8, con las medias parejas de UTF-16 como si fueran un carácter. */
static inline wchar_t *nx_wide(const char *p, int64_t n, int extra) {
    if (n > INT32_MAX / 2) nx_oom();
    /* Nunca hay más unidades que bytes. */
    wchar_t *out = (wchar_t *)nx_alloc(((size_t)n + (size_t)extra + 1) * sizeof *out);
    int64_t w = 0;
    for (int64_t at = 0; at < n;) {
        unsigned char a = (unsigned char)p[at++];
        int more = a < 0xC0 ? 0 : a < 0xE0 ? 1 : a < 0xF0 ? 2 : 3;
        uint32_t c = more ? a & (63u >> more) : a;
        for (; more && at < n; more--) c = c << 6 | ((unsigned char)p[at++] & 63u);
        if (c >= 0x10000) { out[w++] = (wchar_t)(0xD800 + ((c - 0x10000) >> 10)); c = 0xDC00 + ((c - 0x10000) & 0x3FF); }
        out[w++] = (wchar_t)c;
    }
    out[w] = 0;
    return out;
}
static inline void nx_name(const wchar_t *p, int64_t n, nx_u8s *out) {
    nx_u8s_fit(out, n * 3);
    for (int64_t i = 0; i < n; i++) {
        uint32_t c = p[i];
        uint8_t *to = out->p + out->n;
        if (c >= 0xD800 && c < 0xDC00 && i + 1 < n && p[i + 1] >= 0xDC00 && p[i + 1] < 0xE000) c = 0x10000 + ((c - 0xD800) << 10 | (uint32_t)(p[++i] - 0xDC00));
        if (c < 0x80) { to[0] = (uint8_t)c; out->n += 1; }
        else if (c < 0x800) { to[0] = (uint8_t)(0xC0 | c >> 6); to[1] = (uint8_t)(0x80 | (c & 63)); out->n += 2; }
        else if (c < 0x10000) { to[0] = (uint8_t)(0xE0 | c >> 12); to[1] = (uint8_t)(0x80 | (c >> 6 & 63)); to[2] = (uint8_t)(0x80 | (c & 63)); out->n += 3; }
        else { to[0] = (uint8_t)(0xF0 | c >> 18); to[1] = (uint8_t)(0x80 | (c >> 12 & 63)); to[2] = (uint8_t)(0x80 | (c >> 6 & 63)); to[3] = (uint8_t)(0x80 | (c & 63)); out->n += 4; }
    }
}
/* Una ruta larga necesita la forma \\?\ con la ruta completa. */
static inline wchar_t *nx_os_path(const char *p, int64_t n) {
    wchar_t *path = nx_wide(p, n, 2);
    if (wcslen(path) < 240 || wcsncmp(path, L"\\\\?\\", 4) == 0) return path;
    DWORD need = GetFullPathNameW(path, 0, NULL, NULL);
    if (!need) return path;
    wchar_t *full = (wchar_t *)nx_alloc(((size_t)need + 12) * sizeof *full);
    GetFullPathNameW(path, need, full + 8, NULL);
    nx_free(path);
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
static inline int64_t nx_os_write(NxHandle h, const char *p, int64_t n) {
    DWORD put = 0;
    return WriteFile(h, p, (DWORD)(n < (1 << 30) ? n : (1 << 30)), &put, NULL) && put ? (int64_t)put : -1;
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
static inline bool nx_os_remove(const wchar_t *path) { return DeleteFileW(path); }
static inline bool nx_os_rename(const wchar_t *from, const wchar_t *to) {
    return MoveFileExW(from, to, MOVEFILE_REPLACE_EXISTING);
}
/* Una carpeta que se recorre. La primera entrada llega al abrirla. */
typedef struct { HANDLE h; WIN32_FIND_DATAW data; bool first; } NxDir;
static inline NxDir *nx_os_dir(wchar_t *path) {
    NxDir *d = (NxDir *)nx_alloc(sizeof *d);
    size_t n = wcslen(path);
    if (path[n - 1] != L'/' && path[n - 1] != L'\\') path[n++] = L'\\';
    path[n] = L'*';
    path[n + 1] = 0;
    d->h = FindFirstFileW(path, &d->data);
    d->first = true;
    if (d->h != INVALID_HANDLE_VALUE) return d;
    DWORD failed = GetLastError();
    nx_free(d);
    SetLastError(failed);
    return NULL;
}
static inline int64_t nx_os_entry(NxDir *d, nx_u8s *out) {
    if (!d->first && !FindNextFileW(d->h, &d->data)) return GetLastError() == ERROR_NO_MORE_FILES ? 0 : nx_os_error();
    d->first = false;
    nx_name(d->data.cFileName, (int64_t)wcslen(d->data.cFileName), out);
    return 1;
}
static inline void nx_os_leave(NxDir *d) { FindClose(d->h); nx_free(d); }
/* Pone o quita «solo lectura». Dice si ha cambiado. */
static inline bool nx_os_lock(const wchar_t *path, bool lock) {
    DWORD old = GetFileAttributesW(path);
    if (old == INVALID_FILE_ATTRIBUTES || !(old & FILE_ATTRIBUTE_READONLY) == !lock) return false;
    return SetFileAttributesW(path, old ^ (DWORD)FILE_ATTRIBUTE_READONLY);
}
/* Un texto que da el sistema en dos veces: cuánto ocupa, y ya con sitio. */
#define NX_ASK(call) \
    DWORD room = 256, n; \
    wchar_t *text = NULL; \
    for (;;) { \
        nx_free(text); \
        text = (wchar_t *)nx_alloc((size_t)room * sizeof *text); \
        SetLastError(0); \
        n = call; \
        if (n < room) break; \
        room = n > room ? n + 1 : room * 2; \
    }
static inline int64_t nx_os_real(const wchar_t *path, nx_u8s *out) {
    HANDLE h = CreateFileW(path, 0, FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE, NULL, OPEN_EXISTING, FILE_FLAG_BACKUP_SEMANTICS, NULL);
    if (h == INVALID_HANDLE_VALUE) return nx_os_error();
    NX_ASK(GetFinalPathNameByHandleW(h, text, room, 0))
    int64_t failed = n ? 0 : nx_os_error();
    if (n) nx_name(text, n, out);
    nx_free(text);
    CloseHandle(h);
    return failed;
}
static inline int64_t nx_os_time(const wchar_t *path, int64_t *nanos) {
    WIN32_FILE_ATTRIBUTE_DATA data;
    if (!GetFileAttributesExW(path, GetFileExInfoStandard, &data)) return nx_os_error();
    *nanos = ((int64_t)((uint64_t)data.ftLastWriteTime.dwHighDateTime << 32 | data.ftLastWriteTime.dwLowDateTime) - 116444736000000000LL) * 100;
    return 0;
}
static inline bool nx_os_rights(const wchar_t *from, const wchar_t *to) {
    DWORD like = GetFileAttributesW(from), now = GetFileAttributesW(to);
    if (like == INVALID_FILE_ATTRIBUTES || now == INVALID_FILE_ATTRIBUTES) return false;
    DWORD next = (now & ~(DWORD)FILE_ATTRIBUTE_READONLY) | (like & FILE_ATTRIBUTE_READONLY);
    return next == now || SetFileAttributesW(to, next);
}
static inline int64_t nx_env_folder(nx_u8s *out) {
    NX_ASK(GetCurrentDirectoryW(room, text))
    if (n) nx_name(text, n, out);
    nx_free(text);
    return n ? 0 : nx_os_error();
}
static inline int64_t nx_env_program(nx_u8s *out) {
    NX_ASK(GetModuleFileNameW(NULL, text, room))
    if (n) nx_name(text, n, out);
    nx_free(text);
    return n ? 0 : nx_os_error();
}
static inline bool nx_env_get(const nx_u8s *name, nx_u8s *out) {
    if (!name->n || memchr(name->p, 0, (size_t)name->n)) return false;
    wchar_t *wide = nx_wide((const char *)name->p, name->n, 0);
    NX_ASK(GetEnvironmentVariableW(wide, text, room))
    bool there = n || GetLastError() != ERROR_ENVVAR_NOT_FOUND;
    nx_name(text, n, out);
    nx_free(text);
    nx_free(wide);
    return there;
}
static inline bool nx_console_terminal(int64_t which) { return _isatty((int)which) != 0; }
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
    case ENAMETOOLONG: case EILSEQ: return NX_BAD_PATH; /* lo segundo, en macOS: ahí un nombre tiene que ser UTF-8 */
    case ENOSPC: case EDQUOT: return NX_DISK_FULL;
#if ENOTEMPTY != EEXIST
    case ENOTEMPTY: return NX_NOT_EMPTY;
#endif
    case EBUSY: case ETXTBSY: return NX_IN_USE;
    default: return NX_OTHER_FILE;
    }
}
static inline char *nx_os_path(const char *p, int64_t n) {
    char *out = (char *)nx_alloc((size_t)n + 1);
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
static inline int64_t nx_os_write(NxHandle h, const char *p, int64_t n) {
    ssize_t put;
    do put = write(h, p, (size_t)n); while (put < 0 && errno == EINTR);
    return put > 0 ? (int64_t)put : -1;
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
typedef DIR NxDir;
static inline NxDir *nx_os_dir(char *path) { return opendir(path); }
static inline int64_t nx_os_entry(NxDir *d, nx_u8s *out) {
    errno = 0;
    struct dirent *e = readdir(d);
    if (!e) return errno ? nx_os_error() : 0;
    int64_t n = (int64_t)strlen(e->d_name);
    nx_u8s_fit(out, n);
    memcpy(out->p, e->d_name, (size_t)n);
    out->n = n;
    return 1;
}
static inline void nx_os_leave(NxDir *d) { closedir(d); }
static inline bool nx_os_lock(const char *path, bool lock) {
    struct stat data;
    if (stat(path, &data) != 0) return false;
    mode_t mode = lock ? data.st_mode & ~(mode_t)0222 : data.st_mode | 0200;
    return mode != data.st_mode && chmod(path, mode) == 0;
}
static inline int64_t nx_give(const char *text, nx_u8s *out) {
    int64_t n = (int64_t)strlen(text);
    nx_u8s_fit(out, n);
    if (n) memcpy(out->p, text, (size_t)n);
    out->n = n;
    return 0;
}
static inline int64_t nx_os_real(const char *path, nx_u8s *out) {
    char *real = realpath(path, NULL);
    if (!real) return nx_os_error();
    nx_give(real, out);
    free(real);
    return 0;
}
static inline int64_t nx_os_time(const char *path, int64_t *nanos) {
    struct stat data;
    if (stat(path, &data) != 0) return nx_os_error();
#ifdef __APPLE__
    *nanos = (int64_t)data.st_mtimespec.tv_sec * 1000000000LL + data.st_mtimespec.tv_nsec;
#else
    *nanos = (int64_t)data.st_mtim.tv_sec * 1000000000LL + data.st_mtim.tv_nsec;
#endif
    return 0;
}
static inline bool nx_os_rights(const char *from, const char *to) { struct stat data; return stat(from, &data) == 0 && chmod(to, data.st_mode & 07777) == 0; }
static inline int64_t nx_env_folder(nx_u8s *out) {
    char *now = getcwd(NULL, 0);
    if (!now) return nx_os_error();
    nx_give(now, out);
    free(now);
    return 0;
}
/* El archivo de este programa, sin enlaces por medio. */
static inline int64_t nx_env_program(nx_u8s *out) {
#ifdef __APPLE__
    uint32_t n = 0;
    _NSGetExecutablePath(NULL, &n);
    char *path = (char *)nx_alloc(n);
    _NSGetExecutablePath(path, &n);
    int64_t failed = nx_os_real(path, out);
    nx_free(path);
    return failed;
#else
    return nx_os_real("/proc/self/exe", out);
#endif
}
static inline bool nx_env_get(const nx_u8s *name, nx_u8s *out) {
    if (!name->n || memchr(name->p, 0, (size_t)name->n)) return false;
    char *text = nx_os_path((const char *)name->p, name->n);
    const char *value = getenv(text);
    if (value) nx_give(value, out);
    nx_free(text);
    return value != NULL;
}
static inline bool nx_console_terminal(int64_t which) { return isatty((int)which) != 0; }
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

/* ---- Consola, argumentos y reloj ---- */

static inline bool nx_interactive(void) {
    static NX_LOCAL int known = -1;
#ifdef _WIN32
    if (known < 0) known = _isatty(_fileno(stdout)) != 0;
#else
    if (known < 0) known = isatty(1);
#endif
    return known;
}
/* La salida comparte búfer con Print: así conserva el orden. */
static inline int64_t nx_console_write(const nx_str *s, bool line) {
    nx_out_bytes(nx_str_p(s), nx_str_n(s));
    if (line) nx_out_bytes("\n", 1);
    if (nx_interactive()) nx_out_flush();
    return nx_out_failed() ? NX_CONSOLE_WRITE : 0;
}
/* Una línea sale de una vez: así no se mezcla con la de otro hilo ni con la de otro programa que escriba en el mismo sitio. */
static inline int64_t nx_console_write_error(const nx_str *s) {
    char line[1024];
    const nx_i64 n = nx_str_n(s);
    if (n < (nx_i64)sizeof line) {
        if (n) memcpy(line, nx_str_p(s), (size_t)n);
        line[n] = '\n';
        nx_err_bytes(line, n + 1);
    } else {
        nx_err_bytes(nx_str_p(s), n);
        nx_err_bytes("\n", 1);
    }
    return nx_out_failed() || ferror(stderr) ? NX_CONSOLE_WRITE : 0;
}
/* Main devolvió Err(code): si es de `cli.Exit`, escribe su mensaje tal cual y da su código; si no, -1. */
static inline int nx_app_finish(int64_t code) {
    if (code != NX_EXIT || nx_last.code != code) return -1;
    if (nx_str_n(&nx_last.detail)) {
        if (nx_exit.out) nx_console_write(&nx_last.detail, true);
        else nx_console_write_error(&nx_last.detail);
    }
    return (int)nx_exit.status;
}
/* Lo que se ha leído y aún no se ha pedido: `p[at..n]`. En una recarga sigue siendo lo mismo. Cada byte se nombra por su sitio en toda la
   entrada, y así quien vuelve sabe si otro hilo se lo ha llevado. `turn` lo tiene quien lee del sistema, y solo él mueve `p`. */
#define NX_CHUNK 65536
typedef struct {
    NxHandle h;
    char *p;
    int64_t at, n, c, base; /* `base`: el sitio de `p[0]` */
#ifdef NX_THREADS
    nx_mutex data, turn;
#endif
} NxInput;
#ifdef NX_THREADS
#define NX_CLOSE_IN(m) nx_mutex_lock(&in->m)
#define NX_OPEN_IN(m) nx_mutex_unlock(&in->m)
#else
#define NX_CLOSE_IN(m) ((void)0)
#define NX_OPEN_IN(m) ((void)0)
#endif
NX_OWN(static NxInput *nx_input;)
static NX_COLD NxInput *nx_console_open(void) {
    nx_gate_close();
    NxInput *in = nx_input;
    if (!in) {
        in = (NxInput *)nx_get_zero(sizeof *in);
        if (!in) nx_oom();
        in->h = nx_os_stdin();
#ifdef NX_THREADS
        nx_mutex_make(&in->data);
        nx_mutex_make(&in->turn);
#endif
        NX_PUT(&nx_input, in);
    }
    nx_gate_open();
    return in;
}
static inline NxInput *nx_console_input(void) { NxInput *in = NX_PEEK(&nx_input); return in ? in : nx_console_open(); }
/* Dónde está el primer `byte` que nadie ha pedido, sin mirar otra vez lo de antes de `seen`. Si no está, `-1 - fin` de lo leído.
   `start`: dónde empieza lo que nadie ha pedido. `before`: el byte de delante del encontrado, o -1. */
static inline int64_t nx_console_find(int64_t byte, int64_t seen, int64_t *start, int64_t *before) {
    NxInput *in = nx_console_input();
    NX_CLOSE_IN(data);
    int64_t from = in->base + in->at, end = in->base + in->n;
    *start = from;
    if (seen > from) from = seen < end ? seen : end;
    const char *hit = from < end ? (const char *)memchr(in->p + (from - in->base), (int)byte, (size_t)(end - from)) : NULL;
    int64_t at = hit ? in->base + (hit - in->p) : -1 - end;
    *before = at > *start ? (uint8_t)hit[-1] : -1;
    NX_OPEN_IN(data);
    return at;
}
/* Espera a que haya algo leído después de `seen`: hasta dónde, o el mismo `seen` si se acabó la entrada. */
static int64_t nx_console_fill(int64_t seen) {
    nx_out_flush();
    if (nx_out_failed()) return NX_CONSOLE_WRITE;
    NxInput *in = nx_console_input();
    nx_hot_rest();
    NX_CLOSE_IN(turn);
    NX_CLOSE_IN(data);
    int64_t end = in->base + in->n, got = 0;
    if (end <= seen) {
        if (in->at == in->n) { in->base += in->n; in->at = in->n = 0; }
        if (in->at && in->c - in->n < NX_CHUNK) {
            memmove(in->p, in->p + in->at, (size_t)(in->n - in->at));
            in->base += in->at;
            in->n -= in->at;
            in->at = 0;
        }
        /* Lo justo para una línea larga, y otra vez poco cuando ya se ha pedido. */
        int64_t want = in->c - in->n < NX_CHUNK ? (in->n + NX_CHUNK) * 2 : !in->n && in->c > NX_CHUNK * 8 ? NX_CHUNK * 2 : in->c;
        if (want != in->c) {
            in->p = (char *)nx_get_more(in->p, (size_t)want);
            if (!in->p) nx_oom();
            in->c = want;
        }
        char *to = in->p + in->n;
        NX_OPEN_IN(data);
        got = nx_os_read(in->h, to, NX_CHUNK);
        NX_CLOSE_IN(data);
        if (got > 0) in->n += got;
        end = in->base + in->n;
    }
    NX_OPEN_IN(data);
    NX_OPEN_IN(turn);
    nx_hot_back();
    return got < 0 ? NX_CONSOLE_READ : end;
}
/* Pasa a `out` los `count` bytes desde `from`, y quita además los `skip` siguientes. 1: ya no están ahí, se los llevó otro hilo. */
static inline int64_t nx_console_take(nx_str *out, int64_t from, int64_t count, int64_t skip) {
    NxInput *in = nx_console_input();
    int64_t code = NX_GONE;
    NX_CLOSE_IN(data);
    if (in->base + in->at == from && count >= 0 && skip >= 0 && in->at + count + skip <= in->n) {
        nx_part part = {(uint8_t *)in->p + in->at, count};
        code = nx_text_add_bytes(out, part) ? 0 : NX_NOT_UTF8;
        in->at += count + skip;
    }
    NX_OPEN_IN(data);
    return code;
}
/* Cambia `out` por los siguientes bytes sin pedir, `most` como mucho: cuántos. Si no hay ninguno, `-1 - fin` de lo leído. */
static inline int64_t nx_console_take_bytes(nx_u8s *out, int64_t most) {
    NxInput *in = nx_console_input();
    NX_CLOSE_IN(data);
    int64_t count = in->n - in->at;
    if (count > most) count = most;
    int64_t got = -1 - (in->base + in->n);
    out->n = 0;
    if (count > 0) {
        nx_u8s_fit(out, count);
        memcpy(out->p, in->p + in->at, (size_t)count);
        in->at += count;
        out->n = got = count;
    }
    NX_OPEN_IN(data);
    return got;
}
/* El argumento `at`, con los bytes de un nombre. Falso si no hay tantos. */
static inline bool nx_cli_arg(int64_t at, nx_u8s *out) {
#ifdef _WIN32
    static wchar_t **wide;
    static int count;
    if (!wide) wide = CommandLineToArgvW(GetCommandLineW(), &count);
    if (!wide || at < 0 || at >= count - 1) return false;
    nx_name(wide[at + 1], (int64_t)wcslen(wide[at + 1]), out);
#else
    if (at < 0 || at >= nx_argc - 1) return false;
    int64_t n = (int64_t)strlen(nx_argv[at + 1]);
    nx_u8s_fit(out, n);
    if (n) memcpy(out->p, nx_argv[at + 1], (size_t)n);
    out->n = n;
#endif
    return true;
}
/* Nanosegundos desde un punto fijo cualquiera: solo sirve la diferencia. */
/* Un número distinto para cada arena. */
static inline int64_t nx_arena_tag(void) { static int64_t n; return NX_ADD(&n, 1); }
static inline int64_t nx_time_ticks(void) { return nx_clock(); }

/* ---- Archivos: una llamada al sistema cada función ----
   Una ruta llega con los bytes que tiene para el sistema. Lo demás (probar otra vez, juntar trozos, quitar el BOM, ordenar,
   apuntar el fallo) lo hace `std/fs.n`. */

/* Lista para el sistema, o NULL si no puede ser una ruta. */
static inline NxPathChar *nx_path(const nx_u8s *s) {
    if (!s->n || memchr(s->p, 0, (size_t)s->n)) return NULL;
    return nx_os_path((const char *)s->p, s->n);
}
/* 1 archivo, 2 carpeta; negativo si no se puede saber, porque no existe o no hay permiso. */
static inline int64_t nx_fs_kind(const nx_u8s *s, int64_t *size) {
    NxPathChar *path = nx_path(s);
    if (!path) return NX_BAD_PATH;
    int64_t kind = nx_os_kind(path, size);
    if (!kind) kind = nx_os_error();
    nx_free(path);
    return kind;
}
#define NX_ON_PATH(call) \
    NxPathChar *path = nx_path(s); \
    if (!path) return NX_BAD_PATH; \
    int64_t failed = call(path) ? 0 : nx_os_error(); \
    nx_free(path); \
    return failed;
static inline int64_t nx_fs_make_dir(const nx_u8s *s) { NX_ON_PATH(nx_os_make_dir) }
static inline int64_t nx_fs_remove(const nx_u8s *s) { NX_ON_PATH(nx_os_remove) }
static inline int64_t nx_fs_remove_dir(const nx_u8s *s) { NX_ON_PATH(nx_os_remove_dir) }
static inline int64_t nx_fs_move(const nx_u8s *from, const nx_u8s *to) {
    NxPathChar *a = nx_path(from), *b = nx_path(to);
    int64_t failed = !a || !b ? NX_BAD_PATH : nx_os_rename(a, b) ? 0 : nx_os_error();
    nx_free(a);
    nx_free(b);
    return failed;
}
static inline bool nx_fs_lock(const nx_u8s *s, bool lock) {
    NxPathChar *path = nx_path(s);
    bool changed = path && nx_os_lock(path, lock);
    nx_free(path);
    return changed;
}

/* La ruta entera, sin enlaces ni `..`, de algo que existe. */
static inline int64_t nx_fs_real(const nx_u8s *s, nx_u8s *out) {
    NxPathChar *path = nx_path(s);
    int64_t failed = path ? nx_os_real(path, out) : NX_BAD_PATH;
    nx_free(path);
    return failed;
}
/* Cuándo cambió, en nanosegundos desde 1970. */
static inline int64_t nx_fs_time(const nx_u8s *s, int64_t *nanos) {
    NxPathChar *path = nx_path(s);
    int64_t failed = path ? nx_os_time(path, nanos) : NX_BAD_PATH;
    nx_free(path);
    return failed;
}
/* Da a `to` los permisos de `from`. */
static inline int64_t nx_fs_rights(const nx_u8s *from, const nx_u8s *to) {
    NxPathChar *a = nx_path(from), *b = nx_path(to);
    int64_t failed = !a || !b ? NX_BAD_PATH : nx_os_rights(a, b) ? 0 : nx_os_error();
    nx_free(a);
    nx_free(b);
    return failed;
}

/* El número del recurso es el del sistema más uno: el 0 es «ninguno». */
static inline void nx_drop_RawFile(nx_res r) {
    if (!r.id) return;
    nx_untrack(r.id, nx_drop_RawFile);
    nx_os_close((NxHandle)(intptr_t)(r.id - 1));
}
/* `mode`: 0 leer, 1 escribir desde el principio, 2 añadir. */
static inline nx_res nx_file_open(const nx_u8s *s, int64_t mode, int64_t *code) {
    nx_res r = {0};
    NxPathChar *path = nx_path(s);
    *code = NX_BAD_PATH;
    if (!path) return r;
    NxHandle h = nx_os_open(path, mode);
    *code = h == NX_NO_HANDLE ? nx_os_error() : 0;
    nx_free(path);
    if (*code) return r;
    r.id = (int64_t)(intptr_t)h + 1;
    nx_track(r, nx_drop_RawFile);
    return r;
}
/* Deja en `out` lo que se lea de una vez, `most` bytes como mucho: cuántos, 0 al final o el fallo. */
static inline int64_t nx_file_read(const nx_res *r, int64_t most, nx_u8s *out) {
    if (!r->id) return NX_CLOSED;
    if (most < 1) most = 1;
    nx_u8s_fit(out, most);
    int64_t got = nx_os_read((NxHandle)(intptr_t)(r->id - 1), (char *)out->p, most);
    if (got < 0) return nx_os_error();
    out->n = got;
    return got;
}
/* Escribe desde `from` lo que el sistema admita de una vez: cuántos bytes, o el fallo. */
static inline int64_t nx_file_put(const nx_res *r, const char *p, int64_t n, int64_t from) {
    if (!r->id) return NX_CLOSED;
    if (from < 0 || from >= n) return 0;
    int64_t put = nx_os_write((NxHandle)(intptr_t)(r->id - 1), p + from, n - from);
    return put < 0 ? nx_os_error() : put;
}
static inline int64_t nx_file_write(const nx_res *r, nx_part bytes) { return nx_file_put(r, (const char *)bytes.p, bytes.n, 0); }
static inline int64_t nx_file_write_text(const nx_res *r, const nx_str *text, int64_t from) { return nx_file_put(r, nx_str_p(text), nx_str_n(text), from); }

static inline void nx_drop_RawDir(nx_res r) {
    if (!r.id) return;
    nx_untrack(r.id, nx_drop_RawDir);
    nx_os_leave((NxDir *)(intptr_t)r.id);
}
static inline nx_res nx_dir_open(const nx_u8s *s, int64_t *code) {
    nx_res r = {0};
    NxPathChar *path = nx_path(s);
    *code = NX_BAD_PATH;
    if (!path) return r;
    r.id = (int64_t)(intptr_t)nx_os_dir(path);
    *code = r.id ? 0 : nx_os_error();
    nx_free(path);
    if (r.id) nx_track(r, nx_drop_RawDir);
    return r;
}
/* 1 si deja un nombre en `out`, 0 al final o el fallo. */
static inline int64_t nx_dir_next(const nx_res *r, nx_u8s *out) { return r->id ? nx_os_entry((NxDir *)(intptr_t)r->id, out) : NX_CLOSED; }

/* ---- Recursos simulados: solo dejan constancia en la salida de errores ---- */
NX_OWN(static int64_t nx_mock_count;)
static inline void nx_mock_event(const char *what, const nx_res *r) {
    char b[96];
    int n = snprintf(b, sizeof b, "mock-resource:%s:%lld:%lld\n", what, (long long)r->id - 1, (long long)r->tag);
    nx_err_bytes(b, n);
}
static inline void nx_drop_MockResource(nx_res r) { nx_untrack(r.id, nx_drop_MockResource); nx_mock_event("close", &r); }
static inline void nx_drop_MockBlockingResource(nx_res r) { nx_drop_MockResource(r); }
static inline nx_res nx_mock_open(int64_t tag) {
    nx_res r = { NX_ADD(&nx_mock_count, 1), tag };
    nx_mock_event("open", &r);
    nx_track(r, nx_drop_MockResource);
    return r;
}
static inline nx_res nx_mock_blocking_open(int64_t tag) { return nx_mock_open(tag); }
static inline void nx_mock_inspect(const nx_res *r) { nx_mock_event("inspect", r); }
static inline nx_str nx_test_dir(void) {
    const char *path = getenv("NEXO_TEST_DIR");
    return path ? nx_str_new(path, (int64_t)strlen(path)) : nx_str_lit("");
}
static inline nx_str nx_mock_env(void) {
    const char *path = getenv("NEXO_MOCK_ENV");
    FILE *f = path ? fopen(path, "rb") : NULL;
    nx_sb b = {0};
    char part[4096];
    for (size_t got; f && (got = fread(part, 1, sizeof part, f)) > 0;) nx_sb_put(&b, part, (int64_t)got);
    if (f) fclose(f);
    return nx_sb_done(&b);
}
NX_OWN(static int64_t nx_mock_used[4];)
static inline int64_t nx_mock_next(int64_t queue) {
    return nx_mock_used[queue]++;
}
static inline int64_t nx_mock_id(const nx_res *r) { return r->id - 1; }
static inline void nx_mock_log(const nx_str *event) {
    nx_gate_close();
    nx_err_bytes(nx_str_p(event), nx_str_n(event));
    nx_err_bytes("\n", 1);
    nx_gate_open();
}

#endif
/* ---- Llamar a lo de fuera por su número (para el intérprete) ---- */
#define nx_vm_bytes(to,x) do{__typeof__(x) r_=x;memcpy(to,&r_,sizeof r_);}while(0)
static void nx_vm_cli_arg(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_cli_arg(*(int64_t*)(a+0),*(void**)(a+1));}
static void nx_vm_app_exit(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_exit(*(void**)(a+0),*(int64_t*)(a+1),*(bool*)(a+2));}
static void nx_vm_app_exit_status(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_exit_status(*(int64_t*)(a+0));}
static void nx_vm_console_write(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_write(*(void**)(a+0),*(bool*)(a+1));}
static void nx_vm_console_find(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_find(*(int64_t*)(a+0),*(int64_t*)(a+1),*(void**)(a+2),*(void**)(a+3));}
static void nx_vm_console_fill(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_fill(*(int64_t*)(a+0));}
static void nx_vm_console_take(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_take(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2),*(int64_t*)(a+3));}
static void nx_vm_console_terminal(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_console_terminal(*(int64_t*)(a+0));}
static void nx_vm_console_take_bytes(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_take_bytes(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_fs_kind(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_kind(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_make_dir(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_make_dir(*(void**)(a+0));}
static void nx_vm_fs_remove(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_remove(*(void**)(a+0));}
static void nx_vm_fs_remove_dir(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_remove_dir(*(void**)(a+0));}
static void nx_vm_fs_move(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_move(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_real(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_real(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_time(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_time(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_rights(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_fs_rights(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_fs_lock(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_fs_lock(*(void**)(a+0),*(bool*)(a+1));}
static void nx_vm_file_open(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_file_open(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2))) r=nx_file_open(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));memcpy(to,&r,sizeof r);}
static void nx_vm_file_read(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_read(*(void**)(a+0),*(int64_t*)(a+1),*(void**)(a+2));}
static void nx_vm_file_write(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_write(*(void**)(a+0),**(nx_part**)(a+1));}
static void nx_vm_file_write_text(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_file_write_text(*(void**)(a+0),*(void**)(a+1),*(int64_t*)(a+2));}
static void nx_vm_dir_open(void* to,int64_t* a){(void)to;(void)a;__typeof__(nx_dir_open(*(void**)(a+0),*(void**)(a+1))) r=nx_dir_open(*(void**)(a+0),*(void**)(a+1));memcpy(to,&r,sizeof r);}
static void nx_vm_dir_next(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_dir_next(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_f32_bits(void* to,int64_t* a){(void)to;(void)a;*(uint32_t*)to=nx_f32_bits(*(float*)(a+0));}
static void nx_vm_f32_of_bits(void* to,int64_t* a){(void)to;(void)a;*(float*)to=nx_f32_of_bits(*(uint32_t*)(a+0));}
static void nx_vm_u64_leading(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_u64_leading(*(uint64_t*)(a+0));}
static void nx_vm_u64_trailing(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_u64_trailing(*(uint64_t*)(a+0));}
static void nx_vm_u64_high(void* to,int64_t* a){(void)to;(void)a;*(uint64_t*)to=nx_u64_high(*(uint64_t*)(a+0),*(uint64_t*)(a+1));}
static void nx_vm_math_sqrt(void* to,int64_t* a){(void)to;(void)a;*(double*)to=nx_math_sqrt(*(double*)(a+0));}
static void nx_vm_time_ticks(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_time_ticks();}
static void nx_vm_text_byte_at(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_byte_at(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_text_room(void* to,int64_t* a){(void)to;(void)a;nx_text_room(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_text_held(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_held(*(void**)(a+0));}
static void nx_vm_text_slice(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_text_slice(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2));}
static void nx_vm_f64_bits(void* to,int64_t* a){(void)to;(void)a;*(uint64_t*)to=nx_f64_bits(*(double*)(a+0));}
static void nx_vm_f64_of_bits(void* to,int64_t* a){(void)to;(void)a;*(double*)to=nx_f64_of_bits(*(uint64_t*)(a+0));}
static void nx_vm_text_word_at(void* to,int64_t* a){(void)to;(void)a;*(uint64_t*)to=nx_text_word_at(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_text_byte_len(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_byte_len(*(void**)(a+0));}
static void nx_vm_text_find_byte(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_text_find_byte(*(void**)(a+0),*(int64_t*)(a+1),*(int64_t*)(a+2),*(int64_t*)(a+3));}
static void nx_vm_text_append(void* to,int64_t* a){(void)to;(void)a;nx_text_append(*(void**)(a+0),*(void**)(a+1));}
static void nx_vm_text_to_bytes(void* to,int64_t* a){(void)to;(void)a;nx_vm_bytes(to,nx_text_to_bytes(*(void**)(a+0)));}
static void nx_vm_text_add_bytes(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_text_add_bytes(*(void**)(a+0),**(nx_part**)(a+1));}
static void nx_vm_bytes_append(void* to,int64_t* a){(void)to;(void)a;nx_bytes_append(*(void**)(a+0),*(void**)(a+1),*(int64_t*)(a+2),*(int64_t*)(a+3));}
static void nx_vm_app_note(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_note(*(void**)(a+0),*(int64_t*)(a+1));}
static void nx_vm_app_last(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_app_last();}
static void nx_vm_app_detail(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_app_detail();}
static void nx_vm_console_write_error(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_console_write_error(*(void**)(a+0));}
static void nx_vm_system_windows(void* to,int64_t* a){(void)to;(void)a;*(bool*)to=nx_system_windows();}
static void nx_vm_mock_env(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_mock_env();}
static void nx_vm_mock_next(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_mock_next(*(int64_t*)(a+0));}
static void nx_vm_mock_id(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_mock_id(*(void**)(a+0));}
static void nx_vm_mock_log(void* to,int64_t* a){(void)to;(void)a;nx_mock_log(*(void**)(a+0));}
static void nx_vm_test_dir(void* to,int64_t* a){(void)to;(void)a;*(nx_str*)to=nx_test_dir();}
static void nx_vm_time_unix_millis(void* to,int64_t* a){(void)to;(void)a;*(int64_t*)to=nx_time_unix_millis();}
static const struct{const char* name;void(*run)(void*,int64_t*);} nx_vm_all[]={
{"cli_arg",nx_vm_cli_arg},
{"app_exit",nx_vm_app_exit},
{"app_exit_status",nx_vm_app_exit_status},
{"console_write",nx_vm_console_write},
{"console_find",nx_vm_console_find},
{"console_fill",nx_vm_console_fill},
{"console_take",nx_vm_console_take},
{"console_terminal",nx_vm_console_terminal},
{"console_take_bytes",nx_vm_console_take_bytes},
{"fs_kind",nx_vm_fs_kind},
{"fs_make_dir",nx_vm_fs_make_dir},
{"fs_remove",nx_vm_fs_remove},
{"fs_remove_dir",nx_vm_fs_remove_dir},
{"fs_move",nx_vm_fs_move},
{"fs_real",nx_vm_fs_real},
{"fs_time",nx_vm_fs_time},
{"fs_rights",nx_vm_fs_rights},
{"fs_lock",nx_vm_fs_lock},
{"file_open",nx_vm_file_open},
{"file_read",nx_vm_file_read},
{"file_write",nx_vm_file_write},
{"file_write_text",nx_vm_file_write_text},
{"dir_open",nx_vm_dir_open},
{"dir_next",nx_vm_dir_next},
{"f32_bits",nx_vm_f32_bits},
{"f32_of_bits",nx_vm_f32_of_bits},
{"u64_leading",nx_vm_u64_leading},
{"u64_trailing",nx_vm_u64_trailing},
{"u64_high",nx_vm_u64_high},
{"math_sqrt",nx_vm_math_sqrt},
{"time_ticks",nx_vm_time_ticks},
{"text_byte_at",nx_vm_text_byte_at},
{"text_room",nx_vm_text_room},
{"text_held",nx_vm_text_held},
{"text_slice",nx_vm_text_slice},
{"f64_bits",nx_vm_f64_bits},
{"f64_of_bits",nx_vm_f64_of_bits},
{"text_word_at",nx_vm_text_word_at},
{"text_byte_len",nx_vm_text_byte_len},
{"text_find_byte",nx_vm_text_find_byte},
{"text_append",nx_vm_text_append},
{"text_to_bytes",nx_vm_text_to_bytes},
{"text_add_bytes",nx_vm_text_add_bytes},
{"bytes_append",nx_vm_bytes_append},
{"app_note",nx_vm_app_note},
{"app_last",nx_vm_app_last},
{"app_detail",nx_vm_app_detail},
{"console_write_error",nx_vm_console_write_error},
{"system_windows",nx_vm_system_windows},
{"mock_env",nx_vm_mock_env},
{"mock_next",nx_vm_mock_next},
{"mock_id",nx_vm_mock_id},
{"mock_log",nx_vm_mock_log},
{"test_dir",nx_vm_test_dir},
{"time_unix_millis",nx_vm_time_unix_millis},
{0,0}};
static int64_t nx_spot_find(const nx_str* s){int64_t i;for(i=0;nx_vm_all[i].name;i++)if((int64_t)strlen(nx_vm_all[i].name)==nx_str_n(s)&&!memcmp(nx_vm_all[i].name,nx_str_p(s),(size_t)nx_str_n(s)))return i;return -1;}
static void nx_spot_call(int64_t i,int64_t to,int64_t a){nx_vm_all[i].run((void*)(intptr_t)to,(int64_t*)(intptr_t)a);}
