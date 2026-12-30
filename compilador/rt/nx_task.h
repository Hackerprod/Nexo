/* ---- Tareas: el reparto, solo con números. El resto está en std/task.n ---- */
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
static void nx_task_push(nx_i64s* a, nx_i64 v) { if (a->n == a->c) NX_GROW(a->p, a->n, a->c, nx_i64); a->p[a->n++] = v; }
static NX_LOCAL nx_deal nx_tk; /* `quits`: paradas por otro hilo sin haber acabado; solo falta soltar lo que tienen. `split`: reparte entre hilos, o es uno de ellos */
/* Un número de tarea: su edad, de quién es (0, el hilo del programa) y su sitio. */
#define NX_HOME_OF(id) ((id) >> 24 & 0xFF)
#define NX_PLACE_OF(id) (((id) & 0xFFFFFF) - 1)
#ifdef NX_THREADS
static void nx_far_post(nx_i64 home, int what, nx_i64 id, struct nx_far* away, nx_future* work, nx_i64 state);
static void nx_far_finish(nx_task* t);
static void nx_far_read(void);
static nx_bool nx_far_wait(nx_i64 ms);
static nx_i64 nx_far_quit(void);
static void nx_far_retire(void);
#endif
static nx_task* nx_task_slot(nx_i64 id) {
  nx_i64 i = NX_PLACE_OF(id); nx_task* t;
  if (i < 0 || i >= nx_tk.n || NX_HOME_OF(id) != nx_tk.home) return 0;
  t = nx_tk.slots + i; return t->state && (nx_i64)t->age == id >> 32 ? t : 0;
}
static void nx_task_open(void) { nx_level* v = (nx_level*)nx_zalloc(sizeof *v); v->outer = nx_tk.top; if (!v->outer) nx_tk.base = v; nx_tk.top = v; }
static void nx_task_close(void) {
  nx_level* v = nx_tk.top;
#ifdef NX_THREADS
  if (!v->outer && !nx_tk.home && nx_tk.split) nx_far_retire();
#endif
  nx_tk.top = v->outer; nx_free(v->line); nx_free(v->alarms); nx_free(v->watched); nx_free(v);
}
/* Aquí se reserva todo lo que hará falta: cada tarea viva está en la cola una vez como mucho, así que
 * despertarla o soltarla nunca reserva. */
