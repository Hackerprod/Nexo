/* Cambiar los valores vivos de un ejecutable cuando cambia su tipo (F0-D17 §7, H3). Va en la biblioteca del cambio, no en el ejecutable: a quien no
   cambia nada no le cuesta nada. Las tablas las escribe nexo/cgen/alive.n; lo mismo, para `nexo run`, está en nexo/vm/alive.n.

   Con todos los hilos parados, primero se mira y se construye aparte: cada valor de un tipo que cambia, donde vaya a estar; `Upgrade` da los que lo
   piden. Si algo no va, se tira lo construido y el programa sigue como estaba. Lo segundo ya no puede fallar: lo que apuntaba a los valores viejos pasa a
   apuntar a los nuevos, y cada función a medias sigue en la nueva cuando le toque. */
#include <setjmp.h>
/* ¿Está en los datos del ejecutable o de lo que trajo un cambio? De un valor, eso solo es una constante: no es de nadie y nadie la suelta. */
#ifdef __linux__
#include <link.h>
static int na_inside(struct dl_phdr_info* d, size_t n, void* at) {
  int i; (void)n;
  for (i = 0; i < d->dlpi_phnum; i++) if (d->dlpi_phdr[i].p_type == PT_LOAD && (uintptr_t)at - (d->dlpi_addr + d->dlpi_phdr[i].p_vaddr) < d->dlpi_phdr[i].p_memsz) return 1;
  return 0;
}
static nx_bool na_constant(void* p) { return dl_iterate_phdr(na_inside, p) != 0; }
#elif defined(_WIN32)
static nx_bool na_constant(void* p) { MEMORY_BASIC_INFORMATION m; return VirtualQuery(p, &m, sizeof m) && m.Type == MEM_IMAGE; }
#else
#include <dlfcn.h>
static nx_bool na_constant(void* p) { Dl_info i; return dladdr(p, &i) != 0; }
#endif
enum { NA_LEAF, NA_LIST, NA_SLICE, NA_ARRAY, NA_STRUCT, NA_ENUM, NA_SHARED, NA_COMMON, NA_HELD, NA_FUTURE, NA_OTHER, NA_STRING, NA_CLOSURE, NA_ID };
enum { NA_REF = 1, NA_DROP = 2, NA_IDLE = 4 /* nadie lo usa después, pero lo miran */, NA_INTO = 8, NA_PIN = 16, NA_TORN = 32, NA_ALIAS = 64, NA_LATE = 128 /* hay que cerrarlo */ };
/* Una parte de un valor: dónde está y dónde estará; -1, en ninguna parte. `t`: su tipo en `na_types`, o -1 si no lleva nada. */
typedef struct { nx_i64 off, size, to; int t; int flags, drop; } na_part;
typedef struct { int from, n; nx_i64 tag; const char* bad; } na_variant;
typedef struct {
  uint8_t kind, touched, deep, vivo; int elem; nx_i64 size, nsize, n, off, noff; /* `n`: cuántos en un `Array`, o los bytes de la etiqueta */
  int from, parts; nx_bool (NX_ABI *up)(void*, void*); void (NX_ABI *drop)(void*); void (NX_ABI *undo)(void*); nx_bool counts; const char *name, *bad;
} na_type;
/* Un local en un sitio donde se está. `z`: cuál es en lo que da quien está ahí. `l`: su número, y `off`, dónde está en su marco si es `async`. `to`: el
   de la nueva, o -1. */
typedef struct { int t, flags, z, l, to; nx_i64 off, size, nsize; } na_local;
typedef struct { int part, slot, h, from, n, cross, entry, next, busy; const char* why;
#ifdef NX_HOT_OWN
  const nxo_calm* calm; /* hasta uno vacío */
#else
  const char* (NX_ABI *calm)(void**);
#endif
} na_point;
/* Una función nueva para seguir por en medio. */
typedef struct { void* go; void* (NX_ABI *make)(void** z, int entry, void* s, void* cell); int slot, locals, result; nx_i64 apart;
#ifdef NX_HOT_OWN
  const nxo_frame* frame;
#endif
} na_cross;
#ifdef NX_HOT_OWN
/* Las tablas de un cambio del generador propio, que vienen en él. */
struct na_tables {
  const na_part* parts; const na_variant* variants; const na_type* types; void (NX_ABI *const* drops)(void*); const na_local* locals; const na_point* points; const na_cross* crosses; const int (*cares)[2];
  nx_i64 point_n, care_n, most; nx_hot_slot* const* slots;
};
#define na_parts (na_given->parts)
#define na_variants (na_given->variants)
#define na_types (na_given->types)
#define na_drops (na_given->drops)
#define na_locals (na_given->locals)
#define na_points (na_given->points)
#define na_crosses (na_given->crosses)
#define na_cares (na_given->cares)
#define na_point_n (na_given->point_n)
#define na_care_n (na_given->care_n)
#define NA_MOST (na_given->most)
#define nx_hot_all (na_given->slots)
static const char* na_calm(const nxo_calm* c, void** z) { for (; c->calm; c++) if (z[c->z] && !c->calm(z[c->z])) return c->note; return 0; }
/* Un marco nuevo por el que se sigue en medio. */
static void* na_make(const na_cross* c, void** z, int entry, void* s, void* cell) {
  nx_future* v = nxo_frame_new(c->frame, z);
  v->out = *(void**)(void*)((char*)v + c->frame->result); *(int*)(void*)((char*)v + sizeof(nx_future)) = entry < 0 ? -1 : -2 - entry;
  nx_hot_wrap(s, v, cell); return v;
}
#else
#define na_calm(calm, z) ((calm)(z))
#define na_make(c, z, entry, s, cell) ((c)->make((z), (entry), (s), (cell)))
#endif

