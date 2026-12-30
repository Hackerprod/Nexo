/* ---- String, desde C: lo que hace rt/texts.n ---- */
NX_INLINE nx_bool nx_str_in(const nx_str* s) { return nx_texts_inside(NX_ADDR(s)); }
NX_INLINE nx_strbuf* nx_str_buf(const nx_str* s) { return nx_str_in(s) ? 0 : s->b; }
NX_INLINE const char* nx_str_p(const nx_str* s) { return nx_str_in(s) ? (const char*)s : s->p; }
NX_INLINE nx_i64 nx_str_n(const nx_str* s) { return nx_texts_length(NX_ADDR(s)); }
NX_INLINE nx_u64 nx_load8(const void* p) { nx_u64 v; memcpy(&v, p, 8); return v; }
NX_INLINE nx_str nx_str_short(const char* p, nx_i64 n) { nx_str r; nx_texts_small(NX_ADDR(&r), NX_ADDR(p), n); return r; } /* n <= NX_SHORT */
static nx_strbuf* nx_strbuf_new(nx_i64 cap) { return (nx_strbuf*)(intptr_t)nx_texts_buffer(cap); }
static nx_str nx_str_lit(const char* s) { nx_str r; r.p = s; r.n = (nx_i64)strlen(s); r.b = 0; return r; }
static nx_str nx_str_new(const char* p, nx_i64 n) { nx_str r; nx_texts_new(NX_ADDR(&r), NX_ADDR(p), n); return r; }
NX_INLINE nx_str nx_str_copy(const nx_str* s) { if ((intptr_t)s->b > 0) NX_HOLD(s->b->rc); return *s; }
NX_INLINE void nx_str_drop(nx_str* s) { nx_texts_close(NX_ADDR(s)); }
NX_INLINE nx_str nx_str_slice(const nx_str* s, nx_i64 from, nx_i64 len) { nx_str r; nx_texts_slice(NX_ADDR(&r), NX_ADDR(s), from, len); return r; }
static char* nx_str_cz(const nx_str* s) { nx_i64 n = nx_str_n(s); char* z = (char*)nx_alloc((size_t)n + 1); memcpy(z, nx_str_p(s), (size_t)n); z[n] = 0; return z; }
NX_INLINE nx_bool nx_str_eq(const nx_str* a, const nx_str* b) { return nx_texts_same(NX_ADDR(a), NX_ADDR(b)); }
static int nx_str_cmp(const nx_str* a, const nx_str* b) { nx_i64 c = nx_texts_order(NX_ADDR(a), NX_ADDR(b)); return c < 0 ? -1 : c > 0; }
NX_INLINE nx_bool nx_str_last(const nx_str* s, nx_i64 more) { return nx_texts_last(NX_ADDR(s), more); }
static nx_str nx_str_concat(int count, const nx_str* const* s) { nx_str r; char desk[48]; nx_texts_join(NX_ADDR(&r), NX_ADDR(desk), count, NX_ADDR(s)); return r; }

/* Constructor de texto: `nx_sb b = {0};` … `nx_sb_done(&b)`. Con `out`, lo que se le pone va
   directo a la salida: imprimir un valor no reserva memoria. */
typedef struct { nx_strbuf* b; nx_bool out; } nx_sb;
static void nx_sb_put(nx_sb* s, const char* p, nx_i64 n) { nx_texts_put(NX_ADDR(s), NX_ADDR(p), n); }
static void nx_sb_char(nx_sb* s, char c) { nx_texts_put(NX_ADDR(s), NX_ADDR(&c), 1); }
static void nx_sb_cstr(nx_sb* s, const char* p) { nx_sb_put(s, p, (nx_i64)strlen(p)); }
static nx_str nx_sb_done(nx_sb* s) { nx_str r; nx_texts_take(NX_ADDR(&r), NX_ADDR(s)); return r; }
#define NX_LINE (&(nx_sb){0, 1})
static NX_NORETURN NX_COLD void nx_fail_str(nx_u64 at, const nx_str* s) { nx_fail(at, nx_str_cz(s)); }

/* Cómo recibe una lista lo que está escrito en Nexo, en rt/: la dirección de estos tres. */
typedef struct { void* p; nx_i64 n, c; } nx_block;

/* ---- List<T>: { T* p; nx_i64 n, c; } ----
   Cómo crece está en rt/lists.n. Desde C se dice así: sitio para uno más en una lista llena. */
#define NX_GROW(P, N, C, T) do { nx_block q_ = {(P), (N), (C)}; nx_lists_grow(NX_ADDR(&q_), sizeof(T)); (P) = (T*)q_.p; (C) = q_.c; } while (0)
/* Antes de un bucle no se piden de golpe más de estos bytes. */
#define NX_AHEAD ((nx_u64)1 << 30)

