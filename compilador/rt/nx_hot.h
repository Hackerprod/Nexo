/* Recarga en caliente de un ejecutable (F0-D17 §7, H2). Va detrás de todo lo demás, solo en el principal. Lo que se carga lo prepara
   `nexo` (nexo/hot/native.n) con lo que escribe nexo/cgen/hot.n.
   Sin la carpeta que dejó `nexo build` en este equipo, y de este usuario, aquí no pasa nada: ni un hilo, ni se mira otra vez. */
#ifndef NX_HOT_OWN
static void* nx_hot_at(int i) {
  switch (i) {
#ifdef NX_THREADS
    case 0: return &nx_gate; case 1: return &nx_self;
#endif
    case 2: return &nx_argc; case 3: return &nx_argv; case 4: return &nx_obuf; case 5: return &nx_olen; case 6: return &nx_no_out; case 7: return &nx_tty;
    case 8: return &nx_here; case 9: return &nx_opened; case 10: return &nx_open_n; case 11: return &nx_open_c; case 12: return &nx_stack_limit; case 13: return &nx_keeps;
    case 14: return &nx_raw_spare; case 15: return &nx_last; case 16: return &nx_exits; case 17: return &nx_mock_count;
#ifdef NX_USE_app_interrupt
    case 18: return (void*)&nx_asked;
#endif
    case 19: return &nx_caller; case 20: return &nx_hot_calls; case 21: return &nx_hot_me; case 22: return (void*)&nx_hot_stop;
#ifndef NX_PLAIN
    case 23: nx_heap_take(); return &nx_heap;
    case 24: nx_heap_leave(); return 0;
#endif
    case 25: return &nx_input; case 26: return nx_mock_used; case 27: return &nx_cut;
#ifdef NX_WATCH
    case 28: return &nx_watch;
#endif
    default: return 0;
  }
}
#endif
#define NX_HOT_PARTS 4096
static nx_hot_part nx_hot_parts[NX_HOT_PARTS]; static int nx_hot_n;

/* ---- Parar a todos los hilos para cambiar un tipo (H3) ----
   Cada uno se para solo: al empezar una vuelta de un bucle de los que se miran, porque entonces todos los sitios llevan a `nx_hot_park`, o mientras
   espera a algo de fuera. Lo que hay en marcha está en la lista de llamadas de cada hilo. */
typedef struct nx_hot_end { struct nx_hot_end* next; void (NX_ABI *run)(void); } nx_hot_end;
static nx_hot_end* nx_hot_ends; /* solo se toca con todos parados, o quien va a hacerlo */
static void nx_hot_nap(int us) {
#ifdef _WIN32
  Sleep((DWORD)((us + 999) / 1000));
#else
  usleep((useconds_t)us);
#endif
}
#if defined(_MSC_VER) && !defined(__clang__)
#define NX_HOT_SWAP(p, old, new) _InterlockedCompareExchange((volatile long*)(p), (new), (old))
#else
#define NX_HOT_SWAP(p, old, new) __sync_val_compare_and_swap((p), (old), (new))
#endif
NX_STATE void nx_hot_hold(void) {
  nx_hot_end *all, *e;
  do { NX_SHOW(nx_hot_me.still, 1); while (NX_SEE(nx_hot_stop) == 1) nx_hot_nap(50); NX_SHOW(nx_hot_me.still, 0); nx_hot_fence(); } while (NX_SEE(nx_hot_stop) == 1);
  nx_gate_close(); all = nx_hot_ends; nx_hot_ends = 0; NX_HOT_SWAP(&nx_hot_stop, 2, 0); nx_gate_open();
  while ((e = all) != 0) { all = e->next; e->run(); nx_free(e); } /* lo que sobra de los valores de antes, que lo cierra el programa */
}
static void* nx_hot_park(int h, void** z, void* s, nx_hot_slot* k) {
  void* go; nx_hot_seat* me = &nx_hot_me; nx_hot_call q;
  NX_HOT_IN(q, k, h, s ? (void**)s : z);
  me->k = k; me->z = z; me->s = s; me->h = h;
  nx_hot_hold();
  me->k = 0; go = q.go; NX_HOT_OUT(q);
  if (go == NX_HOT_BACK) go = 0;
  if (go) return go;
  { void* (NX_ABI *way)(int, void**, void*, nx_hot_slot*) = NX_SEE(k->way); return !way || way == nx_hot_park ? 0 : way(h, z, s, k); }
}
#ifdef NX_USE_task_new
#define NX_HOT_DEAL (&nx_tk)
#else
#define NX_HOT_DEAL 0
#endif
static nx_bool nx_hot_quiet(void) {
  nx_hot_seat* s; nx_bool yes = NX_READ(&nx_hot_room.coming) == 0;
  nx_gate_close(); for (s = nx_hot_room.first; s; s = s->next) if (!NX_SEE(s->still)) yes = 0;
  nx_gate_open(); return yes;
}
static void nx_hot_tasks(void (NX_ABI *each)(void*)) {
#ifdef NX_USE_task_new
  nx_hot_seat* s; nx_i64 i;
  for (s = nx_hot_room.first; s; s = s->next) { nx_deal* d = (nx_deal*)s->tasks; for (i = 0; i < d->n; i++) if (d->slots[i].state && d->slots[i].work) each(d->slots[i].work); }
#ifdef NX_THREADS
  for (i = 0; i < NX_HOMES; i++) { nx_post* p; for (p = nx_homes[i].first; p; p = p->next) if (p->work) each(p->work); }
#endif
#else
  (void)each;
#endif
}

