/* ---- Tareas: cómo es el reparto de un hilo, y lo que da el sistema. Lo demás está en rt/tasks.n y std/task.n ---- */
#ifdef NX_USE_task_new
typedef struct { nx_i64 at, id; } nx_alarm;
/* Un `task.Run` en marcha. Si dentro se abre otro, el de fuera se queda parado hasta que acabe. */
typedef struct nx_level {
  struct nx_level* outer;
  nx_i64* line; nx_i64 first, waiting, room; /* cola circular de las que pueden avanzar */
  nx_alarm* alarms; nx_i64 an, ac; /* montículo: la más temprana, la primera */
  nx_i64* watched; nx_i64 wn, wc; /* las que miran una conexión */
  nx_i64 current, alive; uint32_t turns;
} nx_level;
typedef struct {
  uint32_t age; uint8_t state, stop, ready;
  uint8_t looking, listed; /* 1: a leer, 2: a escribir en `fd`, hasta `due` */
  nx_i64 fd, due, watcher, alarm; nx_level* level; nx_future* work;
  struct nx_far* away; nx_bool sent; /* `far` es de windows.h. Con varios hilos: la hace otro (`sent`), o es de otro */
} nx_task;
typedef struct { nx_task* slots; nx_i64 n, c; nx_i64s spare; nx_level *top, *base; nx_i64 home; nx_bool split; nx_i64s quits; void (*doze)(nx_i64 ms); void (*leave)(void); } nx_deal;
static NX_LOCAL nx_deal nx_tk; /* `quits`: paradas por otro hilo sin haber acabado; solo falta soltar lo que tienen. `split`: reparte entre hilos, o es uno de ellos */
/* Las formas que da por hechas rt/tasks.n. */
_Static_assert(offsetof(nx_deal, spare) == 24 && offsetof(nx_deal, top) == 48 && offsetof(nx_deal, home) == 64, "el reparto no es como lo ve rt/tasks.n");
_Static_assert(offsetof(nx_level, line) == 8 && offsetof(nx_level, alarms) == 40 && offsetof(nx_level, watched) == 64 && offsetof(nx_level, current) == 88
  && offsetof(nx_level, turns) == 104 && sizeof(nx_level) == 112, "un nivel del reparto no es como lo ve rt/tasks.n");
_Static_assert(offsetof(nx_task, state) == 4 && offsetof(nx_task, listed) == 8 && offsetof(nx_task, fd) == 16 && offsetof(nx_task, alarm) == 40 && offsetof(nx_task, level) == 48
  && offsetof(nx_task, sent) == 72 && sizeof(nx_task) == 80, "una tarea no es como la ve rt/tasks.n");
