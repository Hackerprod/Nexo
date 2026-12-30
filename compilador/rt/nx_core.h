/* Nexo: núcleo de la biblioteca de ejecución. Se incrusta en el .c generado.
   Compila en gcc, clang y MSVC (/std:c11). Todo es `static` con prefijo nx_. */
/* Un programa grande va en varios `.c` (nexo/cgen/units.n). El estado de este archivo es de todos: lo tiene el
   principal, y a los demás se lo presta. Toda variable que no sea constante lleva NX_STATE. */
#if defined(NX_UNIT)
#define NX_STATE extern
#elif defined(NX_UNITS)
#define NX_STATE
#else
#define NX_STATE static
#endif
#if defined(NX_UNIT) && !defined(NX_THREADS)
/* sin nada del sistema: quien arranca es el principal */
#elif defined(_WIN32)
#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#ifndef NOMINMAX
#define NOMINMAX
#endif
#define _CRT_SECURE_NO_WARNINGS
#define _CRT_RAND_S
#include <windows.h>
#include <fcntl.h>
#include <io.h>
#else
#ifndef _GNU_SOURCE
#define _GNU_SOURCE
#endif
#include <pthread.h>
#include <fcntl.h>
#include <unistd.h>
#endif
#include <stdint.h>
#include <stddef.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include <float.h>
#include <errno.h>
#include <signal.h>
/* Recarga en caliente: rt/nx_hot.h. El intérprete (rt/nx_vm.h) para a los hilos de su programa con lo mismo. */
#if defined(NX_HOT) || defined(NX_VM)
/* Un sitio del código por el que se pasa a la función nueva: dónde está, y cómo se sigue en ella desde un bucle. */
typedef struct nx_hot_slot { void* volatile to; void* (*volatile way)(int h, void** z, void* s, struct nx_hot_slot* k); } nx_hot_slot;
/* Una llamada que puede tardar, mientras dura: de qué sitio y en qué punto, y dónde están los locales de quien la hace (H3). Si al volver hay `go`, se
   sigue ahí; con NX_HOT_BACK, solo ha cambiado a dónde apuntan. `now`: los de la que sigue. `out`: dónde espera ella el resultado. */
