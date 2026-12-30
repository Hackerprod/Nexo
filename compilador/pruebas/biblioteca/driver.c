/* Ejecuta externas de rt/ leídas de la entrada, una por línea, y escribe el
 * resultado y los argumentos tal como quedan. Lo compara pruebas/biblioteca.n. */
static const char* const nx_files[] = {"prueba", 0};
#define NX_USE_lists_grow
#define NX_USE_console_find
#include "nx_core.h"
#include "nx_pages.h"
/* Lo que sale de Nexo no está escrito para leerse. */
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-label"
#pragma GCC diagnostic ignored "-Wunused-but-set-variable"
#pragma GCC diagnostic ignored "-Wunused-variable"
#pragma GCC diagnostic ignored "-Wmisleading-indentation"
#pragma GCC diagnostic ignored "-Wunused-parameter"
#include "nx_heap.h"
#include "nx_memory.h"
#include "nx_texts.h"
#pragma GCC diagnostic pop
#include "nx_value.h"
#include "nx_raw.h"
#include "nx_spot.h"
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-label"
#pragma GCC diagnostic ignored "-Wunused-but-set-variable"
#pragma GCC diagnostic ignored "-Wunused-variable"
#pragma GCC diagnostic ignored "-Wmisleading-indentation"
#include "nx_lists.h"
#pragma GCC diagnostic pop
#include "nx_std.h"
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wunused-label"
#pragma GCC diagnostic ignored "-Wunused-but-set-variable"
#pragma GCC diagnostic ignored "-Wunused-variable"
#pragma GCC diagnostic ignored "-Wmisleading-indentation"
#include "nx_exits.h"
#include "nx_input.h"
#pragma GCC diagnostic pop
#include "nx_console.h"

typedef struct { char k; nx_str s; int64_t i; double f; nx_strs ss; nx_i64s is; nx_u8s bs; nx_res r; } V;

static void nx_strs_push(nx_strs* a, nx_str s) { if (a->n == a->c) NX_GROW(a->p, a->n, a->c, nx_str); a->p[a->n++] = s; }
static void nx_i64s_push(nx_i64s* a, nx_i64 v) { if (a->n == a->c) NX_GROW(a->p, a->n, a->c, nx_i64); a->p[a->n++] = v; }

static int hex(int c) { return c <= '9' ? c - '0' : c - 'a' + 10; }
static nx_str unhex(char **p) {
    nx_sb b = {0};
    while (**p && **p != ',' && **p != ' ') { char c = (char)(hex((*p)[0]) << 4 | hex((*p)[1])); nx_sb_put(&b, &c, 1); *p += 2; }
    return nx_sb_done(&b);
}
static V parse(char *p) {
    V v = {0};
    v.k = *p++;
    switch (v.k) {
    case 's': v.s = unhex(&p); break;
    case 'i': case 'b': v.i = strtoll(p, NULL, 10); break;
    case 'f': { uint64_t u = strtoull(p, NULL, 16); memcpy(&v.f, &u, 8); break; }
    case 'S': while (*p == ',') { p++; nx_strs_push(&v.ss, unhex(&p)); } break;
    case 'I': while (*p == ',') { p++; nx_i64s_push(&v.is, strtoll(p, &p, 10)); } break;
    case 'B': {
        int64_t n = 0;
        for (const char *q = p; *q; q++) n += *q == ',';
        if (n) v.bs.p = (uint8_t *)nx_alloc((size_t)n);
        v.bs.c = n;
        while (*p == ',') { p++; v.bs.p[v.bs.n++] = (uint8_t)strtoll(p, &p, 10); }
        break;
    }
    case 'r': break;
    }
    return v;
}
static void put_hex(const nx_str *s) { for (int64_t i = 0; i < nx_str_n(s); i++) printf("%02x", (unsigned char)nx_str_p(s)[i]); }
static void show(const V *v) {
    switch (v->k) {
    case 'u': printf("u"); break;
    case 's': printf("s"); put_hex(&v->s); break;
    case 'i': printf("i%lld", (long long)v->i); break;
    case 'b': printf("b%d", (int)v->i); break;
    case 'f': { uint64_t u; memcpy(&u, &v->f, 8); printf("f%llx", (unsigned long long)u); break; }
    case 'S': printf("S"); for (int64_t i = 0; i < v->ss.n; i++) { printf(","); put_hex(&v->ss.p[i]); } break;
    case 'I': printf("I"); for (int64_t i = 0; i < v->is.n; i++) printf(",%lld", (long long)v->is.p[i]); break;
    case 'B': printf("B"); for (int64_t i = 0; i < v->bs.n; i++) printf(",%d", v->bs.p[i]); break;
    case 'r': printf("r%d", v->r.id != 0); break;
    }
}
static nx_part part_of(const nx_u8s *b) { nx_part p = { b->p, b->n }; return p; }
#define PART(i) part_of(&a[i].bs)
static V kept[1];
static void (*leave)(nx_res);

#define S(n) (&a[n].s)
#define CASE(name) else if (strcmp(op, #name) == 0)
#define INT(e) do { r.k = 'i'; r.i = (e); } while (0)
#define BOOL(e) do { r.k = 'b'; r.i = (e); } while (0)
#define STR(e) do { r.k = 's'; r.s = (e); } while (0)
/* Lo abierto antes se suelta, y esto queda en su sitio. */
#define RES(e, how) do { nx_res made = (e); if (leave) leave(kept[0].r); leave = how; kept[0].r = made; r.k = 'r'; r.r = made; } while (0)
#define STRS(e) do { r.k = 'S'; r.ss = (e); } while (0)
#define BYTES(e) do { r.k = 'B'; r.bs = (e); } while (0)
#define FLT(e) do { r.k = 'f'; r.f = (e); } while (0)

