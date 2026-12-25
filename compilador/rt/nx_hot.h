/* Recarga en caliente de un ejecutable de desarrollo (F0-D17 §7, H2). Va detrás de nx_core.h, en el principal y en cada biblioteca.
   Cada función se llama por su sitio en `nx_hot`; `live` cuenta las que están a medias. Todo va en un hilo, menos quien mira si hay
   algo nuevo (`nx_hot_look`), que solo deja el cambio en `nx_hot_next`. Lo decide y lo prepara `nexo` (src/hot.rs). */
#define NX_HOT_CAP 65536
/* Lo que puede crecer el marco de una función que ya está en marcha. */
#define NX_HOT_SPARE 4096
typedef struct { int f; void *fn, *run; } nx_hot_fn;
typedef struct { int id, base, nf, nc; const nx_hot_fn* fns; const int* changed; const char* const* files; int (*cross)(int f, int h, void* s, const char** why); } nx_hot_gen;
NX_STATE void *nx_hot[NX_HOT_CAP], *nx_hot_run[NX_HOT_CAP];
NX_STATE nx_i64 nx_hot_live[NX_HOT_CAP];
NX_STATE volatile int nx_hot_ready;
#ifdef NX_UNIT
extern int nx_hot_loop(int f, int h, void* s);
extern void nx_hot_try(void);
#else
static const nx_hot_gen* volatile nx_hot_next;
static int nx_hot_now;
static const char *nx_hot_in, *nx_hot_out;
#ifdef _WIN32
static CRITICAL_SECTION nx_hot_lock;
#define nx_hot_close() EnterCriticalSection(&nx_hot_lock)
#define nx_hot_open() LeaveCriticalSection(&nx_hot_lock)
#else
#include <dlfcn.h>
static pthread_mutex_t nx_hot_lock = PTHREAD_MUTEX_INITIALIZER;
#define nx_hot_close() pthread_mutex_lock(&nx_hot_lock)
#define nx_hot_open() pthread_mutex_unlock(&nx_hot_lock)
#endif
static FILE* nx_hot_file(const char* path, const char* mode) {
#ifdef _WIN32
  WCHAR w[1024], m[8];
  if (!MultiByteToWideChar(CP_UTF8, 0, path, -1, w, 1024) || !MultiByteToWideChar(CP_UTF8, 0, mode, -1, m, 8)) return 0;
  return _wfopen(w, m);
#else
  return fopen(path, mode);
#endif
}
/* Una línea para `nexo`: qué ha pasado, con qué cambio, en qué función y por qué. */
static void nx_hot_say(char what, int id, int f, const char* why) {
  FILE* o = nx_hot_file(nx_hot_out, "ab");
  if (o) { fprintf(o, "%c %d %d %s\n", what, id, f, why ? why : ""); fclose(o); }
}
static char nx_hot_last; static int nx_hot_last_f;
static void nx_hot_wait(char what, const nx_hot_gen* g, int f, const char* why) {
  if (nx_hot_last == what && nx_hot_last_f == f) return;
  nx_hot_last = what; nx_hot_last_f = f; nx_hot_say(what, g->id, f, why);
}
static void nx_hot_put(const nx_hot_gen* g) {
  int i;
  for (i = 0; i < g->nf; i++) { nx_hot[g->fns[i].f] = g->fns[i].fn; nx_hot_run[g->fns[i].f] = g->fns[i].run; }
  nx_files = g->files; nx_hot_now = g->id;
}
/* El cambio que espera, si es para lo que hay puesto. */
static const nx_hot_gen* nx_hot_take(void) {
  const nx_hot_gen* g = nx_hot_next;
  if (g && g->base != nx_hot_now) { nx_hot_say('s', g->id, 0, 0); nx_hot_next = g = 0; }
  if (!g) nx_hot_ready = 0;
  return g;
}
static void nx_hot_install(const nx_hot_gen* g) { nx_hot_put(g); nx_hot_next = 0; nx_hot_ready = 0; nx_hot_say('a', g->id, 0, 0); }
/* La primera función cambiada que está a medias, sin contar la que pregunta. */
static int nx_hot_busy(const nx_hot_gen* g, int own) {
  int i;
  for (i = 0; i < g->nc; i++) if (nx_hot_live[g->changed[i]] > (g->changed[i] == own)) return g->changed[i];
  return -1;
}
NX_EXPORT void nx_hot_try(void) {
  const nx_hot_gen* g; int f;
  nx_hot_close();
  if ((g = nx_hot_take()) != 0) { if ((f = nx_hot_busy(g, -1)) < 0) nx_hot_install(g); else if (nx_hot_last != 'w') nx_hot_wait('l', g, f, 0); }
  nx_hot_open();
}
/* La función `f` va a empezar otra vuelta del bucle `h`. Si puede seguir en la nueva, su marco queda listo y da por dónde. */
NX_EXPORT int nx_hot_loop(int f, int h, void* s) {
  const nx_hot_gen* g; const char* why = 0; int i, at = 0, own = -1;
  nx_hot_close();
  if ((g = nx_hot_take()) != 0) {
    for (i = 0; i < g->nc; i++) if (g->changed[i] == f) own = f;
    if ((i = nx_hot_busy(g, own)) >= 0) { if (nx_hot_last != 'w') nx_hot_wait('l', g, i, 0); }
    else if (own < 0) nx_hot_install(g);
    else if ((at = g->cross(f, h, s, &why)) != 0) nx_hot_install(g);
    else nx_hot_wait('w', g, f, why);
  }
  nx_hot_open();
  return at;
}
static const nx_hot_gen* nx_hot_load(const char* path) {
#ifdef _WIN32
  WCHAR w[1024]; HMODULE m;
  if (!MultiByteToWideChar(CP_UTF8, 0, path, -1, w, 1024) || !(m = LoadLibraryW(w))) { char e[64]; snprintf(e, sizeof e, "error %lu", GetLastError()); nx_hot_say('e', 0, 0, e); return 0; }
  return (const nx_hot_gen*)(void*)GetProcAddress(m, "nx_gen");
#else
  void* m = dlopen(path, RTLD_NOW | RTLD_LOCAL);
  if (!m) { nx_hot_say('e', 0, 0, dlerror()); return 0; }
  return (const nx_hot_gen*)dlsym(m, "nx_gen");
#endif
}
/* Mira si `nexo` ha dejado otra biblioteca: su ruta es lo que dice el archivo. Las cargadas no se descargan: puede quedar un texto suyo. */
static void nx_hot_look(void) {
  static char seen[4096], now[4096];
  const char* pid = getenv("NEXO_HOT_PID");
#ifdef _WIN32
  HANDLE owner = pid ? OpenProcess(SYNCHRONIZE, FALSE, (DWORD)atol(pid)) : NULL;
#endif
  for (;;) {
    FILE* i; size_t n = 0;
    /* Si a `nexo` lo cierran de golpe, esto no se queda solo. */
#ifdef _WIN32
    Sleep(20);
    if (owner && WaitForSingleObject(owner, 0) == WAIT_OBJECT_0) _Exit(2);
#else
    usleep(20000);
    if (pid && getppid() != atol(pid)) _Exit(2);
#endif
    if ((i = nx_hot_file(nx_hot_in, "rb")) != 0) { n = fread(now, 1, sizeof now - 1, i); fclose(i); }
    now[n] = 0;
    /* `-` retira el que espera; el salto de línea dice que está entero. */
    if (!n || now[n - 1] != '\n' || !strcmp(seen, now)) continue;
    strcpy(seen, now); now[n - 1] = 0;
    { const nx_hot_gen* g = strncmp(now, "-", 1) ? nx_hot_load(now) : 0; nx_hot_close(); nx_hot_next = g; nx_hot_last = 0; nx_hot_ready = 1; nx_hot_open(); }
  }
}
#ifdef _WIN32
static DWORD WINAPI nx_hot_thread(LPVOID x) { (void)x; nx_hot_look(); return 0; }
#else
static void* nx_hot_thread(void* x) { (void)x; nx_hot_look(); return 0; }
#endif
static void nx_hot_start(const nx_hot_gen* g) {
  nx_hot_put(g);
  nx_hot_in = getenv("NEXO_HOT_IN"); nx_hot_out = getenv("NEXO_HOT_OUT");
  if (!nx_hot_in || !nx_hot_out) return;
#ifdef _WIN32
  InitializeCriticalSection(&nx_hot_lock);
  CloseHandle(CreateThread(NULL, 0, nx_hot_thread, NULL, 0, NULL));
#else
  { pthread_t t; if (!pthread_create(&t, 0, nx_hot_thread, 0)) pthread_detach(t); }
#endif
}
#endif
