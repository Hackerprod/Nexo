/* ---- Tareas: el reparto, solo con números. Lo mismo que src/tasks.rs; el resto está en std/task.n ---- */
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
} nx_task;
static struct { nx_task* slots; nx_i64 n, c; nx_i64s spare; nx_level* top; void (*doze)(nx_i64 ms); } nx_tk;
static nx_task* nx_task_slot(nx_i64 id) {
  nx_i64 i = (id & 0xFFFFFFFF) - 1; nx_task* t;
  if (i < 0 || i >= nx_tk.n) return 0;
  t = nx_tk.slots + i; return t->state && (nx_i64)t->age == id >> 32 ? t : 0;
}
static void nx_task_open(void) { nx_level* v = (nx_level*)nx_zalloc(sizeof *v); v->outer = nx_tk.top; nx_tk.top = v; }
static void nx_task_close(void) { nx_level* v = nx_tk.top; nx_tk.top = v->outer; nx_free(v->line); nx_free(v->alarms); nx_free(v->watched); nx_free(v); }
/* Aquí se reserva todo lo que hará falta: cada tarea viva está en la cola una vez como mucho, así que
 * despertarla o soltarla nunca reserva. */
static nx_i64 nx_task_new(void) {
  nx_i64 i; nx_task* t; uint32_t age; nx_level* v = nx_tk.top;
  if (v->waiting + ++v->alive > v->room) {
    nx_i64 c = (v->waiting + v->alive) * 2 < 64 ? 64 : (v->waiting + v->alive) * 2; nx_i64* l = (nx_i64*)nx_alloc(nx_bytes(c, sizeof *l));
    for (i = 0; i < v->waiting; i++) l[i] = v->line[(v->first + i) % v->room];
    nx_free(v->line); v->line = l; v->first = 0; v->room = c;
  }
  if (nx_tk.spare.n) i = nx_tk.spare.p[--nx_tk.spare.n];
  else {
    if (nx_tk.n == nx_tk.c) nx_tk.slots = (nx_task*)nx_array_grow(nx_tk.slots, &nx_tk.c, sizeof *nx_tk.slots);
    i = nx_tk.n++; memset(nx_tk.slots + i, 0, sizeof *nx_tk.slots);
    if (nx_tk.spare.c < nx_tk.n) { nx_tk.spare.p = (nx_i64*)nx_realloc(nx_tk.spare.p, nx_bytes(nx_tk.c, sizeof(nx_i64))); nx_tk.spare.c = nx_tk.c; }
  }
  t = nx_tk.slots + i; age = (t->age + 1) & 0x7FFFFFFF; memset(t, 0, sizeof *t); t->age = age; t->state = 1; t->level = nx_tk.top;
  return (nx_i64)age << 32 | (i + 1);
}
static void nx_task_free(nx_i64 id) { nx_task* t = nx_task_slot(id); if (t) { t->state = 0; t->level->alive--; nx_i64s_push(&nx_tk.spare, (id & 0xFFFFFFFF) - 1); } }
static nx_i64 nx_task_state(nx_i64 id) { nx_task* t = nx_task_slot(id); return t ? t->state : 0; }
static nx_i64 nx_task_current(void) { return nx_tk.top ? nx_tk.top->current : 0; }
static nx_i64 nx_task_enter(nx_i64 id) { nx_i64 b = nx_tk.top->current; nx_tk.top->current = id; return b; }
static void nx_task_wake(nx_i64 id) {
  nx_task* t = nx_task_slot(id); nx_level* v; if (!t || t->state != 1 || t->ready) return;
  v = t->level;
  t->ready = 1; v->line[(v->first + v->waiting++) % v->room] = id;
}
static void nx_task_stop(nx_i64 id) { nx_task* t = nx_task_slot(id); if (t) t->stop = 1; nx_task_wake(id); }
static nx_bool nx_task_stopped(nx_i64 id) { nx_task* t = nx_task_slot(id); return t && t->stop; }
static nx_bool nx_task_stopping(void) { return nx_task_stopped(nx_task_current()); }
static void nx_task_end(nx_i64 id, nx_i64 state) {
  nx_task* t = nx_task_slot(id); nx_i64 w; if (!t) return;
  t->state = (uint8_t)state; w = t->watcher; t->watcher = 0; nx_task_wake(w);
}
static void nx_task_watch(nx_i64 id) { nx_task* t = nx_task_slot(id); if (t) t->watcher = nx_task_current(); }
static nx_i64 nx_task_clock(void) {
#ifdef _WIN32
  return (nx_i64)GetTickCount64();
#else
  struct timespec t; clock_gettime(CLOCK_MONOTONIC, &t); return (nx_i64)t.tv_sec * 1000 + t.tv_nsec / 1000000;
#endif
}
static void nx_task_alarm(nx_i64 at) {
  nx_i64 i, up; nx_alarm a; nx_level* v = nx_tk.top; nx_task* t = nx_task_slot(v->current);
  if (!t || t->alarm == at) return; /* ya está puesto */
  t->alarm = at;
  if (v->an == v->ac) v->alarms = (nx_alarm*)nx_array_grow(v->alarms, &v->ac, sizeof *v->alarms);
  a.at = at; a.id = v->current;
  for (i = v->an++; i > 0 && v->alarms[up = (i - 1) / 2].at > at; i = up) v->alarms[i] = v->alarms[up];
  v->alarms[i] = a;
}
static void nx_task_ring(void) {
  nx_i64 now; nx_level* v = nx_tk.top; if (!v->an) return;
  now = nx_task_clock();
  while (v->an && v->alarms[0].at <= now) {
    nx_i64 id = v->alarms[0].id, i = 0, k; nx_alarm last = v->alarms[--v->an]; nx_task* t = nx_task_slot(id);
    if (t && t->alarm == v->alarms[0].at) t->alarm = 0;
    while ((k = i * 2 + 1) < v->an) {
      if (k + 1 < v->an && v->alarms[k + 1].at < v->alarms[k].at) k++;
      if (v->alarms[k].at >= last.at) break;
      v->alarms[i] = v->alarms[k]; i = k;
    }
    v->alarms[i] = last; nx_task_wake(id);
  }
}
#ifdef NX_USE_net_watch
static void nx_task_look(nx_i64 fd, uint8_t how, nx_i64 due) {
  nx_level* v = nx_tk.top; nx_task* t = nx_task_slot(v->current); if (!t) return;
  t->fd = fd; t->looking = how; t->due = due;
  if (t->listed) return;
  if (v->wn == v->wc) v->watched = (nx_i64*)nx_array_grow(v->watched, &v->wc, sizeof *v->watched);
  t->listed = 1; v->watched[v->wn++] = v->current;
}
#endif
static void nx_task_nap(nx_i64 ms) {
#ifdef _WIN32
  Sleep(ms > 1000000 ? 1000000 : (DWORD)ms);
#else
  struct timespec t; t.tv_sec = (time_t)(ms / 1000); t.tv_nsec = (long)(ms % 1000) * 1000000; nanosleep(&t, 0);
#endif
}
static nx_i64 nx_task_next(void) {
  nx_level* v = nx_tk.top;
  /* Aunque siempre haya alguna lista, los despertadores suenan y la red se mira. */
  if (++v->turns % 32 == 0) { nx_task_ring(); if (v->wn) nx_tk.doze(0); }
  for (;;) {
    nx_i64 w = -1;
    while (v->waiting) {
      nx_i64 id = v->line[v->first]; nx_task* t = nx_task_slot(id);
      v->first = (v->first + 1) % v->room; v->waiting--;
      if (t && t->state == 1) { t->ready = t->looking = 0; return id; }
    }
    if (!v->an && !v->wn) return 0;
    if (v->an && (w = v->alarms[0].at - nx_task_clock()) < 0) w = 0;
    if (w) nx_out_flush(); /* lo escrito se ve antes de esperar */
    if (v->wn) nx_tk.doze(w); else if (w) nx_task_nap(w);
    nx_task_ring();
  }
}
static void nx_task_keep(nx_i64 id, nx_future* f) { nx_task* t = nx_task_slot(id); if (t) t->work = f; else if (f) f->drop(f); }
static nx_future* nx_task_fetch(nx_i64 id) { nx_task* t = nx_task_slot(id); nx_future* f = 0; if (t) { f = t->work; t->work = 0; } return f; }
#endif