static int nx_program(void) {
    nx_u8s arg = {0};
    if (nx_cli_arg(0, &arg)) {
        for (int64_t i = 0; nx_cli_arg(i, &arg); i++) {
            nx_str text = {0};
            nx_part all = { arg.p, arg.n };
            nx_text_add_bytes(&text, all);
            nx_console_write(&text, true);
            nx_str_drop(&text);
        }
        nx_free(arg.p);
        for (int64_t start = 0, seen = 0, before = 0;;) {
            nx_str line = nx_str_lit("");
            int64_t end = nx_console_find('\n', seen, &start, &before), more = 0;
            if (end < 0) {
                seen = -1 - end;
                more = nx_console_fill(seen);
                if (more > seen) continue;
                if (seen == start) break;
            }
            int64_t code = nx_console_take(&line, start, (end < 0 ? seen : end) - start, end >= 0);
            nx_out_i64(code);
            nx_out_bytes(" ", 1);
            nx_out_i64(before);
            nx_console_write(&line, true);
            nx_str_drop(&line);
            if (nx_console_take(&line, start - 1, 0, 0) != NX_GONE) return 1;
        }
        return 0;
    }
    size_t cap = 1 << 22;
    char *line = malloc(cap);
    while (fgets(line, (int)cap, stdin)) {
        V a[4] = {{0}}, r = {0};
        int n = 0;
        line[strcspn(line, "\r\n")] = 0;
        char *op = strtok(line, " "), *word;
        if (!op) continue;
        while ((word = strtok(NULL, " "))) { a[n] = parse(word); if (a[n].k == 'r') a[n].r = kept[0].r; n++; }
        r.k = 'u';
        if (0) {}
        CASE(text_byte_len) INT(nx_text_byte_len(S(0)));
        CASE(text_byte_at) INT(nx_text_byte_at(S(0), a[1].i));
        CASE(text_word_at) INT((int64_t)nx_text_word_at(S(0), a[1].i));
        CASE(u64_high) INT((int64_t)nx_u64_high((uint64_t)a[0].i, (uint64_t)a[1].i));
        CASE(u64_leading) INT(nx_u64_leading((uint64_t)a[0].i));
        CASE(u64_trailing) INT(nx_u64_trailing((uint64_t)a[0].i));
        CASE(text_slice) STR(nx_text_slice(S(0), a[1].i, a[2].i));
        CASE(text_find_byte) INT(nx_text_find_byte(S(0), a[1].i, a[2].i, a[3].i));
        CASE(bytes_append) { nx_bytes_append(&a[0].bs, S(1), a[2].i, a[3].i); r.k = 'u'; }
        CASE(text_room) nx_text_room(S(0), a[1].i);
        CASE(f64_bits) INT((int64_t)nx_f64_bits(a[0].f));
        CASE(f64_of_bits) FLT(nx_f64_of_bits((uint64_t)a[0].i));
        CASE(f32_bits) INT((int64_t)nx_f32_bits((float)a[0].f));
        CASE(f32_of_bits) FLT((double)nx_f32_of_bits((uint32_t)a[0].i));
        CASE(float_unsign) { double x = a[0].f; nx_float_unsign(&x); FLT(x); }
        CASE(text_append) nx_text_append(S(0), S(1));
        CASE(text_to_bytes) BYTES(nx_text_to_bytes(S(0)));
        CASE(math_sqrt) FLT(nx_math_sqrt(a[0].f));
        CASE(text_add_bytes) BOOL(nx_text_add_bytes(S(0), PART(1)));
        CASE(fs_kind) INT(nx_fs_kind(&a[0].bs, &a[1].i));
        CASE(fs_make_dir) INT(nx_fs_make_dir(&a[0].bs));
        CASE(fs_remove) INT(nx_fs_remove(&a[0].bs));
        CASE(fs_remove_dir) INT(nx_fs_remove_dir(&a[0].bs));
        CASE(fs_move) INT(nx_fs_move(&a[0].bs, &a[1].bs));
        CASE(fs_lock) BOOL(nx_fs_lock(&a[0].bs, a[1].i != 0));
        CASE(file_open) RES(nx_file_open(&a[0].bs, a[1].i, &a[2].i), nx_drop_RawFile);
        CASE(file_read) INT(nx_file_read(&a[0].r, a[1].i, &a[2].bs));
        CASE(file_write) INT(nx_file_write(&a[0].r, PART(1)));
        CASE(file_write_text) INT(nx_file_write_text(&a[0].r, S(1), a[2].i));
        CASE(dir_open) RES(nx_dir_open(&a[0].bs, &a[1].i), nx_drop_RawDir);
        CASE(dir_next) INT(nx_dir_next(&a[0].r, &a[1].bs));
        CASE(cli_arg) BOOL(nx_cli_arg(a[0].i, &a[1].bs));
        CASE(app_note) INT(nx_app_note(S(0), a[1].i));
        CASE(app_last) INT(nx_app_last());
        CASE(app_detail) STR(nx_app_detail());
        CASE(system_windows) BOOL(nx_system_windows());
        else { printf("desconocida %s\n", op); return 2; }
        show(&r);
        for (int i = 0; i < n; i++) {
            printf(" ");
            show(&a[i]);
            nx_str_drop(&a[i].s);
            nx_strs_drop(&a[i].ss);
            nx_i64s_drop(&a[i].is); nx_free(a[i].bs.p);
        }
        printf("\n");
        nx_str_drop(&r.s);
        nx_strs_drop(&r.ss);
        nx_i64s_drop(&r.is); nx_free(r.bs.p);
    }
    free(line);
    if (leave) leave(kept[0].r);
    return 0;
}
