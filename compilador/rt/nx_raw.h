
/* ---- Bloques de memoria de `std.mem`: { T* p; nx_i64 n, c; } ----
   Delante de los sitios va una cabecera, y detrás, un bit por sitio. `n` son siempre los que tienen valor seguidos desde el
   primero, y así una lista los mira como los de una List; los demás (`loose`) solo están en los bits.
   Sin sueltos los bits no se tocan: dicen que están llenos los `mark` primeros, que son los que había la última vez, y se
   ponen al día al aparecer uno suelto. Eso cuesta uno por cada 64 valores metidos o sacados desde entonces.
   Con sueltos son exactos. Encima llevan otra fila con un bit por cada 64 sitios llenos, y así hasta una de una palabra:
   buscar el siguiente hueco mira una o dos palabras por fila, por grande que sea el bloque. */
typedef struct { void* base; nx_i64 loose, mark, source; nx_u64* bits; nx_i64 align; } nx_raw_head;
#define NX_RAW(p) ((nx_raw_head*)(void*)(p) - 1)
#define NX_RAW_BIT(h, i) ((h)->bits[(i) >> 6] >> ((i) & 63) & 1)
#define NX_RAW_ALL (~(nx_u64)0)
/* Las palabras de todas las filas de bits. */
static size_t nx_raw_words(nx_i64 c) { size_t all = 0, m = (size_t)c; do { m = (m + 63) / 64; all += m; } while (m > 1); return all; }
static NX_COLD nx_bool nx_raw_open(void** p, nx_i64* n, nx_i64* c, size_t each, nx_i64 count, nx_i64 align) {
  size_t bytes, over = align > 16 ? (size_t)align : 0; char *base, *at; nx_raw_head* h;
  *p = 0; *n = *c = 0;
  if (!count) return 1;
  if ((nx_u64)count > (nx_u64)(PTRDIFF_MAX / 2) / each) return 0;
  bytes = ((size_t)count * each + 7) & ~(size_t)7;
  base = (char*)malloc(sizeof(nx_raw_head) + over + bytes + nx_raw_words(count) * 8); NX_COUNT();
  if (!base) return 0;
  at = base + sizeof(nx_raw_head);
  if (over) at += (over - (uintptr_t)at % over) % over;
  h = NX_RAW(at); h->base = base; h->loose = h->mark = h->source = 0; h->bits = 0; h->align = align;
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
static nx_i64 nx_raw_ones(nx_u64 x) { nx_i64 k = 0; x = ~x; if (!x) return 64; if (!(x & 0xffffffff)) { k = 32; x >>= 32; } while (!(x & 1)) { k++; x >>= 1; } return k; }
static void nx_raw_set(nx_raw_head* h, nx_i64 c, nx_i64 i) {
  nx_u64* at = h->bits;
  for (;;) { nx_u64* w = at + (i >> 6); *w |= (nx_u64)1 << (i & 63); if (*w != NX_RAW_ALL || c <= 64) return; c = (c + 63) >> 6; at += c; i >>= 6; }
}
static void nx_raw_unset(nx_raw_head* h, nx_i64 c, nx_i64 i) {
  nx_u64* at = h->bits;
  for (;;) { nx_u64 *w = at + (i >> 6), was = *w; *w = was & ~((nx_u64)1 << (i & 63)); if (was != NX_RAW_ALL || c <= 64) return; c = (c + 63) >> 6; at += c; i >>= 6; }
}
/* Los bits se usan por primera vez, o pasan de decir `mark` a decir `n`. */
static void nx_raw_sync(void* p, nx_i64 n, nx_i64 c, size_t each) {
  nx_raw_head* h = NX_RAW(p); nx_u64* at; nx_i64 a = h->mark < n ? h->mark : n, b, put;
  if (!h->bits) { h->bits = (nx_u64*)(void*)((char*)p + (((size_t)c * each + 7) & ~(size_t)7)); memset(h->bits, 0, nx_raw_words(c) * 8); h->mark = a = 0; }
  put = h->mark < n; b = put ? n : h->mark; h->mark = n;
  for (at = h->bits; a < b; a >>= 6, b >>= 6) {
    nx_i64 k = a;
    while (k < b) {
      nx_i64 w = k >> 6, from = k & 63, to = b - (w << 6) < 64 ? b - (w << 6) : 64;
      nx_u64 m = (to - from == 64 ? NX_RAW_ALL : (((nx_u64)1 << (to - from)) - 1)) << from;
      if (put) at[w] |= m; else at[w] &= ~m;
      k = (w << 6) + to;
    }
    if (c <= 64) break;
    c = (c + 63) >> 6; at += c;
  }
}
/* El primer sitio vacío desde `i`, o `c`. Los que faltan en la última palabra de cada fila están a cero. */
static nx_i64 nx_raw_gap(const nx_raw_head* h, nx_i64 c, nx_i64 i) {
  const nx_u64* rows[12]; nx_i64 size[12]; int k = 0;
  rows[0] = h->bits; size[0] = c;
  for (;;) {
    if (i >= size[k]) return c;
    { nx_i64 w = i >> 6, bit = i & 63, ones = nx_raw_ones(rows[k][w] >> bit | (bit ? ~(NX_RAW_ALL >> bit) : 0)); if (ones < 64 && bit + ones < 64) { i += ones; break; } i = w + 1; }
    if (size[k] <= 64) return c;
    size[k + 1] = (size[k] + 63) >> 6; rows[k + 1] = rows[k] + size[k + 1]; k++;
  }
  while (k > 0) { if (i >= size[k]) return c; k--; i = (i << 6) + nx_raw_ones(rows[k][i]); }
  return i < c ? i : c;
}
/* De `a` a `z`, sin incluirlo, ¿tienen todos valor? */
static NX_COLD void nx_raw_span(nx_u64 at, const void* p, nx_i64 n, nx_i64 c, nx_i64 a, nx_i64 z) {
  nx_i64 k;
  if (a < 0 || z < a || z > c) { char b[128]; snprintf(b, sizeof b, "porción %lld..<%lld fuera del bloque (capacidad %lld)", (long long)a, (long long)z, (long long)c); nx_fail(at, b); }
  if (a == z || z <= n) return;
  k = a < n ? n : NX_RAW(p)->loose ? nx_raw_gap(NX_RAW(p), c, a) : a;
  if (k < z) nx_fail_raw(at, k, c);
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
    h = (nx_raw_head*)realloc(h->base, sizeof *h + bytes + nx_raw_words(count) * 8); NX_COUNT();
    if (!h) return 0;
    h->base = h; h->bits = 0; h->mark = 0; *p = h + 1; *c = count; return 1;
  }
  if (!nx_raw_open(&q, &m, &cap, each, count, h->align)) return 0;
  if (count) {
    g = NX_RAW(q); g->source = h->source;
    if (last) memcpy(q, *p, (size_t)last * each);
    if (h->loose) { nx_i64 k; nx_raw_sync(q, *n, count, each); g->loose = h->loose; for (k = *n; k < last; k++) if (NX_RAW_BIT(h, k)) nx_raw_set(g, count, k); }
  }
  nx_raw_close(*p); *p = q; *c = cap; return 1;
}
/* Apunta un valor en `i`. Quien llama lo escribe después. */
static NX_COLD void nx_raw_put(nx_u64 at, void* p, nx_i64* n, nx_i64 c, size_t each, nx_i64 i) {
  nx_raw_head* h;
  if (i < 0 || i >= c) nx_fail_raw(at, i, c);
  h = NX_RAW(p);
  if (i < *n || (h->loose && NX_RAW_BIT(h, i))) { char b[64]; snprintf(b, sizeof b, "el sitio %lld ya tiene un valor", (long long)i); nx_fail(at, b); }
  if (!h->loose) nx_raw_sync(p, *n, c, each);
  nx_raw_set(h, c, i);
  if (i > *n) { h->loose++; return; }
  /* Los sueltos que iban detrás dejan de serlo. */
  *n = nx_raw_gap(h, c, i + 1); h->loose -= *n - i - 1; h->mark = *n;
}
/* Apunta que `i` queda vacío. Quien llama se lleva el valor. */
static NX_COLD void nx_raw_out(nx_u64 at, void* p, nx_i64* n, nx_i64 c, size_t each, nx_i64 i) {
  nx_raw_head* h;
  if (i < 0 || i >= c) nx_fail_raw(at, i, c);
  h = NX_RAW(p);
  if (i >= *n && !(h->loose && NX_RAW_BIT(h, i))) nx_fail_raw(at, i, c);
  if (!h->loose) nx_raw_sync(p, *n, c, each);
  nx_raw_unset(h, c, i);
  if (i >= *n) h->loose--; else { h->loose += *n - i - 1; *n = i; }
  h->mark = *n;
}
static void nx_raw_free(nx_u64 at, void* p, nx_i64 n) {
  nx_i64 live = p ? n + NX_RAW(p)->loose : 0;
  if (live) { char b[96]; snprintf(b, sizeof b, "el bloque todavía tiene %lld valores: sácalos antes de devolverlo", (long long)live); nx_fail(at, b); }
  nx_raw_close(p);
}