/* Una llamada `async` a medias que sigue en otra función: su marco se queda donde está, porque alguien lo tiene, y lleva a uno nuevo. `cell`: el
   resultado ya no cabe donde lo dejaba la de antes, y está ahí. */
typedef struct nx_hot_shell { nx_future* in; void *out, *cell; void (NX_ABI *drop)(void*); nx_future* of; struct nx_hot_shell* next; } nx_hot_shell;
static nx_hot_shell* nx_hot_done; /* las que acabaron con el resultado aparte: `out` ya no dice cuáles son */
static nx_hot_shell* nx_hot_find(nx_future* v, nx_bool take) {
  nx_hot_shell **at, *w; nx_gate_close();
  for (at = &nx_hot_done; (w = *at) != 0; at = &w->next) if (w->of == v) { if (take) *at = w->next; break; }
  nx_gate_open(); return w;
}
static nx_bool nx_hot_over(void* z) { (void)z; return 0; }
static nx_bool nx_hot_run_in(void* z) {
  nx_future* v = (nx_future*)z; nx_hot_shell* w = (nx_hot_shell*)v->out;
  if (w->in->run(w->in)) return 1;
  v->run = nx_hot_over;
  if (w->cell) { v->out = w->cell; w->of = v; nx_gate_close(); w->next = nx_hot_done; nx_hot_done = w; nx_gate_open(); return 0; }
  v->out = w->out; v->drop = w->drop; nx_free(w->in); nx_free(w); return 0;
}
static void nx_hot_drop_in(void* z) {
  nx_future* v = (nx_future*)z; nx_hot_shell* w = v->run == nx_hot_over ? nx_hot_find(v, 1) : (nx_hot_shell*)v->out; void (NX_ABI *drop)(void*) = w->drop;
  v->out = w->out; w->in->drop(w->in); nx_free(w); drop(v);
}
static void* nx_hot_wrap(void* z, void* in, void* cell) {
  nx_future* v = (nx_future*)z; nx_hot_shell* w = (nx_hot_shell*)nx_zalloc(sizeof *w);
  w->in = (nx_future*)in; w->out = v->out; w->cell = cell; w->drop = v->drop; v->out = w; v->run = nx_hot_run_in; v->drop = nx_hot_drop_in; return z;
}
static void* nx_hot_inside(void* z) {
  nx_future* v = (nx_future*)z; nx_hot_shell* w = 0;
  if (v->run == nx_hot_run_in) w = (nx_hot_shell*)v->out; else if (v->run == nx_hot_over && v->drop == nx_hot_drop_in) w = nx_hot_find(v, 0);
  return w ? w->in : 0;
}
static void nx_hot_later(void (NX_ABI *f)(void)) { nx_hot_end **at = &nx_hot_ends, *e = (nx_hot_end*)nx_zalloc(sizeof *e); while (*at) at = &(*at)->next; e->run = f; *at = e; }
/* Una función sigue como estaba. Se dice una vez por cambio; se vuelve a intentar en cada vuelta. */
static void nx_hot_keeps(const char* why) {
  static const char* said[256]; static int n; int i;
  nx_gate_close();
  for (i = 0; i < n; i++) if (said[i] == why) break;
  if (i == n && n < 256) { said[n++] = why; fprintf(stderr, "%s\n", why); fflush(stderr); }
  nx_gate_open();
}
#ifndef NX_HOT_OWN
static const nx_hot_host nx_hot_lend = {nx_hot_at, nx_hot_ext, nx_hot_keeps, 0, 0, fwrite, fflush, 0, fputs, fprintf, exit, malloc, calloc, realloc, free, nx_hot_wrap, nx_hot_hold};
static int nx_hot_bad(FILE* f) { return ferror(f); }
#endif

