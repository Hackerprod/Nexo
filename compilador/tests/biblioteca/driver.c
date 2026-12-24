/* Ejecuta externas de rt/nx_std.h leídas de la entrada, una por línea, y escribe el
 * resultado y los argumentos tal como quedan. Lo compara tests/biblioteca.rs. */
static const char* const nx_files[] = {"prueba", 0};
#include "nx_core.h"
#define NX_USE_text_graphemes
#include "nx_graphemes.h"
#include "nx_std.h"

typedef struct { char k; nx_str s; int64_t i; double f; nx_strs ss; nx_i64s is; nx_u8s bs; nx_res r; } V;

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
static void put_hex(const nx_str *s) { for (int64_t i = 0; i < s->n; i++) printf("%02x", (unsigned char)s->p[i]); }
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
static V kept[8];

#define S(n) (&a[n].s)
#define CASE(name) else if (strcmp(op, #name) == 0)
#define INT(e) do { r.k = 'i'; r.i = (e); } while (0)
#define BOOL(e) do { r.k = 'b'; r.i = (e); } while (0)
#define STR(e) do { r.k = 's'; r.s = (e); } while (0)
#define STRS(e) do { r.k = 'S'; r.ss = (e); } while (0)
#define BYTES(e) do { r.k = 'B'; r.bs = (e); } while (0)
#define FLT(e) do { r.k = 'f'; r.f = (e); } while (0)

static int nx_program(void) {
    nx_strs args = nx_cli_args();
    if (args.n) {
        for (int64_t i = 0; i < args.n; i++) nx_console_write(&args.p[i], true);
        for (;;) {
            nx_str line = nx_str_lit("");
            int64_t code = nx_console_read_line(&line);
            nx_out_i64(code);
            nx_out_bytes(" ", 1);
            nx_console_write(&line, true);
            nx_str_drop(&line);
            if (code == NX_END) break;
        }
        nx_strs_drop(&args);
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
        CASE(text_scalar_len) INT(nx_text_scalar_len(S(0)));
        CASE(text_is_boundary) BOOL(nx_text_is_boundary(S(0), a[1].i));
        CASE(text_slice) STR(nx_text_slice(S(0), a[1].i, a[2].i));
        CASE(text_find) INT(nx_text_find(S(0), S(1), a[2].i));
        CASE(text_find_last) INT(nx_text_find_last(S(0), S(1)));
        CASE(text_starts_with) BOOL(nx_text_starts_with(S(0), S(1)));
        CASE(text_ends_with) BOOL(nx_text_ends_with(S(0), S(1)));
        CASE(text_append) nx_text_append(S(0), S(1));
        CASE(text_trim_start) STR(nx_text_trim_start(S(0)));
        CASE(text_trim_end) STR(nx_text_trim_end(S(0)));
        CASE(text_words) STRS(nx_text_words(S(0)));
        CASE(text_lines) STRS(nx_text_lines(S(0)));
        CASE(text_split) STRS(nx_text_split(S(0), S(1)));
        CASE(text_join) STR(nx_text_join(&a[0].ss, S(1)));
        CASE(text_replace) STR(nx_text_replace(S(0), S(1), S(2)));
        CASE(text_repeat) STR(nx_text_repeat(S(0), a[1].i));
        CASE(text_upper) STR(nx_text_upper(S(0)));
        CASE(text_lower) STR(nx_text_lower(S(0)));
        CASE(text_scalars) do { r.k = 'I'; r.is = nx_text_scalars(S(0)); } while (0);
        CASE(text_graphemes) STRS(nx_text_graphemes(S(0)));
        CASE(text_to_bytes) BYTES(nx_text_to_bytes(S(0)));
        CASE(text_of_bytes) INT(nx_text_of_bytes(&a[0].bs, S(1)));
        CASE(text_from_bytes) INT(nx_text_from_bytes(&a[0].is, S(1)));
        CASE(text_from_scalars) INT(nx_text_from_scalars(&a[0].is, S(1)));
        CASE(parse_i64) INT(nx_parse_i64(S(0), &a[1].i));
        CASE(parse_f64) INT(nx_parse_f64(S(0), &a[1].f));
        CASE(text_fixed) STR(nx_text_fixed(a[0].f, a[1].i));
        CASE(math_floor) FLT(nx_math_floor(a[0].f));
        CASE(math_ceil) FLT(nx_math_ceil(a[0].f));
        CASE(math_round) FLT(nx_math_round(a[0].f));
        CASE(math_sqrt) FLT(nx_math_sqrt(a[0].f));
        CASE(math_pow) FLT(nx_math_pow(a[0].f, a[1].f));
        CASE(app_describe) STR(nx_app_describe(a[0].i));
        CASE(app_report) STR(nx_app_report(a[0].i));
        CASE(app_fail) INT(nx_app_fail(S(0)));
        CASE(fs_read_text) INT(nx_fs_read_text(S(0), S(1)));
        CASE(fs_read_bytes) INT(nx_fs_read_bytes(S(0), &a[1].bs));
        CASE(fs_write_bytes) INT(nx_fs_write_bytes(S(0), &a[1].bs, a[2].i != 0));
        CASE(fs_write_text) INT(nx_fs_write_text(S(0), S(1), a[2].i != 0));
        CASE(fs_exists) BOOL(nx_fs_exists(S(0)));
        CASE(fs_is_dir) BOOL(nx_fs_is_dir(S(0)));
        CASE(fs_size) INT(nx_fs_size(S(0), &a[1].i));
        CASE(fs_list_dir) INT(nx_fs_list_dir(S(0), &a[1].ss));
        CASE(fs_create_dir) INT(nx_fs_create_dir(S(0)));
        CASE(fs_delete) INT(nx_fs_delete(S(0)));
        CASE(fs_delete_dir) INT(nx_fs_delete_dir(S(0)));
        CASE(fs_rename) INT(nx_fs_rename(S(0), S(1)));
        CASE(file_open) INT(nx_file_open(S(0), a[1].i, &a[2].r));
        CASE(file_read_line) INT(nx_file_read_line(&a[0].r, S(1)));
        CASE(file_write) INT(nx_file_write(&a[0].r, S(1), a[2].i != 0));
        CASE(file_close) INT(nx_file_close(&a[0].r));
        else { printf("desconocida %s\n", op); return 2; }
        show(&r);
        for (int i = 0; i < n; i++) {
            printf(" ");
            show(&a[i]);
            if (a[i].k == 'r') kept[0].r = a[i].r;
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
    return 0;
}