/* ---- Enteros que usan varios hilos ----
   Todas las operaciones van en un solo orden, el mismo para todos los hilos. Sin hilos son las normales. Sumar y restar
   dicen si se desbordó. */
#if defined(NX_ATOMIC) && defined(_MSC_VER) && !defined(__clang__)
#define NX_FENCE() MemoryBarrier()
#define NX_ATOM(K, C, M, S) \
  NX_INLINE C nx_atom_load_##K(C* p) { return (C)_InterlockedCompareExchange##S((volatile M*)p, 0, 0); } \
  NX_INLINE void nx_atom_store_##K(C* p, C v) { (void)_InterlockedExchange##S((volatile M*)p, (M)v); } \
  NX_INLINE C nx_atom_cas_##K(C* p, C old, C v) { return (C)_InterlockedCompareExchange##S((volatile M*)p, (M)v, (M)old); } \
  NX_INLINE nx_bool nx_atom_add_##K(C* p, C v, C* was) { C r; *was = (C)_InterlockedExchangeAdd##S((volatile M*)p, (M)v); return nx_add_##K(*was, v, &r); } \
  NX_INLINE nx_bool nx_atom_sub_##K(C* p, C v, C* was) { C r; *was = (C)_InterlockedExchangeAdd##S((volatile M*)p, (M)(0 - (nx_u64)v)); return nx_sub_##K(*was, v, &r); }