/* Una región: cuántos bytes tiene, cuántos ha dado y, detrás, lo repartido. Lo que hace está en rt/regions.n. */
typedef struct { nx_i64 size, given; }* nx_region;
#define NX_SAME_SIZE(a, b) _Static_assert((a) == (b), "el tamaño no es el previsto")

/* List<String>, List<I64> y Bytes tienen nombre fijo porque los usa la biblioteca. */
typedef struct { nx_str* p; nx_i64 n, c; } nx_strs;
typedef struct { nx_i64* p; nx_i64 n, c; } nx_i64s;
typedef struct { uint8_t* p; nx_i64 n, c; } nx_u8s;
typedef struct { uint8_t* p; nx_i64 n; } nx_part; /* Slice<U8> */
static void nx_strs_drop(nx_strs* a) { while (a->n) nx_str_drop(&a->p[--a->n]); nx_free(a->p); a->p = 0; a->c = 0; }
static void nx_i64s_drop(nx_i64s* a) { nx_free(a->p); a->p = 0; a->n = a->c = 0; }

/* ---- Texto de los valores básicos. Los decimales están en rt/floats.n ---- */
static int nx_u64_text(char* end, nx_u64 u) { return (int)nx_texts_digits(NX_ADDR(end), u); }
static int nx_i64_text(char* end, nx_i64 v) { return (int)nx_texts_signed(NX_ADDR(end), v); }
static void nx_sb_i64(nx_sb* s, nx_i64 v) { char b[24]; int n = nx_i64_text(b + 24, v); nx_sb_put(s, b + 24 - n, n); }
static void nx_sb_u64(nx_sb* s, nx_u64 v) { char b[24]; int n = nx_u64_text(b + 24, v); nx_sb_put(s, b + 24 - n, n); }
/* El texto de un entero cabe siempre en el propio valor. */
static nx_str nx_str_i64(nx_i64 v) { char b[24]; int n = nx_i64_text(b + 24, v); return nx_str_short(b + 24 - n, n); }
static nx_str nx_str_u64(nx_u64 v) { char b[24]; int n = nx_u64_text(b + 24, v); return nx_str_short(b + 24 - n, n); }
static void nx_out_i64(nx_i64 v) { char b[24]; int n = nx_i64_text(b + 24, v); nx_out_bytes(b + 24 - n, n); }
static void nx_out_u64(nx_u64 v) { char b[24]; int n = nx_u64_text(b + 24, v); nx_out_bytes(b + 24 - n, n); }

/* ---- Hash estructural (fórmula en ARQUITECTURA.md) ---- */
#define NX_HASH_SEED UINT64_C(0xcbf29ce484222325)
NX_INLINE nx_u64 nx_hash_u64(nx_u64 h, nx_u64 v) { return nx_texts_hash_word(h, v); }
static nx_u64 nx_hash_f64(nx_u64 h, double x) { nx_u64 v; if (x == 0) x = 0; memcpy(&v, &x, 8); return nx_hash_u64(h, v); }
NX_INLINE nx_u64 nx_hash_bytes(nx_u64 h, const char* p, nx_i64 n) { return nx_texts_hash_bytes(h, NX_ADDR(p), n); }
static nx_u64 nx_hash_str(nx_u64 h, const nx_str* s) { return nx_texts_hash_text(h, NX_ADDR(s)); }
NX_INLINE nx_u64 nx_hash_end(nx_u64 h) { return h ^ h >> 32; }

/* ---- Arranque: el programa corre en un hilo con pila grande y límite conocido ---- */
/* Lo cambia `nexo build --stack`. El margen es para la biblioteca de C, que no mira cuánta queda: con una pila pequeña, la cuarta parte. */
#ifndef NX_STACK_BYTES
#define NX_STACK_BYTES ((size_t)256 << 20)
#define NX_STACK_LEAST ((size_t)16 << 20) /* sin pedir una, el programa se conforma con menos si no queda sitio */
#else
#define NX_STACK_LEAST NX_STACK_BYTES
#endif
#define NX_MARGIN_OF(n) ((n) / 4 < ((size_t)8 << 20) ? (n) / 4 : (size_t)8 << 20)
#define NX_STACK_MARGIN NX_MARGIN_OF(NX_STACK_BYTES)
NX_OWN(NX_STATE NX_LOCAL char* nx_stack_limit;)
#ifndef NX_PYTHON
#define NX_MY_STACK() ((size_t)(nx_sp() - (nx_stack_limit - NX_STACK_MARGIN)) < NX_STACK_BYTES)
#if !defined(NX_UNIT) && !defined(NX_GUEST)
static int nx_program(void);
#endif
#else
NX_OWN(NX_STATE NX_LOCAL char *nx_stack_from, *nx_stack_to;)
#define NX_MY_STACK() (nx_sp() >= nx_stack_from && nx_sp() < nx_stack_to)
#endif

