/* Librería de prueba: un panel con botones que avisa por una función. */
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#if defined(_WIN32) && defined(PANEL_DLL)
#define API __declspec(dllexport)
#else
#define API
#endif

typedef struct { float x, y; } punto;
typedef struct { punto origen; int32_t ancho, alto; } caja;
typedef struct boton { struct boton* sig; char* texto; caja donde; } boton;
typedef struct { boton* botones; int32_t cuantos; void (*aviso)(boton*, int32_t, void*); void* dato; } panel;

API panel* panel_abrir(const char* titulo) {
  if (!*titulo) return NULL;
  printf("c: abre %s\n", titulo);
  return calloc(1, sizeof(panel));
}
API int32_t panel_abrir_en(const char* titulo, panel** sale) { *sale = panel_abrir(titulo); return *sale ? 0 : -1; }
API void panel_cerrar(panel* p) {
  while (p->botones) { boton* b = p->botones; p->botones = b->sig; free(b->texto); free(b); }
  printf("c: cierra con %d\n", p->cuantos);
  free(p);
}
API boton* panel_boton(panel* p, const char* texto, const caja* donde) {
  boton* b = calloc(1, sizeof *b);
  b->texto = malloc(strlen(texto) + 1); strcpy(b->texto, texto);
  b->donde = *donde; b->sig = p->botones; p->botones = b; p->cuantos++;
  return b;
}
API void panel_al_pulsar(panel* p, void (*aviso)(boton*, int32_t, void*), void* dato) { p->aviso = aviso; p->dato = dato; }
API bool panel_pulsar(panel* p, float x, float y) {
  for (boton* b = p->botones; b; b = b->sig)
    if (x >= b->donde.origen.x && y >= b->donde.origen.y && x < b->donde.origen.x + b->donde.ancho && y < b->donde.origen.y + b->donde.alto) {
      if (p->aviso) p->aviso(b, 7, p->dato);
      return true;
    }
  return false;
}
API const char* boton_texto(boton* b) { return b->texto; }
API char* boton_describir(boton* b) { char* s = malloc(64); snprintf(s, 64, "[%s %dx%d]", b->texto, b->donde.ancho, b->donde.alto); return s; }
API boton* boton_siguiente(boton* b) { return b->sig; }
API void texto_liberar(char* s) { printf("c: libera texto\n"); free(s); }
API caja caja_mover(caja c, punto d) { c.origen.x += d.x; c.origen.y += d.y; return c; }
API void caja_crecer(caja* c, int32_t n) { c->ancho += n; c->alto += n; }
API uint32_t bytes_sumar(const uint8_t* p, size_t n) { uint32_t s = 0; while (n--) s += *p++; return s; }
API void bytes_llenar(uint8_t* p, size_t n, uint8_t v) { memset(p, v, n); }
API int64_t repetir(int32_t n, int64_t (*f)(int32_t, void*), void* dato) { int64_t s = 0; for (int32_t i = 0; i < n; i++) s += f(i, dato); return s; }
typedef punto (*medidor)(const char*, float, void*);
API float medir(const char* a, const char* b, medidor m, void* dato) { punto x = m(a, 2, dato), y = b ? m(b, 3, dato) : x; return x.x + y.x + x.y * y.y; }
API const char* nombre_roto(void) { return "a\xff" "b"; }
API void minimo(int64_t a, int64_t b, int64_t* sale) { *sale = a < b ? a : b; }
