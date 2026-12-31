/* ---- Pedir y soltar. Lo que no es lo de siempre está en rt/heap.n ---- */
#ifndef NX_PLAIN
#ifndef NX_GUEST
#ifndef NX_UNIT
static void* nx_slab_more(size_t n) { return NX_LAY(nx_heap_more((nx_i64)n), 0); }
static void nx_slab_less(nx_slab* s) { nx_heap_less(NX_ADDR(s)); }
static void nx_slab_away(nx_slab* s, void* p) { nx_heap_away(NX_ADDR(s), NX_ADDR(p)); }
#elif defined(NX_THREADS)
extern nx_span_s nx_span;
extern NX_LOCAL nx_heap_s* nx_heap_mine;
#else
extern nx_heap_s nx_heap;
#endif
#endif
/* Este hilo acaba: su montón queda para otro. */
#ifdef NX_GUEST
#define nx_heap_leave() ((void)nx_host->at(24))
#elif !defined(NX_THREADS)
#define nx_heap_take() ((void)0)
#define nx_heap_leave() ((void)0)
#endif
#define NX_SLAB_OF(p) ((nx_slab*)((uintptr_t)(p) & ~(uintptr_t)(NX_SLAB - 1)))
/* Lo que suelta un hilo que aún no tiene montón también puede ser de aquí: el tramo se sabe siempre. */
#if defined(NX_THREADS) && !defined(NX_GUEST)
#define NX_OURS(h, p) ((uintptr_t)(p) - nx_span.base < NX_SLAB_SPAN)
#else
#define NX_OURS(h, p) ((uintptr_t)(p) - (h)->base < NX_SLAB_SPAN)
#endif
#if defined(NX_THREADS) || defined(NX_GUEST)
#define NX_ALIEN(h, s) NX_UNLIKELY((s)->heap != (h))
#else
#define NX_ALIEN(h, s) 0
#endif
NX_INLINE void* nx_get(size_t n) {
  nx_heap_s* h; nx_slab* s; void* p;
  if (n > NX_SMALL_MOST) return malloc(n);
  h = &nx_heap; n += !n; s = h->open[(n + 15) >> 4];
  if (NX_UNLIKELY(!s || !s->free)) return h->more(n);
  p = s->free; s->free = *(void**)p; s->used++; return p;
}
static NX_APARTE void nx_free(void* p) {
  nx_heap_s* h = &nx_heap; nx_slab* s;
  if (!NX_OURS(h, p)) { free(p); return; }
  s = NX_SLAB_OF(p); if (NX_ALIEN(h, s)) { h->away(s, p); return; }
  *(void**)p = s->free; s->free = p;
  if (NX_UNLIKELY(!--s->used | s->full)) h->less(s);
}
static void* nx_get_zero(size_t n) { void* p; if (n > NX_SMALL_MOST) return calloc(1, n); p = nx_get(n); if (p) memset(p, 0, n); return p; }
/* Como `realloc`. Encoger no muda. */
static void* nx_get_more(void* old, size_t n) {
  size_t had; void* p;
  if (!old) return nx_get(n);
  if (!NX_OURS(&nx_heap, old)) return realloc(old, n ? n : 1);
  had = NX_SLAB_OF(old)->size; if (n <= had) return old;
  p = nx_get(n); if (!p) return 0;
  memcpy(p, old, had); nx_free(old); return p;
}
#else
#define nx_heap_leave() ((void)0)
#define nx_get(n) malloc((n) != 0 ? (n) : 1)
#define nx_get_zero(n) calloc(1, (n) != 0 ? (n) : 1)
#define nx_get_more(p, n) realloc((p), (n) != 0 ? (n) : 1)
static void nx_free(void* p) { free(p); }
#endif
static NX_APARTE void* nx_alloc(size_t n) { void* p = nx_get(n); NX_COUNT(); if (!p) nx_oom(); return p; }
static NX_APARTE void* nx_zalloc(size_t n) { void* p = nx_get_zero(n); NX_COUNT(); if (!p) nx_oom(); return p; }
static NX_APARTE void* nx_realloc(void* q, size_t n) { void* p = nx_get_more(q, n); NX_COUNT(); if (!p) nx_oom(); return p; }
static size_t nx_bytes(nx_i64 n, size_t each) {
  if (n < 0 || (nx_u64)n > (nx_u64)PTRDIFF_MAX / each) nx_oom();
  return (size_t)n * each;
}

/* ---- String: UTF-8 inmutable. Copiar y trocear comparten el búfer. Lo que se hace con él está en rt/texts.n ---- */
/* Cuentas de lo que tienen varios a la vez. Con varios hilos son atómicas todas, en todo el programa: así
   ninguna se toca de las dos formas. Lo que cuesta lo mide `medidas/contador.sh`. */
