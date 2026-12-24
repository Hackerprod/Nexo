/* Nexo: módulo de extensión para CPython. Solo va en lo que crea `nexo build --python`.

   Se declaran aquí las pocas funciones que hacen falta, todas de la ABI estable de CPython 3.11: no
   se necesita Python ni sus cabeceras para compilar, y el mismo archivo vale en 3.11 y siguientes.
   En Windows se buscan en la DLL de Python que carga el módulo; en los demás las pone el cargador. */
#include <stdarg.h>
#ifdef _WIN32
#define NX_TLS __declspec(thread)
#define NX_PY_EXPORT __declspec(dllexport)
#else
#define NX_TLS __thread
#define NX_PY_EXPORT __attribute__((visibility("default")))
#endif
#ifdef NX_CL
#define NX_CALLER() _ReturnAddress()
#else
#define NX_CALLER() __builtin_return_address(0)
#endif
_Static_assert(sizeof(void*) == 8, "hace falta un Python de 64 bits");

typedef struct nx_py_object PyObject;
typedef ptrdiff_t Py_ssize_t;
typedef struct { void* buf; PyObject* obj; Py_ssize_t len, itemsize; int readonly, ndim; char* format; Py_ssize_t *shape, *strides, *suboffsets; void* internal; } Py_buffer;
typedef struct { const char* name; void* call; int flags; const char* doc; } nx_py_method;
/* PyModuleDef, con la cabecera de los objetos de un Python con GIL. */
typedef struct {
  Py_ssize_t refs; void* type; void* init; Py_ssize_t index; PyObject* copy;
  const char *name, *doc; Py_ssize_t size; nx_py_method* methods; void *slots, *traverse, *clear, *free;
} nx_py_def;
typedef struct { int kind; void* value; } nx_py_slot;
#define NX_PY_CALL 0x82 /* METH_FASTCALL | METH_KEYWORDS */

#define NX_PY_API(X) \
  X(PyObject*, PyModuleDef_Init, (nx_py_def*)) X(int, PyModule_AddObjectRef, (PyObject*, const char*, PyObject*)) \
  X(const char*, Py_GetVersion, (void)) X(void*, PyInterpreterState_Get, (void)) X(int64_t, PyInterpreterState_GetID, (void*)) \
  X(void, Py_IncRef, (PyObject*)) X(void, Py_DecRef, (PyObject*)) \
  X(PyObject*, PyImport_ImportModule, (const char*)) X(PyObject*, PySys_GetObject, (const char*)) \
  X(PyObject*, PyObject_Type, (PyObject*)) X(PyObject*, PyObject_GetAttrString, (PyObject*, const char*)) \
  X(PyObject*, PyObject_CallMethod, (PyObject*, const char*, const char*, ...)) X(int, PyObject_RichCompareBool, (PyObject*, PyObject*, int)) \
  X(unsigned long, PyType_GetFlags, (void*)) X(int, PyType_IsSubtype, (void*, void*)) \
  X(int, PyObject_GetBuffer, (PyObject*, Py_buffer*, int)) X(int, PyBuffer_ToContiguous, (void*, const Py_buffer*, Py_ssize_t, char)) X(void, PyBuffer_Release, (Py_buffer*)) \
  X(PyObject*, PyNumber_Index, (PyObject*)) X(int, PyObject_IsTrue, (PyObject*)) X(PyObject*, PyBool_FromLong, (long)) \
  X(long long, PyLong_AsLongLongAndOverflow, (PyObject*, int*)) X(unsigned long long, PyLong_AsUnsignedLongLong, (PyObject*)) X(double, PyLong_AsDouble, (PyObject*)) \
  X(PyObject*, PyLong_FromLongLong, (long long)) X(PyObject*, PyLong_FromUnsignedLongLong, (unsigned long long)) X(PyObject*, PyLong_FromDouble, (double)) \
  X(double, PyFloat_AsDouble, (PyObject*)) X(PyObject*, PyFloat_FromDouble, (double)) \
  X(const char*, PyUnicode_AsUTF8AndSize, (PyObject*, Py_ssize_t*)) X(PyObject*, PyUnicode_DecodeUTF8, (const char*, Py_ssize_t, const char*)) \
  X(int, PyBytes_AsStringAndSize, (PyObject*, char**, Py_ssize_t*)) X(PyObject*, PyBytes_FromStringAndSize, (const char*, Py_ssize_t)) \
  X(Py_ssize_t, PySequence_Size, (PyObject*)) X(PyObject*, PySequence_GetItem, (PyObject*, Py_ssize_t)) \
  X(PyObject*, PyList_New, (Py_ssize_t)) X(int, PyList_SetItem, (PyObject*, Py_ssize_t, PyObject*)) \
  X(PyObject*, PyTuple_GetItem, (PyObject*, Py_ssize_t)) X(Py_ssize_t, PyTuple_Size, (PyObject*)) \
  X(int, PyFile_WriteObject, (PyObject*, PyObject*, int)) \
  X(PyObject*, PyErr_NewExceptionWithDoc, (const char*, const char*, PyObject*, PyObject*)) X(PyObject*, PyErr_Occurred, (void)) \
  X(void, PyErr_Clear, (void)) X(void, PyErr_SetObject, (PyObject*, PyObject*)) X(PyObject*, PyErr_Format, (PyObject*, const char*, ...))