static nx_i64 nx_task_new_in(nx_level* v) {
  nx_i64 i; nx_task* t; uint32_t age;
  if (v->waiting + ++v->alive > v->room) {
    nx_i64 c = (v->waiting + v->alive) * 2 < 64 ? 64 : (v->waiting + v->alive) * 2; nx_i64* l = (nx_i64*)nx_alloc(nx_bytes(c, sizeof *l));
    for (i = 0; i < v->waiting; i++) l[i] = v->line[(v->first + i) % v->room];
    nx_free(v->line); v->line = l; v->first = 0; v->room = c;
  }
  if (nx_tk.spare.n) i = nx_tk.spare.p[--nx_tk.spare.n];
  else {
    if (nx_tk.n == 0xFFFFFE) nx_panic("demasiadas tareas a la vez");
    if (nx_tk.n == nx_tk.c) NX_GROW(nx_tk.slots, nx_tk.n, nx_tk.c, nx_task);
    i = nx_tk.n++; memset(nx_tk.slots + i, 0, sizeof *nx_tk.slots);
    if (nx_tk.spare.c < nx_tk.n) { nx_tk.spare.p = (nx_i64*)nx_realloc(nx_tk.spare.p, nx_bytes(nx_tk.c, sizeof(nx_i64))); nx_tk.spare.c = nx_tk.c; }
  }
  t = nx_tk.slots + i; age = (t->age + 1) & 0x7FFFFFFF; memset(t, 0, sizeof *t); t->age = age; t->state = 1; t->level = v;
  return (nx_i64)age << 32 | nx_tk.home << 24 | (i + 1);
}
static nx_i64 nx_task_new(void) { return nx_task_new_in(nx_tk.top); }
static void nx_task_free(nx_i64 id) {
  nx_task* t = nx_task_slot(id); if (!t) return;
#ifdef NX_THREADS
  if (t->sent) { t->sent = 0; if (NX_ADD((nx_i64*)t->away, -1) == 0) nx_free(t->away); t->away = 0; }
#endif
  t->state = 0; t->level->alive--; nx_task_push(&nx_tk.spare, NX_PLACE_OF(id));
}
static nx_i64 nx_task_state(nx_i64 id) { nx_task* t = nx_task_slot(id); return t ? t->state : 0; }
static nx_i64 nx_task_current(void) { return nx_tk.top ? nx_tk.top->current : 0; }
static nx_i64 nx_task_enter(nx_i64 id) { nx_i64 b = nx_tk.top->current; nx_tk.top->current = id; return b; }
static void nx_task_wake(nx_i64 id) {
  nx_task* t; nx_level* v;
#ifdef NX_THREADS
  if (id && NX_HOME_OF(id) != nx_tk.home) { nx_far_post(NX_HOME_OF(id), 0, id, 0, 0, 0); return; }
#endif
  t = nx_task_slot(id); if (!t || t->state != 1 || t->ready || t->sent) return;
  v = t->level;
  t->ready = 1; v->line[(v->first + v->waiting++) % v->room] = id;
}
static void nx_task_stop(nx_i64 id) {
  nx_task* t = nx_task_slot(id); if (!t) return;
#ifdef NX_THREADS
  if (t->sent && t->state == 1 && !t->stop) nx_far_post(-1, 2, 0, t->away, 0, 0);
#endif
  t->stop = 1; nx_task_wake(id);
}
static nx_bool nx_task_stopped(nx_i64 id) { nx_task* t = nx_task_slot(id); return t && t->stop; }
static nx_bool nx_task_stopping(void) { return nx_task_stopped(nx_task_current()); }
static void nx_task_end(nx_i64 id, nx_i64 state) {
  nx_task* t = nx_task_slot(id); nx_i64 w; if (!t) return;
  t->state = (uint8_t)state; w = t->watcher; t->watcher = 0; nx_task_wake(w);
#ifdef NX_THREADS
  if (t->away && !t->sent) { nx_far_finish(t); nx_task_free(id); }
#endif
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
  if (v->an == v->ac) NX_GROW(v->alarms, v->an, v->ac, nx_alarm);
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
  if (v->wn == v->wc) NX_GROW(v->watched, v->wn, v->wc, nx_i64);
  t->listed = 1; v->watched[v->wn++] = v->current;
}
#endif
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
static nx_i64 nx_task_next(void) {
  nx_level* v = nx_tk.top;
  /* Aunque siempre haya alguna lista, los despertadores suenan y la red se mira. */
  if (++v->turns % 32 == 0) { nx_task_ring(); if (v->wn) nx_tk.doze(0); }
  for (;;) {
    nx_i64 w = -1;
#ifdef NX_THREADS
    if (nx_tk.split && NX_CUT_SHORT) return 0;
    nx_far_read();
    { nx_i64 id = nx_far_quit(); if (id) return id; }
#endif
    while (v->waiting) {
      nx_i64 id = v->line[v->first]; nx_task* t = nx_task_slot(id);
      v->first = (v->first + 1) % v->room; v->waiting--;
      if (t && t->state == 1) { t->ready = t->looking = 0; return id; }
    }
#ifndef NX_THREADS
    if (!v->an && !v->wn) return 0;
#endif
    if (v->an && (w = v->alarms[0].at - nx_task_clock()) < 0) w = 0;
    if (w) nx_out_flush(); /* lo escrito se ve antes de esperar */
    if (v->wn) nx_tk.doze(w); /* dice ella cuándo espera */
#ifdef NX_THREADS
    else if (!nx_far_wait(w)) return 0;
#else
    else if (w) nx_task_nap(w);
#endif
    nx_task_ring();
  }
}
static void nx_task_keep(nx_i64 id, nx_future* f) { nx_task* t = nx_task_slot(id); if (t) t->work = f; else if (f) f->drop(f); }
static nx_future* nx_task_fetch(nx_i64 id) { nx_task* t = nx_task_slot(id); nx_future* f = 0; if (t) { f = t->work; t->work = 0; } return f; }

/* ---- Varios hilos ----
 * Cada hilo tiene su reparto entero, el de arriba. Una tarea que se manda a otro se queda allí hasta el final, y aquí queda un
 * resguardo: un sitio sin trabajo que recibe el resultado. Entre hilos solo hay recados. */
