/* ---- Tareas: el reparto, solo con números. Lo mismo que src/tasks.rs; el resto está en std/task.n ---- */
#ifdef NX_USE_task_new
typedef struct { uint32_t age; uint8_t state, stop, ready; nx_i64 watcher; nx_future* work; } nx_task;
typedef struct { nx_i64 at, id; } nx_alarm;
static struct {
  nx_task* slots; nx_i64 n, c; nx_i64s spare;
  nx_i64* line; nx_i64 first, waiting, room; /* cola circular de las que pueden avanzar */
  nx_alarm* alarms; nx_i64 an, ac; /* montículo: la más temprana, la primera */
  nx_i64 current; nx_bool open; uint32_t turns;
} nx_tk;
static nx_task* nx_task_slot(nx_i64 id) {
  nx_i64 i = (id & 0xFFFFFFFF) - 1; nx_task* t;
  if (i < 0 || i >= nx_tk.n) return 0;
  t = nx_tk.slots + i; return t->state && (nx_i64)t->age == id >> 32 ? t : 0;
}
static nx_bool nx_task_open(void) { nx_bool o = nx_tk.open; nx_tk.open = 1; return !o; }
static void nx_task_close(void) { nx_tk.open = 0; nx_tk.waiting = nx_tk.an = 0; }
static nx_i64 nx_task_new(void) {
  nx_i64 i; nx_task* t; uint32_t age;
  if (nx_tk.spare.n) i = nx_tk.spare.p[--nx_tk.spare.n];
  else {
    if (nx_tk.n == nx_tk.c) nx_tk.slots = (nx_task*)nx_array_grow(nx_tk.slots, &nx_tk.c, sizeof *nx_tk.slots);
    i = nx_tk.n++; memset(nx_tk.slots + i, 0, sizeof *nx_tk.slots);
  }
  t = nx_tk.slots + i; age = (t->age + 1) & 0x7FFFFFFF; memset(t, 0, sizeof *t); t->age = age; t->state = 1;
  return (nx_i64)age << 32 | (i + 1);
}
static void nx_task_free(nx_i64 id) { nx_task* t = nx_task_slot(id); if (t) { t->state = 0; nx_i64s_push(&nx_tk.spare, (id & 0xFFFFFFFF) - 1); } }
static nx_i64 nx_task_state(nx_i64 id) { nx_task* t = nx_task_slot(id); return t ? t->state : 0; }
static nx_i64 nx_task_current(void) { return nx_tk.current; }
static nx_i64 nx_task_enter(nx_i64 id) { nx_i64 b = nx_tk.current; nx_tk.current = id; return b; }
static void nx_task_wake(nx_i64 id) {
  nx_task* t = nx_task_slot(id); if (!t || t->state != 1 || t->ready) return;
  if (nx_tk.waiting == nx_tk.room) {
    nx_i64 i, c = nx_tk.room ? nx_tk.room * 2 : 64; nx_i64* l = (nx_i64*)nx_alloc(nx_bytes(c, sizeof *l));
    for (i = 0; i < nx_tk.waiting; i++) l[i] = nx_tk.line[(nx_tk.first + i) % nx_tk.room];
    nx_free(nx_tk.line); nx_tk.line = l; nx_tk.first = 0; nx_tk.room = c;
  }
  t->ready = 1; nx_tk.line[(nx_tk.first + nx_tk.waiting++) % nx_tk.room] = id;
}
static void nx_task_stop(nx_i64 id) { nx_task* t = nx_task_slot(id); if (t) t->stop = 1; nx_task_wake(id); }
static nx_bool nx_task_stopped(nx_i64 id) { nx_task* t = nx_task_slot(id); return t && t->stop; }
static nx_bool nx_task_stopping(void) { return nx_task_stopped(nx_tk.current); }
static void nx_task_end(nx_i64 id, nx_i64 state) {
  nx_task* t = nx_task_slot(id); nx_i64 w; if (!t) return;
  t->state = (uint8_t)state; w = t->watcher; t->watcher = 0; nx_task_wake(w);
}
static void nx_task_watch(nx_i64 id) { nx_task* t = nx_task_slot(id); if (t) t->watcher = nx_tk.current; }
static nx_i64 nx_task_clock(void) {
#ifdef _WIN32
  return (nx_i64)GetTickCount64();
#else
  struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return (nx_i64)t.tv_sec * 1000 + t.tv_nsec / 1000000;
#endif
}
static void nx_task_alarm(nx_i64 at) {
  nx_i64 i, up; nx_alarm a;
  if (nx_tk.an == nx_tk.ac) nx_tk.alarms = (nx_alarm*)nx_array_grow(nx_tk.alarms, &nx_tk.ac, sizeof *nx_tk.alarms);
  a.at = at; a.id = nx_tk.current;
  for (i = nx_tk.an++; i > 0 && nx_tk.alarms[up = (i - 1) / 2].at > at; i = up) nx_tk.alarms[i] = nx_tk.alarms[up];
  nx_tk.alarms[i] = a;
}
static void nx_task_ring(void) {
  nx_i64 now; if (!nx_tk.an) return;
  now = nx_task_clock();
  while (nx_tk.an && nx_tk.alarms[0].at <= now) {
    nx_i64 id = nx_tk.alarms[0].id, i = 0, k; nx_alarm last = nx_tk.alarms[--nx_tk.an];
    while ((k = i * 2 + 1) < nx_tk.an) {
      if (k + 1 < nx_tk.an && nx_tk.alarms[k + 1].at < nx_tk.alarms[k].at) k++;
      if (nx_tk.alarms[k].at >= last.at) break;
      nx_tk.alarms[i] = nx_tk.alarms[k]; i = k;
    }
    nx_tk.alarms[i] = last; nx_task_wake(id);
  }
}
static void nx_task_nap(nx_i64 ms) {
#ifdef _WIN32
  Sleep(ms > 1000000 ? 1000000 : (DWORD)ms);
#else
  struct timespec t; t.tv_sec = (time_t)(ms / 1000); t.tv_nsec = (long)(ms % 1000) * 1000000; nanosleep(&t, 0);
#endif
}
static nx_i64 nx_task_next(void) {
  if (++nx_tk.turns % 32 == 0) nx_task_ring();
  for (;;) {
    while (nx_tk.waiting) {
      nx_i64 id = nx_tk.line[nx_tk.first]; nx_task* t = nx_task_slot(id);
      nx_tk.first = (nx_tk.first + 1) % nx_tk.room; nx_tk.waiting--;
      if (t && t->state == 1) { t->ready = 0; return id; }
    }
    if (!nx_tk.an) return 0;
    { nx_i64 w = nx_tk.alarms[0].at - nx_task_clock(); if (w > 0) nx_task_nap(w); }
    nx_task_ring();
  }
}
static void nx_task_keep(nx_i64 id, nx_future* f) { nx_task* t = nx_task_slot(id); if (t) t->work = f; else if (f) f->drop(f); }
static nx_future* nx_task_fetch(nx_i64 id) { nx_task* t = nx_task_slot(id); nx_future* f = 0; if (t) { f = t->work; t->work = 0; } return f; }
#endif