#ifdef _WIN32
#define X(R, name, params) static R (*name) params;
#else /* débiles: así el enlazador no las pide y sí avisa de lo que falte en una librería de C */
#define X(R, name, params) extern __attribute__((weak)) R name params;
#endif
NX_PY_API(X)
#undef X

/* Lo que se usa de `builtins`. */
#define NX_PY_BUILTINS(X) X(None) X(bool) X(bytes) X(float) X(memoryview) X(Exception) X(OverflowError) X(TypeError)
#define X(name) static PyObject* nx_py_##name;
NX_PY_BUILTINS(X)
#undef X
static PyObject* nx_py_error; /* la excepción del módulo */

/* ---- Salida: va a `sys.stdout`, en su orden con lo que escribe Python ----
   Escribir ahí puede ejecutar código de Python y dar paso a otro hilo, que quizá llame a este mismo
   módulo: se guarda lo que es de esta llamada. Si falla, el error queda puesto y lo da la llamada. */
#ifdef NX_THREADS
/* Los hilos que crea Nexo no pueden tocar Python: lo que escriben, y que han fallado, lo dice por ellos el que llamó. */
static NX_LOCAL void (*nx_py_say_for)(const char* p, size_t n); /* sin texto: ha fallado */
#endif
static void nx_out(const char* p, size_t n) {
  PyObject *out, *text; nx_u64 here = nx_here; char *limit = nx_stack_limit, *from = nx_stack_from, *to = nx_stack_to;
#ifdef NX_THREADS
  if (nx_py_say_for) { if (n) nx_py_say_for(p, n); return; }
#endif
  if (!n || PyErr_Occurred() || !(out = PySys_GetObject("stdout")) || out == nx_py_None) return;
  Py_IncRef(out);
  text = PyUnicode_DecodeUTF8(p, (Py_ssize_t)n, "replace");
  if (text) { PyFile_WriteObject(text, out, 1); Py_DecRef(text); }
  Py_DecRef(out);
  nx_here = here; nx_stack_limit = limit; nx_stack_from = from; nx_stack_to = to;
}
static void nx_out_flush(void) { size_t n = nx_olen; nx_olen = 0; nx_out(nx_obuf, n); }

static void nx_py_do(PyObject* o, const char* method) { PyObject* r = o ? PyObject_CallMethod(o, method, 0) : 0; if (r) Py_DecRef(r); PyErr_Clear(); }
/* Un fallo acaba con el proceso, como en cualquier programa de Nexo. Antes se dice quién llamó. */
static NX_COLD void nx_quit(void) {
  PyObject* t;
#ifdef NX_THREADS
  if (nx_py_say_for) { /* si el que llamó sigue calculando, no se le espera más */
    nx_py_say_for(0, 0);
#ifdef _WIN32
    Sleep(2000);
#else
    { struct timespec w = {2, 0}; nanosleep(&w, 0); }
#endif
    _Exit(101);
  }
#endif
  PyErr_Clear();
  nx_py_do(PySys_GetObject("stdout"), "flush");
  fputs("lo llamó Python desde:\n", stderr); fflush(stderr);
  t = PyImport_ImportModule("traceback"); PyErr_Clear();
  nx_py_do(t, "print_stack");
  nx_py_do(PySys_GetObject("stderr"), "flush");
  fputs("Un fallo de Nexo acaba con el proceso de Python. Para avisar de un error y poder seguir, la función tiene que devolver un `Result`.\n", stderr);
  fflush(stderr); fflush(stdout); _Exit(101);
}