NX_ATOM(I32, int32_t, long, )
NX_ATOM(U32, uint32_t, long, )
NX_ATOM(I64, nx_i64, __int64, 64)
NX_ATOM(U64, nx_u64, __int64, 64)
#else
#ifdef NX_ATOMIC
#define NX_FENCE() __atomic_thread_fence(__ATOMIC_SEQ_CST)
#define NX_ATOM(K, C) \
  NX_INLINE C nx_atom_load_##K(C* p) { return __atomic_load_n(p, __ATOMIC_SEQ_CST); } \
  NX_INLINE void nx_atom_store_##K(C* p, C v) { __atomic_store_n(p, v, __ATOMIC_SEQ_CST); } \
  NX_INLINE C nx_atom_cas_##K(C* p, C old, C v) { __atomic_compare_exchange_n(p, &old, v, 0, __ATOMIC_SEQ_CST, __ATOMIC_SEQ_CST); return old; } \
  NX_INLINE nx_bool nx_atom_add_##K(C* p, C v, C* was) { C r; *was = __atomic_fetch_add(p, v, __ATOMIC_SEQ_CST); return nx_add_##K(*was, v, &r); } \
  NX_INLINE nx_bool nx_atom_sub_##K(C* p, C v, C* was) { C r; *was = __atomic_fetch_sub(p, v, __ATOMIC_SEQ_CST); return nx_sub_##K(*was, v, &r); }