static nx_bool na_refused(const nx_str* why);
/* ---- Aquí van las tablas ---- */
/* ---- Memoria de esto ---- */
typedef struct { char* p; size_t n, c, each; } na_vec;
static void* na_push(na_vec* v, size_t each) {
  if (v->n == v->c) { v->c = v->c ? v->c * 2 : 32; v->p = (char*)nx_realloc(v->p, v->c * each); }
  return v->p + v->n++ * each;
}
#define NA_PUSH(v, T) ((T*)na_push(&(v), sizeof(T)))
#define NA_AT(v, T, i) ((T*)(v).p + (i))
typedef struct { void **k, **v; size_t n, c; } na_map;
static size_t na_spot(const na_map* m, const void* k) { size_t i = (size_t)(((nx_u64)(uintptr_t)k * UINT64_C(0x9E3779B97F4A7C15)) >> 20) & (m->c - 1); while (m->k[i] && m->k[i] != k) i = (i + 1) & (m->c - 1); return i; }
static void** na_get(const na_map* m, const void* k) { size_t i; if (!m->c) return 0; i = na_spot(m, k); return m->k[i] ? m->v + i : 0; }
static void** na_put(na_map* m, void* k, void* v) {
  size_t i;
  if ((m->n + 1) * 2 > m->c) {
    na_map b; b.c = m->c ? m->c * 2 : 64; b.n = m->n; b.k = (void**)nx_zalloc(b.c * sizeof(void*)); b.v = (void**)nx_zalloc(b.c * sizeof(void*));
    for (i = 0; i < m->c; i++) if (m->k[i]) { size_t j = na_spot(&b, m->k[i]); b.k[j] = m->k[i]; b.v[j] = m->v[i]; }
    nx_free(m->k); nx_free(m->v); *m = b;
  }
  i = na_spot(m, k); if (!m->k[i]) { m->k[i] = k; m->n++; } m->v[i] = v; return m->v + i;
}

typedef struct { void** slot; int t, flags; nx_i64 n; void* now; /* si es de una constante */ } na_loan;
typedef struct { char *old, *now; nx_i64 size; int t; } na_move; /* `t` -1: un trozo que va entero */
typedef struct { char* p; nx_i64 n; } na_range;
typedef struct { void (NX_ABI *drop)(void*); void* p; nx_bool own; } na_end;
typedef struct { nx_hot_call* q; nx_future* f; const na_point* at; void** now; void** z; void* s; } na_frame;
static struct {
  const nx_hot_live* live;
  na_vec want, loans, moves, dead, fresh, freed, ends, late, made, zero, frames, queue, stack, targets, stills; na_map seen, shares, counted, busy;
  nx_i64 count; nx_bool ups, still; /* lo que se copia es de una constante: lo viejo se queda */ char said[900];
} na;
static jmp_buf na_out;

static NX_NORETURN void na_stop(char how, const char* a, const char* b) {
  size_t i; snprintf(na.said, sizeof na.said, "%c %s%s", how, a, b);
  for (i = 0; na.said[i]; i++) if (na.said[i] == '\n' || na.said[i] == '\r') na.said[i] = ' ';
  longjmp(na_out, 1);
}
#define na_yet(why) na_stop('y', why, "")
/* Falla un `Upgrade`: nx_fail viene aquí en vez de acabar el programa. */
static const char* na_name; static nx_u64 na_caught_at;
static NX_NORETURN void na_caught(nx_u64 at, const char* msg) {
  char b[600]; const char* file = nx_files[at >> 48];
  snprintf(b, sizeof b, "%s\t1\tno se pudo convertir un valor: %s en %s:%u:%u", na_name, msg, file, (unsigned)(at >> 20 & 0xFFFFFFF), (unsigned)(at & 0xFFFFF));
  na_stop('n', b, "");
}
static nx_bool na_refused(const nx_str* s) {
  char b[600]; nx_i64 n = nx_str_n(s); int k = snprintf(b, sizeof b, "%s\t1\tno se pudo convertir un valor: ", na_name);
  if (n > (nx_i64)sizeof b - k - 1) n = (nx_i64)sizeof b - k - 1;
  memcpy(b + k, nx_str_p(s), (size_t)n); b[k + n] = 0; na_stop('n', b, ""); return 0;
}

#ifdef NX_HOT_OWN
static nx_bool nx_hot_refused(const nx_str* why) { return na_refused(why); }
#endif