/* ---- Entrar y salir de Nexo ---- */
typedef struct { nx_u64 here; char *limit, *from, *to; } nx_py_call;
static NX_TLS char *nx_py_low, *nx_py_high;
/* La pila de este hilo de Python: es la que usa Nexo. */
static NX_COLD void nx_py_stack(void) {
  char *low = 0, *high = 0;
#if defined(_WIN32)
  ULONG_PTR a, b; GetCurrentThreadStackLimits(&a, &b); low = (char*)a; high = (char*)b;
#elif defined(__APPLE__)
  high = (char*)pthread_get_stackaddr_np(pthread_self()); low = high - pthread_get_stacksize_np(pthread_self());
#else
  pthread_attr_t a; void* p; size_t n;
  if (!pthread_getattr_np(pthread_self(), &a)) { if (!pthread_attr_getstack(&a, &p, &n)) { low = (char*)p; high = low + n; } pthread_attr_destroy(&a); }
#endif
  if (!high) { high = nx_sp() + 65536; low = high - (512 << 10); }
  nx_py_low = low; nx_py_high = high;
}
static void nx_py_enter(nx_py_call* c) {
  size_t margin;
  c->here = nx_here; c->limit = nx_stack_limit; c->from = nx_stack_from; c->to = nx_stack_to;
  if (!nx_py_high) nx_py_stack();
  margin = (size_t)(nx_py_high - nx_py_low) / 4;
  nx_stack_limit = nx_py_low + (margin < NX_STACK_MARGIN ? margin : NX_STACK_MARGIN);
  nx_stack_from = nx_py_low; nx_stack_to = nx_py_high;
}
/* 0 si escribir la salida dejó un error. */
static nx_bool nx_py_leave(nx_py_call* c) {
  if (nx_olen) nx_out_flush();
  nx_here = c->here; nx_stack_limit = c->limit; nx_stack_from = c->from; nx_stack_to = c->to;
  return !PyErr_Occurred();
}

/* ---- De Python a Nexo ----
   Todo se copia antes de llamar. Con un error queda puesta la excepción y devuelven 0; lo ya
   convertido lo suelta quien llama. */
typedef struct nx_py_at { const char *fn, *name; struct nx_py_at* out; Py_ssize_t index; } nx_py_at;
/* `nombre` o `nombre[3][0]`, para los mensajes. */
static const char* nx_py_place(const nx_py_at* w, char* b, size_t n) {
  size_t used;
  if (!w->out) { snprintf(b, n, "%s", w->name); return b; }
  nx_py_place(w->out, b, n); used = strlen(b); snprintf(b + used, n - used, "[%lld]", (long long)w->index); return b;
}
/* `PyErr_Format` solo admite ASCII en su formato. Da 0, para devolverlo. */
static NX_COLD int nx_py_say(PyObject* kind, const char* format, ...) {
  char b[700]; va_list a;
  va_start(a, format); vsnprintf(b, sizeof b, format, a); va_end(a);
  PyErr_Format(kind, "%s", b); return 0;
}
static NX_COLD int nx_py_wrong(PyObject* o, const nx_py_at* w, const char* want, const char* hint) {
  char b[200]; PyObject *t = PyObject_Type(o), *n = PyObject_GetAttrString(t, "__name__"); Py_ssize_t len;
  const char* has = n ? PyUnicode_AsUTF8AndSize(n, &len) : 0;
  if (has) nx_py_say(nx_py_TypeError, "%s(): `%s` espera %s y hay %s%s", w->fn, nx_py_place(w, b, sizeof b), want, has, hint);
  if (n) Py_DecRef(n);
  Py_DecRef(t); return 0;
}
static nx_bool nx_py_is(PyObject* o, PyObject* type) { PyObject* t = PyObject_Type(o); nx_bool r = PyType_IsSubtype(t, type) != 0; Py_DecRef(t); return r; }
static nx_bool nx_py_kind(PyObject* o, int bit) { PyObject* t = PyObject_Type(o); nx_bool r = PyType_GetFlags(t) >> bit & 1; Py_DecRef(t); return r; }
#define nx_py_is_int(o) nx_py_kind(o, 24)
#define nx_py_is_list(o) (nx_py_kind(o, 25) || nx_py_kind(o, 26)) /* list o tuple */
#define nx_py_is_bytes(o) nx_py_kind(o, 27)
#define nx_py_is_str(o) nx_py_kind(o, 28)