#ifdef _WIN32
typedef HANDLE nx_hot_pipe; typedef WCHAR nx_hot_char;
#else
#include <dlfcn.h>
#include <signal.h>
#include <sys/stat.h>
#include <sys/wait.h>
typedef int nx_hot_pipe; typedef char nx_hot_char;
#endif
#define NX_HOT_PATH 2048
#ifdef NX_HOT_OWN
/* Por dónde se sigue, en tablas (nexo/own/change.n). De cada número de sitio: si no se puede, por qué; lo que no puede quedar sin cerrar; y la función, o
   el marco nuevo si es `async`. */
typedef struct { nx_i64 z; nx_bool (NX_ABI *calm)(void*); const char* note; } nxo_calm;
/* Un local en un marco nuevo: dónde va, cuál es en lo que se da, si es una referencia, y dónde está el suyo propio si no se da. */
typedef struct { nx_i64 off, z, ref, own; } nxo_spot;
typedef struct { nx_i64 size, result, n; const nxo_spot* puts; void *run, *drop; } nxo_frame;
typedef struct { nx_i64 h; const char* note; nx_i64 n; const nxo_calm* calms; void* go; const nxo_frame* frame; } nxo_step;
typedef struct nxo_way { nx_i64 n; const nxo_step* steps; } nxo_way;
static nx_future* nxo_frame_new(const nxo_frame* f, void** z) {
  char* g = (char*)nx_zalloc((size_t)f->size); nx_future* v = (nx_future*)(void*)g; nx_i64 i;
  for (i = 0; i < f->n; i++) { const nxo_spot* x = f->puts + i; void* p = z[x->z]; *(void**)(void*)(g + x->off) = x->ref ? (p ? *(void**)p : 0) : p ? p : (void*)(g + x->own); }
  v->run = (nx_bool (NX_ABI *)(void*))f->run; v->drop = (void (NX_ABI *)(void*))f->drop; return v;
}
static void* nxo_hot_way(int h, void** z, void* s, nx_hot_slot* k) {
  const nxo_way* w = k->info; nx_i64 i, c;
  for (i = 0; i < w->n; i++) if (w->steps[i].h == h) {
    const nxo_step* t = w->steps + i;
    if (t->note) { nx_hot_keeps(t->note); return 0; }
    for (c = 0; c < t->n; c++) if (!t->calms[c].calm(z[t->calms[c].z])) { nx_hot_keeps(t->calms[c].note); return 0; }
    return t->frame ? nx_hot_wrap(s, nxo_frame_new(t->frame, z), 0) : t->go;
  }
  return 0;
}
/* Lo que hay en un cambio. `table`: las funciones de aquí que usa, por dónde están desde `nx_hot_load`. */
struct na_tables;
typedef struct { const nx_hot_gen* gen; void** table; nx_i64 n; nx_u64 stamp; const struct na_tables* tables; } nxo_change;
extern const nx_u64 nx_hot_stamp; static const struct na_tables* na_given; static const char* NX_ABI na_change(const nx_hot_live* live);
#endif
static void nx_hot_put(const nx_hot_gen* g) {
  int i;
  nx_hot_parts[nx_hot_n++] = g->part;
  nx_files = g->files;
#ifdef NX_HOT_OWN
  for (i = 0; i < g->n; i++) nx_hot_parts[g->links[i].part].slots[g->links[i].slot]->info = (const nxo_way*)g->ends[g->links[i].way];
  nx_hot_fence();
  for (i = 0; i < g->n; i++) NX_SHOW(nx_hot_parts[g->links[i].part].slots[g->links[i].slot]->way, nxo_hot_way);
#else
  for (i = 0; i < g->n; i++) NX_SHOW(nx_hot_parts[g->links[i].part].slots[g->links[i].slot]->way, (void* (NX_ABI *)(int, void**, void*, nx_hot_slot*))g->ends[g->links[i].way]);
#endif
  nx_hot_fence();
  for (i = 0; i < g->n; i++) NX_SHOW(nx_hot_parts[g->links[i].part].slots[g->links[i].slot]->to, g->ends[g->links[i].to]);
}
/* El código de un cambio se queda para siempre, porque algo a medias puede volver a él; pero lo normal es que nadie vuelva. Sus páginas, que son las
   del archivo, se sueltan cuando ya han llegado otros dos: si hacen falta, el sistema las trae otra vez. Las que se escriben no se tocan. */
