/* ---- Memoria ---- */
/* Las pruebas cuentan cada reserva para comprobar lo que dice `nexo check --costs`. */
#ifdef NX_AUDIT
NX_OWN(NX_STATE NX_LOCAL nx_u64 nx_allocs;)
#define NX_COUNT() (nx_allocs++)
static NX_NORETURN NX_COLD void nx_audit(nx_u64 at, const char* what, nx_u64 n) {
  fprintf(stderr, "auditoría: %s y ha hecho %llu reservas en %s:%u:%u\n", what, (unsigned long long)n, nx_files[at >> 48], (unsigned)(at >> 20 & 0xFFFFFFF), (unsigned)(at & 0xFFFFF)); fflush(stderr); _Exit(99);
}
#else
#define NX_COUNT() ((void)0)
#endif
/* Lo pequeño, casi todo lo que pide un programa, se reparte en tacos de 64 KB con sitios de un solo tamaño (rt/heap.n). Aquí está cómo son, y lo que da el
   sistema. Un sitio no lleva cabecera, así que cabe más en la memoria rápida. Los tacos salen de un tramo de direcciones que se aparta una vez: por la dirección se sabe si algo es de aquí y en qué taco está.
   Un taco vacío sirve para cualquier tamaño, y si sobran muchos se devuelve su memoria al sistema. Si no se puede apartar el tramo, o se acaba, se
   pide a la biblioteca de C, como lo grande. También en un módulo de Python y cuando se vigila la memoria.
   Con varios hilos, cada uno tiene su montón y sus tacos, y solo él los toca. Lo que suelta otro se deja en `back`, la lista de recados del dueño, que la
   recoge cuando se queda sin sitios. El montón de un hilo que acaba, con lo que aún viva dentro, es para el siguiente que empiece. */