/* ---- Mirar ---- */
static void* na_new(nx_i64 size) {
  void* p;
  if (na.still) { nx_hot_still* s = (nx_hot_still*)nx_zalloc((size_t)size + 1 + sizeof(nx_hot_still)); s->n = size; *NA_PUSH(na.fresh, void*) = s; *NA_PUSH(na.stills, void*) = s; return s + 1; }
  p = nx_zalloc((size_t)size + 1); *NA_PUSH(na.fresh, void*) = p; return p;
}
static void na_loan_at(void** slot, int t, nx_i64 n, int flags) { na_loan* l = NA_PUSH(na.loans, na_loan); l->slot = slot; l->t = t; l->n = n; l->flags = flags; l->now = 0; }
static void na_want(void* p) { *NA_PUSH(na.want, char*) = (char*)p; }
static int NX_SYS na_order(const void* a, const void* b) { const char *x = *(char* const*)a, *y = *(char* const*)b; return x < y ? -1 : x > y; }
/* ¿Apunta alguien ahí dentro? */
static nx_bool na_wanted(const char* p, nx_i64 size) {
  size_t a = 0, b = na.want.n;
  while (a < b) { size_t m = (a + b) / 2; if (*NA_AT(na.want, char*, m) < p) a = m + 1; else b = m; }
  return a < na.want.n && *NA_AT(na.want, char*, a) < p + (size ? size : 1);
}
static nx_i64 na_tag(const na_type* d, const char* p) { uint32_t w; if (d->n == 1) return (uint8_t)p[d->off]; memcpy(&w, p + d->off, 4); return w; }
/* Apunta quién mira a quién y qué llamadas `async` hay. `slots`: los punteros de aquí se quedan donde están; los de lo que cambia se apuntan al hacerlo. */
static void na_see(int t, char* p, nx_bool slots) {
  const na_type* d; int i; nx_i64 k;
  if (t < 0) return;
  d = na_types + t; if (!d->deep) return;
  switch (d->kind) {
  case NA_LIST: { nx_u8s* l = (nx_u8s*)p; if (na_types[d->elem].deep) for (k = 0; k < l->n; k++) na_see(d->elem, (char*)l->p + k * na_types[d->elem].size, slots || !d->touched); break; }
  case NA_SLICE: { nx_part* s = (nx_part*)p; if (s->n > 0) { na_want((void*)s->p); if (slots) na_loan_at((void**)(void*)&s->p, d->elem, s->n, 0); } break; }
  case NA_ARRAY: for (k = 0; k < d->n; k++) na_see(d->elem, p + k * na_types[d->elem].size, slots); break;
  case NA_STRUCT: case NA_CLOSURE: case NA_ENUM: {
    int from = d->from, n = d->parts;
    if (d->kind == NA_ENUM) { nx_i64 g = na_tag(d, p); if (g >= d->parts) return; from = na_variants[d->from + g].from; n = na_variants[d->from + g].n; }
    for (i = from; i < from + n; i++) { const na_part* x = na_parts + i;
      if (x->flags & NA_REF) { void** r = (void**)(void*)(p + x->off); if (*r) { na_want(*r); if (slots) na_loan_at(r, x->t, 1, 0); } } else na_see(x->t, p + x->off, slots); }
    break; }
  case NA_SHARED: case NA_COMMON: case NA_HELD: { char* s = *(char**)(void*)p; if (s && na_types[d->elem].deep && !na_get(&na.seen, s)) { na_put(&na.seen, s, s); na_see(d->elem, s + d->off, !d->touched); } break; }
  case NA_FUTURE: { void* f = *(void**)(void*)p; if (f) *NA_PUSH(na.queue, void*) = f; break; }
  case NA_OTHER: if (!d->touched) na_yet("hay a medias un generador, o un bloque de `std.mem`, que puede mirar lo que cambia"); break;
  default: break;
  }
}
/* La memoria que tiene dentro un valor que se hace de nuevo: nadie puede estar mirándola. */
static void na_inner(int t, char* p) {
  const na_type* d; int i; nx_i64 k;
  if (t < 0) return;
  d = na_types + t;
  switch (d->kind) {
  case NA_LIST: { nx_u8s* l = (nx_u8s*)p; nx_i64 e; na_range* r; if (!l->p || !l->n) break; e = na_types[d->elem].size; r = NA_PUSH(na.dead, na_range); r->p = (char*)l->p; r->n = l->n * e; for (k = 0; k < l->n; k++) na_inner(d->elem, (char*)l->p + k * e); break; }
  case NA_STRING: { nx_strbuf* b = nx_str_buf((nx_str*)(void*)p); if (b) { na_range* r = NA_PUSH(na.dead, na_range); r->p = b->data; r->n = b->used; } break; }
  case NA_ARRAY: for (k = 0; k < d->n; k++) na_inner(d->elem, p + k * na_types[d->elem].size); break;
  case NA_STRUCT: case NA_CLOSURE: case NA_ENUM: {
    int from = d->from, n = d->parts;
    if (d->kind == NA_ENUM) { nx_i64 g = na_tag(d, p); if (g >= d->parts) return; from = na_variants[d->from + g].from; n = na_variants[d->from + g].n; }
    for (i = from; i < from + n; i++) if (!(na_parts[i].flags & NA_REF)) na_inner(na_parts[i].t, p + na_parts[i].off);
    break; }
  default: break;
  }
}
/* ¿No queda nada que soltar? Entonces ya se movió, o da igual. */
static nx_bool na_empty(int t, const char* p) {
  const na_type* d; int i; nx_i64 k;
  if (t < 0) return 1;
  d = na_types + t;
  if (d->vivo) return !p[0];
  switch (d->kind) {
  case NA_LEAF: return !d->drop;
  case NA_LIST: return !((const nx_u8s*)(const void*)p)->p;
  case NA_ID: return !*(const nx_i64*)(const void*)p;
  case NA_STRING: return (intptr_t)((const nx_str*)(const void*)p)->b <= 0;
  case NA_SHARED: case NA_COMMON: case NA_HELD: case NA_FUTURE: return !*(void* const*)(const void*)p;
  case NA_ARRAY: for (k = 0; k < d->n; k++) if (!na_empty(d->elem, p + k * na_types[d->elem].size)) return 0; return 1;
  case NA_STRUCT: case NA_CLOSURE: case NA_ENUM: {
    int from = d->from, n = d->parts;
    if (d->kind == NA_ENUM) { nx_i64 g = na_tag(d, p); if (g >= d->parts) return 1; from = na_variants[d->from + g].from; n = na_variants[d->from + g].n; }
    for (i = from; i < from + n; i++) if (!(na_parts[i].flags & NA_REF) && !na_empty(na_parts[i].t, p + na_parts[i].off)) return 0;
    return 1; }
  case NA_SLICE: return 1;
  default: return 0;
  }
}

