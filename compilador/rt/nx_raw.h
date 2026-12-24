
/* ---- Bloques de memoria de `std.mem`: { T* p; nx_i64 n, c; } ----
   Delante de los sitios va una cabecera, y detrás, un bit por sitio. Los que tienen valor seguidos desde el primero
   se cuentan en `n`, y así una lista los mira como los de un Array; los demás (`loose`) se apuntan en los bits, que no
   se tocan mientras no haga falta. */
typedef struct { void* base; nx_i64 loose, credit, source; nx_u64* bits; nx_i64 align; } nx_raw_head;
#define NX_RAW(p) ((nx_raw_head*)(void*)(p) - 1)
#define NX_RAW_BIT(h, i) ((h)->bits[(i) >> 6] >> ((i) & 63) & 1)
static NX_COLD nx_bool nx_raw_open(void** p, nx_i64* n, nx_i64* c, size_t each, nx_i64 count, nx_i64 align) {
  size_t bytes, words, over = align > 16 ? (size_t)align : 0; char *base, *at; nx_raw_head* h;
  *p = 0; *n = *c = 0;
  if (!count) return 1;
  if ((nx_u64)count > (nx_u64)(PTRDIFF_MAX / 2) / each) return 0;
  bytes = ((size_t)count * each + 7) & ~(size_t)7; words = ((size_t)count + 63) / 64;
  base = (char*)malloc(sizeof(nx_raw_head) + over + bytes + words * 8); NX_COUNT();
  if (!base) return 0;
  at = base + sizeof(nx_raw_head);
  if (over) at += (over - (uintptr_t)at % over) % over;
  h = NX_RAW(at); h->base = base; h->loose = h->credit = h->source = 0; h->bits = 0; h->align = align;
  *p = at; *c = count; return 1;
}
NX_INLINE void nx_raw_close(void* p) { if (p) nx_free(NX_RAW(p)->base); }
static NX_NORETURN NX_COLD void nx_fail_raw(nx_u64 at, nx_i64 i, nx_i64 c) {
  char b[96];
  if (i < 0 || i >= c) snprintf(b, sizeof b, "sitio %lld fuera del bloque (capacidad %lld)", (long long)i, (long long)c);
  else snprintf(b, sizeof b, "el sitio %lld está vacío", (long long)i);
  nx_fail(at, b);
}
/* ¿Tiene valor el sitio `i`, que no está entre los primeros? */
static NX_COLD nx_bool nx_raw_has(const void* p, nx_i64 c, nx_i64 i) {
  const nx_raw_head* h;
  if (i < 0 || i >= c) return 0;
  h = NX_RAW(p); return h->loose ? (nx_bool)NX_RAW_BIT(h, i) : 0;
}
static nx_i64 nx_raw_filled(const void* p, nx_i64 n, nx_i64 c) { if (p && NX_RAW(p)->loose) while (n < c && NX_RAW_BIT(NX_RAW(p), n)) n++; return n; }
static void nx_raw_need_bits(void* p, nx_i64 c, size_t each) {
  nx_raw_head* h = NX_RAW(p); size_t bytes = ((size_t)c * each + 7) & ~(size_t)7;
  if (!h->bits) { h->bits = (nx_u64*)(void*)((char*)p + bytes); memset(h->bits, 0, ((size_t)c + 63) / 64 * 8); }
}
/* Cambia el número de sitios, con los valores donde estaban. */
static NX_COLD nx_bool nx_raw_resize(nx_u64 at, void** p, nx_i64* n, nx_i64* c, size_t each, nx_i64 count) {
  nx_raw_head *h, *g; void* q; nx_i64 m, cap, last = *n;
  if (!*p) return nx_raw_open(p, n, c, each, count, 1);
  h = NX_RAW(*p);
  if (h->loose) for (last = *c; !NX_RAW_BIT(h, last - 1); last--) {}
  if (last > count) { char b[96]; snprintf(b, sizeof b, "el sitio %lld tiene un valor y no cabe en %lld", (long long)last - 1, (long long)count); nx_fail(at, b); }
  if (count && !h->loose && h->align <= 16 && (nx_u64)count <= (nx_u64)(PTRDIFF_MAX / 2) / each) {
    size_t bytes = ((size_t)count * each + 7) & ~(size_t)7;
    h = (nx_raw_head*)realloc(h->base, sizeof *h + bytes + ((size_t)count + 63) / 64 * 8); NX_COUNT();
    if (!h) return 0;
    h->base = h; h->bits = 0; *p = h + 1; *c = count; return 1;
  }
  if (!nx_raw_open(&q, &m, &cap, each, count, h->align)) return 0;
  if (count) {
    g = NX_RAW(q); g->source = h->source;
    if (last) memcpy(q, *p, (size_t)last * each);
    if (h->loose) { nx_raw_need_bits(q, count, each); memcpy(g->bits, h->bits, ((size_t)last + 63) / 64 * 8); g->loose = h->loose; g->credit = h->credit; }
  }
  nx_raw_close(*p); *p = q; *c = cap; return 1;
}
/* Pasa a los primeros los sueltos que ahora van detrás. Mirarlos cuesta uno de `credit` cada 64, que se gana metiendo
   y sacando sueltos: así ninguna serie de operaciones sale más cara que su número. */
