/* Lo que se lee de la consola (rt/input.n) y los errores de `cli.Exit` (rt/exits.n), como los pide la biblioteca. */
#if defined(NX_USE_console_find) || defined(NX_USE_console_fill) || defined(NX_USE_console_take) || defined(NX_USE_console_take_bytes)
static inline int64_t nx_console_find(int64_t byte, int64_t seen, int64_t *start, int64_t *before) { return nx_input_find(byte, seen, NX_ADDR(start), NX_ADDR(before)); }
static inline int64_t nx_console_fill(int64_t seen) { return nx_input_fill(seen); }
static inline int64_t nx_console_take(nx_str *out, int64_t from, int64_t count, int64_t skip) { return nx_input_take(NX_ADDR(out), from, count, skip); }
static inline int64_t nx_console_take_bytes(nx_u8s *out, int64_t most) { return nx_input_take_bytes(NX_ADDR(out), most); }
#endif

static inline int64_t nx_app_exit(const nx_str *text, int64_t status, bool out) { return nx_exits_made(NX_ADDR(nx_str_p(text)), nx_str_n(text), status, out); }
static inline int64_t nx_app_exit_status(int64_t code) { int64_t what = nx_exits_what(code); return what < 0 ? -1 : what / 10; }
static inline nx_str nx_app_exit_text(int64_t code) { nx_str s = nx_str_lit(""); nx_exits_said(NX_ADDR(&s), code); return s; }
/* Main devolvió Err(code): si es de `cli.Exit`, escribe su mensaje tal cual y da su código; si no, -1. */
static inline int nx_app_finish(int64_t code) {
    int64_t what = nx_exits_what(code);
    nx_str text;
    if (what < 0) return -1;
    text = nx_app_exit_text(code);
    if (nx_str_n(&text)) {
        if (what % 10) nx_console_write(&text, true);
        else nx_console_write_error(&text);
    }
    nx_str_drop(&text);
    return (int)(what / 10);
}