/* ---- Hacer los nuevos ---- */
static void na_moved(char* old, char* now, nx_i64 size, int t) { na_move* m; if (na.still || !na_wanted(old, t < 0 ? size : 1)) return; m = NA_PUSH(na.moves, na_move); m->old = old; m->now = now; m->size = size; m->t = t; }
static void na_end_with(void (NX_ABI *drop)(void*), void* p, na_vec* list, nx_bool own) { na_end* e; if (!drop || (na.still && list != &na.made)) return; e = (na_end*)na_push(list, sizeof(na_end)); e->drop = drop; e->p = p; e->own = own; }
/* Los punteros de algo que se ha copiado entero a `p`. */
static void na_slots(int t, char* p) {
  const na_type* d; int i; nx_i64 k;
  if (t < 0) return;
  d = na_types + t; if (!d->deep) return;
  switch (d->kind) {
  case NA_SLICE: { nx_part* s = (nx_part*)p; if (s->n > 0) na_loan_at((void**)(void*)&s->p, d->elem, s->n, 0); break; }
  case NA_ARRAY: for (k = 0; k < d->n; k++) na_slots(d->elem, p + k * na_types[d->elem].size); break;
  case NA_STRUCT: case NA_CLOSURE: case NA_ENUM: {
    int from = d->from, n = d->parts;
    if (d->kind == NA_ENUM) { nx_i64 g = na_tag(d, p); if (g >= d->parts) return; from = na_variants[d->from + g].from; n = na_variants[d->from + g].n; }
    for (i = from; i < from + n; i++) { const na_part* x = na_parts + i; if (x->flags & NA_REF) { void** r = (void**)(void*)(p + x->off); if (*r) na_loan_at(r, x->t, 1, 0); } else na_slots(x->t, p + x->off); }
    break; }
  default: break;
  }
}
static NX_NORETURN void na_never(const na_type* d, const char* why) { char b[860]; snprintf(b, sizeof b, "%s\t0\t%s", d->name, why); na_stop('n', b, ""); }
static void na_turn(int t, char* p, char* to, nx_i64 size);
/* De algo que sobra, lo que comparte con otros y también cambia: pasa como los demás, para que la cuenta siga bien, y se suelta lo nuevo. */
static void na_strip(int t, char* p) {
  const na_type* d = t < 0 ? 0 : na_types + t; int i; nx_i64 k;
  if (!d || !d->touched) return;
  switch (d->kind) {
  case NA_LIST: { nx_u8s* l = (nx_u8s*)p; for (k = 0; k < l->n; k++) na_strip(d->elem, (char*)l->p + k * na_types[d->elem].size); break; }
  case NA_ARRAY: for (k = 0; k < d->n; k++) na_strip(d->elem, p + k * na_types[d->elem].size); break;
  case NA_STRUCT: case NA_CLOSURE: case NA_ENUM: {
    int from = d->from, n = d->parts;
    if (d->kind == NA_ENUM) { nx_i64 g = na_tag(d, p); if (g >= d->parts) return; from = na_variants[d->from + g].from; n = na_variants[d->from + g].n; }
    for (i = from; i < from + n; i++) if (!(na_parts[i].flags & NA_REF)) na_strip(na_parts[i].t, p + na_parts[i].off);
    break; }
  case NA_SHARED: case NA_COMMON: {
    char *s = *(char**)(void*)p, *c; na_range* r;
    if (!s) return;
    if (d->undo) { c = (char*)na_new(sizeof(void*)); na_turn(t, p, c, sizeof(void*)); na_end_with(d->undo, c, &na.ends, 1); r = NA_PUSH(na.zero, na_range); r->p = p; r->n = sizeof(void*); }
    /* En lo nuevo no hay ninguno así: todos los que lo tienen sobran. */
    else if (!na_get(&na.seen, s + 1)) { na_put(&na.seen, s + 1, s); na_strip(d->elem, s + d->off); }
    break; }
  default: break;
  }
}
/* El valor de `p` como lo quiere lo nuevo, en `to`, que está a cero. El de antes no se toca. */
static void na_turn(int t, char* p, char* to, nx_i64 size) {
  const na_type* d = t < 0 ? 0 : na_types + t; int i; nx_i64 k;
  if (!d || !d->touched) { memcpy(to, p, (size_t)size); na_moved(p, to, size, -1); na_slots(t, to); return; }
  na_moved(p, to, d->nsize, t);
  if (d->bad) na_never(d, d->bad);
  switch (d->kind) {
  case NA_LIST: {
    nx_u8s *l = (nx_u8s*)p, *m = (nx_u8s*)to; const na_type* e = na_types + d->elem;
    if (!l->p) return;
    if (l->n) m->p = (uint8_t*)na_new(l->n * e->nsize);
    m->n = m->c = l->n;
    for (k = 0; k < l->n; k++) na_turn(d->elem, (char*)l->p + k * e->size, (char*)m->p + k * e->nsize, e->size);
    if (!na.still) *NA_PUSH(na.freed, void*) = l->p;
    return; }
  case NA_ARRAY: for (k = 0; k < d->n; k++) na_turn(d->elem, p + k * na_types[d->elem].size, to + k * na_types[d->elem].nsize, na_types[d->elem].size); return;
  case NA_SLICE: memcpy(to, p, (size_t)size); na_slots(t, to); return;
  case NA_STRUCT: case NA_CLOSURE: case NA_ENUM: {
    int from = d->from, n = d->parts;
    if (d->up) {
      na_range* r;
      na_name = d->name; na.ups = 1; na.count += !na.still;
      if (!d->up(p, to)) na_yet("");
      na_end_with(d->undo, to, &na.made, 0); na_end_with(d->drop, p, &na.ends, 0);
      if (na.still) return;
      if (na_wanted(p, d->size)) { r = NA_PUSH(na.dead, na_range); r->p = p; r->n = d->size; }
      if (na.want.n) na_inner(t, p);
      return;
    }
    if (d->vivo) to[0] = p[0];
    if (d->kind == NA_ENUM) {
      const na_variant* v; nx_i64 g = na_tag(d, p), h; uint32_t w;
      if (g >= d->parts) h = g; else { v = na_variants + d->from + g; if (v->bad) na_never(d, v->bad); h = v->tag; if (h != g) na.count += !na.still; }
      if (d->noff < 0) { w = (uint32_t)h; memcpy(to + ~d->noff, &w, 4); } else to[d->noff] = (char)h;
      if (g >= d->parts) return;
      from = v->from; n = v->n;
    } else if (d->counts) na.count += !na.still;
    for (i = from; i < from + n; i++) {
      const na_part* x = na_parts + i;
      if (x->flags & NA_REF) { void** r = (void**)(void*)(to + x->to); *r = *(void**)(void*)(p + x->off); if (*r) na_loan_at(r, x->t, 1, 0); }
      else if (x->to >= 0) na_turn(x->t, p + x->off, to + x->to, x->size);
      else {
        /* Sobra. */
        char* q = p + x->off; na_range* r;
        if (na.still) continue;
        if (na_wanted(q, x->size)) { r = NA_PUSH(na.dead, na_range); r->p = q; r->n = x->size; }
        if (na.want.n) na_inner(x->t, q);
        if (x->flags & NA_DROP) na_strip(x->t, q);
        if (x->flags & NA_LATE) { char* c = (char*)na_new(x->size); memcpy(c, q, (size_t)x->size); na_end_with(na_drops[x->drop], c, &na.late, 1); }
        else if (x->drop >= 0) na_end_with(na_drops[x->drop], q, &na.ends, 0);
      }
    }
    return; }
  case NA_SHARED: case NA_COMMON: case NA_HELD: {
    char *s = *(char**)(void*)p, *m; void** had; const na_type* e = na_types + d->elem;
    if (!s) return;
    had = na_get(&na.shares, s);
    if (had) m = (char*)*had; else {
      m = (char*)na_new(d->n); memcpy(m, s, (size_t)(d->off < d->noff ? d->off : d->noff)); na_put(&na.shares, s, m); na_put(&na.counted, s, 0);
      na_turn(d->elem, s + d->off, m + d->noff, e->size); *NA_PUSH(na.freed, void*) = s;
    }
    if (d->kind != NA_HELD) { had = na_get(&na.counted, s); *had = (char*)*had + 1; }
    *(char**)(void*)to = m; return; }
  default: na_yet("hay un valor suyo en un bloque de `std.mem`, en una región o en un generador a medias, que tienen el sitio contado");
  }
}