#ifdef NX_THREADS
typedef struct nx_far { nx_i64 refs, from, receipt, to, id; } nx_far; /* `id`: el de la tarea en quien la hace */
enum { NX_WAKE, NX_DO, NX_STOP, NX_DONE, NX_LEAVE_NOW, NX_SAY };
typedef struct nx_post { struct nx_post* next; int what; nx_i64 id, state; nx_far* away; nx_future* work; nx_note_s last; char* text; size_t size; } nx_post;
#define NX_HOMES 65
#ifdef _WIN32
typedef HANDLE nx_hand;
#else
typedef pthread_t nx_hand;
#endif
static struct nx_home {
  nx_post *first, *last; nx_bell bell; nx_bool idle, polling, leave, gone;
  nx_i64 load; nx_future* boss; nx_hand hand; void (*shake)(struct nx_home*); nx_i64 fd;
} nx_homes[NX_HOMES];
static nx_i64 nx_home_n, nx_home_idle, nx_home_most;
static nx_bool nx_stuck; /* todos esperan y nadie puede seguir */

static void nx_far_leave(nx_far* f) { if (NX_ADD(&f->refs, -1) == 0) nx_free(f); }
static void nx_far_put(nx_i64 home, nx_post* p) {
  struct nx_home* h = nx_homes + home;
  nx_gate_close();
  if (h->last) h->last->next = p; else h->first = p;
  h->last = p;
  if (h->idle) { h->idle = 0; nx_home_idle--; }
  if (h->polling) h->shake(h); else nx_bell_ring(&h->bell);
  nx_gate_open();
}
static void nx_far_post(nx_i64 home, int what, nx_i64 id, nx_far* away, nx_future* work, nx_i64 state) {
  nx_post* p = (nx_post*)nx_zalloc(sizeof *p);
  p->what = what; p->id = id; p->away = away; p->work = work; p->state = state;
  if (what == NX_DONE) { p->last = nx_last; memset(&nx_last, 0, sizeof nx_last); }
  if (away) NX_ADD(&away->refs, 1);
  nx_far_put(home < 0 ? away->to : home, p);
}
#ifdef NX_PYTHON
static void nx_far_say(const char* text, size_t n) {
  nx_post* p = (nx_post*)nx_zalloc(sizeof *p); p->what = NX_SAY; p->size = n;
  if (n) { p->text = (char*)nx_alloc(n); memcpy(p->text, text, n); }
  nx_far_put(0, p);
}
#endif
/* Lo que han mandado a este hilo. */
static void nx_far_read(void) {
  struct nx_home* me = nx_homes + nx_tk.home; nx_post* p; nx_task* t;
  if (!nx_tk.split) return;
  /* De uno en uno: atender este puede hacer falta esperar al siguiente. */
  for (;;) {
    nx_far* f;
    nx_gate_close(); p = me->first; if (p && !(me->first = p->next)) me->last = 0; nx_gate_open();
    if (!p) return;
    f = p->away;
    switch (p->what) {
    case NX_WAKE: nx_task_wake(p->id); break;
    case NX_DO:
      f->id = nx_task_new_in(nx_tk.base); t = nx_task_slot(f->id);
      t->away = f; t->work = p->work; NX_ADD(&f->refs, 1); nx_task_wake(f->id); break;
    case NX_STOP: /* quieta, se suelta en cuanto se pueda; si está en marcha, lo verá al esperar */
      if ((t = nx_task_slot(f->id)) != 0 && t->state == 1) { t->stop = 1; nx_task_push(&nx_tk.quits, f->id); }
      break;
    case NX_DONE:
      if ((t = nx_task_slot(f->receipt)) != 0) t->work = p->work; else if (p->work) p->work->drop(p->work);
      if (p->last.code) { nx_str_drop(&nx_last.detail); nx_last = p->last; }
      nx_task_end(f->receipt, p->state); break;
#ifdef NX_PYTHON
    case NX_SAY:
      if (!p->text) nx_quit();
      nx_out_flush(); nx_out(p->text, p->size); nx_free(p->text); break;
#endif
    default: me->leave = 1;
    }
    if (f) nx_far_leave(f);
    nx_free(p);
  }
}
/* Una que otro hilo ha pedido parar, y que está quieta. */
static nx_i64 nx_far_quit(void) {
  while (nx_tk.quits.n) { nx_i64 id = nx_tk.quits.p[--nx_tk.quits.n]; nx_task* t = nx_task_slot(id); if (t && t->state == 1 && t->work) return id; }
  return 0;
}
/* Quien la hizo devuelve el trabajo, con el resultado dentro. */
static void nx_far_finish(nx_task* t) {
  nx_far* f = t->away; nx_future* w = t->work;
  nx_i64 state = t->state;
  t->work = 0; t->away = 0; NX_ADD(&nx_homes[nx_tk.home].load, -1);
  nx_out_flush();
  nx_far_post(f->from, NX_DONE, 0, f, w, state); nx_far_leave(f);
}
/* Espera un recado, `ms` como mucho; -1 es sin máximo. Falso: no hay más que hacer aquí. */
static nx_bool nx_far_wait(nx_i64 ms) {
  struct nx_home* me = nx_homes + nx_tk.home; nx_bool go = 1;
  if (!nx_tk.split) { if (ms < 0) return 0; nx_task_nap(ms); return 1; }
  if (me->leave) return 0;
  nx_hot_rest();
  nx_gate_close();
  if (NX_CUT_SHORT) go = 0; else if (ms >= 0) {
    if (ms > 60000) ms = 60000;
    if (!me->first && ms > 0) {
#ifdef _WIN32
      SleepConditionVariableCS(&me->bell, &nx_gate, (DWORD)ms);
#else
      struct timespec t; clock_gettime(CLOCK_REALTIME, &t);
      t.tv_sec += (time_t)(ms / 1000); t.tv_nsec += (long)(ms % 1000) * 1000000; if (t.tv_nsec >= 1000000000) { t.tv_sec++; t.tv_nsec -= 1000000000; }
      pthread_cond_timedwait(&me->bell, &nx_gate, &t);
#endif
    }
  } else while (!me->first) {
    if (nx_stuck && !nx_tk.home || NX_CUT_SHORT) { go = 0; break; }
    if (!me->idle) {
      me->idle = 1;
      if (++nx_home_idle == nx_home_n) { nx_stuck = 1; nx_bell_ring(&nx_homes[0].bell); continue; }
    }
#ifdef _WIN32
    SleepConditionVariableCS(&me->bell, &nx_gate, INFINITE);
#else
    pthread_cond_wait(&me->bell, &nx_gate);
#endif
  }
  if (me->idle) { me->idle = 0; nx_home_idle--; }
  nx_gate_open();
  nx_hot_back();
  return go;
}
static void nx_far_work(nx_i64 home) {
  nx_future* b = nx_homes[home].boss;
  nx_stack_limit = nx_sp() - NX_STACK_BYTES + NX_STACK_MARGIN;
#ifdef NX_PYTHON
  nx_stack_from = nx_sp() - NX_STACK_BYTES; nx_stack_to = nx_sp() + 65536; nx_py_say_for = nx_far_say;
#endif
  nx_tk.home = home; nx_tk.split = 1; nx_task_open();
  nx_hot_sit(&nx_tk); nx_hot_came(-1); nx_hot_back();
  b->run(b); b->drop(b);
  nx_task_close(); nx_out_flush(); nx_hot_leave(); NX_SHOW(nx_homes[home].gone, 1);
  nx_free(nx_tk.slots); nx_free(nx_tk.spare.p); nx_free(nx_tk.quits.p); nx_str_drop(&nx_last.detail);
  if (nx_tk.leave) nx_tk.leave();
  nx_heap_leave();
}
#ifdef _WIN32
static DWORD WINAPI nx_far_start(LPVOID x) { nx_far_work((nx_i64)(intptr_t)x); return 0; }
#else
static void* nx_far_start(void* x) { nx_far_work((nx_i64)(intptr_t)x); return 0; }
#endif
/* ¿Conviene otro hilo? Sí, si todos los que hay tienen trabajo y quedan procesadores. */
static nx_bool nx_task_short(void) {
  nx_i64 i; nx_bool yes = 1;
  nx_gate_close();
  if (!nx_home_most) {
#ifdef _WIN32
    SYSTEM_INFO s; GetSystemInfo(&s); nx_home_most = (nx_i64)s.dwNumberOfProcessors;
#else
    nx_home_most = (nx_i64)sysconf(_SC_NPROCESSORS_ONLN);
#endif
    if (nx_home_most < 2) nx_home_most = 2; /* con uno solo también se mezclan, y así se prueba lo mismo */
    if (nx_home_most > NX_HOMES - 1) nx_home_most = NX_HOMES - 1;
  }
  if (!nx_home_n) { nx_bell_make(&nx_homes[0].bell); NX_ADD(&nx_home_n, 1); nx_tk.split = 1; }
  /* En un módulo de Python puede estar repartiendo otra llamada, de otro hilo suyo: esta se hace entera en el que la pide. */
  if (nx_home_n > nx_home_most || !nx_tk.split) yes = 0;
  for (i = 1; yes && i < nx_home_n; i++) if (NX_READ(&nx_homes[i].load) == 0) yes = 0;
  nx_gate_open();
  return yes;
}
static void nx_task_hire(nx_i64 id) {
  nx_task* t = nx_task_slot(id); nx_future* b = t->work; struct nx_home* h; nx_i64 n; nx_bool bad;
  t->work = 0; nx_task_free(id);
  nx_gate_close();
  nx_hot_came(1);
  n = nx_home_n; h = nx_homes + n; memset(h, 0, sizeof *h); nx_bell_make(&h->bell); h->boss = b;
#ifdef _WIN32
  h->hand = CreateThread(NULL, NX_STACK_BYTES, nx_far_start, (LPVOID)(intptr_t)n, STACK_SIZE_PARAM_IS_A_RESERVATION, NULL); bad = !h->hand;
#else
  { pthread_attr_t a; bad = pthread_attr_init(&a) || pthread_attr_setstacksize(&a, NX_STACK_BYTES) || pthread_create(&h->hand, &a, nx_far_start, (void*)(intptr_t)n); }
#endif
  if (bad) { nx_home_most = n - 1; nx_hot_came(-1); } else NX_ADD(&nx_home_n, 1); /* el sistema no da más: con los que hay */
  nx_gate_open();
  if (bad) b->drop(b);
}
/* Se la lleva el que menos tiene. Sin ninguno, se hace aquí. */
static void nx_task_send(nx_i64 id) {
  nx_task* t = nx_task_slot(id); nx_i64 i, to = 0; nx_far* f; nx_future* w;
  nx_gate_close();
  for (i = 1; nx_tk.split && i < nx_home_n; i++) if (i != nx_tk.home && (!to || NX_READ(&nx_homes[i].load) < NX_READ(&nx_homes[to].load))) to = i;
  if (to) NX_ADD(&nx_homes[to].load, 1);
  nx_gate_open();
  if (!to) { nx_task_wake(id); return; }
  f = (nx_far*)nx_zalloc(sizeof *f); f->refs = 1; f->from = nx_tk.home; f->receipt = id; f->to = to;
  w = t->work; t->work = 0; t->away = f; t->sent = 1;
  nx_far_post(to, NX_DO, 0, f, w, 0);
}
/* Al salir de la región: una que hace otro hilo no se suelta hasta que él la deja. Si mientras hay que soltar otra parada, da
 * cuál y se vuelve a llamar: dos hilos se pueden estar esperando el uno al otro. 0: ya está. */
