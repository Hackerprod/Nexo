/* Nexo: núcleo de la biblioteca de ejecución. Se incrusta en el .c generado.
   Compila en gcc, clang y MSVC (/std:c11). Todo es `static` con prefijo nx_. */
/* Un programa grande va en varios `.c` (nexo/cgen/units.n). El estado de este archivo es de todos: lo tiene el
   principal, y a los demás se lo presta. Toda variable que no sea constante lleva NX_STATE. */
#if defined(NX_UNIT)
#define NX_STATE extern
#elif defined(NX_UNITS) || defined(NX_OUTSIDE) /* lo segundo: lo mira el código de nexo/own */
#define NX_STATE
#else
#define NX_STATE static
#endif
/* Cómo se llama a lo que comparten el programa y esto: como siempre, salvo en Windows con el generador propio, que escribe para todos con el convenio de
   los demás (nexo/own/rest.n). `NX_SYS`: a esta la llama el sistema. */
#ifndef NX_ABI
#define NX_ABI
#endif
#define NX_SYS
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
typedef struct nx_hot_slot {
  void* volatile to; void* (NX_ABI *volatile way)(int h, void** z, void* s, struct nx_hot_slot* k);
#ifdef NX_HOT_OWN
  const struct nxo_way* info; /* el generador propio dice cómo se sigue con una tabla */
#endif
} nx_hot_slot;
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
typedef struct { nx_hot_seat* seats; const nx_hot_part* parts; int n; void (NX_ABI *tasks)(void (NX_ABI *each)(void*)); void* (NX_ABI *shell)(void*); void (NX_ABI *later)(void (NX_ABI *)(void)); struct nx_hot_still** still; } nx_hot_live;
/* Una copia de lo que alguien miraba de una constante cuando cambió su tipo. */
typedef struct nx_hot_still { struct nx_hot_still* next; long long n; } nx_hot_still;
/* `alive`: pone los valores vivos como los quiere lo nuevo. Da lo que se contesta a `nexo`, y si empieza por `a`, ya está hecho. */
typedef struct { const char* const* files; nx_hot_part part; const nx_hot_link* links; void* const* ends; int n; const char* (NX_ABI *alive)(const nx_hot_live*); } nx_hot_gen;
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
#define nx_raw_spare NX_OF(14, nx_i64)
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
#else
#define NX_OWN(...) __VA_ARGS__
#endif
#define NX_OUT_ROOM 65536
#ifdef NX_THREADS /* cada hilo pide el suyo la primera vez que escribe: casi ninguno lo hace */
typedef char* nx_hot_obuf;
#else
typedef char nx_hot_obuf[NX_OUT_ROOM];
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
typedef struct nx_future { nx_bool (NX_ABI *run)(void*); void (NX_ABI *drop)(void*); void* out; nx_bool kept; } nx_future;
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
NX_OWN(NX_STATE NX_LOCAL nx_hot_obuf nx_obuf;)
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
#ifdef NX_THREADS
  if (NX_UNLIKELY(!nx_obuf) && !(nx_obuf = (char*)malloc(NX_OUT_ROOM))) { nx_out(p, n); return; }
#endif
  if (n > NX_OUT_ROOM - nx_olen) {
    size_t old = nx_olen; nx_olen = 0; nx_out(nx_obuf, old);
    if (n >= NX_OUT_ROOM) { nx_out(p, n); return; }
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
typedef struct { nx_res r; void (NX_ABI *drop)(nx_res); nx_i64 of; } nx_live;
NX_OWN(NX_STATE nx_live* nx_opened; NX_STATE size_t nx_open_n, nx_open_c;)
static void nx_track(nx_res r, void (NX_ABI *drop)(nx_res)) {
  nx_gate_close();
  if (nx_open_n == nx_open_c) { size_t c = nx_open_c ? nx_open_c * 2 : 16; nx_live* p = (nx_live*)realloc(nx_opened, c * sizeof *p); if (!p) { nx_gate_open(); drop(r); return; } nx_opened = p; nx_open_c = c; }
  nx_opened[nx_open_n].r = r; nx_opened[nx_open_n].of = NX_SELF(); nx_opened[nx_open_n++].drop = drop;
  nx_gate_open();
}
static void nx_untrack(nx_i64 id, void (NX_ABI *drop)(nx_res)) {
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
static NX_LOCAL void (NX_ABI *nx_catch)(nx_u64 at, const char* msg);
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
NX_INLINE nx_i64 nx_lay_trailing(nx_u64 x) { unsigned long i; return _BitScanForward64(&i, x) ? (nx_i64)i : 64; }
#else
NX_INLINE nx_u64 nx_lay_high(nx_u64 a, nx_u64 b) { return (nx_u64)((unsigned __int128)a * b >> 64); }
NX_INLINE nx_i64 nx_lay_trailing(nx_u64 x) { return x ? __builtin_ctzll(x) : 64; }
#endif
NX_INLINE void nx_lay_copy(nx_i64 to, nx_i64 from, nx_i64 n) { memmove(NX_LAY(to, 0), NX_LAY(from, 0), (size_t)n); }
NX_INLINE nx_i64 nx_lay_compare(nx_i64 a, nx_i64 b, nx_i64 n) { return memcmp(NX_LAY(a, 0), NX_LAY(b, 0), (size_t)n); }
NX_INLINE void nx_lay_zero(nx_i64 at, nx_i64 n) { memset(NX_LAY(at, 0), 0, (size_t)n); }
NX_INLINE nx_i64 nx_lay_read(nx_i64 at) { return NX_READ((nx_i64*)(void*)NX_LAY(at, 0)); }
NX_INLINE nx_i64 nx_lay_add(nx_i64 at, nx_i64 n) { return NX_ADD((nx_i64*)(void*)NX_LAY(at, 0), n); }
NX_INLINE nx_bool nx_lay_swap(nx_i64 at, nx_i64 old, nx_i64 now) { return NX_SWAP_IF((nx_i64*)(void*)NX_LAY(at, 0), old, now); }