#if defined(__SANITIZE_ADDRESS__)
#define NX_PLAIN
#elif defined(__has_feature)
#if __has_feature(address_sanitizer)
#define NX_PLAIN
#endif
#endif
#if !defined(NX_PLAIN) && (defined(NX_PYTHON) || UINTPTR_MAX < UINT64_MAX)
#define NX_PLAIN
#endif
#ifndef NX_PLAIN
#define NX_SLAB ((size_t)65536)
#define NX_SLAB_HEAD ((size_t)64)
#define NX_SLAB_SPAN ((size_t)1 << 36)
#define NX_SMALL_MOST ((size_t)1024)
/* `made`: hasta dónde se han preparado sus sitios. `cold`: vacío, y su memoria, menos la primera página, devuelta. */
typedef struct nx_slab { struct nx_slab *next, *prev; void* free; uint32_t used, made, most, size; struct nx_heap_s* heap; nx_bool full, cold; } nx_slab;
typedef struct nx_heap_s {
  void* (NX_ABI *more)(size_t n); void (NX_ABI *less)(nx_slab* s); void (NX_ABI *away)(nx_slab* s, void* p);
  uintptr_t base; char *at, *end; size_t had; /* el tramo, que es de todos, y lo que queda del último trozo que se le pidió */
  nx_slab* idle; size_t warm, live;
  nx_i64 back, taken;
  nx_slab* open[NX_SMALL_MOST / 16 + 1]; /* los que tienen sitio, por tamaño */
} nx_heap_s;
#ifndef NX_GUEST
typedef struct { uintptr_t base; nx_i64 top, state; } nx_span_s; /* 1: se está apartando; 2: ya se intentó */
#ifdef NX_THREADS
#define nx_heap (*nx_heap_mine)
#endif
#ifndef NX_UNIT
#ifndef _WIN32
#include <sys/mman.h>
#endif
static nx_bool nx_heap_ready(void* p, size_t n) {
#ifdef _WIN32
  return VirtualAlloc(p, n, MEM_COMMIT, PAGE_READWRITE) != 0;
#else
  return mprotect(p, n, PROT_READ | PROT_WRITE) == 0;
#endif
}
/* Devuelve la memoria de un taco, menos su primera página, que dice qué es. Hay equipos con páginas de 16 KB, como los Mac de ahora, y de 64. */
static void nx_heap_return(char* s) {
#ifdef _WIN32
  VirtualFree(s + 4096, NX_SLAB - 4096, MEM_DECOMMIT);
#else
  size_t page = (size_t)sysconf(_SC_PAGESIZE);
  if (page >= NX_SLAB) return;
#ifdef __APPLE__
  madvise(s + page, NX_SLAB - page, MADV_FREE_REUSABLE);
#else
  madvise(s + page, NX_SLAB - page, MADV_DONTNEED);
#endif
#endif
}
static void* nx_slab_more(size_t n);
static void nx_slab_less(nx_slab* s);
static void nx_slab_away(nx_slab* s, void* p);
#define NX_NOWHERE ((uintptr_t)0 - NX_SLAB_SPAN) /* sin tramo: ninguna dirección es de aquí, y nulo tampoco */
NX_STATE nx_span_s nx_span = { NX_NOWHERE, 0, 0 };
#ifdef NX_THREADS
/* Un hilo empieza sin montón. Lo toma la primera vez que pide algo, y no lo cambia hasta que acaba. */
static void* nx_heap_first(size_t n);
NX_STATE nx_heap_s nx_heap_none = { nx_heap_first, nx_slab_less, nx_slab_away, NX_NOWHERE, 0, 0, 0, 0, 0, 0, 0, 0, {0} };
NX_STATE NX_LOCAL nx_heap_s* nx_heap_mine = &nx_heap_none;
#else
NX_STATE nx_heap_s nx_heap = { nx_slab_more, nx_slab_less, nx_slab_away, NX_NOWHERE, 0, 0, 0, 0, 0, 0, 0, 0, {0} };
#endif
static void nx_span_open(void) {
  char* p;
  if (NX_READ(&nx_span.state) == 2) return;
#ifdef NX_THREADS
  if (!NX_SWAP_IF(&nx_span.state, 0, 1)) { while (NX_READ(&nx_span.state) != 2) nx_give_way(); return; }
#endif
#ifdef _WIN32
  p = (char*)VirtualAlloc(0, NX_SLAB_SPAN, MEM_RESERVE, PAGE_NOACCESS); /* ya va de 64 en 64 KB */
  if (p) nx_span.base = (uintptr_t)p;
#else
  p = (char*)mmap(0, NX_SLAB_SPAN + NX_SLAB, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
  if (p != (char*)MAP_FAILED) nx_span.base = (uintptr_t)p + ((NX_SLAB - ((uintptr_t)p & (NX_SLAB - 1))) & (NX_SLAB - 1));
#endif
  NX_ADD(&nx_span.state, 2 - nx_span.state);
}
#ifdef NX_THREADS
#define NX_HEAPS 96
NX_STATE nx_heap_s nx_heaps[NX_HEAPS];
static void nx_heap_take(void) {
  int i;
  if (nx_heap_mine != &nx_heap_none) return;
  nx_span_open(); if (nx_span.base == NX_NOWHERE) return;
  for (i = 0; i < NX_HEAPS; i++) if (!NX_READ(&nx_heaps[i].taken) && NX_SWAP_IF(&nx_heaps[i].taken, 0, 1)) {
    nx_heap_s* h = nx_heaps + i;
    if (!h->more) { h->less = nx_slab_less; h->away = nx_slab_away; h->base = nx_span.base; h->more = nx_slab_more; }
    nx_heap_mine = h; return;
  }
}
static void* nx_heap_first(size_t n) { nx_heap_take(); return nx_heap_mine == &nx_heap_none ? malloc(n) : nx_slab_more(n); }
static void nx_heap_leave(void) { nx_heap_s* h = nx_heap_mine; if (h != &nx_heap_none) { nx_heap_mine = &nx_heap_none; NX_ADD(&h->taken, -1); } }
#endif
_Static_assert(offsetof(nx_slab, used) == 24 && offsetof(nx_slab, heap) == 40 && offsetof(nx_slab, cold) == 49 && sizeof(nx_slab) <= 64, "un taco no es como lo ve rt/heap.n");
_Static_assert(offsetof(nx_heap_s, base) == 24 && offsetof(nx_heap_s, idle) == 56 && offsetof(nx_heap_s, back) == 80 && offsetof(nx_heap_s, open) == 96, "un montón no es como lo ve rt/heap.n");
_Static_assert(NX_SLAB_SPAN == 68719476736 && offsetof(nx_span_s, top) == 8, "el tramo no es como lo ve rt/heap.n");
/* Lo que pide rt/heap.n (std/raw.n). */
static inline nx_i64 nx_spot_heap_mine(void) { return NX_ADDR(&nx_heap); }
static inline nx_i64 nx_spot_heap_span(void) { return NX_ADDR(&nx_span); }
static inline nx_i64 nx_spot_heap_slab(nx_i64 p) { return NX_ADDR(NX_LAY(p, 0) - ((uintptr_t)p & (NX_SLAB - 1))); }
/* Aparta el tramo, si no lo está. 0: no se puede. */
static inline nx_i64 nx_spot_heap_map(void) { nx_span_open(); return nx_span.base == NX_NOWHERE ? 0 : NX_ADDR(nx_span.base); }
static inline nx_bool nx_spot_heap_ready(nx_i64 at, nx_i64 n) { return nx_heap_ready(NX_LAY(at, 0), (size_t)n); }
static inline nx_i64 nx_spot_heap_big(nx_i64 n) { return NX_ADDR(malloc((size_t)n)); }
static inline void nx_spot_heap_return(nx_i64 s) { nx_heap_return(NX_LAY(s, 0)); }
/* Vuelve a tener su memoria. */
static inline nx_bool nx_spot_heap_rewarm(nx_i64 s) {
#ifdef _WIN32
  return nx_heap_ready(NX_LAY(s, 4096), NX_SLAB - 4096);
#elif defined(__APPLE__)
  size_t page = (size_t)sysconf(_SC_PAGESIZE); madvise(NX_LAY(s, page), NX_SLAB - page, MADV_FREE_REUSE); return 1;
#else
  (void)s; return 1;
#endif
}
#endif
#endif
#endif