typedef struct nx_hot_call { struct nx_hot_call* prev; nx_hot_slot* k; void** z; void* go; void** now; void* out; int h; } nx_hot_call;
#define NX_HOT_BACK ((void*)(intptr_t)1)
#define NX_HOT_IN(q, slot, at, list) (q).prev = nx_hot_calls; (q).k = (slot); (q).h = (at); (q).z = (list); (q).go = 0; nx_hot_calls = &(q)
#define NX_HOT_OUT(q) nx_hot_calls = (q).prev
/* Un hilo del programa. `still`: está esperando a algo de fuera, o a que se acabe de cambiar un tipo, y no toca nada. */
typedef struct nx_hot_seat { struct nx_hot_seat* next; volatile int still; int h; nx_hot_call** calls; nx_hot_slot* k; void **z, *s, *go, *tasks; } nx_hot_seat;
/* Lo que el programa presta a lo que se carga: su estado, sus funciones de la biblioteca de C y su salida. */
typedef struct nx_hot_host {
  void* (*at)(int); void* const* ext; void (*keeps)(const char* why);
  FILE *out, *err; size_t (*write)(const void*, size_t, size_t, FILE*); int (*flush)(FILE*); int (*bad)(FILE*); int (*puts)(const char*, FILE*); int (*print)(FILE*, const char*, ...); void (*quit)(int);
  void* (*get)(size_t); void* (*zero)(size_t, size_t); void* (*more)(void*, size_t); void (*give)(void*);
  void* (*wrap)(void* z, void* in, void* out); void (*hold)(void);
} nx_hot_host;
/* Lo que trae una biblioteca: en qué sitios de qué parte (0: el ejecutable) se pasa a qué. */
/* Hay uno por cada sitio de cada cambio de antes: `to` y `way` dicen cuál de `ends`, que son pocos. */
typedef struct { int part, slot, to, way; } nx_hot_link;
/* De quién es un marco: las funciones `async` de una parte, por su sitio. */
typedef struct { int slot; void *run, *drop; } nx_hot_run;
#define NX_SLOT(f) NX_SLOT_(f)
#define NX_SLOT_(f) f##_h
typedef struct { nx_hot_slot* const* slots; const nx_hot_run* runs; } nx_hot_part;
/* Con todos los hilos parados: lo que hay en marcha. `tasks` da los trabajos de todas las tareas. */
typedef struct { nx_hot_seat* seats; const nx_hot_part* parts; int n; void (*tasks)(void (*each)(void*)); void* (*shell)(void*); void (*later)(void (*)(void)); struct nx_hot_still** still; } nx_hot_live;
/* Una copia de lo que alguien miraba de una constante cuando cambió su tipo. */
typedef struct nx_hot_still { struct nx_hot_still* next; long long n; } nx_hot_still;
/* `alive`: pone los valores vivos como los quiere lo nuevo. Da lo que se contesta a `nexo`, y si empieza por `a`, ya está hecho. */
typedef struct { const char* const* files; nx_hot_part part; const nx_hot_link* links; void* const* ends; int n; const char* (*alive)(const nx_hot_live*); } nx_hot_gen;
#endif
#ifdef NX_GUEST /* una biblioteca cargada: el estado es el del programa */
#define NX_OWN(...)
static const nx_hot_host* nx_host;
#undef stdout
#undef stderr
#undef ferror
#define stdout (nx_host->out)
#define stderr (nx_host->err)
#define fwrite(p, a, n, f) nx_host->write(p, a, n, f)
#define fflush(f) nx_host->flush(f)
#define ferror(f) nx_host->bad(f)
#define fputs(s, f) nx_host->puts(s, f)
#define fprintf nx_host->print
#define exit(n) nx_host->quit(n)
#ifdef _WIN32 /* cada parte lleva su propia biblioteca de C */
#define malloc(n) nx_host->get(n)
#define calloc(a, n) nx_host->zero(a, n)
#define realloc(p, n) nx_host->more(p, n)
#define free(p) nx_host->give(p)
#endif
#define NX_OF(i, T) (*(T*)nx_host->at(i))
#define nx_gate NX_OF(0, nx_mutex)
#define nx_self NX_OF(1, char)
#define nx_argc NX_OF(2, int)
#define nx_argv NX_OF(3, char**)
#define nx_obuf NX_OF(4, nx_hot_obuf)
#define nx_olen NX_OF(5, size_t)
#define nx_no_out NX_OF(6, nx_bool)
#define nx_tty NX_OF(7, nx_bool)
#define nx_here NX_OF(8, nx_u64)
#define nx_opened NX_OF(9, nx_live*)
#define nx_open_n NX_OF(10, size_t)
#define nx_open_c NX_OF(11, size_t)
#define nx_stack_limit NX_OF(12, char*)
#define nx_keeps NX_OF(13, nx_kept*)
#define nx_raw_spare NX_OF(14, nx_raw_entry*)
#define nx_last NX_OF(15, nx_note_s)
#define nx_exits NX_OF(16, nx_exits_s)
#define nx_mock_count NX_OF(17, int64_t)
#define nx_asked NX_OF(18, volatile sig_atomic_t)
#define nx_hot_calls NX_OF(20, nx_hot_call*)
#define nx_hot_me NX_OF(21, nx_hot_seat)
#define nx_hot_stop NX_OF(22, volatile int)
#define nx_heap NX_OF(23, struct nx_heap_s)
#define nx_input NX_OF(25, NxInput*)
#define nx_mock_used ((int64_t*)nx_host->at(26))
#define nx_cut NX_OF(27, nx_cuts)
#define nx_hot_hold() nx_host->hold()
typedef char nx_hot_obuf[65536];
#else
#define NX_OWN(...) __VA_ARGS__
#endif
#if defined(_MSC_VER) && !defined(__clang__)
#include <intrin.h>
#define NX_CL
#define NX_SYMBOL(s)
#define NX_NORETURN __declspec(noreturn)
#define NX_APARTE __declspec(noinline)
#define NX_COLD __declspec(noinline)
#define NX_INLINE static __forceinline
#define NX_UNLIKELY(x) (x)
#define NX_UNREACHABLE() __assume(0)
#define nx_sp() ((char*)_AddressOfReturnAddress())
#else
#ifdef __APPLE__
#define NX_SYMBOL(s) __asm__("_" s)
#else
#define NX_SYMBOL(s) __asm__(s)
#endif
#define NX_NORETURN __attribute__((noreturn))
#define NX_APARTE __attribute__((noinline,unused)) /* se pide memoria en muchos sitios: repetido en cada uno, el ejecutable crece y no gana nada */
#define NX_COLD __attribute__((noinline,cold,unused))
#define NX_INLINE static inline __attribute__((always_inline,unused))
#define NX_UNLIKELY(x) __builtin_expect(!!(x),0)
#define NX_UNREACHABLE() __builtin_unreachable()
#define nx_sp() ((char*)__builtin_frame_address(0))
#endif

/* No se sabe cuál de los dos: que clang no lo convierta en un salto. */
#ifdef __clang__
#define NX_EITHER(x) __builtin_unpredictable(x)
#else
#define NX_EITHER(x) (x)
#endif
/* Los bucles de nexo/cgen/loops.n: cuántas vueltas se hacen antes de mirar si algo se salió, y desde cuántas merece la pena. Las pruebas los
   ponen muy pequeños, para pasar por todos los casos. */