static nx_i64 nx_task_settle(nx_i64 id) {
  nx_task* t; nx_i64 other;
  nx_out_flush();
  while ((t = nx_task_slot(id)) != 0 && t->sent && t->state == 1) {
    nx_far_read();
    if ((t = nx_task_slot(id)) == 0 || t->state != 1) break;
    if ((other = nx_far_quit()) != 0) return other;
    if (!nx_far_wait(-1)) break;
  }
  return 0;
}
/* Acaba el último `task.Run` del programa: los hilos ya no tienen nada, y se van. */
static void nx_far_retire(void) {
  nx_i64 i;
  for (i = 1; i < nx_home_n; i++) nx_far_post(i, NX_LEAVE_NOW, 0, 0, 0, 0);
  for (i = 1; i < nx_home_n; i++) {
#ifdef _WIN32
    WaitForSingleObject(nx_homes[i].hand, INFINITE); CloseHandle(nx_homes[i].hand);
#else
    pthread_join(nx_homes[i].hand, 0);
#endif
    while (nx_homes[i].first) { nx_post* p = nx_homes[i].first; nx_homes[i].first = p->next; nx_free(p); } /* avisos a tareas que ya acabaron */
  }
  nx_far_read();
  nx_gate_close(); NX_ADD(&nx_home_n, -nx_home_n); nx_home_idle = 0; nx_gate_open(); nx_tk.split = 0;
  nx_free(nx_tk.slots); nx_free(nx_tk.spare.p); nx_tk.slots = 0; nx_tk.n = nx_tk.c = 0; memset(&nx_tk.spare, 0, sizeof nx_tk.spare); nx_free(nx_tk.quits.p); memset(&nx_tk.quits, 0, sizeof nx_tk.quits);
  if (nx_tk.leave) nx_tk.leave();
}
#else
static nx_bool nx_task_short(void) { return 0; }
static void nx_task_hire(nx_i64 id) { (void)id; }
static void nx_task_send(nx_i64 id) { nx_task_wake(id); }
static nx_i64 nx_task_settle(nx_i64 id) { (void)id; return 0; }
#endif
#endif