static int nx_py_bool_in(PyObject* o, nx_bool* to, nx_py_at* w) {
  if (!nx_py_is(o, nx_py_bool)) return nx_py_wrong(o, w, "bool", "");
  *to = PyObject_IsTrue(o) == 1; return 1;
}
/* Un entero, con su signo aparte. Vale lo que Python acepta como índice, salvo un bool. */
static int nx_py_int_in(PyObject* o, nx_i64 low, nx_u64 high, nx_i64* to, nx_py_at* w, const char* type) {
  int over = 0; char b[200]; long long v; unsigned long long u; PyObject* n;
  if (nx_py_is(o, nx_py_bool)) return nx_py_wrong(o, w, "int", "");
  if (nx_py_is_int(o)) { Py_IncRef(o); n = o; }
  else {
    n = PyNumber_Index(o);
    if (!n) { PyObject* t = PyErr_Occurred(); if (!t || !PyType_IsSubtype(t, nx_py_TypeError)) return 0; PyErr_Clear(); return nx_py_wrong(o, w, "int", ""); }
  }
  v = PyLong_AsLongLongAndOverflow(n, &over);
  if (!over && v == -1 && PyErr_Occurred()) { Py_DecRef(n); return 0; }
  if (!over && v >= low && (v < 0 || (nx_u64)v <= high)) { Py_DecRef(n); *to = v; return 1; }
  if (over > 0 && high > (nx_u64)INT64_MAX) {
    u = PyLong_AsUnsignedLongLong(n);
    if (!PyErr_Occurred()) { Py_DecRef(n); *to = (nx_i64)u; return 1; }
    PyErr_Clear();
  }
  Py_DecRef(n);
  return nx_py_say(nx_py_OverflowError, "%s(): `%s` no cabe en %s, que va de %lld a %llu", w->fn, nx_py_place(w, b, sizeof b), type, (long long)low, (unsigned long long)high);
}
/* Un decimal, o un entero que un decimal guarde exacto. NaN, infinito y -0 pasan como son. */
static int nx_py_f64_in(PyObject* o, double* to, nx_py_at* w) {
  char b[200];
  if (nx_py_is(o, nx_py_float)) { *to = PyFloat_AsDouble(o); return !(*to == -1 && PyErr_Occurred()); }
  if (nx_py_is_int(o) && !nx_py_is(o, nx_py_bool)) {
    PyObject* back; int same = 0;
    *to = PyLong_AsDouble(o);
    if (*to == -1 && PyErr_Occurred()) PyErr_Clear();
    else if ((back = PyLong_FromDouble(*to))) { same = PyObject_RichCompareBool(back, o, 2); Py_DecRef(back); }
    if (same > 0) return 1;
    if (!PyErr_Occurred()) nx_py_say(nx_py_OverflowError, "%s(): `%s` es un entero que F64 no puede guardar exacto; si te vale el más próximo, pásalo como float", w->fn, nx_py_place(w, b, sizeof b));
    return 0;
  }
  return nx_py_wrong(o, w, "float", "");
}
/* Al F32 más próximo, como `F32(x)` en Nexo; pero lo que se sale del rango es un error. */
static int nx_py_f32_in(PyObject* o, float* to, nx_py_at* w) {
  double d; char b[200];
  if (!nx_py_f64_in(o, &d, w)) return 0;
  *to = (float)d;
  if (*to != d && !isnan(d) && nx_py_is_int(o)) return nx_py_say(nx_py_OverflowError, "%s(): `%s` es un entero que F32 no puede guardar exacto; si te vale el más próximo, pásalo como float", w->fn, nx_py_place(w, b, sizeof b));
  if (isinf(*to) && !isinf(d)) return nx_py_say(nx_py_OverflowError, "%s(): `%s` no cabe en F32", w->fn, nx_py_place(w, b, sizeof b));
  return 1;
}
static int nx_py_text_in(PyObject* o, nx_str* to, nx_py_at* w) {
  Py_ssize_t n; const char* p;
  if (!nx_py_is_str(o)) return nx_py_wrong(o, w, "str", nx_py_is_bytes(o) ? "; conviértelo con .decode()" : "");
  p = PyUnicode_AsUTF8AndSize(o, &n); /* un sustituto suelto no es UTF-8: UnicodeEncodeError */
  if (!p) return 0;
  *to = nx_str_new(p, n); return 1;
}
/* Solo bytes que nadie puede cambiar mientras se copian: `bytes` y las vistas sobre un `bytes`. Que
   una vista sea de solo lectura no basta: detrás puede haber un `bytearray`. */