/* ---- Lo que hay en marcha ---- */
typedef struct { const void* p; int part, slot; nx_bool frame; } na_known;
static na_known *na_slots_by, *na_runs_by, *na_drops_by; static size_t na_slot_n, na_run_n;
static int NX_SYS na_by(const void* a, const void* b) { const char *x = (const char*)((const na_known*)a)->p, *y = (const char*)((const na_known*)b)->p; return x < y ? -1 : x > y; }
static const na_known* na_who(const na_known* list, size_t n, const void* p) { na_known k; k.p = p; return n ? (const na_known*)bsearch(&k, list, n, sizeof k, na_by) : 0; }
static void na_index(const nx_hot_live* v) {
  int i; size_t k, a = 0, b = 0;
  na_slot_n = na_run_n = 0;
  for (i = 0; i < v->n; i++) { for (k = 0; v->parts[i].slots[k]; k++) na_slot_n++; for (k = 0; v->parts[i].runs[k].run; k++) na_run_n++; }
  na_slots_by = (na_known*)nx_alloc((na_slot_n + 1) * sizeof *na_slots_by); na_runs_by = (na_known*)nx_alloc((na_run_n + 1) * sizeof *na_runs_by); na_drops_by = (na_known*)nx_alloc((na_run_n + 1) * sizeof *na_drops_by);
  for (i = 0; i < v->n; i++) {
    for (k = 0; v->parts[i].slots[k]; k++, a++) { na_slots_by[a].p = v->parts[i].slots[k]; na_slots_by[a].part = i; na_slots_by[a].slot = (int)k; na_slots_by[a].frame = 0; }
    for (k = 0; v->parts[i].runs[k].run; k++, b++) { na_known x; x.p = v->parts[i].runs[k].run; x.part = i; x.slot = v->parts[i].runs[k].slot; x.frame = 1; na_runs_by[b] = x; x.p = v->parts[i].runs[k].drop; na_drops_by[b] = x; }
  }
  qsort(na_slots_by, na_slot_n, sizeof *na_slots_by, na_by); qsort(na_runs_by, na_run_n, sizeof *na_runs_by, na_by); qsort(na_drops_by, na_run_n, sizeof *na_drops_by, na_by);
}
static int NX_SYS na_point_order(const void* a, const void* b) {
  const na_point *x = (const na_point*)a, *y = (const na_point*)b;
  return x->part != y->part ? (x->part < y->part ? -1 : 1) : x->slot != y->slot ? (x->slot < y->slot ? -1 : 1) : x->h != y->h ? (x->h < y->h ? -1 : 1) : 0;
}
/* Qué hay en ese sitio que haya que mirar. 0: nada. */
static const na_point* na_find(int part, int slot, int h) {
  na_point k; const na_point* at; int i; k.part = part; k.slot = slot; k.h = h;
  at = na_point_n ? (const na_point*)bsearch(&k, na_points, (size_t)na_point_n, sizeof k, na_point_order) : 0;
  if (at) return at;
  for (i = 0; i < na_care_n; i++) if (na_cares[i][0] == part && na_cares[i][1] == slot) na_yet("una función está en mitad de algo que no se puede seguir en la nueva");
  return 0;
}
#define NA_DONE (-1000000000)
#define NA_AT_OF(s) ((int*)(void*)((char*)(s) + sizeof(nx_future)))
/* Dónde está un local. */
static char* na_place(const na_frame* f, const na_local* x) {
  if (f->s) { char* a = (char*)f->s + x->off; return x->flags & NA_ALIAS ? *(char**)(void*)a : a; }
  return (char*)(f->now ? f->now[x->l] : x->z >= 0 ? f->z[x->z] : 0);
}
static void na_look(const na_frame* f) {
  int i;
  for (i = 0; i < f->at->n; i++) {
    const na_local* x = na_locals + f->at->from + i; char* p;
    if (x->flags & NA_INTO) continue;
    p = f->at->h == NA_DONE ? (char*)f->f->out : na_place(f, x);
    if (!p) continue;
    if (x->flags & NA_REF) { void** r = (void**)(void*)p; if (*r) { na_want(*r); na_loan_at(r, x->t, 1, x->flags & NA_PIN); } }
    else na_see(x->t, p, x->t >= 0 && !na_types[x->t].touched);
  }
}
/* Un trabajo que nadie está haciendo ahora. */
static void na_rest(void* v) {
  nx_future* f = (nx_future*)v; void* in; na_frame x; const na_known* k; int at;
  if (na_get(&na.seen, v)) return;
  na_put(&na.seen, v, v);
  x.f = f; x.q = 0; x.now = 0; x.z = 0;
  while ((in = na.live->shell(v)) != 0) { v = in; na_put(&na.seen, v, v); }
  if (na_get(&na.busy, v)) return;
  x.s = v; at = *NA_AT_OF(v);
  k = na_who(na_runs_by, na_run_n, ((nx_future*)v)->run); if (!k) k = na_who(na_drops_by, na_run_n, ((nx_future*)v)->drop);
  if (!k) na_yet("hay una llamada `async` que no se sabe de quién es");
  x.at = na_find(k->part, k->slot, at == -1 ? NA_DONE : at < -1 ? -(-2 - at + 1) : -(at + 1));
  if (x.at) *NA_PUSH(na.frames, na_frame) = x;
}