static void nx_raw_join(nx_raw_head* h, nx_i64* n, nx_i64 c) {
  while (h->loose && h->credit > 0 && *n < c && NX_RAW_BIT(h, *n)) {
    nx_i64 w = *n >> 6, bit = *n & 63, k = 0; nx_u64 x = h->bits[w] >> bit;
    while (bit + k < 64 && x & 1) { k++; x >>= 1; }
    h->bits[w] &= ~((k == 64 ? ~(nx_u64)0 : (((nx_u64)1 << k) - 1)) << bit);
    *n += k; h->loose -= k; h->credit -= 2;
    if (bit + k < 64) break;
  }
  if (h->credit < 0) h->credit = 0;
}
/* Apunta un valor en `i`. Quien llama lo escribe después. */
static NX_COLD void nx_raw_put(nx_u64 at, void* p, nx_i64* n, nx_i64 c, size_t each, nx_i64 i) {
  nx_raw_head* h;
  if (i < 0 || i >= c) nx_fail_raw(at, i, c);
  h = NX_RAW(p);
  if (i < *n || (h->loose && NX_RAW_BIT(h, i))) { char b[64]; snprintf(b, sizeof b, "el sitio %lld ya tiene un valor", (long long)i); nx_fail(at, b); }
  if (i == *n) { ++*n; nx_raw_join(h, n, c); return; }
  nx_raw_need_bits(p, c, each);
  h->bits[i >> 6] |= (nx_u64)1 << (i & 63); h->loose++; h->credit++;
}
/* Apunta que `i` queda vacío. Quien llama ya se ha llevado el valor. */
static NX_COLD void nx_raw_out(nx_u64 at, void* p, nx_i64* n, nx_i64 c, size_t each, nx_i64 i) {
  nx_raw_head* h; nx_i64 k, e;
  if (i < 0 || i >= c) nx_fail_raw(at, i, c);
  h = NX_RAW(p);
  if (i >= *n) {
    if (!h->loose || !NX_RAW_BIT(h, i)) nx_fail_raw(at, i, c);
    h->bits[i >> 6] &= ~((nx_u64)1 << (i & 63)); h->loose--; h->credit++; return;
  }
  /* Los que iban detrás pasan a ser sueltos. */
  e = *n; *n = i; h->loose += e - i - 1; k = i + 1;
  if (k < e) nx_raw_need_bits(p, c, each);
  while (k < e) {
    nx_i64 w = k >> 6, from = k & 63, to = e - (w << 6) < 64 ? e - (w << 6) : 64;
    h->bits[w] |= (to - from == 64 ? ~(nx_u64)0 : (((nx_u64)1 << (to - from)) - 1)) << from; k = (w << 6) + to;
  }
}
static void nx_raw_free(nx_u64 at, void* p, nx_i64 n) {
  nx_i64 live = p ? n + NX_RAW(p)->loose : 0;
  if (live) { char b[96]; snprintf(b, sizeof b, "el bloque todavía tiene %lld valores: sácalos antes de devolverlo", (long long)live); nx_fail(at, b); }
  nx_raw_close(p);
}