typedef struct { uint8_t* p; nx_i64 n, c; } nx_py_u8s;
static int nx_py_bytes_in(PyObject* o, void* to, nx_py_at* w) {
  nx_py_u8s* r = (nx_py_u8s*)to; char* from; Py_ssize_t n; PyObject *base, *type; nx_bool ok; Py_buffer v;
  if (nx_py_is_bytes(o)) {
    if (PyBytes_AsStringAndSize(o, &from, &n)) return 0;
    if (n) { r->p = (uint8_t*)nx_alloc((size_t)n); memcpy(r->p, from, (size_t)n); r->n = r->c = n; }
    return 1;
  }
  if (!nx_py_is(o, nx_py_memoryview)) return nx_py_wrong(o, w, "bytes", "; pásale una copia, con bytes(x) o x.tobytes()");
  if (!(base = PyObject_GetAttrString(o, "obj"))) return 0;
  type = PyObject_Type(base); ok = type == nx_py_bytes; Py_DecRef(type); Py_DecRef(base);
  if (!ok) return nx_py_wrong(o, w, "bytes", " de datos que pueden cambiar; pásale una copia, con bytes(x)");
  if (PyObject_GetBuffer(o, &v, 0x11C /* PyBUF_FULL_RO */)) return 0;
  if (v.itemsize != 1) { PyBuffer_Release(&v); return nx_py_wrong(o, w, "bytes", " de elementos de varios bytes; usa x.cast(\"B\")"); }
  if (v.len) {
    r->p = (uint8_t*)nx_alloc((size_t)v.len); r->c = v.len;
    if (PyBuffer_ToContiguous(r->p, &v, v.len, 'C')) { PyBuffer_Release(&v); return 0; }
    r->n = v.len;
  }
  PyBuffer_Release(&v); return 1;
}

/* Reparte los argumentos por su sitio, en `v`. Un 1 en `optional`: tiene valor por defecto. */
static int nx_py_args(const char* fn, const char* const* keys, const char* optional, Py_ssize_t count, PyObject* const* a, Py_ssize_t n, PyObject* names, PyObject** v) {
  Py_ssize_t i, k, more = names ? PyTuple_Size(names) : 0;
  if (n > count) return nx_py_say(nx_py_TypeError, "%s() lleva %lld argumentos y hay %lld", fn, (long long)count, (long long)n);
  for (i = 0; i < n; i++) v[i] = a[i];
  for (i = 0; i < more; i++) {
    PyObject* name = PyTuple_GetItem(names, i); Py_ssize_t len; const char* s = PyUnicode_AsUTF8AndSize(name, &len);
    if (!s) return 0;
    for (k = 0; k < count && strcmp(keys[k], s); k++) {}
    if (k == count) return nx_py_say(nx_py_TypeError, "%s() no lleva ningún `%s`", fn, s);
    if (v[k]) return nx_py_say(nx_py_TypeError, "%s(): `%s` se da dos veces", fn, keys[k]);
    v[k] = a[n + i];
  }
  for (k = 0; k < count; k++) if (!v[k] && optional[k] != '1') return nx_py_say(nx_py_TypeError, "a %s() le falta `%s`", fn, keys[k]);
  return 1;
}

