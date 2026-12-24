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
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>
#endif
#include <stdbool.h>

enum {
    NX_END = 1,
    NX_APP = -1,
    NX_EXIT = -9300,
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

/* ---- Errores ---- */

/* Último fallo con su ruta o mensaje, por si Main lo devuelve. */
typedef struct { int64_t code; nx_str detail; } nx_note_s;
static NX_LOCAL nx_note_s nx_last;

/* ---- Rutas que no son texto ----
   Un nombre de archivo puede no ser Unicode. Dentro de la biblioteca viaja como texto con marcas: un NUL, que ninguna
   ruta puede llevar, y detrás lo que no se pudo leer. En Linux y macOS, un byte (`\0ff`); en Windows, media pareja de
   UTF-16 (`\0ud800`). Un `String` del programa nunca las lleva: `std/fs.n` y `std/cli.n` las quitan o lo rechazan. */

/* Cuánto ocupa la marca que empieza en p, o 0 si no lo es. */
static inline int nx_path_mark(const char *p, int64_t left, uint32_t *what) {
#ifdef _WIN32
    int from = 2, n = 6;
    if (left < n || p[0] || p[1] != 'u') return 0;
#else
    int from = 1, n = 3;
    if (left < n || p[0]) return 0;
#endif
    *what = 0;
    for (int i = from; i < n; i++) {
        char c = p[i];
        if (!(c >= '0' && c <= '9') && !(c >= 'a' && c <= 'f')) return 0;
        *what = *what << 4 | (uint32_t)(c <= '9' ? c - '0' : c - 'a' + 10);
    }
#ifdef _WIN32
    return *what >= 0xD800 && *what < 0xE000 ? n : 0;
#else
    return *what >= 0x80 ? n : 0;
#endif
}
/* Un nombre que da el sistema, con sus marcas. */
#ifdef _WIN32
static inline nx_str nx_mark_name(const wchar_t *p, int64_t n) {
    nx_sb b = {0};
    for (int64_t i = 0; i < n; i++) {
        uint32_t c = p[i];
        if (c >= 0xD800 && c < 0xDC00 && i + 1 < n && p[i + 1] >= 0xDC00 && p[i + 1] < 0xE000) nx_sb_scalar(&b, 0x10000 + ((c - 0xD800) << 10 | (uint32_t)(p[++i] - 0xDC00)));
        else if (c >= 0xD800 && c < 0xE000) {
            char mark[8];
            snprintf(mark + 1, sizeof mark - 1, "u%04x", (unsigned)c);
            mark[0] = 0;
            nx_sb_put(&b, mark, 6);
        } else nx_sb_scalar(&b, c);
    }
    return nx_sb_done(&b);
}
#else
static inline nx_str nx_mark_name(const char *p, int64_t n) {
    nx_sb b = {0};
    for (int64_t at = 0; at < n;) {
        int step = nx_utf8_step((const unsigned char *)p + at, n - at);
        if (step) { nx_sb_put(&b, p + at, step); at += step; continue; }
        char mark[4];
        snprintf(mark + 1, sizeof mark - 1, "%02x", (unsigned)(unsigned char)p[at++]);
        mark[0] = 0;
        nx_sb_put(&b, mark, 3);
    }
    return nx_sb_done(&b);
}
#endif
/* ¿Es un texto corriente, sin marcas? */
static inline bool nx_path_plain(const nx_str *s) { return !s->n || !memchr(s->p, 0, (size_t)s->n); }
/* Para leerlo una persona: cada marca es U+FFFD o, si `exact`, lo que lleva. */
static inline nx_str nx_path_text(const nx_str *s, bool exact) {
    nx_sb b = {0};
    for (int64_t at = 0; at < s->n;) {
        uint32_t what = 0;
        int step = nx_path_mark(s->p + at, s->n - at, &what);
        if (!step) { nx_sb_put(&b, s->p + at, 1); at++; continue; }
        char shown[16];
        if (exact) nx_sb_put(&b, shown, snprintf(shown, sizeof shown, step == 3 ? "\\x%02x" : "\\u{%04x}", (unsigned)what));
        else nx_sb_scalar(&b, 0xFFFD);
        at += step;
    }
    return nx_sb_done(&b);
}
/* Dónde empieza la última parte de una ruta. */
static inline int64_t nx_path_name(const nx_str *s) {
    int64_t at = s->n;
    while (at > 0 && s->p[at - 1] != '/'
#ifdef _WIN32
        && s->p[at - 1] != '\\' && !(at == 2 && s->p[1] == ':')
#endif
    ) at--;
    return at;
}
/* Los bytes que tiene para el sistema; en Windows, los de UTF-8 con las medias parejas como si fueran un carácter. */
static inline nx_u8s nx_path_bytes(const nx_str *s) {
    nx_u8s out = {0};
    if (!s->n) return out;
    out.p = (uint8_t *)nx_alloc((size_t)s->n);
    out.c = s->n;
    for (int64_t at = 0; at < s->n;) {
        uint32_t what = 0;
        int step = nx_path_mark(s->p + at, s->n - at, &what);
        if (step == 3) out.p[out.n++] = (uint8_t)what;
        else if (step) { out.p[out.n++] = (uint8_t)(0xE0 | what >> 12); out.p[out.n++] = (uint8_t)(0x80 | (what >> 6 & 63)); out.p[out.n++] = (uint8_t)(0x80 | (what & 63)); }
        else out.p[out.n++] = (uint8_t)s->p[at];
        at += step ? step : 1;
    }
    return out;
}
/* Al revés. Vacío si no pueden ser una ruta: sin bytes, con un NUL o, en Windows, con algo que no sale de UTF-16. */
static inline nx_str nx_path_of(const nx_u8s *bytes) {
    nx_str none = {0};
    const char *p = (const char *)bytes->p;
    int64_t n = bytes->n;
    if (!n || memchr(p, 0, (size_t)n)) return none;
#ifdef _WIN32
    wchar_t *wide = (wchar_t *)nx_alloc((size_t)n * sizeof *wide);
    int64_t w = 0;
    for (int64_t at = 0; at < n;) {
        if (nx_utf8_step((const unsigned char *)p + at, n - at)) {
            uint32_t c = nx_scalar(p, &at);
            if (c >= 0x10000) { wide[w++] = (wchar_t)(0xD800 + ((c - 0x10000) >> 10)); wide[w++] = (wchar_t)(0xDC00 + ((c - 0x10000) & 0x3FF)); }
            else wide[w++] = (wchar_t)c;
        } else if (n - at >= 3 && (uint8_t)p[at] == 0xED && (uint8_t)p[at + 1] >= 0xA0 && (uint8_t)p[at + 1] < 0xC0 && ((uint8_t)p[at + 2] & 0xC0) == 0x80) {
            wide[w++] = (wchar_t)(0xD000 | ((uint32_t)p[at + 1] & 63) << 6 | ((uint32_t)p[at + 2] & 63));
            at += 3;
        } else { nx_free(wide); return none; }
    }
    nx_str out = nx_mark_name(wide, w);
    nx_free(wide);
    return out;
#else
    return nx_mark_name(p, n);
#endif
}

static inline int64_t nx_note(const nx_str *detail, int64_t failed) {
    if (failed) {
        nx_str_drop(&nx_last.detail);
        nx_last.detail = nx_str_copy(detail);
        nx_last.code = failed;
    }
    return failed;
}
static inline const char *nx_error_text(int64_t code) {
    switch (code) {
    case NX_APP: return "error del programa";
    case 30: return "el número no cabe en su tipo";
    case NX_CONSOLE_READ: return "no se pudo leer de la consola";
    case NX_CONSOLE_WRITE: return "no se pudo escribir en la consola";
    case NX_PARSE_SYNTAX: return "el texto no es un número";
    case NX_PARSE_RANGE: return "el número no cabe en su tipo";
    case -9110: return "el corte se sale del texto";
    case -9111: return "el corte parte un carácter";
    case NX_NOT_UTF8: return "el contenido no es texto UTF-8";
    case NX_NOT_FOUND: return "no existe el archivo o la carpeta";
    case NX_DENIED: return "no hay permiso";
    case NX_EXISTS: return "ya existe";
    case NX_IS_DIR: return "es una carpeta, no un archivo";
    case NX_NOT_DIR: return "no es una carpeta";
    case NX_BAD_PATH: return "la ruta no es válida";
    case NX_DISK_FULL: return "no queda espacio en el disco";
    case NX_NOT_EMPTY: return "la carpeta no está vacía";
    case NX_IN_USE: return "otro programa está usando el archivo";
    case -9211: return "en la carpeta hay un nombre que no es texto Unicode; `fs.Path.New(carpeta)?.ListDir()?` los da todos";
    case NX_CLOSED: return "el archivo está cerrado o abierto para otra cosa";
    case NX_OTHER_FILE: return "falló la operación de archivo";
    case NX_EXIT: return "el programa termina con su propio código";
    case -9301: return "falta un argumento";
    case -9401: return "JSON mal escrito";
    case -9701: return "el registro está lleno";
    case -9402: return "JSON no admite números infinitos ni NaN";
    case -9403: return "demasiadas listas u objetos anidados";
    case -9404: return "el JSON no encaja en el tipo que se pide";
    case -9405: return "el JSON es demasiado grande";
    case -9501: return "la dirección tiene que ser `equipo:puerto`";
    case -9502: return "no se encuentra el equipo";
    case -9503: return "nadie atiende en esa dirección";
    case -9504: return "se agotó el tiempo de espera";
    case -9505: return "la conexión se cortó";
    case -9506: return "el puerto ya está en uso";
    case -9507: return "lo recibido pasa del tamaño permitido";
    case -9508: return "el sistema no deja usar esa dirección";
    case -9509: return "la dirección no es de este equipo";
    case -9510: return "no hay camino hasta el equipo";
    case -9511: return "las pruebas no usan la red; ábrela con `nexo test --net`";
    case -9520: return "no se encuentra el cifrado del sistema; en Linux hace falta OpenSSL (`libssl.so.3`)";
    case -9521: return "el certificado del servidor ha caducado o aún no vale";
    case -9522: return "el certificado es de otro equipo, no de este";
    case -9523: return "nadie de confianza firma el certificado del servidor";
    case -9524: return "el certificado del servidor no vale";
    case -9525: return "no hay acuerdo para cifrar la conexión: el otro lado no habla TLS 1.2 o 1.3, o la ha rechazado";
    case -9526: return "el certificado o su clave no valen, o no van juntos";
    case -9527: return "las autoridades de confianza no valen";
    case -9599: return "falló la red";
    case -9601: return "HTTP mal escrito";
    case -9602: return "la URL tiene que ser como `https://equipo/ruta`";
    case -9604: return "encabezado no válido";
    case -9605: return "demasiados encabezados";
    case -9801: return "el canal está cerrado";
    default: return NULL;
    }
}
static inline nx_str nx_app_describe(int64_t code) {
    const char *text = nx_error_text(code);
    nx_sb b = {0};
    if (text) return nx_str_lit(text);
    nx_sb_cstr(&b, "error ");
    nx_sb_i64(&b, code);
    return nx_sb_done(&b);
}
/* Lo que sigue a `error: ` cuando Main devuelve Err(code). */
static inline nx_str nx_app_report(int64_t code) {
    const char *text = nx_error_text(code);
    bool detail = code && nx_last.code == code;
    nx_sb b = {0};
    if (detail && (code == NX_APP || code == NX_EXIT)) return nx_str_copy(&nx_last.detail);
    if (!text) { nx_sb_i64(&b, code); return nx_sb_done(&b); }
    nx_sb_cstr(&b, text);
    if (detail) { nx_sb_cstr(&b, ": "); nx_sb_put(&b, nx_last.detail.p, nx_last.detail.n); }
    nx_sb_cstr(&b, " (");
    nx_sb_i64(&b, code);
    nx_sb_cstr(&b, ")");
    return nx_sb_done(&b);
}
static inline int64_t nx_app_fail(const nx_str *message) { return nx_note(message, NX_APP); }
static inline int64_t nx_app_note(const nx_str *message, int64_t code) { return nx_note(message, code); }
/* `cli.Exit`: el código de salida y si el mensaje va a la salida normal. */
typedef struct { int64_t status; bool out; } nx_exit_s;
static NX_LOCAL nx_exit_s nx_exit = {1, false};
/* Ctrl+C y la señal de terminar. 1: desde ahora avisa; 0: vuelve a cerrar el programa; 2: ¿lo han pedido?
 * La segunda vez cierra sin esperar. */
#ifdef NX_USE_app_interrupt
#include <signal.h>
static volatile sig_atomic_t nx_asked;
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
static inline bool nx_boundary(const nx_str *s, int64_t at) {
    int64_t n = s->n;
    return at == 0 || at == n || (at > 0 && at < n && (s->p[at] & 0xC0) != 0x80);
}
static inline int64_t nx_text_byte_len(const nx_str *s) { return s->n; }
static inline int64_t nx_text_byte_at(const nx_str *s, int64_t at) {
    return (uint64_t)at < (uint64_t)s->n ? (unsigned char)s->p[at] : -1;
}
static inline int64_t nx_text_find_byte(const nx_str *s, int64_t byte, int64_t from) {
    const char *hit = from >= 0 && from < s->n ? (const char *)memchr(s->p + from, (int)byte, (size_t)(s->n - from)) : NULL;
    return hit ? hit - s->p : -1;
}
static inline int64_t nx_text_scalar_len(const nx_str *s) {
    int64_t count = 0;
    for (int64_t i = 0; i < s->n; i++) count += (s->p[i] & 0xC0) != 0x80;
    return count;
}
static inline bool nx_text_is_boundary(const nx_str *s, int64_t at) { return nx_boundary(s, at); }
static inline nx_str nx_text_slice(const nx_str *s, int64_t start, int64_t end) {
    if (start < 0 || end < start || !nx_boundary(s, start) || !nx_boundary(s, end)) return nx_str_lit("");
    return nx_str_slice(s, start, end - start);
}
static inline int64_t nx_text_find(const nx_str *s, const nx_str *part, int64_t from) {
    if (from < 0 || !nx_boundary(s, from)) return -1;
    return nx_find_bytes(s->p, s->n, part->p, part->n, from);
}
static inline int64_t nx_text_find_last(const nx_str *s, const nx_str *part) {
    int64_t m = part->n;
    for (int64_t at = s->n - m; at >= 0; at--)
        if (memcmp(s->p + at, part->p, (size_t)m) == 0) return at;
    return -1;
}
static inline bool nx_text_starts_with(const nx_str *s, const nx_str *part) {
    int64_t m = part->n;
    return s->n >= m && memcmp(s->p, part->p, (size_t)m) == 0;
}
static inline bool nx_text_ends_with(const nx_str *s, const nx_str *part) {
    int64_t n = s->n, m = part->n;
    return n >= m && memcmp(s->p + n - m, part->p, (size_t)m) == 0;
}
/* Añadir en un bucle no recopia: se aprovecha el sitio que le sobra al búfer. */
static inline void nx_text_append(nx_str *s, const nx_str *other) {
    nx_strbuf *b = s->b;
    const nx_str *both[2] = {s, other};
    if (b && s->p + s->n == b->data + b->used && b->cap - b->used >= other->n) {
        if (other->n) memcpy(b->data + b->used, other->p, (size_t)other->n);
        b->used += other->n;
        s->n += other->n;
    } else nx_put_str(s, nx_str_concat(2, both));
}
/* Sitio para esos bytes más, si no lo hay ya. */
static inline void nx_text_room(nx_str *s, int64_t bytes) {
    nx_strbuf *b = s->b;
    if (b && s->p + s->n == b->data + b->used && b->cap - b->used >= bytes) return;
    if (bytes > INT64_MAX / 4 - s->n) nx_oom();
    b = nx_strbuf_new(s->n + bytes);
    if (s->n) memcpy(b->data, s->p, (size_t)s->n);
    b->used = s->n;
    nx_str_drop(s);
    s->p = b->data;
    s->b = b;
}
static inline nx_str nx_text_trim_start(const nx_str *s) {
    const char *p = s->p;
    int64_t n = s->n, at = 0;
    while (at < n) {
        int64_t next = at;
        if (!nx_space(nx_scalar(p, &next))) break;
        at = next;
    }
    return nx_str_slice(s, at, n - at);
}
static inline nx_str nx_text_trim_end(const nx_str *s) {
    const char *p = s->p;
    int64_t n = s->n;
    while (n > 0) {
        int64_t at = n - 1, next;
        while ((p[at] & 0xC0) == 0x80) at--;
        next = at;
        if (!nx_space(nx_scalar(p, &next))) break;
        n = at;
    }
    return nx_str_slice(s, 0, n);
}
static inline nx_strs nx_text_words(const nx_str *s) {
    nx_strs out = {0};
    const char *p = s->p;
    int64_t n = s->n, at = 0, start = -1;
    while (at < n) {
        int64_t here = at;
        if (nx_space(nx_scalar(p, &at))) {
            if (start >= 0) nx_strs_push(&out, nx_str_slice(s, start, here - start));
            start = -1;
        } else if (start < 0) start = here;
    }
    if (start >= 0) nx_strs_push(&out, nx_str_slice(s, start, n - start));
    return out;
}
static inline nx_strs nx_text_lines(const nx_str *s) {
    nx_strs out = {0};
    const char *p = s->p;
    int64_t n = s->n, start = 0;
    while (start < n) {
        const char *hit = (const char *)memchr(p + start, '\n', (size_t)(n - start));
        int64_t end = hit ? hit - p : n, cut = end;
        if (cut > start && p[cut - 1] == '\r') cut--;
        nx_strs_push(&out, nx_str_slice(s, start, cut - start));
        start = end + 1;
    }
    return out;
}
static inline nx_strs nx_text_split(const nx_str *s, const nx_str *separator) {
    nx_strs out = {0};
    const char *p = s->p;
    int64_t n = s->n, m = separator->n, start = 0, hit;
    while (m && (hit = nx_find_bytes(p, n, separator->p, m, start)) >= 0) {
        nx_strs_push(&out, nx_str_slice(s, start, hit - start));
        start = hit + m;
    }
    nx_strs_push(&out, nx_str_slice(s, start, n - start));
    return out;
}
static inline nx_str nx_text_join(const nx_strs *parts, const nx_str *separator) {
    nx_sb b = {0};
    for (int64_t i = 0; i < parts->n; i++) {
        if (i) nx_sb_put(&b, separator->p, separator->n);
        nx_sb_put(&b, parts->p[i].p, parts->p[i].n);
    }
    return nx_sb_done(&b);
}
static inline nx_str nx_text_replace(const nx_str *s, const nx_str *from, const nx_str *to) {
    nx_sb b = {0};
    const char *p = s->p;
    int64_t n = s->n, m = from->n, start = 0, hit;
    while (m && (hit = nx_find_bytes(p, n, from->p, m, start)) >= 0) {
        nx_sb_put(&b, p + start, hit - start);
        nx_sb_put(&b, to->p, to->n);
        start = hit + m;
    }
    nx_sb_put(&b, p + start, n - start);
    return nx_sb_done(&b);
}
static inline nx_str nx_text_repeat(const nx_str *s, int64_t count) {
    nx_sb b = {0};
    int64_t n = s->n;
    if (count <= 0 || n == 0) return nx_str_lit("");
    if (count > INT64_MAX / 4 / n) nx_oom();
    nx_sb_room(&b, n * count);
    while (count-- > 0) nx_sb_put(&b, s->p, n);
    return nx_sb_done(&b);
}
static inline nx_str nx_text_map(const nx_str *s, uint32_t (*change)(uint32_t)) {
    nx_sb b = {0};
    for (int64_t at = 0; at < s->n;) nx_sb_scalar(&b, change(nx_scalar(s->p, &at)));
    return nx_sb_done(&b);
}
static inline nx_str nx_text_upper(const nx_str *s) { return nx_text_map(s, nx_upper); }
static inline nx_str nx_text_lower(const nx_str *s) { return nx_text_map(s, nx_lower); }
static inline nx_i64s nx_text_scalars(const nx_str *s) {
    nx_i64s out = {0};
    for (int64_t at = 0; at < s->n;) nx_i64s_push(&out, (int64_t)nx_scalar(s->p, &at));
    return out;
}
#ifdef NX_USE_text_graphemes
/* Clases: 0 suelto, 1 CR, 2 LF, 3 control, 4 se une a lo anterior, 5 ZWJ, 6 mitad de una bandera, 7 se une a lo que sigue,
 * 8 se une a lo anterior con espacio propio, 9 a 11 coreano (L, V, T), 12 dibujo, 13 consonante índica, 14 enlace entre
 * consonantes de la clase 4, 15 ZWNJ, 16 a 18 enlaces de las clases 7, 8 y 0, 19 y 20 sílaba coreana LV y LVT. */
static inline int nx_grapheme_class(uint32_t c) {
    size_t low = 0, high = sizeof nx_grapheme_table / sizeof *nx_grapheme_table;
    if (c >= 0xAC00 && c <= 0xD7A3) return (c - 0xAC00) % 28 ? 20 : 19;
    while (high - low > 1) {
        size_t half = low + (high - low) / 2;
        if (nx_grapheme_table[half] >> 5 <= c) low = half; else high = half;
    }
    return (int)(nx_grapheme_table[low] & 31);
}
static inline nx_strs nx_text_graphemes(const nx_str *s) {
    nx_strs out = {0};
    int64_t at = 0, start = 0;
    int before = 0;
    /* Banderas: cuántas mitades van. Dibujo: 1 tras él, 2 tras un ZWJ que lo sigue. Enlace: queda uno abierto. */
    int flags = 0, picture = 0;
    bool link = false;
    while (at < s->n) {
        int64_t here = at;
        int k = nx_grapheme_class(nx_scalar(s->p, &at));
        bool extend = k == 4 || k == 5 || k == 14 || k == 15, join;
        if (here == 0) join = true;
        else if (before == 1 && k == 2) join = true;
        else if ((before >= 1 && before <= 3) || (k >= 1 && k <= 3)) join = false;
        else if (before == 9 && (k == 9 || k == 10 || k == 19 || k == 20)) join = true;
        else if ((before == 10 || before == 19) && (k == 10 || k == 11)) join = true;
        else if ((before == 11 || before == 20) && k == 11) join = true;
        else join = extend || k == 8 || k == 17 || before == 7 || before == 16 || (k == 13 && link)
            || (k == 12 && picture == 2) || (k == 6 && flags % 2);
        if (!join) {
            nx_strs_push(&out, nx_str_slice(s, start, here - start));
            start = here;
        }
        flags = k == 6 ? flags + 1 : 0;
        picture = k == 12 ? 1 : k == 5 && picture == 1 ? 2 : extend && picture == 1 ? 1 : 0;
        link = k == 14 || (k >= 16 && k <= 18) || (link && (k == 4 || k == 5));
        before = k;
    }
    if (s->n) nx_strs_push(&out, nx_str_slice(s, start, s->n - start));
    return out;
}
#endif
static inline int64_t nx_text_read(nx_sb *b, bool mark, nx_str *out);
static inline int64_t nx_text_from_scalars(const nx_i64s *codes, nx_str *out) {
    nx_sb b = {0};
    for (int64_t i = 0; i < codes->n; i++) {
        int64_t c = codes->p[i];
        if (c < 0 || c > 0x10FFFF || (c >= 0xD800 && c <= 0xDFFF)) { nx_free(b.b); return NX_NOT_UTF8; }
        nx_sb_scalar(&b, (uint32_t)c);
    }
    nx_put_str(out, nx_sb_done(&b));
    return 0;
}
static inline int64_t nx_text_from_bytes(const nx_i64s *bytes, nx_str *out) {
    nx_sb b = {0};
    char *p = nx_sb_room(&b, bytes->n);
    for (int64_t i = 0; i < bytes->n; i++) {
        if (bytes->p[i] < 0 || bytes->p[i] > 255) { nx_free(b.b); return NX_NOT_UTF8; }
        p[i] = (char)bytes->p[i];
    }
    b.b->used = bytes->n;
    return nx_text_read(&b, false, out);
}
static inline nx_u8s nx_text_to_bytes(const nx_str *s) {
    nx_u8s out = {0};
    if (s->n) {
        out.p = (uint8_t *)nx_alloc((size_t)s->n);
        memcpy(out.p, s->p, (size_t)s->n);
        out.n = out.c = s->n;
    }
    return out;
}
static inline int64_t nx_text_of_bytes(const nx_u8s *bytes, nx_str *out) {
    nx_sb b = {0};
    if (bytes->n) nx_sb_put(&b, (const char *)bytes->p, bytes->n);
    return nx_text_read(&b, false, out);
}

/* ---- Números ---- */

static inline int64_t nx_parse_i64(const nx_str *s, int64_t *out) {
    const char *p = s->p;
    int64_t n = s->n, at = n > 0 && p[0] == '-';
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
static inline int64_t nx_parse_f64(const nx_str *s, double *out) {
    const char *p = s->p;
    int64_t n = s->n, at = n > 0 && p[0] == '-';
    bool good = nx_digits(p, n, &at);
    if (good && at < n && p[at] == '.') { at++; good = nx_digits(p, n, &at); }
    if (good && at < n && (p[at] == 'e' || p[at] == 'E')) {
        at++;
        if (at < n && (p[at] == '+' || p[at] == '-')) at++;
        good = nx_digits(p, n, &at);
    }
    if (!good || at != n) return NX_PARSE_SYNTAX;
    /* Sin reservar memoria: se quitan los ceros de delante y, si aún es larguísimo, los dígitos a
       partir del 800, que solo cuentan para saber si hay algo detrás (un double exacto tiene 767). */
    char z[840];
    int64_t i, k = 0, digits = 0, shift = 0, ex = 0;
    bool point = false, rest = false, minus = false;
    if (p[0] == '-') z[k++] = '-';
    for (i = p[0] == '-'; i < n && p[i] != 'e' && p[i] != 'E'; i++) {
        if (p[i] == '.') { point = true; continue; }
        if (p[i] == '0' && !digits) { shift -= point; continue; }
        if (digits < 800) { z[k++] = p[i]; digits++; shift -= point; } else { rest |= p[i] != '0'; shift += !point; }
    }
    if (!digits) z[k++] = '0';
    if (rest) { z[k++] = '1'; shift--; }
    if (i < n) {
        i++;
        if (p[i] == '+' || p[i] == '-') minus = p[i++] == '-';
        for (; i < n; i++) if (ex < INT64_MAX / 100) ex = ex * 10 + (p[i] - '0');
    }
    snprintf(z + k, 24, "e%lld", (long long)((minus ? -ex : ex) + shift));
    double value = strtod(z, NULL);
    if (!isfinite(value)) return NX_PARSE_RANGE;
    *out = value;
    return 0;
}
static inline nx_str nx_text_fixed(double value, int64_t decimals) {
    char buffer[400];
    if (isnan(value)) return nx_str_new("NaN", 3);
    int n = snprintf(buffer, sizeof buffer, "%.*f", (int)(decimals < 0 ? 0 : decimals > 17 ? 17 : decimals), value);
    return nx_str_new(buffer, n);
}
static inline uint64_t nx_f64_bits(double x) { uint64_t bits; memcpy(&bits, &x, 8); return bits; }
static inline double nx_f64_of_bits(uint64_t bits) { double x; memcpy(&x, &bits, 8); return x; }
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
    if (n > INT32_MAX / 2) nx_oom();
    /* Nunca hay más unidades que bytes. */
    wchar_t *out = (wchar_t *)nx_alloc(((size_t)n + (size_t)extra + 1) * sizeof *out);
    int64_t w = 0;
    for (int64_t at = 0; at < n;) {
        uint32_t unit = 0;
        int step = nx_path_mark(p + at, n - at, &unit);
        if (step) { out[w++] = (wchar_t)unit; at += step; continue; }
        const char *end = (const char *)memchr(p + at + 1, 0, (size_t)(n - at - 1));
        int64_t m = end ? end - p - at : n - at;
        w += MultiByteToWideChar(CP_UTF8, 0, p + at, (int)m, out + w, (int)(n - w));
        at += m;
    }
    out[w] = 0;
    return out;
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
static inline int64_t nx_os_list(wchar_t *path, nx_strs *out) {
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
        nx_strs_push(out, nx_mark_name(name, (int64_t)wcslen(name)));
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
    char *out = (char *)nx_alloc((size_t)n + 1);
    int64_t m = 0;
    for (int64_t at = 0; at < n;) {
        uint32_t byte = 0;
        int step = nx_path_mark(p + at, n - at, &byte);
        out[m++] = step ? (char)byte : p[at];
        at += step ? step : 1;
    }
    out[m] = 0;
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
static inline int64_t nx_os_list(char *path, nx_strs *out) {
    DIR *d = opendir(path);
    if (!d) return nx_os_error();
    int64_t result = 0;
    for (;;) {
        errno = 0;
        struct dirent *e = readdir(d);
        if (!e) { if (errno) result = nx_os_error(); break; }
        if (strcmp(e->d_name, ".") == 0 || strcmp(e->d_name, "..") == 0) continue;
        nx_strs_push(out, nx_mark_name(e->d_name, (int64_t)strlen(e->d_name)));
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

/* Texto leído del sistema: quita la marca BOM si toca y comprueba el UTF-8. Consume b. */
static inline int64_t nx_text_read(nx_sb *b, bool mark, nx_str *out) {
    nx_str all = nx_sb_done(b);
    int64_t skip = mark && nx_mark(all.p, all.n) ? 3 : 0;
    bool good = nx_utf8_valid(all.p + skip, all.n - skip);
    if (good) nx_put_str(out, nx_str_slice(&all, skip, all.n - skip));
    nx_str_drop(&all);
    return good ? 0 : NX_NOT_UTF8;
}
static inline int64_t nx_next_line(NxFile *f, nx_str *out, int64_t on_failure) {
    nx_sb b = {0};
    bool any = false, done = false, mark = !f->started;
    while (!done) {
        if (f->at == f->n) {
            f->at = 0;
            f->n = nx_os_read(f->h, f->p, NX_CHUNK);
            if (f->n < 0) { f->n = 0; nx_free(b.b); return on_failure; }
            if (f->n == 0) break;
        }
        any = true;
        const char *hit = (const char *)memchr(f->p + f->at, '\n', (size_t)(f->n - f->at));
        int64_t end = hit ? hit - f->p : f->n;
        nx_sb_put(&b, f->p + f->at, end - f->at);
        done = hit != NULL;
        f->at = end + done;
    }
    if (!any) return NX_END;
    if (done && b.b && b.b->used && b.b->data[b.b->used - 1] == '\r') b.b->used--;
    f->started = true;
    return nx_text_read(&b, mark, out);
}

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
    nx_out_bytes(s->p, s->n);
    if (line) nx_out_bytes("\n", 1);
    if (nx_interactive()) nx_out_flush();
    return nx_out_failed() ? NX_CONSOLE_WRITE : 0;
}
static inline int64_t nx_console_write_error(const nx_str *s) {
    nx_err_bytes(s->p, s->n);
    nx_err_bytes("\n", 1);
    return nx_out_failed() || ferror(stderr) ? NX_CONSOLE_WRITE : 0;
}
/* Main devolvió Err(code): si es de `cli.Exit`, escribe su mensaje tal cual y da su código; si no, -1. */
static inline int nx_app_finish(int64_t code) {
    if (code != NX_EXIT || nx_last.code != code) return -1;
    if (nx_last.detail.n) {
        if (nx_exit.out) nx_console_write(&nx_last.detail, true);
        else nx_console_write_error(&nx_last.detail);
    }
    return (int)nx_exit.status;
}
static inline int64_t nx_console_read_line(nx_str *out) {
    static NxFile *input;
    nx_out_flush();
    if (nx_out_failed()) return NX_CONSOLE_WRITE;
    if (!input) {
        input = (NxFile *)nx_zalloc(sizeof *input);
        input->h = nx_os_stdin();
    }
    return nx_next_line(input, out, NX_CONSOLE_READ);
}
/* Con lo que no es texto marcado, como en una ruta. */
static inline nx_strs nx_cli_args(void) {
    nx_strs out = {0};
#ifdef _WIN32
    int count = 0;
    wchar_t **wide = CommandLineToArgvW(GetCommandLineW(), &count);
    for (int i = 1; wide && i < count; i++) nx_strs_push(&out, nx_mark_name(wide[i], (int64_t)wcslen(wide[i])));
    if (wide) LocalFree(wide);
#else
    for (int i = 1; i < nx_argc; i++) nx_strs_push(&out, nx_mark_name(nx_argv[i], (int64_t)strlen(nx_argv[i])));
#endif
    return out;
}
/* Nanosegundos desde un punto fijo cualquiera: solo sirve la diferencia. */
/* Un número distinto para cada arena. */
static inline int64_t nx_arena_tag(void) { static int64_t n; return NX_ADD(&n, 1); }
static inline int64_t nx_time_ticks(void) { return nx_clock(); }

/* ---- Archivos ---- */


/* Ruta lista para el sistema, o NULL si está vacía o lleva un NUL que no marca nada. */
static inline NxPathChar *nx_path(const nx_str *s) {
    int64_t n = s->n;
    if (n == 0) return NULL;
    for (const char *p = s->p, *end = p + n; (p = (const char *)memchr(p, 0, (size_t)(end - p))) != NULL;) {
        uint32_t what;
        int step = nx_path_mark(p, end - p, &what);
        if (!step) return NULL;
        p += step;
    }
    return nx_os_path(s->p, n);
}
/* Igual, pero falla también si es una carpeta. */
static inline int64_t nx_file_path(const nx_str *s, NxPathChar **out, int64_t *size) {
    *out = nx_path(s);
    if (!*out) return NX_BAD_PATH;
    if (nx_os_kind(*out, size) != 2) return 0;
    nx_free(*out);
    return NX_IS_DIR;
}
static inline int64_t nx_open(const nx_str *s, int64_t mode, NxHandle *h) {
    NxPathChar *path;
    int64_t failed = nx_file_path(s, &path, NULL);
    if (failed) return failed;
    *h = nx_os_open(path, mode);
    failed = *h == NX_NO_HANDLE ? nx_os_error() : 0;
    nx_free(path);
    return failed;
}
static inline int64_t nx_do_read_text(const nx_str *s, nx_str *out) {
    NxHandle h;
    nx_sb b = {0};
    int64_t failed = nx_open(s, 0, &h), got;
    if (failed) return failed;
    do {
        char *room = nx_sb_room(&b, NX_CHUNK);
        got = nx_os_read(h, room, b.b->cap - b.b->used);
        if (got > 0) b.b->used += got;
    } while (got > 0);
    if (got < 0) failed = nx_os_error();
    nx_os_close(h);
    if (!failed) return nx_text_read(&b, true, out);
    nx_free(b.b);
    return failed;
}
static inline int64_t nx_do_read_bytes(const nx_str *s, nx_u8s *out) {
    NxHandle h;
    nx_u8s b = {0};
    int64_t failed = nx_open(s, 0, &h), got;
    if (failed) return failed;
    do {
        if (b.c - b.n < NX_CHUNK) {
            if (b.c > INT64_MAX / 4) nx_oom();
            b.c = b.c * 2 + NX_CHUNK;
            b.p = (uint8_t *)nx_realloc(b.p, (size_t)b.c);
        }
        got = nx_os_read(h, (char *)b.p + b.n, b.c - b.n);
        if (got > 0) b.n += got;
    } while (got > 0);
    if (got < 0) failed = nx_os_error();
    nx_os_close(h);
    if (failed) { nx_free(b.p); return failed; }
    nx_free(out->p);
    *out = b;
    return 0;
}
static inline int64_t nx_do_write(const nx_str *s, const char *p, int64_t n, bool append) {
    NxHandle h;
    int64_t failed = nx_open(s, append ? 2 : 1, &h);
    if (failed) return failed;
    if (!nx_os_write(h, p, n)) failed = nx_os_error();
    nx_os_close(h);
    return failed;
}
static inline int nx_kind(const nx_str *s) {
    NxPathChar *path = nx_path(s);
    int kind = path ? nx_os_kind(path, NULL) : 0;
    nx_free(path);
    return kind;
}
static inline bool nx_fs_exists(const nx_str *s) { return nx_kind(s) != 0; }
static inline bool nx_fs_is_dir(const nx_str *s) { return nx_kind(s) == 2; }
static inline int64_t nx_do_size(const nx_str *s, int64_t *out) {
    NxPathChar *path;
    int64_t size = 0, failed = nx_file_path(s, &path, NULL);
    if (failed) return failed;
    if (nx_os_kind(path, &size)) *out = size;
    else failed = nx_os_error();
    nx_free(path);
    return failed;
}
static inline int nx_by_bytes(const void *a, const void *b) {
    return nx_str_cmp((const nx_str *)a, (const nx_str *)b);
}
static inline int64_t nx_do_list_dir(const nx_str *s, nx_strs *out) {
    NxPathChar *path = nx_path(s);
    nx_strs names = {0};
    if (!path) return NX_BAD_PATH;
    int64_t failed = nx_os_kind(path, NULL) == 1 ? NX_NOT_DIR : nx_os_list(path, &names);
    nx_free(path);
    if (failed) { nx_strs_drop(&names); return failed; }
    if (names.n) qsort(names.p, (size_t)names.n, sizeof *names.p, nx_by_bytes);
    nx_strs_drop(out);
    *out = names;
    return 0;
}
static inline int64_t nx_do_create_dir(const nx_str *s) {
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
    nx_free(path);
    return failed;
}
static inline int64_t nx_do_delete(const nx_str *s) {
    NxPathChar *path;
    int64_t failed = nx_file_path(s, &path, NULL);
    if (failed) return failed;
    if (!nx_os_remove(path)) failed = nx_os_error();
    nx_free(path);
    return failed;
}
static inline int64_t nx_do_delete_dir(const nx_str *s) {
    NxPathChar *path = nx_path(s);
    if (!path) return NX_BAD_PATH;
    int64_t failed = nx_os_kind(path, NULL) == 1 ? NX_NOT_DIR : nx_os_remove_dir(path) ? 0 : nx_os_error();
    nx_free(path);
    return failed;
}
static inline int64_t nx_do_rename(const nx_str *from, const nx_str *to) {
    NxPathChar *a = nx_path(from), *b = nx_path(to);
    int64_t failed = 0;
    if (!a || !b) failed = NX_BAD_PATH;
    else if (nx_os_kind(a, NULL) && nx_os_kind(b, NULL)) failed = NX_EXISTS;
    else if (!nx_os_rename(a, b)) failed = nx_os_error();
    nx_free(a);
    nx_free(b);
    return failed;
}

/* Las públicas anotan qué ruta falló, sin marcas. */
static inline int64_t nx_note_path(const nx_str *s, int64_t failed) {
    if (!failed || nx_path_plain(s)) return nx_note(s, failed);
    nx_str shown = nx_path_text(s, false);
    nx_note(&shown, failed);
    nx_str_drop(&shown);
    return failed;
}
static inline int64_t nx_fs_read_text(const nx_str *s, nx_str *out) { return nx_note_path(s, nx_do_read_text(s, out)); }
static inline int64_t nx_fs_write_text(const nx_str *s, const nx_str *text, bool append) { return nx_note_path(s, nx_do_write(s, text->p, text->n, append)); }
static inline int64_t nx_fs_read_bytes(const nx_str *s, nx_u8s *out) { return nx_note_path(s, nx_do_read_bytes(s, out)); }
static inline int64_t nx_fs_write_bytes(const nx_str *s, const nx_u8s *bytes, bool append) { return nx_note_path(s, nx_do_write(s, bytes->n ? (const char *)bytes->p : "", bytes->n, append)); }
static inline int64_t nx_fs_size(const nx_str *s, int64_t *out) { return nx_note_path(s, nx_do_size(s, out)); }
static inline int64_t nx_fs_list_dir(const nx_str *s, nx_strs *out) { return nx_note_path(s, nx_do_list_dir(s, out)); }
static inline int64_t nx_fs_create_dir(const nx_str *s) { return nx_note_path(s, nx_do_create_dir(s)); }
static inline int64_t nx_fs_delete(const nx_str *s) { return nx_note_path(s, nx_do_delete(s)); }
static inline int64_t nx_fs_delete_dir(const nx_str *s) { return nx_note_path(s, nx_do_delete_dir(s)); }
static inline int64_t nx_fs_rename(const nx_str *from, const nx_str *to) {
    int64_t failed = nx_do_rename(from, to);
    return nx_note_path(failed == NX_EXISTS ? to : from, failed);
}

/* Archivo abierto: el número del recurso es el puntero a NxFile. */
static inline int64_t nx_file_flush(NxFile *f) {
    bool good = nx_os_write(f->h, f->p, f->n);
    f->n = 0;
    return good ? 0 : nx_os_error();
}
static inline void nx_drop_File(nx_res r);
static inline int64_t nx_file_close(nx_res *r) {
    NxFile *f = (NxFile *)(intptr_t)r->id;
    if (!f) return 0;
    nx_untrack(r->id, nx_drop_File);
    r->id = 0;
    int64_t failed = f->mode ? nx_file_flush(f) : 0;
    nx_os_close(f->h);
    nx_free(f);
    return failed;
}
static inline void nx_drop_File(nx_res r) { (void)nx_file_close(&r); }
static inline int64_t nx_file_open(const nx_str *path, int64_t mode, nx_res *out) {
    NxHandle h;
    int64_t failed = nx_note_path(path, nx_open(path, mode, &h));
    if (failed) return failed;
    NxFile *f = (NxFile *)nx_alloc(sizeof *f);
    f->h = h;
    f->at = f->n = 0;
    f->mode = mode;
    f->started = false;
    nx_drop_File(*out);
    out->id = (int64_t)(intptr_t)f;
    out->tag = 0;
    nx_track(*out, nx_drop_File);
    return 0;
}
static inline int64_t nx_file_read_line(const nx_res *r, nx_str *out) {
    NxFile *f = (NxFile *)(intptr_t)r->id;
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
static inline int64_t nx_file_write(const nx_res *r, const nx_str *s, bool line) {
    NxFile *f = (NxFile *)(intptr_t)r->id;
    if (!f || !f->mode) return NX_CLOSED;
    int64_t failed = nx_file_put(f, s->p, s->n);
    return failed || !line ? failed : nx_file_put(f, "\n", 1);
}

/* ---- Recursos simulados: solo dejan constancia en la salida de errores ---- */
static int64_t nx_mock_count;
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
    nx_str text = nx_str_lit("");
    const char *path = getenv("NEXO_MOCK_ENV");
    if (path) {
        nx_str name = nx_str_new(path, (int64_t)strlen(path));
        (void)nx_do_read_text(&name, &text);
        nx_str_drop(&name);
    }
    return text;
}
static inline int64_t nx_mock_next(int64_t queue) {
    static int64_t used[4];
    return used[queue]++;
}
static inline int64_t nx_mock_id(const nx_res *r) { return r->id - 1; }
static inline void nx_mock_log(const nx_str *event) {
    nx_gate_close();
    nx_err_bytes(event->p, event->n);
    nx_err_bytes("\n", 1);
    nx_gate_open();
}

#endif
