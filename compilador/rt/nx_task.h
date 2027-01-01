/* ---- Tareas: las funciones de la biblioteca. Lo que hacen está en rt/tasks.n ---- */
#ifdef NX_USE_task_new
static inline nx_task* nx_task_slot(nx_i64 id) { return (nx_task*)NX_AT(nx_tasks_slot(id), 0); }
static inline void nx_task_open(void) { nx_tasks_open(); }
static inline void nx_task_close(void) { nx_tasks_close(); }
static inline nx_i64 nx_task_new(void) { return nx_tasks_new(); }
static inline void nx_task_free(nx_i64 id) { nx_tasks_free(id); }
static inline nx_i64 nx_task_state(nx_i64 id) { return nx_tasks_state(id); }
static inline nx_i64 nx_task_current(void) { return nx_tasks_current(); }
static inline nx_i64 nx_task_enter(nx_i64 id) { return nx_tasks_enter(id); }
static inline void nx_task_wake(nx_i64 id) { nx_tasks_wake(id); }
static inline void nx_task_stop(nx_i64 id) { nx_tasks_stop(id); }
static inline nx_bool nx_task_stopped(nx_i64 id) { return nx_tasks_stopped(id); }
static inline nx_bool nx_task_stopping(void) { return nx_tasks_stopped(nx_tasks_current()); }
static inline void nx_task_end(nx_i64 id, nx_i64 state) { nx_tasks_end(id, state); }
static inline void nx_task_watch(nx_i64 id) { nx_tasks_watch(id); }
static inline void nx_task_alarm(nx_i64 at) { nx_tasks_alarm(at); }
static inline nx_i64 nx_task_next(void) { return nx_tasks_next(); }
static void nx_task_keep(nx_i64 id, nx_future* f) { nx_task* t = nx_task_slot(id); if (t) t->work = f; else if (f) f->drop(f); }
static nx_future* nx_task_fetch(nx_i64 id) { nx_task* t = nx_task_slot(id); nx_future* f = 0; if (t) { f = t->work; t->work = 0; } return f; }

static inline nx_bool nx_task_short(void) { return nx_tasks_short(); }
static inline void nx_task_hire(nx_i64 id) { nx_tasks_hire(id); }
static inline void nx_task_send(nx_i64 id) { nx_tasks_send(id); }
static inline nx_i64 nx_task_settle(nx_i64 id) { return nx_tasks_settle(id); }

/* ---- Un hilo más ---- */
#ifdef NX_THREADS
#ifdef NX_PYTHON
static void nx_far_say(const char* text, size_t n) { nx_tasks_say(NX_ADDR(text), (nx_i64)n); }
#endif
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
  free(nx_obuf); nx_obuf = 0;
  nx_free(nx_tk.slots); nx_free(nx_tk.spare.p); nx_free(nx_tk.quits.p); nx_str_drop(&nx_last.detail);
  if (nx_tk.leave) nx_tk.leave();
  nx_heap_leave();
}
#ifdef _WIN32
static DWORD WINAPI nx_far_begin(LPVOID x) { nx_far_work((nx_i64)(intptr_t)x); return 0; }
#else
static void* nx_far_begin(void* x) { nx_far_work((nx_i64)(intptr_t)x); return 0; }
#endif
/* Falso: el sistema no da más. */
static nx_bool nx_far_start(nx_i64 home) {
#ifdef _WIN32
  nx_hands[home] = CreateThread(NULL, NX_STACK_BYTES, nx_far_begin, (LPVOID)(intptr_t)home, STACK_SIZE_PARAM_IS_A_RESERVATION, NULL); return nx_hands[home] != NULL;
#else
  pthread_attr_t a;
  return !pthread_attr_init(&a) && !pthread_attr_setstacksize(&a, NX_STACK_BYTES) && !pthread_create(nx_hands + home, &a, nx_far_begin, (void*)(intptr_t)home);
#endif
}
#endif
#endif