/* ---- De Nexo a Python ---- */
#define nx_py_text_out(s) PyUnicode_DecodeUTF8(nx_str_p(s), (Py_ssize_t)nx_str_n(s), 0)
static PyObject* nx_py_none(void) { Py_IncRef(nx_py_None); return nx_py_None; }
/* `Err`: la excepción del módulo, con el texto que daría `Main`. */
static PyObject* nx_py_raise(nx_sb* b) {
  nx_str s = nx_sb_done(b); PyObject* text = PyUnicode_DecodeUTF8(nx_str_p(&s), (Py_ssize_t)nx_str_n(&s), "replace");
  nx_str_drop(&s);
  if (text) { PyErr_SetObject(nx_py_error, text); Py_DecRef(text); }
  return 0;
}

/* ---- Carga ---- */
static PyObject* nx_py_refuse(const char* why) {
  PyObject* m = PyImport_ImportModule("builtins"); PyObject* e = m ? PyObject_GetAttrString(m, "ImportError") : 0;
  if (e) nx_py_say(e, "%s: %s", NX_PY_NAME, why);
  return 0;
}
/* Se ejecuta en cada intérprete que importa el módulo. */
static int nx_py_exec(PyObject* m) {
  PyObject* builtins;
  if (PyInterpreterState_GetID(PyInterpreterState_Get())) { nx_py_refuse("un módulo de Nexo solo funciona en el intérprete principal, no en un subintérprete"); return -1; }
#ifdef NX_THREADS
  { static nx_bool made; if (!made) { made = 1; nx_mutex_make(&nx_gate); } }
#endif
  if (!nx_py_error) { /* la segunda vez, tras quitarlo de `sys.modules`, sigue siendo la misma */
    if (!(builtins = PyImport_ImportModule("builtins"))) return -1;
#define X(name) if (!(nx_py_##name = PyObject_GetAttrString(builtins, #name))) return -1;
    NX_PY_BUILTINS(X)
#undef X
    Py_DecRef(builtins);
    nx_py_error = PyErr_NewExceptionWithDoc(NX_PY_NAME ".NexoError", "Una función de Nexo devolvió `Err`.", nx_py_Exception, 0);
    if (!nx_py_error) return -1;
  }
#ifdef _WIN32
  nx_tty = _isatty(_fileno(stdout)) != 0;
#else
  nx_tty = isatty(1) != 0;
#endif
  return PyModule_AddObjectRef(m, "NexoError", nx_py_error);
}
static PyObject* nx_py_load(nx_py_def* def, void* caller) {
  static nx_py_slot slots[] = {{2, (void*)nx_py_exec}, {3, 0 /* subintérpretes: no */}, {0, 0}};
  const char* version; char* dot; long major, minor;
#ifdef _WIN32
  HMODULE python = 0;
  if (!GetModuleHandleExA(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT, (LPCSTR)caller, &python)) return 0;
#define X(R, name, params) if (!(name = (R(*) params)(void*)GetProcAddress(python, #name))) return 0;
  NX_PY_API(X)
#undef X
#else
  (void)caller;
#endif
  /* Antes de tocar ningún objeto: sin GIL tienen otra forma. */
  version = Py_GetVersion();
  if (strstr(version, "free-threading")) return nx_py_refuse("un módulo de Nexo necesita un Python con GIL, y este es la variante sin él");
  major = strtol(version, &dot, 10); minor = *dot == '.' ? strtol(dot + 1, 0, 10) : 0;
  if (major != 3 || minor < 11) return nx_py_refuse("un módulo de Nexo necesita Python 3.11 o posterior");
  if (minor < 12) slots[1].kind = 0; /* aún no existía */
  def->slots = slots;
  return PyModuleDef_Init(def);
}