#if defined(NX_ATOMIC) && defined(_MSC_VER) && !defined(__clang__)
#define NX_HOLD(rc) ((void)NX_ADD(&(rc), 1))
#define NX_LEAVE(rc) (NX_ADD(&(rc), -1) == 0)
#define NX_ALONE(rc) (NX_READ(&(rc)) == 1)
#elif defined(NX_ATOMIC)
#define NX_HOLD(rc) ((void)__atomic_fetch_add(&(rc), 1, __ATOMIC_RELAXED))
#define NX_LEAVE(rc) (__atomic_sub_fetch(&(rc), 1, __ATOMIC_ACQ_REL) == 0)
#define NX_ALONE(rc) (__atomic_load_n(&(rc), __ATOMIC_ACQUIRE) == 1)
#else
#define NX_HOLD(rc) ((void)(rc)++)
#define NX_LEAVE(rc) (--(rc) == 0)
#define NX_ALONE(rc) ((rc) == 1)
#endif
typedef struct { nx_i64 rc, used, cap; char data[1]; } nx_strbuf;
/* ¿Se puede escribir en el sitio que le sobra? Con varios hilos, solo si no lo tiene nadie más: otro podría estar
   escribiendo detrás del mismo texto. */
#ifdef NX_ATOMIC
#define NX_SPARE(b) (NX_ALONE((b)->rc) ? (b)->cap - (b)->used : 0)
#else
#define NX_SPARE(b) ((b)->cap - (b)->used)
#endif
/* Cómo está hecho lo dice rt/texts.n: nadie fuera de ahí mira `p` y `n`, se leen con nx_str_p y nx_str_n. */
typedef struct { const char* p; nx_i64 n; nx_strbuf* b; } nx_str;
#define NX_SHORT 23
_Static_assert(sizeof(nx_str) == 24 && offsetof(nx_strbuf, data) == 24, "un texto no es como lo ve rt/texts.n");
#define NX_STR(s) { s, (nx_i64)sizeof(s) - 1, 0 }

/* Los búferes de texto que alguien ha pedido mirar, con su número (`test.StorageOf`). Solo está en los programas que lo usan. */
#if defined(NX_WATCH) || defined(NX_VM) || defined(NX_GUEST)
typedef struct { nx_i64 at, id; } nx_watched;
typedef struct { nx_watched* p; nx_i64 n, c, last; } nx_watch_s;
NX_OWN(NX_STATE nx_watch_s nx_watch;)
#ifdef NX_GUEST
#define NX_WATCHES() ((nx_watch_s*)nx_host->at(28))
#else
#define NX_WATCHES() (&nx_watch)
#endif
static NX_COLD void nx_text_gone(nx_i64 at) {
  nx_watch_s* w = NX_WATCHES(); nx_i64 i;
  nx_gate_close();
  for (i = w->n; i-- > 0;) if (w->p[i].at == at) { w->p[i] = w->p[w->n - 1]; NX_ADD(&w->n, -1); break; }
  nx_gate_open();
}
#ifdef NX_GUEST
#define NX_TEXT_GONE(at) do { if (NX_WATCHES()) nx_text_gone(at); } while (0)
#else
#define NX_TEXT_GONE(at) do { if (NX_UNLIKELY(NX_READ(&nx_watch.n))) nx_text_gone(at); } while (0)
#endif
#else
#define NX_TEXT_GONE(at) ((void)0)
#endif

/* ---- Lo que piden los textos ---- */
NX_INLINE nx_i64 nx_lay_new(nx_i64 n) { return NX_ADDR(nx_alloc((size_t)n)); }
NX_INLINE nx_i64 nx_lay_grow(nx_i64 at, nx_i64 n) { NX_TEXT_GONE(at); /* quien sigue los textos: el que crece ya no es el de antes, aunque se quede en su sitio */ return NX_ADDR(nx_realloc(NX_LAY(at, 0), (size_t)n)); }
NX_INLINE void nx_lay_free(nx_i64 at) { NX_TEXT_GONE(at); nx_free(NX_LAY(at, 0)); }
NX_INLINE void nx_lay_share(nx_i64 at) { NX_HOLD(*(nx_i64*)(void*)NX_LAY(at, 0)); }
NX_INLINE nx_bool nx_lay_unshare(nx_i64 at) { return NX_LEAVE(*(nx_i64*)(void*)NX_LAY(at, 0)); }
NX_INLINE nx_i64 nx_lay_unused(nx_i64 at) { nx_strbuf* b = (nx_strbuf*)(void*)NX_LAY(at, 0); return NX_SPARE(b); }
NX_INLINE void nx_lay_out(nx_i64 at, nx_i64 n) { nx_out_bytes(NX_LAY(at, 0), n); }