static void na_clean(void) {
  na_vec* all[] = {&na.want, &na.loans, &na.moves, &na.dead, &na.fresh, &na.freed, &na.ends, &na.made, &na.zero, &na.frames, &na.queue, &na.stack, &na.targets, &na.stills}; na_map* maps[] = {&na.seen, &na.shares, &na.counted, &na.busy}; size_t i;
  for (i = 0; i < sizeof all / sizeof *all; i++) nx_free(all[i]->p);
  for (i = 0; i < sizeof maps / sizeof *maps; i++) { nx_free(maps[i]->k); nx_free(maps[i]->v); }
  nx_free(na_slots_by); nx_free(na_runs_by); nx_free(na_drops_by); na_slots_by = na_runs_by = na_drops_by = 0;
}
static na_vec na_last;
static void na_finish(void) { size_t i; na_vec v = na_last; memset(&na_last, 0, sizeof na_last); for (i = 0; i < v.n; i++) { na_end* e = NA_AT(v, na_end, i); e->drop(e->p); if (e->own) nx_free(e->p); } nx_free(v.p); }

static int NX_SYS na_moves_by(const void* a, const void* b) { const na_move *x = (const na_move*)a, *y = (const na_move*)b; return x->old < y->old ? -1 : x->old > y->old ? 1 : x->t - y->t; }
/* A dónde ha ido lo que está en `p`. Donde estaba, si no se ha movido. */
static void* na_now(char* p, const na_loan* l) {
  size_t a = 0, b = na.moves.n, i; nx_bool touched = l->t >= 0 && na_types[l->t].touched;
  if (l->now) return l->now;
  while (a < b) { size_t m = (a + b) / 2; if (NA_AT(na.moves, na_move, m)->old <= p) a = m + 1; else b = m; }
  if (touched) {
    for (i = a; i-- > 0 && NA_AT(na.moves, na_move, i)->old == p;) if (NA_AT(na.moves, na_move, i)->t == l->t) return NA_AT(na.moves, na_move, i)->now;
    na_yet("algo a medias está usando uno de sus valores desde un sitio que no se conoce");
  }
  for (i = a; i-- > 0;) { na_move* m = NA_AT(na.moves, na_move, i); if (m->t < 0) { if (p < m->old + m->size) return m->now + (p - m->old); break; } }
  for (i = 0; i < na.dead.n; i++) { na_range* r = NA_AT(na.dead, na_range, i); if (p >= r->p && p < r->p + r->n) na_yet("algo a medias está mirando dentro de uno de sus valores"); }
  return p;
}