#ifndef NX_TURNS
#define NX_TURNS 256
#define NX_FEW(n) (n)
#endif
#define NX_APART __restrict
/* Cuatro bytes seguidos de una vez, siempre en el mismo orden. */
static inline void nx_put4(uint8_t* p, uint32_t a, uint32_t b, uint32_t c, uint32_t d) {
#if defined(__BYTE_ORDER__) && __BYTE_ORDER__ == __ORDER_BIG_ENDIAN__
  p[0] = (uint8_t)a; p[1] = (uint8_t)b; p[2] = (uint8_t)c; p[3] = (uint8_t)d;
#else
  const uint32_t w = a | b << 8 | c << 16 | d << 24; memcpy(p, &w, 4);
#endif
}
/* Un bucle de pocas vueltas, que clang escribe vuelta a vuelta. A gcc y a Visual C++ no se les puede pedir de un `for(;;)`. */
#if defined(__clang__)
#define NX_WHOLE _Pragma("clang loop unroll(full)")
#else
#define NX_WHOLE
#endif
typedef int64_t nx_i64;
typedef uint64_t nx_u64;
typedef uint8_t nx_bool;
typedef uint8_t nx_unit;
typedef void* nx_ptr; /* de una librería de C; 0 = vacío */
/* Recurso: número (0 = vacío) y etiqueta. Su destructor es nx_drop_<tipo>(nx_res). */
typedef struct { nx_i64 id, tag; } nx_res;
/* Una llamada `async` sin acabar: el principio de su marco. `run` la avanza y dice si se paró; `out` es
   donde deja el resultado; `drop` suelta lo que tenga y el marco. `kept`: el marco está dentro de quien la llamó, y no se libera. */
typedef struct nx_future { nx_bool (*run)(void*); void (*drop)(void*); void* out; nx_bool kept; } nx_future;
#define NX_VACIO 255 /* etiqueta de un enum cuyo contenido ya se movió: soltarlo no hace nada */

/* ---- Varios hilos: solo en los programas con `executor: migrable` ----
   Cada hilo tiene lo suyo en NX_LOCAL; lo que comparten todos se toca con `nx_gate` cerrado. */
#ifdef NX_THREADS
#ifndef NX_ATOMIC
#define NX_ATOMIC
#endif
#ifdef _MSC_VER
#define NX_LOCAL __declspec(thread)
#else
#define NX_LOCAL __thread
#endif
#ifdef _WIN32
typedef CRITICAL_SECTION nx_mutex; typedef CONDITION_VARIABLE nx_bell;
#define nx_mutex_make(m) InitializeCriticalSection(m)
#define nx_mutex_lock(m) EnterCriticalSection(m)
#define nx_mutex_unlock(m) LeaveCriticalSection(m)
#define nx_bell_make(b) InitializeConditionVariable(b)
#define nx_bell_ring(b) WakeAllConditionVariable(b)
#define nx_give_way() Sleep(0)
#else
#include <sched.h>
#include <time.h>
typedef pthread_mutex_t nx_mutex; typedef pthread_cond_t nx_bell;
static void nx_mutex_make(nx_mutex* m) { pthread_mutexattr_t a; pthread_mutexattr_init(&a); pthread_mutexattr_settype(&a, PTHREAD_MUTEX_RECURSIVE); pthread_mutex_init(m, &a); }
#define nx_mutex_lock(m) pthread_mutex_lock(m)
#define nx_mutex_unlock(m) pthread_mutex_unlock(m)
#define nx_bell_make(b) pthread_cond_init(b, 0)
#define nx_bell_ring(b) pthread_cond_broadcast(b)
#define nx_give_way() sched_yield()
#endif
#if defined(_MSC_VER) && !defined(__clang__)
#define NX_ADD(p, n) (_InterlockedExchangeAdd64((volatile __int64*)(p), (n)) + (n))
#define NX_READ(p) _InterlockedCompareExchange64((volatile __int64*)(p), 0, 0)
#define NX_SWAP_IF(p, old, new) (_InterlockedCompareExchange64((volatile __int64*)(p), (new), (old)) == (old))
#define NX_RELEASE(p) ((void)_InterlockedExchange64((volatile __int64*)(p), 0))
#define NX_PEEK(p) (*(p)) /* un puntero que se pone una vez */
#define NX_PUT(p, x) ((void)_InterlockedExchange64((volatile __int64*)(p), (__int64)(x)))
#else
#define NX_ADD(p, n) __atomic_add_fetch((p), (n), __ATOMIC_ACQ_REL)
#define NX_READ(p) __atomic_load_n((p), __ATOMIC_ACQUIRE)
#define NX_SWAP_IF(p, old, new) __sync_bool_compare_and_swap((p), (old), (new))
#define NX_RELEASE(p) __atomic_store_n((p), 0, __ATOMIC_RELEASE)
#define NX_PEEK(p) __atomic_load_n((p), __ATOMIC_ACQUIRE) /* un puntero que se pone una vez */
#define NX_PUT(p, x) __atomic_store_n((p), (x), __ATOMIC_RELEASE)
#endif
NX_OWN(NX_STATE nx_mutex nx_gate;)
#define nx_gate_close() nx_mutex_lock(&nx_gate)
#define nx_gate_open() nx_mutex_unlock(&nx_gate)
NX_OWN(NX_STATE NX_LOCAL char nx_self;) /* su dirección dice qué hilo es */
#define NX_SELF() ((nx_i64)(intptr_t)&nx_self)
#else
#define NX_LOCAL
#define NX_ADD(p, n) (*(p) += (n))
#define NX_READ(p) (*(p))
#define NX_SWAP_IF(p, old, new) ((void)(old), *(p) = (new), 1)
#define NX_PEEK(p) (*(p))
#define NX_PUT(p, x) (*(p) = (x))
#define nx_gate_close() ((void)0)
#define nx_gate_open() ((void)0)
#define NX_SELF() ((nx_i64)0)
#endif