/* Lo de todos los hilos. Las campanas, que despiertan a uno, y sus manos, para esperarlo, van aparte: son del sistema. */
typedef struct { nx_i64 refs, from, receipt, to, id; } nx_far; /* `id`: el de la tarea en quien la hace */
typedef struct nx_post { struct nx_post* next; nx_i64 what, id, state; nx_far* away; nx_future* work; char* text; nx_i64 size; nx_note_s last; } nx_post;
typedef struct nx_home {
  nx_post *first, *last; nx_i64 idle, polling, leave, gone, load; nx_future* boss;
  void (*shake)(struct nx_home*); nx_i64 fd;
} nx_home;
#define NX_HOMES 65
static struct { nx_i64 n, idle, most, stuck; nx_home at[NX_HOMES]; } nx_town;
#define nx_homes nx_town.at
#define nx_home_n nx_town.n
_Static_assert(sizeof(nx_far) == 40 && offsetof(nx_post, last) == 64 && sizeof(nx_post) == 96, "un recado no es como lo ve rt/tasks.n");
_Static_assert(offsetof(nx_home, load) == 48 && sizeof(nx_home) == 80, "un hilo no es como lo ve rt/tasks.n");
static nx_i64 nx_task_clock(void) {
#ifdef _WIN32
  return (nx_i64)GetTickCount64();
#else
  struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return (nx_i64)t.tv_sec * 1000 + t.tv_nsec / 1000000;
#endif
}
static void nx_task_nap(nx_i64 ms) {
  nx_hot_rest();
#ifdef _WIN32
  Sleep(ms > 1000000 ? 1000000 : (DWORD)ms);
#else
  struct timespec t; t.tv_sec = (time_t)(ms / 1000); t.tv_nsec = (long)(ms % 1000) * 1000000; nanosleep(&t, 0);
#endif
  nx_hot_back();
}
/* La consola deja una entrada: sus hilos ya no esperan nada, y al acabar lo dicen en `gone` (nx_vm.h). */
#ifdef NX_USE_spot_cut
static volatile int64_t nx_vm_cut;
#define NX_CUT_SHORT NX_SEE(nx_vm_cut)
#else
#define NX_CUT_SHORT 0
#endif
/* Lo que pide rt/tasks.n (std/raw.n). */
static inline int64_t nx_spot_deal(void) { return NX_ADDR(&nx_tk); }
static inline int64_t nx_spot_homes(void) { return NX_ADDR(&nx_town); }
static inline void nx_spot_doze(int64_t ms) { nx_tk.doze(ms); }
static inline void nx_spot_snooze(int64_t ms) { nx_task_nap(ms); }
static inline void nx_spot_flush(void) { nx_out_flush(); }
static inline void nx_spot_leave(void) { if (nx_tk.leave) nx_tk.leave(); }
static inline void nx_spot_drop_work(int64_t at) { nx_future* f = (nx_future*)(void*)NX_AT(at, 0); f->drop(f); }
/* Esperar deja que mientras se cambie un tipo. */
static inline void nx_spot_stand_still(void) { nx_hot_rest(); }
static inline void nx_spot_move_on(void) { nx_hot_back(); }
static inline void nx_spot_coming(int64_t n) { (void)n; nx_hot_came(n); }
static inline nx_bool nx_spot_cut_short(void) { return NX_CUT_SHORT != 0; }
/* El último fallo de un hilo va con lo que manda. */
static inline void nx_spot_take_note(int64_t at) { memcpy(NX_AT(at, 0), &nx_last, sizeof nx_last); memset(&nx_last, 0, sizeof nx_last); }
static inline void nx_spot_give_note(int64_t at) { nx_note_s* p = (nx_note_s*)(void*)NX_AT(at, 0); if (p->code) { nx_str_drop(&nx_last.detail); nx_last = *p; } }
static inline void nx_spot_speak(int64_t at, int64_t n) {
#ifdef NX_PYTHON
  if (!at) nx_quit();
  nx_out_flush(); nx_out(NX_AT(at, 0), (size_t)n);
#else
  (void)at; (void)n;
#endif
}
static inline void nx_spot_close_gate(void) { nx_gate_close(); }
static inline void nx_spot_open_gate(void) { nx_gate_open(); }
#ifdef NX_THREADS
#ifdef _WIN32
typedef HANDLE nx_hand;
#else
typedef pthread_t nx_hand;
#endif
static nx_bell nx_bells[NX_HOMES]; static nx_hand nx_hands[NX_HOMES];
static nx_bool nx_far_start(nx_i64 home);
static inline void nx_spot_shake(int64_t at) { nx_home* h = (nx_home*)(void*)NX_AT(at, 0); h->shake(h); }
static inline void nx_spot_make_bell(int64_t home) { nx_bell_make(nx_bells + home); }
static inline void nx_spot_ring_bell(int64_t home) { nx_bell_ring(nx_bells + home); }
/* Con el cerrojo cerrado, que se abre mientras espera. */
static void nx_spot_wait_bell(int64_t home, int64_t ms) {
#ifdef _WIN32
  SleepConditionVariableCS(nx_bells + home, &nx_gate, ms < 0 ? INFINITE : (DWORD)ms);
#else
  if (ms < 0) pthread_cond_wait(nx_bells + home, &nx_gate);
  else {
    struct timespec t; clock_gettime(CLOCK_REALTIME, &t);
    t.tv_sec += (time_t)(ms / 1000); t.tv_nsec += (long)(ms % 1000) * 1000000; if (t.tv_nsec >= 1000000000) { t.tv_sec++; t.tv_nsec -= 1000000000; }
    pthread_cond_timedwait(nx_bells + home, &nx_gate, &t);
  }
#endif
}
static inline int64_t nx_spot_processors(void) {
#ifdef _WIN32
  SYSTEM_INFO s; GetSystemInfo(&s); return (nx_i64)s.dwNumberOfProcessors;
#else
  return (nx_i64)sysconf(_SC_NPROCESSORS_ONLN);
#endif
}
static inline nx_bool nx_spot_start(int64_t home) { return nx_far_start(home); }
static inline void nx_spot_join(int64_t home) {
#ifdef _WIN32
  WaitForSingleObject(nx_hands[home], INFINITE); CloseHandle(nx_hands[home]);
#else
  pthread_join(nx_hands[home], 0);
#endif
}
#else
/* Aquí no se llega: sin varios hilos, `split` es siempre falso. */
static inline void nx_spot_shake(int64_t at) { (void)at; }
static inline void nx_spot_make_bell(int64_t home) { (void)home; }
static inline void nx_spot_ring_bell(int64_t home) { (void)home; }
static inline void nx_spot_wait_bell(int64_t home, int64_t ms) { (void)home; (void)ms; }
static inline int64_t nx_spot_processors(void) { return 1; }
static inline nx_bool nx_spot_start(int64_t home) { (void)home; return 0; }
static inline void nx_spot_join(int64_t home) { (void)home; }
#endif
#endif