/* Lo que alguien está mirando de una constante. Lo nuevo trae la suya, pero quien está a medias sigue con lo que miraba: una copia, ya convertida, que
   se queda para siempre, como la constante. */
static nx_bool na_of_constant(char* p) {
  const nx_hot_still* s;
  for (s = *na.live->still; s; s = s->next) if (p >= (const char*)(s + 1) && p < (const char*)(s + 1) + s->n) return 1;
  return na_constant(p);
}
static void na_constants(void) {
  size_t i; nx_i64 k;
  na.still = 1;
  for (i = 0; i < na.loans.n; i++) {
    na_loan* l = NA_AT(na.loans, na_loan, i); const na_type* d = l->t < 0 ? 0 : na_types + l->t; char *p = (char*)*l->slot, *to;
    if (!d || !d->touched || !na_of_constant(p)) continue;
    to = (char*)na_new(l->n * d->nsize);
    for (k = 0; k < l->n; k++) na_turn(l->t, p + k * d->size, to + k * d->nsize, d->size);
    l->now = to;
  }
  na.still = 0;
}
static const char* na_change(const nx_hot_live* live) {
  nx_hot_seat* t; size_t i; char* limit = nx_stack_limit; void* ret = 0;
  memset(&na, 0, sizeof na); na.live = live;
  nx_stack_limit = nx_sp() - ((size_t)400 << 10);
  if (setjmp(na_out)) {
    for (i = na.made.n; i-- > 0;) { na_end* e = NA_AT(na.made, na_end, i); e->drop(e->p); }
    nx_free(na.late.p); for (i = 0; i < na.fresh.n; i++) nx_free(*NA_AT(na.fresh, void*, i));
    na_clean(); nx_stack_limit = limit; nx_catch = 0; return na.said;
  }
  nx_catch = na_caught;
  na_index(live);
  /* Las llamadas de cada hilo, de fuera adentro. */
  for (t = live->seats; t; t = t->next) {
    nx_hot_call* q; void** now; size_t from = na.frames.n, n = 0, k;
    for (q = *t->calls; q; q = q->prev) {
      const na_known* w; na_frame x; memset(&x, 0, sizeof x);
      if (!q->k) na_yet("está en marcha un generador, que acaba como empezó");
      w = na_who(na_slots_by, na_slot_n, q->k); if (!w) na_yet("está en marcha algo que no se conoce");
      x.q = q; x.f = 0; now = q->go && q->go != NX_HOT_BACK ? q->now : 0;
      { size_t j; nx_bool frame = 0; const nx_hot_run* r = live->parts[w->part].runs; for (j = 0; r[j].run; j++) if (r[j].slot == w->slot) { frame = 1; break; }
        if (frame) { x.s = now ? (void*)now : (void*)q->z; na_put(&na.busy, x.s, x.s); } else { x.z = q->z; x.now = now; } }
      x.at = na_find(w->part, w->slot, q->h);
      *NA_PUSH(na.frames, na_frame) = x; n++;
    }
    for (k = 0; k < n / 2; k++) { na_frame a = *NA_AT(na.frames, na_frame, from + k); *NA_AT(na.frames, na_frame, from + k) = *NA_AT(na.frames, na_frame, from + n - 1 - k); *NA_AT(na.frames, na_frame, from + n - 1 - k) = a; }
  }
  for (i = 0; i < na.frames.n; i++) { const na_frame f = *NA_AT(na.frames, na_frame, i); if (f.at) { if (f.at->why) na_yet(f.at->why); if (f.at->busy > 1) na_yet("hay a medias una cuenta con uno de sus valores"); na_look(&f); } }
  { size_t done = na.frames.n; live->tasks(na_rest);
    for (;;) {
      if (done < na.frames.n) { const na_frame f = *NA_AT(na.frames, na_frame, done++); if (f.at->why) na_yet(f.at->why); na_look(&f); }
      else if (na.queue.n) na_rest(*NA_AT(na.queue, void*, --na.queue.n));
      else break;
    } }
  if (na.want.n) qsort(na.want.p, na.want.n, sizeof(char*), na_order);

  /* Lo nuevo de cada función a medias. `ret`: dónde dejará el resultado la siguiente, si es de un tipo que cambia. */
  for (i = 0; i < na.frames.n; i++) {
    const na_frame f = *NA_AT(na.frames, na_frame, i); const na_point* at = f.at; const na_cross* c = at && at->cross >= 0 ? na_crosses + at->cross : 0; void** z = 0; void* cell = 0; int k; void* had = ret; const char* bad; void* where[NA_MOST];
    ret = 0; *NA_PUSH(na.targets, void**) = 0; *NA_PUSH(na.targets, void*) = 0;
    if (!at) continue;
    if (c) { z = (void**)na_new((nx_i64)((size_t)(c->locals + 2) * sizeof(void*))); if (c->apart) z[c->locals] = had ? had : na_new(c->apart); z[c->locals + 1] = (void*)(intptr_t)at->entry; }
    for (k = 0; k < at->n; k++) {
      const na_local* x = na_locals + at->from + k; const na_type* d = x->t < 0 ? 0 : na_types + x->t; char* p; void* to;
      where[k] = 0;
      if (x->flags & NA_INTO) {
        if (!c) continue;
        if (d && d->touched && !(x->flags & NA_REF)) ret = to = na_new(x->nsize); else if (f.s) to = na_place(&f, x); else cell = to = na_new(x->size);
        if (x->to >= 0) z[x->to] = to;
        continue;
      }
      p = at->h == NA_DONE ? (char*)f.f->out : na_place(&f, x); if (!p) continue;
      where[k] = to = p;
      if (d && d->touched && !(x->flags & NA_REF)) {
        nx_bool seen = na_wanted(p, x->size);
        if (x->flags & NA_PIN) na_yet("se está usando en algo de fuera");
        to = na_new(x->nsize);
        if ((x->flags & NA_DROP) && !seen && na_empty(x->t, p)) { if (d->vivo) ((char*)to)[0] = 0; }
        else if ((x->flags & NA_TORN) && !(x->flags & NA_IDLE)) na_yet("uno de sus valores tiene una parte que ya se ha movido a otro sitio");
        else na_turn(x->t, p, (char*)to, x->size);
        if (f.s) { na_range* r = NA_PUSH(na.zero, na_range); r->p = p; r->n = x->size; }
        if (c && x->l == c->result) cell = to;
      }
      if (x->to >= 0 && z) z[x->to] = to;
    }
    if (c && at->calm && (bad = na_calm(at->calm, where)) != 0) na_yet(bad);
    *NA_AT(na.targets, void*, na.targets.n - 2) = z; *NA_AT(na.targets, void*, na.targets.n - 1) = cell;
  }
  na_constants();
  for (i = 0; i < na.frames.n; i++) { const na_point* at = NA_AT(na.frames, na_frame, i)->at; if (at && at->busy && na.ups) na_yet("hay a medias una cuenta que puede mirar dentro de uno de sus valores"); }
  for (i = 0; i < na.shares.c; i++) if (na.shares.k[i]) { nx_i64 rc; memcpy(&rc, na.shares.k[i], sizeof rc); if ((nx_i64)(intptr_t)*na_get(&na.counted, na.shares.k[i]) != rc) na_yet("un valor compartido lo tiene también alguien que no se conoce"); }
  if (na.moves.n) qsort(na.moves.p, na.moves.n, sizeof(na_move), na_moves_by);
  for (i = 0; i < na.loans.n; i++) { na_loan* l = NA_AT(na.loans, na_loan, i); void* p = na_now((char*)*l->slot, l); if ((l->flags & NA_PIN) && p != *l->slot) na_yet("se está usando en algo de fuera"); *NA_PUSH(na.stack, void*) = p; }
  nx_catch = 0;

  /* Desde aquí nada falla. */
  for (i = 0; i < na.stills.n; i++) { nx_hot_still* s = *NA_AT(na.stills, nx_hot_still*, i); s->next = *live->still; *live->still = s; }
  for (i = 0; i < na.loans.n; i++) *NA_AT(na.loans, na_loan, i)->slot = *NA_AT(na.stack, void*, i);
  for (i = 0; i < na.frames.n; i++) {
    const na_frame f = *NA_AT(na.frames, na_frame, i); const na_cross* c = f.at && f.at->cross >= 0 ? na_crosses + f.at->cross : 0; void** z = (void**)*NA_AT(na.targets, void*, 2 * i); void* cell = *NA_AT(na.targets, void*, 2 * i + 1);
    if (!c) { if (f.q && !f.s && !f.now) f.q->go = NX_HOT_BACK; continue; }
    if (f.s) {
      nx_future* v = f.q ? (nx_future*)f.s : f.at->h == NA_DONE ? f.f : (nx_future*)f.s;
      void* g = na_make(c, z, f.at->entry, v, cell);
      if (f.at->h == NA_DONE) { nx_future* o = v; o->run(o); }
      if (f.q) { f.q->now = (void**)g; f.q->k = (nx_hot_slot*)nx_hot_all[c->slot]; f.q->h = f.at->next; f.q->go = (void*)f.s; }
    } else { f.q->z[0] = z; f.q->now = z; f.q->k = (nx_hot_slot*)nx_hot_all[c->slot]; f.q->h = f.at->next; f.q->go = c->go; f.q->out = cell; }
  }
  for (i = 0; i < na.zero.n; i++) { na_range* r = NA_AT(na.zero, na_range, i); memset(r->p, 0, (size_t)r->n); }
  /* Lo que sobra. Lo que hay que cerrar lo cierra el programa. */
  for (i = 0; i < na.ends.n; i++) { na_end* e = NA_AT(na.ends, na_end, i); e->drop(e->p); if (e->own) nx_free(e->p); }
  na_last = na.late;
  for (i = 0; i < na.freed.n; i++) nx_free(*NA_AT(na.freed, void*, i));
  snprintf(na.said, sizeof na.said, "a %lld", (long long)na.count);
  if (na_last.n) live->later(na_finish);
  na_clean(); nx_stack_limit = limit;
  return na.said;
}