/* Un aviso entre hilos sin nadie que cierre: quien lo ve, ve también todo lo que se escribió antes de darlo. En x86 cuesta lo que leer y escribir. */
#if defined(_MSC_VER) && !defined(__clang__)
#define NX_SEE(x) (x)
#define NX_SHOW(x, v) ((x) = (v))
#else
#define NX_SEE(x) __atomic_load_n(&(x), __ATOMIC_ACQUIRE)
#define NX_SHOW(x, v) __atomic_store_n(&(x), (v), __ATOMIC_RELEASE)
#endif
/* Recarga: mientras se espera a algo de fuera, se puede cambiar un tipo; al volver, si se está haciendo, se espera a que acabe. */
#if defined(NX_HOT) || defined(NX_VM)
#if defined(_MSC_VER) && !defined(__clang__)
#define nx_hot_fence() _mm_mfence()
#else
#define nx_hot_fence() __sync_synchronize()
#endif
NX_OWN(NX_STATE NX_LOCAL nx_hot_call* nx_hot_calls;)
NX_OWN(NX_STATE NX_LOCAL nx_hot_seat nx_hot_me;)
NX_OWN(NX_STATE volatile int nx_hot_stop;) /* 1: parad todos; 2: hay algo que cerrar */
#ifndef NX_GUEST
NX_STATE void nx_hot_hold(void);
#ifndef NX_UNIT
/* Los hilos del programa. `coming`: los que se están creando, que ya cuentan. `tasks`: el reparto de cada uno. */
typedef struct { nx_hot_seat* first; nx_i64 coming; } nx_hot_seats;
NX_STATE nx_hot_seats nx_hot_room;
static void nx_hot_sit(void* tasks) {
  nx_hot_seat* me = &nx_hot_me;
  me->still = 1; me->calls = &nx_hot_calls; me->tasks = tasks;
  nx_gate_close(); me->next = nx_hot_room.first; nx_hot_room.first = me; nx_gate_open();
}
static void nx_hot_leave(void) {
  nx_hot_seat** at; nx_gate_close();
  for (at = &nx_hot_room.first; *at; at = &(*at)->next) if (*at == &nx_hot_me) { *at = nx_hot_me.next; break; }
  nx_gate_open();
}
#define nx_hot_came(n) NX_ADD(&nx_hot_room.coming, (n))
#endif
#else
#define nx_hot_sit(tasks) ((void)0)
#define nx_hot_leave() ((void)0)
#define nx_hot_came(n) ((void)0)
#endif
#define nx_hot_rest() NX_SHOW(nx_hot_me.still, 1)
#define nx_hot_back() do { NX_SHOW(nx_hot_me.still, 0); nx_hot_fence(); if (NX_UNLIKELY(NX_SEE(nx_hot_stop))) nx_hot_hold(); } while (0)
#else
#define nx_hot_rest() ((void)0)
#define nx_hot_back() ((void)0)
#define nx_hot_sit(tasks) ((void)0)
#define nx_hot_leave() ((void)0)
#define nx_hot_came(n) ((void)0)
#endif

NX_OWN(NX_STATE int nx_argc;)
NX_OWN(NX_STATE char** nx_argv;)

/* ---- Salida con búfer ---- */
NX_OWN(NX_STATE NX_LOCAL char nx_obuf[65536];)
NX_OWN(NX_STATE NX_LOCAL size_t nx_olen;)
NX_OWN(NX_STATE nx_bool nx_no_out;) /* se abrió sin salida, como un programa de ventanas: lo que escribe no va a ningún sitio */
static nx_bool nx_out_failed(void) { return ferror(stdout) && !nx_no_out; }
/* Si al otro lado de la salida ya no hay nadie, el sistema acabaría el programa sin más, y no podría limpiar lo suyo. Por eso el programa no lo
   deja (`main`): escribir falla, y `std.console` lo dice. Pero `Print` no tiene a quién decírselo, y seguir calculando para nadie no sirve:
   si `std.console` no lo ha dicho ya, el siguiente `Print` acaba el programa como lo habría acabado el sistema. */