/* ---- Librerías de C ---- */
/* Antes de salir de Nexo, que se vea lo ya escrito: C puede escribir también. */
#ifdef NX_THREADS
#define nx_c_go() nx_out_flush()
#else
#define nx_c_go() do { if (nx_olen) nx_out_flush(); } while (0)
#endif
/* Closures que C se ha guardado; se liberan cuando se cierra su dueño. */
typedef struct nx_kept { struct nx_kept* next; void* owner; void* env; void (*drop)(void*); } nx_kept;
NX_OWN(NX_STATE nx_kept* nx_keeps;)
NX_INLINE void nx_c_keep(void* owner, void* env, void (*drop)(void*)) {
  nx_kept* k = (nx_kept*)nx_alloc(sizeof *k);
  k->next = nx_keeps; k->owner = owner; k->env = env; k->drop = drop; nx_keeps = k;
}
NX_INLINE void nx_c_drop(void* owner) {
  nx_kept **at = &nx_keeps, *gone = 0, *k;
  while ((k = *at)) { if (k->owner == owner) { *at = k->next; k->next = gone; gone = k; } else at = &k->next; }
  while ((k = gone)) { gone = k->next; if (k->drop) k->drop(k->env); nx_free(k->env); nx_free(k); }
}
/* C llama a Nexo: solo vale en el hilo del programa. */
NX_INLINE void nx_c_back(void) {
  if (NX_UNLIKELY(!NX_MY_STACK())) {
    fputs("fallo: la librería de C llamó a Nexo desde otro hilo\n", stderr); fflush(stderr); _Exit(101);
  }
}
/* Texto para C. Con un cero dentro llegaría cortado. */
NX_INLINE char* nx_c_text(nx_u64 at, const nx_str* s) {
  if (nx_str_n(s) && memchr(nx_str_p(s), 0, (size_t)nx_str_n(s))) nx_fail(at, "el texto lleva un carácter nulo y C lo cortaría ahí");
  return nx_str_cz(s);
}
static NX_COLD nx_str nx_c_string(const char* p) {
  static const char bad[] = "\xEF\xBF\xBD";
  const unsigned char* s = (const unsigned char*)(p ? p : "");
  nx_sb b = {0};
  while (*s) { /* lo que no sea UTF-8 se cambia por el signo de sustitución */
    int n = *s < 0x80 ? 1 : *s >= 0xC2 && *s < 0xE0 ? 2 : *s >= 0xE0 && *s < 0xF0 ? 3 : *s >= 0xF0 && *s < 0xF5 ? 4 : 0, i;
    for (i = 1; i < n; i++) if ((s[i] & 0xC0) != 0x80) { n = 0; break; }
    if ((n == 3 && ((*s == 0xE0 && s[1] < 0xA0) || (*s == 0xED && s[1] > 0x9F))) || (n == 4 && ((*s == 0xF0 && s[1] < 0x90) || (*s == 0xF4 && s[1] > 0x8F)))) n = 0;
    if (n) { nx_sb_put(&b, (const char*)s, n); s += n; } else { nx_sb_put(&b, bad, 3); s++; }
  }
  return nx_sb_done(&b);
}
#if !defined(NX_PYTHON) && !defined(NX_UNIT) && !defined(NX_GUEST)
NX_OWN(NX_STATE int nx_status;)
/* Un programa que va bien pero no pudo escribir su salida no acaba bien: quien la guardó en un disco lleno tiene un trozo. */
static int nx_finish(int status) {
  nx_out_flush();
  if (status || !nx_out_failed()) return status;
  if (nx_cut.gone) nx_cut_end();
  fputs("error: no se pudo escribir en la consola (-9002)\n", stderr); return 1;
}
/* Con `nexo build --cpu`: qué instrucciones hacen falta y no hay, para decirlo en vez de cerrarse de golpe. */
static const char* nx_cpu_lacks(void) {
#if defined(_WIN32) && defined(__AVX512F__)
  if (!IsProcessorFeaturePresent(41)) return "AVX-512";
#endif
#if defined(_WIN32) && defined(__AVX2__)
  if (!IsProcessorFeaturePresent(40)) return "AVX2";
#endif
#if !defined(_WIN32) && defined(__x86_64__) && (defined(__AVX512F__) || defined(__AVX2__) || defined(__SSE4_2__))
  __builtin_cpu_init();
#ifdef __AVX512F__
  if (!__builtin_cpu_supports("avx512f")) return "AVX-512";
#endif
#ifdef __AVX2__
  if (!__builtin_cpu_supports("avx2")) return "AVX2";
#endif
#ifdef __SSE4_2__
  if (!__builtin_cpu_supports("sse4.2")) return "SSE4.2";
#endif
#endif
  return 0;
}
static nx_bool nx_cpu_bad(void) {
  const char* what = nx_cpu_lacks();
  if (what) fprintf(stderr, "error: este ejecutable se hizo para procesadores con %s, y este no lo tiene\n", what);
  return what != 0;
}
#ifdef NX_THREADS
#define NX_START() nx_mutex_make(&nx_gate)
#define NX_END() nx_out_flush()
#else
#define NX_START() ((void)0)
#define NX_END() ((void)0)
#endif
NX_STATE size_t nx_stack_got = NX_STACK_BYTES;
#ifndef _WIN32
#include <sys/mman.h>
#endif
#ifdef _WIN32
static DWORD WINAPI nx_thread(LPVOID x) { (void)x; NX_START(); nx_stack_limit = nx_sp() - nx_stack_got + NX_MARGIN_OF(nx_stack_got); nx_status = nx_program(); NX_END(); return 0; }
int main(int argc, char** argv) {
  HANDLE h; UINT cp;
  if (nx_cpu_bad()) return 2;
  nx_argc = argc; nx_argv = argv;
  nx_tty = _isatty(_fileno(stdout)) != 0; nx_no_out = _fileno(stdout) < 0;
  _setmode(_fileno(stdout), _O_BINARY); _setmode(_fileno(stderr), _O_BINARY); _setmode(_fileno(stdin), _O_BINARY);
  cp = GetConsoleOutputCP(); SetConsoleOutputCP(CP_UTF8);
  while (!(h = CreateThread(NULL, nx_stack_got, nx_thread, NULL, STACK_SIZE_PARAM_IS_A_RESERVATION, NULL)) && nx_stack_got / 4 >= NX_STACK_LEAST) nx_stack_got /= 4;
  if (!h) { fputs("error: no se pudo crear la pila del programa\n", stderr); return 2; }
  WaitForSingleObject(h, INFINITE);
  argc = nx_finish(nx_status);
  if (cp) SetConsoleOutputCP(cp);
  return argc;
}
#else
static void nx_cut_seen(int s) { (void)s; } /* hace algo, aunque no sea nada: así lo que lance el programa empieza como siempre */
static void nx_cut_begin(void) {
  struct sigaction was, now;
  if (sigaction(SIGPIPE, 0, &was) || was.sa_handler != SIG_DFL) return;
  memset(&now, 0, sizeof now); now.sa_handler = nx_cut_seen; now.sa_flags = SA_RESTART;
  nx_cut.mine = !sigaction(SIGPIPE, &now, 0);
}
static void* nx_thread(void* x) { (void)x; NX_START(); nx_stack_limit = nx_sp() - nx_stack_got + NX_MARGIN_OF(nx_stack_got); nx_status = nx_program(); NX_END(); return 0; }
int main(int argc, char** argv) {
  pthread_attr_t a; pthread_t t;
  if (nx_cpu_bad()) return 2;
  nx_argc = argc; nx_argv = argv; nx_tty = isatty(1) != 0; nx_no_out = fcntl(1, F_GETFD) < 0;
  nx_cut_begin();
  if (pthread_attr_init(&a)) return 2;
  /* Con un límite de memoria (`ulimit -v`), una pila que se lo lleva todo no sirve: tiene que quedar otra mitad para lo demás. Solo se reserva. */
  for (;; nx_stack_got /= 4) {
    size_t all = nx_stack_got + nx_stack_got / 2;
    void* room = mmap(0, all, PROT_NONE, MAP_PRIVATE | MAP_ANONYMOUS | MAP_NORESERVE, -1, 0);
    nx_bool last = nx_stack_got / 4 < NX_STACK_LEAST, good = room != MAP_FAILED || last;
    if (room != MAP_FAILED) munmap(room, all);
    good = good && !pthread_attr_setstacksize(&a, nx_stack_got) && !pthread_create(&t, &a, nx_thread, 0);
    if (good) break;
    if (!last) continue;
    fputs("error: no se pudo crear la pila del programa\n", stderr); return 2;
  }
  pthread_join(t, 0);
  return nx_finish(nx_status);
}
#endif
#endif