#ifdef __linux__
#include <link.h>
#include <sys/mman.h>
static int nx_hot_cool(struct dl_phdr_info* d, size_t n, void* at) {
  uintptr_t x = (uintptr_t)at, page = (uintptr_t)sysconf(_SC_PAGESIZE); int i, in = 0; (void)n;
  for (i = 0; i < d->dlpi_phnum; i++) if (d->dlpi_phdr[i].p_type == PT_LOAD && x - (d->dlpi_addr + d->dlpi_phdr[i].p_vaddr) < d->dlpi_phdr[i].p_memsz) in = 1;
  for (i = 0; in && i < d->dlpi_phnum; i++) if (d->dlpi_phdr[i].p_type == PT_LOAD && !(d->dlpi_phdr[i].p_flags & PF_W)) {
    uintptr_t a = (d->dlpi_addr + d->dlpi_phdr[i].p_vaddr) / page * page, b = (d->dlpi_addr + d->dlpi_phdr[i].p_vaddr + d->dlpi_phdr[i].p_filesz + page - 1) / page * page;
    madvise((void*)a, b - a, MADV_DONTNEED);
  }
  return in;
}
static void nx_hot_cold(void* now) { static void* last[2]; if (last[1]) dl_iterate_phdr(nx_hot_cool, last[1]); last[1] = last[0]; last[0] = now; }
#elif defined(_WIN32)
/* Soltar lo que no está sujeto es la forma de sacarlo de la memoria del proceso. No se pierde nada de lo escrito. */
static void nx_hot_cold(void* now) {
  static char* last[2]; MEMORY_BASIC_INFORMATION m, b; char* at;
  if (last[1] && VirtualQuery(last[1], &b, sizeof b))
    for (at = (char*)b.AllocationBase; VirtualQuery(at, &m, sizeof m) && m.AllocationBase == b.AllocationBase; at = (char*)m.BaseAddress + m.RegionSize)
      if (m.State == MEM_COMMIT && (m.Protect == PAGE_EXECUTE_READ || m.Protect == PAGE_READONLY)) VirtualUnlock(m.BaseAddress, m.RegionSize);
  last[1] = last[0]; last[0] = (char*)now;
}
#else
static void nx_hot_cold(void* now) { (void)now; }
#endif
/* Carga una biblioteca y pone lo suyo en su sitio. Da lo que se contesta a `nexo`: `a` y cuántos valores ha convertido, `e` y el fallo, `y` y por qué
   todavía no, o `n` y qué valor no se puede convertir. Se puede volver a intentar con la misma. */