typedef struct { nx_bool gone, said, mine; } nx_cuts; /* ya no hay nadie, el programa lo sabe, y era cosa del sistema acabarlo */
NX_OWN(NX_STATE nx_cuts nx_cut;)
static void nx_write_all(FILE* f, const char* p, size_t n) { if (n && fwrite(p, 1, n, f) < n && errno == EPIPE && f == stdout) NX_SHOW(nx_cut.gone, 1); }
static NX_COLD void nx_cut_end(void) {
#ifndef _WIN32
  if (nx_cut.mine && !NX_SEE(nx_cut.said)) { signal(SIGPIPE, SIG_DFL); raise(SIGPIPE); }
#endif
}
static nx_bool nx_out_lost(void) { if (!nx_out_failed()) return 0; NX_SHOW(nx_cut.said, 1); return 1; } /* lo que dice `std.console` */
#ifdef NX_PYTHON /* en un módulo de Python la salida es `sys.stdout`: nx_python.h */
static void nx_out(const char* p, size_t n);
static void nx_out_flush(void);
static void nx_quit(void);
#else
#define nx_out(p, n) nx_write_all(stdout, p, n)
static void nx_out_flush(void) { nx_write_all(stdout, nx_obuf, nx_olen); nx_olen = 0; if (fflush(stdout) && errno == EPIPE) NX_SHOW(nx_cut.gone, 1); }
#ifdef NX_THREADS /* los demás hilos siguen: nada de recoger lo suyo por debajo */
#define nx_quit() _Exit(101)
#else
#define nx_quit() exit(101)
#endif
#endif
static void nx_out_bytes(const char* p, nx_i64 len) {
  size_t n = (size_t)len;
  if (n > sizeof nx_obuf - nx_olen) {
    size_t old = nx_olen; nx_olen = 0; nx_out(nx_obuf, old);
    if (n >= sizeof nx_obuf) { nx_out(p, n); return; }
  }
  if (n) memcpy(nx_obuf + nx_olen, p, n);
  nx_olen += n;
}
NX_OWN(NX_STATE nx_bool nx_tty;) /* hay una persona mirando: cada línea se ve al momento */
static void nx_out_end(void) {
  nx_out_bytes("\n", 1);
  if (nx_tty) nx_out_flush();
#ifdef NX_THREADS /* de línea en línea, para que no se mezclen */
  else { size_t n = nx_olen; nx_olen = 0; nx_out(nx_obuf, n); }
#endif
  if (NX_UNLIKELY(NX_SEE(nx_cut.gone))) nx_cut_end();
}
static void nx_err_bytes(const char* p, nx_i64 n) { nx_out_flush(); nx_write_all(stderr, p, (size_t)n); fflush(stderr); }

/* ---- Fallos: terminan el proceso con código 101 ----
   Una posición empaqueta archivo (16 bits), línea (28) y columna (20). */
