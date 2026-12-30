/* ---- Lo que pide el generador propio (nexo/own) y en C son macros o varias llamadas ---- */
static nx_bool nxo_loose(const nx_block* b, nx_i64 i, nx_u64 at) {
#if defined(NX_USE_blocks_loose) || defined(NX_VM)
  if (nx_blocks_loose((nx_i64)b->p, b->c, i)) return 1;
#endif
#if defined(NX_USE_blocks_missing) || defined(NX_VM)
  nx_blocks_missing(at, i, b->c);
#else
  nx_fail(at, "un sitio que no está");
#endif
  return 0;
}
static nx_bool nxo_last(nx_i64* q) { nx_i64* s = (nx_i64*)(intptr_t)*q; nx_bool d = NX_LEAVE(*s); if (d) *s = 1; else *q = 0; return d; }
static void nxo_show_bool(nx_sb* b, nx_bool x) { nx_sb_cstr(b, x ? "true" : "false"); }
static void nxo_show_text(nx_sb* b, const nx_str* s) { nx_sb_put(b, nx_str_p(s), nx_str_n(s)); }
#if defined(NX_USE_floats_write_double) || defined(NX_VM)
static void nxo_show_f64(nx_sb* b, double x) { char z[560]; nx_sb_put(b, z, nx_floats_write_double(NX_ADDR(z), x)); }
#endif
#if defined(NX_USE_floats_write_single) || defined(NX_VM)
static void nxo_show_f32(nx_sb* b, float x) { char z[560]; nx_sb_put(b, z, nx_floats_write_single(NX_ADDR(z), x)); }
#endif
static void nxo_fail_real(nx_u64 at, const char* to, nx_bool single, double x) {
  char z[560]; nx_i64 n = 0;
#if defined(NX_USE_floats_write_single) || defined(NX_VM)
  if (single) n = nx_floats_write_single(NX_ADDR(z), (float)x);
#endif
#if defined(NX_USE_floats_write_double) || defined(NX_VM)
  if (!single) n = nx_floats_write_double(NX_ADDR(z), x);
#endif
  nx_fail_cast_text(at, z, n, to);
}
#if defined(NX_USE_lists_try) || defined(NX_VM)
static nx_bool nxo_try(nx_block* b, nx_i64 each, nx_i64 k) { return k <= b->c - b->n || nx_lists_try(NX_ADDR(b), each, k); }
#endif
#if defined(NX_USE_blocks_loose) || defined(NX_VM)
static nx_bool nxo_has(const nx_block* b, nx_i64 i) { return (nx_u64)i < (nx_u64)b->n || nx_blocks_loose(NX_ADDR(b->p), b->c, i); }
#endif
static nx_i64 nxo_source(const nx_block* b) { return b->p ? NX_RAW(b->p)->source : 0; }
static void nxo_mark(nx_block* b, nx_i64 i) { if (b->p) NX_RAW(b->p)->source = i; }
/* Meter y sacar un valor: dan dónde está su sitio. */
#if defined(NX_USE_blocks_put) || defined(NX_VM)
static char* nxo_put(nx_u64 at, nx_block* b, nx_i64 each, nx_i64 i) {
  if (i != b->n || i >= b->c || NX_RAW(b->p)->loose) nx_blocks_put(at, NX_ADDR(b), each, i); else b->n++;
  return (char*)b->p + i * each;
}
#endif
#if defined(NX_USE_blocks_out) || defined(NX_VM)
static char* nxo_out(nx_u64 at, nx_block* b, nx_i64 each, nx_i64 i) {
  if (i != b->n - 1 || i < 0 || NX_RAW(b->p)->loose) nx_blocks_out(at, NX_ADDR(b), each, i); else b->n--;
  return (char*)b->p + i * each;
}
#endif
#if defined(NX_USE_blocks_span) || defined(NX_VM)
static void nxo_span(nx_u64 at, nx_block* b, nx_i64 i, nx_i64 j) { if (i < 0 || j < i || j > b->n) nx_blocks_span(at, NX_ADDR(b), i, j); }
#endif
static void nxo_fence(void) { NX_FENCE(); }
/* El error con que acaba `Main`. */
static void nxo_said(nx_str* t) { nx_sb b = {0, 0}; nx_sb_cstr(&b, "error: "); nxo_show_text(&b, t); nx_sb_cstr(&b, "\n"); nx_err_bytes(b.b->data, b.b->used); nx_free(b.b); nx_str_drop(t); }