static const char* nx_hot_load(const char* path) {
  static char bad[1024]; static nx_hot_still* stills;
#ifdef NX_HOT_OWN
  static nx_hot_gen mine;
#else
  static nx_hot_host me;
#endif
 
  const nx_hot_gen* (*start)(const nx_hot_host*); const nx_hot_gen* g; int i; void* lib;
  if (nx_hot_n == NX_HOT_PARTS) return "e van demasiados cambios";
#ifdef _WIN32
  { WCHAR w[NX_HOT_PATH]; HMODULE m;
    if (!MultiByteToWideChar(CP_UTF8, 0, path, -1, w, NX_HOT_PATH) || !(m = LoadLibraryW(w))) { snprintf(bad, sizeof bad, "e error %lu", GetLastError()); return bad; }
    lib = m; start = (const nx_hot_gen* (*)(const nx_hot_host*))(void*)GetProcAddress(m, "nx_hot_begin"); }
#else
  lib = dlopen(path, RTLD_NOW | RTLD_LOCAL); if (!lib) { snprintf(bad, sizeof bad, "e %s", dlerror()); return bad; }
  start = (const nx_hot_gen* (*)(const nx_hot_host*))dlsym(lib, "nx_hot_begin");
#endif
  if (!start) return "e no es un cambio de Nexo";
#ifdef NX_HOT_OWN
  { nxo_change* c = (nxo_change*)(void*)start; nx_i64 k;
    if (c->stamp != nx_hot_stamp) return "e el cambio es de otro ejecutable";
    if (c->n) { for (k = 0; k < c->n; k++) c->table[k] = (char*)c->table[k] + (intptr_t)nx_hot_load; c->n = 0; }
    mine = *c->gen; mine.alive = c->tables ? na_change : 0; g = &mine; na_given = c->tables; }
#else
  if (!me.at) { me = nx_hot_lend; me.out = stdout; me.err = stderr; me.bad = nx_hot_bad; }
  g = start(&me);
#endif
  if (!g->alive) { nx_hot_put(g); nx_hot_cold((void*)start); return "a 0"; }
  { const char* said = "y está ocupado en algo de fuera que no acaba, como leer un archivo, o en una cuenta larga"; void* (NX_ABI **was)(int, void**, void*, nx_hot_slot*); nx_i64 n = 0, k; int t;
    for (i = 0; i < nx_hot_n; i++) for (k = 0; nx_hot_parts[i].slots[k]; k++) n++;
    was = (void* (NX_ABI **)(int, void**, void*, nx_hot_slot*))malloc((size_t)(n + 1) * sizeof *was); if (!was) return "e no queda memoria";
    NX_SHOW(nx_hot_stop, 1); nx_hot_fence();
    for (n = i = 0; i < nx_hot_n; i++) for (k = 0; nx_hot_parts[i].slots[k]; k++) { was[n++] = nx_hot_parts[i].slots[k]->way; NX_SHOW(nx_hot_parts[i].slots[k]->way, nx_hot_park); }
    nx_hot_fence();
    for (t = 0; t < 150 && !nx_hot_quiet(); t++) nx_hot_nap(200);
    if (t < 150) { nx_hot_live all; all.seats = nx_hot_room.first; all.parts = nx_hot_parts; all.n = nx_hot_n; all.tasks = nx_hot_tasks; all.shell = nx_hot_inside; all.later = nx_hot_later; all.still = &stills; said = g->alive(&all); }
    for (n = i = 0; i < nx_hot_n; i++) for (k = 0; nx_hot_parts[i].slots[k]; k++) { NX_SHOW(nx_hot_parts[i].slots[k]->way, was[n]); n++; }
    if (*said == 'a') nx_hot_put(g);
    nx_hot_fence(); NX_SHOW(nx_hot_stop, nx_hot_ends ? 2 : 0); free(was);
    if (said != bad) { snprintf(bad, sizeof bad, "%s", said); }
    if (*bad == 'a') nx_hot_cold((void*)start);
    /* No ha cambiado nada: nadie tiene nada suyo. */
#ifdef _WIN32
    else FreeLibrary((HMODULE)lib);
#else
    else dlclose(lib);
#endif
    return bad;
  }
}