NX_OWN(NX_STATE NX_LOCAL nx_u64 nx_here;) /* posición de la última llamada a la biblioteca */
/* Recursos abiertos, para cerrarlos si el programa falla: del último al primero. */
typedef struct { nx_res r; void (*drop)(nx_res); nx_i64 of; } nx_live;
NX_OWN(NX_STATE nx_live* nx_opened; NX_STATE size_t nx_open_n, nx_open_c;)
static void nx_track(nx_res r, void (*drop)(nx_res)) {
  nx_gate_close();
  if (nx_open_n == nx_open_c) { size_t c = nx_open_c ? nx_open_c * 2 : 16; nx_live* p = (nx_live*)realloc(nx_opened, c * sizeof *p); if (!p) { nx_gate_open(); drop(r); return; } nx_opened = p; nx_open_c = c; }
  nx_opened[nx_open_n].r = r; nx_opened[nx_open_n].of = NX_SELF(); nx_opened[nx_open_n++].drop = drop;
  nx_gate_open();
}
static void nx_untrack(nx_i64 id, void (*drop)(nx_res)) {
  size_t i; nx_gate_close();
  for (i = nx_open_n; i-- > 0;) if (nx_opened[i].r.id == id && nx_opened[i].drop == drop) {
    memmove(nx_opened + i, nx_opened + i + 1, (--nx_open_n - i) * sizeof *nx_opened); break;
  }
  nx_gate_open();
}
#ifdef NX_THREADS /* lo que abrió este hilo: lo de los demás lo están usando */
static void nx_close_all(void) {
  nx_i64 i; nx_gate_close();
  for (i = (nx_i64)nx_open_n; i-- > 0;) if (nx_opened[i].of == NX_SELF()) { nx_live o = nx_opened[i]; nx_opened[i].of = 0; o.drop(o.r); }
#ifdef NX_PYTHON /* en un programa no se vuelve a abrir, porque acaba aquí; con Python falta que lo cuente el que llamó */
  nx_gate_open();
#endif
}
#else
static void nx_close_all(void) { while (nx_open_n) { nx_live o = nx_opened[--nx_open_n]; o.drop(o.r); } }
#endif
static NX_LOCAL void (*nx_catch)(nx_u64 at, const char* msg);
static NX_NORETURN NX_COLD void nx_fail(nx_u64 at, const char* msg) {
  if (nx_catch) nx_catch(at, msg);
  nx_out_flush(); nx_close_all();
  fprintf(stderr, "fallo: %s en %s:%u:%u\n", msg, nx_files[at >> 48], (unsigned)(at >> 20 & 0xFFFFFFF), (unsigned)(at & 0xFFFFF));
  fflush(stderr); nx_quit(); abort();
}
/* Un `Mutex` abierto. Con un solo hilo, encontrarlo así es abrirlo dentro de sí mismo. */
#ifdef NX_THREADS /* con varios, puede tenerlo otro: es un momento, porque nadie espera con uno abierto */
typedef nx_i64 nx_busy;
static void nx_lock(nx_busy* b, nx_u64 at) {
  int n = 0;
  while (!NX_SWAP_IF(b, 0, NX_SELF())) {
    if (NX_READ(b) == NX_SELF()) nx_fail(at, "este `Mutex` ya está abierto aquí");
    if (++n > 100) nx_give_way();
  }
}
NX_INLINE void nx_unlock(nx_busy* b) { NX_RELEASE(b); }
#else
typedef nx_bool nx_busy;
NX_INLINE void nx_lock(nx_busy* b, nx_u64 at) { if (NX_UNLIKELY(*b)) nx_fail(at, "este `Mutex` ya está abierto aquí"); *b = 1; }
NX_INLINE void nx_unlock(nx_busy* b) { *b = 0; }
#endif
static NX_NORETURN NX_COLD void nx_panic(const char* msg) { nx_fail(nx_here, msg); }
static NX_NORETURN NX_COLD void nx_oom(void) { if (nx_catch) nx_catch(nx_here, "no queda memoria"); nx_out_flush(); nx_close_all(); fputs("fallo: no queda memoria\n", stderr); fflush(stderr); nx_quit(); abort(); }
static NX_NORETURN NX_COLD void nx_fail_index(nx_u64 at, nx_i64 i, nx_bool big, nx_i64 n) {
  char b[128];
  if (big) snprintf(b, sizeof b, "índice %llu fuera de rango (longitud %lld)", (unsigned long long)i, (long long)n);
  else snprintf(b, sizeof b, "índice %lld fuera de rango (longitud %lld)", (long long)i, (long long)n);
  nx_fail(at, b);
}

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
/* Lo pequeño, casi todo lo que pide un programa, se reparte aquí: tacos de 64 KB con sitios de un solo tamaño, y los que se sueltan son los primeros
   que se vuelven a dar. Pedir y soltar son unas pocas instrucciones, y un sitio no lleva cabecera, así que cabe más en la memoria rápida. Los tacos
   salen de un tramo de direcciones que se aparta una vez: por la dirección se sabe si algo es de aquí y en qué taco está.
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
  void* (*more)(size_t n); void (*less)(nx_slab* s); void (*away)(nx_slab* s, void* p);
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
/* Un taco vacío, o ninguno. */
static nx_slab* nx_slab_take(void) {
  nx_slab* s = nx_heap.idle;
  if (s) {
#ifdef _WIN32
    if (s->cold && !nx_heap_ready((char*)s + 4096, NX_SLAB - 4096)) return 0;
#elif defined(__APPLE__)
    if (s->cold) { size_t page = (size_t)sysconf(_SC_PAGESIZE); madvise((char*)s + page, NX_SLAB - page, MADV_FREE_REUSE); }
#endif
    nx_heap.idle = s->next; if (!s->cold) nx_heap.warm--;
    return s;
  }
  if (nx_heap.at == nx_heap.end) {
    size_t n = nx_heap.had / 8 / NX_SLAB * NX_SLAB; char* p;
    nx_span_open(); if (nx_span.base == NX_NOWHERE) return 0;
    nx_heap.base = nx_span.base; if (n < ((size_t)1 << 20)) n = (size_t)1 << 20;
    if ((size_t)NX_READ(&nx_span.top) > NX_SLAB_SPAN - n) return 0;
    p = (char*)nx_span.base + (NX_ADD(&nx_span.top, (nx_i64)n) - (nx_i64)n);
    if ((uintptr_t)p + n - nx_span.base > NX_SLAB_SPAN || !nx_heap_ready(p, n)) return 0;
    nx_heap.at = p; nx_heap.end = p + n; nx_heap.had += n;
  }
  s = (nx_slab*)nx_heap.at; nx_heap.at += NX_SLAB; return s;
}
/* Lo que han soltado otros hilos vuelve a su taco. */
static void nx_slab_give(nx_slab* s, void* p) { *(void**)p = s->free; s->free = p; if (!--s->used | s->full) nx_slab_less(s); }
static nx_bool nx_heap_far(void) {
  nx_i64 all; void* p;
  if (!NX_READ(&nx_heap.back)) return 0;
  do all = NX_READ(&nx_heap.back); while (!NX_SWAP_IF(&nx_heap.back, all, 0));
  for (p = (void*)(intptr_t)all; p;) { void* next = *(void**)p; nx_slab_give((nx_slab*)((uintptr_t)p & ~(uintptr_t)(NX_SLAB - 1)), p); p = next; }
  return 1;
}
static void nx_slab_away(nx_slab* s, void* p) {
  nx_i64 old; do { old = NX_READ(&s->heap->back); *(void**)p = (void*)(intptr_t)old; } while (!NX_SWAP_IF(&s->heap->back, old, (nx_i64)(intptr_t)p));
}
/* No quedaba nada soltado en el primero de su tamaño. */
static void* nx_slab_more(size_t n) {
  size_t k = (n + 15) >> 4; nx_slab* s; char* p; uint32_t i, to;
  nx_heap_far();
  while ((s = nx_heap.open[k]) != 0 && !s->free && s->made == s->most) {
    nx_heap.open[k] = s->next; if (s->next) s->next->prev = 0;
    s->next = 0; s->full = 1;
  }
  if (!s) {
    s = nx_slab_take(); if (!s) return malloc(n);
    memset(s, 0, sizeof *s); s->heap = &nx_heap; s->size = (uint32_t)(k * 16); s->most = (uint32_t)((NX_SLAB - NX_SLAB_HEAD) / s->size);
    nx_heap.open[k] = s; nx_heap.live++;
  }
  if (!s->free) { /* se preparan de página en página: lo que no se usa no se toca */
    to = s->made + 4096 / s->size + 1; if (to > s->most) to = s->most;
    p = (char*)s + NX_SLAB_HEAD + (size_t)s->made * s->size; s->free = p;
    for (i = s->made + 1; i < to; i++) { *(void**)p = p + s->size; p += s->size; }
    *(void**)p = 0; s->made = to;
  }
  p = (char*)s->free; s->free = *(void**)p; s->used++; return p;
}
/* Estaba lleno y ya no, o se ha quedado vacío. */
static void nx_slab_less(nx_slab* s) {
  nx_slab** head = &nx_heap.open[s->size / 16];
  if (s->full) { s->full = 0; s->prev = 0; s->next = *head; if (s->next) s->next->prev = s; *head = s; }
  if (s->used || (*head == s && !s->next)) return; /* el último de su tamaño se queda: lo normal es que se vuelva a pedir */
  if (s->prev) s->prev->next = s->next; else *head = s->next;
  if (s->next) s->next->prev = s->prev;
  nx_heap.live--;
  s->cold = nx_heap.warm > 256 + nx_heap.live;
  if (!s->cold) { s->next = nx_heap.idle; nx_heap.idle = s; nx_heap.warm++; return; }
  nx_heap_return((char*)s);
  /* Los que tienen su memoria se dan antes. */
  s->next = nx_heap.idle->next; nx_heap.idle->next = s;
}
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

