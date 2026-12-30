/* ---- Bloques de memoria de `std.mem`: { T* p; nx_i64 n, c; } ----
   Lo que se hace con ellos está en rt/blocks.n. `n` son siempre los que tienen valor seguidos desde el primero, y así una lista
   los mira como los de una List. Esta es la cabecera que llevan delante de los sitios. */
typedef struct { void* base; nx_i64 loose, mark, source; nx_u64* bits; nx_i64 align; } nx_raw_head;
#define NX_RAW(p) ((nx_raw_head*)(void*)(p) - 1)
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