#else
#define NX_FENCE() ((void)0)
#define NX_ATOM(K, C) \
  NX_INLINE C nx_atom_load_##K(C* p) { return *p; } \
  NX_INLINE void nx_atom_store_##K(C* p, C v) { *p = v; } \
  NX_INLINE C nx_atom_cas_##K(C* p, C old, C v) { C was = *p; if (was == old) *p = v; return was; } \
  NX_INLINE nx_bool nx_atom_add_##K(C* p, C v, C* was) { *was = *p; return nx_add_##K(*was, v, p); } \
  NX_INLINE nx_bool nx_atom_sub_##K(C* p, C v, C* was) { *was = *p; return nx_sub_##K(*was, v, p); }
#endif
NX_ATOM(I32, int32_t)
NX_ATOM(U32, uint32_t)
NX_ATOM(I64, nx_i64)
NX_ATOM(U64, nx_u64)
#endif

/* ---- Bloques sin dueño ----
   Uno que se deja aparte pasa a una ficha, que no se mueve ni se devuelve nunca: al quedar libre se vuelve a usar con otra
   edad, y así quien guarde un número viejo se entera. `open`: cuántos lo miran, o -1 si alguien lo cambia. */
typedef struct nx_raw_entry { void* p; nx_i64 n, c, age, open; struct nx_raw_entry* next; } nx_raw_entry;
NX_OWN(NX_STATE nx_raw_entry* nx_raw_spare;)
#define NX_ENTRY(i) ((nx_raw_entry*)(intptr_t)(i))
#ifdef NX_ATOMIC
#define NX_RAW_GATE(x) nx_gate_close(); x nx_gate_open();
#else
#define NX_RAW_GATE(x) x
#endif
static nx_i64 nx_raw_disown(void* p, nx_i64 n, nx_i64 c) {
  nx_raw_entry* e;
  NX_RAW_GATE(e = nx_raw_spare; if (e) nx_raw_spare = e->next;)
  if (!e) { e = (nx_raw_entry*)malloc(sizeof *e); if (!e) nx_oom(); e->age = e->open = 0; }
  e->p = p; e->n = n; e->c = c; e->next = 0; return (nx_i64)(intptr_t)e;
}
NX_INLINE nx_i64 nx_raw_age(nx_i64 i) { return NX_ENTRY(i)->age; }
static NX_NORETURN NX_COLD void nx_raw_busy(nx_u64 at, nx_i64 open) { nx_fail(at, open < 0 ? "este bloque lo está cambiando alguien" : "este bloque lo está mirando alguien"); }
static void* nx_raw_lend(nx_u64 at, nx_i64 i, nx_i64 age, nx_bool edit, nx_i64* n, nx_i64* c) {
  nx_raw_entry* e = NX_ENTRY(i); nx_i64 open;
  do {
    open = nx_atom_load_I64(&e->open);
    if (nx_atom_load_I64(&e->age) != age) nx_fail(at, "este bloque ya volvió a tener dueño");
    if (open < 0 || (edit && open)) nx_raw_busy(at, open);
  } while (nx_atom_cas_I64(&e->open, open, edit ? -1 : open + 1) != open);
  if (nx_atom_load_I64(&e->age) != age) nx_fail(at, "este bloque ya volvió a tener dueño");
  *n = e->n; *c = e->c; return e->p;
}
NX_INLINE void nx_raw_return(nx_i64 i, nx_bool edit, void* p, nx_i64 n, nx_i64 c) {
  nx_raw_entry* e = NX_ENTRY(i); nx_i64 was;
  if (edit) { e->p = p; e->n = n; e->c = c; nx_atom_store_I64(&e->open, 0); } else (void)nx_atom_sub_I64(&e->open, 1, &was);
}
static void* nx_raw_adopt(nx_u64 at, nx_i64 i, nx_i64 age, nx_i64* n, nx_i64* c) {
  void* p = nx_raw_lend(at, i, age, 1, n, c); nx_raw_entry* e = NX_ENTRY(i);
  nx_atom_store_I64(&e->age, age + 1); nx_atom_store_I64(&e->open, 0);
  NX_RAW_GATE(e->next = nx_raw_spare; nx_raw_spare = e;)
  return p;
}