/* ---- Aritmética comprobada: nx_<op>_<tipo>(a, b, &r) devuelve 1 si desborda ---- */
#define NX_SMALL(T, C, LO, HI) \
  NX_INLINE nx_bool nx_add_##T(C a, C b, C* r) { nx_i64 x = (nx_i64)a + b; *r = (C)x; return x < LO || x > HI; } \
  NX_INLINE nx_bool nx_sub_##T(C a, C b, C* r) { nx_i64 x = (nx_i64)a - b; *r = (C)x; return x < LO || x > HI; }
#define NX_SMALL_MUL(T, C, LO, HI) \
  NX_INLINE nx_bool nx_mul_##T(C a, C b, C* r) { nx_i64 x = (nx_i64)a * b; *r = (C)x; return x < LO || x > HI; }
NX_SMALL(I8, int8_t, INT8_MIN, INT8_MAX) NX_SMALL_MUL(I8, int8_t, INT8_MIN, INT8_MAX)
NX_SMALL(I16, int16_t, INT16_MIN, INT16_MAX) NX_SMALL_MUL(I16, int16_t, INT16_MIN, INT16_MAX)
NX_SMALL(I32, int32_t, INT32_MIN, INT32_MAX) NX_SMALL_MUL(I32, int32_t, INT32_MIN, INT32_MAX)
NX_SMALL(U8, uint8_t, 0, UINT8_MAX) NX_SMALL_MUL(U8, uint8_t, 0, UINT8_MAX)
NX_SMALL(U16, uint16_t, 0, UINT16_MAX) NX_SMALL_MUL(U16, uint16_t, 0, UINT16_MAX)
NX_SMALL(U32, uint32_t, 0, (nx_i64)UINT32_MAX)
NX_INLINE nx_bool nx_mul_U32(uint32_t a, uint32_t b, uint32_t* r) { nx_u64 x = (nx_u64)a * b; *r = (uint32_t)x; return x > UINT32_MAX; }
NX_INLINE nx_bool nx_add_U64(nx_u64 a, nx_u64 b, nx_u64* r) { *r = a + b; return *r < a; }
NX_INLINE nx_bool nx_sub_U64(nx_u64 a, nx_u64 b, nx_u64* r) { *r = a - b; return a < b; }
#if defined(_MSC_VER) && !defined(__clang__) && _MSC_VER >= 1944
/* Visual Studio 2022 17.14 ya mira el indicador de desborde del procesador, en vez de deducirlo del resultado. */
NX_INLINE nx_bool nx_add_I64(nx_i64 a, nx_i64 b, nx_i64* r) { return _add_overflow_i64(0, a, b, r); }
NX_INLINE nx_bool nx_sub_I64(nx_i64 a, nx_i64 b, nx_i64* r) { return _sub_overflow_i64(0, a, b, r); }
NX_INLINE nx_bool nx_mul_I64(nx_i64 a, nx_i64 b, nx_i64* r) { return _mul_overflow_i64(a, b, r); }
NX_INLINE nx_bool nx_mul_U64(nx_u64 a, nx_u64 b, nx_u64* r) { *r = a * b; return __umulh(a, b) != 0; }
#elif defined(_MSC_VER) && !defined(__clang__)
NX_INLINE nx_bool nx_add_I64(nx_i64 a, nx_i64 b, nx_i64* r) { *r = (nx_i64)((nx_u64)a + (nx_u64)b); return ((a ^ *r) & (b ^ *r)) < 0; }
NX_INLINE nx_bool nx_sub_I64(nx_i64 a, nx_i64 b, nx_i64* r) { *r = (nx_i64)((nx_u64)a - (nx_u64)b); return ((a ^ b) & (a ^ *r)) < 0; }
NX_INLINE nx_bool nx_mul_I64(nx_i64 a, nx_i64 b, nx_i64* r) { *r = (nx_i64)((nx_u64)a * (nx_u64)b); return __mulh(a, b) != (*r >> 63); }
NX_INLINE nx_bool nx_mul_U64(nx_u64 a, nx_u64 b, nx_u64* r) { *r = a * b; return __umulh(a, b) != 0; }
#else
NX_INLINE nx_bool nx_add_I64(nx_i64 a, nx_i64 b, nx_i64* r) { return __builtin_add_overflow(a, b, r); }
NX_INLINE nx_bool nx_sub_I64(nx_i64 a, nx_i64 b, nx_i64* r) { return __builtin_sub_overflow(a, b, r); }
NX_INLINE nx_bool nx_mul_I64(nx_i64 a, nx_i64 b, nx_i64* r) { return __builtin_mul_overflow(a, b, r); }
NX_INLINE nx_bool nx_mul_U64(nx_u64 a, nx_u64 b, nx_u64* r) { return __builtin_mul_overflow(a, b, r); }
#endif
static NX_NORETURN NX_COLD void nx_fail_cast_i(nx_u64 at, nx_i64 v, nx_bool big, const char* to) {
  char b[96]; if (big) snprintf(b, sizeof b, "%llu no cabe en %s", (unsigned long long)v, to); else snprintf(b, sizeof b, "%lld no cabe en %s", (long long)v, to);
  nx_fail(at, b);
}
/* Con el número ya escrito. */
static NX_NORETURN NX_COLD void nx_fail_cast_text(nx_u64 at, const char* v, nx_i64 n, const char* to) {
  char b[96]; snprintf(b, sizeof b, "%.*s no cabe en %s", (int)n, v, to); nx_fail(at, b);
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
#define NX_GONE(at) do { if (NX_WATCHES()) nx_text_gone(at); } while (0)
#else
#define NX_GONE(at) do { if (NX_UNLIKELY(NX_READ(&nx_watch.n))) nx_text_gone(at); } while (0)
#endif
#else
#define NX_GONE(at) ((void)0)
#endif

/* ---- Memoria por su dirección, para lo que está escrito en Nexo y va aquí delante (std/raw.n) ----
   Lo que falla ahí dentro no tiene sitio que señalar. */
#define NX_ADDR(x) ((nx_i64)(intptr_t)(x))
#define NX_NO_SITE UINT64_C(0)
/* La cuenta se hace con el puntero: así el compilador de C sabe de quién es, y un valor que no sale de su función no pasa por la memoria. */
#define NX_LAY(at, o) ((char*)(intptr_t)(at) + (o))
#define NX_LAY_OF(K, C) \
  NX_INLINE C nx_lay_get_##K(nx_i64 at, nx_i64 off) { C v; memcpy(&v, NX_LAY(at, off), sizeof v); return v; } \
  NX_INLINE void nx_lay_put_##K(nx_i64 at, nx_i64 off, C v) { memcpy(NX_LAY(at, off), &v, sizeof v); }
NX_LAY_OF(u8, uint8_t)
NX_LAY_OF(u32, uint32_t)
NX_LAY_OF(i64, nx_i64)
NX_LAY_OF(u64, nx_u64)
NX_INLINE nx_i64 nx_lay_at(nx_i64 at, nx_i64 off) { return NX_ADDR(NX_LAY(at, off)); }
NX_INLINE nx_u64 nx_lay_up(nx_u64 x, nx_i64 n) { return x << (n & 63); }
NX_INLINE nx_u64 nx_lay_down(nx_u64 x, nx_i64 n) { return x >> (n & 63); }
#if defined(_MSC_VER) && !defined(__clang__)
NX_INLINE nx_u64 nx_lay_high(nx_u64 a, nx_u64 b) { return __umulh(a, b); }
#else
NX_INLINE nx_u64 nx_lay_high(nx_u64 a, nx_u64 b) { return (nx_u64)((unsigned __int128)a * b >> 64); }
#endif
NX_INLINE void nx_lay_copy(nx_i64 to, nx_i64 from, nx_i64 n) { memmove(NX_LAY(to, 0), NX_LAY(from, 0), (size_t)n); }
NX_INLINE nx_i64 nx_lay_compare(nx_i64 a, nx_i64 b, nx_i64 n) { return memcmp(NX_LAY(a, 0), NX_LAY(b, 0), (size_t)n); }
NX_INLINE nx_i64 nx_lay_new(nx_i64 n) { return NX_ADDR(nx_alloc((size_t)n)); }
NX_INLINE nx_i64 nx_lay_grow(nx_i64 at, nx_i64 n) { return NX_ADDR(nx_realloc(NX_LAY(at, 0), (size_t)n)); }
NX_INLINE void nx_lay_free(nx_i64 at) { NX_GONE(at); nx_free(NX_LAY(at, 0)); }
NX_INLINE void nx_lay_share(nx_i64 at) { NX_HOLD(*(nx_i64*)(void*)NX_LAY(at, 0)); }
NX_INLINE nx_bool nx_lay_unshare(nx_i64 at) { return NX_LEAVE(*(nx_i64*)(void*)NX_LAY(at, 0)); }
NX_INLINE nx_i64 nx_lay_unused(nx_i64 at) { nx_strbuf* b = (nx_strbuf*)(void*)NX_LAY(at, 0); return NX_SPARE(b); }
NX_INLINE void nx_lay_out(nx_i64 at, nx_i64 n) { nx_out_bytes(NX_LAY(at, 0), n); }