/* ---- Los archivos del programa, y `nexo` ---- */
#ifdef _WIN32
static nx_i64 nx_hot_mark(const WCHAR* path) {
  WIN32_FILE_ATTRIBUTE_DATA d; if (!GetFileAttributesExW(path, GetFileExInfoStandard, &d)) return -1;
  return (nx_i64)(((nx_u64)d.ftLastWriteTime.dwHighDateTime << 32 | d.ftLastWriteTime.dwLowDateTime) * 31 + d.nFileSizeLow);
}
static void nx_hot_pause(void) { Sleep(80); }
static nx_i64 nx_hot_take(nx_hot_pipe p, char* b, size_t n) { DWORD got; return ReadFile(p, b, (DWORD)n, &got, NULL) && got ? (nx_i64)got : 0; }
static void nx_hot_give(nx_hot_pipe p, const char* b) { DWORD put; WriteFile(p, b, (DWORD)strlen(b), &put, NULL); }
static void nx_hot_shut(nx_hot_pipe p) { CloseHandle(p); }
static int nx_hot_spawn(const WCHAR* nexo, const WCHAR* dir, nx_hot_pipe* in, nx_hot_pipe* out) {
  static WCHAR line[NX_HOT_PATH * 2 + 64];
  SECURITY_ATTRIBUTES s = {sizeof s, NULL, TRUE}; HANDLE a, b, c, d, err = GetStdHandle(STD_ERROR_HANDLE), all[3]; PROCESS_INFORMATION p; STARTUPINFOEXW si; SIZE_T room = 0; BOOL ok; int n = 2;
  if (!CreatePipe(&a, &b, &s, 0)) return 0;
  if (!CreatePipe(&c, &d, &s, 0)) { CloseHandle(a); CloseHandle(b); return 0; }
  SetHandleInformation(b, HANDLE_FLAG_INHERIT, 0); SetHandleInformation(c, HANDLE_FLAG_INHERIT, 0);
  if (err && err != INVALID_HANDLE_VALUE && !DuplicateHandle(GetCurrentProcess(), err, GetCurrentProcess(), &err, 0, TRUE, DUPLICATE_SAME_ACCESS)) err = NULL;
  all[0] = a; all[1] = d; if (err && err != INVALID_HANDLE_VALUE) all[n++] = err;
  memset(&si, 0, sizeof si); si.StartupInfo.cb = sizeof si; si.StartupInfo.dwFlags = STARTF_USESTDHANDLES; si.StartupInfo.hStdInput = a; si.StartupInfo.hStdOutput = d; si.StartupInfo.hStdError = err;
  /* solo estos tres: los puertos y archivos del programa no son suyos */
  InitializeProcThreadAttributeList(NULL, 1, 0, &room); si.lpAttributeList = (LPPROC_THREAD_ATTRIBUTE_LIST)malloc(room);
  ok = si.lpAttributeList && InitializeProcThreadAttributeList(si.lpAttributeList, 1, 0, &room) && UpdateProcThreadAttribute(si.lpAttributeList, 0, PROC_THREAD_ATTRIBUTE_HANDLE_LIST, all, (SIZE_T)n * sizeof *all, NULL, NULL);
  _snwprintf(line, sizeof line / sizeof *line, L"\"%ls\" recarga \"%ls\"", nexo, dir);
  ok = ok && CreateProcessW(nexo, line, NULL, NULL, TRUE, EXTENDED_STARTUPINFO_PRESENT, NULL, NULL, &si.StartupInfo, &p);
  free(si.lpAttributeList); CloseHandle(a); CloseHandle(d); if (n == 3) CloseHandle(err);
  if (!ok) { CloseHandle(b); CloseHandle(c); return 0; }
  CloseHandle(p.hThread); CloseHandle(p.hProcess); *in = b; *out = c; return 1;
}
#else
static nx_i64 nx_hot_mark(const char* path) {
  struct stat d; if (stat(path, &d)) return -1;
#ifdef __APPLE__
  return (nx_i64)(((nx_u64)d.st_mtimespec.tv_sec * 1000000000u + (nx_u64)d.st_mtimespec.tv_nsec) * 31 + (nx_u64)d.st_size);
#else
  return (nx_i64)(((nx_u64)d.st_mtim.tv_sec * 1000000000u + (nx_u64)d.st_mtim.tv_nsec) * 31 + (nx_u64)d.st_size);
#endif
}
static void nx_hot_pause(void) { usleep(80000); }
static nx_i64 nx_hot_take(nx_hot_pipe p, char* b, size_t n) { ssize_t got; do got = read(p, b, n); while (got < 0 && errno == EINTR); return got > 0 ? got : 0; }
static void nx_hot_give(nx_hot_pipe p, const char* b) { ssize_t put = write(p, b, strlen(b)); (void)put; }
static void nx_hot_shut(nx_hot_pipe p) { close(p); }
static int nx_hot_pid;
static int nx_hot_spawn(const char* nexo, const char* dir, nx_hot_pipe* in, nx_hot_pipe* out) {
  int a[2], b[2], i; pid_t p; long most = sysconf(_SC_OPEN_MAX); const char* args[4];
  args[0] = nexo; args[1] = "recarga"; args[2] = dir; args[3] = 0;
  if (most < 0 || most > 65536) most = 65536;
  if (pipe(a)) return 0;
  if (pipe(b)) { close(a[0]); close(a[1]); return 0; }
  fcntl(a[1], F_SETFD, FD_CLOEXEC); fcntl(b[0], F_SETFD, FD_CLOEXEC);
  if ((p = fork()) < 0) { close(a[0]); close(a[1]); close(b[0]); close(b[1]); return 0; }
  if (!p) {
    sigset_t none; sigemptyset(&none); sigprocmask(SIG_SETMASK, &none, 0);
    dup2(a[0], 0); dup2(b[1], 1);
    for (i = 3; i < most; i++) close(i); /* los puertos y archivos del programa no son suyos */
    execv(nexo, (char* const*)args); _exit(127);
  }
  close(a[0]); close(b[1]); *in = a[1]; *out = b[0]; nx_hot_pid = p; return 1;
}
#endif
static nx_hot_char nx_hot_dir[NX_HOT_PATH], *nx_hot_names; static nx_i64* nx_hot_marks; static int nx_hot_files;
/* Los avisos de `nexo`, una línea cada uno: la ruta de una biblioteca. Se le contesta `a`, o `e` y el fallo. */
static void nx_hot_talk(nx_hot_pipe in, nx_hot_pipe out) {
  static char b[NX_HOT_PATH * 2]; size_t n = 0; nx_i64 got;
  while (n < sizeof b - 1 && (got = nx_hot_take(out, b + n, sizeof b - 1 - n)) > 0) {
    char* end; n += (size_t)got; b[n] = 0;
    while ((end = strchr(b, '\n')) != 0) {
      const char* bad; *end++ = 0; bad = nx_hot_load(b);
      nx_hot_give(in, bad); nx_hot_give(in, "\n");
      n -= (size_t)(end - b); memmove(b, end, n + 1);
    }
  }
}
static void nx_hot_look(void) {
  /* la carpeta, y detrás la ruta de `nexo` y las de los archivos, como están en `archivos` */
  for (;;) {
    const nx_hot_char *at, *nexo = nx_hot_names; int i, some = 0; nx_hot_pipe in, out;
    nx_hot_pause();
#ifdef _WIN32
    for (at = nexo + wcslen(nexo) + 1, i = 0; i < nx_hot_files; i++, at += wcslen(at) + 1)
#else
    for (at = nexo + strlen(nexo) + 1, i = 0; i < nx_hot_files; i++, at += strlen(at) + 1)
#endif
    { nx_i64 m = nx_hot_mark(at); if (m != nx_hot_marks[i] && m != -1) { nx_hot_marks[i] = m; some = 1; } }
    if (!some) continue;
    /* si el sistema no deja ahora, en la próxima vuelta */
    if (!nx_hot_spawn(nexo, nx_hot_dir, &in, &out)) { for (i = 0; i < nx_hot_files; i++) nx_hot_marks[i] = -2; continue; }
    nx_hot_talk(in, out); nx_hot_shut(in); nx_hot_shut(out);
#ifndef _WIN32
    waitpid(nx_hot_pid, 0, 0);
#endif
    if (nx_hot_n > 1) return; /* `nexo` se fue después de cambiar algo: otro no sabría qué hay puesto */
  }
}
#ifdef _WIN32
static DWORD WINAPI nx_hot_thread(LPVOID x) { (void)x; nx_hot_look(); return 0; }
#else
static void* nx_hot_thread(void* x) { sigset_t all; (void)x; sigfillset(&all); pthread_sigmask(SIG_BLOCK, &all, 0); nx_hot_look(); return 0; }
#endif
/* Busca lo que dejó `nexo build` al hacer este ejecutable: `<caché>/vivo/<id>/archivos`. */
static void nx_hot_start(void) {
  const char* id = nx_hot_id;
  char* text; size_t n, i; FILE* f;
#ifdef _WIN32
  WCHAR base[NX_HOT_PATH], file[NX_HOT_PATH + 16]; int k;
  nx_hot_parts[nx_hot_n].runs = nx_hot_mine; nx_hot_parts[nx_hot_n++].slots = nx_hot_all;
  if ((n = GetEnvironmentVariableW(L"NEXO_CACHE", base, NX_HOT_PATH - 128)) != 0) { if (n >= NX_HOT_PATH - 128) return; _snwprintf(nx_hot_dir, NX_HOT_PATH, L"%ls\\vivo\\%hs", base, id); }
  else { n = GetEnvironmentVariableW(L"LOCALAPPDATA", base, NX_HOT_PATH - 128); if (!n || n >= NX_HOT_PATH - 128) return; _snwprintf(nx_hot_dir, NX_HOT_PATH, L"%ls\\nexo\\cache\\vivo\\%hs", base, id); }
  _snwprintf(file, NX_HOT_PATH + 16, L"%ls\\archivos", nx_hot_dir);
  if (!(f = _wfopen(file, L"rb"))) return;
#else
  char file[NX_HOT_PATH + 16]; struct stat d; const char* v = getenv("NEXO_CACHE");
  nx_hot_parts[nx_hot_n].runs = nx_hot_mine; nx_hot_parts[nx_hot_n++].slots = nx_hot_all;
  if (getuid() != geteuid() || getgid() != getegid()) return;
  if (v && *v) snprintf(nx_hot_dir, NX_HOT_PATH, "%s/vivo/%s", v, id);
#ifdef __APPLE__
  else if ((v = getenv("HOME")) && *v) snprintf(nx_hot_dir, NX_HOT_PATH, "%s/Library/Caches/nexo/vivo/%s", v, id);
#else
  else if ((v = getenv("XDG_CACHE_HOME")) && *v) snprintf(nx_hot_dir, NX_HOT_PATH, "%s/nexo/vivo/%s", v, id);
  else if ((v = getenv("HOME")) && *v) snprintf(nx_hot_dir, NX_HOT_PATH, "%s/.cache/nexo/vivo/%s", v, id);
#endif
  else return;
  /* de quien lo ejecuta, y que nadie más pueda escribir en ella */
  if (stat(nx_hot_dir, &d) || !S_ISDIR(d.st_mode) || d.st_uid != getuid() || (d.st_mode & 022)) return;
  snprintf(file, sizeof file, "%s/archivos", nx_hot_dir);
  if (!(f = fopen(file, "rb"))) return;
#endif
  fseek(f, 0, SEEK_END); n = (size_t)ftell(f); fseek(f, 0, SEEK_SET);
  text = (char*)malloc(n + 1); if (!text || fread(text, 1, n, f) != n || !n || text[n - 1] != '\n') { free(text); fclose(f); return; }
  fclose(f); text[n] = 0;
  for (i = 0; i < n; i++) if (text[i] == '\n') { text[i] = 0; nx_hot_files++; }
  nx_hot_files--; /* la primera línea es `nexo` */
#ifdef _WIN32
  k = MultiByteToWideChar(CP_UTF8, 0, text, (int)n, NULL, 0); nx_hot_names = (WCHAR*)malloc(((size_t)k + 1) * sizeof(WCHAR));
  if (!nx_hot_names) return;
  MultiByteToWideChar(CP_UTF8, 0, text, (int)n, nx_hot_names, k); nx_hot_names[k] = 0; free(text);
#else
  nx_hot_names = text;
#endif
  nx_hot_marks = (nx_i64*)malloc(((size_t)nx_hot_files + 1) * sizeof(nx_i64)); if (!nx_hot_marks) return;
  { const nx_hot_char* at = nx_hot_names; int j;
#ifdef _WIN32
    for (at += wcslen(at) + 1, j = 0; j < nx_hot_files; j++, at += wcslen(at) + 1) nx_hot_marks[j] = nx_hot_mark(at);
    nx_hot_sit(NX_HOT_DEAL); CloseHandle(CreateThread(NULL, 0, nx_hot_thread, NULL, 0, NULL));
#else
    for (at += strlen(at) + 1, j = 0; j < nx_hot_files; j++, at += strlen(at) + 1) nx_hot_marks[j] = nx_hot_mark(at);
    nx_hot_sit(NX_HOT_DEAL); { pthread_t t; if (!pthread_create(&t, 0, nx_hot_thread, 0)) pthread_detach(t); }
#endif
  }
}
